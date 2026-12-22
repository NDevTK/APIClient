//! base/strings/string_util_unittest.cc at 159.0.8154.112: IsStringUTF8, with its helpers
//! TestStructurallyValidUtf8, TestStructurallyInvalidUtf8 and TestNoncharacters.

use super::string_util::{is_string_utf8, is_string_utf8_allowing_noncharacters};

fn test_structurally_valid_utf8(f: fn(&[u8]) -> bool) {
    assert!(f(b"abc"));
    assert!(f(b"\xC2\x81"));
    assert!(f(b"\xE1\x80\xBF"));
    assert!(f(b"\xF1\x80\xA0\xBF"));
    assert!(f(b"\xF1\x80\xA0\xBF"));
    assert!(f(b"a\xC2\x81\xE1\x80\xBF\xF1\x80\xA0\xBF"));
    // U+FEFF used as UTF-8 BOM.
    assert!(f(b"\xEF\xBB\xBFabc"));
    // Embedded nulls in canonical UTF-8 representation.
    assert!(f(b"embedded\0null"));
}

fn test_structurally_invalid_utf8(f: fn(&[u8]) -> bool) {
    let invalid: &[&[u8]] = &[
        // Invalid encoding of U+1FFFE (0x8F instead of 0x9F).
        b"\xF0\x8F\xBF\xBE",
        // Surrogate code points.
        b"\xED\xA0\x80\xED\xBF\xBF",
        b"\xED\xA0\x8F",
        b"\xED\xBF\xBF",
        // Overlong sequences.
        b"\xC0\x80",
        b"\xC1\x80\xC1\x81",
        b"\xE0\x80\x80",
        b"\xE0\x82\x80",
        b"\xE0\x9F\xBF",
        b"\xF0\x80\x80\x8D",
        b"\xF0\x80\x82\x91",
        b"\xF0\x80\xA0\x80",
        b"\xF0\x8F\xBB\xBF",
        b"\xF8\x80\x80\x80\xBF",
        b"\xFC\x80\x80\x80\xA0\xA5",
        // Beyond U+10FFFF.
        b"\xF4\x90\x80\x80",
        b"\xF8\xA0\xBF\x80\xBF",
        b"\xFC\x9C\xBF\x80\xBF\x80",
        // BOM in UTF-16(BE|LE).
        b"\xFE\xFF",
        b"\xFF\xFE",
        // Strings in legacy encodings.
        b"caf\xE9",
        b"\xB0\xA1\xB0\xA2",
        b"\xA7\x41\xA6\x6E",
        b"\x93abc\x94",
        b"\xD9\xEE\xE4\xEE",
        b"\xE3\xE5\xE9\xDC",
        // BOM in UTF-32(BE|LE).
        b"\x00\x00\xFE\xFF",
        b"\xFF\xFE\x00\x00",
    ];
    for s in invalid {
        assert!(!f(s), "{s:x?}");
    }
}

fn test_noncharacters(f: fn(&[u8]) -> bool, expected_result: bool) {
    let mut noncharacters: Vec<Vec<u8>> = vec![
        b"\xEF\xB7\x90".to_vec(), // U+FDD0
        b"\xEF\xB7\x9F".to_vec(), // U+FDDF
        b"\xEF\xB7\xAF".to_vec(), // U+FDEF
        b"\xEF\xBF\xBE".to_vec(), // U+FFFE
        b"\xEF\xBF\xBF".to_vec(), // U+FFFF
    ];
    // U+01FFFE and U+01FFFF through U+10FFFE and U+10FFFF, as the test spells them out.
    for plane in 1u32..=0x10 {
        for low in [0xFFFEu32, 0xFFFF] {
            let c = char::from_u32((plane << 16) | low).expect("a scalar value");
            noncharacters.push(c.to_string().into_bytes());
        }
    }
    assert_eq!(noncharacters.len(), 37);
    for s in &noncharacters {
        assert_eq!(f(s), expected_result, "{s:x?}");
    }
}

#[test]
fn is_string_utf8_test() {
    test_structurally_valid_utf8(is_string_utf8);
    test_structurally_invalid_utf8(is_string_utf8);
    test_noncharacters(is_string_utf8, false);

    test_structurally_valid_utf8(is_string_utf8_allowing_noncharacters);
    test_structurally_invalid_utf8(is_string_utf8_allowing_noncharacters);
    test_noncharacters(is_string_utf8_allowing_noncharacters, true);
}
