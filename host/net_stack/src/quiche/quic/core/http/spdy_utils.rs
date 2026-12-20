//! quiche/quic/core/http/spdy_utils.cc at 0b2bc13f: conversions between HTTP/2's structures and HTTP/3's.
//!
//! Named residual. Not covered: the header-list conversions (CopyAndValidateHeaders, CopyAndValidateTrailers,
//! PopulateHeaderBlockFromUrl and GetPromisedUrlFromHeaders), which QuicSpdyStream reads. Next diff: each with
//! HTTP/3's streams (member 8). Absence shows as an HTTP/3 response's head that no code converts.

use crate::quiche::http2::core::spdy_alt_svc_wire_format::AlternativeService;
use crate::quiche::quic::core::quic_versions::{ParsedQuicVersion, alpn_for_version};

/// ExtractQuicVersionFromAltSvcEntry: the first of `supported_versions` whose ALPN names the entry's protocol,
/// or the unsupported version. A version that shares RFC v1's ALPN cannot be advertised so.
pub fn extract_quic_version_from_alt_svc_entry(
    alternative_service_entry: &AlternativeService,
    supported_versions: &[ParsedQuicVersion],
) -> ParsedQuicVersion {
    for &version in supported_versions {
        if version.alpn_defer_to_rfc_v1() {
            continue;
        }
        if alpn_for_version(version).as_bytes() == alternative_service_entry.protocol_id {
            return version;
        }
    }
    ParsedQuicVersion::unsupported()
}
