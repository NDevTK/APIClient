//! The TLS 1.3 key schedule (RFC 8446 §7.1 Key Schedule, §7.3 Traffic Key Calculation, §4.4.4 Finished), as
//! BoringSSL's ssl/tls13_enc.cc runs it: one running secret advanced by HKDF-Extract, and every traffic secret,
//! key, IV and Finished key drawn from it with HKDF-Expand-Label over a transcript hash.

use hkdf::Hkdf;
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest as _, Sha256, Sha384};

/// The hash a cipher suite names for its PRF (RFC 8446 §B.4 Cipher Suites): SHA-256, or SHA-384 for
/// TLS_AES_256_GCM_SHA384.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Digest {
    Sha256,
    Sha384,
}

impl Digest {
    pub fn output_len(self) -> usize {
        match self {
            Digest::Sha256 => 32,
            Digest::Sha384 => 48,
        }
    }

    pub fn hash(self, data: &[u8]) -> Vec<u8> {
        match self {
            Digest::Sha256 => Sha256::digest(data).to_vec(),
            Digest::Sha384 => Sha384::digest(data).to_vec(),
        }
    }

    pub fn hmac(self, key: &[u8], data: &[u8]) -> Vec<u8> {
        fn run<M: Mac + KeyInit>(key: &[u8], data: &[u8]) -> Vec<u8> {
            let mut m =
                <M as KeyInit>::new_from_slice(key).expect("HMAC takes a key of any length");
            m.update(data);
            m.finalize().into_bytes().to_vec()
        }
        match self {
            Digest::Sha256 => run::<Hmac<Sha256>>(key, data),
            Digest::Sha384 => run::<Hmac<Sha384>>(key, data),
        }
    }

    /// RFC 5869 §2.2 HKDF-Extract.
    pub(crate) fn extract(self, salt: &[u8], ikm: &[u8]) -> Vec<u8> {
        match self {
            Digest::Sha256 => Hkdf::<Sha256>::extract(Some(salt), ikm).0.to_vec(),
            Digest::Sha384 => Hkdf::<Sha384>::extract(Some(salt), ikm).0.to_vec(),
        }
    }

    /// RFC 5869 §2.3 HKDF-Expand of `prk`, which is always a secret of this digest's length.
    pub(crate) fn expand(self, prk: &[u8], info: &[u8], len: usize) -> Vec<u8> {
        debug_assert_eq!(
            prk.len(),
            self.output_len(),
            "an HKDF PRK is the running secret, of the digest's length"
        );
        let mut okm = vec![0u8; len];
        let ok = match self {
            Digest::Sha256 => {
                Hkdf::<Sha256>::from_prk(prk).map(|h| h.expand(info, &mut okm).is_ok())
            }
            Digest::Sha384 => {
                Hkdf::<Sha384>::from_prk(prk).map(|h| h.expand(info, &mut okm).is_ok())
            }
        };
        assert!(
            matches!(ok, Ok(true)),
            "HKDF-Expand of {len} bytes from a {}-byte PRK",
            prk.len()
        );
        okm
    }
}

/// RFC 8446 §7.1 HKDF-Expand-Label: the HkdfLabel of `len`, "tls13 " + `label`, and `context`.
pub fn hkdf_expand_label(
    digest: Digest,
    secret: &[u8],
    label: &str,
    context: &[u8],
    len: usize,
) -> Vec<u8> {
    let mut info = Vec::with_capacity(4 + 6 + label.len() + context.len());
    info.extend_from_slice(
        &u16::try_from(len)
            .expect("an HkdfLabel length is 16 bits")
            .to_be_bytes(),
    );
    info.push(u8::try_from(6 + label.len()).expect("a TLS 1.3 label is at most 255 bytes"));
    info.extend_from_slice(b"tls13 ");
    info.extend_from_slice(label.as_bytes());
    info.push(u8::try_from(context.len()).expect("a label's context is a hash"));
    info.extend_from_slice(context);
    digest.expand(secret, &info, len)
}

/// The running secret: Early Secret, then Handshake Secret, then Master Secret (SSL_HANDSHAKE::secret).
pub struct KeySchedule {
    digest: Digest,
    secret: Vec<u8>,
}

impl KeySchedule {
    /// tls13_init_key_schedule: Early Secret = HKDF-Extract(0, PSK), the PSK all zeros without resumption.
    pub fn new(digest: Digest, psk: Option<&[u8]>) -> Self {
        let zeros = vec![0u8; digest.output_len()];
        let psk = psk.unwrap_or(&zeros);
        debug_assert_eq!(
            psk.len(),
            digest.output_len(),
            "a resumption PSK is the session's hash length"
        );
        Self {
            digest,
            secret: digest.extract(&zeros, psk),
        }
    }

    pub fn digest(&self) -> Digest {
        self.digest
    }

    /// tls13_advance_key_schedule: Derive-Secret(secret, "derived", "") as the salt of HKDF-Extract over `ikm`,
    /// the (EC)DHE shared secret for the Handshake Secret and zeros for the Master Secret.
    pub fn advance(&mut self, ikm: &[u8]) {
        let empty = self.digest.hash(&[]);
        let salt = hkdf_expand_label(
            self.digest,
            &self.secret,
            "derived",
            &empty,
            self.digest.output_len(),
        );
        self.secret = self.digest.extract(&salt, ikm);
    }

    /// Advances to the Master Secret, whose input is a string of zeros.
    pub fn advance_to_master(&mut self) {
        let zeros = vec![0u8; self.digest.output_len()];
        self.advance(&zeros);
    }

    /// RFC 8446 §7.1 Derive-Secret over the transcript hash a caller computed at the message the label names.
    pub fn derive_secret(&self, label: &str, transcript_hash: &[u8]) -> Vec<u8> {
        debug_assert_eq!(
            transcript_hash.len(),
            self.digest.output_len(),
            "a transcript hash of the suite's digest"
        );
        hkdf_expand_label(
            self.digest,
            &self.secret,
            label,
            transcript_hash,
            self.digest.output_len(),
        )
    }
}

/// The labels tls13_enc.cc derives traffic secrets under.
pub const CLIENT_HANDSHAKE_TRAFFIC: &str = "c hs traffic";
pub const SERVER_HANDSHAKE_TRAFFIC: &str = "s hs traffic";
pub const CLIENT_APPLICATION_TRAFFIC: &str = "c ap traffic";
pub const SERVER_APPLICATION_TRAFFIC: &str = "s ap traffic";
pub const EXPORTER_MASTER: &str = "exp master";
pub const RESUMPTION_MASTER: &str = "res master";

/// RFC 8446 §7.3: a traffic secret's write key and IV for an AEAD of `key_len` bytes and a 12-byte nonce.
pub fn traffic_key(digest: Digest, secret: &[u8], key_len: usize) -> (Vec<u8>, Vec<u8>) {
    (
        hkdf_expand_label(digest, secret, "key", &[], key_len),
        hkdf_expand_label(digest, secret, "iv", &[], 12),
    )
}

/// RFC 8446 §7.2 Updating Traffic Secrets: application_traffic_secret_N+1 (tls13_rotate_traffic_key).
pub fn next_traffic_secret(digest: Digest, secret: &[u8]) -> Vec<u8> {
    hkdf_expand_label(digest, secret, "traffic upd", &[], digest.output_len())
}

/// RFC 8446 §4.4.4: verify_data = HMAC(finished_key, transcript hash), finished_key from the base key (a
/// handshake traffic secret, or a binder key for a PSK binder).
pub fn verify_data(digest: Digest, base_key: &[u8], transcript_hash: &[u8]) -> Vec<u8> {
    let finished_key = hkdf_expand_label(digest, base_key, "finished", &[], digest.output_len());
    digest.hmac(&finished_key, transcript_hash)
}

/// RFC 8446 §4.6.1: a ticket's PSK from the resumption master secret and its nonce (tls13_derive_session_psk).
pub fn session_psk(digest: Digest, resumption_master_secret: &[u8], nonce: &[u8]) -> Vec<u8> {
    hkdf_expand_label(
        digest,
        resumption_master_secret,
        "resumption",
        nonce,
        digest.output_len(),
    )
}

/// tls13_psk_binder for a resumption PSK (RFC 8446 §4.2.11.2 PSK Binder): the Finished-style MAC under the
/// session's binder key ("res binder" from the Early Secret of its PSK) over the hash, in the session's digest,
/// of `transcript` and the ClientHello `client_hello` (its body) truncated by `binders_len` bytes, the binders
/// list with its length prefix.
pub fn tls13_psk_binder(
    session: &super::ssl_session::SslSession,
    transcript: &super::ssl_transcript::SslTranscript,
    client_hello: &[u8],
    binders_len: usize,
) -> Vec<u8> {
    let digest = tls13_digest(session.cipher);
    let binder_key = KeySchedule::new(digest, Some(&session.secret))
        .derive_secret("res binder", &digest.hash(&[]));
    assert!(
        client_hello.len() >= binders_len && client_hello.len() <= 0xff_ffff,
        "a ClientHello of {} bytes holds its {binders_len}-byte binders",
        client_hello.len()
    );
    let len = client_hello.len().to_be_bytes();
    let header = [
        super::client_hello::SSL3_MT_CLIENT_HELLO,
        len[len.len() - 3],
        len[len.len() - 2],
        len[len.len() - 1],
    ];
    let truncated = &client_hello[..client_hello.len() - binders_len];
    let context = transcript.hash_with(digest, &[&header, truncated]);
    verify_data(digest, &binder_key, &context)
}

/// evp_aead_direction_t.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Open,
    Seal,
}

/// ssl_get_handshake_digest for a TLS 1.3 suite (RFC 8446 §B.4): SHA-384 for TLS_AES_256_GCM_SHA384.
pub fn tls13_digest(cipher: u16) -> Digest {
    if cipher == super::ssl_aead_ctx::TLS1_3_AES_256_GCM_SHA384 {
        Digest::Sha384
    } else {
        Digest::Sha256
    }
}

/// tls13_set_traffic_key: `cipher`'s record protection keyed from `secret` (§7.3) installed for `direction`,
/// and the secret kept for a later KeyUpdate.
pub fn tls13_set_traffic_key(
    s3: &mut super::tls_record::Ssl3State,
    direction: Direction,
    cipher: u16,
    secret: &[u8],
) -> Result<(), super::tls_record::SslError> {
    use super::ssl_aead_ctx::SslAeadContext;
    use super::tls_record::RecordCipher;
    let (key, iv) = traffic_key(
        tls13_digest(cipher),
        secret,
        SslAeadContext::key_len(cipher),
    );
    let record_cipher = RecordCipher::Tls13(SslAeadContext::tls13(cipher, &key, &iv));
    match direction {
        Direction::Open => {
            s3.set_read_state(record_cipher)?;
            s3.read_traffic_secret = secret.to_vec();
        }
        Direction::Seal => {
            s3.set_write_state(record_cipher)?;
            s3.write_traffic_secret = secret.to_vec();
        }
    }
    Ok(())
}

/// tls13_rotate_traffic_key (§7.2): the next application traffic secret in `direction`, installed.
pub fn tls13_rotate_traffic_key(
    s3: &mut super::tls_record::Ssl3State,
    direction: Direction,
) -> Result<(), super::tls_record::SslError> {
    let cipher = s3
        .established_session
        .as_ref()
        .expect("keys rotate after the handshake")
        .cipher;
    let current = match direction {
        Direction::Open => &s3.read_traffic_secret,
        Direction::Seal => &s3.write_traffic_secret,
    };
    let next = next_traffic_secret(tls13_digest(cipher), current);
    tls13_set_traffic_key(s3, direction, cipher, &next)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 8448 §4 Resumed 0-RTT Handshake: the binder of the ClientHello that offers §3's ticket, over an
    /// empty transcript and the hello truncated before its binders list (one 32-byte binder).
    #[test]
    fn rfc8448_psk_binder() {
        let file = include_str!("testdata/rfc8448_resumed_0rtt.txt");
        let hello = crate::ssl::test_vector(file, "client_hello");
        let session = super::super::ssl_session::SslSession {
            cipher: super::super::ssl_aead_ctx::TLS1_3_AES_128_GCM_SHA256,
            secret: crate::ssl::test_vector(
                include_str!("testdata/rfc8448_simple_1rtt_messages.txt"),
                "ticket_psk",
            ),
            ..Default::default()
        };
        let binders_len = 2 + 1 + 32;
        let truncated = &hello[..hello.len() - binders_len];
        let transcript = super::super::ssl_transcript::SslTranscript::new();
        assert_eq!(
            transcript.hash_with(Digest::Sha256, &[truncated]),
            crate::ssl::test_vector(file, "binder_hash")
        );
        let binder = tls13_psk_binder(&session, &transcript, &hello[4..], binders_len);
        assert_eq!(binder, crate::ssl::test_vector(file, "binder"));
        assert_eq!(binder, hello[hello.len() - 32..]);
    }

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    /// RFC 8448 §3 Simple 1-RTT Handshake, every key schedule value it prints for the client's and server's
    /// handshake and application secrets (TLS_AES_128_GCM_SHA256, x25519).
    #[test]
    fn rfc8448_simple_1rtt() {
        let d = Digest::Sha256;
        let mut ks = KeySchedule::new(d, None);
        assert_eq!(
            ks.secret,
            hex("33ad0a1c607ec03b09e6cd9893680ce210adf300aa1f2660e1b22e10f170f92a")
        );
        ks.advance(&hex(
            "8bd4054fb55b9d63fdfbacf9f04b9f0d35e6d63f537563efd46272900f89492d",
        ));
        assert_eq!(
            ks.secret,
            hex("1dc826e93606aa6fdc0aadc12f741b01046aa6b99f691ed221a9f0ca043fbeac")
        );
        let hello_hash = hex("860c06edc07858ee8e78f0e7428c58edd6b43f2ca3e6e95f02ed063cf0e1cad8");
        assert_eq!(
            ks.derive_secret(CLIENT_HANDSHAKE_TRAFFIC, &hello_hash),
            hex("b3eddb126e067f35a780b3abf45e2d8f3b1a950738f52e9600746a0e27a55a21")
        );
        let server_hs = ks.derive_secret(SERVER_HANDSHAKE_TRAFFIC, &hello_hash);
        assert_eq!(
            server_hs,
            hex("b67b7d690cc16c4e75e54213cb2d37b4e9c912bcded9105d42befd59d391ad38")
        );
        let (key, iv) = traffic_key(d, &server_hs, 16);
        assert_eq!(
            (key, iv),
            (
                hex("3fce516009c21727d0f2e4e86ee403bc"),
                hex("5d313eb2671276ee13000b30")
            )
        );
        assert_eq!(
            hkdf_expand_label(d, &server_hs, "finished", &[], 32),
            hex("008d3b66f816ea559f96b537e885c31fc068bf492c652f01f288a1d8cdc19fc8")
        );
        ks.advance_to_master();
        assert_eq!(
            ks.secret,
            hex("18df06843d13a08bf2a449844c5f8a478001bc4d4c627984d5a41da8d0402919")
        );
        let server_finished_hash =
            hex("9608102a0f1ccc6db6250b7b7e417b1a000eaada3daae4777a7686c9ff83df13");
        assert_eq!(
            ks.derive_secret(CLIENT_APPLICATION_TRAFFIC, &server_finished_hash),
            hex("9e40646ce79a7f9dc05af8889bce6552875afa0b06df0087f792ebb7c17504a5")
        );
        assert_eq!(
            ks.derive_secret(SERVER_APPLICATION_TRAFFIC, &server_finished_hash),
            hex("a11af9f05531f856ad47116b45a950328204b4f44bfb6b3a4b4f1f3fcb631643")
        );
        assert_eq!(
            ks.derive_secret(EXPORTER_MASTER, &server_finished_hash),
            hex("fe22f881176eda18eb8f44529e6792c50c9a3f89452f68d8ae311b4309d3cf50")
        );
    }

    #[test]
    fn sha384_lengths() {
        let mut ks = KeySchedule::new(Digest::Sha384, None);
        ks.advance(&[7u8; 32]);
        assert_eq!(
            ks.derive_secret("c hs traffic", &Digest::Sha384.hash(b"x"))
                .len(),
            48
        );
        assert_eq!(traffic_key(Digest::Sha384, &[1u8; 48], 32).0.len(), 32);
    }
}
