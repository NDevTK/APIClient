//! quiche/quic/core/quic_types.cc at ac027f30: the types the QUIC code shares, those the frames and QuicFramer's
//! frame codec use. Each other type of quic_types.h lands with the member that first uses it.
//! Enums whose every value this code computes are closed Rust enums; a type a peer's bytes can fill with any
//! number is an integer with named values, as quiche's unscoped enums are.

use std::fmt;

use super::quic_packet_number::QuicPacketNumber;
use super::quic_time::QuicTime;

pub type QuicPacketLength = u16;
pub type QuicControlFrameId = u32;
pub type QuicDatagramId = u32;
/// IETF QUIC's stream IDs and counts are 62-bit; quiche supports 2^32 - 1 streams, so that QuicStreamFrame and
/// QuicTransmissionInfo fit in cache lines.
pub type QuicStreamId = u32;
/// A count of stream IDs, as MAX_STREAMS and STREAMS_BLOCKED carry.
pub type QuicStreamCount = QuicStreamId;
pub type QuicByteCount = u64;
pub type QuicPacketCount = u64;
pub type QuicStreamOffset = u64;
/// When packets arrived.
pub type PacketTimeVector = Vec<(QuicPacketNumber, QuicTime)>;

pub const STATELESS_RESET_TOKEN_LENGTH: usize = 16;
pub type StatelessResetToken = [u8; STATELESS_RESET_TOKEN_LENGTH];

pub const QUIC_PATH_FRAME_BUFFER_SIZE: usize = 8;
/// PATH_CHALLENGE's and PATH_RESPONSE's data.
pub type QuicPathFrameBuffer = [u8; QUIC_PATH_FRAME_BUFFER_SIZE];

/// The order connection IDs are used in: the sequence number NEW_CONNECTION_ID and RETIRE_CONNECTION_ID carry.
pub type QuicConnectionIdSequenceNumber = u64;

/// The kinds of frame. The values of PADDING_FRAME through HANDSHAKE_DONE_FRAME are gQUIC's wire types; the rest
/// are this code's own, IETF QUIC's wire types being QuicIetfFrameType's.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
#[repr(u8)]
#[allow(non_camel_case_types)]
pub enum QuicFrameType {
    PADDING_FRAME = 0,
    RST_STREAM_FRAME = 1,
    CONNECTION_CLOSE_FRAME = 2,
    GOAWAY_FRAME = 3,
    WINDOW_UPDATE_FRAME = 4,
    BLOCKED_FRAME = 5,
    STOP_WAITING_FRAME = 6,
    PING_FRAME = 7,
    CRYPTO_FRAME = 8,
    HANDSHAKE_DONE_FRAME = 9,
    STREAM_FRAME,
    ACK_FRAME,
    /// Encoded as a PING frame on the wire.
    MTU_DISCOVERY_FRAME,
    NEW_CONNECTION_ID_FRAME,
    MAX_STREAMS_FRAME,
    STREAMS_BLOCKED_FRAME,
    PATH_RESPONSE_FRAME,
    PATH_CHALLENGE_FRAME,
    STOP_SENDING_FRAME,
    DATAGRAM_FRAME,
    NEW_TOKEN_FRAME,
    RETIRE_CONNECTION_ID_FRAME,
    ACK_FREQUENCY_FRAME,
    IMMEDIATE_ACK_FRAME,
    RESET_STREAM_AT_FRAME,
}

impl QuicFrameType {
    /// NUM_FRAME_TYPES: how many kinds there are.
    pub const NUM_FRAME_TYPES: usize = QuicFrameType::RESET_STREAM_AT_FRAME as usize + 1;
}

/// QuicFrameTypeToString.
pub fn quic_frame_type_to_string(t: QuicFrameType) -> &'static str {
    use QuicFrameType::*;
    match t {
        PADDING_FRAME => "PADDING_FRAME",
        RST_STREAM_FRAME => "RST_STREAM_FRAME",
        CONNECTION_CLOSE_FRAME => "CONNECTION_CLOSE_FRAME",
        GOAWAY_FRAME => "GOAWAY_FRAME",
        WINDOW_UPDATE_FRAME => "WINDOW_UPDATE_FRAME",
        BLOCKED_FRAME => "BLOCKED_FRAME",
        STOP_WAITING_FRAME => "STOP_WAITING_FRAME",
        PING_FRAME => "PING_FRAME",
        CRYPTO_FRAME => "CRYPTO_FRAME",
        HANDSHAKE_DONE_FRAME => "HANDSHAKE_DONE_FRAME",
        STREAM_FRAME => "STREAM_FRAME",
        ACK_FRAME => "ACK_FRAME",
        MTU_DISCOVERY_FRAME => "MTU_DISCOVERY_FRAME",
        NEW_CONNECTION_ID_FRAME => "NEW_CONNECTION_ID_FRAME",
        MAX_STREAMS_FRAME => "MAX_STREAMS_FRAME",
        STREAMS_BLOCKED_FRAME => "STREAMS_BLOCKED_FRAME",
        PATH_RESPONSE_FRAME => "PATH_RESPONSE_FRAME",
        PATH_CHALLENGE_FRAME => "PATH_CHALLENGE_FRAME",
        STOP_SENDING_FRAME => "STOP_SENDING_FRAME",
        DATAGRAM_FRAME => "DATAGRAM_FRAME",
        NEW_TOKEN_FRAME => "NEW_TOKEN_FRAME",
        RETIRE_CONNECTION_ID_FRAME => "RETIRE_CONNECTION_ID_FRAME",
        ACK_FREQUENCY_FRAME => "ACK_FREQUENCY_FRAME",
        IMMEDIATE_ACK_FRAME => "IMMEDIATE_ACK_FRAME",
        RESET_STREAM_AT_FRAME => "RESET_STREAM_AT_FRAME",
    }
}

impl fmt::Display for QuicFrameType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(quic_frame_type_to_string(*self))
    }
}

/// An IETF frame type (RFC 9000 §12.4 Frames and Frame Types, and the extensions'), read from the wire as a
/// variable-length integer. Every type below 0x40 encodes in one byte, so each value is also its encoding.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct QuicIetfFrameType(pub u64);

impl QuicIetfFrameType {
    pub const IETF_PADDING: Self = Self(0x00);
    pub const IETF_PING: Self = Self(0x01);
    pub const IETF_ACK: Self = Self(0x02);
    pub const IETF_ACK_ECN: Self = Self(0x03);
    pub const IETF_RST_STREAM: Self = Self(0x04);
    pub const IETF_STOP_SENDING: Self = Self(0x05);
    pub const IETF_CRYPTO: Self = Self(0x06);
    pub const IETF_NEW_TOKEN: Self = Self(0x07);
    /// The low three bits of a STREAM frame's type are flags (IETF_STREAM_FRAME_*_BIT), so 0x08 to 0x0f are all
    /// STREAM frames.
    pub const IETF_STREAM: Self = Self(0x08);
    pub const IETF_MAX_DATA: Self = Self(0x10);
    pub const IETF_MAX_STREAM_DATA: Self = Self(0x11);
    pub const IETF_MAX_STREAMS_BIDIRECTIONAL: Self = Self(0x12);
    pub const IETF_MAX_STREAMS_UNIDIRECTIONAL: Self = Self(0x13);
    pub const IETF_DATA_BLOCKED: Self = Self(0x14);
    pub const IETF_STREAM_DATA_BLOCKED: Self = Self(0x15);
    pub const IETF_STREAMS_BLOCKED_BIDIRECTIONAL: Self = Self(0x16);
    pub const IETF_STREAMS_BLOCKED_UNIDIRECTIONAL: Self = Self(0x17);
    pub const IETF_NEW_CONNECTION_ID: Self = Self(0x18);
    pub const IETF_RETIRE_CONNECTION_ID: Self = Self(0x19);
    pub const IETF_PATH_CHALLENGE: Self = Self(0x1a);
    pub const IETF_PATH_RESPONSE: Self = Self(0x1b);
    /// A CONNECTION_CLOSE for a transport-layer error, and one for an application-layer error.
    pub const IETF_CONNECTION_CLOSE: Self = Self(0x1c);
    pub const IETF_APPLICATION_CLOSE: Self = Self(0x1d);
    pub const IETF_HANDSHAKE_DONE: Self = Self(0x1e);
    /// draft-ietf-quic-ack-frequency.
    pub const IETF_IMMEDIATE_ACK: Self = Self(0x1f);
    /// DATAGRAM (RFC 9221 §4 Datagram Frame Types); the V99 pair is draft-pauly-quic-datagram's.
    pub const IETF_EXTENSION_DATAGRAM_NO_LENGTH: Self = Self(0x20);
    pub const IETF_EXTENSION_DATAGRAM: Self = Self(0x21);
    pub const IETF_EXTENSION_DATAGRAM_NO_LENGTH_V99: Self = Self(0x30);
    pub const IETF_EXTENSION_DATAGRAM_V99: Self = Self(0x31);
    /// draft-ietf-quic-ack-frequency's sender control of acknowledgement delays.
    pub const IETF_ACK_FREQUENCY: Self = Self(0xaf);
    /// The receive-timestamps draft's ACK frames carrying packet receive timestamps.
    pub const IETF_ACK_RECEIVE_TIMESTAMPS: Self = Self(0x03178307);
    pub const IETF_ACK_RECEIVE_TIMESTAMPS_ECN: Self = Self(0x03178308);
    /// draft-ietf-quic-reliable-stream-reset.
    pub const IETF_RESET_STREAM_AT: Self = Self(0x24);
}

/// QuicIetfFrameTypeString.
pub fn quic_ietf_frame_type_string(t: QuicIetfFrameType) -> String {
    type T = QuicIetfFrameType;
    if is_ietf_stream_frame(t.0) {
        return "IETF_STREAM".to_string();
    }
    let name = match t {
        T::IETF_PADDING => "IETF_PADDING",
        T::IETF_PING => "IETF_PING",
        T::IETF_ACK => "IETF_ACK",
        T::IETF_ACK_ECN => "IETF_ACK_ECN",
        T::IETF_RST_STREAM => "IETF_RST_STREAM",
        T::IETF_STOP_SENDING => "IETF_STOP_SENDING",
        T::IETF_CRYPTO => "IETF_CRYPTO",
        T::IETF_NEW_TOKEN => "IETF_NEW_TOKEN",
        T::IETF_MAX_DATA => "IETF_MAX_DATA",
        T::IETF_MAX_STREAM_DATA => "IETF_MAX_STREAM_DATA",
        T::IETF_MAX_STREAMS_BIDIRECTIONAL => "IETF_MAX_STREAMS_BIDIRECTIONAL",
        T::IETF_MAX_STREAMS_UNIDIRECTIONAL => "IETF_MAX_STREAMS_UNIDIRECTIONAL",
        T::IETF_DATA_BLOCKED => "IETF_DATA_BLOCKED",
        T::IETF_STREAM_DATA_BLOCKED => "IETF_STREAM_DATA_BLOCKED",
        T::IETF_STREAMS_BLOCKED_BIDIRECTIONAL => "IETF_STREAMS_BLOCKED_BIDIRECTIONAL",
        T::IETF_STREAMS_BLOCKED_UNIDIRECTIONAL => "IETF_STREAMS_BLOCKED_UNIDIRECTIONAL",
        T::IETF_NEW_CONNECTION_ID => "IETF_NEW_CONNECTION_ID",
        T::IETF_RETIRE_CONNECTION_ID => "IETF_RETIRE_CONNECTION_ID",
        T::IETF_PATH_CHALLENGE => "IETF_PATH_CHALLENGE",
        T::IETF_PATH_RESPONSE => "IETF_PATH_RESPONSE",
        T::IETF_CONNECTION_CLOSE => "IETF_CONNECTION_CLOSE",
        T::IETF_APPLICATION_CLOSE => "IETF_APPLICATION_CLOSE",
        T::IETF_EXTENSION_DATAGRAM_NO_LENGTH => "IETF_EXTENSION_DATAGRAM_NO_LENGTH",
        T::IETF_EXTENSION_DATAGRAM => "IETF_EXTENSION_DATAGRAM",
        T::IETF_EXTENSION_DATAGRAM_NO_LENGTH_V99 => "IETF_EXTENSION_DATAGRAM_NO_LENGTH_V99",
        T::IETF_EXTENSION_DATAGRAM_V99 => "IETF_EXTENSION_DATAGRAM_V99",
        T::IETF_HANDSHAKE_DONE => "IETF_HANDSHAKE_DONE",
        T::IETF_IMMEDIATE_ACK => "IETF_IMMEDIATE_ACK",
        T::IETF_ACK_FREQUENCY => "IETF_ACK_FREQUENCY",
        T::IETF_ACK_RECEIVE_TIMESTAMPS => "IETF_ACK_RECEIVE_TIMESTAMPS",
        T::IETF_ACK_RECEIVE_TIMESTAMPS_ECN => "IETF_ACK_RECEIVE_TIMESTAMPS_ECN",
        T::IETF_RESET_STREAM_AT => "IETF_RESET_STREAM_AT",
        _ => return format!("Private value ({})", t.0),
    };
    name.to_string()
}

impl fmt::Display for QuicIetfFrameType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&quic_ietf_frame_type_string(*self))
    }
}

/// IsIetfAckFrame: whether `type` is one of the ACK frame types.
pub const fn is_ietf_ack_frame(r#type: u64) -> bool {
    matches!(
        QuicIetfFrameType(r#type),
        QuicIetfFrameType::IETF_ACK
            | QuicIetfFrameType::IETF_ACK_ECN
            | QuicIetfFrameType::IETF_ACK_RECEIVE_TIMESTAMPS
            | QuicIetfFrameType::IETF_ACK_RECEIVE_TIMESTAMPS_ECN
    )
}

/// The bits of a frame type that make it a STREAM frame, and those that are its flags.
pub const IETF_STREAM_FRAME_TYPE_MASK: u64 = 0xfffffffffffffff8;
pub const IETF_STREAM_FRAME_FLAG_MASK: u64 = 0x07;

/// IS_IETF_STREAM_FRAME.
pub const fn is_ietf_stream_frame(stype: u64) -> bool {
    stype & IETF_STREAM_FRAME_TYPE_MASK == QuicIetfFrameType::IETF_STREAM.0
}

/// The flags in the low three bits of a STREAM frame's type (RFC 9000 §19.8 STREAM Frames).
pub const IETF_STREAM_FRAME_FIN_BIT: u8 = 0x01;
pub const IETF_STREAM_FRAME_LEN_BIT: u8 = 0x02;
pub const IETF_STREAM_FRAME_OFF_BIT: u8 = 0x04;

/// The length of a packet number on the wire, in bytes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
#[repr(u8)]
#[allow(non_camel_case_types)]
pub enum QuicPacketNumberLength {
    PACKET_1BYTE_PACKET_NUMBER = 1,
    PACKET_2BYTE_PACKET_NUMBER = 2,
    PACKET_3BYTE_PACKET_NUMBER = 3,
    PACKET_4BYTE_PACKET_NUMBER = 4,
    PACKET_6BYTE_PACKET_NUMBER = 6,
    PACKET_8BYTE_PACKET_NUMBER = 8,
}

impl QuicPacketNumberLength {
    /// The longest packet number an IETF header carries.
    pub const IETF_MAX_PACKET_NUMBER_LENGTH: Self = Self::PACKET_4BYTE_PACKET_NUMBER;
}

/// The stages of encryption a connection goes through; a packet is retransmitted at a level the peer can read.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
#[repr(i8)]
#[allow(non_camel_case_types)]
pub enum EncryptionLevel {
    ENCRYPTION_INITIAL = 0,
    ENCRYPTION_HANDSHAKE = 1,
    ENCRYPTION_ZERO_RTT = 2,
    ENCRYPTION_FORWARD_SECURE = 3,
}

impl EncryptionLevel {
    /// NUM_ENCRYPTION_LEVELS.
    pub const NUM_ENCRYPTION_LEVELS: usize = 4;
}

/// EncryptionLevelToString.
pub fn encryption_level_to_string(level: EncryptionLevel) -> &'static str {
    match level {
        EncryptionLevel::ENCRYPTION_INITIAL => "ENCRYPTION_INITIAL",
        EncryptionLevel::ENCRYPTION_HANDSHAKE => "ENCRYPTION_HANDSHAKE",
        EncryptionLevel::ENCRYPTION_ZERO_RTT => "ENCRYPTION_ZERO_RTT",
        EncryptionLevel::ENCRYPTION_FORWARD_SECURE => "ENCRYPTION_FORWARD_SECURE",
    }
}

impl fmt::Display for EncryptionLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(encryption_level_to_string(*self))
    }
}

/// Why a packet is sent: first, or as a retransmission of what kind.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
#[repr(i8)]
#[allow(non_camel_case_types)]
pub enum TransmissionType {
    NOT_RETRANSMISSION,
    /// Retransmits due to handshake timeouts.
    HANDSHAKE_RETRANSMISSION,
    /// Retransmits all packets encrypted with the 0-RTT key.
    ALL_ZERO_RTT_RETRANSMISSION,
    /// Retransmits due to loss detection.
    LOSS_RETRANSMISSION,
    /// Retransmits due to a probe timeout.
    PTO_RETRANSMISSION,
    /// Retransmits proactively because the underlying network changed.
    PATH_RETRANSMISSION,
    /// Retransmits all packets encrypted with the Initial key.
    ALL_INITIAL_RETRANSMISSION,
}

impl TransmissionType {
    pub const FIRST_TRANSMISSION_TYPE: Self = Self::NOT_RETRANSMISSION;
    pub const LAST_TRANSMISSION_TYPE: Self = Self::ALL_INITIAL_RETRANSMISSION;
}

/// TransmissionTypeToString.
pub fn transmission_type_to_string(transmission_type: TransmissionType) -> &'static str {
    use TransmissionType::*;
    match transmission_type {
        NOT_RETRANSMISSION => "NOT_RETRANSMISSION",
        HANDSHAKE_RETRANSMISSION => "HANDSHAKE_RETRANSMISSION",
        ALL_ZERO_RTT_RETRANSMISSION => "ALL_ZERO_RTT_RETRANSMISSION",
        LOSS_RETRANSMISSION => "LOSS_RETRANSMISSION",
        PTO_RETRANSMISSION => "PTO_RETRANSMISSION",
        PATH_RETRANSMISSION => "PATH_RETRANSMISSION",
        ALL_INITIAL_RETRANSMISSION => "ALL_INITIAL_RETRANSMISSION",
    }
}

impl fmt::Display for TransmissionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(transmission_type_to_string(*self))
    }
}

/// Whether a packet carries handshake data.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
#[allow(non_camel_case_types)]
pub enum IsHandshake {
    NOT_HANDSHAKE,
    IS_HANDSHAKE,
}

/// Which end of the connection this endpoint is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
#[allow(non_camel_case_types)]
pub enum Perspective {
    IS_SERVER,
    IS_CLIENT,
}

/// FlipPerspective: the other end.
pub const fn flip_perspective(perspective: Perspective) -> Perspective {
    match perspective {
        Perspective::IS_CLIENT => Perspective::IS_SERVER,
        Perspective::IS_SERVER => Perspective::IS_CLIENT,
    }
}

/// PerspectiveToString.
pub fn perspective_to_string(perspective: Perspective) -> &'static str {
    match perspective {
        Perspective::IS_SERVER => "IS_SERVER",
        Perspective::IS_CLIENT => "IS_CLIENT",
    }
}

impl fmt::Display for Perspective {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(perspective_to_string(*self))
    }
}

/// The form a packet's header takes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
#[allow(non_camel_case_types)]
pub enum PacketHeaderFormat {
    IETF_QUIC_LONG_HEADER_PACKET,
    IETF_QUIC_SHORT_HEADER_PACKET,
    GOOGLE_QUIC_Q043_PACKET,
}

/// PacketHeaderFormatToString.
pub fn packet_header_format_to_string(format: PacketHeaderFormat) -> &'static str {
    match format {
        PacketHeaderFormat::IETF_QUIC_LONG_HEADER_PACKET => "IETF_QUIC_LONG_HEADER_PACKET",
        PacketHeaderFormat::IETF_QUIC_SHORT_HEADER_PACKET => "IETF_QUIC_SHORT_HEADER_PACKET",
        PacketHeaderFormat::GOOGLE_QUIC_Q043_PACKET => "GOOGLE_QUIC_Q043_PACKET",
    }
}

impl fmt::Display for PacketHeaderFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(packet_header_format_to_string(*self))
    }
}

/// The type of a long header packet (RFC 9000 §17.2 Long Header Packets), and INVALID_PACKET_TYPE for none. The
/// values are not the wire's two bits, which differ between QUIC versions.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
#[allow(non_camel_case_types)]
pub enum QuicLongHeaderType {
    VERSION_NEGOTIATION,
    INITIAL,
    ZERO_RTT_PROTECTED,
    HANDSHAKE,
    RETRY,
    INVALID_PACKET_TYPE,
}

/// QuicLongHeaderTypeToString.
pub fn quic_long_header_type_to_string(r#type: QuicLongHeaderType) -> &'static str {
    use QuicLongHeaderType::*;
    match r#type {
        VERSION_NEGOTIATION => "VERSION_NEGOTIATION",
        INITIAL => "INITIAL",
        ZERO_RTT_PROTECTED => "ZERO_RTT_PROTECTED",
        HANDSHAKE => "HANDSHAKE",
        RETRY => "RETRY",
        INVALID_PACKET_TYPE => "INVALID_PACKET_TYPE",
    }
}

impl fmt::Display for QuicLongHeaderType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(quic_long_header_type_to_string(*self))
    }
}

/// The bits of an IETF packet header's first byte (RFC 9000 §17.2 Long Header Packets, §17.3 Short Header
/// Packets).
pub const FLAGS_KEY_PHASE_BIT: u8 = 1 << 2;
/// gQUIC's demultiplexing bit, which a short header leaves 0.
pub const FLAGS_DEMULTIPLEXING_BIT: u8 = 1 << 3;
pub const FLAGS_SHORT_HEADER_RESERVED_1: u8 = 1 << 4;
pub const FLAGS_SPIN_BIT: u8 = 1 << 5;
pub const FLAGS_FIXED_BIT: u8 = 1 << 6;
pub const FLAGS_LONG_HEADER: u8 = 1 << 7;

/// A packet number space (RFC 9000 §12.3 Packet Numbers).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
#[allow(non_camel_case_types)]
pub enum PacketNumberSpace {
    INITIAL_DATA = 0,
    HANDSHAKE_DATA = 1,
    APPLICATION_DATA = 2,
}

impl PacketNumberSpace {
    /// NUM_PACKET_NUMBER_SPACES.
    pub const NUM_PACKET_NUMBER_SPACES: usize = 3;
}

/// PacketNumberSpaceToString.
pub fn packet_number_space_to_string(packet_number_space: PacketNumberSpace) -> &'static str {
    match packet_number_space {
        PacketNumberSpace::INITIAL_DATA => "INITIAL_DATA",
        PacketNumberSpace::HANDSHAKE_DATA => "HANDSHAKE_DATA",
        PacketNumberSpace::APPLICATION_DATA => "APPLICATION_DATA",
    }
}

/// What WritePacket does with a serialized packet.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
#[allow(non_camel_case_types)]
pub enum SerializedPacketFate {
    /// Discard the packet.
    DISCARD,
    /// Try to coalesce the packet.
    COALESCE,
    /// Buffer the packet in buffered_packets_.
    BUFFER,
    /// Send the packet to the writer.
    SEND_TO_WRITER,
}

/// SerializedPacketFateToString.
pub fn serialized_packet_fate_to_string(fate: SerializedPacketFate) -> &'static str {
    match fate {
        SerializedPacketFate::DISCARD => "DISCARD",
        SerializedPacketFate::COALESCE => "COALESCE",
        SerializedPacketFate::BUFFER => "BUFFER",
        SerializedPacketFate::SEND_TO_WRITER => "SEND_TO_WRITER",
    }
}

impl fmt::Display for SerializedPacketFate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(serialized_packet_fate_to_string(*self))
    }
}

/// The three forms of CONNECTION_CLOSE.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[repr(u8)]
#[allow(non_camel_case_types)]
pub enum QuicConnectionCloseType {
    #[default]
    GOOGLE_QUIC_CONNECTION_CLOSE = 0,
    IETF_QUIC_TRANSPORT_CONNECTION_CLOSE = 1,
    IETF_QUIC_APPLICATION_CONNECTION_CLOSE = 2,
}

/// QuicConnectionCloseTypeString.
pub fn quic_connection_close_type_string(r#type: QuicConnectionCloseType) -> &'static str {
    match r#type {
        QuicConnectionCloseType::GOOGLE_QUIC_CONNECTION_CLOSE => "GOOGLE_QUIC_CONNECTION_CLOSE",
        QuicConnectionCloseType::IETF_QUIC_TRANSPORT_CONNECTION_CLOSE => {
            "IETF_QUIC_TRANSPORT_CONNECTION_CLOSE"
        }
        QuicConnectionCloseType::IETF_QUIC_APPLICATION_CONNECTION_CLOSE => {
            "IETF_QUIC_APPLICATION_CONNECTION_CLOSE"
        }
    }
}

impl fmt::Display for QuicConnectionCloseType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(quic_connection_close_type_string(*self))
    }
}

/// The two Explicit Congestion Notification bits of an IP header (RFC 3168 §5 Explicit Congestion Notification in
/// IP).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
#[allow(non_camel_case_types)]
pub enum QuicEcnCodepoint {
    /// Not-ECT: the sender does not use ECN, or the network disabled it.
    ECN_NOT_ECT = 0,
    /// ECT(1): the sender uses L4S ECN (RFC 9330).
    ECN_ECT1 = 1,
    /// ECT(0): the sender uses classic ECN (RFC 3168).
    ECN_ECT0 = 2,
    /// CE: a router on the path is experiencing congestion.
    ECN_CE = 3,
}

/// EcnCodepointToString.
pub fn ecn_codepoint_to_string(ecn: QuicEcnCodepoint) -> &'static str {
    match ecn {
        QuicEcnCodepoint::ECN_NOT_ECT => "Not-ECT",
        QuicEcnCodepoint::ECN_ECT0 => "ECT(0)",
        QuicEcnCodepoint::ECN_ECT1 => "ECT(1)",
        QuicEcnCodepoint::ECN_CE => "CE",
    }
}

/// An ACK_ECN frame's ECN counts: the QUIC packets received with each codepoint in one packet number space, in
/// total (RFC 9000 §19.3.2 ECN Counts).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct QuicEcnCounts {
    pub ect0: QuicPacketCount,
    pub ect1: QuicPacketCount,
    pub ce: QuicPacketCount,
}

impl QuicEcnCounts {
    pub fn new(ect0: QuicPacketCount, ect1: QuicPacketCount, ce: QuicPacketCount) -> Self {
        Self { ect0, ect1, ce }
    }
}

impl fmt::Display for QuicEcnCounts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ECT(0): {}, ECT(1): {}, CE: {}",
            self.ect0, self.ect1, self.ce
        )
    }
}

/// What became of a request to write a stream's data into a packet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
pub enum WriteStreamDataResult {
    WRITE_SUCCESS,
    /// The stream does not exist, being closed for one.
    STREAM_MISSING,
    /// The stream does not hold the data asked for.
    WRITE_FAILED,
}

/// Why a key update (RFC 9001 §6 Key Update) was performed.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
#[allow(non_camel_case_types)]
pub enum KeyUpdateReason {
    kInvalid = 0,
    kRemote = 1,
    kLocalForTests = 2,
    kLocalForInteropRunner = 3,
    kLocalAeadConfidentialityLimit = 4,
    kLocalKeyUpdateLimitOverride = 5,
}

/// KeyUpdateReasonString.
pub fn key_update_reason_string(reason: KeyUpdateReason) -> &'static str {
    use KeyUpdateReason::*;
    match reason {
        kInvalid => "kInvalid",
        kRemote => "kRemote",
        kLocalForTests => "kLocalForTests",
        kLocalForInteropRunner => "kLocalForInteropRunner",
        kLocalAeadConfidentialityLimit => "kLocalAeadConfidentialityLimit",
        kLocalKeyUpdateLimitOverride => "kLocalKeyUpdateLimitOverride",
    }
}

impl fmt::Display for KeyUpdateReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(key_update_reason_string(*self))
    }
}
