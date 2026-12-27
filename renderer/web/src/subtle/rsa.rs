//! RSA for `subtle`: Web Cryptography API §20 RSASSA-PKCS1-v1_5, §21 RSA-PSS and §22 RSA-OAEP. A key is held as its DER, an RSAPublicKey
//! or an RSAPrivateKey (RFC 8017 §A.1). What takes long, the private operation and the search for primes, is a machine that rests behind a
//! piece.

use super::makes::draw;
use super::params::Params;
use super::work::{Held, all_of, held, hold, value};
use super::{HASHES, Refused, fails};
use crate::member::web;
use crypto::bytestring::{
    CBS_ASN1_BITSTRING, CBS_ASN1_INTEGER, CBS_ASN1_NULL, CBS_ASN1_OBJECT, CBS_ASN1_OCTETSTRING,
    CBS_ASN1_SEQUENCE, Cbb, Cbs,
};
use crypto::digest::EvpMd;
use crypto::rsa::keygen::RsaGeneration;
use crypto::rsa::private::{RsaNumbers, RsaPrivateKey, rsa_encode_pkcs1, rsa_encode_pss};
use crypto::rsa::rsa_asn1::{rsa_private_numbers_from_bytes, rsa_public_key_from_bytes};
use crypto::rsa::rsa_crypt::{
    rsa_encrypt_raw, rsa_padding_add_pkcs1_oaep_mgf1, rsa_padding_check_pkcs1_oaep_mgf1,
};
use crypto::rsa::{PssSaltLen, Rsa, rsa_verify, rsa_verify_pss_mgf1};
use renderer_heap::{Mem, Value};
use renderer_js::machine::{A, B, C, D, E, Next, OWN, Step};

/// rsaEncryption, RFC 8017 §A.1.
const RSA: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x01];

/// What Chrome answers where BoringSSL does not read a key.
fn unread() -> Refused {
    Refused("DataError", String::new())
}

fn failed() -> Refused {
    Refused("OperationError", String::new())
}

/// The DER of an RSAPublicKey of n and e, or of an RSAPrivateKey with its version ahead: a sequence of numbers without a sign.
fn sequence(numbers: &[&[u8]]) -> Vec<u8> {
    let mut made = Cbb::new();
    let all = made.add_asn1(CBS_ASN1_SEQUENCE, |all| {
        numbers.iter().try_for_each(|number| {
            let begins = number.iter().position(|byte| *byte != 0);
            let number = &number[begins.unwrap_or(number.len())..];
            let sign: &[u8] = match number.first() {
                Some(0..0x80) => &[],
                _ => &[0],
            };
            all.add_asn1_element(CBS_ASN1_INTEGER, &[sign, number].concat())
        })
    });
    all.expect("a key is short");
    made.into_bytes()
}

/// A public key of these numbers.
pub fn public(n: &[u8], e: &[u8]) -> Result<Vec<u8>, Refused> {
    let der = sequence(&[n, e]);
    rsa_public_key_from_bytes(&der).map_err(|_| failed())?;
    Ok(der)
}

/// The numbers of a private key as RFC 7518 §6.3 names them: `n`, `e`, `d`, `p`, `q`, `dp`, `dq` and `qi`.
pub fn private(numbers: [&[u8]; 8]) -> Result<Vec<u8>, Refused> {
    let der = sequence(&[&[&[][..]], &numbers[..]].concat());
    private_key(&der).ok_or_else(unread)?;
    Ok(der)
}

fn private_key(der: &[u8]) -> Option<RsaPrivateKey> {
    RsaPrivateKey::new(&rsa_private_numbers_from_bytes(der).ok()?).ok()
}

/// The numbers of a public or a private key in the order of `private`.
pub fn numbers(der: &[u8], is_private: bool) -> Vec<Vec<u8>> {
    if !is_private {
        let key = public_key(der);
        return vec![key.n().bn2bin(), key.e().bn2bin()];
    }
    let RsaNumbers { n, e, d, crt } = private_numbers(der);
    let crt = crt.expect("a key is kept with its primes");
    vec![n, e, d, crt.p, crt.q, crt.dmp1, crt.dmq1, crt.iqmp]
}

fn public_key(der: &[u8]) -> Rsa {
    rsa_public_key_from_bytes(der).expect("a key was read as one")
}

fn private_numbers(der: &[u8]) -> RsaNumbers {
    rsa_private_numbers_from_bytes(der).expect("a key was read as one")
}

/// The public key of a private one.
pub fn public_part(der: &[u8]) -> Vec<u8> {
    let RsaNumbers { n, e, .. } = private_numbers(der);
    sequence(&[&n, &e])
}

/// How many bits the modulus has.
pub fn bits(n: &[u8]) -> u32 {
    n.len() as u32 * 8 - n.first().map_or(0, |first| first.leading_zeros())
}

/// RFC 5280 §4.1 SubjectPublicKeyInfo of a public key, and RFC 5208 §5 PrivateKeyInfo of a private one.
pub fn wrapped(der: &[u8], is_private: bool) -> Vec<u8> {
    let mut made = Cbb::new();
    let all = made.add_asn1(CBS_ASN1_SEQUENCE, |info| {
        if is_private {
            info.add_asn1_uint64(0);
        }
        info.add_asn1(CBS_ASN1_SEQUENCE, |of| {
            of.add_asn1_element(CBS_ASN1_OBJECT, RSA)?;
            of.add_asn1_element(CBS_ASN1_NULL, &[])
        })?;
        match is_private {
            true => info.add_asn1_octet_string(der),
            false => info.add_asn1_element(CBS_ASN1_BITSTRING, &[&[0], der].concat()),
        }
    });
    all.expect("a key is short");
    made.into_bytes()
}

/// The key in what `wrapped` makes.
pub fn unwrapped(bytes: &[u8], is_private: bool) -> Result<Vec<u8>, Refused> {
    let read = || {
        let mut from = Cbs::new(bytes);
        let mut info = from.get_asn1(CBS_ASN1_SEQUENCE)?;
        if !from.is_empty() || is_private && info.get_asn1_uint64()? != 0 {
            return None;
        }
        let mut of = info.get_asn1(CBS_ASN1_SEQUENCE)?;
        let is_rsa = of.get_asn1(CBS_ASN1_OBJECT)?.data() == RSA;
        if !is_rsa || !of.get_asn1(CBS_ASN1_NULL)?.is_empty() || !of.is_empty() {
            return None;
        }
        if is_private {
            let der = info.get_asn1(CBS_ASN1_OCTETSTRING)?.data();
            return private_key(der).map(|_| der.to_vec());
        }
        let mut bits = info.get_asn1(CBS_ASN1_BITSTRING)?;
        let is_whole = bits.get_u8()? == 0 && info.is_empty();
        let is_one = is_whole && rsa_public_key_from_bytes(bits.data()).is_ok();
        is_one.then(|| bits.data().to_vec())
    };
    read().ok_or_else(unread)
}

/// The products of two words that a piece takes.
const PIECE: usize = 1 << 16;
/// How many of them are as much as an operation of the page.
const PRODUCTS: usize = 8;

/// The work of the public operation, whose exponent has few bits.
pub fn public_cost(bits: u32) -> u64 {
    let words = u64::from(bits / 64);
    40 * words * words / PRODUCTS as u64
}

fn words_of(bytes: &[u8]) -> Vec<u64> {
    let (words, _) = bytes.as_chunks();
    words.iter().copied().map(u64::from_le_bytes).collect()
}

fn hold_words(mem: &mut Mem, words: &[u64]) -> Held {
    let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    hold(mem, &bytes)
}

/// The private operation of the key in `A` on the bytes in `B`: bytes as many as the modulus has, or null where they are none for it.
pub fn powers(s: &mut Step<'_, '_>) -> Next {
    const KEPT: usize = OWN;
    let key = private_key(&all_of(s.mem, held(s.at(A)))).expect("a key was read as one");
    if s.stage() == 0 {
        let Ok(work) = key.start(&all_of(s.mem, held(s.at(B)))) else {
            return Next::Return(Value::NULL);
        };
        let kept = hold_words(s.mem, &work.to_words());
        return s.give(KEPT, value(kept), 1);
    }
    let mut work = key.work_from_words(&words_of(&all_of(s.mem, held(s.at(KEPT)))));
    let (_, products) = key.cost();
    s.work.charge((PIECE / PRODUCTS) as u64);
    match key.step(&mut work, (PIECE / products).max(1)) {
        Some(Ok(result)) => Next::Return(value(hold(s.mem, &result))),
        Some(Err(_)) => Next::Return(Value::NULL),
        None => {
            let kept = hold_words(s.mem, &work.to_words());
            s.give(KEPT, value(kept), 1)
        }
    }
}

/// A new private key of as many bits as `A` says with the public exponent in `B`, or null where BoringSSL makes none.
pub fn primes(s: &mut Step<'_, '_>) -> Next {
    const KEPT: usize = OWN;
    let mut made = match s.stage() {
        0 => {
            let [bits, e] = [A, B].map(|cell| s.number(cell));
            let Ok(made) = RsaGeneration::new(bits as usize, e as u32) else {
                return Next::Return(Value::NULL);
            };
            made
        }
        _ => RsaGeneration::from_words(&words_of(&all_of(s.mem, held(s.at(KEPT))))),
    };
    s.work.charge((PIECE / PRODUCTS) as u64);
    let steps = (PIECE / made.cost()).max(1);
    let Step {
        interpreter, mem, ..
    } = s;
    let end = made.step(steps, |bytes| draw(interpreter, mem, bytes));
    match end {
        Some(Ok(RsaNumbers { n, e, d, crt })) => {
            let crt = crt.expect("a key is made of its primes");
            let all = [&n, &e, &d, &crt.p, &crt.q, &crt.dmp1, &crt.dmq1, &crt.iqmp];
            let der = sequence(&[&[&[][..]], &all.map(|number| &number[..])[..]].concat());
            Next::Return(value(hold(s.mem, &der)))
        }
        Some(Err(_)) => Next::Return(Value::NULL),
        None => {
            let kept = hold_words(s.mem, &made.to_words());
            s.give(KEPT, value(kept), 1)
        }
    }
}

/// Seals the bytes in `A` with the public key in `C`, or opens them with the private one where `D` is true, by the parameters in `B`: §22.4
/// Encrypt and Decrypt. The place of the hash is the number in `E`.
pub fn seals(s: &mut Step<'_, '_>) -> Next {
    const LABEL: usize = OWN;
    const OPEN: usize = OWN + 1;
    let place = s.at(E);
    let hash = HASHES[place.as_int().expect("a place among the hashes") as usize].1;
    let opens = s.at(D) == Value::TRUE;
    match s.stage() {
        0 => {
            let label = Params::of(s.mem, s.at(B)).at(s.mem, 0);
            let label = match label {
                Value::HOLE => value(hold(s.mem, &[])),
                label => label,
            };
            let given = [label, place, Value::HOLE];
            return s.run(web(s.interpreter.store).hashes, given, LABEL, 1);
        }
        1 if opens => {
            let given = [s.at(C), s.at(A)];
            return s.run(web(s.interpreter.store).powers, given, OPEN, 2);
        }
        _ => {}
    }
    let label = all_of(s.mem, held(s.at(LABEL)));
    let done = match opens {
        true if s.at(OPEN) == Value::NULL => None,
        true => {
            let padded = all_of(s.mem, held(s.at(OPEN)));
            rsa_padding_check_pkcs1_oaep_mgf1(&padded, &label, hash, hash).ok()
        }
        false => {
            let key = public_key(&all_of(s.mem, held(s.at(C))));
            s.work.charge(public_cost(key.bits() as u32));
            let message = all_of(s.mem, held(s.at(A)));
            let Step {
                interpreter, mem, ..
            } = s;
            let random = |bytes: &mut [u8]| draw(interpreter, mem, bytes);
            let size = key.size();
            let padded =
                rsa_padding_add_pkcs1_oaep_mgf1(random, size, &message, &label, hash, hash);
            padded
                .and_then(|padded| rsa_encrypt_raw(&key, &padded))
                .ok()
        }
    };
    match done {
        Some(done) => Next::Return(value(hold(s.mem, &done))),
        None => fails(s, "OperationError", ""),
    }
}

/// What is signed of a digest: §20.4 Sign, or §21.4 Sign with a salt of so many bytes.
pub fn encoded(
    s: &mut Step<'_, '_>,
    key: &[u8],
    (hash, digest): (EvpMd, &[u8]),
    salt: Option<usize>,
) -> Result<Vec<u8>, Refused> {
    let key = public_key(&public_part(key));
    let made = match salt {
        None => rsa_encode_pkcs1(&key, hash, digest),
        Some(salt) => {
            let Step {
                interpreter, mem, ..
            } = s;
            let random = |bytes: &mut [u8]| draw(interpreter, mem, bytes);
            rsa_encode_pss(&key, hash, digest, PssSaltLen::Len(salt), random)
        }
    };
    made.map_err(|_| failed())
}

pub fn verified(
    key: &[u8],
    (hash, digest): (EvpMd, &[u8]),
    salt: Option<usize>,
    signature: &[u8],
) -> bool {
    let key = public_key(key);
    let is_it = match salt {
        None => rsa_verify(hash, digest, signature, &key),
        Some(salt) => {
            let salt = PssSaltLen::Len(salt);
            rsa_verify_pss_mgf1(&key, digest, hash, Some(hash), salt, signature)
        }
    };
    is_it.is_ok()
}
