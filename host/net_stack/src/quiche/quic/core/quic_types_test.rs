//! quiche/quic/core/quic_types_test.cc at 0b2bc13f.
//! - PacketHeaderFormatTest's Stringify of static_cast<PacketHeaderFormat>(0xff) is not ported: PacketHeaderFormat
//!   is a closed enum here, which holds no value outside its variants.
//! - QuicSSLConfigTest's Equality is not ported yet: QuicSSLConfig lands with the TLS handshake (step 10's
//!   member 7), which is what reads it.

use super::quic_types::PacketHeaderFormat;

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
