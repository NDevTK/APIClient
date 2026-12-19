//! TLS 1.2's key derivation, as BoringSSL's ssl/t1_enc.cc runs it for a client: the PRF (RFC 5246 §5 HMAC and
//! the Pseudorandom Function), the master secret (§8.1 Computing the Master Secret, or RFC 7627 §4 Extended
//! Master Secret over the session hash), and the key block that keys each direction's record protection (§6.3
//! Key Calculation).

use super::handshake::SslHandshake;
use super::ssl_aead_ctx::SslAeadContext;
use super::tls_record::{RecordCipher, Ssl3State, SslError};
use super::tls13_enc::Direction;
use crate::crypto::fipsmodule::digest::EvpMd;
use crate::crypto::fipsmodule::hmac::hmac;

/// SSL3_MASTER_SECRET_SIZE: a TLS 1.2 master secret is 48 bytes (RFC 5246 §8.1).
pub const SSL3_MASTER_SECRET_SIZE: usize = 48;

/// tls1_prf (CRYPTO_tls1_prf for TLS 1.2): PRF(secret, label, seed1 + seed2) = P_<hash>(secret, label + seed),
/// where P_hash chains A(i) = HMAC(secret, A(i-1)) from A(0) = seed and outputs HMAC(secret, A(i) + seed) until
/// `out_len` bytes are produced.
pub fn tls1_prf(
    digest: EvpMd,
    out_len: usize,
    secret: &[u8],
    label: &[u8],
    seed1: &[u8],
    seed2: &[u8],
) -> Vec<u8> {
    let seed = [label, seed1, seed2].concat();
    let mut out = Vec::with_capacity(out_len + digest.size());
    let mut a = hmac(digest, secret, &seed);
    while out.len() < out_len {
        out.extend(hmac(digest, secret, &[a.as_slice(), &seed].concat()));
        a = hmac(digest, secret, &a);
    }
    out.truncate(out_len);
    out
}

/// tls1_generate_master_secret: with extended_master_secret negotiated, PRF(premaster, "extended master
/// secret", session_hash), the transcript hash through ClientKeyExchange; otherwise PRF(premaster, "master
/// secret", client_random + server_random). The PRF hash is the transcript's.
pub fn tls1_generate_master_secret(hs: &SslHandshake, s3: &Ssl3State, premaster: &[u8]) -> Vec<u8> {
    let digest = hs
        .transcript
        .digest()
        .expect("the hash is chosen at ServerHello");
    if hs.extended_master_secret {
        tls1_prf(
            digest,
            SSL3_MASTER_SECRET_SIZE,
            premaster,
            b"extended master secret",
            &hs.transcript.get_hash(),
            &[],
        )
    } else {
        tls1_prf(
            digest,
            SSL3_MASTER_SECRET_SIZE,
            premaster,
            b"master secret",
            &hs.hello.client_random,
            &s3.server_random,
        )
    }
}

/// tls1_change_cipher_state (tls1_configure_aead): the key block, PRF(master_secret, "key expansion",
/// server_random + client_random) over the handshake session's secret, computed once per handshake, is cut into client and server MAC keys, keys
/// and fixed IVs, and `direction`'s half keys the next record protection. The client seals with the client
/// write keys and opens with the server's.
pub fn tls1_change_cipher_state(
    s3: &mut Ssl3State,
    hs: &mut SslHandshake,
    direction: Direction,
) -> Result<(), SslError> {
    let session = hs.handshake_session();
    let (suite, cipher) = (
        session.cipher,
        super::cipher_suites::tls12_cipher(session.cipher)
            .expect("the server's suite was checked at ServerHello"),
    );
    let (key_len, mac_len, iv_len) = SslAeadContext::tls12_key_lengths(suite);
    let size = 2 * (mac_len + key_len + iv_len);
    if hs.key_block.is_empty() {
        hs.key_block = tls1_prf(
            cipher.prf,
            size,
            &session.secret,
            b"key expansion",
            &s3.server_random,
            &hs.hello.client_random,
        );
    }
    debug_assert_eq!(hs.key_block.len(), size, "one key block per handshake");
    let block = &hs.key_block;
    let (mac, key, iv) = match direction {
        Direction::Seal => (
            &block[..mac_len],
            &block[2 * mac_len..2 * mac_len + key_len],
            &block[2 * (mac_len + key_len)..2 * (mac_len + key_len) + iv_len],
        ),
        Direction::Open => (
            &block[mac_len..2 * mac_len],
            &block[2 * mac_len + key_len..2 * (mac_len + key_len)],
            &block[2 * (mac_len + key_len) + iv_len..],
        ),
    };
    let record_cipher = RecordCipher::Tls12(SslAeadContext::tls12(suite, key, mac, iv));
    match direction {
        Direction::Open => s3.set_read_state(record_cipher),
        Direction::Seal => s3.set_write_state(record_cipher),
    }
}

/// SSLTranscript::GetFinishedMAC at TLS 1.2 (RFC 5246 §7.4.9 Finished): 12 bytes of PRF(master_secret,
/// "server finished" or "client finished", the transcript hash so far).
pub fn tls12_finished_mac(hs: &SslHandshake, master_secret: &[u8], from_server: bool) -> Vec<u8> {
    const K_FINISHED_LEN: usize = 12;
    let digest = hs
        .transcript
        .digest()
        .expect("the hash is chosen at ServerHello");
    let label: &[u8] = if from_server {
        b"server finished"
    } else {
        b"client finished"
    };
    tls1_prf(
        digest,
        K_FINISHED_LEN,
        master_secret,
        label,
        &hs.transcript.get_hash(),
        &[],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    /// BoringSSL's TLS12-KDF KAT (crypto/fipsmodule/self_check/self_check.cc.inc at b780f192): P_SHA256 with the
    /// label "FIPS self test" and its terminating zero byte.
    #[test]
    fn boringssl_tls12_kdf_kat() {
        let out = tls1_prf(
            EvpMd::Sha256,
            32,
            &hex("c5438ee26fd4acbd259fc91855dc69bf884ee29322fcbfd2966a4623d42ec781"),
            b"FIPS self test\0",
            &hex("8f0de8b6908fb1d26d51f47918635165"),
            &hex("7d241a9d3c59bf3c311e2b21418d3281"),
        );
        assert_eq!(
            out,
            hex("ee4acd3fa3d355899e6ff138469d2b33aa7fc47f51858af31384bf536a653751")
        );
    }

    /// Output longer than one block continues the A(i) chain, so a prefix is the shorter output.
    #[test]
    fn output_lengths() {
        let long = tls1_prf(EvpMd::Sha384, 104, b"s", b"l", b"a", b"b");
        assert_eq!(long.len(), 104);
        assert_eq!(
            tls1_prf(EvpMd::Sha384, 50, b"s", b"l", b"a", b"b"),
            long[..50]
        );
        assert_eq!(
            tls1_prf(EvpMd::Sha384, 50, b"s", b"l", b"ab", b""),
            long[..50]
        );
    }
}
