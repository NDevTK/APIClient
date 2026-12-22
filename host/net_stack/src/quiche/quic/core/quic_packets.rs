//! quiche/quic/core/quic_packets.cc at ac027f30: a packet's header, its bytes before and after encryption, and a
//! serialized packet with its frames. A buffer quiche owns or borrows by an owns_buffer flag is a Cow here, so
//! release_encrypted_buffer is the Cow's drop; and a frame owns its ACK frame, so has_ack_frame_copy, which told
//! quiche's destructor whether it could delete one, has no counterpart.
//! Not ported, as Chrome's client never carries them: what only gQUIC has (QuicPublicResetPacket, the header's
//! reset_flag and the diversification nonce, read and written only under a version that is not IETF QUIC, and
//! SerializedPacket's has_stop_waiting); SCONE's is_scone_header and has_scone_packet, since nothing in net/quic
//! calls QuicConfig::set_parse_scone_packets; and the dispatcher's ReceivedPacketInfo and DispatcherSentPacket.

use std::borrow::Cow;
use std::fmt;

use super::frames::quic_frame::QuicFrames;
use super::quic_connection_id::{QuicConnectionId, QuicConnectionIdIncluded};
use super::quic_constants::{
    CONNECTION_ID_LENGTH_SIZE, ECN_MASK, PACKET_HEADER_TYPE_SIZE, QUIC_VERSION_SIZE,
};
use super::quic_packet_number::QuicPacketNumber;
use super::quic_time::QuicTime;
use super::quic_types::{
    EncryptionLevel, IsHandshake, PacketHeaderFormat, Perspective, QuicByteCount, QuicEcnCodepoint,
    QuicLongHeaderType, QuicPacketLength, QuicPacketNumberLength, STATELESS_RESET_TOKEN_LENGTH,
    SerializedPacketFate, StatelessResetToken, TransmissionType, quic_long_header_type_to_string,
};
use super::quic_versions::{
    ParsedQuicVersion, ParsedQuicVersionVector, QuicTransportVersion,
    parsed_quic_version_to_string, unsupported_quic_version, version_is_ietf_quic,
};
use crate::quiche::common::quiche_endian::QuicheVariableLengthIntegerLength;
use crate::quiche::quic::platform::api::quic_socket_address::QuicSocketAddress;

/// GetServerConnectionIdAsRecipient: the destination connection ID when `perspective` is the server's, the source
/// connection ID when it is the client's.
pub fn get_server_connection_id_as_recipient<'h>(
    header: &'h QuicPacketHeader<'_>,
    perspective: Perspective,
) -> &'h QuicConnectionId {
    match perspective {
        Perspective::IS_SERVER => &header.destination_connection_id,
        Perspective::IS_CLIENT => &header.source_connection_id,
    }
}

/// GetClientConnectionIdAsRecipient: the destination connection ID when `perspective` is the client's, the source
/// connection ID when it is the server's.
pub fn get_client_connection_id_as_recipient<'h>(
    header: &'h QuicPacketHeader<'_>,
    perspective: Perspective,
) -> &'h QuicConnectionId {
    match perspective {
        Perspective::IS_CLIENT => &header.destination_connection_id,
        Perspective::IS_SERVER => &header.source_connection_id,
    }
}

/// GetServerConnectionIdAsSender: the destination connection ID when `perspective` is the client's, the source
/// connection ID when it is the server's.
pub fn get_server_connection_id_as_sender<'h>(
    header: &'h QuicPacketHeader<'_>,
    perspective: Perspective,
) -> &'h QuicConnectionId {
    match perspective {
        Perspective::IS_CLIENT => &header.destination_connection_id,
        Perspective::IS_SERVER => &header.source_connection_id,
    }
}

/// GetServerConnectionIdIncludedAsSender: whether the server's connection ID is in a header `perspective` sends.
pub fn get_server_connection_id_included_as_sender(
    header: &QuicPacketHeader<'_>,
    perspective: Perspective,
) -> QuicConnectionIdIncluded {
    match perspective {
        Perspective::IS_CLIENT => header.destination_connection_id_included,
        Perspective::IS_SERVER => header.source_connection_id_included,
    }
}

/// GetClientConnectionIdAsSender: the source connection ID when `perspective` is the client's, the destination
/// connection ID when it is the server's.
pub fn get_client_connection_id_as_sender<'h>(
    header: &'h QuicPacketHeader<'_>,
    perspective: Perspective,
) -> &'h QuicConnectionId {
    match perspective {
        Perspective::IS_CLIENT => &header.source_connection_id,
        Perspective::IS_SERVER => &header.destination_connection_id,
    }
}

/// GetClientConnectionIdIncludedAsSender: whether the client's connection ID is in a header `perspective` sends.
pub fn get_client_connection_id_included_as_sender(
    header: &QuicPacketHeader<'_>,
    perspective: Perspective,
) -> QuicConnectionIdIncluded {
    match perspective {
        Perspective::IS_CLIENT => header.source_connection_id_included,
        Perspective::IS_SERVER => header.destination_connection_id_included,
    }
}

/// GetIncludedConnectionIdLength: how many of `connection_id`'s bytes go on the wire.
pub fn get_included_connection_id_length(
    connection_id: &QuicConnectionId,
    connection_id_included: QuicConnectionIdIncluded,
) -> u8 {
    match connection_id_included {
        QuicConnectionIdIncluded::CONNECTION_ID_PRESENT => connection_id.length(),
        QuicConnectionIdIncluded::CONNECTION_ID_ABSENT => 0,
    }
}

/// GetIncludedDestinationConnectionIdLength.
pub fn get_included_destination_connection_id_length(header: &QuicPacketHeader<'_>) -> u8 {
    get_included_connection_id_length(
        &header.destination_connection_id,
        header.destination_connection_id_included,
    )
}

/// GetIncludedSourceConnectionIdLength.
pub fn get_included_source_connection_id_length(header: &QuicPacketHeader<'_>) -> u8 {
    get_included_connection_id_length(
        &header.source_connection_id,
        header.source_connection_id_included,
    )
}

/// GetPacketHeaderSize: the bytes of `header` on the wire.
pub fn get_packet_header_size(
    version: QuicTransportVersion,
    header: &QuicPacketHeader<'_>,
) -> usize {
    get_packet_header_size_with_lengths(
        version,
        get_included_destination_connection_id_length(header),
        get_included_source_connection_id_length(header),
        header.version_flag,
        header.packet_number_length,
        header.retry_token_length_length,
        header.retry_token.len() as QuicByteCount,
        header.length_length,
    )
}

/// GetPacketHeaderSize over the header's lengths: a long header (RFC 9000 §17.2 Long Header Packets) when it
/// includes the version, a short one otherwise. `version` is IETF QUIC's, the only kind this port runs.
#[allow(clippy::too_many_arguments)]
pub fn get_packet_header_size_with_lengths(
    version: QuicTransportVersion,
    destination_connection_id_length: u8,
    source_connection_id_length: u8,
    include_version: bool,
    packet_number_length: QuicPacketNumberLength,
    retry_token_length_length: QuicheVariableLengthIntegerLength,
    retry_token_length: QuicByteCount,
    length_length: QuicheVariableLengthIntegerLength,
) -> usize {
    debug_assert!(
        version_is_ietf_quic(version),
        "{version:?} is not IETF QUIC, whose headers alone are ported"
    );
    let packet_number_length = packet_number_length as usize;
    if include_version {
        let retry_token_length =
            usize::try_from(retry_token_length).expect("a retry token fits in memory");
        return PACKET_HEADER_TYPE_SIZE
            + CONNECTION_ID_LENGTH_SIZE
            + usize::from(destination_connection_id_length)
            + CONNECTION_ID_LENGTH_SIZE
            + usize::from(source_connection_id_length)
            + packet_number_length
            + QUIC_VERSION_SIZE
            + usize::from(retry_token_length_length.0)
            + retry_token_length
            + usize::from(length_length.0);
    }
    PACKET_HEADER_TYPE_SIZE + usize::from(destination_connection_id_length) + packet_number_length
}

/// GetStartOfEncryptedData: where a packet's protected payload starts, right after its header.
pub fn get_start_of_encrypted_data(
    version: QuicTransportVersion,
    header: &QuicPacketHeader<'_>,
) -> usize {
    get_packet_header_size(version, header)
}

/// GetStartOfEncryptedData over the header's lengths.
#[allow(clippy::too_many_arguments)]
pub fn get_start_of_encrypted_data_with_lengths(
    version: QuicTransportVersion,
    destination_connection_id_length: u8,
    source_connection_id_length: u8,
    include_version: bool,
    packet_number_length: QuicPacketNumberLength,
    retry_token_length_length: QuicheVariableLengthIntegerLength,
    retry_token_length: QuicByteCount,
    length_length: QuicheVariableLengthIntegerLength,
) -> usize {
    get_packet_header_size_with_lengths(
        version,
        destination_connection_id_length,
        source_connection_id_length,
        include_version,
        packet_number_length,
        retry_token_length_length,
        retry_token_length,
        length_length,
    )
}

/// A packet's header, long or short (RFC 9000 §17 Packet Formats), as read or as to be written. `'a` is the
/// packet the retry token is borrowed from.
#[derive(Clone, Debug)]
pub struct QuicPacketHeader<'a> {
    pub destination_connection_id: QuicConnectionId,
    /// The packet's last 16 bytes, which a packet that fails to decrypt is checked against as a stateless reset;
    /// valid only while `has_possible_stateless_reset_token`.
    pub possible_stateless_reset_token: StatelessResetToken,
    pub packet_number: QuicPacketNumber,
    /// A short header's packet type is its packet number length.
    pub packet_number_length: QuicPacketNumberLength,
    pub form: PacketHeaderFormat,
    pub type_byte: u8,
    pub destination_connection_id_included: QuicConnectionIdIncluded,
    pub source_connection_id_included: QuicConnectionIdIncluded,
    /// Whether the header is long.
    pub version_flag: bool,
    pub has_possible_stateless_reset_token: bool,
    /// A short header's latency spin bit (RFC 9000 §17.4 Latency Spin Bit).
    pub spin_bit: bool,
    pub version: ParsedQuicVersion,
    pub source_connection_id: QuicConnectionId,
    /// The length of the packet number and payload, carried only by Initial, 0-RTT and Handshake packets.
    pub remaining_packet_length: QuicByteCount,
    /// The token, carried only by Initial packets.
    pub retry_token: &'a [u8],
    pub long_packet_type: QuicLongHeaderType,
    /// The lengths of the Length field and of the token's length field, carried only by the long header packets
    /// that carry those fields.
    pub length_length: QuicheVariableLengthIntegerLength,
    pub retry_token_length_length: QuicheVariableLengthIntegerLength,
}

impl Default for QuicPacketHeader<'_> {
    fn default() -> Self {
        Self {
            destination_connection_id: QuicConnectionId::default(),
            possible_stateless_reset_token: [0; STATELESS_RESET_TOKEN_LENGTH],
            packet_number: QuicPacketNumber::default(),
            packet_number_length: QuicPacketNumberLength::PACKET_4BYTE_PACKET_NUMBER,
            form: PacketHeaderFormat::GOOGLE_QUIC_Q043_PACKET,
            type_byte: 0,
            destination_connection_id_included: QuicConnectionIdIncluded::CONNECTION_ID_PRESENT,
            source_connection_id_included: QuicConnectionIdIncluded::CONNECTION_ID_ABSENT,
            version_flag: false,
            has_possible_stateless_reset_token: false,
            spin_bit: false,
            version: unsupported_quic_version(),
            source_connection_id: QuicConnectionId::default(),
            remaining_packet_length: 0,
            retry_token: &[],
            long_packet_type: QuicLongHeaderType::INITIAL,
            length_length: QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0,
            retry_token_length_length:
                QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0,
        }
    }
}

/// Every field equal, the retry token by its bytes; two headers without a packet number have equal ones.
impl PartialEq for QuicPacketHeader<'_> {
    fn eq(&self, other: &Self) -> bool {
        let packet_numbers_equal = match (
            self.packet_number.is_initialized(),
            other.packet_number.is_initialized(),
        ) {
            (false, false) => true,
            (true, true) => self.packet_number == other.packet_number,
            _ => false,
        };
        self.destination_connection_id == other.destination_connection_id
            && self.destination_connection_id_included == other.destination_connection_id_included
            && self.source_connection_id == other.source_connection_id
            && self.source_connection_id_included == other.source_connection_id_included
            && self.version_flag == other.version_flag
            && self.has_possible_stateless_reset_token == other.has_possible_stateless_reset_token
            && self.packet_number_length == other.packet_number_length
            && self.type_byte == other.type_byte
            && self.version == other.version
            && packet_numbers_equal
            && self.form == other.form
            && self.long_packet_type == other.long_packet_type
            && self.possible_stateless_reset_token == other.possible_stateless_reset_token
            && self.spin_bit == other.spin_bit
            && self.retry_token_length_length == other.retry_token_length_length
            && self.retry_token == other.retry_token
            && self.length_length == other.length_length
            && self.remaining_packet_length == other.remaining_packet_length
    }
}

/// quiche's operator<<. A long header's type prints by QuicUtils::QuicLongHeaderTypetoString, whose names are
/// QuicLongHeaderTypeToString's.
impl fmt::Display for QuicPacketHeader<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let presence = |included| match included {
            QuicConnectionIdIncluded::CONNECTION_ID_PRESENT => "present",
            QuicConnectionIdIncluded::CONNECTION_ID_ABSENT => "absent",
        };
        write!(
            f,
            "{{ destination_connection_id: {} ({}), source_connection_id: {} ({}), packet_number_length: {}, \
             version_flag: {}",
            self.destination_connection_id,
            presence(self.destination_connection_id_included),
            self.source_connection_id,
            presence(self.source_connection_id_included),
            self.packet_number_length as u8,
            u8::from(self.version_flag)
        )?;
        if self.version_flag {
            write!(
                f,
                ", version: {}",
                parsed_quic_version_to_string(self.version)
            )?;
            if self.long_packet_type != QuicLongHeaderType::INVALID_PACKET_TYPE {
                write!(
                    f,
                    ", long_packet_type: {}",
                    quic_long_header_type_to_string(self.long_packet_type)
                )?;
            }
            if self.retry_token_length_length.0 != 0 {
                write!(
                    f,
                    ", retry_token_length_length: {}",
                    self.retry_token_length_length.0
                )?;
            }
            if !self.retry_token.is_empty() {
                write!(f, ", retry_token_length: {}", self.retry_token.len())?;
            }
            if self.length_length.0 != 0 {
                write!(f, ", length_length: {}", self.length_length.0)?;
            }
            if self.remaining_packet_length != 0 {
                write!(
                    f,
                    ", remaining_packet_length: {}",
                    self.remaining_packet_length
                )?;
            }
        }
        writeln!(
            f,
            ", packet_number: {}, spin_bit: {} }}",
            self.packet_number,
            u8::from(self.spin_bit)
        )
    }
}

/// A Version Negotiation packet's connection ID and the versions it offers (RFC 9000 §17.2.1 Version Negotiation
/// Packet).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuicVersionNegotiationPacket {
    pub connection_id: QuicConnectionId,
    pub versions: ParsedQuicVersionVector,
}

impl QuicVersionNegotiationPacket {
    pub fn new(connection_id: QuicConnectionId) -> Self {
        Self {
            connection_id,
            versions: ParsedQuicVersionVector::new(),
        }
    }
}

/// QuicData: a packet's bytes, borrowed or owned.
#[derive(Debug)]
pub struct QuicData<'a> {
    buffer: Cow<'a, [u8]>,
}

impl<'a> QuicData<'a> {
    /// The bytes of `buffer`, borrowed from a slice or owned from a Vec.
    pub fn new(buffer: impl Into<Cow<'a, [u8]>>) -> Self {
        Self {
            buffer: buffer.into(),
        }
    }

    pub fn as_string_piece(&self) -> &[u8] {
        &self.buffer
    }

    pub fn data(&self) -> &[u8] {
        &self.buffer
    }

    pub fn length(&self) -> usize {
        self.buffer.len()
    }
}

/// A packet built and not yet encrypted, with the lengths of its header's fields.
#[derive(Debug)]
pub struct QuicPacket<'a> {
    data: QuicData<'a>,
    destination_connection_id_length: u8,
    source_connection_id_length: u8,
    includes_version: bool,
    packet_number_length: QuicPacketNumberLength,
    retry_token_length_length: QuicheVariableLengthIntegerLength,
    retry_token_length: QuicByteCount,
    length_length: QuicheVariableLengthIntegerLength,
}

impl<'a> QuicPacket<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        buffer: impl Into<Cow<'a, [u8]>>,
        destination_connection_id_length: u8,
        source_connection_id_length: u8,
        includes_version: bool,
        packet_number_length: QuicPacketNumberLength,
        retry_token_length_length: QuicheVariableLengthIntegerLength,
        retry_token_length: QuicByteCount,
        length_length: QuicheVariableLengthIntegerLength,
    ) -> Self {
        Self {
            data: QuicData::new(buffer),
            destination_connection_id_length,
            source_connection_id_length,
            includes_version,
            packet_number_length,
            retry_token_length_length,
            retry_token_length,
            length_length,
        }
    }

    /// The packet in `buffer` whose header is `header`; quiche ignores the version here too.
    pub fn from_header(
        _version: QuicTransportVersion,
        buffer: impl Into<Cow<'a, [u8]>>,
        header: &QuicPacketHeader<'_>,
    ) -> Self {
        Self::new(
            buffer,
            get_included_destination_connection_id_length(header),
            get_included_source_connection_id_length(header),
            header.version_flag,
            header.packet_number_length,
            header.retry_token_length_length,
            header.retry_token.len() as QuicByteCount,
            header.length_length,
        )
    }

    fn start_of_encrypted_data(&self, version: QuicTransportVersion) -> usize {
        get_start_of_encrypted_data_with_lengths(
            version,
            self.destination_connection_id_length,
            self.source_connection_id_length,
            self.includes_version,
            self.packet_number_length,
            self.retry_token_length_length,
            self.retry_token_length,
            self.length_length,
        )
    }

    /// The length of AssociatedData, which exceeds the packet's own when the packet is shorter than its header;
    /// EncryptPayload refuses such a packet.
    pub fn associated_data_length(&self, version: QuicTransportVersion) -> usize {
        self.start_of_encrypted_data(version)
    }

    /// The header, which packet protection authenticates as the AEAD's associated data. The packet is at least
    /// its header long.
    pub fn associated_data(&self, version: QuicTransportVersion) -> &[u8] {
        &self.data()[..self.start_of_encrypted_data(version)]
    }

    /// What follows the header, which packet protection encrypts. The packet is at least its header long.
    pub fn plaintext(&self, version: QuicTransportVersion) -> &[u8] {
        &self.data()[self.start_of_encrypted_data(version)..]
    }

    /// The packet's bytes to write to. A borrowed buffer is copied first, so a write never reaches the lender;
    /// quiche's one caller writes to a packet that owns its buffer.
    pub fn mutable_data(&mut self) -> &mut [u8] {
        self.data.buffer.to_mut()
    }
}

impl<'a> std::ops::Deref for QuicPacket<'a> {
    type Target = QuicData<'a>;
    fn deref(&self) -> &QuicData<'a> {
        &self.data
    }
}

/// A packet's bytes after encryption.
#[derive(Debug)]
pub struct QuicEncryptedPacket<'a> {
    data: QuicData<'a>,
}

impl<'a> QuicEncryptedPacket<'a> {
    /// The packet in `buffer`, borrowed from a slice or owned from a Vec.
    pub fn new(buffer: impl Into<Cow<'a, [u8]>>) -> Self {
        Self {
            data: QuicData::new(buffer),
        }
    }

    /// Clone: a copy that owns its buffer.
    pub fn clone_owned(&self) -> QuicEncryptedPacket<'static> {
        QuicEncryptedPacket::new(self.data().to_vec())
    }
}

impl<'a> std::ops::Deref for QuicEncryptedPacket<'a> {
    type Target = QuicData<'a>;
    fn deref(&self) -> &QuicData<'a> {
        &self.data
    }
}

/// quiche's operator<<: the length alone.
impl fmt::Display for QuicEncryptedPacket<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-byte data", self.length())
    }
}

/// A received encrypted packet, with when it arrived and what its IP header said.
#[derive(Debug)]
pub struct QuicReceivedPacket<'a> {
    packet: QuicEncryptedPacket<'a>,
    receipt_time: QuicTime,
    /// The IP TTL, or -1 when the socket did not report one.
    ttl: i32,
    /// The packet's headers as the socket read them, when it did.
    packet_headers: Option<Cow<'a, [u8]>>,
    /// The TOS byte of the IP header, when the socket reported it.
    tos: Option<u8>,
    /// The ECN codepoint, the TOS byte's low two bits.
    ecn_codepoint: QuicEcnCodepoint,
    /// The IPv6 flow label in host byte order, or 0.
    ipv6_flow_label: u32,
}

impl<'a> QuicReceivedPacket<'a> {
    pub fn new(buffer: impl Into<Cow<'a, [u8]>>, receipt_time: QuicTime) -> Self {
        Self::with_ttl(buffer, receipt_time, 0, true)
    }

    pub fn with_ttl(
        buffer: impl Into<Cow<'a, [u8]>>,
        receipt_time: QuicTime,
        ttl: i32,
        ttl_valid: bool,
    ) -> Self {
        Self::with_headers(buffer, receipt_time, ttl, ttl_valid, None)
    }

    pub fn with_headers(
        buffer: impl Into<Cow<'a, [u8]>>,
        receipt_time: QuicTime,
        ttl: i32,
        ttl_valid: bool,
        packet_headers: Option<Cow<'a, [u8]>>,
    ) -> Self {
        Self::with_ecn(
            buffer,
            receipt_time,
            ttl,
            ttl_valid,
            packet_headers,
            QuicEcnCodepoint::ECN_NOT_ECT,
        )
    }

    pub fn with_ecn(
        buffer: impl Into<Cow<'a, [u8]>>,
        receipt_time: QuicTime,
        ttl: i32,
        ttl_valid: bool,
        packet_headers: Option<Cow<'a, [u8]>>,
        ecn_codepoint: QuicEcnCodepoint,
    ) -> Self {
        Self::with_tos(
            buffer,
            receipt_time,
            ttl,
            ttl_valid,
            packet_headers,
            ecn_codepoint,
            None,
            0,
        )
    }

    /// The constructor every other one ends in. `ecn_codepoint` is the low two bits of `tos` when the socket
    /// reported the TOS byte.
    #[allow(clippy::too_many_arguments)]
    pub fn with_tos(
        buffer: impl Into<Cow<'a, [u8]>>,
        receipt_time: QuicTime,
        ttl: i32,
        ttl_valid: bool,
        packet_headers: Option<Cow<'a, [u8]>>,
        ecn_codepoint: QuicEcnCodepoint,
        tos: Option<u8>,
        ipv6_flow_label: u32,
    ) -> Self {
        debug_assert!(
            tos.is_none_or(|tos| tos & ECN_MASK == ecn_codepoint as u8),
            "TOS byte {tos:?} does not carry ECN codepoint {ecn_codepoint:?}"
        );
        Self {
            packet: QuicEncryptedPacket::new(buffer),
            receipt_time,
            ttl: if ttl_valid { ttl } else { -1 },
            packet_headers,
            tos,
            ecn_codepoint,
            ipv6_flow_label,
        }
    }

    /// Clone: a copy that owns its buffer and headers, with the receipt time, TTL and ECN codepoint. As in quiche,
    /// the TOS byte and the flow label are not copied.
    pub fn clone_owned(&self) -> QuicReceivedPacket<'static> {
        QuicReceivedPacket::with_ecn(
            self.data().to_vec(),
            self.receipt_time,
            self.ttl,
            self.ttl >= 0,
            self.packet_headers
                .as_deref()
                .map(|headers| Cow::Owned(headers.to_vec())),
            self.ecn_codepoint,
        )
    }

    pub fn receipt_time(&self) -> QuicTime {
        self.receipt_time
    }

    /// The TTL, or -1 when it was not valid.
    pub fn ttl(&self) -> i32 {
        self.ttl
    }

    pub fn packet_headers(&self) -> Option<&[u8]> {
        self.packet_headers.as_deref()
    }

    /// The length of the packet headers; 0 without them.
    pub fn headers_length(&self) -> usize {
        self.packet_headers.as_deref().map_or(0, <[u8]>::len)
    }

    pub fn ecn_codepoint(&self) -> QuicEcnCodepoint {
        self.ecn_codepoint
    }

    pub fn tos(&self) -> Option<u8> {
        self.tos
    }

    pub fn ipv6_flow_label(&self) -> u32 {
        self.ipv6_flow_label
    }
}

impl<'a> std::ops::Deref for QuicReceivedPacket<'a> {
    type Target = QuicEncryptedPacket<'a>;
    fn deref(&self) -> &QuicEncryptedPacket<'a> {
        &self.packet
    }
}

/// quiche's operator<<: the length alone.
impl fmt::Display for QuicReceivedPacket<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-byte data", self.length())
    }
}

/// A serialized, encrypted packet and what the connection records of it. The encrypted bytes are borrowed from
/// the buffer they were written to, or owned once copied.
#[derive(Debug)]
pub struct SerializedPacket<'a> {
    pub encrypted_buffer: Cow<'a, [u8]>,
    pub retransmittable_frames: QuicFrames<'a>,
    pub nonretransmittable_frames: QuicFrames<'a>,
    pub has_crypto_handshake: IsHandshake,
    pub packet_number: QuicPacketNumber,
    pub packet_number_length: QuicPacketNumberLength,
    pub encryption_level: EncryptionLevel,
    pub has_ack: bool,
    /// Whether the ACK frame carries ECN counts.
    pub has_ack_ecn: bool,
    pub transmission_type: TransmissionType,
    /// The largest acked of the packet's ACK frame when `has_ack`; uninitialized otherwise.
    pub largest_acked: QuicPacketNumber,
    pub has_ack_frequency: bool,
    pub has_datagram: bool,
    pub fate: SerializedPacketFate,
    pub peer_address: QuicSocketAddress,
    /// The bytes of frames that are not retransmissions, kept only for a packet that mixes retransmitted frames
    /// with NOT_RETRANSMISSION ones.
    pub bytes_not_retransmitted: Option<QuicByteCount>,
    /// The header of an ENCRYPTION_INITIAL packet.
    pub initial_header: Option<QuicPacketHeader<'a>>,
}

impl<'a> SerializedPacket<'a> {
    pub fn new(
        packet_number: QuicPacketNumber,
        packet_number_length: QuicPacketNumberLength,
        encrypted_buffer: impl Into<Cow<'a, [u8]>>,
        has_ack: bool,
    ) -> Self {
        Self {
            encrypted_buffer: encrypted_buffer.into(),
            retransmittable_frames: QuicFrames::new(),
            nonretransmittable_frames: QuicFrames::new(),
            has_crypto_handshake: IsHandshake::NOT_HANDSHAKE,
            packet_number,
            packet_number_length,
            encryption_level: EncryptionLevel::ENCRYPTION_INITIAL,
            has_ack,
            has_ack_ecn: false,
            transmission_type: TransmissionType::NOT_RETRANSMISSION,
            largest_acked: QuicPacketNumber::default(),
            has_ack_frequency: false,
            has_datagram: false,
            fate: SerializedPacketFate::SEND_TO_WRITER,
            peer_address: QuicSocketAddress::default(),
            bytes_not_retransmitted: None,
            initial_header: None,
        }
    }

    /// The encrypted packet's length, which a QuicPacketLength holds.
    pub fn encrypted_length(&self) -> QuicPacketLength {
        QuicPacketLength::try_from(self.encrypted_buffer.len())
            .expect("a serialized packet fits a QuicPacketLength")
    }
}

/// CopySerializedPacket: a copy of `serialized` and its frames, for as long as their data. With `copy_buffer` the
/// copy owns a copy of the encrypted bytes; without it, it borrows them as `serialized` does, and copies bytes
/// `serialized` owns, which a copy outliving the borrow of `serialized` cannot borrow.
pub fn copy_serialized_packet<'a>(
    serialized: &SerializedPacket<'a>,
    copy_buffer: bool,
) -> SerializedPacket<'a> {
    let encrypted_buffer = if copy_buffer {
        Cow::Owned(self::copy_buffer(serialized))
    } else {
        serialized.encrypted_buffer.clone()
    };
    SerializedPacket {
        encrypted_buffer,
        retransmittable_frames: serialized.retransmittable_frames.clone(),
        nonretransmittable_frames: serialized.nonretransmittable_frames.clone(),
        has_crypto_handshake: serialized.has_crypto_handshake,
        packet_number: serialized.packet_number,
        packet_number_length: serialized.packet_number_length,
        encryption_level: serialized.encryption_level,
        has_ack: serialized.has_ack,
        has_ack_ecn: serialized.has_ack_ecn,
        transmission_type: serialized.transmission_type,
        largest_acked: serialized.largest_acked,
        has_ack_frequency: serialized.has_ack_frequency,
        has_datagram: serialized.has_datagram,
        fate: serialized.fate,
        peer_address: serialized.peer_address,
        bytes_not_retransmitted: serialized.bytes_not_retransmitted,
        initial_header: serialized.initial_header.clone(),
    }
}

/// CopyBuffer: a copy of the packet's encrypted bytes.
pub fn copy_buffer(packet: &SerializedPacket<'_>) -> Vec<u8> {
    packet.encrypted_buffer.to_vec()
}
