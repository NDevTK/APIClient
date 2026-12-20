//! QuicFramer's packet reader over a peer's datagrams, read as QuicConnection reads them: quiche's QuicFramerFuzzer's
//! ProcessPacket half (its CryptoFramer half reads gQUIC messages), with keys and both perspectives. Input byte 0:
//! bit 0 a server reads, bit 1 multiple packet number spaces, bit 2 key updates, bit 3 the visitor takes any
//! stateless reset token, bit 4 a client expects 8-byte connection IDs, bit 5 Retry packets dropped, bits 6-7
//! which of on_unauthenticated_public_header, on_unauthenticated_header and on_packet_header stops each packet.
//! Byte 1's low four bits install a Decrypter at the levels they number. Then datagrams, each a 2-byte length and
//! its bytes. Coalesced packets are read in turn, and an error on a packet that decrypted ends the input.
//!
//! Nothing panics, debug assertions on. The callbacks come in process_packet's order, which succeeds with no error
//! raised and fails with one, two when a decrypted packet fails, or none where quiche fails a short Retry packet or
//! a stopped header without one. A Retry packet's token and tag are its bytes. A coalesced packet ends the datagram
//! with the packet's destination connection ID. A packet's associated data and ciphertext are its bytes up to a
//! coalesced packet, header protection changing only the type bits and packet number, and an undecryptable one is
//! those bytes. A 1-RTT packet opens with keys of its key phase one generation from the current, an update moving
//! to them. The frames read are what the frame reader reads from the plaintext.

#![no_main]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::ops::Range;
use std::rc::Rc;

use apiclient_net_stack::quiche::quic::core::crypto::crypto_utils::create_initial_obfuscators;
use apiclient_net_stack::quiche::quic::core::crypto::quic_crypter::QuicCrypter;
use apiclient_net_stack::quiche::quic::core::crypto::quic_decrypter::QuicDecrypter;
use apiclient_net_stack::quiche::quic::core::crypto::quic_encrypter::QuicEncrypter;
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
use apiclient_net_stack::quiche::quic::core::quic_connection_id::{
    QUIC_DEFAULT_CONNECTION_ID_LENGTH, QuicConnectionId,
};
use apiclient_net_stack::quiche::quic::core::quic_constants::{
    MAX_INCOMING_PACKET_SIZE, RETRY_INTEGRITY_TAG_LENGTH,
};
use apiclient_net_stack::quiche::quic::core::quic_data_reader::QuicDataReader;
use apiclient_net_stack::quiche::quic::core::quic_error_codes::QuicErrorCode;
use apiclient_net_stack::quiche::quic::core::quic_framer::{
    QuicFramer, QuicFramerVisitorInterface, parse_public_header,
};
use apiclient_net_stack::quiche::quic::core::quic_packet_number::QuicPacketNumber;
use apiclient_net_stack::quiche::quic::core::quic_packets::{
    QuicEncryptedPacket, QuicPacketHeader, QuicVersionNegotiationPacket,
};
use apiclient_net_stack::quiche::quic::core::quic_time::QuicTimeDelta;
use apiclient_net_stack::quiche::quic::core::quic_types::{
    EncryptionLevel, FLAGS_KEY_PHASE_BIT, KeyUpdateReason, PacketHeaderFormat, Perspective,
    QuicEcnCounts, QuicLongHeaderType, QuicPacketCount, STATELESS_RESET_TOKEN_LENGTH,
    StatelessResetToken,
};
use apiclient_net_stack::quiche::quic::core::quic_versions::ParsedQuicVersion;

use libfuzzer_sys::fuzz_target;

const LEVELS: [EncryptionLevel; 4] = [
    EncryptionLevel::ENCRYPTION_INITIAL,
    EncryptionLevel::ENCRYPTION_HANDSHAKE,
    EncryptionLevel::ENCRYPTION_ZERO_RTT,
    EncryptionLevel::ENCRYPTION_FORWARD_SECURE,
];

/// The client's first Destination Connection ID in RFC 9001 Appendix A, from which the Initial keys come.
const RFC9001_CONNECTION_ID: [u8; 8] = [0x83, 0x94, 0xc8, 0xf0, 0x3e, 0x51, 0x57, 0x08];

/// A tagged ciphertext's tag, and the sample its header protection mask is made from.
const TAG_LENGTH: usize = 16;
const SAMPLE_LENGTH: usize = 16;

/// Which visitor callback stops each packet, from byte 0's top two bits; 0 stops none.
const STOP_PUBLIC_HEADER: u8 = 1;
const STOP_HEADER: u8 = 2;
const STOP_PACKET_HEADER: u8 = 3;

/// The framer and visitor configuration the input's first two bytes pick.
#[derive(Clone, Copy)]
struct Settings {
    perspective: Perspective,
    multiple_packet_number_spaces: bool,
    key_update: bool,
    any_reset_token: bool,
    client_connection_id_length: u8,
    drop_retry: bool,
    stop: u8,
    decrypters: u8,
}

impl Settings {
    fn new(flags: u8, decrypters: u8) -> Self {
        Self {
            perspective: if flags & 1 != 0 {
                Perspective::IS_SERVER
            } else {
                Perspective::IS_CLIENT
            },
            multiple_packet_number_spaces: flags & 2 != 0,
            key_update: flags & 4 != 0,
            any_reset_token: flags & 8 != 0,
            client_connection_id_length: if flags & 16 != 0 { 8 } else { 0 },
            drop_retry: flags & 32 != 0,
            stop: flags >> 6,
            decrypters: decrypters & 0x0f,
        }
    }

    fn has_decrypter(&self, level: EncryptionLevel) -> bool {
        self.decrypters & (1 << level as u8) != 0
    }

    /// The length of the destination connection IDs this end reads.
    fn destination_connection_id_length(&self) -> u8 {
        match self.perspective {
            Perspective::IS_CLIENT => self.client_connection_id_length,
            Perspective::IS_SERVER => QUIC_DEFAULT_CONNECTION_ID_LENGTH,
        }
    }
}

/// A packet a Decrypter opened.
struct Decryption {
    level: EncryptionLevel,
    generation: u64,
    associated_data: Vec<u8>,
    /// The addresses the ciphertext lay at, in the packet read.
    ciphertext: Range<usize>,
    plaintext: Vec<u8>,
}

type Log = Rc<RefCell<Vec<Decryption>>>;

/// A decrypter that logs what it opens. Initial's is RFC 9001 Appendix A's, keyed from RFC9001_CONNECTION_ID. At the
/// other levels, which the fuzzer can then forge, a ciphertext ending in TAG_LENGTH bytes of the keys' tag is its
/// plaintext, and the header protection mask is zeros made from a SAMPLE_LENGTH sample.
struct Decrypter {
    level: EncryptionLevel,
    /// The 1-RTT keys' generation, counting key updates; 0 at the other levels.
    generation: u64,
    aead: Option<Box<dyn QuicDecrypter>>,
    log: Log,
}

impl Decrypter {
    fn tag(&self) -> u8 {
        (self.generation as u8) << 2 | self.level as u8
    }
}

impl QuicCrypter for Decrypter {
    fn set_key(&mut self, _key: &[u8]) -> bool {
        unreachable!("the reader keys no decrypter")
    }
    fn set_iv(&mut self, _iv: &[u8]) -> bool {
        unreachable!("the reader keys no decrypter")
    }
    fn set_header_protection_key(&mut self, _key: &[u8]) -> bool {
        unreachable!("the reader keys no decrypter")
    }
    fn get_key_size(&self) -> usize {
        unreachable!("the reader keys no decrypter")
    }
    fn get_iv_size(&self) -> usize {
        unreachable!("the reader keys no decrypter")
    }
}

impl QuicDecrypter for Decrypter {
    fn decrypt_packet(
        &mut self,
        packet_number: u64,
        associated_data: &[u8],
        ciphertext: &[u8],
        output: &mut [u8],
    ) -> Option<usize> {
        assert!(
            output.len() >= ciphertext.len(),
            "a {}-byte output for a {}-byte ciphertext",
            output.len(),
            ciphertext.len()
        );
        let length = match &mut self.aead {
            Some(aead) => {
                aead.decrypt_packet(packet_number, associated_data, ciphertext, output)?
            }
            None => {
                let length = ciphertext.len().checked_sub(TAG_LENGTH)?;
                let tag = self.tag();
                if ciphertext[length..].iter().any(|&byte| byte != tag) {
                    return None;
                }
                output[..length].copy_from_slice(&ciphertext[..length]);
                length
            }
        };
        let addresses = ciphertext.as_ptr_range();
        self.log.borrow_mut().push(Decryption {
            level: self.level,
            generation: self.generation,
            associated_data: associated_data.to_vec(),
            ciphertext: addresses.start as usize..addresses.end as usize,
            plaintext: output[..length].to_vec(),
        });
        Some(length)
    }
    fn generate_header_protection_mask(
        &mut self,
        sample_reader: &mut QuicDataReader<'_>,
    ) -> Vec<u8> {
        match &mut self.aead {
            Some(aead) => aead.generate_header_protection_mask(sample_reader),
            None if sample_reader.read_string_piece(SAMPLE_LENGTH).is_some() => vec![0; 5],
            None => Vec::new(),
        }
    }
    fn cipher_id(&self) -> u32 {
        unreachable!("the reader asks no cipher")
    }
    fn get_integrity_limit(&self) -> QuicPacketCount {
        unreachable!("the reader counts no limit")
    }
    fn get_key(&self) -> &[u8] {
        unreachable!("the reader reads no key")
    }
}

/// The 1-RTT encrypter a key update installs, which the reader never encrypts with.
struct Unused;

impl QuicCrypter for Unused {
    fn set_key(&mut self, _key: &[u8]) -> bool {
        unreachable!("the reader encrypts nothing")
    }
    fn set_iv(&mut self, _iv: &[u8]) -> bool {
        unreachable!("the reader encrypts nothing")
    }
    fn set_header_protection_key(&mut self, _key: &[u8]) -> bool {
        unreachable!("the reader encrypts nothing")
    }
    fn get_key_size(&self) -> usize {
        unreachable!("the reader encrypts nothing")
    }
    fn get_iv_size(&self) -> usize {
        unreachable!("the reader encrypts nothing")
    }
}

impl QuicEncrypter for Unused {
    fn encrypt_packet(
        &mut self,
        _packet_number: u64,
        _associated_data: &[u8],
        _plaintext_length: usize,
        _output: &mut [u8],
    ) -> Option<usize> {
        unreachable!("the reader encrypts nothing")
    }
    fn generate_header_protection_mask(&mut self, _sample: &[u8]) -> Vec<u8> {
        unreachable!("the reader encrypts nothing")
    }
    fn get_max_plaintext_size(&self, _ciphertext_size: usize) -> usize {
        unreachable!("the reader encrypts nothing")
    }
    fn get_ciphertext_size(&self, _plaintext_size: usize) -> usize {
        unreachable!("the reader encrypts nothing")
    }
    fn get_confidentiality_limit(&self) -> QuicPacketCount {
        unreachable!("the reader encrypts nothing")
    }
    fn get_key(&self) -> &[u8] {
        unreachable!("the reader encrypts nothing")
    }
}

/// How far a packet's callbacks have come.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    Idle,
    Packet,
    PublicHeader,
    Header,
    Decrypted,
    Frames,
    /// A Version Negotiation, Retry, stateless reset or complete packet.
    Done,
    /// The visitor stopped the packet.
    Stopped,
    Undecryptable,
    Failed,
}

/// What a packet's public header said, which its later callbacks repeat.
struct PublicHeader {
    form: PacketHeaderFormat,
    long_packet_type: QuicLongHeaderType,
    destination_connection_id: QuicConnectionId,
    source_connection_id: QuicConnectionId,
}

/// Checks what the framer reports against the packet it reads.
struct Checker<'d> {
    settings: Settings,
    log: Log,
    /// The current 1-RTT keys' generation, and the newest the framer was given.
    generation: u64,
    newest: u64,
    /// The datagram, and where in it the packet being read starts.
    datagram: &'d [u8],
    start: usize,
    stage: Stage,
    errors: usize,
    header: Option<PublicHeader>,
    packet_number: Option<QuicPacketNumber>,
    /// Where in the datagram the coalesced packet reported starts.
    coalesced: Option<usize>,
    /// The log's length when the packet started.
    logged: usize,
    decrypted: Option<EncryptionLevel>,
    frames_read: bool,
    frames: Vec<String>,
}

impl<'d> Checker<'d> {
    fn new(settings: Settings, log: Log) -> Self {
        Self {
            settings,
            log,
            generation: 0,
            newest: 0,
            datagram: &[],
            start: 0,
            stage: Stage::Idle,
            errors: 0,
            header: None,
            packet_number: None,
            coalesced: None,
            logged: 0,
            decrypted: None,
            frames_read: false,
            frames: Vec::new(),
        }
    }

    /// Readies the checker for the packet at `start` in `datagram`.
    fn begin(&mut self, datagram: &'d [u8], start: usize) {
        self.datagram = datagram;
        self.start = start;
        self.stage = Stage::Idle;
        self.errors = 0;
        self.header = None;
        self.packet_number = None;
        self.coalesced = None;
        self.logged = self.log.borrow().len();
        self.decrypted = None;
        self.frames_read = false;
        self.frames.clear();
    }

    fn packet(&self) -> &'d [u8] {
        &self.datagram[self.start..]
    }

    fn header(&self) -> &PublicHeader {
        self.header.as_ref().expect("the public header was read")
    }

    fn short_header(&self) -> bool {
        self.header().form == PacketHeaderFormat::IETF_QUIC_SHORT_HEADER_PACKET
    }

    fn advance(&mut self, from: &[Stage], to: Stage, callback: &str) {
        assert!(from.contains(&self.stage), "{callback} at {:?}", self.stage);
        self.stage = to;
    }

    /// The offsets in the packet of the bytes at `addresses`, which lie in it.
    fn offsets(&self, addresses: Range<usize>) -> Range<usize> {
        let packet = self.packet().as_ptr_range();
        let packet = packet.start as usize..packet.end as usize;
        assert!(
            packet.start <= addresses.start && addresses.end <= packet.end,
            "{addresses:x?} outside the packet at {packet:x?}"
        );
        addresses.start - packet.start..addresses.end - packet.start
    }

    fn offsets_of(&self, data: &[u8]) -> Range<usize> {
        let addresses = data.as_ptr_range();
        self.offsets(addresses.start as usize..addresses.end as usize)
    }

    /// The level the packet's header names.
    fn level(&self) -> EncryptionLevel {
        let header = self.header();
        match (header.form, header.long_packet_type) {
            (PacketHeaderFormat::IETF_QUIC_SHORT_HEADER_PACKET, _) => {
                EncryptionLevel::ENCRYPTION_FORWARD_SECURE
            }
            (_, QuicLongHeaderType::INITIAL) => EncryptionLevel::ENCRYPTION_INITIAL,
            (_, QuicLongHeaderType::HANDSHAKE) => EncryptionLevel::ENCRYPTION_HANDSHAKE,
            (_, QuicLongHeaderType::ZERO_RTT_PROTECTED) => EncryptionLevel::ENCRYPTION_ZERO_RTT,
            (form, long_packet_type) => {
                panic!("a {form:?} {long_packet_type:?} packet has no level")
            }
        }
    }

    /// Where the packet's protected bytes end, checked against `end`: at the coalesced packet, at the datagram's
    /// end for a short header, and within it for a long header's Length.
    fn check_protected_end(&self, end: usize, what: &str) {
        match self.coalesced {
            Some(coalesced) => assert_eq!(
                coalesced - self.start,
                end,
                "{what} ends at the coalesced packet"
            ),
            None if self.short_header() => {
                assert_eq!(self.packet().len(), end, "{what} ends the datagram")
            }
            None => assert!(end <= self.packet().len()),
        }
    }

    fn check_header(&self, header: &QuicPacketHeader<'_>) {
        let public_header = self.header();
        assert_eq!(public_header.form, header.form);
        assert_eq!(public_header.long_packet_type, header.long_packet_type);
        assert_eq!(
            public_header.destination_connection_id,
            header.destination_connection_id
        );
        assert!(header.packet_number.is_initialized());
    }

    /// Checks the decryption the packet's Decrypter logged at `level`.
    fn check_decryption(&self, entry: &Decryption, level: EncryptionLevel) {
        assert_eq!(level, entry.level, "opened by another level's keys");
        let packet = self.packet();
        let associated_data = &entry.associated_data;
        let ciphertext = self.offsets(entry.ciphertext.clone());
        assert_eq!(
            associated_data.len(),
            ciphertext.start,
            "the ciphertext follows the header"
        );
        self.check_protected_end(ciphertext.end, "the ciphertext");
        let type_bits = if self.short_header() { 0x1f } else { 0x0f };
        assert_eq!(
            0,
            (associated_data[0] ^ packet[0]) & !type_bits,
            "header protection set a fixed bit"
        );
        let packet_number_length = usize::from(associated_data[0] & 3) + 1;
        let packet_number_start = associated_data
            .len()
            .checked_sub(packet_number_length)
            .expect("the associated data holds the packet number");
        assert_eq!(
            associated_data[1..packet_number_start],
            packet[1..packet_number_start],
            "header protection changed the header past the first byte"
        );
        if level != EncryptionLevel::ENCRYPTION_INITIAL {
            assert_eq!(
                associated_data[..],
                packet[..associated_data.len()],
                "a mask of zeros changed the header"
            );
        }
        if level != EncryptionLevel::ENCRYPTION_FORWARD_SECURE || !self.settings.key_update {
            assert_eq!(0, entry.generation, "keys updated without key updates");
            return;
        }
        let key_phase = associated_data[0] & FLAGS_KEY_PHASE_BIT != 0;
        assert_eq!(
            key_phase,
            entry.generation % 2 == 1,
            "opened by the other key phase's keys"
        );
        assert!(
            self.generation <= entry.generation + 1 && entry.generation <= self.generation + 1,
            "generation {} opened a packet at generation {}",
            entry.generation,
            self.generation
        );
    }

    /// The last decryption logged, this packet's.
    fn decryption(&self) -> std::cell::Ref<'_, Decryption> {
        std::cell::Ref::map(self.log.borrow(), |log| {
            log.last().expect("a decryption was logged")
        })
    }

    /// Records a frame the frame reader read.
    fn read(&mut self, frame: String) -> bool {
        assert_eq!(
            Stage::Frames,
            self.stage,
            "{frame} outside a packet's frames"
        );
        self.frames.push(frame);
        true
    }

    /// Checks how process_packet ended, which returned `ok`, and the frames read against the frame reader's.
    fn end(&self, ok: bool, framer: &QuicFramer) {
        assert!(
            self.errors <= 2 && (self.errors < 2 || self.decrypted.is_some()),
            "{} errors",
            self.errors
        );
        let decryptions = self.log.borrow().len() - self.logged;
        assert_eq!(
            usize::from(self.decrypted.is_some()),
            decryptions,
            "the decryptions logged"
        );
        assert!(self.newest <= self.generation + 1);
        let retry = self
            .header
            .as_ref()
            .is_some_and(|header| header.long_packet_type == QuicLongHeaderType::RETRY);
        let detail = framer.detailed_error();
        match (ok, self.errors, self.stage) {
            (true, 0, Stage::Done | Stage::Stopped) => {}
            (true, 0, Stage::PublicHeader) => {
                assert!(retry && self.settings.drop_retry, "succeeded at a header")
            }
            (false, 0, Stage::PublicHeader) => assert!(
                retry
                    && matches!(
                        detail,
                        "Retry packet too short to parse integrity tag."
                            | "Failed to read retry token."
                    ),
                "failed at a header with no error raised: {detail}"
            ),
            (false, 0, Stage::Stopped) => {
                assert_eq!(STOP_HEADER, self.settings.stop);
                assert_eq!(
                    "Visitor asked to stop processing of unauthenticated header.",
                    detail
                );
            }
            (false, 1.., Stage::Failed) => {}
            (ok, errors, stage) => {
                panic!("returned {ok} at {stage:?} with {errors} errors raised: {detail}")
            }
        }
        if !self.frames_read {
            return;
        }
        let level = self
            .decrypted
            .expect("frames are read from a decrypted packet");
        let decryption = self.decryption();
        let mut direct = Checker::new(self.settings, Log::default());
        direct.stage = Stage::Frames;
        let mut direct_framer = framer_for(self.settings);
        let direct_ok = direct_framer.process_ietf_frame_data(
            &mut direct,
            &mut QuicDataReader::new(&decryption.plaintext),
            level,
            level,
        );
        assert_eq!(
            direct.frames, self.frames,
            "the frames read from the plaintext"
        );
        assert_eq!(direct_ok, ok);
        if !ok {
            assert_eq!(direct_framer.error(), framer.error());
            assert_eq!(direct_framer.detailed_error(), framer.detailed_error());
        }
    }

    /// Whether QuicConnection closes on what the packet raised: an error once it decrypted.
    fn closes(&self) -> bool {
        self.errors > 0 && self.decrypted.is_some()
    }
}

impl QuicFramerVisitorInterface for Checker<'_> {
    fn on_error(&mut self, framer: &QuicFramer) {
        assert_ne!(Stage::Idle, self.stage, "an error before the packet");
        assert_ne!(QuicErrorCode::QUIC_NO_ERROR, framer.error());
        assert!(
            !framer.detailed_error().is_empty(),
            "an error without detail"
        );
        self.errors += 1;
        self.stage = Stage::Failed;
    }
    fn on_protocol_version_mismatch(&mut self, received_version: ParsedQuicVersion) -> bool {
        self.advance(
            &[Stage::PublicHeader],
            Stage::Stopped,
            "on_protocol_version_mismatch",
        );
        assert_eq!(
            Perspective::IS_SERVER,
            self.settings.perspective,
            "a client read another version"
        );
        assert_ne!(ParsedQuicVersion::rfc_v1(), received_version);
        // QuicConnection's answer: a server drops a packet of another version.
        false
    }
    fn on_packet(&mut self) {
        self.advance(&[Stage::Idle], Stage::Packet, "on_packet");
    }
    fn on_version_negotiation_packet(&mut self, packet: &QuicVersionNegotiationPacket) {
        self.advance(
            &[Stage::PublicHeader],
            Stage::Done,
            "on_version_negotiation_packet",
        );
        assert_eq!(Perspective::IS_CLIENT, self.settings.perspective);
        assert_eq!(self.header().source_connection_id, packet.connection_id);
        assert!(4 * packet.versions.len() <= self.packet().len());
    }
    fn on_retry_packet(
        &mut self,
        original_connection_id: QuicConnectionId,
        new_connection_id: QuicConnectionId,
        retry_token: &[u8],
        retry_integrity_tag: &[u8],
        retry_without_tag: &[u8],
    ) {
        self.advance(&[Stage::PublicHeader], Stage::Done, "on_retry_packet");
        assert_eq!(Perspective::IS_CLIENT, self.settings.perspective);
        assert!(!self.settings.drop_retry);
        assert!(original_connection_id.is_empty());
        assert_eq!(self.header().source_connection_id, new_connection_id);
        let without_tag = self.offsets_of(retry_without_tag);
        let tag = self.offsets_of(retry_integrity_tag);
        let token = self.offsets_of(retry_token);
        assert_eq!(0, without_tag.start);
        assert_eq!((without_tag.end, self.packet().len()), (tag.start, tag.end));
        assert_eq!(RETRY_INTEGRITY_TAG_LENGTH, tag.len());
        assert_eq!(
            without_tag.end, token.end,
            "the token ends where the tag starts"
        );
    }
    fn on_unauthenticated_public_header(&mut self, header: &QuicPacketHeader<'_>) -> bool {
        let stop = self.settings.stop == STOP_PUBLIC_HEADER;
        let to = if stop {
            Stage::Stopped
        } else {
            Stage::PublicHeader
        };
        self.advance(&[Stage::Packet], to, "on_unauthenticated_public_header");
        self.header = Some(PublicHeader {
            form: header.form,
            long_packet_type: header.long_packet_type,
            destination_connection_id: header.destination_connection_id.clone(),
            source_connection_id: header.source_connection_id.clone(),
        });
        !stop
    }
    fn on_unauthenticated_header(&mut self, header: &QuicPacketHeader<'_>) -> bool {
        let stop = self.settings.stop == STOP_HEADER;
        let to = if stop { Stage::Stopped } else { Stage::Header };
        self.advance(&[Stage::PublicHeader], to, "on_unauthenticated_header");
        self.check_header(header);
        self.packet_number = Some(header.packet_number);
        !stop
    }
    fn on_decrypted_packet(&mut self, length: usize, level: EncryptionLevel) {
        self.advance(&[Stage::Header], Stage::Decrypted, "on_decrypted_packet");
        assert_eq!(self.packet().len(), length, "the decrypted packet's length");
        assert_eq!(self.level(), level, "decrypted at another level");
        self.check_decryption(&self.decryption(), level);
        self.decrypted = Some(level);
    }
    fn on_packet_header(&mut self, header: &QuicPacketHeader<'_>) -> bool {
        let stop = self.settings.stop == STOP_PACKET_HEADER;
        let to = if stop { Stage::Stopped } else { Stage::Frames };
        self.advance(&[Stage::Decrypted], to, "on_packet_header");
        self.check_header(header);
        assert!(
            self.packet().len() as u64 <= MAX_INCOMING_PACKET_SIZE,
            "a {}-byte packet's frames reached",
            self.packet().len()
        );
        assert_eq!(self.packet_number, Some(header.packet_number));
        self.frames_read = !stop;
        !stop
    }
    fn on_coalesced_packet(&mut self, packet: &QuicEncryptedPacket<'_>) {
        assert_eq!(
            Stage::PublicHeader,
            self.stage,
            "a coalesced packet after the public header"
        );
        assert!(self.coalesced.is_none(), "two coalesced packets");
        let offsets = self.offsets_of(packet.data());
        assert!(
            0 < offsets.start && offsets.end == self.packet().len(),
            "a coalesced packet at {offsets:?}"
        );
        let mut reader = QuicDataReader::new(packet.data());
        let coalesced = parse_public_header(
            &mut reader,
            self.settings.destination_connection_id_length(),
        )
        .expect("a coalesced packet's header reads");
        assert_eq!(
            self.header().destination_connection_id.data(),
            coalesced.destination_connection_id,
            "a coalesced packet to another connection ID"
        );
        self.coalesced = Some(self.start + offsets.start);
    }
    fn on_undecryptable_packet(
        &mut self,
        packet: &QuicEncryptedPacket<'_>,
        decryption_level: EncryptionLevel,
        has_decryption_key: bool,
    ) {
        let from: &[Stage] = if self.decrypted.is_some() {
            &[Stage::Failed]
        } else {
            &[Stage::PublicHeader, Stage::Header]
        };
        self.advance(from, Stage::Undecryptable, "on_undecryptable_packet");
        assert_eq!(self.level(), decryption_level);
        assert_eq!(
            self.settings.has_decrypter(decryption_level),
            has_decryption_key
        );
        let offsets = self.offsets_of(packet.data());
        assert_eq!(
            0, offsets.start,
            "an undecryptable packet starts the packet"
        );
        self.check_protected_end(offsets.end, "an undecryptable packet");
    }
    fn on_stream_frame(&mut self, frame: &QuicStreamFrame<'_>) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_crypto_frame(&mut self, frame: &QuicCryptoFrame<'_>) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_ack_frame_start(
        &mut self,
        largest_acked: QuicPacketNumber,
        ack_delay_time: QuicTimeDelta,
    ) -> bool {
        self.read(format!("ACK {largest_acked:?} {ack_delay_time:?}"))
    }
    fn on_ack_range(&mut self, start: QuicPacketNumber, end: QuicPacketNumber) -> bool {
        self.read(format!("ACK range {start:?} {end:?}"))
    }
    fn on_ack_frame_end(
        &mut self,
        start: QuicPacketNumber,
        ecn_counts: &Option<QuicEcnCounts>,
    ) -> bool {
        self.read(format!("ACK end {start:?} {ecn_counts:?}"))
    }
    fn on_padding_frame(&mut self, frame: &QuicPaddingFrame) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_ping_frame(&mut self, frame: &QuicPingFrame) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_rst_stream_frame(&mut self, frame: &QuicRstStreamFrame) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_connection_close_frame(&mut self, frame: &QuicConnectionCloseFrame) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_stop_sending_frame(&mut self, frame: &QuicStopSendingFrame) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_path_challenge_frame(&mut self, frame: &QuicPathChallengeFrame) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_path_response_frame(&mut self, frame: &QuicPathResponseFrame) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_window_update_frame(&mut self, frame: &QuicWindowUpdateFrame) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_blocked_frame(&mut self, frame: &QuicBlockedFrame) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_new_connection_id_frame(&mut self, frame: &QuicNewConnectionIdFrame) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_retire_connection_id_frame(&mut self, frame: &QuicRetireConnectionIdFrame) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_new_token_frame(&mut self, frame: &QuicNewTokenFrame) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_datagram_frame(&mut self, frame: &QuicDatagramFrame<'_>) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_handshake_done_frame(&mut self, frame: &QuicHandshakeDoneFrame) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_ack_frequency_frame(&mut self, frame: &QuicAckFrequencyFrame) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_immediate_ack_frame(&mut self, frame: &QuicImmediateAckFrame) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_reset_stream_at_frame(&mut self, frame: &QuicResetStreamAtFrame) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_packet_complete(&mut self) {
        self.advance(&[Stage::Frames], Stage::Done, "on_packet_complete");
    }
    fn is_valid_stateless_reset_token(&self, token: &StatelessResetToken) -> bool {
        assert!(
            matches!(self.stage, Stage::PublicHeader | Stage::Header),
            "a reset token at {:?}",
            self.stage
        );
        assert_eq!(Perspective::IS_CLIENT, self.settings.perspective);
        assert!(self.short_header());
        let packet = self.packet();
        assert_eq!(
            &packet[packet.len() - STATELESS_RESET_TOKEN_LENGTH..],
            token,
            "the packet's last bytes"
        );
        self.settings.any_reset_token
    }
    fn on_authenticated_ietf_stateless_reset_packet(&mut self) {
        let from = [Stage::PublicHeader, Stage::Header];
        self.advance(
            &from,
            Stage::Done,
            "on_authenticated_ietf_stateless_reset_packet",
        );
        assert!(self.settings.any_reset_token);
    }
    fn on_max_streams_frame(&mut self, frame: &QuicMaxStreamsFrame) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_streams_blocked_frame(&mut self, frame: &QuicStreamsBlockedFrame) -> bool {
        self.read(format!("{frame:?}"))
    }
    fn on_key_update(&mut self, reason: KeyUpdateReason) {
        assert_eq!(
            Stage::Decrypted,
            self.stage,
            "a key update at {:?}",
            self.stage
        );
        assert_eq!(KeyUpdateReason::kRemote, reason);
        let generation = self.decryption().generation;
        assert_eq!(
            self.generation + 1,
            generation,
            "an update to keys that did not open the packet"
        );
        self.generation = generation;
    }
    fn on_decrypted_first_packet_in_key_phase(&mut self) {
        assert_eq!(
            Stage::Decrypted,
            self.stage,
            "a key phase's first packet at {:?}",
            self.stage
        );
        assert!(self.settings.key_update && self.short_header());
        assert_eq!(self.generation, self.decryption().generation);
    }
    fn advance_keys_and_create_current_one_rtt_decrypter(
        &mut self,
    ) -> Option<Box<dyn QuicDecrypter>> {
        assert_eq!(
            Stage::Header,
            self.stage,
            "the next keys asked for at {:?}",
            self.stage
        );
        assert!(self.settings.key_update && self.short_header());
        assert_eq!(
            self.generation, self.newest,
            "the next keys asked for twice"
        );
        self.newest += 1;
        Some(Box::new(Decrypter {
            level: EncryptionLevel::ENCRYPTION_FORWARD_SECURE,
            generation: self.newest,
            aead: None,
            log: self.log.clone(),
        }))
    }
    fn create_current_one_rtt_encrypter(&mut self) -> Option<Box<dyn QuicEncrypter>> {
        assert_eq!(
            Stage::Decrypted,
            self.stage,
            "a key update at {:?}",
            self.stage
        );
        Some(Box::new(Unused))
    }
}

/// An RFCv1 framer as `settings` configure it, with no decrypters.
fn framer_for(settings: Settings) -> QuicFramer {
    let mut framer = QuicFramer::new(
        vec![ParsedQuicVersion::rfc_v1()],
        settings.perspective,
        QUIC_DEFAULT_CONNECTION_ID_LENGTH,
    );
    if settings.multiple_packet_number_spaces {
        framer.enable_multiple_packet_number_spaces_support();
    }
    framer.set_key_update_support_for_connection(settings.key_update);
    if settings.perspective == Perspective::IS_CLIENT {
        framer.set_expected_client_connection_id_length(settings.client_connection_id_length);
    }
    framer.set_drop_incoming_retry_packets(settings.drop_retry);
    framer
}

fuzz_target!(|input: &[u8]| {
    let [flags, decrypters, datagrams @ ..] = input else {
        return;
    };
    let mut datagrams = datagrams;
    let settings = Settings::new(*flags, *decrypters);
    let log = Log::default();
    let mut framer = framer_for(settings);
    for level in LEVELS
        .into_iter()
        .filter(|&level| settings.has_decrypter(level))
    {
        let aead = (level == EncryptionLevel::ENCRYPTION_INITIAL).then(|| {
            let connection_id = QuicConnectionId::new(&RFC9001_CONNECTION_ID);
            create_initial_obfuscators(
                settings.perspective,
                ParsedQuicVersion::rfc_v1(),
                &connection_id,
            )
            .expect("RFCv1 has Initial keys")
            .decrypter
        });
        let log = log.clone();
        framer.install_decrypter(
            level,
            Box::new(Decrypter {
                level,
                generation: 0,
                aead,
                log,
            }),
        );
    }
    let mut checker = Checker::new(settings, log);
    while let [high, low, rest @ ..] = datagrams {
        let length = usize::from(u16::from_be_bytes([*high, *low])).min(rest.len());
        let (datagram, tail) = rest.split_at(length);
        datagrams = tail;
        // QuicChromiumPacketReader ignores an empty datagram.
        if datagram.is_empty() {
            continue;
        }
        let mut starts = VecDeque::from([0]);
        while let Some(start) = starts.pop_front() {
            checker.begin(datagram, start);
            let ok =
                framer.process_packet(&mut checker, &QuicEncryptedPacket::new(&datagram[start..]));
            checker.end(ok, &framer);
            if checker.closes() {
                return;
            }
            starts.extend(checker.coalesced);
        }
    }
});
