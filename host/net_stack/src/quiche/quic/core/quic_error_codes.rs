//! quiche/quic/core/quic_error_codes.cc at ac027f30: QUIC's internal connection and stream error codes, the codes
//! on the wire (RFC 9000 §20 Error Codes, RFC 9114 §8.1 HTTP/3 Error Codes, RFC 9204 §6 Error Handling), and the
//! mappings between them. A code read from a peer's frame can be any number, so the internal codes are integers
//! with named values, as quiche's unscoped enums are, rather than closed enums. HistogramEnumString and
//! HistogramEnumDescription, hooks of quiche's histogram platform, are not ported.

use std::fmt;

use crate::ssl::ssl_stat::ssl_alert_desc_string_long;
use crate::ssl::tls_record::{
    SSL_AD_BAD_CERTIFICATE, SSL_AD_CERTIFICATE_EXPIRED, SSL_AD_CERTIFICATE_REQUIRED,
    SSL_AD_CERTIFICATE_REVOKED, SSL_AD_CERTIFICATE_UNKNOWN, SSL_AD_INTERNAL_ERROR,
    SSL_AD_UNRECOGNIZED_NAME, SSL_AD_UNSUPPORTED_CERTIFICATE,
};

/// A stream's internal error code. IETF QUIC carries an application code on the wire instead
/// (rst_stream_error_code_to_ietf_reset_stream_error_code), so this fits in one octet.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct QuicRstStreamErrorCode(pub u32);

impl QuicRstStreamErrorCode {
    /// Complete response has been sent, sending a RST to ask the other endpoint
    /// to stop sending request data without discarding the response.
    pub const QUIC_STREAM_NO_ERROR: Self = Self(0);
    /// There was some error which halted stream processing.
    pub const QUIC_ERROR_PROCESSING_STREAM: Self = Self(1);
    /// We got two fin or reset offsets which did not match.
    pub const QUIC_MULTIPLE_TERMINATION_OFFSETS: Self = Self(2);
    /// We got bad payload and can not respond to it at the protocol level.
    pub const QUIC_BAD_APPLICATION_PAYLOAD: Self = Self(3);
    /// Stream closed due to connection error. No reset frame is sent when this
    /// happens.
    pub const QUIC_STREAM_CONNECTION_ERROR: Self = Self(4);
    /// GoAway frame sent. No more stream can be created.
    pub const QUIC_STREAM_PEER_GOING_AWAY: Self = Self(5);
    /// The stream has been cancelled.
    pub const QUIC_STREAM_CANCELLED: Self = Self(6);
    /// Closing stream locally, sending a RST to allow for proper flow control
    /// accounting. Sent in response to a RST from the peer.
    pub const QUIC_RST_ACKNOWLEDGEMENT: Self = Self(7);
    /// Receiver refused to create the stream (because its limit on open streams
    /// has been reached).  The sender should retry the request later (using
    /// another stream).
    pub const QUIC_REFUSED_STREAM: Self = Self(8);
    /// Invalid URL in PUSH_PROMISE request header.
    pub const QUIC_INVALID_PROMISE_URL: Self = Self(9);
    /// Server is not authoritative for this URL.
    pub const QUIC_UNAUTHORIZED_PROMISE_URL: Self = Self(10);
    /// Can't have more than one active PUSH_PROMISE per URL.
    pub const QUIC_DUPLICATE_PROMISE_URL: Self = Self(11);
    /// Vary check failed.
    pub const QUIC_PROMISE_VARY_MISMATCH: Self = Self(12);
    /// Only GET and HEAD methods allowed.
    pub const QUIC_INVALID_PROMISE_METHOD: Self = Self(13);
    /// The push stream is unclaimed and timed out.
    pub const QUIC_PUSH_STREAM_TIMED_OUT: Self = Self(14);
    /// Received headers were too large.
    pub const QUIC_HEADERS_TOO_LARGE: Self = Self(15);
    /// The data is not likely arrive in time.
    pub const QUIC_STREAM_TTL_EXPIRED: Self = Self(16);
    /// The stream received data that goes beyond its close offset.
    pub const QUIC_DATA_AFTER_CLOSE_OFFSET: Self = Self(17);
    /// Peer violated protocol requirements in a way which does not match a more
    /// specific error code, or endpoint declines to use the more specific error
    /// code.
    pub const QUIC_STREAM_GENERAL_PROTOCOL_ERROR: Self = Self(18);
    /// An internal error has occurred.
    pub const QUIC_STREAM_INTERNAL_ERROR: Self = Self(19);
    /// Peer created a stream that will not be accepted.
    pub const QUIC_STREAM_STREAM_CREATION_ERROR: Self = Self(20);
    /// A stream required by the connection was closed or reset.
    pub const QUIC_STREAM_CLOSED_CRITICAL_STREAM: Self = Self(21);
    /// A frame was received which was not permitted in the current state or on the
    /// current stream.
    pub const QUIC_STREAM_FRAME_UNEXPECTED: Self = Self(22);
    /// A frame that fails to satisfy layout requirements or with an invalid size
    /// was received.
    pub const QUIC_STREAM_FRAME_ERROR: Self = Self(23);
    /// The system is experiencing excessive load, possibly due to peer behavior.
    pub const QUIC_STREAM_EXCESSIVE_LOAD: Self = Self(24);
    /// A Stream ID or Push ID was used incorrectly, such as exceeding a limit,
    /// reducing a limit, or being reused.
    pub const QUIC_STREAM_ID_ERROR: Self = Self(25);
    /// Error in the payload of a SETTINGS frame.
    pub const QUIC_STREAM_SETTINGS_ERROR: Self = Self(26);
    /// No SETTINGS frame was received at the beginning of the control stream.
    pub const QUIC_STREAM_MISSING_SETTINGS: Self = Self(27);
    /// A server rejected a request without performing any application processing.
    pub const QUIC_STREAM_REQUEST_REJECTED: Self = Self(28);
    /// The client's stream terminated without containing a fully-formed request.
    pub const QUIC_STREAM_REQUEST_INCOMPLETE: Self = Self(29);
    /// The connection established in response to a CONNECT request was reset or
    /// abnormally closed.
    pub const QUIC_STREAM_CONNECT_ERROR: Self = Self(30);
    /// The requested operation cannot be served over HTTP/3.
    /// The peer should retry over HTTP/1.1.
    pub const QUIC_STREAM_VERSION_FALLBACK: Self = Self(31);
    /// The QPACK decoder failed to interpret a header block and is not able to
    /// continue decoding that header block.
    pub const QUIC_STREAM_DECOMPRESSION_FAILED: Self = Self(32);
    /// The QPACK decoder failed to interpret an encoder instruction received on
    /// the encoder stream.
    pub const QUIC_STREAM_ENCODER_STREAM_ERROR: Self = Self(33);
    /// The QPACK encoder failed to interpret a decoder instruction received on the
    /// decoder stream.
    pub const QUIC_STREAM_DECODER_STREAM_ERROR: Self = Self(34);
    /// IETF RESET_FRAME application error code not matching any HTTP/3 or QPACK
    /// error codes.
    pub const QUIC_STREAM_UNKNOWN_APPLICATION_ERROR_CODE: Self = Self(35);
    /// WebTransport session is going away, causing all underlying streams to be
    /// reset.
    pub const QUIC_STREAM_WEBTRANSPORT_SESSION_GONE: Self = Self(36);
    /// There is no corresponding WebTransport session to associate this stream
    /// with, and the limit for buffered streams has been exceeded.
    pub const QUIC_STREAM_WEBTRANSPORT_BUFFERED_STREAMS_LIMIT_EXCEEDED: Self = Self(37);
    /// Application layer done with the current stream.
    pub const QUIC_APPLICATION_DONE_WITH_STREAM: Self = Self(38);
    /// No error. Used as bound while iterating.
    pub const QUIC_STREAM_LAST_ERROR: Self = Self(39);
}

/// The number, as quiche streams the enum.
impl fmt::Display for QuicRstStreamErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

const _: () = assert!(
    QuicRstStreamErrorCode::QUIC_STREAM_LAST_ERROR.0 <= u8::MAX as u32,
    "QuicRstStreamErrorCode exceeds single octet"
);

/// A connection's internal error code; it fits in four octets.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct QuicErrorCode(pub u32);

impl QuicErrorCode {
    pub const QUIC_NO_ERROR: Self = Self(0);
    /// Connection has reached an invalid state.
    pub const QUIC_INTERNAL_ERROR: Self = Self(1);
    /// There were data frames after the a fin or reset.
    pub const QUIC_STREAM_DATA_AFTER_TERMINATION: Self = Self(2);
    /// Control frame is malformed.
    pub const QUIC_INVALID_PACKET_HEADER: Self = Self(3);
    /// Frame data is malformed.
    pub const QUIC_INVALID_FRAME_DATA: Self = Self(4);
    /// The packet contained no payload.
    pub const QUIC_MISSING_PAYLOAD: Self = Self(48);
    /// FEC data is malformed.
    pub const QUIC_INVALID_FEC_DATA: Self = Self(5);
    /// STREAM frame data is malformed.
    pub const QUIC_INVALID_STREAM_DATA: Self = Self(46);
    /// STREAM frame data overlaps with buffered data.
    pub const QUIC_OVERLAPPING_STREAM_DATA: Self = Self(87);
    /// Received STREAM frame data is not encrypted.
    pub const QUIC_UNENCRYPTED_STREAM_DATA: Self = Self(61);
    /// Attempt to send unencrypted STREAM frame.
    pub const QUIC_ATTEMPT_TO_SEND_UNENCRYPTED_STREAM_DATA: Self = Self(88);
    /// Received a frame which is likely the result of memory corruption.
    pub const QUIC_MAYBE_CORRUPTED_MEMORY: Self = Self(89);
    /// FEC frame data is not encrypted.
    pub const QUIC_UNENCRYPTED_FEC_DATA: Self = Self(77);
    /// RST_STREAM frame data is malformed.
    pub const QUIC_INVALID_RST_STREAM_DATA: Self = Self(6);
    /// CONNECTION_CLOSE frame data is malformed.
    pub const QUIC_INVALID_CONNECTION_CLOSE_DATA: Self = Self(7);
    /// GOAWAY frame data is malformed.
    pub const QUIC_INVALID_GOAWAY_DATA: Self = Self(8);
    /// WINDOW_UPDATE frame data is malformed.
    pub const QUIC_INVALID_WINDOW_UPDATE_DATA: Self = Self(57);
    /// BLOCKED frame data is malformed.
    pub const QUIC_INVALID_BLOCKED_DATA: Self = Self(58);
    /// STOP_WAITING frame data is malformed.
    pub const QUIC_INVALID_STOP_WAITING_DATA: Self = Self(60);
    /// PATH_CLOSE frame data is malformed.
    pub const QUIC_INVALID_PATH_CLOSE_DATA: Self = Self(78);
    /// ACK frame data is malformed.
    pub const QUIC_INVALID_ACK_DATA: Self = Self(9);
    /// Message frame data is malformed.
    pub const QUIC_INVALID_DATAGRAM_DATA: Self = Self(112);
    /// Version negotiation packet is malformed.
    pub const QUIC_INVALID_VERSION_NEGOTIATION_PACKET: Self = Self(10);
    /// Public RST packet is malformed.
    pub const QUIC_INVALID_PUBLIC_RST_PACKET: Self = Self(11);
    /// There was an error decrypting.
    pub const QUIC_DECRYPTION_FAILURE: Self = Self(12);
    /// There was an error encrypting.
    pub const QUIC_ENCRYPTION_FAILURE: Self = Self(13);
    /// The packet exceeded kMaxOutgoingPacketSize.
    pub const QUIC_PACKET_TOO_LARGE: Self = Self(14);
    /// The peer is going away.  May be a client or server.
    pub const QUIC_PEER_GOING_AWAY: Self = Self(16);
    /// A stream ID was invalid.
    pub const QUIC_INVALID_STREAM_ID: Self = Self(17);
    /// A priority was invalid.
    pub const QUIC_INVALID_PRIORITY: Self = Self(49);
    /// Too many streams already open.
    pub const QUIC_TOO_MANY_OPEN_STREAMS: Self = Self(18);
    /// The peer created too many available streams.
    pub const QUIC_TOO_MANY_AVAILABLE_STREAMS: Self = Self(76);
    /// Received public reset for this connection.
    pub const QUIC_PUBLIC_RESET: Self = Self(19);
    /// Version selected by client is not acceptable to the server.
    pub const QUIC_INVALID_VERSION: Self = Self(20);
    /// Received packet indicates version that does not match connection version.
    pub const QUIC_PACKET_WRONG_VERSION: Self = Self(212);
    /// The Header ID for a stream was too far from the previous.
    pub const QUIC_INVALID_HEADER_ID: Self = Self(22);
    /// Negotiable parameter received during handshake had invalid value.
    pub const QUIC_INVALID_NEGOTIATED_VALUE: Self = Self(23);
    /// There was an error decompressing data.
    pub const QUIC_DECOMPRESSION_FAILURE: Self = Self(24);
    /// The connection timed out due to no network activity.
    pub const QUIC_NETWORK_IDLE_TIMEOUT: Self = Self(25);
    /// The connection timed out waiting for the handshake to complete.
    pub const QUIC_HANDSHAKE_TIMEOUT: Self = Self(67);
    /// There was an error encountered migrating addresses.
    pub const QUIC_ERROR_MIGRATING_ADDRESS: Self = Self(26);
    /// There was an error encountered migrating port only.
    pub const QUIC_ERROR_MIGRATING_PORT: Self = Self(86);
    /// There was an error while writing to the socket.
    pub const QUIC_PACKET_WRITE_ERROR: Self = Self(27);
    /// There was an error while reading from the socket.
    pub const QUIC_PACKET_READ_ERROR: Self = Self(51);
    /// We received a STREAM_FRAME with no data and no fin flag set.
    pub const QUIC_EMPTY_STREAM_FRAME_NO_FIN: Self = Self(50);
    /// We received invalid data on the headers stream.
    pub const QUIC_INVALID_HEADERS_STREAM_DATA: Self = Self(56);
    /// Invalid data on the headers stream received because of decompression
    /// failure.
    pub const QUIC_HEADERS_STREAM_DATA_DECOMPRESS_FAILURE: Self = Self(97);
    /// The peer received too much data, violating flow control.
    pub const QUIC_FLOW_CONTROL_RECEIVED_TOO_MUCH_DATA: Self = Self(59);
    /// The peer sent too much data, violating flow control.
    pub const QUIC_FLOW_CONTROL_SENT_TOO_MUCH_DATA: Self = Self(63);
    /// The peer received an invalid flow control window.
    pub const QUIC_FLOW_CONTROL_INVALID_WINDOW: Self = Self(64);
    /// The peer sent a RESET_STREAM or STREAM frame indicating a change in the
    /// final size for the stream.
    pub const QUIC_FLOW_CONTROL_FINAL_SIZE_CHANGED: Self = Self(221);
    /// The connection has been IP pooled into an existing connection.
    pub const QUIC_CONNECTION_IP_POOLED: Self = Self(62);
    /// The connection has too many outstanding sent packets.
    pub const QUIC_TOO_MANY_OUTSTANDING_SENT_PACKETS: Self = Self(68);
    /// The connection has too many outstanding received packets.
    pub const QUIC_TOO_MANY_OUTSTANDING_RECEIVED_PACKETS: Self = Self(69);
    /// The quic connection has been cancelled.
    pub const QUIC_CONNECTION_CANCELLED: Self = Self(70);
    /// Disabled QUIC because of high packet loss rate.
    pub const QUIC_BAD_PACKET_LOSS_RATE: Self = Self(71);
    /// Disabled QUIC because of too many PUBLIC_RESETs post handshake.
    pub const QUIC_PUBLIC_RESETS_POST_HANDSHAKE: Self = Self(73);
    /// Closed because we failed to serialize a packet.
    pub const QUIC_FAILED_TO_SERIALIZE_PACKET: Self = Self(75);
    /// QUIC timed out after too many RTOs.
    pub const QUIC_TOO_MANY_RTOS: Self = Self(85);
    /// Handshake failed.
    pub const QUIC_HANDSHAKE_FAILED: Self = Self(28);
    /// Split from QUIC_HANDSHAKE_FAILED and specially indicates handshake failure
    /// due to packets buffered for too long.
    pub const QUIC_HANDSHAKE_FAILED_PACKETS_BUFFERED_TOO_LONG: Self = Self(214);
    /// Handshake failed due to invalid hostname in ClientHello. Only sent from
    /// server.
    pub const QUIC_HANDSHAKE_FAILED_INVALID_HOSTNAME: Self = Self(216);
    /// Handshake failed because server is rejecting all connections. Only sent
    /// from server.
    pub const QUIC_HANDSHAKE_FAILED_REJECTING_ALL_CONNECTIONS: Self = Self(217);
    /// Handshake failed because the connection failed validity checks in
    /// QuicDispatcher. Only sent from server.
    pub const QUIC_HANDSHAKE_FAILED_INVALID_CONNECTION: Self = Self(218);
    /// Handshake failed because there was a QuicConnection for the connection ID, and it had no termination
    /// packet when destroyed, so the QuicDispatcher synthesized one with this code. Only sent from server.
    pub const QUIC_HANDSHAKE_FAILED_SYNTHETIC_CONNECTION_CLOSE: Self = Self(219);
    /// Handshake failed because there is a CID collision. Only sent from server.
    pub const QUIC_HANDSHAKE_FAILED_CID_COLLISION: Self = Self(220);
    /// Handshake message contained out of order tags.
    pub const QUIC_CRYPTO_TAGS_OUT_OF_ORDER: Self = Self(29);
    /// Handshake message contained too many entries.
    pub const QUIC_CRYPTO_TOO_MANY_ENTRIES: Self = Self(30);
    /// Handshake message contained an invalid value length.
    pub const QUIC_CRYPTO_INVALID_VALUE_LENGTH: Self = Self(31);
    /// A crypto message was received after the handshake was complete.
    pub const QUIC_CRYPTO_MESSAGE_AFTER_HANDSHAKE_COMPLETE: Self = Self(32);
    /// A crypto message was received with an illegal message tag.
    pub const QUIC_INVALID_CRYPTO_MESSAGE_TYPE: Self = Self(33);
    /// A crypto message was received with an illegal parameter.
    pub const QUIC_INVALID_CRYPTO_MESSAGE_PARAMETER: Self = Self(34);
    /// An invalid channel id signature was supplied.
    pub const QUIC_INVALID_CHANNEL_ID_SIGNATURE: Self = Self(52);
    /// A crypto message was received with a mandatory parameter missing.
    pub const QUIC_CRYPTO_MESSAGE_PARAMETER_NOT_FOUND: Self = Self(35);
    /// A crypto message was received with a parameter that has no overlap
    /// with the local parameter.
    pub const QUIC_CRYPTO_MESSAGE_PARAMETER_NO_OVERLAP: Self = Self(36);
    /// A crypto message was received that contained a parameter with too few
    /// values.
    pub const QUIC_CRYPTO_MESSAGE_INDEX_NOT_FOUND: Self = Self(37);
    /// A demand for an unsupport proof type was received.
    pub const QUIC_UNSUPPORTED_PROOF_DEMAND: Self = Self(94);
    /// An internal error occurred in crypto processing.
    pub const QUIC_CRYPTO_INTERNAL_ERROR: Self = Self(38);
    /// A crypto handshake message specified an unsupported version.
    pub const QUIC_CRYPTO_VERSION_NOT_SUPPORTED: Self = Self(39);
    /// There was no intersection between the crypto primitives supported by the
    /// peer and ourselves.
    pub const QUIC_CRYPTO_NO_SUPPORT: Self = Self(40);
    /// The server rejected our client hello messages too many times.
    pub const QUIC_CRYPTO_TOO_MANY_REJECTS: Self = Self(41);
    /// The client rejected the server's certificate chain or signature.
    pub const QUIC_PROOF_INVALID: Self = Self(42);
    /// A crypto message was received with a duplicate tag.
    pub const QUIC_CRYPTO_DUPLICATE_TAG: Self = Self(43);
    /// A crypto message was received with the wrong encryption level (i.e. it
    /// should have been encrypted but was not.)
    pub const QUIC_CRYPTO_ENCRYPTION_LEVEL_INCORRECT: Self = Self(44);
    /// The server config for a server has expired.
    pub const QUIC_CRYPTO_SERVER_CONFIG_EXPIRED: Self = Self(45);
    /// We failed to setup the symmetric keys for a connection.
    pub const QUIC_CRYPTO_SYMMETRIC_KEY_SETUP_FAILED: Self = Self(53);
    /// A handshake message arrived, but we are still validating the
    /// previous handshake message.
    pub const QUIC_CRYPTO_MESSAGE_WHILE_VALIDATING_CLIENT_HELLO: Self = Self(54);
    /// A server config update arrived before the handshake is complete.
    pub const QUIC_CRYPTO_UPDATE_BEFORE_HANDSHAKE_COMPLETE: Self = Self(65);
    /// CHLO cannot fit in one packet.
    pub const QUIC_CRYPTO_CHLO_TOO_LARGE: Self = Self(90);
    /// This connection involved a version negotiation which appears to have been
    /// tampered with.
    pub const QUIC_VERSION_NEGOTIATION_MISMATCH: Self = Self(55);
    /// Multipath errors.
    /// Multipath is not enabled, but a packet with multipath flag on is received.
    pub const QUIC_BAD_MULTIPATH_FLAG: Self = Self(79);
    /// A path is supposed to exist but does not.
    pub const QUIC_MULTIPATH_PATH_DOES_NOT_EXIST: Self = Self(91);
    /// A path is supposed to be active but is not.
    pub const QUIC_MULTIPATH_PATH_NOT_ACTIVE: Self = Self(92);
    /// IP address changed causing connection close.
    pub const QUIC_IP_ADDRESS_CHANGED: Self = Self(80);
    /// Connection migration errors.
    /// Network changed, but connection had no migratable streams.
    pub const QUIC_CONNECTION_MIGRATION_NO_MIGRATABLE_STREAMS: Self = Self(81);
    /// Connection changed networks too many times.
    pub const QUIC_CONNECTION_MIGRATION_TOO_MANY_CHANGES: Self = Self(82);
    /// Connection migration was attempted, but there was no new network to
    /// migrate to.
    pub const QUIC_CONNECTION_MIGRATION_NO_NEW_NETWORK: Self = Self(83);
    /// Network changed, but connection had one or more non-migratable streams.
    pub const QUIC_CONNECTION_MIGRATION_NON_MIGRATABLE_STREAM: Self = Self(84);
    /// Network changed, but connection migration was disabled by config.
    pub const QUIC_CONNECTION_MIGRATION_DISABLED_BY_CONFIG: Self = Self(99);
    /// Network changed, but error was encountered on the alternative network.
    pub const QUIC_CONNECTION_MIGRATION_INTERNAL_ERROR: Self = Self(100);
    /// Network changed, but handshake is not confirmed yet.
    pub const QUIC_CONNECTION_MIGRATION_HANDSHAKE_UNCONFIRMED: Self = Self(111);
    pub const QUIC_PEER_PORT_CHANGE_HANDSHAKE_UNCONFIRMED: Self = Self(194);
    /// Stream frames arrived too discontiguously so that stream sequencer buffer
    /// maintains too many intervals.
    pub const QUIC_TOO_MANY_STREAM_DATA_INTERVALS: Self = Self(93);
    /// Sequencer buffer get into weird state where continuing read/write will lead
    /// to crash.
    pub const QUIC_STREAM_SEQUENCER_INVALID_STATE: Self = Self(95);
    /// Connection closed because of server hits max number of sessions allowed.
    pub const QUIC_TOO_MANY_SESSIONS_ON_SERVER: Self = Self(96);
    /// Receive a RST_STREAM with offset larger than kMaxStreamLength.
    pub const QUIC_STREAM_LENGTH_OVERFLOW: Self = Self(98);
    /// Received a MAX DATA frame with errors.
    pub const QUIC_INVALID_MAX_DATA_FRAME_DATA: Self = Self(102);
    /// Received a MAX STREAM DATA frame with errors.
    pub const QUIC_INVALID_MAX_STREAM_DATA_FRAME_DATA: Self = Self(103);
    /// Received a MAX_STREAMS frame with bad data
    pub const QUIC_MAX_STREAMS_DATA: Self = Self(104);
    /// Received a STREAMS_BLOCKED frame with bad data
    pub const QUIC_STREAMS_BLOCKED_DATA: Self = Self(105);
    /// Error deframing a STREAM BLOCKED frame.
    pub const QUIC_INVALID_STREAM_BLOCKED_DATA: Self = Self(106);
    /// NEW CONNECTION ID frame data is malformed.
    pub const QUIC_INVALID_NEW_CONNECTION_ID_DATA: Self = Self(107);
    /// More connection IDs than allowed are issued.
    pub const QUIC_CONNECTION_ID_LIMIT_ERROR: Self = Self(203);
    /// The peer retires connection IDs too quickly.
    pub const QUIC_TOO_MANY_CONNECTION_ID_WAITING_TO_RETIRE: Self = Self(204);
    /// Received a MAX STREAM DATA frame with errors.
    pub const QUIC_INVALID_STOP_SENDING_FRAME_DATA: Self = Self(108);
    /// Error deframing PATH CHALLENGE or PATH RESPONSE frames.
    pub const QUIC_INVALID_PATH_CHALLENGE_DATA: Self = Self(109);
    pub const QUIC_INVALID_PATH_RESPONSE_DATA: Self = Self(110);
    /// An IETF QUIC PROTOCOL_VIOLATION transport error within Google (pre-v99) QUIC.
    pub const IETF_QUIC_PROTOCOL_VIOLATION: Self = Self(113);
    pub const QUIC_INVALID_NEW_TOKEN: Self = Self(114);
    /// Received stream data on a WRITE_UNIDIRECTIONAL stream.
    pub const QUIC_DATA_RECEIVED_ON_WRITE_UNIDIRECTIONAL_STREAM: Self = Self(115);
    /// Try to send stream data on a READ_UNIDIRECTIONAL stream.
    pub const QUIC_TRY_TO_WRITE_DATA_ON_READ_UNIDIRECTIONAL_STREAM: Self = Self(116);
    /// RETIRE CONNECTION ID frame data is malformed.
    pub const QUIC_INVALID_RETIRE_CONNECTION_ID_DATA: Self = Self(117);
    /// Error in a received STREAMS BLOCKED frame.
    pub const QUIC_STREAMS_BLOCKED_ERROR: Self = Self(118);
    /// Error in a received MAX STREAMS frame
    pub const QUIC_MAX_STREAMS_ERROR: Self = Self(119);
    /// Error in Http decoder
    pub const QUIC_HTTP_DECODER_ERROR: Self = Self(120);
    /// Connection from stale host needs to be cancelled.
    pub const QUIC_STALE_CONNECTION_CANCELLED: Self = Self(121);
    /// A pseudo error, used as an extended error reason code in the error_details
    /// of IETF-QUIC CONNECTION_CLOSE frames. It is used in
    /// OnConnectionClosed upcalls to indicate that extended error information was
    /// not available in a received CONNECTION_CLOSE frame.
    pub const QUIC_IETF_GQUIC_ERROR_MISSING: Self = Self(122);
    /// Received WindowUpdate on a READ_UNIDIRECTIONAL stream.
    pub const QUIC_WINDOW_UPDATE_RECEIVED_ON_READ_UNIDIRECTIONAL_STREAM: Self = Self(123);
    /// There are too many buffered control frames in control frame manager.
    pub const QUIC_TOO_MANY_BUFFERED_CONTROL_FRAMES: Self = Self(124);
    /// QuicTransport received invalid client indication.
    pub const QUIC_TRANSPORT_INVALID_CLIENT_INDICATION: Self = Self(125);
    /// Internal error codes for QPACK errors.
    pub const QUIC_QPACK_DECOMPRESSION_FAILED: Self = Self(126);
    /// Obsolete generic QPACK encoder and decoder stream error codes.
    pub const QUIC_QPACK_ENCODER_STREAM_ERROR: Self = Self(127);
    pub const QUIC_QPACK_DECODER_STREAM_ERROR: Self = Self(128);
    /// Variable integer exceeding 2^64-1 received.
    pub const QUIC_QPACK_ENCODER_STREAM_INTEGER_TOO_LARGE: Self = Self(174);
    /// String literal exceeding kStringLiteralLengthLimit in length received.
    pub const QUIC_QPACK_ENCODER_STREAM_STRING_LITERAL_TOO_LONG: Self = Self(175);
    /// String literal with invalid Huffman encoding received.
    pub const QUIC_QPACK_ENCODER_STREAM_HUFFMAN_ENCODING_ERROR: Self = Self(176);
    /// Invalid static table index in Insert With Name Reference instruction.
    pub const QUIC_QPACK_ENCODER_STREAM_INVALID_STATIC_ENTRY: Self = Self(177);
    /// Error inserting entry with static name reference in Insert With Name
    /// Reference instruction due to entry size exceeding dynamic table capacity.
    pub const QUIC_QPACK_ENCODER_STREAM_ERROR_INSERTING_STATIC: Self = Self(178);
    /// Invalid relative index in Insert With Name Reference instruction.
    pub const QUIC_QPACK_ENCODER_STREAM_INSERTION_INVALID_RELATIVE_INDEX: Self = Self(179);
    /// Dynamic entry not found in Insert With Name Reference instruction.
    pub const QUIC_QPACK_ENCODER_STREAM_INSERTION_DYNAMIC_ENTRY_NOT_FOUND: Self = Self(180);
    /// Error inserting entry with dynamic name reference in Insert With Name
    /// Reference instruction due to entry size exceeding dynamic table capacity.
    pub const QUIC_QPACK_ENCODER_STREAM_ERROR_INSERTING_DYNAMIC: Self = Self(181);
    /// Error inserting entry in Insert With Literal Name instruction due to entry
    /// size exceeding dynamic table capacity.
    pub const QUIC_QPACK_ENCODER_STREAM_ERROR_INSERTING_LITERAL: Self = Self(182);
    /// Invalid relative index in Duplicate instruction.
    pub const QUIC_QPACK_ENCODER_STREAM_DUPLICATE_INVALID_RELATIVE_INDEX: Self = Self(183);
    /// Dynamic entry not found in Duplicate instruction.
    pub const QUIC_QPACK_ENCODER_STREAM_DUPLICATE_DYNAMIC_ENTRY_NOT_FOUND: Self = Self(184);
    /// Error in Set Dynamic Table Capacity instruction due to new capacity
    /// exceeding maximum dynamic table capacity.
    pub const QUIC_QPACK_ENCODER_STREAM_SET_DYNAMIC_TABLE_CAPACITY: Self = Self(185);
    /// Variable integer exceeding 2^64-1 received.
    pub const QUIC_QPACK_DECODER_STREAM_INTEGER_TOO_LARGE: Self = Self(186);
    /// Insert Count Increment instruction received with invalid 0 increment.
    pub const QUIC_QPACK_DECODER_STREAM_INVALID_ZERO_INCREMENT: Self = Self(187);
    /// Insert Count Increment instruction causes uint64_t overflow.
    pub const QUIC_QPACK_DECODER_STREAM_INCREMENT_OVERFLOW: Self = Self(188);
    /// Insert Count Increment instruction increases Known Received Count beyond
    /// inserted entry cound.
    pub const QUIC_QPACK_DECODER_STREAM_IMPOSSIBLE_INSERT_COUNT: Self = Self(189);
    /// Header Acknowledgement received for stream that has no outstanding header
    /// blocks.
    pub const QUIC_QPACK_DECODER_STREAM_INCORRECT_ACKNOWLEDGEMENT: Self = Self(190);
    /// Received stream data beyond close offset.
    pub const QUIC_STREAM_DATA_BEYOND_CLOSE_OFFSET: Self = Self(129);
    /// Received multiple close offset.
    pub const QUIC_STREAM_MULTIPLE_OFFSET: Self = Self(130);
    /// Frame payload larger than what HttpDecoder is willing to buffer.
    pub const QUIC_HTTP_FRAME_TOO_LARGE: Self = Self(131);
    /// Malformed HTTP/3 frame, or PUSH_PROMISE or CANCEL_PUSH received (which is
    /// an error because MAX_PUSH_ID is never sent).
    pub const QUIC_HTTP_FRAME_ERROR: Self = Self(132);
    /// A frame that is never allowed on a request stream is received.
    pub const QUIC_HTTP_FRAME_UNEXPECTED_ON_SPDY_STREAM: Self = Self(133);
    /// A frame that is never allowed on the control stream is received.
    pub const QUIC_HTTP_FRAME_UNEXPECTED_ON_CONTROL_STREAM: Self = Self(134);
    /// An invalid sequence of frames normally allowed on a request stream is
    /// received.
    pub const QUIC_HTTP_INVALID_FRAME_SEQUENCE_ON_SPDY_STREAM: Self = Self(151);
    /// A second SETTINGS frame is received on the control stream.
    pub const QUIC_HTTP_INVALID_FRAME_SEQUENCE_ON_CONTROL_STREAM: Self = Self(152);
    /// A second instance of a unidirectional stream of a certain type is created.
    pub const QUIC_HTTP_DUPLICATE_UNIDIRECTIONAL_STREAM: Self = Self(153);
    /// Client receives a server-initiated bidirectional stream.
    pub const QUIC_HTTP_SERVER_INITIATED_BIDIRECTIONAL_STREAM: Self = Self(154);
    /// Server opens stream with stream ID corresponding to client-initiated
    /// stream or vice versa.
    pub const QUIC_HTTP_STREAM_WRONG_DIRECTION: Self = Self(155);
    /// Peer closes one of the six critical unidirectional streams (control, QPACK
    /// encoder or decoder, in either direction).
    pub const QUIC_HTTP_CLOSED_CRITICAL_STREAM: Self = Self(156);
    /// The first frame received on the control stream is not a SETTINGS frame.
    pub const QUIC_HTTP_MISSING_SETTINGS_FRAME: Self = Self(157);
    /// The received SETTINGS frame contains duplicate setting identifiers.
    pub const QUIC_HTTP_DUPLICATE_SETTING_IDENTIFIER: Self = Self(158);
    /// MAX_PUSH_ID frame received with push ID value smaller than a previously
    /// received value.
    pub const QUIC_HTTP_INVALID_MAX_PUSH_ID: Self = Self(159);
    /// Received unidirectional stream limit is lower than required by HTTP/3.
    pub const QUIC_HTTP_STREAM_LIMIT_TOO_LOW: Self = Self(160);
    /// Received mismatched SETTINGS frame from HTTP/3 connection where early data
    /// is accepted. Server violated the HTTP/3 spec.
    pub const QUIC_HTTP_ZERO_RTT_RESUMPTION_SETTINGS_MISMATCH: Self = Self(164);
    /// Received mismatched SETTINGS frame from HTTP/3 connection where early data
    /// is rejected. Our implementation currently doesn't support it.
    pub const QUIC_HTTP_ZERO_RTT_REJECTION_SETTINGS_MISMATCH: Self = Self(165);
    /// Client received GOAWAY frame with stream ID that is not for a
    /// client-initiated bidirectional stream.
    pub const QUIC_HTTP_GOAWAY_INVALID_STREAM_ID: Self = Self(166);
    /// Received GOAWAY frame with ID that is greater than previously received ID.
    pub const QUIC_HTTP_GOAWAY_ID_LARGER_THAN_PREVIOUS: Self = Self(167);
    /// HTTP/3 session received SETTINGS frame which contains HTTP/2 specific
    /// settings.
    pub const QUIC_HTTP_RECEIVE_SPDY_SETTING: Self = Self(169);
    /// HTTP/3 session received an HTTP/2 only frame.
    pub const QUIC_HTTP_RECEIVE_SPDY_FRAME: Self = Self(171);
    /// HTTP/3 session received SERVER_PUSH stream, which is an error because
    /// PUSH_PROMISE is not accepted.
    pub const QUIC_HTTP_RECEIVE_SERVER_PUSH: Self = Self(205);
    /// HTTP/3 session received invalid SETTING value.
    pub const QUIC_HTTP_INVALID_SETTING_VALUE: Self = Self(207);
    /// HPACK header block decoding errors.
    /// Index varint beyond implementation limit.
    pub const QUIC_HPACK_INDEX_VARINT_ERROR: Self = Self(135);
    /// Name length varint beyond implementation limit.
    pub const QUIC_HPACK_NAME_LENGTH_VARINT_ERROR: Self = Self(136);
    /// Value length varint beyond implementation limit.
    pub const QUIC_HPACK_VALUE_LENGTH_VARINT_ERROR: Self = Self(137);
    /// Name length exceeds buffer limit.
    pub const QUIC_HPACK_NAME_TOO_LONG: Self = Self(138);
    /// Value length exceeds buffer limit.
    pub const QUIC_HPACK_VALUE_TOO_LONG: Self = Self(139);
    /// Name Huffman encoding error.
    pub const QUIC_HPACK_NAME_HUFFMAN_ERROR: Self = Self(140);
    /// Value Huffman encoding error.
    pub const QUIC_HPACK_VALUE_HUFFMAN_ERROR: Self = Self(141);
    /// Next instruction should have been a dynamic table size update.
    pub const QUIC_HPACK_MISSING_DYNAMIC_TABLE_SIZE_UPDATE: Self = Self(142);
    /// Invalid index in indexed header field representation.
    pub const QUIC_HPACK_INVALID_INDEX: Self = Self(143);
    /// Invalid index in literal header field with indexed name representation.
    pub const QUIC_HPACK_INVALID_NAME_INDEX: Self = Self(144);
    /// Dynamic table size update not allowed.
    pub const QUIC_HPACK_DYNAMIC_TABLE_SIZE_UPDATE_NOT_ALLOWED: Self = Self(145);
    /// Initial dynamic table size update is above low water mark.
    pub const QUIC_HPACK_INITIAL_TABLE_SIZE_UPDATE_IS_ABOVE_LOW_WATER_MARK: Self = Self(146);
    /// Dynamic table size update is above acknowledged setting.
    pub const QUIC_HPACK_TABLE_SIZE_UPDATE_IS_ABOVE_ACKNOWLEDGED_SETTING: Self = Self(147);
    /// HPACK block ends in the middle of an instruction.
    pub const QUIC_HPACK_TRUNCATED_BLOCK: Self = Self(148);
    /// Incoming data fragment exceeds buffer limit.
    pub const QUIC_HPACK_FRAGMENT_TOO_LONG: Self = Self(149);
    /// Total compressed HPACK data size exceeds limit.
    pub const QUIC_HPACK_COMPRESSED_HEADER_SIZE_EXCEEDS_LIMIT: Self = Self(150);
    /// Stream/flow control limit from 1-RTT handshake is too low to retransmit
    /// 0-RTT data. This is our implentation error. We could in theory keep the
    /// connection alive but chose not to for simplicity.
    pub const QUIC_ZERO_RTT_UNRETRANSMITTABLE: Self = Self(161);
    /// Stream/flow control limit from 0-RTT rejection reduces cached limit.
    /// This is our implentation error. We could in theory keep the connection
    /// alive but chose not to for simplicity.
    pub const QUIC_ZERO_RTT_REJECTION_LIMIT_REDUCED: Self = Self(162);
    /// Stream/flow control limit from 0-RTT resumption reduces cached limit.
    /// This is the peer violating QUIC spec.
    pub const QUIC_ZERO_RTT_RESUMPTION_LIMIT_REDUCED: Self = Self(163);
    /// The connection silently timed out due to no network activity.
    pub const QUIC_SILENT_IDLE_TIMEOUT: Self = Self(168);
    /// Connection idle timeout detected when about to send a new request.
    pub const QUIC_CLIENT_REQUEST_IDLE_TIMEOUT: Self = Self(222);
    /// Try to write data without the right write keys.
    pub const QUIC_MISSING_WRITE_KEYS: Self = Self(170);
    /// An endpoint detected errors in performing key updates.
    pub const QUIC_KEY_UPDATE_ERROR: Self = Self(172);
    /// An endpoint has reached the confidentiality or integrity limit for the
    /// AEAD algorithm used by the given connection.
    pub const QUIC_AEAD_LIMIT_REACHED: Self = Self(173);
    /// Connection reached maximum age (regardless of activity), no new requests
    /// are accepted.  This error code is sent in transport layer GOAWAY frame when
    /// using gQUIC, and only used internally when using HTTP/3.  Active requests
    /// are still served, after which connection will be closed due to idle
    /// timeout.
    pub const QUIC_MAX_AGE_TIMEOUT: Self = Self(191);
    /// Decrypted a 0-RTT packet with a higher packet number than a 1-RTT packet.
    pub const QUIC_INVALID_0RTT_PACKET_NUMBER_OUT_OF_ORDER: Self = Self(192);
    /// Received PRIORITY_UPDATE frame with invalid payload.
    pub const QUIC_INVALID_PRIORITY_UPDATE: Self = Self(193);
    /// Maps to specific errors from the CRYPTO_ERROR range of RFC 9000 §20.1 Transport Error Codes.
    /// This attempts to choose a subset of the most interesting errors rather
    /// than mapping every possible CRYPTO_ERROR code.
    pub const QUIC_TLS_BAD_CERTIFICATE: Self = Self(195);
    pub const QUIC_TLS_UNSUPPORTED_CERTIFICATE: Self = Self(196);
    pub const QUIC_TLS_CERTIFICATE_REVOKED: Self = Self(197);
    pub const QUIC_TLS_CERTIFICATE_EXPIRED: Self = Self(198);
    pub const QUIC_TLS_CERTIFICATE_UNKNOWN: Self = Self(199);
    pub const QUIC_TLS_INTERNAL_ERROR: Self = Self(200);
    pub const QUIC_TLS_UNRECOGNIZED_NAME: Self = Self(201);
    pub const QUIC_TLS_CERTIFICATE_REQUIRED: Self = Self(202);
    /// An HTTP field value containing an invalid character has been received.
    pub const QUIC_INVALID_CHARACTER_IN_FIELD_VALUE: Self = Self(206);
    /// Error code related to the usage of TLS keying material export.
    pub const QUIC_TLS_UNEXPECTED_KEYING_MATERIAL_EXPORT_LABEL: Self = Self(208);
    pub const QUIC_TLS_KEYING_MATERIAL_EXPORTS_MISMATCH: Self = Self(209);
    pub const QUIC_TLS_KEYING_MATERIAL_EXPORT_NOT_AVAILABLE: Self = Self(210);
    pub const QUIC_UNEXPECTED_DATA_BEFORE_ENCRYPTION_ESTABLISHED: Self = Self(211);
    /// Error code related to backend health-check.
    pub const QUIC_SERVER_UNHEALTHY: Self = Self(213);
    /// Client application lost network access.
    pub const QUIC_CLIENT_LOST_NETWORK_ACCESS: Self = Self(215);
    /// No error. Used as bound while iterating.
    pub const QUIC_LAST_ERROR: Self = Self(223);
}

/// The number, as quiche streams the enum.
impl fmt::Display for QuicErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// RFC 9114 §8.1 HTTP/3 Error Codes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u64)]
#[allow(non_camel_case_types)]
pub enum QuicHttp3ErrorCode {
    HTTP3_NO_ERROR = 0x100,
    GENERAL_PROTOCOL_ERROR = 0x101,
    INTERNAL_ERROR = 0x102,
    STREAM_CREATION_ERROR = 0x103,
    CLOSED_CRITICAL_STREAM = 0x104,
    FRAME_UNEXPECTED = 0x105,
    FRAME_ERROR = 0x106,
    EXCESSIVE_LOAD = 0x107,
    ID_ERROR = 0x108,
    SETTINGS_ERROR = 0x109,
    MISSING_SETTINGS = 0x10A,
    REQUEST_REJECTED = 0x10B,
    REQUEST_CANCELLED = 0x10C,
    REQUEST_INCOMPLETE = 0x10D,
    MESSAGE_ERROR = 0x10E,
    CONNECT_ERROR = 0x10F,
    VERSION_FALLBACK = 0x110,
}

/// RFC 9204 §6 Error Handling: QPACK's HTTP/3 error codes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u64)]
#[allow(non_camel_case_types)]
pub enum QuicHttpQpackErrorCode {
    DECOMPRESSION_FAILED = 0x200,
    ENCODER_STREAM_ERROR = 0x201,
    DECODER_STREAM_ERROR = 0x202,
}

/// A RESET_STREAM or STOP_SENDING error: the internal code and the IETF application code beside it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct QuicResetStreamError {
    internal_code: QuicRstStreamErrorCode,
    ietf_application_code: u64,
}

impl QuicResetStreamError {
    pub fn new(internal_code: QuicRstStreamErrorCode, ietf_application_code: u64) -> Self {
        Self {
            internal_code,
            ietf_application_code,
        }
    }

    /// The error for an internal code, with the application code it maps to.
    pub fn from_internal(code: QuicRstStreamErrorCode) -> Self {
        Self::new(
            code,
            rst_stream_error_code_to_ietf_reset_stream_error_code(code),
        )
    }

    /// The error for an application code from the wire, with the internal code it maps to.
    pub fn from_ietf(code: u64) -> Self {
        Self::new(
            ietf_reset_stream_error_code_to_rst_stream_error_code(code),
            code,
        )
    }

    pub fn from_ietf_http3(code: QuicHttp3ErrorCode) -> Self {
        Self::from_ietf(code as u64)
    }

    pub fn from_ietf_qpack(code: QuicHttpQpackErrorCode) -> Self {
        Self::from_ietf(code as u64)
    }

    pub fn no_error() -> Self {
        Self::from_internal(QuicRstStreamErrorCode::QUIC_STREAM_NO_ERROR)
    }

    pub fn internal_code(&self) -> QuicRstStreamErrorCode {
        self.internal_code
    }

    pub fn ietf_application_code(&self) -> u64 {
        self.ietf_application_code
    }

    pub fn ok(&self) -> bool {
        self.internal_code == QuicRstStreamErrorCode::QUIC_STREAM_NO_ERROR
    }
}

/// TlsAlertToQuicErrorCode: the QuicErrorCode a TLS alert maps to, for the alerts that have one.
pub fn tls_alert_to_quic_error_code(desc: u8) -> Option<QuicErrorCode> {
    match desc {
        SSL_AD_BAD_CERTIFICATE => Some(QuicErrorCode::QUIC_TLS_BAD_CERTIFICATE),
        SSL_AD_UNSUPPORTED_CERTIFICATE => Some(QuicErrorCode::QUIC_TLS_UNSUPPORTED_CERTIFICATE),
        SSL_AD_CERTIFICATE_REVOKED => Some(QuicErrorCode::QUIC_TLS_CERTIFICATE_REVOKED),
        SSL_AD_CERTIFICATE_EXPIRED => Some(QuicErrorCode::QUIC_TLS_CERTIFICATE_EXPIRED),
        SSL_AD_CERTIFICATE_UNKNOWN => Some(QuicErrorCode::QUIC_TLS_CERTIFICATE_UNKNOWN),
        SSL_AD_INTERNAL_ERROR => Some(QuicErrorCode::QUIC_TLS_INTERNAL_ERROR),
        SSL_AD_UNRECOGNIZED_NAME => Some(QuicErrorCode::QUIC_TLS_UNRECOGNIZED_NAME),
        SSL_AD_CERTIFICATE_REQUIRED => Some(QuicErrorCode::QUIC_TLS_CERTIFICATE_REQUIRED),
        _ => None,
    }
}

/// QuicRstStreamErrorCodeToString; a peer's code that names nothing reads INVALID_RST_STREAM_ERROR_CODE.
pub fn quic_rst_stream_error_code_to_string(error: QuicRstStreamErrorCode) -> &'static str {
    use QuicRstStreamErrorCode as R;
    match error {
        R::QUIC_STREAM_NO_ERROR => "QUIC_STREAM_NO_ERROR",
        R::QUIC_ERROR_PROCESSING_STREAM => "QUIC_ERROR_PROCESSING_STREAM",
        R::QUIC_MULTIPLE_TERMINATION_OFFSETS => "QUIC_MULTIPLE_TERMINATION_OFFSETS",
        R::QUIC_BAD_APPLICATION_PAYLOAD => "QUIC_BAD_APPLICATION_PAYLOAD",
        R::QUIC_STREAM_CONNECTION_ERROR => "QUIC_STREAM_CONNECTION_ERROR",
        R::QUIC_STREAM_PEER_GOING_AWAY => "QUIC_STREAM_PEER_GOING_AWAY",
        R::QUIC_STREAM_CANCELLED => "QUIC_STREAM_CANCELLED",
        R::QUIC_RST_ACKNOWLEDGEMENT => "QUIC_RST_ACKNOWLEDGEMENT",
        R::QUIC_REFUSED_STREAM => "QUIC_REFUSED_STREAM",
        R::QUIC_INVALID_PROMISE_URL => "QUIC_INVALID_PROMISE_URL",
        R::QUIC_UNAUTHORIZED_PROMISE_URL => "QUIC_UNAUTHORIZED_PROMISE_URL",
        R::QUIC_DUPLICATE_PROMISE_URL => "QUIC_DUPLICATE_PROMISE_URL",
        R::QUIC_PROMISE_VARY_MISMATCH => "QUIC_PROMISE_VARY_MISMATCH",
        R::QUIC_INVALID_PROMISE_METHOD => "QUIC_INVALID_PROMISE_METHOD",
        R::QUIC_PUSH_STREAM_TIMED_OUT => "QUIC_PUSH_STREAM_TIMED_OUT",
        R::QUIC_HEADERS_TOO_LARGE => "QUIC_HEADERS_TOO_LARGE",
        R::QUIC_STREAM_TTL_EXPIRED => "QUIC_STREAM_TTL_EXPIRED",
        R::QUIC_DATA_AFTER_CLOSE_OFFSET => "QUIC_DATA_AFTER_CLOSE_OFFSET",
        R::QUIC_STREAM_GENERAL_PROTOCOL_ERROR => "QUIC_STREAM_GENERAL_PROTOCOL_ERROR",
        R::QUIC_STREAM_INTERNAL_ERROR => "QUIC_STREAM_INTERNAL_ERROR",
        R::QUIC_STREAM_STREAM_CREATION_ERROR => "QUIC_STREAM_STREAM_CREATION_ERROR",
        R::QUIC_STREAM_CLOSED_CRITICAL_STREAM => "QUIC_STREAM_CLOSED_CRITICAL_STREAM",
        R::QUIC_STREAM_FRAME_UNEXPECTED => "QUIC_STREAM_FRAME_UNEXPECTED",
        R::QUIC_STREAM_FRAME_ERROR => "QUIC_STREAM_FRAME_ERROR",
        R::QUIC_STREAM_EXCESSIVE_LOAD => "QUIC_STREAM_EXCESSIVE_LOAD",
        R::QUIC_STREAM_ID_ERROR => "QUIC_STREAM_ID_ERROR",
        R::QUIC_STREAM_SETTINGS_ERROR => "QUIC_STREAM_SETTINGS_ERROR",
        R::QUIC_STREAM_MISSING_SETTINGS => "QUIC_STREAM_MISSING_SETTINGS",
        R::QUIC_STREAM_REQUEST_REJECTED => "QUIC_STREAM_REQUEST_REJECTED",
        R::QUIC_STREAM_REQUEST_INCOMPLETE => "QUIC_STREAM_REQUEST_INCOMPLETE",
        R::QUIC_STREAM_CONNECT_ERROR => "QUIC_STREAM_CONNECT_ERROR",
        R::QUIC_STREAM_VERSION_FALLBACK => "QUIC_STREAM_VERSION_FALLBACK",
        R::QUIC_STREAM_DECOMPRESSION_FAILED => "QUIC_STREAM_DECOMPRESSION_FAILED",
        R::QUIC_STREAM_ENCODER_STREAM_ERROR => "QUIC_STREAM_ENCODER_STREAM_ERROR",
        R::QUIC_STREAM_DECODER_STREAM_ERROR => "QUIC_STREAM_DECODER_STREAM_ERROR",
        R::QUIC_STREAM_UNKNOWN_APPLICATION_ERROR_CODE => {
            "QUIC_STREAM_UNKNOWN_APPLICATION_ERROR_CODE"
        }
        R::QUIC_STREAM_WEBTRANSPORT_SESSION_GONE => "QUIC_STREAM_WEBTRANSPORT_SESSION_GONE",
        R::QUIC_STREAM_WEBTRANSPORT_BUFFERED_STREAMS_LIMIT_EXCEEDED => {
            "QUIC_STREAM_WEBTRANSPORT_BUFFERED_STREAMS_LIMIT_EXCEEDED"
        }
        R::QUIC_APPLICATION_DONE_WITH_STREAM => "QUIC_APPLICATION_DONE_WITH_STREAM",
        R::QUIC_STREAM_LAST_ERROR => "QUIC_STREAM_LAST_ERROR",
        _ => "INVALID_RST_STREAM_ERROR_CODE",
    }
}

/// QuicErrorCodeToString; a peer's code that names nothing reads INVALID_ERROR_CODE.
pub fn quic_error_code_to_string(error: QuicErrorCode) -> &'static str {
    use QuicErrorCode as E;
    match error {
        E::QUIC_NO_ERROR => "QUIC_NO_ERROR",
        E::QUIC_INTERNAL_ERROR => "QUIC_INTERNAL_ERROR",
        E::QUIC_STREAM_DATA_AFTER_TERMINATION => "QUIC_STREAM_DATA_AFTER_TERMINATION",
        E::QUIC_INVALID_PACKET_HEADER => "QUIC_INVALID_PACKET_HEADER",
        E::QUIC_INVALID_FRAME_DATA => "QUIC_INVALID_FRAME_DATA",
        E::QUIC_MISSING_PAYLOAD => "QUIC_MISSING_PAYLOAD",
        E::QUIC_INVALID_FEC_DATA => "QUIC_INVALID_FEC_DATA",
        E::QUIC_INVALID_STREAM_DATA => "QUIC_INVALID_STREAM_DATA",
        E::QUIC_OVERLAPPING_STREAM_DATA => "QUIC_OVERLAPPING_STREAM_DATA",
        E::QUIC_UNENCRYPTED_STREAM_DATA => "QUIC_UNENCRYPTED_STREAM_DATA",
        E::QUIC_INVALID_RST_STREAM_DATA => "QUIC_INVALID_RST_STREAM_DATA",
        E::QUIC_INVALID_CONNECTION_CLOSE_DATA => "QUIC_INVALID_CONNECTION_CLOSE_DATA",
        E::QUIC_INVALID_GOAWAY_DATA => "QUIC_INVALID_GOAWAY_DATA",
        E::QUIC_INVALID_WINDOW_UPDATE_DATA => "QUIC_INVALID_WINDOW_UPDATE_DATA",
        E::QUIC_INVALID_BLOCKED_DATA => "QUIC_INVALID_BLOCKED_DATA",
        E::QUIC_INVALID_STOP_WAITING_DATA => "QUIC_INVALID_STOP_WAITING_DATA",
        E::QUIC_INVALID_PATH_CLOSE_DATA => "QUIC_INVALID_PATH_CLOSE_DATA",
        E::QUIC_INVALID_ACK_DATA => "QUIC_INVALID_ACK_DATA",
        E::QUIC_INVALID_VERSION_NEGOTIATION_PACKET => "QUIC_INVALID_VERSION_NEGOTIATION_PACKET",
        E::QUIC_INVALID_PUBLIC_RST_PACKET => "QUIC_INVALID_PUBLIC_RST_PACKET",
        E::QUIC_DECRYPTION_FAILURE => "QUIC_DECRYPTION_FAILURE",
        E::QUIC_ENCRYPTION_FAILURE => "QUIC_ENCRYPTION_FAILURE",
        E::QUIC_PACKET_TOO_LARGE => "QUIC_PACKET_TOO_LARGE",
        E::QUIC_PEER_GOING_AWAY => "QUIC_PEER_GOING_AWAY",
        E::QUIC_HANDSHAKE_FAILED => "QUIC_HANDSHAKE_FAILED",
        E::QUIC_HANDSHAKE_FAILED_PACKETS_BUFFERED_TOO_LONG => {
            "QUIC_HANDSHAKE_FAILED_PACKETS_BUFFERED_TOO_LONG"
        }
        E::QUIC_HANDSHAKE_FAILED_INVALID_HOSTNAME => "QUIC_HANDSHAKE_FAILED_INVALID_HOSTNAME",
        E::QUIC_HANDSHAKE_FAILED_REJECTING_ALL_CONNECTIONS => {
            "QUIC_HANDSHAKE_FAILED_REJECTING_ALL_CONNECTIONS"
        }
        E::QUIC_HANDSHAKE_FAILED_INVALID_CONNECTION => "QUIC_HANDSHAKE_FAILED_INVALID_CONNECTION",
        E::QUIC_HANDSHAKE_FAILED_SYNTHETIC_CONNECTION_CLOSE => {
            "QUIC_HANDSHAKE_FAILED_SYNTHETIC_CONNECTION_CLOSE"
        }
        E::QUIC_HANDSHAKE_FAILED_CID_COLLISION => "QUIC_HANDSHAKE_FAILED_CID_COLLISION",
        E::QUIC_CRYPTO_TAGS_OUT_OF_ORDER => "QUIC_CRYPTO_TAGS_OUT_OF_ORDER",
        E::QUIC_CRYPTO_TOO_MANY_ENTRIES => "QUIC_CRYPTO_TOO_MANY_ENTRIES",
        E::QUIC_CRYPTO_TOO_MANY_REJECTS => "QUIC_CRYPTO_TOO_MANY_REJECTS",
        E::QUIC_CRYPTO_INVALID_VALUE_LENGTH => "QUIC_CRYPTO_INVALID_VALUE_LENGTH",
        E::QUIC_CRYPTO_MESSAGE_AFTER_HANDSHAKE_COMPLETE => {
            "QUIC_CRYPTO_MESSAGE_AFTER_HANDSHAKE_COMPLETE"
        }
        E::QUIC_CRYPTO_INTERNAL_ERROR => "QUIC_CRYPTO_INTERNAL_ERROR",
        E::QUIC_CRYPTO_VERSION_NOT_SUPPORTED => "QUIC_CRYPTO_VERSION_NOT_SUPPORTED",
        E::QUIC_CRYPTO_NO_SUPPORT => "QUIC_CRYPTO_NO_SUPPORT",
        E::QUIC_INVALID_CRYPTO_MESSAGE_TYPE => "QUIC_INVALID_CRYPTO_MESSAGE_TYPE",
        E::QUIC_INVALID_CRYPTO_MESSAGE_PARAMETER => "QUIC_INVALID_CRYPTO_MESSAGE_PARAMETER",
        E::QUIC_CRYPTO_MESSAGE_PARAMETER_NOT_FOUND => "QUIC_CRYPTO_MESSAGE_PARAMETER_NOT_FOUND",
        E::QUIC_CRYPTO_MESSAGE_PARAMETER_NO_OVERLAP => "QUIC_CRYPTO_MESSAGE_PARAMETER_NO_OVERLAP",
        E::QUIC_CRYPTO_MESSAGE_INDEX_NOT_FOUND => "QUIC_CRYPTO_MESSAGE_INDEX_NOT_FOUND",
        E::QUIC_UNSUPPORTED_PROOF_DEMAND => "QUIC_UNSUPPORTED_PROOF_DEMAND",
        E::QUIC_INVALID_STREAM_ID => "QUIC_INVALID_STREAM_ID",
        E::QUIC_INVALID_PRIORITY => "QUIC_INVALID_PRIORITY",
        E::QUIC_TOO_MANY_OPEN_STREAMS => "QUIC_TOO_MANY_OPEN_STREAMS",
        E::QUIC_PUBLIC_RESET => "QUIC_PUBLIC_RESET",
        E::QUIC_INVALID_VERSION => "QUIC_INVALID_VERSION",
        E::QUIC_PACKET_WRONG_VERSION => "QUIC_PACKET_WRONG_VERSION",
        E::QUIC_INVALID_0RTT_PACKET_NUMBER_OUT_OF_ORDER => {
            "QUIC_INVALID_0RTT_PACKET_NUMBER_OUT_OF_ORDER"
        }
        E::QUIC_INVALID_HEADER_ID => "QUIC_INVALID_HEADER_ID",
        E::QUIC_INVALID_NEGOTIATED_VALUE => "QUIC_INVALID_NEGOTIATED_VALUE",
        E::QUIC_DECOMPRESSION_FAILURE => "QUIC_DECOMPRESSION_FAILURE",
        E::QUIC_NETWORK_IDLE_TIMEOUT => "QUIC_NETWORK_IDLE_TIMEOUT",
        E::QUIC_HANDSHAKE_TIMEOUT => "QUIC_HANDSHAKE_TIMEOUT",
        E::QUIC_ERROR_MIGRATING_ADDRESS => "QUIC_ERROR_MIGRATING_ADDRESS",
        E::QUIC_ERROR_MIGRATING_PORT => "QUIC_ERROR_MIGRATING_PORT",
        E::QUIC_PACKET_WRITE_ERROR => "QUIC_PACKET_WRITE_ERROR",
        E::QUIC_PACKET_READ_ERROR => "QUIC_PACKET_READ_ERROR",
        E::QUIC_EMPTY_STREAM_FRAME_NO_FIN => "QUIC_EMPTY_STREAM_FRAME_NO_FIN",
        E::QUIC_INVALID_HEADERS_STREAM_DATA => "QUIC_INVALID_HEADERS_STREAM_DATA",
        E::QUIC_HEADERS_STREAM_DATA_DECOMPRESS_FAILURE => {
            "QUIC_HEADERS_STREAM_DATA_DECOMPRESS_FAILURE"
        }
        E::QUIC_FLOW_CONTROL_RECEIVED_TOO_MUCH_DATA => "QUIC_FLOW_CONTROL_RECEIVED_TOO_MUCH_DATA",
        E::QUIC_FLOW_CONTROL_SENT_TOO_MUCH_DATA => "QUIC_FLOW_CONTROL_SENT_TOO_MUCH_DATA",
        E::QUIC_FLOW_CONTROL_INVALID_WINDOW => "QUIC_FLOW_CONTROL_INVALID_WINDOW",
        E::QUIC_FLOW_CONTROL_FINAL_SIZE_CHANGED => "QUIC_FLOW_CONTROL_FINAL_SIZE_CHANGED",
        E::QUIC_CONNECTION_IP_POOLED => "QUIC_CONNECTION_IP_POOLED",
        E::QUIC_PROOF_INVALID => "QUIC_PROOF_INVALID",
        E::QUIC_CRYPTO_DUPLICATE_TAG => "QUIC_CRYPTO_DUPLICATE_TAG",
        E::QUIC_CRYPTO_ENCRYPTION_LEVEL_INCORRECT => "QUIC_CRYPTO_ENCRYPTION_LEVEL_INCORRECT",
        E::QUIC_CRYPTO_SERVER_CONFIG_EXPIRED => "QUIC_CRYPTO_SERVER_CONFIG_EXPIRED",
        E::QUIC_INVALID_CHANNEL_ID_SIGNATURE => "QUIC_INVALID_CHANNEL_ID_SIGNATURE",
        E::QUIC_CRYPTO_SYMMETRIC_KEY_SETUP_FAILED => "QUIC_CRYPTO_SYMMETRIC_KEY_SETUP_FAILED",
        E::QUIC_CRYPTO_MESSAGE_WHILE_VALIDATING_CLIENT_HELLO => {
            "QUIC_CRYPTO_MESSAGE_WHILE_VALIDATING_CLIENT_HELLO"
        }
        E::QUIC_CRYPTO_UPDATE_BEFORE_HANDSHAKE_COMPLETE => {
            "QUIC_CRYPTO_UPDATE_BEFORE_HANDSHAKE_COMPLETE"
        }
        E::QUIC_VERSION_NEGOTIATION_MISMATCH => "QUIC_VERSION_NEGOTIATION_MISMATCH",
        E::QUIC_TOO_MANY_OUTSTANDING_SENT_PACKETS => "QUIC_TOO_MANY_OUTSTANDING_SENT_PACKETS",
        E::QUIC_TOO_MANY_OUTSTANDING_RECEIVED_PACKETS => {
            "QUIC_TOO_MANY_OUTSTANDING_RECEIVED_PACKETS"
        }
        E::QUIC_CONNECTION_CANCELLED => "QUIC_CONNECTION_CANCELLED",
        E::QUIC_BAD_PACKET_LOSS_RATE => "QUIC_BAD_PACKET_LOSS_RATE",
        E::QUIC_PUBLIC_RESETS_POST_HANDSHAKE => "QUIC_PUBLIC_RESETS_POST_HANDSHAKE",
        E::QUIC_FAILED_TO_SERIALIZE_PACKET => "QUIC_FAILED_TO_SERIALIZE_PACKET",
        E::QUIC_TOO_MANY_AVAILABLE_STREAMS => "QUIC_TOO_MANY_AVAILABLE_STREAMS",
        E::QUIC_UNENCRYPTED_FEC_DATA => "QUIC_UNENCRYPTED_FEC_DATA",
        E::QUIC_BAD_MULTIPATH_FLAG => "QUIC_BAD_MULTIPATH_FLAG",
        E::QUIC_IP_ADDRESS_CHANGED => "QUIC_IP_ADDRESS_CHANGED",
        E::QUIC_CONNECTION_MIGRATION_NO_MIGRATABLE_STREAMS => {
            "QUIC_CONNECTION_MIGRATION_NO_MIGRATABLE_STREAMS"
        }
        E::QUIC_CONNECTION_MIGRATION_TOO_MANY_CHANGES => {
            "QUIC_CONNECTION_MIGRATION_TOO_MANY_CHANGES"
        }
        E::QUIC_CONNECTION_MIGRATION_NO_NEW_NETWORK => "QUIC_CONNECTION_MIGRATION_NO_NEW_NETWORK",
        E::QUIC_CONNECTION_MIGRATION_NON_MIGRATABLE_STREAM => {
            "QUIC_CONNECTION_MIGRATION_NON_MIGRATABLE_STREAM"
        }
        E::QUIC_TOO_MANY_RTOS => "QUIC_TOO_MANY_RTOS",
        E::QUIC_ATTEMPT_TO_SEND_UNENCRYPTED_STREAM_DATA => {
            "QUIC_ATTEMPT_TO_SEND_UNENCRYPTED_STREAM_DATA"
        }
        E::QUIC_MAYBE_CORRUPTED_MEMORY => "QUIC_MAYBE_CORRUPTED_MEMORY",
        E::QUIC_CRYPTO_CHLO_TOO_LARGE => "QUIC_CRYPTO_CHLO_TOO_LARGE",
        E::QUIC_MULTIPATH_PATH_DOES_NOT_EXIST => "QUIC_MULTIPATH_PATH_DOES_NOT_EXIST",
        E::QUIC_MULTIPATH_PATH_NOT_ACTIVE => "QUIC_MULTIPATH_PATH_NOT_ACTIVE",
        E::QUIC_TOO_MANY_STREAM_DATA_INTERVALS => "QUIC_TOO_MANY_STREAM_DATA_INTERVALS",
        E::QUIC_STREAM_SEQUENCER_INVALID_STATE => "QUIC_STREAM_SEQUENCER_INVALID_STATE",
        E::QUIC_TOO_MANY_SESSIONS_ON_SERVER => "QUIC_TOO_MANY_SESSIONS_ON_SERVER",
        E::QUIC_STREAM_LENGTH_OVERFLOW => "QUIC_STREAM_LENGTH_OVERFLOW",
        E::QUIC_CONNECTION_MIGRATION_DISABLED_BY_CONFIG => {
            "QUIC_CONNECTION_MIGRATION_DISABLED_BY_CONFIG"
        }
        E::QUIC_CONNECTION_MIGRATION_INTERNAL_ERROR => "QUIC_CONNECTION_MIGRATION_INTERNAL_ERROR",
        E::QUIC_INVALID_MAX_DATA_FRAME_DATA => "QUIC_INVALID_MAX_DATA_FRAME_DATA",
        E::QUIC_INVALID_MAX_STREAM_DATA_FRAME_DATA => "QUIC_INVALID_MAX_STREAM_DATA_FRAME_DATA",
        E::QUIC_INVALID_STREAM_BLOCKED_DATA => "QUIC_INVALID_STREAM_BLOCKED_DATA",
        E::QUIC_MAX_STREAMS_DATA => "QUIC_MAX_STREAMS_DATA",
        E::QUIC_STREAMS_BLOCKED_DATA => "QUIC_STREAMS_BLOCKED_DATA",
        E::QUIC_INVALID_NEW_CONNECTION_ID_DATA => "QUIC_INVALID_NEW_CONNECTION_ID_DATA",
        E::QUIC_INVALID_RETIRE_CONNECTION_ID_DATA => "QUIC_INVALID_RETIRE_CONNECTION_ID_DATA",
        E::QUIC_CONNECTION_ID_LIMIT_ERROR => "QUIC_CONNECTION_ID_LIMIT_ERROR",
        E::QUIC_TOO_MANY_CONNECTION_ID_WAITING_TO_RETIRE => {
            "QUIC_TOO_MANY_CONNECTION_ID_WAITING_TO_RETIRE"
        }
        E::QUIC_INVALID_STOP_SENDING_FRAME_DATA => "QUIC_INVALID_STOP_SENDING_FRAME_DATA",
        E::QUIC_INVALID_PATH_CHALLENGE_DATA => "QUIC_INVALID_PATH_CHALLENGE_DATA",
        E::QUIC_INVALID_PATH_RESPONSE_DATA => "QUIC_INVALID_PATH_RESPONSE_DATA",
        E::QUIC_CONNECTION_MIGRATION_HANDSHAKE_UNCONFIRMED => {
            "QUIC_CONNECTION_MIGRATION_HANDSHAKE_UNCONFIRMED"
        }
        E::QUIC_PEER_PORT_CHANGE_HANDSHAKE_UNCONFIRMED => {
            "QUIC_PEER_PORT_CHANGE_HANDSHAKE_UNCONFIRMED"
        }
        E::QUIC_INVALID_DATAGRAM_DATA => "QUIC_INVALID_DATAGRAM_DATA",
        E::IETF_QUIC_PROTOCOL_VIOLATION => "IETF_QUIC_PROTOCOL_VIOLATION",
        E::QUIC_INVALID_NEW_TOKEN => "QUIC_INVALID_NEW_TOKEN",
        E::QUIC_DATA_RECEIVED_ON_WRITE_UNIDIRECTIONAL_STREAM => {
            "QUIC_DATA_RECEIVED_ON_WRITE_UNIDIRECTIONAL_STREAM"
        }
        E::QUIC_TRY_TO_WRITE_DATA_ON_READ_UNIDIRECTIONAL_STREAM => {
            "QUIC_TRY_TO_WRITE_DATA_ON_READ_UNIDIRECTIONAL_STREAM"
        }
        E::QUIC_STREAMS_BLOCKED_ERROR => "QUIC_STREAMS_BLOCKED_ERROR",
        E::QUIC_MAX_STREAMS_ERROR => "QUIC_MAX_STREAMS_ERROR",
        E::QUIC_HTTP_DECODER_ERROR => "QUIC_HTTP_DECODER_ERROR",
        E::QUIC_STALE_CONNECTION_CANCELLED => "QUIC_STALE_CONNECTION_CANCELLED",
        E::QUIC_IETF_GQUIC_ERROR_MISSING => "QUIC_IETF_GQUIC_ERROR_MISSING",
        E::QUIC_WINDOW_UPDATE_RECEIVED_ON_READ_UNIDIRECTIONAL_STREAM => {
            "QUIC_WINDOW_UPDATE_RECEIVED_ON_READ_UNIDIRECTIONAL_STREAM"
        }
        E::QUIC_TOO_MANY_BUFFERED_CONTROL_FRAMES => "QUIC_TOO_MANY_BUFFERED_CONTROL_FRAMES",
        E::QUIC_TRANSPORT_INVALID_CLIENT_INDICATION => "QUIC_TRANSPORT_INVALID_CLIENT_INDICATION",
        E::QUIC_QPACK_DECOMPRESSION_FAILED => "QUIC_QPACK_DECOMPRESSION_FAILED",
        E::QUIC_QPACK_ENCODER_STREAM_ERROR => "QUIC_QPACK_ENCODER_STREAM_ERROR",
        E::QUIC_QPACK_DECODER_STREAM_ERROR => "QUIC_QPACK_DECODER_STREAM_ERROR",
        E::QUIC_QPACK_ENCODER_STREAM_INTEGER_TOO_LARGE => {
            "QUIC_QPACK_ENCODER_STREAM_INTEGER_TOO_LARGE"
        }
        E::QUIC_QPACK_ENCODER_STREAM_STRING_LITERAL_TOO_LONG => {
            "QUIC_QPACK_ENCODER_STREAM_STRING_LITERAL_TOO_LONG"
        }
        E::QUIC_QPACK_ENCODER_STREAM_HUFFMAN_ENCODING_ERROR => {
            "QUIC_QPACK_ENCODER_STREAM_HUFFMAN_ENCODING_ERROR"
        }
        E::QUIC_QPACK_ENCODER_STREAM_INVALID_STATIC_ENTRY => {
            "QUIC_QPACK_ENCODER_STREAM_INVALID_STATIC_ENTRY"
        }
        E::QUIC_QPACK_ENCODER_STREAM_ERROR_INSERTING_STATIC => {
            "QUIC_QPACK_ENCODER_STREAM_ERROR_INSERTING_STATIC"
        }
        E::QUIC_QPACK_ENCODER_STREAM_INSERTION_INVALID_RELATIVE_INDEX => {
            "QUIC_QPACK_ENCODER_STREAM_INSERTION_INVALID_RELATIVE_INDEX"
        }
        E::QUIC_QPACK_ENCODER_STREAM_INSERTION_DYNAMIC_ENTRY_NOT_FOUND => {
            "QUIC_QPACK_ENCODER_STREAM_INSERTION_DYNAMIC_ENTRY_NOT_FOUND"
        }
        E::QUIC_QPACK_ENCODER_STREAM_ERROR_INSERTING_DYNAMIC => {
            "QUIC_QPACK_ENCODER_STREAM_ERROR_INSERTING_DYNAMIC"
        }
        E::QUIC_QPACK_ENCODER_STREAM_ERROR_INSERTING_LITERAL => {
            "QUIC_QPACK_ENCODER_STREAM_ERROR_INSERTING_LITERAL"
        }
        E::QUIC_QPACK_ENCODER_STREAM_DUPLICATE_INVALID_RELATIVE_INDEX => {
            "QUIC_QPACK_ENCODER_STREAM_DUPLICATE_INVALID_RELATIVE_INDEX"
        }
        E::QUIC_QPACK_ENCODER_STREAM_DUPLICATE_DYNAMIC_ENTRY_NOT_FOUND => {
            "QUIC_QPACK_ENCODER_STREAM_DUPLICATE_DYNAMIC_ENTRY_NOT_FOUND"
        }
        E::QUIC_QPACK_ENCODER_STREAM_SET_DYNAMIC_TABLE_CAPACITY => {
            "QUIC_QPACK_ENCODER_STREAM_SET_DYNAMIC_TABLE_CAPACITY"
        }
        E::QUIC_QPACK_DECODER_STREAM_INTEGER_TOO_LARGE => {
            "QUIC_QPACK_DECODER_STREAM_INTEGER_TOO_LARGE"
        }
        E::QUIC_QPACK_DECODER_STREAM_INVALID_ZERO_INCREMENT => {
            "QUIC_QPACK_DECODER_STREAM_INVALID_ZERO_INCREMENT"
        }
        E::QUIC_QPACK_DECODER_STREAM_INCREMENT_OVERFLOW => {
            "QUIC_QPACK_DECODER_STREAM_INCREMENT_OVERFLOW"
        }
        E::QUIC_QPACK_DECODER_STREAM_IMPOSSIBLE_INSERT_COUNT => {
            "QUIC_QPACK_DECODER_STREAM_IMPOSSIBLE_INSERT_COUNT"
        }
        E::QUIC_QPACK_DECODER_STREAM_INCORRECT_ACKNOWLEDGEMENT => {
            "QUIC_QPACK_DECODER_STREAM_INCORRECT_ACKNOWLEDGEMENT"
        }
        E::QUIC_STREAM_DATA_BEYOND_CLOSE_OFFSET => "QUIC_STREAM_DATA_BEYOND_CLOSE_OFFSET",
        E::QUIC_STREAM_MULTIPLE_OFFSET => "QUIC_STREAM_MULTIPLE_OFFSET",
        E::QUIC_HTTP_FRAME_TOO_LARGE => "QUIC_HTTP_FRAME_TOO_LARGE",
        E::QUIC_HTTP_FRAME_ERROR => "QUIC_HTTP_FRAME_ERROR",
        E::QUIC_HTTP_FRAME_UNEXPECTED_ON_SPDY_STREAM => "QUIC_HTTP_FRAME_UNEXPECTED_ON_SPDY_STREAM",
        E::QUIC_HTTP_FRAME_UNEXPECTED_ON_CONTROL_STREAM => {
            "QUIC_HTTP_FRAME_UNEXPECTED_ON_CONTROL_STREAM"
        }
        E::QUIC_HTTP_INVALID_FRAME_SEQUENCE_ON_SPDY_STREAM => {
            "QUIC_HTTP_INVALID_FRAME_SEQUENCE_ON_SPDY_STREAM"
        }
        E::QUIC_HTTP_INVALID_FRAME_SEQUENCE_ON_CONTROL_STREAM => {
            "QUIC_HTTP_INVALID_FRAME_SEQUENCE_ON_CONTROL_STREAM"
        }
        E::QUIC_HTTP_DUPLICATE_UNIDIRECTIONAL_STREAM => "QUIC_HTTP_DUPLICATE_UNIDIRECTIONAL_STREAM",
        E::QUIC_HTTP_SERVER_INITIATED_BIDIRECTIONAL_STREAM => {
            "QUIC_HTTP_SERVER_INITIATED_BIDIRECTIONAL_STREAM"
        }
        E::QUIC_HTTP_STREAM_WRONG_DIRECTION => "QUIC_HTTP_STREAM_WRONG_DIRECTION",
        E::QUIC_HTTP_CLOSED_CRITICAL_STREAM => "QUIC_HTTP_CLOSED_CRITICAL_STREAM",
        E::QUIC_HTTP_MISSING_SETTINGS_FRAME => "QUIC_HTTP_MISSING_SETTINGS_FRAME",
        E::QUIC_HTTP_DUPLICATE_SETTING_IDENTIFIER => "QUIC_HTTP_DUPLICATE_SETTING_IDENTIFIER",
        E::QUIC_HTTP_INVALID_MAX_PUSH_ID => "QUIC_HTTP_INVALID_MAX_PUSH_ID",
        E::QUIC_HTTP_STREAM_LIMIT_TOO_LOW => "QUIC_HTTP_STREAM_LIMIT_TOO_LOW",
        E::QUIC_HTTP_ZERO_RTT_RESUMPTION_SETTINGS_MISMATCH => {
            "QUIC_HTTP_ZERO_RTT_RESUMPTION_SETTINGS_MISMATCH"
        }
        E::QUIC_HTTP_ZERO_RTT_REJECTION_SETTINGS_MISMATCH => {
            "QUIC_HTTP_ZERO_RTT_REJECTION_SETTINGS_MISMATCH"
        }
        E::QUIC_HTTP_GOAWAY_INVALID_STREAM_ID => "QUIC_HTTP_GOAWAY_INVALID_STREAM_ID",
        E::QUIC_HTTP_GOAWAY_ID_LARGER_THAN_PREVIOUS => "QUIC_HTTP_GOAWAY_ID_LARGER_THAN_PREVIOUS",
        E::QUIC_HTTP_RECEIVE_SPDY_SETTING => "QUIC_HTTP_RECEIVE_SPDY_SETTING",
        E::QUIC_HTTP_RECEIVE_SPDY_FRAME => "QUIC_HTTP_RECEIVE_SPDY_FRAME",
        E::QUIC_HTTP_RECEIVE_SERVER_PUSH => "QUIC_HTTP_RECEIVE_SERVER_PUSH",
        E::QUIC_HTTP_INVALID_SETTING_VALUE => "QUIC_HTTP_INVALID_SETTING_VALUE",
        E::QUIC_HPACK_INDEX_VARINT_ERROR => "QUIC_HPACK_INDEX_VARINT_ERROR",
        E::QUIC_HPACK_NAME_LENGTH_VARINT_ERROR => "QUIC_HPACK_NAME_LENGTH_VARINT_ERROR",
        E::QUIC_HPACK_VALUE_LENGTH_VARINT_ERROR => "QUIC_HPACK_VALUE_LENGTH_VARINT_ERROR",
        E::QUIC_HPACK_NAME_TOO_LONG => "QUIC_HPACK_NAME_TOO_LONG",
        E::QUIC_HPACK_VALUE_TOO_LONG => "QUIC_HPACK_VALUE_TOO_LONG",
        E::QUIC_HPACK_NAME_HUFFMAN_ERROR => "QUIC_HPACK_NAME_HUFFMAN_ERROR",
        E::QUIC_HPACK_VALUE_HUFFMAN_ERROR => "QUIC_HPACK_VALUE_HUFFMAN_ERROR",
        E::QUIC_HPACK_MISSING_DYNAMIC_TABLE_SIZE_UPDATE => {
            "QUIC_HPACK_MISSING_DYNAMIC_TABLE_SIZE_UPDATE"
        }
        E::QUIC_HPACK_INVALID_INDEX => "QUIC_HPACK_INVALID_INDEX",
        E::QUIC_HPACK_INVALID_NAME_INDEX => "QUIC_HPACK_INVALID_NAME_INDEX",
        E::QUIC_HPACK_DYNAMIC_TABLE_SIZE_UPDATE_NOT_ALLOWED => {
            "QUIC_HPACK_DYNAMIC_TABLE_SIZE_UPDATE_NOT_ALLOWED"
        }
        E::QUIC_HPACK_INITIAL_TABLE_SIZE_UPDATE_IS_ABOVE_LOW_WATER_MARK => {
            "QUIC_HPACK_INITIAL_TABLE_SIZE_UPDATE_IS_ABOVE_LOW_WATER_MARK"
        }
        E::QUIC_HPACK_TABLE_SIZE_UPDATE_IS_ABOVE_ACKNOWLEDGED_SETTING => {
            "QUIC_HPACK_TABLE_SIZE_UPDATE_IS_ABOVE_ACKNOWLEDGED_SETTING"
        }
        E::QUIC_HPACK_TRUNCATED_BLOCK => "QUIC_HPACK_TRUNCATED_BLOCK",
        E::QUIC_HPACK_FRAGMENT_TOO_LONG => "QUIC_HPACK_FRAGMENT_TOO_LONG",
        E::QUIC_HPACK_COMPRESSED_HEADER_SIZE_EXCEEDS_LIMIT => {
            "QUIC_HPACK_COMPRESSED_HEADER_SIZE_EXCEEDS_LIMIT"
        }
        E::QUIC_ZERO_RTT_UNRETRANSMITTABLE => "QUIC_ZERO_RTT_UNRETRANSMITTABLE",
        E::QUIC_ZERO_RTT_REJECTION_LIMIT_REDUCED => "QUIC_ZERO_RTT_REJECTION_LIMIT_REDUCED",
        E::QUIC_ZERO_RTT_RESUMPTION_LIMIT_REDUCED => "QUIC_ZERO_RTT_RESUMPTION_LIMIT_REDUCED",
        E::QUIC_SILENT_IDLE_TIMEOUT => "QUIC_SILENT_IDLE_TIMEOUT",
        E::QUIC_CLIENT_REQUEST_IDLE_TIMEOUT => "QUIC_CLIENT_REQUEST_IDLE_TIMEOUT",
        E::QUIC_MISSING_WRITE_KEYS => "QUIC_MISSING_WRITE_KEYS",
        E::QUIC_KEY_UPDATE_ERROR => "QUIC_KEY_UPDATE_ERROR",
        E::QUIC_AEAD_LIMIT_REACHED => "QUIC_AEAD_LIMIT_REACHED",
        E::QUIC_MAX_AGE_TIMEOUT => "QUIC_MAX_AGE_TIMEOUT",
        E::QUIC_INVALID_PRIORITY_UPDATE => "QUIC_INVALID_PRIORITY_UPDATE",
        E::QUIC_TLS_BAD_CERTIFICATE => "QUIC_TLS_BAD_CERTIFICATE",
        E::QUIC_TLS_UNSUPPORTED_CERTIFICATE => "QUIC_TLS_UNSUPPORTED_CERTIFICATE",
        E::QUIC_TLS_CERTIFICATE_REVOKED => "QUIC_TLS_CERTIFICATE_REVOKED",
        E::QUIC_TLS_CERTIFICATE_EXPIRED => "QUIC_TLS_CERTIFICATE_EXPIRED",
        E::QUIC_TLS_CERTIFICATE_UNKNOWN => "QUIC_TLS_CERTIFICATE_UNKNOWN",
        E::QUIC_TLS_INTERNAL_ERROR => "QUIC_TLS_INTERNAL_ERROR",
        E::QUIC_TLS_UNRECOGNIZED_NAME => "QUIC_TLS_UNRECOGNIZED_NAME",
        E::QUIC_TLS_CERTIFICATE_REQUIRED => "QUIC_TLS_CERTIFICATE_REQUIRED",
        E::QUIC_INVALID_CHARACTER_IN_FIELD_VALUE => "QUIC_INVALID_CHARACTER_IN_FIELD_VALUE",
        E::QUIC_TLS_UNEXPECTED_KEYING_MATERIAL_EXPORT_LABEL => {
            "QUIC_TLS_UNEXPECTED_KEYING_MATERIAL_EXPORT_LABEL"
        }
        E::QUIC_TLS_KEYING_MATERIAL_EXPORTS_MISMATCH => "QUIC_TLS_KEYING_MATERIAL_EXPORTS_MISMATCH",
        E::QUIC_TLS_KEYING_MATERIAL_EXPORT_NOT_AVAILABLE => {
            "QUIC_TLS_KEYING_MATERIAL_EXPORT_NOT_AVAILABLE"
        }
        E::QUIC_UNEXPECTED_DATA_BEFORE_ENCRYPTION_ESTABLISHED => {
            "QUIC_UNEXPECTED_DATA_BEFORE_ENCRYPTION_ESTABLISHED"
        }
        E::QUIC_SERVER_UNHEALTHY => "QUIC_SERVER_UNHEALTHY",
        E::QUIC_CLIENT_LOST_NETWORK_ACCESS => "QUIC_CLIENT_LOST_NETWORK_ACCESS",
        E::QUIC_LAST_ERROR => "QUIC_LAST_ERROR",
        _ => "INVALID_ERROR_CODE",
    }
}

/// RFC 9000 §20.1 Transport Error Codes, and the CRYPTO_ERROR range that carries a TLS alert.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct QuicIetfTransportErrorCodes(pub u64);

impl QuicIetfTransportErrorCodes {
    pub const NO_IETF_QUIC_ERROR: Self = Self(0x0);
    pub const INTERNAL_ERROR: Self = Self(0x1);
    pub const SERVER_BUSY_ERROR: Self = Self(0x2);
    pub const FLOW_CONTROL_ERROR: Self = Self(0x3);
    pub const STREAM_LIMIT_ERROR: Self = Self(0x4);
    pub const STREAM_STATE_ERROR: Self = Self(0x5);
    pub const FINAL_SIZE_ERROR: Self = Self(0x6);
    pub const FRAME_ENCODING_ERROR: Self = Self(0x7);
    pub const TRANSPORT_PARAMETER_ERROR: Self = Self(0x8);
    pub const CONNECTION_ID_LIMIT_ERROR: Self = Self(0x9);
    pub const PROTOCOL_VIOLATION: Self = Self(0xA);
    pub const INVALID_TOKEN: Self = Self(0xB);
    pub const CRYPTO_BUFFER_EXCEEDED: Self = Self(0xD);
    pub const KEY_UPDATE_ERROR: Self = Self(0xE);
    pub const AEAD_LIMIT_REACHED: Self = Self(0xF);
    pub const CRYPTO_ERROR_FIRST: Self = Self(0x100);
    pub const CRYPTO_ERROR_LAST: Self = Self(0x1FF);
}

/// QuicIetfTransportErrorCodeString: a CRYPTO_ERROR names its alert.
pub fn quic_ietf_transport_error_code_string(c: QuicIetfTransportErrorCodes) -> String {
    type C = QuicIetfTransportErrorCodes;
    if c >= C::CRYPTO_ERROR_FIRST && c <= C::CRYPTO_ERROR_LAST {
        let tls_error = (c.0 - C::CRYPTO_ERROR_FIRST.0) as i32;
        let tls_error_description = ssl_alert_desc_string_long(tls_error);
        if tls_error_description != "unknown" {
            return format!("CRYPTO_ERROR({tls_error_description})");
        }
        return format!("CRYPTO_ERROR(unknown({tls_error}))");
    }
    let name = match c {
        C::NO_IETF_QUIC_ERROR => "NO_IETF_QUIC_ERROR",
        C::INTERNAL_ERROR => "INTERNAL_ERROR",
        C::SERVER_BUSY_ERROR => "SERVER_BUSY_ERROR",
        C::FLOW_CONTROL_ERROR => "FLOW_CONTROL_ERROR",
        C::STREAM_LIMIT_ERROR => "STREAM_LIMIT_ERROR",
        C::STREAM_STATE_ERROR => "STREAM_STATE_ERROR",
        C::FINAL_SIZE_ERROR => "FINAL_SIZE_ERROR",
        C::FRAME_ENCODING_ERROR => "FRAME_ENCODING_ERROR",
        C::TRANSPORT_PARAMETER_ERROR => "TRANSPORT_PARAMETER_ERROR",
        C::CONNECTION_ID_LIMIT_ERROR => "CONNECTION_ID_LIMIT_ERROR",
        C::PROTOCOL_VIOLATION => "PROTOCOL_VIOLATION",
        C::INVALID_TOKEN => "INVALID_TOKEN",
        C::CRYPTO_BUFFER_EXCEEDED => "CRYPTO_BUFFER_EXCEEDED",
        C::KEY_UPDATE_ERROR => "KEY_UPDATE_ERROR",
        C::AEAD_LIMIT_REACHED => "AEAD_LIMIT_REACHED",
        _ => return format!("Unknown({})", c.0),
    };
    name.to_string()
}

impl fmt::Display for QuicIetfTransportErrorCodes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&quic_ietf_transport_error_code_string(*self))
    }
}

/// A CONNECTION_CLOSE frame's code: a transport error code when is_transport_close, else an application one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct QuicErrorCodeToIetfMapping {
    pub is_transport_close: bool,
    pub error_code: u64,
}

/// QuicErrorCodeToTransportErrorCode: the IETF code a CONNECTION_CLOSE carries for an internal code. Only this
/// endpoint's own codes are mapped, every one of which is named.
pub fn quic_error_code_to_transport_error_code(error: QuicErrorCode) -> QuicErrorCodeToIetfMapping {
    use QuicErrorCode as E;
    use QuicHttp3ErrorCode as H;
    use QuicHttpQpackErrorCode as Q;
    use QuicIetfTransportErrorCodes as T;
    let (is_transport_close, error_code) = match error {
        E::QUIC_NO_ERROR => (true, T::NO_IETF_QUIC_ERROR.0),
        E::QUIC_INTERNAL_ERROR => (true, T::INTERNAL_ERROR.0),
        E::QUIC_STREAM_DATA_AFTER_TERMINATION => (true, T::INTERNAL_ERROR.0),
        E::QUIC_INVALID_PACKET_HEADER => (true, T::FRAME_ENCODING_ERROR.0),
        E::QUIC_INVALID_FRAME_DATA => (true, T::FRAME_ENCODING_ERROR.0),
        E::QUIC_MISSING_PAYLOAD => (true, T::FRAME_ENCODING_ERROR.0),
        E::QUIC_INVALID_FEC_DATA => (true, T::INTERNAL_ERROR.0),
        E::QUIC_INVALID_STREAM_DATA => (true, T::FRAME_ENCODING_ERROR.0),
        E::QUIC_OVERLAPPING_STREAM_DATA => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_UNENCRYPTED_STREAM_DATA => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_ATTEMPT_TO_SEND_UNENCRYPTED_STREAM_DATA => (true, T::INTERNAL_ERROR.0),
        E::QUIC_MAYBE_CORRUPTED_MEMORY => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_UNENCRYPTED_FEC_DATA => (true, T::INTERNAL_ERROR.0),
        E::QUIC_INVALID_RST_STREAM_DATA => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_INVALID_CONNECTION_CLOSE_DATA => (true, T::FRAME_ENCODING_ERROR.0),
        E::QUIC_INVALID_GOAWAY_DATA => (true, T::FRAME_ENCODING_ERROR.0),
        E::QUIC_INVALID_WINDOW_UPDATE_DATA => (true, T::FRAME_ENCODING_ERROR.0),
        E::QUIC_INVALID_BLOCKED_DATA => (true, T::FRAME_ENCODING_ERROR.0),
        E::QUIC_INVALID_STOP_WAITING_DATA => (true, T::FRAME_ENCODING_ERROR.0),
        E::QUIC_INVALID_PATH_CLOSE_DATA => (true, T::INTERNAL_ERROR.0),
        E::QUIC_INVALID_ACK_DATA => (true, T::FRAME_ENCODING_ERROR.0),
        E::QUIC_INVALID_DATAGRAM_DATA => (true, T::FRAME_ENCODING_ERROR.0),
        E::QUIC_INVALID_VERSION_NEGOTIATION_PACKET => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_INVALID_PUBLIC_RST_PACKET => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_DECRYPTION_FAILURE => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_ENCRYPTION_FAILURE => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_PACKET_TOO_LARGE => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_PEER_GOING_AWAY => (true, T::INTERNAL_ERROR.0),
        E::QUIC_INVALID_STREAM_ID => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_INVALID_PRIORITY => (true, T::INTERNAL_ERROR.0),
        E::QUIC_TOO_MANY_OPEN_STREAMS => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_TOO_MANY_AVAILABLE_STREAMS => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_PUBLIC_RESET => (true, T::INTERNAL_ERROR.0),
        E::QUIC_INVALID_VERSION => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_PACKET_WRONG_VERSION => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_INVALID_0RTT_PACKET_NUMBER_OUT_OF_ORDER => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_INVALID_HEADER_ID => (true, T::INTERNAL_ERROR.0),
        E::QUIC_INVALID_NEGOTIATED_VALUE => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_DECOMPRESSION_FAILURE => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_NETWORK_IDLE_TIMEOUT => (true, T::NO_IETF_QUIC_ERROR.0),
        E::QUIC_SILENT_IDLE_TIMEOUT => (true, T::NO_IETF_QUIC_ERROR.0),
        E::QUIC_CLIENT_REQUEST_IDLE_TIMEOUT => (true, T::NO_IETF_QUIC_ERROR.0),
        E::QUIC_HANDSHAKE_TIMEOUT => (true, T::NO_IETF_QUIC_ERROR.0),
        E::QUIC_ERROR_MIGRATING_ADDRESS => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_ERROR_MIGRATING_PORT => (true, T::INTERNAL_ERROR.0),
        E::QUIC_PACKET_WRITE_ERROR => (true, T::INTERNAL_ERROR.0),
        E::QUIC_PACKET_READ_ERROR => (true, T::INTERNAL_ERROR.0),
        E::QUIC_EMPTY_STREAM_FRAME_NO_FIN => (true, T::FRAME_ENCODING_ERROR.0),
        E::QUIC_INVALID_HEADERS_STREAM_DATA => (true, T::INTERNAL_ERROR.0),
        E::QUIC_HEADERS_STREAM_DATA_DECOMPRESS_FAILURE => (true, T::INTERNAL_ERROR.0),
        E::QUIC_FLOW_CONTROL_RECEIVED_TOO_MUCH_DATA => (true, T::FLOW_CONTROL_ERROR.0),
        E::QUIC_FLOW_CONTROL_SENT_TOO_MUCH_DATA => (true, T::INTERNAL_ERROR.0),
        E::QUIC_FLOW_CONTROL_INVALID_WINDOW => (true, T::FLOW_CONTROL_ERROR.0),
        E::QUIC_FLOW_CONTROL_FINAL_SIZE_CHANGED => (true, T::FINAL_SIZE_ERROR.0),
        E::QUIC_CONNECTION_IP_POOLED => (true, T::INTERNAL_ERROR.0),
        E::QUIC_TOO_MANY_OUTSTANDING_SENT_PACKETS => (true, T::INTERNAL_ERROR.0),
        E::QUIC_TOO_MANY_OUTSTANDING_RECEIVED_PACKETS => (true, T::INTERNAL_ERROR.0),
        E::QUIC_CONNECTION_CANCELLED => (true, T::NO_IETF_QUIC_ERROR.0),
        E::QUIC_BAD_PACKET_LOSS_RATE => (true, T::INTERNAL_ERROR.0),
        E::QUIC_PUBLIC_RESETS_POST_HANDSHAKE => (true, T::INTERNAL_ERROR.0),
        E::QUIC_FAILED_TO_SERIALIZE_PACKET => (true, T::INTERNAL_ERROR.0),
        E::QUIC_TOO_MANY_RTOS => (true, T::NO_IETF_QUIC_ERROR.0),
        E::QUIC_HANDSHAKE_FAILED => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_CRYPTO_TAGS_OUT_OF_ORDER => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_CRYPTO_TOO_MANY_ENTRIES => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_CRYPTO_INVALID_VALUE_LENGTH => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_CRYPTO_MESSAGE_AFTER_HANDSHAKE_COMPLETE => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_INVALID_CRYPTO_MESSAGE_TYPE => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_INVALID_CRYPTO_MESSAGE_PARAMETER => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_INVALID_CHANNEL_ID_SIGNATURE => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_CRYPTO_MESSAGE_PARAMETER_NOT_FOUND => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_CRYPTO_MESSAGE_PARAMETER_NO_OVERLAP => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_CRYPTO_MESSAGE_INDEX_NOT_FOUND => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_UNSUPPORTED_PROOF_DEMAND => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_CRYPTO_INTERNAL_ERROR => (true, T::INTERNAL_ERROR.0),
        E::QUIC_CRYPTO_VERSION_NOT_SUPPORTED => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_CRYPTO_NO_SUPPORT => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_CRYPTO_TOO_MANY_REJECTS => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_PROOF_INVALID => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_CRYPTO_DUPLICATE_TAG => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_CRYPTO_ENCRYPTION_LEVEL_INCORRECT => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_CRYPTO_SERVER_CONFIG_EXPIRED => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_CRYPTO_SYMMETRIC_KEY_SETUP_FAILED => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_CRYPTO_MESSAGE_WHILE_VALIDATING_CLIENT_HELLO => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_CRYPTO_UPDATE_BEFORE_HANDSHAKE_COMPLETE => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_CRYPTO_CHLO_TOO_LARGE => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_VERSION_NEGOTIATION_MISMATCH => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_BAD_MULTIPATH_FLAG => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_MULTIPATH_PATH_DOES_NOT_EXIST => (true, T::INTERNAL_ERROR.0),
        E::QUIC_MULTIPATH_PATH_NOT_ACTIVE => (true, T::INTERNAL_ERROR.0),
        E::QUIC_IP_ADDRESS_CHANGED => (true, T::INTERNAL_ERROR.0),
        E::QUIC_CONNECTION_MIGRATION_NO_MIGRATABLE_STREAMS => (true, T::INTERNAL_ERROR.0),
        E::QUIC_CONNECTION_MIGRATION_TOO_MANY_CHANGES => (true, T::INTERNAL_ERROR.0),
        E::QUIC_CONNECTION_MIGRATION_NO_NEW_NETWORK => (true, T::INTERNAL_ERROR.0),
        E::QUIC_CONNECTION_MIGRATION_NON_MIGRATABLE_STREAM => (true, T::INTERNAL_ERROR.0),
        E::QUIC_CONNECTION_MIGRATION_DISABLED_BY_CONFIG => (true, T::INTERNAL_ERROR.0),
        E::QUIC_CONNECTION_MIGRATION_INTERNAL_ERROR => (true, T::INTERNAL_ERROR.0),
        E::QUIC_CONNECTION_MIGRATION_HANDSHAKE_UNCONFIRMED => (true, T::INTERNAL_ERROR.0),
        E::QUIC_PEER_PORT_CHANGE_HANDSHAKE_UNCONFIRMED => (true, T::INTERNAL_ERROR.0),
        E::QUIC_TOO_MANY_STREAM_DATA_INTERVALS => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_STREAM_SEQUENCER_INVALID_STATE => (true, T::INTERNAL_ERROR.0),
        E::QUIC_TOO_MANY_SESSIONS_ON_SERVER => (true, T::INTERNAL_ERROR.0),
        E::QUIC_STREAM_LENGTH_OVERFLOW => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_INVALID_MAX_DATA_FRAME_DATA => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_INVALID_MAX_STREAM_DATA_FRAME_DATA => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_MAX_STREAMS_DATA => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_STREAMS_BLOCKED_DATA => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_INVALID_STREAM_BLOCKED_DATA => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_INVALID_NEW_CONNECTION_ID_DATA => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_INVALID_STOP_SENDING_FRAME_DATA => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_INVALID_PATH_CHALLENGE_DATA => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_INVALID_PATH_RESPONSE_DATA => (true, T::PROTOCOL_VIOLATION.0),
        E::IETF_QUIC_PROTOCOL_VIOLATION => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_INVALID_NEW_TOKEN => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_DATA_RECEIVED_ON_WRITE_UNIDIRECTIONAL_STREAM => (true, T::STREAM_STATE_ERROR.0),
        E::QUIC_TRY_TO_WRITE_DATA_ON_READ_UNIDIRECTIONAL_STREAM => (true, T::INTERNAL_ERROR.0),
        E::QUIC_INVALID_RETIRE_CONNECTION_ID_DATA => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_STREAMS_BLOCKED_ERROR => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_MAX_STREAMS_ERROR => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_HTTP_DECODER_ERROR => (true, T::INTERNAL_ERROR.0),
        E::QUIC_STALE_CONNECTION_CANCELLED => (true, T::INTERNAL_ERROR.0),
        E::QUIC_IETF_GQUIC_ERROR_MISSING => (true, T::INTERNAL_ERROR.0),
        E::QUIC_WINDOW_UPDATE_RECEIVED_ON_READ_UNIDIRECTIONAL_STREAM => {
            (true, T::PROTOCOL_VIOLATION.0)
        }
        E::QUIC_TOO_MANY_BUFFERED_CONTROL_FRAMES => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_TRANSPORT_INVALID_CLIENT_INDICATION => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_QPACK_DECOMPRESSION_FAILED => (false, Q::DECOMPRESSION_FAILED as u64),
        E::QUIC_QPACK_ENCODER_STREAM_ERROR => (false, Q::ENCODER_STREAM_ERROR as u64),
        E::QUIC_QPACK_DECODER_STREAM_ERROR => (false, Q::DECODER_STREAM_ERROR as u64),
        E::QUIC_QPACK_ENCODER_STREAM_INTEGER_TOO_LARGE => (false, Q::ENCODER_STREAM_ERROR as u64),
        E::QUIC_QPACK_ENCODER_STREAM_STRING_LITERAL_TOO_LONG => {
            (false, Q::ENCODER_STREAM_ERROR as u64)
        }
        E::QUIC_QPACK_ENCODER_STREAM_HUFFMAN_ENCODING_ERROR => {
            (false, Q::ENCODER_STREAM_ERROR as u64)
        }
        E::QUIC_QPACK_ENCODER_STREAM_INVALID_STATIC_ENTRY => {
            (false, Q::ENCODER_STREAM_ERROR as u64)
        }
        E::QUIC_QPACK_ENCODER_STREAM_ERROR_INSERTING_STATIC => {
            (false, Q::ENCODER_STREAM_ERROR as u64)
        }
        E::QUIC_QPACK_ENCODER_STREAM_INSERTION_INVALID_RELATIVE_INDEX => {
            (false, Q::ENCODER_STREAM_ERROR as u64)
        }
        E::QUIC_QPACK_ENCODER_STREAM_INSERTION_DYNAMIC_ENTRY_NOT_FOUND => {
            (false, Q::ENCODER_STREAM_ERROR as u64)
        }
        E::QUIC_QPACK_ENCODER_STREAM_ERROR_INSERTING_DYNAMIC => {
            (false, Q::ENCODER_STREAM_ERROR as u64)
        }
        E::QUIC_QPACK_ENCODER_STREAM_ERROR_INSERTING_LITERAL => {
            (false, Q::ENCODER_STREAM_ERROR as u64)
        }
        E::QUIC_QPACK_ENCODER_STREAM_DUPLICATE_INVALID_RELATIVE_INDEX => {
            (false, Q::ENCODER_STREAM_ERROR as u64)
        }
        E::QUIC_QPACK_ENCODER_STREAM_DUPLICATE_DYNAMIC_ENTRY_NOT_FOUND => {
            (false, Q::ENCODER_STREAM_ERROR as u64)
        }
        E::QUIC_QPACK_ENCODER_STREAM_SET_DYNAMIC_TABLE_CAPACITY => {
            (false, Q::ENCODER_STREAM_ERROR as u64)
        }
        E::QUIC_QPACK_DECODER_STREAM_INTEGER_TOO_LARGE => (false, Q::DECODER_STREAM_ERROR as u64),
        E::QUIC_QPACK_DECODER_STREAM_INVALID_ZERO_INCREMENT => {
            (false, Q::DECODER_STREAM_ERROR as u64)
        }
        E::QUIC_QPACK_DECODER_STREAM_INCREMENT_OVERFLOW => (false, Q::DECODER_STREAM_ERROR as u64),
        E::QUIC_QPACK_DECODER_STREAM_IMPOSSIBLE_INSERT_COUNT => {
            (false, Q::DECODER_STREAM_ERROR as u64)
        }
        E::QUIC_QPACK_DECODER_STREAM_INCORRECT_ACKNOWLEDGEMENT => {
            (false, Q::DECODER_STREAM_ERROR as u64)
        }
        E::QUIC_STREAM_DATA_BEYOND_CLOSE_OFFSET => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_STREAM_MULTIPLE_OFFSET => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_HTTP_FRAME_TOO_LARGE => (false, H::EXCESSIVE_LOAD as u64),
        E::QUIC_HTTP_FRAME_ERROR => (false, H::FRAME_ERROR as u64),
        E::QUIC_HTTP_FRAME_UNEXPECTED_ON_SPDY_STREAM => (false, H::FRAME_UNEXPECTED as u64),
        E::QUIC_HTTP_FRAME_UNEXPECTED_ON_CONTROL_STREAM => (false, H::FRAME_UNEXPECTED as u64),
        E::QUIC_HTTP_INVALID_FRAME_SEQUENCE_ON_SPDY_STREAM => (false, H::FRAME_UNEXPECTED as u64),
        E::QUIC_HTTP_INVALID_FRAME_SEQUENCE_ON_CONTROL_STREAM => {
            (false, H::FRAME_UNEXPECTED as u64)
        }
        E::QUIC_HTTP_DUPLICATE_UNIDIRECTIONAL_STREAM => (false, H::STREAM_CREATION_ERROR as u64),
        E::QUIC_HTTP_SERVER_INITIATED_BIDIRECTIONAL_STREAM => {
            (false, H::STREAM_CREATION_ERROR as u64)
        }
        E::QUIC_HTTP_STREAM_WRONG_DIRECTION => (true, T::STREAM_STATE_ERROR.0),
        E::QUIC_HTTP_CLOSED_CRITICAL_STREAM => (false, H::CLOSED_CRITICAL_STREAM as u64),
        E::QUIC_HTTP_MISSING_SETTINGS_FRAME => (false, H::MISSING_SETTINGS as u64),
        E::QUIC_HTTP_DUPLICATE_SETTING_IDENTIFIER => (false, H::SETTINGS_ERROR as u64),
        E::QUIC_HTTP_INVALID_MAX_PUSH_ID => (false, H::ID_ERROR as u64),
        E::QUIC_HTTP_STREAM_LIMIT_TOO_LOW => (false, H::GENERAL_PROTOCOL_ERROR as u64),
        E::QUIC_HTTP_RECEIVE_SERVER_PUSH => (false, H::GENERAL_PROTOCOL_ERROR as u64),
        E::QUIC_HTTP_ZERO_RTT_RESUMPTION_SETTINGS_MISMATCH => (false, H::SETTINGS_ERROR as u64),
        E::QUIC_HTTP_ZERO_RTT_REJECTION_SETTINGS_MISMATCH => (true, T::INTERNAL_ERROR.0),
        E::QUIC_HTTP_GOAWAY_INVALID_STREAM_ID => (false, H::ID_ERROR as u64),
        E::QUIC_HTTP_GOAWAY_ID_LARGER_THAN_PREVIOUS => (false, H::ID_ERROR as u64),
        E::QUIC_HTTP_RECEIVE_SPDY_SETTING => (false, H::SETTINGS_ERROR as u64),
        E::QUIC_HTTP_INVALID_SETTING_VALUE => (false, H::SETTINGS_ERROR as u64),
        E::QUIC_HTTP_RECEIVE_SPDY_FRAME => (false, H::FRAME_UNEXPECTED as u64),
        E::QUIC_HPACK_INDEX_VARINT_ERROR => (true, T::INTERNAL_ERROR.0),
        E::QUIC_HPACK_NAME_LENGTH_VARINT_ERROR => (true, T::INTERNAL_ERROR.0),
        E::QUIC_HPACK_VALUE_LENGTH_VARINT_ERROR => (true, T::INTERNAL_ERROR.0),
        E::QUIC_HPACK_NAME_TOO_LONG => (true, T::INTERNAL_ERROR.0),
        E::QUIC_HPACK_VALUE_TOO_LONG => (true, T::INTERNAL_ERROR.0),
        E::QUIC_HPACK_NAME_HUFFMAN_ERROR => (true, T::INTERNAL_ERROR.0),
        E::QUIC_HPACK_VALUE_HUFFMAN_ERROR => (true, T::INTERNAL_ERROR.0),
        E::QUIC_HPACK_MISSING_DYNAMIC_TABLE_SIZE_UPDATE => (true, T::INTERNAL_ERROR.0),
        E::QUIC_HPACK_INVALID_INDEX => (true, T::INTERNAL_ERROR.0),
        E::QUIC_HPACK_INVALID_NAME_INDEX => (true, T::INTERNAL_ERROR.0),
        E::QUIC_HPACK_DYNAMIC_TABLE_SIZE_UPDATE_NOT_ALLOWED => (true, T::INTERNAL_ERROR.0),
        E::QUIC_HPACK_INITIAL_TABLE_SIZE_UPDATE_IS_ABOVE_LOW_WATER_MARK => {
            (true, T::INTERNAL_ERROR.0)
        }
        E::QUIC_HPACK_TABLE_SIZE_UPDATE_IS_ABOVE_ACKNOWLEDGED_SETTING => {
            (true, T::INTERNAL_ERROR.0)
        }
        E::QUIC_HPACK_TRUNCATED_BLOCK => (true, T::INTERNAL_ERROR.0),
        E::QUIC_HPACK_FRAGMENT_TOO_LONG => (true, T::INTERNAL_ERROR.0),
        E::QUIC_HPACK_COMPRESSED_HEADER_SIZE_EXCEEDS_LIMIT => (true, T::INTERNAL_ERROR.0),
        E::QUIC_ZERO_RTT_UNRETRANSMITTABLE => (true, T::INTERNAL_ERROR.0),
        E::QUIC_ZERO_RTT_REJECTION_LIMIT_REDUCED => (true, T::INTERNAL_ERROR.0),
        E::QUIC_ZERO_RTT_RESUMPTION_LIMIT_REDUCED => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_MISSING_WRITE_KEYS => (true, T::INTERNAL_ERROR.0),
        E::QUIC_KEY_UPDATE_ERROR => (true, T::KEY_UPDATE_ERROR.0),
        E::QUIC_AEAD_LIMIT_REACHED => (true, T::AEAD_LIMIT_REACHED.0),
        E::QUIC_MAX_AGE_TIMEOUT => (false, H::INTERNAL_ERROR as u64),
        E::QUIC_INVALID_PRIORITY_UPDATE => (false, H::GENERAL_PROTOCOL_ERROR as u64),
        E::QUIC_TLS_BAD_CERTIFICATE => (
            true,
            T::CRYPTO_ERROR_FIRST.0 + SSL_AD_BAD_CERTIFICATE as u64,
        ),
        E::QUIC_TLS_UNSUPPORTED_CERTIFICATE => (
            true,
            T::CRYPTO_ERROR_FIRST.0 + SSL_AD_UNSUPPORTED_CERTIFICATE as u64,
        ),
        E::QUIC_TLS_CERTIFICATE_REVOKED => (
            true,
            T::CRYPTO_ERROR_FIRST.0 + SSL_AD_CERTIFICATE_REVOKED as u64,
        ),
        E::QUIC_TLS_CERTIFICATE_EXPIRED => (
            true,
            T::CRYPTO_ERROR_FIRST.0 + SSL_AD_CERTIFICATE_EXPIRED as u64,
        ),
        E::QUIC_TLS_CERTIFICATE_UNKNOWN => (
            true,
            T::CRYPTO_ERROR_FIRST.0 + SSL_AD_CERTIFICATE_UNKNOWN as u64,
        ),
        E::QUIC_TLS_INTERNAL_ERROR => {
            (true, T::CRYPTO_ERROR_FIRST.0 + SSL_AD_INTERNAL_ERROR as u64)
        }
        E::QUIC_TLS_UNRECOGNIZED_NAME => (
            true,
            T::CRYPTO_ERROR_FIRST.0 + SSL_AD_UNRECOGNIZED_NAME as u64,
        ),
        E::QUIC_TLS_CERTIFICATE_REQUIRED => (
            true,
            T::CRYPTO_ERROR_FIRST.0 + SSL_AD_CERTIFICATE_REQUIRED as u64,
        ),
        E::QUIC_CONNECTION_ID_LIMIT_ERROR => (true, T::CONNECTION_ID_LIMIT_ERROR.0),
        E::QUIC_TOO_MANY_CONNECTION_ID_WAITING_TO_RETIRE => (true, T::INTERNAL_ERROR.0),
        E::QUIC_INVALID_CHARACTER_IN_FIELD_VALUE => (false, H::MESSAGE_ERROR as u64),
        E::QUIC_TLS_UNEXPECTED_KEYING_MATERIAL_EXPORT_LABEL => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_TLS_KEYING_MATERIAL_EXPORTS_MISMATCH => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_TLS_KEYING_MATERIAL_EXPORT_NOT_AVAILABLE => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_UNEXPECTED_DATA_BEFORE_ENCRYPTION_ESTABLISHED => (true, T::PROTOCOL_VIOLATION.0),
        E::QUIC_SERVER_UNHEALTHY => (true, T::INTERNAL_ERROR.0),
        E::QUIC_HANDSHAKE_FAILED_PACKETS_BUFFERED_TOO_LONG => (true, T::NO_IETF_QUIC_ERROR.0),
        E::QUIC_CLIENT_LOST_NETWORK_ACCESS => (true, T::NO_IETF_QUIC_ERROR.0),
        E::QUIC_HANDSHAKE_FAILED_INVALID_HOSTNAME => (true, T::NO_IETF_QUIC_ERROR.0),
        E::QUIC_HANDSHAKE_FAILED_REJECTING_ALL_CONNECTIONS => (true, T::NO_IETF_QUIC_ERROR.0),
        E::QUIC_HANDSHAKE_FAILED_INVALID_CONNECTION => (true, T::NO_IETF_QUIC_ERROR.0),
        E::QUIC_HANDSHAKE_FAILED_SYNTHETIC_CONNECTION_CLOSE => (true, T::NO_IETF_QUIC_ERROR.0),
        E::QUIC_HANDSHAKE_FAILED_CID_COLLISION => (true, T::NO_IETF_QUIC_ERROR.0),
        E::QUIC_LAST_ERROR => (false, E::QUIC_LAST_ERROR.0 as u64),
        _ => unreachable!("{error:?} names no QuicErrorCode, so this endpoint did not choose it"),
    };
    QuicErrorCodeToIetfMapping {
        is_transport_close,
        error_code,
    }
}

/// RstStreamErrorCodeToIetfResetStreamErrorCode: the application code an IETF RESET_STREAM carries for an
/// internal code; INTERNAL_ERROR for a code that names nothing, as RESET_STREAM_AT's conversion can make.
pub fn rst_stream_error_code_to_ietf_reset_stream_error_code(
    rst_stream_error_code: QuicRstStreamErrorCode,
) -> u64 {
    use QuicHttp3ErrorCode as H;
    use QuicHttpQpackErrorCode as Q;
    use QuicRstStreamErrorCode as R;
    match rst_stream_error_code {
        R::QUIC_STREAM_NO_ERROR => H::HTTP3_NO_ERROR as u64,
        R::QUIC_ERROR_PROCESSING_STREAM => H::GENERAL_PROTOCOL_ERROR as u64,
        R::QUIC_MULTIPLE_TERMINATION_OFFSETS => H::GENERAL_PROTOCOL_ERROR as u64,
        R::QUIC_BAD_APPLICATION_PAYLOAD => H::GENERAL_PROTOCOL_ERROR as u64,
        R::QUIC_STREAM_CONNECTION_ERROR => H::INTERNAL_ERROR as u64,
        R::QUIC_STREAM_PEER_GOING_AWAY => H::GENERAL_PROTOCOL_ERROR as u64,
        R::QUIC_STREAM_CANCELLED => H::REQUEST_CANCELLED as u64,
        R::QUIC_RST_ACKNOWLEDGEMENT => H::HTTP3_NO_ERROR as u64,
        R::QUIC_REFUSED_STREAM => H::ID_ERROR as u64,
        R::QUIC_INVALID_PROMISE_URL => H::STREAM_CREATION_ERROR as u64,
        R::QUIC_UNAUTHORIZED_PROMISE_URL => H::STREAM_CREATION_ERROR as u64,
        R::QUIC_DUPLICATE_PROMISE_URL => H::STREAM_CREATION_ERROR as u64,
        R::QUIC_PROMISE_VARY_MISMATCH => H::REQUEST_CANCELLED as u64,
        R::QUIC_INVALID_PROMISE_METHOD => H::STREAM_CREATION_ERROR as u64,
        R::QUIC_PUSH_STREAM_TIMED_OUT => H::REQUEST_CANCELLED as u64,
        R::QUIC_HEADERS_TOO_LARGE => H::EXCESSIVE_LOAD as u64,
        R::QUIC_STREAM_TTL_EXPIRED => H::REQUEST_CANCELLED as u64,
        R::QUIC_DATA_AFTER_CLOSE_OFFSET => H::GENERAL_PROTOCOL_ERROR as u64,
        R::QUIC_STREAM_GENERAL_PROTOCOL_ERROR => H::GENERAL_PROTOCOL_ERROR as u64,
        R::QUIC_STREAM_INTERNAL_ERROR => H::INTERNAL_ERROR as u64,
        R::QUIC_STREAM_STREAM_CREATION_ERROR => H::STREAM_CREATION_ERROR as u64,
        R::QUIC_STREAM_CLOSED_CRITICAL_STREAM => H::CLOSED_CRITICAL_STREAM as u64,
        R::QUIC_STREAM_FRAME_UNEXPECTED => H::FRAME_UNEXPECTED as u64,
        R::QUIC_STREAM_FRAME_ERROR => H::FRAME_ERROR as u64,
        R::QUIC_STREAM_EXCESSIVE_LOAD => H::EXCESSIVE_LOAD as u64,
        R::QUIC_STREAM_ID_ERROR => H::ID_ERROR as u64,
        R::QUIC_STREAM_SETTINGS_ERROR => H::SETTINGS_ERROR as u64,
        R::QUIC_STREAM_MISSING_SETTINGS => H::MISSING_SETTINGS as u64,
        R::QUIC_STREAM_REQUEST_REJECTED => H::REQUEST_REJECTED as u64,
        R::QUIC_STREAM_REQUEST_INCOMPLETE => H::REQUEST_INCOMPLETE as u64,
        R::QUIC_STREAM_CONNECT_ERROR => H::CONNECT_ERROR as u64,
        R::QUIC_STREAM_VERSION_FALLBACK => H::VERSION_FALLBACK as u64,
        R::QUIC_STREAM_DECOMPRESSION_FAILED => Q::DECOMPRESSION_FAILED as u64,
        R::QUIC_STREAM_ENCODER_STREAM_ERROR => Q::ENCODER_STREAM_ERROR as u64,
        R::QUIC_STREAM_DECODER_STREAM_ERROR => Q::DECODER_STREAM_ERROR as u64,
        R::QUIC_STREAM_UNKNOWN_APPLICATION_ERROR_CODE => H::INTERNAL_ERROR as u64,
        R::QUIC_STREAM_WEBTRANSPORT_SESSION_GONE => H::CONNECT_ERROR as u64,
        R::QUIC_STREAM_WEBTRANSPORT_BUFFERED_STREAMS_LIMIT_EXCEEDED => H::CONNECT_ERROR as u64,
        R::QUIC_APPLICATION_DONE_WITH_STREAM => H::GENERAL_PROTOCOL_ERROR as u64,
        R::QUIC_STREAM_LAST_ERROR => H::INTERNAL_ERROR as u64,
        _ => H::INTERNAL_ERROR as u64,
    }
}

/// IetfResetStreamErrorCodeToRstStreamErrorCode: the internal code for an IETF RESET_STREAM's application code.
pub fn ietf_reset_stream_error_code_to_rst_stream_error_code(
    ietf_error_code: u64,
) -> QuicRstStreamErrorCode {
    use QuicHttp3ErrorCode as H;
    use QuicHttpQpackErrorCode as Q;
    use QuicRstStreamErrorCode as R;
    const NO_ERROR: u64 = H::HTTP3_NO_ERROR as u64;
    const GENERAL_PROTOCOL_ERROR: u64 = H::GENERAL_PROTOCOL_ERROR as u64;
    const INTERNAL_ERROR: u64 = H::INTERNAL_ERROR as u64;
    const STREAM_CREATION_ERROR: u64 = H::STREAM_CREATION_ERROR as u64;
    const CLOSED_CRITICAL_STREAM: u64 = H::CLOSED_CRITICAL_STREAM as u64;
    const FRAME_UNEXPECTED: u64 = H::FRAME_UNEXPECTED as u64;
    const FRAME_ERROR: u64 = H::FRAME_ERROR as u64;
    const EXCESSIVE_LOAD: u64 = H::EXCESSIVE_LOAD as u64;
    const ID_ERROR: u64 = H::ID_ERROR as u64;
    const SETTINGS_ERROR: u64 = H::SETTINGS_ERROR as u64;
    const MISSING_SETTINGS: u64 = H::MISSING_SETTINGS as u64;
    const REQUEST_REJECTED: u64 = H::REQUEST_REJECTED as u64;
    const REQUEST_CANCELLED: u64 = H::REQUEST_CANCELLED as u64;
    const REQUEST_INCOMPLETE: u64 = H::REQUEST_INCOMPLETE as u64;
    const CONNECT_ERROR: u64 = H::CONNECT_ERROR as u64;
    const VERSION_FALLBACK: u64 = H::VERSION_FALLBACK as u64;
    const DECOMPRESSION_FAILED: u64 = Q::DECOMPRESSION_FAILED as u64;
    const ENCODER_STREAM_ERROR: u64 = Q::ENCODER_STREAM_ERROR as u64;
    const DECODER_STREAM_ERROR: u64 = Q::DECODER_STREAM_ERROR as u64;
    match ietf_error_code {
        NO_ERROR => R::QUIC_STREAM_NO_ERROR,
        GENERAL_PROTOCOL_ERROR => R::QUIC_STREAM_GENERAL_PROTOCOL_ERROR,
        INTERNAL_ERROR => R::QUIC_STREAM_INTERNAL_ERROR,
        STREAM_CREATION_ERROR => R::QUIC_STREAM_STREAM_CREATION_ERROR,
        CLOSED_CRITICAL_STREAM => R::QUIC_STREAM_CLOSED_CRITICAL_STREAM,
        FRAME_UNEXPECTED => R::QUIC_STREAM_FRAME_UNEXPECTED,
        FRAME_ERROR => R::QUIC_STREAM_FRAME_ERROR,
        EXCESSIVE_LOAD => R::QUIC_STREAM_EXCESSIVE_LOAD,
        ID_ERROR => R::QUIC_STREAM_ID_ERROR,
        SETTINGS_ERROR => R::QUIC_STREAM_SETTINGS_ERROR,
        MISSING_SETTINGS => R::QUIC_STREAM_MISSING_SETTINGS,
        REQUEST_REJECTED => R::QUIC_STREAM_REQUEST_REJECTED,
        REQUEST_CANCELLED => R::QUIC_STREAM_CANCELLED,
        REQUEST_INCOMPLETE => R::QUIC_STREAM_REQUEST_INCOMPLETE,
        CONNECT_ERROR => R::QUIC_STREAM_CONNECT_ERROR,
        VERSION_FALLBACK => R::QUIC_STREAM_VERSION_FALLBACK,
        DECOMPRESSION_FAILED => R::QUIC_STREAM_DECOMPRESSION_FAILED,
        ENCODER_STREAM_ERROR => R::QUIC_STREAM_ENCODER_STREAM_ERROR,
        DECODER_STREAM_ERROR => R::QUIC_STREAM_DECODER_STREAM_ERROR,
        _ => R::QUIC_STREAM_UNKNOWN_APPLICATION_ERROR_CODE,
    }
}
