//! quiche/quic/core/quic_framer_test.cc at 0b2bc13f, run over RFCv1.
//! - Not covered: the packet header and crypter path. Each frame case drives its packet's frame bytes, the case
//!   data unchanged, through process_ietf_frame_data, skipping the short header's three fragments, where quiche
//!   runs ProcessPacket. The packet half of step 10 (member 2) builds that path; the cases then move to
//!   ProcessPacket and BuildDataPacket, and this direct drive is deleted. Its absence shows as no case here
//!   checking a header or a decryption.
//! - TestQuicVisitor's checks of the framer's current frame type inside each callback are not ported: the
//!   framer is borrowed mutably while it calls the visitor.
//! - Cases that run only for a version without IETF frames (AckFrameFirstAckBlockLengthZero and the gQUIC
//!   variants of shared cases) are not ported. Not yet ported: the frame writers' cases and the remaining read
//!   cases, which land with the frame writers.
//! - AckReceiveTimestampsErrorByDefault reads a hand-written ACK_RECEIVE_TIMESTAMPS frame, since the timestamp
//!   writer that builds quiche's packet is not ported (no caller in Chrome sets a maximum per ACK).

use super::frames::quic_ack_frame::{QuicAckFrame, largest_acked};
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
use super::quic_data_reader::QuicDataReader;
use super::quic_error_codes::QuicErrorCode;
use super::quic_framer::{
    QuicFramer, QuicFramerVisitorInterface, calculate_packet_number_from_wire,
};
use super::quic_packet_number::QuicPacketNumber;
use super::quic_time::QuicTimeDelta;
use super::quic_types::{EncryptionLevel, QuicEcnCounts, QuicPacketNumberLength};

const VAR_INT62_ONE_BYTE: u8 = 0x00;
const VAR_INT62_TWO_BYTES: u8 = 0x40;
const VAR_INT62_FOUR_BYTES: u8 = 0x80;
const VAR_INT62_EIGHT_BYTES: u8 = 0xc0;
const STREAM_ID: u32 = 0x01020304;
const STREAM_OFFSET: u64 = 0x3A98FEDC32107654;
const SMALL_LARGEST_OBSERVED: u64 = 0x1234;
const LARGEST_IETF_LARGEST_OBSERVED: u64 = 0x3fffffffffffffff;

/// The fragments of a short-header packet: type byte, 8-byte connection ID and 4-byte packet number.
const SHORT_HEADER_FRAGMENTS: usize = 3;

/// A piece of a test packet, and the error a packet cut off within it gives.
struct Fragment {
    error_if_missing: &'static str,
    fragment: Vec<u8>,
}

fn frag(error_if_missing: &'static str, fragment: &[u8]) -> Fragment {
    Fragment {
        error_if_missing,
        fragment: fragment.to_vec(),
    }
}

/// A short header, which the direct drive skips.
fn short_header() -> Vec<Fragment> {
    vec![
        frag("", &[0x43]),
        frag("", &[0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10]),
        frag("", &[0x12, 0x34, 0x56, 0x78]),
    ]
}

fn assemble(fragments: &[Fragment]) -> Vec<u8> {
    fragments
        .iter()
        .flat_map(|f| f.fragment.iter().copied())
        .collect()
}

/// TestQuicVisitor's record of what the framer reported, with each frame's data owned.
#[derive(Default)]
struct TestQuicVisitor {
    error_count: usize,
    frame_count: usize,
    stream_frames: Vec<(QuicStreamFrame<'static>, Vec<u8>)>,
    crypto_frames: Vec<(QuicCryptoFrame<'static>, Vec<u8>)>,
    ack_frames: Vec<QuicAckFrame>,
    padding_frames: Vec<QuicPaddingFrame>,
    ping_frames: Vec<QuicPingFrame>,
    rst_stream_frames: Vec<QuicRstStreamFrame>,
    connection_close_frames: Vec<QuicConnectionCloseFrame>,
    stop_sending_frames: Vec<QuicStopSendingFrame>,
    path_challenge_frames: Vec<QuicPathChallengeFrame>,
    path_response_frames: Vec<QuicPathResponseFrame>,
    window_update_frames: Vec<QuicWindowUpdateFrame>,
    blocked_frames: Vec<QuicBlockedFrame>,
    new_connection_id_frames: Vec<QuicNewConnectionIdFrame>,
    retire_connection_id_frames: Vec<QuicRetireConnectionIdFrame>,
    new_token_frames: Vec<QuicNewTokenFrame>,
    datagram_frames: Vec<Vec<u8>>,
    handshake_done_frames: Vec<QuicHandshakeDoneFrame>,
    ack_frequency_frames: Vec<QuicAckFrequencyFrame>,
    immediate_ack_frames: Vec<QuicImmediateAckFrame>,
    reset_stream_at_frames: Vec<QuicResetStreamAtFrame>,
    max_streams_frames: Vec<QuicMaxStreamsFrame>,
    streams_blocked_frames: Vec<QuicStreamsBlockedFrame>,
}

impl QuicFramerVisitorInterface for TestQuicVisitor {
    fn on_error(&mut self, framer: &QuicFramer) {
        assert_ne!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
        self.error_count += 1;
    }
    fn on_stream_frame(&mut self, frame: &QuicStreamFrame<'_>) -> bool {
        self.frame_count += 1;
        let data = frame.data_buffer.unwrap_or_default().to_vec();
        assert_eq!(usize::from(frame.data_length), data.len());
        let owned =
            QuicStreamFrame::new(frame.stream_id, frame.fin, frame.offset, frame.data_length);
        self.stream_frames.push((owned, data));
        true
    }
    fn on_crypto_frame(&mut self, frame: &QuicCryptoFrame<'_>) -> bool {
        self.frame_count += 1;
        let data = frame.data_buffer.unwrap_or_default().to_vec();
        self.crypto_frames.push((
            QuicCryptoFrame::new(frame.level, frame.offset, frame.data_length),
            data,
        ));
        true
    }
    fn on_ack_frame_start(
        &mut self,
        largest_acked: QuicPacketNumber,
        ack_delay_time: QuicTimeDelta,
    ) -> bool {
        self.frame_count += 1;
        self.ack_frames.push(QuicAckFrame {
            largest_acked,
            ack_delay_time,
            ..QuicAckFrame::default()
        });
        true
    }
    fn on_ack_range(&mut self, start: QuicPacketNumber, end: QuicPacketNumber) -> bool {
        self.ack_frames
            .last_mut()
            .expect("an ACK frame started")
            .packets
            .add_range(start, end);
        true
    }
    fn on_ack_frame_end(
        &mut self,
        _start: QuicPacketNumber,
        ecn_counts: &Option<QuicEcnCounts>,
    ) -> bool {
        self.ack_frames
            .last_mut()
            .expect("an ACK frame started")
            .ecn_counters = *ecn_counts;
        true
    }
    fn on_padding_frame(&mut self, frame: &QuicPaddingFrame) -> bool {
        self.frame_count += 1;
        self.padding_frames.push(*frame);
        true
    }
    fn on_ping_frame(&mut self, frame: &QuicPingFrame) -> bool {
        self.frame_count += 1;
        self.ping_frames.push(*frame);
        true
    }
    fn on_rst_stream_frame(&mut self, frame: &QuicRstStreamFrame) -> bool {
        self.frame_count += 1;
        self.rst_stream_frames.push(*frame);
        true
    }
    fn on_connection_close_frame(&mut self, frame: &QuicConnectionCloseFrame) -> bool {
        self.frame_count += 1;
        self.connection_close_frames.push(frame.clone());
        true
    }
    fn on_stop_sending_frame(&mut self, frame: &QuicStopSendingFrame) -> bool {
        self.frame_count += 1;
        self.stop_sending_frames.push(*frame);
        true
    }
    fn on_path_challenge_frame(&mut self, frame: &QuicPathChallengeFrame) -> bool {
        self.frame_count += 1;
        self.path_challenge_frames.push(*frame);
        true
    }
    fn on_path_response_frame(&mut self, frame: &QuicPathResponseFrame) -> bool {
        self.frame_count += 1;
        self.path_response_frames.push(*frame);
        true
    }
    fn on_window_update_frame(&mut self, frame: &QuicWindowUpdateFrame) -> bool {
        self.frame_count += 1;
        self.window_update_frames.push(*frame);
        true
    }
    fn on_blocked_frame(&mut self, frame: &QuicBlockedFrame) -> bool {
        self.frame_count += 1;
        self.blocked_frames.push(*frame);
        true
    }
    fn on_new_connection_id_frame(&mut self, frame: &QuicNewConnectionIdFrame) -> bool {
        self.frame_count += 1;
        self.new_connection_id_frames.push(frame.clone());
        true
    }
    fn on_retire_connection_id_frame(&mut self, frame: &QuicRetireConnectionIdFrame) -> bool {
        self.frame_count += 1;
        self.retire_connection_id_frames.push(*frame);
        true
    }
    fn on_new_token_frame(&mut self, frame: &QuicNewTokenFrame) -> bool {
        self.frame_count += 1;
        self.new_token_frames.push(frame.clone());
        true
    }
    fn on_datagram_frame(&mut self, frame: &QuicDatagramFrame<'_>) -> bool {
        self.frame_count += 1;
        self.datagram_frames
            .push(frame.data.unwrap_or_default().to_vec());
        true
    }
    fn on_handshake_done_frame(&mut self, frame: &QuicHandshakeDoneFrame) -> bool {
        self.frame_count += 1;
        self.handshake_done_frames.push(*frame);
        true
    }
    fn on_ack_frequency_frame(&mut self, frame: &QuicAckFrequencyFrame) -> bool {
        self.frame_count += 1;
        self.ack_frequency_frames.push(*frame);
        true
    }
    fn on_immediate_ack_frame(&mut self, frame: &QuicImmediateAckFrame) -> bool {
        self.frame_count += 1;
        self.immediate_ack_frames.push(*frame);
        true
    }
    fn on_reset_stream_at_frame(&mut self, frame: &QuicResetStreamAtFrame) -> bool {
        self.frame_count += 1;
        self.reset_stream_at_frames.push(*frame);
        true
    }
    fn on_max_streams_frame(&mut self, frame: &QuicMaxStreamsFrame) -> bool {
        self.frame_count += 1;
        self.max_streams_frames.push(*frame);
        true
    }
    fn on_streams_blocked_frame(&mut self, frame: &QuicStreamsBlockedFrame) -> bool {
        self.frame_count += 1;
        self.streams_blocked_frames.push(*frame);
        true
    }
}

/// The direct drive: `packet`'s frames, after its header's `header_len` bytes, read at the 1-RTT level.
fn process_frames(
    framer: &mut QuicFramer,
    visitor: &mut TestQuicVisitor,
    packet: &[u8],
    header_len: usize,
) -> bool {
    let mut reader = QuicDataReader::new(&packet[header_len..]);
    framer.process_ietf_frame_data(
        visitor,
        &mut reader,
        EncryptionLevel::ENCRYPTION_FORWARD_SECURE,
        EncryptionLevel::ENCRYPTION_FORWARD_SECURE,
    )
}

/// CheckFramingBoundaries: each prefix of the packet that ends within a fragment with an error fails with it.
fn check_framing_boundaries(
    fragments: &[Fragment],
    header_fragments: usize,
    error_code: QuicErrorCode,
) {
    let packet = assemble(fragments);
    let header_len: usize = fragments[..header_fragments]
        .iter()
        .map(|f| f.fragment.len())
        .sum();
    for i in header_len..packet.len() {
        let mut len = 0;
        let mut expected_error = "";
        for fragment in fragments {
            len += fragment.fragment.len();
            if i < len {
                expected_error = fragment.error_if_missing;
                break;
            }
        }
        if expected_error.is_empty() {
            continue;
        }
        let mut framer = QuicFramer::new();
        let mut visitor = TestQuicVisitor::default();
        assert!(
            !process_frames(&mut framer, &mut visitor, &packet[..i], header_len),
            "len: {i}"
        );
        assert_eq!(expected_error, framer.detailed_error(), "len: {i}");
        assert_eq!(error_code, framer.error(), "len: {i}");
    }
}

/// Processes `fragments`' frames with a fresh framer, returning it, the visitor and whether processing succeeded.
fn process_fragments(fragments: &[Fragment]) -> (QuicFramer, TestQuicVisitor, bool) {
    let packet = assemble(fragments);
    let header_len: usize = fragments[..SHORT_HEADER_FRAGMENTS]
        .iter()
        .map(|f| f.fragment.len())
        .sum();
    let mut framer = QuicFramer::new();
    let mut visitor = TestQuicVisitor::default();
    let ok = process_frames(&mut framer, &mut visitor, &packet, header_len);
    (framer, visitor, ok)
}

/// A short-header packet followed by `frames`.
fn packet_with(frames: Vec<Fragment>) -> Vec<Fragment> {
    let mut fragments = short_header();
    fragments.extend(frames);
    fragments
}

const EPOCH: u64 = 1 << 32;
const MASK: u64 = EPOCH - 1;

/// The wire's four low bytes of `expected_packet_number`, read after `last_packet_number`, give it back.
fn check_calculate_packet_number(
    expected_packet_number: u64,
    last_packet_number: QuicPacketNumber,
) {
    let wire_packet_number = expected_packet_number & MASK;
    assert_eq!(
        expected_packet_number,
        calculate_packet_number_from_wire(
            QuicPacketNumberLength::PACKET_4BYTE_PACKET_NUMBER,
            last_packet_number,
            wire_packet_number
        ),
        "last_packet_number: {last_packet_number} wire_packet_number: {wire_packet_number}"
    );
}

#[test]
fn calculate_packet_number_from_wire_near_epoch_start() {
    // A few quick manual sanity checks.
    check_calculate_packet_number(1, QuicPacketNumber::default());
    check_calculate_packet_number(EPOCH + 1, QuicPacketNumber::new(MASK));
    check_calculate_packet_number(EPOCH, QuicPacketNumber::new(MASK));
    for j in 0..10 {
        check_calculate_packet_number(j, QuicPacketNumber::default());
        check_calculate_packet_number(EPOCH - 1 - j, QuicPacketNumber::default());
    }

    // The last number was close to the start of the range.
    for last in 1..10 {
        let last = QuicPacketNumber::new(last);
        // Small numbers do not wrap, even out of order.
        for j in 0..10 {
            check_calculate_packet_number(j, last);
        }
        // Large numbers do not wrap either, being near 0 already.
        for j in 0..10 {
            check_calculate_packet_number(EPOCH - 1 - j, last);
        }
    }
}

#[test]
fn calculate_packet_number_from_wire_near_epoch_end() {
    // The last number was close to the end of the range.
    for i in 0..10 {
        let last = QuicPacketNumber::new(EPOCH - i);
        // Small numbers wrap.
        for j in 0..10 {
            check_calculate_packet_number(EPOCH + j, last);
        }
        // Large numbers do not, even out of order.
        for j in 0..10 {
            check_calculate_packet_number(EPOCH - 1 - j, last);
        }
    }
}

/// In a non-zero epoch, reverse wrapping too.
#[test]
fn calculate_packet_number_from_wire_near_prev_epoch() {
    let prev_epoch = EPOCH;
    let cur_epoch = 2 * EPOCH;
    // The last number was close to the start of the range.
    for i in 0..10 {
        let last = QuicPacketNumber::new(cur_epoch + i);
        // Small numbers do not wrap, even out of order.
        for j in 0..10 {
            check_calculate_packet_number(cur_epoch + j, last);
        }
        // Large numbers reverse wrap.
        for j in 0..10 {
            let num = EPOCH - 1 - j;
            check_calculate_packet_number(prev_epoch + num, last);
        }
    }
}

#[test]
fn calculate_packet_number_from_wire_near_next_epoch() {
    let cur_epoch = 2 * EPOCH;
    let next_epoch = 3 * EPOCH;
    // The last number was close to the end of the range.
    for i in 0..10 {
        let last = QuicPacketNumber::new(next_epoch - 1 - i);
        // Small numbers wrap.
        for j in 0..10 {
            check_calculate_packet_number(next_epoch + j, last);
        }
        // Large numbers do not, even out of order.
        for j in 0..10 {
            let num = EPOCH - 1 - j;
            check_calculate_packet_number(cur_epoch + num, last);
        }
    }
}

#[test]
fn calculate_packet_number_from_wire_near_next_max() {
    let max_number = u64::MAX;
    let max_epoch = max_number & !MASK;
    // The last number was close to the end of the range.
    for i in 0..10 {
        // Less 1, since the next expected packet number is the last plus 1.
        let last = QuicPacketNumber::new(max_number - i - 1);
        // Small numbers do not wrap, having nowhere to go.
        for j in 0..10 {
            check_calculate_packet_number(max_epoch + j, last);
        }
        // Large numbers do not wrap either.
        for j in 0..10 {
            let num = EPOCH - 1 - j;
            check_calculate_packet_number(max_epoch + num, last);
        }
    }
}

#[test]
fn padding_frame() {
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number), connection_id, packet number
        0x43,
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        0x12, 0x34, 0x56, 0x78,
        // paddings
        0x00, 0x00,
        // frame type: IETF_STREAM with FIN, LEN and OFFSET
        0x08 | 0x01 | 0x02 | 0x04,
        // stream id, offset, data length and data
        VAR_INT62_FOUR_BYTES + 0x01, 0x02, 0x03, 0x04,
        VAR_INT62_EIGHT_BYTES + 0x3A, 0x98, 0xFE, 0xDC,
        0x32, 0x10, 0x76, 0x54,
        VAR_INT62_ONE_BYTE + 0x0c,
        b'h', b'e', b'l', b'l', b'o', b' ', b'w', b'o', b'r', b'l', b'd', b'!',
        // paddings
        0x00, 0x00,
    ];
    let mut framer = QuicFramer::new();
    let mut visitor = TestQuicVisitor::default();
    assert!(process_frames(&mut framer, &mut visitor, &packet_ietf, 13));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());

    assert_eq!(1, visitor.stream_frames.len());
    assert_eq!(0, visitor.ack_frames.len());
    assert_eq!(2, visitor.padding_frames.len());
    assert_eq!(2, visitor.padding_frames[0].num_padding_bytes);
    assert_eq!(2, visitor.padding_frames[1].num_padding_bytes);
    let (frame, data) = &visitor.stream_frames[0];
    assert_eq!(STREAM_ID, frame.stream_id);
    assert!(frame.fin);
    assert_eq!(STREAM_OFFSET, frame.offset);
    assert_eq!(b"hello world!", data.as_slice());
}

#[test]
fn stream_frame() {
    let packet_ietf = packet_with(vec![
        // frame type: IETF_STREAM with FIN, LEN and OFFSET
        frag("", &[0x08 | 0x01 | 0x02 | 0x04]),
        frag(
            "Unable to read IETF_STREAM frame stream id/count.",
            &[VAR_INT62_FOUR_BYTES + 0x01, 0x02, 0x03, 0x04],
        ),
        frag(
            "Unable to read stream data offset.",
            &[
                VAR_INT62_EIGHT_BYTES + 0x3A,
                0x98,
                0xFE,
                0xDC,
                0x32,
                0x10,
                0x76,
                0x54,
            ],
        ),
        frag(
            "Unable to read stream data length.",
            &[VAR_INT62_ONE_BYTE + 0x0c],
        ),
        frag("Unable to read frame data.", b"hello world!"),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(1, visitor.stream_frames.len());
    assert_eq!(0, visitor.ack_frames.len());
    let (frame, data) = &visitor.stream_frames[0];
    assert_eq!(STREAM_ID, frame.stream_id);
    assert!(frame.fin);
    assert_eq!(STREAM_OFFSET, frame.offset);
    assert_eq!(b"hello world!", data.as_slice());

    check_framing_boundaries(
        &packet_ietf,
        SHORT_HEADER_FRAGMENTS,
        QuicErrorCode::QUIC_INVALID_STREAM_DATA,
    );
}

/// A stream frame with no data.
#[test]
fn empty_stream_frame() {
    let packet = packet_with(vec![
        frag("", &[0x08 | 0x01 | 0x02 | 0x04]),
        frag(
            "Unable to read IETF_STREAM frame stream id/count.",
            &[VAR_INT62_FOUR_BYTES + 0x01, 0x02, 0x03, 0x04],
        ),
        frag(
            "Unable to read stream data offset.",
            &[
                VAR_INT62_EIGHT_BYTES + 0x3A,
                0x98,
                0xFE,
                0xDC,
                0x32,
                0x10,
                0x76,
                0x54,
            ],
        ),
        frag("Unable to read stream data length.", &[VAR_INT62_ONE_BYTE]),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(1, visitor.stream_frames.len());
    assert_eq!(0, visitor.ack_frames.len());
    let (frame, _) = &visitor.stream_frames[0];
    assert_eq!(STREAM_ID, frame.stream_id);
    assert!(frame.fin);
    assert_eq!(STREAM_OFFSET, frame.offset);
    assert_eq!(0, frame.data_length);

    check_framing_boundaries(
        &packet,
        SHORT_HEADER_FRAGMENTS,
        QuicErrorCode::QUIC_INVALID_STREAM_DATA,
    );
}

#[test]
fn ack_frame_one_ack_block() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_ACK)
        frag("", &[0x02]),
        frag(
            "Unable to read largest acked.",
            &[VAR_INT62_TWO_BYTES + 0x12, 0x34],
        ),
        frag("Unable to read ack delay time.", &[VAR_INT62_ONE_BYTE]),
        frag("Unable to read ack block count.", &[VAR_INT62_ONE_BYTE]),
        frag(
            "Unable to read first ack block length.",
            &[VAR_INT62_TWO_BYTES + 0x12, 0x33],
        ),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(0, visitor.stream_frames.len());
    assert_eq!(1, visitor.ack_frames.len());
    let frame = &visitor.ack_frames[0];
    assert_eq!(
        QuicPacketNumber::new(SMALL_LARGEST_OBSERVED),
        largest_acked(frame)
    );
    assert_eq!(4660, frame.packets.num_packets_slow());

    check_framing_boundaries(
        &packet_ietf,
        SHORT_HEADER_FRAGMENTS,
        QuicErrorCode::QUIC_INVALID_ACK_DATA,
    );
}

#[test]
fn first_ack_frame_underflow() {
    let packet_ietf = packet_with(vec![
        frag("", &[0x02]),
        frag(
            "Unable to read largest acked.",
            &[VAR_INT62_TWO_BYTES + 0x12, 0x34],
        ),
        frag("Unable to read ack delay time.", &[VAR_INT62_ONE_BYTE]),
        frag("Unable to read ack block count.", &[VAR_INT62_ONE_BYTE]),
        frag(
            "Unable to read first ack block length.",
            &[VAR_INT62_TWO_BYTES + 0x28, 0x88],
        ),
    ]);
    let (_, _, ok) = process_fragments(&packet_ietf);
    assert!(!ok);
    check_framing_boundaries(
        &packet_ietf,
        SHORT_HEADER_FRAGMENTS,
        QuicErrorCode::QUIC_INVALID_ACK_DATA,
    );
}

#[test]
fn third_ack_block_underflow_gap() {
    let packet_ietf = packet_with(vec![
        frag("", &[0x02]),
        frag("Unable to read largest acked.", &[VAR_INT62_ONE_BYTE + 63]),
        frag("Unable to read ack delay time.", &[VAR_INT62_ONE_BYTE]),
        frag(
            "Unable to read ack block count.",
            &[VAR_INT62_ONE_BYTE + 0x02],
        ),
        // Ack 14 packets, 50..=63.
        frag(
            "Unable to read first ack block length.",
            &[VAR_INT62_ONE_BYTE + 13],
        ),
        // A gap of 10 packets, 40..=49.
        frag("Unable to read gap block value.", &[VAR_INT62_ONE_BYTE + 9]),
        // Ack 10 packets, 30..=39.
        frag("Unable to read ack block value.", &[VAR_INT62_ONE_BYTE + 9]),
        // A gap of 30 packets, 0..=29.
        frag(
            "Unable to read gap block value.",
            &[VAR_INT62_ONE_BYTE + 29],
        ),
        frag(
            "Underflow with gap block length 30 previous ack block start is 30.",
            &[VAR_INT62_ONE_BYTE + 10],
        ),
    ]);
    let (framer, _, ok) = process_fragments(&packet_ietf);
    assert!(!ok);
    assert_eq!(
        framer.detailed_error(),
        "Underflow with gap block length 30 previous ack block start is 30."
    );
    check_framing_boundaries(
        &packet_ietf,
        SHORT_HEADER_FRAGMENTS,
        QuicErrorCode::QUIC_INVALID_ACK_DATA,
    );
}

#[test]
fn third_ack_block_underflow_ack() {
    let packet_ietf = packet_with(vec![
        frag("", &[0x02]),
        frag("Unable to read largest acked.", &[VAR_INT62_ONE_BYTE + 63]),
        frag("Unable to read ack delay time.", &[VAR_INT62_ONE_BYTE]),
        frag(
            "Unable to read ack block count.",
            &[VAR_INT62_ONE_BYTE + 0x02],
        ),
        // 50 packet numbers left.
        frag(
            "Unable to read first ack block length.",
            &[VAR_INT62_ONE_BYTE + 13],
        ),
        // 40 left.
        frag(
            "Unable to read gap block value.",
            &[VAR_INT62_ONE_BYTE + 10],
        ),
        // 30 left.
        frag(
            "Unable to read ack block value.",
            &[VAR_INT62_ONE_BYTE + 10],
        ),
        // The gap is fine; 29 left.
        frag("Unable to read gap block value.", &[VAR_INT62_ONE_BYTE + 1]),
        // Using all 30 is an error.
        frag(
            "Unable to read ack block value.",
            &[VAR_INT62_ONE_BYTE + 30],
        ),
    ]);
    let (framer, _, ok) = process_fragments(&packet_ietf);
    assert!(!ok);
    assert_eq!(
        framer.detailed_error(),
        "Underflow with ack block length 31 latest ack block end is 25."
    );
    check_framing_boundaries(
        &packet_ietf,
        SHORT_HEADER_FRAGMENTS,
        QuicErrorCode::QUIC_INVALID_ACK_DATA,
    );
}

#[test]
fn ack_block_underflow_gap_wrap() {
    let packet_ietf = packet_with(vec![
        frag("", &[0x02]),
        frag("Unable to read largest acked.", &[VAR_INT62_ONE_BYTE + 10]),
        frag("Unable to read ack delay time.", &[VAR_INT62_ONE_BYTE]),
        frag("Unable to read ack block count.", &[VAR_INT62_ONE_BYTE + 1]),
        // Ack packets 1..=10.
        frag(
            "Unable to read first ack block length.",
            &[VAR_INT62_ONE_BYTE + 9],
        ),
        // A gap of 2 packets, -1..=0, which would wrap.
        frag("Unable to read gap block value.", &[VAR_INT62_ONE_BYTE + 1]),
        frag(
            "Underflow with gap block length 2 previous ack block start is 1.",
            &[VAR_INT62_ONE_BYTE + 9],
        ),
    ]);
    let (framer, _, ok) = process_fragments(&packet_ietf);
    assert!(!ok);
    assert_eq!(
        framer.detailed_error(),
        "Underflow with gap block length 2 previous ack block start is 1."
    );
    check_framing_boundaries(
        &packet_ietf,
        SHORT_HEADER_FRAGMENTS,
        QuicErrorCode::QUIC_INVALID_ACK_DATA,
    );
}

#[test]
fn ack_block_underflow_ack_wrap() {
    let packet_ietf = packet_with(vec![
        frag("", &[0x02]),
        frag("Unable to read largest acked.", &[VAR_INT62_ONE_BYTE + 10]),
        frag("Unable to read ack delay time.", &[VAR_INT62_ONE_BYTE]),
        frag("Unable to read ack block count.", &[VAR_INT62_ONE_BYTE + 1]),
        // Ack packets 4..=10.
        frag(
            "Unable to read first ack block length.",
            &[VAR_INT62_ONE_BYTE + 6],
        ),
        // A gap of 2 packets, 2..=3.
        frag("Unable to read gap block value.", &[VAR_INT62_ONE_BYTE + 1]),
        // Would wrap.
        frag("Unable to read ack block value.", &[VAR_INT62_ONE_BYTE + 9]),
    ]);
    let (framer, _, ok) = process_fragments(&packet_ietf);
    assert!(!ok);
    assert_eq!(
        framer.detailed_error(),
        "Underflow with ack block length 10 latest ack block end is 1."
    );
    check_framing_boundaries(
        &packet_ietf,
        SHORT_HEADER_FRAGMENTS,
        QuicErrorCode::QUIC_INVALID_ACK_DATA,
    );
}

#[test]
fn ack_block_acks_everything() {
    let packet_ietf = packet_with(vec![
        frag("", &[0x02]),
        frag(
            "Unable to read largest acked.",
            &[
                VAR_INT62_EIGHT_BYTES + 0x3f,
                0xff,
                0xff,
                0xff,
                0xff,
                0xff,
                0xff,
                0xff,
            ],
        ),
        frag("Unable to read ack delay time.", &[VAR_INT62_ONE_BYTE]),
        frag("Unable to read ack block count.", &[VAR_INT62_ONE_BYTE]),
        frag(
            "Unable to read first ack block length.",
            &[
                VAR_INT62_EIGHT_BYTES + 0x3f,
                0xff,
                0xff,
                0xff,
                0xff,
                0xff,
                0xff,
                0xfe,
            ],
        ),
    ]);
    let (_, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(1, visitor.ack_frames.len());
    let frame = &visitor.ack_frames[0];
    assert_eq!(1, frame.packets.num_intervals());
    assert_eq!(
        QuicPacketNumber::new(LARGEST_IETF_LARGEST_OBSERVED),
        largest_acked(frame)
    );
    assert_eq!(
        LARGEST_IETF_LARGEST_OBSERVED,
        frame.packets.num_packets_slow()
    );
}

/// With no maximum of receive timestamps per ACK, which Chrome never sets, an ACK_RECEIVE_TIMESTAMPS frame is
/// refused.
#[test]
fn ack_receive_timestamps_error_by_default() {
    for frame_type in [0x03178307u32, 0x03178308] {
        // The type as a 4-byte variable-length integer, then an ACK's largest acked, delay, count and block.
        let mut packet = vec![0u8; 13];
        packet.extend((frame_type | 0x8000_0000).to_be_bytes());
        packet.extend([VAR_INT62_TWO_BYTES + 0x12, 0x34, 0x00, 0x00, 0x00]);
        let mut framer = QuicFramer::new();
        let mut visitor = TestQuicVisitor::default();
        assert!(!process_frames(&mut framer, &mut visitor, &packet, 13));
        assert_eq!(QuicErrorCode::QUIC_INVALID_FRAME_DATA, framer.error());
        assert_eq!("Unsupported frame type.", framer.detailed_error());
        assert!(visitor.ack_frames.is_empty());
    }
}
