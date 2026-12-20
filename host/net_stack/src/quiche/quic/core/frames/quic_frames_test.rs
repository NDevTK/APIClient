//! quiche/quic/core/frames/quic_frames_test.cc at 0b2bc13f, case for case.
//! - GoAwayFrameToString and StopWaitingFrameToString are not ported: GOAWAY and STOP_WAITING are gQUIC frames,
//!   which Chrome's client neither builds nor parses under RFCv1, so neither frame is ported. CopyQuicFrames
//!   leaves the two types out of its list for that reason.
//! - A frame wrapped in QuicFrame is owned by it, so a case that changes the frame after wrapping it changes it
//!   through the QuicFrame. DeleteFrame and DeleteFrames are drops.
//! - ReversedIterators steps back from end() and rend() with next_back() on the forward and reversed iterators.

use super::quic_ack_frame::{PacketNumberQueue, QuicAckFrame, is_awaiting_packet};
use super::quic_ack_frequency_frame::QuicAckFrequencyFrame;
use super::quic_blocked_frame::QuicBlockedFrame;
use super::quic_connection_close_frame::QuicConnectionCloseFrame;
use super::quic_datagram_frame::QuicDatagramFrame;
use super::quic_frame::*;
use super::quic_handshake_done_frame::QuicHandshakeDoneFrame;
use super::quic_immediate_ack_frame::QuicImmediateAckFrame;
use super::quic_max_streams_frame::QuicMaxStreamsFrame;
use super::quic_mtu_discovery_frame::QuicMtuDiscoveryFrame;
use super::quic_padding_frame::QuicPaddingFrame;
use super::quic_path_challenge_frame::QuicPathChallengeFrame;
use super::quic_path_response_frame::QuicPathResponseFrame;
use super::quic_ping_frame::QuicPingFrame;
use super::quic_stop_sending_frame::QuicStopSendingFrame;
use super::quic_stream_frame::QuicStreamFrame;
use super::quic_streams_blocked_frame::QuicStreamsBlockedFrame;
use super::quic_window_update_frame::QuicWindowUpdateFrame;
use crate::quiche::quic::core::quic_error_codes::{
    QuicErrorCode, QuicHttp3ErrorCode, QuicIetfTransportErrorCodes, QuicRstStreamErrorCode,
};
use crate::quiche::quic::core::quic_interval::QuicInterval;
use crate::quiche::quic::core::quic_packet_number::QuicPacketNumber;
use crate::quiche::quic::core::quic_time::{QuicTime, QuicTimeDelta};
use crate::quiche::quic::core::quic_types::{
    QuicConnectionCloseType, QuicFrameType, QuicIetfFrameType,
};
use crate::quiche::quic::test_tools::quic_test_utils::test_connection_id;

fn pn(n: u64) -> QuicPacketNumber {
    QuicPacketNumber::new(n)
}

fn pn_interval(min: u64, max: u64) -> QuicInterval<QuicPacketNumber> {
    QuicInterval::new(pn(min), pn(max))
}

fn intervals(queue: &PacketNumberQueue) -> Vec<QuicInterval<QuicPacketNumber>> {
    queue.iter().cloned().collect()
}

/// An ACK frame acking `packets` with an ack delay of 3 µs and one received packet time at 7 µs.
fn ack_frame(largest_acked: u64, received: u64) -> QuicAckFrame {
    let mut frame = QuicAckFrame {
        largest_acked: pn(largest_acked),
        ack_delay_time: QuicTimeDelta::from_microseconds(3),
        ..QuicAckFrame::default()
    };
    frame.received_packet_times = vec![(
        pn(received),
        QuicTime::zero() + QuicTimeDelta::from_microseconds(7),
    )];
    frame
}

#[test]
fn ack_frame_to_string() {
    let mut frame = ack_frame(5, 6);
    frame.packets.add(pn(4));
    frame.packets.add(pn(5));
    assert_eq!(
        "{ largest_acked: 5, ack_delay_time: 3, packets: [ 4...5  ], received_packets: [ 6 at 7  ], \
         ecn_counters_populated: 0 }\n",
        frame.to_string()
    );
    let quic_frame = QuicFrame::Ack(Box::new(frame));
    assert!(!is_control_frame(quic_frame.frame_type()));
}

#[test]
fn ack_frame_to_string_multiple_intervals() {
    let mut frame = ack_frame(6, 7);
    for n in [1, 2, 3, 5, 6] {
        frame.packets.add(pn(n));
    }
    assert_eq!(
        "{ largest_acked: 6, ack_delay_time: 3, packets: [ 1...3 5...6  ], received_packets: [ 7 at 7  ], \
         ecn_counters_populated: 0 }\n",
        frame.to_string()
    );
    let quic_frame = QuicFrame::Ack(Box::new(frame));
    assert!(!is_control_frame(quic_frame.frame_type()));
}

#[test]
fn ack_frame_to_string_multiple_intervals_single_packet_range() {
    let mut frame = ack_frame(6, 7);
    for n in [1, 5, 6] {
        frame.packets.add(pn(n));
    }
    assert_eq!(
        "{ largest_acked: 6, ack_delay_time: 3, packets: [ 1 5...6  ], received_packets: [ 7 at 7  ], \
         ecn_counters_populated: 0 }\n",
        frame.to_string()
    );
    let quic_frame = QuicFrame::Ack(Box::new(frame));
    assert!(!is_control_frame(quic_frame.frame_type()));
}

#[test]
fn big_ack_frame_to_string() {
    let mut frame = ack_frame(500, 500);
    frame.packets.add_range(pn(4), pn(501));
    assert_eq!(
        "{ largest_acked: 500, ack_delay_time: 3, packets: [ 4...500  ], received_packets: [ 500 at 7  ], \
         ecn_counters_populated: 0 }\n",
        frame.to_string()
    );
    let quic_frame = QuicFrame::Ack(Box::new(frame));
    assert!(!is_control_frame(quic_frame.frame_type()));
}

#[test]
fn padding_frame_to_string() {
    let frame = QuicPaddingFrame {
        num_padding_bytes: 1,
    };
    assert_eq!("{ num_padding_bytes: 1 }\n", frame.to_string());
    let quic_frame = QuicFrame::Padding(frame);
    assert!(!is_control_frame(quic_frame.frame_type()));
}

#[test]
fn rst_stream_frame_to_string() {
    let mut frame = QuicFrame::RstStream(Box::default());
    set_control_frame_id(1, &mut frame);
    assert_eq!(1, get_control_frame_id(&frame));
    let QuicFrame::RstStream(rst_stream) = &mut frame else {
        unreachable!()
    };
    rst_stream.stream_id = 1;
    rst_stream.byte_offset = 3;
    rst_stream.error_code = QuicRstStreamErrorCode::QUIC_STREAM_CANCELLED;
    assert_eq!(
        "{ control_frame_id: 1, stream_id: 1, byte_offset: 3, error_code: 6, ietf_error_code: 0 }\n",
        rst_stream.to_string()
    );
    assert!(is_control_frame(frame.frame_type()));
}

#[test]
fn stop_sending_frame_to_string() {
    let mut frame = QuicFrame::StopSending(QuicStopSendingFrame::default());
    set_control_frame_id(1, &mut frame);
    assert_eq!(1, get_control_frame_id(&frame));
    let QuicFrame::StopSending(stop_sending) = &mut frame else {
        unreachable!()
    };
    stop_sending.stream_id = 321;
    stop_sending.error_code = QuicRstStreamErrorCode::QUIC_STREAM_CANCELLED;
    stop_sending.ietf_error_code = QuicHttp3ErrorCode::REQUEST_CANCELLED as u64;
    assert_eq!(
        "{ control_frame_id: 1, stream_id: 321, error_code: 6, ietf_error_code: 268 }\n",
        stop_sending.to_string()
    );
}

#[test]
fn new_connection_id_frame_to_string() {
    let mut frame = QuicFrame::NewConnectionId(Box::default());
    set_control_frame_id(1, &mut frame);
    let frame_copy = copy_retransmittable_control_frame(&frame);
    assert_eq!(1, get_control_frame_id(&frame_copy));
    let QuicFrame::NewConnectionId(new_connection_id_frame) = &mut frame else {
        unreachable!()
    };
    new_connection_id_frame.connection_id = test_connection_id(2);
    new_connection_id_frame.sequence_number = 2;
    new_connection_id_frame.retire_prior_to = 1;
    new_connection_id_frame.stateless_reset_token =
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
    assert_eq!(
        "{ control_frame_id: 1, connection_id: 0000000000000002, sequence_number: 2, retire_prior_to: 1 }\n",
        new_connection_id_frame.to_string()
    );
    assert!(is_control_frame(frame_copy.frame_type()));
}

#[test]
fn retire_connection_id_frame_to_string() {
    let mut frame = QuicFrame::RetireConnectionId(Box::default());
    set_control_frame_id(1, &mut frame);
    let frame_copy = copy_retransmittable_control_frame(&frame);
    assert_eq!(1, get_control_frame_id(&frame_copy));
    let QuicFrame::RetireConnectionId(retire_connection_id_frame) = &mut frame else {
        unreachable!()
    };
    retire_connection_id_frame.sequence_number = 1;
    assert_eq!(
        "{ control_frame_id: 1, sequence_number: 1 }\n",
        retire_connection_id_frame.to_string()
    );
    assert!(is_control_frame(frame_copy.frame_type()));
}

#[test]
fn streams_blocked_frame_to_string() {
    let mut frame = QuicFrame::StreamsBlocked(QuicStreamsBlockedFrame::default());
    set_control_frame_id(1, &mut frame);
    assert_eq!(1, get_control_frame_id(&frame));
    let QuicFrame::StreamsBlocked(streams_blocked) = &mut frame else {
        unreachable!()
    };
    streams_blocked.stream_count = 321;
    streams_blocked.unidirectional = false;
    assert_eq!(
        "{ control_frame_id: 1, stream count: 321, bidirectional }\n",
        streams_blocked.to_string()
    );
    assert!(is_control_frame(frame.frame_type()));
}

#[test]
fn max_streams_frame_to_string() {
    let mut frame = QuicFrame::MaxStreams(QuicMaxStreamsFrame::default());
    set_control_frame_id(1, &mut frame);
    assert_eq!(1, get_control_frame_id(&frame));
    let QuicFrame::MaxStreams(max_streams) = &mut frame else {
        unreachable!()
    };
    max_streams.stream_count = 321;
    max_streams.unidirectional = true;
    assert_eq!(
        "{ control_frame_id: 1, stream_count: 321, unidirectional }\n",
        max_streams.to_string()
    );
    assert!(is_control_frame(frame.frame_type()));
}

#[test]
fn connection_close_frame_to_string() {
    let frame = QuicConnectionCloseFrame {
        quic_error_code: QuicErrorCode::QUIC_NETWORK_IDLE_TIMEOUT,
        error_details: "No recent network activity.".to_string(),
        ..QuicConnectionCloseFrame::default()
    };
    assert_eq!(
        "{ Close type: GOOGLE_QUIC_CONNECTION_CLOSE, quic_error_code: QUIC_NETWORK_IDLE_TIMEOUT, \
         error_details: 'No recent network activity.'}\n",
        frame.to_string()
    );
    let quic_frame = QuicFrame::ConnectionClose(Box::new(frame));
    assert!(!is_control_frame(quic_frame.frame_type()));
}

#[test]
fn transport_connection_close_frame_to_string() {
    let frame = QuicConnectionCloseFrame {
        close_type: QuicConnectionCloseType::IETF_QUIC_TRANSPORT_CONNECTION_CLOSE,
        wire_error_code: QuicIetfTransportErrorCodes::FINAL_SIZE_ERROR.0,
        quic_error_code: QuicErrorCode::QUIC_NETWORK_IDLE_TIMEOUT,
        error_details: "No recent network activity.".to_string(),
        transport_close_frame_type: QuicIetfFrameType::IETF_STREAM.0,
    };
    assert_eq!(
        "{ Close type: IETF_QUIC_TRANSPORT_CONNECTION_CLOSE, wire_error_code: FINAL_SIZE_ERROR, \
         quic_error_code: QUIC_NETWORK_IDLE_TIMEOUT, error_details: 'No recent network activity.', \
         frame_type: IETF_STREAM}\n",
        frame.to_string()
    );
    let quic_frame = QuicFrame::ConnectionClose(Box::new(frame));
    assert!(!is_control_frame(quic_frame.frame_type()));
}

#[test]
fn window_update_frame_to_string() {
    let mut frame = QuicFrame::WindowUpdate(QuicWindowUpdateFrame::default());
    set_control_frame_id(3, &mut frame);
    assert_eq!(3, get_control_frame_id(&frame));
    let QuicFrame::WindowUpdate(window_update) = &mut frame else {
        unreachable!()
    };
    window_update.stream_id = 1;
    window_update.max_data = 2;
    assert_eq!(
        "{ control_frame_id: 3, stream_id: 1, max_data: 2 }\n",
        window_update.to_string()
    );
    assert!(is_control_frame(frame.frame_type()));
}

#[test]
fn blocked_frame_to_string() {
    let mut frame = QuicFrame::Blocked(QuicBlockedFrame::default());
    set_control_frame_id(4, &mut frame);
    assert_eq!(4, get_control_frame_id(&frame));
    let QuicFrame::Blocked(blocked) = &mut frame else {
        unreachable!()
    };
    blocked.stream_id = 1;
    blocked.offset = 2;
    assert_eq!(
        "{ control_frame_id: 4, stream_id: 1, offset: 2 }\n",
        blocked.to_string()
    );
    assert!(is_control_frame(frame.frame_type()));
}

#[test]
fn ping_frame_to_string() {
    let mut frame = QuicFrame::Ping(QuicPingFrame::default());
    set_control_frame_id(5, &mut frame);
    assert_eq!(5, get_control_frame_id(&frame));
    let QuicFrame::Ping(ping) = &frame else {
        unreachable!()
    };
    assert_eq!("{ control_frame_id: 5 }\n", ping.to_string());
    assert!(is_control_frame(frame.frame_type()));
}

#[test]
fn handshake_done_frame_to_string() {
    let mut frame = QuicFrame::HandshakeDone(QuicHandshakeDoneFrame::default());
    set_control_frame_id(6, &mut frame);
    assert_eq!(6, get_control_frame_id(&frame));
    let QuicFrame::HandshakeDone(handshake_done) = &frame else {
        unreachable!()
    };
    assert_eq!("{ control_frame_id: 6 }\n", handshake_done.to_string());
    assert!(is_control_frame(frame.frame_type()));
}

#[test]
fn quic_ack_frequency_frame_to_string() {
    let ack_frequency_frame = QuicAckFrequencyFrame {
        sequence_number: 1,
        ack_eliciting_threshold: 2,
        requested_max_ack_delay: QuicTimeDelta::from_milliseconds(25),
        reordering_threshold: 0,
        ..QuicAckFrequencyFrame::default()
    };
    let mut frame = QuicFrame::AckFrequency(Box::new(ack_frequency_frame));
    assert_eq!(QuicFrameType::ACK_FREQUENCY_FRAME, frame.frame_type());
    set_control_frame_id(6, &mut frame);
    assert_eq!(6, get_control_frame_id(&frame));
    let QuicFrame::AckFrequency(ack_frequency_frame) = &frame else {
        unreachable!()
    };
    assert_eq!(
        "{ control_frame_id: 6, sequence_number: 1, ack_eliciting_threshold: 2, requested_max_ack_delay_ms: 25, \
         reordering_threshold: 0 }\n",
        ack_frequency_frame.to_string()
    );
    assert!(is_control_frame(frame.frame_type()));
}

#[test]
fn quic_immediate_ack_frame_to_string() {
    let frame = QuicFrame::ImmediateAck(QuicImmediateAckFrame);
    let QuicFrame::ImmediateAck(immediate_ack_frame) = &frame else {
        unreachable!()
    };
    assert_eq!("{ }\n", immediate_ack_frame.to_string());
    assert!(!is_control_frame(frame.frame_type()));
}

#[test]
fn stream_frame_to_string() {
    let frame = QuicStreamFrame {
        stream_id: 1,
        fin: false,
        offset: 2,
        data_length: 3,
        ..QuicStreamFrame::default()
    };
    assert_eq!(
        "{ stream_id: 1, fin: 0, offset: 2, length: 3 }\n",
        frame.to_string()
    );
    assert!(!is_control_frame(QuicFrame::Stream(frame).frame_type()));
}

#[test]
fn is_awaiting_packet_reads_the_acked_set() {
    let mut ack_frame1 = QuicAckFrame {
        largest_acked: pn(10),
        ..QuicAckFrame::default()
    };
    ack_frame1.packets.add_range(pn(1), pn(11));
    assert!(is_awaiting_packet(
        &ack_frame1,
        pn(11),
        QuicPacketNumber::default()
    ));
    assert!(!is_awaiting_packet(
        &ack_frame1,
        pn(1),
        QuicPacketNumber::default()
    ));

    ack_frame1.packets.add(pn(12));
    assert!(is_awaiting_packet(
        &ack_frame1,
        pn(11),
        QuicPacketNumber::default()
    ));

    let mut ack_frame2 = QuicAckFrame {
        largest_acked: pn(100),
        ..QuicAckFrame::default()
    };
    ack_frame2.packets.add_range(pn(21), pn(100));
    assert!(!is_awaiting_packet(&ack_frame2, pn(11), pn(20)));
    assert!(!is_awaiting_packet(&ack_frame2, pn(80), pn(20)));
    assert!(is_awaiting_packet(&ack_frame2, pn(101), pn(20)));

    ack_frame2.packets.add_range(pn(102), pn(200));
    assert!(is_awaiting_packet(&ack_frame2, pn(101), pn(20)));
}

#[test]
fn add_packet() {
    let mut ack_frame1 = QuicAckFrame::default();
    ack_frame1.packets.add(pn(1));
    ack_frame1.packets.add(pn(99));

    assert_eq!(2, ack_frame1.packets.num_intervals());
    assert_eq!(pn(1), ack_frame1.packets.min());
    assert_eq!(pn(99), ack_frame1.packets.max());
    assert_eq!(
        vec![pn_interval(1, 2), pn_interval(99, 100)],
        intervals(&ack_frame1.packets)
    );

    ack_frame1.packets.add(pn(20));
    assert_eq!(3, ack_frame1.packets.num_intervals());
    assert_eq!(
        vec![pn_interval(1, 2), pn_interval(20, 21), pn_interval(99, 100)],
        intervals(&ack_frame1.packets)
    );

    ack_frame1.packets.add(pn(19));
    ack_frame1.packets.add(pn(21));
    let expected_intervals3 = vec![pn_interval(1, 2), pn_interval(19, 22), pn_interval(99, 100)];
    assert_eq!(expected_intervals3, intervals(&ack_frame1.packets));

    ack_frame1.packets.add(pn(20));
    assert_eq!(expected_intervals3, intervals(&ack_frame1.packets));

    let mut ack_frame2 = QuicAckFrame::default();
    for n in [20, 40, 60, 10, 80] {
        ack_frame2.packets.add(pn(n));
    }
    assert_eq!(
        vec![
            pn_interval(10, 11),
            pn_interval(20, 21),
            pn_interval(40, 41),
            pn_interval(60, 61),
            pn_interval(80, 81)
        ],
        intervals(&ack_frame2.packets)
    );
}

#[test]
fn add_interval() {
    let mut ack_frame1 = QuicAckFrame::default();
    ack_frame1.packets.add_range(pn(1), pn(10));
    ack_frame1.packets.add_range(pn(50), pn(100));

    assert_eq!(2, ack_frame1.packets.num_intervals());
    assert_eq!(pn(1), ack_frame1.packets.min());
    assert_eq!(pn(99), ack_frame1.packets.max());
    assert_eq!(
        vec![pn_interval(1, 10), pn_interval(50, 100)],
        intervals(&ack_frame1.packets)
    );

    // A range in the middle.
    ack_frame1.packets.add_range(pn(20), pn(30));
    let expected_intervals2 = vec![
        pn_interval(1, 10),
        pn_interval(20, 30),
        pn_interval(50, 100),
    ];
    assert_eq!(
        expected_intervals2.len(),
        ack_frame1.packets.num_intervals()
    );
    assert_eq!(expected_intervals2, intervals(&ack_frame1.packets));

    // Ranges at both ends.
    let mut ack_frame2 = QuicAckFrame::default();
    for (lower, higher) in [(20, 25), (40, 45), (60, 65), (10, 15), (80, 85)] {
        ack_frame2.packets.add_range(pn(lower), pn(higher));
    }
    assert_eq!(
        vec![
            pn_interval(10, 15),
            pn_interval(20, 25),
            pn_interval(40, 45),
            pn_interval(60, 65),
            pn_interval(80, 85)
        ],
        intervals(&ack_frame2.packets)
    );
}

#[test]
fn add_adjacent_forward() {
    let mut ack_frame1 = QuicAckFrame::default();
    ack_frame1.packets.add(pn(49));
    ack_frame1.packets.add_range(pn(50), pn(60));
    ack_frame1.packets.add_range(pn(60), pn(70));
    ack_frame1.packets.add_range(pn(70), pn(100));
    assert_eq!(vec![pn_interval(49, 100)], intervals(&ack_frame1.packets));
}

#[test]
fn add_adjacent_reverse() {
    let mut ack_frame1 = QuicAckFrame::default();
    ack_frame1.packets.add_range(pn(70), pn(100));
    ack_frame1.packets.add_range(pn(60), pn(70));
    ack_frame1.packets.add_range(pn(50), pn(60));
    ack_frame1.packets.add(pn(49));
    assert_eq!(vec![pn_interval(49, 100)], intervals(&ack_frame1.packets));
}

#[test]
fn remove_smallest_interval() {
    let mut ack_frame1 = QuicAckFrame {
        largest_acked: pn(100),
        ..QuicAckFrame::default()
    };
    ack_frame1.packets.add_range(pn(51), pn(60));
    ack_frame1.packets.add_range(pn(71), pn(80));
    ack_frame1.packets.add_range(pn(91), pn(100));
    ack_frame1.packets.remove_smallest_interval();
    assert_eq!(2, ack_frame1.packets.num_intervals());
    assert_eq!(pn(71), ack_frame1.packets.min());
    assert_eq!(pn(99), ack_frame1.packets.max());

    ack_frame1.packets.remove_smallest_interval();
    assert_eq!(1, ack_frame1.packets.num_intervals());
    assert_eq!(pn(91), ack_frame1.packets.min());
    assert_eq!(pn(99), ack_frame1.packets.max());
}

#[test]
fn copy_quic_frames() {
    use QuicFrameType as T;
    let mut frames = QuicFrames::new();
    let mut types = Vec::new();
    for i in 0..QuicFrameType::NUM_FRAME_TYPES as u8 {
        let frame = match i {
            x if x == T::PADDING_FRAME as u8 => QuicFrame::Padding(QuicPaddingFrame::new(-1)),
            x if x == T::RST_STREAM_FRAME as u8 => QuicFrame::RstStream(Box::default()),
            x if x == T::CONNECTION_CLOSE_FRAME as u8 => QuicFrame::ConnectionClose(Box::default()),
            x if x == T::GOAWAY_FRAME as u8 || x == T::STOP_WAITING_FRAME as u8 => continue,
            x if x == T::WINDOW_UPDATE_FRAME as u8 => {
                QuicFrame::WindowUpdate(QuicWindowUpdateFrame::default())
            }
            x if x == T::BLOCKED_FRAME as u8 => QuicFrame::Blocked(QuicBlockedFrame::default()),
            x if x == T::PING_FRAME as u8 => QuicFrame::Ping(QuicPingFrame::default()),
            x if x == T::CRYPTO_FRAME as u8 => QuicFrame::Crypto(Box::default()),
            x if x == T::STREAM_FRAME as u8 => QuicFrame::Stream(QuicStreamFrame::default()),
            x if x == T::ACK_FRAME as u8 => QuicFrame::Ack(Box::default()),
            x if x == T::MTU_DISCOVERY_FRAME as u8 => {
                QuicFrame::MtuDiscovery(QuicMtuDiscoveryFrame)
            }
            x if x == T::NEW_CONNECTION_ID_FRAME as u8 => {
                QuicFrame::NewConnectionId(Box::default())
            }
            x if x == T::MAX_STREAMS_FRAME as u8 => {
                QuicFrame::MaxStreams(QuicMaxStreamsFrame::default())
            }
            x if x == T::STREAMS_BLOCKED_FRAME as u8 => {
                QuicFrame::StreamsBlocked(QuicStreamsBlockedFrame::default())
            }
            x if x == T::PATH_RESPONSE_FRAME as u8 => {
                QuicFrame::PathResponse(QuicPathResponseFrame::default())
            }
            x if x == T::PATH_CHALLENGE_FRAME as u8 => {
                QuicFrame::PathChallenge(QuicPathChallengeFrame::default())
            }
            x if x == T::STOP_SENDING_FRAME as u8 => {
                QuicFrame::StopSending(QuicStopSendingFrame::default())
            }
            x if x == T::DATAGRAM_FRAME as u8 => QuicFrame::Datagram(Box::new(
                QuicDatagramFrame::with_slice(1, b"Datagram".to_vec()),
            )),
            x if x == T::NEW_TOKEN_FRAME as u8 => QuicFrame::NewToken(Box::default()),
            x if x == T::RETIRE_CONNECTION_ID_FRAME as u8 => {
                QuicFrame::RetireConnectionId(Box::default())
            }
            x if x == T::HANDSHAKE_DONE_FRAME as u8 => {
                QuicFrame::HandshakeDone(QuicHandshakeDoneFrame::default())
            }
            x if x == T::ACK_FREQUENCY_FRAME as u8 => QuicFrame::AckFrequency(Box::default()),
            x if x == T::IMMEDIATE_ACK_FRAME as u8 => {
                QuicFrame::ImmediateAck(QuicImmediateAckFrame)
            }
            x if x == T::RESET_STREAM_AT_FRAME as u8 => QuicFrame::ResetStreamAt(Box::default()),
            _ => panic!("Please fix CopyQuicFrames if a new frame type is added."),
        };
        assert_eq!(i, frame.frame_type() as u8);
        types.push(frame.frame_type());
        frames.push(frame);
    }

    let copy = frames.clone();
    assert_eq!(QuicFrameType::NUM_FRAME_TYPES - 2, copy.len());
    for (i, (copied, original)) in copy.iter().zip(&frames).enumerate() {
        assert_eq!(types[i], copied.frame_type());
        match (copied, original) {
            (QuicFrame::Datagram(c), QuicFrame::Datagram(o)) => {
                // The datagram's slices are copied.
                assert_eq!(1, c.datagram_id);
                assert!(c.data.is_none());
                assert_eq!(8, c.datagram_length);
                assert_eq!(1, c.datagram_data.len());
                assert_eq!(c.datagram_data[0][..8], o.datagram_data[0][..8]);
                assert!(!std::ptr::eq(
                    c.datagram_data[0].as_ptr(),
                    o.datagram_data[0].as_ptr()
                ));
            }
            (QuicFrame::PathChallenge(c), QuicFrame::PathChallenge(o)) => {
                assert_eq!(c.control_frame_id, o.control_frame_id);
                assert_eq!(c.data_buffer, o.data_buffer);
            }
            (QuicFrame::PathResponse(c), QuicFrame::PathResponse(o)) => {
                assert_eq!(c.control_frame_id, o.control_frame_id);
                assert_eq!(c.data_buffer, o.data_buffer);
            }
            _ => {}
        }
    }
}

/// A queue holding [1, 100) one interval at a time.
fn one_by_one_queue() -> PacketNumberQueue {
    let mut queue = PacketNumberQueue::new();
    for i in 1..100 {
        queue.add_range(pn(i), pn(i + 1));
    }
    queue
}

#[test]
fn packet_number_queue_add_range() {
    let mut queue = PacketNumberQueue::new();
    queue.add_range(pn(1), pn(51));
    queue.add(pn(53));

    assert!(!queue.contains(QuicPacketNumber::default()));
    for i in 1..51 {
        assert!(queue.contains(pn(i)));
    }
    assert!(!queue.contains(pn(51)));
    assert!(!queue.contains(pn(52)));
    assert!(queue.contains(pn(53)));
    assert!(!queue.contains(pn(54)));
    assert_eq!(51, queue.num_packets_slow());
    assert_eq!(pn(1), queue.min());
    assert_eq!(pn(53), queue.max());

    queue.add(pn(70));
    assert_eq!(pn(70), queue.max());
}

#[test]
fn packet_number_queue_contains() {
    let mut queue = PacketNumberQueue::new();
    assert!(!queue.contains(QuicPacketNumber::default()));
    queue.add_range(pn(5), pn(10));
    queue.add(pn(20));

    for i in 1..5 {
        assert!(!queue.contains(pn(i)));
    }
    for i in 5..10 {
        assert!(queue.contains(pn(i)));
    }
    for i in 10..20 {
        assert!(!queue.contains(pn(i)));
    }
    assert!(queue.contains(pn(20)));
    assert!(!queue.contains(pn(21)));

    let mut queue2 = PacketNumberQueue::new();
    assert!(!queue2.contains(pn(1)));
    for i in 1..51 {
        queue2.add(pn(2 * i));
    }
    assert!(!queue2.contains(QuicPacketNumber::default()));
    for i in 1..51 {
        assert_eq!(i % 2 == 0, queue2.contains(pn(i)));
    }
    assert!(!queue2.contains(pn(101)));
}

#[test]
fn packet_number_queue_removal() {
    let mut queue = PacketNumberQueue::new();
    assert!(!queue.contains(pn(51)));
    queue.add_range(pn(1), pn(100));

    assert!(queue.remove_up_to(pn(51)));
    assert!(!queue.remove_up_to(pn(51)));

    assert!(!queue.contains(QuicPacketNumber::default()));
    for i in 1..51 {
        assert!(!queue.contains(pn(i)));
    }
    for i in 51..100 {
        assert!(queue.contains(pn(i)));
    }
    assert_eq!(49, queue.num_packets_slow());
    assert_eq!(pn(51), queue.min());
    assert_eq!(pn(99), queue.max());

    let mut queue2 = PacketNumberQueue::new();
    queue2.add_range(pn(1), pn(5));
    assert!(queue2.remove_up_to(pn(3)));
    assert!(queue2.remove_up_to(pn(50)));
    assert!(queue2.empty());
}

#[test]
fn packet_number_queue_empty() {
    let mut queue = PacketNumberQueue::new();
    assert!(queue.empty());
    assert_eq!(0, queue.num_packets_slow());

    queue.add_range(pn(1), pn(100));
    assert!(queue.remove_up_to(pn(100)));
    assert!(queue.empty());
    assert_eq!(0, queue.num_packets_slow());
}

#[test]
fn packet_number_queue_log_does_not_crash() {
    let mut queue = PacketNumberQueue::new();
    let _ = queue.to_string();
    queue.add(pn(1));
    queue.add_range(pn(50), pn(100));
    let _ = queue.to_string();
}

#[test]
fn packet_number_queue_iterators() {
    let mut queue = PacketNumberQueue::new();
    queue.add_range(pn(1), pn(100));
    let actual_intervals = intervals(&queue);
    let actual_intervals2 = intervals(&one_by_one_queue());

    let expected_intervals = vec![pn_interval(1, 100)];
    assert_eq!(expected_intervals, actual_intervals);
    assert_eq!(expected_intervals, actual_intervals2);
    assert_eq!(actual_intervals, actual_intervals2);
}

#[test]
fn packet_number_queue_reversed_iterators() {
    let mut queue = PacketNumberQueue::new();
    queue.add_range(pn(1), pn(100));
    let queue2 = one_by_one_queue();
    let actual_intervals: Vec<_> = queue.iter().rev().cloned().collect();
    let actual_intervals2: Vec<_> = queue2.iter().rev().cloned().collect();

    let expected_intervals = vec![pn_interval(1, 100)];
    assert_eq!(expected_intervals, actual_intervals);
    assert_eq!(expected_intervals, actual_intervals2);
    assert_eq!(actual_intervals, actual_intervals2);

    let mut queue3 = PacketNumberQueue::new();
    for i in 1..20 {
        queue3.add(pn(2 * i));
    }
    let mut forward = queue3.iter();
    let mut reversed = queue3.iter().rev();
    let begin = forward.next();
    let end_minus_one = forward.next_back();
    let rbegin = reversed.next();
    let rend_minus_one = reversed.next_back();
    assert_eq!(begin, rend_minus_one);
    assert_eq!(rbegin, end_minus_one);
}

#[test]
fn packet_number_queue_interval_length_and_remove_interval() {
    let mut queue = PacketNumberQueue::new();
    queue.add_range(pn(1), pn(10));
    queue.add_range(pn(20), pn(30));
    queue.add_range(pn(40), pn(50));
    assert_eq!(3, queue.num_intervals());
    assert_eq!(10, queue.last_interval_length());

    assert!(queue.remove_up_to(pn(25)));
    assert_eq!(2, queue.num_intervals());
    assert_eq!(10, queue.last_interval_length());
    assert_eq!(pn(25), queue.min());
    assert_eq!(pn(49), queue.max());
}

#[test]
fn has_datagram_frame_finds_one() {
    let mut frames = QuicFrames::new();
    frames.push(QuicFrame::HandshakeDone(QuicHandshakeDoneFrame::default()));
    assert!(!has_datagram_frame(&frames));

    frames.push(QuicFrame::Datagram(Box::new(
        QuicDatagramFrame::with_slice(1, b"datagram".to_vec()),
    )));
    assert!(has_datagram_frame(&frames));
}

#[test]
fn has_only_datagram_frame_needs_one_and_no_other() {
    let mut frames = QuicFrames::new();
    assert!(!has_only_datagram_frame(&frames));

    frames.push(QuicFrame::Datagram(Box::new(
        QuicDatagramFrame::with_slice(1, b"datagram".to_vec()),
    )));
    assert!(has_only_datagram_frame(&frames));

    frames.push(QuicFrame::HandshakeDone(QuicHandshakeDoneFrame::default()));
    assert!(!has_only_datagram_frame(&frames));
}
