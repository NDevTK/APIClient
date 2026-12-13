//! Chromium base/strings/string_number_conversions.cc at 155.0.8059.84: the string-to-number conversions the
//! stack uses.

use super::string_util::is_ascii_whitespace;

/// CharToDigit<16>: the value of a hexadecimal digit of either case.
fn hex_digit(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// StringToNumberParser<int64_t, 10>::Base<Sign>::Invoke over `digits`: the value parsed so far and whether the
/// whole input was digits that fit. An overflow answers the bound it crossed.
fn parse_decimal(digits: &[u8], negative: bool) -> (i64, bool) {
    if digits.is_empty() {
        return (0, false);
    }
    let mut value: i64 = 0;
    for (i, &c) in digits.iter().enumerate() {
        if !c.is_ascii_digit() {
            return (value, false);
        }
        let digit = i64::from(c - b'0');
        if i != 0 {
            let bound = if negative { i64::MIN } else { i64::MAX };
            match value.checked_mul(10) {
                Some(scaled) => value = scaled,
                None => return (bound, false),
            }
        }
        let next = if negative {
            value.checked_sub(digit)
        } else {
            value.checked_add(digit)
        };
        match next {
            Some(next) => value = next,
            None => return (if negative { i64::MIN } else { i64::MAX }, false),
        }
    }
    (value, true)
}

/// StringToInt64: the best-effort value of `input` and whether the conversion was perfect. Leading whitespace,
/// trailing characters, overflow and an empty input each make it imperfect, as the header lists.
pub fn string_to_int64(input: &str) -> (i64, bool) {
    let bytes = input.as_bytes();
    let start = bytes
        .iter()
        .position(|&c| !is_ascii_whitespace(c))
        .unwrap_or(bytes.len());
    let has_leading_whitespace = start != 0;
    let rest = &bytes[start..];
    let (value, valid) = match rest.first() {
        Some(b'-') => parse_decimal(&rest[1..], true),
        Some(b'+') => parse_decimal(&rest[1..], false),
        _ => parse_decimal(rest, false),
    };
    (value, valid && !has_leading_whitespace)
}

/// HexStringToSpan: `input`'s hex pairs decoded into `output`, which must be exactly half its length. False for an
/// empty or odd input, a size mismatch or a non-hex character, where `output` holds the bytes decoded before it.
pub fn hex_string_to_span(input: &str, output: &mut [u8]) -> bool {
    let input = input.as_bytes();
    if input.len() / 2 != output.len() || input.is_empty() || !input.len().is_multiple_of(2) {
        return false;
    }
    for (i, out) in output.iter_mut().enumerate() {
        let (Some(msb), Some(lsb)) = (hex_digit(input[2 * i]), hex_digit(input[2 * i + 1])) else {
            return false;
        };
        *out = (msb << 4) | lsb;
    }
    true
}

/// base/strings/string_number_conversions_unittest.cc at 155.0.8059.84: StringToInt64 and the HexStringToSpan
/// half of HexStringToBytesStringSpan, case for case.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn string_to_int64_cases() {
        let cases: &[(&str, i64, bool)] = &[
            ("0", 0, true),
            ("42", 42, true),
            ("-2147483648", i64::from(i32::MIN), true),
            ("2147483647", i64::from(i32::MAX), true),
            ("-2147483649", -2147483649, true),
            ("-99999999999", -99999999999, true),
            ("2147483648", 2147483648, true),
            ("99999999999", 99999999999, true),
            ("9223372036854775807", i64::MAX, true),
            ("-9223372036854775808", i64::MIN, true),
            ("09", 9, true),
            ("-09", -9, true),
            ("", 0, false),
            (" 42", 42, false),
            ("42 ", 42, false),
            ("0x42", 0, false),
            ("\t\n\x0b\x0c\r 42", 42, false),
            ("blah42", 0, false),
            ("42blah", 42, false),
            ("blah42blah", 0, false),
            ("-273.15", -273, false),
            ("+98.6", 98, false),
            ("--123", 0, false),
            ("++123", 0, false),
            ("-+123", 0, false),
            ("+-123", 0, false),
            ("-", 0, false),
            ("-9223372036854775809", i64::MIN, false),
            ("-99999999999999999999", i64::MIN, false),
            ("9223372036854775808", i64::MAX, false),
            ("99999999999999999999", i64::MAX, false),
        ];
        for &(input, output, success) in cases {
            assert_eq!(string_to_int64(input), (output, success), "{input:?}");
        }
        assert_eq!(string_to_int64("6\x006"), (6, false));
    }

    #[test]
    fn hex_string_to_span_cases() {
        let cases: &[(&str, &[u8], bool)] = &[
            ("0", b"", false),
            ("00", b"\0", true),
            ("42", b"\x42", true),
            ("-42", b"", false),
            ("+42", b"", false),
            ("7fffffff", b"\x7f\xff\xff\xff", true),
            ("80000000", b"\x80\0\0\0", true),
            ("deadbeef", b"\xde\xad\xbe\xef", true),
            ("DeadBeef", b"\xde\xad\xbe\xef", true),
            ("0x42", b"", false),
            ("0f", b"\x0f", true),
            ("45  ", b"\x45", false),
            ("efgh", b"\xef", false),
            ("", b"", false),
            (
                "0123456789ABCDEF",
                b"\x01\x23\x45\x67\x89\xAB\xCD\xEF",
                true,
            ),
            (
                "0123456789ABCDEF012345",
                b"\x01\x23\x45\x67\x89\xAB\xCD\xEF\x01\x23\x45",
                true,
            ),
        ];
        for &(input, expected, success) in cases {
            let mut output = vec![0u8; input.len() / 2];
            assert_eq!(hex_string_to_span(input, &mut output), success, "{input:?}");
            assert_eq!(&output[..expected.len()], expected, "{input:?}");
            assert!(
                output[expected.len()..].iter().all(|&b| b == 0),
                "{input:?}"
            );

            if input.len() > 1 {
                let mut too_small = vec![0u8; input.len() / 2 - 1];
                assert!(!hex_string_to_span(input, &mut too_small), "{input:?}");
            }
            let mut too_large = vec![0u8; input.len() / 2 + 1];
            assert!(!hex_string_to_span(input, &mut too_large), "{input:?}");
        }
    }
}
