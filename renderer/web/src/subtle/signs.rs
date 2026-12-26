//! Web Cryptography API §14.3.3 The sign method and §14.3.4 The verify method.

use super::curves::Curve;
use super::key::{Key, SIGN, VERIFY};
use super::makes::draw;
use super::params::{Algorithm, Operation, Params};
use super::rsa;
use super::work::{all_of, copied, held, hold, value};
use super::{
    DATA, HASHES, MADE, PARAMS, ends, fails, hash_named, normalized, promised, promised_bytes,
};
use crate::given::Given;
use crate::member::web;
use crypto::curve25519::ed25519::{Ed25519PrivateKey, ed25519_verify_hashed};
use renderer_heap::Value;
use renderer_js::machine::{Next, OWN, Step};

/// The code of the message in `DATA`, or for a key of two parts its digest, by the key's hash or by that which the algorithm of `PARAMS` names.
pub fn code(s: &mut Step<'_, '_>, usage: i32, then: i32) -> Next {
    let key = Key::of(s.mem, s.given(1));
    let of = Params::of(s.mem, s.at(PARAMS)).algorithm(s.mem);
    if let Err(why) = key.serves(s.mem, of, usage) {
        return ends(s, why);
    }
    let given = match key.hash(s.mem) {
        Some(hash) => {
            let secret = match of {
                Algorithm::Hmac => key.bytes(s.mem),
                _ => Value::HOLE,
            };
            [s.at(DATA), Value::int(hash as i32), secret]
        }
        None => {
            let hash = Params::of(s.mem, s.at(PARAMS)).at(s.mem, 0);
            [s.at(DATA), hash, Value::HOLE]
        }
    };
    s.run(web(s.interpreter.store).hashes, given, MADE, then)
}

/// Has the bytes in this cell be the SHA-512 of the parts.
pub fn hashed(s: &mut Step<'_, '_>, parts: &[&[u8]], into: usize, then: i32) -> Next {
    let message = parts.concat();
    s.work.charge(message.len() as u64 / 8);
    let message = value(hold(s.mem, &message));
    let place = hash_named("SHA-512").expect("it is one of them").1;
    let given = [message, Value::int(place as i32), Value::HOLE];
    s.run(web(s.interpreter.store).hashes, given, into, then)
}

/// The key of Ed25519 that the second argument is, or none.
pub fn edwards(s: &Step<'_, '_>) -> Option<[Vec<u8>; 2]> {
    let key = Key::of(s.mem, s.given(1));
    let is_one = key.curve(s.mem) == Some(Curve::Ed25519);
    is_one.then(|| key.parts(s.mem, Curve::Ed25519))
}

/// How many bytes of salt the algorithm of `PARAMS` has.
pub fn salt(s: &Step<'_, '_>) -> Option<usize> {
    let of = Params::of(s.mem, s.at(PARAMS));
    let is_one = of.algorithm(s.mem) == Algorithm::RsaPss;
    is_one.then(|| of.number(s.mem, 0).expect("a length") as usize)
}

/// RFC 8032 §5.1.6 Sign.
pub fn sign_edwards(s: &mut Step<'_, '_>, private: &[u8]) -> Next {
    const NONCE: usize = OWN + 3;
    let private = private.try_into().expect("a seed");
    let key = Ed25519PrivateKey::from_seed(private);
    s.work.charge(2 * Curve::Ed25519.cost());
    let bytes = |s: &Step<'_, '_>, cell: usize| {
        let bytes = all_of(s.mem, held(s.at(cell)));
        bytes.try_into().expect("a SHA-512")
    };
    match s.stage() {
        1 => {
            let of = Params::of(s.mem, s.at(PARAMS)).algorithm(s.mem);
            if let Err(why) = Key::of(s.mem, s.given(1)).serves(s.mem, of, SIGN) {
                return ends(s, why);
            }
            let message = all_of(s.mem, held(s.at(DATA)));
            hashed(s, &[key.prefix(), &message], NONCE, 2)
        }
        2 => {
            let r = key.start(&bytes(s, NONCE));
            let message = all_of(s.mem, held(s.at(DATA)));
            hashed(s, &[&r, key.public(), &message], MADE, 3)
        }
        _ => {
            let nonce = bytes(s, NONCE);
            let signature = key.end(&nonce, &key.start(&nonce), &bytes(s, MADE));
            let signature = hold(s.mem, &signature);
            s.set(MADE, value(signature));
            promised_bytes(s, MADE)
        }
    }
}

/// §14.3.3 The sign method.
pub fn sign(s: &mut Step<'_, '_>) -> Next {
    /// The private operation of RSA is done.
    const DONE: i32 = 3;
    if s.stage() > 0
        && let Some([private, _]) = edwards(s).filter(|parts| !parts[0].is_empty())
    {
        return sign_edwards(s, &private);
    }
    match s.stage() {
        0 => {
            let data = copied(s, s.given(2));
            s.set(DATA, data);
            normalized(s, s.given(0), Operation::Sign, PARAMS, 1)
        }
        1 => code(s, SIGN, 2),
        DONE if s.at(MADE) == Value::NULL => fails(s, "OperationError", ""),
        DONE => promised_bytes(s, MADE),
        _ => {
            let key = Key::of(s.mem, s.given(1));
            if let Some(der) = key.rsa(s.mem) {
                let hash = HASHES[key.hash(s.mem).expect("each has a hash")].1;
                let digest = all_of(s.mem, held(s.at(MADE)));
                let salt = salt(s);
                return match rsa::encoded(s, &der, (hash, &digest), salt) {
                    Ok(encoded) => {
                        let given = [key.bytes(s.mem), value(hold(s.mem, &encoded))];
                        s.run(web(s.interpreter.store).powers, given, MADE, DONE)
                    }
                    Err(why) => ends(s, why),
                };
            }
            if let Some(curve) = key.curve(s.mem) {
                let [private, _] = key.parts(s.mem, curve);
                let digest = all_of(s.mem, held(s.at(MADE)));
                s.work.charge(curve.cost());
                let Step {
                    interpreter, mem, ..
                } = s;
                let mut random = |bytes: &mut [u8]| draw(interpreter, mem, bytes);
                let signature = curve.sign(&private, &digest, &mut random);
                let signature = hold(s.mem, &signature);
                s.set(MADE, value(signature));
            }
            promised_bytes(s, MADE)
        }
    }
}

/// §14.3.4 The verify method.
pub fn verify(s: &mut Step<'_, '_>) -> Next {
    const SIGNATURE: usize = OWN + 3;
    match s.stage() {
        0 => {
            let (signature, data) = (copied(s, s.given(2)), copied(s, s.given(3)));
            s.set(SIGNATURE, signature);
            s.set(DATA, data);
            normalized(s, s.given(0), Operation::Verify, PARAMS, 1)
        }
        1 if edwards(s).is_some() => {
            let of = Params::of(s.mem, s.at(PARAMS)).algorithm(s.mem);
            if let Err(why) = Key::of(s.mem, s.given(1)).serves(s.mem, of, VERIFY) {
                return ends(s, why);
            }
            let [_, public] = edwards(s).expect("asked before");
            let [signature, message] =
                [SIGNATURE, DATA].map(|cell| all_of(s.mem, held(s.at(cell))));
            if signature.len() != 64 {
                return promised(s, Value::FALSE);
            }
            hashed(s, &[&signature[..32], &public, &message], MADE, 2)
        }
        1 => code(s, VERIFY, 2),
        _ => {
            let [made, given] = [MADE, SIGNATURE].map(|cell| all_of(s.mem, held(s.at(cell))));
            let key = Key::of(s.mem, s.given(1));
            let is_it = match key.curve(s.mem) {
                None if key.algorithm(s.mem).is_rsa() => {
                    let hash = HASHES[key.hash(s.mem).expect("each has a hash")].1;
                    s.work.charge(rsa::public_cost(key.bits(s.mem) as u32));
                    let der = key.rsa(s.mem).expect("a key of RSA");
                    rsa::verified(&der, (hash, &made), salt(s), &given)
                }
                None => made == given,
                Some(Curve::Ed25519) => {
                    s.work.charge(2 * Curve::Ed25519.cost());
                    let [_, public] = key.parts(s.mem, Curve::Ed25519);
                    let public = public[..].try_into().expect("a point");
                    let [hash, signature] =
                        [made, given].map(|bytes| bytes.try_into().expect("64 bytes"));
                    ed25519_verify_hashed(&hash, &signature, public)
                }
                Some(curve) => {
                    s.work.charge(2 * curve.cost());
                    curve.verify(&key.parts(s.mem, curve)[1], &made, &given)
                }
            };
            promised(s, Value::boolean(is_it))
        }
    }
}
