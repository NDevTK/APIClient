//! The work of `subtle`: codes, ciphers and derived keys over the bytes of a page, which can be many, so each is a machine that rests
//! behind a piece and keeps the state that its algorithm has between two blocks.

use crate::member::web;
use crate::subtle::{HASHES, fails};
use crate::subtle_params::{Algorithm, Params};
use crypto::aes::AesKey;
use crypto::aes::gcm::{AesGcm, GCM_MAX_TEXT, GcmState};
use crypto::digest::{EvpMd, State};
use crypto::hmac::{hmac_end, hmac_start};
use crypto::mem::crypto_memcmp;
use renderer_heap::{Mem, Ref, Value};
use renderer_js::builtins;
use renderer_js::bytes::{Bytes, Window};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Next, OWN, Step};
use renderer_js::object::{ObjectValue, tag};

/// Bytes that a script does not reach.
pub type Held = Ref<Bytes>;

pub fn value(of: Held) -> Value {
    Value::handle::<{ tag::STATE }, _>(of)
}

pub fn held(v: Value) -> Held {
    v.as_handle::<{ tag::STATE }, Bytes>().expect("bytes")
}

/// "Getting a copy of the bytes held by" a buffer or a view of one.
pub fn copied(s: &mut Step<'_, '_>, given: Value) -> Value {
    let (from, start, count) = match builtins::buffer::buffer_of(s.mem, given) {
        Some(buffer) => {
            let bytes = Bytes::at(s.mem, buffer);
            (bytes, 0, s.mem.get(bytes).length())
        }
        None => {
            let window = Window::of(s.mem, given.as_object().expect("a buffer or a view"));
            let count = window.now(s.mem).unwrap_or(0) * window.element.size();
            (Bytes::at(s.mem, window.buffer), window.offset, count)
        }
    };
    let copy = Bytes::of(s.mem, count, None);
    Bytes::copy(s.mem, from, start, copy, 0, count);
    s.work.charge(u64::from(count / 8));
    value(copy)
}

/// A new ArrayBuffer over bytes that no one else has.
pub fn buffer_of(interpreter: &Interpreter<'_>, mem: &mut Mem, bytes: Held) -> Value {
    let buffer = interpreter.new_buffer(mem, 0);
    Bytes::put(mem, buffer, bytes);
    Value::object(buffer)
}

/// `count` bytes from there on.
pub fn read(mem: &Mem, bytes: Held, from: u32, count: u32) -> Vec<u8> {
    let words = (0..count / 8).flat_map(|i| Bytes::read(mem, bytes, from + i * 8, 8).to_le_bytes());
    let rest = (count / 8 * 8..count).map(|i| Bytes::read(mem, bytes, from + i, 1) as u8);
    words.chain(rest).collect()
}

pub fn write(mem: &mut Mem, into: Held, at: u32, given: &[u8]) {
    let (words, rest) = given.as_chunks();
    for (i, word) in (0..).zip(words) {
        Bytes::write(mem, into, at + i * 8, 8, u64::from_le_bytes(*word));
    }
    for (i, byte) in (at + words.len() as u32 * 8..).zip(rest) {
        Bytes::write(mem, into, i, 1, u64::from(*byte));
    }
}

fn read_as<const N: usize>(mem: &Mem, bytes: Held, at: u32) -> [u8; N] {
    let read = read(mem, bytes, at, N as u32);
    read.try_into().expect("as many as were asked for")
}

fn length(mem: &Mem, bytes: Held) -> u32 {
    mem.get(bytes).length()
}

fn resize(mem: &mut Mem, bytes: Held, length: u32) {
    Bytes::resize(mem, bytes, length);
    mem.edit(bytes).most = length;
}

/// The bytes that are read at a time, of whole blocks of every hash and cipher.
const PIECE: u32 = 4096;

fn hash_at(place: Value) -> EvpMd {
    HASHES[place.as_int().expect("a place among the hashes") as usize].1
}

/// The digest of the bytes in `A` by the hash whose place is in `B`, or with a key in `C` their code (RFC 2104 HMAC): bytes.
pub fn hashes(s: &mut Step<'_, '_>) -> Next {
    /// Two states: of the message as far as it was read, and with a key that behind the outer block.
    const STATES: usize = OWN;
    const AT: usize = OWN + 1;
    const KEY: usize = OWN + 2;
    const KEYED: i32 = 1;
    const READS: i32 = 2;
    let hash = hash_at(s.at(B));
    let is_keyed = s.at(C) != Value::HOLE;
    match s.stage() {
        0 => {
            let states = Bytes::of(s.mem, 128, None);
            write(s.mem, states, 0, &hash.start());
            s.set(STATES, value(states));
            s.set_number(AT, 0.0);
            let key = s.at(C);
            if is_keyed && length(s.mem, held(key)) > hash.block_size() as u32 {
                let given = [key, s.at(B), Value::HOLE];
                return s.run(web(s.interpreter.store).hashes, given, KEY, KEYED);
            }
            return s.give(KEY, key, KEYED);
        }
        KEYED => {
            if is_keyed {
                let key = held(s.at(KEY));
                let key = read(s.mem, key, 0, length(s.mem, key));
                let states = hmac_start(hash, &key).concat();
                s.work.charge(256);
                let into = held(s.at(STATES));
                write(s.mem, into, 0, &states);
            }
            return s.to(READS);
        }
        _ => {}
    }
    let (message, states) = (held(s.at(A)), held(s.at(STATES)));
    let (at, all) = (s.number(AT) as u32, length(s.mem, message));
    let inner: State = read_as(s.mem, states, 0);
    let block = hash.block_size() as u32;
    let left = all - at;
    let count = left.min(PIECE) / block * block;
    let inner = hash.blocks(&inner, &read(s.mem, message, at, count));
    s.work.charge(u64::from(count.max(block)));
    if left > PIECE {
        write(s.mem, states, 0, &inner);
        s.set_number(AT, f64::from(at + count));
        return s.to(READS);
    }
    let rest = read(s.mem, message, at + count, left - count);
    let sum = match is_keyed {
        true => {
            let outer: State = read_as(s.mem, states, 64);
            hmac_end(hash, &inner, &outer, &rest, all.into())
        }
        false => hash.end(&inner, &rest, all.into()),
    };
    let sum = &sum[..hash.size()];
    let made = Bytes::of(s.mem, sum.len() as u32, None);
    write(s.mem, made, 0, sum);
    Next::Return(value(made))
}

/// Seals the bytes in `A` with the algorithm in `B` and the key in `C`, or opens them where `D` is true. They are changed where they lie
/// and given back.
pub fn ciphers(s: &mut Step<'_, '_>) -> Next {
    let params = Params::of(s.mem, s.at(B));
    match params.algorithm(s.mem) {
        Algorithm::AesCbc => chains(s, params),
        Algorithm::AesCtr => counts(s, params),
        Algorithm::AesGcm => authenticates(s, params),
        Algorithm::AesKw => wraps(s),
        _ => unreachable!("only a cipher seals"),
    }
}

/// The cells of `ciphers`: what is kept between two blocks, and how far the bytes were read.
const KEPT: usize = OWN;
const AT: usize = OWN + 1;

const TOO_SMALL: &str = "The provided data is too small";

fn key_of(s: &Step<'_, '_>) -> Vec<u8> {
    let key = held(s.at(C));
    read(s.mem, key, 0, length(s.mem, key))
}

fn cipher(s: &Step<'_, '_>) -> AesKey {
    AesKey::new(&key_of(s)).expect("an AES key has one of its lengths")
}

/// Begins at the first byte, with these kept.
fn begins(s: &mut Step<'_, '_>, kept: &[u8], then: i32) -> Next {
    let new = Bytes::of(s.mem, kept.len() as u32, None);
    write(s.mem, new, 0, kept);
    s.set(KEPT, value(new));
    s.set_number(AT, 0.0);
    s.to(then)
}

/// Has the next piece of the bytes before `end` changed with the block that is kept. Whether none is left behind it.
fn piece(
    s: &mut Step<'_, '_>,
    end: u32,
    change: impl FnOnce([u8; 16], &mut [u8]) -> [u8; 16],
) -> bool {
    let (data, kept) = (held(s.at(A)), held(s.at(KEPT)));
    let at = s.number(AT) as u32;
    let count = (end - at).min(PIECE);
    let mut part = read(s.mem, data, at, count);
    let block = change(read_as(s.mem, kept, 0), &mut part);
    write(s.mem, data, at, &part);
    write(s.mem, kept, 0, &block);
    s.work.charge(count.into());
    s.set_number(AT, f64::from(at + count));
    at + count == end
}

/// SP 800-38A §6.2 The Cipher Block Chaining Mode, with the padding of RFC 5652 §6.3.
fn chains(s: &mut Step<'_, '_>, params: Params) -> Next {
    let (data, opens) = (held(s.at(A)), s.at(D) == Value::TRUE);
    let all = length(s.mem, data);
    if s.stage() == 0 {
        let first = held(params.at(s.mem, 0));
        if length(s.mem, first) != 16 {
            let why = "The \"iv\" has an unexpected length -- must be 16 bytes";
            return fails(s, "OperationError", why);
        }
        if opens && (all == 0 || !all.is_multiple_of(16)) {
            return fails(s, "OperationError", "");
        }
        if !opens {
            let more = 16 - all % 16;
            resize(s.mem, data, all + more);
            write(s.mem, data, all, &[more as u8].repeat(more as usize));
        }
        let first = read(s.mem, first, 0, 16);
        return begins(s, &first, 1);
    }
    let aes = cipher(s);
    let is_done = piece(s, all, |before, part| match opens {
        true => aes.cbc_decrypt(&before, part.as_chunks_mut().0),
        false => aes.cbc_encrypt(&before, part.as_chunks_mut().0),
    });
    if !is_done {
        return s.to(1);
    }
    if opens {
        let last: [u8; 16] = read_as(s.mem, data, all - 16);
        let more = usize::from(last[15]);
        if !(1..=16).contains(&more) || last[16 - more..].iter().any(|of| usize::from(*of) != more)
        {
            return fails(s, "OperationError", "");
        }
        resize(s.mem, data, all - more as u32);
    }
    Next::Return(value(data))
}

/// SP 800-38A §6.5 The Counter Mode.
fn counts(s: &mut Step<'_, '_>, params: Params) -> Next {
    let data = held(s.at(A));
    let all = length(s.mem, data);
    let bits = params.number(s.mem, 1).expect("a length") as u32;
    if s.stage() == 0 {
        let first = held(params.at(s.mem, 0));
        if length(s.mem, first) != 16 {
            let why = "The \"counter\" has an unexpected length -- must be 16 bytes";
            return fails(s, "OperationError", why);
        }
        if !(1..=128).contains(&bits) {
            let why = "The \"length\" member must be >= 1 and <= 128";
            return fails(s, "OperationError", why);
        }
        if bits < 32 && all.div_ceil(16) > 1 << bits {
            let why = "The input is too large for the counter length.";
            return fails(s, "DataError", why);
        }
        let first = read(s.mem, first, 0, 16);
        return begins(s, &first, 1);
    }
    let aes = cipher(s);
    let is_done = piece(s, all, |counter, part| {
        let (blocks, rest) = part.as_chunks_mut();
        let counter = aes.ctr_encrypt_blocks(&counter, bits, blocks);
        // What is behind the last whole block has the first bytes of the next.
        let mut last = [[0; 16]];
        last[0][..rest.len()].copy_from_slice(rest);
        aes.ctr_encrypt_blocks(&counter, bits, &mut last);
        rest.copy_from_slice(&last[0][..rest.len()]);
        counter
    });
    match is_done {
        true => Next::Return(value(data)),
        false => s.to(1),
    }
}

/// Where a message of the Galois/Counter Mode is, as it is kept: its parts one behind another.
fn kept_gcm(state: &GcmState) -> Vec<u8> {
    let lengths = [state.ad_len, state.text_len].map(u64::to_be_bytes);
    [
        &state.first[..],
        &state.counter,
        &state.sum,
        &lengths[0],
        &lengths[1],
    ]
    .concat()
}

const GCM: u32 = 64;

fn gcm_of(mem: &Mem, kept: Held) -> GcmState {
    let length = |at| u64::from_be_bytes(read_as(mem, kept, at));
    GcmState {
        first: read_as(mem, kept, 0),
        counter: read_as(mem, kept, 16),
        sum: read_as(mem, kept, 32),
        ad_len: length(48),
        text_len: length(56),
    }
}

/// SP 800-38D §7.1 and §7.2: the Galois/Counter Mode. What is kept is where the message is, and behind that the tag that it came with.
fn authenticates(s: &mut Step<'_, '_>, params: Params) -> Next {
    /// The sum goes over a long `iv`, then over the additional data, and then over the message.
    const VECTOR: i32 = 1;
    const MORE: i32 = 2;
    const MESSAGE: i32 = 3;
    let (data, opens) = (held(s.at(A)), s.at(D) == Value::TRUE);
    let all = length(s.mem, data);
    let vector = held(params.at(s.mem, 0));
    let tag = params.number(s.mem, 2).unwrap_or(128.0) as u32;
    let stage = s.stage();
    if stage == 0 {
        if !matches!(tag, 32 | 64 | 96 | 104 | 112 | 120 | 128) {
            let why = "The tag length is invalid: Must be 32, 64, 96, 104, 112, 120, or 128 bits";
            return fails(s, "OperationError", why);
        }
        if opens && all < tag / 8 {
            return fails(s, "OperationError", TOO_SMALL);
        }
        if length(s.mem, vector) == 0 {
            return fails(s, "OperationError", "");
        }
        debug_assert!(u64::from(all) <= GCM_MAX_TEXT, "a buffer has fewer bytes");
        let mut kept = vec![0; GCM as usize + 16];
        if opens {
            let came = read(s.mem, data, all - tag / 8, tag / 8);
            kept[GCM as usize..][..came.len()].copy_from_slice(&came);
            resize(s.mem, data, all - tag / 8);
        }
        return begins(s, &kept, VECTOR);
    }
    let key = AesGcm::new(&key_of(s)).expect("an AES key has one of its lengths");
    let kept = held(s.at(KEPT));
    let mut state = gcm_of(s.mem, kept);
    let at = s.number(AT) as u32;
    let part_of = |s: &mut Step<'_, '_>, of: Held| {
        let whole = length(s.mem, of);
        let count = (whole - at).min(PIECE);
        s.work.charge(count.max(16).into());
        s.set_number(AT, f64::from(at + count));
        (read(s.mem, of, at, count), at + count == whole)
    };
    let mut then = stage;
    match stage {
        VECTOR if length(s.mem, vector) == 12 => {
            let nonce = all_of(s.mem, vector);
            (state, then) = (key.start(&key.first_counter(&nonce)), MORE);
        }
        VECTOR => {
            let (part, is_done) = part_of(s, vector);
            state.sum = key.ghash(&state.sum, &part);
            if is_done {
                let bits = u128::from(length(s.mem, vector)) * 8;
                let first = key.ghash(&state.sum, &bits.to_be_bytes());
                (state, then) = (key.start(&first), MORE);
            }
        }
        MORE => {
            let more = params.at(s.mem, 1).as_handle::<{ tag::STATE }, Bytes>();
            let (part, is_done) = more.map_or((Vec::new(), true), |of| part_of(s, of));
            key.aad(&mut state, &part);
            if is_done {
                then = MESSAGE;
            }
        }
        _ => {
            let (mut part, is_done) = part_of(s, data);
            match opens {
                true => key.decrypt(&mut state, &mut part),
                false => key.encrypt(&mut state, &mut part),
            }
            write(s.mem, data, at, &part);
            if is_done {
                let made = key.tag(&state);
                return tagged(s, &made[..tag as usize / 8], opens);
            }
        }
    }
    if then != stage {
        s.set_number(AT, 0.0);
    }
    write(s.mem, kept, 0, &kept_gcm(&state));
    s.to(then)
}

/// The message with its tag, or the text of one whose tag this is.
fn tagged(s: &mut Step<'_, '_>, tag: &[u8], opens: bool) -> Next {
    let (data, kept) = (held(s.at(A)), held(s.at(KEPT)));
    let (all, count) = (length(s.mem, data), tag.len() as u32);
    if opens {
        let came = read(s.mem, kept, GCM, count);
        if crypto_memcmp(&came, tag) != 0 {
            return fails(s, "OperationError", "");
        }
    } else {
        resize(s.mem, data, all + count);
        write(s.mem, data, all, tag);
    }
    Next::Return(value(data))
}

/// RFC 3394 §2.2.3.1 Default Initial Value.
const WRAPPED: u64 = 0xA6A6_A6A6_A6A6_A6A6;

/// §2.2.1 Key Wrap: a step, counted from 1, with the first eight bytes and those of the part that it is about.
fn wrapped(aes: &AesKey, first: u64, part: u64, step: u64) -> (u64, u64) {
    let mut both = (u128::from(first) << 64 | u128::from(part)).to_be_bytes();
    aes.encrypt(&mut both);
    let both = u128::from_be_bytes(both);
    ((both >> 64) as u64 ^ step, both as u64)
}

/// §2.2.2 Key Unwrap: the same back.
fn unwrapped(aes: &AesKey, first: u64, part: u64, step: u64) -> (u64, u64) {
    let mut both = (u128::from(first ^ step) << 64 | u128::from(part)).to_be_bytes();
    aes.decrypt(&mut both);
    let both = u128::from_be_bytes(both);
    ((both >> 64) as u64, both as u64)
}

/// RFC 3394 §2.2 Algorithms, whose first eight bytes are kept.
fn wraps(s: &mut Step<'_, '_>) -> Next {
    const STEPS: u64 = PIECE as u64 / 16;
    let (data, opens) = (held(s.at(A)), s.at(D) == Value::TRUE);
    let all = length(s.mem, data);
    if s.stage() == 0 {
        if all < if opens { 24 } else { 16 } {
            return fails(s, "OperationError", TOO_SMALL);
        }
        if !all.is_multiple_of(8) {
            let why = "The AES-KW input data length is invalid: not a multiple of 8 bytes";
            return fails(s, "DataError", why);
        }
        let mut first = WRAPPED.to_be_bytes();
        if opens {
            first = read_as(s.mem, data, 0);
            Bytes::copy(s.mem, data, 8, data, 0, all - 8);
            resize(s.mem, data, all - 8);
        }
        return begins(s, &first, 1);
    }
    let (aes, kept) = (cipher(s), held(s.at(KEPT)));
    let parts = u64::from(all / 8);
    let done = s.number(AT) as u64;
    let end = (done + STEPS).min(6 * parts);
    let mut first = u64::from_be_bytes(read_as(s.mem, kept, 0));
    for i in done..end {
        // The steps are counted from 1, and an unwrap goes from the last.
        let step = if opens { 6 * parts - i } else { i + 1 };
        let at = ((step - 1) % parts) as u32 * 8;
        let part = u64::from_be_bytes(read_as(s.mem, data, at));
        let (new, part) = match opens {
            true => unwrapped(&aes, first, part, step),
            false => wrapped(&aes, first, part, step),
        };
        first = new;
        write(s.mem, data, at, &part.to_be_bytes());
    }
    s.work.charge((end - done) * 16);
    if end < 6 * parts {
        write(s.mem, kept, 0, &first.to_be_bytes());
        s.set_number(AT, end as f64);
        return s.to(1);
    }
    if opens {
        if first != WRAPPED {
            return fails(s, "OperationError", "");
        }
    } else {
        resize(s.mem, data, all + 8);
        Bytes::copy(s.mem, data, 0, data, 8, all);
        write(s.mem, data, 0, &first.to_be_bytes());
    }
    Next::Return(value(data))
}

/// Derives as many bits as `C` says from the key in `B` by the algorithm in `A`: bytes.
pub fn derives(s: &mut Step<'_, '_>) -> Next {
    let params = Params::of(s.mem, s.at(A));
    let of = params.algorithm(s.mem);
    if s.stage() == 0 {
        let Some(bits) = s.at(C).as_number() else {
            let name = of.name();
            let why = format!("No length was specified for the {name} Derive Bits operation.");
            return fails(s, "OperationError", &why);
        };
        if bits % 8.0 != 0.0 {
            let why = match of {
                Algorithm::Hkdf => "The length provided for HKDF is not a multiple of 8 bits.",
                _ => "Length for PBKDF2 key derivation must be a multiple of 8 bits.",
            };
            return fails(s, "OperationError", why);
        }
        let made = Bytes::of(s.mem, (bits / 8.0) as u32, None);
        s.set(MADE, value(made));
        s.set_number(BLOCKS, 0.0);
    }
    match of {
        Algorithm::Hkdf => expands(s, params),
        _ => stretches(s, params),
    }
}

/// The cells of `derives`: the bytes that are made, how many blocks of them are, and the key as it is used.
const MADE: usize = OWN;
const BLOCKS: usize = OWN + 1;
const KEY: usize = OWN + 2;
const LAST: usize = OWN + 3;

/// Has a code of these bytes, one behind another, made into a cell.
fn code_of(s: &mut Step<'_, '_>, hash: Value, key: Value, parts: [&[u8]; 3], then: i32) -> Next {
    let message = parts.concat();
    s.work.charge(message.len() as u64 / 8);
    let bytes = Bytes::of(s.mem, message.len() as u32, None);
    write(s.mem, bytes, 0, &message);
    let given = [value(bytes), hash, key];
    s.run(web(s.interpreter.store).hashes, given, LAST, then)
}

pub fn all_of(mem: &Mem, bytes: Held) -> Vec<u8> {
    read(mem, bytes, 0, length(mem, bytes))
}

/// These bytes, held.
pub fn hold(mem: &mut Mem, given: &[u8]) -> Held {
    let made = Bytes::of(mem, given.len() as u32, None);
    write(mem, made, 0, given);
    made
}

/// The block that `sum` is becomes the next of those that are made. Whether more are to be.
fn adds(s: &mut Step<'_, '_>, sum: &[u8]) -> bool {
    let made = held(s.at(MADE));
    let (blocks, all) = (s.number(BLOCKS) as u32, length(s.mem, made));
    let at = blocks * sum.len() as u32;
    let count = (all - at).min(sum.len() as u32);
    write(s.mem, made, at, &sum[..count as usize]);
    s.set_number(BLOCKS, f64::from(blocks + 1));
    at + count < all
}

/// RFC 5869 §2 HKDF.
fn expands(s: &mut Step<'_, '_>, params: Params) -> Next {
    const EXTRACTED: i32 = 1;
    const EXPANDED: i32 = 2;
    let hash = params.at(s.mem, 0);
    let made = held(s.at(MADE));
    match s.stage() {
        0 => {
            if length(s.mem, made) > 255 * hash_at(hash).size() as u32 {
                let why = "The length provided for HKDF is too large.";
                return fails(s, "OperationError", why);
            }
            if length(s.mem, made) == 0 {
                return Next::Return(value(made));
            }
            let given = [s.at(B), hash, params.at(s.mem, 1)];
            return s.run(web(s.interpreter.store).hashes, given, KEY, EXTRACTED);
        }
        EXTRACTED => {}
        _ => {
            let last = all_of(s.mem, held(s.at(LAST)));
            if !adds(s, &last) {
                return Next::Return(value(made));
            }
        }
    }
    let number = s.number(BLOCKS) as u8;
    let last = match number {
        0 => Vec::new(),
        _ => all_of(s.mem, held(s.at(LAST))),
    };
    let info = all_of(s.mem, held(params.at(s.mem, 2)));
    let key = s.at(KEY);
    code_of(s, hash, key, [&last, &info, &[number + 1]], EXPANDED)
}

/// RFC 8018 §5.2 PBKDF2.
fn stretches(s: &mut Step<'_, '_>, params: Params) -> Next {
    /// The rounds that are left of a block, and its states: the two of the key, what the last round gave, and the sum.
    const LEFT: usize = OWN + 4;
    const STATES: usize = OWN + 5;
    const KEYED: i32 = 1;
    const BLOCK: i32 = 2;
    const FIRST: i32 = 3;
    const ROUNDS: i32 = 4;
    /// The rounds that are done at a time.
    const MANY: f64 = 32.0;
    let place = params.at(s.mem, 2);
    let hash = hash_at(place);
    let made = held(s.at(MADE));
    let rounds = params.number(s.mem, 1).expect("the iterations");
    match s.stage() {
        0 => {
            if rounds == 0.0 {
                return fails(s, "OperationError", "PBKDF2 requires iterations > 0");
            }
            if length(s.mem, made) == 0 {
                return Next::Return(value(made));
            }
            let states = Bytes::of(s.mem, 256, None);
            s.set(STATES, value(states));
            // A long key is hashed by each code, so it is once for all.
            let key = s.at(B);
            if length(s.mem, held(key)) <= hash.block_size() as u32 {
                return s.give(KEY, key, KEYED);
            }
            let given = [key, place, Value::HOLE];
            return s.run(web(s.interpreter.store).hashes, given, KEY, KEYED);
        }
        KEYED => {
            let states = hmac_start(hash, &all_of(s.mem, held(s.at(KEY)))).concat();
            let into = held(s.at(STATES));
            write(s.mem, into, 0, &states);
            return s.to(BLOCK);
        }
        BLOCK => {
            let salt = all_of(s.mem, held(params.at(s.mem, 0)));
            let number = (s.number(BLOCKS) as u32 + 1).to_be_bytes();
            let key = s.at(KEY);
            return code_of(s, place, key, [&salt, &number, &[]], FIRST);
        }
        FIRST => {
            let (first, into) = (all_of(s.mem, held(s.at(LAST))), held(s.at(STATES)));
            write(s.mem, into, 128, &first);
            write(s.mem, into, 192, &first);
            s.set_number(LEFT, rounds - 1.0);
            return s.to(ROUNDS);
        }
        _ => {}
    }
    let (states, size) = (held(s.at(STATES)), hash.size() as u32);
    let keyed: [State; 2] = [read_as(s.mem, states, 0), read_as(s.mem, states, 64)];
    let mut last = read(s.mem, states, 128, size);
    let mut sum = read(s.mem, states, 192, size);
    let now = s.number(LEFT).min(MANY);
    for _ in 0..now as u32 {
        let code = hmac_end(hash, &keyed[0], &keyed[1], &last, size.into());
        last.copy_from_slice(&code[..size as usize]);
        sum.iter_mut().zip(&last).for_each(|(sum, of)| *sum ^= of);
    }
    s.work.charge(now as u64 * 2 * hash.block_size() as u64);
    let left = s.number(LEFT) - now;
    if left > 0.0 {
        write(s.mem, states, 128, &last);
        write(s.mem, states, 192, &sum);
        s.set_number(LEFT, left);
        return s.to(ROUNDS);
    }
    match adds(s, &sum) {
        true => s.to(BLOCK),
        false => Next::Return(value(made)),
    }
}
