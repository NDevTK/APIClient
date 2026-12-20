//! quiche/quic/core/crypto/crypto_utils_test.cc at 0b2bc13f, and RFC 9001 Appendix A's keys, Retry and
//! ChaCha20-Poly1305 short header packet as the port's own cases (A.2 and A.3, whole Initial packets, are read
//! and written in quic_framer_test.rs). Not ported: HandshakeFailureReasonToString (gQUIC's handshake),
//! AuthTagLengths (QuicEncrypter::Create, gQUIC's QuicTag-keyed factory), GetSSLErrorStack (no BoringSSL error
//! queue), and ValidateChosenVersion and ValidateServerVersions*, which land with the TLS handshake.

use super::chacha20_poly1305_tls_encrypter::ChaCha20Poly1305TlsEncrypter;
use super::crypto_utils::{
    create_initial_obfuscators, generate_header_protection_key, generate_next_key_phase_secret,
    initialize_crypter_secrets, populate_initial_obfuscators, validate_retry_integrity_tag,
};
use super::quic_crypter::QuicCrypter;
use super::quic_encrypter::QuicEncrypter;
use crate::crypto::fipsmodule::digest::EvpMd;
use crate::quiche::quic::core::quic_connection_id::QuicConnectionId;
use crate::quiche::quic::core::quic_constants::RETRY_INTEGRITY_TAG_LENGTH;
use crate::quiche::quic::core::quic_types::Perspective;
use crate::quiche::quic::core::quic_versions::{
    ParsedQuicVersion, all_supported_versions_with_tls,
};
use crate::quiche::quic::test_tools::quic_test_utils::hex_string_to_bytes;

#[test]
fn validate_crypto_labels() {
    // The expected keys below are those of the HTTP/3 versions.
    assert_eq!(3, all_supported_versions_with_tls().len());
    // draft-ietf-quic-tls-29 A.1's, RFC 9001 A.1's and draft-ietf-quic-v2-08's server keys.
    let draft_29_key = hex_string_to_bytes("149d0b1662ab871fbe63c49b5e655a5d");
    let v1_key = hex_string_to_bytes("cf3a5331653c364c88f0f379b6067e37");
    let v2_08_key = hex_string_to_bytes("82db637861d55e1d011f19ea71d5d2a7");
    // The connection ID of both documents.
    let cid = QuicConnectionId::new(&hex_string_to_bytes("8394c8f03e515708"));
    for version in all_supported_versions_with_tls() {
        let expected_key = if version == ParsedQuicVersion::draft29() {
            &draft_29_key
        } else if version == ParsedQuicVersion::rfc_v1() {
            &v1_key
        } else {
            &v2_08_key
        };
        let crypters = create_initial_obfuscators(Perspective::IS_SERVER, version, &cid)
            .expect("an IETF version's crypters");
        assert_eq!(expected_key.as_slice(), crypters.encrypter.get_key());
    }
}

/// NextKeyPhaseOnItself: quiche checks the next secret written over the current one, which a Rust borrow cannot
/// alias; the secret written into a copy of the current one stands for it.
#[test]
fn next_key_phase_on_itself() {
    let mut start_secret: Vec<u8> = (1..=16).collect();
    let mut separate_result = vec![0u8; start_secret.len()];
    assert!(generate_next_key_phase_secret(
        EvpMd::Sha256,
        ParsedQuicVersion::rfc_v1(),
        &start_secret,
        &mut separate_result,
    ));
    let current = start_secret.clone();
    assert!(generate_next_key_phase_secret(
        EvpMd::Sha256,
        ParsedQuicVersion::rfc_v1(),
        &current,
        &mut start_secret,
    ));
    assert_eq!(separate_result, start_secret);
}

/// A crypter that records the key, IV and header protection key it is given.
#[derive(Default)]
struct RecordingCrypter {
    key_size: usize,
    key: Vec<u8>,
    iv: Vec<u8>,
    header_protection_key: Vec<u8>,
}

impl QuicCrypter for RecordingCrypter {
    fn set_key(&mut self, key: &[u8]) -> bool {
        self.key = key.to_vec();
        true
    }
    fn set_iv(&mut self, iv: &[u8]) -> bool {
        self.iv = iv.to_vec();
        true
    }
    fn set_header_protection_key(&mut self, key: &[u8]) -> bool {
        self.header_protection_key = key.to_vec();
        true
    }
    fn get_key_size(&self) -> usize {
        self.key_size
    }
    fn get_iv_size(&self) -> usize {
        12
    }
}

/// Not a quiche case: RFC 9001 A.1's client and server Initial keys, IVs and header protection keys.
#[test]
fn rfc9001_a1_keys() {
    let cid = QuicConnectionId::new(&hex_string_to_bytes("8394c8f03e515708"));
    let mut client = RecordingCrypter {
        key_size: 16,
        ..RecordingCrypter::default()
    };
    let mut server = RecordingCrypter {
        key_size: 16,
        ..RecordingCrypter::default()
    };
    populate_initial_obfuscators(
        Perspective::IS_CLIENT,
        ParsedQuicVersion::rfc_v1(),
        &cid,
        Some(&mut client),
        Some(&mut server),
    );
    assert_eq!(
        hex_string_to_bytes("1f369613dd76d5467730efcbe3b1a22d"),
        client.key
    );
    assert_eq!(hex_string_to_bytes("fa044b2f42a3fd3b46fb255c"), client.iv);
    assert_eq!(
        hex_string_to_bytes("9f50449e04a0e810283a1e9933adedd2"),
        client.header_protection_key
    );
    assert_eq!(
        hex_string_to_bytes("cf3a5331653c364c88f0f379b6067e37"),
        server.key
    );
    assert_eq!(hex_string_to_bytes("0ac1493ca1905853b0bba03e"), server.iv);
    assert_eq!(
        hex_string_to_bytes("c206b8d9b9f0f37644430b490eeaa314"),
        server.header_protection_key
    );
}

/// Not a quiche case: RFC 9001 A.4's Retry packet, whose tag covers the client's first Destination Connection
/// ID, and the same packet with its token altered.
#[test]
fn rfc9001_a4_retry() {
    let retry = hex_string_to_bytes(
        "ff000000010008f067a5502a4262b5746f6b656e04a265ba2eff4d829058fb3f0f2496ba",
    );
    let original_connection_id = QuicConnectionId::new(&hex_string_to_bytes("8394c8f03e515708"));
    let (retry_without_tag, integrity_tag) =
        retry.split_at(retry.len() - RETRY_INTEGRITY_TAG_LENGTH);
    assert!(validate_retry_integrity_tag(
        ParsedQuicVersion::rfc_v1(),
        &original_connection_id,
        retry_without_tag,
        integrity_tag,
    ));
    let mut altered = retry_without_tag.to_vec();
    *altered.last_mut().expect("a token") ^= 1;
    assert!(!validate_retry_integrity_tag(
        ParsedQuicVersion::rfc_v1(),
        &original_connection_id,
        &altered,
        integrity_tag,
    ));
}

/// Not a quiche case: RFC 9001 A.5's keys from an application secret, and its PING packet's protection.
#[test]
fn rfc9001_a5_chacha20_poly1305_short_header_packet() {
    let secret =
        hex_string_to_bytes("9ac312a7f877468ebe69422748ad00a15443f18203a07d6060f688f30f21632b");
    let version = ParsedQuicVersion::rfc_v1();
    let mut encrypter = ChaCha20Poly1305TlsEncrypter::new();
    initialize_crypter_secrets(EvpMd::Sha256, &secret, version, &mut encrypter);
    assert_eq!(
        hex_string_to_bytes("c6d98ff3441c3fe1b2182094f69caa2ed4b716b65488960a7a984979fb23e1c8"),
        encrypter.get_key()
    );
    let mut hp = vec![0u8; 32];
    assert!(generate_header_protection_key(
        EvpMd::Sha256,
        &secret,
        version,
        &mut hp
    ));
    assert_eq!(
        hex_string_to_bytes("25a282b9e82f06f21f488917a4fc8f1b73573685608597d0efcb076b0ab7a7a4"),
        hp
    );
    let mut ku = vec![0u8; 32];
    assert!(generate_next_key_phase_secret(
        EvpMd::Sha256,
        version,
        &secret,
        &mut ku
    ));
    assert_eq!(
        hex_string_to_bytes("1223504755036d556342ee9361d253421a826c9ecdf3c7148684b36b714881f9"),
        ku
    );

    // Packet number 654360564 in 3 bytes, a PING frame alone.
    let header = hex_string_to_bytes("4200bff4");
    let mut payload = vec![0x01];
    payload.resize(encrypter.get_ciphertext_size(1), 0);
    let length = encrypter
        .encrypt_packet(654360564, &header, 1, &mut payload)
        .expect("the packet encrypts");
    assert_eq!(
        hex_string_to_bytes("655e5cd55c41f69080575d7999c25a5bfb"),
        payload[..length]
    );
    // The sample skips one byte, the packet number being 3 bytes.
    let mask = encrypter.generate_header_protection_mask(&payload[1..17]);
    assert_eq!(hex_string_to_bytes("aefefe7d03"), mask);
    let mut protected = header.clone();
    protected[0] ^= mask[0] & 0x1f;
    for (byte, mask_byte) in protected[1..].iter_mut().zip(&mask[1..]) {
        *byte ^= mask_byte;
    }
    assert_eq!(hex_string_to_bytes("4cfe4189"), protected);
}
