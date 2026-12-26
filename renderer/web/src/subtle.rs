//! Web Cryptography API §14 SubtleCrypto interface: the digests.
//!
//! Residual. Not covered: every method but digest(). The next diff builds: CryptoKey, importKey() of raw bytes and sign() with HMAC.
//! Absence shows as: a page finds a method of `crypto.subtle` absent and ends where it calls it.

use crate::given::Given;
use crate::member::{Built, next_type_error, steps, web};
use crate::{encoding, exception};
use crypto::digest::{EvpMd, State};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::bytes::{Bytes, Window};
use renderer_js::machine::{A, Next, OWN, Step};
use renderer_js::object::{Class, Object, ObjectValue, tag};
use renderer_js::property::Key;
use renderer_js::text;

pub const MEMBERS: &[Built] = &[steps("digest", 2, digest)];

/// The names by which a digest is asked for.
const HASHES: [(&str, EvpMd); 4] = [
    ("SHA-1", EvpMd::Sha1),
    ("SHA-256", EvpMd::Sha256),
    ("SHA-384", EvpMd::Sha384),
    ("SHA-512", EvpMd::Sha512),
];

/// The other algorithms that Chrome 159 knows, none of which gives a digest.
const OTHERS: [&str; 20] = [
    "AES-CBC",
    "AES-CTR",
    "AES-GCM",
    "AES-KW",
    "HMAC",
    "RSASSA-PKCS1-v1_5",
    "RSA-OAEP",
    "RSA-PSS",
    "ECDSA",
    "ECDH",
    "HKDF",
    "PBKDF2",
    "Ed25519",
    "X25519",
    "ML-KEM-768",
    "ML-KEM-1024",
    "ML-DSA-44",
    "ML-DSA-65",
    "ML-DSA-87",
    "ChaCha20-Poly1305",
];

/// Where the bytes of a buffer or of a view lie: the buffer's, where they begin, and how many. None of one that was detached.
fn place(mem: &Mem, given: Ref<Object>) -> (Ref<Bytes>, u32, u32) {
    if mem.get(given).is(Class::Buffer) {
        let bytes = Bytes::at(mem, given);
        return (bytes, 0, mem.get(bytes).length());
    }
    let window = Window::of(mem, given);
    let length = window.now(mem).unwrap_or(0) * window.element.size();
    (Bytes::at(mem, window.buffer), window.offset, length)
}

/// `count` bytes from there on, whose count is one of whole words but at the end.
fn read(mem: &Mem, bytes: Ref<Bytes>, from: u32, count: u32) -> Vec<u8> {
    let words = (0..count / 8).flat_map(|i| Bytes::read(mem, bytes, from + i * 8, 8).to_le_bytes());
    let rest = (count / 8 * 8..count).map(|i| Bytes::read(mem, bytes, from + i, 1) as u8);
    words.chain(rest).collect()
}

fn write(mem: &mut Mem, into: Ref<Bytes>, given: &State) {
    for (i, word) in (0..).zip(given.as_chunks().0) {
        Bytes::write(mem, into, i * 8, 8, u64::from_le_bytes(*word));
    }
}

/// The bytes that are hashed at a time, of whole blocks of every hash.
const PIECE: u32 = 4096;

/// §14.3.5 The digest method, behind §18.4.4 Normalizing an algorithm, which reads the name alone. Chrome has the digest before it
/// returns the promise, so nothing of the page runs in between and the bytes are read where they lie.
///
/// Residual. Not covered: a message of which something is unknown, of whose digest only the example is known. The next diff builds: a
/// digest that names the message it is of. Absence shows as: a value that a page sends hashed is not said to come from its source.
fn digest(s: &mut Step<'_, '_>) -> Next {
    /// What the name was read as.
    const NAME: usize = OWN;
    /// The state of the hash, in its bytes; how many bytes were hashed; and which of `HASHES` it is.
    const STATE: usize = OWN + 1;
    const AT: usize = OWN + 2;
    const WHICH: usize = OWN + 3;
    const READ: i32 = 1;
    const NAMED: i32 = 2;
    const HASHED: i32 = 3;
    let store = s.interpreter.store;
    match s.stage() {
        0 => {
            let given = s.given(0);
            if given.as_object().is_some() {
                return s.get(given, Key::Name(store.name("name")), NAME, READ);
            }
            s.set(NAME, given);
            return s.to(NAMED);
        }
        READ => {
            if s.at(NAME) == Value::UNDEFINED {
                return next_type_error(s, "Algorithm: name: Missing or not a string");
            }
            let context = Value::int(web(store).context_of(store, s.mem, s.object(A)));
            let given = [s.at(NAME), Value::int(renderer_idl::TEXT.into()), context];
            return s.run(web(store).convert, given, NAME, NAMED);
        }
        NAMED => {
            let name = text::whole(store, s.mem, s.at(NAME)).to_string();
            let is_it = |of: &str| of.eq_ignore_ascii_case(&name);
            let Some(which) = HASHES.iter().position(|of| is_it(of.0)) else {
                let why = match OTHERS.iter().find(|of| is_it(of)) {
                    Some(name) => format!("{name}: Unsupported operation: digest"),
                    None => "Algorithm: Unrecognized name".to_owned(),
                };
                return exception::next(s, "NotSupportedError", &why);
            };
            let state = Bytes::of(s.mem, 64, None);
            write(s.mem, state, &HASHES[which].1.start());
            s.set(STATE, Value::handle::<{ tag::STATE }, _>(state));
            s.set_number(AT, 0.0);
            s.set(WHICH, Value::int(which as i32));
            return s.to(HASHED);
        }
        _ => {}
    }
    let hash = HASHES[s.at(WHICH).as_int().expect("one of them") as usize].1;
    let kept = s.at(STATE).as_handle::<{ tag::STATE }, Bytes>();
    let kept = kept.expect("the state of a hash");
    let state = read(s.mem, kept, 0, 64);
    let state = state.try_into().expect("as many bytes as a state has");
    let data = s.given(1).as_object().expect("a buffer or a view");
    let (bytes, from, length) = place(s.mem, data);
    let at = s.number(AT) as u32;
    let left = length - at;
    let count = left.min(PIECE) / hash.block_size() as u32 * hash.block_size() as u32;
    let state = hash.blocks(&state, &read(s.mem, bytes, from + at, count));
    s.work.charge(count.into());
    if left > PIECE {
        write(s.mem, kept, &state);
        s.set_number(AT, f64::from(at + count));
        return s.to(HASHED);
    }
    let rest = read(s.mem, bytes, from + at + count, left - count);
    let end = hash.end(&state, &rest, length.into());
    let made = encoding::buffer(s.interpreter, s.mem, &end[..hash.size()]);
    let promise = s.interpreter.new_promise(s.mem);
    let given = [promise, Value::object(made), Value::FALSE, promise];
    s.run_last(web(store).settled, given)
}
