//! quiche/common/quiche_data_reader_test.cc at ac027f30, case for case. MoqVarint and MoqVarintString are not
//! ported, as the reader's MoQ varints are not (quiche_data_reader.rs). ReadDecimal64, which quiche's test does
//! not reach, has its own cases after the ported ones.

use super::quiche_data_reader::QuicheDataReader;

#[test]
fn read_uint16() {
    // Data in network byte order.
    let data = [0x00, 0x01, 0x80, 0x00];
    let mut reader = QuicheDataReader::new(&data);
    assert!(!reader.is_done_reading());

    assert_eq!(Some(1), reader.read_uint16());
    assert!(!reader.is_done_reading());

    assert_eq!(Some(1 << 15), reader.read_uint16());
    assert!(reader.is_done_reading());
}

#[test]
fn read_uint32() {
    // Data in network byte order.
    let data = [0x00, 0x00, 0x00, 0x01, 0x80, 0x00, 0x00, 0x00];
    let mut reader = QuicheDataReader::new(&data);
    assert!(!reader.is_done_reading());

    assert_eq!(Some(1), reader.read_uint32());
    assert!(!reader.is_done_reading());

    assert_eq!(Some(1 << 31), reader.read_uint32());
    assert!(reader.is_done_reading());
}

#[test]
fn read_string_piece16() {
    // Data in network byte order.
    let data = b"\x00\x02Hi\x00\x10Testing, 1, 2, 3";
    let mut reader = QuicheDataReader::new(data);
    assert!(!reader.is_done_reading());

    assert_eq!(Some(&b"Hi"[..]), reader.read_string_piece16());
    assert!(!reader.is_done_reading());

    assert_eq!(Some(&b"Testing, 1, 2, 3"[..]), reader.read_string_piece16());
    assert!(reader.is_done_reading());
}

#[test]
fn read_uint16_with_buffer_too_small() {
    // Data in network byte order.
    let data = [0x00]; // part of a uint16_t
    let mut reader = QuicheDataReader::new(&data);
    assert!(!reader.is_done_reading());

    assert_eq!(None, reader.read_uint16());
}

#[test]
fn read_uint32_with_buffer_too_small() {
    // Data in network byte order.
    let data = [0x00, 0x00, 0x00]; // part of a uint32_t
    let mut reader = QuicheDataReader::new(&data);
    assert!(!reader.is_done_reading());

    assert_eq!(None, reader.read_uint32());

    // A uint16_t, which the bytes could hold, fails because the earlier read failed.
    assert_eq!(None, reader.read_uint16());
}

// A string longer than the buffer.
#[test]
fn read_string_piece16_with_buffer_too_small() {
    // Data in network byte order.
    let data = b"\x00\x03Hi";
    let mut reader = QuicheDataReader::new(data);
    assert!(!reader.is_done_reading());

    assert_eq!(None, reader.read_string_piece16());

    // A uint16_t, which the bytes could hold, fails because the earlier read failed.
    assert_eq!(None, reader.read_uint16());
}

// A buffer too small even for the length.
#[test]
fn read_string_piece16_with_buffer_way_too_small() {
    // Data in network byte order.
    let data = [0x00]; // part of a uint16_t
    let mut reader = QuicheDataReader::new(&data);
    assert!(!reader.is_done_reading());

    assert_eq!(None, reader.read_string_piece16());

    // A uint16_t, which the bytes could hold, fails because the earlier read failed.
    assert_eq!(None, reader.read_uint16());
}

#[test]
fn read_bytes() {
    // Data in network byte order.
    let data = b"fooHi";
    let mut reader = QuicheDataReader::new(data);
    assert!(!reader.is_done_reading());

    let mut dest1 = [0u8; 3];
    assert!(reader.read_bytes(&mut dest1));
    assert!(!reader.is_done_reading());
    assert_eq!(b"foo", &dest1);

    let mut dest2 = [0u8; 2];
    assert!(reader.read_bytes(&mut dest2));
    assert!(reader.is_done_reading());
    assert_eq!(b"Hi", &dest2);
}

#[test]
fn read_bytes_with_buffer_too_small() {
    // Data in network byte order.
    let data = [0x01];
    let mut reader = QuicheDataReader::new(&data);
    assert!(!reader.is_done_reading());

    let mut dest = [0u8; 3];
    assert!(!reader.read_bytes(&mut dest[..2]));
    assert_eq!([0u8; 3], dest);
}

#[test]
fn read_at_most() {
    let data = b"foobar";
    let mut reader = QuicheDataReader::new(data);
    assert_eq!(b"", reader.read_at_most(0));
    assert_eq!(b"foo", reader.read_at_most(3));
    assert_eq!(b"bar", reader.read_at_most(6));
    assert_eq!(b"", reader.read_at_most(1000));
}

// absl::SimpleAtoi's rules, which read_decimal64 applies to its digits.
#[test]
fn read_decimal64() {
    let cases: [(&[u8], Option<u64>); 12] = [
        (b"20251219", Some(20_251_219)),
        (b"0000", Some(0)),
        (b" 42 ", Some(42)),
        (b"\x0b7\x0c", Some(7)),
        (b"+5", Some(5)),
        (b"-5", None),
        (b"+", None),
        (b"   ", None),
        (b"4x", None),
        (b"0x10", None),
        (b"18446744073709551615", Some(u64::MAX)),
        (b"18446744073709551616", None),
    ];
    for (digits, expected) in cases {
        let mut reader = QuicheDataReader::new(digits);
        assert_eq!(expected, reader.read_decimal64(digits.len()), "{digits:?}");
        assert!(reader.is_done_reading());
    }
    let mut short = QuicheDataReader::new(b"12");
    assert_eq!(None, short.read_decimal64(3));
}
