//! BoringSSL's ssl/extensions.cc for a client: the kExtensions table every ClientHello is written from and every
//! server's extensions are checked against, and the parsers of the extensions a server returns (RFC 8446 §4.2
//! Extensions) in its ServerHello or EncryptedExtensions.

use super::client_hello::ext;
use super::handshake::SslHandshake;
use super::ssl_config::{TLS1_3_VERSION, is_post_quantum_group};
use super::tls_record::{
    Reason, SSL_AD_DECODE_ERROR, SSL_AD_HANDSHAKE_FAILURE, SSL_AD_ILLEGAL_PARAMETER,
    SSL_AD_INTERNAL_ERROR, SSL_AD_UNSUPPORTED_EXTENSION, Ssl3State, SslError,
};
use crypto::bytestring::Cbs;

/// BoringSSL's kExtensions table, in its order: the extension permutation shuffles these indices, so an entry
/// Chrome never sends still occupies its slot. ClientHello builders exist for the entries Chrome's configuration
/// reaches; the others write nothing, for the reason at each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Extension {
    ServerName,
    EncryptedClientHello,
    ExtendedMasterSecret,
    Renegotiate,
    SupportedGroups,
    EcPointFormats,
    SessionTicket,
    Alpn,
    StatusRequest,
    SignatureAlgorithms,
    NextProtoNeg,
    CertificateTimestamp,
    ChannelId,
    Srtp,
    KeyShare,
    PskKeyExchangeModes,
    EarlyData,
    SupportedVersions,
    Cookie,
    QuicTransportParameters,
    QuicTransportParametersLegacy,
    CertCompression,
    DelegatedCredential,
    ApplicationSettings,
    ApplicationSettingsOld,
    CertificateAuthorities,
    Pake,
    TrustAnchors,
    ClientCertType,
    ServerCertType,
    ServerPadding,
}

pub(crate) const K_EXTENSIONS: [Extension; 31] = {
    use Extension::*;
    [
        ServerName,
        EncryptedClientHello,
        ExtendedMasterSecret,
        Renegotiate,
        SupportedGroups,
        EcPointFormats,
        SessionTicket,
        Alpn,
        StatusRequest,
        SignatureAlgorithms,
        NextProtoNeg,
        CertificateTimestamp,
        ChannelId,
        Srtp,
        KeyShare,
        PskKeyExchangeModes,
        EarlyData,
        SupportedVersions,
        Cookie,
        QuicTransportParameters,
        QuicTransportParametersLegacy,
        CertCompression,
        DelegatedCredential,
        ApplicationSettings,
        ApplicationSettingsOld,
        CertificateAuthorities,
        Pake,
        TrustAnchors,
        ClientCertType,
        ServerCertType,
        ServerPadding,
    ]
};
pub(crate) const K_NUM_EXTENSIONS: usize = K_EXTENSIONS.len();

impl Extension {
    /// The entry's codepoint (include/openssl/tls1.h's TLSEXT_TYPE_*).
    pub(crate) fn wire_type(self) -> u16 {
        use Extension::*;
        match self {
            ServerName => ext::SERVER_NAME,
            EncryptedClientHello => ext::ENCRYPTED_CLIENT_HELLO,
            ExtendedMasterSecret => ext::EXTENDED_MASTER_SECRET,
            Renegotiate => ext::RENEGOTIATE,
            SupportedGroups => ext::SUPPORTED_GROUPS,
            EcPointFormats => ext::EC_POINT_FORMATS,
            SessionTicket => ext::SESSION_TICKET,
            Alpn => ext::ALPN,
            StatusRequest => ext::STATUS_REQUEST,
            SignatureAlgorithms => ext::SIGNATURE_ALGORITHMS,
            NextProtoNeg => 13172,
            CertificateTimestamp => ext::CERTIFICATE_TIMESTAMP,
            ChannelId => 30032,
            Srtp => 14,
            KeyShare => ext::KEY_SHARE,
            PskKeyExchangeModes => ext::PSK_KEY_EXCHANGE_MODES,
            EarlyData => 42,
            SupportedVersions => ext::SUPPORTED_VERSIONS,
            Cookie => ext::COOKIE,
            QuicTransportParameters => 57,
            QuicTransportParametersLegacy => 0xffa5,
            CertCompression => ext::CERT_COMPRESSION,
            DelegatedCredential => 34,
            ApplicationSettings => ext::APPLICATION_SETTINGS,
            ApplicationSettingsOld => 17513,
            CertificateAuthorities => 47,
            Pake => ext::PAKE,
            TrustAnchors => ext::TRUST_ANCHORS,
            ClientCertType => 19,
            ServerCertType => 20,
            ServerPadding => 4832,
        }
    }
}

/// tls_extension_find: the kExtensions index of codepoint `ext_type`.
pub fn tls_extension_find(ext_type: u16) -> Option<usize> {
    K_EXTENSIONS.iter().position(|e| e.wire_type() == ext_type)
}

fn decode_error() -> SslError {
    SslError::alert(Reason::DECODE_ERROR, SSL_AD_DECODE_ERROR)
}

/// tls1_check_group_id: a group this client configures; a post-quantum group needs TLS 1.3, and zero is
/// never a group.
pub fn tls1_check_group_id(hs: &SslHandshake, version: u16, group_id: u16) -> bool {
    !(is_post_quantum_group(group_id) && version < TLS1_3_VERSION)
        && group_id != 0
        && hs.context.supported_groups(false).contains(&group_id)
}

/// ssl_ext_key_share_parse_serverhello: the server's KeyShareEntry (RFC 8446 §4.2.8) for a group this hello
/// shared, decapsulated into the shared secret; the shares are then dropped. A failed decapsulation is
/// internal_error, whatever the share's own refusal was.
pub fn ssl_ext_key_share_parse_serverhello(
    hs: &mut SslHandshake,
    mut contents: Cbs,
) -> Result<Vec<u8>, SslError> {
    debug_assert!(
        !hs.hello.key_shares.is_empty(),
        "a key_share with no share offered is refused as unsolicited"
    );
    let (Some(group_id), Some(ciphertext)) =
        (contents.get_u16(), contents.get_u16_length_prefixed())
    else {
        return Err(decode_error());
    };
    if !contents.is_empty() {
        return Err(decode_error());
    }
    let Some(share) = hs
        .hello
        .key_shares
        .iter()
        .find(|k| k.group_id() == group_id)
    else {
        return Err(SslError::alert(
            Reason::WRONG_CURVE,
            SSL_AD_ILLEGAL_PARAMETER,
        ));
    };
    let secret = share
        .decap(ciphertext.data())
        .map_err(|e| SslError::alert(e.reason, SSL_AD_INTERNAL_ERROR))?;
    hs.new_session().group_id = group_id;
    hs.hello.key_shares.clear();
    Ok(secret)
}

/// ssl_is_valid_ech_config_list (ssl/encrypted_client_hello.cc's parse_ech_config): a non-empty
/// ECHConfigList (RFC 9849 §4) whose configs of version 0xfe0d are well formed; a config of another version is
/// skipped unread, and a config whose public name or extensions this client cannot use is still valid syntax.
pub fn ssl_is_valid_ech_config_list(list: &[u8]) -> bool {
    const K_ECH_CONFIG_VERSION: u16 = 0xfe0d;
    let mut cbs = Cbs::new(list);
    let Some(mut child) = cbs.get_u16_length_prefixed() else {
        return false;
    };
    if child.is_empty() || !cbs.is_empty() {
        return false;
    }
    let config = |child: &mut Cbs| -> Option<()> {
        let version = child.get_u16()?;
        let mut contents = child.get_u16_length_prefixed()?;
        if version != K_ECH_CONFIG_VERSION {
            return Some(());
        }
        contents.get_u8()?; // config_id
        contents.get_u16()?; // kem_id
        let public_key = contents.get_u16_length_prefixed()?;
        let cipher_suites = contents.get_u16_length_prefixed()?;
        contents.get_u8()?; // maximum_name_length
        let public_name = contents.get_u8_length_prefixed()?;
        let mut extensions = contents.get_u16_length_prefixed()?;
        if public_key.is_empty()
            || cipher_suites.is_empty()
            || cipher_suites.len() % 4 != 0
            || public_name.is_empty()
            || !contents.is_empty()
        {
            return None;
        }
        while !extensions.is_empty() {
            extensions.get_u16()?;
            extensions.get_u16_length_prefixed()?;
        }
        Some(())
    };
    while !child.is_empty() {
        if config(&mut child).is_none() {
            return false;
        }
    }
    true
}

/// ssl_is_sct_list_valid: a SignedCertificateTimestampList (RFC 6962 §3.3) whose list and each SCT are
/// non-empty; the SCTs themselves are not parsed.
pub fn ssl_is_sct_list_valid(contents: &[u8]) -> bool {
    let mut copy = Cbs::new(contents);
    let Some(mut list) = copy.get_u16_length_prefixed() else {
        return false;
    };
    if !copy.is_empty() || list.is_empty() {
        return false;
    }
    while !list.is_empty() {
        match list.get_u16_length_prefixed() {
            Some(sct) if !sct.is_empty() => {}
            _ => return false,
        }
    }
    true
}

/// ssl_is_valid_trust_anchor_id: a RELATIVE-OID's contents of at most 32 bytes.
fn ssl_is_valid_trust_anchor_id(id: &Cbs) -> bool {
    id.len() <= 32 && id.is_valid_asn1_relative_oid()
}

/// ssl_is_valid_trust_anchor_list: TrustAnchorIDs, each an 8-bit-length-prefixed ID.
fn ssl_is_valid_trust_anchor_list(ids: &[u8]) -> bool {
    let mut ids = Cbs::new(ids);
    while !ids.is_empty() {
        match ids.get_u8_length_prefixed() {
            Some(id) if ssl_is_valid_trust_anchor_id(&id) => {}
            _ => return false,
        }
    }
    true
}

/// tls1_parse_peer_sigalgs: a non-empty, even-length list of SignatureSchemes.
pub fn tls1_parse_peer_sigalgs(hs: &mut SslHandshake, sigalgs: Cbs) -> bool {
    if sigalgs.is_empty() || !sigalgs.len().is_multiple_of(2) {
        return false;
    }
    hs.peer_sigalgs = sigalgs
        .data()
        .chunks(2)
        .map(|c| u16::from_be_bytes([c[0], c[1]]))
        .collect();
    true
}

/// A refusal by one entry's parser: SSL_R_ERROR_PARSING_EXTENSION with the parser's alert, unless the
/// parser named its own reason first.
fn parse_error(alert: u8) -> SslError {
    SslError::alert(Reason::ERROR_PARSING_EXTENSION, alert)
}

/// The alert forbid_parse_serverhello and the TLS 1.3-only parsers send for an extension this version's server
/// must not send.
fn unexpected() -> SslError {
    SslError::alert(Reason::UNEXPECTED_EXTENSION, SSL_AD_UNSUPPORTED_EXTENSION)
}

/// ext_ems_parse_serverhello's renegotiation rule: whether extended_master_secret is negotiated may not change.
fn check_renegotiation_ems(hs: &SslHandshake, s3: &Ssl3State) -> Result<(), SslError> {
    match &s3.established_session {
        Some(established) if hs.extended_master_secret != established.extended_master_secret => {
            Err(SslError::alert(
                Reason::RENEGOTIATION_EMS_MISMATCH,
                SSL_AD_ILLEGAL_PARAMETER,
            ))
        }
        _ => Ok(()),
    }
}

/// One kExtensions entry's parse_serverhello at the negotiated `version`, `contents` None when the server did
/// not send it.
fn parse_serverhello(
    hs: &mut SslHandshake,
    s3: &mut Ssl3State,
    version: u16,
    e: Extension,
    contents: Option<Cbs>,
) -> Result<(), SslError> {
    use Extension::*;
    let tls13 = version >= TLS1_3_VERSION;
    // RFC 5746 §3.5 and §4.2: a server may not start or stop binding renegotiations to the connection.
    if e == Renegotiate
        && !tls13
        && s3.initial_handshake_complete
        && contents.is_some() != s3.send_connection_binding
    {
        return Err(SslError::alert(
            Reason::RENEGOTIATION_MISMATCH,
            SSL_AD_HANDSHAKE_FAILURE,
        ));
    }
    if e == ExtendedMasterSecret && contents.is_none() {
        check_renegotiation_ems(hs, s3)?;
    }
    let Some(mut contents) = contents else {
        // Absent, each entry Chrome sends is satisfied: ALPN is optional outside QUIC, and a server without
        // renegotiation_info is accepted under SSL_OP_LEGACY_SERVER_CONNECT, which Chrome sets, unless it
        // bound the connection before (checked above).
        return Ok(());
    };
    match e {
        // The server may acknowledge SNI with an empty extension.
        ServerName if contents.is_empty() => Ok(()),
        ServerName => Err(parse_error(SSL_AD_DECODE_ERROR)),
        // ECH's retry configs come in TLS 1.3's EncryptedExtensions, and a hello offering only ECH GREASE
        // checks them and does not keep them.
        EncryptedClientHello if !tls13 => Err(unexpected()),
        EncryptedClientHello if ssl_is_valid_ech_config_list(contents.data()) => Ok(()),
        EncryptedClientHello => Err(parse_error(SSL_AD_DECODE_ERROR)),
        ExtendedMasterSecret if tls13 || !contents.is_empty() => {
            Err(parse_error(SSL_AD_DECODE_ERROR))
        }
        ExtendedMasterSecret => {
            hs.extended_master_secret = true;
            check_renegotiation_ems(hs, s3)
        }
        Renegotiate if tls13 => Err(parse_error(SSL_AD_ILLEGAL_PARAMETER)),
        Renegotiate => {
            // RFC 5746 §3.4: renegotiated_connection is the previous handshake's client and server
            // verify_data, both empty in an initial handshake.
            let renegotiated = contents
                .get_u8_length_prefixed()
                .filter(|_| contents.is_empty())
                .ok_or(SslError::alert(
                    Reason::RENEGOTIATION_ENCODING_ERR,
                    SSL_AD_ILLEGAL_PARAMETER,
                ))?;
            let expected = [
                s3.previous_client_finished.as_slice(),
                &s3.previous_server_finished,
            ]
            .concat();
            if !renegotiated.mem_equal(&expected) {
                return Err(SslError::alert(
                    Reason::RENEGOTIATION_MISMATCH,
                    SSL_AD_HANDSHAKE_FAILURE,
                ));
            }
            s3.send_connection_binding = true;
            Ok(())
        }
        // Some servers echo supported_groups, which is not enforced.
        SupportedGroups => Ok(()),
        EcPointFormats if tls13 => Err(parse_error(SSL_AD_DECODE_ERROR)),
        EcPointFormats => {
            // RFC 8422 §5.1.2: the uncompressed format must be supported.
            let list = contents
                .get_u8_length_prefixed()
                .filter(|_| contents.is_empty())
                .ok_or(parse_error(SSL_AD_DECODE_ERROR))?;
            if !list.data().contains(&0) {
                return Err(parse_error(SSL_AD_ILLEGAL_PARAMETER));
            }
            Ok(())
        }
        SessionTicket if tls13 || !contents.is_empty() => Err(parse_error(SSL_AD_DECODE_ERROR)),
        SessionTicket => {
            hs.ticket_expected = true;
            Ok(())
        }
        Alpn => {
            // A ProtocolNameList of exactly one non-empty name, one this client offered.
            let mut list = contents
                .get_u16_length_prefixed()
                .ok_or(parse_error(SSL_AD_DECODE_ERROR))?;
            let name = list
                .get_u8_length_prefixed()
                .ok_or(parse_error(SSL_AD_DECODE_ERROR))?;
            if !contents.is_empty() || name.is_empty() || !list.is_empty() {
                return Err(parse_error(SSL_AD_DECODE_ERROR));
            }
            if !hs
                .config
                .alpn_protos
                .iter()
                .any(|p| p.wire() == name.data())
            {
                return Err(SslError::alert(
                    Reason::INVALID_ALPN_PROTOCOL,
                    SSL_AD_ILLEGAL_PARAMETER,
                ));
            }
            s3.alpn_selected = name.data().to_vec();
            Ok(())
        }
        // TLS 1.3 carries the OCSP response in the Certificate. Every suite Chrome offers authenticates by
        // certificate, so TLS 1.2's status_request only announces a CertificateStatus.
        StatusRequest if tls13 || !contents.is_empty() => Err(parse_error(SSL_AD_DECODE_ERROR)),
        StatusRequest => {
            hs.certificate_status_expected = true;
            Ok(())
        }
        // TLS 1.3 carries SCTs in the Certificate.
        CertificateTimestamp if tls13 || !ssl_is_sct_list_valid(contents.data()) => {
            Err(parse_error(SSL_AD_DECODE_ERROR))
        }
        // A resumption keeps the original session's SCTs; RFC 6962 does not forbid resending them.
        CertificateTimestamp => {
            if !s3.session_reused {
                hs.new_session().signed_cert_timestamp_list = Some(contents.data().to_vec());
            }
            Ok(())
        }
        // The server may not echo it; it negotiates in its CertificateRequest.
        CertCompression => Err(parse_error(SSL_AD_DECODE_ERROR)),
        // forbid_parse_serverhello: extensions a server must not send.
        SignatureAlgorithms
        | KeyShare
        | PskKeyExchangeModes
        | SupportedVersions
        | Cookie
        | DelegatedCredential
        | CertificateAuthorities
        | Pake => Err(unexpected()),
        // ALPS requires TLS 1.3.
        ApplicationSettings if !tls13 => Err(unexpected()),
        ApplicationSettings => {
            // Consistency with ALPN is checked once every extension is read.
            let session = hs.new_session();
            session.peer_application_settings = contents.data().to_vec();
            session.has_application_settings = true;
            Ok(())
        }
        TrustAnchors if !tls13 => Err(unexpected()),
        TrustAnchors => {
            let list = contents
                .get_u16_length_prefixed()
                .ok_or(parse_error(SSL_AD_DECODE_ERROR))?;
            if list.is_empty()
                || !ssl_is_valid_trust_anchor_list(list.data())
                || !contents.is_empty()
            {
                return Err(parse_error(SSL_AD_DECODE_ERROR));
            }
            hs.peer_available_trust_anchors = list.data().to_vec();
            Ok(())
        }
        // Entries Chrome's ClientHello never carries, so their server extensions are refused as unsolicited
        // before reaching a parser.
        NextProtoNeg
        | ChannelId
        | Srtp
        | EarlyData
        | QuicTransportParameters
        | QuicTransportParametersLegacy
        | ApplicationSettingsOld
        | ClientCertType
        | ServerCertType
        | ServerPadding => {
            apiclient_check::dfail!(&format!("{e:?} is never sent, so never answered"));
            Err(unexpected())
        }
    }
}

/// ssl_parse_serverhello_tlsext for TLS 1.2's ServerHello or TLS 1.3's EncryptedExtensions
/// (ssl_scan_serverhello_tlsext, then ssl_check_serverhello_tlsext): no type twice, every type one this
/// ClientHello sent, each entry's parser at the negotiated version, then ALPS only with a negotiated ALPN
/// protocol it was offered for.
pub fn ssl_parse_serverhello_tlsext(
    hs: &mut SslHandshake,
    s3: &mut Ssl3State,
    extensions: Cbs,
) -> Result<(), SslError> {
    let version = s3.version().expect("ServerHello fixed the version");
    // tls1_check_duplicate_extensions.
    let mut types = Vec::new();
    let mut c = extensions;
    while !c.is_empty() {
        let (Some(t), Some(_)) = (c.get_u16(), c.get_u16_length_prefixed()) else {
            return Err(decode_error());
        };
        types.push(t);
    }
    types.sort_unstable();
    if types.windows(2).any(|w| w[0] == w[1]) {
        return Err(decode_error());
    }

    let unexpected = SslError::alert(Reason::UNEXPECTED_EXTENSION, SSL_AD_UNSUPPORTED_EXTENSION);
    let mut received = 0u32;
    let mut c = extensions;
    while !c.is_empty() {
        let t = c.get_u16().expect("checked above");
        let body = c.get_u16_length_prefixed().expect("checked above");
        let Some(i) = tls_extension_find(t) else {
            return Err(unexpected);
        };
        if hs.hello.extensions_sent & (1 << i) == 0 {
            return Err(unexpected);
        }
        received |= 1 << i;
        parse_serverhello(hs, s3, version, K_EXTENSIONS[i], Some(body))?;
    }
    for (i, &e) in K_EXTENSIONS.iter().enumerate() {
        if received & (1 << i) == 0 {
            parse_serverhello(hs, s3, version, e, None)?;
        }
    }

    // ssl_check_serverhello_tlsext.
    if hs
        .new_session
        .as_ref()
        .is_some_and(|s| s.has_application_settings)
    {
        if s3.alpn_selected.is_empty() {
            return Err(SslError::alert(
                Reason::NEGOTIATED_ALPS_WITHOUT_ALPN,
                SSL_AD_ILLEGAL_PARAMETER,
            ));
        }
        let Some((_, settings)) = hs
            .config
            .application_settings
            .iter()
            .find(|(p, _)| p.wire() == s3.alpn_selected.as_slice())
        else {
            return Err(SslError::alert(
                Reason::INVALID_ALPN_PROTOCOL,
                SSL_AD_ILLEGAL_PARAMETER,
            ));
        };
        let settings = settings.clone();
        hs.new_session().local_application_settings = settings;
    }
    Ok(())
}
