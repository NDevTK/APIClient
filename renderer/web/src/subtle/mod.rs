//! Web Cryptography API §13 CryptoKey interface and §14 SubtleCrypto interface.
//!
//! Chrome has each result before it returns the promise, so nothing of the page runs between the read of the algorithm and the end. An
//! error of the arguments names the method, and one of the operation does not.
//!
//! Residual. Not covered: a message of which something is unknown, of whose result only the example is known. The next diff builds: a
//! digest and a code that name the message they are of. Absence shows as: a value that a page sends hashed or signed is not said to come
//! from its source.

mod curves;
mod derives;
mod forms;
mod jwk;
pub mod key;
mod makes;
mod params;
mod rsa;
mod signs;
mod work;

use crate::exception;
use crate::given::Given;
use crate::member::{Built, next_type_error, steps, web};
use crypto::digest::EvpMd;
use derives::{derive_key, derived};
use forms::{Out, Said, Source, Wanted, export, goes_out, import};
use key::{DECRYPT, DERIVE_BITS, ENCRYPT, Key, UNWRAP, WRAP, list, names_of, plain, usages};
use makes::generate_key;
use params::{Operation, Params};
use renderer_heap::Value;
use renderer_js::builtins::Call;
use renderer_js::machine::{A, Machine, Next, OWN, Step};
use renderer_js::object::ObjectValue;
use renderer_js::text;
use signs::{sign, verify};
use work::{buffer_of, copied, held, hold, read, value};

pub use key::{KEY, same_key};
pub use params::normalize;
pub use rsa::{powers, primes, seals};
pub use work::{ciphers, derives as stretches, hashes};

/// The hashes by their names.
pub const HASHES: [(&str, EvpMd); 4] = [
    ("SHA-1", EvpMd::Sha1),
    ("SHA-256", EvpMd::Sha256),
    ("SHA-384", EvpMd::Sha384),
    ("SHA-512", EvpMd::Sha512),
];

/// The hash that a script means, and its place.
pub fn hash_named(name: &str) -> Option<(&'static str, usize)> {
    let place = HASHES.iter().position(|of| of.0.eq_ignore_ascii_case(name));
    place.map(|place| (HASHES[place].0, place))
}

/// Why an operation ends: the error's name and its message.
pub struct Refused(pub &'static str, pub String);

fn refused<T>(name: &'static str, why: &str) -> Result<T, Refused> {
    Err(Refused(name, why.to_owned()))
}

/// An error of an operation, whose message does not name the method.
pub fn fails(s: &mut Step<'_, '_>, name: &str, why: &str) -> Next {
    if name == "TypeError" {
        return s.type_error(why);
    }
    Next::Throw(Value::object(exception::object(
        s.interpreter,
        s.mem,
        name,
        why,
    )))
}

fn ends(s: &mut Step<'_, '_>, why: Refused) -> Next {
    fails(s, why.0, &why.1)
}

fn context(s: &Step<'_, '_>) -> Value {
    let store = s.interpreter.store;
    Value::int(web(store).context_of(store, s.mem, s.object(A)))
}

/// §18.4.4 Normalizing an algorithm.
fn normalized(s: &mut Step<'_, '_>, given: Value, to: Operation, into: usize, then: i32) -> Next {
    let given = [given, Value::int(to as i32), context(s)];
    s.run(web(s.interpreter.store).normalize, given, into, then)
}

/// A promise of the value, which it has.
fn promised(s: &mut Step<'_, '_>, value: Value) -> Next {
    let promise = s.interpreter.new_promise(s.mem);
    let given = [promise, value, Value::FALSE, promise];
    s.run_last(web(s.interpreter.store).settled, given)
}

fn promised_key(s: &mut Step<'_, '_>, key: Result<Key, Refused>) -> Next {
    match key {
        Ok(key) => {
            let made = key.object(s.interpreter, s.mem);
            promised(s, made)
        }
        Err(why) => ends(s, why),
    }
}

/// A promise of a buffer of the bytes in a cell.
fn promised_bytes(s: &mut Step<'_, '_>, cell: usize) -> Next {
    let made = buffer_of(s.interpreter, s.mem, held(s.at(cell)));
    promised(s, made)
}

fn format(s: &Step<'_, '_>) -> String {
    text::whole(s.interpreter.store, s.mem, s.given(0)).to_string()
}

/// The cells that the methods have alike: what they were given, copied, then the algorithms as they were normalized, and what was made.
const DATA: usize = OWN;
const PARAMS: usize = OWN + 1;
const MADE: usize = OWN + 2;
const IMPORTS: usize = OWN + 3;

pub const MEMBERS: &[Built] = &[
    steps("digest", 3, digest),
    steps("encrypt", 3, |s| seal(s, Operation::Encrypt, ENCRYPT)),
    steps("decrypt", 3, |s| seal(s, Operation::Decrypt, DECRYPT)),
    steps("sign", 3, sign),
    steps("verify", 4, verify),
    steps("generateKey", 3, generate_key),
    steps("importKey", 3, import_key),
    steps("exportKey", 0, export_key),
    steps("deriveBits", 3, |s| match s.stage() {
        0 => normalized(s, s.given(0), Operation::DeriveBits, PARAMS, 1),
        1 => {
            let bits = match s.given(2) {
                Value::HOLE => Value::NULL,
                bits => bits,
            };
            derived(s, bits, DERIVE_BITS, 2)
        }
        _ => promised_bytes(s, MADE),
    }),
    steps("deriveKey", 4, derive_key),
    steps("wrapKey", 3, wrap),
    steps("unwrapKey", 5, unwrap),
];

/// §14.3.5 The digest method.
fn digest(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            let data = copied(s, s.given(1));
            s.set(DATA, data);
            normalized(s, s.given(0), Operation::Digest, PARAMS, 1)
        }
        1 => {
            let given = [s.at(DATA), s.at(PARAMS), Value::HOLE];
            s.run(web(s.interpreter.store).hashes, given, MADE, 2)
        }
        _ => promised_bytes(s, MADE),
    }
}

/// §14.3.1 The encrypt method and §14.3.2 The decrypt method.
fn seal(s: &mut Step<'_, '_>, operation: Operation, usage: i32) -> Next {
    match s.stage() {
        0 => {
            let data = copied(s, s.given(2));
            s.set(DATA, data);
            normalized(s, s.given(0), operation, PARAMS, 1)
        }
        1 => {
            let key = Key::of(s.mem, s.given(1));
            sealed(s, key, usage, 2)
        }
        _ => promised_bytes(s, MADE),
    }
}

/// Has the bytes of `DATA` sealed or opened by the algorithm of `PARAMS` into `MADE`.
fn sealed(s: &mut Step<'_, '_>, key: Key, usage: i32, then: i32) -> Next {
    let of = Params::of(s.mem, s.at(PARAMS)).algorithm(s.mem);
    if let Err(why) = key.serves(s.mem, of, usage) {
        return ends(s, why);
    }
    let opens = Value::boolean(usage & (DECRYPT | UNWRAP) != 0);
    let (data, params, bytes) = (s.at(DATA), s.at(PARAMS), key.bytes(s.mem));
    if let Some(hash) = key.hash(s.mem) {
        let hash = Value::int(hash as i32);
        let given = [data, params, bytes, opens, hash];
        return s.run(web(s.interpreter.store).seals, given, MADE, then);
    }
    let given = [data, params, bytes, opens];
    s.run(web(s.interpreter.store).ciphers, given, MADE, then)
}

fn import_key(s: &mut Step<'_, '_>) -> Next {
    let format = format(s);
    if s.stage() == 0 {
        // A JsonWebKey was converted to its members.
        let is_bytes = s.given(1).as_object().is_some();
        if format == "jwk" && is_bytes {
            return next_type_error(s, "Key data must be an object for JWK import");
        }
        if format != "jwk" && !is_bytes {
            return next_type_error(s, "Key data must be a BufferSource for non-JWK formats");
        }
        let data = match is_bytes {
            true => copied(s, s.given(1)),
            false => s.given(1),
        };
        s.set(DATA, data);
        return normalized(s, s.given(2), Operation::ImportKey, PARAMS, 1);
    }
    let from = match format.as_str() {
        "jwk" => Source::Fields(*s.mem.get(s.row(DATA)).cells),
        _ => Source::Bytes(held(s.at(DATA))),
    };
    let wanted = Wanted {
        of: Params::of(s.mem, s.at(PARAMS)),
        usages: usages(s, s.given(4)),
        is_extractable: s.given(3) == Value::TRUE,
    };
    let key = import(s, &format, from, wanted);
    promised_key(s, key)
}

fn export_key(s: &mut Step<'_, '_>) -> Next {
    let key = Key::of(s.mem, s.given(1));
    if let Err(why) = goes_out(s.mem, key) {
        return exception::next(s, why.0, &why.1);
    }
    let format = format(s);
    let made = match export(s, &format, key) {
        Err(why) => return ends(s, why),
        Ok(Out::Bytes(bytes)) => buffer_of(s.interpreter, s.mem, bytes),
        Ok(Out::Fields(members)) => {
            let call = &mut call_of(s);
            let mut made = Vec::new();
            for (name, said) in members {
                made.push(match said {
                    Said::Text(of) => (name, text::of_str(call.mem, &of)),
                    Said::Flag(is) => (name, Value::boolean(is)),
                    Said::Usages(all) => (name, list(call, all)),
                });
            }
            plain(call, &made)
        }
    };
    promised(s, made)
}

/// What the functions that make objects are called with.
fn call_of<'a, 'r>(s: &'a mut Step<'_, 'r>) -> Call<'a, 'r> {
    Call {
        callee: s.object(A),
        interpreter: s.interpreter,
        mem: s.mem,
        this: Value::UNDEFINED,
        arguments: &[],
        new_target: Value::UNDEFINED,
        with: Value::HOLE,
    }
}

/// §14.3.11 The wrapKey method.
fn wrap(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => normalized(s, s.given(3), Operation::WrapKey, PARAMS, 1),
        1 => {
            let (key, by) = (Key::of(s.mem, s.given(1)), Key::of(s.mem, s.given(2)));
            let of = Params::of(s.mem, s.at(PARAMS)).algorithm(s.mem);
            if let Err(why) = by.serves(s.mem, of, WRAP) {
                return ends(s, why);
            }
            if let Err(why) = goes_out(s.mem, key) {
                return ends(s, why);
            }
            let format = format(s);
            let bytes = match export(s, &format, key) {
                Err(why) => return ends(s, why),
                Ok(Out::Bytes(bytes)) => bytes,
                Ok(Out::Fields(members)) => {
                    let quoted = |of: &str| format!("\"{of}\"");
                    let said = |said| match said {
                        Said::Text(of) => quoted(&of),
                        Said::Flag(is) => is.to_string(),
                        Said::Usages(all) => {
                            let all: Vec<String> = names_of(all).map(quoted).collect();
                            format!("[{}]", all.join(","))
                        }
                    };
                    let members = members.into_iter();
                    let members = members.map(|(name, of)| format!("\"{name}\":{}", said(of)));
                    let text = members.collect::<Vec<_>>().join(",");
                    hold(s.mem, format!("{{{text}}}").as_bytes())
                }
            };
            s.set(DATA, value(bytes));
            sealed(s, by, WRAP, 2)
        }
        _ => promised_bytes(s, MADE),
    }
}

/// §14.3.12 The unwrapKey method.
fn unwrap(s: &mut Step<'_, '_>) -> Next {
    /// The members of the JsonWebKey that was in it.
    const FIELDS: usize = OWN + 4;
    const PARSED: i32 = 4;
    const READ: i32 = 5;
    const WRONG: i32 = 6;
    match s.stage() {
        0 => {
            let data = copied(s, s.given(1));
            s.set(DATA, data);
            return normalized(s, s.given(3), Operation::UnwrapKey, PARAMS, 1);
        }
        1 => return normalized(s, s.given(4), Operation::ImportKey, IMPORTS, 2),
        2 => {
            let key = Key::of(s.mem, s.given(2));
            return sealed(s, key, UNWRAP, 3);
        }
        3 if format(s) == "jwk" => {
            let bytes = held(s.at(MADE));
            let length = s.mem.get(bytes).length();
            s.work.charge(length.into());
            let text = read(s.mem, bytes, 0, length);
            let text = text::of_str(s.mem, &String::from_utf8_lossy(&text));
            s.catch_at(WRONG);
            return s.run(Machine::ReadJson, [text], FIELDS, PARSED);
        }
        PARSED if s.at(FIELDS).as_object().is_some() => {
            s.catch_no_more();
            let to = Value::int(renderer_idl::JSON_WEB_KEY.into());
            let given = [s.at(FIELDS), to, context(s)];
            return s.run(web(s.interpreter.store).convert, given, FIELDS, READ);
        }
        PARSED | WRONG => {
            let why = "JWK input could not be parsed to a JSON dictionary";
            return fails(s, "DataError", why);
        }
        _ => {}
    }
    let from = match s.stage() {
        READ => Source::Fields(*s.mem.get(s.row(FIELDS)).cells),
        _ => Source::Bytes(held(s.at(MADE))),
    };
    let wanted = Wanted {
        of: Params::of(s.mem, s.at(IMPORTS)),
        usages: usages(s, s.given(6)),
        is_extractable: s.given(5) == Value::TRUE,
    };
    let format = format(s);
    let key = import(s, &format, from, wanted);
    promised_key(s, key)
}
