//! ECMAScript §23.3 Uint8Array Objects: base64 and hexadecimal digits.

use crate::builtins::typed_array::typed;
use crate::builtins::{Native, steps};
use crate::bytes::{Element, Window};
use crate::machine::native::{A, B, OWN, THIS};
use crate::machine::{Next, Step};
use crate::need;
use crate::object::ObjectValue;
use crate::operate;
use crate::property::Key;
use crate::realm::Intrinsic::*;
use crate::store::{Name, PLAIN};
use crate::text;
use renderer_heap::Value;

const OF: crate::realm::Intrinsic = Uint8ArrayConstructor;
const HERE: crate::realm::Intrinsic = Uint8ArrayPrototype;

pub const NATIVES: &[Native] = &[
    steps(OF, "fromBase64", 1, 2, |s| {
        let v = need!(input(s));
        let (url, last) = need!(options(s));
        let read = decode(&v, url, last, usize::MAX);
        made(s, read)
    }),
    steps(OF, "fromHex", 1, 0, |s| {
        let v = need!(input(s));
        let read = from_hex(&v, usize::MAX);
        made(s, read)
    }),
    steps(HERE, "toBase64", 0, 2, to_base64),
    steps(HERE, "setFromBase64", 1, 2, |s| {
        need!(own(s, "setFromBase64"));
        let v = need!(input(s));
        let (url, last) = need!(options(s));
        let room = need!(length(s));
        let read = decode(&v, url, last, room);
        written(s, read)
    }),
    steps(HERE, "toHex", 0, 0, |s| {
        let window = need!(own(s, "toHex"));
        let length = need!(length(s)) as u32;
        let mut out = String::with_capacity(length as usize * 2);
        for i in 0..length {
            let byte = window.read(s.mem, i).as_int().expect("a byte");
            out += &format!("{byte:02x}");
        }
        s.work.charge(u64::from(length));
        Next::Return(text::of_str(s.mem, &out))
    }),
    steps(HERE, "setFromHex", 1, 0, |s| {
        need!(own(s, "setFromHex"));
        let v = need!(input(s));
        let room = need!(length(s));
        let read = from_hex(&v, room);
        written(s, read)
    }),
];

/// What becomes of the characters behind the last four.
#[derive(Clone, Copy, PartialEq)]
enum Last {
    Loose,
    Strict,
    StopBefore,
}

const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const NOT_ONE: &str = "Found a character that cannot be part of a valid base64 string.";
const ONE_LEFT: &str =
    "The base64 input terminates with a single character, excluding padding (=).";
const BITS_LEFT: &str = "The base64 input terminates with non-zero padding bits.";
const NOT_HEX: &str = "Input string must contain hex characters in even length";

/// How much of a text was read, its bytes, and why it went no further.
struct Read {
    read: usize,
    bytes: Vec<u8>,
    wrong: Option<&'static str>,
}

fn input(s: &mut Step<'_, '_>) -> Result<Vec<u16>, Next> {
    let v = s.at(A);
    if !text::is_text(v) {
        return Err(s.type_error("input argument must be a string"));
    }
    Ok(text::units(s.interpreter.store, s.mem, v))
}

fn own(s: &mut Step<'_, '_>, name: &str) -> Result<Window, Next> {
    let Some(r) = typed(s.mem, s.frame[THIS]) else {
        return Err(s.type_error("this is not a typed array."));
    };
    let window = Window::of(s.mem, r);
    if window.element == Element::Uint8 {
        return Ok(window);
    }
    let other = window.element.name();
    Err(s.type_error(&format!(
        "Method Uint8Array.prototype.{name} called on incompatible receiver [object {other}]"
    )))
}

fn length(s: &mut Step<'_, '_>) -> Result<usize, Next> {
    let (_, length) = super::typed_array::validate(s, s.frame[THIS])?;
    Ok(length as usize)
}

/// Reads the options in the cell of the second argument, a stage for each: the alphabet, and what becomes of the last chunk.
fn options(s: &mut Step<'_, '_>) -> Result<(bool, Last), Next> {
    const ALPHABET: usize = OWN;
    const LAST: usize = OWN + 1;
    let of = s.at(B);
    if of == Value::UNDEFINED {
        return Ok((false, Last::Loose));
    }
    if of.as_object().is_none() {
        return Err(s.type_error("invalid_argument"));
    }
    if s.stage() == 0 {
        return Err(s.get_name(of, Name::ALPHABET, ALPHABET, 1));
    }
    let url = alphabet(s, ALPHABET)?;
    if s.stage() == 1 {
        return Err(s.get_name(of, Name::LAST_CHUNK_HANDLING, LAST, 2));
    }
    let given = s.at(LAST);
    let last = [
        ("loose", Last::Loose),
        ("strict", Last::Strict),
        ("stop-before-partial", Last::StopBefore),
    ];
    if given == Value::UNDEFINED {
        return Ok((url, Last::Loose));
    }
    let shown = s.show(given);
    let last = last.into_iter().find(|(name, _)| *name == shown);
    match last.filter(|_| text::is_text(given)) {
        Some((_, last)) => Ok((url, last)),
        None => Err(s.type_error(&format!("invalid option {shown}"))),
    }
}

/// Whether the alphabet in the cell is that of addresses.
fn alphabet(s: &mut Step<'_, '_>, cell: usize) -> Result<bool, Next> {
    let v = s.at(cell);
    let shown = s.show(v);
    match (v, &shown[..]) {
        (Value::UNDEFINED, _) => Ok(false),
        (v, "base64") if text::is_text(v) => Ok(false),
        (v, "base64url") if text::is_text(v) => Ok(true),
        _ => Err(s.type_error(&format!("invalid option {shown}"))),
    }
}

/// §23.3.3.4 FromBase64 ( string, alphabet, lastChunkHandling [ , maxLength ] ).
fn decode(units: &[u16], url: bool, last: Last, most: usize) -> Read {
    let mut out = Read {
        read: 0,
        bytes: Vec::new(),
        wrong: None,
    };
    if most == 0 {
        return out;
    }
    let skip = |mut at: usize| {
        while matches!(units.get(at), Some(0x09 | 0x0A | 0x0C | 0x0D | 0x20)) {
            at += 1;
        }
        at
    };
    // The bytes of two or three characters, and whether bits are left that are not zero.
    let part = |bits: u32, count: usize| match count {
        2 => (vec![(bits >> 4) as u8], bits & 0xF != 0),
        _ => (vec![(bits >> 10) as u8, (bits >> 2) as u8], bits & 3 != 0),
    };
    let (mut bits, mut count, mut at) = (0u32, 0, 0);
    loop {
        at = skip(at);
        let Some(unit) = units.get(at) else {
            match (count, last) {
                (0, _) => {}
                (_, Last::StopBefore) => return out,
                (1, _) | (_, Last::Strict) => {
                    out.wrong = Some(ONE_LEFT);
                    return out;
                }
                _ => out.bytes.extend(part(bits, count).0),
            }
            out.read = units.len();
            return out;
        };
        at += 1;
        let byte = u8::try_from(*unit).unwrap_or(0);
        if byte == b'=' {
            if count < 2 {
                out.wrong = Some(NOT_ONE);
                return out;
            }
            at = skip(at);
            if count == 2 {
                match units.get(at) {
                    None if last == Last::StopBefore => return out,
                    None => {
                        out.wrong = Some(NOT_ONE);
                        return out;
                    }
                    Some(0x3D) => at = skip(at + 1),
                    Some(_) => {}
                }
            }
            if at < units.len() {
                out.wrong = Some(NOT_ONE);
                return out;
            }
            let (bytes, left) = part(bits, count);
            if last == Last::Strict && left {
                out.wrong = Some(BITS_LEFT);
                return out;
            }
            out.bytes.extend(bytes);
            out.read = units.len();
            return out;
        }
        let byte = match byte {
            b'+' | b'/' if url => 0,
            b'-' if url => b'+',
            b'_' if url => b'/',
            byte => byte,
        };
        let Some(digit) = DIGITS.iter().position(|digit| *digit == byte) else {
            out.wrong = Some(NOT_ONE);
            return out;
        };
        let room = most - out.bytes.len();
        if room == 1 && count == 2 || room == 2 && count == 3 {
            return out;
        }
        bits = bits << 6 | digit as u32;
        count += 1;
        if count == 4 {
            out.bytes.extend_from_slice(&bits.to_be_bytes()[1..]);
            (bits, count) = (0, 0);
            out.read = at;
            if out.bytes.len() == most {
                return out;
            }
        }
    }
}

/// §23.3.3.5 FromHex ( string [ , maxLength ] ).
fn from_hex(units: &[u16], most: usize) -> Read {
    let mut out = Read {
        read: 0,
        bytes: Vec::new(),
        wrong: None,
    };
    if !units.len().is_multiple_of(2) {
        out.wrong = Some(NOT_HEX);
        return out;
    }
    let digit = |unit: u16| char::from_u32(unit.into())?.to_digit(16);
    for pair in units.chunks(2).take(most) {
        let Some((high, low)) = digit(pair[0]).zip(digit(pair[1])) else {
            out.wrong = Some(NOT_HEX);
            return out;
        };
        out.bytes.push((high << 4 | low) as u8);
        out.read += 2;
    }
    out
}

/// A new array of the bytes, or the error.
fn made(s: &mut Step<'_, '_>, read: Read) -> Next {
    s.work.charge(1 + read.read as u64 / 4);
    if let Some(wrong) = read.wrong {
        return s.error(SyntaxErrorPrototype, wrong);
    }
    let length = read.bytes.len() as u32;
    let window = Window {
        buffer: s.interpreter.new_buffer(s.mem, length),
        offset: 0,
        length: Some(length),
        element: Element::Uint8,
    };
    write(s, window, &read.bytes);
    Next::Return(Value::object(s.interpreter.typed_array(s.mem, window)))
}

fn write(s: &mut Step<'_, '_>, into: Window, bytes: &[u8]) {
    for (i, byte) in bytes.iter().enumerate() {
        into.write(s.mem, i as u32, Value::int(i32::from(*byte)));
    }
}

/// Writes the bytes into the array and says how much was read and written, or throws behind what was good.
fn written(s: &mut Step<'_, '_>, read: Read) -> Next {
    s.work.charge(1 + read.read as u64 / 4);
    let window = Window::of(s.mem, s.object(THIS));
    write(s, window, &read.bytes);
    if let Some(wrong) = read.wrong {
        return s.error(SyntaxErrorPrototype, wrong);
    }
    let above = s.mem.get(s.interpreter.realm).object_prototype;
    let r = s.interpreter.new_object(s.mem, above);
    for (name, v) in [("read", read.read), ("written", read.bytes.len())] {
        let key = Key::Name(s.interpreter.store.name(name));
        s.interpreter
            .define_own(s.mem, r, key, Value::number(v as f64), PLAIN);
    }
    Next::Return(Value::object(r))
}

/// §23.3.2.1 Uint8Array.prototype.toBase64 ( [ options ] ).
fn to_base64(s: &mut Step<'_, '_>) -> Next {
    const ALPHABET: usize = OWN;
    const OMIT: usize = OWN + 1;
    let window = need!(own(s, "toBase64"));
    let of = s.at(A);
    let (mut url, mut pads) = (false, true);
    if of != Value::UNDEFINED {
        if of.as_object().is_none() {
            return s.type_error("invalid_argument");
        }
        match s.stage() {
            0 => return s.get_name(of, Name::ALPHABET, ALPHABET, 1),
            1 => {
                need!(alphabet(s, ALPHABET));
                return s.get_name(of, Name::OMIT_PADDING, OMIT, 2);
            }
            _ => {}
        }
        url = need!(alphabet(s, ALPHABET));
        pads = !operate::truthy(s.interpreter.store, s.mem, s.at(OMIT));
    }
    let length = need!(length(s)) as u32;
    s.work.charge(u64::from(length));
    let bytes: Vec<u32> = (0..length)
        .map(|i| window.read(s.mem, i).as_int().expect("a byte") as u32)
        .collect();
    let mut out = Vec::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let part = |i: usize| three.get(i).copied().unwrap_or(0);
        let bits = part(0) << 16 | part(1) << 8 | part(2);
        for i in 0..4 {
            if i > three.len() {
                out.extend(pads.then_some(b'='));
                continue;
            }
            out.push(match DIGITS[(bits >> (18 - 6 * i) & 63) as usize] {
                b'+' if url => b'-',
                b'/' if url => b'_',
                digit => digit,
            });
        }
    }
    Next::Return(text::of_latin1(s.mem, &out))
}
