//! Web Cryptography API §14.3.7 The deriveKey method and §14.3.8 The deriveBits method.

use super::curves::Curve;
use super::forms::{Source, Wanted, cut, import};
use super::key::{DERIVE_KEY, Key, Part, usages};
use super::makes::length_of;
use super::params::{Operation, Params};
use super::work::{Held, held, hold, value};
use super::{IMPORTS, MADE, PARAMS, Refused, ends, normalized, promised_key, refused};
use crate::given::Given;
use crate::member::web;
use renderer_heap::Value;
use renderer_js::machine::{Next, Step};

/// Has so many bits derived by the algorithm of `PARAMS` into `MADE`, from the key that is the second argument.
pub fn derived(s: &mut Step<'_, '_>, bits: Value, usage: i32, then: i32) -> Next {
    let key = Key::of(s.mem, s.given(1));
    let of = Params::of(s.mem, s.at(PARAMS)).algorithm(s.mem);
    if let Err(why) = key.serves(s.mem, of, usage) {
        return ends(s, why);
    }
    if let Some(curve) = key.curve(s.mem) {
        return match agreed(s, key, curve, bits.as_number()) {
            Ok(bytes) => s.give(MADE, value(bytes), then),
            Err(why) => ends(s, why),
        };
    }
    let given = [s.at(PARAMS), key.bytes(s.mem), bits];
    s.run(web(s.interpreter.store).derives, given, MADE, then)
}

/// §24.4 and §26.4 Derive Bits: so many bits of what the key has in common with the public one of `PARAMS`, or all of them.
pub fn agreed(
    s: &mut Step<'_, '_>,
    key: Key,
    curve: Curve,
    bits: Option<f64>,
) -> Result<Held, Refused> {
    let of = key.algorithm(s.mem);
    let peer = Params::of(s.mem, s.at(PARAMS)).at(s.mem, 0);
    let peer = Key::of(s.mem, peer);
    let (name, sort) = match curve {
        Curve::X25519 => ("X25519", "a public key"),
        _ => ("ECDH", "a public EC key"),
    };
    let wrong = |what: &str| {
        let why = format!("The public parameter for {name} key derivation {what}");
        refused("InvalidAccessError", &why)
    };
    match peer.part(s.mem) {
        _ if peer.algorithm(s.mem) != of => return wrong(&format!("must be for {name}")),
        Part::Public => {}
        _ => return wrong(&format!("is not {sort}")),
    }
    if peer.curve(s.mem) != Some(curve) {
        return wrong("is for a different named curve");
    }
    let most = curve.size() as u32 * 8;
    let bits = bits.map_or(most, |bits| bits as u32);
    if bits > most {
        let why = match curve {
            Curve::X25519 => "The length provided for X25519 is too large.".to_owned(),
            _ => format!(
                "Length specified for ECDH key derivation is too large. Maximum allowed is {most} bits"
            ),
        };
        return refused("OperationError", &why);
    }
    let ([private, _], [_, public]) = (key.parts(s.mem, curve), peer.parts(s.mem, curve));
    s.work.charge(curve.cost());
    let Some(mut common) = curve.agree(&private, &public) else {
        return refused("OperationError", "");
    };
    common.truncate(bits.div_ceil(8) as usize);
    let made = hold(s.mem, &common);
    cut(s.mem, made, bits);
    Ok(made)
}

/// §14.3.7 The deriveKey method.
pub fn derive_key(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => normalized(s, s.given(0), Operation::DeriveBits, PARAMS, 1),
        1 => normalized(s, s.given(2), Operation::ImportKey, IMPORTS, 2),
        2 => normalized(s, s.given(2), Operation::KeyLength, MADE, 3),
        3 => match length_of(s.mem, Params::of(s.mem, s.at(MADE))) {
            Ok(Some(0)) => s.type_error("HMAC key length must not be zero"),
            Ok(bits) => {
                let bits = bits.map_or(Value::NULL, |bits| Value::int(bits as i32));
                derived(s, bits, DERIVE_KEY, 4)
            }
            Err(why) => ends(s, why),
        },
        _ => {
            let wanted = Wanted {
                of: Params::of(s.mem, s.at(IMPORTS)),
                usages: usages(s, s.given(4)),
                is_extractable: s.given(3) == Value::TRUE,
            };
            let from = Source::Bytes(held(s.at(MADE)));
            let key = import(s, "raw", from, wanted);
            promised_key(s, key)
        }
    }
}
