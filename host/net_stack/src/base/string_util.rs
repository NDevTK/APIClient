//! The Chromium base/strings/string_util.h (159.0.8154.112) pieces the stack uses: ASCII whitespace, trimming,
//! lower-casing and UTF-8 validation.

use super::utf_string_conversion_utils::{cbu8_next, is_valid_character, is_valid_codepoint};

/// kWhitespaceASCII (base/strings/whitespace_constants.h): tab, line feed, line tabulation, form feed, carriage
/// return and space. It differs from u8::is_ascii_whitespace by including line tabulation, 0x0B.
pub const WHITESPACE_ASCII: &[u8] = &[0x09, 0x0b, 0x0c, 0x20, 0x0a, 0x0d];

/// IsAsciiWhitespace.
pub fn is_ascii_whitespace(c: u8) -> bool {
    WHITESPACE_ASCII.contains(&c)
}

/// TrimWhitespaceASCII(input, TRIM_ALL): `input` without its leading and trailing kWhitespaceASCII.
pub fn trim_whitespace_ascii(input: &str) -> &str {
    input.trim_matches(|c: char| c.is_ascii() && is_ascii_whitespace(c as u8))
}

/// TrimPositions: which ends a trim removes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrimPositions {
    TrimLeading,
    TrimTrailing,
    TrimAll,
}

/// TrimWhitespaceASCII over bytes, as Chrome's std::string_view holds them: `input` without the kWhitespaceASCII
/// at the ends `positions` names.
pub fn trim_whitespace_ascii_bytes(input: &[u8], positions: TrimPositions) -> &[u8] {
    let mut input = input;
    if positions != TrimPositions::TrimTrailing {
        let begin = input
            .iter()
            .position(|&c| !is_ascii_whitespace(c))
            .unwrap_or(input.len());
        input = &input[begin..];
    }
    if positions != TrimPositions::TrimLeading {
        let end = input
            .iter()
            .rposition(|&c| !is_ascii_whitespace(c))
            .map_or(0, |last| last + 1);
        input = &input[..end];
    }
    input
}

/// ToLowerASCII: ASCII letters lowered, every other byte kept.
pub fn to_lower_ascii(input: &str) -> String {
    input.to_ascii_lowercase()
}

/// DoIsStringUTF8 (string_util_impl_helpers.h): every code point CBU8_NEXT reads from `s` passes `validator`.
fn do_is_string_utf8(s: &[u8], validator: fn(i32) -> bool) -> bool {
    let mut char_index = 0;
    while char_index < s.len() {
        if !validator(cbu8_next(s, &mut char_index)) {
            return false;
        }
    }
    true
}

/// IsStringUTF8: `s` is well-formed UTF-8 with no non-character.
pub fn is_string_utf8(s: &[u8]) -> bool {
    do_is_string_utf8(s, is_valid_character)
}

/// IsStringUTF8AllowingNoncharacters: `s` is well-formed UTF-8.
pub fn is_string_utf8_allowing_noncharacters(s: &[u8]) -> bool {
    do_is_string_utf8(s, is_valid_codepoint)
}
