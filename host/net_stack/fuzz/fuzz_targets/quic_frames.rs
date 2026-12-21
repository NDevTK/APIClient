//! QuicFramer's frame readers over a peer's decrypted packet payload, and its frame writers over what they read.
//! The first byte picks the packet's encryption level (its low two bits) and the header's (the next two); the
//! second turns RESET_STREAM_AT on (its low bit) and picks the ACK delay exponent, the peer's for reading and this
//! endpoint's for writing (the rest, mod 21, transport parameters allowing 0 to 20). The rest is the payload.
//!
//! Nothing panics, debug assertions on, so no ACK arithmetic wraps. The reader fails exactly when it raised an
//! error, telling the visitor once with a detailed error; it succeeds with no error raised. Every frame's
//! borrowed data lies within the payload, a STREAM or CRYPTO frame's as long as its data_length. An ACK frame's
//! ranges are non-empty, above packet 0, and each lies below the one before with at least one packet between.
//! A payload read whole is written back, every frame sized by get_serialized_frame_length, into exactly the
//! bytes the sizes sum to, and the frames read from those bytes are the frames first read, compared by their
//! Debug text: the one change the writer makes is a reason phrase cut, with its error code ahead of it, to 256
//! bytes.

#![no_main]

use apiclient_net_stack::quiche::quic::core::crypto::quic_decrypter::QuicDecrypter;
use apiclient_net_stack::quiche::quic::core::crypto::quic_encrypter::QuicEncrypter;
use apiclient_net_stack::quiche::quic::core::frames::quic_ack_frame::QuicAckFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_ack_frequency_frame::QuicAckFrequencyFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_blocked_frame::QuicBlockedFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_connection_close_frame::QuicConnectionCloseFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_crypto_frame::QuicCryptoFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_datagram_frame::QuicDatagramFrame;
use apiclient_net_stack::quiche::quic::core::frames::quic_frame::QuicFrame;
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
use apiclient_net_stack::quiche::quic::core::quic_connection_id::{
    QUIC_DEFAULT_CONNECTION_ID_LENGTH, QuicConnectionId,
};
use apiclient_net_stack::quiche::quic::core::quic_data_reader::QuicDataReader;
use apiclient_net_stack::quiche::quic::core::quic_data_writer::QuicDataWriter;
use apiclient_net_stack::quiche::quic::core::quic_error_codes::QuicErrorCode;
use apiclient_net_stack::quiche::quic::core::quic_framer::{
    QuicFramer, QuicFramerVisitorInterface, maybe_extract_quic_error_code,
};
use apiclient_net_stack::quiche::quic::core::quic_packet_number::QuicPacketNumber;
use apiclient_net_stack::quiche::quic::core::quic_packets::{
    QuicEncryptedPacket, QuicPacketHeader, QuicVersionNegotiationPacket,
};
use apiclient_net_stack::quiche::quic::core::quic_time::QuicTimeDelta;
use apiclient_net_stack::quiche::quic::core::quic_types::{
    EncryptionLevel, KeyUpdateReason, Perspective, QuicEcnCounts, StatelessResetToken,
};
use apiclient_net_stack::quiche::quic::core::quic_versions::ParsedQuicVersion;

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
    /// The frames read, in order, and the ACK frame being read.
    frames: Vec<Read>,
    ack: Option<QuicAckFrame>,
}

/// A frame as read, the data it borrowed from the payload copied out.
#[derive(Debug)]
enum Read {
    Frame(QuicFrame<'static>),
    Stream(QuicStreamFrame<'static>, Vec<u8>),
    Crypto(QuicCryptoFrame<'static>, Vec<u8>),
}

impl Read {
    /// The frame to write, its data borrowed from the record.
    fn to_frame(&self) -> QuicFrame<'_> {
        match self {
            Read::Frame(frame) => frame.clone(),
            Read::Stream(frame, data) => QuicFrame::Stream(QuicStreamFrame {
                data_buffer: Some(data),
                ..*frame
            }),
            Read::Crypto(frame, data) => QuicFrame::Crypto(Box::new(QuicCryptoFrame {
                data_buffer: Some(data),
                ..*frame
            })),
        }
    }

    /// The frame read back after writing: a reason phrase is written with its error code ahead of it, unless that
    /// is QUIC_IETF_GQUIC_ERROR_MISSING, cut to 256 bytes, and read again.
    fn written(&self) -> String {
        let Read::Frame(QuicFrame::ConnectionClose(close)) = self else {
            return format!("{self:?}");
        };
        let mut phrase = if close.quic_error_code == QuicErrorCode::QUIC_IETF_GQUIC_ERROR_MISSING {
            Vec::new()
        } else {
            format!("{}:", close.quic_error_code.0).into_bytes()
        };
        phrase.extend_from_slice(&close.error_details);
        phrase.truncate(256);
        let mut expected = (**close).clone();
        expected.error_details = phrase;
        maybe_extract_quic_error_code(&mut expected);
        format!(
            "{:?}",
            Read::Frame(QuicFrame::ConnectionClose(Box::new(expected)))
        )
    }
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
    // The packet callbacks: process_ietf_frame_data, the reader driven here, calls none of them.
    fn on_protocol_version_mismatch(&mut self, _received_version: ParsedQuicVersion) -> bool {
        unreachable!("a frame reader called a packet callback")
    }
    fn on_packet(&mut self) {
        unreachable!("a frame reader called a packet callback")
    }
    fn on_version_negotiation_packet(&mut self, _packet: &QuicVersionNegotiationPacket) {
        unreachable!("a frame reader called a packet callback")
    }
    fn on_retry_packet(
        &mut self,
        _original_connection_id: QuicConnectionId,
        _new_connection_id: QuicConnectionId,
        _retry_token: &[u8],
        _retry_integrity_tag: &[u8],
        _retry_without_tag: &[u8],
    ) {
        unreachable!("a frame reader called a packet callback")
    }
    fn on_unauthenticated_public_header(&mut self, _header: &QuicPacketHeader<'_>) -> bool {
        unreachable!("a frame reader called a packet callback")
    }
    fn on_unauthenticated_header(&mut self, _header: &QuicPacketHeader<'_>) -> bool {
        unreachable!("a frame reader called a packet callback")
    }
    fn on_decrypted_packet(&mut self, _length: usize, _level: EncryptionLevel) {
        unreachable!("a frame reader called a packet callback")
    }
    fn on_packet_header(&mut self, _header: &QuicPacketHeader<'_>) -> bool {
        unreachable!("a frame reader called a packet callback")
    }
    fn on_coalesced_packet(&mut self, _packet: &QuicEncryptedPacket<'_>) {
        unreachable!("a frame reader called a packet callback")
    }
    fn on_undecryptable_packet(
        &mut self,
        _packet: &QuicEncryptedPacket<'_>,
        _decryption_level: EncryptionLevel,
        _has_decryption_key: bool,
    ) {
        unreachable!("a frame reader called a packet callback")
    }
    fn on_packet_complete(&mut self) {
        unreachable!("a frame reader called a packet callback")
    }
    fn is_valid_stateless_reset_token(&self, _token: &StatelessResetToken) -> bool {
        unreachable!("a frame reader called a packet callback")
    }
    fn on_authenticated_ietf_stateless_reset_packet(&mut self) {
        unreachable!("a frame reader called a packet callback")
    }
    fn on_key_update(&mut self, _reason: KeyUpdateReason) {
        unreachable!("a frame reader called a packet callback")
    }
    fn on_decrypted_first_packet_in_key_phase(&mut self) {
        unreachable!("a frame reader called a packet callback")
    }
    fn advance_keys_and_create_current_one_rtt_decrypter(
        &mut self,
    ) -> Option<Box<dyn QuicDecrypter>> {
        unreachable!("a frame reader called a packet callback")
    }
    fn create_current_one_rtt_encrypter(&mut self) -> Option<Box<dyn QuicEncrypter>> {
        unreachable!("a frame reader called a packet callback")
    }
    fn on_stream_frame(&mut self, frame: &QuicStreamFrame<'_>) -> bool {
        let data = frame.data_buffer.expect("a read STREAM frame has its data");
        assert_eq!(usize::from(frame.data_length), data.len());
        self.within(data);
        let owned = QuicStreamFrame {
            data_buffer: None,
            ..*frame
        };
        self.frames.push(Read::Stream(owned, data.to_vec()));
        true
    }
    fn on_crypto_frame(&mut self, frame: &QuicCryptoFrame<'_>) -> bool {
        let data = frame.data_buffer.expect("a read CRYPTO frame has its data");
        assert_eq!(usize::from(frame.data_length), data.len());
        self.within(data);
        let owned = QuicCryptoFrame {
            data_buffer: None,
            ..*frame
        };
        self.frames.push(Read::Crypto(owned, data.to_vec()));
        true
    }
    fn on_ack_frame_start(
        &mut self,
        largest_acked: QuicPacketNumber,
        ack_delay_time: QuicTimeDelta,
    ) -> bool {
        assert!(
            self.ack_low.is_none(),
            "an ACK frame started within another"
        );
        assert!(largest_acked.to_uint64() >= 1);
        self.ack_low = Some(largest_acked.to_uint64() + 2);
        self.ack = Some(QuicAckFrame {
            largest_acked,
            ack_delay_time,
            ..QuicAckFrame::default()
        });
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
        let ack = self.ack.as_mut().expect("an ACK frame is open");
        ack.packets
            .add_range(QuicPacketNumber::new(start), QuicPacketNumber::new(end));
        true
    }
    fn on_ack_frame_end(
        &mut self,
        start: QuicPacketNumber,
        ecn_counts: &Option<QuicEcnCounts>,
    ) -> bool {
        assert_eq!(
            self.ack_low.take(),
            Some(start.to_uint64()),
            "an ACK frame ended off its last range"
        );
        let mut ack = self.ack.take().expect("an ACK frame is open");
        ack.ecn_counters = *ecn_counts;
        self.frames.push(Read::Frame(QuicFrame::Ack(Box::new(ack))));
        true
    }
    fn on_padding_frame(&mut self, frame: &QuicPaddingFrame) -> bool {
        assert!(frame.num_padding_bytes >= 1);
        self.frames.push(Read::Frame(QuicFrame::Padding(*frame)));
        true
    }
    fn on_ping_frame(&mut self, frame: &QuicPingFrame) -> bool {
        self.frames.push(Read::Frame(QuicFrame::Ping(*frame)));
        true
    }
    fn on_rst_stream_frame(&mut self, frame: &QuicRstStreamFrame) -> bool {
        self.frames
            .push(Read::Frame(QuicFrame::RstStream(Box::new(*frame))));
        true
    }
    fn on_connection_close_frame(&mut self, frame: &QuicConnectionCloseFrame) -> bool {
        self.frames
            .push(Read::Frame(QuicFrame::ConnectionClose(Box::new(
                frame.clone(),
            ))));
        true
    }
    fn on_stop_sending_frame(&mut self, frame: &QuicStopSendingFrame) -> bool {
        self.frames
            .push(Read::Frame(QuicFrame::StopSending(*frame)));
        true
    }
    fn on_path_challenge_frame(&mut self, frame: &QuicPathChallengeFrame) -> bool {
        self.frames
            .push(Read::Frame(QuicFrame::PathChallenge(*frame)));
        true
    }
    fn on_path_response_frame(&mut self, frame: &QuicPathResponseFrame) -> bool {
        self.frames
            .push(Read::Frame(QuicFrame::PathResponse(*frame)));
        true
    }
    fn on_window_update_frame(&mut self, frame: &QuicWindowUpdateFrame) -> bool {
        self.frames
            .push(Read::Frame(QuicFrame::WindowUpdate(*frame)));
        true
    }
    fn on_blocked_frame(&mut self, frame: &QuicBlockedFrame) -> bool {
        self.frames.push(Read::Frame(QuicFrame::Blocked(*frame)));
        true
    }
    fn on_new_connection_id_frame(&mut self, frame: &QuicNewConnectionIdFrame) -> bool {
        assert!(frame.retire_prior_to <= frame.sequence_number);
        assert!(!frame.connection_id.is_empty() && frame.connection_id.length() <= 20);
        self.frames
            .push(Read::Frame(QuicFrame::NewConnectionId(Box::new(
                frame.clone(),
            ))));
        true
    }
    fn on_retire_connection_id_frame(&mut self, frame: &QuicRetireConnectionIdFrame) -> bool {
        self.frames
            .push(Read::Frame(QuicFrame::RetireConnectionId(Box::new(*frame))));
        true
    }
    fn on_new_token_frame(&mut self, frame: &QuicNewTokenFrame) -> bool {
        self.frames
            .push(Read::Frame(QuicFrame::NewToken(Box::new(frame.clone()))));
        true
    }
    fn on_datagram_frame(&mut self, frame: &QuicDatagramFrame<'_>) -> bool {
        let data = frame.data.expect("a read DATAGRAM frame has its data");
        self.within(data);
        // The read's length, which may be the data's cut to 16 bits, as a frame to write.
        let datagram = QuicDatagramFrame {
            datagram_length: frame.datagram_length,
            datagram_data: vec![data.to_vec()],
            ..QuicDatagramFrame::default()
        };
        self.frames
            .push(Read::Frame(QuicFrame::Datagram(Box::new(datagram))));
        true
    }
    fn on_handshake_done_frame(&mut self, frame: &QuicHandshakeDoneFrame) -> bool {
        self.frames
            .push(Read::Frame(QuicFrame::HandshakeDone(*frame)));
        true
    }
    fn on_ack_frequency_frame(&mut self, frame: &QuicAckFrequencyFrame) -> bool {
        self.frames
            .push(Read::Frame(QuicFrame::AckFrequency(Box::new(*frame))));
        true
    }
    fn on_immediate_ack_frame(&mut self, frame: &QuicImmediateAckFrame) -> bool {
        self.frames
            .push(Read::Frame(QuicFrame::ImmediateAck(*frame)));
        true
    }
    fn on_reset_stream_at_frame(&mut self, frame: &QuicResetStreamAtFrame) -> bool {
        assert!(frame.reliable_offset <= frame.final_offset);
        self.frames
            .push(Read::Frame(QuicFrame::ResetStreamAt(Box::new(*frame))));
        true
    }
    fn on_max_streams_frame(&mut self, frame: &QuicMaxStreamsFrame) -> bool {
        self.frames.push(Read::Frame(QuicFrame::MaxStreams(*frame)));
        true
    }
    fn on_streams_blocked_frame(&mut self, frame: &QuicStreamsBlockedFrame) -> bool {
        self.frames
            .push(Read::Frame(QuicFrame::StreamsBlocked(*frame)));
        true
    }
}

/// A client's RFCv1 framer as the input's settings byte configures it, reading and writing alike.
fn framer(settings: u8) -> QuicFramer {
    let mut framer = QuicFramer::new(
        vec![ParsedQuicVersion::rfc_v1()],
        Perspective::IS_CLIENT,
        QUIC_DEFAULT_CONNECTION_ID_LENGTH,
    );
    framer.set_process_reset_stream_at(settings & 1 != 0);
    framer.set_process_ack_frequency(settings & 1 != 0);
    framer.set_peer_ack_delay_exponent(u32::from(settings >> 1) % 21);
    framer.set_local_ack_delay_exponent(u32::from(settings >> 1) % 21);
    framer
}

/// Reads `payload`'s frames, checking what the framer reports; the checker holds the frames read.
fn read(payload: &[u8], levels: u8, settings: u8) -> (bool, Checker<'_>) {
    let mut framer = framer(settings);
    let mut checker = Checker {
        payload,
        errors: 0,
        ack_low: None,
        frames: Vec::new(),
        ack: None,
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
    (ok, checker)
}

fuzz_target!(|input: &[u8]| {
    let [levels, settings, payload @ ..] = input else {
        return;
    };
    let (ok, checker) = read(payload, *levels, *settings);
    if !ok {
        return;
    }

    // Written back, each frame takes what get_serialized_frame_length says, the last without a length field.
    let frames: Vec<QuicFrame<'_>> = checker.frames.iter().map(Read::to_frame).collect();
    let mut writer_framer = framer(*settings);
    let size: usize = frames
        .iter()
        .enumerate()
        .map(|(i, frame)| {
            let free_bytes = usize::MAX / 2;
            let length = writer_framer.get_serialized_frame_length(
                frame,
                free_bytes,
                i == 0,
                i == frames.len() - 1,
            );
            assert_ne!(0, length, "a frame read is written");
            length
        })
        .sum();
    let mut buffer = vec![0u8; size];
    let mut writer = QuicDataWriter::new(&mut buffer);
    let written = writer_framer.append_ietf_frames(&frames, &mut writer, None);
    assert_eq!(size, written, "the frames fill what their sizes sum to");
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, writer_framer.error());

    let (ok, read_back) = read(&buffer, *levels, *settings);
    assert!(ok, "the frames written read back");
    let expected: Vec<String> = checker.frames.iter().map(Read::written).collect();
    let actual: Vec<String> = read_back.frames.iter().map(|f| format!("{f:?}")).collect();
    assert_eq!(expected, actual, "read, written and read again");
});
