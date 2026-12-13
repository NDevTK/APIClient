//! The Chromium base/strings/string_util.h (155.0.8059.84) pieces the stack uses: ASCII whitespace, trimming and
//! lower-casing.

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

/// ToLowerASCII: ASCII letters lowered, every other byte kept.
pub fn to_lower_ascii(input: &str) -> String {
    input.to_ascii_lowercase()
}
