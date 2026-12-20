//! The parts of quiche/quic/test_tools/quic_test_utils.cc at 0b2bc13f the ported tests use.

use crate::quiche::quic::core::frames::quic_ack_frame::QuicAckFrame;
use crate::quiche::quic::core::quic_connection_id::{
    QUIC_DEFAULT_CONNECTION_ID_LENGTH, QuicConnectionId,
};
use crate::quiche::quic::core::quic_packet_number::QuicPacketNumber;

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
