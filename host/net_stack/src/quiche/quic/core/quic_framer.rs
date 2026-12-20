//! quiche/quic/core/quic_framer.cc at 0b2bc13f: the packet number encoding (RFC 9000 §17.1 Packet Number Encoding
//! and Decoding) and the frame readers. quiche's static members are this module's functions. GetPacketNumberFlags
//! and ReadAckPacketNumberLength are not ported: only gQUIC's public header and ACK frame use those flags. Nor are
//! the ACK receive timestamps: no caller in Chrome sets a maximum per ACK, so none are read or written.
//! Not yet covered: the frame writers and frame sizes, which the next diff builds; until then no frame is
//! serialized, which shows as quic_framer_test's Build* cases absent.

use super::frames::quic_ack_frequency_frame::QuicAckFrequencyFrame;
use super::frames::quic_blocked_frame::QuicBlockedFrame;
use super::frames::quic_connection_close_frame::QuicConnectionCloseFrame;
use super::frames::quic_crypto_frame::QuicCryptoFrame;
use super::frames::quic_datagram_frame::QuicDatagramFrame;
use super::frames::quic_handshake_done_frame::QuicHandshakeDoneFrame;
use super::frames::quic_immediate_ack_frame::QuicImmediateAckFrame;
use super::frames::quic_max_streams_frame::QuicMaxStreamsFrame;
use super::frames::quic_new_connection_id_frame::QuicNewConnectionIdFrame;
use super::frames::quic_new_token_frame::QuicNewTokenFrame;
use super::frames::quic_padding_frame::QuicPaddingFrame;
use super::frames::quic_path_challenge_frame::QuicPathChallengeFrame;
use super::frames::quic_path_response_frame::QuicPathResponseFrame;
use super::frames::quic_ping_frame::QuicPingFrame;
use super::frames::quic_reset_stream_at_frame::QuicResetStreamAtFrame;
use super::frames::quic_retire_connection_id_frame::QuicRetireConnectionIdFrame;
use super::frames::quic_rst_stream_frame::QuicRstStreamFrame;
use super::frames::quic_stop_sending_frame::QuicStopSendingFrame;
use super::frames::quic_stream_frame::QuicStreamFrame;
use super::frames::quic_streams_blocked_frame::QuicStreamsBlockedFrame;
use super::frames::quic_window_update_frame::QuicWindowUpdateFrame;
use super::quic_connection_id::QUIC_MAX_CONNECTION_ID_WITH_LENGTH_PREFIX_LENGTH;
use super::quic_constants::{
    DEFAULT_ACK_DELAY_EXPONENT, INVALID_CONTROL_FRAME_ID, MAX_NEW_TOKEN_TOKEN_LENGTH,
    MAX_QUIC_STREAM_COUNT, MAX_QUIC_STREAM_ID, first_sending_packet_number,
};
use super::quic_data_reader::QuicDataReader;
use super::quic_data_writer::QuicDataWriter;
use super::quic_error_codes::{
    QuicErrorCode, QuicIetfTransportErrorCodes,
    ietf_reset_stream_error_code_to_rst_stream_error_code,
};
use super::quic_packet_number::QuicPacketNumber;
use super::quic_time::QuicTimeDelta;
use super::quic_types::{
    EncryptionLevel, IETF_STREAM_FRAME_FIN_BIT, IETF_STREAM_FRAME_LEN_BIT,
    IETF_STREAM_FRAME_OFF_BIT, QuicConnectionCloseType, QuicEcnCounts, QuicIetfFrameType,
    QuicPacketLength, QuicPacketNumberLength, QuicStreamId, encryption_level_to_string,
    is_ietf_ack_frame, is_ietf_stream_frame, quic_ietf_frame_type_string,
};
use crate::quiche::common::quiche_data_writer::{QuicheDataWriter, VAR_INT62_MAX_VALUE};

/// The distance between `a` and `b`.
fn delta(a: u64, b: u64) -> u64 {
    a.abs_diff(b)
}

/// Whichever of `a` and `b` lies nearer `target`; `b` on a tie.
fn closest_to(target: u64, a: u64, b: u64) -> u64 {
    if delta(target, a) < delta(target, b) {
        a
    } else {
        b
    }
}

/// A packet number length's two-bit encoding in an IETF header's first byte.
pub fn packet_number_length_to_on_wire_value(packet_number_length: QuicPacketNumberLength) -> u8 {
    packet_number_length as u8 - 1
}

/// The packet number length a short header's first byte encodes in its low two bits.
pub fn get_short_header_packet_number_length(r#type: u8) -> QuicPacketNumberLength {
    debug_assert!(
        r#type & 0x80 == 0,
        "{type:#04x} is a long header's first byte"
    );
    match r#type & 0x03 {
        0 => QuicPacketNumberLength::PACKET_1BYTE_PACKET_NUMBER,
        1 => QuicPacketNumberLength::PACKET_2BYTE_PACKET_NUMBER,
        2 => QuicPacketNumberLength::PACKET_3BYTE_PACKET_NUMBER,
        _ => QuicPacketNumberLength::PACKET_4BYTE_PACKET_NUMBER,
    }
}

/// IsValidPacketNumberLength: the lengths AppendPacketNumber writes, 3 not among them.
fn is_valid_packet_number_length(packet_number_length: QuicPacketNumberLength) -> bool {
    matches!(packet_number_length as u8, 1 | 2 | 4 | 6 | 8)
}

/// CalculatePacketNumberFromWire: the full packet number whose low `packet_number_length` bytes are
/// `packet_number`, chosen in the epoch of `base_packet_number`, the one before or the one after, whichever lies
/// nearest the next expected number, base + 1 (RFC 9000 §A.3 Sample Packet Number Decoding Algorithm). With no
/// base, the wire value itself. The epoch arithmetic wraps, as quiche's unsigned arithmetic does.
pub fn calculate_packet_number_from_wire(
    packet_number_length: QuicPacketNumberLength,
    base_packet_number: QuicPacketNumber,
    packet_number: u64,
) -> u64 {
    if !base_packet_number.is_initialized() {
        return packet_number;
    }
    let epoch_delta = 1u64 << (8 * packet_number_length as u32);
    let next_packet_number = base_packet_number.to_uint64().wrapping_add(1);
    let epoch = base_packet_number.to_uint64() & !(epoch_delta - 1);
    let prev_epoch = epoch.wrapping_sub(epoch_delta);
    let next_epoch = epoch.wrapping_add(epoch_delta);
    closest_to(
        next_packet_number,
        epoch.wrapping_add(packet_number),
        closest_to(
            next_packet_number,
            prev_epoch.wrapping_add(packet_number),
            next_epoch.wrapping_add(packet_number),
        ),
    )
}

/// GetMinPacketNumberLength: the fewest bytes that hold `packet_number` whole, among 1, 2, 4 and 6.
pub fn get_min_packet_number_length(packet_number: QuicPacketNumber) -> QuicPacketNumberLength {
    debug_assert!(packet_number.is_initialized());
    let n = packet_number.to_uint64();
    if n < 1 << 8 {
        QuicPacketNumberLength::PACKET_1BYTE_PACKET_NUMBER
    } else if n < 1 << 16 {
        QuicPacketNumberLength::PACKET_2BYTE_PACKET_NUMBER
    } else if n < 1 << 32 {
        QuicPacketNumberLength::PACKET_4BYTE_PACKET_NUMBER
    } else {
        QuicPacketNumberLength::PACKET_6BYTE_PACKET_NUMBER
    }
}

/// AppendPacketNumber: the low `packet_number_length` bytes of `packet_number`; false when the writer is full,
/// or for a length AppendPacketNumber does not write.
pub fn append_packet_number(
    packet_number_length: QuicPacketNumberLength,
    packet_number: QuicPacketNumber,
    writer: &mut QuicDataWriter<'_>,
) -> bool {
    debug_assert!(packet_number.is_initialized());
    if !is_valid_packet_number_length(packet_number_length) {
        apiclient_check::dfail!(&format!(
            "Invalid packet_number_length: {packet_number_length:?}"
        ));
        return false;
    }
    writer.write_bytes_to_uint64(packet_number_length as usize, packet_number.to_uint64())
}

/// QuicUtils::GetInvalidStreamId for an IETF version: the stream ID of a connection-level frame.
const INVALID_STREAM_ID: QuicStreamId = u32::MAX;

/// The quic_reject_empty_cid_in_ncid reloadable flag at its external value.
const QUIC_REJECT_EMPTY_CID_IN_NCID: bool = true;

/// The frame callbacks of quiche's QuicFramerVisitorInterface, in its order. A callback returning false stops
/// the packet's processing without an error. The packet callbacks land with the packet half.
pub trait QuicFramerVisitorInterface {
    /// The framer met an error, which `framer.error()` and `framer.detailed_error()` state.
    fn on_error(&mut self, framer: &QuicFramer);
    fn on_stream_frame(&mut self, frame: &QuicStreamFrame<'_>) -> bool;
    fn on_crypto_frame(&mut self, frame: &QuicCryptoFrame<'_>) -> bool;
    /// An ACK frame starts; its ranges follow, from the largest down.
    fn on_ack_frame_start(
        &mut self,
        largest_acked: QuicPacketNumber,
        ack_delay_time: QuicTimeDelta,
    ) -> bool;
    /// [start, end) is acked.
    fn on_ack_range(&mut self, start: QuicPacketNumber, end: QuicPacketNumber) -> bool;
    /// The ACK frame whose smallest acked packet is `start` ends.
    fn on_ack_frame_end(
        &mut self,
        start: QuicPacketNumber,
        ecn_counts: &Option<QuicEcnCounts>,
    ) -> bool;
    fn on_padding_frame(&mut self, frame: &QuicPaddingFrame) -> bool;
    fn on_ping_frame(&mut self, frame: &QuicPingFrame) -> bool;
    fn on_rst_stream_frame(&mut self, frame: &QuicRstStreamFrame) -> bool;
    fn on_connection_close_frame(&mut self, frame: &QuicConnectionCloseFrame) -> bool;
    fn on_stop_sending_frame(&mut self, frame: &QuicStopSendingFrame) -> bool;
    fn on_path_challenge_frame(&mut self, frame: &QuicPathChallengeFrame) -> bool;
    fn on_path_response_frame(&mut self, frame: &QuicPathResponseFrame) -> bool;
    fn on_window_update_frame(&mut self, frame: &QuicWindowUpdateFrame) -> bool;
    fn on_blocked_frame(&mut self, frame: &QuicBlockedFrame) -> bool;
    fn on_new_connection_id_frame(&mut self, frame: &QuicNewConnectionIdFrame) -> bool;
    fn on_retire_connection_id_frame(&mut self, frame: &QuicRetireConnectionIdFrame) -> bool;
    fn on_new_token_frame(&mut self, frame: &QuicNewTokenFrame) -> bool;
    fn on_datagram_frame(&mut self, frame: &QuicDatagramFrame<'_>) -> bool;
    fn on_handshake_done_frame(&mut self, frame: &QuicHandshakeDoneFrame) -> bool;
    fn on_ack_frequency_frame(&mut self, frame: &QuicAckFrequencyFrame) -> bool;
    fn on_immediate_ack_frame(&mut self, frame: &QuicImmediateAckFrame) -> bool;
    fn on_reset_stream_at_frame(&mut self, frame: &QuicResetStreamAtFrame) -> bool;
    fn on_max_streams_frame(&mut self, frame: &QuicMaxStreamsFrame) -> bool;
    fn on_streams_blocked_frame(&mut self, frame: &QuicStreamsBlockedFrame) -> bool;
}

/// QuicFramer's frame codec state, for an RFCv1 connection. The visitor is a parameter of each call rather than
/// a pointer the framer keeps, so the connection that owns the framer can also be its visitor.
pub struct QuicFramer {
    detailed_error: String,
    error: QuicErrorCode,
    /// The type of the frame being read, and of the one before it; 0 outside a packet's frames.
    current_received_frame_type: u64,
    previously_received_frame_type: u64,
    /// The first packet number this endpoint sends: an ACK of anything below it acks an unsent packet.
    first_sending_packet_number: QuicPacketNumber,
    /// The exponent the peer scales its ACK delays by.
    peer_ack_delay_exponent: u32,
    /// Whether RESET_STREAM_AT is read, which QuicConfig's reliable stream reset negotiation decides.
    process_reset_stream_at: bool,
}

impl Default for QuicFramer {
    fn default() -> Self {
        Self::new()
    }
}

impl QuicFramer {
    pub fn new() -> Self {
        Self {
            detailed_error: String::new(),
            error: QuicErrorCode::QUIC_NO_ERROR,
            current_received_frame_type: 0,
            previously_received_frame_type: 0,
            first_sending_packet_number: first_sending_packet_number(),
            peer_ack_delay_exponent: DEFAULT_ACK_DELAY_EXPONENT,
            process_reset_stream_at: false,
        }
    }

    pub fn error(&self) -> QuicErrorCode {
        self.error
    }

    pub fn detailed_error(&self) -> &str {
        &self.detailed_error
    }

    pub fn set_detailed_error(&mut self, error: impl Into<String>) {
        self.detailed_error = error.into();
    }

    pub fn current_received_frame_type(&self) -> u64 {
        self.current_received_frame_type
    }

    pub fn previously_received_frame_type(&self) -> u64 {
        self.previously_received_frame_type
    }

    pub fn set_peer_ack_delay_exponent(&mut self, exponent: u32) {
        self.peer_ack_delay_exponent = exponent;
    }

    pub fn set_process_reset_stream_at(&mut self, process_reset_stream_at: bool) {
        self.process_reset_stream_at = process_reset_stream_at;
    }

    /// RaiseError: records `error` and tells the visitor; always false.
    fn raise_error(
        &mut self,
        visitor: &mut dyn QuicFramerVisitorInterface,
        error: QuicErrorCode,
    ) -> bool {
        self.error = error;
        visitor.on_error(self);
        false
    }

    /// IsIetfFrameTypeExpectedForEncryptionLevel: whether a frame of `frame_type` may arrive at `level` (RFC 9000
    /// §12.4 Frames and Frame Types, Table 3). CRYPTO is allowed at any level here; QuicCryptoStream checks it.
    pub fn is_ietf_frame_type_expected_for_encryption_level(
        frame_type: u64,
        level: EncryptionLevel,
    ) -> bool {
        type T = QuicIetfFrameType;
        let t = QuicIetfFrameType(frame_type);
        match level {
            EncryptionLevel::ENCRYPTION_INITIAL | EncryptionLevel::ENCRYPTION_HANDSHAKE => {
                matches!(
                    t,
                    T::IETF_CRYPTO
                        | T::IETF_ACK
                        | T::IETF_ACK_ECN
                        | T::IETF_PING
                        | T::IETF_PADDING
                        | T::IETF_CONNECTION_CLOSE
                )
            }
            EncryptionLevel::ENCRYPTION_ZERO_RTT => {
                !(is_ietf_ack_frame(frame_type)
                    || matches!(
                        t,
                        T::IETF_HANDSHAKE_DONE
                            | T::IETF_NEW_TOKEN
                            | T::IETF_PATH_RESPONSE
                            | T::IETF_RETIRE_CONNECTION_ID
                    ))
            }
            EncryptionLevel::ENCRYPTION_FORWARD_SECURE => true,
        }
    }

    /// ProcessIetfFrameData: reads a packet's frames and hands each to `visitor`; false on a malformed frame,
    /// after raising its error. `header_level` stands for the packet header, which quiche reads only for the
    /// encryption level a CRYPTO frame records; `decrypted_level` is the level the packet was decrypted at.
    pub fn process_ietf_frame_data<'a>(
        &mut self,
        visitor: &mut dyn QuicFramerVisitorInterface,
        reader: &mut QuicDataReader<'a>,
        header_level: EncryptionLevel,
        decrypted_level: EncryptionLevel,
    ) -> bool {
        type T = QuicIetfFrameType;
        if reader.is_done_reading() {
            self.set_detailed_error("Packet has no frames.");
            return self.raise_error(visitor, QuicErrorCode::QUIC_MISSING_PAYLOAD);
        }
        while !reader.is_done_reading() {
            let mut encoded_bytes = reader.bytes_remaining();
            let Some(frame_type) = reader.read_var_int62() else {
                self.set_detailed_error("Unable to read frame type.");
                return self.raise_error(visitor, QuicErrorCode::QUIC_INVALID_FRAME_DATA);
            };
            if !Self::is_ietf_frame_type_expected_for_encryption_level(frame_type, decrypted_level)
            {
                self.set_detailed_error(format!(
                    "IETF frame type {} is unexpected at encryption level {}",
                    quic_ietf_frame_type_string(QuicIetfFrameType(frame_type)),
                    encryption_level_to_string(decrypted_level)
                ));
                return self.raise_error(visitor, QuicErrorCode::IETF_QUIC_PROTOCOL_VIOLATION);
            }
            self.previously_received_frame_type = self.current_received_frame_type;
            self.current_received_frame_type = frame_type;

            // RFC 9000 §12.4: a frame type is encoded in the fewest bytes.
            encoded_bytes -= reader.bytes_remaining();
            if encoded_bytes != usize::from(QuicheDataWriter::get_var_int62_len(frame_type).0) {
                self.set_detailed_error("Frame type not minimally encoded.");
                return self.raise_error(visitor, QuicErrorCode::IETF_QUIC_PROTOCOL_VIOLATION);
            }

            if is_ietf_stream_frame(frame_type) {
                let Some(frame) = self.process_ietf_stream_frame(reader, frame_type as u8) else {
                    return self.raise_error(visitor, QuicErrorCode::QUIC_INVALID_STREAM_DATA);
                };
                if !visitor.on_stream_frame(&frame) {
                    return true;
                }
                continue;
            }
            // Each arm reads one frame and hands it on: Err raises the arm's error, and Ok(false) is the visitor
            // asking to stop, which is no parsing error.
            let handled: Result<bool, QuicErrorCode> = match QuicIetfFrameType(frame_type) {
                T::IETF_PADDING => {
                    Ok(visitor.on_padding_frame(&Self::process_padding_frame(reader)))
                }
                T::IETF_RST_STREAM => self
                    .process_ietf_reset_stream_frame(reader)
                    .map(|f| visitor.on_rst_stream_frame(&f))
                    .ok_or(QuicErrorCode::QUIC_INVALID_RST_STREAM_DATA),
                T::IETF_APPLICATION_CLOSE | T::IETF_CONNECTION_CLOSE => {
                    let close_type = if frame_type == T::IETF_CONNECTION_CLOSE.0 {
                        QuicConnectionCloseType::IETF_QUIC_TRANSPORT_CONNECTION_CLOSE
                    } else {
                        QuicConnectionCloseType::IETF_QUIC_APPLICATION_CONNECTION_CLOSE
                    };
                    self.process_ietf_connection_close_frame(reader, close_type)
                        .map(|f| visitor.on_connection_close_frame(&f))
                        .ok_or(QuicErrorCode::QUIC_INVALID_CONNECTION_CLOSE_DATA)
                }
                T::IETF_MAX_DATA => self
                    .process_max_data_frame(reader)
                    .map(|f| visitor.on_window_update_frame(&f))
                    .ok_or(QuicErrorCode::QUIC_INVALID_MAX_DATA_FRAME_DATA),
                T::IETF_MAX_STREAM_DATA => self
                    .process_max_stream_data_frame(reader)
                    .map(|f| visitor.on_window_update_frame(&f))
                    .ok_or(QuicErrorCode::QUIC_INVALID_MAX_STREAM_DATA_FRAME_DATA),
                T::IETF_MAX_STREAMS_BIDIRECTIONAL | T::IETF_MAX_STREAMS_UNIDIRECTIONAL => self
                    .process_max_streams_frame(reader, frame_type)
                    .map(|f| visitor.on_max_streams_frame(&f))
                    .ok_or(QuicErrorCode::QUIC_MAX_STREAMS_DATA),
                // PING has no payload.
                T::IETF_PING => Ok(visitor.on_ping_frame(&QuicPingFrame::default())),
                T::IETF_DATA_BLOCKED => self
                    .process_data_blocked_frame(reader)
                    .map(|f| visitor.on_blocked_frame(&f))
                    .ok_or(QuicErrorCode::QUIC_INVALID_BLOCKED_DATA),
                T::IETF_STREAM_DATA_BLOCKED => self
                    .process_stream_data_blocked_frame(reader)
                    .map(|f| visitor.on_blocked_frame(&f))
                    .ok_or(QuicErrorCode::QUIC_INVALID_STREAM_BLOCKED_DATA),
                T::IETF_STREAMS_BLOCKED_UNIDIRECTIONAL | T::IETF_STREAMS_BLOCKED_BIDIRECTIONAL => {
                    self.process_streams_blocked_frame(reader, frame_type)
                        .map(|f| visitor.on_streams_blocked_frame(&f))
                        .ok_or(QuicErrorCode::QUIC_STREAMS_BLOCKED_DATA)
                }
                T::IETF_NEW_CONNECTION_ID => self
                    .process_new_connection_id_frame(reader)
                    .map(|f| visitor.on_new_connection_id_frame(&f))
                    .ok_or(QuicErrorCode::QUIC_INVALID_NEW_CONNECTION_ID_DATA),
                T::IETF_RETIRE_CONNECTION_ID => self
                    .process_retire_connection_id_frame(reader)
                    .map(|f| visitor.on_retire_connection_id_frame(&f))
                    .ok_or(QuicErrorCode::QUIC_INVALID_RETIRE_CONNECTION_ID_DATA),
                T::IETF_NEW_TOKEN => self
                    .process_new_token_frame(reader)
                    .map(|f| visitor.on_new_token_frame(&f))
                    .ok_or(QuicErrorCode::QUIC_INVALID_NEW_TOKEN),
                T::IETF_STOP_SENDING => self
                    .process_stop_sending_frame(reader)
                    .map(|f| visitor.on_stop_sending_frame(&f))
                    .ok_or(QuicErrorCode::QUIC_INVALID_STOP_SENDING_FRAME_DATA),
                // Receive timestamps are read only under a local maximum per ACK, which no caller in Chrome
                // sets, so it is 0 and these types are refused.
                T::IETF_ACK_RECEIVE_TIMESTAMPS | T::IETF_ACK_RECEIVE_TIMESTAMPS_ECN => {
                    self.set_detailed_error("Unsupported frame type.");
                    Err(QuicErrorCode::QUIC_INVALID_FRAME_DATA)
                }
                // The ACK frame reaches the visitor through its start, range and end callbacks.
                T::IETF_ACK_ECN | T::IETF_ACK => {
                    if self.process_ietf_ack_frame(visitor, reader, frame_type) {
                        Ok(true)
                    } else {
                        Err(QuicErrorCode::QUIC_INVALID_ACK_DATA)
                    }
                }
                T::IETF_PATH_CHALLENGE => self
                    .process_path_challenge_frame(reader)
                    .map(|f| visitor.on_path_challenge_frame(&f))
                    .ok_or(QuicErrorCode::QUIC_INVALID_PATH_CHALLENGE_DATA),
                T::IETF_PATH_RESPONSE => self
                    .process_path_response_frame(reader)
                    .map(|f| visitor.on_path_response_frame(&f))
                    .ok_or(QuicErrorCode::QUIC_INVALID_PATH_RESPONSE_DATA),
                T::IETF_EXTENSION_DATAGRAM_NO_LENGTH_V99 | T::IETF_EXTENSION_DATAGRAM_V99 => {
                    let no_length = frame_type == T::IETF_EXTENSION_DATAGRAM_NO_LENGTH_V99.0;
                    self.process_datagram_frame(reader, no_length)
                        .map(|f| visitor.on_datagram_frame(&f))
                        .ok_or(QuicErrorCode::QUIC_INVALID_DATAGRAM_DATA)
                }
                T::IETF_CRYPTO => self
                    .process_crypto_frame(reader, header_level)
                    .map(|f| visitor.on_crypto_frame(&f))
                    .ok_or(QuicErrorCode::QUIC_INVALID_FRAME_DATA),
                // HANDSHAKE_DONE has no payload.
                T::IETF_HANDSHAKE_DONE => {
                    Ok(visitor.on_handshake_done_frame(&QuicHandshakeDoneFrame::default()))
                }
                T::IETF_ACK_FREQUENCY => self
                    .process_ack_frequency_frame(reader)
                    .map(|f| visitor.on_ack_frequency_frame(&f))
                    .ok_or(QuicErrorCode::QUIC_INVALID_FRAME_DATA),
                // IMMEDIATE_ACK has no payload.
                T::IETF_IMMEDIATE_ACK => Ok(visitor.on_immediate_ack_frame(&QuicImmediateAckFrame)),
                T::IETF_RESET_STREAM_AT => {
                    if !self.process_reset_stream_at {
                        self.set_detailed_error("RESET_STREAM_AT not enabled.");
                        Err(QuicErrorCode::QUIC_INVALID_FRAME_DATA)
                    } else {
                        self.process_reset_stream_at_frame(reader)
                            .map(|f| visitor.on_reset_stream_at_frame(&f))
                            .ok_or(QuicErrorCode::QUIC_INVALID_FRAME_DATA)
                    }
                }
                _ => {
                    self.set_detailed_error("Illegal frame type.");
                    Err(QuicErrorCode::QUIC_INVALID_FRAME_DATA)
                }
            };
            match handled {
                Ok(true) => {}
                Ok(false) => return true,
                Err(error) => return self.raise_error(visitor, error),
            }
        }
        true
    }

    /// ReadUint32FromVarint62: a stream ID or count, which must fit 32 bits.
    fn read_uint32_from_var_int62(
        &mut self,
        reader: &mut QuicDataReader<'_>,
        r#type: QuicIetfFrameType,
    ) -> Option<u32> {
        let Some(value) = reader.read_var_int62() else {
            self.set_detailed_error(format!(
                "Unable to read {} frame stream id/count.",
                quic_ietf_frame_type_string(r#type)
            ));
            return None;
        };
        if value > u64::from(MAX_QUIC_STREAM_ID) {
            self.set_detailed_error(format!(
                "Stream id/count of {}frame is too large.",
                quic_ietf_frame_type_string(r#type)
            ));
            return None;
        }
        Some(value as u32)
    }

    /// ProcessIetfStreamFrame (RFC 9000 §19.8 STREAM Frames): with no length, the frame runs to the end of the
    /// packet, its length truncated to 16 bits as quiche's assignment does.
    fn process_ietf_stream_frame<'a>(
        &mut self,
        reader: &mut QuicDataReader<'a>,
        frame_type: u8,
    ) -> Option<QuicStreamFrame<'a>> {
        let stream_id = self.read_uint32_from_var_int62(reader, QuicIetfFrameType::IETF_STREAM)?;
        let mut offset = 0;
        if frame_type & IETF_STREAM_FRAME_OFF_BIT != 0 {
            let Some(o) = reader.read_var_int62() else {
                self.set_detailed_error("Unable to read stream data offset.");
                return None;
            };
            offset = o;
        }
        let data_length = if frame_type & IETF_STREAM_FRAME_LEN_BIT != 0 {
            let Some(length) = reader.read_var_int62() else {
                self.set_detailed_error("Unable to read stream data length.");
                return None;
            };
            let Ok(length) = QuicPacketLength::try_from(length) else {
                self.set_detailed_error("Stream data length is too large.");
                return None;
            };
            length
        } else {
            reader.bytes_remaining() as QuicPacketLength
        };
        let fin = frame_type & IETF_STREAM_FRAME_FIN_BIT != 0;
        let Some(data) = reader.read_string_piece(usize::from(data_length)) else {
            self.set_detailed_error("Unable to read frame data.");
            return None;
        };
        Some(QuicStreamFrame {
            fin,
            data_length,
            stream_id,
            data_buffer: Some(data),
            offset,
        })
    }

    /// ProcessCryptoFrame (RFC 9000 §19.6 CRYPTO Frames).
    fn process_crypto_frame<'a>(
        &mut self,
        reader: &mut QuicDataReader<'a>,
        encryption_level: EncryptionLevel,
    ) -> Option<QuicCryptoFrame<'a>> {
        let Some(offset) = reader.read_var_int62() else {
            self.set_detailed_error("Unable to read crypto data offset.");
            return None;
        };
        let Some(data_length) = reader
            .read_var_int62()
            .and_then(|len| QuicPacketLength::try_from(len).ok())
        else {
            self.set_detailed_error("Invalid data length.");
            return None;
        };
        let Some(data) = reader.read_string_piece(usize::from(data_length)) else {
            self.set_detailed_error("Unable to read frame data.");
            return None;
        };
        Some(QuicCryptoFrame {
            level: encryption_level,
            data_length,
            data_buffer: Some(data),
            offset,
        })
    }

    /// ProcessAckFrequencyFrame (draft-ietf-quic-ack-frequency): the requested delay is at most 2^24 µs.
    fn process_ack_frequency_frame(
        &mut self,
        reader: &mut QuicDataReader<'_>,
    ) -> Option<QuicAckFrequencyFrame> {
        const MAX_ACK_DELAY_US_BOUND: u64 = 1 << 24;
        let Some(sequence_number) = reader.read_var_int62() else {
            self.set_detailed_error("Unable to read sequence number.");
            return None;
        };
        let Some(ack_eliciting_threshold) = reader.read_var_int62() else {
            self.set_detailed_error("Unable to read packet tolerance.");
            return None;
        };
        let Some(max_ack_delay_us) = reader.read_var_int62() else {
            self.set_detailed_error("Unable to read max_ack_delay_us.");
            return None;
        };
        if max_ack_delay_us > MAX_ACK_DELAY_US_BOUND {
            self.set_detailed_error("Invalid max_ack_delay_us.");
            return None;
        }
        let Some(reordering_threshold) = reader.read_var_int62() else {
            self.set_detailed_error("Unable to read reordering_threshold.");
            return None;
        };
        Some(QuicAckFrequencyFrame {
            control_frame_id: INVALID_CONTROL_FRAME_ID,
            sequence_number,
            ack_eliciting_threshold,
            requested_max_ack_delay: QuicTimeDelta::from_microseconds(max_ack_delay_us as i64),
            reordering_threshold,
        })
    }

    /// ProcessResetStreamAtFrame (draft-ietf-quic-reliable-stream-reset).
    fn process_reset_stream_at_frame(
        &mut self,
        reader: &mut QuicDataReader<'_>,
    ) -> Option<QuicResetStreamAtFrame> {
        let stream_id =
            self.read_uint32_from_var_int62(reader, QuicIetfFrameType::IETF_RESET_STREAM_AT)?;
        let Some(error) = reader.read_var_int62() else {
            self.set_detailed_error("Failed to read the error code.");
            return None;
        };
        let Some(final_offset) = reader.read_var_int62() else {
            self.set_detailed_error("Failed to read the final offset.");
            return None;
        };
        let Some(reliable_offset) = reader.read_var_int62() else {
            self.set_detailed_error("Failed to read the reliable offset.");
            return None;
        };
        if reliable_offset > final_offset {
            self.set_detailed_error("reliable_offset > final_offset");
            return None;
        }
        Some(QuicResetStreamAtFrame::new(
            INVALID_CONTROL_FRAME_ID,
            stream_id,
            error,
            final_offset,
            reliable_offset,
        ))
    }

    /// ProcessIetfAckFrame (RFC 9000 §19.3 ACK Frames): reports the largest acked, each range from the largest
    /// down and the end to `visitor`, refusing a range that would reach below this endpoint's first packet. The
    /// checks come before each subtraction, so none wraps.
    fn process_ietf_ack_frame(
        &mut self,
        visitor: &mut dyn QuicFramerVisitorInterface,
        reader: &mut QuicDataReader<'_>,
        frame_type: u64,
    ) -> bool {
        let first_sending = self.first_sending_packet_number.to_uint64();
        let Some(largest_acked) = reader.read_var_int62() else {
            self.set_detailed_error("Unable to read largest acked.");
            return false;
        };
        if largest_acked < first_sending {
            // The peer has observed a packet this endpoint never sent.
            self.set_detailed_error("Largest acked is 0.");
            return false;
        }
        let Some(ack_delay_time_in_us) = reader.read_var_int62() else {
            self.set_detailed_error("Unable to read ack delay time.");
            return false;
        };
        let ack_delay_time =
            if ack_delay_time_in_us >= (VAR_INT62_MAX_VALUE >> self.peer_ack_delay_exponent) {
                QuicTimeDelta::infinite()
            } else {
                QuicTimeDelta::from_microseconds(
                    (ack_delay_time_in_us << self.peer_ack_delay_exponent) as i64,
                )
            };
        if !visitor.on_ack_frame_start(QuicPacketNumber::new(largest_acked), ack_delay_time) {
            // Not a parsing error, but the ACK frame is cut off midway.
            self.set_detailed_error("Visitor suppresses further processing of ACK frame.");
            return false;
        }

        let Some(mut ack_block_count) = reader.read_var_int62() else {
            self.set_detailed_error("Unable to read ack block count.");
            return false;
        };
        // The first ACK block is the number of packets acked below largest_acked, which it includes.
        let Some(mut ack_block_value) = reader.read_var_int62() else {
            self.set_detailed_error("Unable to read first ack block length.");
            return false;
        };
        if ack_block_value + first_sending > largest_acked {
            self.set_detailed_error(format!(
                "Underflow with first ack block length {} largest acked is {}.",
                ack_block_value + 1,
                largest_acked
            ));
            return false;
        }
        // [block_low, block_high), as on_ack_range takes it.
        let mut block_high = largest_acked + 1;
        let mut block_low = largest_acked - ack_block_value;
        if !visitor.on_ack_range(
            QuicPacketNumber::new(block_low),
            QuicPacketNumber::new(block_high),
        ) {
            self.set_detailed_error("Visitor suppresses further processing of ACK frame.");
            return false;
        }

        while ack_block_count != 0 {
            let Some(gap_block_value) = reader.read_var_int62() else {
                self.set_detailed_error("Unable to read gap block value.");
                return false;
            };
            // The gap (one more than its value) and at least one acked packet must fit above packet 0.
            if gap_block_value + 2 > block_low {
                self.set_detailed_error(format!(
                    "Underflow with gap block length {} previous ack block start is {}.",
                    gap_block_value + 1,
                    block_low
                ));
                return false;
            }
            block_high = block_low - 1 - gap_block_value;
            let Some(value) = reader.read_var_int62() else {
                self.set_detailed_error("Unable to read ack block value.");
                return false;
            };
            ack_block_value = value;
            if ack_block_value + first_sending > block_high - 1 {
                self.set_detailed_error(format!(
                    "Underflow with ack block length {} latest ack block end is {}.",
                    ack_block_value + 1,
                    block_high - 1
                ));
                return false;
            }
            block_low = block_high - 1 - ack_block_value;
            if !visitor.on_ack_range(
                QuicPacketNumber::new(block_low),
                QuicPacketNumber::new(block_high),
            ) {
                self.set_detailed_error("Visitor suppresses further processing of ACK frame.");
                return false;
            }
            ack_block_count -= 1;
        }

        let mut ecn_counters = None;
        if frame_type == QuicIetfFrameType::IETF_ACK_ECN.0 {
            let mut counts = QuicEcnCounts::default();
            for (count, name) in [
                (&mut counts.ect0, "ect_0_count"),
                (&mut counts.ect1, "ect_1_count"),
                (&mut counts.ce, "ecn_ce_count"),
            ] {
                let Some(value) = reader.read_var_int62() else {
                    self.set_detailed_error(format!("Unable to read ack {name}."));
                    return false;
                };
                *count = value;
            }
            ecn_counters = Some(counts);
        }

        if !visitor.on_ack_frame_end(QuicPacketNumber::new(block_low), &ecn_counters) {
            self.set_detailed_error("Error occurs when visitor finishes processing the ACK frame.");
            return false;
        }
        true
    }

    /// ProcessPaddingFrame (RFC 9000 §19.1 PADDING Frames): a run of zero bytes, its type byte counted, read as
    /// one frame.
    fn process_padding_frame(reader: &mut QuicDataReader<'_>) -> QuicPaddingFrame {
        let mut frame = QuicPaddingFrame::new(1);
        while !reader.is_done_reading() && reader.peek_byte() == 0x00 {
            reader.seek(1);
            frame.num_padding_bytes += 1;
        }
        frame
    }

    /// ProcessDatagramFrame (RFC 9221 §4 Datagram Frame Types): with no length, the datagram runs to the end of
    /// the packet, its length truncated to 16 bits as quiche's assignment does.
    fn process_datagram_frame<'a>(
        &mut self,
        reader: &mut QuicDataReader<'a>,
        no_datagram_length: bool,
    ) -> Option<QuicDatagramFrame<'a>> {
        if no_datagram_length {
            let remaining = reader.read_remaining_payload();
            return Some(QuicDatagramFrame {
                data: Some(remaining),
                datagram_length: remaining.len() as QuicPacketLength,
                ..QuicDatagramFrame::default()
            });
        }
        let Some(datagram_length) = reader.read_var_int62() else {
            self.set_detailed_error("Unable to read datagram length");
            return None;
        };
        let Some(datagram_piece) = usize::try_from(datagram_length)
            .ok()
            .and_then(|len| reader.read_string_piece(len))
        else {
            self.set_detailed_error("Unable to read datagram data");
            return None;
        };
        Some(QuicDatagramFrame {
            data: Some(datagram_piece),
            datagram_length: datagram_length as QuicPacketLength,
            ..QuicDatagramFrame::default()
        })
    }

    /// ProcessNewTokenFrame (RFC 9000 §19.7 NEW_TOKEN Frames).
    fn process_new_token_frame(
        &mut self,
        reader: &mut QuicDataReader<'_>,
    ) -> Option<QuicNewTokenFrame> {
        let Some(length) = reader.read_var_int62() else {
            self.set_detailed_error("Unable to read new token length.");
            return None;
        };
        if length > MAX_NEW_TOKEN_TOKEN_LENGTH as u64 {
            self.set_detailed_error("Token length larger than maximum.");
            return None;
        }
        let Some(data) = reader.read_string_piece(length as usize) else {
            self.set_detailed_error("Unable to read new token data.");
            return None;
        };
        Some(QuicNewTokenFrame::new(INVALID_CONTROL_FRAME_ID, data))
    }

    /// ProcessIetfConnectionCloseFrame (RFC 9000 §19.19 CONNECTION_CLOSE Frames): only a transport close carries
    /// the type of the frame that closed the connection.
    fn process_ietf_connection_close_frame(
        &mut self,
        reader: &mut QuicDataReader<'_>,
        close_type: QuicConnectionCloseType,
    ) -> Option<QuicConnectionCloseFrame> {
        let mut frame = QuicConnectionCloseFrame {
            close_type,
            ..QuicConnectionCloseFrame::default()
        };
        let Some(error_code) = reader.read_var_int62() else {
            self.set_detailed_error("Unable to read connection close error code.");
            return None;
        };
        frame.wire_error_code = error_code;
        if close_type == QuicConnectionCloseType::IETF_QUIC_TRANSPORT_CONNECTION_CLOSE {
            let Some(frame_type) = reader.read_var_int62() else {
                self.set_detailed_error("Unable to read connection close frame type.");
                return None;
            };
            frame.transport_close_frame_type = frame_type;
        }
        let Some(phrase) = reader
            .read_var_int62()
            .and_then(|len| usize::try_from(len).ok())
            .and_then(|len| reader.read_string_piece(len))
        else {
            self.set_detailed_error("Unable to read connection close error details.");
            return None;
        };
        frame.error_details = phrase.to_vec();
        maybe_extract_quic_error_code(&mut frame);
        Some(frame)
    }

    /// ProcessPathChallengeFrame (RFC 9000 §19.17 PATH_CHALLENGE Frames).
    fn process_path_challenge_frame(
        &mut self,
        reader: &mut QuicDataReader<'_>,
    ) -> Option<QuicPathChallengeFrame> {
        let mut frame = QuicPathChallengeFrame::default();
        if !reader.read_bytes(&mut frame.data_buffer) {
            self.set_detailed_error("Can not read path challenge data.");
            return None;
        }
        Some(frame)
    }

    /// ProcessPathResponseFrame (RFC 9000 §19.18 PATH_RESPONSE Frames).
    fn process_path_response_frame(
        &mut self,
        reader: &mut QuicDataReader<'_>,
    ) -> Option<QuicPathResponseFrame> {
        let mut frame = QuicPathResponseFrame::default();
        if !reader.read_bytes(&mut frame.data_buffer) {
            self.set_detailed_error("Can not read path response data.");
            return None;
        }
        Some(frame)
    }

    /// ProcessIetfResetStreamFrame (RFC 9000 §19.4 RESET_STREAM Frames).
    fn process_ietf_reset_stream_frame(
        &mut self,
        reader: &mut QuicDataReader<'_>,
    ) -> Option<QuicRstStreamFrame> {
        let stream_id =
            self.read_uint32_from_var_int62(reader, QuicIetfFrameType::IETF_RST_STREAM)?;
        let Some(ietf_error_code) = reader.read_var_int62() else {
            self.set_detailed_error("Unable to read rst stream error code.");
            return None;
        };
        let Some(byte_offset) = reader.read_var_int62() else {
            self.set_detailed_error("Unable to read rst stream sent byte offset.");
            return None;
        };
        Some(QuicRstStreamFrame {
            control_frame_id: INVALID_CONTROL_FRAME_ID,
            stream_id,
            error_code: ietf_reset_stream_error_code_to_rst_stream_error_code(ietf_error_code),
            ietf_error_code,
            byte_offset,
        })
    }

    /// ProcessStopSendingFrame (RFC 9000 §19.5 STOP_SENDING Frames).
    fn process_stop_sending_frame(
        &mut self,
        reader: &mut QuicDataReader<'_>,
    ) -> Option<QuicStopSendingFrame> {
        let stream_id =
            self.read_uint32_from_var_int62(reader, QuicIetfFrameType::IETF_STOP_SENDING)?;
        let Some(ietf_error_code) = reader.read_var_int62() else {
            self.set_detailed_error("Unable to read stop sending application error code.");
            return None;
        };
        Some(QuicStopSendingFrame {
            control_frame_id: INVALID_CONTROL_FRAME_ID,
            stream_id,
            error_code: ietf_reset_stream_error_code_to_rst_stream_error_code(ietf_error_code),
            ietf_error_code,
        })
    }

    /// ProcessMaxDataFrame (RFC 9000 §19.9 MAX_DATA Frames): a connection-level window update.
    fn process_max_data_frame(
        &mut self,
        reader: &mut QuicDataReader<'_>,
    ) -> Option<QuicWindowUpdateFrame> {
        let Some(max_data) = reader.read_var_int62() else {
            self.set_detailed_error("Can not read MAX_DATA byte-offset");
            return None;
        };
        Some(QuicWindowUpdateFrame::new(
            INVALID_CONTROL_FRAME_ID,
            INVALID_STREAM_ID,
            max_data,
        ))
    }

    /// ProcessMaxStreamDataFrame (RFC 9000 §19.10 MAX_STREAM_DATA Frames).
    fn process_max_stream_data_frame(
        &mut self,
        reader: &mut QuicDataReader<'_>,
    ) -> Option<QuicWindowUpdateFrame> {
        let stream_id =
            self.read_uint32_from_var_int62(reader, QuicIetfFrameType::IETF_MAX_STREAM_DATA)?;
        let Some(max_data) = reader.read_var_int62() else {
            self.set_detailed_error("Can not read MAX_STREAM_DATA byte-count");
            return None;
        };
        Some(QuicWindowUpdateFrame::new(
            INVALID_CONTROL_FRAME_ID,
            stream_id,
            max_data,
        ))
    }

    /// ProcessMaxStreamsFrame (RFC 9000 §19.11 MAX_STREAMS Frames).
    fn process_max_streams_frame(
        &mut self,
        reader: &mut QuicDataReader<'_>,
        frame_type: u64,
    ) -> Option<QuicMaxStreamsFrame> {
        let stream_count =
            self.read_uint32_from_var_int62(reader, QuicIetfFrameType(frame_type))?;
        let unidirectional = frame_type == QuicIetfFrameType::IETF_MAX_STREAMS_UNIDIRECTIONAL.0;
        Some(QuicMaxStreamsFrame::new(
            INVALID_CONTROL_FRAME_ID,
            stream_count,
            unidirectional,
        ))
    }

    /// ProcessDataBlockedFrame (RFC 9000 §19.12 DATA_BLOCKED Frames): a connection-level BLOCKED.
    fn process_data_blocked_frame(
        &mut self,
        reader: &mut QuicDataReader<'_>,
    ) -> Option<QuicBlockedFrame> {
        let Some(offset) = reader.read_var_int62() else {
            self.set_detailed_error("Can not read blocked offset.");
            return None;
        };
        Some(QuicBlockedFrame::new(
            INVALID_CONTROL_FRAME_ID,
            INVALID_STREAM_ID,
            offset,
        ))
    }

    /// ProcessStreamDataBlockedFrame (RFC 9000 §19.13 STREAM_DATA_BLOCKED Frames).
    fn process_stream_data_blocked_frame(
        &mut self,
        reader: &mut QuicDataReader<'_>,
    ) -> Option<QuicBlockedFrame> {
        let stream_id =
            self.read_uint32_from_var_int62(reader, QuicIetfFrameType::IETF_STREAM_DATA_BLOCKED)?;
        let Some(offset) = reader.read_var_int62() else {
            self.set_detailed_error("Can not read stream blocked offset.");
            return None;
        };
        Some(QuicBlockedFrame::new(
            INVALID_CONTROL_FRAME_ID,
            stream_id,
            offset,
        ))
    }

    /// ProcessStreamsBlockedFrame (RFC 9000 §19.14 STREAMS_BLOCKED Frames): the count is at most
    /// QuicUtils::GetMaxStreamCount, a quarter of the 32-bit stream count range plus one.
    fn process_streams_blocked_frame(
        &mut self,
        reader: &mut QuicDataReader<'_>,
        frame_type: u64,
    ) -> Option<QuicStreamsBlockedFrame> {
        let stream_count =
            self.read_uint32_from_var_int62(reader, QuicIetfFrameType(frame_type))?;
        if stream_count > (MAX_QUIC_STREAM_COUNT >> 2) + 1 {
            self.set_detailed_error("STREAMS_BLOCKED stream count exceeds implementation limit.");
            return None;
        }
        let unidirectional = frame_type == QuicIetfFrameType::IETF_STREAMS_BLOCKED_UNIDIRECTIONAL.0;
        Some(QuicStreamsBlockedFrame::new(
            INVALID_CONTROL_FRAME_ID,
            stream_count,
            unidirectional,
        ))
    }

    /// ProcessNewConnectionIdFrame (RFC 9000 §19.15 NEW_CONNECTION_ID Frames): the connection ID is non-empty and
    /// at most 20 bytes, QuicUtils::IsConnectionIdValidForVersion's bound for an IETF version.
    fn process_new_connection_id_frame(
        &mut self,
        reader: &mut QuicDataReader<'_>,
    ) -> Option<QuicNewConnectionIdFrame> {
        let mut frame = QuicNewConnectionIdFrame::default();
        let Some(sequence_number) = reader.read_var_int62() else {
            self.set_detailed_error("Unable to read new connection ID frame sequence number.");
            return None;
        };
        frame.sequence_number = sequence_number;
        let Some(retire_prior_to) = reader.read_var_int62() else {
            self.set_detailed_error("Unable to read new connection ID frame retire_prior_to.");
            return None;
        };
        frame.retire_prior_to = retire_prior_to;
        if frame.retire_prior_to > frame.sequence_number {
            self.set_detailed_error("Retire_prior_to > sequence_number.");
            return None;
        }
        let Some(connection_id) = reader.read_length_prefixed_connection_id() else {
            self.set_detailed_error("Unable to read new connection ID frame connection id.");
            return None;
        };
        frame.connection_id = connection_id;
        if QUIC_REJECT_EMPTY_CID_IN_NCID && frame.connection_id.is_empty() {
            self.set_detailed_error("Connection IDs in NEW_CONNECTION_ID cannot be empty.");
            return None;
        }
        if frame.connection_id.length() > QUIC_MAX_CONNECTION_ID_WITH_LENGTH_PREFIX_LENGTH {
            self.set_detailed_error("Invalid new connection ID length for version.");
            return None;
        }
        if !reader.read_bytes(&mut frame.stateless_reset_token) {
            self.set_detailed_error("Can not read new connection ID frame reset token.");
            return None;
        }
        Some(frame)
    }

    /// ProcessRetireConnectionIdFrame (RFC 9000 §19.16 RETIRE_CONNECTION_ID Frames).
    fn process_retire_connection_id_frame(
        &mut self,
        reader: &mut QuicDataReader<'_>,
    ) -> Option<QuicRetireConnectionIdFrame> {
        let Some(sequence_number) = reader.read_var_int62() else {
            self.set_detailed_error("Unable to read retire connection ID frame sequence number.");
            return None;
        };
        Some(QuicRetireConnectionIdFrame::new(
            INVALID_CONTROL_FRAME_ID,
            sequence_number,
        ))
    }
}

/// MaybeExtractQuicErrorCode: a received IETF close's reason phrase may start with "<decimal QuicErrorCode>:",
/// which becomes quic_error_code and leaves the phrase. Without one, quic_error_code is QUIC_NO_ERROR for a
/// transport close with no error and QUIC_IETF_GQUIC_ERROR_MISSING otherwise.
pub fn maybe_extract_quic_error_code(frame: &mut QuicConnectionCloseFrame) {
    let Some(colon) = frame.error_details.iter().position(|&b| b == b':') else {
        return missing_quic_error_code(frame);
    };
    let digits = &frame.error_details[..colon];
    // QuicheTextUtils::IsAllDigits, then absl::SimpleAtoi into the enum's 32-bit underlying type; an empty or
    // overlong number fails.
    let extracted = digits
        .iter()
        .all(u8::is_ascii_digit)
        .then(|| std::str::from_utf8(digits).ok()?.parse::<u32>().ok())
        .flatten();
    let Some(extracted_error_code) = extracted else {
        return missing_quic_error_code(frame);
    };
    frame.error_details.drain(..colon + 1);
    frame.quic_error_code = QuicErrorCode(extracted_error_code);
}

/// The quic_error_code of a close whose reason phrase carries none.
fn missing_quic_error_code(frame: &mut QuicConnectionCloseFrame) {
    frame.quic_error_code = if frame.close_type
        == QuicConnectionCloseType::IETF_QUIC_TRANSPORT_CONNECTION_CLOSE
        && frame.wire_error_code == QuicIetfTransportErrorCodes::NO_IETF_QUIC_ERROR.0
    {
        QuicErrorCode::QUIC_NO_ERROR
    } else {
        QuicErrorCode::QUIC_IETF_GQUIC_ERROR_MISSING
    };
}
