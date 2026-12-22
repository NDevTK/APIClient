//! Chromium base/base64.cc at 159.0.8154.112 over third_party/modp_b64/modp_b64.cc: base64 with the standard
//! alphabet (RFC 4648 §4), padded on encode. Decoding ignores the bits a final group leaves over, as modp_b64
//! does, so a non-canonical final character decodes.

/// Base64DecodePolicy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base64DecodePolicy {
    /// The input's length is a multiple of four, with at most two '=' at its end, and no whitespace.
    Strict,
    /// https://infra.spec.whatwg.org/#forgiving-base64-decode: padding may be omitted and ASCII whitespace is
    /// removed first.
    Forgiving,
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const CHARPAD: u8 = b'=';

/// kInfraAsciiWhitespace (https://infra.spec.whatwg.org/#ascii-whitespace), which has no vertical tab.
const INFRA_ASCII_WHITESPACE: &[u8] = b"\t\n\x0c\r ";

/// Base64Encode.
pub fn base64_encode(input: &[u8]) -> String {
    let mut output = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let t1 = chunk[0];
        let t2 = chunk.get(1).copied().unwrap_or(0);
        let t3 = chunk.get(2).copied().unwrap_or(0);
        output.push(ALPHABET[usize::from(t1 >> 2)] as char);
        output.push(ALPHABET[usize::from((t1 & 0x03) << 4 | t2 >> 4)] as char);
        output.push(if chunk.len() > 1 {
            ALPHABET[usize::from((t2 & 0x0F) << 2 | t3 >> 6)] as char
        } else {
            CHARPAD as char
        });
        output.push(if chunk.len() > 2 {
            ALPHABET[usize::from(t3 & 0x3F)] as char
        } else {
            CHARPAD as char
        });
    }
    output
}

/// The six bits a character stands for, or None for one outside the alphabet ('=' included).
fn decode_char(c: u8) -> Option<u32> {
    ALPHABET.iter().position(|&a| a == c).map(|v| v as u32)
}

/// do_decode_padding: the length left once the padding is removed, or None when the policy refuses it. A
/// length of 1 modulo 4 never decodes.
fn decode_padding(src: &[u8], policy: Base64DecodePolicy) -> Option<usize> {
    let mut len = src.len();
    let remainder = len % 4;
    if policy == Base64DecodePolicy::Strict && (remainder != 0 || len < 4) {
        return None;
    }
    if remainder == 0 && src[len - 1] == CHARPAD {
        len -= 1;
        if src[len - 1] == CHARPAD {
            len -= 1;
        }
    }
    (len % 4 != 1).then_some(len)
}

/// modp_b64_decode.
fn modp_b64_decode(src: &[u8], policy: Base64DecodePolicy) -> Option<Vec<u8>> {
    if src.is_empty() {
        return Some(Vec::new());
    }
    let len = decode_padding(src, policy)?;
    let mut out = Vec::with_capacity(len / 4 * 3 + 2);
    for group in src[..len].chunks(4) {
        let mut x: u32 = 0;
        for (i, &c) in group.iter().enumerate() {
            x |= decode_char(c)? << (18 - 6 * i);
        }
        let bytes = [(x >> 16) as u8, (x >> 8) as u8, x as u8];
        // Two characters give one byte, three give two, four give three.
        out.extend_from_slice(&bytes[..group.len() - 1]);
    }
    Some(out)
}

/// Base64Decode: the decoded bytes, or None when `input` is not base64 under `policy`.
pub fn base64_decode(input: &[u8], policy: Base64DecodePolicy) -> Option<Vec<u8>> {
    if let Some(out) = modp_b64_decode(input, policy) {
        return Some(out);
    }
    if policy != Base64DecodePolicy::Forgiving {
        return None;
    }
    // Forgiving mode strips whitespace only once a first decode has failed, as whitespace always fails it.
    let without_whitespace: Vec<u8> = input
        .iter()
        .copied()
        .filter(|c| !INFRA_ASCII_WHITESPACE.contains(c))
        .collect();
    modp_b64_decode(&without_whitespace, policy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Base64DecodePolicy::*;

    /// base/base64_unittest.cc at 159.0.8154.112: Basic, ForgivingAndStrictDecode and Binary.
    #[test]
    fn basic() {
        let encoded = base64_encode(b"hello world");
        assert_eq!(encoded, "aGVsbG8gd29ybGQ=");
        assert_eq!(
            base64_decode(encoded.as_bytes(), Strict).unwrap(),
            b"hello world"
        );
    }

    /// An input, its kForgiving decode and its kStrict decode.
    type DecodeCase<'a> = (&'a str, Option<&'a [u8]>, Option<&'a [u8]>);

    #[test]
    fn forgiving_and_strict_decode() {
        let cases: &[DecodeCase] = &[
            // Characters not in the base64 alphabet, and a length of 1 modulo 4, fail in every mode.
            ("abc&", None, None),
            ("ab-d", None, None),
            ("abcde", None, None),
            ("a", None, None),
            // Invalid padding fails.
            ("abcd=", None, None),
            ("abcd==", None, None),
            ("abcd===", None, None),
            ("abcd====", None, None),
            ("abcd==============", None, None),
            ("abcde===", None, None),
            ("=", None, None),
            ("====", None, None),
            // Inputs that are multiples of 4 succeed.
            ("abcd", Some(b"i\xB7\x1D"), Some(b"i\xB7\x1D")),
            ("abc=", Some(b"i\xB7"), Some(b"i\xB7")),
            (
                "abcdefgh",
                Some(b"i\xB7\x1Dy\xF8!"),
                Some(b"i\xB7\x1Dy\xF8!"),
            ),
            // Forgiving mode allows omitting padding when the length is not 1 modulo 4.
            ("abcdef", Some(b"i\xB7\x1Dy"), None),
            ("abc", Some(b"i\xB7"), None),
            ("ab", Some(b"i"), None),
            // Forgiving mode strips ASCII whitespace.
            (" a bcd", Some(b"i\xB7\x1D"), None),
            ("ab\t\tc=", Some(b"i\xB7"), None),
            ("ab c\ndefgh", Some(b"i\xB7\x1Dy\xF8!"), None),
            ("a\tb\nc\x0c d\r", Some(b"i\xB7\x1D"), None),
            (
                "this should fail",
                Some(b"\xB6\x18\xAC\xB2\x1A.\x95\xD7\xDA\x8A"),
                None,
            ),
            // A vertical tab is not whitespace to strip.
            ("ab\x0bcd", None, None),
            ("", Some(b""), Some(b"")),
        ];
        for &(input, forgiving, strict) in cases {
            assert_eq!(
                base64_decode(input.as_bytes(), Forgiving).as_deref(),
                forgiving,
                "forgiving {input:?}"
            );
            assert_eq!(
                base64_decode(input.as_bytes(), Strict).as_deref(),
                strict,
                "strict {input:?}"
            );
        }
    }

    #[test]
    fn binary() {
        let data = [0x00, 0x01, 0xFE, 0xFF];
        let binary_encoded = base64_encode(&data);
        assert_eq!(
            base64_decode(binary_encoded.as_bytes(), Strict).unwrap(),
            data
        );
        assert_eq!(base64_decode(b"invalid base64!", Strict), None);
    }

    /// This port's own: a non-canonical final character decodes, its leftover bits dropped, as modp_b64 does.
    #[test]
    fn non_canonical_final_character() {
        assert_eq!(base64_decode(b"Zh==", Strict).unwrap(), b"f");
        assert_eq!(base64_decode(b"Zg=a", Strict), None);
    }
}
