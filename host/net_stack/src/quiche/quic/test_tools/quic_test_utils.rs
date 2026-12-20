//! The parts of quiche/quic/test_tools/quic_test_utils.cc at 0b2bc13f the ported tests use.

use crate::quiche::quic::core::frames::quic_ack_frame::QuicAckFrame;
use crate::quiche::quic::core::frames::quic_frame::QuicFrame;
use crate::quiche::quic::core::quic_connection_id::{
    QUIC_DEFAULT_CONNECTION_ID_LENGTH, QuicConnectionId,
};
use crate::quiche::quic::core::quic_constants::MAX_OUTGOING_PACKET_SIZE;
use crate::quiche::quic::core::quic_framer::QuicFramer;
use crate::quiche::quic::core::quic_packet_number::QuicPacketNumber;
use crate::quiche::quic::core::quic_packets::{
    QuicPacket, QuicPacketHeader, get_packet_header_size,
};
use crate::quiche::quic::core::quic_stream_frame_data_producer::QuicStreamFrameDataProducer;
use crate::quiche::quic::core::quic_types::{
    EncryptionLevel, PacketHeaderFormat, QuicLongHeaderType,
};

/// An 8-byte connection ID holding `connection_number` big endian.
pub fn test_connection_id(connection_number: u64) -> QuicConnectionId {
    QuicConnectionId::new(&connection_number.to_be_bytes())
}

/// The number test_connection_id made `connection_id` from.
pub fn test_connection_id_to_uint64(connection_id: &QuicConnectionId) -> u64 {
    debug_assert_eq!(connection_id.length(), QUIC_DEFAULT_CONNECTION_ID_LENGTH);
    let mut net = [0u8; 8];
    let n = connection_id.data().len().min(8);
    net[..n].copy_from_slice(&connection_id.data()[..n]);
    u64::from_be_bytes(net)
}

/// InitAckFrame: an ACK frame acking each of `ack_blocks`, [start, limit) pairs in ascending order.
pub fn init_ack_frame_blocks(ack_blocks: &[(QuicPacketNumber, QuicPacketNumber)]) -> QuicAckFrame {
    assert!(!ack_blocks.is_empty());
    let mut ack = QuicAckFrame::default();
    let mut end_of_previous_block = QuicPacketNumber::new(0);
    for &(start, limit) in ack_blocks {
        assert!(start >= end_of_previous_block);
        assert!(limit > start);
        ack.packets.add_range(start, limit);
        end_of_previous_block = limit;
    }
    ack.largest_acked = ack.packets.max();
    ack
}

/// InitAckFrame: an ACK frame acking packets 1 to `largest_acked`.
pub fn init_ack_frame(largest_acked: u64) -> QuicAckFrame {
    init_ack_frame_blocks(&[(
        QuicPacketNumber::new(1),
        QuicPacketNumber::new(largest_acked + 1),
    )])
}

/// MakeAckFrameWithGaps: an ACK frame acking `largest_acked` and up to `max_num_gaps` packets below it, each
/// `gap_size` below the one before, while they stay above 0.
pub fn make_ack_frame_with_gaps(
    gap_size: u64,
    max_num_gaps: usize,
    mut largest_acked: u64,
) -> QuicAckFrame {
    let mut ack = QuicAckFrame {
        largest_acked: QuicPacketNumber::new(largest_acked),
        ..QuicAckFrame::default()
    };
    ack.packets.add(QuicPacketNumber::new(largest_acked));
    for _ in 0..max_num_gaps {
        if largest_acked <= gap_size {
            break;
        }
        largest_acked -= gap_size;
        ack.packets.add(QuicPacketNumber::new(largest_acked));
    }
    ack
}

/// HeaderToEncryptionLevel: 1-RTT for a short header, a long header's level by its type, and Initial for any
/// other, a header whose form is unset among them.
pub fn header_to_encryption_level(header: &QuicPacketHeader<'_>) -> EncryptionLevel {
    match (header.form, header.long_packet_type) {
        (PacketHeaderFormat::IETF_QUIC_SHORT_HEADER_PACKET, _) => {
            EncryptionLevel::ENCRYPTION_FORWARD_SECURE
        }
        (PacketHeaderFormat::IETF_QUIC_LONG_HEADER_PACKET, QuicLongHeaderType::HANDSHAKE) => {
            EncryptionLevel::ENCRYPTION_HANDSHAKE
        }
        (
            PacketHeaderFormat::IETF_QUIC_LONG_HEADER_PACKET,
            QuicLongHeaderType::ZERO_RTT_PROTECTED,
        ) => EncryptionLevel::ENCRYPTION_ZERO_RTT,
        _ => EncryptionLevel::ENCRYPTION_INITIAL,
    }
}

/// BuildUnsizedDataPacket: `header` and `frames` built by `framer` into a packet of exactly their size, each frame
/// sized by GetSerializedFrameLength against what a packet of kMaxOutgoingPacketSize holds; None when the build
/// fails.
pub fn build_unsized_data_packet(
    framer: &mut QuicFramer,
    header: &QuicPacketHeader<'_>,
    frames: &[QuicFrame<'_>],
    data_producer: Option<&mut dyn QuicStreamFrameDataProducer>,
) -> Option<QuicPacket<'static>> {
    let max_plaintext_size = framer.get_max_plaintext_size(MAX_OUTGOING_PACKET_SIZE as usize);
    let mut packet_size = get_packet_header_size(framer.transport_version(), header);
    for (i, frame) in frames.iter().enumerate() {
        assert!(packet_size <= max_plaintext_size);
        let frame_size = framer.get_serialized_frame_length(
            frame,
            max_plaintext_size - packet_size,
            i == 0,
            i == frames.len() - 1,
        );
        assert_ne!(0, frame_size, "frame {i} does not fit");
        packet_size += frame_size;
    }
    build_unsized_data_packet_sized(framer, header, frames, packet_size, data_producer)
}

/// BuildUnsizedDataPacket into a buffer of `packet_size` bytes.
pub fn build_unsized_data_packet_sized(
    framer: &mut QuicFramer,
    header: &QuicPacketHeader<'_>,
    frames: &[QuicFrame<'_>],
    packet_size: usize,
    data_producer: Option<&mut dyn QuicStreamFrameDataProducer>,
) -> Option<QuicPacket<'static>> {
    let mut buffer = vec![0u8; packet_size];
    let level = header_to_encryption_level(header);
    let length = framer.build_data_packet(header, frames, &mut buffer, level, data_producer);
    if length == 0 {
        return None;
    }
    buffer.truncate(length);
    Some(QuicPacket::from_header(
        framer.transport_version(),
        buffer,
        header,
    ))
}
