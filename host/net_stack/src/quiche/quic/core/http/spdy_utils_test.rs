//! quiche/quic/core/http/spdy_utils_test.cc at 0b2bc13f: the ExtractQuicVersionFromAltSvcEntry cases. The
//! header-list cases land with the conversions they test (spdy_utils.rs's residual).

use super::spdy_utils::extract_quic_version_from_alt_svc_entry;
use crate::quiche::http2::core::spdy_alt_svc_wire_format::AlternativeService;
use crate::quiche::quic::core::quic_versions::{
    ParsedQuicVersion, all_supported_versions, alpn_for_version,
};

#[test]
fn extract_quic_version_from_alt_svc_entry_supported_version() {
    let supported_versions = all_supported_versions();
    let mut entry = AlternativeService::default();
    for &version in &supported_versions {
        entry.protocol_id = alpn_for_version(version).into_bytes();
        let mut expected_version = version;
        // A version that shares RFC v1's ALPN is read as RFC v1.
        if entry.protocol_id == alpn_for_version(ParsedQuicVersion::rfc_v1()).as_bytes()
            && version != ParsedQuicVersion::rfc_v1()
        {
            expected_version = ParsedQuicVersion::rfc_v1();
        }
        assert_eq!(
            expected_version,
            extract_quic_version_from_alt_svc_entry(&entry, &supported_versions),
            "version: {version:?}"
        );
    }
}

#[test]
fn extract_quic_version_from_alt_svc_entry_unsupported_version() {
    let entry = AlternativeService {
        protocol_id: b"quic".to_vec(),
        ..AlternativeService::default()
    };
    assert_eq!(
        ParsedQuicVersion::unsupported(),
        extract_quic_version_from_alt_svc_entry(&entry, &all_supported_versions())
    );
}
