//! Web Cryptography API §15 JsonWebKey dictionary: the keys that are read from one, RFC 7517 and RFC 7518.

use super::curves::Curve;
use super::forms::Wanted;
use super::key::{DECRYPT, ENCRYPT, Part, SIGN, UNWRAP, USAGES, VERIFY, WRAP, may_have};
use super::params::Algorithm;
use super::rsa;
use super::work::{Held, hold};
use super::{HASHES, Refused, refused};
use crate::base64;
use renderer_base::Text;
use renderer_heap::{Cells, Mem, Value};
use renderer_js::machine::Step;
use renderer_js::object::{Row, tag};
use renderer_js::text;

/// The members of a JsonWebKey that are read, by their places.
pub const ALG: u32 = 0;
pub const CRV: u32 = 1;
pub const D: u32 = 2;
pub const E: u32 = 5;
pub const EXT: u32 = 6;
pub const K: u32 = 7;
pub const KEY_OPS: u32 = 8;
pub const KTY: u32 = 9;
pub const N: u32 = 10;
pub const USE: u32 = 17;
pub const X: u32 = 18;
pub const Y: u32 = 19;
/// Those of a private key of RSA in the order of `rsa::private`, but for `n` and `e`.
pub const PRIVATE: [(u32, &str); 6] = [
    (D, "d"),
    (12, "p"),
    (15, "q"),
    (3, "dp"),
    (4, "dq"),
    (16, "qi"),
];

/// RFC 7518 §3.1 and §7.1.1: the name of the algorithm in a JWK.
pub fn name_in_jwk(of: Algorithm, hash: Option<usize>, bytes: u32) -> String {
    let kind = match of {
        Algorithm::Hmac => {
            let name = HASHES[hash.expect("HMAC has a hash")].0;
            return name.replace("SHA-", "HS");
        }
        Algorithm::AesCbc => "CBC",
        Algorithm::AesCtr => "CTR",
        Algorithm::AesGcm => "GCM",
        Algorithm::AesKw => "KW",
        _ => unreachable!("such a key has another form"),
    };
    format!("A{}{kind}", bytes * 8)
}

pub const IS_OTHER: &str = "inconsistent with that specified by the Web Crypto call";

/// The text of a member of a JsonWebKey, or none where it has none.
pub fn said(s: &Step<'_, '_>, fields: Cells<Value>, i: u32) -> Option<Text> {
    let v = fields.get(s.mem, i).expect("each member of a JsonWebKey");
    (v != Value::HOLE).then(|| text::whole(s.interpreter.store, s.mem, v))
}

/// The bytes of a member that has to be there, RFC 7515 §2 "Base64url Encoding".
pub fn decoded(
    s: &mut Step<'_, '_>,
    fields: Cells<Value>,
    (i, name): (u32, &str),
) -> Result<Vec<u8>, Refused> {
    let Some(of) = said(s, fields, i) else {
        let why = format!("The required JWK member \"{name}\" was missing");
        return refused("DataError", &why);
    };
    let (work, bytes) = (of.len(), base64::of_url(of.units()));
    s.work.charge(u64::from(work as u32));
    bytes.ok_or_else(|| {
        let why = format!(
            "The JWK member \"{name}\" could not be base64url decoded or contained padding"
        );
        Refused("DataError", why)
    })
}

/// Whether its `alg`, where it has one, is one of these.
pub fn has_alg(s: &Step<'_, '_>, fields: Cells<Value>, names: &[&str]) -> Result<(), Refused> {
    let is_other = |alg: Text| !names.contains(&alg.to_string().as_str());
    match said(s, fields, ALG).is_some_and(is_other) {
        true => refused(
            "DataError",
            &format!("The JWK \"alg\" member was {IS_OTHER}"),
        ),
        false => Ok(()),
    }
}

/// Whether the members of a JsonWebKey, RFC 7517, agree with what is wanted.
pub fn agrees(
    s: &Step<'_, '_>,
    fields: Cells<Value>,
    kind: &str,
    wanted: Wanted,
) -> Result<(), Refused> {
    let store = s.interpreter.store;
    let at = |mem: &Mem, i| fields.get(mem, i).expect("each member of a JsonWebKey");
    match said(s, fields, KTY).map(|kty| kty.to_string()) {
        None => return refused("DataError", "The required JWK member \"kty\" was missing"),
        Some(kty) if kty != kind => {
            let why = format!("The JWK \"kty\" member was not \"{kind}\"");
            return refused("DataError", &why);
        }
        Some(_) => {}
    }
    if at(s.mem, EXT) == Value::FALSE && wanted.is_extractable {
        let why = "The \"ext\" member of the JWK dictionary is inconsistent what that specified by the Web Crypto call";
        return refused("DataError", why);
    }
    let superset = "The JWK usage must be a superset of those requested";
    if let Some(of) = said(s, fields, USE) {
        let may = match of.to_string().as_str() {
            "enc" => ENCRYPT | DECRYPT | WRAP | UNWRAP,
            "sig" => SIGN | VERIFY,
            _ => return refused("DataError", "The JWK \"use\" member could not be parsed"),
        };
        if wanted.usages & !may != 0 {
            let why = format!("The JWK \"use\" member was {IS_OTHER}. {superset}");
            return refused("DataError", &why);
        }
    }
    if let Some(all) = at(s.mem, KEY_OPS).as_handle::<{ tag::STATE }, Row>() {
        let mut may = 0;
        for name in s.mem.get(all).cells.iter(s.mem) {
            let name = text::whole(store, s.mem, name).to_string();
            let bit = USAGES.iter().position(|of| *of == name);
            let bit = bit.map_or(0, |i| 1 << i);
            if may & bit != 0 {
                let why = "The \"key_ops\" member of the JWK dictionary contains duplicate usages.";
                return refused("DataError", why);
            }
            may |= bit;
        }
        if wanted.usages & !may != 0 {
            let why = format!("The JWK \"key_ops\" member was {IS_OTHER}. {superset}");
            return refused("DataError", &why);
        }
    }
    Ok(())
}

/// The bytes of a JsonWebKey of a secret.
pub fn from_jwk(
    s: &mut Step<'_, '_>,
    fields: Cells<Value>,
    wanted: Wanted,
) -> Result<Held, Refused> {
    agrees(s, fields, "oct", wanted)?;
    let bytes = decoded(s, fields, (K, "k"))?;
    let of = wanted.of.algorithm(s.mem);
    let hash = wanted.of.hash(s.mem);
    if of != Algorithm::Hmac {
        fits_aes(bytes.len() as u32)?;
    }
    let name = name_in_jwk(of, hash, bytes.len() as u32);
    has_alg(s, fields, &[&name])?;
    Ok(hold(s.mem, &bytes))
}

/// The kind of key in a JWK for a curve and what its algorithm may be, if that is said: RFC 7518 §3.1 and §6.2, RFC 8037 §2 and §3.1, and
/// RFC 9864 §2.2.
pub fn pair_in_jwk(of: Algorithm, curve: Curve) -> (&'static str, &'static [&'static str]) {
    let alg: &[&str] = match curve {
        _ if of == Algorithm::Ecdh => &[],
        Curve::P256 => &["ES256"],
        Curve::P384 => &["ES384"],
        Curve::P521 => &["ES512"],
        Curve::X25519 => &[],
        Curve::Ed25519 => &["Ed25519", "EdDSA"],
    };
    (if curve.is_ec() { "EC" } else { "OKP" }, alg)
}

/// The part that a JsonWebKey of a key on a curve is, with its private and its public bytes.
pub fn pair_from_jwk(
    s: &mut Step<'_, '_>,
    fields: Cells<Value>,
    wanted: Wanted,
    curve: Curve,
) -> Result<(Part, [Vec<u8>; 2]), Refused> {
    let of = wanted.of.algorithm(s.mem);
    let (kind, alg) = pair_in_jwk(of, curve);
    agrees(s, fields, kind, wanted)?;
    if !alg.is_empty() {
        has_alg(s, fields, alg)?;
    }
    match said(s, fields, CRV).map(|crv| crv.to_string()) {
        None => return refused("DataError", "The required JWK member \"crv\" was missing"),
        Some(crv) if crv != curve.name() => {
            let why = "The JWK's \"crv\" member specifies a different curve than requested";
            return refused("DataError", why);
        }
        Some(_) => {}
    }
    let part = match said(s, fields, D) {
        Some(_) => Part::Private,
        None => Part::Public,
    };
    may_have((of, part), wanted.usages)?;
    let mut read = |i, name: &str| {
        let bytes = decoded(s, fields, (i, name))?;
        let (has, wants) = (bytes.len(), curve.size());
        match has == wants {
            true => Ok(bytes),
            false => refused(
                "DataError",
                &format!(
                    "The JWK's \"{name}\" member defines an octet string of length {has} bytes but should be {wants}"
                ),
            ),
        }
    };
    let public = match curve {
        curve if curve.is_ec() => [vec![4], read(X, "x")?, read(Y, "y")?].concat(),
        _ => read(X, "x")?,
    };
    let public = curve.point(&public)?;
    if part == Part::Public {
        return Ok((part, [Vec::new(), public]));
    }
    let private = read(D, "d")?;
    match curve.public(&private) {
        None => refused("OperationError", ""),
        Some(of) if of == public => Ok((part, [private, public])),
        Some(_) if !curve.is_ec() => refused("DataError", ""),
        Some(_) => refused("DataError", "The imported EC key is invalid"),
    }
}

/// RFC 7518 §3.1 and §4.1, and the names that Chrome has beside them for the other hashes.
pub fn rsa_in_jwk(of: Algorithm, hash: usize) -> String {
    let name = HASHES[hash].0;
    match of {
        Algorithm::RsaPkcs1 => name.replace("SHA-", "RS"),
        Algorithm::RsaPss => name.replace("SHA-", "PS"),
        _ if hash == 0 => "RSA-OAEP".to_owned(),
        _ => name.replace("SHA-", "RSA-OAEP-"),
    }
}

/// The part that a JsonWebKey of RSA is, RFC 7518 §6.3, with its bytes.
pub fn rsa_from_jwk(
    s: &mut Step<'_, '_>,
    fields: Cells<Value>,
    wanted: Wanted,
) -> Result<(Part, Vec<u8>), Refused> {
    let of = wanted.of.algorithm(s.mem);
    agrees(s, fields, "RSA", wanted)?;
    let hash = wanted.of.hash(s.mem).expect("each has a hash");
    has_alg(s, fields, &[&rsa_in_jwk(of, hash)])?;
    let mut read = |i, name: &str| {
        let bytes = decoded(s, fields, (i, name))?;
        let why = match bytes.first() {
            None => "was empty",
            Some(0) => "contained a leading zero",
            Some(_) => return Ok(bytes),
        };
        refused("DataError", &format!("The JWK \"{name}\" member {why}."))
    };
    let mut numbers = vec![read(N, "n")?, read(E, "e")?];
    let is_private = said(s, fields, D).is_some();
    if is_private {
        let mut read = |i, name: &str| decoded(s, fields, (i, name));
        for (i, name) in PRIVATE {
            numbers.push(read(i, name)?);
        }
        may_have((of, Part::Private), wanted.usages)?;
        let numbers = std::array::from_fn(|i| &numbers[i][..]);
        return Ok((Part::Private, rsa::private(numbers)?));
    }
    may_have((of, Part::Public), wanted.usages)?;
    let der = rsa::public(&numbers[0], &numbers[1])?;
    Ok((Part::Public, der))
}

pub fn fits_aes(bytes: u32) -> Result<(), Refused> {
    match bytes {
        16 | 32 => Ok(()),
        24 => refused("OperationError", "192-bit AES keys are not supported"),
        _ => refused("DataError", "AES key data must be 128 or 256 bits"),
    }
}
