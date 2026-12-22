//! Chromium base/strings/escape.cc at 159.0.8154.112, the binary unescaping the identity in a URL is read with:
//! every `%XX` becomes its byte, whatever the bytes make.
//!
//! Named residual. Not covered: the escaping functions and UnescapeURLComponent's rule-driven unescaping. Next
//! diff: each with its first caller. Absence shows as nothing; no caller reads them.

/// UnescapeRule::Type's two rules UnescapeBinaryURLComponent takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnescapeRule {
    Normal,
    ReplacePlusWithSpace,
}

/// UnescapeUnsignedByteAtIndex: the byte a `%` at `index` and the two hex digits after it encode.
fn unescape_unsigned_byte_at_index(escaped_text: &[u8], index: usize) -> Option<u8> {
    if index + 2 >= escaped_text.len() || escaped_text[index] != b'%' {
        return None;
    }
    let hi = char::from(escaped_text[index + 1]).to_digit(16)?;
    let lo = char::from(escaped_text[index + 2]).to_digit(16)?;
    Some((hi * 16 + lo) as u8)
}

/// UnescapeBinaryURLComponent: each `%XX` as its byte, and under ReplacePlusWithSpace each `+` as a space.
pub fn unescape_binary_url_component(escaped_text: &[u8], rules: UnescapeRule) -> Vec<u8> {
    let mut unescaped_text = Vec::with_capacity(escaped_text.len());
    let mut i = 0;
    while i < escaped_text.len() {
        if let Some(byte) = unescape_unsigned_byte_at_index(escaped_text, i) {
            unescaped_text.push(byte);
            i += 3;
            continue;
        }
        if rules == UnescapeRule::ReplacePlusWithSpace && escaped_text[i] == b'+' {
            unescaped_text.push(b' ');
        } else {
            unescaped_text.push(escaped_text[i]);
        }
        i += 1;
    }
    unescaped_text
}

/// UnescapeBinaryURLComponentSafe: the text unescaped, unless it escapes a control byte (below 0x20), or with
/// `fail_on_path_separators` a `/` or `\`.
pub fn unescape_binary_url_component_safe(
    escaped_text: &[u8],
    fail_on_path_separators: bool,
) -> Option<Vec<u8>> {
    let illegal = |b: u8| b < 0x20 || (fail_on_path_separators && (b == b'/' || b == b'\\'));
    if contains_encoded_bytes(escaped_text, illegal) {
        return None;
    }
    Some(unescape_binary_url_component(
        escaped_text,
        UnescapeRule::Normal,
    ))
}

/// ContainsEncodedBytes: whether some `%XX` encodes a byte `bytes` holds.
pub fn contains_encoded_bytes(escaped_text: &[u8], bytes: impl Fn(u8) -> bool) -> bool {
    let mut i = 0;
    while i < escaped_text.len() {
        if let Some(byte) = unescape_unsigned_byte_at_index(escaped_text, i) {
            if bytes(byte) {
                return true;
            }
            i += 3;
            continue;
        }
        i += 1;
    }
    false
}

/// base/strings/escape_unittest.cc at 159.0.8154.112: the cases of what this file ports, case for case.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unescape_binary_url_component_cases() {
        let cases: [(&[u8], UnescapeRule, &[u8]); 7] = [
            // ASCII that UnescapeURLComponent treats specially is unescaped.
            (b"%09%20%25foo%2F", UnescapeRule::Normal, b"\x09 %foo/"),
            // So is UTF-8 that UnescapeURLComponent bans.
            (
                b"Some random text %D8%9COK",
                UnescapeRule::Normal,
                b"Some random text \xD8\x9COK",
            ),
            (
                b"Some random text %F0%9F%94%8FOK",
                UnescapeRule::Normal,
                b"Some random text \xF0\x9F\x94\x8FOK",
            ),
            // And invalid UTF-8.
            (
                b"%A0%A0%E9%E9%A0%A0%A0%A0",
                UnescapeRule::Normal,
                b"\xA0\xA0\xE9\xE9\xA0\xA0\xA0\xA0",
            ),
            (b"%C2%A1%C2%A1", UnescapeRule::Normal, b"\xC2\xA1\xC2\xA1"),
            // '+' is left alone by default, and is a space where asked.
            (b"++%2B++", UnescapeRule::Normal, b"+++++"),
            (b"++%2B++", UnescapeRule::ReplacePlusWithSpace, b"  +  "),
        ];
        for (input, rules, output) in cases {
            assert_eq!(unescape_binary_url_component(input, rules), output);
        }
        // NUL in the input and escaped.
        assert_eq!(
            unescape_binary_url_component(b"Null\0%00%39Test", UnescapeRule::Normal),
            b"Null\0\09Test"
        );
    }

    #[test]
    fn unescape_binary_url_component_safe_cases() {
        // (input, the output when path separators are allowed, whether the input escapes one)
        type Row = (&'static [u8], Option<&'static [u8]>, bool);
        let cases: [Row; 8] = [
            // Spaces, percents and invalid UTF-8 are unescaped.
            (b"%20%25foo%81", Some(b" %foo\x81"), false),
            // Control bytes are refused.
            (b"foo%00", None, false),
            (b"foo%01", None, false),
            (b"foo%0A", None, false),
            (b"foo%0D", None, false),
            // Path separators.
            (b"foo%2F", Some(b"foo/"), true),
            (b"foo%5C", Some(b"foo\\"), true),
            // Unescaped, they are no reason to refuse.
            (b"foo\x01\r/\\", Some(b"foo\x01\r/\\"), false),
        ];
        for (input, expected_output, has_path_separators) in cases {
            let Some(expected_output) = expected_output else {
                assert_eq!(unescape_binary_url_component_safe(input, false), None);
                assert_eq!(unescape_binary_url_component_safe(input, true), None);
                continue;
            };
            assert_eq!(
                unescape_binary_url_component_safe(input, false).as_deref(),
                Some(expected_output)
            );
            if has_path_separators {
                assert_eq!(unescape_binary_url_component_safe(input, true), None);
            } else {
                assert_eq!(
                    unescape_binary_url_component_safe(input, true).as_deref(),
                    Some(expected_output)
                );
            }
        }
    }

    #[test]
    fn contains_encoded_bytes_cases() {
        let sep = |b: u8| b == b'/' || b == b'\\';
        assert!(!contains_encoded_bytes(b"abc/def", sep));
        assert!(!contains_encoded_bytes(b"abc%2Fdef", |b| b == b'%'));
        assert!(contains_encoded_bytes(b"abc%252Fdef", |b| b == b'%'));
        assert!(contains_encoded_bytes(b"abc%2Fdef", sep));
        assert!(contains_encoded_bytes(b"abc%5Cdef", sep));
        assert!(contains_encoded_bytes(b"abc%2fdef", sep));
        // Byte values are looked for, not UTF-8 characters.
        assert!(contains_encoded_bytes(b"caf%C3%A9", |b| b == 0xc3));
        assert!(!contains_encoded_bytes(b"caf%C3%A9", |b| b == 0xe9));
    }
}
