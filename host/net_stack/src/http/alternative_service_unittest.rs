//! Chromium net/http/alternative_service_unittest.cc at 159.0.8154.112, case for case.

use super::alternative_service::is_protocol_enabled;
use crate::ssl::ssl_config::NextProto;

#[test]
fn is_protocol_enabled_http11() {
    assert!(is_protocol_enabled(NextProto::Http11, false, false));
    assert!(is_protocol_enabled(NextProto::Http11, false, true));
    assert!(is_protocol_enabled(NextProto::Http11, true, false));
    assert!(is_protocol_enabled(NextProto::Http11, true, true));
}

#[test]
fn is_protocol_enabled_http2() {
    assert!(!is_protocol_enabled(NextProto::Http2, false, false));
    assert!(!is_protocol_enabled(NextProto::Http2, false, true));
    assert!(is_protocol_enabled(NextProto::Http2, true, false));
    assert!(is_protocol_enabled(NextProto::Http2, true, true));
}

#[test]
fn is_protocol_enabled_quic() {
    assert!(!is_protocol_enabled(NextProto::Quic, false, false));
    assert!(is_protocol_enabled(NextProto::Quic, false, true));
    assert!(!is_protocol_enabled(NextProto::Quic, true, false));
    assert!(is_protocol_enabled(NextProto::Quic, true, true));
}
