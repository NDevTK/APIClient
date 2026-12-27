//! Infra §7 Forgiving base64, and HTML §8.3 Base64 utility methods.

use crate::exception;
use crate::given::{Given, GivenText};
use crate::member::{Built, does};
use crate::url_record::{is_known, remade};
use renderer_heap::Value;
use renderer_js::builtins::Call;
use renderer_js::text;

const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// "Forgiving-base64 encode".
pub fn encoded(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let at = |i: usize| u32::from(part.get(i).copied().unwrap_or(0));
        let whole = at(0) << 16 | at(1) << 8 | at(2);
        for i in 0..4 {
            let digit = DIGITS[(whole >> (18 - 6 * i) & 63) as usize];
            out.push(if i <= part.len() {
                char::from(digit)
            } else {
                '='
            });
        }
    }
    out
}

/// "Forgiving-base64 decode", or none for a failure.
pub fn decoded(units: impl Iterator<Item = u16>) -> Option<Vec<u8>> {
    let is_space = |unit: &u16| matches!(*unit, 0x09 | 0x0A | 0x0C | 0x0D | 0x20);
    let mut digits: Vec<u16> = units.filter(|unit| !is_space(unit)).collect();
    if digits.len().is_multiple_of(4) {
        for _ in 0..2 {
            digits.pop_if(|unit| *unit == u16::from(b'='));
        }
    }
    if digits.len() % 4 == 1 {
        return None;
    }
    let (mut out, mut held, mut bits) = (Vec::with_capacity(digits.len() * 3 / 4), 0u32, 0);
    for unit in digits {
        let value = DIGITS.iter().position(|digit| u16::from(*digit) == unit)?;
        held = held << 6 | value as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    Some(out)
}

/// RFC 7515 §2 "Base64url Encoding", without the padding.
pub fn to_url(bytes: &[u8]) -> String {
    let text = encoded(bytes).replace('+', "-").replace('/', "_");
    text.trim_end_matches('=').to_owned()
}

/// The bytes of such a text, or none for one with any other character.
pub fn of_url(units: impl Iterator<Item = u16>) -> Option<Vec<u8>> {
    let digit = |unit: u16| match u8::try_from(unit).ok()? {
        b'-' => Some(b'+'),
        b'_' => Some(b'/'),
        digit => digit.is_ascii_alphanumeric().then_some(digit),
    };
    let digits: Option<Vec<u16>> = units.map(|unit| digit(unit).map(u16::from)).collect();
    decoded(digits?.into_iter())
}

/// The text that was made of the first argument, unknown where that is.
fn out_of(call: &mut Call<'_, '_>, text: &str) -> Value {
    let given = call.given(0);
    match is_known(call.mem, given) && !text::has_parts(call.store(), call.mem, given) {
        true => text::of_str(call.mem, text),
        false => remade(call.mem, &[given], text),
    }
}

pub const WINDOW: &[Built] = &[
    does("btoa", |call| {
        let text = call.text_of(0).expect("a DOMString");
        let bytes: Result<Vec<u8>, _> = text.units().map(u8::try_from).collect();
        let Ok(bytes) = bytes else {
            let why = "The string to be encoded contains characters outside of the Latin1 range.";
            return Err(exception::throw(call, "InvalidCharacterError", why));
        };
        Ok(out_of(call, &encoded(&bytes)))
    }),
    does("atob", |call| {
        let text = call.text_of(0).expect("a DOMString");
        let Some(bytes) = decoded(text.units()) else {
            let why = "The string to be decoded is not correctly encoded.";
            return Err(exception::throw(call, "InvalidCharacterError", why));
        };
        let text: String = bytes.into_iter().map(char::from).collect();
        Ok(out_of(call, &text))
    }),
];
