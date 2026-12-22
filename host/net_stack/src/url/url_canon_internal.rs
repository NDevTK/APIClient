//! Chromium url/url_canon_internal.h and url_canon_internal.cc at 159.0.8154.112: the escaping, unescaping and
//! UTF conversion helpers the host canonicalizer shares, over 8-bit and 16-bit code units alike.

use super::url_canon::CanonMode;
use super::url_canon_host::{do_complex_host_utf8, do_complex_host_utf16};
use crate::base::utf_string_conversion_utils::{
    read_unicode_character_utf8, read_unicode_character_utf16,
};

/// kUnicodeReplacementCharacter: what a lossy read substitutes for an undecodable sequence.
pub const UNICODE_REPLACEMENT_CHARACTER: i32 = 0xfffd;

/// A code unit the canonicalizer reads or writes: `char` (UTF-8) or `char16_t` (UTF-16).
pub trait CanonChar: Copy + Into<u32> + PartialEq + std::fmt::Debug + 'static {
    /// static_cast<CHAR>(value): the low bits of `value`.
    fn from_u32_truncating(value: u32) -> Self;
    /// ReadUtfCharLossy: the code point at `s[*begin]` with `*begin` on its last unit, or false with
    /// kUnicodeReplacementCharacter in `code_point_out`.
    fn read_utf_char_lossy(s: &[Self], begin: &mut usize, code_point_out: &mut i32) -> bool;
    /// `s` as UTF-16, an undecodable sequence as U+FFFD: what a CharsetConverter is handed.
    fn to_utf16_lossy(s: &[Self]) -> Vec<u16>;
    /// DoComplexHost: url_canon_host.cc's overload for this width.
    fn do_complex_host(
        host: &[Self],
        has_non_ascii: bool,
        has_escaped: bool,
        output: &mut Vec<u8>,
        canon_mode: CanonMode,
    ) -> bool;
}

impl CanonChar for u8 {
    fn from_u32_truncating(value: u32) -> Self {
        value as u8
    }
    fn read_utf_char_lossy(s: &[Self], begin: &mut usize, code_point_out: &mut i32) -> bool {
        if !read_unicode_character_utf8(s, begin, code_point_out) {
            *code_point_out = UNICODE_REPLACEMENT_CHARACTER;
            return false;
        }
        true
    }
    fn to_utf16_lossy(s: &[Self]) -> Vec<u16> {
        let mut utf16 = Vec::new();
        convert_utf8_to_utf16(s, &mut utf16);
        utf16
    }
    fn do_complex_host(
        host: &[Self],
        has_non_ascii: bool,
        has_escaped: bool,
        output: &mut Vec<u8>,
        canon_mode: CanonMode,
    ) -> bool {
        do_complex_host_utf8(host, has_non_ascii, has_escaped, output, canon_mode)
    }
}

impl CanonChar for u16 {
    fn from_u32_truncating(value: u32) -> Self {
        value as u16
    }
    fn read_utf_char_lossy(s: &[Self], begin: &mut usize, code_point_out: &mut i32) -> bool {
        if !read_unicode_character_utf16(s, begin, code_point_out) {
            *code_point_out = UNICODE_REPLACEMENT_CHARACTER;
            return false;
        }
        true
    }
    fn to_utf16_lossy(s: &[Self]) -> Vec<u16> {
        s.to_vec()
    }
    fn do_complex_host(
        host: &[Self],
        has_non_ascii: bool,
        has_escaped: bool,
        output: &mut Vec<u8>,
        canon_mode: CanonMode,
    ) -> bool {
        do_complex_host_utf16(host, has_non_ascii, has_escaped, output, canon_mode)
    }
}

/// SharedCharTypes: the character classes kSharedCharTypeTable records, each a bit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedCharTypes {
    /// Valid in a query unescaped: outside URL Standard §1.3 Percent-encoded bytes, the special-query percent-encode set.
    Query = 1,
    /// Valid in a username or password unescaped.
    Userinfo = 2,
    /// Valid in an IPv4 address.
    Ipv4 = 4,
    Hex = 8,
    Dec = 16,
    Oct = 32,
    /// Left unescaped by encodeURIComponent.
    Component = 64,
}

const Q: u8 = SharedCharTypes::Query as u8;
const U: u8 = SharedCharTypes::Userinfo as u8;
const I: u8 = SharedCharTypes::Ipv4 as u8;
const H: u8 = SharedCharTypes::Hex as u8;
const D: u8 = SharedCharTypes::Dec as u8;
const O: u8 = SharedCharTypes::Oct as u8;
const C: u8 = SharedCharTypes::Component as u8;

/// kSharedCharTypeTable: the SharedCharTypes of each byte. Space, `"`, `#`, `'`, `<` and `>` are not query
/// characters (`'`, `<` and `>` to blunt XSS through a URL).
#[rustfmt::skip]
const SHARED_CHAR_TYPE_TABLE: [u8; 0x100] = {
    let mut t = [0u8; 0x100];
    t[b'!' as usize] = Q | U | C;
    t[b'$' as usize] = Q | U;
    t[b'%' as usize] = Q | U;
    t[b'&' as usize] = Q | U;
    t[b'(' as usize] = Q | U | C;
    t[b')' as usize] = Q | U | C;
    t[b'*' as usize] = Q | U | C;
    t[b'+' as usize] = Q | U;
    t[b',' as usize] = Q | U;
    t[b'-' as usize] = Q | U | C;
    t[b'.' as usize] = Q | U | I | C;
    t[b'/' as usize] = Q;
    let mut d = b'0';
    while d <= b'9' {
        t[d as usize] = Q | U | I | H | D | C | if d <= b'7' { O } else { 0 };
        d += 1;
    }
    t[b':' as usize] = Q;
    t[b';' as usize] = Q;
    t[b'=' as usize] = Q;
    t[b'?' as usize] = Q;
    t[b'@' as usize] = Q;
    let mut l = 0u8;
    while l < 26 {
        let hex = if l < 6 { I | H } else { 0 };
        t[(b'A' + l) as usize] = Q | U | C | hex;
        t[(b'a' + l) as usize] = Q | U | C | hex;
        l += 1;
    }
    t[b'X' as usize] |= I;
    t[b'x' as usize] |= I;
    t[b'[' as usize] = Q;
    t[b'\\' as usize] = Q;
    t[b']' as usize] = Q;
    t[b'^' as usize] = Q;
    t[b'_' as usize] = Q | U | C;
    t[b'`' as usize] = Q;
    t[b'{' as usize] = Q;
    t[b'|' as usize] = Q;
    t[b'}' as usize] = Q;
    t[b'~' as usize] = Q | U | C;
    t
};

/// IsCharOfType.
pub fn is_char_of_type(c: u8, ty: SharedCharTypes) -> bool {
    SHARED_CHAR_TYPE_TABLE[usize::from(c)] & ty as u8 != 0
}

/// IsQueryChar.
pub fn is_query_char(c: u8) -> bool {
    is_char_of_type(c, SharedCharTypes::Query)
}

/// IsIPv4Char.
pub fn is_ipv4_char(c: u8) -> bool {
    is_char_of_type(c, SharedCharTypes::Ipv4)
}

/// IsComponentChar.
pub fn is_component_char(c: u8) -> bool {
    is_char_of_type(c, SharedCharTypes::Component)
}

/// IsHexChar: an ASCII hex digit of either case.
pub fn is_hex_char(c: u8) -> bool {
    is_char_of_type(c, SharedCharTypes::Hex)
}

/// IsDot: how many units the dot at the start of `spec` spans: 1 for `.`, 3 for `%2e` of either case, 0 when
/// none begins there. Precondition: `spec` is not empty.
pub fn is_dot<C: CanonChar>(spec: &[C]) -> usize {
    let at = |i: usize, c: u8| spec[i].into() == u32::from(c);
    if at(0, b'.') {
        return 1;
    }
    if spec.len() >= 3 && at(0, b'%') && at(1, b'2') && (at(2, b'e') || at(2, b'E')) {
        return 3;
    }
    0
}

/// DoAppendStringOfType (AppendStringOfType): `source` with every ASCII character not of `ty` escaped, and
/// non-ASCII as escaped UTF-8, U+FFFD for an undecodable sequence.
pub fn append_string_of_type<I: CanonChar>(
    source: &[I],
    ty: SharedCharTypes,
    output: &mut Vec<u8>,
) {
    let mut i = 0;
    while i < source.len() {
        let ch: u32 = source[i].into();
        if ch >= 0x80 {
            let mut code_point = 0;
            I::read_utf_char_lossy(source, &mut i, &mut code_point);
            append_utf8_escaped_value(code_point, output);
        } else if !is_char_of_type(ch as u8, ty) {
            append_escaped_char(ch, output);
        } else {
            output.push(ch as u8);
        }
        i += 1;
    }
}

/// StringToUint64WithBase: the digits of `str` in `base` up to the first that is not one.
pub fn string_to_uint64_with_base(str: &[u8], base: u64) -> u64 {
    let mut result: u64 = 0;
    for &digit in str {
        let value = match digit {
            b'0'..=b'9' => u64::from(digit - b'0'),
            b'A'..=b'Z' => u64::from(digit - b'A' + 10),
            b'a'..=b'z' => u64::from(digit - b'a' + 10),
            _ => break,
        };
        if value >= base {
            break;
        }
        result = result.wrapping_mul(base).wrapping_add(value);
    }
    result
}

/// HexCharToValue over kCharToHexLookup. Precondition: `c` is a hex digit.
pub fn hex_char_to_value(c: u8) -> u8 {
    debug_assert!(is_hex_char(c), "HexCharToValue of {c:#x}, not a hex digit");
    const CHAR_TO_HEX_LOOKUP: [u8; 8] = [0, b'0', b'A' - 10, b'a' - 10, 0, 0, 0, 0];
    c - CHAR_TO_HEX_LOOKUP[usize::from(c / 0x20)]
}

/// Is8BitChar: a narrow unit always is; a wide one is when at most 255.
fn is_8bit_char<C: CanonChar>(c: C) -> bool {
    c.into() <= 255
}

/// DecodeEscaped: the byte a `%XX` at `spec[*begin]` stands for, with `*begin` moved to its last digit; None
/// with `*begin` unchanged when the two units after the `%` are not hex digits.
pub fn decode_escaped<C: CanonChar>(spec: &[C], begin: &mut usize) -> Option<u8> {
    if *begin + 3 > spec.len() || !is_8bit_char(spec[*begin + 1]) || !is_8bit_char(spec[*begin + 2])
    {
        return None;
    }
    let first = spec[*begin + 1].into() as u8;
    let second = spec[*begin + 2].into() as u8;
    if !is_hex_char(first) || !is_hex_char(second) {
        return None;
    }
    *begin += 2;
    Some((hex_char_to_value(first) << 4) + hex_char_to_value(second))
}

/// AppendEscapedChar: `%` and the upper-case hex of the low byte of `ch`, whatever it is.
pub fn append_escaped_char<O: CanonChar>(ch: u32, output: &mut Vec<O>) {
    const HEX_CHARS_UPPER: &[u8; 16] = b"0123456789ABCDEF";
    let byte = ch as u8;
    output.push(O::from_u32_truncating(u32::from(b'%')));
    output.push(O::from_u32_truncating(u32::from(
        HEX_CHARS_UPPER[usize::from(byte >> 4)],
    )));
    output.push(O::from_u32_truncating(u32::from(
        HEX_CHARS_UPPER[usize::from(byte & 0xf)],
    )));
}

/// DoAppendUtf8: `char_value` as UTF-8, each byte through `appender`. Precondition: a code point (a lossy read
/// never yields a surrogate).
fn do_append_utf8(char_value: i32, output: &mut Vec<u8>, appender: fn(u8, &mut Vec<u8>)) {
    debug_assert!(
        (0..=0x10FFFF).contains(&char_value),
        "DoAppendUtf8 of {char_value:#x}, not a code point"
    );
    let c = char_value as u32;
    if c <= 0x7f {
        appender(c as u8, output);
    } else if c <= 0x7ff {
        appender((0xC0 | (c >> 6)) as u8, output);
        appender((0x80 | (c & 0x3f)) as u8, output);
    } else if c <= 0xffff {
        appender((0xe0 | (c >> 12)) as u8, output);
        appender((0x80 | ((c >> 6) & 0x3f)) as u8, output);
        appender((0x80 | (c & 0x3f)) as u8, output);
    } else {
        appender((0xf0 | (c >> 18)) as u8, output);
        appender((0x80 | ((c >> 12) & 0x3f)) as u8, output);
        appender((0x80 | ((c >> 6) & 0x3f)) as u8, output);
        appender((0x80 | (c & 0x3f)) as u8, output);
    }
}

/// AppendUtf8Value: `char_value` as UTF-8.
pub fn append_utf8_value(char_value: i32, output: &mut Vec<u8>) {
    do_append_utf8(char_value, output, |byte, output| output.push(byte));
}

/// AppendUtf8EscapedValue: `char_value` as UTF-8, every byte escaped, ASCII included.
pub fn append_utf8_escaped_value(char_value: i32, output: &mut Vec<u8>) {
    do_append_utf8(char_value, output, |byte, output| {
        append_escaped_char(u32::from(byte), output)
    });
}

/// AppendUtf8EscapedChar: the code point at `s[*begin]`, read lossily, as escaped UTF-8, with `*begin` on its
/// last unit; false when it was undecodable and U+FFFD was written for it.
pub fn append_utf8_escaped_char<C: CanonChar>(
    s: &[C],
    begin: &mut usize,
    output: &mut Vec<u8>,
) -> bool {
    let mut char_value = 0;
    let success = C::read_utf_char_lossy(s, begin, &mut char_value);
    append_utf8_escaped_value(char_value, output);
    success
}

/// AppendUtf16Value (U16_APPEND_UNSAFE): `code_point` as one or two UTF-16 units.
pub fn append_utf16_value(code_point: i32, output: &mut Vec<u16>) {
    if code_point > 0xffff {
        output.push(((code_point >> 10) + 0xd7c0) as u16);
        output.push(((code_point & 0x3ff) | 0xdc00) as u16);
    } else {
        output.push(code_point as u16);
    }
}

/// AppendInvalidNarrowString: the error-path rendering of `input`, with non-ASCII written as escaped UTF-8 and
/// controls, space and DEL escaped.
pub fn append_invalid_narrow_string<C: CanonChar>(input: &[C], output: &mut Vec<u8>) {
    let mut i = 0;
    while i < input.len() {
        let uch = input[i].into();
        if uch >= 0x80 {
            append_utf8_escaped_char(input, &mut i, output);
        } else if uch <= u32::from(b' ') || uch == 0x7f {
            append_escaped_char(uch, output);
        } else {
            output.push(uch as u8);
        }
        i += 1;
    }
}

/// ConvertUtf8ToUtf16: `input` appended as UTF-16, U+FFFD for each ill-formed sequence; false if there was one.
pub fn convert_utf8_to_utf16(input: &[u8], output: &mut Vec<u16>) -> bool {
    let mut success = true;
    let mut i = 0;
    while i < input.len() {
        let mut code_point = 0;
        success &= u8::read_utf_char_lossy(input, &mut i, &mut code_point);
        append_utf16_value(code_point, output);
        i += 1;
    }
    success
}

/// ConvertUtf16ToUtf8: `input` appended as UTF-8, U+FFFD for each unpaired surrogate; false if there was one.
pub fn convert_utf16_to_utf8(input: &[u16], output: &mut Vec<u8>) -> bool {
    let mut success = true;
    let mut i = 0;
    while i < input.len() {
        let mut code_point = 0;
        success &= u16::read_utf_char_lossy(input, &mut i, &mut code_point);
        append_utf8_value(code_point, output);
        i += 1;
    }
    success
}

/// IsInC0ControlPercentEncodeSet (URL Standard §1.3 Percent-encoded bytes, the C0 control percent-encode set).
pub fn is_in_c0_control_percent_encode_set<C: CanonChar>(ch: C) -> bool {
    let ch = ch.into();
    !(0x20..=0x7E).contains(&ch)
}
