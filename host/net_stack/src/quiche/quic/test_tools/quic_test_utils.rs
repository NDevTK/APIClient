//! The parts of quiche/quic/test_tools/quic_test_utils.cc at 0b2bc13f the ported tests use.

use crate::quiche::quic::core::quic_connection_id::{
    QUIC_DEFAULT_CONNECTION_ID_LENGTH, QuicConnectionId,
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
