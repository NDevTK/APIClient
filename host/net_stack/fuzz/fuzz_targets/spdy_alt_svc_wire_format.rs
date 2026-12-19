//! quiche's SpdyAltSvcWireFormat over a server's Alt-Svc value, the bytes of an Alt-Svc header field or an ALTSVC
//! frame's field value (RFC 7838 §3 The Alt-Svc HTTP Header Field, §4 The ALTSVC HTTP/2 Frame). The input is the
//! value.
//!
//! Nothing panics. A value that parses serializes to one that parses back to the same alternative services,
//! unless a host is one the serializer cannot spell back: the parser keeps a bracketed host's bytes as they are,
//! so one that holds a byte the serializer escapes, or has a byte after its first ']', reads back otherwise; and
//! an escaped ':' in any other host serializes as the colon that ends the host.

#![no_main]

use apiclient_net_stack::quiche::http2::core::spdy_alt_svc_wire_format::SpdyAltSvcWireFormat;

use libfuzzer_sys::fuzz_target;

/// Whether the authority serialized for `host` parses back to `host`.
fn round_trips(host: &[u8]) -> bool {
    match host.first() {
        Some(b'[') => {
            host.iter().position(|&c| c == b']') == Some(host.len() - 1)
                && !host.iter().any(|&c| c == b'"' || c == b'\\')
        }
        _ => !host.contains(&b':'),
    }
}

fuzz_target!(|value: &[u8]| {
    let Some(altsvc_vector) = SpdyAltSvcWireFormat::parse_header_field_value(value) else {
        return;
    };
    assert!(!value.is_empty());
    assert_eq!(altsvc_vector.is_empty(), value == b"clear");
    for altsvc in &altsvc_vector {
        assert!(!altsvc.protocol_id.is_empty());
        assert_ne!(altsvc.port, 0);
        assert_ne!(altsvc.max_age_seconds, 0);
        assert!(!altsvc.version.contains(&0));
    }
    if !altsvc_vector.iter().all(|altsvc| round_trips(&altsvc.host)) {
        return;
    }
    let serialized = SpdyAltSvcWireFormat::serialize_header_field_value(&altsvc_vector);
    assert_eq!(
        SpdyAltSvcWireFormat::parse_header_field_value(&serialized).as_ref(),
        Some(&altsvc_vector),
        "{:?} serialized as {:?}",
        String::from_utf8_lossy(value),
        String::from_utf8_lossy(&serialized)
    );
});
