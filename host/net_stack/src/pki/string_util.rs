//! BoringSSL pki/string_util.cc, the functions this port calls. Its IsAscii is `<[u8]>::is_ascii` (a byte above
//! 127 is not ASCII in both), and its StartsWith and EndsWith are the slice's own.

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

/// pki/string_util_unittest.cc at b780f192: IsAscii (as `<[u8]>::is_ascii`) and HexEncode.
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
    fn hex_encode_cases() {
        assert_eq!(hex_encode(&[]), "");
        assert_eq!(
            hex_encode(&[0x01, 0xff, 0x02, 0xfe, 0x03, 0x80, 0x81]),
            "01FF02FE038081"
        );
    }
}
