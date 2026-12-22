//! Chromium net/http/alternative_service.cc at 159.0.8154.112: an alternative service an origin advertised (RFC
//! 7838), how long it may be used, and the ALTSVC frame's or Alt-Svc field's entries as HttpServerProperties
//! keeps them.
//!
//! Not ported: the histogram functions (HistogramAlternateProtocolUsage, HistogramBrokenAlternateProtocolLocation)
//! and AlternativeServiceInfo::ToString, which feeds the NetLog and net-internals only.

use crate::base::host_port_pair::HostPortPair;
use crate::base::time::{Time, TimeDelta};
use crate::quiche::http2::core::spdy_alt_svc_wire_format::AlternativeServiceVector;
use crate::quiche::quic::core::http::spdy_utils::extract_quic_version_from_alt_svc_entry;
use crate::quiche::quic::core::quic_versions::{ParsedQuicVersion, ParsedQuicVersionVector};
use crate::ssl::ssl_config::{NextProto, next_proto_from_string, next_proto_to_string};

/// IsAlternateProtocolValid: HTTP/2 and QUIC can be alternatives; HTTP/1.1 and an unknown protocol cannot.
pub fn is_alternate_protocol_valid(protocol: Option<NextProto>) -> bool {
    matches!(protocol, Some(NextProto::Http2 | NextProto::Quic))
}

/// IsProtocolEnabled. Chrome's kProtoUnknown arm is NOTREACHED, so the protocol is a known one here.
pub fn is_protocol_enabled(
    protocol: NextProto,
    is_http2_enabled: bool,
    is_quic_enabled: bool,
) -> bool {
    match protocol {
        NextProto::Http11 => true,
        NextProto::Http2 => is_http2_enabled,
        NextProto::Quic => is_quic_enabled,
    }
}

/// AlternativeService: a protocol at a host and port. Its ordering is Chrome's defaulted operator<=>, over the
/// fields in this order.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AlternativeService {
    pub protocol: Option<NextProto>,
    pub host: String,
    pub port: u16,
}

impl AlternativeService {
    pub fn new(protocol: Option<NextProto>, host: &str, port: u16) -> Self {
        Self {
            protocol,
            host: host.to_owned(),
            port,
        }
    }

    pub fn from_host_port_pair(protocol: Option<NextProto>, host_port_pair: &HostPortPair) -> Self {
        Self::new(protocol, host_port_pair.host(), host_port_pair.port())
    }

    pub fn get_host_port_pair(&self) -> HostPortPair {
        HostPortPair::new(&self.host, self.port)
    }
}

/// ToString: "protocol host:port", such as "h2 www.google.com:1234".
impl std::fmt::Display for AlternativeService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} {}:{}",
            next_proto_to_string(self.protocol),
            self.host,
            self.port
        )
    }
}

/// AlternativeServiceInfo: an alternative service, when it expires, and for QUIC the versions the server
/// advertised that Chrome supports, in the server's order (empty: the versions the stack runs).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AlternativeServiceInfo {
    alternative_service: AlternativeService,
    expiration: Time,
    advertised_versions: ParsedQuicVersionVector,
}

pub type AlternativeServiceInfoVector = Vec<AlternativeServiceInfo>;

impl AlternativeServiceInfo {
    /// The private constructor: the versions are kept for QUIC only.
    fn new(
        alternative_service: AlternativeService,
        expiration: Time,
        advertised_versions: ParsedQuicVersionVector,
    ) -> Self {
        let advertised_versions = if alternative_service.protocol == Some(NextProto::Quic) {
            advertised_versions
        } else {
            ParsedQuicVersionVector::new()
        };
        Self {
            alternative_service,
            expiration,
            advertised_versions,
        }
    }

    pub fn create_http2_alternative_service_info(
        alternative_service: AlternativeService,
        expiration: Time,
    ) -> Self {
        debug_assert_eq!(alternative_service.protocol, Some(NextProto::Http2));
        Self::new(
            alternative_service,
            expiration,
            ParsedQuicVersionVector::new(),
        )
    }

    pub fn create_quic_alternative_service_info(
        alternative_service: AlternativeService,
        expiration: Time,
        advertised_versions: ParsedQuicVersionVector,
    ) -> Self {
        debug_assert_eq!(alternative_service.protocol, Some(NextProto::Quic));
        Self::new(alternative_service, expiration, advertised_versions)
    }

    pub fn set_alternative_service(&mut self, alternative_service: AlternativeService) {
        self.alternative_service = alternative_service;
    }

    pub fn set_protocol(&mut self, protocol: Option<NextProto>) {
        self.alternative_service.protocol = protocol;
    }

    pub fn set_host(&mut self, host: &str) {
        self.alternative_service.host = host.to_owned();
    }

    pub fn set_port(&mut self, port: u16) {
        self.alternative_service.port = port;
    }

    pub fn set_expiration(&mut self, expiration: Time) {
        self.expiration = expiration;
    }

    /// SetAdvertisedVersions: a QUIC alternative's versions, sorted by transport version; ignored for others.
    pub fn set_advertised_versions(&mut self, advertised_versions: &[ParsedQuicVersion]) {
        if self.alternative_service.protocol != Some(NextProto::Quic) {
            return;
        }
        self.advertised_versions = advertised_versions.to_vec();
        self.advertised_versions
            .sort_by_key(|version| version.transport_version);
    }

    pub fn alternative_service(&self) -> &AlternativeService {
        &self.alternative_service
    }

    pub fn protocol(&self) -> Option<NextProto> {
        self.alternative_service.protocol
    }

    pub fn get_host_port_pair(&self) -> HostPortPair {
        self.alternative_service.get_host_port_pair()
    }

    pub fn expiration(&self) -> Time {
        self.expiration
    }

    pub fn advertised_versions(&self) -> &[ParsedQuicVersion] {
        &self.advertised_versions
    }
}

/// ProcessAlternativeServices: the entries of an ALTSVC frame or Alt-Svc field that name an enabled alternative,
/// each expiring max-age seconds after `now` (Chrome's base::Time::Now(), the caller's clock here). A legacy
/// "quic" or "hq" entry is ignored; an entry naming an unknown protocol is QUIC when its ALPN names a supported
/// version. Chrome's IsPortValid check passes every entry, whose port is a u16. An entry whose host is not UTF-8
/// is skipped, since HostPortPair holds a String: Chrome keeps it, and its connect fails at host resolution and
/// marks it broken, so a request goes to its origin either way.
pub fn process_alternative_services(
    alternative_service_vector: &AlternativeServiceVector,
    is_http2_enabled: bool,
    is_quic_enabled: bool,
    supported_quic_versions: &[ParsedQuicVersion],
    now: Time,
) -> AlternativeServiceInfoVector {
    let mut alternative_service_info_vector = AlternativeServiceInfoVector::new();
    for alternative_service_entry in alternative_service_vector {
        let mut protocol = next_proto_from_string(&alternative_service_entry.protocol_id);
        let mut advertised_versions = ParsedQuicVersionVector::new();
        if protocol == Some(NextProto::Quic) {
            continue;
        } else if !is_alternate_protocol_valid(protocol) {
            let version = extract_quic_version_from_alt_svc_entry(
                alternative_service_entry,
                supported_quic_versions,
            );
            if version == ParsedQuicVersion::unsupported() {
                continue;
            }
            protocol = Some(NextProto::Quic);
            advertised_versions = vec![version];
        }
        let Some(protocol) = protocol.filter(|&p| is_alternate_protocol_valid(Some(p))) else {
            continue;
        };
        if !is_protocol_enabled(protocol, is_http2_enabled, is_quic_enabled) {
            continue;
        }

        let Ok(host) = std::str::from_utf8(&alternative_service_entry.host) else {
            continue;
        };
        let alternative_service =
            AlternativeService::new(Some(protocol), host, alternative_service_entry.port);
        let expiration =
            now + TimeDelta::from_seconds(i64::from(alternative_service_entry.max_age_seconds));
        alternative_service_info_vector.push(if protocol == NextProto::Quic {
            AlternativeServiceInfo::create_quic_alternative_service_info(
                alternative_service,
                expiration,
                advertised_versions,
            )
        } else {
            AlternativeServiceInfo::create_http2_alternative_service_info(
                alternative_service,
                expiration,
            )
        });
    }
    alternative_service_info_vector
}
