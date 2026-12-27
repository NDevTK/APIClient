//! The forms that keys go in and out as: Web Cryptography API §14.3.9 The importKey method and §14.3.10 The exportKey method, behind their
//! arguments.

use super::curves::Curve;
use super::jwk::{
    E, N, PRIVATE, fits_aes, from_jwk, name_in_jwk, pair_from_jwk, pair_in_jwk, rsa_from_jwk,
    rsa_in_jwk,
};
use super::key::{Key, Part, has_some, may_have};
use super::params::{Algorithm, Operation, Params, unsupported};
use super::rsa;
use super::work::{Held, all_of, held, hold, read};
use super::{Refused, refused};
use crate::base64;
use renderer_heap::{Cells, Mem, Value};
use renderer_js::bytes::Bytes;
use renderer_js::machine::Step;

/// What an import is given: bytes, or the members of a JsonWebKey.
#[derive(Clone, Copy)]
pub enum Source {
    Bytes(Held),
    Fields(Cells<Value>),
}

/// What a page wants to have made: an algorithm with its members, its usages, and whether it is extractable.
#[derive(Clone, Copy)]
pub struct Wanted {
    pub of: Params,
    pub usages: i32,
    pub is_extractable: bool,
}

/// §14.3.9 The importKey method, behind its arguments, whose bytes are no one else's.
pub fn import(
    s: &mut Step<'_, '_>,
    format: &str,
    from: Source,
    wanted: Wanted,
) -> Result<Key, Refused> {
    let of = wanted.of.algorithm(s.mem);
    if let Some(curve) = wanted.of.curve(s.mem) {
        return import_part(s, format, from, (wanted, curve));
    }
    if of.is_rsa() {
        return import_rsa(s, format, from, wanted);
    }
    let is_raw = matches!(format, "raw" | "raw-secret");
    if !is_raw && (format != "jwk" || of.derives()) {
        let why = "Unsupported import key format for algorithm";
        return refused("NotSupportedError", why);
    }
    may_have((of, Part::Secret), wanted.usages)?;
    if of.derives() && wanted.is_extractable {
        return refused("SyntaxError", "KDF keys must set extractable=false");
    }
    let key = match from {
        Source::Bytes(bytes) => bytes,
        Source::Fields(fields) => from_jwk(s, fields, wanted)?,
    };
    let length = s.mem.get(key).length();
    let mut bits = length * 8;
    if of == Algorithm::Hmac {
        if length == 0 {
            return refused("DataError", "HMAC key data must not be empty");
        }
        if let Some(asked) = wanted.of.number(s.mem, 1) {
            if asked > f64::from(bits) || asked <= f64::from(bits - 8) {
                let why = "The optional HMAC key length must be shorter than the key data, and by no more than 7 bits.";
                return refused("DataError", why);
            }
            bits = asked as u32;
            cut(s.mem, key, bits);
        }
    } else if !of.derives() {
        fits_aes(length)?;
    }
    has_some(wanted.usages)?;
    let hash = wanted.of.hash_place(s.mem);
    let new = (key, bits);
    Ok(Key::new(
        s.mem,
        (of, hash, Part::Secret),
        new,
        wanted.usages,
        wanted.is_extractable,
    ))
}

/// The same for a part of a key on a curve.
pub fn import_part(
    s: &mut Step<'_, '_>,
    format: &str,
    from: Source,
    (wanted, curve): (Wanted, Curve),
) -> Result<Key, Refused> {
    let of = wanted.of.algorithm(s.mem);
    let (part, bytes) = match (format, from) {
        ("jwk", Source::Fields(fields)) => pair_from_jwk(s, fields, wanted, curve)?,
        ("raw" | "raw-public" | "spki", Source::Bytes(bytes)) => {
            may_have((of, Part::Public), wanted.usages)?;
            let bytes = all_of(s.mem, bytes);
            s.work.charge(bytes.len() as u64);
            let public = match format {
                "spki" => curve.of_spki(&bytes)?,
                _ => curve.point(&bytes)?,
            };
            (Part::Public, [Vec::new(), public])
        }
        ("pkcs8", Source::Bytes(bytes)) => {
            may_have((of, Part::Private), wanted.usages)?;
            let bytes = all_of(s.mem, bytes);
            s.work.charge(bytes.len() as u64);
            (Part::Private, curve.of_pkcs8(&bytes)?)
        }
        _ => {
            let why = "Unsupported import key format for algorithm";
            return refused("NotSupportedError", why);
        }
    };
    if part == Part::Private {
        s.work.charge(curve.cost());
        has_some(wanted.usages)?;
    }
    let bytes = hold(s.mem, &bytes.concat());
    let of = (of, Value::int(curve as i32), part);
    let Wanted {
        usages,
        is_extractable,
        ..
    } = wanted;
    Ok(Key::new(s.mem, of, (bytes, 0), usages, is_extractable))
}

/// The same for a part of a key of RSA.
pub fn import_rsa(
    s: &mut Step<'_, '_>,
    format: &str,
    from: Source,
    wanted: Wanted,
) -> Result<Key, Refused> {
    let of = wanted.of.algorithm(s.mem);
    let (part, der) = match (format, from) {
        ("jwk", Source::Fields(fields)) => rsa_from_jwk(s, fields, wanted)?,
        ("spki" | "pkcs8", Source::Bytes(bytes)) => {
            let part = match format {
                "spki" => Part::Public,
                _ => Part::Private,
            };
            may_have((of, part), wanted.usages)?;
            let bytes = all_of(s.mem, bytes);
            let der = rsa::unwrapped(&bytes, part == Part::Private)?;
            (part, der)
        }
        _ => {
            let why = "Unsupported import key format for algorithm";
            return refused("NotSupportedError", why);
        }
    };
    if part == Part::Private {
        has_some(wanted.usages)?;
    }
    s.work.charge(der.len() as u64 * 16);
    Ok(rsa_key(s.mem, wanted, part, (&der, wanted.usages)))
}

pub fn rsa_key(mem: &mut Mem, wanted: Wanted, part: Part, (der, usages): (&[u8], i32)) -> Key {
    let is_private = part == Part::Private;
    let bits = rsa::bits(&rsa::numbers(der, is_private)[0]);
    let of = (wanted.of.algorithm(mem), wanted.of.hash_place(mem), part);
    let bytes = hold(mem, der);
    let is_extractable = !is_private || wanted.is_extractable;
    Key::new(mem, of, (bytes, bits), usages, is_extractable)
}

/// The bits behind these of the last byte are none of the key's.
pub fn cut(mem: &mut Mem, key: Held, bits: u32) {
    if !bits.is_multiple_of(8) {
        let last = Bytes::read(mem, key, bits / 8, 1);
        let mask = !(0xFF >> (bits % 8));
        Bytes::write(mem, key, bits / 8, 1, last & mask);
    }
}

/// §14.3.10 The exportKey method, behind its arguments: what goes out, as the bytes themselves or as the members of a JsonWebKey.
pub enum Out {
    Bytes(Held),
    Fields(Vec<(&'static str, Said)>),
}

/// A member of a JsonWebKey that goes out.
pub enum Said {
    Text(String),
    Flag(bool),
    Usages(i32),
}

/// Whether a part of a key goes out in this form.
pub fn has_form(format: &str, part: Part, is_rsa: bool) -> Result<(), Refused> {
    let goes = match format {
        "raw" | "raw-public" if !is_rsa => part == Part::Public,
        "spki" => part == Part::Public,
        "pkcs8" => part == Part::Private,
        "jwk" => true,
        _ => {
            let why = "Unsupported export key format for algorithm";
            return refused("NotSupportedError", why);
        }
    };
    if !goes {
        let why = "The key is not of the expected type";
        return refused("InvalidAccessError", why);
    }
    Ok(())
}

/// A part of a key of RSA, as it goes out.
pub fn export_rsa(
    s: &mut Step<'_, '_>,
    format: &str,
    key: Key,
    der: &[u8],
) -> Result<Out, Refused> {
    let part = key.part(s.mem);
    has_form(format, part, true)?;
    let is_private = part == Part::Private;
    if format != "jwk" {
        let bytes = rsa::wrapped(der, is_private);
        return Ok(Out::Bytes(hold(s.mem, &bytes)));
    }
    let hash = key.hash(s.mem).expect("each has a hash");
    let mut members = vec![
        ("alg", Said::Text(rsa_in_jwk(key.algorithm(s.mem), hash))),
        ("ext", Said::Flag(key.is_extractable(s.mem))),
        ("key_ops", Said::Usages(key.usages(s.mem))),
        ("kty", Said::Text("RSA".to_owned())),
    ];
    let names = [(N, "n"), (E, "e")].into_iter().chain(PRIVATE);
    for (number, (_, name)) in rsa::numbers(der, is_private).iter().zip(names) {
        members.push((name, Said::Text(base64::to_url(number))));
    }
    members.sort_by_key(|member| member.0);
    Ok(Out::Fields(members))
}

/// A part of a key on a curve, as it goes out.
pub fn export_part(
    s: &mut Step<'_, '_>,
    format: &str,
    key: Key,
    curve: Curve,
) -> Result<Out, Refused> {
    let part = key.part(s.mem);
    has_form(format, part, false)?;
    let [private, public] = key.parts(s.mem, curve);
    let bytes = match format {
        "spki" => curve.to_spki(&public),
        "pkcs8" => curve.to_pkcs8(&private, &public),
        "jwk" => {
            let (kind, _) = pair_in_jwk(key.algorithm(s.mem), curve);
            let text = |bytes: &[u8]| Said::Text(base64::to_url(bytes));
            let name = || Said::Text(curve.name().to_owned());
            let mut members = vec![("crv", name())];
            if curve == Curve::Ed25519 {
                members.insert(0, ("alg", name()));
            }
            if part == Part::Private {
                members.push(("d", text(&private)));
            }
            members.extend([
                ("ext", Said::Flag(key.is_extractable(s.mem))),
                ("key_ops", Said::Usages(key.usages(s.mem))),
                ("kty", Said::Text(kind.to_owned())),
            ]);
            match curve {
                Curve::X25519 | Curve::Ed25519 => members.push(("x", text(&public))),
                _ => {
                    let (x, y) = public[1..].split_at(curve.size());
                    members.extend([("x", text(x)), ("y", text(y))]);
                }
            }
            return Ok(Out::Fields(members));
        }
        _ => public,
    };
    Ok(Out::Bytes(hold(s.mem, &bytes)))
}

pub fn export(s: &mut Step<'_, '_>, format: &str, key: Key) -> Result<Out, Refused> {
    if let Some(curve) = key.curve(s.mem) {
        return export_part(s, format, key, curve);
    }
    if let Some(der) = key.rsa(s.mem) {
        return export_rsa(s, format, key, &der);
    }
    let bytes = held(key.bytes(s.mem));
    let length = s.mem.get(bytes).length();
    s.work.charge(length.into());
    match format {
        "raw" | "raw-secret" => {
            let copy = Bytes::of(s.mem, length, None);
            Bytes::copy(s.mem, bytes, 0, copy, 0, length);
            Ok(Out::Bytes(copy))
        }
        "jwk" => {
            let name = name_in_jwk(key.algorithm(s.mem), key.hash(s.mem), length);
            let k = base64::to_url(&read(s.mem, bytes, 0, length));
            Ok(Out::Fields(vec![
                ("alg", Said::Text(name)),
                ("ext", Said::Flag(key.is_extractable(s.mem))),
                ("k", Said::Text(k)),
                ("key_ops", Said::Usages(key.usages(s.mem))),
                ("kty", Said::Text("oct".to_owned())),
            ]))
        }
        _ => refused(
            "NotSupportedError",
            "Unsupported export key format for algorithm",
        ),
    }
}

/// Whether a key may be exported, which its algorithm and it say.
pub fn goes_out(mem: &Mem, key: Key) -> Result<(), Refused> {
    let of = key.algorithm(mem);
    if of.derives() {
        let why = unsupported(of.name(), Operation::ExportKey);
        return refused("NotSupportedError", &why);
    }
    if !key.is_extractable(mem) {
        return refused("InvalidAccessError", "key is not extractable");
    }
    Ok(())
}
