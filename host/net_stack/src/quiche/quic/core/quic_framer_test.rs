//! quiche/quic/core/quic_framer_test.cc at 0b2bc13f, run over RFCv1. The read cases read whole packets through
//! ProcessPacket (the QuicFramerTest fixture); the Build cases build them with BuildDataPacket. RFC 9001
//! Appendix A's Initial and short header packets are the port's own cases.
//! - Named residual. Not covered: ConstructEncryptedPacket and ConstructMisFramedEncryptedPacket, whose
//!   quic_test_utils builder sizes its padding with QuicPacketCreator::MinPlaintextPacketSize. Next diff: member
//!   6's QuicPacketCreator. Absence shows as no case reading a packet quic_test_utils built.
//! - Not ported: TestQuicVisitor's checks of the framer's frame type within each callback, the framer being
//!   borrowed mutably while it calls the visitor; the cases only gQUIC runs (AckFrameFirstAckBlockLengthZero,
//!   AckTruncation*, CleanTruncation, WindowUpdateFrame, STOP_WAITING, GOAWAY, public reset, LongPacketHeader,
//!   *DiversificationNonce, ProcessAndValidateIetfConnectionIdLength*, RetryPacketRejectedWithMultiple*, gQUIC
//!   halves of shared cases); the receive timestamp cases with CheckAckPacketSizes' half that sets a maximum per
//!   ACK, which no caller in Chrome sets; SCONE's; and what only a server calls (Build*VersionNegotiation*,
//!   BuildIetfStatelessResetPacket*, the version negotiation probes, and ParsePublicHeaderDispatcher's
//!   LongPacketHeaderWithBothConnectionIds, AllZeroPacketParsingFails and ShortHeaderWithNonDefaultConnectionIdLength).

use std::cell::RefCell;
use std::rc::Rc;

use super::crypto::chacha20_poly1305_tls_decrypter::ChaCha20Poly1305TlsDecrypter;
use super::crypto::crypto_utils::{create_initial_obfuscators, initialize_crypter_secrets};
use super::crypto::quic_crypter::QuicCrypter;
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
use super::frames::quic_mtu_discovery_frame::QuicMtuDiscoveryFrame;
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
use super::quic_connection_id::{QUIC_DEFAULT_CONNECTION_ID_LENGTH, QuicConnectionId};
use super::quic_constants::{
    INCLUDE_VERSION, MAX_IETF_VAR_INT, MAX_INCOMING_PACKET_SIZE, MAX_OUTGOING_PACKET_SIZE,
};
use super::quic_data_reader::QuicDataReader;
use super::quic_error_codes::{QuicErrorCode, QuicIetfTransportErrorCodes, QuicRstStreamErrorCode};
use super::quic_framer;
use super::quic_framer::{
    QuicFramer, QuicFramerVisitorInterface, calculate_packet_number_from_wire,
    get_blocked_frame_size, get_connection_close_frame_size, get_max_streams_frame_size,
    get_new_connection_id_frame_size, get_path_challenge_frame_size, get_path_response_frame_size,
    get_rst_stream_frame_size, get_stop_sending_frame_size, get_streams_blocked_frame_size,
    get_window_update_frame_size, maybe_extract_quic_error_code,
};
use super::quic_packet_number::QuicPacketNumber;
use super::quic_packets::{
    QuicEncryptedPacket, QuicPacket, QuicPacketHeader, QuicVersionNegotiationPacket,
    get_packet_header_size, get_packet_header_size_with_lengths,
    get_start_of_encrypted_data_with_lengths,
};
use super::quic_stream_frame_data_producer::QuicStreamFrameDataProducer;
use super::quic_time::{QuicTime, QuicTimeDelta};
use super::quic_types::{
    EncryptionLevel, FLAGS_KEY_PHASE_BIT, FLAGS_SPIN_BIT, KeyUpdateReason, PacketHeaderFormat,
    PacketNumberSpace, Perspective, QuicConnectionCloseType, QuicEcnCounts, QuicLongHeaderType,
    QuicPacketCount, QuicPacketNumberLength, QuicStreamId, StatelessResetToken,
};
use super::quic_versions::{
    ParsedQuicVersion, all_supported_versions, create_quic_version_label, unsupported_quic_version,
};
use crate::crypto::fipsmodule::digest::EvpMd;
use crate::quiche::common::quiche_endian::QuicheVariableLengthIntegerLength;
use crate::quiche::quic::test_tools::quic_test_utils::{
    TaggingDecrypter, TaggingEncrypter, build_unsized_data_packet, build_unsized_data_packet_sized,
    hex_string_to_bytes, init_ack_frame, init_ack_frame_blocks, make_ack_frame_with_gaps,
    test_connection_id,
};
use crate::quiche::quic::test_tools::simple_data_producer::SimpleDataProducer;

const VAR_INT62_ONE_BYTE: u8 = 0x00;
const VAR_INT62_TWO_BYTES: u8 = 0x40;
const VAR_INT62_FOUR_BYTES: u8 = 0x80;
const VAR_INT62_EIGHT_BYTES: u8 = 0xc0;
/// kTagSize: an AEAD tag's length.
const TAG_SIZE: i32 = 16;
const STREAM_ID: u32 = 0x01020304;
const STREAM_OFFSET: u64 = 0x3A98FEDC32107654;
const PACKET_NUMBER: u64 = 0x12345678;
const SMALL_LARGEST_OBSERVED: u64 = 0x1234;
const SMALL_MISSING_PACKET: u64 = 0x1233;
const LARGEST_IETF_LARGEST_OBSERVED: u64 = 0x3fffffffffffffff;

/// QuicUtils::GetInvalidStreamId for an IETF version: a connection-level frame's stream ID.
const INVALID_STREAM_ID: QuicStreamId = u32::MAX;

const TEST_STATELESS_RESET_TOKEN: StatelessResetToken = [
    0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x5b, 0x5c, 0x5d, 0x5e, 0x5f,
];

/// FramerTestConnectionId.
fn framer_test_connection_id() -> QuicConnectionId {
    test_connection_id(0xFEDCBA9876543210)
}

/// What TestEncrypter last encrypted, which the test reads after the framer took the encrypter.
#[derive(Default)]
struct EncrypterRecord {
    packet_number: QuicPacketNumber,
    associated_data: Vec<u8>,
    plaintext: Vec<u8>,
}

/// TestEncrypter: encryption that leaves the plaintext as it is and adds no tag, recording what it was given, with
/// a header protection mask of zeros; `mask_byte` is the port's own, a mask of that byte instead.
#[derive(Default)]
struct TestEncrypter {
    record: Rc<RefCell<EncrypterRecord>>,
    mask_byte: u8,
}

impl QuicCrypter for TestEncrypter {
    fn set_key(&mut self, _key: &[u8]) -> bool {
        true
    }
    fn set_iv(&mut self, _iv: &[u8]) -> bool {
        true
    }
    fn set_header_protection_key(&mut self, _key: &[u8]) -> bool {
        true
    }
    fn get_key_size(&self) -> usize {
        0
    }
    fn get_iv_size(&self) -> usize {
        0
    }
}

impl QuicEncrypter for TestEncrypter {
    fn encrypt_packet(
        &mut self,
        packet_number: u64,
        associated_data: &[u8],
        plaintext_length: usize,
        output: &mut [u8],
    ) -> Option<usize> {
        let mut record = self.record.borrow_mut();
        record.packet_number = QuicPacketNumber::new(packet_number);
        record.associated_data = associated_data.to_vec();
        record.plaintext = output[..plaintext_length].to_vec();
        Some(plaintext_length)
    }
    fn generate_header_protection_mask(&mut self, _sample: &[u8]) -> Vec<u8> {
        vec![self.mask_byte; 5]
    }
    fn get_max_plaintext_size(&self, ciphertext_size: usize) -> usize {
        ciphertext_size
    }
    fn get_ciphertext_size(&self, plaintext_size: usize) -> usize {
        plaintext_size
    }
    fn get_confidentiality_limit(&self) -> QuicPacketCount {
        QuicPacketCount::MAX
    }
    fn get_key(&self) -> &[u8] {
        &[]
    }
}

/// What TestDecrypter last decrypted, which the test reads after the framer took the decrypter.
#[derive(Default)]
struct DecrypterRecord {
    packet_number: QuicPacketNumber,
    associated_data: Vec<u8>,
    ciphertext: Vec<u8>,
}

/// TestDecrypter: decryption that leaves the ciphertext as it is, recording what it was given, with a header
/// protection mask of zeros.
#[derive(Default)]
struct TestDecrypter {
    record: Rc<RefCell<DecrypterRecord>>,
}

impl QuicCrypter for TestDecrypter {
    fn set_key(&mut self, _key: &[u8]) -> bool {
        true
    }
    fn set_iv(&mut self, _iv: &[u8]) -> bool {
        true
    }
    fn set_header_protection_key(&mut self, _key: &[u8]) -> bool {
        true
    }
    fn get_key_size(&self) -> usize {
        0
    }
    fn get_iv_size(&self) -> usize {
        0
    }
}

impl QuicDecrypter for TestDecrypter {
    fn decrypt_packet(
        &mut self,
        packet_number: u64,
        associated_data: &[u8],
        ciphertext: &[u8],
        output: &mut [u8],
    ) -> Option<usize> {
        let mut record = self.record.borrow_mut();
        record.packet_number = QuicPacketNumber::new(packet_number);
        record.associated_data = associated_data.to_vec();
        record.ciphertext = ciphertext.to_vec();
        output[..ciphertext.len()].copy_from_slice(ciphertext);
        Some(ciphertext.len())
    }
    fn generate_header_protection_mask(
        &mut self,
        _sample_reader: &mut QuicDataReader<'_>,
    ) -> Vec<u8> {
        vec![0; 5]
    }
    fn cipher_id(&self) -> u32 {
        // A distinct value starting 0xFFFFFF, which no TLS cipher suite takes.
        0xFFFFFFF2
    }
    fn get_integrity_limit(&self) -> QuicPacketCount {
        QuicPacketCount::MAX
    }
    fn get_key(&self) -> &[u8] {
        &[]
    }
}

/// The fixture's framer: a server's, at RFCv1 among all supported versions, with a TestEncrypter at the Initial
/// level, whose record it returns.
fn test_framer_and_encrypter() -> (QuicFramer, Rc<RefCell<EncrypterRecord>>) {
    let mut framer = QuicFramer::new(
        all_supported_versions(),
        Perspective::IS_SERVER,
        QUIC_DEFAULT_CONNECTION_ID_LENGTH,
    );
    framer.set_version(ParsedQuicVersion::rfc_v1());
    let encrypter = TestEncrypter::default();
    let record = Rc::clone(&encrypter.record);
    framer.set_encrypter(EncryptionLevel::ENCRYPTION_INITIAL, Box::new(encrypter));
    (framer, record)
}

fn test_framer() -> QuicFramer {
    test_framer_and_encrypter().0
}

/// CheckEncryption: the encrypter was given `packet_number`, `packet`'s header and its plaintext.
fn check_encryption(
    framer: &QuicFramer,
    record: &EncrypterRecord,
    packet_number: QuicPacketNumber,
    packet: &QuicPacket<'_>,
) {
    assert_eq!(
        packet_number, record.packet_number,
        "Encrypted incorrect packet number."
    );
    assert_eq!(
        hex(packet.associated_data(framer.transport_version())),
        hex(&record.associated_data),
        "Encrypted incorrect associated data."
    );
    assert_eq!(
        hex(packet.plaintext(framer.transport_version())),
        hex(&record.plaintext),
        "Encrypted incorrect plaintext data."
    );
}

/// FramerTestConnectionIdPlusOne.
fn framer_test_connection_id_plus_one() -> QuicConnectionId {
    test_connection_id(0xFEDCBA9876543211)
}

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

/// A short header to a server: type byte, 8-byte connection ID and 4-byte packet number.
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

/// TestQuicVisitor's record of what the framer reported, with each frame's data and packet owned.
#[derive(Default)]
struct TestQuicVisitor {
    /// MockFramerVisitor's OnStreamFrame returning false, which StopPacketProcessing sets.
    stop_on_stream_frame: bool,
    /// accept_public_header_ and accept_packet_ false.
    reject_public_header: bool,
    reject_packet: bool,
    error_count: usize,
    version_mismatch: usize,
    packet_count: usize,
    frame_count: usize,
    complete_packets: usize,
    key_update_reasons: Vec<KeyUpdateReason>,
    derive_next_key_count: u8,
    decrypted_first_packet_in_key_phase_count: usize,
    /// The last header reported, its token left out.
    header: Option<QuicPacketHeader<'static>>,
    version_negotiation_packet: Option<QuicVersionNegotiationPacket>,
    on_retry_packet_called: bool,
    retry_original_connection_id: Option<QuicConnectionId>,
    retry_new_connection_id: Option<QuicConnectionId>,
    retry_token: Option<Vec<u8>>,
    retry_token_integrity_tag: Option<Vec<u8>>,
    retry_without_tag: Option<Vec<u8>>,
    coalesced_packets: Vec<Vec<u8>>,
    undecryptable_packets: Vec<Vec<u8>>,
    undecryptable_decryption_levels: Vec<EncryptionLevel>,
    undecryptable_has_decryption_keys: Vec<bool>,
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

/// `header` with its token left out, so the visitor can keep it past the packet.
fn owned_header(header: &QuicPacketHeader<'_>) -> QuicPacketHeader<'static> {
    QuicPacketHeader {
        destination_connection_id: header.destination_connection_id.clone(),
        possible_stateless_reset_token: header.possible_stateless_reset_token,
        packet_number: header.packet_number,
        packet_number_length: header.packet_number_length,
        form: header.form,
        type_byte: header.type_byte,
        destination_connection_id_included: header.destination_connection_id_included,
        source_connection_id_included: header.source_connection_id_included,
        version_flag: header.version_flag,
        has_possible_stateless_reset_token: header.has_possible_stateless_reset_token,
        spin_bit: header.spin_bit,
        version: header.version,
        source_connection_id: header.source_connection_id.clone(),
        remaining_packet_length: header.remaining_packet_length,
        retry_token: &[],
        long_packet_type: header.long_packet_type,
        length_length: header.length_length,
        retry_token_length_length: header.retry_token_length_length,
    }
}

impl QuicFramerVisitorInterface for TestQuicVisitor {
    fn on_error(&mut self, framer: &QuicFramer) {
        assert_ne!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
        self.error_count += 1;
    }
    fn on_protocol_version_mismatch(&mut self, _received_version: ParsedQuicVersion) -> bool {
        self.version_mismatch += 1;
        false
    }
    fn on_packet(&mut self) {}
    fn on_version_negotiation_packet(&mut self, packet: &QuicVersionNegotiationPacket) {
        self.version_negotiation_packet = Some(packet.clone());
    }
    fn on_retry_packet(
        &mut self,
        original_connection_id: QuicConnectionId,
        new_connection_id: QuicConnectionId,
        retry_token: &[u8],
        retry_integrity_tag: &[u8],
        retry_without_tag: &[u8],
    ) {
        self.on_retry_packet_called = true;
        self.retry_original_connection_id = Some(original_connection_id);
        self.retry_new_connection_id = Some(new_connection_id);
        self.retry_token = Some(retry_token.to_vec());
        self.retry_token_integrity_tag = Some(retry_integrity_tag.to_vec());
        self.retry_without_tag = Some(retry_without_tag.to_vec());
    }
    fn on_unauthenticated_public_header(&mut self, header: &QuicPacketHeader<'_>) -> bool {
        self.header = Some(owned_header(header));
        !self.reject_public_header
    }
    fn on_unauthenticated_header(&mut self, _header: &QuicPacketHeader<'_>) -> bool {
        true
    }
    fn on_decrypted_packet(&mut self, _length: usize, _level: EncryptionLevel) {}
    fn on_packet_header(&mut self, header: &QuicPacketHeader<'_>) -> bool {
        self.packet_count += 1;
        self.header = Some(owned_header(header));
        !self.reject_packet
    }
    fn on_coalesced_packet(&mut self, packet: &QuicEncryptedPacket<'_>) {
        self.coalesced_packets.push(packet.data().to_vec());
    }
    fn on_undecryptable_packet(
        &mut self,
        packet: &QuicEncryptedPacket<'_>,
        decryption_level: EncryptionLevel,
        has_decryption_key: bool,
    ) {
        self.undecryptable_packets.push(packet.data().to_vec());
        self.undecryptable_decryption_levels.push(decryption_level);
        self.undecryptable_has_decryption_keys
            .push(has_decryption_key);
    }
    fn on_packet_complete(&mut self) {
        self.complete_packets += 1;
    }
    fn is_valid_stateless_reset_token(&self, token: &StatelessResetToken) -> bool {
        *token == TEST_STATELESS_RESET_TOKEN
    }
    fn on_authenticated_ietf_stateless_reset_packet(&mut self) {}
    fn on_key_update(&mut self, reason: KeyUpdateReason) {
        self.key_update_reasons.push(reason);
    }
    fn on_decrypted_first_packet_in_key_phase(&mut self) {
        self.decrypted_first_packet_in_key_phase_count += 1;
    }
    fn advance_keys_and_create_current_one_rtt_decrypter(
        &mut self,
    ) -> Option<Box<dyn QuicDecrypter>> {
        self.derive_next_key_count += 1;
        Some(Box::new(TaggingDecrypter::strict(
            self.derive_next_key_count,
        )))
    }
    fn create_current_one_rtt_encrypter(&mut self) -> Option<Box<dyn QuicEncrypter>> {
        Some(Box::new(TaggingEncrypter::new(self.derive_next_key_count)))
    }
    fn on_stream_frame(&mut self, frame: &QuicStreamFrame<'_>) -> bool {
        self.frame_count += 1;
        let data = frame.data_buffer.unwrap_or_default().to_vec();
        assert_eq!(usize::from(frame.data_length), data.len());
        let owned =
            QuicStreamFrame::new(frame.stream_id, frame.fin, frame.offset, frame.data_length);
        self.stream_frames.push((owned, data));
        !self.stop_on_stream_frame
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

/// QuicFramerTest's fixture: test_framer's framer with a TestDecrypter at the Initial level too, the visitor it
/// reports to, and the records of the encrypter and of the decrypter last installed.
struct QuicFramerTest {
    framer: QuicFramer,
    visitor: TestQuicVisitor,
    decrypter: Rc<RefCell<DecrypterRecord>>,
}

impl QuicFramerTest {
    fn new() -> Self {
        let mut framer = test_framer();
        let decrypter = TestDecrypter::default();
        let record = Rc::clone(&decrypter.record);
        framer.install_decrypter(EncryptionLevel::ENCRYPTION_INITIAL, Box::new(decrypter));
        Self {
            framer,
            visitor: TestQuicVisitor::default(),
            decrypter: record,
        }
    }

    /// SetDecrypterLevel: a new TestDecrypter at `level`, which check_decryption reads.
    fn set_decrypter_level(&mut self, level: EncryptionLevel) {
        let decrypter = TestDecrypter::default();
        self.decrypter = Rc::clone(&decrypter.record);
        self.framer.install_decrypter(level, Box::new(decrypter));
    }

    fn process_packet(&mut self, packet: &[u8]) -> bool {
        self.framer
            .process_packet(&mut self.visitor, &QuicEncryptedPacket::new(packet))
    }

    /// CheckDecryption: the decrypter was given the packet number of the header the visitor saw, `encrypted`'s
    /// header with a 4-byte packet number as associated data and the rest as ciphertext.
    #[allow(clippy::too_many_arguments)]
    fn check_decryption_with_lengths(
        &self,
        encrypted: &[u8],
        includes_version: bool,
        destination_connection_id_length: u8,
        source_connection_id_length: u8,
        retry_token_length_length: QuicheVariableLengthIntegerLength,
        retry_token_length: usize,
        length_length: QuicheVariableLengthIntegerLength,
    ) {
        let record = self.decrypter.borrow();
        let header = self.visitor.header.as_ref().expect("a header was read");
        assert_eq!(
            header.packet_number, record.packet_number,
            "Decrypted incorrect packet number."
        );
        let start = get_start_of_encrypted_data_with_lengths(
            self.framer.transport_version(),
            destination_connection_id_length,
            source_connection_id_length,
            includes_version,
            QuicPacketNumberLength::PACKET_4BYTE_PACKET_NUMBER,
            retry_token_length_length,
            retry_token_length as u64,
            length_length,
        );
        assert_eq!(
            hex(&encrypted[..start]),
            hex(&record.associated_data),
            "Decrypted incorrect associated data."
        );
        assert_eq!(
            hex(&encrypted[start..]),
            hex(&record.ciphertext),
            "Decrypted incorrect ciphertext data."
        );
    }

    /// CheckDecryption for a header without a token or Length.
    fn check_decryption(
        &self,
        encrypted: &[u8],
        includes_version: bool,
        destination_connection_id_length: u8,
        source_connection_id_length: u8,
    ) {
        self.check_decryption_with_lengths(
            encrypted,
            includes_version,
            destination_connection_id_length,
            source_connection_id_length,
            QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0,
            0,
            QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0,
        );
    }

    /// CheckFramingBoundaries: each prefix of the packet that ends within a fragment with an error fails with it.
    fn check_framing_boundaries(&mut self, fragments: &[Fragment], error_code: QuicErrorCode) {
        let packet = assemble(fragments);
        for i in 0..packet.len() {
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
            self.check_processing_fails(&packet[..i], expected_error, error_code);
        }
    }

    /// CheckProcessingFails.
    fn check_processing_fails(
        &mut self,
        packet: &[u8],
        expected_error: &str,
        error_code: QuicErrorCode,
    ) {
        let len = packet.len();
        assert!(!self.process_packet(packet), "len: {len}");
        assert_eq!(expected_error, self.framer.detailed_error(), "len: {len}");
        assert_eq!(error_code, self.framer.error(), "len: {len}");
    }

    fn header(&self) -> &QuicPacketHeader<'static> {
        self.visitor.header.as_ref().expect("a header was read")
    }
}

/// The fixture of a frame case, SetDecrypterLevel(ENCRYPTION_FORWARD_SECURE) made, at `perspective`.
fn frame_test(perspective: Perspective) -> QuicFramerTest {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_FORWARD_SECURE);
    t.framer.set_perspective_for_tests(perspective);
    t
}

/// `packet`, a short header packet to `perspective`, read whole by a frame case's fixture; one that reads was
/// decrypted as CheckDecryption checks, after an 8-byte connection ID to a server and none to a client.
fn process_whole_packet(
    packet: &[u8],
    perspective: Perspective,
) -> (QuicFramer, TestQuicVisitor, bool) {
    let mut t = frame_test(perspective);
    let ok = t.process_packet(packet);
    if ok {
        let destination_connection_id_length = match perspective {
            Perspective::IS_SERVER => 8,
            Perspective::IS_CLIENT => 0,
        };
        t.check_decryption(
            packet,
            !INCLUDE_VERSION,
            destination_connection_id_length,
            0,
        );
    }
    (t.framer, t.visitor, ok)
}

/// The packet `fragments` assemble, to a server, read as process_whole_packet reads it.
fn process_fragments(fragments: &[Fragment]) -> (QuicFramer, TestQuicVisitor, bool) {
    process_whole_packet(&assemble(fragments), Perspective::IS_SERVER)
}

/// `packet` encrypted by the fixture's TestEncrypter at the Initial level, which leaves it as it is.
fn encrypt_initial_payload(framer: &mut QuicFramer, packet: &QuicPacket<'_>) -> Vec<u8> {
    let mut buffer = vec![0u8; MAX_OUTGOING_PACKET_SIZE as usize];
    let header = build_header();
    let encrypted_length = framer.encrypt_payload(
        EncryptionLevel::ENCRYPTION_INITIAL,
        header.packet_number,
        packet,
        &mut buffer,
    );
    assert_ne!(0, encrypted_length);
    buffer.truncate(encrypted_length);
    buffer
}

/// CheckFramingBoundaries over a frame case's fixture at `perspective`.
fn check_framing_boundaries(
    fragments: &[Fragment],
    perspective: Perspective,
    error_code: QuicErrorCode,
) {
    frame_test(perspective).check_framing_boundaries(fragments, error_code);
}

/// A short-header packet followed by `frames`.
fn packet_with(frames: Vec<Fragment>) -> Vec<Fragment> {
    let mut fragments = short_header();
    fragments.extend(frames);
    fragments
}

/// A packet to a client, its short header without a connection ID, followed by `frames`.
fn client_packet_with(frames: Vec<Fragment>) -> Vec<Fragment> {
    let mut fragments = vec![frag("", &[0x43]), frag("", &[0x12, 0x34, 0x9A, 0xBC])];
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
    let (framer, visitor, ok) = process_whole_packet(&packet_ietf, Perspective::IS_SERVER);
    assert!(ok);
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
        Perspective::IS_SERVER,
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
        Perspective::IS_SERVER,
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
        Perspective::IS_SERVER,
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
        Perspective::IS_SERVER,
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
        Perspective::IS_SERVER,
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
        Perspective::IS_SERVER,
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
        Perspective::IS_SERVER,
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
        Perspective::IS_SERVER,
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

/// With no maximum of receive timestamps per ACK, which Chrome never sets, an ACK frame is written without its
/// receive times: as the same frame without them.
#[test]
fn ack_receive_timestamps_disabled_by_default() {
    let mut ack_frame = init_ack_frame(SMALL_LARGEST_OBSERVED);
    ack_frame.ack_delay_time = QuicTimeDelta::zero();
    let without_times = build_data_packet(
        &mut test_framer(),
        &[QuicFrame::Ack(Box::new(ack_frame.clone()))],
        None,
    )
    .map(|packet| packet.data().to_vec());
    let received = QuicTime::zero() + QuicTimeDelta::from_microseconds(0x29ff << 3);
    ack_frame.received_packet_times = vec![
        (QuicPacketNumber::new(SMALL_LARGEST_OBSERVED - 5), received),
        (QuicPacketNumber::new(SMALL_LARGEST_OBSERVED - 4), received),
    ];
    let mut t = frame_test(Perspective::IS_CLIENT);
    t.framer.install_decrypter(
        EncryptionLevel::ENCRYPTION_FORWARD_SECURE,
        Box::new(TaggingDecrypter::strict(0)),
    );
    t.framer.set_key_update_support_for_connection(true);
    let data = build_data_packet(&mut t.framer, &[QuicFrame::Ack(Box::new(ack_frame))], None)
        .expect("the ACK is written");
    assert_eq!(without_times.as_deref(), Some(data.data()));
    let encrypted = encrypt_packet_with_tag_and_phase(&data, 0, false);
    t.framer.set_perspective_for_tests(Perspective::IS_SERVER);
    assert!(t.process_packet(&encrypted));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert_eq!(1, t.visitor.ack_frames.len());
    assert!(t.visitor.ack_frames[0].received_packet_times.is_empty());
}

/// With no maximum of receive timestamps per ACK, which Chrome never sets, an ACK_RECEIVE_TIMESTAMPS frame is
/// refused. quiche has its peer write the frame, which this port's writer never does, so the frame is written by
/// hand.
#[test]
fn ack_receive_timestamps_error_by_default() {
    for frame_type in [0x03178307u32, 0x03178308] {
        // The type as a 4-byte variable-length integer, then an ACK's largest acked, delay, count and block.
        let mut packet = assemble(&short_header());
        packet.extend((frame_type | 0x8000_0000).to_be_bytes());
        packet.extend([VAR_INT62_TWO_BYTES + 0x12, 0x34, 0x00, 0x00, 0x00]);
        let (framer, visitor, ok) = process_whole_packet(&packet, Perspective::IS_SERVER);
        assert!(!ok);
        assert_eq!(QuicErrorCode::QUIC_INVALID_FRAME_DATA, framer.error());
        assert_eq!("Unsupported frame type.", framer.detailed_error());
        assert!(visitor.ack_frames.is_empty());
    }
}

/// The header of the Build cases: a short header to FramerTestConnectionId, packet number PACKET_NUMBER in 4
/// bytes.
fn build_header() -> QuicPacketHeader<'static> {
    QuicPacketHeader {
        destination_connection_id: framer_test_connection_id(),
        version_flag: false,
        packet_number: QuicPacketNumber::new(PACKET_NUMBER),
        ..QuicPacketHeader::default()
    }
}

/// BuildDataPacket: `frames` after build_header(), built by BuildUnsizedDataPacket.
fn build_data_packet(
    framer: &mut QuicFramer,
    frames: &[QuicFrame<'_>],
    data_producer: Option<&mut dyn QuicStreamFrameDataProducer>,
) -> Option<QuicPacket<'static>> {
    build_unsized_data_packet(framer, &build_header(), frames, data_producer)
}

/// The bytes of build_header().
const BUILD_HEADER_SIZE: usize = 13;

/// `frames` built after `header` are `packet`.
fn check_build_with_header(
    framer: &mut QuicFramer,
    header: &QuicPacketHeader<'_>,
    frames: &[QuicFrame<'_>],
    packet: &[u8],
) {
    let data =
        build_unsized_data_packet(framer, header, frames, None).expect("the packet is built");
    assert_eq!(hex(packet), hex(data.data()), "constructed packet");
}

/// `frames` built after build_header() are `packet`.
fn check_build(framer: &mut QuicFramer, frames: &[QuicFrame<'_>], packet: &[u8]) {
    check_build_with_header(framer, &build_header(), frames, packet);
}

/// Bytes as hex, so a mismatch reads as CompareCharArraysWithHexError's does.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x} ")).collect()
}

/// A padding packet whose header's packet number takes `packet_number_length`: its frame fills the rest of a
/// packet of MAX_OUTGOING_PACKET_SIZE.
fn check_build_padding_packet(mut packet: Vec<u8>, packet_number_length: QuicPacketNumberLength) {
    packet.resize(MAX_OUTGOING_PACKET_SIZE as usize, 0x00);
    let mut framer = test_framer();
    framer.set_perspective_for_tests(Perspective::IS_CLIENT);
    let header = QuicPacketHeader {
        packet_number_length,
        ..build_header()
    };
    check_build_with_header(
        &mut framer,
        &header,
        &[QuicFrame::Padding(QuicPaddingFrame::default())],
        &packet,
    );
}

#[test]
fn build_padding_frame_packet() {
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (padding frame)
        0x00,
        0x00, 0x00, 0x00, 0x00,
    ];
    check_build_padding_packet(packet, QuicPacketNumberLength::PACKET_4BYTE_PACKET_NUMBER);
}

#[test]
fn build_stream_frame_packet_with_new_padding_frame() {
    let stream_frame = QuicStreamFrame::with_data(STREAM_ID, true, STREAM_OFFSET, b"hello world!");
    let padding_frame = QuicPaddingFrame::new(2);
    let frames = [
        QuicFrame::Padding(padding_frame),
        QuicFrame::Stream(stream_frame),
        QuicFrame::Padding(padding_frame),
    ];
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // paddings
        0x00, 0x00,
        // frame type (IETF_STREAM with FIN, LEN, and OFFSET bits set)
        0x08 | 0x01 | 0x02 | 0x04,
        // stream id
        VAR_INT62_FOUR_BYTES + 0x01, 0x02, 0x03, 0x04,
        // offset
        VAR_INT62_EIGHT_BYTES + 0x3A, 0x98, 0xFE, 0xDC,
        0x32, 0x10, 0x76, 0x54,
        // data length
        VAR_INT62_ONE_BYTE + 0x0c,
        // data
        b'h', b'e', b'l', b'l',
        b'o', b' ', b'w', b'o',
        b'r', b'l', b'd', b'!',
        // paddings
        0x00, 0x00,
    ];
    check_build(&mut test_framer(), &frames, &packet_ietf);
}

#[test]
fn build_4_byte_sequence_number_padding_frame_packet() {
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (padding frame)
        0x00,
        0x00, 0x00, 0x00, 0x00,
    ];
    check_build_padding_packet(packet, QuicPacketNumberLength::PACKET_4BYTE_PACKET_NUMBER);
}

#[test]
fn build_2_byte_sequence_number_padding_frame_packet() {
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short header, 2 byte packet number)
        0x41,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x56, 0x78,

        // frame type (padding frame)
        0x00,
        0x00, 0x00, 0x00, 0x00,
    ];
    check_build_padding_packet(packet, QuicPacketNumberLength::PACKET_2BYTE_PACKET_NUMBER);
}

#[test]
fn build_1_byte_sequence_number_padding_frame_packet() {
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short header, 1 byte packet number)
        0x40,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x78,

        // frame type (padding frame)
        0x00,
        0x00, 0x00, 0x00, 0x00,
    ];
    check_build_padding_packet(packet, QuicPacketNumberLength::PACKET_1BYTE_PACKET_NUMBER);
}

#[test]
fn build_stream_frame_packet() {
    let stream_frame = QuicStreamFrame::with_data(STREAM_ID, true, STREAM_OFFSET, b"hello world!");
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_STREAM frame with FIN and OFFSET, no length)
        0x08 | 0x01 | 0x04,
        // stream id
        VAR_INT62_FOUR_BYTES + 0x01, 0x02, 0x03, 0x04,
        // offset
        VAR_INT62_EIGHT_BYTES + 0x3A, 0x98, 0xFE, 0xDC,
        0x32, 0x10, 0x76, 0x54,
        // data
        b'h', b'e', b'l', b'l',
        b'o', b' ', b'w', b'o',
        b'r', b'l', b'd', b'!',
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::Stream(stream_frame)],
        &packet_ietf,
    );
}

#[test]
fn build_crypto_frame_packet() {
    let mut data_producer = SimpleDataProducer::new();
    let crypto_frame_contents = b"hello world!";
    let crypto_frame = QuicCryptoFrame::new(
        EncryptionLevel::ENCRYPTION_INITIAL,
        STREAM_OFFSET,
        crypto_frame_contents.len() as u16,
    );
    data_producer.save_crypto_data(
        EncryptionLevel::ENCRYPTION_INITIAL,
        STREAM_OFFSET,
        crypto_frame_contents,
    );
    let frames = [QuicFrame::Crypto(Box::new(crypto_frame))];
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_CRYPTO frame)
        0x06,
        // offset
        VAR_INT62_EIGHT_BYTES + 0x3A, 0x98, 0xFE, 0xDC,
        0x32, 0x10, 0x76, 0x54,
        // length
        VAR_INT62_ONE_BYTE + 12,
        // data
        b'h', b'e', b'l', b'l',
        b'o', b' ', b'w', b'o',
        b'r', b'l', b'd', b'!',
    ];
    let data = build_data_packet(&mut test_framer(), &frames, Some(&mut data_producer))
        .expect("the packet is built");
    assert_eq!(hex(&packet_ietf), hex(data.data()), "constructed packet");
}

/// An ACK frame with no delay.
fn ack_frame_with_zero_delay(mut ack_frame: QuicAckFrame) -> QuicFrame<'static> {
    ack_frame.ack_delay_time = QuicTimeDelta::zero();
    QuicFrame::Ack(Box::new(ack_frame))
}

#[test]
fn build_ack_frame_packet_one_ack_block() {
    let frames = [ack_frame_with_zero_delay(init_ack_frame(
        SMALL_LARGEST_OBSERVED,
    ))];
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_ACK frame)
        0x02,
        // largest acked
        VAR_INT62_TWO_BYTES + 0x12, 0x34,
        // Zero delta time.
        VAR_INT62_ONE_BYTE,
        // Number of additional ack blocks.
        VAR_INT62_ONE_BYTE,
        // first ack block length.
        VAR_INT62_TWO_BYTES + 0x12, 0x33,
    ];
    check_build(&mut test_framer(), &frames, &packet_ietf);
}

#[test]
fn build_ack_frame_packet_one_ack_block_max_length() {
    let frames = [ack_frame_with_zero_delay(init_ack_frame(PACKET_NUMBER))];
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_ACK frame)
        0x02,
        // largest acked
        VAR_INT62_FOUR_BYTES + 0x12, 0x34, 0x56, 0x78,
        // Zero delta time.
        VAR_INT62_ONE_BYTE,
        // Nr. of additional ack blocks
        VAR_INT62_ONE_BYTE,
        // first ack block length.
        VAR_INT62_FOUR_BYTES + 0x12, 0x34, 0x56, 0x77,
    ];
    check_build(&mut test_framer(), &frames, &packet_ietf);
}

#[test]
fn build_ack_frame_packet_multiple_ack_blocks() {
    let pn = QuicPacketNumber::new;
    let frames = [ack_frame_with_zero_delay(init_ack_frame_blocks(&[
        (pn(1), pn(5)),
        (pn(10), pn(500)),
        (pn(900), pn(SMALL_MISSING_PACKET)),
        (pn(SMALL_MISSING_PACKET + 1), pn(SMALL_LARGEST_OBSERVED + 1)),
    ]))];
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_ACK frame)
        0x02,
        // largest acked
        VAR_INT62_TWO_BYTES + 0x12, 0x34,
        // Zero delta time.
        VAR_INT62_ONE_BYTE,
        // num additional ack blocks.
        VAR_INT62_ONE_BYTE + 0x03,
        // first ack block length.
        VAR_INT62_ONE_BYTE,

        // gap to next block.
        VAR_INT62_ONE_BYTE,
        // ack block length.
        VAR_INT62_TWO_BYTES + 0x0e, 0xae,

        // gap to next block.
        VAR_INT62_TWO_BYTES + 0x01, 0x8f,
        // ack block length.
        VAR_INT62_TWO_BYTES + 0x01, 0xe9,

        // gap to next block.
        VAR_INT62_ONE_BYTE + 0x04,
        // ack block length.
        VAR_INT62_ONE_BYTE + 0x03,
    ];
    check_build(&mut test_framer(), &frames, &packet_ietf);
}

#[test]
fn build_ack_frame_packet_max_ack_blocks() {
    let mut ack_frame = QuicAckFrame {
        largest_acked: QuicPacketNumber::new(SMALL_LARGEST_OBSERVED),
        ack_delay_time: QuicTimeDelta::zero(),
        ..QuicAckFrame::default()
    };
    // 300 ack blocks.
    for i in (2..2 * 300).step_by(2) {
        ack_frame.packets.add(QuicPacketNumber::new(i));
    }
    ack_frame.packets.add_range(
        QuicPacketNumber::new(600),
        QuicPacketNumber::new(SMALL_LARGEST_OBSERVED + 1),
    );
    let frames = [QuicFrame::Ack(Box::new(ack_frame))];
    #[rustfmt::skip]
    let mut packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,
        // frame type (IETF_ACK frame)
        0x02,
        // largest acked
        VAR_INT62_TWO_BYTES + 0x12, 0x34,
        // Zero delta time.
        VAR_INT62_ONE_BYTE,
        // num ack blocks ranges.
        VAR_INT62_TWO_BYTES + 0x01, 0x2b,
        // first ack block length.
        VAR_INT62_TWO_BYTES + 0x0f, 0xdc,
    ];
    // 299 added blocks of gap_size == 1, ack_size == 1, quiche's V99AddedBLOCK.
    for _ in 0..299 {
        packet_ietf.extend([VAR_INT62_ONE_BYTE, VAR_INT62_ONE_BYTE]);
    }
    check_build(&mut test_framer(), &frames, &packet_ietf);
}

#[test]
fn build_rst_frame_packet_quic() {
    let rst_frame = QuicRstStreamFrame {
        stream_id: STREAM_ID,
        ietf_error_code: 0x01,
        byte_offset: 0x0807060504030201,
        ..QuicRstStreamFrame::default()
    };
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short packet, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_RST_STREAM frame)
        0x04,
        // stream id
        VAR_INT62_FOUR_BYTES + 0x01, 0x02, 0x03, 0x04,
        // error code
        VAR_INT62_ONE_BYTE + 0x01,
        // sent byte offset
        VAR_INT62_EIGHT_BYTES + 0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::RstStream(Box::new(rst_frame))],
        &packet_ietf,
    );
}

#[test]
fn build_close_frame_packet() {
    let close_frame = QuicConnectionCloseFrame::new(
        QuicErrorCode::QUIC_INTERNAL_ERROR,
        QuicIetfTransportErrorCodes::NO_IETF_QUIC_ERROR,
        "because I can",
        0x05,
    );
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_CONNECTION_CLOSE frame)
        0x1c,
        // error code
        VAR_INT62_ONE_BYTE + 0x01,
        // Frame type within the CONNECTION_CLOSE frame
        VAR_INT62_ONE_BYTE + 0x05,
        // error details length
        VAR_INT62_ONE_BYTE + 0x0f,
        // error details
        b'1', b':', b'b', b'e',
        b'c', b'a', b'u', b's',
        b'e', b' ', b'I', b' ',
        b'c', b'a', b'n',
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::ConnectionClose(Box::new(close_frame))],
        &packet_ietf,
    );
}

#[test]
fn build_close_frame_packet_extended_info() {
    let mut close_frame = QuicConnectionCloseFrame::new(
        QuicErrorCode(0x01),
        QuicIetfTransportErrorCodes::NO_IETF_QUIC_ERROR,
        "because I can",
        0x05,
    );
    close_frame.quic_error_code = QuicErrorCode(0x4567);
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_CONNECTION_CLOSE frame)
        0x1c,
        // IETF error code INTERNAL_ERROR = 0x01 corresponding to
        // QuicErrorCode::QUIC_INTERNAL_ERROR = 0x01.
        VAR_INT62_ONE_BYTE + 0x01,
        // Frame type within the CONNECTION_CLOSE frame
        VAR_INT62_ONE_BYTE + 0x05,
        // error details length
        VAR_INT62_ONE_BYTE + 0x13,
        // error details
        b'1', b'7', b'7', b'6',
        b'7', b':', b'b', b'e',
        b'c', b'a', b'u', b's',
        b'e', b' ', b'I', b' ',
        b'c', b'a', b'n',
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::ConnectionClose(Box::new(close_frame))],
        &packet_ietf,
    );
}

#[test]
fn build_truncated_close_frame_packet() {
    let close_frame = QuicConnectionCloseFrame::new(
        QuicErrorCode::QUIC_INTERNAL_ERROR,
        QuicIetfTransportErrorCodes::NO_IETF_QUIC_ERROR,
        &"A".repeat(2048),
        0x05,
    );
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_CONNECTION_CLOSE frame)
        0x1c,
        // error code
        VAR_INT62_ONE_BYTE + 0x01,
        // Frame type within the CONNECTION_CLOSE frame
        VAR_INT62_ONE_BYTE + 0x05,
        // error details length
        VAR_INT62_TWO_BYTES + 0x01, 0x00,
        // error details (truncated to 256 bytes)
        b'1', b':', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::ConnectionClose(Box::new(close_frame))],
        &packet_ietf,
    );
}

#[test]
fn build_application_close_frame_packet() {
    let app_close_frame = QuicConnectionCloseFrame {
        wire_error_code: 0x11,
        error_details: b"because I can".to_vec(),
        close_type: QuicConnectionCloseType::IETF_QUIC_APPLICATION_CONNECTION_CLOSE,
        ..QuicConnectionCloseFrame::default()
    };
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_APPLICATION_CLOSE frame)
        0x1d,
        // error code
        VAR_INT62_ONE_BYTE + 0x11,
        // error details length
        VAR_INT62_ONE_BYTE + 0x0f,
        // error details, note that it includes an extended error code.
        b'0', b':', b'b', b'e',
        b'c', b'a', b'u', b's',
        b'e', b' ', b'I', b' ',
        b'c', b'a', b'n',
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::ConnectionClose(Box::new(app_close_frame))],
        &packet_ietf,
    );
}

#[test]
fn build_truncated_application_close_frame_packet() {
    let app_close_frame = QuicConnectionCloseFrame {
        wire_error_code: 0x11,
        error_details: vec![b'A'; 2048],
        close_type: QuicConnectionCloseType::IETF_QUIC_APPLICATION_CONNECTION_CLOSE,
        // A missing code is not added to the reason phrase.
        quic_error_code: QuicErrorCode::QUIC_IETF_GQUIC_ERROR_MISSING,
        ..QuicConnectionCloseFrame::default()
    };
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_APPLICATION_CLOSE frame)
        0x1d,
        // error code
        VAR_INT62_ONE_BYTE + 0x11,
        // error details length
        VAR_INT62_TWO_BYTES + 0x01, 0x00,
        // error details (truncated to 256 bytes)
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
        b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A',
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::ConnectionClose(Box::new(app_close_frame))],
        &packet_ietf,
    );
}

#[test]
fn build_window_update_packet() {
    let window_update_frame = QuicWindowUpdateFrame {
        stream_id: STREAM_ID,
        max_data: 0x1122334455667788,
        ..QuicWindowUpdateFrame::default()
    };
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_MAX_STREAM_DATA frame)
        0x11,
        // stream id
        VAR_INT62_FOUR_BYTES + 0x01, 0x02, 0x03, 0x04,
        // byte offset
        VAR_INT62_EIGHT_BYTES + 0x11, 0x22, 0x33, 0x44,
        0x55, 0x66, 0x77, 0x88,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::WindowUpdate(window_update_frame)],
        &packet_ietf,
    );
}

#[test]
fn build_max_stream_data_packet() {
    let window_update_frame = QuicWindowUpdateFrame {
        stream_id: STREAM_ID,
        max_data: 0x1122334455667788,
        ..QuicWindowUpdateFrame::default()
    };
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_MAX_STREAM_DATA frame)
        0x11,
        // stream id
        VAR_INT62_FOUR_BYTES + 0x01, 0x02, 0x03, 0x04,
        // byte offset
        VAR_INT62_EIGHT_BYTES + 0x11, 0x22, 0x33, 0x44,
        0x55, 0x66, 0x77, 0x88,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::WindowUpdate(window_update_frame)],
        &packet_ietf,
    );
}

#[test]
fn build_max_data_packet() {
    let window_update_frame = QuicWindowUpdateFrame {
        stream_id: INVALID_STREAM_ID,
        max_data: 0x1122334455667788,
        ..QuicWindowUpdateFrame::default()
    };
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_MAX_DATA frame)
        0x10,
        // byte offset
        VAR_INT62_EIGHT_BYTES + 0x11, 0x22, 0x33, 0x44,
        0x55, 0x66, 0x77, 0x88,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::WindowUpdate(window_update_frame)],
        &packet_ietf,
    );
}

#[test]
fn build_blocked_packet() {
    let blocked_frame = QuicBlockedFrame {
        stream_id: INVALID_STREAM_ID,
        offset: STREAM_OFFSET,
        ..QuicBlockedFrame::default()
    };
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short packet, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_DATA_BLOCKED frame)
        0x14,
        // Offset
        VAR_INT62_EIGHT_BYTES + 0x3a, 0x98, 0xFE, 0xDC, 0x32, 0x10, 0x76, 0x54,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::Blocked(blocked_frame)],
        &packet_ietf,
    );
}

#[test]
fn build_ping_packet() {
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_PING frame)
        0x01,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::Ping(QuicPingFrame::default())],
        &packet_ietf,
    );
}

#[test]
fn build_handshake_done_packet() {
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (Handshake done frame)
        0x1e,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::HandshakeDone(QuicHandshakeDoneFrame::default())],
        &packet,
    );
}

#[test]
fn build_ack_frequency_packet() {
    let ack_frequency_frame = QuicAckFrequencyFrame {
        sequence_number: 3,
        ack_eliciting_threshold: 5,
        requested_max_ack_delay: QuicTimeDelta::from_microseconds(0x3fff),
        reordering_threshold: 3,
        ..QuicAckFrequencyFrame::default()
    };
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (Ack Frequency frame)
        0x40, 0xaf,
        // sequence number
        0x03,
        // ack-eliciting threshold
        0x05,
        // max_ack_delay_us
        0x7f, 0xff,
        // reordering threshold
        0x03,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::AckFrequency(Box::new(ack_frequency_frame))],
        &packet,
    );
}

#[test]
fn build_immediate_ack_packet() {
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (Immediate Ack frame)
        0x1f,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::ImmediateAck(QuicImmediateAckFrame)],
        &packet,
    );
}

#[test]
fn build_reset_stream_at_packet() {
    let frame = QuicResetStreamAtFrame {
        stream_id: 0x00,
        error: 0x1e,
        final_offset: 0x20,
        reliable_offset: 0x10,
        ..QuicResetStreamAtFrame::default()
    };
    let mut framer = test_framer();
    framer.set_process_reset_stream_at(true);
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // type = RESET_STREAM_AT
        0x24,
        // stream ID
        0x00,
        // application error code
        0x1e,
        // final size
        0x20,
        // reliable size
        0x10,
    ];
    check_build(
        &mut framer,
        &[QuicFrame::ResetStreamAt(Box::new(frame))],
        &packet,
    );
}

#[test]
fn build_datagram_packet() {
    let frame = QuicDatagramFrame::with_slice(1, b"message".to_vec());
    let frame2 = QuicDatagramFrame::with_slice(2, b"message2".to_vec());
    let frames = [
        QuicFrame::Datagram(Box::new(frame)),
        QuicFrame::Datagram(Box::new(frame2)),
    ];
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_DATAGRAM frame)
        0x31,
        // Length
        0x07,
        //  Datagram Data
        b'm', b'e', b's', b's', b'a', b'g', b'e',
        // frame type (datagram frame no length)
        0x30,
        // Datagram Data
        b'm', b'e', b's', b's', b'a', b'g', b'e', b'2',
    ];
    check_build(&mut test_framer(), &frames, &packet_ietf);
}

#[test]
fn build_mtu_discovery_packet() {
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_PING frame)
        0x01,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::MtuDiscovery(QuicMtuDiscoveryFrame)],
        &packet_ietf,
    );
}

/// Regression test for b/150386368: ACK ranges that do not fit are left out.
#[test]
fn ietf_ack_frame_truncation() {
    let mut ack_frame = make_ack_frame_with_gaps(0xffffffff, 200, MAX_IETF_VAR_INT);
    ack_frame.ecn_counters = Some(QuicEcnCounts::new(100, 10000, 1000000));
    let num_intervals = ack_frame.packets.num_intervals();
    let frames = [QuicFrame::Ack(Box::new(ack_frame))];
    let mut t = frame_test(Perspective::IS_CLIENT);
    let raw_ack_packet =
        build_data_packet(&mut t.framer, &frames, None).expect("the ACK is written");
    let encrypted = encrypt_initial_payload(&mut t.framer, &raw_ack_packet);

    // The ACK packet reads back as an ACK frame.
    t.framer.set_perspective_for_tests(Perspective::IS_SERVER);
    assert!(t.process_packet(&encrypted));
    assert_eq!(1, t.visitor.ack_frames.len());
    let processed_ack_frame = &t.visitor.ack_frames[0];
    assert_eq!(
        QuicPacketNumber::new(MAX_IETF_VAR_INT),
        largest_acked(processed_ack_frame)
    );
    // The ACK frame is truncated.
    assert!((processed_ack_frame.packets.num_packets_slow() as usize) < num_intervals);
    assert_eq!(157, processed_ack_frame.packets.num_packets_slow());
    assert!(processed_ack_frame.packets.num_intervals() < num_intervals);
    assert_eq!(
        QuicPacketNumber::new(MAX_IETF_VAR_INT),
        processed_ack_frame.packets.max()
    );
}

#[test]
fn build_ietf_blocked_packet() {
    let frame = QuicBlockedFrame {
        stream_id: INVALID_STREAM_ID,
        offset: STREAM_OFFSET,
        ..QuicBlockedFrame::default()
    };
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_DATA_BLOCKED)
        0x14,
        // Offset
        VAR_INT62_EIGHT_BYTES + 0x3a, 0x98, 0xFE, 0xDC, 0x32, 0x10, 0x76, 0x54,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::Blocked(frame)],
        &packet_ietf,
    );
}

#[test]
fn build_ietf_stream_blocked_packet() {
    let frame = QuicBlockedFrame {
        stream_id: STREAM_ID,
        offset: STREAM_OFFSET,
        ..QuicBlockedFrame::default()
    };
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_STREAM_DATA_BLOCKED)
        0x15,
        // Stream ID
        VAR_INT62_FOUR_BYTES + 0x01, 0x02, 0x03, 0x04,
        // Offset
        VAR_INT62_EIGHT_BYTES + 0x3a, 0x98, 0xFE, 0xDC, 0x32, 0x10, 0x76, 0x54,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::Blocked(frame)],
        &packet_ietf,
    );
}

#[test]
fn build_bidi_streams_blocked_packet() {
    let frame = QuicStreamsBlockedFrame {
        stream_count: 3,
        unidirectional: false,
        ..QuicStreamsBlockedFrame::default()
    };
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_STREAMS_BLOCKED_BIDIRECTIONAL frame)
        0x16,
        // Stream count
        VAR_INT62_ONE_BYTE + 0x03,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::StreamsBlocked(frame)],
        &packet_ietf,
    );
}

#[test]
fn build_uni_streams_blocked_packet() {
    let frame = QuicStreamsBlockedFrame {
        stream_count: 3,
        unidirectional: true,
        ..QuicStreamsBlockedFrame::default()
    };
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_STREAMS_BLOCKED_UNIDIRECTIONAL frame)
        0x17,
        // Stream count
        VAR_INT62_ONE_BYTE + 0x03,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::StreamsBlocked(frame)],
        &packet_ietf,
    );
}

#[test]
fn build_bidi_max_streams_packet() {
    let frame = QuicMaxStreamsFrame {
        stream_count: 3,
        unidirectional: false,
        ..QuicMaxStreamsFrame::default()
    };
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_MAX_STREAMS_BIDIRECTIONAL frame)
        0x12,
        // Stream count
        VAR_INT62_ONE_BYTE + 0x03,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::MaxStreams(frame)],
        &packet_ietf,
    );
}

#[test]
fn build_unidi_max_streams_packet() {
    let frame = QuicMaxStreamsFrame {
        stream_count: 3,
        unidirectional: true,
        ..QuicMaxStreamsFrame::default()
    };
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_MAX_STREAMS_UNIDIRECTIONAL frame)
        0x13,
        // Stream count
        VAR_INT62_ONE_BYTE + 0x03,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::MaxStreams(frame)],
        &packet_ietf,
    );
}

#[test]
fn build_new_connection_id_frame_packet() {
    let frame = QuicNewConnectionIdFrame {
        sequence_number: 0x11,
        retire_prior_to: 0x0c,
        connection_id: framer_test_connection_id_plus_one(),
        stateless_reset_token: TEST_STATELESS_RESET_TOKEN,
        ..QuicNewConnectionIdFrame::default()
    };
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_NEW_CONNECTION_ID frame)
        0x18,
        // sequence number
        VAR_INT62_ONE_BYTE + 0x11,
        // retire_prior_to
        VAR_INT62_ONE_BYTE + 0x0c,
        // new connection id length
        0x08,
        // new connection id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x11,
        // stateless reset token
        0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57,
        0x58, 0x59, 0x5a, 0x5b, 0x5c, 0x5d, 0x5e, 0x5f,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::NewConnectionId(Box::new(frame))],
        &packet_ietf,
    );
}

#[test]
fn build_new_token_frame_packet() {
    let expected_token_value = [0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07];
    let frame = QuicNewTokenFrame::new(0, &expected_token_value);
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_NEW_TOKEN frame)
        0x07,
        // Length and token
        VAR_INT62_ONE_BYTE + 0x08,
        0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::NewToken(Box::new(frame))],
        &packet,
    );
}

#[test]
fn build_ietf_stop_sending_packet() {
    let frame = QuicStopSendingFrame {
        stream_id: STREAM_ID,
        error_code: QuicRstStreamErrorCode::QUIC_STREAM_ENCODER_STREAM_ERROR,
        // QuicHttpQpackErrorCode::ENCODER_STREAM_ERROR, RFC 9204 §6 Error Handling's QPACK_ENCODER_STREAM_ERROR.
        ietf_error_code: 0x201,
        ..QuicStopSendingFrame::default()
    };
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_STOP_SENDING frame)
        0x05,
        // Stream ID
        VAR_INT62_FOUR_BYTES + 0x01, 0x02, 0x03, 0x04,
        // Application error code
        VAR_INT62_TWO_BYTES + 0x02, 0x01,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::StopSending(frame)],
        &packet_ietf,
    );
}

#[test]
fn build_ietf_path_challenge_packet() {
    let frame = QuicPathChallengeFrame {
        data_buffer: [0, 1, 2, 3, 4, 5, 6, 7],
        ..QuicPathChallengeFrame::default()
    };
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_PATH_CHALLENGE)
        0x1a,
        // Data
        0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::PathChallenge(frame)],
        &packet_ietf,
    );
}

#[test]
fn build_ietf_path_response_packet() {
    let frame = QuicPathResponseFrame {
        data_buffer: [0, 1, 2, 3, 4, 5, 6, 7],
        ..QuicPathResponseFrame::default()
    };
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_PATH_RESPONSE)
        0x1b,
        // Data
        0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::PathResponse(frame)],
        &packet_ietf,
    );
}

#[test]
fn get_retransmittable_control_frame_size() {
    let rst_stream =
        QuicRstStreamFrame::new(1, 3, QuicRstStreamErrorCode::QUIC_STREAM_CANCELLED, 1024);
    assert_eq!(
        get_rst_stream_frame_size(&rst_stream),
        quic_framer::get_retransmittable_control_frame_size(&QuicFrame::RstStream(Box::new(
            rst_stream
        )))
    );

    let error_detail = "e".repeat(2048);
    let connection_close = QuicConnectionCloseFrame::new(
        QuicErrorCode::QUIC_NETWORK_IDLE_TIMEOUT,
        QuicIetfTransportErrorCodes::NO_IETF_QUIC_ERROR,
        &error_detail,
        0,
    );
    assert_eq!(
        get_connection_close_frame_size(&connection_close),
        quic_framer::get_retransmittable_control_frame_size(&QuicFrame::ConnectionClose(Box::new(
            connection_close.clone()
        )))
    );

    let window_update = QuicWindowUpdateFrame::new(3, 3, 1024);
    assert_eq!(
        get_window_update_frame_size(&window_update),
        quic_framer::get_retransmittable_control_frame_size(&QuicFrame::WindowUpdate(
            window_update
        ))
    );

    let blocked = QuicBlockedFrame::new(4, 3, 1024);
    assert_eq!(
        get_blocked_frame_size(&blocked),
        quic_framer::get_retransmittable_control_frame_size(&QuicFrame::Blocked(blocked))
    );

    let new_connection_id =
        QuicNewConnectionIdFrame::new(5, test_connection_id(42), 1, TEST_STATELESS_RESET_TOKEN, 1);
    assert_eq!(
        get_new_connection_id_frame_size(&new_connection_id),
        quic_framer::get_retransmittable_control_frame_size(&QuicFrame::NewConnectionId(Box::new(
            new_connection_id.clone()
        )))
    );

    let max_streams = QuicMaxStreamsFrame::new(6, 3, false);
    assert_eq!(
        get_max_streams_frame_size(&max_streams),
        quic_framer::get_retransmittable_control_frame_size(&QuicFrame::MaxStreams(max_streams))
    );

    let streams_blocked = QuicStreamsBlockedFrame::new(7, 3, false);
    assert_eq!(
        get_streams_blocked_frame_size(&streams_blocked),
        quic_framer::get_retransmittable_control_frame_size(&QuicFrame::StreamsBlocked(
            streams_blocked
        ))
    );

    let buffer = [0x80, 0x91, 0xa2, 0xb3, 0xc4, 0xd5, 0xe5, 0xf7];
    let path_response_frame = QuicPathResponseFrame::new(8, &buffer);
    assert_eq!(
        get_path_response_frame_size(&path_response_frame),
        quic_framer::get_retransmittable_control_frame_size(&QuicFrame::PathResponse(
            path_response_frame
        ))
    );

    let path_challenge_frame = QuicPathChallengeFrame::new(9, &buffer);
    assert_eq!(
        get_path_challenge_frame_size(&path_challenge_frame),
        quic_framer::get_retransmittable_control_frame_size(&QuicFrame::PathChallenge(
            path_challenge_frame
        ))
    );

    let stop_sending_frame =
        QuicStopSendingFrame::new(10, 3, QuicRstStreamErrorCode::QUIC_STREAM_CANCELLED);
    assert_eq!(
        get_stop_sending_frame_size(&stop_sending_frame),
        quic_framer::get_retransmittable_control_frame_size(&QuicFrame::StopSending(
            stop_sending_frame
        ))
    );
}

#[test]
fn build_retire_connection_id_frame_packet() {
    let frame = QuicRetireConnectionIdFrame {
        sequence_number: 0x1122,
        ..QuicRetireConnectionIdFrame::default()
    };
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_RETIRE_CONNECTION_ID frame)
        0x19,
        // sequence number
        VAR_INT62_TWO_BYTES + 0x11, 0x22,
    ];
    check_build(
        &mut test_framer(),
        &[QuicFrame::RetireConnectionId(Box::new(frame))],
        &packet_ietf,
    );
}

/// GetFramesSize: the bytes `frames` take after build_header() in a packet with `available_size` bytes for them;
/// None when they cannot be written.
fn get_frames_size(
    framer: &mut QuicFramer,
    frames: &[QuicFrame<'_>],
    available_size: usize,
) -> Option<usize> {
    let header = build_header();
    let header_size = get_packet_header_size(framer.transport_version(), &header);
    build_unsized_data_packet_sized(framer, &header, frames, header_size + available_size, None)
        .map(|packet| packet.length() - header_size)
}

/// GetAckFrameSizes: each size `ack_frame` is written in as the space for it grows, up to its whole size.
fn get_ack_frame_sizes(ack_frame: &QuicAckFrame) -> Vec<usize> {
    const MAX_AVAILABLE_SIZE: usize = 1200;
    let mut framer = test_framer();
    let frames = [QuicFrame::Ack(Box::new(ack_frame.clone()))];
    let max_serialized_size =
        get_frames_size(&mut framer, &frames, MAX_AVAILABLE_SIZE).expect("the ACK fits");

    // The smallest space the frame is written into, below which it is never offered.
    let mut min_size = 1;
    while framer.get_serialized_frame_length(&frames[0], min_size, true, true) == 0 {
        min_size += 1;
    }

    let mut sizes = Vec::new();
    let mut last_size = None;
    for available_space in min_size..MAX_AVAILABLE_SIZE {
        let actual_size = get_frames_size(&mut framer, &frames, available_space);
        assert!(actual_size.is_some());
        if actual_size != last_size {
            sizes.push(actual_size.unwrap());
        }
        if actual_size >= Some(max_serialized_size) {
            break;
        }
        last_size = actual_size;
    }
    sizes
}

#[test]
fn check_ack_packet_sizes() {
    // The baseline for the length of a serialized ACK frame is 5 bytes: 1 byte each for the type, the Largest
    // Acknowledged, the ACK Delay, the ACK Range Count and the First ACK Range.
    let mut ack_frame = init_ack_frame(12);
    ack_frame.ack_delay_time = QuicTimeDelta::zero();
    assert_eq!(vec![5], get_ack_frame_sizes(&ack_frame));

    // ECN counts add three bytes.
    ack_frame.ecn_counters = Some(QuicEcnCounts::new(1, 2, 3));
    assert_eq!(vec![8], get_ack_frame_sizes(&ack_frame));

    // Timestamps are not sent, so the sizes stay as they were.
    ack_frame.ecn_counters = None;
    ack_frame.received_packet_times.push((
        QuicPacketNumber::new(11),
        QuicTime::zero() + QuicTimeDelta::from_microseconds(11),
    ));
    assert_eq!(vec![5], get_ack_frame_sizes(&ack_frame));
    ack_frame.ecn_counters = Some(QuicEcnCounts::new(1, 2, 3));
    assert_eq!(vec![8], get_ack_frame_sizes(&ack_frame));
}

#[test]
fn check_ack_packet_sizes_with_two_ranges() {
    // The baseline is 5 bytes, as above; the additional ACK range is 2 bytes and is truncatable.
    let pn = QuicPacketNumber::new;
    let mut ack_frame = init_ack_frame_blocks(&[(pn(1), pn(2)), (pn(3), pn(4))]);
    ack_frame.ack_delay_time = QuicTimeDelta::zero();
    assert_eq!(vec![5, 7], get_ack_frame_sizes(&ack_frame));

    // ECN counts add three bytes.
    ack_frame.ecn_counters = Some(QuicEcnCounts::new(1, 2, 3));
    assert_eq!(vec![8, 10], get_ack_frame_sizes(&ack_frame));
}

/// FramerTestConnectionIdNineBytes.
fn framer_test_connection_id_nine_bytes() -> QuicConnectionId {
    QuicConnectionId::new(&[0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10, 0x42])
}

#[test]
fn stream_frame_2_byte_stream_id() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_STREAM frame with LEN, FIN, and OFFSET bits set)
        frag("", &[0x08 | 0x01 | 0x02 | 0x04]),
        // stream id
        frag(
            "Unable to read IETF_STREAM frame stream id/count.",
            &[VAR_INT62_TWO_BYTES + 0x03, 0x04],
        ),
        // offset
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
        // data length
        frag(
            "Unable to read stream data length.",
            &[VAR_INT62_ONE_BYTE + 0x0c],
        ),
        // data
        frag("Unable to read frame data.", b"hello world!"),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(1, visitor.stream_frames.len());
    assert_eq!(0, visitor.ack_frames.len());
    // The stream ID is the last 2 bytes of STREAM_ID.
    let (frame, data) = &visitor.stream_frames[0];
    assert_eq!(0x0000FFFF & STREAM_ID, frame.stream_id);
    assert!(frame.fin);
    assert_eq!(STREAM_OFFSET, frame.offset);
    assert_eq!(b"hello world!", data.as_slice());
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_STREAM_DATA,
    );
}

#[test]
fn stream_frame_1_byte_stream_id() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_STREAM frame with LEN, FIN, and OFFSET bits set)
        frag("", &[0x08 | 0x01 | 0x02 | 0x04]),
        // stream id
        frag(
            "Unable to read IETF_STREAM frame stream id/count.",
            &[VAR_INT62_ONE_BYTE + 0x04],
        ),
        // offset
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
        // data length
        frag(
            "Unable to read stream data length.",
            &[VAR_INT62_ONE_BYTE + 0x0c],
        ),
        // data
        frag("Unable to read frame data.", b"hello world!"),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(1, visitor.stream_frames.len());
    assert_eq!(0, visitor.ack_frames.len());
    // The stream ID is the last byte of STREAM_ID.
    let (frame, data) = &visitor.stream_frames[0];
    assert_eq!(0x000000FF & STREAM_ID, frame.stream_id);
    assert!(frame.fin);
    assert_eq!(STREAM_OFFSET, frame.offset);
    assert_eq!(b"hello world!", data.as_slice());
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_STREAM_DATA,
    );
}

#[test]
fn ack_frame_one_ack_block_max_length() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_ACK frame)
        frag("", &[0x02]),
        // largest acked
        frag(
            "Unable to read largest acked.",
            &[VAR_INT62_FOUR_BYTES + 0x12, 0x34, 0x56, 0x78],
        ),
        // Zero delta time.
        frag("Unable to read ack delay time.", &[VAR_INT62_ONE_BYTE]),
        // Number of ack blocks after first
        frag("Unable to read ack block count.", &[VAR_INT62_ONE_BYTE]),
        // first ack block length.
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
    assert_eq!(QuicPacketNumber::new(PACKET_NUMBER), largest_acked(frame));
    assert_eq!(4660, frame.packets.num_packets_slow());
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_ACK_DATA,
    );
}

#[test]
fn rst_stream_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_RST_STREAM frame)
        frag("", &[0x04]),
        // stream id
        frag(
            "Unable to read IETF_RST_STREAM frame stream id/count.",
            &[VAR_INT62_FOUR_BYTES + 0x01, 0x02, 0x03, 0x04],
        ),
        // application error code H3_REQUEST_CANCELLED gets translated to
        // QuicRstStreamErrorCode::QUIC_STREAM_CANCELLED.
        frag(
            "Unable to read rst stream error code.",
            &[VAR_INT62_TWO_BYTES + 0x01, 0x0c],
        ),
        // Final Offset
        frag(
            "Unable to read rst stream sent byte offset.",
            &[
                VAR_INT62_EIGHT_BYTES + 0x3a,
                0x98,
                0xFE,
                0xDC,
                0x32,
                0x10,
                0x76,
                0x54,
            ],
        ),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    let frame = &visitor.rst_stream_frames[0];
    assert_eq!(STREAM_ID, frame.stream_id);
    assert_eq!(
        QuicRstStreamErrorCode::QUIC_STREAM_CANCELLED,
        frame.error_code
    );
    assert_eq!(STREAM_OFFSET, frame.byte_offset);
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_RST_STREAM_DATA,
    );
}

#[test]
fn connection_close_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF Transport CONNECTION_CLOSE frame)
        frag("", &[0x1c]),
        // error code
        frag(
            "Unable to read connection close error code.",
            &[VAR_INT62_TWO_BYTES, 0x11],
        ),
        frag(
            "Unable to read connection close frame type.",
            &[VAR_INT62_TWO_BYTES + 0x12, 0x34],
        ),
        frag(
            "Unable to read connection close error details.",
            &[
                VAR_INT62_ONE_BYTE + 0x11,
                b'1',
                b'1',
                b'5',
                b':',
                b'b',
                b'e',
                b'c',
                b'a',
                b'u',
                b's',
                b'e',
                b' ',
                b'I',
                b' ',
                b'c',
                b'a',
                b'n',
            ],
        ),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(0, visitor.stream_frames.len());
    let frame = &visitor.connection_close_frames[0];
    assert_eq!(0x11, frame.wire_error_code);
    assert_eq!(b"because I can", frame.error_details.as_slice());
    assert_eq!(0x1234, frame.transport_close_frame_type);
    assert_eq!(QuicErrorCode(115), frame.quic_error_code);
    assert_eq!(0, visitor.ack_frames.len());
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_CONNECTION_CLOSE_DATA,
    );
}

#[test]
fn connection_close_frame_with_unknown_error_code() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF Transport CONNECTION_CLOSE frame)
        frag("", &[0x1c]),
        // error code
        frag(
            "Unable to read connection close error code.",
            &[VAR_INT62_FOUR_BYTES, 0x00, 0xC0, 0xDE],
        ),
        frag(
            "Unable to read connection close frame type.",
            &[VAR_INT62_TWO_BYTES + 0x12, 0x34],
        ),
        frag(
            "Unable to read connection close error details.",
            &[
                VAR_INT62_ONE_BYTE + 0x11,
                b'8',
                b'4',
                b'9',
                b':',
                b'b',
                b'e',
                b'c',
                b'a',
                b'u',
                b's',
                b'e',
                b' ',
                b'I',
                b' ',
                b'c',
                b'a',
                b'n',
            ],
        ),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(0, visitor.stream_frames.len());
    let frame = &visitor.connection_close_frames[0];
    assert_eq!(b"because I can", frame.error_details.as_slice());
    assert_eq!(0x1234, frame.transport_close_frame_type);
    assert_eq!(0xC0DE, frame.wire_error_code);
    assert_eq!(QuicErrorCode(849), frame.quic_error_code);
    assert_eq!(0, visitor.ack_frames.len());
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_CONNECTION_CLOSE_DATA,
    );
}

/// An IETF close's reason phrase gives up the error code it starts with.
#[test]
fn connection_close_frame_with_extracted_info_ignore_gquic() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF Transport CONNECTION_CLOSE frame)
        frag("", &[0x1c]),
        // error code
        frag(
            "Unable to read connection close error code.",
            &[VAR_INT62_ONE_BYTE + 0x11],
        ),
        frag(
            "Unable to read connection close frame type.",
            &[VAR_INT62_TWO_BYTES + 0x12, 0x34],
        ),
        frag(
            "Unable to read connection close error details.",
            &[
                VAR_INT62_ONE_BYTE + 0x13,
                b'1',
                b'7',
                b'7',
                b'6',
                b'7',
                b':',
                b'b',
                b'e',
                b'c',
                b'a',
                b'u',
                b's',
                b'e',
                b' ',
                b'I',
                b' ',
                b'c',
                b'a',
                b'n',
            ],
        ),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(0, visitor.stream_frames.len());
    let frame = &visitor.connection_close_frames[0];
    assert_eq!(0x11, frame.wire_error_code);
    assert_eq!(0x1234, frame.transport_close_frame_type);
    assert_eq!(QuicErrorCode(17767), frame.quic_error_code);
    assert_eq!(b"because I can", frame.error_details.as_slice());
    assert_eq!(0, visitor.ack_frames.len());
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_CONNECTION_CLOSE_DATA,
    );
}

/// The CONNECTION_CLOSE/Application variant.
#[test]
fn application_close_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_CONNECTION_CLOSE/Application frame)
        frag("", &[0x1d]),
        // error code
        frag(
            "Unable to read connection close error code.",
            &[VAR_INT62_TWO_BYTES, 0x11],
        ),
        frag(
            "Unable to read connection close error details.",
            &[
                VAR_INT62_ONE_BYTE + 0x0d,
                b'b',
                b'e',
                b'c',
                b'a',
                b'u',
                b's',
                b'e',
                b' ',
                b'I',
                b' ',
                b'c',
                b'a',
                b'n',
            ],
        ),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(0, visitor.stream_frames.len());
    let frame = &visitor.connection_close_frames[0];
    assert_eq!(
        QuicConnectionCloseType::IETF_QUIC_APPLICATION_CONNECTION_CLOSE,
        frame.close_type
    );
    assert_eq!(QuicErrorCode(122), frame.quic_error_code);
    assert_eq!(0x11, frame.wire_error_code);
    assert_eq!(b"because I can", frame.error_details.as_slice());
    assert_eq!(0, visitor.ack_frames.len());
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_CONNECTION_CLOSE_DATA,
    );
}

/// An application close gives up an error code too.
#[test]
fn application_close_frame_extract() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_CONNECTION_CLOSE/Application frame)
        frag("", &[0x1d]),
        // error code
        frag(
            "Unable to read connection close error code.",
            &[VAR_INT62_ONE_BYTE + 0x11],
        ),
        frag(
            "Unable to read connection close error details.",
            &[
                VAR_INT62_ONE_BYTE + 0x13,
                b'1',
                b'7',
                b'7',
                b'6',
                b'7',
                b':',
                b'b',
                b'e',
                b'c',
                b'a',
                b'u',
                b's',
                b'e',
                b' ',
                b'I',
                b' ',
                b'c',
                b'a',
                b'n',
            ],
        ),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(0, visitor.stream_frames.len());
    let frame = &visitor.connection_close_frames[0];
    assert_eq!(
        QuicConnectionCloseType::IETF_QUIC_APPLICATION_CONNECTION_CLOSE,
        frame.close_type
    );
    assert_eq!(QuicErrorCode(17767), frame.quic_error_code);
    assert_eq!(0x11, frame.wire_error_code);
    assert_eq!(b"because I can", frame.error_details.as_slice());
    assert_eq!(0, visitor.ack_frames.len());
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_CONNECTION_CLOSE_DATA,
    );
}

#[test]
fn max_data_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_MAX_DATA frame)
        frag("", &[0x10]),
        // byte offset
        frag(
            "Can not read MAX_DATA byte-offset",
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
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    let frame = &visitor.window_update_frames[0];
    assert_eq!(INVALID_STREAM_ID, frame.stream_id);
    assert_eq!(STREAM_OFFSET, frame.max_data);
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_MAX_DATA_FRAME_DATA,
    );
}

#[test]
fn max_stream_data_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_MAX_STREAM_DATA frame)
        frag("", &[0x11]),
        // stream id
        frag(
            "Unable to read IETF_MAX_STREAM_DATA frame stream id/count.",
            &[VAR_INT62_FOUR_BYTES + 0x01, 0x02, 0x03, 0x04],
        ),
        // byte offset
        frag(
            "Can not read MAX_STREAM_DATA byte-count",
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
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    let frame = &visitor.window_update_frames[0];
    assert_eq!(STREAM_ID, frame.stream_id);
    assert_eq!(STREAM_OFFSET, frame.max_data);
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_MAX_STREAM_DATA_FRAME_DATA,
    );
}

#[test]
fn blocked_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_STREAM_BLOCKED frame)
        frag("", &[0x15]),
        // stream id
        frag(
            "Unable to read IETF_STREAM_DATA_BLOCKED frame stream id/count.",
            &[VAR_INT62_FOUR_BYTES + 0x01, 0x02, 0x03, 0x04],
        ),
        // Offset
        frag(
            "Can not read stream blocked offset.",
            &[
                VAR_INT62_EIGHT_BYTES + 0x3a,
                0x98,
                0xFE,
                0xDC,
                0x32,
                0x10,
                0x76,
                0x54,
            ],
        ),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    let frame = &visitor.blocked_frames[0];
    assert_eq!(STREAM_OFFSET, frame.offset);
    assert_eq!(STREAM_ID, frame.stream_id);
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_STREAM_BLOCKED_DATA,
    );
}

/// PING has no payload, so it has no boundaries to check.
#[test]
fn ping_frame() {
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_PING frame)
        0x01,
    ];
    let (framer, visitor, ok) = process_whole_packet(&packet_ietf, Perspective::IS_SERVER);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(1, visitor.ping_frames.len());
}

#[test]
fn handshake_done_frame() {
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (Handshake done frame)
        0x1e,
    ];
    let (framer, visitor, ok) = process_whole_packet(&packet, Perspective::IS_SERVER);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(1, visitor.handshake_done_frames.len());
}

#[test]
fn parse_ack_frequency_frame() {
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // ack frequency frame type (which needs two bytes as it is > 0x3F)
        0x40, 0xAF,
        // sequence_number
        0x11,
        // ack_eliciting_threshold
        0x02,
        // max_ack_delay_us = 2'5000 us
        0x80, 0x00, 0x61, 0xA8,
        // reordering_threshold = 0 (ignore order)
        0x00,
    ];
    let mut t = frame_test(Perspective::IS_SERVER);
    t.framer.set_process_ack_frequency(true);
    assert!(t.process_packet(&packet));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    t.check_decryption(&packet, !INCLUDE_VERSION, 8, 0);
    assert_eq!(1, t.visitor.ack_frequency_frames.len());
    let frame = &t.visitor.ack_frequency_frames[0];
    assert_eq!(17, frame.sequence_number);
    assert_eq!(2, frame.ack_eliciting_threshold);
    assert_eq!(25_000, frame.requested_max_ack_delay.to_microseconds());
    assert_eq!(0, frame.reordering_threshold);
}

#[test]
fn parse_immediate_ack_frame() {
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // immediate ack frame type
        0x1F,
    ];
    let mut t = frame_test(Perspective::IS_SERVER);
    t.framer.set_process_ack_frequency(true);
    assert!(t.process_packet(&packet));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    t.check_decryption(&packet, !INCLUDE_VERSION, 8, 0);
    assert_eq!(1, t.visitor.immediate_ack_frames.len());
}

/// A 1-RTT packet of ACK_FREQUENCY, whose max_ack_delay_us is `max_ack_delay_us`, a 4-byte varint.
fn ack_frequency_packet(max_ack_delay_us: [u8; 4]) -> Vec<u8> {
    #[rustfmt::skip]
    let mut packet: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // ack frequency frame type
        0x40, 0xAF,
        // sequence_number
        0x11,
        // ack_eliciting_threshold
        0x02,
    ];
    packet.extend(max_ack_delay_us);
    // reordering_threshold
    packet.push(0x01);
    packet
}

/// ParseAckFrequencyFrameNotEnabled and ParseImmediateAckFrameNotEnabled.
#[test]
fn parse_ack_frequency_frames_not_enabled() {
    let ack_frequency = ack_frequency_packet([0x80, 0x00, 0x61, 0xA8]);
    let mut immediate_ack = ack_frequency[..13].to_vec();
    immediate_ack.push(0x1F);
    for (packet, error) in [
        (ack_frequency, "ACK_FREQUENCY not enabled."),
        (immediate_ack, "IMMEDIATE_ACK not enabled."),
    ] {
        let mut t = frame_test(Perspective::IS_SERVER);
        assert!(!t.process_packet(&packet));
        assert_eq!(QuicErrorCode::QUIC_INVALID_FRAME_DATA, t.framer.error());
        assert_eq!(error, t.framer.detailed_error());
        assert!(t.visitor.ack_frequency_frames.is_empty());
        assert!(t.visitor.immediate_ack_frames.is_empty());
    }
}

/// ParseAckFrequencyFrameLargeMaxAckDelay: 2^14 ms less 1 us is taken and 2^14 ms is not.
#[test]
fn parse_ack_frequency_frame_large_max_ack_delay() {
    let mut t = frame_test(Perspective::IS_SERVER);
    t.framer.set_process_ack_frequency(true);
    assert!(t.process_packet(&ack_frequency_packet([0x80, 0xF9, 0xFF, 0xFF])));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert_eq!(1, t.visitor.ack_frequency_frames.len());
    assert_eq!(
        (1 << 14) * 1000 - 1,
        t.visitor.ack_frequency_frames[0]
            .requested_max_ack_delay
            .to_microseconds()
    );

    assert!(!t.process_packet(&ack_frequency_packet([0x80, 0xFA, 0x00, 0x00])));
    assert_eq!(
        QuicErrorCode::IETF_QUIC_PROTOCOL_VIOLATION,
        t.framer.error()
    );
    assert_eq!("Invalid max_ack_delay_us.", t.framer.detailed_error());
    assert_eq!(1, t.visitor.ack_frequency_frames.len());
}

/// ParseAckFrequencyFrameInZeroRtt and ParseImmediateAckFrameInZeroRtt.
#[test]
fn parse_ack_frequency_frames_in_zero_rtt() {
    let ack_frequency = &ack_frequency_packet([0x80, 0x00, 0x61, 0xA8])[13..];
    for (frame, error) in [
        (
            ack_frequency,
            "ACK_FREQUENCY is unexpected at encryption level ENCRYPTION_ZERO_RTT",
        ),
        (
            &[0x1F][..],
            "IMMEDIATE_ACK is unexpected at encryption level ENCRYPTION_ZERO_RTT",
        ),
    ] {
        #[rustfmt::skip]
        let mut packet: Vec<u8> = vec![
            // public flags (long header with packet type ZERO_RTT_PROTECTED and 4-byte packet number)
            0xD3,
            // QUIC_VERSION_BYTES for RFCv1, the version under test
            0x00, 0x00, 0x00, 0x01,
            // destination connection ID length and destination connection ID
            0x08, 0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
            // source connection ID length and source connection ID
            0x08, 0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x11,
        ];
        // long header packet length, of the packet number and the frame
        packet.push(4 + u8::try_from(frame.len()).unwrap());
        // packet number
        packet.extend([0x12, 0x34, 0x56, 0x00]);
        packet.extend(frame);
        let mut t = frame_test(Perspective::IS_SERVER);
        t.set_decrypter_level(EncryptionLevel::ENCRYPTION_ZERO_RTT);
        t.framer.set_process_ack_frequency(true);
        assert!(!t.process_packet(&packet));
        assert_eq!(
            QuicErrorCode::IETF_QUIC_PROTOCOL_VIOLATION,
            t.framer.error()
        );
        assert_eq!(error, t.framer.detailed_error());
        assert!(t.visitor.ack_frequency_frames.is_empty());
        assert!(t.visitor.immediate_ack_frames.is_empty());
    }
}

#[test]
fn parse_reset_stream_at_frame() {
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // type = RESET_STREAM_AT
        0x24,
        // stream ID
        0x00,
        // application error code
        0x1e,
        // final size
        0x20,
        // reliable size
        0x10,
    ];
    let mut t = frame_test(Perspective::IS_SERVER);
    t.framer.set_process_reset_stream_at(true);
    assert!(t.process_packet(&packet));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    t.check_decryption(&packet, !INCLUDE_VERSION, 8, 0);
    assert_eq!(1, t.visitor.reset_stream_at_frames.len());
    let frame = &t.visitor.reset_stream_at_frames[0];
    assert_eq!(0x00, frame.stream_id);
    assert_eq!(0x1e, frame.error);
    assert_eq!(0x20, frame.final_offset);
    assert_eq!(0x10, frame.reliable_offset);
}

#[test]
fn parse_invalid_reset_stream_at_frame() {
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // type = RESET_STREAM_AT
        0x24,
        // stream ID
        0x00,
        // application error code
        0x1e,
        // final size
        0x20,
        // reliable size
        0x30,
    ];
    let mut t = frame_test(Perspective::IS_SERVER);
    t.framer.set_process_reset_stream_at(true);
    assert!(!t.process_packet(&packet));
    assert_eq!(QuicErrorCode::QUIC_INVALID_FRAME_DATA, t.framer.error());
    assert_eq!(0, t.visitor.reset_stream_at_frames.len());
}

#[test]
fn datagram_frame() {
    let packet_ietf = packet_with(vec![
        // datagram frame type.
        frag("", &[0x31]),
        // datagram length
        frag("Unable to read datagram length", &[0x07]),
        // datagram data
        frag("Unable to read datagram data", b"message"),
        // datagram frame no length.
        frag("", &[0x30]),
        // datagram data
        frag("", b"message2"),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(2, visitor.datagram_frames.len());
    assert_eq!(7, visitor.datagram_frames[0].len());
    assert_eq!(8, visitor.datagram_frames[1].len());
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_DATAGRAM_DATA,
    );
}

#[test]
fn crypto_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_CRYPTO frame)
        frag("", &[0x06]),
        // offset
        frag(
            "",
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
        // data length
        frag("Invalid data length.", &[VAR_INT62_ONE_BYTE + 12]),
        // data
        frag("Unable to read frame data.", b"hello world!"),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(1, visitor.crypto_frames.len());
    let (frame, data) = &visitor.crypto_frames[0];
    assert_eq!(EncryptionLevel::ENCRYPTION_FORWARD_SECURE, frame.level);
    assert_eq!(STREAM_OFFSET, frame.offset);
    assert_eq!(b"hello world!", data.as_slice());
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_FRAME_DATA,
    );
}

/// A visitor that stops after the STREAM frame leaves the ACK behind it unread, with no error.
#[test]
fn stop_packet_processing() {
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_STREAM frame with fin, length, and offset bits set)
        0x08 | 0x01 | 0x02 | 0x04,
        // stream id
        VAR_INT62_FOUR_BYTES + 0x01, 0x02, 0x03, 0x04,
        // offset
        VAR_INT62_EIGHT_BYTES + 0x3A, 0x98, 0xFE, 0xDC,
        0x32, 0x10, 0x76, 0x54,
        // data length
        VAR_INT62_TWO_BYTES, 0x0c,
        // data
        b'h', b'e', b'l', b'l',
        b'o', b' ', b'w', b'o',
        b'r', b'l', b'd', b'!',

        // frame type (ack frame)
        0x0d,
        // largest observed packet number
        VAR_INT62_FOUR_BYTES + 0x12, 0x34, 0x56, 0x78,
        // Delta time
        VAR_INT62_ONE_BYTE,
        // Ack Block count
        VAR_INT62_ONE_BYTE + 0x01,
        // First block size (one packet)
        VAR_INT62_ONE_BYTE,

        // Next gap size & ack. Missing all preceding packets
        VAR_INT62_FOUR_BYTES + 0x12, 0x34, 0x56, 0x77,
        VAR_INT62_ONE_BYTE,
    ];
    let mut t = frame_test(Perspective::IS_SERVER);
    t.visitor.stop_on_stream_frame = true;
    assert!(t.process_packet(&packet_ietf));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert_eq!(1, t.visitor.stream_frames.len());
    assert_eq!(0, t.visitor.ack_frames.len());
    assert_eq!(0, t.visitor.error_count);
    assert_eq!(1, t.visitor.complete_packets);
}

#[test]
fn ietf_blocked_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_DATA_BLOCKED)
        frag("", &[0x14]),
        // blocked offset
        frag(
            "Can not read blocked offset.",
            &[
                VAR_INT62_EIGHT_BYTES + 0x3a,
                0x98,
                0xFE,
                0xDC,
                0x32,
                0x10,
                0x76,
                0x54,
            ],
        ),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(STREAM_OFFSET, visitor.blocked_frames[0].offset);
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_BLOCKED_DATA,
    );
}

#[test]
fn ietf_stream_blocked_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_STREAM_DATA_BLOCKED)
        frag("", &[0x15]),
        // blocked offset
        frag(
            "Unable to read IETF_STREAM_DATA_BLOCKED frame stream id/count.",
            &[VAR_INT62_FOUR_BYTES + 0x01, 0x02, 0x03, 0x04],
        ),
        frag(
            "Can not read stream blocked offset.",
            &[
                VAR_INT62_EIGHT_BYTES + 0x3a,
                0x98,
                0xFE,
                0xDC,
                0x32,
                0x10,
                0x76,
                0x54,
            ],
        ),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(STREAM_ID, visitor.blocked_frames[0].stream_id);
    assert_eq!(STREAM_OFFSET, visitor.blocked_frames[0].offset);
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_STREAM_BLOCKED_DATA,
    );
}

/// The MAX_STREAMS frame of `fragments`, a packet to `perspective`, read and checked against `stream_count` and
/// `unidirectional`, and its boundaries.
fn check_max_streams(
    fragments: &[Fragment],
    perspective: Perspective,
    stream_count: u32,
    unidirectional: bool,
) {
    let (framer, visitor, ok) = process_whole_packet(&assemble(fragments), perspective);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(stream_count, visitor.max_streams_frames[0].stream_count);
    assert_eq!(unidirectional, visitor.max_streams_frames[0].unidirectional);
    check_framing_boundaries(fragments, perspective, QuicErrorCode::QUIC_MAX_STREAMS_DATA);
}

#[test]
fn bidi_max_streams_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_MAX_STREAMS_BIDIRECTIONAL)
        frag("", &[0x12]),
        // max. streams
        frag(
            "Unable to read IETF_MAX_STREAMS_BIDIRECTIONAL frame stream id/count.",
            &[VAR_INT62_ONE_BYTE + 0x03],
        ),
    ]);
    check_max_streams(&packet_ietf, Perspective::IS_SERVER, 3, false);
}

#[test]
fn unidi_max_streams_frame() {
    let packet_ietf = client_packet_with(vec![
        // frame type (IETF_MAX_STREAMS_UNIDIRECTIONAL)
        frag("", &[0x13]),
        // max. streams
        frag(
            "Unable to read IETF_MAX_STREAMS_UNIDIRECTIONAL frame stream id/count.",
            &[VAR_INT62_ONE_BYTE + 0x03],
        ),
    ]);
    check_max_streams(&packet_ietf, Perspective::IS_CLIENT, 3, true);
}

#[test]
fn server_unidi_max_streams_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_MAX_STREAMS_UNIDIRECTIONAL)
        frag("", &[0x13]),
        // max. streams
        frag(
            "Unable to read IETF_MAX_STREAMS_UNIDIRECTIONAL frame stream id/count.",
            &[VAR_INT62_ONE_BYTE + 0x03],
        ),
    ]);
    check_max_streams(&packet_ietf, Perspective::IS_SERVER, 3, true);
}

#[test]
fn client_unidi_max_streams_frame() {
    let packet_ietf = client_packet_with(vec![
        // frame type (IETF_MAX_STREAMS_UNIDIRECTIONAL)
        frag("", &[0x13]),
        // max. streams
        frag(
            "Unable to read IETF_MAX_STREAMS_UNIDIRECTIONAL frame stream id/count.",
            &[VAR_INT62_ONE_BYTE + 0x03],
        ),
    ]);
    check_max_streams(&packet_ietf, Perspective::IS_CLIENT, 3, true);
}

/// A stream count whose stream IDs would pass the 32 bits the implementation keeps is read as it is; the
/// four combinations of direction and initiator.
fn check_max_streams_too_big(packet_ietf: &[u8], perspective: Perspective, unidirectional: bool) {
    let (framer, visitor, ok) = process_whole_packet(packet_ietf, perspective);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(0x40000000, visitor.max_streams_frames[0].stream_count);
    assert_eq!(unidirectional, visitor.max_streams_frames[0].unidirectional);
}

#[test]
fn bidi_max_streams_frame_too_big() {
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x9A, 0xBC,
        // frame type (IETF_MAX_STREAMS_BIDIRECTIONAL)
        0x12,

        // max. streams. Max stream ID allowed is 0xffffffff
        // This encodes a count of 0x40000000, leading to stream
        // IDs in the range 0x1 00000000 to 0x1 00000003.
        VAR_INT62_EIGHT_BYTES, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00,
    ];
    check_max_streams_too_big(&packet_ietf, Perspective::IS_SERVER, false);
}

#[test]
fn client_bidi_max_streams_frame_too_big() {
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // Test runs in client mode, no connection id
        // packet number
        0x12, 0x34, 0x9A, 0xBC,
        // frame type (IETF_MAX_STREAMS_BIDIRECTIONAL)
        0x12,

        // max. streams. Max stream ID allowed is 0xffffffff
        // This encodes a count of 0x40000000, leading to stream
        // IDs in the range 0x1 00000000 to 0x1 00000003.
        VAR_INT62_EIGHT_BYTES, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00,
    ];
    check_max_streams_too_big(&packet_ietf, Perspective::IS_CLIENT, false);
}

#[test]
fn server_unidi_max_streams_frame_too_big() {
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x9A, 0xBC,
        // frame type (IETF_MAX_STREAMS_UNIDIRECTIONAL)
        0x13,

        // max. streams. Max stream ID allowed is 0xffffffff
        // This encodes a count of 0x40000000, leading to stream
        // IDs in the range 0x1 00000000 to 0x1 00000003.
        VAR_INT62_EIGHT_BYTES, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00,
    ];
    check_max_streams_too_big(&packet_ietf, Perspective::IS_SERVER, true);
}

#[test]
fn client_unidi_max_streams_frame_too_big() {
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // Test runs in client mode, no connection id
        // packet number
        0x12, 0x34, 0x9A, 0xBC,
        // frame type (IETF_MAX_STREAMS_UNDIRECTIONAL)
        0x13,

        // max. streams. Max stream ID allowed is 0xffffffff
        // This encodes a count of 0x40000000, leading to stream
        // IDs in the range 0x1 00000000 to 0x1 00000003.
        VAR_INT62_EIGHT_BYTES, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00,
    ];
    check_max_streams_too_big(&packet_ietf, Perspective::IS_CLIENT, true);
}

#[test]
fn max_streams_frame_zero_count() {
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x9A, 0xBC,
        // frame type (IETF_MAX_STREAMS_BIDIRECTIONAL)
        0x12,
        // max. streams == 0.
        VAR_INT62_ONE_BYTE,
    ];
    let (_, _, ok) = process_whole_packet(&packet_ietf, Perspective::IS_SERVER);
    assert!(ok);
}

#[test]
fn server_bidi_streams_blocked_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_MAX_STREAMS_UNIDIRECTIONAL frame)
        frag("", &[0x13]),
        // stream count
        frag(
            "Unable to read IETF_MAX_STREAMS_UNIDIRECTIONAL frame stream id/count.",
            &[VAR_INT62_ONE_BYTE],
        ),
    ]);
    check_max_streams(&packet_ietf, Perspective::IS_SERVER, 0, true);
}

/// The STREAMS_BLOCKED frame of `fragments`, a packet to `perspective`, read and checked against `stream_count`
/// and `unidirectional`, and its boundaries.
fn check_streams_blocked(
    fragments: &[Fragment],
    perspective: Perspective,
    stream_count: u32,
    unidirectional: bool,
) {
    let (framer, visitor, ok) = process_whole_packet(&assemble(fragments), perspective);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(stream_count, visitor.streams_blocked_frames[0].stream_count);
    assert_eq!(
        unidirectional,
        visitor.streams_blocked_frames[0].unidirectional
    );
    check_framing_boundaries(
        fragments,
        perspective,
        QuicErrorCode::QUIC_STREAMS_BLOCKED_DATA,
    );
}

#[test]
fn bidi_streams_blocked_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_STREAMS_BLOCKED_BIDIRECTIONAL frame)
        frag("", &[0x16]),
        // stream id
        frag(
            "Unable to read IETF_STREAMS_BLOCKED_BIDIRECTIONAL frame stream id/count.",
            &[VAR_INT62_ONE_BYTE + 0x03],
        ),
    ]);
    check_streams_blocked(&packet_ietf, Perspective::IS_SERVER, 3, false);
}

#[test]
fn unidi_streams_blocked_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_STREAMS_BLOCKED_UNIDIRECTIONAL frame)
        frag("", &[0x17]),
        // stream id
        frag(
            "Unable to read IETF_STREAMS_BLOCKED_UNIDIRECTIONAL frame stream id/count.",
            &[VAR_INT62_ONE_BYTE + 0x03],
        ),
    ]);
    check_streams_blocked(&packet_ietf, Perspective::IS_SERVER, 3, true);
}

#[test]
fn client_unidi_streams_blocked_frame() {
    let packet_ietf = client_packet_with(vec![
        // frame type (IETF_STREAMS_BLOCKED_UNIDIRECTIONAL frame)
        frag("", &[0x17]),
        // stream id
        frag(
            "Unable to read IETF_STREAMS_BLOCKED_UNIDIRECTIONAL frame stream id/count.",
            &[VAR_INT62_ONE_BYTE + 0x03],
        ),
    ]);
    check_streams_blocked(&packet_ietf, Perspective::IS_CLIENT, 3, true);
}

/// A STREAMS_BLOCKED count past the implementation's limit is refused; direction and initiator do not matter.
#[test]
fn streams_blocked_frame_too_big() {
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // Test runs in client mode, no connection id
        // packet number
        0x12, 0x34, 0x9A, 0xBC,
        // frame type (IETF_STREAMS_BLOCKED_BIDIRECTIONAL)
        0x16,

        // max. streams. Max stream ID allowed is 0xffffffff
        // This encodes a count of 0x40000000, leading to stream
        // IDs in the range 0x1 00000000 to 0x1 00000003.
        VAR_INT62_EIGHT_BYTES, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x01,
    ];
    let (framer, _, ok) = process_whole_packet(&packet_ietf, Perspective::IS_CLIENT);
    assert!(!ok);
    assert_eq!(QuicErrorCode::QUIC_STREAMS_BLOCKED_DATA, framer.error());
    assert_eq!(
        "STREAMS_BLOCKED stream count exceeds implementation limit.",
        framer.detailed_error()
    );
}

#[test]
fn streams_blocked_frame_zero_count() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_STREAMS_BLOCKED_UNIDIRECTIONAL frame)
        frag("", &[0x17]),
        // stream id
        frag(
            "Unable to read IETF_STREAMS_BLOCKED_UNIDIRECTIONAL frame stream id/count.",
            &[VAR_INT62_ONE_BYTE],
        ),
    ]);
    check_streams_blocked(&packet_ietf, Perspective::IS_SERVER, 0, true);
}

#[test]
fn new_connection_id_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_NEW_CONNECTION_ID frame)
        frag("", &[0x18]),
        // error code
        frag(
            "Unable to read new connection ID frame sequence number.",
            &[VAR_INT62_ONE_BYTE + 0x11],
        ),
        frag(
            "Unable to read new connection ID frame retire_prior_to.",
            &[VAR_INT62_ONE_BYTE + 0x09],
        ),
        frag(
            "Unable to read new connection ID frame connection id.",
            &[0x08],
        ),
        // connection ID length
        frag(
            "Unable to read new connection ID frame connection id.",
            &[0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x11],
        ),
        frag(
            "Can not read new connection ID frame reset token.",
            &[
                0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x5b, 0x5c, 0x5d,
                0x5e, 0x5f,
            ],
        ),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(0, visitor.stream_frames.len());
    let frame = &visitor.new_connection_id_frames[0];
    assert_eq!(framer_test_connection_id_plus_one(), frame.connection_id);
    assert_eq!(0x11, frame.sequence_number);
    assert_eq!(0x09, frame.retire_prior_to);
    assert_eq!(TEST_STATELESS_RESET_TOKEN, frame.stateless_reset_token);
    assert_eq!(0, visitor.ack_frames.len());
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_NEW_CONNECTION_ID_DATA,
    );
}

#[test]
fn new_connection_id_frame_variable_length() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_NEW_CONNECTION_ID frame)
        frag("", &[0x18]),
        // error code
        frag(
            "Unable to read new connection ID frame sequence number.",
            &[VAR_INT62_ONE_BYTE + 0x11],
        ),
        frag(
            "Unable to read new connection ID frame retire_prior_to.",
            &[VAR_INT62_ONE_BYTE + 0x0a],
        ),
        frag(
            "Unable to read new connection ID frame connection id.",
            &[0x09],
        ),
        // connection ID length
        frag(
            "Unable to read new connection ID frame connection id.",
            &[0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10, 0x42],
        ),
        frag(
            "Can not read new connection ID frame reset token.",
            &[
                0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x5b, 0x5c, 0x5d,
                0x5e, 0x5f,
            ],
        ),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(0, visitor.stream_frames.len());
    let frame = &visitor.new_connection_id_frames[0];
    assert_eq!(framer_test_connection_id_nine_bytes(), frame.connection_id);
    assert_eq!(0x11, frame.sequence_number);
    assert_eq!(0x0a, frame.retire_prior_to);
    assert_eq!(TEST_STATELESS_RESET_TOKEN, frame.stateless_reset_token);
    assert_eq!(0, visitor.ack_frames.len());
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_NEW_CONNECTION_ID_DATA,
    );
}

/// A NEW_CONNECTION_ID frame whose connection ID is longer than the version allows is refused.
#[test]
fn invalid_long_new_connection_id_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_NEW_CONNECTION_ID frame)
        frag("", &[0x18]),
        // error code
        frag(
            "Unable to read new connection ID frame sequence number.",
            &[VAR_INT62_ONE_BYTE + 0x11],
        ),
        frag(
            "Unable to read new connection ID frame retire_prior_to.",
            &[VAR_INT62_ONE_BYTE + 0x0b],
        ),
        frag(
            "Unable to read new connection ID frame connection id.",
            &[0x40],
        ),
        // connection ID length
        frag(
            "Unable to read new connection ID frame connection id.",
            &[
                0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10, 0xF0, 0xD2, 0xB4, 0x96, 0x78, 0x5A,
                0x3C, 0x1E, 0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10, 0xF0, 0xD2, 0xB4, 0x96,
                0x78, 0x5A, 0x3C, 0x1E, 0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10, 0xF0, 0xD2,
                0xB4, 0x96, 0x78, 0x5A, 0x3C, 0x1E, 0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
                0xF0, 0xD2, 0xB4, 0x96, 0x78, 0x5A, 0x3C, 0x1E,
            ],
        ),
        frag(
            "Can not read new connection ID frame reset token.",
            &[
                0xb5, 0x69, 0x0f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                0x00, 0x00,
            ],
        ),
    ]);
    let (framer, _, ok) = process_fragments(&packet_ietf);
    assert!(!ok);
    assert_eq!(
        QuicErrorCode::QUIC_INVALID_NEW_CONNECTION_ID_DATA,
        framer.error()
    );
    assert_eq!(
        "Invalid new connection ID length for version.",
        framer.detailed_error()
    );
}

/// A NEW_CONNECTION_ID frame whose retire_prior_to is above its sequence number is refused.
#[test]
fn invalid_retire_prior_to_new_connection_id_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_NEW_CONNECTION_ID frame)
        frag("", &[0x18]),
        // sequence number
        frag(
            "Unable to read new connection ID frame sequence number.",
            &[VAR_INT62_ONE_BYTE + 0x11],
        ),
        frag(
            "Unable to read new connection ID frame retire_prior_to.",
            &[VAR_INT62_ONE_BYTE + 0x1b],
        ),
        frag(
            "Unable to read new connection ID frame connection id length.",
            &[0x08],
        ),
        // connection ID length
        frag(
            "Unable to read new connection ID frame connection id.",
            &[0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x11],
        ),
        frag(
            "Can not read new connection ID frame reset token.",
            &[
                0xb5, 0x69, 0x0f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                0x00, 0x00,
            ],
        ),
    ]);
    let (framer, _, ok) = process_fragments(&packet_ietf);
    assert!(!ok);
    assert_eq!(
        QuicErrorCode::QUIC_INVALID_NEW_CONNECTION_ID_DATA,
        framer.error()
    );
    assert_eq!(
        "Retire_prior_to > sequence_number.",
        framer.detailed_error()
    );
}

/// With quic_reject_empty_cid_in_ncid at its external value, an empty connection ID is refused.
#[test]
fn invalid_empty_new_connection_id_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_NEW_CONNECTION_ID frame)
        frag("", &[0x18]),
        // error code
        frag(
            "Unable to read new connection ID frame sequence number.",
            &[VAR_INT62_ONE_BYTE + 0x11],
        ),
        frag(
            "Unable to read new connection ID frame retire_prior_to.",
            &[VAR_INT62_ONE_BYTE + 0x0a],
        ),
        frag("Connection ID with zero length", &[0x00]),
        // connection ID length
        frag(
            "Can not read new connection ID frame reset token.",
            &[
                0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x5b, 0x5c, 0x5d,
                0x5e, 0x5f,
            ],
        ),
    ]);
    let (framer, _, ok) = process_fragments(&packet_ietf);
    assert!(!ok);
    assert_eq!(
        QuicErrorCode::QUIC_INVALID_NEW_CONNECTION_ID_DATA,
        framer.error()
    );
    assert_eq!(
        "Connection IDs in NEW_CONNECTION_ID cannot be empty.",
        framer.detailed_error()
    );
}

#[test]
fn new_token_frame() {
    let packet = packet_with(vec![
        // frame type (IETF_NEW_TOKEN frame)
        frag("", &[0x07]),
        // Length
        frag(
            "Unable to read new token length.",
            &[VAR_INT62_ONE_BYTE + 0x08],
        ),
        frag(
            "Unable to read new token data.",
            &[0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07],
        ),
    ]);
    let expected_token_value = [0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07];
    let (framer, visitor, ok) = process_fragments(&packet);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(0, visitor.stream_frames.len());
    assert_eq!(
        expected_token_value.as_slice(),
        visitor.new_token_frames[0].token.as_slice()
    );
    check_framing_boundaries(
        &packet,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_NEW_TOKEN,
    );
}

#[test]
fn ietf_stop_sending_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_STOP_SENDING frame)
        frag("", &[0x05]),
        // stream id
        frag(
            "Unable to read IETF_STOP_SENDING frame stream id/count.",
            &[VAR_INT62_FOUR_BYTES + 0x01, 0x02, 0x03, 0x04],
        ),
        frag(
            "Unable to read stop sending application error code.",
            &[VAR_INT62_FOUR_BYTES, 0x00, 0x76, 0x54],
        ),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    let frame = &visitor.stop_sending_frames[0];
    assert_eq!(STREAM_ID, frame.stream_id);
    assert_eq!(
        QuicRstStreamErrorCode::QUIC_STREAM_UNKNOWN_APPLICATION_ERROR_CODE,
        frame.error_code
    );
    assert_eq!(0x7654, frame.ietf_error_code);
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_STOP_SENDING_FRAME_DATA,
    );
}

#[test]
fn ietf_path_challenge_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_PATH_CHALLENGE)
        frag("", &[0x1a]),
        // data
        frag(
            "Can not read path challenge data.",
            &[0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07],
        ),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(
        [0, 1, 2, 3, 4, 5, 6, 7],
        visitor.path_challenge_frames[0].data_buffer
    );
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_PATH_CHALLENGE_DATA,
    );
}

#[test]
fn ietf_path_response_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_PATH_RESPONSE)
        frag("", &[0x1b]),
        // data
        frag(
            "Can not read path response data.",
            &[0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07],
        ),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(
        [0, 1, 2, 3, 4, 5, 6, 7],
        visitor.path_response_frames[0].data_buffer
    );
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_PATH_RESPONSE_DATA,
    );
}

/// `fragments` fail with `error` and `detailed_error`.
fn check_frame_type_error(fragments: &[Fragment], error: QuicErrorCode, detailed_error: &str) {
    let (framer, _, ok) = process_fragments(fragments);
    assert!(!ok);
    assert_eq!(error, framer.error());
    assert_eq!(detailed_error, framer.detailed_error());
}

/// An unknown frame type is illegal, whatever its encoding's length.
#[test]
fn ietf_frame_type_encoding_error_unknown_1_byte() {
    let packet = packet_with(vec![
        // frame type (unknown value, single-byte encoding)
        frag("", &[0x38]),
    ]);
    check_frame_type_error(
        &packet,
        QuicErrorCode::QUIC_INVALID_FRAME_DATA,
        "Illegal frame type.",
    );
}

#[test]
fn ietf_frame_type_encoding_error_unknown_2_bytes() {
    let packet = packet_with(vec![
        // frame type (unknown value, two-byte encoding)
        frag("", &[VAR_INT62_TWO_BYTES + 0x01, 0x38]),
    ]);
    check_frame_type_error(
        &packet,
        QuicErrorCode::QUIC_INVALID_FRAME_DATA,
        "Illegal frame type.",
    );
}

#[test]
fn ietf_frame_type_encoding_error_unknown_4_bytes() {
    let packet = packet_with(vec![
        // frame type (unknown value, four-byte encoding)
        frag("", &[VAR_INT62_FOUR_BYTES + 0x01, 0x00, 0x00, 0x38]),
    ]);
    check_frame_type_error(
        &packet,
        QuicErrorCode::QUIC_INVALID_FRAME_DATA,
        "Illegal frame type.",
    );
}

#[test]
fn ietf_frame_type_encoding_error_unknown_8_bytes() {
    let packet = packet_with(vec![
        // frame type (unknown value, eight-byte encoding)
        frag(
            "",
            &[
                VAR_INT62_EIGHT_BYTES + 0x01,
                0x00,
                0x00,
                0x01,
                0x02,
                0x34,
                0x56,
                0x38,
            ],
        ),
    ]);
    check_frame_type_error(
        &packet,
        QuicErrorCode::QUIC_INVALID_FRAME_DATA,
        "Illegal frame type.",
    );
}

/// A known frame type in more bytes than it needs is a protocol violation.
#[test]
fn ietf_frame_type_encoding_error_known_2_bytes() {
    let packet = packet_with(vec![
        // frame type (Blocked, two-byte encoding)
        frag("", &[VAR_INT62_TWO_BYTES, 0x08]),
    ]);
    check_frame_type_error(
        &packet,
        QuicErrorCode::IETF_QUIC_PROTOCOL_VIOLATION,
        "Frame type not minimally encoded.",
    );
}

#[test]
fn ietf_frame_type_encoding_error_known_4_bytes() {
    let packet = packet_with(vec![
        // frame type (Blocked, four-byte encoding)
        frag("", &[VAR_INT62_FOUR_BYTES, 0x00, 0x00, 0x08]),
    ]);
    check_frame_type_error(
        &packet,
        QuicErrorCode::IETF_QUIC_PROTOCOL_VIOLATION,
        "Frame type not minimally encoded.",
    );
}

#[test]
fn ietf_frame_type_encoding_error_known_8_bytes() {
    let packet = packet_with(vec![
        // frame type (Blocked, eight-byte encoding)
        frag(
            "",
            &[
                VAR_INT62_EIGHT_BYTES,
                0x00,
                0x00,
                0x00,
                0x00,
                0x00,
                0x00,
                0x08,
            ],
        ),
    ]);
    check_frame_type_error(
        &packet,
        QuicErrorCode::IETF_QUIC_PROTOCOL_VIOLATION,
        "Frame type not minimally encoded.",
    );
}

/// Each known frame type of quiche's list, 0x00 to 0x18 and the two DATAGRAM types, in two bytes.
#[test]
fn ietf_frame_type_encoding_error_known_2_bytes_all_types() {
    for frame_type in (0x00..=0x18).chain([0x20, 0x21]) {
        // frame type (two-byte encoding)
        let packet = packet_with(vec![frag("", &[VAR_INT62_TWO_BYTES, frame_type])]);
        check_frame_type_error(
            &packet,
            QuicErrorCode::IETF_QUIC_PROTOCOL_VIOLATION,
            "Frame type not minimally encoded.",
        );
    }
}

#[test]
fn retire_connection_id_frame() {
    let packet_ietf = packet_with(vec![
        // frame type (IETF_RETIRE_CONNECTION_ID frame)
        frag("", &[0x19]),
        // Sequence number
        frag(
            "Unable to read retire connection ID frame sequence number.",
            &[VAR_INT62_TWO_BYTES + 0x11, 0x22],
        ),
    ]);
    let (framer, visitor, ok) = process_fragments(&packet_ietf);
    assert!(ok);
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
    assert_eq!(0, visitor.stream_frames.len());
    assert_eq!(
        0x1122,
        visitor.retire_connection_id_frames[0].sequence_number
    );
    assert_eq!(0, visitor.ack_frames.len());
    check_framing_boundaries(
        &packet_ietf,
        Perspective::IS_SERVER,
        QuicErrorCode::QUIC_INVALID_RETIRE_CONNECTION_ID_DATA,
    );
}

#[test]
fn ack_frame_with_invalid_largest_observed() {
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_ACK frame)
        0x02,
        // Largest acked
        VAR_INT62_ONE_BYTE,
        // Zero delta time.
        VAR_INT62_ONE_BYTE,
        // Ack block count 0
        VAR_INT62_ONE_BYTE,
        // First ack block length
        VAR_INT62_ONE_BYTE,
    ];
    let (framer, _, ok) = process_whole_packet(&packet_ietf, Perspective::IS_SERVER);
    assert!(!ok);
    assert_eq!("Largest acked is 0.", framer.detailed_error());
}

#[test]
fn first_ack_block_just_under_flow() {
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_ACK frame)
        0x02,
        // Largest acked
        VAR_INT62_ONE_BYTE + 0x02,
        // Zero delta time.
        VAR_INT62_ONE_BYTE,
        // Ack block count 0
        VAR_INT62_ONE_BYTE,
        // First ack block length
        VAR_INT62_ONE_BYTE + 0x02,
    ];
    let (framer, _, ok) = process_whole_packet(&packet_ietf, Perspective::IS_SERVER);
    assert!(!ok);
    assert_eq!(
        "Underflow with first ack block length 3 largest acked is 2.",
        framer.detailed_error()
    );
}

#[test]
fn third_ack_block_just_underflow() {
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_ACK frame)
        0x02,
        // Largest acked
        VAR_INT62_ONE_BYTE + 0x0A,
        // Zero delta time.
        VAR_INT62_ONE_BYTE,
        // Ack block count 2
        VAR_INT62_ONE_BYTE + 0x02,
        // First ack block length
        VAR_INT62_ONE_BYTE + 0x01,
        // gap to next block length
        VAR_INT62_ONE_BYTE,
        // ack block length
        VAR_INT62_ONE_BYTE,
        // gap to next block length
        VAR_INT62_ONE_BYTE,
        // ack block length
        VAR_INT62_ONE_BYTE + 0x05,
    ];
    let (framer, _, ok) = process_whole_packet(&packet_ietf, Perspective::IS_SERVER);
    assert!(!ok);
    assert_eq!(
        "Underflow with ack block length 6 latest ack block end is 5.",
        framer.detailed_error()
    );
}

#[test]
fn test_extended_error_code_parser() {
    let missing = QuicErrorCode::QUIC_IETF_GQUIC_ERROR_MISSING;
    let mut frame = QuicConnectionCloseFrame::default();
    for (details, code, rest) in [
        (
            "this has no error code info in it",
            missing,
            "this has no error code info in it",
        ),
        (
            "1234this does not have the colon in it",
            missing,
            "1234this does not have the colon in it",
        ),
        (
            "1a234:this has a colon, but a malformed error number",
            missing,
            "1a234:this has a colon, but a malformed error number",
        ),
        ("1234:this is good", QuicErrorCode(1234), "this is good"),
        (
            "1234 :this is not good, space between last digit and colon",
            missing,
            "1234 :this is not good, space between last digit and colon",
        ),
        // All numbers and no colon is not good.
        ("123456789", missing, "123456789"),
        // A corner case.
        ("1234:", QuicErrorCode(1234), ""),
        // Another corner case.
        ("1234:5678", QuicErrorCode(1234), "5678"),
        ("12345 6789:", missing, "12345 6789:"),
        (
            ":no numbers, is not good",
            missing,
            ":no numbers, is not good",
        ),
        (
            "qwer:also no numbers, is not good",
            missing,
            "qwer:also no numbers, is not good",
        ),
        (
            " 1234:this is not good, space before first digit",
            missing,
            " 1234:this is not good, space before first digit",
        ),
        ("1234:", QuicErrorCode(1234), ""),
        ("12345678901:", missing, "12345678901:"),
    ] {
        frame.error_details = details.as_bytes().to_vec();
        maybe_extract_quic_error_code(&mut frame);
        assert_eq!(code, frame.quic_error_code, "{details}");
        assert_eq!(rest.as_bytes(), frame.error_details.as_slice(), "{details}");
    }
}

/// An ACK delay past what the peer's exponent can scale reads as infinite.
#[test]
fn overly_large_ack_delay() {
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_ACK frame)
        0x02,
        // largest acked
        VAR_INT62_FOUR_BYTES + 0x12, 0x34, 0x56, 0x78,
        // ack delay time.
        VAR_INT62_EIGHT_BYTES + 0x31, 0x00, 0x00, 0x00, 0xF3, 0xA0, 0x81, 0xE0,
        // Nr. of additional ack blocks
        VAR_INT62_ONE_BYTE,
        // first ack block length.
        VAR_INT62_FOUR_BYTES + 0x12, 0x34, 0x56, 0x77,
    ];
    let (_, visitor, _) = process_whole_packet(&packet_ietf, Perspective::IS_SERVER);
    assert_eq!(1, visitor.ack_frames.len());
    assert_eq!(
        QuicTimeDelta::infinite(),
        visitor.ack_frames[0].ack_delay_time
    );
}

/// An ACK frame in a 0-RTT packet is refused (RFC 9000 §12.4 Frames and Frame Types).
#[test]
fn error_when_unexpected_frame_type_encountered() {
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // public flags (long header with packet type ZERO_RTT_PROTECTED and
        // 4-byte packet number)
        0xD3,
        // version
        // QUIC_VERSION_BYTES for RFCv1, the version under test
        0x00, 0x00, 0x00, 0x01,
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length
        0x08,
        // source connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x11,
        // long header packet length
        0x05,
        // packet number
        0x12, 0x34, 0x56, 0x00,
        // unexpected ietf ack frame type in 0-RTT packet
        0x02,
    ];
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_ZERO_RTT);
    assert!(!t.process_packet(&packet));
    assert_eq!(
        QuicErrorCode::IETF_QUIC_PROTOCOL_VIOLATION,
        t.framer.error()
    );
    assert_eq!(
        "IETF frame type IETF_ACK is unexpected at encryption level ENCRYPTION_ZERO_RTT",
        t.framer.detailed_error()
    );
}

/// An ACK frame's ECN counts reach the visitor when the frame carries them, and their absence when not.
#[test]
fn report_ecn_counts_if_present() {
    for ecn_marks in [false, true] {
        let padding_frame = QuicPaddingFrame::new(TAG_SIZE);
        let mut ack_frame = init_ack_frame(5);
        ack_frame.ecn_counters = ecn_marks.then(|| QuicEcnCounts::new(100, 10000, 1000000));
        let ecn_counters = ack_frame.ecn_counters;
        let frames = [
            QuicFrame::Padding(padding_frame),
            QuicFrame::Ack(Box::new(ack_frame)),
        ];
        let mut t = frame_test(Perspective::IS_CLIENT);
        let raw_ack_packet =
            build_data_packet(&mut t.framer, &frames, None).expect("the frames are written");
        let encrypted = encrypt_initial_payload(&mut t.framer, &raw_ack_packet);

        // The ACK packet reads back as an ACK frame.
        t.framer.set_perspective_for_tests(Perspective::IS_SERVER);
        assert!(t.process_packet(&encrypted));
        assert_eq!(1, t.visitor.packet_count);
        assert_eq!(1, t.visitor.padding_frames.len());
        assert_eq!(1, t.visitor.ack_frames.len());
        assert_eq!(1, t.visitor.ack_frames[0].packets.num_intervals());
        assert_eq!(ecn_counters, t.visitor.ack_frames[0].ecn_counters);
        assert_eq!(1, t.visitor.complete_packets);
    }
}

/// Not a quiche case: an infinite ACK delay is sized as it is written, as the largest variable-length integer,
/// whatever this endpoint's exponent, and reads back infinite.
#[test]
fn ack_frame_infinite_delay_sized_as_written() {
    for exponent in [0, 1, 3, 20] {
        let ack_frame = init_ack_frame(5);
        assert!(ack_frame.ack_delay_time.is_infinite());
        let frames = [QuicFrame::Ack(Box::new(ack_frame))];
        let mut t = frame_test(Perspective::IS_SERVER);
        let framer = &mut t.framer;
        framer.set_local_ack_delay_exponent(exponent);
        framer.set_peer_ack_delay_exponent(exponent);
        let size = framer.get_serialized_frame_length(&frames[0], 100, true, true);
        // The type, largest acked, delay, range count and first range.
        assert_eq!(1 + 1 + 8 + 1 + 1, size, "exponent {exponent}");
        let data = build_unsized_data_packet_sized(
            framer,
            &build_header(),
            &frames,
            BUILD_HEADER_SIZE + size,
            None,
        )
        .expect("the ACK is written");
        assert_eq!(BUILD_HEADER_SIZE + size, data.length());

        assert!(t.process_packet(data.data()));
        assert!(t.visitor.ack_frames[0].ack_delay_time.is_infinite());
        assert_eq!(5, t.visitor.ack_frames[0].packets.num_packets_slow());
    }
}

#[test]
fn build_stream_frame_packet_with_version_flag() {
    let header = QuicPacketHeader {
        version_flag: true,
        long_packet_type: QuicLongHeaderType::ZERO_RTT_PROTECTED,
        length_length: QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_2,
        ..build_header()
    };
    let stream_frame = QuicStreamFrame::with_data(STREAM_ID, true, STREAM_OFFSET, b"hello world!");
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // type (long header with packet type ZERO_RTT_PROTECTED)
        0xD3,
        // version tag
        0x00, 0x00, 0x00, 0x01,
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length
        0x00,
        // length
        0x40, 0x1D,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (IETF_STREAM frame with fin and offset, no length)
        0x08 | 0x01 | 0x04,
        // stream id
        VAR_INT62_FOUR_BYTES + 0x01, 0x02, 0x03, 0x04,
        // offset
        VAR_INT62_EIGHT_BYTES + 0x3A, 0x98, 0xFE, 0xDC, 0x32, 0x10, 0x76, 0x54,
        // data
        b'h', b'e', b'l', b'l', b'o', b' ', b'w', b'o', b'r', b'l', b'd', b'!',
    ];
    let mut framer = test_framer();
    framer.set_perspective_for_tests(Perspective::IS_CLIENT);
    check_build_with_header(
        &mut framer,
        &header,
        &[QuicFrame::Stream(stream_frame)],
        &packet_ietf,
    );
}

#[test]
fn encrypt_packet() {
    let packet_number = QuicPacketNumber::new(PACKET_NUMBER);
    #[rustfmt::skip]
    let packet50: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // redundancy
        b'a', b'b', b'c', b'd',
        b'e', b'f', b'g', b'h',
        b'i', b'j', b'k', b'l',
        b'm', b'n', b'o', b'p',
        b'q', b'r', b's', b't',
    ];
    let raw = QuicPacket::new(
        &packet50[..],
        8,
        0,
        !INCLUDE_VERSION,
        QuicPacketNumberLength::PACKET_4BYTE_PACKET_NUMBER,
        QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0,
        0,
        QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0,
    );
    let (mut framer, record) = test_framer_and_encrypter();
    let mut buffer = vec![0u8; MAX_OUTGOING_PACKET_SIZE as usize];
    let encrypted_length = framer.encrypt_payload(
        EncryptionLevel::ENCRYPTION_INITIAL,
        packet_number,
        &raw,
        &mut buffer,
    );

    assert_ne!(0, encrypted_length);
    check_encryption(&framer, &record.borrow(), packet_number, &raw);
}

/// Regression test for b/158014497.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "packet is shorter than associated data length")]
fn encrypt_empty_packet() {
    let packet = empty_packet_with_long_header();
    let mut buffer = vec![0u8; MAX_OUTGOING_PACKET_SIZE as usize];
    test_framer().encrypt_payload(
        EncryptionLevel::ENCRYPTION_INITIAL,
        QuicPacketNumber::new(PACKET_NUMBER),
        &packet,
        &mut buffer,
    );
}

/// Regression test for b/158014497, the QUIC_BUG's release arm: the error and no packet.
#[test]
#[cfg(not(debug_assertions))]
fn encrypt_empty_packet() {
    let packet = empty_packet_with_long_header();
    let mut buffer = vec![0u8; MAX_OUTGOING_PACKET_SIZE as usize];
    let mut framer = test_framer();
    let encrypted_length = framer.encrypt_payload(
        EncryptionLevel::ENCRYPTION_INITIAL,
        QuicPacketNumber::new(PACKET_NUMBER),
        &packet,
        &mut buffer,
    );
    assert_eq!(0, encrypted_length);
    assert_eq!(QuicErrorCode::QUIC_ENCRYPTION_FAILURE, framer.error());
}

/// EncryptEmptyPacket's packet: no bytes, though its long header takes some. quiche's also includes a
/// diversification nonce, which this port does not carry.
fn empty_packet_with_long_header() -> QuicPacket<'static> {
    QuicPacket::new(
        Vec::new(),
        8,
        0,
        /*includes_version=*/ true,
        QuicPacketNumberLength::PACKET_1BYTE_PACKET_NUMBER,
        QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0,
        /*retry_token_length=*/ 0,
        QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0,
    )
}

#[test]
fn encrypt_packet_with_version_flag() {
    let packet_number = QuicPacketNumber::new(PACKET_NUMBER);
    #[rustfmt::skip]
    let packet50: Vec<u8> = vec![
        // type (long header with packet type ZERO_RTT_PROTECTED)
        0xD3,
        // version tag
        b'Q', b'.', b'1', b'0',
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length
        0x00,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // redundancy
        b'a', b'b', b'c', b'd',
        b'e', b'f', b'g', b'h',
        b'i', b'j', b'k', b'l',
        b'm', b'n', b'o', b'p',
        b'q', b'r', b's', b't',
    ];
    let raw = QuicPacket::new(
        &packet50[..],
        8,
        0,
        INCLUDE_VERSION,
        QuicPacketNumberLength::PACKET_4BYTE_PACKET_NUMBER,
        QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0,
        0,
        QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0,
    );
    let (mut framer, record) = test_framer_and_encrypter();
    framer.set_perspective_for_tests(Perspective::IS_CLIENT);
    let mut buffer = vec![0u8; MAX_OUTGOING_PACKET_SIZE as usize];
    let encrypted_length = framer.encrypt_payload(
        EncryptionLevel::ENCRYPTION_INITIAL,
        packet_number,
        &raw,
        &mut buffer,
    );

    assert_ne!(0, encrypted_length);
    check_encryption(&framer, &record.borrow(), packet_number, &raw);
}

#[test]
fn build_packet_with_spin_bit() {
    let mut framer = test_framer();
    framer.set_perspective_for_tests(Perspective::IS_CLIENT);
    let header = QuicPacketHeader {
        packet_number_length: QuicPacketNumberLength::PACKET_1BYTE_PACKET_NUMBER,
        spin_bit: true,
        ..build_header()
    };
    let frames = [QuicFrame::Ping(QuicPingFrame::default())];
    let data = build_unsized_data_packet(&mut framer, &header, &frames, None)
        .expect("the packet is built");
    assert_ne!(0, data.data()[0] & FLAGS_SPIN_BIT);
}

/// The port's own: header protection masks a short header's low 5 bits and a long header's low 4 bits of the first
/// byte, and the packet number the header last written carried, and nothing else (RFC 9001 §5.4.1 Header
/// Protection Application).
#[test]
fn header_protection_masks_first_byte_and_packet_number() {
    let frames = [
        QuicFrame::Ping(QuicPingFrame::default()),
        QuicFrame::Padding(QuicPaddingFrame::new(40)),
    ];
    let short_header = build_header();
    let long_header = QuicPacketHeader {
        version_flag: true,
        long_packet_type: QuicLongHeaderType::HANDSHAKE,
        packet_number_length: QuicPacketNumberLength::PACKET_2BYTE_PACKET_NUMBER,
        length_length: QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_2,
        ..build_header()
    };
    for (header, first_byte_bits, header_size) in [
        (short_header, 0x1f, BUILD_HEADER_SIZE),
        (long_header, 0x0f, 1 + 4 + 1 + 8 + 1 + 2 + 2),
    ] {
        let mut framer = test_framer();
        framer.set_perspective_for_tests(Perspective::IS_CLIENT);
        framer.set_encrypter(
            EncryptionLevel::ENCRYPTION_INITIAL,
            Box::new(TestEncrypter {
                mask_byte: 0xff,
                ..TestEncrypter::default()
            }),
        );
        let packet = build_unsized_data_packet(&mut framer, &header, &frames, None)
            .expect("the packet is built");
        assert_eq!(
            header_size,
            packet.associated_data_length(framer.transport_version())
        );
        let mut buffer = vec![0u8; MAX_OUTGOING_PACKET_SIZE as usize];
        let length = framer.encrypt_payload(
            EncryptionLevel::ENCRYPTION_INITIAL,
            QuicPacketNumber::new(PACKET_NUMBER),
            &packet,
            &mut buffer,
        );
        assert_eq!(packet.length(), length);
        let packet_number_length = header.packet_number_length as usize;
        let mut expected = packet.data().to_vec();
        expected[0] ^= first_byte_bits;
        for byte in &mut expected[header_size - packet_number_length..header_size] {
            *byte ^= 0xff;
        }
        assert_eq!(hex(&expected), hex(&buffer[..length]));
    }
}

#[test]
fn empty_packet() {
    let mut t = QuicFramerTest::new();
    assert!(!t.process_packet(&[]));
    assert_eq!(QuicErrorCode::QUIC_INVALID_PACKET_HEADER, t.framer.error());
}

#[test]
fn large_packet() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_FORWARD_SECURE);
    let mut packet = vec![0u8; MAX_INCOMING_PACKET_SIZE as usize + 1];
    #[rustfmt::skip]
    let header: [u8; 13] = [
        // type (short header 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x78, 0x56, 0x34, 0x12,
    ];
    let header_size = get_packet_header_size_with_lengths(
        t.framer.transport_version(),
        8,
        0,
        !INCLUDE_VERSION,
        QuicPacketNumberLength::PACKET_4BYTE_PACKET_NUMBER,
        QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0,
        0,
        QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0,
    );
    packet[..header_size].copy_from_slice(&header);

    assert!(!t.process_packet(&packet));
    // The header was read, so an error can be sent.
    assert_eq!(
        framer_test_connection_id(),
        t.header().destination_connection_id
    );
    assert_eq!(QuicErrorCode::QUIC_PACKET_TOO_LARGE, t.framer.error());
    assert_eq!("Packet too large.", t.framer.detailed_error());
    // The packet was not visited.
    assert_eq!(0, t.visitor.packet_count);
}

#[test]
fn parse_public_header() {
    #[rustfmt::skip]
    let packet49: Vec<u8> = vec![
        // public flags (long header with packet type HANDSHAKE and
        // 4-byte packet number)
        0xE3,
        // version
        0x00, 0x00, 0x00, 0x01,
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length
        0x00,
        // long header packet length
        0x05,
        // packet number
        0x12, 0x34, 0x56, 0x78,
        // padding frame
        0x00,
    ];
    let framer = test_framer();
    let mut reader = QuicDataReader::new(&packet49);
    let parsed = quic_framer::parse_public_header(&mut reader, QUIC_DEFAULT_CONNECTION_ID_LENGTH)
        .expect("the header parses");
    assert_eq!(packet49[0], parsed.first_byte);
    assert!(parsed.version_present);
    assert!(parsed.has_length_prefix);
    assert_eq!(
        create_quic_version_label(framer.version()),
        parsed.version_label
    );
    assert_eq!(framer.version(), parsed.parsed_version);
    assert_eq!(
        framer_test_connection_id().to_string_view(),
        parsed.destination_connection_id
    );
    assert!(parsed.source_connection_id.is_empty());
    assert_eq!(
        QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0,
        parsed.retry_token_length_length
    );
    assert!(parsed.retry_token.is_empty());
    assert_eq!(
        PacketHeaderFormat::IETF_QUIC_LONG_HEADER_PACKET,
        parsed.format
    );
    assert_eq!(QuicLongHeaderType::HANDSHAKE, parsed.long_packet_type);
}

#[test]
fn parse_public_header_prox_bad_source_connection_id_length() {
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // public flags (long header with packet type HANDSHAKE and
        // 4-byte packet number)
        0xE3,
        // version
        b'P', b'R', b'O', b'X',
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length (bogus)
        0xEE,
        // long header packet length
        0x05,
        // packet number
        0x12, 0x34, 0x56, 0x78,
        // padding frame
        0x00,
    ];
    let mut reader = QuicDataReader::new(&packet);
    let parsed = quic_framer::parse_public_header(&mut reader, QUIC_DEFAULT_CONNECTION_ID_LENGTH)
        .expect("the header parses");
    assert_eq!(packet[0], parsed.first_byte);
    assert!(parsed.version_present);
    assert!(parsed.has_length_prefix);
    // "PROX"
    assert_eq!(0x50524F58, parsed.version_label);
    assert_eq!(unsupported_quic_version(), parsed.parsed_version);
    assert_eq!(
        framer_test_connection_id().to_string_view(),
        parsed.destination_connection_id
    );
    assert!(parsed.source_connection_id.is_empty());
    assert_eq!(
        QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0,
        parsed.retry_token_length_length
    );
    assert!(parsed.retry_token.is_empty());
    assert_eq!(
        PacketHeaderFormat::IETF_QUIC_LONG_HEADER_PACKET,
        parsed.format
    );
}

#[test]
fn client_connection_id_from_short_header_to_client() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_FORWARD_SECURE);
    t.framer.set_perspective_for_tests(Perspective::IS_CLIENT);
    t.framer
        .set_expected_client_connection_id_length(QUIC_DEFAULT_CONNECTION_ID_LENGTH);
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x13, 0x37, 0x42, 0x33,
        // padding frame
        0x00,
    ];
    assert!(t.process_packet(&packet));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert_eq!("", t.framer.detailed_error());
    assert_eq!(
        framer_test_connection_id(),
        t.header().destination_connection_id
    );
}

/// A short header from client to server omits the client connection ID.
#[test]
fn client_connection_id_from_short_header_to_server() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_FORWARD_SECURE);
    t.framer.set_perspective_for_tests(Perspective::IS_SERVER);
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x13, 0x37, 0x42, 0x33,
        // padding frame
        0x00,
    ];
    assert!(t.process_packet(&packet));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert_eq!("", t.framer.detailed_error());
    assert_eq!(
        framer_test_connection_id(),
        t.header().destination_connection_id
    );
}

#[test]
fn packet_header_with_0_byte_connection_id() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_FORWARD_SECURE);
    t.framer.set_perspective_for_tests(Perspective::IS_CLIENT);
    let packet_hp = vec![
        // type (short header, 4 byte packet number)
        frag("Unable to read first byte.", &[0x43]),
        // connection_id
        // packet number
        frag("", &[0x12, 0x34, 0x56, 0x78]),
    ];
    assert!(!t.process_packet(&assemble(&packet_hp)));
    assert_eq!(QuicErrorCode::QUIC_MISSING_PAYLOAD, t.framer.error());
    assert!(!t.header().version_flag);
    assert_eq!(
        QuicPacketNumber::new(PACKET_NUMBER),
        t.header().packet_number
    );

    t.check_framing_boundaries(&packet_hp, QuicErrorCode::QUIC_INVALID_PACKET_HEADER);
}

#[test]
fn packet_header_with_version_flag() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_ZERO_RTT);
    let packet49 = vec![
        // type (long header with packet type ZERO_RTT_PROTECTED and 4 bytes
        // packet number)
        frag("Unable to read first byte.", &[0xD3]),
        // version tag
        frag(
            "Unable to read protocol version.",
            &[0x00, 0x00, 0x00, 0x01],
        ),
        // destination connection ID length
        frag("Unable to read destination connection ID.", &[0x08]),
        // destination connection ID
        frag(
            "Unable to read destination connection ID.",
            &[0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10],
        ),
        // source connection ID length
        frag("Unable to read source connection ID.", &[0x00]),
        // long header packet length
        frag("Unable to read long header payload length.", &[0x04]),
        // packet number
        frag(
            "Long header payload length longer than packet.",
            &[0x12, 0x34, 0x56, 0x78],
        ),
    ];
    assert!(!t.process_packet(&assemble(&packet49)));
    assert_eq!(QuicErrorCode::QUIC_MISSING_PAYLOAD, t.framer.error());
    assert_eq!(
        framer_test_connection_id(),
        t.header().destination_connection_id
    );
    assert!(t.header().version_flag);
    assert_eq!(ParsedQuicVersion::rfc_v1(), t.header().version);
    assert_eq!(
        QuicPacketNumber::new(PACKET_NUMBER),
        t.header().packet_number
    );

    t.check_framing_boundaries(&packet49, QuicErrorCode::QUIC_INVALID_PACKET_HEADER);
}

#[test]
fn packet_header_with_4_byte_packet_number() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_FORWARD_SECURE);
    t.framer
        .set_largest_packet_number_for_tests(QuicPacketNumber::new(PACKET_NUMBER - 2));
    let packet_hp = vec![
        // type (short header, 4 byte packet number)
        frag("Unable to read first byte.", &[0x43]),
        // connection_id
        frag(
            "Unable to read destination connection ID.",
            &[0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10],
        ),
        // packet number
        frag("", &[0x12, 0x34, 0x56, 0x78]),
    ];
    assert!(!t.process_packet(&assemble(&packet_hp)));
    assert_eq!(QuicErrorCode::QUIC_MISSING_PAYLOAD, t.framer.error());
    assert_eq!(
        framer_test_connection_id(),
        t.header().destination_connection_id
    );
    assert!(!t.header().version_flag);
    assert_eq!(
        QuicPacketNumber::new(PACKET_NUMBER),
        t.header().packet_number
    );

    t.check_framing_boundaries(&packet_hp, QuicErrorCode::QUIC_INVALID_PACKET_HEADER);
}

#[test]
fn packet_header_with_2_byte_packet_number() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_FORWARD_SECURE);
    t.framer
        .set_largest_packet_number_for_tests(QuicPacketNumber::new(PACKET_NUMBER - 2));
    let packet_hp = vec![
        // type (short header, 2 byte packet number)
        frag("Unable to read first byte.", &[0x41]),
        // connection_id
        frag(
            "Unable to read destination connection ID.",
            &[0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10],
        ),
        // packet number
        frag("", &[0x56, 0x78]),
        // padding
        frag("", &[0x00, 0x00]),
    ];
    assert!(t.process_packet(&assemble(&packet_hp)));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert_eq!(
        framer_test_connection_id(),
        t.header().destination_connection_id
    );
    assert!(!t.header().version_flag);
    assert_eq!(
        QuicPacketNumberLength::PACKET_2BYTE_PACKET_NUMBER,
        t.header().packet_number_length
    );
    assert_eq!(
        QuicPacketNumber::new(PACKET_NUMBER),
        t.header().packet_number
    );

    t.check_framing_boundaries(&packet_hp, QuicErrorCode::QUIC_INVALID_PACKET_HEADER);
}

#[test]
fn packet_header_with_1_byte_packet_number() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_FORWARD_SECURE);
    t.framer
        .set_largest_packet_number_for_tests(QuicPacketNumber::new(PACKET_NUMBER - 2));
    let packet_hp = vec![
        // type (8 byte connection_id and 1 byte packet number)
        frag("Unable to read first byte.", &[0x40]),
        // connection_id
        frag(
            "Unable to read destination connection ID.",
            &[0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10],
        ),
        // packet number
        frag("", &[0x78]),
        // padding
        frag("", &[0x00, 0x00, 0x00]),
    ];
    assert!(t.process_packet(&assemble(&packet_hp)));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert_eq!(
        framer_test_connection_id(),
        t.header().destination_connection_id
    );
    assert!(!t.header().version_flag);
    assert_eq!(
        QuicPacketNumberLength::PACKET_1BYTE_PACKET_NUMBER,
        t.header().packet_number_length
    );
    assert_eq!(
        QuicPacketNumber::new(PACKET_NUMBER),
        t.header().packet_number
    );

    t.check_framing_boundaries(&packet_hp, QuicErrorCode::QUIC_INVALID_PACKET_HEADER);
}

/// A packet from the past leaves later packet numbers decoded from the largest received.
#[test]
fn packet_number_decreases_then_increases() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_FORWARD_SECURE);
    let mut header = QuicPacketHeader {
        destination_connection_id: framer_test_connection_id(),
        version_flag: false,
        packet_number: QuicPacketNumber::new(PACKET_NUMBER - 2),
        ..QuicPacketHeader::default()
    };
    let frames = [QuicFrame::Padding(QuicPaddingFrame::default())];
    for (packet_number, packet_number_length) in [
        (
            PACKET_NUMBER - 2,
            QuicPacketNumberLength::PACKET_4BYTE_PACKET_NUMBER,
        ),
        // A 1-byte packet number.
        (
            PACKET_NUMBER,
            QuicPacketNumberLength::PACKET_1BYTE_PACKET_NUMBER,
        ),
        // A 2-byte packet number 256 packets ago.
        (
            PACKET_NUMBER - 256,
            QuicPacketNumberLength::PACKET_2BYTE_PACKET_NUMBER,
        ),
        // Another 1-byte packet number.
        (
            PACKET_NUMBER - 1,
            QuicPacketNumberLength::PACKET_1BYTE_PACKET_NUMBER,
        ),
    ] {
        header.packet_number = QuicPacketNumber::new(packet_number);
        header.packet_number_length = packet_number_length;
        t.framer.set_perspective_for_tests(Perspective::IS_CLIENT);
        let data = build_unsized_data_packet(&mut t.framer, &header, &frames, None)
            .expect("the packet is built");
        t.framer.set_perspective_for_tests(Perspective::IS_SERVER);
        assert!(t.process_packet(data.data()));
        assert_eq!(
            framer_test_connection_id(),
            t.header().destination_connection_id
        );
        assert_eq!(packet_number_length, t.header().packet_number_length);
        assert_eq!(
            QuicPacketNumber::new(packet_number),
            t.header().packet_number
        );
    }
}

/// A Long header of RFCv2 reaches a server framer at RFCv1, which asks its visitor.
#[test]
fn large_public_flag_with_mismatched_versions() {
    const PAYLOAD_SIZE: usize = 5;
    const AAD_SIZE: usize = 20;
    let mut t = QuicFramerTest::new();
    #[rustfmt::skip]
    let mut packetv2: Vec<u8> = vec![
        // type (long header, ZERO_RTT_PROTECTED, 4-byte packet number)
        0xE3,
        // version tag = QUICv2
        0x6b, 0x33, 0x43, 0xcf,
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length
        0x00,
        // packet length
        (PAYLOAD_SIZE + 20) as u8,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (padding frame)
        0x00,
        0x00, 0x00, 0x00, 0x00,
    ];
    packetv2.resize(100, 0);
    t.framer.set_encrypter(
        EncryptionLevel::ENCRYPTION_ZERO_RTT,
        Box::new(TaggingEncrypter::new(0x70)),
    );
    t.framer.install_decrypter(
        EncryptionLevel::ENCRYPTION_ZERO_RTT,
        Box::new(TaggingDecrypter::new()),
    );
    let final_size = t.framer.encrypt_in_place(
        EncryptionLevel::ENCRYPTION_ZERO_RTT,
        QuicPacketNumber::new(0x12345678),
        AAD_SIZE,
        PAYLOAD_SIZE + AAD_SIZE,
        &mut packetv2,
    );
    assert!(t.process_packet(&packetv2[..final_size]));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert!(t.visitor.header.is_some());
    assert_eq!(0, t.visitor.frame_count);
    assert_eq!(1, t.visitor.version_mismatch);
}

#[test]
fn stream_frame_with_version() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_ZERO_RTT);
    let packet_ietf = vec![
        // public flags (long header with packet type ZERO_RTT_PROTECTED and
        // 4-byte packet number)
        frag("", &[0xD3]),
        // version tag
        frag("", &[0x00, 0x00, 0x00, 0x01]),
        // destination connection ID length
        frag("", &[0x08]),
        // destination connection ID
        frag("", &[0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10]),
        // source connection ID length
        frag("", &[0x00]),
        // long header packet length
        frag("", &[0x1E]),
        // packet number
        frag("", &[0x12, 0x34, 0x56, 0x78]),
        // frame type (IETF_STREAM frame with FIN, LEN, and OFFSET bits set)
        frag("", &[0x08 | 0x01 | 0x02 | 0x04]),
        // stream id
        frag(
            "Long header payload length longer than packet.",
            &[VAR_INT62_FOUR_BYTES, 0x02, 0x03, 0x04],
        ),
        // offset
        frag(
            "Long header payload length longer than packet.",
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
        // data length
        frag(
            "Long header payload length longer than packet.",
            &[VAR_INT62_ONE_BYTE + 0x0c],
        ),
        // data
        frag(
            "Long header payload length longer than packet.",
            b"hello world!",
        ),
    ];
    let encrypted = assemble(&packet_ietf);
    assert!(t.process_packet(&encrypted));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    t.check_decryption_with_lengths(
        &encrypted,
        INCLUDE_VERSION,
        8,
        0,
        QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0,
        0,
        QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_1,
    );
    assert_eq!(1, t.visitor.stream_frames.len());
    assert_eq!(0, t.visitor.ack_frames.len());
    let (frame, data) = &t.visitor.stream_frames[0];
    // The stream ID is STREAM_ID's last 3 bytes.
    assert_eq!(0x00FFFFFF & STREAM_ID, frame.stream_id);
    assert!(frame.fin);
    assert_eq!(STREAM_OFFSET, frame.offset);
    assert_eq!(b"hello world!", data.as_slice());

    t.check_framing_boundaries(&packet_ietf, QuicErrorCode::QUIC_INVALID_PACKET_HEADER);
}

#[test]
fn reject_packet() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_FORWARD_SECURE);
    t.visitor.reject_packet = true;
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short header, 4 byte packet number)
        0x43,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (STREAM Frame with FIN, LEN, and OFFSET bits set)
        0x10 | 0x01 | 0x02 | 0x04,
        // stream id
        VAR_INT62_FOUR_BYTES + 0x01, 0x02, 0x03, 0x04,
        // offset
        VAR_INT62_EIGHT_BYTES + 0x3A, 0x98, 0xFE, 0xDC,
        0x32, 0x10, 0x76, 0x54,
        // data length
        VAR_INT62_ONE_BYTE + 0x0c,
        // data
        b'h', b'e', b'l', b'l',
        b'o', b' ', b'w', b'o',
        b'r', b'l', b'd', b'!',
    ];
    assert!(t.process_packet(&packet));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    t.check_decryption(&packet, !INCLUDE_VERSION, 8, 0);
    assert_eq!(0, t.visitor.stream_frames.len());
    assert_eq!(0, t.visitor.ack_frames.len());
}

#[test]
fn reject_public_header() {
    let mut t = QuicFramerTest::new();
    t.visitor.reject_public_header = true;
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short header, 1 byte packet number)
        0x40,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x01,
    ];
    assert!(t.process_packet(&packet));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert!(!t.header().packet_number.is_initialized());
}

/// quiche installs a NullDecrypter at the Initial level, which a short header packet does not reach; the fixture's
/// TestDecrypter stays there in its place.
#[test]
fn ietf_stateless_reset_packet() {
    let mut t = QuicFramerTest::new();
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short packet, 1 byte packet number)
        0x50,
        // Random bytes
        0x01, 0x11, 0x02, 0x22, 0x03, 0x33, 0x04, 0x44,
        0x01, 0x11, 0x02, 0x22, 0x03, 0x33, 0x04, 0x44,
        0x01, 0x11, 0x02, 0x22, 0x03, 0x33, 0x04, 0x44,
        0x01, 0x11, 0x02, 0x22, 0x03, 0x33, 0x04, 0x44,
        // stateless reset token
        0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57,
        0x58, 0x59, 0x5a, 0x5b, 0x5c, 0x5d, 0x5e, 0x5f,
    ];
    t.framer.set_perspective_for_tests(Perspective::IS_CLIENT);
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_ZERO_RTT);
    // No 1-RTT decrypter: the packet does not decrypt.
    assert!(t.process_packet(&packet));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
}

/// As ietf_stateless_reset_packet, the NullDecrypter left out.
#[test]
fn ietf_stateless_reset_packet_invalid_stateless_reset_token() {
    let mut t = QuicFramerTest::new();
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short packet, 1 byte packet number)
        0x50,
        // Random bytes
        0x01, 0x11, 0x02, 0x22, 0x03, 0x33, 0x04, 0x44,
        0x01, 0x11, 0x02, 0x22, 0x03, 0x33, 0x04, 0x44,
        0x01, 0x11, 0x02, 0x22, 0x03, 0x33, 0x04, 0x44,
        0x01, 0x11, 0x02, 0x22, 0x03, 0x33, 0x04, 0x44,
        // stateless reset token
        0xB6, 0x69, 0x0F, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    t.framer.set_perspective_for_tests(Perspective::IS_CLIENT);
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_ZERO_RTT);
    assert!(!t.process_packet(&packet));
    assert_eq!(QuicErrorCode::QUIC_DECRYPTION_FAILURE, t.framer.error());
}

/// Not in quiche, whose QUIC_BUG_IF fires on it: as ietf_stateless_reset_packet, the packet longer than
/// MAX_INCOMING_PACKET_SIZE, which RFC 9000 §10.3 Stateless Reset lets a peer send.
#[test]
fn ietf_stateless_reset_packet_larger_than_max_incoming_packet_size() {
    let mut t = QuicFramerTest::new();
    let mut packet = vec![0x50];
    packet.resize(
        MAX_INCOMING_PACKET_SIZE as usize + 1 - TEST_STATELESS_RESET_TOKEN.len(),
        0x11,
    );
    packet.extend_from_slice(&TEST_STATELESS_RESET_TOKEN);
    t.framer.set_perspective_for_tests(Perspective::IS_CLIENT);
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_ZERO_RTT);
    assert!(t.process_packet(&packet));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
}

#[test]
fn version_negotiation_packet_client() {
    let mut t = QuicFramerTest::new();
    let mut packet49 = vec![
        // type (long header)
        frag("", &[0x8F]),
        // version tag
        frag("", &[0x00, 0x00, 0x00, 0x00]),
        frag("", &[0x08]),
        // connection_id
        frag("", &[0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10]),
        frag("", &[0x00]),
        // Supported versions
        frag(
            "Unable to read supported version in negotiation.",
            &[0x00, 0x00, 0x00, 0x01, b'Q', b'2', b'.', b'0'],
        ),
    ];
    t.framer.set_perspective_for_tests(Perspective::IS_CLIENT);
    assert!(t.process_packet(&assemble(&packet49)));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    let versions = &t
        .visitor
        .version_negotiation_packet
        .as_ref()
        .expect("a Version Negotiation packet was read")
        .versions;
    assert_eq!(1, versions.len());
    assert_eq!(ParsedQuicVersion::rfc_v1(), versions[0]);

    // Without the last version, every cut of the packet is invalid.
    let last = &mut packet49.last_mut().expect("a fragment").fragment;
    last.truncate(last.len() - 4);
    t.check_framing_boundaries(
        &packet49,
        QuicErrorCode::QUIC_INVALID_VERSION_NEGOTIATION_PACKET,
    );
}

#[test]
fn version_negotiation_packet_server() {
    let mut t = QuicFramerTest::new();
    t.framer.set_perspective_for_tests(Perspective::IS_SERVER);
    #[rustfmt::skip]
    let packet2: Vec<u8> = vec![
        // public flags (long header with all ignored bits set)
        0xFF,
        // version
        0x00, 0x00, 0x00, 0x00,
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x11,
        // source connection ID length
        0x00,
        // supported versions
        0x00, 0x00, 0x00, 0x01,
        b'Q', b'2', b'.', b'0',
    ];
    assert!(!t.process_packet(&packet2));
    assert_eq!(
        QuicErrorCode::QUIC_INVALID_VERSION_NEGOTIATION_PACKET,
        t.framer.error()
    );
    assert_eq!(
        "Server received version negotiation packet.",
        t.framer.detailed_error()
    );
    assert!(t.visitor.version_negotiation_packet.is_none());
}

#[test]
fn parse_ietf_retry_packet() {
    let mut t = QuicFramerTest::new();
    // Only a server sends a Retry packet.
    t.framer.set_perspective_for_tests(Perspective::IS_CLIENT);
    #[rustfmt::skip]
    let packet_with_tag: Vec<u8> = vec![
        // public flags (long header with packet type RETRY)
        0xF0,
        // version
        0x00, 0x00, 0x00, 0x01,
        // destination connection ID length
        0x00,
        // source connection ID length
        0x08,
        // source connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x11,
        // retry token
        b'H', b'e', b'l', b'l', b'o', b' ', b't', b'h', b'i', b's',
        b' ', b'i', b's', b' ', b'R', b'E', b'T', b'R', b'Y', b'!',
        // retry token integrity tag
        0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07,
        0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f,
    ];
    assert!(t.process_packet(&packet_with_tag));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert!(t.visitor.header.is_some());
    assert!(t.visitor.on_retry_packet_called);
    let expected_integrity_tag: [u8; 16] = [
        0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e,
        0x0f,
    ];
    assert_eq!(
        hex(&expected_integrity_tag),
        hex(t.visitor.retry_token_integrity_tag.as_deref().unwrap()),
        "retry integrity tag"
    );
    assert_eq!(
        hex(&packet_with_tag[..35]),
        hex(t.visitor.retry_without_tag.as_deref().unwrap()),
        "retry without tag"
    );
    assert_eq!(
        Some(framer_test_connection_id_plus_one()),
        t.visitor.retry_new_connection_id
    );
    assert_eq!(
        Some(b"Hello this is RETRY!".as_slice()),
        t.visitor.retry_token.as_deref()
    );

    // A server drops a Retry packet without acting on it.
    t.framer.set_perspective_for_tests(Perspective::IS_SERVER);
    t.visitor.retry_original_connection_id = None;
    t.visitor.retry_new_connection_id = None;
    t.visitor.retry_token = None;
    t.visitor.retry_token_integrity_tag = None;
    t.visitor.retry_without_tag = None;
    t.visitor.on_retry_packet_called = false;
    assert!(!t.process_packet(&packet_with_tag));
    assert_eq!(QuicErrorCode::QUIC_INVALID_PACKET_HEADER, t.framer.error());
    assert_eq!(
        "Client-initiated RETRY is invalid.",
        t.framer.detailed_error()
    );
    assert!(!t.visitor.on_retry_packet_called);
    assert!(t.visitor.retry_new_connection_id.is_none());
    assert!(t.visitor.retry_token.is_none());
    assert!(t.visitor.retry_token_integrity_tag.is_none());
    assert!(t.visitor.retry_without_tag.is_none());
}

#[test]
fn client_receives_wrong_version() {
    let mut t = QuicFramerTest::new();
    t.framer.set_perspective_for_tests(Perspective::IS_CLIENT);
    #[rustfmt::skip]
    let packetv2: Vec<u8> = vec![
        // type (long header, ZERO_RTT_PROTECTED, 4-byte packet number)
        0xE3,
        // version tag = QUICv2
        0x6b, 0x33, 0x43, 0xcf,
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length
        0x00,
        // packet length
        0x09, // packet_number + payload = 9
        // packet number
        0x12, 0x34, 0x56, 0x78,

        // frame type (padding frame)
        0x00,
        0x00, 0x00, 0x00, 0x00,
    ];
    assert!(!t.process_packet(&packetv2));
    assert_eq!(QuicErrorCode::QUIC_PACKET_WRONG_VERSION, t.framer.error());
    assert_eq!(
        "Client received unexpected version.",
        t.framer.detailed_error()
    );
}

#[test]
fn client_receives_unknown_version() {
    let mut t = QuicFramerTest::new();
    t.framer.set_perspective_for_tests(Perspective::IS_CLIENT);
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // public flags (long header with packet type INITIAL)
        0xC3,
        // version that is different from the framer's version
        b'Q', b'0', b'4', b'3',
        // connection ID lengths
        0x05,
        // source connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x01,
        // padding frame
        0x00,
    ];
    assert!(!t.process_packet(&packet));
    assert_eq!(QuicErrorCode::QUIC_PACKET_WRONG_VERSION, t.framer.error());
    assert_eq!(
        "Client received unexpected version.",
        t.framer.detailed_error()
    );
}

#[test]
fn packet_header_with_variable_length_connection_id() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_FORWARD_SECURE);
    let connection_id =
        QuicConnectionId::new(&[0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10, 0x42]);
    t.framer
        .set_largest_packet_number_for_tests(QuicPacketNumber::new(PACKET_NUMBER - 2));
    t.framer
        .set_expected_server_connection_id_length_for_tests(connection_id.length());
    let packet_with_padding = vec![
        // type (8 byte connection_id and 1 byte packet number)
        frag("Unable to read first byte.", &[0x40]),
        // connection_id
        frag(
            "Unable to read destination connection ID.",
            &[0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10, 0x42],
        ),
        // packet number
        frag("", &[0x78]),
        // padding
        frag("", &[0x00, 0x00, 0x00]),
    ];
    assert!(t.process_packet(&assemble(&packet_with_padding)));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert_eq!(connection_id, t.header().destination_connection_id);
    assert!(!t.header().version_flag);
    assert_eq!(
        QuicPacketNumberLength::PACKET_1BYTE_PACKET_NUMBER,
        t.header().packet_number_length
    );
    assert_eq!(
        QuicPacketNumber::new(PACKET_NUMBER),
        t.header().packet_number
    );

    t.check_framing_boundaries(
        &packet_with_padding,
        QuicErrorCode::QUIC_INVALID_PACKET_HEADER,
    );
}

#[test]
fn client_connection_id_from_long_header_to_client() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_HANDSHAKE);
    t.framer.set_perspective_for_tests(Perspective::IS_CLIENT);
    #[rustfmt::skip]
    let packet49: Vec<u8> = vec![
        // public flags (long header with packet type HANDSHAKE and
        // 4-byte packet number)
        0xE3,
        // version
        0x00, 0x00, 0x00, 0x01,
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length
        0x00,
        // long header packet length
        0x05,
        // packet number
        0x12, 0x34, 0x56, 0x00,
        // padding frame
        0x00,
    ];
    assert!(t.process_packet(&packet49));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert_eq!("", t.framer.detailed_error());
    assert_eq!(
        framer_test_connection_id(),
        t.header().destination_connection_id
    );
}

#[test]
fn client_connection_id_from_long_header_to_server() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_HANDSHAKE);
    t.framer.set_perspective_for_tests(Perspective::IS_SERVER);
    #[rustfmt::skip]
    let packet49: Vec<u8> = vec![
        // public flags (long header with packet type HANDSHAKE and
        // 4-byte packet number)
        0xE3,
        // version
        0x00, 0x00, 0x00, 0x01,
        // connection ID lengths
        0x00, 0x08,
        // source connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // long header packet length
        0x05,
        // packet number
        0x12, 0x34, 0x56, 0x00,
        // padding frame
        0x00,
    ];
    assert!(t.process_packet(&packet49));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert_eq!("", t.framer.detailed_error());
    assert_eq!(framer_test_connection_id(), t.header().source_connection_id);
}

#[test]
fn spin_bit() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_FORWARD_SECURE);
    t.framer
        .set_largest_packet_number_for_tests(QuicPacketNumber::new(PACKET_NUMBER - 2));
    #[rustfmt::skip]
    let packet: Vec<u8> = vec![
        // type (short header, 1 byte packet number, spin bit on)
        0x40 | FLAGS_SPIN_BIT,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x78,
        // padding
        0x00, 0x00, 0x00,
    ];
    assert!(t.process_packet(&packet));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert_eq!(
        framer_test_connection_id(),
        t.header().destination_connection_id
    );
    assert!(!t.header().version_flag);
    assert_eq!(
        QuicPacketNumberLength::PACKET_1BYTE_PACKET_NUMBER,
        t.header().packet_number_length
    );
    assert_eq!(
        QuicPacketNumber::new(PACKET_NUMBER),
        t.header().packet_number
    );
    assert!(t.header().spin_bit);
}

/// The STREAM frame each coalesced case's packets carry, with `data`.
fn check_coalesced_stream_frame(visitor: &TestQuicVisitor, index: usize, data: &[u8]) {
    let (frame, frame_data) = &visitor.stream_frames[index];
    // The stream ID is STREAM_ID's last 3 bytes.
    assert_eq!(0x00FFFFFF & STREAM_ID, frame.stream_id);
    assert!(frame.fin);
    assert_eq!(STREAM_OFFSET, frame.offset);
    assert_eq!(data, frame_data.as_slice());
}

/// The length of the first packet of the coalesced cases.
const FIRST_COALESCED_PACKET_SIZE: usize = 46;

#[test]
fn coalesced_packet() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_ZERO_RTT);
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // first coalesced packet
        // public flags (long header with packet type ZERO_RTT_PROTECTED and
        // 4-byte packet number)
        0xD3,
        // version
        0x00, 0x00, 0x00, 0x01,
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length
        0x00,
        // long header packet length
        0x1E,
        // packet number
        0x12, 0x34, 0x56, 0x78,
        // frame type (IETF_STREAM frame with FIN, LEN, and OFFSET bits set)
        0x08 | 0x01 | 0x02 | 0x04,
        // stream id
        VAR_INT62_FOUR_BYTES, 0x02, 0x03, 0x04,
        // offset
        VAR_INT62_EIGHT_BYTES + 0x3A, 0x98, 0xFE, 0xDC,
        0x32, 0x10, 0x76, 0x54,
        // data length
        VAR_INT62_ONE_BYTE + 0x0c,
        // data
        b'h', b'e', b'l', b'l',
        b'o', b' ', b'w', b'o',
        b'r', b'l', b'd', b'!',
        // second coalesced packet
        // public flags (long header with packet type ZERO_RTT_PROTECTED and
        // 4-byte packet number)
        0xD3,
        // version
        0x00, 0x00, 0x00, 0x01,
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length
        0x00,
        // long header packet length
        0x1E,
        // packet number
        0x12, 0x34, 0x56, 0x79,
        // frame type (IETF_STREAM frame with FIN, LEN, and OFFSET bits set)
        0x08 | 0x01 | 0x02 | 0x04,
        // stream id
        VAR_INT62_FOUR_BYTES, 0x02, 0x03, 0x04,
        // offset
        VAR_INT62_EIGHT_BYTES + 0x3A, 0x98, 0xFE, 0xDC,
        0x32, 0x10, 0x76, 0x54,
        // data length
        VAR_INT62_ONE_BYTE + 0x0c,
        // data
        b'H', b'E', b'L', b'L',
        b'O', b'_', b'W', b'O',
        b'R', b'L', b'D', b'?',
    ];
    assert_eq!(0xD3, packet_ietf[FIRST_COALESCED_PACKET_SIZE]);
    assert!(t.process_packet(&packet_ietf));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert!(t.visitor.header.is_some());
    assert_eq!(1, t.visitor.stream_frames.len());
    assert_eq!(0, t.visitor.ack_frames.len());
    check_coalesced_stream_frame(&t.visitor, 0, b"hello world!");

    assert_eq!(1, t.visitor.coalesced_packets.len());
    let coalesced = t.visitor.coalesced_packets[0].clone();
    assert!(t.process_packet(&coalesced));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert_eq!(2, t.visitor.stream_frames.len());
    assert_eq!(0, t.visitor.ack_frames.len());
    check_coalesced_stream_frame(&t.visitor, 1, b"HELLO_WORLD?");
}

#[test]
fn coalesced_packet_with_udp_padding() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_ZERO_RTT);
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // first coalesced packet
        // public flags (long header with packet type ZERO_RTT_PROTECTED and
        // 4-byte packet number)
        0xD3,
        // version
        0x00, 0x00, 0x00, 0x01,
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length
        0x00,
        // long header packet length
        0x1E,
        // packet number
        0x12, 0x34, 0x56, 0x78,
        // frame type (IETF_STREAM frame with FIN, LEN, and OFFSET bits set)
        0x08 | 0x01 | 0x02 | 0x04,
        // stream id
        VAR_INT62_FOUR_BYTES, 0x02, 0x03, 0x04,
        // offset
        VAR_INT62_EIGHT_BYTES + 0x3A, 0x98, 0xFE, 0xDC,
        0x32, 0x10, 0x76, 0x54,
        // data length
        VAR_INT62_ONE_BYTE + 0x0c,
        // data
        b'h', b'e', b'l', b'l',
        b'o', b' ', b'w', b'o',
        b'r', b'l', b'd', b'!',
        // padding
        0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00,
    ];
    assert!(t.process_packet(&packet_ietf));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert!(t.visitor.header.is_some());
    assert_eq!(1, t.visitor.stream_frames.len());
    assert_eq!(0, t.visitor.ack_frames.len());
    check_coalesced_stream_frame(&t.visitor, 0, b"hello world!");
    assert_eq!(0, t.visitor.coalesced_packets.len());
}

#[test]
fn coalesced_packet_with_different_version() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_ZERO_RTT);
    #[rustfmt::skip]
    let packet_v1: Vec<u8> = vec![
        // first coalesced packet
        // public flags (long header with packet type ZERO_RTT_PROTECTED and
        // 4-byte packet number)
        0xD3,
        // version
        0x00, 0x00, 0x00, 0x01,
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length
        0x00,
        // long header packet length
        0x1E,
        // packet number
        0x12, 0x34, 0x56, 0x78,
        // frame type (IETF_STREAM frame with FIN, LEN, and OFFSET bits set)
        0x08 | 0x01 | 0x02 | 0x04,
        // stream id
        VAR_INT62_FOUR_BYTES, 0x02, 0x03, 0x04,
        // offset
        VAR_INT62_EIGHT_BYTES + 0x3A, 0x98, 0xFE, 0xDC,
        0x32, 0x10, 0x76, 0x54,
        // data length
        VAR_INT62_ONE_BYTE + 0x0c,
        // data
        b'h', b'e', b'l', b'l',
        b'o', b' ', b'w', b'o',
        b'r', b'l', b'd', b'!',
        // second coalesced packet
        // public flags (long header with packet type ZERO_RTT_PROTECTED and
        // 4-byte packet number)
        0xE3,
        // garbage version
        0x6b, 0x33, 0x43, 0xcf,
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length
        0x00,
        // long header packet length
        0x1E,
        // packet number
        0x12, 0x34, 0x56, 0x79,
        // frame type (IETF_STREAM frame with FIN, LEN, and OFFSET bits set)
        0x08 | 0x01 | 0x02 | 0x04,
        // stream id
        VAR_INT62_FOUR_BYTES, 0x02, 0x03, 0x04,
        // offset
        VAR_INT62_EIGHT_BYTES + 0x3A, 0x98, 0xFE, 0xDC,
        0x32, 0x10, 0x76, 0x54,
        // data length
        VAR_INT62_ONE_BYTE + 0x0c,
        // data
        b'H', b'E', b'L', b'L',
        b'O', b'_', b'W', b'O',
        b'R', b'L', b'D', b'?',
    ];
    assert_eq!(0xE3, packet_v1[FIRST_COALESCED_PACKET_SIZE]);
    assert!(t.process_packet(&packet_v1));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert!(t.visitor.header.is_some());
    assert_eq!(1, t.visitor.stream_frames.len());
    assert_eq!(0, t.visitor.ack_frames.len());
    check_coalesced_stream_frame(&t.visitor, 0, b"hello world!");

    assert_eq!(1, t.visitor.coalesced_packets.len());
    let coalesced = t.visitor.coalesced_packets[0].clone();
    assert!(t.process_packet(&coalesced));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert_eq!(1, t.visitor.stream_frames.len());
    // The version mismatch is reported.
    assert_eq!(1, t.visitor.version_mismatch);
}

#[test]
fn coalesced_packet_with_unknown_version() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_ZERO_RTT);
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // first coalesced packet
        // public flags (long header with packet type ZERO_RTT_PROTECTED and
        // 4-byte packet number)
        0xD3,
        // version
        0x00, 0x00, 0x00, 0x01,
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length
        0x00,
        // long header packet length
        0x1E,
        // packet number
        0x12, 0x34, 0x56, 0x78,
        // frame type (IETF_STREAM frame with FIN, LEN, and OFFSET bits set)
        0x08 | 0x01 | 0x02 | 0x04,
        // stream id
        VAR_INT62_FOUR_BYTES, 0x02, 0x03, 0x04,
        // offset
        VAR_INT62_EIGHT_BYTES + 0x3A, 0x98, 0xFE, 0xDC,
        0x32, 0x10, 0x76, 0x54,
        // data length
        VAR_INT62_ONE_BYTE + 0x0c,
        // data
        b'h', b'e', b'l', b'l',
        b'o', b' ', b'w', b'o',
        b'r', b'l', b'd', b'!',
        // second coalesced packet
        // public flags (long header with packet type ZERO_RTT_PROTECTED and
        // 4-byte packet number)
        0xD3,
        // garbage version
        b'G', b'A', b'B', b'G',
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length
        0x00,
        // long header packet length
        0x1E,
        // packet number
        0x12, 0x34, 0x56, 0x79,
        // frame type (IETF_STREAM frame with FIN, LEN, and OFFSET bits set)
        0x08 | 0x01 | 0x02 | 0x04,
        // stream id
        VAR_INT62_FOUR_BYTES, 0x02, 0x03, 0x04,
        // offset
        VAR_INT62_EIGHT_BYTES + 0x3A, 0x98, 0xFE, 0xDC,
        0x32, 0x10, 0x76, 0x54,
        // data length
        VAR_INT62_ONE_BYTE + 0x0c,
        // data
        b'H', b'E', b'L', b'L',
        b'O', b'_', b'W', b'O',
        b'R', b'L', b'D', b'?',
    ];
    assert_eq!(0xD3, packet_ietf[FIRST_COALESCED_PACKET_SIZE]);
    assert!(t.process_packet(&packet_ietf));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert!(t.visitor.header.is_some());
    assert_eq!(1, t.visitor.stream_frames.len());
    assert_eq!(0, t.visitor.ack_frames.len());
    check_coalesced_stream_frame(&t.visitor, 0, b"hello world!");

    assert_eq!(1, t.visitor.coalesced_packets.len());
    let coalesced = t.visitor.coalesced_packets[0].clone();
    assert!(t.process_packet(&coalesced));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert_eq!(1, t.visitor.stream_frames.len());
    // The version mismatch is reported.
    assert_eq!(1, t.visitor.version_mismatch);
}

#[test]
fn undecryptable_packet_without_decrypter() {
    let mut t = QuicFramerTest::new();
    t.framer.set_perspective_for_tests(Perspective::IS_CLIENT);
    #[rustfmt::skip]
    let packet49: Vec<u8> = vec![
        // public flags (long header with packet type HANDSHAKE and
        // 4-byte packet number)
        0xE3,
        // version
        0x00, 0x00, 0x00, 0x01,
        // destination connection ID length
        0x00,
        // source connection ID length
        0x08,
        // source connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // long header packet length
        0x24,
        // packet number
        0x12, 0x34, 0x56, 0x00,
        // padding frames
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    // Decryption without the Handshake crypter fails.
    assert!(!t.process_packet(&packet49));
    assert_eq!(QuicErrorCode::QUIC_DECRYPTION_FAILURE, t.framer.error());
    assert_eq!(1, t.visitor.undecryptable_packets.len());
    assert_eq!(1, t.visitor.undecryptable_decryption_levels.len());
    assert_eq!(1, t.visitor.undecryptable_has_decryption_keys.len());
    assert_eq!(
        hex(&packet49),
        hex(&t.visitor.undecryptable_packets[0]),
        "undecryptable packet"
    );
    assert_eq!(
        EncryptionLevel::ENCRYPTION_HANDSHAKE,
        t.visitor.undecryptable_decryption_levels[0]
    );
    assert!(!t.visitor.undecryptable_has_decryption_keys[0]);
}

#[test]
fn mismatched_coalesced_packet() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_ZERO_RTT);
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // first coalesced packet
        // public flags (long header with packet type ZERO_RTT_PROTECTED and
        // 4-byte packet number)
        0xD3,
        // version
        0x00, 0x00, 0x00, 0x01,
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length
        0x00,
        // long header packet length
        0x1E,
        // packet number
        0x12, 0x34, 0x56, 0x78,
        // frame type (IETF_STREAM frame with FIN, LEN, and OFFSET bits set)
        0x08 | 0x01 | 0x02 | 0x04,
        // stream id
        VAR_INT62_FOUR_BYTES, 0x02, 0x03, 0x04,
        // offset
        VAR_INT62_EIGHT_BYTES + 0x3A, 0x98, 0xFE, 0xDC,
        0x32, 0x10, 0x76, 0x54,
        // data length
        VAR_INT62_ONE_BYTE + 0x0c,
        // data
        b'h', b'e', b'l', b'l',
        b'o', b' ', b'w', b'o',
        b'r', b'l', b'd', b'!',
        // second coalesced packet
        // public flags (long header with packet type ZERO_RTT_PROTECTED and
        // 4-byte packet number)
        0xD3,
        // version
        0x00, 0x00, 0x00, 0x01,
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x11,
        // source connection ID length
        0x00,
        // long header packet length
        0x1E,
        // packet number
        0x12, 0x34, 0x56, 0x79,
        // frame type (IETF_STREAM frame with FIN, LEN, and OFFSET bits set)
        0x08 | 0x01 | 0x02 | 0x04,
        // stream id
        VAR_INT62_FOUR_BYTES, 0x02, 0x03, 0x04,
        // offset
        VAR_INT62_EIGHT_BYTES + 0x3A, 0x98, 0xFE, 0xDC,
        0x32, 0x10, 0x76, 0x54,
        // data length
        VAR_INT62_ONE_BYTE + 0x0c,
        // data
        b'H', b'E', b'L', b'L',
        b'O', b'_', b'W', b'O',
        b'R', b'L', b'D', b'?',
    ];
    assert_eq!(0xD3, packet_ietf[FIRST_COALESCED_PACKET_SIZE]);
    assert!(t.process_packet(&packet_ietf));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert!(t.visitor.header.is_some());
    assert_eq!(1, t.visitor.stream_frames.len());
    assert_eq!(0, t.visitor.ack_frames.len());
    check_coalesced_stream_frame(&t.visitor, 0, b"hello world!");
    assert_eq!(0, t.visitor.coalesced_packets.len());
}

#[test]
fn invalid_coalesced_packet() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_ZERO_RTT);
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // first coalesced packet
        // public flags (long header with packet type ZERO_RTT_PROTECTED and
        // 4-byte packet number)
        0xD3,
        // version
        0x00, 0x00, 0x00, 0x01,
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length
        0x00,
        // long header packet length
        0x1E,
        // packet number
        0x12, 0x34, 0x56, 0x78,
        // frame type (IETF_STREAM frame with FIN, LEN, and OFFSET bits set)
        0x08 | 0x01 | 0x02 | 0x04,
        // stream id
        VAR_INT62_FOUR_BYTES, 0x02, 0x03, 0x04,
        // offset
        VAR_INT62_EIGHT_BYTES + 0x3A, 0x98, 0xFE, 0xDC,
        0x32, 0x10, 0x76, 0x54,
        // data length
        VAR_INT62_ONE_BYTE + 0x0c,
        // data
        b'h', b'e', b'l', b'l',
        b'o', b' ', b'w', b'o',
        b'r', b'l', b'd', b'!',
        // second coalesced packet
        // public flags (long header with packet type ZERO_RTT_PROTECTED and
        // 4-byte packet number)
        0xD3,
        // version would be here but we cut off the invalid coalesced header.
    ];
    assert_eq!(0xD3, packet_ietf[FIRST_COALESCED_PACKET_SIZE]);
    assert!(t.process_packet(&packet_ietf));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert!(t.visitor.header.is_some());
    assert_eq!(1, t.visitor.stream_frames.len());
    assert_eq!(0, t.visitor.ack_frames.len());
    check_coalesced_stream_frame(&t.visitor, 0, b"hello world!");
    assert_eq!(0, t.visitor.coalesced_packets.len());
}

#[test]
fn multiple_packet_number_spaces() {
    let mut t = QuicFramerTest::new();
    t.framer.enable_multiple_packet_number_spaces_support();
    #[rustfmt::skip]
    let long_header_packet_ietf: Vec<u8> = vec![
        // public flags (long header with packet type ZERO_RTT_PROTECTED and
        // 4-byte packet number)
        0xD3,
        // version
        0x00, 0x00, 0x00, 0x01,
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length
        0x00,
        // long header packet length
        0x05,
        // packet number
        0x12, 0x34, 0x56, 0x78,
        // padding frame
        0x00,
    ];
    t.framer.install_decrypter(
        EncryptionLevel::ENCRYPTION_ZERO_RTT,
        Box::new(TestDecrypter::default()),
    );
    t.framer
        .remove_decrypter(EncryptionLevel::ENCRYPTION_INITIAL);
    assert!(t.process_packet(&long_header_packet_ietf));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    let largest =
        |t: &QuicFramerTest, space| t.framer.largest_decrypted_packet_number_for_tests(space);
    assert!(!largest(&t, PacketNumberSpace::INITIAL_DATA).is_initialized());
    assert!(!largest(&t, PacketNumberSpace::HANDSHAKE_DATA).is_initialized());
    assert_eq!(
        QuicPacketNumber::new(PACKET_NUMBER),
        largest(&t, PacketNumberSpace::APPLICATION_DATA)
    );

    #[rustfmt::skip]
    let short_header_packet: Vec<u8> = vec![
        // type (short header, 1 byte packet number)
        0x40,
        // connection_id
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // packet number
        0x79,
        // padding frame
        0x00, 0x00, 0x00,
    ];
    t.framer.install_decrypter(
        EncryptionLevel::ENCRYPTION_FORWARD_SECURE,
        Box::new(TestDecrypter::default()),
    );
    t.framer
        .remove_decrypter(EncryptionLevel::ENCRYPTION_ZERO_RTT);
    assert!(t.process_packet(&short_header_packet));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert!(!largest(&t, PacketNumberSpace::INITIAL_DATA).is_initialized());
    assert!(!largest(&t, PacketNumberSpace::HANDSHAKE_DATA).is_initialized());
    assert_eq!(
        QuicPacketNumber::new(PACKET_NUMBER + 1),
        largest(&t, PacketNumberSpace::APPLICATION_DATA)
    );
}

/// EncryptPacketWithTagAndPhase: `packet` with its key phase bit `phase`, encrypted whole, header and all, by a
/// TaggingEncrypter of `tag`.
fn encrypt_packet_with_tag_and_phase(packet: &QuicPacket<'_>, tag: u8, phase: bool) -> Vec<u8> {
    let mut packet_data = packet.data().to_vec();
    if phase {
        packet_data[0] |= FLAGS_KEY_PHASE_BIT;
    } else {
        packet_data[0] &= !FLAGS_KEY_PHASE_BIT;
    }
    let mut crypter = TaggingEncrypter::new(tag);
    let plaintext_length = packet_data.len();
    packet_data.resize(crypter.get_ciphertext_size(plaintext_length), 0);
    let length = crypter
        .encrypt_packet(0, &[], plaintext_length, &mut packet_data)
        .expect("the packet encrypts");
    packet_data.truncate(length);
    packet_data
}

/// The key update cases' fixture: a StrictTaggingDecrypter of key 0 at the 1-RTT level, and the short header the
/// peer's packets carry.
fn key_update_test(support_key_update: bool) -> (QuicFramerTest, QuicPacketHeader<'static>) {
    let mut t = QuicFramerTest::new();
    // A StrictTaggingDecrypter rather than set_decrypter_level's TestDecrypter.
    t.framer.install_decrypter(
        EncryptionLevel::ENCRYPTION_FORWARD_SECURE,
        Box::new(TaggingDecrypter::strict(0)),
    );
    if support_key_update {
        t.framer.set_key_update_support_for_connection(true);
    }
    let header = QuicPacketHeader {
        destination_connection_id: framer_test_connection_id(),
        version_flag: false,
        packet_number: QuicPacketNumber::new(PACKET_NUMBER),
        ..QuicPacketHeader::default()
    };
    (t, header)
}

impl QuicFramerTest {
    /// A padding packet with `header`, built as the client sends it, then encrypted with `tag` and `phase` and
    /// read as the server.
    fn process_key_phase_packet(
        &mut self,
        header: &QuicPacketHeader<'_>,
        tag: u8,
        phase: bool,
    ) -> bool {
        let frames = [QuicFrame::Padding(QuicPaddingFrame::default())];
        self.framer
            .set_perspective_for_tests(Perspective::IS_CLIENT);
        let data = build_unsized_data_packet(&mut self.framer, header, &frames, None)
            .expect("the packet is built");
        let encrypted = encrypt_packet_with_tag_and_phase(&data, tag, phase);
        self.framer
            .set_perspective_for_tests(Perspective::IS_SERVER);
        self.process_packet(&encrypted)
    }

    /// The visitor's key update count, next key count and first-packet-in-key-phase count.
    fn key_counts(&self) -> (usize, u8, usize) {
        (
            self.visitor.key_update_reasons.len(),
            self.visitor.derive_next_key_count,
            self.visitor.decrypted_first_packet_in_key_phase_count,
        )
    }
}

#[test]
fn key_update() {
    let (mut t, mut header) = key_update_test(true);
    assert!(t.process_key_phase_packet(&header, 0, false));
    // A valid packet with phase 0, key 0: no key update.
    assert_eq!((0, 0, 1), t.key_counts());

    header.packet_number += 1;
    assert!(t.process_key_phase_packet(&header, 1, true));
    // A valid packet with phase 1, key 1: a key update.
    assert_eq!(KeyUpdateReason::kRemote, t.visitor.key_update_reasons[0]);
    assert_eq!((1, 1, 2), t.key_counts());

    header.packet_number += 1;
    assert!(t.process_key_phase_packet(&header, 1, true));
    // Another valid packet with phase 1, key 1: no key update.
    assert_eq!((1, 1, 2), t.key_counts());

    // Another key update.
    header.packet_number += 1;
    assert!(t.process_key_phase_packet(&header, 2, false));
    assert_eq!(KeyUpdateReason::kRemote, t.visitor.key_update_reasons[1]);
    assert_eq!((2, 2, 3), t.key_counts());
}

#[test]
fn key_update_old_packet_after_update() {
    let (mut t, mut header) = key_update_test(true);
    // Packet N with phase 0.
    assert!(t.process_key_phase_packet(&header, 0, false));
    assert_eq!((0, 0, 1), t.key_counts());
    // Packet N+2 with phase 1.
    header.packet_number = QuicPacketNumber::new(PACKET_NUMBER + 2);
    assert!(t.process_key_phase_packet(&header, 1, true));
    assert_eq!((1, 1, 2), t.key_counts());
    // Packet N+1 with phase 0, of the previous phase after one of the new phase, decrypts and updates nothing.
    header.packet_number = QuicPacketNumber::new(PACKET_NUMBER + 1);
    assert!(t.process_key_phase_packet(&header, 0, false));
    assert_eq!((1, 1, 2), t.key_counts());
}

#[test]
fn key_update_old_packet_after_discard_previous_one_rtt_keys() {
    let (mut t, mut header) = key_update_test(true);
    // Packet N with phase 0.
    assert!(t.process_key_phase_packet(&header, 0, false));
    assert_eq!((0, 0, 1), t.key_counts());
    // Packet N+2 with phase 1.
    header.packet_number = QuicPacketNumber::new(PACKET_NUMBER + 2);
    assert!(t.process_key_phase_packet(&header, 1, true));
    assert_eq!((1, 1, 2), t.key_counts());
    t.framer.discard_previous_one_rtt_keys();
    // Packet N+1 with phase 0 no longer decrypts, and updates nothing.
    header.packet_number = QuicPacketNumber::new(PACKET_NUMBER + 1);
    assert!(!t.process_key_phase_packet(&header, 0, false));
    assert_eq!((1, 1, 2), t.key_counts());
}

#[test]
fn key_update_packets_out_of_order() {
    let (mut t, mut header) = key_update_test(true);
    // Packet N with phase 0.
    assert!(t.process_key_phase_packet(&header, 0, false));
    assert_eq!((0, 0, 1), t.key_counts());
    // Packet N+2 with phase 1.
    header.packet_number = QuicPacketNumber::new(PACKET_NUMBER + 2);
    assert!(t.process_key_phase_packet(&header, 1, true));
    assert_eq!((1, 1, 2), t.key_counts());
    // Packet N+1 with phase 1, of the new phase out of order, decrypts and updates nothing.
    header.packet_number = QuicPacketNumber::new(PACKET_NUMBER + 1);
    assert!(t.process_key_phase_packet(&header, 1, true));
    assert_eq!((1, 1, 2), t.key_counts());
}

#[test]
fn key_update_wrong_key() {
    let (mut t, mut header) = key_update_test(true);
    assert!(t.process_key_phase_packet(&header, 0, false));
    // A valid packet with phase 0, key 0: no key update.
    assert_eq!((0, 0, 1), t.key_counts());
    assert_eq!(0, t.framer.potential_peer_key_update_attempt_count());

    // Phase 1 but key 2: not read and no key update, though the next decrypter was made to try it.
    header.packet_number += 1;
    assert!(!t.process_key_phase_packet(&header, 2, true));
    assert_eq!((0, 1, 1), t.key_counts());
    assert_eq!(1, t.framer.potential_peer_key_update_attempt_count());

    // Phase 1 but key 0: not read and no key update.
    header.packet_number += 1;
    assert!(!t.process_key_phase_packet(&header, 0, true));
    assert_eq!((0, 1, 1), t.key_counts());
    assert_eq!(2, t.framer.potential_peer_key_update_attempt_count());

    // Phase 0 but key 1: not read and no key update.
    header.packet_number += 1;
    assert!(!t.process_key_phase_packet(&header, 1, false));
    assert_eq!((0, 1, 1), t.key_counts());
    assert_eq!(2, t.framer.potential_peer_key_update_attempt_count());

    // Phase 0 and key 0: read, and the attempt count resets.
    header.packet_number += 1;
    assert!(t.process_key_phase_packet(&header, 0, false));
    assert_eq!((0, 1, 1), t.key_counts());
    assert_eq!(0, t.framer.potential_peer_key_update_attempt_count());
}

#[test]
fn key_update_received_when_not_enabled() {
    let (mut t, header) = key_update_test(false);
    // A packet in the next key phase without key update enabled does not read.
    assert!(!t.process_key_phase_packet(&header, 1, true));
    assert_eq!((0, 0, 0), t.key_counts());
}

#[test]
fn key_update_locally_initiated() {
    let (mut t, mut header) = key_update_test(true);
    assert!(
        t.framer
            .do_key_update(&mut t.visitor, KeyUpdateReason::kLocalForTests)
    );
    // The key update is counted, no packet of the new phase received yet.
    assert_eq!(
        KeyUpdateReason::kLocalForTests,
        t.visitor.key_update_reasons[0]
    );
    assert_eq!((1, 1, 0), t.key_counts());

    // Packet N with phase 1 decrypts, the first of its phase.
    assert!(t.process_key_phase_packet(&header, 1, true));
    assert_eq!((1, 1, 1), t.key_counts());

    // Packet N-1 with phase 0, of the previous phase after one of the new phase, decrypts.
    header.packet_number = QuicPacketNumber::new(PACKET_NUMBER - 1);
    assert!(t.process_key_phase_packet(&header, 0, false));
    assert_eq!((1, 1, 1), t.key_counts());

    // Packet N+1 with phase 0 and key 0 does not decrypt, though the previous key's, being newer than a packet
    // of the current phase.
    header.packet_number = QuicPacketNumber::new(PACKET_NUMBER + 1);
    assert!(!t.process_key_phase_packet(&header, 0, false));
    assert_eq!((1, 2, 1), t.key_counts());
}

#[test]
fn key_update_locally_initiated_received_old_packet() {
    let (mut t, mut header) = key_update_test(true);
    assert!(
        t.framer
            .do_key_update(&mut t.visitor, KeyUpdateReason::kLocalForTests)
    );
    assert_eq!((1, 1, 0), t.key_counts());

    // Packet N with phase 0, of the previous phase before any of the new phase, decrypts and is not the first of
    // a phase.
    assert!(t.process_key_phase_packet(&header, 0, false));
    assert_eq!((1, 1, 0), t.key_counts());

    // Packet N+1 with phase 1 is the first of its phase.
    header.packet_number = QuicPacketNumber::new(PACKET_NUMBER + 1);
    assert!(t.process_key_phase_packet(&header, 1, true));
    assert_eq!((1, 1, 1), t.key_counts());

    // Packet N+2 with phase 0 and key 0 does not decrypt, being newer than a packet of the current phase.
    header.packet_number = QuicPacketNumber::new(PACKET_NUMBER + 2);
    assert!(!t.process_key_phase_packet(&header, 0, false));
    assert_eq!((1, 2, 1), t.key_counts());
}

#[test]
fn key_update_on_first_received_packet() {
    let (mut t, mut header) = key_update_test(true);
    header.packet_number = QuicPacketNumber::new(123);
    assert!(t.process_key_phase_packet(&header, 1, true));
    // A valid packet with phase 1, key 1: a key update.
    assert_eq!((1, 1, 1), t.key_counts());
}

/// UndecryptablePacketWithDecrypter: a client's Handshake decrypter keyed from another connection ID does not
/// decrypt the packet, and says it had a key.
#[test]
fn undecryptable_packet_with_decrypter() {
    let mut t = QuicFramerTest::new();
    t.framer.set_perspective_for_tests(Perspective::IS_CLIENT);
    let bogus_connection_id = test_connection_id(0xbad);
    let bad_handshake_crypters = create_initial_obfuscators(
        Perspective::IS_CLIENT,
        t.framer.version(),
        &bogus_connection_id,
    )
    .expect("an IETF version's crypters");
    t.framer.install_decrypter(
        EncryptionLevel::ENCRYPTION_HANDSHAKE,
        bad_handshake_crypters.decrypter,
    );
    #[rustfmt::skip]
    let packet49: Vec<u8> = vec![
        // public flags (long header with packet type HANDSHAKE and
        // 4-byte packet number)
        0xE3,
        // version
        0x00, 0x00, 0x00, 0x01,
        // destination connection ID length
        0x00,
        // source connection ID length
        0x08,
        // source connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // long header packet length
        0x24,
        // packet number
        0x12, 0x34, 0x56, 0x00,
        // padding frames
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    assert!(!t.process_packet(&packet49));
    assert_eq!(QuicErrorCode::QUIC_DECRYPTION_FAILURE, t.framer.error());
    assert_eq!(1, t.visitor.undecryptable_packets.len());
    assert_eq!(1, t.visitor.undecryptable_decryption_levels.len());
    assert_eq!(1, t.visitor.undecryptable_has_decryption_keys.len());
    assert_eq!(
        hex(&packet49),
        hex(&t.visitor.undecryptable_packets[0]),
        "undecryptable packet"
    );
    assert_eq!(
        EncryptionLevel::ENCRYPTION_HANDSHAKE,
        t.visitor.undecryptable_decryption_levels[0]
    );
    assert!(t.visitor.undecryptable_has_decryption_keys[0]);
}

#[test]
fn undecryptable_coalesced_packet() {
    let mut t = QuicFramerTest::new();
    t.set_decrypter_level(EncryptionLevel::ENCRYPTION_ZERO_RTT);
    // A Handshake decrypter keyed from another connection ID decrypts nothing.
    let bogus_connection_id = test_connection_id(0xbad);
    let bad_handshake_crypters = create_initial_obfuscators(
        Perspective::IS_CLIENT,
        t.framer.version(),
        &bogus_connection_id,
    )
    .expect("an IETF version's crypters");
    t.framer.install_decrypter(
        EncryptionLevel::ENCRYPTION_HANDSHAKE,
        bad_handshake_crypters.decrypter,
    );
    #[rustfmt::skip]
    let packet_ietf: Vec<u8> = vec![
        // first coalesced packet
        // public flags (long header with packet type HANDSHAKE and
        // 4-byte packet number)
        0xE3,
        // version
        0x00, 0x00, 0x00, 0x01,
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length
        0x00,
        // long header packet length
        0x1E,
        // packet number
        0x12, 0x34, 0x56, 0x78,
        // frame type (IETF_STREAM frame with FIN, LEN, and OFFSET bits set)
        0x08 | 0x01 | 0x02 | 0x04,
        // stream id
        VAR_INT62_FOUR_BYTES, 0x02, 0x03, 0x04,
        // offset
        VAR_INT62_EIGHT_BYTES + 0x3A, 0x98, 0xFE, 0xDC,
        0x32, 0x10, 0x76, 0x54,
        // data length
        VAR_INT62_ONE_BYTE + 0x0c,
        // data
        b'h', b'e', b'l', b'l',
        b'o', b' ', b'w', b'o',
        b'r', b'l', b'd', b'!',
        // second coalesced packet
        // public flags (long header with packet type ZERO_RTT_PROTECTED and
        // 4-byte packet number)
        0xD3,
        // version
        0x00, 0x00, 0x00, 0x01,
        // destination connection ID length
        0x08,
        // destination connection ID
        0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        // source connection ID length
        0x00,
        // long header packet length
        0x1E,
        // packet number
        0x12, 0x34, 0x56, 0x79,
        // frame type (IETF_STREAM frame with FIN, LEN, and OFFSET bits set)
        0x08 | 0x01 | 0x02 | 0x04,
        // stream id
        VAR_INT62_FOUR_BYTES, 0x02, 0x03, 0x04,
        // offset
        VAR_INT62_EIGHT_BYTES + 0x3A, 0x98, 0xFE, 0xDC,
        0x32, 0x10, 0x76, 0x54,
        // data length
        VAR_INT62_ONE_BYTE + 0x0c,
        // data
        b'H', b'E', b'L', b'L',
        b'O', b'_', b'W', b'O',
        b'R', b'L', b'D', b'?',
    ];
    assert_eq!(0xD3, packet_ietf[FIRST_COALESCED_PACKET_SIZE]);
    assert!(!t.process_packet(&packet_ietf));
    assert_eq!(QuicErrorCode::QUIC_DECRYPTION_FAILURE, t.framer.error());
    assert_eq!(1, t.visitor.undecryptable_packets.len());
    assert_eq!(1, t.visitor.undecryptable_decryption_levels.len());
    assert_eq!(1, t.visitor.undecryptable_has_decryption_keys.len());
    // Only the first packet is undecryptable, not the one coalesced after it.
    assert_eq!(
        hex(&packet_ietf[..FIRST_COALESCED_PACKET_SIZE]),
        hex(&t.visitor.undecryptable_packets[0]),
        "undecryptable packet"
    );
    assert_eq!(
        EncryptionLevel::ENCRYPTION_HANDSHAKE,
        t.visitor.undecryptable_decryption_levels[0]
    );
    assert!(t.visitor.undecryptable_has_decryption_keys[0]);

    // The coalesced packet reads.
    assert_eq!(1, t.visitor.coalesced_packets.len());
    let coalesced = t.visitor.coalesced_packets[0].clone();
    assert!(t.process_packet(&coalesced));
    assert!(t.visitor.header.is_some());
    assert_eq!(1, t.visitor.stream_frames.len());
    assert_eq!(0, t.visitor.ack_frames.len());
    check_coalesced_stream_frame(&t.visitor, 0, b"HELLO_WORLD?");
}

/// Some implementations send zeros after an Initial packet in place of padding within it: the Initial reads and
/// the zeros are dropped.
#[test]
fn coalesced_packet_with_zeroes_round_trip() {
    let mut t = QuicFramerTest::new();
    let connection_id = framer_test_connection_id();
    t.framer.set_perspective_for_tests(Perspective::IS_CLIENT);
    let client_crypters =
        create_initial_obfuscators(Perspective::IS_CLIENT, t.framer.version(), &connection_id)
            .expect("an IETF version's crypters");
    t.framer.set_encrypter(
        EncryptionLevel::ENCRYPTION_INITIAL,
        client_crypters.encrypter,
    );
    let header = QuicPacketHeader {
        destination_connection_id: connection_id.clone(),
        version_flag: true,
        packet_number: QuicPacketNumber::new(PACKET_NUMBER),
        packet_number_length: QuicPacketNumberLength::PACKET_4BYTE_PACKET_NUMBER,
        long_packet_type: QuicLongHeaderType::INITIAL,
        length_length: QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_2,
        retry_token_length_length:
            QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_1,
        ..QuicPacketHeader::default()
    };
    let frames = [
        QuicFrame::Ping(QuicPingFrame::default()),
        QuicFrame::Padding(QuicPaddingFrame::new(3)),
    ];
    let data = build_unsized_data_packet(&mut t.framer, &header, &frames, None)
        .expect("the packet is built");
    // Zeros after the Initial packet.
    let mut packet = vec![0u8; MAX_OUTGOING_PACKET_SIZE as usize];
    let encrypted_length = t.framer.encrypt_payload(
        EncryptionLevel::ENCRYPTION_INITIAL,
        header.packet_number,
        &data,
        &mut packet,
    );
    assert_ne!(0, encrypted_length);

    t.framer.set_perspective_for_tests(Perspective::IS_SERVER);
    let server_crypters =
        create_initial_obfuscators(Perspective::IS_SERVER, t.framer.version(), &connection_id)
            .expect("an IETF version's crypters");
    t.framer.install_decrypter(
        EncryptionLevel::ENCRYPTION_INITIAL,
        server_crypters.decrypter,
    );
    // The Initial reads, and the zeros after it are dropped.
    assert!(t.process_packet(&packet));
    assert!(t.visitor.coalesced_packets.is_empty());
}

/// RFC 9001 A.2's CRYPTO frame: a ClientHello of 241 bytes at offset 0.
const RFC9001_A2_CRYPTO_FRAME: &[&str] = &[
    "060040f1010000ed0303ebf8fa56f12939b9584a3896472ec40bb863cfd3e868",
    "04fe3a47f06a2b69484c00000413011302010000c000000010000e00000b6578",
    "616d706c652e636f6dff01000100000a00080006001d00170018001000070005",
    "04616c706e000500050100000000003300260024001d00209370b2c9caa47fba",
    "baf4559fedba753de171fa71f50f1ce15d43e994ec74d748002b000302030400",
    "0d0010000e0403050306030203080408050806002d00020101001c0002400100",
    "3900320408ffffffffffffffff05048000ffff07048000ffff08011001048000",
    "75300901100f088394c8f03e51570806048000ffff",
];

/// RFC 9001 A.2's protected client Initial packet.
const RFC9001_A2_PROTECTED_PACKET: &[&str] = &[
    "c000000001088394c8f03e5157080000449e7b9aec34d1b1c98dd7689fb8ec11",
    "d242b123dc9bd8bab936b47d92ec356c0bab7df5976d27cd449f63300099f399",
    "1c260ec4c60d17b31f8429157bb35a1282a643a8d2262cad67500cadb8e7378c",
    "8eb7539ec4d4905fed1bee1fc8aafba17c750e2c7ace01e6005f80fcb7df6212",
    "30c83711b39343fa028cea7f7fb5ff89eac2308249a02252155e2347b63d58c5",
    "457afd84d05dfffdb20392844ae812154682e9cf012f9021a6f0be17ddd0c208",
    "4dce25ff9b06cde535d0f920a2db1bf362c23e596d11a4f5a6cf3948838a3aec",
    "4e15daf8500a6ef69ec4e3feb6b1d98e610ac8b7ec3faf6ad760b7bad1db4ba3",
    "485e8a94dc250ae3fdb41ed15fb6a8e5eba0fc3dd60bc8e30c5c4287e53805db",
    "059ae0648db2f64264ed5e39be2e20d82df566da8dd5998ccabdae053060ae6c",
    "7b4378e846d29f37ed7b4ea9ec5d82e7961b7f25a9323851f681d582363aa5f8",
    "9937f5a67258bf63ad6f1a0b1d96dbd4faddfcefc5266ba6611722395c906556",
    "be52afe3f565636ad1b17d508b73d8743eeb524be22b3dcbc2c7468d54119c74",
    "68449a13d8e3b95811a198f3491de3e7fe942b330407abf82a4ed7c1b311663a",
    "c69890f4157015853d91e923037c227a33cdd5ec281ca3f79c44546b9d90ca00",
    "f064c99e3dd97911d39fe9c5d0b23a229a234cb36186c4819e8b9c5927726632",
    "291d6a418211cc2962e20fe47feb3edf330f2c603a9d48c0fcb5699dbfe58964",
    "25c5bac4aee82e57a85aaf4e2513e4f05796b07ba2ee47d80506f8d2c25e50fd",
    "14de71e6c418559302f939b0e1abd576f279c4b2e0feb85c1f28ff18f58891ff",
    "ef132eef2fa09346aee33c28eb130ff28f5b766953334113211996d20011a198",
    "e3fc433f9f2541010ae17c1bf202580f6047472fb36857fe843b19f5984009dd",
    "c324044e847a4f4a0ab34f719595de37252d6235365e9b84392b061085349d73",
    "203a4a13e96f5432ec0fd4a1ee65accdd5e3904df54c1da510b0ff20dcc0c77f",
    "cb2c0e0eb605cb0504db87632cf3d8b4dae6e705769d1de354270123cb11450e",
    "fc60ac47683d7b8d0f811365565fd98c4c8eb936bcab8d069fc33bd801b03ade",
    "a2e1fbc5aa463d08ca19896d2bf59a071b851e6c239052172f296bfb5e724047",
    "90a2181014f3b94a4e97d117b438130368cc39dbb2d198065ae3986547926cd2",
    "162f40a29f0c3c8745c0f50fba3852e566d44575c29d39a03f0cda721984b6f4",
    "40591f355e12d439ff150aab7613499dbd49adabc8676eef023b15b65bfc5ca0",
    "6948109f23f350db82123535eb8a7433bdabcb909271a6ecbcb58b936a88cd4e",
    "8f2e6ff5800175f113253d8fa9ca8885c2f552e657dc603f252e1a8e308f76f0",
    "be79e2fb8f5d5fbbe2e30ecadd220723c8c0aea8078cdfcb3868263ff8f09400",
    "54da48781893a7e49ad5aff4af300cd804a6b6279ab3ff3afb64491c85194aab",
    "760d58a606654f9f4400e8b38591356fbf6425aca26dc85244259ff2b19c41b9",
    "f96f3ca9ec1dde434da7d2d392b905ddf3d1f9af93d1af5950bd493f5aa731b4",
    "056df31bd267b6b90a079831aaf579be0a39013137aac6d404f518cfd4684064",
    "7e78bfe706ca4cf5e9c5453e9f7cfd2b8b4c8d169a44e55c88d4a9a7f9474241",
    "e221af44860018ab0856972e194cd934",
];

/// RFC 9001 A.3's server payload: an ACK frame, then a CRYPTO frame.
const RFC9001_A3_PAYLOAD: &[&str] = &[
    "02000000000600405a020000560303eefce7f7b37ba1d1632e96677825ddf739",
    "88cfc79825df566dc5430b9a045a1200130100002e00330024001d00209d3c94",
    "0d89690b84d08a60993c144eca684d1081287c834d5311bcf32bb9da1a002b00",
    "020304",
];

/// RFC 9001 A.3's protected server Initial packet.
const RFC9001_A3_PROTECTED_PACKET: &[&str] = &[
    "cf000000010008f067a5502a4262b5004075c0d95a482cd0991cd25b0aac406a",
    "5816b6394100f37a1c69797554780bb38cc5a99f5ede4cf73c3ec2493a1839b3",
    "dbcba3f6ea46c5b7684df3548e7ddeb9c3bf9c73cc3f3bded74b562bfb19fb84",
    "022f8ef4cdd93795d77d06edbb7aaf2f58891850abbdca3d20398c276456cbc4",
    "2158407dd074ee",
];

/// Not a quiche case: RFC 9001 A.2's client Initial, its CRYPTO frame padded to a 1162-byte payload, built and
/// protected by a client's framer, and read by a server's.
#[test]
fn rfc9001_a2_client_initial() {
    let cid = QuicConnectionId::new(&hex_string_to_bytes("8394c8f03e515708"));
    let crypto_frame = hex_string_to_bytes(&RFC9001_A2_CRYPTO_FRAME.concat());
    // The frame's type, offset and 2-byte length come before its data.
    let crypto_data = &crypto_frame[4..];
    assert_eq!(0xf1, crypto_data.len());
    let expected = hex_string_to_bytes(&RFC9001_A2_PROTECTED_PACKET.concat());

    let mut client = QuicFramer::new(
        vec![ParsedQuicVersion::rfc_v1()],
        Perspective::IS_CLIENT,
        QUIC_DEFAULT_CONNECTION_ID_LENGTH,
    );
    client.set_initial_obfuscators(&cid);
    let header = QuicPacketHeader {
        destination_connection_id: cid.clone(),
        version_flag: true,
        packet_number: QuicPacketNumber::new(2),
        packet_number_length: QuicPacketNumberLength::PACKET_4BYTE_PACKET_NUMBER,
        long_packet_type: QuicLongHeaderType::INITIAL,
        length_length: QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_2,
        retry_token_length_length:
            QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_1,
        ..QuicPacketHeader::default()
    };
    let frames = [
        QuicFrame::Crypto(Box::new(QuicCryptoFrame::with_data(
            EncryptionLevel::ENCRYPTION_INITIAL,
            0,
            crypto_data,
        ))),
        QuicFrame::Padding(QuicPaddingFrame::new(1162 - crypto_frame.len() as i32)),
    ];
    let mut buffer = vec![0u8; expected.len()];
    let length = client.build_data_packet(
        &header,
        &frames,
        &mut buffer,
        EncryptionLevel::ENCRYPTION_INITIAL,
        None,
    );
    // The 22-byte header, the 4-byte packet number's space for the tag aside.
    assert_eq!(22 + 1162, length);
    assert_eq!(
        "c300000001088394c8f03e5157080000449e00000002",
        hex(&buffer[..22]).replace(' ', "")
    );
    let protected_length = client.encrypt_in_place(
        EncryptionLevel::ENCRYPTION_INITIAL,
        header.packet_number,
        22,
        length,
        &mut buffer,
    );
    assert_eq!(expected.len(), protected_length);
    assert_eq!(hex(&expected), hex(&buffer), "protected packet");

    let mut t = QuicFramerTest::new();
    t.framer.set_initial_obfuscators(&cid);
    assert!(t.process_packet(&expected));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert_eq!(QuicPacketNumber::new(2), t.header().packet_number);
    assert_eq!(1, t.visitor.crypto_frames.len());
    assert_eq!(crypto_data, t.visitor.crypto_frames[0].1.as_slice());
}

/// Not a quiche case: RFC 9001 A.3's server Initial, read by the client. It decrypts, its packet number and
/// source connection ID read; its ACK frame acks packet 0, which Chrome's client never sends, its first packet
/// number being 1, so the client refuses the frame as quiche's does, before the CRYPTO frame after it.
#[test]
fn rfc9001_a3_server_initial() {
    let cid = QuicConnectionId::new(&hex_string_to_bytes("8394c8f03e515708"));
    let packet = hex_string_to_bytes(&RFC9001_A3_PROTECTED_PACKET.concat());
    let payload = hex_string_to_bytes(&RFC9001_A3_PAYLOAD.concat());
    // The ACK frame: type, largest acked 0, delay 0, no ranges and a first range of 0.
    assert_eq!([0x02, 0x00, 0x00, 0x00, 0x00], payload[..5]);
    let mut t = QuicFramerTest::new();
    t.framer.set_perspective_for_tests(Perspective::IS_CLIENT);
    t.framer.set_initial_obfuscators(&cid);
    assert!(!t.process_packet(&packet));
    assert!(t.visitor.undecryptable_packets.is_empty());
    assert_eq!(1, t.visitor.packet_count);
    assert_eq!(QuicPacketNumber::new(1), t.header().packet_number);
    assert_eq!(
        QuicConnectionId::new(&hex_string_to_bytes("f067a5502a4262b5")),
        t.header().source_connection_id
    );
    assert_eq!(QuicErrorCode::QUIC_INVALID_ACK_DATA, t.framer.error());
    assert_eq!("Largest acked is 0.", t.framer.detailed_error());
}

/// Not a quiche case: RFC 9001 A.5's PING packet, protected with ChaCha20-Poly1305 under a short header with an
/// empty connection ID and a 3-byte packet number, read by the client whose last packet came just before it.
#[test]
fn rfc9001_a5_chacha20_poly1305_short_header_packet() {
    let secret =
        hex_string_to_bytes("9ac312a7f877468ebe69422748ad00a15443f18203a07d6060f688f30f21632b");
    let mut decrypter = ChaCha20Poly1305TlsDecrypter::new();
    initialize_crypter_secrets(
        EvpMd::Sha256,
        &secret,
        ParsedQuicVersion::rfc_v1(),
        &mut decrypter,
    );
    let mut t = QuicFramerTest::new();
    t.framer.set_perspective_for_tests(Perspective::IS_CLIENT);
    t.framer.install_decrypter(
        EncryptionLevel::ENCRYPTION_FORWARD_SECURE,
        Box::new(decrypter),
    );
    t.framer
        .set_largest_packet_number_for_tests(QuicPacketNumber::new(654360563));
    let packet = hex_string_to_bytes("4cfe4189655e5cd55c41f69080575d7999c25a5bfb");
    assert!(t.process_packet(&packet));
    assert_eq!(QuicErrorCode::QUIC_NO_ERROR, t.framer.error());
    assert_eq!(QuicPacketNumber::new(654360564), t.header().packet_number);
    assert_eq!(
        QuicPacketNumberLength::PACKET_3BYTE_PACKET_NUMBER,
        t.header().packet_number_length
    );
    assert_eq!(1, t.visitor.ping_frames.len());
}
