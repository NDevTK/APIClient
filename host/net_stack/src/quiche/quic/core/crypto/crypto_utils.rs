//! The packet protection key schedule of quiche/quic/core/crypto/crypto_utils.cc at 0b2bc13f: the Initial
//! secrets (RFC 9001 §5.2 Initial Secrets), each secret's key, IV and header protection key (§5.1 Packet
//! Protection Keys), the next key phase's secret (§6.1 Initiating a Key Update) and the Retry Integrity Tag
//! (§5.8 Retry Packet Integrity). Not ported: what only gQUIC's QUIC_CRYPTO handshake calls (DeriveKeys,
//! GenerateNonce, the handshake message checks and HandshakeFailureReasonToString) and GetSSLErrorStack, there
//! being no BoringSSL error queue; the version checks the TLS handshake calls (ValidateChosenVersion,
//! ValidateServerVersions), GetSSLCapabilities and GenerateProofPayloadToBeSigned land with it.

use super::aes_128_gcm_decrypter::Aes128GcmDecrypter;
use super::aes_128_gcm_encrypter::Aes128GcmEncrypter;
use super::quic_crypter::QuicCrypter;
use super::quic_decrypter::QuicDecrypter;
use super::quic_encrypter::QuicEncrypter;
use crate::crypto::fipsmodule::digest::EvpMd;
use crate::crypto::fipsmodule::hkdf::{hkdf_expand, hkdf_extract};
use crate::crypto::mem::crypto_memcmp;
use crate::quiche::quic::core::quic_connection_id::{
    QUIC_MAX_CONNECTION_ID_WITH_LENGTH_PREFIX_LENGTH, QuicConnectionId,
};
use crate::quiche::quic::core::quic_constants::RETRY_INTEGRITY_TAG_LENGTH;
use crate::quiche::quic::core::quic_data_writer::QuicDataWriter;
use crate::quiche::quic::core::quic_types::Perspective;
use crate::quiche::quic::core::quic_versions::{ParsedQuicVersion, parsed_quic_version_to_string};

/// kMaxKeySize and kMaxIVSize, the longest key and IV a crypter takes.
const MAX_KEY_SIZE: usize = 32;
const MAX_IV_SIZE: usize = 12;

/// crypto_handshake.h's CrypterPair: a connection's encrypter and decrypter at one level.
pub struct CrypterPair {
    pub encrypter: Box<dyn QuicEncrypter>,
    pub decrypter: Box<dyn QuicDecrypter>,
}

/// HkdfExpandLabel: RFC 8446 §7.1 Key Schedule's HKDF-Expand-Label with an empty context, which every QUIC use
/// of it has, `out.len()` bytes of it. `secret` is any length, as HKDF's PRK may be.
fn hkdf_expand_label(prf: EvpMd, secret: &[u8], label: &str, out: &mut [u8]) -> bool {
    const LABEL_PREFIX: &str = "tls13 ";
    // "quicv2 key" is the longest.
    const MAX_LABEL_LENGTH: usize = 10;
    debug_assert!(label.len() <= MAX_LABEL_LENGTH, "{label} is too long");
    let mut info = Vec::with_capacity(4 + LABEL_PREFIX.len() + label.len());
    let Ok(length) = u16::try_from(out.len()) else {
        return false;
    };
    info.extend_from_slice(&length.to_be_bytes());
    info.push((LABEL_PREFIX.len() + label.len()) as u8);
    info.extend_from_slice(LABEL_PREFIX.as_bytes());
    info.extend_from_slice(label.as_bytes());
    info.push(0);
    hkdf_expand(out, prf, secret, &info).is_ok()
}

/// GetLabelForVersion: `predicate` after RFCv2's "quicv2 " (RFC 9369 §3.3.2 HMAC-based Key Derivation Function
/// (HKDF) Labels) or every other version's "quic ".
pub fn get_label_for_version(version: ParsedQuicVersion, predicate: &str) -> String {
    let prefix = if version == ParsedQuicVersion::rfc_v2() {
        "quicv2 "
    } else {
        "quic "
    };
    format!("{prefix}{predicate}")
}

/// InitializeCrypterSecrets: `crypter` keyed from packet protection secret `pp_secret`: its key and IV, and its
/// header protection key.
pub fn initialize_crypter_secrets(
    prf: EvpMd,
    pp_secret: &[u8],
    version: ParsedQuicVersion,
    crypter: &mut dyn QuicCrypter,
) {
    set_key_and_iv(prf, pp_secret, version, crypter);
    let key_size = crypter.get_key_size();
    if key_size > MAX_KEY_SIZE {
        apiclient_check::dfail!("HP length does not match crypter");
        return;
    }
    let mut header_protection_key = [0u8; MAX_KEY_SIZE];
    generate_header_protection_key(
        prf,
        pp_secret,
        version,
        &mut header_protection_key[..key_size],
    );
    crypter.set_header_protection_key(&header_protection_key[..key_size]);
}

/// SetKeyAndIV: `crypter`'s key ("quic key") and IV ("quic iv") from packet protection secret `pp_secret`.
pub fn set_key_and_iv(
    prf: EvpMd,
    pp_secret: &[u8],
    version: ParsedQuicVersion,
    crypter: &mut dyn QuicCrypter,
) {
    let key_size = crypter.get_key_size();
    let iv_size = crypter.get_iv_size();
    if key_size > MAX_KEY_SIZE || iv_size > MAX_IV_SIZE {
        apiclient_check::dfail!("Key or IV length does not match crypter");
        return;
    }
    let mut key = [0u8; MAX_KEY_SIZE];
    hkdf_expand_label(
        prf,
        pp_secret,
        &get_label_for_version(version, "key"),
        &mut key[..key_size],
    );
    let mut iv = [0u8; MAX_IV_SIZE];
    hkdf_expand_label(
        prf,
        pp_secret,
        &get_label_for_version(version, "iv"),
        &mut iv[..iv_size],
    );
    crypter.set_key(&key[..key_size]);
    crypter.set_iv(&iv[..iv_size]);
}

/// GenerateHeaderProtectionKey: `out` filled with the header protection key ("quic hp") of `pp_secret`.
pub fn generate_header_protection_key(
    prf: EvpMd,
    pp_secret: &[u8],
    version: ParsedQuicVersion,
    out: &mut [u8],
) -> bool {
    hkdf_expand_label(prf, pp_secret, &get_label_for_version(version, "hp"), out)
}

/// GenerateNextKeyPhaseSecret: `out` filled with the secret of the key phase after `current_secret`'s ("quic
/// ku").
pub fn generate_next_key_phase_secret(
    prf: EvpMd,
    version: ParsedQuicVersion,
    current_secret: &[u8],
    out: &mut [u8],
) -> bool {
    hkdf_expand_label(
        prf,
        current_secret,
        &get_label_for_version(version, "ku"),
        out,
    )
}

/// The salts of the Initial secrets: draft-ietf-quic-tls-29 §5.2's, RFC 9001 §5.2's, RFC 9369 §3.3.1 Initial
/// Salt's, and quiche's own for the version reserved for negotiation.
const DRAFT29_INITIAL_SALT: [u8; 20] = [
    0xaf, 0xbf, 0xec, 0x28, 0x99, 0x93, 0xd2, 0x4c, 0x9e, 0x97, 0x86, 0xf1, 0x9c, 0x61, 0x11, 0xe0,
    0x43, 0x90, 0xa8, 0x99,
];
const RFC_V1_INITIAL_SALT: [u8; 20] = [
    0x38, 0x76, 0x2c, 0xf7, 0xf5, 0x59, 0x34, 0xb3, 0x4d, 0x17, 0x9a, 0xe6, 0xa4, 0xc8, 0x0c, 0xad,
    0xcc, 0xbb, 0x7f, 0x0a,
];
const RFC_V2_INITIAL_SALT: [u8; 20] = [
    0x0d, 0xed, 0xe3, 0xde, 0xf7, 0x00, 0xa6, 0xdb, 0x81, 0x93, 0x81, 0xbe, 0x6e, 0x26, 0x9d, 0xcb,
    0xf9, 0xbd, 0x2e, 0xd9,
];
const RESERVED_FOR_NEGOTIATION_SALT: [u8; 20] = [
    0xf9, 0x64, 0xbf, 0x45, 0x3a, 0x1f, 0x1b, 0x80, 0xa5, 0xf8, 0x82, 0x03, 0x77, 0xd4, 0xaf, 0xca,
    0x58, 0x0e, 0xe7, 0x43,
];

/// InitialSaltForVersion. A version with none is the caller's bug: the reserved version's salt on the release
/// arm, as quiche's.
fn initial_salt_for_version(version: ParsedQuicVersion) -> &'static [u8] {
    if version == ParsedQuicVersion::rfc_v2() {
        &RFC_V2_INITIAL_SALT
    } else if version == ParsedQuicVersion::rfc_v1() {
        &RFC_V1_INITIAL_SALT
    } else if version == ParsedQuicVersion::draft29() {
        &DRAFT29_INITIAL_SALT
    } else if version == ParsedQuicVersion::reserved_for_negotiation() {
        &RESERVED_FOR_NEGOTIATION_SALT
    } else {
        apiclient_check::dfail!(&format!(
            "No initial obfuscation salt for version {}",
            parsed_quic_version_to_string(version)
        ));
        &RESERVED_FOR_NEGOTIATION_SALT
    }
}

/// The Retry integrity keys and nonces: draft-ietf-quic-tls-29 §5.8's, RFC 9001 §5.8's, RFC 9369 §3.3.3 Retry
/// Integrity Tag's, and quiche's own for the version reserved for negotiation.
const DRAFT29_RETRY_INTEGRITY_KEY: [u8; 16] = [
    0xcc, 0xce, 0x18, 0x7e, 0xd0, 0x9a, 0x09, 0xd0, 0x57, 0x28, 0x15, 0x5a, 0x6c, 0xb9, 0x6b, 0xe1,
];
const DRAFT29_RETRY_INTEGRITY_NONCE: [u8; 12] = [
    0xe5, 0x49, 0x30, 0xf9, 0x7f, 0x21, 0x36, 0xf0, 0x53, 0x0a, 0x8c, 0x1c,
];
const RFC_V1_RETRY_INTEGRITY_KEY: [u8; 16] = [
    0xbe, 0x0c, 0x69, 0x0b, 0x9f, 0x66, 0x57, 0x5a, 0x1d, 0x76, 0x6b, 0x54, 0xe3, 0x68, 0xc8, 0x4e,
];
const RFC_V1_RETRY_INTEGRITY_NONCE: [u8; 12] = [
    0x46, 0x15, 0x99, 0xd3, 0x5d, 0x63, 0x2b, 0xf2, 0x23, 0x98, 0x25, 0xbb,
];
const RFC_V2_RETRY_INTEGRITY_KEY: [u8; 16] = [
    0x8f, 0xb4, 0xb0, 0x1b, 0x56, 0xac, 0x48, 0xe2, 0x60, 0xfb, 0xcb, 0xce, 0xad, 0x7c, 0xcc, 0x92,
];
const RFC_V2_RETRY_INTEGRITY_NONCE: [u8; 12] = [
    0xd8, 0x69, 0x69, 0xbc, 0x2d, 0x7c, 0x6d, 0x99, 0x90, 0xef, 0xb0, 0x4a,
];
const RESERVED_FOR_NEGOTIATION_RETRY_INTEGRITY_KEY: [u8; 16] = [
    0xf2, 0xcd, 0x8f, 0xe0, 0x36, 0xd0, 0x25, 0x35, 0x03, 0xe6, 0x7c, 0x7b, 0xd2, 0x44, 0xca, 0xd9,
];
const RESERVED_FOR_NEGOTIATION_RETRY_INTEGRITY_NONCE: [u8; 12] = [
    0x35, 0x9f, 0x16, 0xd1, 0xed, 0x80, 0x90, 0x8e, 0xec, 0x85, 0xc4, 0xd6,
];

/// RetryIntegrityKeysForVersion: the key and nonce of `version`'s Retry Integrity Tag. A version with none is
/// the caller's bug: None on the release arm.
fn retry_integrity_keys_for_version(
    version: ParsedQuicVersion,
) -> Option<(&'static [u8; 16], &'static [u8; 12])> {
    if !version.is_ietf_quic() {
        apiclient_check::dfail!(&format!(
            "Attempted to get retry integrity keys for invalid version {}",
            parsed_quic_version_to_string(version)
        ));
        return None;
    }
    if version == ParsedQuicVersion::rfc_v2() {
        Some((&RFC_V2_RETRY_INTEGRITY_KEY, &RFC_V2_RETRY_INTEGRITY_NONCE))
    } else if version == ParsedQuicVersion::rfc_v1() {
        Some((&RFC_V1_RETRY_INTEGRITY_KEY, &RFC_V1_RETRY_INTEGRITY_NONCE))
    } else if version == ParsedQuicVersion::draft29() {
        Some((&DRAFT29_RETRY_INTEGRITY_KEY, &DRAFT29_RETRY_INTEGRITY_NONCE))
    } else if version == ParsedQuicVersion::reserved_for_negotiation() {
        Some((
            &RESERVED_FOR_NEGOTIATION_RETRY_INTEGRITY_KEY,
            &RESERVED_FOR_NEGOTIATION_RETRY_INTEGRITY_NONCE,
        ))
    } else {
        apiclient_check::dfail!(&format!(
            "Attempted to get retry integrity keys for version {}",
            parsed_quic_version_to_string(version)
        ));
        None
    }
}

/// PopulateInitialObfuscators: `encrypter` and `decrypter` keyed from the Initial secret of `connection_id`,
/// the client's first Destination Connection ID, each with its end's label ("client in" or "server in").
pub fn populate_initial_obfuscators<'a>(
    perspective: Perspective,
    version: ParsedQuicVersion,
    connection_id: &QuicConnectionId,
    encrypter: Option<&'a mut dyn QuicCrypter>,
    decrypter: Option<&'a mut dyn QuicCrypter>,
) {
    if connection_id.length() > QUIC_MAX_CONNECTION_ID_WITH_LENGTH_PREFIX_LENGTH {
        apiclient_check::dfail!(&format!(
            "CreateTlsInitialCrypters: attempted to use connection ID {connection_id} which is invalid with \
             version {}",
            parsed_quic_version_to_string(version)
        ));
    }
    let hash = EvpMd::Sha256;
    let handshake_secret = hkdf_extract(
        hash,
        connection_id.data(),
        initial_salt_for_version(version),
    );
    let (encryption_label, decryption_label) = match perspective {
        Perspective::IS_CLIENT => ("client in", "server in"),
        Perspective::IS_SERVER => ("server in", "client in"),
    };
    for (crypter, label) in [(encrypter, encryption_label), (decrypter, decryption_label)] {
        let Some(crypter) = crypter else {
            continue;
        };
        let mut secret = [0u8; 32];
        debug_assert_eq!(
            hash.size(),
            secret.len(),
            "EVP_MD_size(hash) != sizeof(secret)"
        );
        hkdf_expand_label(hash, &handshake_secret, label, &mut secret);
        initialize_crypter_secrets(hash, &secret, version, crypter);
    }
}

/// CreateInitialObfuscators: the Initial level's AES-128-GCM crypters for `perspective`'s end. gQUIC's
/// NullEncrypter and NullDecrypter are not ported: asking for a gQUIC version's is a bug, None on the release
/// arm.
pub fn create_initial_obfuscators(
    perspective: Perspective,
    version: ParsedQuicVersion,
    connection_id: &QuicConnectionId,
) -> Option<CrypterPair> {
    if !version.is_ietf_quic() {
        apiclient_check::dfail!(&format!(
            "gQUIC's null Initial crypters are not ported: {}",
            parsed_quic_version_to_string(version)
        ));
        return None;
    }
    let mut encrypter = Aes128GcmEncrypter::new();
    let mut decrypter = Aes128GcmDecrypter::new();
    populate_initial_obfuscators(
        perspective,
        version,
        connection_id,
        Some(&mut encrypter),
        Some(&mut decrypter),
    );
    Some(CrypterPair {
        encrypter: Box::new(encrypter),
        decrypter: Box::new(decrypter),
    })
}

/// ValidateRetryIntegrityTag: whether `integrity_tag` is the AES-128-GCM tag of the Retry pseudo-packet, the
/// client's `original_connection_id` length-prefixed and then the Retry packet without its tag.
pub fn validate_retry_integrity_tag(
    version: ParsedQuicVersion,
    original_connection_id: &QuicConnectionId,
    retry_without_tag: &[u8],
    integrity_tag: &[u8],
) -> bool {
    if integrity_tag.len() != RETRY_INTEGRITY_TAG_LENGTH {
        apiclient_check::dfail!(&format!(
            "Invalid retry integrity tag length {}",
            integrity_tag.len()
        ));
        return false;
    }
    let mut retry_pseudo_packet =
        vec![0u8; 1 + original_connection_id.data().len() + retry_without_tag.len()];
    let mut writer = QuicDataWriter::new(&mut retry_pseudo_packet);
    if !writer.write_length_prefixed_connection_id(original_connection_id)
        || !writer.write_string_piece(retry_without_tag)
    {
        apiclient_check::dfail!("Failed to write the retry pseudo packet");
        return false;
    }
    let Some((key, nonce)) = retry_integrity_keys_for_version(version) else {
        return false;
    };
    let mut crypter = Aes128GcmEncrypter::new();
    crypter.set_key(key);
    // The plaintext is empty: the tag is all the output.
    let mut computed_integrity_tag = [0u8; RETRY_INTEGRITY_TAG_LENGTH];
    if !crypter
        .0
        .aead
        .encrypt(nonce, &retry_pseudo_packet, 0, &mut computed_integrity_tag)
    {
        apiclient_check::dfail!("Failed to compute retry integrity tag");
        return false;
    }
    crypto_memcmp(&computed_integrity_tag, integrity_tag) == 0
}
