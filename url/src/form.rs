//! URL §5 application/x-www-form-urlencoded.

use crate::percent::{self, FORM};
use encoding::{Encoder, Encoding};

/// §5.1 application/x-www-form-urlencoded parsing: the names and values of a text that was UTF-8 encoded.
pub fn parsed(input: &str) -> impl Iterator<Item = (String, String)> + '_ {
    let parts = input.split('&').filter(|part| !part.is_empty());
    parts.map(|part| {
        let (name, value) = part.split_once('=').unwrap_or((part, ""));
        let decoded = |text: &str| percent::text_of(percent::decode(text.as_bytes(), true));
        (decoded(name), decoded(value))
    })
}

/// §5.2 application/x-www-form-urlencoded serializing: writes one more tuple behind those of `out`.
pub fn write(name: &str, value: &str, out: &mut String) {
    if !out.is_empty() {
        out.push('&');
    }
    put(name, out);
    out.push('=');
    put(value, out);
}

/// A name or a value as it is serialized.
pub fn encoded(text: &str) -> String {
    let mut out = String::new();
    put(text, &mut out);
    out
}

/// The same in this encoding, for a form.
pub fn encoded_in(text: &str, encoding: Encoding) -> String {
    let (mut out, mut encoder) = (String::new(), Encoder::new(encoding.output()));
    for (i, part) in text.split(' ').enumerate() {
        if i > 0 {
            out.push('+');
        }
        percent::encode_in(&mut encoder, part, FORM, &mut out);
    }
    out
}

fn put(text: &str, out: &mut String) {
    for (i, part) in text.split(' ').enumerate() {
        if i > 0 {
            out.push('+');
        }
        percent::encode_all(part, FORM, out);
    }
}
