//! quiche/quic/core/quic_types_test.cc at ac027f30.
//! - PacketHeaderFormatTest's Stringify of static_cast<PacketHeaderFormat>(0xff) is not ported: PacketHeaderFormat
//!   is a closed enum here, which holds no value outside its variants.
//! - QuicSSLConfigTest's Equality is not ported yet: QuicSSLConfig lands with the TLS handshake (step 10's
//!   member 7), which is what reads it.

use super::quic_types::{PacketHeaderFormat, QuicIetfFrameType, quic_ietf_frame_type_string};

#[test]
fn packet_header_format_stringify() {
    assert_eq!(
        PacketHeaderFormat::IETF_QUIC_LONG_HEADER_PACKET.to_string(),
        "IETF_QUIC_LONG_HEADER_PACKET"
    );
    assert_eq!(
        PacketHeaderFormat::IETF_QUIC_SHORT_HEADER_PACKET.to_string(),
        "IETF_QUIC_SHORT_HEADER_PACKET"
    );
    assert_eq!(
        PacketHeaderFormat::GOOGLE_QUIC_Q043_PACKET.to_string(),
        "GOOGLE_QUIC_Q043_PACKET"
    );
}

/// QuicIetfFrameTypeStringTest.Stringify.
#[test]
fn quic_ietf_frame_type_string_stringify() {
    for (frame_type, name) in [
        (QuicIetfFrameType::IETF_ACK, "IETF_ACK"),
        (QuicIetfFrameType::IETF_ACK_ECN, "IETF_ACK_ECN"),
        (
            QuicIetfFrameType::IETF_ACK_RECEIVE_TIMESTAMPS,
            "IETF_ACK_RECEIVE_TIMESTAMPS",
        ),
        (
            QuicIetfFrameType::IETF_ACK_RECEIVE_TIMESTAMPS_ECN,
            "IETF_ACK_RECEIVE_TIMESTAMPS_ECN",
        ),
        (QuicIetfFrameType(0x1234), "Private value (4660)"),
    ] {
        assert_eq!(quic_ietf_frame_type_string(frame_type), name);
    }
}
