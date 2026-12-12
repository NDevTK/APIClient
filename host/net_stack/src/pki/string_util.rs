//! BoringSSL pki/string_util.cc, the functions this port calls. Its IsAscii is `<[u8]>::is_ascii` (a byte above
//! 127 is not ASCII in both), its IsEqualNoCase `eq_ignore_ascii_case` (OPENSSL_tolower folds ASCII only), and
//! its StartsWith and EndsWith are the slice's own.

/// HexEncode: two uppercase hex digits per byte.
pub fn hex_encode(data: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut ret = String::with_capacity(data.len() * 2);
    for &b in data {
        ret.push(char::from(HEX[usize::from(b >> 4)]));
        ret.push(char::from(HEX[usize::from(b & 0xf)]));
    }
    ret
}

/// SplitString: the pieces of `s` between each `split_char`, empty pieces kept; none for an empty `s`, where
/// `str::split` would give one empty piece.
pub fn split_string(s: &str, split_char: char) -> Vec<&str> {
    if s.is_empty() {
        return Vec::new();
    }
    s.split(split_char).collect()
}

/// pki/string_util_unittest.cc at b780f192: IsAscii (as `<[u8]>::is_ascii`), IsEqualNoCase (as
/// `eq_ignore_ascii_case`), SplitString and HexEncode.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_ascii() {
        assert!(b"".is_ascii());
        assert!(b"mail.google.com".is_ascii());
        assert!(b"mail.google.com\x7F".is_ascii());
        assert!(!b"mail.google.com\x80".is_ascii());
        assert!(!b"mail.google.com\xFF".is_ascii());
    }

    #[test]
    fn is_equal_no_case() {
        assert!(b"".eq_ignore_ascii_case(b""));
        assert!(b"mail.google.com".eq_ignore_ascii_case(b"maIL.GOoGlE.cOm"));
        assert!(b"MAil~-.google.cOm".eq_ignore_ascii_case(b"maIL~-.gOoGlE.CoM"));
        assert!(b"mail\x80.google.com".eq_ignore_ascii_case(b"maIL\x80.GOoGlE.cOm"));
        assert!(b"mail\xFF.google.com".eq_ignore_ascii_case(b"maIL\xFF.GOoGlE.cOm"));
        assert!(!b"mail.google.co".eq_ignore_ascii_case(b"maIL.GOoGlE.cOm"));
        assert!(!b"mail.google.com".eq_ignore_ascii_case(b"maIL.GOoGlE.cO"));
    }

    #[test]
    fn split_string_cases() {
        let none: Vec<&str> = Vec::new();
        assert_eq!(split_string("", ','), none);
        assert_eq!(split_string("a", ','), ["a"]);
        assert_eq!(split_string("abc", ','), ["abc"]);
        assert_eq!(split_string(",", ','), ["", ""]);
        assert_eq!(split_string("a,", ','), ["a", ""]);
        assert_eq!(split_string("abc,", ','), ["abc", ""]);
        assert_eq!(split_string(",a", ','), ["", "a"]);
        assert_eq!(split_string(",abc", ','), ["", "abc"]);
        assert_eq!(split_string("a,b", ','), ["a", "b"]);
        assert_eq!(split_string("abc,def", ','), ["abc", "def"]);
        assert_eq!(split_string("a,,b", ','), ["a", "", "b"]);
        assert_eq!(split_string("abc,,def", ','), ["abc", "", "def"]);
    }

    #[test]
    fn hex_encode_cases() {
        assert_eq!(hex_encode(&[]), "");
        assert_eq!(
            hex_encode(&[0x01, 0xff, 0x02, 0xfe, 0x03, 0x80, 0x81]),
            "01FF02FE038081"
        );
    }
}
