//! What SSLClientSocketImpl::Init (net/socket/ssl_client_socket_impl.cc) configures BoringSSL with, at Chrome
//! 155's default features and with no enterprise policy set: SSLContextConfig (net/ssl/ssl_config_service.h),
//! shared by every connection of a profile, and SSLConfig (net/ssl/ssl_config.h), one per connection.

/// TLS 1.2 and TLS 1.3 on the wire (RFC 8446 §4.2.1 Supported Versions).
pub const TLS1_2_VERSION: u16 = 0x0303;
pub const TLS1_3_VERSION: u16 = 0x0304;

/// RFC 8446 §4.2.7 Supported Groups codepoints, as BoringSSL's SSL_GROUP_* names them.
pub const SSL_GROUP_SECP256R1: u16 = 23;
pub const SSL_GROUP_SECP384R1: u16 = 24;
pub const SSL_GROUP_X25519: u16 = 29;
pub const SSL_GROUP_X25519_MLKEM768: u16 = 0x11ec;

/// ssl/extensions.cc's is_post_quantum_group, over the groups Chrome configures.
pub fn is_post_quantum_group(id: u16) -> bool {
    id == SSL_GROUP_X25519_MLKEM768
}

/// A group Chrome offers, and whether its first ClientHello carries a key share for it (SSLNamedGroupInfo).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NamedGroup {
    pub group_id: u16,
    pub send_key_share: bool,
}

/// The trust anchor IDs Chrome 155 requests (draft-ietf-tls-trust-anchor-ids), in its order: Chrome's
/// SSLContextConfig::trust_anchor_ids from its root store component, measured in its ClientHello with
/// testing/wire_capture.mjs (186 bytes with the list's length).
const TRUST_ANCHOR_IDS: &str = "44947.2.1,44947.2.6,44947.2.13,44947.2.14,44947.2.15,44947.2.18,44947.2.19,44947.2.20,\
    52580.200109.1.7,52580.200109.1.8,52580.200109.1.9,52580.200109.1.10,52580.200109.1.11,52580.200109.1.12,\
    52580.200109.1.13,52580.200109.1.18,52580.200109.1.19,11129.9.1,11129.9.4,11129.9.5,11129.9.6,11129.9.7,\
    11129.9.8,11129.9.10,11129.9.11,11129.9.12,11129.9.13,11129.9.15";

/// `ids` as SSL_set1_requested_trust_anchors takes them: each ID a non-empty 8-bit-length-prefixed relative OID,
/// its arcs in base 128 with the high bit set on every byte but an arc's last (X.690 §8.20 Encoding of a relative
/// object identifier value).
pub fn encode_trust_anchor_ids(ids: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for id in ids.split(',') {
        let mut enc: Vec<u8> = Vec::new();
        for arc in id.split('.') {
            let mut v: u32 = arc
                .parse()
                .expect("a trust anchor ID arc is a decimal number");
            let mut bytes = vec![(v & 0x7f) as u8];
            v >>= 7;
            while v > 0 {
                bytes.push((v & 0x7f) as u8 | 0x80);
                v >>= 7;
            }
            enc.extend(bytes.iter().rev());
        }
        out.push(u8::try_from(enc.len()).expect("a trust anchor ID is at most 255 bytes"));
        out.extend(enc);
    }
    out
}

/// SSLContextConfig at its defaults.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SslContextConfig {
    pub version_min: u16,
    pub version_max: u16,
    pub supported_named_groups: Vec<NamedGroup>,
    /// The encoded trust anchor ID list (encode_trust_anchor_ids); empty sends no trust_anchors extension
    /// (ShouldAdvertiseTrustAnchorIDs).
    pub trust_anchor_ids: Vec<u8>,
}

impl SslContextConfig {
    /// ssl_config.h's kDefaultSSLVersionMin and kDefaultSSLVersionMax, ssl_config_service.cc's
    /// kDefaultSSLSupportedGroups, and kTLSTrustAnchorIDs enabled by default (net/base/features.cc).
    pub fn chrome() -> Self {
        Self {
            version_min: TLS1_2_VERSION,
            version_max: TLS1_3_VERSION,
            supported_named_groups: vec![
                NamedGroup {
                    group_id: SSL_GROUP_X25519_MLKEM768,
                    send_key_share: true,
                },
                NamedGroup {
                    group_id: SSL_GROUP_X25519,
                    send_key_share: true,
                },
                NamedGroup {
                    group_id: SSL_GROUP_SECP256R1,
                    send_key_share: false,
                },
                NamedGroup {
                    group_id: SSL_GROUP_SECP384R1,
                    send_key_share: false,
                },
            ],
            trust_anchor_ids: encode_trust_anchor_ids(TRUST_ANCHOR_IDS),
        }
    }

    /// SSLContextConfig::GetSupportedGroups.
    pub fn supported_groups(&self, key_shares_only: bool) -> Vec<u16> {
        self.supported_named_groups
            .iter()
            .filter(|g| !key_shares_only || g.send_key_share)
            .map(|g| g.group_id)
            .collect()
    }
}

/// An ALPN protocol (net/socket/next_proto.h NextProto), by its RFC 7301 identification sequence. Chrome's
/// kProtoUnknown is None; the variants are in Chrome's order, which AlternativeService's ordering compares.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NextProto {
    Http11,
    Http2,
    Quic,
}

impl NextProto {
    /// NextProtoToString, which SSLClientSocketImpl also serializes ALPN with.
    pub fn wire(self) -> &'static [u8] {
        match self {
            NextProto::Http11 => b"http/1.1",
            NextProto::Http2 => b"h2",
            NextProto::Quic => b"quic",
        }
    }
}

/// NextProtoFromString: "quic" and "hq" name QUIC; None is kProtoUnknown.
pub fn next_proto_from_string(proto_string: &[u8]) -> Option<NextProto> {
    match proto_string {
        b"http/1.1" => Some(NextProto::Http11),
        b"h2" => Some(NextProto::Http2),
        b"quic" | b"hq" => Some(NextProto::Quic),
        _ => None,
    }
}

/// NextProtoToString over Chrome's NextProto, kProtoUnknown included.
pub fn next_proto_to_string(next_proto: Option<NextProto>) -> &'static str {
    match next_proto {
        Some(p) => std::str::from_utf8(p.wire()).expect("an ALPN name is ASCII"),
        None => "unknown",
    }
}

/// SSLConfig, the per-connection half.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SslConfig {
    pub alpn_protos: Vec<NextProto>,
    /// ALPS (draft-vvv-tls-alps) settings per protocol; a protocol also in `alpn_protos` gets an ALPS offer,
    /// and its settings go in the client's EncryptedExtensions.
    pub application_settings: Vec<(NextProto, Vec<u8>)>,
    /// EchMode::kOpportunistic rather than kDisabled, which sends ECH GREASE (https() says why it is on).
    pub ech_enabled: bool,
    /// SSLConfig::send_client_cert: the person chose what to answer a CertificateRequest with. Without a
    /// choice the handshake stops to ask (ERR_SSL_CLIENT_AUTH_CERT_NEEDED); with one it sends no certificate.
    /// Named residual. Not covered: a chosen certificate and its CertificateVerify. Next diff: client
    /// certificates as zone state, whose key signs in the zone. Absence shows as a site that requires a client
    /// certificate refusing a handshake Chrome completes with the person's certificate.
    pub send_client_cert: bool,
    /// The session the zone's cache found for this connection (SSL_set_session from SSLClientSessionCache's
    /// Lookup), already judged unexpired by the zone, which owns the clock.
    pub session: Option<super::ssl_session::SslSession>,
    /// IsRenegotiationAllowed's inputs: whether a connection without an ALPN protocol, and which protocols,
    /// may renegotiate (renego_allowed_default, renego_allowed_for_protos).
    pub renego_allowed_default: bool,
    pub renego_allowed_for_protos: Vec<NextProto>,
}

impl SslConfig {
    /// An HTTPS connection's configuration, as net/http/http_network_session.cc builds next_protos_ and
    /// application_settings_: h2 then http/1.1, and ALPS for h2 with empty settings (kAlpsForHttp2, enabled by
    /// default). HttpStreamPool::AttemptManager allows renegotiation for HTTP/1.1 and without ALPN, where a
    /// server asks for a client certificate on a request it has already read.
    ///
    /// ECH is on as in Chrome 155.0.8059.84 without the EncryptedClientHelloEnabled policy, where no feature
    /// gates it: SSLConfigServiceManager::RegisterPrefs registers `prefs::kEncryptedClientHelloEnabled` true
    /// (chrome/browser/ssl/ssl_config_service_manager.cc), SSLConfigServiceMojo::GetEchMode answers
    /// kOpportunistic while it holds and no EchModeGetter is set (Android's alone;
    /// services/network/ssl_config_service_mojo.cc), and SSLClientSocketImpl::ConfigureEch then calls
    /// SSL_set_enable_ech_grease (net/socket/ssl_client_socket_impl.cc).
    pub fn https() -> Self {
        Self {
            alpn_protos: vec![NextProto::Http2, NextProto::Http11],
            application_settings: vec![(NextProto::Http2, Vec::new())],
            ech_enabled: true,
            send_client_cert: false,
            session: None,
            renego_allowed_default: true,
            renego_allowed_for_protos: vec![NextProto::Http11],
        }
    }

    /// `https` for a WebSocket's connection, which speaks HTTP/1.1 (connect_job_factory.cc's AlpnMode::kHttp11Only).
    pub fn http11_only() -> Self {
        Self {
            alpn_protos: vec![NextProto::Http11],
            ..Self::https()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// X.690 §8.20.5's example, {8571 3 2} as C2 7B 03 02, behind its length; and the 186-byte trust_anchors
    /// extension Chrome 155 sends is these IDs behind its 2-byte list length.
    #[test]
    fn relative_oids() {
        assert_eq!(encode_trust_anchor_ids("8571.3.2"), [4, 0xc2, 0x7b, 3, 2]);
        assert_eq!(
            encode_trust_anchor_ids("44947.2.1"),
            [5, 0x82, 0xdf, 0x13, 2, 1]
        );
        assert_eq!(SslContextConfig::chrome().trust_anchor_ids.len() + 2, 186);
    }

    #[test]
    fn key_share_groups() {
        let c = SslContextConfig::chrome();
        assert_eq!(c.supported_groups(false), [0x11ec, 29, 23, 24]);
        assert_eq!(c.supported_groups(true), [0x11ec, 29]);
    }
}
