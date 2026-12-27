//! BoringSSL's ssl/ssl_asn1.cc at 7968531b: SSL_SESSION_to_bytes and SSL_SESSION_from_bytes, the DER encoding
//! of a session (the SSLSession SEQUENCE ssl_asn1.cc documents) in which the zone keeps the sessions a
//! connection makes and hands one back to the connection that offers it (docs/net-stack-design.md §3). The
//! decoder is that of a context made with TLS_with_buffers_method, as Chrome's is, whose X509 method caches no
//! parsed certificate, so the certificates stay the bytes the server sent.
//!
//! Named residual. Not covered: a session whose peer credential is a raw public key (peerCertType 2 with
//! peerRawPublicKey), which BoringSSL parses with EVP_parse_public_key; it is refused. Next diff: with RFC
//! 7250's server_certificate_type, which Chrome's client does not send. Absence shows as nothing for a session a
//! connection of this client made, since none negotiates a raw public key.

use super::ssl_session::SslSession;
use crypto::bytestring::{
    Asn1Tag, CBS_ASN1_CONSTRUCTED, CBS_ASN1_CONTEXT_SPECIFIC, CBS_ASN1_OCTETSTRING,
    CBS_ASN1_SEQUENCE, Cbb, CbbResult, Cbs,
};

/// kVersion: the SSLSession structure's version.
const K_VERSION: u64 = 1;

/// The fields' explicit context-specific tags.
const fn tag(n: u32) -> Asn1Tag {
    CBS_ASN1_CONSTRUCTED | CBS_ASN1_CONTEXT_SPECIFIC | n
}
const K_TIME_TAG: Asn1Tag = tag(1);
const K_TIMEOUT_TAG: Asn1Tag = tag(2);
const K_PEER_TAG: Asn1Tag = tag(3);
const K_SESSION_ID_CONTEXT_TAG: Asn1Tag = tag(4);
const K_VERIFY_RESULT_TAG: Asn1Tag = tag(5);
const K_HOST_NAME_TAG: Asn1Tag = tag(6);
const K_PSK_IDENTITY_TAG: Asn1Tag = tag(8);
const K_TICKET_LIFETIME_HINT_TAG: Asn1Tag = tag(9);
const K_TICKET_TAG: Asn1Tag = tag(10);
const K_PEER_SHA256_TAG: Asn1Tag = tag(13);
const K_ORIGINAL_HANDSHAKE_HASH_TAG: Asn1Tag = tag(14);
const K_SIGNED_CERT_TIMESTAMP_LIST_TAG: Asn1Tag = tag(15);
const K_OCSP_RESPONSE_TAG: Asn1Tag = tag(16);
const K_EXTENDED_MASTER_SECRET_TAG: Asn1Tag = tag(17);
const K_GROUP_ID_TAG: Asn1Tag = tag(18);
const K_CERT_CHAIN_TAG: Asn1Tag = tag(19);
const K_TICKET_AGE_ADD_TAG: Asn1Tag = tag(21);
const K_IS_SERVER_TAG: Asn1Tag = tag(22);
const K_PEER_SIGNATURE_ALGORITHM_TAG: Asn1Tag = tag(23);
const K_TICKET_MAX_EARLY_DATA_TAG: Asn1Tag = tag(24);
const K_AUTH_TIMEOUT_TAG: Asn1Tag = tag(25);
const K_EARLY_ALPN_TAG: Asn1Tag = tag(26);
const K_IS_QUIC_TAG: Asn1Tag = tag(27);
const K_QUIC_EARLY_DATA_CONTEXT_TAG: Asn1Tag = tag(28);
const K_LOCAL_ALPS_TAG: Asn1Tag = tag(29);
const K_PEER_ALPS_TAG: Asn1Tag = tag(30);
const K_RESUMABLE_ACROSS_NAMES_TAG: Asn1Tag = tag(31);
const K_PEER_CERT_TYPE_TAG: Asn1Tag = tag(32);
const K_PEER_RAW_PUBLIC_KEY_TAG: Asn1Tag = tag(33);

/// X509_V_OK.
pub const X509_V_OK: i64 = 0;

/// TLSEXT_cert_type_x509 and TLSEXT_cert_type_rpk (RFC 7250 §3), and kDefaultCertType.
const TLSEXT_CERT_TYPE_X509: u8 = 0;
const TLSEXT_CERT_TYPE_RPK: u8 = 2;
const K_DEFAULT_CERT_TYPE: u8 = TLSEXT_CERT_TYPE_X509;

/// SSL_get_cipher_by_value over kCiphers: the suites BoringSSL implements, whichever a session may name.
fn is_known_cipher(value: u16) -> bool {
    matches!(
        value,
        0x000a
            | 0x002f
            | 0x0035
            | 0x008c
            | 0x008d
            | 0x009c
            | 0x009d
            | 0x1301
            | 0x1302
            | 0x1303
            | 0xc009
            | 0xc00a
            | 0xc013
            | 0xc014
            | 0xc023
            | 0xc027
            | 0xc02b
            | 0xc02c
            | 0xc02f
            | 0xc030
            | 0xc035
            | 0xc036
            | 0xcca8
            | 0xcca9
            | 0xccac
    )
}

/// ssl_protocol_version_from_wire's domain: TLS 1.0 to 1.3 and DTLS 1.0, 1.2 and 1.3.
fn is_valid_wire_version(version: u64) -> bool {
    matches!(version, 0x0301..=0x0304 | 0xfeff | 0xfefd | 0xfefc)
}

/// SSL_SESSION_to_bytes_full for a session that is not a ticket's: every field, the optional ones only where
/// they differ from their defaults. Its CBB fails only past 2^32 bytes, which no session holds.
fn ssl_session_to_bytes_full(session: &SslSession, cbb: &mut Cbb) -> CbbResult {
    cbb.add_asn1(CBS_ASN1_SEQUENCE, |s| -> CbbResult {
        s.add_asn1_uint64(K_VERSION);
        s.add_asn1_uint64(u64::from(session.ssl_version));
        s.add_asn1(CBS_ASN1_OCTETSTRING, |c| c.add_u16(session.cipher))?;
        s.add_asn1_octet_string(&session.session_id)?;
        s.add_asn1_octet_string(&session.secret)?;
        s.add_asn1(K_TIME_TAG, |c| c.add_asn1_uint64(session.time))?;
        s.add_asn1(K_TIMEOUT_TAG, |c| {
            c.add_asn1_uint64(u64::from(session.timeout))
        })?;
        // The leaf is held whole unless only its SHA-256 is.
        if let Some(leaf) = session.certs.first()
            && session.peer_sha256.is_none()
        {
            debug_assert_eq!(session.peer_cert_type, TLSEXT_CERT_TYPE_X509);
            s.add_asn1_element(K_PEER_TAG, leaf)?;
        }
        // OpenSSL has always encoded the session ID context, though it is usually empty.
        s.add_asn1(K_SESSION_ID_CONTEXT_TAG, |c| {
            c.add_asn1_octet_string(&session.sid_ctx)
        })?;
        if session.verify_result != X509_V_OK {
            let verify_result = u64::try_from(session.verify_result)
                .expect("a verification result is an X509_V_* code, never negative");
            s.add_asn1(K_VERIFY_RESULT_TAG, |c| c.add_asn1_uint64(verify_result))?;
        }
        if let Some(psk_identity) = &session.psk_identity {
            s.add_asn1(K_PSK_IDENTITY_TAG, |c| {
                c.add_asn1_octet_string(psk_identity)
            })?;
        }
        if session.ticket_lifetime_hint > 0 {
            s.add_asn1(K_TICKET_LIFETIME_HINT_TAG, |c| {
                c.add_asn1_uint64(u64::from(session.ticket_lifetime_hint))
            })?;
        }
        if !session.ticket.is_empty() {
            s.add_asn1(K_TICKET_TAG, |c| c.add_asn1_octet_string(&session.ticket))?;
        }
        if let Some(peer_sha256) = &session.peer_sha256 {
            s.add_asn1(K_PEER_SHA256_TAG, |c| c.add_asn1_octet_string(peer_sha256))?;
        }
        if !session.original_handshake_hash.is_empty() {
            s.add_asn1(K_ORIGINAL_HANDSHAKE_HASH_TAG, |c| {
                c.add_asn1_octet_string(&session.original_handshake_hash)
            })?;
        }
        if let Some(list) = &session.signed_cert_timestamp_list {
            s.add_asn1(K_SIGNED_CERT_TIMESTAMP_LIST_TAG, |c| {
                c.add_asn1_octet_string(list)
            })?;
        }
        if let Some(response) = &session.ocsp_response {
            s.add_asn1(K_OCSP_RESPONSE_TAG, |c| c.add_asn1_octet_string(response))?;
        }
        if session.extended_master_secret {
            s.add_asn1(K_EXTENDED_MASTER_SECRET_TAG, |c| c.add_asn1_bool(true))?;
        }
        if session.group_id > 0 {
            s.add_asn1(K_GROUP_ID_TAG, |c| {
                c.add_asn1_uint64(u64::from(session.group_id))
            })?;
        }
        // The rest of the chain, likewise only with the leaf held whole.
        if session.peer_sha256.is_none() && session.certs.len() >= 2 {
            s.add_asn1(K_CERT_CHAIN_TAG, |c| {
                for cert in &session.certs[1..] {
                    c.add_bytes(cert);
                }
            })?;
        }
        if session.ticket_age_add_valid {
            s.add_asn1(K_TICKET_AGE_ADD_TAG, |c| {
                c.add_asn1(CBS_ASN1_OCTETSTRING, |c| c.add_u32(session.ticket_age_add))
            })?;
        }
        if !session.is_server {
            s.add_asn1(K_IS_SERVER_TAG, |c| c.add_asn1_bool(false))?;
        }
        if session.peer_signature_algorithm != 0 {
            s.add_asn1(K_PEER_SIGNATURE_ALGORITHM_TAG, |c| {
                c.add_asn1_uint64(u64::from(session.peer_signature_algorithm))
            })?;
        }
        if session.ticket_max_early_data != 0 {
            s.add_asn1(K_TICKET_MAX_EARLY_DATA_TAG, |c| {
                c.add_asn1_uint64(u64::from(session.ticket_max_early_data))
            })?;
        }
        if session.timeout != session.auth_timeout {
            s.add_asn1(K_AUTH_TIMEOUT_TAG, |c| {
                c.add_asn1_uint64(u64::from(session.auth_timeout))
            })?;
        }
        if !session.early_alpn.is_empty() {
            s.add_asn1(K_EARLY_ALPN_TAG, |c| {
                c.add_asn1_octet_string(&session.early_alpn)
            })?;
        }
        if session.is_quic {
            s.add_asn1(K_IS_QUIC_TAG, |c| c.add_asn1_bool(true))?;
        }
        if !session.quic_early_data_context.is_empty() {
            s.add_asn1(K_QUIC_EARLY_DATA_CONTEXT_TAG, |c| {
                c.add_asn1_octet_string(&session.quic_early_data_context)
            })?;
        }
        if session.has_application_settings {
            s.add_asn1(K_LOCAL_ALPS_TAG, |c| {
                c.add_asn1_octet_string(&session.local_application_settings)
            })?;
            s.add_asn1(K_PEER_ALPS_TAG, |c| {
                c.add_asn1_octet_string(&session.peer_application_settings)
            })?;
        }
        if session.is_resumable_across_names {
            s.add_asn1(K_RESUMABLE_ACROSS_NAMES_TAG, |c| c.add_asn1_bool(true))?;
        }
        if session.peer_cert_type != K_DEFAULT_CERT_TYPE {
            s.add_asn1(K_PEER_CERT_TYPE_TAG, |c| {
                c.add_asn1_uint64(u64::from(session.peer_cert_type))
            })?;
        }
        Ok(())
    })
}

/// SSL_SESSION_to_bytes. Every session this crate hands out is resumable (take_new_sessions returns only
/// those), so the "NOT RESUMABLE" placeholder BoringSSL writes for an unresumable one is never needed.
pub fn ssl_session_to_bytes(session: &SslSession) -> Vec<u8> {
    debug_assert!(
        session.is_resumable(),
        "only a resumable session is encoded"
    );
    let mut cbb = Cbb::new();
    ssl_session_to_bytes_full(session, &mut cbb)
        .expect("a session's encoding is far below 2^32 bytes");
    cbb.into_bytes()
}

/// SSL_SESSION_parse_octet_string: the explicitly tagged OCTET STRING's bytes, empty when absent.
fn parse_octet_string(cbs: &mut Cbs<'_>, tag: Asn1Tag) -> Option<Vec<u8>> {
    Some(
        cbs.get_optional_asn1_octet_string(tag)?
            .map_or_else(Vec::new, |v| v.data().to_vec()),
    )
}

/// SSL_SESSION_parse_crypto_buffer: the explicitly tagged OCTET STRING with nothing after it, if present.
fn parse_crypto_buffer(cbs: &mut Cbs<'_>, tag: Asn1Tag) -> Option<Option<Vec<u8>>> {
    if !cbs.peek_asn1_tag(tag) {
        return Some(None);
    }
    let mut child = cbs.get_asn1(tag)?;
    let value = child.get_asn1(CBS_ASN1_OCTETSTRING)?;
    child.is_empty().then(|| Some(value.data().to_vec()))
}

/// SSL_SESSION_parse_u32 and SSL_SESSION_parse_u16: the explicitly tagged INTEGER, or `default_value`.
fn parse_u32(cbs: &mut Cbs<'_>, tag: Asn1Tag, default_value: u32) -> Option<u32> {
    u32::try_from(cbs.get_optional_asn1_uint64(tag, u64::from(default_value))?).ok()
}

fn parse_u16(cbs: &mut Cbs<'_>, tag: Asn1Tag, default_value: u16) -> Option<u16> {
    u16::try_from(cbs.get_optional_asn1_uint64(tag, u64::from(default_value))?).ok()
}

/// SSL_SESSION_parse: one SSLSession, its fields in order and each checked as BoringSSL checks it; None for
/// anything SSL_R_INVALID_SSL_SESSION or SSL_R_UNSUPPORTED_CIPHER refuses. `cbs` is left after the SEQUENCE.
fn ssl_session_parse(cbs: &mut Cbs<'_>) -> Option<SslSession> {
    let mut ret = SslSession::default();
    let mut session = cbs.get_asn1(CBS_ASN1_SEQUENCE)?;
    let version = session.get_asn1_uint64()?;
    let ssl_version = session.get_asn1_uint64()?;
    // A version valid in TLS or DTLS, though a session of another is never used by this handshake.
    if version != K_VERSION
        || ssl_version > u64::from(u16::MAX)
        || !is_valid_wire_version(ssl_version)
    {
        return None;
    }
    ret.ssl_version = u16::try_from(ssl_version).expect("checked against u16::MAX");

    let mut cipher = session.get_asn1(CBS_ASN1_OCTETSTRING)?;
    ret.cipher = cipher.get_u16()?;
    if !cipher.is_empty() || !is_known_cipher(ret.cipher) {
        return None;
    }

    ret.session_id = session.get_asn1(CBS_ASN1_OCTETSTRING)?.data().to_vec();
    ret.secret = session.get_asn1(CBS_ASN1_OCTETSTRING)?.data().to_vec();
    // TryCopyFrom bounds each by its InplaceVector: SSL_MAX_SSL_SESSION_ID_LENGTH and SSL_MAX_MASTER_KEY_LENGTH.
    if ret.session_id.len() > 32 || ret.secret.len() > 48 {
        return None;
    }
    ret.time = session.get_asn1(K_TIME_TAG)?.get_asn1_uint64()?;
    ret.timeout = u32::try_from(session.get_asn1(K_TIMEOUT_TAG)?.get_asn1_uint64()?).ok()?;

    // The leaf, which is taken with the chain below.
    let peer = session.get_optional_asn1(K_PEER_TAG)?;
    if peer.is_some_and(|p| p.is_empty()) {
        return None;
    }

    ret.sid_ctx = parse_octet_string(&mut session, K_SESSION_ID_CONTEXT_TAG)?;
    // SSL_MAX_SID_CTX_LENGTH.
    if ret.sid_ctx.len() > 32 {
        return None;
    }
    ret.verify_result =
        i64::try_from(session.get_optional_asn1_uint64(K_VERIFY_RESULT_TAG, X509_V_OK as u64)?)
            .ok()?;

    // The historical hostName field is skipped.
    session.get_optional_asn1(K_HOST_NAME_TAG)?;

    ret.psk_identity = match session.get_optional_asn1_octet_string(K_PSK_IDENTITY_TAG)? {
        Some(value) if value.data().contains(&0) => return None,
        Some(value) => Some(value.data().to_vec()),
        None => None,
    };
    ret.ticket_lifetime_hint = parse_u32(&mut session, K_TICKET_LIFETIME_HINT_TAG, 0)?;
    ret.ticket = parse_octet_string(&mut session, K_TICKET_TAG)?;

    if session.peek_asn1_tag(K_PEER_SHA256_TAG) {
        let mut child = session.get_asn1(K_PEER_SHA256_TAG)?;
        let peer_sha256 = child.get_asn1(CBS_ASN1_OCTETSTRING)?;
        if !child.is_empty() {
            return None;
        }
        ret.peer_sha256 = Some(peer_sha256.data().try_into().ok()?);
    }

    ret.original_handshake_hash = parse_octet_string(&mut session, K_ORIGINAL_HANDSHAKE_HASH_TAG)?;
    // SSL_MAX_MD_SIZE.
    if ret.original_handshake_hash.len() > 48 {
        return None;
    }
    ret.signed_cert_timestamp_list =
        parse_crypto_buffer(&mut session, K_SIGNED_CERT_TIMESTAMP_LIST_TAG)?;
    ret.ocsp_response = parse_crypto_buffer(&mut session, K_OCSP_RESPONSE_TAG)?;
    ret.extended_master_secret =
        session.get_optional_asn1_bool(K_EXTENDED_MASTER_SECRET_TAG, false)?;
    ret.group_id = parse_u16(&mut session, K_GROUP_ID_TAG, 0)?;

    let cert_chain = session.get_optional_asn1(K_CERT_CHAIN_TAG)?;
    if cert_chain.is_some_and(|c| c.is_empty()) || (cert_chain.is_some() && peer.is_none()) {
        return None;
    }
    if let Some(peer) = peer {
        ret.certs.push(peer.data().to_vec());
    }
    if let Some(mut cert_chain) = cert_chain {
        while !cert_chain.is_empty() {
            let (cert, _, _) = cert_chain.get_any_asn1_element()?;
            if cert.is_empty() {
                return None;
            }
            ret.certs.push(cert.data().to_vec());
        }
    }

    if let Some(mut age_add) = session.get_optional_asn1_octet_string(K_TICKET_AGE_ADD_TAG)? {
        ret.ticket_age_add = age_add.get_u32()?;
        if !age_add.is_empty() {
            return None;
        }
        ret.ticket_age_add_valid = true;
    }

    ret.is_server = session.get_optional_asn1_bool(K_IS_SERVER_TAG, true)?;
    ret.peer_signature_algorithm = parse_u16(&mut session, K_PEER_SIGNATURE_ALGORITHM_TAG, 0)?;
    ret.ticket_max_early_data = parse_u32(&mut session, K_TICKET_MAX_EARLY_DATA_TAG, 0)?;
    ret.auth_timeout = parse_u32(&mut session, K_AUTH_TIMEOUT_TAG, ret.timeout)?;
    ret.early_alpn = parse_octet_string(&mut session, K_EARLY_ALPN_TAG)?;
    ret.is_quic = session.get_optional_asn1_bool(K_IS_QUIC_TAG, false)?;
    ret.quic_early_data_context = parse_octet_string(&mut session, K_QUIC_EARLY_DATA_CONTEXT_TAG)?;

    let local_alps = session.get_optional_asn1_octet_string(K_LOCAL_ALPS_TAG)?;
    let peer_alps = session.get_optional_asn1_octet_string(K_PEER_ALPS_TAG)?;
    ret.is_resumable_across_names =
        session.get_optional_asn1_bool(K_RESUMABLE_ACROSS_NAMES_TAG, false)?;

    if session.peek_asn1_tag(K_PEER_CERT_TYPE_TAG) {
        let peer_cert_type = session.get_optional_asn1_uint64(K_PEER_CERT_TYPE_TAG, 0)?;
        // The default was serialized, or the value is unknown.
        if peer_cert_type != u64::from(TLSEXT_CERT_TYPE_RPK) {
            return None;
        }
        ret.peer_cert_type = TLSEXT_CERT_TYPE_RPK;
        if session
            .get_optional_asn1(K_PEER_RAW_PUBLIC_KEY_TAG)?
            .is_some()
        {
            // The file's named residual: a raw public key is not parsed.
            return None;
        }
    }

    // There is no trailing data.
    if !session.is_empty() {
        return None;
    }
    if ret.peer_cert_type != TLSEXT_CERT_TYPE_X509 && !ret.certs.is_empty() {
        return None;
    }
    // The two ALPS values come together, and only with an ALPN protocol.
    if local_alps.is_some() != peer_alps.is_some()
        || (local_alps.is_some() && ret.early_alpn.is_empty())
    {
        return None;
    }
    if let (Some(local), Some(peer)) = (local_alps, peer_alps) {
        ret.has_application_settings = true;
        ret.local_application_settings = local.data().to_vec();
        ret.peer_application_settings = peer.data().to_vec();
    }
    Some(ret)
}

/// SSL_SESSION_from_bytes: the session `input` encodes, with nothing after it; None for anything BoringSSL
/// refuses.
pub fn ssl_session_from_bytes(input: &[u8]) -> Option<SslSession> {
    let mut cbs = Cbs::new(input);
    let session = ssl_session_parse(&mut cbs)?;
    cbs.is_empty().then_some(session)
}
