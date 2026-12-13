//! quiche/http2/test_tools/random_util.cc at 0b2bc13f: random header names and values for tests.

use super::http2_random::Http2Random;

/// A lowercase name of `len` characters: letters, then for a name of 8 or more, letters, digits and dashes after
/// the first four.
pub fn generate_http2_header_name(len: usize, rng: &mut Http2Random) -> Vec<u8> {
    const ALPHA_LC: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
    if len < 8 {
        return rng.rand_string_with_alphabet(len, ALPHA_LC);
    }
    const ALPHANUMDASH_LC: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789-";
    let mut name = rng.rand_string_with_alphabet(4, ALPHA_LC);
    name.extend(rng.rand_string_with_alphabet(len - 4, ALPHANUMDASH_LC));
    name
}

/// `len` characters of the web-safe base64 alphabet.
pub fn generate_web_safe_string(len: usize, rng: &mut Http2Random) -> Vec<u8> {
    const WEBSAFE64: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ-_";
    rng.rand_string_with_alphabet(len, WEBSAFE64)
}
