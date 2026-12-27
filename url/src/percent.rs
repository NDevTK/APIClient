//! URL §1.3 Percent-encoded bytes.

/// A percent-encode set: a bit for each code point below U+0080. Every other one is in every set.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EncodeSet(u128);

impl EncodeSet {
    const fn with(self, more: &[u8]) -> EncodeSet {
        let (mut set, mut i) = (self.0, 0);
        while i < more.len() {
            set |= 1 << more[i];
            i += 1;
        }
        EncodeSet(set)
    }

    #[inline]
    pub fn has(self, byte: u8) -> bool {
        byte >= 128 || self.0 >> byte & 1 != 0
    }
}

/// The C0 control percent-encode set, and the fragment, query, special-query, path, userinfo and
/// application/x-www-form-urlencoded ones.
///
/// Chrome 159 escapes three code points that these leave: `'` in a query of any scheme, so that the special-query set serves
/// all, and in userinfo, and `|` in a path.
pub const C0_CONTROL: EncodeSet = EncodeSet(((1 << 32) - 1) | (1 << 127));
pub const FRAGMENT: EncodeSet = C0_CONTROL.with(b" \"<>`");
pub const QUERY: EncodeSet = C0_CONTROL.with(b" \"#<>");
pub const SPECIAL_QUERY: EncodeSet = QUERY.with(b"'");
pub const PATH: EncodeSet = QUERY.with(b"?^`{|}");
pub const USERINFO: EncodeSet = PATH.with(b"'/:;=@[\\]");
pub const FORM: EncodeSet = USERINFO.with(b"!$%&()+,~");

const DIGITS: &[u8; 16] = b"0123456789ABCDEF";

fn put(byte: u8, set: EncodeSet, out: &mut String) {
    if !set.has(byte) {
        return out.push(char::from(byte));
    }
    out.push('%');
    out.push(char::from(DIGITS[usize::from(byte >> 4)]));
    out.push(char::from(DIGITS[usize::from(byte & 15)]));
}

/// UTF-8 percent-encode of a scalar value.
#[inline]
pub fn encode(character: char, set: EncodeSet, out: &mut String) {
    if character.is_ascii() {
        return put(character as u8, set, out);
    }
    let mut bytes = [0; 4];
    for byte in character.encode_utf8(&mut bytes).bytes() {
        put(byte, set, out);
    }
}

/// Percent-encode after encoding, of all that the encoder writes. What it lacks is `&#`, the code point and `;`, with each sign escaped.
pub(crate) fn encode_in(
    encoder: &mut encoding::Encoder,
    text: &str,
    set: EncodeSet,
    out: &mut String,
) {
    let mut bytes = Vec::new();
    for c in text.chars() {
        let encoded = encoder.encode(c, &mut bytes);
        bytes.drain(..).for_each(|byte| put(byte, set, out));
        if let Err(c) = encoded {
            out.push_str(&format!("%26%23{}%3B", u32::from(c)));
        }
    }
    encoder.end(&mut bytes);
    bytes.into_iter().for_each(|byte| put(byte, set, out));
}

/// UTF-8 percent-encode of a string.
pub fn encode_all(text: &str, set: EncodeSet, out: &mut String) {
    text.bytes().for_each(|byte| put(byte, set, out));
}

/// The byte that the two digits behind a `%` are, if they are digits.
pub(crate) fn byte_of(digits: &[u8]) -> Option<u8> {
    let digit = |at: usize| char::from(*digits.get(at)?).to_digit(16);
    Some((digit(0)? << 4 | digit(1)?) as u8)
}

/// Percent-decode of a byte sequence, and with `plus` each `+` is a space.
pub fn decode(input: &[u8], plus: bool) -> Vec<u8> {
    let (mut out, mut at) = (Vec::with_capacity(input.len()), 0);
    while let Some(byte) = input.get(at).copied() {
        at += 1;
        match byte {
            b'%' => match byte_of(&input[at..]) {
                Some(byte) => {
                    out.push(byte);
                    at += 2;
                }
                None => out.push(b'%'),
            },
            b'+' if plus => out.push(b' '),
            byte => out.push(byte),
        }
    }
    out
}

/// Encoding §6 UTF-8 decode without BOM: the bytes that a byte order mark would be are a character.
pub fn text_of(bytes: Vec<u8>) -> String {
    match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(bad) => String::from_utf8_lossy(bad.as_bytes()).into_owned(),
    }
}
