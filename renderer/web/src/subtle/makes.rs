//! Web Cryptography API §14.3.6 The generateKey method.

use super::curves::Curve;
use super::forms::{Wanted, cut, rsa_key};
use super::key::{Key, Part, has_some, may_have, plain, usages, uses};
use super::params::{Algorithm, Operation, Params};
use super::rsa;
use super::work::{all_of, held, hold, write};
use super::{
    HASHES, MADE, PARAMS, Refused, call_of, ends, fails, normalized, promised, promised_key,
    refused,
};
use crate::given::Given;
use crate::member::web;
use renderer_heap::{Mem, Value};
use renderer_js::bytes::Bytes;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Next, Step};

/// §14.3.6 for a key of two parts: the usages of the private and of the public one.
pub fn shared(of: Algorithm, usages: i32) -> Result<[i32; 2], Refused> {
    let [private, public] = [Part::Private, Part::Public].map(|part| uses((of, part)));
    if usages & !(private | public) != 0 {
        may_have((of, Part::Private), usages)?;
    }
    has_some(usages & private)?;
    Ok([usages & private, usages & public])
}

/// The size and the public exponent of a key of RSA that is to be made.
pub fn rsa_wanted(mem: &Mem, wanted: Wanted) -> Result<[u32; 2], Refused> {
    shared(wanted.of.algorithm(mem), wanted.usages)?;
    let bits = wanted.of.number(mem, 0).expect("a length") as u32;
    if !bits.is_multiple_of(8) || !(256..=8192).contains(&bits) {
        let why = "The modulus length must be a multiple of 8 bits and >= 256 and <= 8192";
        return refused("OperationError", why);
    }
    let exponent = all_of(mem, held(wanted.of.at(mem, 1)));
    let begins = exponent.iter().position(|byte| *byte != 0);
    match &exponent[begins.unwrap_or(exponent.len())..] {
        [3] => Ok([bits, 3]),
        [1, 0, 1] => Ok([bits, 65537]),
        _ => refused(
            "OperationError",
            "The \"publicExponent\" must be either 3 or 65537",
        ),
    }
}

/// Gives a CryptoKeyPair, §17.
pub fn promised_pair(s: &mut Step<'_, '_>, pair: Result<[Key; 2], Refused>) -> Next {
    match pair {
        Err(why) => ends(s, why),
        Ok(pair) => {
            let [private, public] = pair.map(|key| key.object(s.interpreter, s.mem));
            let members = [("privateKey", private), ("publicKey", public)];
            let pair = plain(&mut call_of(s), &members);
            promised(s, pair)
        }
    }
}

/// §14.3.6 The generateKey method.
pub fn generate_key(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        return normalized(s, s.given(0), Operation::GenerateKey, PARAMS, 1);
    }
    let wanted = Wanted {
        of: Params::of(s.mem, s.at(PARAMS)),
        usages: usages(s, s.given(2)),
        is_extractable: s.given(1) == Value::TRUE,
    };
    let of = wanted.of.algorithm(s.mem);
    if let Some(curve) = wanted.of.curve(s.mem) {
        let pair = generate_pair(s, wanted, curve);
        return promised_pair(s, pair);
    }
    if !of.is_rsa() {
        let key = generate(s, wanted);
        return promised_key(s, key);
    }
    if s.stage() == 1 {
        return match rsa_wanted(s.mem, wanted) {
            Ok(sizes) => {
                let given = sizes.map(|size| Value::number(f64::from(size)));
                s.run(web(s.interpreter.store).primes, given, MADE, 2)
            }
            Err(why) => ends(s, why),
        };
    }
    if s.at(MADE) == Value::NULL {
        return fails(s, "OperationError", "");
    }
    let der = all_of(s.mem, held(s.at(MADE)));
    let public = rsa::public_part(&der);
    let pair = shared(of, wanted.usages).map(|[own, others]| {
        [
            rsa_key(s.mem, wanted, Part::Private, (&der, own)),
            rsa_key(s.mem, wanted, Part::Public, (&public, others)),
        ]
    });
    promised_pair(s, pair)
}

/// The private and the public part of a new key on a curve, of which the public one always goes out.
pub fn generate_pair(
    s: &mut Step<'_, '_>,
    wanted: Wanted,
    curve: Curve,
) -> Result<[Key; 2], Refused> {
    let of = wanted.of.algorithm(s.mem);
    let [private, public] = shared(of, wanted.usages)?;
    let parts = {
        let Step {
            interpreter, mem, ..
        } = s;
        curve.generate(&mut |bytes: &mut [u8]| draw(interpreter, mem, bytes))
    };
    s.work.charge(curve.cost());
    let on = Value::int(curve as i32);
    let bytes = hold(s.mem, &parts.concat());
    let kept = (of, on, Part::Private);
    let kept = Key::new(s.mem, kept, (bytes, 0), private, wanted.is_extractable);
    let bytes = hold(s.mem, &parts[1]);
    let given = (of, on, Part::Public);
    let given = Key::new(s.mem, given, (bytes, 0), public, true);
    Ok([kept, given])
}

/// Fills bytes with what no one is to guess.
pub fn draw(interpreter: &Interpreter<'_>, mem: &mut Mem, bytes: &mut [u8]) {
    for some in bytes.chunks_mut(8) {
        let draw = interpreter.draw_secret(mem).to_le_bytes();
        some.copy_from_slice(&draw[..some.len()]);
    }
}

/// §14.3.6 The generateKey method, behind its arguments.
pub fn generate(s: &mut Step<'_, '_>, wanted: Wanted) -> Result<Key, Refused> {
    let of = wanted.of.algorithm(s.mem);
    may_have((of, Part::Secret), wanted.usages)?;
    let bits = length_of(s.mem, wanted.of)?.expect("a key of a known length");
    if bits == 0 {
        return refused("OperationError", "HMAC key length must not be zero");
    }
    has_some(wanted.usages)?;
    let length = bits.div_ceil(8);
    let key = Bytes::of(s.mem, length, None);
    s.work.charge(length.into());
    for at in (0..length).step_by(8) {
        let draw = s.interpreter.draw_secret(s.mem).to_le_bytes();
        write(s.mem, key, at, &draw[..(length - at).min(8) as usize]);
    }
    cut(s.mem, key, bits);
    let hash = wanted.of.hash_place(s.mem);
    Ok(Key::new(
        s.mem,
        (of, hash, Part::Secret),
        (key, bits),
        wanted.usages,
        wanted.is_extractable,
    ))
}

/// "Get key length", in bits: none where a key can have any.
pub fn length_of(mem: &Mem, of: Params) -> Result<Option<u32>, Refused> {
    Ok(match of.algorithm(mem) {
        Algorithm::Pbkdf2 | Algorithm::Hkdf => None,
        Algorithm::Hmac => Some(match of.number(mem, 1) {
            Some(given) => given as u32,
            None => {
                HASHES[of.hash(mem).expect("HMAC has a hash")]
                    .1
                    .block_size() as u32
                    * 8
            }
        }),
        _ => match of.number(mem, 0) {
            Some(128.0) => Some(128),
            Some(256.0) => Some(256),
            Some(192.0) => {
                return refused("OperationError", "192-bit AES keys are not supported");
            }
            _ => return refused("OperationError", "AES key length must be 128 or 256 bits"),
        },
    })
}
