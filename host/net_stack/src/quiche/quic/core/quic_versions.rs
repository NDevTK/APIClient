//! quiche/quic/core/quic_versions.cc at 0b2bc13f: the QUIC versions quiche names, their wire labels, ALPNs and
//! strings. Chrome's client runs RFCv1 alone (net/quic/quic_context.h's DefaultSupportedQuicVersions), but every
//! version quiche names is kept as data, so a Version Negotiation packet listing one reads as it does in Chrome.
//! The version flags take their external values, so QuicEnableVersion and QuicDisableVersion, which only tests
//! call, are not ported, nor is the GREASE label quic_disable_version_negotiation_grease_randomness fixes, a
//! protocol flag false outside tests.

use std::fmt;

use super::crypto::quic_random;
use super::quic_tag::{make_quic_tag, quic_tag_to_string, strip_ascii_whitespace};

/// A version's number, as quiche numbers them. Strings can name any number, so it is an integer with named values.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct QuicTransportVersion(pub i32);

impl QuicTransportVersion {
    pub const QUIC_VERSION_UNSUPPORTED: Self = Self(0);
    /// IETF draft-17's header format with demultiplexing.
    pub const QUIC_VERSION_46: Self = Self(46);
    pub const QUIC_VERSION_IETF_DRAFT_29: Self = Self(73);
    /// RFC 9000.
    pub const QUIC_VERSION_IETF_RFC_V1: Self = Self(80);
    /// RFC 9369.
    pub const QUIC_VERSION_IETF_RFC_V2: Self = Self(82);
    /// The version GREASE labels stand for (RFC 9000 §15 Versions).
    pub const QUIC_VERSION_RESERVED_FOR_NEGOTIATION: Self = Self(999);
    pub const QUIC_VERSION_MAX_VALUE: Self = Self::QUIC_VERSION_RESERVED_FOR_NEGOTIATION;
}

/// QuicVersionToString: the constant's name, or QUIC_VERSION_UNKNOWN with the number.
pub fn quic_version_to_string(transport_version: QuicTransportVersion) -> String {
    type T = QuicTransportVersion;
    let name = match transport_version {
        T::QUIC_VERSION_46 => "QUIC_VERSION_46",
        T::QUIC_VERSION_IETF_DRAFT_29 => "QUIC_VERSION_IETF_DRAFT_29",
        T::QUIC_VERSION_IETF_RFC_V1 => "QUIC_VERSION_IETF_RFC_V1",
        T::QUIC_VERSION_IETF_RFC_V2 => "QUIC_VERSION_IETF_RFC_V2",
        T::QUIC_VERSION_UNSUPPORTED => "QUIC_VERSION_UNSUPPORTED",
        T::QUIC_VERSION_RESERVED_FOR_NEGOTIATION => "QUIC_VERSION_RESERVED_FOR_NEGOTIATION",
        _ => return format!("QUIC_VERSION_UNKNOWN({})", transport_version.0),
    };
    name.to_string()
}

/// VersionIsIetfQuic: every version after Q046 uses IETF QUIC's packets and frames.
pub const fn version_is_ietf_quic(transport_version: QuicTransportVersion) -> bool {
    transport_version.0 > QuicTransportVersion::QUIC_VERSION_46.0
}

/// TransportVersionIsValid: whether `transport_version` is one quiche names.
pub fn transport_version_is_valid(transport_version: QuicTransportVersion) -> bool {
    type T = QuicTransportVersion;
    [
        T::QUIC_VERSION_IETF_RFC_V2,
        T::QUIC_VERSION_IETF_RFC_V1,
        T::QUIC_VERSION_IETF_DRAFT_29,
        T::QUIC_VERSION_46,
        T::QUIC_VERSION_RESERVED_FOR_NEGOTIATION,
        T::QUIC_VERSION_UNSUPPORTED,
    ]
    .contains(&transport_version)
}

/// A version, which decides the wire format and the handshake.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ParsedQuicVersion {
    pub transport_version: QuicTransportVersion,
}

impl ParsedQuicVersion {
    pub const fn new(transport_version: QuicTransportVersion) -> Self {
        Self { transport_version }
    }
    pub const fn rfc_v2() -> Self {
        Self::new(QuicTransportVersion::QUIC_VERSION_IETF_RFC_V2)
    }
    pub const fn rfc_v1() -> Self {
        Self::new(QuicTransportVersion::QUIC_VERSION_IETF_RFC_V1)
    }
    pub const fn draft29() -> Self {
        Self::new(QuicTransportVersion::QUIC_VERSION_IETF_DRAFT_29)
    }
    pub const fn q046() -> Self {
        Self::new(QuicTransportVersion::QUIC_VERSION_46)
    }
    pub const fn unsupported() -> Self {
        Self::new(QuicTransportVersion::QUIC_VERSION_UNSUPPORTED)
    }
    pub const fn reserved_for_negotiation() -> Self {
        Self::new(QuicTransportVersion::QUIC_VERSION_RESERVED_FOR_NEGOTIATION)
    }

    pub fn is_known(&self) -> bool {
        self.transport_version != QuicTransportVersion::QUIC_VERSION_UNSUPPORTED
    }

    pub fn is_ietf_quic(&self) -> bool {
        version_is_ietf_quic(self.transport_version)
    }

    /// Whether the transport parameters go in the draft's extension codepoint, 0xffa5.
    pub fn uses_legacy_tls_extension(&self) -> bool {
        debug_assert!(self.is_known());
        self.transport_version == QuicTransportVersion::QUIC_VERSION_IETF_DRAFT_29
    }

    /// Whether the long header's packet types take RFC 9369's values.
    pub fn uses_v2_packet_types(&self) -> bool {
        debug_assert!(self.is_known());
        self.transport_version == QuicTransportVersion::QUIC_VERSION_IETF_RFC_V2
    }

    /// Whether the version shares RFCv1's ALPN, h3, so that an "h3" never names it.
    pub fn alpn_defer_to_rfc_v1(&self) -> bool {
        debug_assert!(self.is_known());
        self.transport_version == QuicTransportVersion::QUIC_VERSION_IETF_RFC_V2
    }
}

impl fmt::Display for ParsedQuicVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&parsed_quic_version_to_string(*self))
    }
}

pub type ParsedQuicVersionVector = Vec<ParsedQuicVersion>;
/// A version as the wire carries it.
pub type QuicVersionLabel = u32;
pub type QuicVersionLabelVector = Vec<QuicVersionLabel>;
pub type QuicTransportVersionVector = Vec<QuicTransportVersion>;

/// The external values of the version flags (quiche_feature_flags_list.h).
const QUIC_ENABLE_VERSION_RFCV2: bool = false;
const QUIC_DISABLE_VERSION_RFCV1: bool = false;
const QUIC_DISABLE_VERSION_DRAFT_29: bool = false;
const QUIC_DISABLE_VERSION_Q046: bool = true;

/// SupportedVersions: every version quiche supports, the most preferred first.
pub const fn supported_versions() -> [ParsedQuicVersion; 4] {
    [
        ParsedQuicVersion::rfc_v2(),
        ParsedQuicVersion::rfc_v1(),
        ParsedQuicVersion::draft29(),
        ParsedQuicVersion::q046(),
    ]
}

/// MakeVersionLabel: the label whose bytes on the wire are `a`, `b`, `c`, `d`.
pub const fn make_version_label(a: u8, b: u8, c: u8, d: u8) -> QuicVersionLabel {
    make_quic_tag(d, c, b, a)
}

/// CreateRandomVersionLabelForNegotiation: a reserved label of the form 0x?a?a?a?a (RFC 9000 §15 Versions).
fn create_random_version_label_for_negotiation() -> QuicVersionLabel {
    let mut bytes = [0u8; 4];
    quic_random::get_instance().rand_bytes(&mut bytes);
    (u32::from_ne_bytes(bytes) & 0xf0f0_f0f0) | 0x0a0a_0a0a
}

/// CreateQuicVersionLabel: the label of `parsed_version`, a fresh GREASE label for the reserved version.
pub fn create_quic_version_label(parsed_version: ParsedQuicVersion) -> QuicVersionLabel {
    if parsed_version == ParsedQuicVersion::rfc_v2() {
        make_version_label(0x6b, 0x33, 0x43, 0xcf)
    } else if parsed_version == ParsedQuicVersion::rfc_v1() {
        make_version_label(0x00, 0x00, 0x00, 0x01)
    } else if parsed_version == ParsedQuicVersion::draft29() {
        make_version_label(0xff, 0x00, 0x00, 29)
    } else if parsed_version == ParsedQuicVersion::q046() {
        make_version_label(b'Q', b'0', b'4', b'6')
    } else if parsed_version == ParsedQuicVersion::reserved_for_negotiation() {
        create_random_version_label_for_negotiation()
    } else {
        apiclient_check::dfail!(&format!(
            "Unsupported version {}",
            quic_version_to_string(parsed_version.transport_version)
        ));
        0
    }
}

/// CreateQuicVersionLabelVector.
pub fn create_quic_version_label_vector(versions: &[ParsedQuicVersion]) -> QuicVersionLabelVector {
    versions
        .iter()
        .map(|&v| create_quic_version_label(v))
        .collect()
}

/// AllSupportedVersions.
pub fn all_supported_versions() -> ParsedQuicVersionVector {
    supported_versions().to_vec()
}

/// CurrentSupportedVersions: the supported versions the flags leave on.
pub fn current_supported_versions() -> ParsedQuicVersionVector {
    filter_supported_versions(all_supported_versions())
}

/// FilterSupportedVersions: `versions` less those the flags turn off.
pub fn filter_supported_versions(versions: ParsedQuicVersionVector) -> ParsedQuicVersionVector {
    versions
        .into_iter()
        .filter(|&version| {
            if version == ParsedQuicVersion::rfc_v2() {
                QUIC_ENABLE_VERSION_RFCV2
            } else if version == ParsedQuicVersion::rfc_v1() {
                !QUIC_DISABLE_VERSION_RFCV1
            } else if version == ParsedQuicVersion::draft29() {
                !QUIC_DISABLE_VERSION_DRAFT_29
            } else if version == ParsedQuicVersion::q046() {
                !QUIC_DISABLE_VERSION_Q046
            } else {
                apiclient_check::dfail!(&format!("QUIC version {version} has no flag protection"));
                true
            }
        })
        .collect()
}

/// The versions of `versions` whose handshake is QUIC_CRYPTO (`tls` false) or TLS (`tls` true).
fn with_handshake(versions: ParsedQuicVersionVector, tls: bool) -> ParsedQuicVersionVector {
    let versions: ParsedQuicVersionVector = versions
        .into_iter()
        .filter(|v| v.is_ietf_quic() == tls)
        .collect();
    if versions.is_empty() {
        apiclient_check::dfail!(if tls {
            "No version with TLS handshake found."
        } else {
            "No version with QUIC crypto found."
        });
    }
    versions
}

/// AllSupportedVersionsWithQuicCrypto.
pub fn all_supported_versions_with_quic_crypto() -> ParsedQuicVersionVector {
    with_handshake(all_supported_versions(), false)
}

/// CurrentSupportedVersionsWithQuicCrypto: empty under the external flags, which turn Q046 off, so calling it is
/// a QUIC_BUG in quiche and a DFAIL here.
pub fn current_supported_versions_with_quic_crypto() -> ParsedQuicVersionVector {
    with_handshake(current_supported_versions(), false)
}

/// AllSupportedVersionsWithTls.
pub fn all_supported_versions_with_tls() -> ParsedQuicVersionVector {
    with_handshake(all_supported_versions(), true)
}

/// CurrentSupportedVersionsWithTls.
pub fn current_supported_versions_with_tls() -> ParsedQuicVersionVector {
    with_handshake(current_supported_versions(), true)
}

/// ObsoleteSupportedVersions: the supported versions a client no longer offers.
pub fn obsolete_supported_versions() -> ParsedQuicVersionVector {
    vec![ParsedQuicVersion::q046(), ParsedQuicVersion::draft29()]
}

/// IsObsoleteSupportedVersion.
pub fn is_obsolete_supported_version(version: ParsedQuicVersion) -> bool {
    obsolete_supported_versions().contains(&version)
}

/// CurrentSupportedVersionsForClients: the current TLS versions from RFCv1 on.
pub fn current_supported_versions_for_clients() -> ParsedQuicVersionVector {
    let versions: ParsedQuicVersionVector = current_supported_versions_with_tls()
        .into_iter()
        .filter(|v| v.transport_version >= QuicTransportVersion::QUIC_VERSION_IETF_RFC_V1)
        .collect();
    if versions.is_empty() {
        apiclient_check::dfail!("No supported client versions found.");
    }
    versions
}

/// CurrentSupportedHttp3Versions: the current versions that speak HTTP/3.
pub fn current_supported_http3_versions() -> ParsedQuicVersionVector {
    let versions: ParsedQuicVersionVector = current_supported_versions()
        .into_iter()
        .filter(ParsedQuicVersion::is_ietf_quic)
        .collect();
    if versions.is_empty() {
        apiclient_check::dfail!("No version speaking Http3 found.");
    }
    versions
}

/// ParseQuicVersionLabel: the supported version `version_label` names, else the unsupported one.
pub fn parse_quic_version_label(version_label: QuicVersionLabel) -> ParsedQuicVersion {
    supported_versions()
        .into_iter()
        .find(|&v| version_label == create_quic_version_label(v))
        .unwrap_or_else(unsupported_quic_version)
}

/// ParseQuicVersionLabelVector: the supported versions `version_labels` name, in order.
pub fn parse_quic_version_label_vector(
    version_labels: &[QuicVersionLabel],
) -> ParsedQuicVersionVector {
    version_labels
        .iter()
        .map(|&label| parse_quic_version_label(label))
        .filter(ParsedQuicVersion::is_known)
        .collect()
}

/// absl::SimpleAtoi into an int: optional ASCII whitespace around an optionally signed decimal.
fn simple_atoi(s: &str) -> Option<i32> {
    std::str::from_utf8(strip_ascii_whitespace(s.as_bytes()))
        .ok()?
        .parse()
        .ok()
}

/// ParseQuicVersionString: the supported version `version_string` names by its string, its ALPN (unless it
/// defers to RFCv1's), a gQUIC version's constant name, an IETF version's label in hex, or its number.
pub fn parse_quic_version_string(version_string: &str) -> ParsedQuicVersion {
    if version_string.is_empty() {
        return unsupported_quic_version();
    }
    let supported_versions = all_supported_versions();
    for &version in &supported_versions {
        if version_string == parsed_quic_version_to_string(version)
            || (version_string == alpn_for_version(version) && !version.alpn_defer_to_rfc_v1())
            || (!version.is_ietf_quic()
                && version_string == quic_version_to_string(version.transport_version))
        {
            return version;
        }
    }
    for &version in &supported_versions {
        if version.is_ietf_quic()
            && version_string == quic_version_label_to_string(create_quic_version_label(version))
        {
            return version;
        }
    }
    if let Some(quic_version_number) = simple_atoi(version_string)
        && quic_version_number > 0
        && quic_version_number <= QuicTransportVersion::QUIC_VERSION_MAX_VALUE.0
    {
        let version = ParsedQuicVersion::new(QuicTransportVersion(quic_version_number));
        if supported_versions.contains(&version) {
            return version;
        }
    }
    unsupported_quic_version()
}

/// ParseQuicVersionVectorString: the supported versions a comma-separated list names, each once, in order.
pub fn parse_quic_version_vector_string(versions_string: &str) -> ParsedQuicVersionVector {
    let mut versions = ParsedQuicVersionVector::new();
    for version_string in versions_string.split(',') {
        let version_string = std::str::from_utf8(strip_ascii_whitespace(version_string.as_bytes()))
            .expect("stripping ASCII keeps UTF-8");
        let version = parse_quic_version_string(version_string);
        if version.is_known() && !versions.contains(&version) {
            versions.push(version);
        }
    }
    versions
}

/// AllSupportedTransportVersions: the supported versions' numbers, each once.
pub fn all_supported_transport_versions() -> QuicTransportVersionVector {
    let mut transport_versions = QuicTransportVersionVector::new();
    for version in all_supported_versions() {
        if !transport_versions.contains(&version.transport_version) {
            transport_versions.push(version.transport_version);
        }
    }
    transport_versions
}

/// ParsedVersionOfIndex: the version at `index` of `versions`, else the unsupported one, as a vector of one.
pub fn parsed_version_of_index(
    versions: &[ParsedQuicVersion],
    index: i32,
) -> ParsedQuicVersionVector {
    let version = usize::try_from(index)
        .ok()
        .and_then(|i| versions.get(i).copied())
        .unwrap_or_else(unsupported_quic_version);
    vec![version]
}

/// QuicVersionLabelToString: the label as a tag of its wire bytes, so "Q046" or "ff00001d". quiche turns the label
/// to network order on a little-endian host; the tags here are little-endian values on every host.
pub fn quic_version_label_to_string(version_label: QuicVersionLabel) -> String {
    quic_tag_to_string(version_label.swap_bytes())
}

/// ParseQuicVersionLabelString: the supported version whose label's string is `version_label_string`.
pub fn parse_quic_version_label_string(version_label_string: &str) -> ParsedQuicVersion {
    all_supported_versions()
        .into_iter()
        .find(|&v| {
            version_label_string == quic_version_label_to_string(create_quic_version_label(v))
        })
        .unwrap_or_else(unsupported_quic_version)
}

/// `items` joined by `separator`, those past the first `skip_after_nth + 1` shown as "...".
fn join_skipping(
    items: impl Iterator<Item = String>,
    separator: &str,
    skip_after_nth: usize,
) -> String {
    let mut result = String::new();
    for (i, item) in items.enumerate() {
        if i != 0 {
            result.push_str(separator);
        }
        if i > skip_after_nth {
            result.push_str("...");
            break;
        }
        result.push_str(&item);
    }
    result
}

/// QuicVersionLabelVectorToString, comma-separated.
pub fn quic_version_label_vector_to_string(version_labels: &[QuicVersionLabel]) -> String {
    quic_version_label_vector_to_string_with(version_labels, ",", usize::MAX)
}

/// QuicVersionLabelVectorToString with a separator, the labels past index `skip_after_nth_version` elided.
pub fn quic_version_label_vector_to_string_with(
    version_labels: &[QuicVersionLabel],
    separator: &str,
    skip_after_nth_version: usize,
) -> String {
    join_skipping(
        version_labels
            .iter()
            .map(|&l| quic_version_label_to_string(l)),
        separator,
        skip_after_nth_version,
    )
}

/// ParsedQuicVersionToString: "0" for the unsupported version, a name for an IETF one, else its label.
pub fn parsed_quic_version_to_string(version: ParsedQuicVersion) -> String {
    if version == unsupported_quic_version() {
        return "0".to_string();
    }
    for (named, name) in [
        (ParsedQuicVersion::rfc_v2(), "RFCv2"),
        (ParsedQuicVersion::rfc_v1(), "RFCv1"),
        (ParsedQuicVersion::draft29(), "draft29"),
    ] {
        if version == named {
            debug_assert!(version.is_ietf_quic());
            return name.to_string();
        }
    }
    quic_version_label_to_string(create_quic_version_label(version))
}

/// QuicTransportVersionVectorToString, comma-separated.
pub fn quic_transport_version_vector_to_string(versions: &[QuicTransportVersion]) -> String {
    join_skipping(
        versions.iter().map(|&v| quic_version_to_string(v)),
        ",",
        usize::MAX,
    )
}

/// ParsedQuicVersionVectorToString, comma-separated.
pub fn parsed_quic_version_vector_to_string(versions: &[ParsedQuicVersion]) -> String {
    parsed_quic_version_vector_to_string_with(versions, ",", usize::MAX)
}

/// ParsedQuicVersionVectorToString with a separator, the versions past index `skip_after_nth_version` elided.
pub fn parsed_quic_version_vector_to_string_with(
    versions: &[ParsedQuicVersion],
    separator: &str,
    skip_after_nth_version: usize,
) -> String {
    join_skipping(
        versions.iter().map(|&v| parsed_quic_version_to_string(v)),
        separator,
        skip_after_nth_version,
    )
}

/// QuicVersionLabelUses4BitConnectionIdLength: whether `version_label` is one that ever encoded its connection ID
/// lengths in 4 bits (Q043 to Q048, T048, IETF drafts 11 to 21), so a Version Negotiation packet for it stays valid.
pub fn quic_version_label_uses_4bit_connection_id_length(version_label: QuicVersionLabel) -> bool {
    (b'3'..=b'8').any(|c| version_label == make_version_label(b'Q', b'0', b'4', c))
        || version_label == make_version_label(b'T', b'0', b'4', b'8')
        || (11..=21).any(|draft| version_label == make_version_label(0xff, 0x00, 0x00, draft))
}

/// UnsupportedQuicVersion.
pub fn unsupported_quic_version() -> ParsedQuicVersion {
    ParsedQuicVersion::unsupported()
}

/// QuicVersionReservedForNegotiation.
pub fn quic_version_reserved_for_negotiation() -> ParsedQuicVersion {
    ParsedQuicVersion::reserved_for_negotiation()
}

/// AlpnForVersion: "h3" for RFCv1 and RFCv2 (RFC 9114 §3.1 Discovering an HTTP/3 Endpoint), "h3-29" for draft 29,
/// "h3-" and the version's string otherwise.
pub fn alpn_for_version(parsed_version: ParsedQuicVersion) -> String {
    if parsed_version == ParsedQuicVersion::rfc_v2()
        || parsed_version == ParsedQuicVersion::rfc_v1()
    {
        "h3".to_string()
    } else if parsed_version == ParsedQuicVersion::draft29() {
        "h3-29".to_string()
    } else {
        format!("h3-{}", parsed_quic_version_to_string(parsed_version))
    }
}

/// QuicVersionIsEnabled: whether the flags leave `version` on.
pub fn quic_version_is_enabled(version: ParsedQuicVersion) -> bool {
    current_supported_versions().contains(&version)
}
