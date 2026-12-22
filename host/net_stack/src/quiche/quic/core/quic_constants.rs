//! quiche/quic/core/quic_constants.cc at ac027f30: the constant values the QUIC code shares. The UFloat16 and
//! diversification nonce constants are not ported: only gQUIC's ack delay is a UFloat16, only a gQUIC header
//! carries the nonce, and Chrome's client runs RFCv1 alone.

use super::quic_packet_number::QuicPacketNumber;
use super::quic_time::QuicTimeDelta;
use super::quic_types::{
    QuicByteCount, QuicControlFrameId, QuicPacketCount, QuicStreamCount, QuicStreamId,
};

// Simple time constants.
pub const NUM_SECONDS_PER_MINUTE: u64 = 60;
pub const NUM_SECONDS_PER_HOUR: u64 = NUM_SECONDS_PER_MINUTE * 60;
pub const NUM_SECONDS_PER_WEEK: u64 = NUM_SECONDS_PER_HOUR * 24 * 7;
pub const NUM_MILLIS_PER_SECOND: u64 = 1000;
pub const NUM_MICROS_PER_MILLI: u64 = 1000;
pub const NUM_MICROS_PER_SECOND: u64 = NUM_MICROS_PER_MILLI * NUM_MILLIS_PER_SECOND;

/// The number of connections N-connection emulation models.
pub const DEFAULT_NUM_CONNECTIONS: u32 = 2;
/// The initial maximum size of a QUIC packet.
pub const DEFAULT_MAX_PACKET_SIZE: QuicByteCount = 1250;
/// The initial maximum packet size over a tunnel (MASQUE, QBONE), which leaves inner connections 1200 bytes of
/// UDP MTU under two nested levels of connect-udp proxying.
pub const DEFAULT_MAX_PACKET_SIZE_FOR_TUNNELS: QuicByteCount = 1350;
/// A server's initial maximum packet size.
pub const DEFAULT_SERVER_MAX_PACKET_SIZE: QuicByteCount = 1000;
/// Ethernet's maximum transmission unit.
pub const ETHERNET_MTU: QuicByteCount = 1500;
/// The largest QUIC packet over IPv6: 1500 (Ethernet) - 40 (IPv6 header) - 8 (UDP header).
pub const MAX_V6_PACKET_SIZE: QuicByteCount = 1452;
/// The largest QUIC packet over IPv4: 1500 (Ethernet) - 20 (IPv4 header) - 8 (UDP header).
pub const MAX_V4_PACKET_SIZE: QuicByteCount = 1472;
/// The largest packet read.
pub const MAX_INCOMING_PACKET_SIZE: QuicByteCount = MAX_V4_PACKET_SIZE;
/// The largest packet written.
pub const MAX_OUTGOING_PACKET_SIZE: QuicByteCount = MAX_V6_PACKET_SIZE;
/// ETH_MAX_MTU - max(sizeof(iphdr), sizeof(ip6_hdr)) - sizeof(udphdr).
pub const MAX_GSO_PACKET_SIZE: QuicByteCount = 65535 - 40 - 8;
/// The largest DATAGRAM frame accepted: 2^16 exceeds any frame a QUIC packet can hold.
pub const MAX_ACCEPTED_DATAGRAM_FRAME_SIZE: QuicByteCount = 65536;
/// The max_udp_payload_size transport parameter's value when it is not sent.
pub const DEFAULT_MAX_PACKET_SIZE_TRANSPORT_PARAM: QuicByteCount = 65527;
/// Linux TCP's default maximum segment size, which the congestion window computations use.
pub const DEFAULT_TCP_MSS: QuicByteCount = 1460;
pub const MAX_SEGMENT_SIZE: QuicByteCount = DEFAULT_TCP_MSS;
/// The smallest packet that can elicit a Version Negotiation packet.
pub const MIN_PACKET_SIZE_FOR_VERSION_NEGOTIATION: QuicByteCount = 1200;
/// The initial congestion window, in packets: SPDY's 32.
pub const INITIAL_CONGESTION_WINDOW: QuicPacketCount = 32;
/// The largest and smallest initial congestion windows allowed, in packets.
pub const MAX_INITIAL_CONGESTION_WINDOW: QuicPacketCount = 200;
pub const MIN_INITIAL_CONGESTION_WINDOW: QuicPacketCount = 10;
/// The smallest initial flow control window for a stream and a session, enforced only for gQUIC; 16 KB.
pub const MINIMUM_FLOW_CONTROL_SEND_WINDOW: QuicByteCount = 16 * 1024;
/// The default initial flow control window for a stream and a session; 16 KB.
pub const DEFAULT_FLOW_CONTROL_SEND_WINDOW: QuicByteCount = 16 * 1024;
/// The largest flow control receive windows of a stream (16 MB) and a connection (24 MB).
pub const STREAM_RECEIVE_WINDOW_LIMIT: QuicByteCount = 16 * 1024 * 1024;
pub const SESSION_RECEIVE_WINDOW_LIMIT: QuicByteCount = 24 * 1024 * 1024;
/// The smallest congestion window in bandwidth resumption, in packets.
pub const MIN_CONGESTION_WINDOW_FOR_BANDWIDTH_RESUMPTION: QuicPacketCount = 10;
/// The default socket receive buffer, in bytes.
pub const DEFAULT_SOCKET_RECEIVE_BUFFER: QuicByteCount = 1024 * 1024;
/// The lower bounds of an untrusted and a trusted initial round-trip time.
pub const MIN_UNTRUSTED_INITIAL_ROUND_TRIP_TIME_US: u32 = 10 * NUM_MICROS_PER_MILLI as u32;
pub const MIN_TRUSTED_INITIAL_ROUND_TRIP_TIME_US: u32 = 5 * NUM_MICROS_PER_MILLI as u32;
/// A client may not suggest a round-trip time over 1 second.
pub const MAX_INITIAL_ROUND_TRIP_TIME_US: u32 = NUM_MICROS_PER_SECOND as u32;
/// The most open streams per connection.
pub const DEFAULT_MAX_STREAMS_PER_CONNECTION: usize = 100;
/// The bytes of a packet header's public flags and of its version.
pub const PUBLIC_FLAGS_SIZE: usize = 1;
pub const QUIC_VERSION_SIZE: usize = 4;
/// The fewest active connection IDs an endpoint can keep.
pub const MIN_NUM_OF_ACTIVE_CONNECTION_IDS: u32 = 2;
/// A Retry packet's integrity tag, in bytes (RFC 9000 §17.2.5 Retry Packet).
pub const RETRY_INTEGRITY_TAG_LENGTH: usize = 16;
/// The buffer QuicUnackedPacketMap allocates after its first packet.
pub const DEFAULT_UNACKED_PACKETS_INITIAL_CAPACITY: i32 = 64;
/// The packet contains the protocol version.
pub const INCLUDE_VERSION: bool = true;
/// The header key naming a data stream's final offset when HTTP/2 trailers go over QUIC.
pub const FINAL_OFFSET_HEADER_KEY: &str = ":final-offset";

/// The quic_default_delayed_ack_time_ms protocol flag at its external value.
const QUIC_DEFAULT_DELAYED_ACK_TIME_MS: i64 = 25;

/// GetDefaultDelayedAckTimeMs: the local default delayed ack time, in ms.
pub fn get_default_delayed_ack_time_ms() -> i64 {
    QUIC_DEFAULT_DELAYED_ACK_TIME_MS.min(MIN_RETRANSMISSION_TIME_MS / 2)
}

/// The delayed ack time assumed of the peer, in ms: quic_default_delayed_ack_time_ms's default.
pub const DEFAULT_PEER_DELAYED_ACK_TIME_MS: i64 = 25;
/// The default minimum delayed ack time, in ms, for sender control of ack frequency.
pub const DEFAULT_MIN_ACK_DELAY_TIME_MS: u32 = 5;
/// The delay an ACK_FREQUENCY frame requests is below this, the max_ack_delay transport parameter's 2^14 ms.
pub const MAX_ACK_FREQUENCY_MAX_ACK_DELAY: QuicTimeDelta =
    QuicTimeDelta::from_milliseconds(1 << 14);
/// The default shift of the ack delay in the IETF ACK frame.
pub const DEFAULT_ACK_DELAY_EXPONENT: u32 = 3;
/// The shortest tail loss probe time, in ms.
pub const MIN_TAIL_LOSS_PROBE_TIMEOUT_MS: i64 = 10;
/// The timeout before the handshake succeeds.
pub const INITIAL_IDLE_TIMEOUT_SECS: i64 = 5;
/// The longest idle timeout that can be negotiated: 10 minutes.
pub const MAXIMUM_IDLE_TIMEOUT_SECS: i64 = 60 * 10;
/// The default timeout of a connection until the crypto handshake succeeds.
pub const MAX_TIME_FOR_CRYPTO_HANDSHAKE_SECS: i64 = 10;
/// The undecryptable packets a connection buffers, by default, before the handshake messages arrive.
pub const DEFAULT_MAX_UNDECRYPTABLE_PACKETS: usize = 10;
/// The default ping timeout.
pub const PING_TIMEOUT_SECS: i64 = 15;
/// The least spacing of Server Config Updates sent to a client: in round trips, in time and in packets.
pub const MIN_INTERVAL_BETWEEN_SERVER_CONFIG_UPDATES_RTTS: i32 = 10;
pub const MIN_INTERVAL_BETWEEN_SERVER_CONFIG_UPDATES_MS: i32 = 1000;
pub const MIN_PACKETS_BETWEEN_SERVER_CONFIG_UPDATES: i32 = 100;
/// A server accepts slightly more open streams than negotiated, since a client's lost FIN can overlap a new
/// stream: the larger of a fixed increment and a percentage over the limit.
pub const MAX_STREAMS_MULTIPLIER: f32 = 1.1;
pub const MAX_STREAMS_MINIMUM_INCREMENT: i32 = 10;
/// The limit on available streams (below the highest opened, neither opened nor reset) as a multiple of the
/// limit on open streams.
pub const MAX_AVAILABLE_STREAMS_MULTIPLIER: i32 = 10;
/// The first PTO is armed at the later of the earliest in-flight send time plus the PTO delay, and this multiple
/// of the smoothed round-trip time after the last in-flight packet.
pub const FIRST_PTO_SRTT_MULTIPLIER: f32 = 1.5;
/// The multiplier of the round-trip time variation in the PTO timeout.
pub const PTO_RTTVAR_MULTIPLIER: i32 = 2;
/// The shortest retransmission timeout: Linux's 200 ms rather than TCP's 1 second.
pub const MIN_RETRANSMISSION_TIME_MS: i64 = 200;

/// The largest gap in packets accepted without closing the connection.
pub const MAX_PACKET_GAP: QuicPacketCount = 5000;
/// The sequence number intervals QuicPeerIssuedConnectionIdManager can keep.
pub const MAX_NUM_CONNECTION_ID_SEQUENCE_NUMBER_INTERVALS: usize = 20;
/// The most random padding bytes added.
pub const MAX_NUM_RANDOM_PADDING_BYTES: QuicByteCount = 256;
/// The size of a send buffer's data slice, a piece of stream data in contiguous memory; a stream frame can hold
/// data from several.
pub const QUIC_STREAM_SEND_BUFFER_SLICE_SIZE: QuicByteCount = 4 * 1024;

/// MaxRandomInitialPacketNumber: random initial packet numbers lie in 1..=0x7fffffff.
pub fn max_random_initial_packet_number() -> QuicPacketNumber {
    QuicPacketNumber::new(0x7fffffff)
}

/// An invalid control frame ID, or none.
pub const INVALID_CONTROL_FRAME_ID: QuicControlFrameId = 0;
/// The longest a stream can be.
pub const MAX_STREAM_LENGTH: QuicByteCount = (1 << 62) - 1;
/// The largest value a variable-length integer encodes.
pub const MAX_IETF_VAR_INT: u64 = 0x3fffffffffffffff;
/// The largest stream ID supported, 2^32 - 1.
pub const MAX_QUIC_STREAM_ID: QuicStreamId = 0xffffffff;
/// The largest value a 32-bit QuicStreamCount holds.
pub const MAX_QUIC_STREAM_COUNT: QuicStreamCount = 0xffffffff;
/// The bytes of a packet header's type and of a connection ID's length.
pub const PACKET_HEADER_TYPE_SIZE: usize = 1;
pub const CONNECTION_ID_LENGTH_SIZE: usize = 1;
/// The fewest random bytes in an IETF stateless reset packet.
pub const MIN_RANDOM_BYTES_LENGTH_IN_STATELESS_RESET: usize = 24;
/// The longest token in a NEW_TOKEN frame.
pub const MAX_NEW_TOKEN_TOKEN_LENGTH: usize = 0xffff;
/// The prefix of a source address token in a NEW_TOKEN frame.
pub const ADDRESS_TOKEN_PREFIX: u8 = 0;
/// The initial round-trip time before any sample.
pub const INITIAL_RTT_MS: i32 = 100;
/// The packet reordering before a packet is declared lost.
pub const DEFAULT_PACKET_REORDERING_THRESHOLD: QuicPacketCount = 3;
/// The fraction of a round trip time-based loss detection waits, as a shift: 1/4, and 1/8 for IETF QUIC.
pub const DEFAULT_LOSS_DELAY_SHIFT: i32 = 2;
pub const DEFAULT_IETF_LOSS_DELAY_SHIFT: i32 = 3;
/// The retransmittable packets received before an ack is sent, by default and at most.
pub const DEFAULT_RETRANSMITTABLE_PACKETS_BEFORE_ACK: QuicPacketCount = 2;
pub const MAX_RETRANSMITTABLE_PACKETS_BEFORE_ACK: QuicPacketCount = 10;
/// The packets received before ack decimation, past the start of slow start where windows grow fast.
pub const MIN_RECEIVED_BEFORE_ACK_DECIMATION: QuicPacketCount = 100;
/// The delay a peer is asked to use in ack decimation: a quarter of the round trip.
pub const PEER_ACK_DECIMATION_DELAY: f32 = 0.25;
/// The most consecutive non-retransmittable packets sent.
pub const MAX_CONSECUTIVE_NON_RETRANSMITTABLE_PACKETS: QuicPacketCount = 19;
/// The alarm granularity the QUIC code assumes.
pub const ALARM_GRANULARITY: QuicTimeDelta = QuicTimeDelta::from_milliseconds(1);
/// The most unretired connection IDs a connection can have.
pub const MAX_NUM_CONNECTON_IDS_IN_USE: usize = 10;

/// FirstSendingPacketNumber: a connection's first sent packet number. A peer chooses its own, so it is not the
/// first received.
pub fn first_sending_packet_number() -> QuicPacketNumber {
    QuicPacketNumber::new(1)
}

/// The endpoint IDs a client reads to tell a public reset came from a Google front end.
pub const EPID_GOOGLE_FRONT_END: &str = "GFE";
pub const EPID_GOOGLE_FRONT_END0: &str = "GFE0";

/// HTTP Datagram's divisor of a stream ID (RFC 9297 §2.1 HTTP/3 Datagrams).
pub const HTTP_DATAGRAM_STREAM_ID_DIVISOR: u64 = 4;
/// The interval of multi-port path probing, and the most multi-port paths.
pub const DEFAULT_MULTI_PORT_PROBING_INTERVAL: QuicTimeDelta = QuicTimeDelta::from_seconds(3);
pub const MAX_NUM_MULTI_PORT_PATHS: usize = 5;
/// The most duplicate packets sent to a server's preferred address.
pub const MAX_DUPLICATED_PACKETS_SENT_TO_SERVER_PREFERRED_ADDRESS: usize = 5;
/// Explicit Congestion Notification is the last two bits of the TOS byte.
pub const ECN_MASK: u8 = 0x03;
