//! quiche/quic/core/quic_framer.cc at 0b2bc13f: the packet number encoding (RFC 9000 §17.1 Packet Number Encoding
//! and Decoding), the frame readers, the frame writers and the frame sizes, the packet writers with packet
//! protection, and the packet readers with header protection removal, decryption and key update. quiche's static
//! members are this module's functions. Chrome's client runs RFCv1 alone, so only the IETF arms are ported, a
//! framer's own version being IETF QUIC: gQUIC's flags, stream ID, offset and ACK block encodings
//! (GetPacketNumberFlags, ReadAckPacketNumberLength, GetStreamIdSize, GetStreamOffsetSize, GetAckFrameInfo, the
//! STOP_WAITING and GOAWAY sizes and the gQUIC Append* writers) have no counterpart, AppendTypeByte and
//! AppendStreamFrame are AppendIetfFrameType and AppendIetfStreamFrame, and neither are gQUIC's header and frame
//! readers (ParsePublicHeaderGoogleQuic, ProcessIetfHeaderTypeByte, ProcessAndValidateIetfConnectionIdLength,
//! ProcessFrameData), its diversification nonce, nor SetDecrypter and SetAlternativeDecrypter. Nor are the ACK
//! receive timestamps: no caller in Chrome sets a maximum per ACK, so none are read or written. Nor is what only a
//! server calls: BuildVersionNegotiationPacket, BuildIetfStatelessResetPacket, the version negotiation probes,
//! ParsePublicHeaderDispatcher and TryDecryptInitialPacketDispatcher. ParsePublicHeader itself is the client's
//! header reader too: ProcessIetfPacketHeader calls it for every packet. Nor is SCONE, whose packets nothing in
//! net/quic asks to parse, nor RecordDroppedPacketReason's histogram.

use super::crypto::crypto_utils::create_initial_obfuscators;
use super::crypto::quic_decrypter::QuicDecrypter;
use super::crypto::quic_encrypter::QuicEncrypter;
use super::frames::quic_ack_frame::{QuicAckFrame, largest_acked};
use super::frames::quic_ack_frequency_frame::QuicAckFrequencyFrame;
use super::frames::quic_blocked_frame::QuicBlockedFrame;
use super::frames::quic_connection_close_frame::QuicConnectionCloseFrame;
use super::frames::quic_crypto_frame::QuicCryptoFrame;
use super::frames::quic_datagram_frame::QuicDatagramFrame;
use super::frames::quic_frame::QuicFrame;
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
use super::quic_connection_id::{QuicConnectionId, QuicConnectionIdIncluded};
use super::quic_constants::{
    CONNECTION_ID_LENGTH_SIZE, DEFAULT_ACK_DELAY_EXPONENT, INVALID_CONTROL_FRAME_ID,
    MAX_ACK_FREQUENCY_MAX_ACK_DELAY, MAX_INCOMING_PACKET_SIZE, MAX_NEW_TOKEN_TOKEN_LENGTH,
    MAX_QUIC_STREAM_COUNT, MAX_QUIC_STREAM_ID, RETRY_INTEGRITY_TAG_LENGTH,
    first_sending_packet_number,
};
use super::quic_data_reader::QuicDataReader;
use super::quic_data_writer::QuicDataWriter;
use super::quic_error_codes::{
    QuicErrorCode, QuicIetfTransportErrorCodes,
    ietf_reset_stream_error_code_to_rst_stream_error_code,
};
use super::quic_packet_number::QuicPacketNumber;
use super::quic_packets::{
    QuicEncryptedPacket, QuicPacket, QuicPacketHeader, QuicVersionNegotiationPacket,
    get_client_connection_id_as_recipient, get_included_destination_connection_id_length,
    get_included_source_connection_id_length, get_server_connection_id_as_recipient,
    get_server_connection_id_as_sender, get_start_of_encrypted_data_with_lengths,
};
use super::quic_stream_frame_data_producer::QuicStreamFrameDataProducer;
use super::quic_time::QuicTimeDelta;
use super::quic_types::{
    EncryptionLevel, FLAGS_FIXED_BIT, FLAGS_KEY_PHASE_BIT, FLAGS_LONG_HEADER, FLAGS_SPIN_BIT,
    IETF_STREAM_FRAME_FIN_BIT, IETF_STREAM_FRAME_LEN_BIT, IETF_STREAM_FRAME_OFF_BIT,
    KeyUpdateReason, PacketHeaderFormat, PacketNumberSpace, Perspective,
    QUIC_PATH_FRAME_BUFFER_SIZE, QuicByteCount, QuicConnectionCloseType, QuicEcnCounts,
    QuicIetfFrameType, QuicLongHeaderType, QuicPacketCount, QuicPacketLength,
    QuicPacketNumberLength, QuicStreamId, QuicStreamOffset, STATELESS_RESET_TOKEN_LENGTH,
    StatelessResetToken, WriteStreamDataResult, encryption_level_to_string, is_ietf_ack_frame,
    is_ietf_stream_frame, quic_ietf_frame_type_string,
};
use super::quic_utils::is_connection_id_valid_for_version;
use super::quic_versions::{
    ParsedQuicVersion, ParsedQuicVersionVector, QuicTransportVersion, QuicVersionLabel,
    create_quic_version_label, parse_quic_version_label, parsed_quic_version_to_string,
    parsed_quic_version_vector_to_string, quic_version_label_uses_4bit_connection_id_length,
    unsupported_quic_version, version_is_ietf_quic,
};
use crate::quiche::common::quiche_data_writer::{QuicheDataWriter, VAR_INT62_MAX_VALUE};
use crate::quiche::common::quiche_endian::{
    QUICHE_DEFAULT_LONG_HEADER_LENGTH_LENGTH, QuicheVariableLengthIntegerLength,
};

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

/// kQuicFrameTypeSize: the bytes a frame's type takes ahead of its fields, for a type below 0x40.
pub const QUIC_FRAME_TYPE_SIZE: usize = 1;

/// kMaxErrorStringLength: the longest reason phrase a CONNECTION_CLOSE is written with.
const MAX_ERROR_STRING_LENGTH: usize = 256;

/// The bytes `value` takes as a variable-length integer (RFC 9000 §16 Variable-Length Integer Encoding).
fn var_int62_len(value: u64) -> usize {
    usize::from(QuicheDataWriter::get_var_int62_len(value).0)
}

/// TruncateErrorString: the first MAX_ERROR_STRING_LENGTH bytes of `error`.
fn truncate_error_string(error: &[u8]) -> &[u8] {
    &error[..error.len().min(MAX_ERROR_STRING_LENGTH)]
}

/// GenerateErrorString: the reason phrase a CONNECTION_CLOSE is written with, `quic_error_code` in decimal and a
/// colon ahead of `initial_error_string` unless it is QUIC_IETF_GQUIC_ERROR_MISSING, which marks a code not to
/// send. maybe_extract_quic_error_code reads it back.
fn generate_error_string(initial_error_string: &[u8], quic_error_code: QuicErrorCode) -> Vec<u8> {
    if quic_error_code == QuicErrorCode::QUIC_IETF_GQUIC_ERROR_MISSING {
        return initial_error_string.to_vec();
    }
    let mut error_string = format!("{}:", quic_error_code.0).into_bytes();
    error_string.extend_from_slice(initial_error_string);
    error_string
}

/// AckEcnCountSize: the bytes of an ACK frame's ECN counts; 0 without them.
fn ack_ecn_count_size(ack_frame: &QuicAckFrame) -> usize {
    ack_frame.ecn_counters.map_or(0, |ecn| {
        var_int62_len(ecn.ect0) + var_int62_len(ecn.ect1) + var_int62_len(ecn.ce)
    })
}

/// SelectAckFrameType: ACK_ECN when the frame carries ECN counts, else ACK.
fn select_ack_frame_type(has_ecn: bool) -> QuicIetfFrameType {
    if has_ecn {
        QuicIetfFrameType::IETF_ACK_ECN
    } else {
        QuicIetfFrameType::IETF_ACK
    }
}

/// GetMinStreamFrameSize: a STREAM frame's bytes before its data; the last frame in a packet has no length field
/// and a frame at offset 0 no offset field (RFC 9000 §19.8 STREAM Frames).
pub fn get_min_stream_frame_size(
    stream_id: QuicStreamId,
    offset: QuicStreamOffset,
    last_frame_in_packet: bool,
    data_length: usize,
) -> usize {
    QUIC_FRAME_TYPE_SIZE
        + var_int62_len(u64::from(stream_id))
        + if last_frame_in_packet {
            0
        } else {
            var_int62_len(data_length as u64)
        }
        + if offset != 0 {
            var_int62_len(offset)
        } else {
            0
        }
}

/// GetMinCryptoFrameSize: a CRYPTO frame's bytes before its data (RFC 9000 §19.6 CRYPTO Frames).
pub fn get_min_crypto_frame_size(offset: QuicStreamOffset, data_length: QuicPacketLength) -> usize {
    QUIC_FRAME_TYPE_SIZE + var_int62_len(offset) + var_int62_len(u64::from(data_length))
}

/// GetDatagramFrameSize: a DATAGRAM frame's bytes, its data included; the last frame in a packet has no length
/// field (RFC 9221 §4 Datagram Frame Types).
pub fn get_datagram_frame_size(last_frame_in_packet: bool, length: QuicByteCount) -> usize {
    QUIC_FRAME_TYPE_SIZE
        + if last_frame_in_packet {
            0
        } else {
            var_int62_len(length)
        }
        + length as usize
}

/// The ACK Delay field (RFC 9000 §19.3 ACK Frames): the delay in microseconds scaled down by `exponent`, or the
/// largest variable-length integer for an infinite delay. quiche's sizers shift an infinite delay itself, which
/// for an exponent of 0 is past a variable-length integer (a QUIC_BUG there, under-counting the field the writer
/// writes); the sizers and the writer share this one value, which is quiche's for every exponent from 1 to 33.
fn ack_delay_field(ack_frame: &QuicAckFrame, exponent: u32) -> u64 {
    if ack_frame.ack_delay_time.is_infinite() {
        return VAR_INT62_MAX_VALUE;
    }
    debug_assert!(
        ack_frame.ack_delay_time.to_microseconds() >= 0,
        "a negative ACK delay, {}",
        ack_frame.ack_delay_time.to_microseconds()
    );
    (ack_frame.ack_delay_time.to_microseconds() as u64) >> exponent
}

/// GetMinAckFrameSize: the bytes of `ack_frame` cut to its first ACK range, the smallest it can be truncated to.
pub fn get_min_ack_frame_size(ack_frame: &QuicAckFrame, local_ack_delay_exponent: u32) -> usize {
    var_int62_len(select_ack_frame_type(ack_frame.ecn_counters.is_some()).0)
        + var_int62_len(largest_acked(ack_frame).to_uint64())
        + var_int62_len(ack_delay_field(ack_frame, local_ack_delay_exponent))
        // An ACK range count of 0.
        + var_int62_len(0)
        + var_int62_len(if ack_frame.packets.empty() {
            0
        } else {
            ack_frame.packets.last_interval_length() - 1
        })
        + ack_ecn_count_size(ack_frame)
}

/// GetRstStreamFrameSize (RFC 9000 §19.4 RESET_STREAM Frames).
pub fn get_rst_stream_frame_size(frame: &QuicRstStreamFrame) -> usize {
    var_int62_len(u64::from(frame.stream_id))
        + var_int62_len(frame.byte_offset)
        + QUIC_FRAME_TYPE_SIZE
        + var_int62_len(frame.ietf_error_code)
}

/// GetConnectionCloseFrameSize (RFC 9000 §19.19 CONNECTION_CLOSE Frames): with the reason phrase as written, its
/// error code prefixed and the whole truncated; only a transport close carries a frame type.
pub fn get_connection_close_frame_size(frame: &QuicConnectionCloseFrame) -> usize {
    let truncated_error_string_size = truncate_error_string(&generate_error_string(
        &frame.error_details,
        frame.quic_error_code,
    ))
    .len();
    let frame_size = truncated_error_string_size
        + var_int62_len(truncated_error_string_size as u64)
        + QUIC_FRAME_TYPE_SIZE
        + var_int62_len(frame.wire_error_code);
    if frame.close_type == QuicConnectionCloseType::IETF_QUIC_APPLICATION_CONNECTION_CLOSE {
        return frame_size;
    }
    frame_size + var_int62_len(frame.transport_close_frame_type)
}

/// GetWindowUpdateFrameSize: a MAX_DATA frame's bytes for a connection-level update, else a MAX_STREAM_DATA
/// frame's (RFC 9000 §19.9 MAX_DATA Frames, §19.10 MAX_STREAM_DATA Frames).
pub fn get_window_update_frame_size(frame: &QuicWindowUpdateFrame) -> usize {
    let max_data_size = QUIC_FRAME_TYPE_SIZE + var_int62_len(frame.max_data);
    if frame.stream_id == INVALID_STREAM_ID {
        return max_data_size;
    }
    max_data_size + var_int62_len(u64::from(frame.stream_id))
}

/// GetMaxStreamsFrameSize (RFC 9000 §19.11 MAX_STREAMS Frames).
pub fn get_max_streams_frame_size(frame: &QuicMaxStreamsFrame) -> usize {
    QUIC_FRAME_TYPE_SIZE + var_int62_len(u64::from(frame.stream_count))
}

/// GetStreamsBlockedFrameSize (RFC 9000 §19.14 STREAMS_BLOCKED Frames).
pub fn get_streams_blocked_frame_size(frame: &QuicStreamsBlockedFrame) -> usize {
    QUIC_FRAME_TYPE_SIZE + var_int62_len(u64::from(frame.stream_count))
}

/// GetBlockedFrameSize: a DATA_BLOCKED frame's bytes for a connection-level frame, else a STREAM_DATA_BLOCKED
/// frame's (RFC 9000 §19.12 DATA_BLOCKED Frames, §19.13 STREAM_DATA_BLOCKED Frames).
pub fn get_blocked_frame_size(frame: &QuicBlockedFrame) -> usize {
    let data_blocked_size = QUIC_FRAME_TYPE_SIZE + var_int62_len(frame.offset);
    if frame.stream_id == INVALID_STREAM_ID {
        return data_blocked_size;
    }
    data_blocked_size + var_int62_len(u64::from(frame.stream_id))
}

/// GetStopSendingFrameSize (RFC 9000 §19.5 STOP_SENDING Frames).
pub fn get_stop_sending_frame_size(frame: &QuicStopSendingFrame) -> usize {
    QUIC_FRAME_TYPE_SIZE
        + var_int62_len(u64::from(frame.stream_id))
        + var_int62_len(frame.ietf_error_code)
}

/// GetAckFrequencyFrameSize (draft-ietf-quic-ack-frequency), whose type takes two bytes.
pub fn get_ack_frequency_frame_size(frame: &QuicAckFrequencyFrame) -> usize {
    var_int62_len(QuicIetfFrameType::IETF_ACK_FREQUENCY.0)
        + var_int62_len(frame.sequence_number)
        + var_int62_len(frame.ack_eliciting_threshold)
        + var_int62_len(frame.requested_max_ack_delay.to_microseconds() as u64)
        + var_int62_len(frame.reordering_threshold)
}

/// GetResetStreamAtFrameSize (draft-ietf-quic-reliable-stream-reset).
pub fn get_reset_stream_at_frame_size(frame: &QuicResetStreamAtFrame) -> usize {
    var_int62_len(QuicIetfFrameType::IETF_RESET_STREAM_AT.0)
        + var_int62_len(u64::from(frame.stream_id))
        + var_int62_len(frame.error)
        + var_int62_len(frame.final_offset)
        + var_int62_len(frame.reliable_offset)
}

/// GetPathChallengeFrameSize (RFC 9000 §19.17 PATH_CHALLENGE Frames).
pub fn get_path_challenge_frame_size(_frame: &QuicPathChallengeFrame) -> usize {
    QUIC_FRAME_TYPE_SIZE + QUIC_PATH_FRAME_BUFFER_SIZE
}

/// GetPathResponseFrameSize (RFC 9000 §19.18 PATH_RESPONSE Frames).
pub fn get_path_response_frame_size(_frame: &QuicPathResponseFrame) -> usize {
    QUIC_FRAME_TYPE_SIZE + QUIC_PATH_FRAME_BUFFER_SIZE
}

/// GetNewConnectionIdFrameSize (RFC 9000 §19.15 NEW_CONNECTION_ID Frames).
pub fn get_new_connection_id_frame_size(frame: &QuicNewConnectionIdFrame) -> usize {
    QUIC_FRAME_TYPE_SIZE
        + var_int62_len(frame.sequence_number)
        + var_int62_len(frame.retire_prior_to)
        + CONNECTION_ID_LENGTH_SIZE
        + usize::from(frame.connection_id.length())
        + STATELESS_RESET_TOKEN_LENGTH
}

/// GetRetireConnectionIdFrameSize (RFC 9000 §19.16 RETIRE_CONNECTION_ID Frames).
pub fn get_retire_connection_id_frame_size(frame: &QuicRetireConnectionIdFrame) -> usize {
    QUIC_FRAME_TYPE_SIZE + var_int62_len(frame.sequence_number)
}

/// GetNewTokenFrameSize (RFC 9000 §19.7 NEW_TOKEN Frames).
pub fn get_new_token_frame_size(frame: &QuicNewTokenFrame) -> usize {
    QUIC_FRAME_TYPE_SIZE + var_int62_len(frame.token.len() as u64) + frame.token.len()
}

/// GetRetransmittableControlFrameSize: the bytes of `frame`, which is a retransmittable control frame.
pub fn get_retransmittable_control_frame_size(frame: &QuicFrame<'_>) -> usize {
    match frame {
        // PING and HANDSHAKE_DONE have no payload.
        QuicFrame::Ping(_) | QuicFrame::HandshakeDone(_) => QUIC_FRAME_TYPE_SIZE,
        QuicFrame::RstStream(f) => get_rst_stream_frame_size(f),
        QuicFrame::ConnectionClose(f) => get_connection_close_frame_size(f),
        QuicFrame::WindowUpdate(f) => get_window_update_frame_size(f),
        QuicFrame::Blocked(f) => get_blocked_frame_size(f),
        QuicFrame::NewConnectionId(f) => get_new_connection_id_frame_size(f),
        QuicFrame::RetireConnectionId(f) => get_retire_connection_id_frame_size(f),
        QuicFrame::NewToken(f) => get_new_token_frame_size(f),
        QuicFrame::MaxStreams(f) => get_max_streams_frame_size(f),
        QuicFrame::StreamsBlocked(f) => get_streams_blocked_frame_size(f),
        QuicFrame::PathResponse(f) => get_path_response_frame_size(f),
        QuicFrame::PathChallenge(f) => get_path_challenge_frame_size(f),
        QuicFrame::StopSending(f) => get_stop_sending_frame_size(f),
        QuicFrame::AckFrequency(f) => get_ack_frequency_frame_size(f),
        // IMMEDIATE_ACK has no payload.
        QuicFrame::ImmediateAck(_) => var_int62_len(QuicIetfFrameType::IETF_IMMEDIATE_ACK.0),
        QuicFrame::ResetStreamAt(f) => get_reset_stream_at_frame_size(f),
        QuicFrame::Stream(_)
        | QuicFrame::Ack(_)
        | QuicFrame::MtuDiscovery(_)
        | QuicFrame::Padding(_)
        | QuicFrame::Datagram(_)
        | QuicFrame::Crypto(_) => {
            apiclient_check::dfail!(&format!(
                "{} is not a retransmittable control frame",
                frame.frame_type()
            ));
            0
        }
    }
}

/// GetIetfStreamFrameTypeByte: STREAM's type with its flags (RFC 9000 §19.8 STREAM Frames); the last frame in a
/// packet runs to its end, without a length.
pub fn get_ietf_stream_frame_type_byte(
    frame: &QuicStreamFrame<'_>,
    last_frame_in_packet: bool,
) -> u8 {
    let mut type_byte = QuicIetfFrameType::IETF_STREAM.0 as u8;
    if !last_frame_in_packet {
        type_byte |= IETF_STREAM_FRAME_LEN_BIT;
    }
    if frame.offset != 0 {
        type_byte |= IETF_STREAM_FRAME_OFF_BIT;
    }
    if frame.fin {
        type_byte |= IETF_STREAM_FRAME_FIN_BIT;
    }
    type_byte
}

/// quiche's QuicFramerVisitorInterface, in its order, without gQUIC's STOP_WAITING, GOAWAY and receive timestamp
/// callbacks and SCONE's OnSconePacket. A callback returning false stops the packet's processing without an
/// error.
pub trait QuicFramerVisitorInterface {
    /// The framer met an error, which `framer.error()` and `framer.detailed_error()` state.
    fn on_error(&mut self, framer: &QuicFramer);
    /// A server's framer read a long header of `received_version`, not its own. True to go on, once the visitor
    /// has set the framer's version to it; false drops the packet.
    fn on_protocol_version_mismatch(&mut self, received_version: ParsedQuicVersion) -> bool;
    /// A packet arrived, before anything of it is read.
    fn on_packet(&mut self);
    /// A client's framer read a Version Negotiation packet.
    fn on_version_negotiation_packet(&mut self, packet: &QuicVersionNegotiationPacket);
    /// A client's framer read a Retry packet: `new_connection_id` is its Source Connection ID; under IETF QUIC
    /// `original_connection_id` is empty, and `retry_without_tag` is the packet before its Retry Integrity Tag.
    fn on_retry_packet(
        &mut self,
        original_connection_id: QuicConnectionId,
        new_connection_id: QuicConnectionId,
        retry_token: &[u8],
        retry_integrity_tag: &[u8],
        retry_without_tag: &[u8],
    );
    /// The header before its packet number was read, unauthenticated.
    fn on_unauthenticated_public_header(&mut self, header: &QuicPacketHeader<'_>) -> bool;
    /// The header with its packet number was read, unauthenticated.
    fn on_unauthenticated_header(&mut self, header: &QuicPacketHeader<'_>) -> bool;
    /// A packet of `length` bytes decrypted at `level`.
    fn on_decrypted_packet(&mut self, length: usize, level: EncryptionLevel);
    /// The decrypted packet's header.
    fn on_packet_header(&mut self, header: &QuicPacketHeader<'_>) -> bool;
    /// The bytes after the packet being read, which its long header's Length leaves out, start a packet whose
    /// header was read and names the same destination connection ID (RFC 9000 §12.2 Coalescing Packets). The
    /// visitor copies it and processes it after this one.
    fn on_coalesced_packet(&mut self, packet: &QuicEncryptedPacket<'_>);
    /// A packet whose header protection or payload did not decrypt at `decryption_level`;
    /// `has_decryption_key` tells whether that level's key was installed.
    fn on_undecryptable_packet(
        &mut self,
        packet: &QuicEncryptedPacket<'_>,
        decryption_level: EncryptionLevel,
        has_decryption_key: bool,
    );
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
    /// The packet's frames were all read.
    fn on_packet_complete(&mut self);
    /// Whether `token` is the peer's stateless reset token.
    fn is_valid_stateless_reset_token(&self, token: &StatelessResetToken) -> bool;
    /// A short header packet that did not decrypt ended in the peer's stateless reset token (RFC 9000 §10.3
    /// Stateless Reset).
    fn on_authenticated_ietf_stateless_reset_packet(&mut self);
    fn on_max_streams_frame(&mut self, frame: &QuicMaxStreamsFrame) -> bool;
    fn on_streams_blocked_frame(&mut self, frame: &QuicStreamsBlockedFrame) -> bool;
    /// A key update was performed, by either end (RFC 9001 §6 Key Update).
    fn on_key_update(&mut self, reason: KeyUpdateReason);
    /// The first packet of a key phase, the first phase among them, decrypted.
    fn on_decrypted_first_packet_in_key_phase(&mut self);
    /// The 1-RTT decrypter of the next key phase, the keys advanced one phase; None when it cannot be made.
    fn advance_keys_and_create_current_one_rtt_decrypter(
        &mut self,
    ) -> Option<Box<dyn QuicDecrypter>>;
    /// The 1-RTT encrypter of the phase the last advance_keys_and_create_current_one_rtt_decrypter reached.
    fn create_current_one_rtt_encrypter(&mut self) -> Option<Box<dyn QuicEncrypter>>;
}

/// QuicFramer's state, for an IETF QUIC connection. The visitor is a parameter of each call rather than a pointer
/// the framer keeps, so the connection that owns the framer can also be its visitor; so is the data producer.
/// quiche's creation_time is not taken: only the receive timestamps read it.
pub struct QuicFramer {
    detailed_error: String,
    error: QuicErrorCode,
    /// The version the framer reads and writes, one of `supported_versions`.
    version: ParsedQuicVersion,
    supported_versions: ParsedQuicVersionVector,
    perspective: Perspective,
    /// The encrypter and the decrypter of each encryption level, indexed by EncryptionLevel.
    encrypter: [Option<Box<dyn QuicEncrypter>>; EncryptionLevel::NUM_ENCRYPTION_LEVELS],
    decrypter: [Option<Box<dyn QuicDecrypter>>; EncryptionLevel::NUM_ENCRYPTION_LEVELS],
    /// Whether the 1-RTT keys may update (RFC 9001 §6 Key Update), and whether they have.
    support_key_update_for_connection: bool,
    key_update_performed: bool,
    /// The key phase this endpoint's short headers carry and its 1-RTT keys belong to.
    current_key_phase_bit: bool,
    /// The 1-RTT decrypters of the previous key phase, kept for reordered packets until discarded, and of the
    /// next, made when a packet first claims that phase.
    previous_decrypter: Option<Box<dyn QuicDecrypter>>,
    next_decrypter: Option<Box<dyn QuicDecrypter>>,
    /// The first packet received in the current key phase: a later one in the other phase starts a key update,
    /// an earlier one belongs to the previous phase.
    current_key_phase_first_received_packet_number: QuicPacketNumber,
    /// The packets since the last that decrypted, each of which claimed the next key phase.
    potential_peer_key_update_attempt_count: QuicPacketCount,
    /// The largest packet number decrypted, overall and in each packet number space once multiple spaces are
    /// supported; packet number decoding counts from it (RFC 9000 §A.3 Sample Packet Number Decoding Algorithm).
    largest_packet_number: QuicPacketNumber,
    largest_decrypted_packet_numbers:
        [QuicPacketNumber; PacketNumberSpace::NUM_PACKET_NUMBER_SPACES],
    supports_multiple_packet_number_spaces: bool,
    /// The lengths of the server's and the client's connection IDs, which a short header does not state.
    expected_server_connection_id_length: u8,
    expected_client_connection_id_length: u8,
    /// Whether a received Retry packet is ignored, as once one was accepted.
    drop_incoming_retry_packets: bool,
    /// The packet number length of the header last written, which header protection masks.
    last_written_packet_number_length: usize,
    /// The type of the frame being read, and of the one before it; 0 outside a packet's frames.
    current_received_frame_type: u64,
    previously_received_frame_type: u64,
    /// The first packet number this endpoint sends: an ACK of anything below it acks an unsent packet.
    first_sending_packet_number: QuicPacketNumber,
    /// The exponent the peer scales its ACK delays by, and the one this endpoint scales its own by.
    peer_ack_delay_exponent: u32,
    local_ack_delay_exponent: u32,
    /// Whether ACK_FREQUENCY and IMMEDIATE_ACK are read, which this endpoint's min_ack_delay_us transport parameter
    /// allows the peer to send.
    process_ack_frequency: bool,
    /// Whether RESET_STREAM_AT is read, which QuicConfig's reliable stream reset negotiation decides.
    process_reset_stream_at: bool,
}

impl QuicFramer {
    /// A framer for `perspective`'s end, at the first of `supported_versions`, which is IETF QUIC's, whose server
    /// connection IDs take `expected_server_connection_id_length` bytes.
    pub fn new(
        supported_versions: ParsedQuicVersionVector,
        perspective: Perspective,
        expected_server_connection_id_length: u8,
    ) -> Self {
        assert!(
            !supported_versions.is_empty(),
            "a framer supports a version"
        );
        let version = supported_versions[0];
        Self::check_version(version, &supported_versions);
        Self {
            detailed_error: String::new(),
            error: QuicErrorCode::QUIC_NO_ERROR,
            version,
            supported_versions,
            perspective,
            encrypter: Default::default(),
            decrypter: Default::default(),
            support_key_update_for_connection: false,
            key_update_performed: false,
            current_key_phase_bit: false,
            previous_decrypter: None,
            next_decrypter: None,
            current_key_phase_first_received_packet_number: QuicPacketNumber::default(),
            potential_peer_key_update_attempt_count: 0,
            largest_packet_number: QuicPacketNumber::default(),
            largest_decrypted_packet_numbers: Default::default(),
            supports_multiple_packet_number_spaces: false,
            expected_server_connection_id_length,
            expected_client_connection_id_length: 0,
            drop_incoming_retry_packets: false,
            last_written_packet_number_length: 0,
            current_received_frame_type: 0,
            previously_received_frame_type: 0,
            first_sending_packet_number: first_sending_packet_number(),
            peer_ack_delay_exponent: DEFAULT_ACK_DELAY_EXPONENT,
            local_ack_delay_exponent: DEFAULT_ACK_DELAY_EXPONENT,
            process_ack_frequency: false,
            process_reset_stream_at: false,
        }
    }

    /// The version a framer may run: a supported IETF QUIC version, the only kind whose framing is ported.
    fn check_version(version: ParsedQuicVersion, supported_versions: &[ParsedQuicVersion]) {
        debug_assert!(
            supported_versions.contains(&version),
            "{} is not among {}",
            parsed_quic_version_to_string(version),
            parsed_quic_version_vector_to_string(supported_versions)
        );
        debug_assert!(
            version.is_ietf_quic(),
            "{} is not IETF QUIC",
            parsed_quic_version_to_string(version)
        );
    }

    pub fn version(&self) -> ParsedQuicVersion {
        self.version
    }

    pub fn transport_version(&self) -> QuicTransportVersion {
        self.version.transport_version
    }

    /// Changes the version, to one of the supported ones.
    pub fn set_version(&mut self, version: ParsedQuicVersion) {
        Self::check_version(version, &self.supported_versions);
        self.version = version;
    }

    pub fn supported_versions(&self) -> &ParsedQuicVersionVector {
        &self.supported_versions
    }

    /// IsSupportedVersion.
    pub fn is_supported_version(&self, version: ParsedQuicVersion) -> bool {
        self.supported_versions.contains(&version)
    }

    pub fn perspective(&self) -> Perspective {
        self.perspective
    }

    /// QuicFramerPeer::SetPerspective.
    #[cfg(test)]
    pub(crate) fn set_perspective_for_tests(&mut self, perspective: Perspective) {
        self.perspective = perspective;
    }

    /// QuicFramerPeer::SetLargestPacketNumber.
    #[cfg(test)]
    pub(crate) fn set_largest_packet_number_for_tests(&mut self, packet_number: QuicPacketNumber) {
        self.largest_packet_number = packet_number;
    }

    /// QuicFramerPeer::GetLargestDecryptedPacketNumber.
    #[cfg(test)]
    pub(crate) fn largest_decrypted_packet_number_for_tests(
        &self,
        space: PacketNumberSpace,
    ) -> QuicPacketNumber {
        self.largest_decrypted_packet_numbers[space as usize]
    }

    /// QuicFramerPeer::SetExpectedServerConnectionIDLength.
    #[cfg(test)]
    pub(crate) fn set_expected_server_connection_id_length_for_tests(&mut self, length: u8) {
        self.expected_server_connection_id_length = length;
    }

    pub fn first_sending_packet_number(&self) -> QuicPacketNumber {
        self.first_sending_packet_number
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

    pub fn set_local_ack_delay_exponent(&mut self, exponent: u32) {
        self.local_ack_delay_exponent = exponent;
    }

    pub fn set_process_ack_frequency(&mut self, process_ack_frequency: bool) {
        self.process_ack_frequency = process_ack_frequency;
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
                    .check_ack_frequency_allowed("ACK_FREQUENCY", decrypted_level)
                    .and_then(|()| self.process_ack_frequency_frame(reader))
                    .map(|f| visitor.on_ack_frequency_frame(&f)),
                // IMMEDIATE_ACK has no payload.
                T::IETF_IMMEDIATE_ACK => self
                    .check_ack_frequency_allowed("IMMEDIATE_ACK", decrypted_level)
                    .map(|()| visitor.on_immediate_ack_frame(&QuicImmediateAckFrame)),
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

    /// An ACK_FREQUENCY or IMMEDIATE_ACK frame, named `frame`, is read only once enabled, and only in a 1-RTT
    /// packet.
    fn check_ack_frequency_allowed(
        &mut self,
        frame: &str,
        decrypted_level: EncryptionLevel,
    ) -> Result<(), QuicErrorCode> {
        if !self.process_ack_frequency {
            self.set_detailed_error(format!("{frame} not enabled."));
            return Err(QuicErrorCode::QUIC_INVALID_FRAME_DATA);
        }
        if decrypted_level != EncryptionLevel::ENCRYPTION_FORWARD_SECURE {
            self.set_detailed_error(format!(
                "{frame} is unexpected at encryption level {}",
                encryption_level_to_string(decrypted_level)
            ));
            return Err(QuicErrorCode::IETF_QUIC_PROTOCOL_VIOLATION);
        }
        Ok(())
    }

    /// ProcessAckFrequencyFrame (draft-ietf-quic-ack-frequency), and the bound ProcessIetfFrameData puts on the
    /// delay it requests.
    fn process_ack_frequency_frame(
        &mut self,
        reader: &mut QuicDataReader<'_>,
    ) -> Result<QuicAckFrequencyFrame, QuicErrorCode> {
        let mut read = |name: &str| {
            reader.read_var_int62().ok_or_else(|| {
                self.set_detailed_error(format!("Unable to read {name}."));
                QuicErrorCode::QUIC_INVALID_FRAME_DATA
            })
        };
        let sequence_number = read("sequence number")?;
        let ack_eliciting_threshold = read("packet tolerance")?;
        let max_ack_delay_us = read("max_ack_delay_us")?;
        let reordering_threshold = read("reordering_threshold")?;
        let requested_max_ack_delay = QuicTimeDelta::from_microseconds(
            i64::try_from(max_ack_delay_us).expect("a varint fits 62 bits"),
        );
        if requested_max_ack_delay >= MAX_ACK_FREQUENCY_MAX_ACK_DELAY {
            self.set_detailed_error("Invalid max_ack_delay_us.");
            return Err(QuicErrorCode::IETF_QUIC_PROTOCOL_VIOLATION);
        }
        Ok(QuicAckFrequencyFrame {
            control_frame_id: INVALID_CONTROL_FRAME_ID,
            sequence_number,
            ack_eliciting_threshold,
            requested_max_ack_delay,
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
    /// valid for the framer's version.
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
        if !is_connection_id_valid_for_version(&frame.connection_id, self.version.transport_version)
        {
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

/// kConnectionIdLengthAdjustment, kDestinationConnectionIdLengthMask and kSourceConnectionIdLengthMask: a long
/// header without length prefixes states each connection ID's length less 3 in a nibble of one byte.
const CONNECTION_ID_LENGTH_ADJUSTMENT: u8 = 3;
const DESTINATION_CONNECTION_ID_LENGTH_MASK: u8 = 0xF0;
const SOURCE_CONNECTION_ID_LENGTH_MASK: u8 = 0x0F;

/// kProxVersionLabel, "PROX": a version whose long headers do not follow QUIC's invariants.
const PROX_VERSION_LABEL: QuicVersionLabel = 0x50524F58;

/// GetIetfPacketHeaderFormat: the form a first byte's header form bit states.
fn get_ietf_packet_header_format(type_byte: u8) -> PacketHeaderFormat {
    if is_long_header(type_byte) {
        PacketHeaderFormat::IETF_QUIC_LONG_HEADER_PACKET
    } else {
        PacketHeaderFormat::IETF_QUIC_SHORT_HEADER_PACKET
    }
}

/// GetLongHeaderType: the type a long header's first byte states in bits 4 and 5, which RFCv2 renumbers (RFC 9369
/// §3.2 Long Header Packet Types).
pub fn get_long_header_type(r#type: u8, version: ParsedQuicVersion) -> QuicLongHeaderType {
    debug_assert!(is_long_header(r#type), "{type:#04x} is a short header's");
    let v2 = version.uses_v2_packet_types();
    match (r#type & 0x30) >> 4 {
        0 if v2 => QuicLongHeaderType::RETRY,
        0 => QuicLongHeaderType::INITIAL,
        1 if v2 => QuicLongHeaderType::INITIAL,
        1 => QuicLongHeaderType::ZERO_RTT_PROTECTED,
        2 if v2 => QuicLongHeaderType::ZERO_RTT_PROTECTED,
        2 => QuicLongHeaderType::HANDSHAKE,
        _ if v2 => QuicLongHeaderType::HANDSHAKE,
        _ => QuicLongHeaderType::RETRY,
    }
}

/// The packet number length a first byte's low two bits state: in the clear in gQUIC's long header, and once
/// header protection is removed in IETF QUIC's.
fn packet_number_length_from_type_byte(r#type: u8) -> QuicPacketNumberLength {
    match r#type & 0x03 {
        0 => QuicPacketNumberLength::PACKET_1BYTE_PACKET_NUMBER,
        1 => QuicPacketNumberLength::PACKET_2BYTE_PACKET_NUMBER,
        2 => QuicPacketNumberLength::PACKET_3BYTE_PACKET_NUMBER,
        _ => QuicPacketNumberLength::PACKET_4BYTE_PACKET_NUMBER,
    }
}

/// GetPacketNumberSpace: the packet number space of a packet with `header`, before it is decrypted. A header of a
/// packet that has none, which no caller passes, is a bug: None on the release arm.
fn get_packet_number_space(header: &QuicPacketHeader<'_>) -> Option<PacketNumberSpace> {
    match header.form {
        PacketHeaderFormat::IETF_QUIC_SHORT_HEADER_PACKET => {
            Some(PacketNumberSpace::APPLICATION_DATA)
        }
        PacketHeaderFormat::IETF_QUIC_LONG_HEADER_PACKET => match header.long_packet_type {
            QuicLongHeaderType::INITIAL => Some(PacketNumberSpace::INITIAL_DATA),
            QuicLongHeaderType::HANDSHAKE => Some(PacketNumberSpace::HANDSHAKE_DATA),
            QuicLongHeaderType::ZERO_RTT_PROTECTED => Some(PacketNumberSpace::APPLICATION_DATA),
            other => {
                apiclient_check::dfail!(&format!(
                    "Try to get packet number space of long header type: {other}"
                ));
                None
            }
        },
        PacketHeaderFormat::GOOGLE_QUIC_Q043_PACKET => {
            apiclient_check::dfail!("Try to get packet number space of Google QUIC packet");
            None
        }
    }
}

/// QuicUtils::GetPacketNumberSpace: the packet number space of a packet decrypted at `level`.
fn get_packet_number_space_of_level(level: EncryptionLevel) -> PacketNumberSpace {
    match level {
        EncryptionLevel::ENCRYPTION_INITIAL => PacketNumberSpace::INITIAL_DATA,
        EncryptionLevel::ENCRYPTION_HANDSHAKE => PacketNumberSpace::HANDSHAKE_DATA,
        EncryptionLevel::ENCRYPTION_ZERO_RTT | EncryptionLevel::ENCRYPTION_FORWARD_SECURE => {
            PacketNumberSpace::APPLICATION_DATA
        }
    }
}

/// GetEncryptionLevel: the level a packet with `header` is protected at. A header of a packet that is not
/// protected, which no caller passes, is a bug: None on the release arm.
fn get_encryption_level(header: &QuicPacketHeader<'_>) -> Option<EncryptionLevel> {
    match header.form {
        PacketHeaderFormat::IETF_QUIC_SHORT_HEADER_PACKET => {
            Some(EncryptionLevel::ENCRYPTION_FORWARD_SECURE)
        }
        PacketHeaderFormat::IETF_QUIC_LONG_HEADER_PACKET => match header.long_packet_type {
            QuicLongHeaderType::INITIAL => Some(EncryptionLevel::ENCRYPTION_INITIAL),
            QuicLongHeaderType::HANDSHAKE => Some(EncryptionLevel::ENCRYPTION_HANDSHAKE),
            QuicLongHeaderType::ZERO_RTT_PROTECTED => Some(EncryptionLevel::ENCRYPTION_ZERO_RTT),
            other => {
                apiclient_check::dfail!(&format!("No encryption used with type {other}"));
                None
            }
        },
        PacketHeaderFormat::GOOGLE_QUIC_Q043_PACKET => {
            apiclient_check::dfail!("Cannot determine EncryptionLevel from Google QUIC header");
            None
        }
    }
}

/// IsVersionNegotiation: whether `header` is a Version Negotiation packet's (RFC 9000 §17.2.1 Version Negotiation
/// Packet).
fn is_version_negotiation(header: &QuicPacketHeader<'_>) -> bool {
    header.form == PacketHeaderFormat::IETF_QUIC_LONG_HEADER_PACKET
        && header.long_packet_type == QuicLongHeaderType::VERSION_NEGOTIATION
}

/// What ParsePublicHeader reads of a packet's header, up to the long header's token; the connection IDs and the
/// token borrow from the packet.
#[derive(Clone, Debug, PartialEq)]
pub struct PublicHeader<'a> {
    pub first_byte: u8,
    pub format: PacketHeaderFormat,
    pub version_present: bool,
    /// Whether the long header's connection IDs carry length prefixes, as every IETF QUIC version's do.
    pub has_length_prefix: bool,
    pub version_label: QuicVersionLabel,
    pub parsed_version: ParsedQuicVersion,
    pub destination_connection_id: &'a [u8],
    pub source_connection_id: &'a [u8],
    /// INVALID_PACKET_TYPE for a short header and for a version this endpoint does not know.
    pub long_packet_type: QuicLongHeaderType,
    pub retry_token_length_length: QuicheVariableLengthIntegerLength,
    pub retry_token: &'a [u8],
}

/// PacketIsIetfQuic: whether a long header labelled `version_label` follows QUIC's invariants (RFC 8999), its
/// connection IDs length-prefixed. A version this endpoint does not know is taken to, except the old versions with
/// 4-bit connection ID lengths, old version negotiation probes and the PROX version, which `reader`'s next byte,
/// the one that would be the destination connection ID's length, tells apart.
fn packet_is_ietf_quic(
    reader: &QuicDataReader<'_>,
    parsed_version: ParsedQuicVersion,
    version_label: QuicVersionLabel,
    first_byte: u8,
) -> bool {
    if parsed_version.is_known() {
        return parsed_version.is_ietf_quic();
    }
    if quic_version_label_uses_4bit_connection_id_length(version_label) {
        return false;
    }
    if reader.is_done_reading() {
        return true;
    }
    let connection_id_length_byte = reader.peek_byte();
    // An older version negotiation probe of WriteClientVersionNegotiationProbePacket's.
    if first_byte == 0xc0
        && connection_id_length_byte & 0x0f == 0
        && connection_id_length_byte >= 0x50
        && version_label == 0xcabadaba
    {
        return false;
    }
    if connection_id_length_byte & 0x0f == 0
        && connection_id_length_byte >= 0x20
        && version_label == PROX_VERSION_LABEL
    {
        return false;
    }
    true
}

/// ParseLongHeaderConnectionIds: a long header's destination and source connection IDs, each after a length byte
/// when `has_length_prefix`, and otherwise after one byte holding both lengths in nibbles.
fn parse_long_header_connection_ids<'a>(
    reader: &mut QuicDataReader<'a>,
    has_length_prefix: bool,
    version_label: QuicVersionLabel,
) -> Result<(&'a [u8], &'a [u8]), &'static str> {
    if has_length_prefix {
        let Some(destination_connection_id) = reader.read_string_piece8() else {
            return Err("Unable to read destination connection ID.");
        };
        let Some(source_connection_id) = reader.read_string_piece8() else {
            // PROX does not follow the invariants, so what is read as the source connection ID's length may be a
            // payload byte; its source connection ID is then empty.
            if version_label == PROX_VERSION_LABEL {
                return Ok((destination_connection_id, &[]));
            }
            return Err("Unable to read source connection ID.");
        };
        return Ok((destination_connection_id, source_connection_id));
    }
    let Some(connection_id_lengths_byte) = reader.read_uint8() else {
        return Err("Unable to read connection ID lengths.");
    };
    let adjust = |length: u8| {
        if length == 0 {
            0
        } else {
            length + CONNECTION_ID_LENGTH_ADJUSTMENT
        }
    };
    let destination_connection_id_length =
        adjust((connection_id_lengths_byte & DESTINATION_CONNECTION_ID_LENGTH_MASK) >> 4);
    let source_connection_id_length =
        adjust(connection_id_lengths_byte & SOURCE_CONNECTION_ID_LENGTH_MASK);
    let Some(destination_connection_id) =
        reader.read_string_piece(usize::from(destination_connection_id_length))
    else {
        return Err("Unable to read destination connection ID.");
    };
    let Some(source_connection_id) =
        reader.read_string_piece(usize::from(source_connection_id_length))
    else {
        return Err("Unable to read source connection ID.");
    };
    Ok((destination_connection_id, source_connection_id))
}

/// ParsePublicHeader: an IETF header's first byte and, for a short header, its destination connection ID of
/// `expected_destination_connection_id_length` bytes, or for a long header (RFC 9000 §17.2 Long Header Packets)
/// its version, connection IDs, type and an Initial packet's token. It reads no further than what is not
/// protected. On failure, the detailed error; the error code is QUIC_INVALID_PACKET_HEADER. gQUIC's header
/// (ParsePublicHeaderGoogleQuic, quiche's ietf_format false) is not ported.
pub fn parse_public_header<'a>(
    reader: &mut QuicDataReader<'a>,
    expected_destination_connection_id_length: u8,
) -> Result<PublicHeader<'a>, &'static str> {
    let Some(first_byte) = reader.read_uint8() else {
        return Err("Unable to read first byte.");
    };
    let mut parsed = PublicHeader {
        first_byte,
        format: get_ietf_packet_header_format(first_byte),
        version_present: false,
        has_length_prefix: false,
        version_label: 0,
        parsed_version: unsupported_quic_version(),
        destination_connection_id: &[],
        source_connection_id: &[],
        long_packet_type: QuicLongHeaderType::INVALID_PACKET_TYPE,
        retry_token_length_length:
            QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0,
        retry_token: &[],
    };
    if parsed.format == PacketHeaderFormat::IETF_QUIC_SHORT_HEADER_PACKET {
        let Some(destination_connection_id) =
            reader.read_string_piece(usize::from(expected_destination_connection_id_length))
        else {
            return Err("Unable to read destination connection ID.");
        };
        parsed.destination_connection_id = destination_connection_id;
        return Ok(parsed);
    }
    parsed.version_present = true;
    // ProcessVersionLabel.
    let Some(version_label) = reader.read_uint32() else {
        return Err("Unable to read protocol version.");
    };
    parsed.version_label = version_label;
    if version_label == 0 {
        parsed.long_packet_type = QuicLongHeaderType::VERSION_NEGOTIATION;
    }
    parsed.parsed_version = parse_quic_version_label(version_label);
    parsed.has_length_prefix =
        packet_is_ietf_quic(reader, parsed.parsed_version, version_label, first_byte);
    (
        parsed.destination_connection_id,
        parsed.source_connection_id,
    ) = parse_long_header_connection_ids(reader, parsed.has_length_prefix, version_label)?;
    if !parsed.parsed_version.is_known() {
        // Nothing past the connection IDs is common to every version.
        return Ok(parsed);
    }
    parsed.long_packet_type = get_long_header_type(first_byte, parsed.parsed_version);
    // Only an IETF Initial packet carries a token (RFC 9000 §17.2.2 Initial Packet).
    if parsed.long_packet_type != QuicLongHeaderType::INITIAL
        || !parsed.parsed_version.is_ietf_quic()
    {
        return Ok(parsed);
    }
    let retry_token_length_length = reader.peek_var_int62_length();
    let Some(retry_token_length) = reader.read_var_int62() else {
        return Err("Unable to read retry token length.");
    };
    parsed.retry_token_length_length = retry_token_length_length;
    let Some(retry_token) = usize::try_from(retry_token_length)
        .ok()
        .and_then(|length| reader.read_string_piece(length))
    else {
        return Err("Unable to read retry token.");
    };
    parsed.retry_token = retry_token;
    Ok(parsed)
}

/// Which 1-RTT decrypter DecryptPayload opens a packet with.
enum OneRttKeyPhase {
    Current,
    Next,
    Previous,
}

/// The packet readers: ProcessPacket and what it calls, header protection removal and decryption, and the
/// decrypters with the key update they perform (RFC 9001 §6 Key Update).
impl QuicFramer {
    /// InstallDecrypter: `decrypter` decrypts at `level` from now on.
    pub fn install_decrypter(&mut self, level: EncryptionLevel, decrypter: Box<dyn QuicDecrypter>) {
        self.decrypter[level as usize] = Some(decrypter);
    }

    pub fn remove_decrypter(&mut self, level: EncryptionLevel) {
        self.decrypter[level as usize] = None;
    }

    pub fn has_decrypter_of_encryption_level(&self, level: EncryptionLevel) -> bool {
        self.decrypter[level as usize].is_some()
    }

    /// SetInitialObfuscators: the Initial level's crypters, keyed from `connection_id`, the client's first
    /// Destination Connection ID (RFC 9001 §5.2 Initial Secrets).
    pub fn set_initial_obfuscators(&mut self, connection_id: &QuicConnectionId) {
        let Some(crypters) =
            create_initial_obfuscators(self.perspective, self.version, connection_id)
        else {
            return;
        };
        self.encrypter[EncryptionLevel::ENCRYPTION_INITIAL as usize] = Some(crypters.encrypter);
        self.decrypter[EncryptionLevel::ENCRYPTION_INITIAL as usize] = Some(crypters.decrypter);
    }

    /// GetDecrypter.
    pub fn get_decrypter(&self, level: EncryptionLevel) -> Option<&dyn QuicDecrypter> {
        self.decrypter[level as usize].as_deref()
    }

    /// SetKeyUpdateSupportForConnection: whether a packet in the other key phase updates the 1-RTT keys.
    pub fn set_key_update_support_for_connection(&mut self, enabled: bool) {
        self.support_key_update_for_connection = enabled;
    }

    /// DiscardPreviousOneRttKeys: a packet of the previous key phase no longer decrypts (RFC 9001 §6.5 Receiving
    /// with Different Keys).
    pub fn discard_previous_one_rtt_keys(&mut self) {
        debug_assert!(self.support_key_update_for_connection);
        self.previous_decrypter = None;
    }

    /// PotentialPeerKeyUpdateAttemptCount: the packets since the last that decrypted, each of which claimed the
    /// next key phase.
    pub fn potential_peer_key_update_attempt_count(&self) -> QuicPacketCount {
        self.potential_peer_key_update_attempt_count
    }

    /// DoKeyUpdate: the 1-RTT keys move to the next key phase, made by `visitor`, the current decrypter kept as the
    /// previous one (RFC 9001 §6 Key Update). False when `visitor` cannot make the next keys, which is a bug.
    pub fn do_key_update(
        &mut self,
        visitor: &mut dyn QuicFramerVisitorInterface,
        reason: KeyUpdateReason,
    ) -> bool {
        debug_assert!(self.support_key_update_for_connection);
        if self.next_decrypter.is_none() {
            // A local key update makes the next decrypter here; a peer's made it when its packet arrived.
            self.next_decrypter = visitor.advance_keys_and_create_current_one_rtt_decrypter();
        }
        let next_encrypter = visitor.create_current_one_rtt_encrypter();
        let (Some(_), Some(next_encrypter)) = (&self.next_decrypter, next_encrypter) else {
            apiclient_check::dfail!("Failed to create next crypters");
            return false;
        };
        self.key_update_performed = true;
        self.current_key_phase_bit = !self.current_key_phase_bit;
        self.current_key_phase_first_received_packet_number.clear();
        let forward_secure = EncryptionLevel::ENCRYPTION_FORWARD_SECURE as usize;
        self.previous_decrypter = std::mem::replace(
            &mut self.decrypter[forward_secure],
            self.next_decrypter.take(),
        );
        self.encrypter[forward_secure] = Some(next_encrypter);
        visitor.on_key_update(reason);
        true
    }

    /// SetExpectedClientConnectionIdLength: the length of the client connection IDs a short header to this end
    /// carries, when this end is the client.
    pub fn set_expected_client_connection_id_length(&mut self, length: u8) {
        self.expected_client_connection_id_length = length;
    }

    /// GetExpectedServerConnectionIdLength.
    pub fn get_expected_server_connection_id_length(&self) -> u8 {
        self.expected_server_connection_id_length
    }

    pub fn set_drop_incoming_retry_packets(&mut self, drop_incoming_retry_packets: bool) {
        self.drop_incoming_retry_packets = drop_incoming_retry_packets;
    }

    /// EnableMultiplePacketNumberSpacesSupport: each packet number space decodes its packet numbers from its own
    /// largest (RFC 9000 §12.3 Packet Numbers). Enabling it twice, or once a packet was read, is a bug.
    pub fn enable_multiple_packet_number_spaces_support(&mut self) {
        if self.supports_multiple_packet_number_spaces {
            apiclient_check::dfail!("Multiple packet number spaces has already been enabled");
            return;
        }
        if self.largest_packet_number.is_initialized() {
            apiclient_check::dfail!(
                "Try to enable multiple packet number spaces support after any packet has been received."
            );
            return;
        }
        self.supports_multiple_packet_number_spaces = true;
    }

    /// ProcessPacket: reads `packet`, a datagram or a packet coalesced in one, telling `visitor` what it holds.
    /// False when it cannot be read or decrypted, which `error` and `detailed_error` state, or when
    /// on_unauthenticated_header stops it; quiche's Retry reader also fails a short Retry packet without an error.
    pub fn process_packet(
        &mut self,
        visitor: &mut dyn QuicFramerVisitorInterface,
        packet: &QuicEncryptedPacket<'_>,
    ) -> bool {
        let mut reader = QuicDataReader::new(packet.data());
        visitor.on_packet();
        let mut header = QuicPacketHeader::default();
        if !self.process_ietf_packet_header(&mut reader, &mut header) {
            debug_assert!(!self.detailed_error.is_empty());
            return self.raise_error(visitor, QuicErrorCode::QUIC_INVALID_PACKET_HEADER);
        }
        if !visitor.on_unauthenticated_public_header(&header) {
            return true;
        }
        if is_version_negotiation(&header) {
            if self.perspective == Perspective::IS_CLIENT {
                return self.process_version_negotiation_packet(visitor, &mut reader, &header);
            }
            self.set_detailed_error("Server received version negotiation packet.");
            return self.raise_error(
                visitor,
                QuicErrorCode::QUIC_INVALID_VERSION_NEGOTIATION_PACKET,
            );
        }
        if header.version_flag && header.version != self.version {
            if self.perspective == Perspective::IS_CLIENT {
                // Only a Version Negotiation packet may carry another version.
                self.set_detailed_error("Client received unexpected version.");
                return self.raise_error(visitor, QuicErrorCode::QUIC_PACKET_WRONG_VERSION);
            }
            if !visitor.on_protocol_version_mismatch(header.version) {
                return true;
            }
        }
        if header.long_packet_type == QuicLongHeaderType::RETRY {
            return self.process_retry_packet(visitor, &mut reader, &header);
        }
        if packet.length() as QuicByteCount <= MAX_INCOMING_PACKET_SIZE {
            let mut buffer = [0u8; MAX_INCOMING_PACKET_SIZE as usize];
            return self.process_ietf_data_packet(
                visitor,
                &mut reader,
                &mut header,
                packet,
                &mut buffer,
            );
        }
        // A longer packet decrypts into a buffer its own length, so that one which authenticates is refused as
        // too large rather than as undecryptable. It succeeds only as a client's stateless reset, whose size the
        // receiver does not bound (RFC 9000 §10.3 Stateless Reset), so quiche's QUIC_BUG_IF on that success is
        // not ported.
        let mut large_buffer = vec![0u8; packet.length()];
        self.process_ietf_data_packet(visitor, &mut reader, &mut header, packet, &mut large_buffer)
    }

    /// ProcessVersionNegotiationPacket (RFC 9000 §17.2.1 Version Negotiation Packet): the versions the server
    /// lists, those this endpoint knows of, at least one label read.
    fn process_version_negotiation_packet(
        &mut self,
        visitor: &mut dyn QuicFramerVisitorInterface,
        reader: &mut QuicDataReader<'_>,
        header: &QuicPacketHeader<'_>,
    ) -> bool {
        debug_assert_eq!(Perspective::IS_CLIENT, self.perspective);
        let mut packet = QuicVersionNegotiationPacket::new(
            get_server_connection_id_as_recipient(header, self.perspective).clone(),
        );
        loop {
            let Some(version_label) = reader.read_uint32() else {
                self.set_detailed_error("Unable to read supported version in negotiation.");
                return self.raise_error(
                    visitor,
                    QuicErrorCode::QUIC_INVALID_VERSION_NEGOTIATION_PACKET,
                );
            };
            let parsed_version = parse_quic_version_label(version_label);
            if parsed_version != unsupported_quic_version() {
                packet.versions.push(parsed_version);
            }
            if reader.is_done_reading() {
                break;
            }
        }
        visitor.on_version_negotiation_packet(&packet);
        true
    }

    /// ProcessRetryPacket (RFC 9000 §17.2.5 Retry Packet): the token and the Retry Integrity Tag after it, which
    /// the visitor checks. Unless retries are dropped, a packet too short for both fails without an error code.
    fn process_retry_packet(
        &mut self,
        visitor: &mut dyn QuicFramerVisitorInterface,
        reader: &mut QuicDataReader<'_>,
        header: &QuicPacketHeader<'_>,
    ) -> bool {
        debug_assert_eq!(Perspective::IS_CLIENT, self.perspective);
        if self.drop_incoming_retry_packets {
            return true;
        }
        let bytes_remaining = reader.bytes_remaining();
        if bytes_remaining <= RETRY_INTEGRITY_TAG_LENGTH {
            self.set_detailed_error("Retry packet too short to parse integrity tag.");
            return false;
        }
        let Some(retry_token) =
            reader.read_string_piece(bytes_remaining - RETRY_INTEGRITY_TAG_LENGTH)
        else {
            self.set_detailed_error("Failed to read retry token.");
            return false;
        };
        let retry_without_tag = reader.previously_read_payload();
        let integrity_tag = reader.read_remaining_payload();
        debug_assert_eq!(integrity_tag.len(), RETRY_INTEGRITY_TAG_LENGTH);
        visitor.on_retry_packet(
            QuicConnectionId::default(),
            header.source_connection_id.clone(),
            retry_token,
            integrity_tag,
            retry_without_tag,
        );
        true
    }

    /// MaybeProcessCoalescedPacket: the bytes after the `remaining_bytes_length` left in `encrypted_reader` that
    /// `header`'s Length leaves out go to the visitor as a coalesced packet when its header reads and names the same
    /// destination connection ID (RFC 9000 §12.2 Coalescing Packets). Otherwise they are dropped: an endpoint may
    /// pad its Initial packets with bytes that are no packet.
    fn maybe_process_coalesced_packet(
        &mut self,
        visitor: &mut dyn QuicFramerVisitorInterface,
        encrypted_reader: &QuicDataReader<'_>,
        remaining_bytes_length: u64,
        header: &QuicPacketHeader<'_>,
    ) {
        if header.remaining_packet_length >= remaining_bytes_length {
            return;
        }
        let remaining_data = encrypted_reader.peek_remaining_payload();
        debug_assert_eq!(remaining_data.len() as u64, remaining_bytes_length);
        let coalesced_data = &remaining_data[header.remaining_packet_length as usize..];
        let mut coalesced_reader = QuicDataReader::new(coalesced_data);
        let mut coalesced_header = QuicPacketHeader::default();
        if !self.process_ietf_packet_header(&mut coalesced_reader, &mut coalesced_header) {
            return;
        }
        if coalesced_header.destination_connection_id != header.destination_connection_id {
            return;
        }
        visitor.on_coalesced_packet(&QuicEncryptedPacket::new(coalesced_data));
    }

    /// MaybeProcessIetfLength: an Initial, 0-RTT or Handshake packet's Length, which ends `encrypted_reader` at
    /// the packet's end, the bytes after it handed on as a coalesced packet.
    fn maybe_process_ietf_length(
        &mut self,
        visitor: &mut dyn QuicFramerVisitorInterface,
        encrypted_reader: &mut QuicDataReader<'_>,
        header: &mut QuicPacketHeader<'_>,
    ) -> bool {
        if !version_is_ietf_quic(header.version.transport_version)
            || header.form != PacketHeaderFormat::IETF_QUIC_LONG_HEADER_PACKET
            || !matches!(
                header.long_packet_type,
                QuicLongHeaderType::INITIAL
                    | QuicLongHeaderType::HANDSHAKE
                    | QuicLongHeaderType::ZERO_RTT_PROTECTED
            )
        {
            return true;
        }
        header.length_length = encrypted_reader.peek_var_int62_length();
        let Some(remaining_packet_length) = encrypted_reader.read_var_int62() else {
            self.set_detailed_error("Unable to read long header payload length.");
            return self.raise_error(visitor, QuicErrorCode::QUIC_INVALID_PACKET_HEADER);
        };
        header.remaining_packet_length = remaining_packet_length;
        let remaining_bytes_length = encrypted_reader.bytes_remaining() as u64;
        if header.remaining_packet_length > remaining_bytes_length {
            self.set_detailed_error("Long header payload length longer than packet.");
            return self.raise_error(visitor, QuicErrorCode::QUIC_INVALID_PACKET_HEADER);
        }
        self.maybe_process_coalesced_packet(
            visitor,
            encrypted_reader,
            remaining_bytes_length,
            header,
        );
        if !encrypted_reader.truncate_remaining(header.remaining_packet_length as usize) {
            self.set_detailed_error("Length TruncateRemaining failed.");
            apiclient_check::dfail!("Length TruncateRemaining failed.");
            return self.raise_error(visitor, QuicErrorCode::QUIC_INVALID_PACKET_HEADER);
        }
        true
    }

    /// ProcessIetfDataPacket: removes an Initial, 0-RTT, Handshake or 1-RTT packet's header protection, decrypts
    /// it into `decrypted_buffer` and reads its frames (RFC 9001 §5.5 Receiving Protected Packets). A client's
    /// short header packet that does not decrypt is a stateless reset when it ends in the peer's token.
    fn process_ietf_data_packet<'a>(
        &mut self,
        visitor: &mut dyn QuicFramerVisitorInterface,
        encrypted_reader: &mut QuicDataReader<'a>,
        header: &mut QuicPacketHeader<'a>,
        packet: &QuicEncryptedPacket<'_>,
        decrypted_buffer: &mut [u8],
    ) -> bool {
        debug_assert!(!header.has_possible_stateless_reset_token);
        header.length_length = QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0;
        header.remaining_packet_length = 0;
        if header.form == PacketHeaderFormat::IETF_QUIC_SHORT_HEADER_PACKET
            && self.perspective == Perspective::IS_CLIENT
        {
            // A stateless reset ends in its token (RFC 9000 §10.3.1 Detecting a Stateless Reset).
            let remaining = encrypted_reader.peek_remaining_payload();
            if let Some(token) = remaining
                .len()
                .checked_sub(STATELESS_RESET_TOKEN_LENGTH)
                .map(|start| &remaining[start..])
            {
                header.has_possible_stateless_reset_token = true;
                header.possible_stateless_reset_token.copy_from_slice(token);
            }
        }
        if !self.maybe_process_ietf_length(visitor, encrypted_reader, header) {
            return false;
        }

        let base_packet_number = if self.supports_multiple_packet_number_spaces {
            let Some(pn_space) = get_packet_number_space(header) else {
                return self.raise_error(visitor, QuicErrorCode::QUIC_INVALID_PACKET_HEADER);
            };
            self.largest_decrypted_packet_numbers[pn_space as usize]
        } else {
            self.largest_packet_number
        };
        let Some(expected_decryption_level) = get_encryption_level(header) else {
            return self.raise_error(visitor, QuicErrorCode::QUIC_INVALID_PACKET_HEADER);
        };
        let mut full_packet_number = 0;
        let mut associated_data = Vec::new();
        let version = self.version;
        let hp_removed = match self.decrypter[expected_decryption_level as usize].as_deref_mut() {
            Some(decrypter) => Self::remove_header_protection(
                encrypted_reader,
                packet,
                decrypter,
                version,
                base_packet_number,
                header,
                &mut full_packet_number,
                &mut associated_data,
            ),
            None => false,
        };
        if !hp_removed {
            if self.is_ietf_stateless_reset_packet(visitor, header) {
                visitor.on_authenticated_ietf_stateless_reset_packet();
                return true;
            }
            let has_decryption_key =
                self.has_decrypter_of_encryption_level(expected_decryption_level);
            visitor.on_undecryptable_packet(
                &QuicEncryptedPacket::new(encrypted_reader.full_payload()),
                expected_decryption_level,
                has_decryption_key,
            );
            self.set_detailed_error(format!(
                "Unable to decrypt {} header protection{}.",
                encryption_level_to_string(expected_decryption_level),
                if has_decryption_key {
                    ""
                } else {
                    " (missing key)"
                }
            ));
            return self.raise_error(visitor, QuicErrorCode::QUIC_DECRYPTION_FAILURE);
        }
        header.packet_number = QuicPacketNumber::new(full_packet_number);

        if !visitor.on_unauthenticated_header(header) {
            self.set_detailed_error("Visitor asked to stop processing of unauthenticated header.");
            return false;
        }

        let encrypted = encrypted_reader.read_remaining_payload();
        let Some((decrypted_length, decrypted_level)) = self.decrypt_payload(
            visitor,
            packet.length(),
            encrypted,
            &associated_data,
            header,
            decrypted_buffer,
        ) else {
            if self.is_ietf_stateless_reset_packet(visitor, header) {
                visitor.on_authenticated_ietf_stateless_reset_packet();
                return true;
            }
            let has_decryption_key =
                self.has_decrypter_of_encryption_level(expected_decryption_level);
            visitor.on_undecryptable_packet(
                &QuicEncryptedPacket::new(encrypted_reader.full_payload()),
                expected_decryption_level,
                has_decryption_key,
            );
            self.set_detailed_error(format!(
                "Unable to decrypt {} payload with reconstructed packet number {} (largest decrypted was {}){}.",
                encryption_level_to_string(expected_decryption_level),
                header.packet_number,
                base_packet_number,
                if has_decryption_key { "" } else { " (missing key)" }
            ));
            return self.raise_error(visitor, QuicErrorCode::QUIC_DECRYPTION_FAILURE);
        };

        if packet.length() as QuicByteCount > MAX_INCOMING_PACKET_SIZE {
            self.set_detailed_error("Packet too large.");
            return self.raise_error(visitor, QuicErrorCode::QUIC_PACKET_TOO_LARGE);
        }

        // The largest packet number moves only once the packet is authenticated.
        if self.supports_multiple_packet_number_spaces {
            self.largest_decrypted_packet_numbers
                [get_packet_number_space_of_level(decrypted_level) as usize]
                .update_max(header.packet_number);
        } else {
            self.largest_packet_number.update_max(header.packet_number);
        }

        if !visitor.on_packet_header(header) {
            return true;
        }

        let mut reader = QuicDataReader::new(&decrypted_buffer[..decrypted_length]);
        self.current_received_frame_type = 0;
        self.previously_received_frame_type = 0;
        let frames_read = self.process_ietf_frame_data(
            visitor,
            &mut reader,
            expected_decryption_level,
            decrypted_level,
        );
        self.current_received_frame_type = 0;
        self.previously_received_frame_type = 0;
        if !frames_read {
            debug_assert_ne!(QuicErrorCode::QUIC_NO_ERROR, self.error);
            debug_assert!(!self.detailed_error.is_empty());
            return false;
        }
        visitor.on_packet_complete();
        true
    }

    /// IsIetfStatelessResetPacket: whether `header`, a short header's, ends in the peer's stateless reset token.
    pub fn is_ietf_stateless_reset_packet(
        &self,
        visitor: &dyn QuicFramerVisitorInterface,
        header: &QuicPacketHeader<'_>,
    ) -> bool {
        if header.has_possible_stateless_reset_token && self.perspective != Perspective::IS_CLIENT {
            apiclient_check::dfail!(
                "has_possible_stateless_reset_token can only be true at client side."
            );
        }
        header.form == PacketHeaderFormat::IETF_QUIC_SHORT_HEADER_PACKET
            && header.has_possible_stateless_reset_token
            && visitor.is_valid_stateless_reset_token(&header.possible_stateless_reset_token)
    }

    /// ProcessIetfPacketHeader: the header up to what header protection covers, through ParsePublicHeader, with
    /// its connection IDs' lengths and the fixed bit checked (RFC 9000 §17 Packet Formats). False, with the
    /// detailed error set, when it cannot be read or is invalid. quiche's arm for a framer whose own version is
    /// gQUIC (ProcessIetfHeaderTypeByte, ProcessAndValidateIetfConnectionIdLength) is not ported.
    fn process_ietf_packet_header<'a>(
        &mut self,
        reader: &mut QuicDataReader<'a>,
        header: &mut QuicPacketHeader<'a>,
    ) -> bool {
        let expected_destination_connection_id_length = match self.perspective {
            Perspective::IS_CLIENT => self.expected_client_connection_id_length,
            Perspective::IS_SERVER => self.expected_server_connection_id_length,
        };
        let parsed = match parse_public_header(reader, expected_destination_connection_id_length) {
            Ok(parsed) => parsed,
            Err(detailed_error) => {
                self.set_detailed_error(detailed_error);
                return false;
            }
        };
        header.type_byte = parsed.first_byte;
        header.form = parsed.format;
        header.version_flag = parsed.version_present;
        header.version = parsed.parsed_version;
        header.long_packet_type = parsed.long_packet_type;
        header.retry_token_length_length = parsed.retry_token_length_length;
        header.retry_token = parsed.retry_token;
        header.destination_connection_id = QuicConnectionId::new(parsed.destination_connection_id);
        header.source_connection_id = QuicConnectionId::new(parsed.source_connection_id);
        header.destination_connection_id_included = QuicConnectionIdIncluded::CONNECTION_ID_PRESENT;
        header.source_connection_id_included = if header.version_flag {
            QuicConnectionIdIncluded::CONNECTION_ID_PRESENT
        } else {
            QuicConnectionIdIncluded::CONNECTION_ID_ABSENT
        };

        if !self.validate_received_connection_ids(header) {
            return false;
        }
        if header.version_flag
            && header.long_packet_type != QuicLongHeaderType::VERSION_NEGOTIATION
            && header.type_byte & FLAGS_FIXED_BIT == 0
        {
            self.set_detailed_error("Fixed bit is 0 in long header.");
            return false;
        }
        if !header.version_flag && header.type_byte & FLAGS_FIXED_BIT == 0 {
            self.set_detailed_error("Fixed bit is 0 in short header.");
            return false;
        }
        if !header.version_flag {
            header.spin_bit = header.type_byte & FLAGS_SPIN_BIT != 0;
            return true;
        }
        if header.long_packet_type == QuicLongHeaderType::RETRY {
            if self.perspective == Perspective::IS_SERVER {
                self.set_detailed_error("Client-initiated RETRY is invalid.");
                return false;
            }
            return true;
        }
        // A gQUIC long header states its packet number length in the clear.
        if header.version.is_known() && !header.version.is_ietf_quic() {
            header.packet_number_length = packet_number_length_from_type_byte(header.type_byte);
        }
        true
    }

    /// ValidateReceivedConnectionIds: the connection IDs a header carries are valid for the framer's version. A
    /// short header carries only the recipient's own.
    fn validate_received_connection_ids(&mut self, header: &QuicPacketHeader<'_>) -> bool {
        let short_header = header.form == PacketHeaderFormat::IETF_QUIC_SHORT_HEADER_PACKET;
        if !(self.perspective == Perspective::IS_CLIENT && short_header)
            && !is_connection_id_valid_for_version(
                get_server_connection_id_as_recipient(header, self.perspective),
                self.version.transport_version,
            )
        {
            self.set_detailed_error("Received server connection ID with invalid length.");
            return false;
        }
        if !(self.perspective == Perspective::IS_SERVER && short_header)
            && !is_connection_id_valid_for_version(
                get_client_connection_id_as_recipient(header, self.perspective),
                self.version.transport_version,
            )
        {
            self.set_detailed_error("Received client connection ID with invalid length.");
            return false;
        }
        true
    }

    /// RemoveHeaderProtection (RFC 9001 §5.4 Header Protection): unmasks the first byte's low bits, 4 of a long
    /// header's and 5 of a short header's, and the packet number after it in `reader`, with the mask `decrypter`
    /// makes from the ciphertext 4 bytes after the packet number starts (§5.4.2 Header Protection Sample). The
    /// full packet number is decoded from `base_packet_number` into `full_packet_number`, and the unmasked header
    /// goes to `associated_data`. False when there is no sample or mask, or the packet number is cut off.
    #[allow(clippy::too_many_arguments)]
    fn remove_header_protection(
        reader: &mut QuicDataReader<'_>,
        packet: &QuicEncryptedPacket<'_>,
        decrypter: &mut dyn QuicDecrypter,
        version: ParsedQuicVersion,
        base_packet_number: QuicPacketNumber,
        header: &mut QuicPacketHeader<'_>,
        full_packet_number: &mut u64,
        associated_data: &mut Vec<u8>,
    ) -> bool {
        let mut sample_reader = QuicDataReader::new(reader.peek_remaining_payload());
        if sample_reader.read_string_piece(4).is_none() {
            return false;
        }
        let mask = decrypter.generate_header_protection_mask(&mut sample_reader);
        let Some((&mask_byte, pn_mask)) = mask.split_first() else {
            return false;
        };
        let bitmask = if is_long_header(header.type_byte) {
            0x0f
        } else {
            0x1f
        };
        header.type_byte ^= mask_byte & bitmask;
        header.packet_number_length = packet_number_length_from_type_byte(header.type_byte);
        let packet_number_length = header.packet_number_length as usize;

        let mut pn_buffer = [0u8; QuicPacketNumberLength::IETF_MAX_PACKET_NUMBER_LENGTH as usize];
        for (i, unmasked) in pn_buffer[..packet_number_length].iter_mut().enumerate() {
            let Some(&pn_mask_byte) = pn_mask.get(i) else {
                return false;
            };
            let Some(protected_pn_byte) = reader.read_uint8() else {
                return false;
            };
            *unmasked = protected_pn_byte ^ pn_mask_byte;
        }
        let Some(wire_packet_number) = QuicDataReader::new(&pn_buffer[..packet_number_length])
            .read_bytes_to_uint64(packet_number_length)
        else {
            return false;
        };
        *full_packet_number = calculate_packet_number_from_wire(
            header.packet_number_length,
            base_packet_number,
            wire_packet_number,
        );

        // The associated data is the header as sent, its first byte and packet number unmasked.
        let start_of_encrypted_data = get_start_of_encrypted_data_with_lengths(
            version.transport_version,
            get_included_destination_connection_id_length(header),
            get_included_source_connection_id_length(header),
            header.version_flag,
            header.packet_number_length,
            header.retry_token_length_length,
            header.retry_token.len() as QuicByteCount,
            header.length_length,
        );
        let Some(ad) = packet.data().get(..start_of_encrypted_data) else {
            apiclient_check::dfail!(&format!(
                "the header's {start_of_encrypted_data} bytes are past the packet's {}",
                packet.length()
            ));
            return false;
        };
        if ad.len() < 1 + packet_number_length {
            return false;
        }
        associated_data.clear();
        associated_data.extend_from_slice(ad);
        associated_data[0] = header.type_byte;
        let pn_start = associated_data.len() - packet_number_length;
        associated_data[pn_start..].copy_from_slice(&pn_buffer[..packet_number_length]);
        true
    }

    /// DecryptPayload: `encrypted` decrypted into `decrypted_buffer` at the level of `header`'s packet,
    /// `associated_data` authenticated. A short header in the other key phase opens with the next key phase's
    /// decrypter, and a key update follows once it decrypts, when it is newer than the first packet of the
    /// current phase or no update was made yet; an older one opens with the previous phase's (RFC 9001 §6.5
    /// Receiving with Different Keys). The plaintext's length and level, or None.
    fn decrypt_payload(
        &mut self,
        visitor: &mut dyn QuicFramerVisitorInterface,
        udp_packet_length: usize,
        encrypted: &[u8],
        associated_data: &[u8],
        header: &QuicPacketHeader<'_>,
        decrypted_buffer: &mut [u8],
    ) -> Option<(usize, EncryptionLevel)> {
        let level = get_encryption_level(header)?;
        self.decrypter[level as usize].as_ref()?;
        let mut key_phase = false;
        let mut key_phase_parsed = false;
        let mut attempt_key_update = false;
        let mut key_phase_decrypter = OneRttKeyPhase::Current;
        if self.support_key_update_for_connection
            && header.form == PacketHeaderFormat::IETF_QUIC_SHORT_HEADER_PACKET
        {
            debug_assert_eq!(level, EncryptionLevel::ENCRYPTION_FORWARD_SECURE);
            key_phase = header.type_byte & FLAGS_KEY_PHASE_BIT != 0;
            key_phase_parsed = true;
            if key_phase != self.current_key_phase_bit {
                let first = self.current_key_phase_first_received_packet_number;
                if (first.is_initialized() && header.packet_number > first)
                    || (!first.is_initialized() && !self.key_update_performed)
                {
                    if self.next_decrypter.is_none() {
                        self.next_decrypter =
                            visitor.advance_keys_and_create_current_one_rtt_decrypter();
                        if self.next_decrypter.is_none() {
                            apiclient_check::dfail!("Failed to create next_decrypter");
                            return None;
                        }
                    }
                    attempt_key_update = true;
                    self.potential_peer_key_update_attempt_count += 1;
                    key_phase_decrypter = OneRttKeyPhase::Next;
                } else if self.previous_decrypter.is_some() {
                    key_phase_decrypter = OneRttKeyPhase::Previous;
                } else {
                    // A packet of the previous phase whose keys were discarded.
                    return None;
                }
            }
        }
        let decrypter = match key_phase_decrypter {
            OneRttKeyPhase::Current => self.decrypter[level as usize].as_deref_mut(),
            OneRttKeyPhase::Next => self.next_decrypter.as_deref_mut(),
            OneRttKeyPhase::Previous => self.previous_decrypter.as_deref_mut(),
        }?;
        let decrypted_length = decrypter.decrypt_packet(
            header.packet_number.to_uint64(),
            associated_data,
            encrypted,
            decrypted_buffer,
        )?;
        visitor.on_decrypted_packet(udp_packet_length, level);
        let first = self.current_key_phase_first_received_packet_number;
        if level == EncryptionLevel::ENCRYPTION_ZERO_RTT
            && first.is_initialized()
            && header.packet_number > first
        {
            self.set_detailed_error(format!(
                "Decrypted a 0-RTT packet with a packet number {} which is higher than a 1-RTT packet number {first}",
                header.packet_number
            ));
            self.raise_error(
                visitor,
                QuicErrorCode::QUIC_INVALID_0RTT_PACKET_NUMBER_OUT_OF_ORDER,
            );
            return None;
        }
        self.potential_peer_key_update_attempt_count = 0;
        if attempt_key_update {
            if !self.do_key_update(visitor, KeyUpdateReason::kRemote) {
                self.set_detailed_error("Key update failed due to internal error");
                self.raise_error(visitor, QuicErrorCode::QUIC_INTERNAL_ERROR);
                return None;
            }
            debug_assert_eq!(self.current_key_phase_bit, key_phase);
        }
        // The first packet of the current phase is known only once one arrives, a local update among them.
        if key_phase_parsed
            && !self
                .current_key_phase_first_received_packet_number
                .is_initialized()
            && key_phase == self.current_key_phase_bit
        {
            self.current_key_phase_first_received_packet_number = header.packet_number;
            visitor.on_decrypted_first_packet_in_key_phase();
        }
        Some((decrypted_length, level))
    }
}

/// `data_producer` for one frame's write.
fn reborrow<'b>(
    data_producer: &'b mut Option<&mut dyn QuicStreamFrameDataProducer>,
) -> Option<&'b mut dyn QuicStreamFrameDataProducer> {
    match data_producer {
        Some(data_producer) => Some(&mut **data_producer),
        None => None,
    }
}

/// The frame writers and the sizes that depend on the framer's state.
impl QuicFramer {
    /// RaiseError on the write path: records `error` and fails. A frame that cannot be written is this endpoint's
    /// own bug, which the writers report as a DFAIL; the caller, seeing the write fail, closes the connection, so
    /// no visitor is told here.
    fn raise_write_error(&mut self, error: QuicErrorCode) -> bool {
        self.error = error;
        false
    }

    /// GetSerializedFrameLength: how many of `free_bytes` `frame` takes when written; 0 when it does not fit and
    /// cannot be truncated, which only the first frame of a packet may be, and only an ACK frame, down to its
    /// minimum. A PADDING frame takes what it asks for, or all of `free_bytes`. quiche's packet number length
    /// parameter is not taken: only gQUIC's STOP_WAITING size reads it.
    pub fn get_serialized_frame_length(
        &self,
        frame: &QuicFrame<'_>,
        free_bytes: usize,
        first_frame: bool,
        last_frame: bool,
    ) -> usize {
        if let QuicFrame::Padding(padding) = frame {
            // -1, and any other negative count, pads to the end of the packet.
            return usize::try_from(padding.num_padding_bytes)
                .map_or(free_bytes, |n| n.min(free_bytes));
        }
        let frame_len = self.compute_frame_length(frame, last_frame);
        if frame_len <= free_bytes {
            // The frame fits; an ACK frame is not truncated.
            return frame_len;
        }
        if !first_frame {
            return 0;
        }
        let can_truncate = matches!(frame, QuicFrame::Ack(ack)
            if free_bytes >= get_min_ack_frame_size(ack, self.local_ack_delay_exponent));
        if can_truncate { free_bytes } else { 0 }
    }

    /// ComputeFrameLength: the bytes `frame` takes written whole; a PADDING frame's are its caller's to decide.
    fn compute_frame_length(&self, frame: &QuicFrame<'_>, last_frame_in_packet: bool) -> usize {
        match frame {
            QuicFrame::Stream(f) => {
                get_min_stream_frame_size(
                    f.stream_id,
                    f.offset,
                    last_frame_in_packet,
                    usize::from(f.data_length),
                ) + usize::from(f.data_length)
            }
            QuicFrame::Crypto(f) => {
                get_min_crypto_frame_size(f.offset, f.data_length) + usize::from(f.data_length)
            }
            QuicFrame::Ack(f) => self.get_ack_frame_size(f),
            // An MTU discovery frame is written as a PING.
            QuicFrame::MtuDiscovery(_) => QUIC_FRAME_TYPE_SIZE,
            QuicFrame::Datagram(f) => {
                get_datagram_frame_size(last_frame_in_packet, u64::from(f.datagram_length))
            }
            QuicFrame::Padding(_) => {
                apiclient_check::dfail!("a PADDING frame's length is its caller's to compute");
                0
            }
            _ => get_retransmittable_control_frame_size(frame),
        }
    }

    /// GetAckFrameSize, whose IETF arm is GetIetfAckFrameSize: the bytes of `frame` with every ACK range, which
    /// AppendIetfAckFrameAndTypeByte writes when they fit.
    fn get_ack_frame_size(&self, frame: &QuicAckFrame) -> usize {
        debug_assert!(
            !frame.packets.empty(),
            "the size of an ACK frame with no packets"
        );
        let largest_acked = largest_acked(frame);
        let mut ack_frame_size =
            var_int62_len(select_ack_frame_type(frame.ecn_counters.is_some()).0)
                + var_int62_len(largest_acked.to_uint64())
                + var_int62_len(ack_delay_field(frame, self.local_ack_delay_exponent));
        if frame.packets.empty() || frame.packets.max() != largest_acked {
            // Writing the frame fails, and the connection closes.
            apiclient_check::dfail!("Malformed ack frame");
            return ack_frame_size;
        }
        ack_frame_size += var_int62_len(frame.packets.num_intervals() as u64 - 1);
        let mut iter = frame.packets.iter().rev();
        let first = iter.next().expect("the packets are not empty");
        let first_length: u64 = first.length();
        ack_frame_size += var_int62_len(first_length - 1);
        let mut previous_smallest = *first.min();
        for interval in iter {
            let gap = previous_smallest - *interval.max() - 1;
            let ack_range: u64 = interval.length();
            ack_frame_size += var_int62_len(gap) + var_int62_len(ack_range - 1);
            previous_smallest = *interval.min();
        }
        ack_frame_size + ack_ecn_count_size(frame)
    }

    /// AppendIetfFrames: writes `frames` in order, the last one without a length field where its type allows;
    /// the bytes written, or 0 when a frame does not fit or cannot be written. A STREAM or CRYPTO frame without
    /// data of its own takes it from `data_producer`.
    pub fn append_ietf_frames(
        &mut self,
        frames: &[QuicFrame<'_>],
        writer: &mut QuicDataWriter<'_>,
        mut data_producer: Option<&mut dyn QuicStreamFrameDataProducer>,
    ) -> usize {
        for (i, frame) in frames.iter().enumerate() {
            let last_frame_in_packet = i == frames.len() - 1;
            if !self.append_ietf_frame_type(frame, last_frame_in_packet, writer) {
                apiclient_check::dfail!(&format!(
                    "AppendIetfFrameType failed: {}",
                    self.detailed_error
                ));
                return 0;
            }
            let appended = match frame {
                QuicFrame::Padding(f) => self.append_padding_frame(f, writer),
                QuicFrame::Stream(f) => self.append_ietf_stream_frame(
                    f,
                    last_frame_in_packet,
                    writer,
                    reborrow(&mut data_producer),
                ),
                QuicFrame::Ack(f) => self.append_ietf_ack_frame_and_type_byte(f, writer),
                // An MTU discovery frame is written as a PING, which has no payload.
                QuicFrame::MtuDiscovery(_) | QuicFrame::Ping(_) => true,
                QuicFrame::RstStream(f) => self.append_ietf_reset_stream_frame(f, writer),
                QuicFrame::ConnectionClose(f) => self.append_ietf_connection_close_frame(f, writer),
                // A connection-level update is MAX_DATA, a stream's MAX_STREAM_DATA.
                QuicFrame::WindowUpdate(f) if f.stream_id == INVALID_STREAM_ID => {
                    self.append_max_data_frame(f, writer)
                }
                QuicFrame::WindowUpdate(f) => self.append_max_stream_data_frame(f, writer),
                QuicFrame::Blocked(f) => self.append_blocked_frame(f, writer),
                QuicFrame::MaxStreams(f) => self.append_max_streams_frame(f, writer),
                QuicFrame::StreamsBlocked(f) => self.append_streams_blocked_frame(f, writer),
                QuicFrame::NewConnectionId(f) => self.append_new_connection_id_frame(f, writer),
                QuicFrame::RetireConnectionId(f) => {
                    self.append_retire_connection_id_frame(f, writer)
                }
                QuicFrame::NewToken(f) => self.append_new_token_frame(f, writer),
                QuicFrame::StopSending(f) => self.append_stop_sending_frame(f, writer),
                QuicFrame::PathChallenge(f) => self.append_path_challenge_frame(f, writer),
                QuicFrame::PathResponse(f) => self.append_path_response_frame(f, writer),
                QuicFrame::Datagram(f) => {
                    Self::append_datagram_frame_and_type_byte(f, last_frame_in_packet, writer)
                }
                QuicFrame::Crypto(f) => {
                    self.append_crypto_frame(f, writer, reborrow(&mut data_producer))
                }
                // HANDSHAKE_DONE and IMMEDIATE_ACK have no payload.
                QuicFrame::HandshakeDone(_) | QuicFrame::ImmediateAck(_) => true,
                QuicFrame::AckFrequency(f) => self.append_ack_frequency_frame(f, writer),
                QuicFrame::ResetStreamAt(f) => {
                    if !self.process_reset_stream_at {
                        apiclient_check::dfail!(
                            "Requested serialization of RESET_STREAM_AT_FRAME while it is not explicitly \
                             enabled in the framer"
                        );
                    }
                    self.append_reset_stream_at_frame(f, writer)
                }
            };
            if !appended {
                apiclient_check::dfail!(&format!(
                    "Appending {} failed: {}",
                    frame.frame_type(),
                    self.detailed_error
                ));
                return 0;
            }
        }
        writer.length()
    }

    /// AppendIetfFrameType, which is AppendTypeByte under RFCv1: `frame`'s type as a variable-length integer.
    /// An ACK or DATAGRAM frame's writer writes its own type, which its fields decide.
    pub fn append_ietf_frame_type(
        &mut self,
        frame: &QuicFrame<'_>,
        last_frame_in_packet: bool,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        type T = QuicIetfFrameType;
        let type_byte = match frame {
            QuicFrame::Padding(_) => T::IETF_PADDING,
            QuicFrame::RstStream(_) => T::IETF_RST_STREAM,
            QuicFrame::ConnectionClose(f) => match f.close_type {
                QuicConnectionCloseType::IETF_QUIC_APPLICATION_CONNECTION_CLOSE => {
                    T::IETF_APPLICATION_CLOSE
                }
                QuicConnectionCloseType::IETF_QUIC_TRANSPORT_CONNECTION_CLOSE => {
                    T::IETF_CONNECTION_CLOSE
                }
                QuicConnectionCloseType::GOOGLE_QUIC_CONNECTION_CLOSE => {
                    self.set_detailed_error(format!(
                        "Invalid QuicConnectionCloseFrame type: {}",
                        f.close_type as u8
                    ));
                    return self.raise_write_error(QuicErrorCode::QUIC_INTERNAL_ERROR);
                }
            },
            QuicFrame::WindowUpdate(f) if f.stream_id == INVALID_STREAM_ID => T::IETF_MAX_DATA,
            QuicFrame::WindowUpdate(_) => T::IETF_MAX_STREAM_DATA,
            QuicFrame::Blocked(f) if f.stream_id == INVALID_STREAM_ID => T::IETF_DATA_BLOCKED,
            QuicFrame::Blocked(_) => T::IETF_STREAM_DATA_BLOCKED,
            // An MTU discovery frame is a PING on the wire.
            QuicFrame::Ping(_) | QuicFrame::MtuDiscovery(_) => T::IETF_PING,
            QuicFrame::Stream(f) => QuicIetfFrameType(u64::from(get_ietf_stream_frame_type_byte(
                f,
                last_frame_in_packet,
            ))),
            QuicFrame::Ack(_) | QuicFrame::Datagram(_) => return true,
            QuicFrame::NewConnectionId(_) => T::IETF_NEW_CONNECTION_ID,
            QuicFrame::RetireConnectionId(_) => T::IETF_RETIRE_CONNECTION_ID,
            QuicFrame::NewToken(_) => T::IETF_NEW_TOKEN,
            QuicFrame::MaxStreams(f) if f.unidirectional => T::IETF_MAX_STREAMS_UNIDIRECTIONAL,
            QuicFrame::MaxStreams(_) => T::IETF_MAX_STREAMS_BIDIRECTIONAL,
            QuicFrame::StreamsBlocked(f) if f.unidirectional => {
                T::IETF_STREAMS_BLOCKED_UNIDIRECTIONAL
            }
            QuicFrame::StreamsBlocked(_) => T::IETF_STREAMS_BLOCKED_BIDIRECTIONAL,
            QuicFrame::PathResponse(_) => T::IETF_PATH_RESPONSE,
            QuicFrame::PathChallenge(_) => T::IETF_PATH_CHALLENGE,
            QuicFrame::StopSending(_) => T::IETF_STOP_SENDING,
            QuicFrame::Crypto(_) => T::IETF_CRYPTO,
            QuicFrame::HandshakeDone(_) => T::IETF_HANDSHAKE_DONE,
            QuicFrame::AckFrequency(_) => T::IETF_ACK_FREQUENCY,
            QuicFrame::ImmediateAck(_) => T::IETF_IMMEDIATE_ACK,
            QuicFrame::ResetStreamAt(_) => T::IETF_RESET_STREAM_AT,
        };
        writer.write_var_int62(type_byte.0)
    }

    /// AppendIetfStreamFrame, which is AppendStreamFrame under RFCv1 (RFC 9000 §19.8 STREAM Frames): the fields
    /// after the type, then the data, the frame's own or `data_producer`'s.
    pub fn append_ietf_stream_frame(
        &mut self,
        frame: &QuicStreamFrame<'_>,
        last_frame_in_packet: bool,
        writer: &mut QuicDataWriter<'_>,
        data_producer: Option<&mut dyn QuicStreamFrameDataProducer>,
    ) -> bool {
        if !writer.write_var_int62(u64::from(frame.stream_id)) {
            self.set_detailed_error("Writing stream id failed.");
            return false;
        }
        if frame.offset != 0 && !writer.write_var_int62(frame.offset) {
            self.set_detailed_error("Writing data offset failed.");
            return false;
        }
        if !last_frame_in_packet && !writer.write_var_int62(u64::from(frame.data_length)) {
            self.set_detailed_error("Writing data length failed.");
            return false;
        }
        if frame.data_length == 0 {
            return true;
        }
        let data_length = usize::from(frame.data_length);
        let Some(data_producer) = data_producer else {
            debug_assert!(
                frame
                    .data_buffer
                    .is_none_or(|data| data.len() == data_length),
                "a STREAM frame's data is data_length bytes long"
            );
            let data = frame.data_buffer.and_then(|data| data.get(..data_length));
            if !data.is_some_and(|data| writer.write_bytes(data)) {
                self.set_detailed_error("Writing frame data failed.");
                return false;
            }
            return true;
        };
        debug_assert!(
            frame.data_buffer.is_none(),
            "a STREAM frame's data comes from the frame or the producer, not both"
        );
        if data_producer.write_stream_data(
            frame.stream_id,
            frame.offset,
            u64::from(frame.data_length),
            writer,
        ) != WriteStreamDataResult::WRITE_SUCCESS
        {
            self.set_detailed_error("Writing frame data from producer failed.");
            return false;
        }
        true
    }

    /// AppendCryptoFrame (RFC 9000 §19.6 CRYPTO Frames): the offset and length, then the data, the frame's own or
    /// `data_producer`'s.
    fn append_crypto_frame(
        &mut self,
        frame: &QuicCryptoFrame<'_>,
        writer: &mut QuicDataWriter<'_>,
        data_producer: Option<&mut dyn QuicStreamFrameDataProducer>,
    ) -> bool {
        if !writer.write_var_int62(frame.offset) {
            self.set_detailed_error("Writing data offset failed.");
            return false;
        }
        if !writer.write_var_int62(u64::from(frame.data_length)) {
            self.set_detailed_error("Writing data length failed.");
            return false;
        }
        let Some(data_producer) = data_producer else {
            let data_length = usize::from(frame.data_length);
            let data = frame.data_buffer.and_then(|data| data.get(..data_length));
            if !data.is_some_and(|data| writer.write_bytes(data)) {
                self.set_detailed_error("Writing frame data failed.");
                return false;
            }
            return true;
        };
        debug_assert!(
            frame.data_buffer.is_none(),
            "a CRYPTO frame's data comes from the frame or the producer, not both"
        );
        if !data_producer.write_crypto_data(
            frame.level,
            frame.offset,
            u64::from(frame.data_length),
            writer,
        ) {
            self.set_detailed_error("Writing frame data from producer failed.");
            return false;
        }
        true
    }

    /// AppendAckFrequencyFrame (draft-ietf-quic-ack-frequency).
    fn append_ack_frequency_frame(
        &mut self,
        frame: &QuicAckFrequencyFrame,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        for (value, error) in [
            (frame.sequence_number, "Writing sequence number failed."),
            (
                frame.ack_eliciting_threshold,
                "Writing packet tolerance failed.",
            ),
            (
                frame.requested_max_ack_delay.to_microseconds() as u64,
                "Writing max_ack_delay_us failed.",
            ),
            (
                frame.reordering_threshold,
                "Writing reordering_threshold failed.",
            ),
        ] {
            if !writer.write_var_int62(value) {
                self.set_detailed_error(error);
                return false;
            }
        }
        true
    }

    /// AppendResetFrameAtFrame (draft-ietf-quic-reliable-stream-reset): a reliable offset past the final offset
    /// is this endpoint's bug. A field that does not fit is named by its index, as quiche's SerializeIntoWriter
    /// names it.
    fn append_reset_stream_at_frame(
        &mut self,
        frame: &QuicResetStreamAtFrame,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        if frame.reliable_offset > frame.final_offset {
            apiclient_check::dfail!("reliable_offset > final_offset");
            self.set_detailed_error("reliable_offset > final_offset");
            return false;
        }
        let fields = [
            u64::from(frame.stream_id),
            frame.error,
            frame.final_offset,
            frame.reliable_offset,
        ];
        for (argno, value) in fields.into_iter().enumerate() {
            if !writer.write_var_int62(value) {
                self.set_detailed_error(format!("Failed to serialize field #{argno}"));
                return false;
            }
        }
        true
    }

    /// AppendIetfAckFrameAndTypeByte (RFC 9000 §19.3 ACK Frames): the type, the largest acked, the delay scaled
    /// down by this endpoint's exponent, and the ranges from the largest down. Ranges that do not fit before the
    /// ECN counts are left out, and the range count is rewritten in place to match.
    fn append_ietf_ack_frame_and_type_byte(
        &mut self,
        frame: &QuicAckFrame,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        let r#type = select_ack_frame_type(frame.ecn_counters.is_some());
        if !writer.write_var_int62(r#type.0) {
            self.set_detailed_error("No room for frame-type");
            return false;
        }
        let largest_acked = largest_acked(frame);
        if !writer.write_var_int62(largest_acked.to_uint64()) {
            self.set_detailed_error("No room for largest-acked in ack frame");
            return false;
        }
        if !writer.write_var_int62(ack_delay_field(frame, self.local_ack_delay_exponent)) {
            self.set_detailed_error("No room for ack-delay in ack frame");
            return false;
        }
        if frame.packets.empty() || frame.packets.max() != largest_acked {
            apiclient_check::dfail!(&format!("Malformed ack frame: {frame}"));
            self.set_detailed_error("Malformed ack frame");
            return false;
        }

        // The count, kept for rewriting should ranges be left out.
        let ack_block_count = frame.packets.num_intervals() as u64 - 1;
        let count_offset = writer.length();
        let count_length = var_int62_len(ack_block_count);
        if !writer.write_var_int62(ack_block_count) {
            self.set_detailed_error("No room for ack block count in ack frame");
            return false;
        }
        let mut iter = frame.packets.iter().rev();
        let first = iter.next().expect("the packets are not empty");
        let first_length: u64 = first.length();
        if !writer.write_var_int62(first_length - 1) {
            self.set_detailed_error("No room for first ack block in ack frame");
            return false;
        }
        let mut previous_smallest = *first.min();
        let mut appended_ack_blocks = 0u64;
        let min_tail_size = ack_ecn_count_size(frame);
        for interval in iter {
            let gap = previous_smallest - *interval.max() - 1;
            let ack_range: u64 = interval.length();
            let ack_range = ack_range - 1;
            let block_size = var_int62_len(gap) + var_int62_len(ack_range);
            if writer.remaining() < block_size + min_tail_size {
                // The range does not fit: the frame is truncated here.
                break;
            }
            let success = writer.write_var_int62(gap) && writer.write_var_int62(ack_range);
            debug_assert!(success, "a range that fits is written");
            previous_smallest = *interval.min();
            appended_ack_blocks += 1;
        }
        if appended_ack_blocks < ack_block_count {
            // A count the ranges written need fewer bytes for cannot be rewritten in place.
            let rewritten = var_int62_len(appended_ack_blocks) == count_length
                && QuicDataWriter::new(
                    &mut writer.written_mut()[count_offset..count_offset + count_length],
                )
                .write_var_int62(appended_ack_blocks);
            if !rewritten {
                apiclient_check::dfail!(&format!(
                    "Ack frame truncation fails. ack_block_count: {ack_block_count}, appended count: \
                     {appended_ack_blocks}"
                ));
                self.set_detailed_error("ACK frame truncation fails");
                return false;
            }
        }

        if let Some(ecn) = frame.ecn_counters {
            for (count, error) in [
                (ecn.ect0, "No room for ect_0_count in ack frame"),
                (ecn.ect1, "No room for ect_1_count in ack frame"),
                (ecn.ce, "No room for ecn_ce_count in ack frame"),
            ] {
                if !writer.write_var_int62(count) {
                    self.set_detailed_error(error);
                    return false;
                }
            }
        }
        true
    }

    /// AppendIetfResetStreamFrame, which is AppendRstStreamFrame under RFCv1 (RFC 9000 §19.4 RESET_STREAM
    /// Frames).
    fn append_ietf_reset_stream_frame(
        &mut self,
        frame: &QuicRstStreamFrame,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        for (value, error) in [
            (
                u64::from(frame.stream_id),
                "Writing reset-stream stream id failed.",
            ),
            (
                frame.ietf_error_code,
                "Writing reset-stream error code failed.",
            ),
            (
                frame.byte_offset,
                "Writing reset-stream final-offset failed.",
            ),
        ] {
            if !writer.write_var_int62(value) {
                self.set_detailed_error(error);
                return false;
            }
        }
        true
    }

    /// AppendIetfConnectionCloseFrame, which is AppendConnectionCloseFrame under RFCv1 (RFC 9000 §19.19
    /// CONNECTION_CLOSE Frames): a transport close carries the type of the frame that closed the connection, and
    /// the reason phrase carries quic_error_code ahead of the details, truncated.
    fn append_ietf_connection_close_frame(
        &mut self,
        frame: &QuicConnectionCloseFrame,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        if frame.close_type == QuicConnectionCloseType::GOOGLE_QUIC_CONNECTION_CLOSE {
            apiclient_check::dfail!("Invalid close_type for writing IETF CONNECTION CLOSE.");
            self.set_detailed_error("Invalid close_type for writing IETF CONNECTION CLOSE.");
            return false;
        }
        if !writer.write_var_int62(frame.wire_error_code) {
            self.set_detailed_error("Can not write connection close frame error code");
            return false;
        }
        if frame.close_type == QuicConnectionCloseType::IETF_QUIC_TRANSPORT_CONNECTION_CLOSE
            && !writer.write_var_int62(frame.transport_close_frame_type)
        {
            self.set_detailed_error("Writing frame type failed.");
            return false;
        }
        let final_error_string = generate_error_string(&frame.error_details, frame.quic_error_code);
        if !writer.write_string_piece_var_int62(truncate_error_string(&final_error_string)) {
            self.set_detailed_error("Can not write connection close phrase");
            return false;
        }
        true
    }

    /// AppendPaddingFrame (RFC 9000 §19.1 PADDING Frames): `num_padding_bytes` counts the type byte, already
    /// written; -1 pads to the end of the packet, and 0 is no frame at all.
    fn append_padding_frame(
        &mut self,
        frame: &QuicPaddingFrame,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        match usize::try_from(frame.num_padding_bytes) {
            Ok(0) => false,
            Ok(num_padding_bytes) => writer.write_padding_bytes(num_padding_bytes - 1),
            Err(_) => {
                if frame.num_padding_bytes != -1 {
                    apiclient_check::dfail!(&format!(
                        "a PADDING frame of {} bytes",
                        frame.num_padding_bytes
                    ));
                }
                writer.write_padding();
                true
            }
        }
    }

    /// AppendDatagramFrameAndTypeByte (RFC 9221 §4 Datagram Frame Types): the last frame in a packet runs to its
    /// end, without a length. The data is the write path's slices.
    fn append_datagram_frame_and_type_byte(
        frame: &QuicDatagramFrame<'_>,
        last_frame_in_packet: bool,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        let type_byte = if last_frame_in_packet {
            QuicIetfFrameType::IETF_EXTENSION_DATAGRAM_NO_LENGTH_V99
        } else {
            QuicIetfFrameType::IETF_EXTENSION_DATAGRAM_V99
        };
        if !writer.write_uint8(type_byte.0 as u8) {
            return false;
        }
        if !last_frame_in_packet && !writer.write_var_int62(u64::from(frame.datagram_length)) {
            return false;
        }
        frame
            .datagram_data
            .iter()
            .all(|slice| writer.write_bytes(slice))
    }

    /// AppendPathChallengeFrame (RFC 9000 §19.17 PATH_CHALLENGE Frames).
    fn append_path_challenge_frame(
        &mut self,
        frame: &QuicPathChallengeFrame,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        if !writer.write_bytes(&frame.data_buffer) {
            self.set_detailed_error("Writing Path Challenge data failed.");
            return false;
        }
        true
    }

    /// AppendPathResponseFrame (RFC 9000 §19.18 PATH_RESPONSE Frames).
    fn append_path_response_frame(
        &mut self,
        frame: &QuicPathResponseFrame,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        if !writer.write_bytes(&frame.data_buffer) {
            self.set_detailed_error("Writing Path Response data failed.");
            return false;
        }
        true
    }

    /// AppendStopSendingFrame (RFC 9000 §19.5 STOP_SENDING Frames).
    fn append_stop_sending_frame(
        &mut self,
        frame: &QuicStopSendingFrame,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        if !writer.write_var_int62(u64::from(frame.stream_id)) {
            self.set_detailed_error("Can not write stop sending stream id");
            return false;
        }
        if !writer.write_var_int62(frame.ietf_error_code) {
            self.set_detailed_error("Can not write application error code");
            return false;
        }
        true
    }

    /// AppendMaxDataFrame (RFC 9000 §19.9 MAX_DATA Frames).
    fn append_max_data_frame(
        &mut self,
        frame: &QuicWindowUpdateFrame,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        if !writer.write_var_int62(frame.max_data) {
            self.set_detailed_error("Can not write MAX_DATA byte-offset");
            return false;
        }
        true
    }

    /// AppendMaxStreamDataFrame (RFC 9000 §19.10 MAX_STREAM_DATA Frames).
    fn append_max_stream_data_frame(
        &mut self,
        frame: &QuicWindowUpdateFrame,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        if !writer.write_var_int62(u64::from(frame.stream_id)) {
            self.set_detailed_error("Can not write MAX_STREAM_DATA stream id");
            return false;
        }
        if !writer.write_var_int62(frame.max_data) {
            self.set_detailed_error("Can not write MAX_STREAM_DATA byte-offset");
            return false;
        }
        true
    }

    /// AppendMaxStreamsFrame (RFC 9000 §19.11 MAX_STREAMS Frames).
    fn append_max_streams_frame(
        &mut self,
        frame: &QuicMaxStreamsFrame,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        if !writer.write_var_int62(u64::from(frame.stream_count)) {
            self.set_detailed_error("Can not write MAX_STREAMS stream count");
            return false;
        }
        true
    }

    /// AppendBlockedFrame: DATA_BLOCKED for a connection-level frame, else STREAM_DATA_BLOCKED (RFC 9000 §19.12
    /// DATA_BLOCKED Frames, §19.13 STREAM_DATA_BLOCKED Frames).
    fn append_blocked_frame(
        &mut self,
        frame: &QuicBlockedFrame,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        if frame.stream_id == INVALID_STREAM_ID {
            if !writer.write_var_int62(frame.offset) {
                self.set_detailed_error("Can not write blocked offset.");
                return false;
            }
            return true;
        }
        if !writer.write_var_int62(u64::from(frame.stream_id)) {
            self.set_detailed_error("Can not write stream blocked stream id.");
            return false;
        }
        if !writer.write_var_int62(frame.offset) {
            self.set_detailed_error("Can not write stream blocked offset.");
            return false;
        }
        true
    }

    /// AppendStreamsBlockedFrame (RFC 9000 §19.14 STREAMS_BLOCKED Frames).
    fn append_streams_blocked_frame(
        &mut self,
        frame: &QuicStreamsBlockedFrame,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        if !writer.write_var_int62(u64::from(frame.stream_count)) {
            self.set_detailed_error("Can not write STREAMS_BLOCKED stream count");
            return false;
        }
        true
    }

    /// AppendNewConnectionIdFrame (RFC 9000 §19.15 NEW_CONNECTION_ID Frames).
    fn append_new_connection_id_frame(
        &mut self,
        frame: &QuicNewConnectionIdFrame,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        if !writer.write_var_int62(frame.sequence_number) {
            self.set_detailed_error("Can not write New Connection ID sequence number");
            return false;
        }
        if !writer.write_var_int62(frame.retire_prior_to) {
            self.set_detailed_error("Can not write New Connection ID retire_prior_to");
            return false;
        }
        if !writer.write_length_prefixed_connection_id(&frame.connection_id) {
            self.set_detailed_error("Can not write New Connection ID frame connection ID");
            return false;
        }
        if !writer.write_bytes(&frame.stateless_reset_token) {
            self.set_detailed_error("Can not write New Connection ID Reset Token");
            return false;
        }
        true
    }

    /// AppendRetireConnectionIdFrame (RFC 9000 §19.16 RETIRE_CONNECTION_ID Frames).
    fn append_retire_connection_id_frame(
        &mut self,
        frame: &QuicRetireConnectionIdFrame,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        if !writer.write_var_int62(frame.sequence_number) {
            self.set_detailed_error("Can not write Retire Connection ID sequence number");
            return false;
        }
        true
    }

    /// AppendNewTokenFrame (RFC 9000 §19.7 NEW_TOKEN Frames).
    fn append_new_token_frame(
        &mut self,
        frame: &QuicNewTokenFrame,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        if !writer.write_var_int62(frame.token.len() as u64) {
            self.set_detailed_error("Writing token length failed.");
            return false;
        }
        if !writer.write_bytes(&frame.token) {
            self.set_detailed_error("Writing token buffer failed.");
            return false;
        }
        true
    }
}

/// LongHeaderTypeToOnWireValue: a long header type's bits in the first byte, which RFCv2 renumbers (RFC 9369 §3.2
/// Long Header Packet Types). A Version Negotiation packet has no type bits, so any value serves.
pub fn long_header_type_to_on_wire_value(
    r#type: QuicLongHeaderType,
    version: ParsedQuicVersion,
) -> u8 {
    use QuicLongHeaderType::*;
    match (r#type, version.uses_v2_packet_types()) {
        (INITIAL, false) | (RETRY, true) => 0,
        (ZERO_RTT_PROTECTED, false) | (INITIAL, true) => 1 << 4,
        (HANDSHAKE, false) | (ZERO_RTT_PROTECTED, true) => 2 << 4,
        (RETRY, false) | (HANDSHAKE, true) => 3 << 4,
        (VERSION_NEGOTIATION, _) => 0xF0,
        (INVALID_PACKET_TYPE, _) => {
            apiclient_check::dfail!("Invalid long header type: INVALID_PACKET_TYPE");
            0xFF
        }
    }
}

/// AppendIetfConnectionIds with length prefixes, which every IETF QUIC version uses: a short header's destination
/// connection ID alone, or a long header's two, each after its length.
fn append_ietf_connection_ids(
    version_flag: bool,
    destination_connection_id: &QuicConnectionId,
    source_connection_id: &QuicConnectionId,
    writer: &mut QuicDataWriter<'_>,
) -> bool {
    if !version_flag {
        return writer.write_connection_id(destination_connection_id);
    }
    writer.write_length_prefixed_connection_id(destination_connection_id)
        && writer.write_length_prefixed_connection_id(source_connection_id)
}

/// kHPSampleLen: the ciphertext sample header protection takes (RFC 9001 §5.4.2 Header Protection Sample).
const HP_SAMPLE_LEN: usize = 16;

/// IsLongHeader.
const fn is_long_header(type_byte: u8) -> bool {
    type_byte & FLAGS_LONG_HEADER != 0
}

/// GetMinStatelessResetPacketLength: the 5 bytes of a short header's 2 fixed bits and 38 unpredictable bits, and
/// the token (RFC 9000 §10.3 Stateless Reset).
pub fn get_min_stateless_reset_packet_length() -> usize {
    5 + STATELESS_RESET_TOKEN_LENGTH
}

/// The encrypters, the packet header writers, BuildDataPacket and packet protection.
impl QuicFramer {
    /// SetEncrypter: `encrypter` encrypts at `level` from now on.
    pub fn set_encrypter(&mut self, level: EncryptionLevel, encrypter: Box<dyn QuicEncrypter>) {
        self.encrypter[level as usize] = Some(encrypter);
    }

    pub fn remove_encrypter(&mut self, level: EncryptionLevel) {
        self.encrypter[level as usize] = None;
    }

    pub fn has_encrypter_of_encryption_level(&self, level: EncryptionLevel) -> bool {
        self.encrypter[level as usize].is_some()
    }

    /// HasAnEncrypterForSpace: whether a packet of `space` can be encrypted, application data at 0-RTT or 1-RTT.
    pub fn has_an_encrypter_for_space(&self, space: PacketNumberSpace) -> bool {
        match space {
            PacketNumberSpace::INITIAL_DATA => {
                self.has_encrypter_of_encryption_level(EncryptionLevel::ENCRYPTION_INITIAL)
            }
            PacketNumberSpace::HANDSHAKE_DATA => {
                self.has_encrypter_of_encryption_level(EncryptionLevel::ENCRYPTION_HANDSHAKE)
            }
            PacketNumberSpace::APPLICATION_DATA => {
                self.has_encrypter_of_encryption_level(EncryptionLevel::ENCRYPTION_ZERO_RTT)
                    || self.has_encrypter_of_encryption_level(
                        EncryptionLevel::ENCRYPTION_FORWARD_SECURE,
                    )
            }
        }
    }

    /// GetEncryptionLevelToSendApplicationData: 1-RTT when its encrypter is set, 0-RTT otherwise. Asking with
    /// neither is the caller's bug, None on the release arm, where quiche answers NUM_ENCRYPTION_LEVELS.
    pub fn get_encryption_level_to_send_application_data(&self) -> Option<EncryptionLevel> {
        if !self.has_an_encrypter_for_space(PacketNumberSpace::APPLICATION_DATA) {
            apiclient_check::dfail!(
                "Tried to get encryption level to send application data with no encrypter available."
            );
            return None;
        }
        if self.has_encrypter_of_encryption_level(EncryptionLevel::ENCRYPTION_FORWARD_SECURE) {
            return Some(EncryptionLevel::ENCRYPTION_FORWARD_SECURE);
        }
        Some(EncryptionLevel::ENCRYPTION_ZERO_RTT)
    }

    /// GetOneRttEncrypterConfidentialityLimit; asking without a 1-RTT encrypter is the caller's bug, 0 on the
    /// release arm.
    pub fn get_one_rtt_encrypter_confidentiality_limit(&self) -> QuicPacketCount {
        match &self.encrypter[EncryptionLevel::ENCRYPTION_FORWARD_SECURE as usize] {
            Some(encrypter) => encrypter.get_confidentiality_limit(),
            None => {
                apiclient_check::dfail!("1-RTT encrypter not set");
                0
            }
        }
    }

    /// GetCiphertextSize: `plaintext_size` bytes once `level`'s encrypter adds its tag. Asking without one is the
    /// caller's bug, the plaintext size on the release arm.
    pub fn get_ciphertext_size(&self, level: EncryptionLevel, plaintext_size: usize) -> usize {
        match &self.encrypter[level as usize] {
            Some(encrypter) => encrypter.get_ciphertext_size(plaintext_size),
            None => {
                apiclient_check::dfail!(&format!(
                    "Attempted to get ciphertext size without encrypter at level {level} using {}",
                    parsed_quic_version_to_string(self.version)
                ));
                plaintext_size
            }
        }
    }

    /// GetMaxPlaintextSize: the most plaintext a packet of `ciphertext_size` bytes holds at any level whose
    /// encrypter is set, since the level a packet will take is not known here.
    pub fn get_max_plaintext_size(&self, ciphertext_size: usize) -> usize {
        self.encrypter
            .iter()
            .flatten()
            .map(|encrypter| encrypter.get_max_plaintext_size(ciphertext_size))
            .fold(ciphertext_size, usize::min)
    }

    /// AppendIetfHeaderTypeByte: a long header's form, fixed bit, type and packet number length, or a short
    /// header's fixed bit, key phase, spin bit and packet number length.
    pub fn append_ietf_header_type_byte(
        &self,
        header: &QuicPacketHeader<'_>,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        let packet_number_length =
            packet_number_length_to_on_wire_value(header.packet_number_length);
        let r#type = if header.version_flag {
            FLAGS_LONG_HEADER
                | FLAGS_FIXED_BIT
                | long_header_type_to_on_wire_value(header.long_packet_type, self.version)
                | packet_number_length
        } else {
            FLAGS_FIXED_BIT
                | if self.current_key_phase_bit {
                    FLAGS_KEY_PHASE_BIT
                } else {
                    0
                }
                | if header.spin_bit { FLAGS_SPIN_BIT } else { 0 }
                | packet_number_length
        };
        writer.write_uint8(r#type)
    }

    /// AppendIetfPacketHeader: `header` up to its packet number (RFC 9000 §17 Packet Formats). A long header's
    /// Length field is written as a 2-byte placeholder, whose offset goes to `length_field_offset`, for
    /// WriteIetfLongHeaderLength to fill in; 0 goes there for a short header.
    pub fn append_ietf_packet_header(
        &mut self,
        header: &QuicPacketHeader<'_>,
        writer: &mut QuicDataWriter<'_>,
        length_field_offset: Option<&mut usize>,
    ) -> bool {
        let server_connection_id = get_server_connection_id_as_sender(header, self.perspective);
        if !is_connection_id_valid_for_version(server_connection_id, self.version.transport_version)
        {
            apiclient_check::dfail!(&format!(
                "AppendIetfPacketHeader: attempted to use connection ID {server_connection_id} which is invalid \
                 with version {}",
                parsed_quic_version_to_string(self.version)
            ));
        }
        if !self.append_ietf_header_type_byte(header, writer) {
            return false;
        }

        if header.version_flag {
            debug_assert_ne!(
                QuicLongHeaderType::VERSION_NEGOTIATION,
                header.long_packet_type,
                "AppendIetfPacketHeader does not write Version Negotiation packets: {header}"
            );
            if !writer.write_uint32(create_quic_version_label(self.version)) {
                return false;
            }
        }

        let empty = QuicConnectionId::default();
        let included = |connection_id, included| match included {
            QuicConnectionIdIncluded::CONNECTION_ID_PRESENT => connection_id,
            QuicConnectionIdIncluded::CONNECTION_ID_ABSENT => &empty,
        };
        if !append_ietf_connection_ids(
            header.version_flag,
            included(
                &header.destination_connection_id,
                header.destination_connection_id_included,
            ),
            included(
                &header.source_connection_id,
                header.source_connection_id_included,
            ),
            writer,
        ) {
            return false;
        }

        // A client never sends a Retry packet, and quiche does not support sending one.
        if header.version_flag && header.long_packet_type == QuicLongHeaderType::RETRY {
            apiclient_check::dfail!(&format!(
                "Sending IETF RETRY packets is not currently supported {header}"
            ));
        }

        let mut offset = 0;
        if header.version_flag {
            if header.long_packet_type == QuicLongHeaderType::INITIAL {
                debug_assert_ne!(
                    QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0,
                    header.retry_token_length_length,
                    "{} bad retry token length length in header: {header}",
                    parsed_quic_version_to_string(self.version)
                );
                if !writer.write_var_int62_with_forced_length(
                    header.retry_token.len() as u64,
                    header.retry_token_length_length,
                ) {
                    return false;
                }
                if !header.retry_token.is_empty() && !writer.write_string_piece(header.retry_token)
                {
                    return false;
                }
            }
            offset = writer.length();
            // A placeholder for the length, which takes two bytes as 256 does.
            writer.write_var_int62(256);
        }
        if let Some(length_field_offset) = length_field_offset {
            *length_field_offset = offset;
        }

        if !append_packet_number(header.packet_number_length, header.packet_number, writer) {
            return false;
        }
        self.last_written_packet_number_length = header.packet_number_length as usize;
        true
    }

    /// WriteIetfLongHeaderLength: fills a long header's Length field at `length_field_offset` with the bytes
    /// after it once `level`'s encrypter adds its tag. Nothing to do for a short header, at offset 0.
    pub fn write_ietf_long_header_length(
        &mut self,
        header: &QuicPacketHeader<'_>,
        writer: &mut QuicDataWriter<'_>,
        length_field_offset: usize,
        level: EncryptionLevel,
    ) -> bool {
        if !header.version_flag || length_field_offset == 0 {
            return true;
        }
        let length_length = usize::from(QUICHE_DEFAULT_LONG_HEADER_LENGTH_LENGTH.0);
        if writer.length() < length_field_offset
            || writer.length() - length_field_offset < length_length
        {
            self.set_detailed_error("Invalid length_field_offset.");
            apiclient_check::dfail!("Invalid length_field_offset.");
            return false;
        }
        let length_to_write =
            self.get_ciphertext_size(level, writer.length() - length_field_offset - length_length);
        if !QuicDataWriter::new(&mut writer.written_mut()[length_field_offset..])
            .write_var_int62_with_forced_length(
                length_to_write as u64,
                QUICHE_DEFAULT_LONG_HEADER_LENGTH_LENGTH,
            )
        {
            self.set_detailed_error("Failed to overwrite long header length.");
            apiclient_check::dfail!("Failed to overwrite long header length.");
            return false;
        }
        true
    }

    /// BuildDataPacket: `header` and `frames` written into `buffer`, the long header's length counting the tag
    /// `level`'s encrypter will add; the bytes written, or 0 when they do not fit or cannot be written. A STREAM
    /// or CRYPTO frame without data of its own takes it from `data_producer`.
    pub fn build_data_packet(
        &mut self,
        header: &QuicPacketHeader<'_>,
        frames: &[QuicFrame<'_>],
        buffer: &mut [u8],
        level: EncryptionLevel,
        data_producer: Option<&mut dyn QuicStreamFrameDataProducer>,
    ) -> usize {
        if header.version_flag
            && header.long_packet_type == QuicLongHeaderType::RETRY
            && !frames.is_empty()
        {
            apiclient_check::dfail!(&format!(
                "IETF RETRY packets cannot contain frames {header}"
            ));
        }
        let mut writer = QuicDataWriter::new(buffer);
        let mut length_field_offset = 0;
        if !self.append_ietf_packet_header(header, &mut writer, Some(&mut length_field_offset)) {
            apiclient_check::dfail!("AppendPacketHeader failed");
            return 0;
        }
        if self.append_ietf_frames(frames, &mut writer, data_producer) == 0 {
            return 0;
        }
        if !self.write_ietf_long_header_length(header, &mut writer, length_field_offset, level) {
            return 0;
        }
        writer.length()
    }

    /// EncryptInPlace: the packet in `buffer`, its `ad_len`-byte header and the plaintext up to `total_len`,
    /// encrypted at `level` in place and its header protected; the packet's new length, or 0 after an error.
    /// `buffer`'s length is the most the packet may take.
    pub fn encrypt_in_place(
        &mut self,
        level: EncryptionLevel,
        packet_number: QuicPacketNumber,
        ad_len: usize,
        total_len: usize,
        buffer: &mut [u8],
    ) -> usize {
        debug_assert!(packet_number.is_initialized());
        debug_assert!(
            ad_len <= total_len && total_len <= buffer.len(),
            "header {ad_len}, packet {total_len} and buffer {} lengths out of order",
            buffer.len()
        );
        let Some(encrypter) = self.encrypter[level as usize].as_mut() else {
            apiclient_check::dfail!(&format!(
                "Attempted to encrypt in place without encrypter at level {level}"
            ));
            self.raise_write_error(QuicErrorCode::QUIC_ENCRYPTION_FAILURE);
            return 0;
        };
        let (associated_data, output) = buffer.split_at_mut(ad_len);
        let Some(output_length) = encrypter.encrypt_packet(
            packet_number.to_uint64(),
            associated_data,
            total_len - ad_len,
            output,
        ) else {
            self.raise_write_error(QuicErrorCode::QUIC_ENCRYPTION_FAILURE);
            return 0;
        };
        if !self.apply_header_protection(level, &mut buffer[..ad_len + output_length], ad_len) {
            self.raise_write_error(QuicErrorCode::QUIC_ENCRYPTION_FAILURE);
            return 0;
        }
        ad_len + output_length
    }

    /// EncryptPayload: `packet`'s header copied to `buffer`, its plaintext encrypted at `level` after it, and the
    /// header protected; the packet's length, or 0 after an error. `buffer`'s length is the most it may take.
    pub fn encrypt_payload(
        &mut self,
        level: EncryptionLevel,
        packet_number: QuicPacketNumber,
        packet: &QuicPacket<'_>,
        buffer: &mut [u8],
    ) -> usize {
        debug_assert!(packet_number.is_initialized());
        if self.encrypter[level as usize].is_none() {
            apiclient_check::dfail!(&format!(
                "Attempted to encrypt without encrypter at level {level}"
            ));
            self.raise_write_error(QuicErrorCode::QUIC_ENCRYPTION_FAILURE);
            return 0;
        }
        let ad_len = packet.associated_data_length(self.transport_version());
        if packet.length() < ad_len {
            apiclient_check::dfail!(&format!(
                "packet is shorter than associated data length. version:{}, packet length:{}, associated data \
                 length:{ad_len}",
                parsed_quic_version_to_string(self.version),
                packet.length()
            ));
            self.raise_write_error(QuicErrorCode::QUIC_ENCRYPTION_FAILURE);
            return 0;
        }
        // The encrypter works in place, so the plaintext goes after the header first; a buffer too small for it
        // is too small for the ciphertext, which the encrypter would refuse.
        if buffer.len() < packet.length() {
            self.raise_write_error(QuicErrorCode::QUIC_ENCRYPTION_FAILURE);
            return 0;
        }
        buffer[..packet.length()].copy_from_slice(packet.data());
        self.encrypt_in_place(level, packet_number, ad_len, packet.length(), buffer)
    }

    /// ApplyHeaderProtection: masks the low bits of the first byte, 4 of a long header's and 5 of a short
    /// header's, and the packet number, with the mask `level`'s encrypter makes from a sample of the ciphertext
    /// 4 bytes after the packet number starts (RFC 9001 §5.4.1 Header Protection Application). `buffer` holds
    /// the packet, `ad_len` its header.
    fn apply_header_protection(
        &mut self,
        level: EncryptionLevel,
        buffer: &mut [u8],
        ad_len: usize,
    ) -> bool {
        let packet_number_length = self.last_written_packet_number_length;
        if ad_len < packet_number_length {
            return false;
        }
        let pn_offset = ad_len - packet_number_length;
        let sample_offset = pn_offset + 4;
        let Some(sample) = buffer.get(sample_offset..sample_offset + HP_SAMPLE_LEN) else {
            apiclient_check::dfail!(&format!(
                "Not enough bytes to sample: sample_offset {sample_offset}, sample len: {HP_SAMPLE_LEN}, buffer \
                 len: {}",
                buffer.len()
            ));
            return false;
        };
        let Some(encrypter) = self.encrypter[level as usize].as_mut() else {
            apiclient_check::dfail!(&format!(
                "Attempted to apply header protection without encrypter at level {level} using {}",
                parsed_quic_version_to_string(self.version)
            ));
            return false;
        };
        let mask = encrypter.generate_header_protection_mask(sample);
        if mask.is_empty() {
            apiclient_check::dfail!("Unable to generate header protection mask.");
            return false;
        }
        let bitmask = if is_long_header(buffer[0]) {
            0x0f
        } else {
            0x1f
        };
        buffer[0] ^= mask[0] & bitmask;
        // The packet number follows the first byte; quiche's reader and writer refuse a seek or byte past the
        // buffer and a mask byte past the mask.
        if pn_offset == 0
            || pn_offset + packet_number_length > buffer.len()
            || mask.len() < 1 + packet_number_length
        {
            return false;
        }
        for (byte, mask_byte) in buffer[pn_offset..pn_offset + packet_number_length]
            .iter_mut()
            .zip(&mask[1..])
        {
            *byte ^= mask_byte;
        }
        true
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
