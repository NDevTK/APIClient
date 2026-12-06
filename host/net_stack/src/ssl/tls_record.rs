//! The TLS record layer's plaintext records (RFC 8446 §5.1 Record Layer), as BoringSSL's ssl/tls_record.cc
//! frames them before any key is in use.

/// RFC 8446 §5.1 ContentType handshake.
pub const SSL3_RT_HANDSHAKE: u8 = 22;

/// tls_record_version before the version is negotiated: TLS 1.0, "for historical compatibility requirements".
const INITIAL_RECORD_VERSION: u16 = 0x0301;

/// RFC 8446 §5.1: a record's fragment is at most 2^14 bytes.
pub const SSL3_RT_MAX_PLAIN_LENGTH: usize = 1 << 14;

/// `message` (whole handshake messages) as the plaintext handshake records that carry it, each fragment at most
/// SSL3_RT_MAX_PLAIN_LENGTH bytes.
pub fn initial_handshake_records(message: &[u8]) -> Vec<u8> {
    debug_assert!(!message.is_empty(), "a handshake flight is never empty");
    let mut out =
        Vec::with_capacity(message.len() + 5 * message.len().div_ceil(SSL3_RT_MAX_PLAIN_LENGTH));
    for fragment in message.chunks(SSL3_RT_MAX_PLAIN_LENGTH) {
        out.push(SSL3_RT_HANDSHAKE);
        out.extend_from_slice(&INITIAL_RECORD_VERSION.to_be_bytes());
        out.extend_from_slice(&(fragment.len() as u16).to_be_bytes());
        out.extend_from_slice(fragment);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_at_the_fragment_limit() {
        let r = initial_handshake_records(&vec![7u8; SSL3_RT_MAX_PLAIN_LENGTH + 1]);
        assert_eq!(r[..5], [22, 3, 1, 0x40, 0]);
        assert_eq!(r[5 + SSL3_RT_MAX_PLAIN_LENGTH..][..5], [22, 3, 1, 0, 1]);
        assert_eq!(r.len(), SSL3_RT_MAX_PLAIN_LENGTH + 1 + 10);
    }
}
