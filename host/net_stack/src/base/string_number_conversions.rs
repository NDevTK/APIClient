//! Chromium base/strings/string_number_conversions.cc at 159.0.8154.112: the string-to-number conversions the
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

/// CharToDigit<kBase>: the value of a digit of base 10 or 16.
fn char_to_digit(c: u8, base: u8) -> Option<u8> {
    if base == 16 {
        hex_digit(c)
    } else {
        c.is_ascii_digit().then(|| c - b'0')
    }
}

/// StringToNumberParser<int64_t, kBase>::Base<Sign>::Invoke over `digits`: the value parsed so far and whether the
/// whole input was digits that fit. Base 16 skips a "0x" or "0X" before at least one more character. An
/// overflow answers the bound it crossed (CheckBounds).
fn parse_number(digits: &[u8], negative: bool, base: u8) -> (i64, bool) {
    if digits.is_empty() {
        return (0, false);
    }
    let digits = match digits {
        [b'0', b'x' | b'X', _, ..] if base == 16 => &digits[2..],
        _ => digits,
    };
    let kbase = i64::from(base);
    let mut value: i64 = 0;
    for (i, &c) in digits.iter().enumerate() {
        let Some(digit) = char_to_digit(c, base) else {
            return (value, false);
        };
        let digit = i64::from(digit);
        if i != 0 {
            if negative {
                if value < i64::MIN / kbase
                    || (value == i64::MIN / kbase && digit > -(i64::MIN % kbase))
                {
                    return (i64::MIN, false);
                }
            } else if value > i64::MAX / kbase
                || (value == i64::MAX / kbase && digit > i64::MAX % kbase)
            {
                return (i64::MAX, false);
            }
            value *= kbase;
        }
        value = if negative {
            value - digit
        } else {
            value + digit
        };
    }
    (value, true)
}

/// StringToNumber<int64_t, kBase>: leading whitespace is skipped but makes the result imperfect; a '-' parses a
/// negative number and a '+' is skipped.
fn string_to_number(input: &str, base: u8) -> (i64, bool) {
    let bytes = input.as_bytes();
    let start = bytes
        .iter()
        .position(|&c| !is_ascii_whitespace(c))
        .unwrap_or(bytes.len());
    let has_leading_whitespace = start != 0;
    let rest = &bytes[start..];
    let (value, valid) = match rest.first() {
        Some(b'-') => parse_number(&rest[1..], true, base),
        Some(b'+') => parse_number(&rest[1..], false, base),
        _ => parse_number(rest, false, base),
    };
    (value, valid && !has_leading_whitespace)
}

/// StringToInt64: the best-effort value of `input` and whether the conversion was perfect. Leading whitespace,
/// trailing characters, overflow and an empty input each make it imperfect, as the header lists.
pub fn string_to_int64(input: &str) -> (i64, bool) {
    string_to_number(input, 10)
}

/// StringToInt: as StringToInt64, with a value past int's range clamped to it and imperfect.
pub fn string_to_int(input: &str) -> (i32, bool) {
    let (value, valid) = string_to_int64(input);
    match i32::try_from(value) {
        Ok(value) => (value, valid),
        Err(_) => (if value < 0 { i32::MIN } else { i32::MAX }, false),
    }
}

/// HexStringToInt64: as StringToInt64 in base 16, with an optional "0x" or "0X" after the sign.
pub fn hex_string_to_int64(input: &str) -> (i64, bool) {
    string_to_number(input, 16)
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

/// base/strings/string_number_conversions_unittest.cc at 159.0.8154.112: StringToInt64, HexStringToInt64 and the
/// HexStringToSpan half of HexStringToBytesStringSpan, case for case.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_string_to_int64_cases() {
        let cases: &[(&str, i64, bool)] = &[
            ("0", 0, true),
            ("42", 66, true),
            ("-42", -66, true),
            ("+42", 66, true),
            ("40acd88557b", 4444444448123, true),
            ("7fffffff", i32::MAX as i64, true),
            ("-80000000", i32::MIN as i64, true),
            ("ffffffff", 0xffffffff, true),
            ("DeadBeef", 0xdeadbeef, true),
            ("0x42", 66, true),
            ("-0x42", -66, true),
            ("+0x42", 66, true),
            ("0x40acd88557b", 4444444448123, true),
            ("0x7fffffff", i32::MAX as i64, true),
            ("-0x80000000", i32::MIN as i64, true),
            ("0xffffffff", 0xffffffff, true),
            ("0XDeadBeef", 0xdeadbeef, true),
            ("0x7fffffffffffffff", i64::MAX, true),
            ("-0x8000000000000000", i64::MIN, true),
            ("0x8000000000000000", i64::MAX, false),
            ("-0x8000000000000001", i64::MIN, false),
            ("0x0f", 15, true),
            ("0f", 15, true),
            (" 45", 0x45, false),
            ("\t\n\x0b\x0c\r 0x45", 0x45, false),
            (" 45", 0x45, false),
            ("45 ", 0x45, false),
            ("45:", 0x45, false),
            ("efgh", 0xef, false),
            ("0xefgh", 0xef, false),
            ("hgfe", 0, false),
            ("-", 0, false),
            ("", 0, false),
            ("0x", 0, false),
        ];
        for &(input, output, success) in cases {
            assert_eq!(hex_string_to_int64(input), (output, success), "{input:?}");
        }
        // A NUL and what follows it are junk after the number.
        assert_eq!(hex_string_to_int64("0xc0ffee\09"), (0xc0ffee, false));
    }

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
