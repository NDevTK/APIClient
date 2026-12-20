//! QuicFramer's frame readers over a peer's decrypted packet payload. The first byte picks the packet's
//! encryption level (its low two bits) and the header's (the next two); the second turns RESET_STREAM_AT on (its
//! low bit) and picks the peer's ACK delay exponent (the rest, mod 21, transport parameters allowing 0 to 20). The
//! rest is the payload.
//!
//! Nothing panics, debug assertions on, so no ACK arithmetic wraps. The reader fails exactly when it raised an
//! error, telling the visitor once with a detailed error; it succeeds with no error raised. Every frame's
//! borrowed data lies within the payload, a STREAM or CRYPTO frame's as long as its data_length. An ACK frame's
//! ranges are non-empty, above packet 0, and each lies below the one before with at least one packet between.

#![no_main]

use apiclient_net_stack::quiche::quic::core::frames::quic_ack_frequency_frame::QuicAckFrequencyFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_blocked_frame::QuicBlockedFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_connection_close_frame::QuicConnectionCloseFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_crypto_frame::QuicCryptoFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_datagram_frame::QuicDatagramFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_handshake_done_frame::QuicHandshakeDoneFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_immediate_ack_frame::QuicImmediateAckFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_max_streams_frame::QuicMaxStreamsFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_new_connection_id_frame::QuicNewConnectionIdFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_new_token_frame::QuicNewTokenFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_padding_frame::QuicPaddingFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_path_challenge_frame::QuicPathChallengeFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_path_response_frame::QuicPathResponseFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_ping_frame::QuicPingFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_reset_stream_at_frame::QuicResetStreamAtFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_retire_connection_id_frame::QuicRetireConnectionIdFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_rst_stream_frame::QuicRstStreamFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_stop_sending_frame::QuicStopSendingFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_stream_frame::QuicStreamFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_streams_blocked_frame::QuicStreamsBlockedFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_window_update_frame::QuicWindowUpdateFrame;
use apiclient_net_stack::quiche::quic::core::quic_data_reader::QuicDataReader;
use apiclient_net_stack::quiche::quic::core::quic_error_codes::QuicErrorCode;
use apiclient_net_stack::quiche::quic::core::quic_framer::{
    QuicFramer, QuicFramerVisitorInterface,
};
use apiclient_net_stack::quiche::quic::core::quic_packet_number::QuicPacketNumber;
use apiclient_net_stack::quiche::quic::core::quic_time::QuicTimeDelta;
use apiclient_net_stack::quiche::quic::core::quic_types::{EncryptionLevel, QuicEcnCounts};

use libfuzzer_sys::fuzz_target;

const LEVELS: [EncryptionLevel; 4] = [
    EncryptionLevel::ENCRYPTION_INITIAL,
    EncryptionLevel::ENCRYPTION_HANDSHAKE,
    EncryptionLevel::ENCRYPTION_ZERO_RTT,
    EncryptionLevel::ENCRYPTION_FORWARD_SECURE,
];

/// Checks what the framer reports against the payload it read.
struct Checker<'p> {
    payload: &'p [u8],
    errors: usize,
    /// The start of the last ACK range reported, while an ACK frame is open.
    ack_low: Option<u64>,
}

impl Checker<'_> {
    fn within(&self, data: &[u8]) {
        let range = self.payload.as_ptr_range();
        let data_range = data.as_ptr_range();
        assert!(
            range.start <= data_range.start && data_range.end <= range.end,
            "frame data outside the payload"
        );
    }
}

impl QuicFramerVisitorInterface for Checker<'_> {
    fn on_error(&mut self, framer: &QuicFramer) {
        assert_ne!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
        assert!(
            !framer.detailed_error().is_empty(),
            "an error without detail"
        );
        self.errors += 1;
    }
    fn on_stream_frame(&mut self, frame: &QuicStreamFrame<'_>) -> bool {
        let data = frame.data_buffer.expect("a read STREAM frame has its data");
        assert_eq!(usize::from(frame.data_length), data.len());
        self.within(data);
        true
    }
    fn on_crypto_frame(&mut self, frame: &QuicCryptoFrame<'_>) -> bool {
        let data = frame.data_buffer.expect("a read CRYPTO frame has its data");
        assert_eq!(usize::from(frame.data_length), data.len());
        self.within(data);
        true
    }
    fn on_ack_frame_start(&mut self, largest_acked: QuicPacketNumber, _: QuicTimeDelta) -> bool {
        assert!(
            self.ack_low.is_none(),
            "an ACK frame started within another"
        );
        assert!(largest_acked.to_uint64() >= 1);
        self.ack_low = Some(largest_acked.to_uint64() + 2);
        true
    }
    fn on_ack_range(&mut self, start: QuicPacketNumber, end: QuicPacketNumber) -> bool {
        let low = self.ack_low.expect("an ACK range outside an ACK frame");
        let (start, end) = (start.to_uint64(), end.to_uint64());
        assert!(1 <= start && start < end, "ACK range [{start}, {end})");
        assert!(
            end < low,
            "ACK range [{start}, {end}) not below the one before, from {low}"
        );
        self.ack_low = Some(start);
        true
    }
    fn on_ack_frame_end(&mut self, start: QuicPacketNumber, _: &Option<QuicEcnCounts>) -> bool {
        assert_eq!(
            self.ack_low.take(),
            Some(start.to_uint64()),
            "an ACK frame ended off its last range"
        );
        true
    }
    fn on_padding_frame(&mut self, frame: &QuicPaddingFrame) -> bool {
        assert!(frame.num_padding_bytes >= 1);
        true
    }
    fn on_ping_frame(&mut self, _: &QuicPingFrame) -> bool {
        true
    }
    fn on_rst_stream_frame(&mut self, _: &QuicRstStreamFrame) -> bool {
        true
    }
    fn on_connection_close_frame(&mut self, _: &QuicConnectionCloseFrame) -> bool {
        true
    }
    fn on_stop_sending_frame(&mut self, _: &QuicStopSendingFrame) -> bool {
        true
    }
    fn on_path_challenge_frame(&mut self, _: &QuicPathChallengeFrame) -> bool {
        true
    }
    fn on_path_response_frame(&mut self, _: &QuicPathResponseFrame) -> bool {
        true
    }
    fn on_window_update_frame(&mut self, _: &QuicWindowUpdateFrame) -> bool {
        true
    }
    fn on_blocked_frame(&mut self, _: &QuicBlockedFrame) -> bool {
        true
    }
    fn on_new_connection_id_frame(&mut self, frame: &QuicNewConnectionIdFrame) -> bool {
        assert!(frame.retire_prior_to <= frame.sequence_number);
        assert!(!frame.connection_id.is_empty() && frame.connection_id.length() <= 20);
        true
    }
    fn on_retire_connection_id_frame(&mut self, _: &QuicRetireConnectionIdFrame) -> bool {
        true
    }
    fn on_new_token_frame(&mut self, _: &QuicNewTokenFrame) -> bool {
        true
    }
    fn on_datagram_frame(&mut self, frame: &QuicDatagramFrame<'_>) -> bool {
        self.within(frame.data.expect("a read DATAGRAM frame has its data"));
        true
    }
    fn on_handshake_done_frame(&mut self, _: &QuicHandshakeDoneFrame) -> bool {
        true
    }
    fn on_ack_frequency_frame(&mut self, _: &QuicAckFrequencyFrame) -> bool {
        true
    }
    fn on_immediate_ack_frame(&mut self, _: &QuicImmediateAckFrame) -> bool {
        true
    }
    fn on_reset_stream_at_frame(&mut self, frame: &QuicResetStreamAtFrame) -> bool {
        assert!(frame.reliable_offset <= frame.final_offset);
        true
    }
    fn on_max_streams_frame(&mut self, _: &QuicMaxStreamsFrame) -> bool {
        true
    }
    fn on_streams_blocked_frame(&mut self, _: &QuicStreamsBlockedFrame) -> bool {
        true
    }
}

fuzz_target!(|input: &[u8]| {
    let [levels, settings, payload @ ..] = input else {
        return;
    };
    let mut framer = QuicFramer::new();
    framer.set_process_reset_stream_at(settings & 1 != 0);
    framer.set_peer_ack_delay_exponent(u32::from(settings >> 1) % 21);
    let mut checker = Checker {
        payload,
        errors: 0,
        ack_low: None,
    };
    let mut reader = QuicDataReader::new(payload);
    let ok = framer.process_ietf_frame_data(
        &mut checker,
        &mut reader,
        LEVELS[usize::from((levels >> 2) & 3)],
        LEVELS[usize::from(levels & 3)],
    );
    if ok {
        assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
        assert_eq!(0, checker.errors);
    } else {
        assert_ne!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
        assert_eq!(1, checker.errors, "a failure tells the visitor once");
    }
});
