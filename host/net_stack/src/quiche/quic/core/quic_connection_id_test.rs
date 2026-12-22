//! quiche/quic/core/quic_connection_id_test.cc at ac027f30, case for case.

use super::quic_connection_id::{
    QUIC_DEFAULT_CONNECTION_ID_LENGTH, QuicConnectionId, empty_quic_connection_id,
};
use crate::quiche::quic::test_tools::quic_test_utils::{
    test_connection_id, test_connection_id_to_uint64,
};

#[test]
fn empty() {
    let connection_id_empty = empty_quic_connection_id();
    assert!(connection_id_empty.is_empty());
}

#[test]
fn default_is_empty() {
    let connection_id_empty = QuicConnectionId::default();
    assert!(connection_id_empty.is_empty());
}

#[test]
fn not_empty() {
    let connection_id = test_connection_id(1);
    assert!(!connection_id.is_empty());
}

#[test]
fn zero_is_not_empty() {
    let connection_id = test_connection_id(0);
    assert!(!connection_id.is_empty());
}

#[test]
fn data() {
    let connection_id_data = [0x42u8; QUIC_DEFAULT_CONNECTION_ID_LENGTH as usize];
    let mut connection_id1 = QuicConnectionId::new(&connection_id_data);
    let mut connection_id2 = QuicConnectionId::new(&connection_id_data);
    assert_eq!(connection_id1, connection_id2);
    assert_eq!(connection_id1.length(), QUIC_DEFAULT_CONNECTION_ID_LENGTH);
    // data() and mutable_data() are one buffer; the borrows cannot coexist, so their addresses are compared.
    let data = connection_id1.data().as_ptr();
    assert_eq!(data, connection_id1.mutable_data().as_ptr());
    assert_eq!(connection_id1.data(), connection_id2.data());
    assert_eq!(connection_id1.data(), connection_id_data);
    connection_id2.mutable_data()[0] = 0x33;
    assert_ne!(connection_id1, connection_id2);
    const NEW_LENGTH: u8 = 4;
    connection_id2.set_length(NEW_LENGTH);
    assert_eq!(NEW_LENGTH, connection_id2.length());
}

#[test]
fn span_data() {
    let connection_id = QuicConnectionId::new(&[0x01, 0x02, 0x03]);
    assert_eq!(connection_id.length(), 3);
    let empty_connection_id = QuicConnectionId::new(&[]);
    assert_eq!(empty_connection_id.length(), 0);
    let connection_id2 = QuicConnectionId::new(&[
        0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f,
        0x10,
    ]);
    assert_eq!(connection_id2.length(), 16);
}

// The null string_view case has no counterpart, since a slice is never null; the empty slice is its value.
#[test]
fn string_data() {
    let connection_id = QuicConnectionId::new(b"foobar");
    assert_eq!(connection_id.length(), 6);
    assert_eq!(connection_id.to_string_hex(), "666f6f626172");
    assert_eq!(connection_id.to_string_view(), b"foobar");
    let empty_connection_id = QuicConnectionId::new(b"");
    assert_eq!(empty_connection_id.length(), 0);
}

#[test]
fn double_convert() {
    let connection_id64_1 = test_connection_id(1);
    let connection_id64_2 = test_connection_id(42);
    let connection_id64_3 = test_connection_id(0xfedc_ba98_7654_3210);
    assert_eq!(
        connection_id64_1,
        test_connection_id(test_connection_id_to_uint64(&connection_id64_1))
    );
    assert_eq!(
        connection_id64_2,
        test_connection_id(test_connection_id_to_uint64(&connection_id64_2))
    );
    assert_eq!(
        connection_id64_3,
        test_connection_id(test_connection_id_to_uint64(&connection_id64_3))
    );
    assert_ne!(connection_id64_1, connection_id64_2);
    assert_ne!(connection_id64_1, connection_id64_3);
    assert_ne!(connection_id64_2, connection_id64_3);
}

#[test]
fn hash() {
    let connection_id64_1 = test_connection_id(1);
    let connection_id64_1b = test_connection_id(1);
    let connection_id64_2 = test_connection_id(42);
    let connection_id64_3 = test_connection_id(0xfedc_ba98_7654_3210);
    assert_eq!(connection_id64_1.hash(), connection_id64_1b.hash());
    assert_ne!(connection_id64_1.hash(), connection_id64_2.hash());
    assert_ne!(connection_id64_1.hash(), connection_id64_3.hash());
    assert_ne!(connection_id64_2.hash(), connection_id64_3.hash());

    // Two all-zero connection IDs of different lengths never have the same hash.
    let connection_id_bytes = [0u8; 255];
    for i in 0..254usize {
        let connection_id_i = QuicConnectionId::new(&connection_id_bytes[..i]);
        for j in i + 1..255 {
            let connection_id_j = QuicConnectionId::new(&connection_id_bytes[..j]);
            assert_ne!(connection_id_i.hash(), connection_id_j.hash());
        }
    }
}

#[test]
fn assign_and_copy() {
    let mut connection_id = test_connection_id(1);
    let connection_id2 = test_connection_id(2);
    connection_id.clone_from(&connection_id2);
    assert_eq!(connection_id, test_connection_id(2));
    assert_ne!(connection_id, test_connection_id(1));
    connection_id.clone_from(&test_connection_id(1));
    assert_eq!(connection_id, test_connection_id(1));
    assert_ne!(connection_id, test_connection_id(2));
}

#[test]
fn change_length() {
    let connection_id64_1 = test_connection_id(1);
    let connection_id64_2 = test_connection_id(2);
    let mut connection_id200_2 = test_connection_id(2);
    connection_id200_2.set_length(25);
    connection_id200_2.mutable_data()[8..25].fill(0);
    let connection_id200_2_bytes: [u8; 25] = [
        0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    let connection_id200_2b = QuicConnectionId::new(&connection_id200_2_bytes);
    assert_eq!(connection_id200_2, connection_id200_2b);
    let mut connection_id = connection_id64_1.clone();
    connection_id.set_length(25);
    assert_ne!(connection_id64_1, connection_id);
    // Big to small.
    connection_id.set_length(8);
    assert_eq!(connection_id64_1, connection_id);
    // Small to big.
    connection_id.set_length(25);
    connection_id.mutable_data().fill(0);
    connection_id.mutable_data()[..8].copy_from_slice(connection_id64_2.data());
    assert_eq!(connection_id200_2, connection_id);
    assert_eq!(connection_id200_2b, connection_id);
    let connection_id192 = QuicConnectionId::new(&connection_id200_2_bytes[..24]);
    connection_id.set_length(24);
    assert_eq!(connection_id192, connection_id);
    // Big to big.
    let mut connection_id2 = connection_id192.clone();
    connection_id2.set_length(25);
    connection_id2.mutable_data()[24] = 0;
    assert_eq!(connection_id200_2, connection_id2);
    assert_eq!(connection_id200_2b, connection_id2);
}

#[test]
fn maximum_length() {
    let bytes = [0xau8; 255];
    let max_length = QuicConnectionId::new(&bytes);
    assert_eq!(max_length.data(), bytes);
}
