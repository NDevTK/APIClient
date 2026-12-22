//! quiche/quic/core/quic_data_writer_test.cc at ac027f30, case for case. Each TEST_P case runs once per byte
//! order, as the suite's NetworkByteOrder and HostByteOrder instances do. SanityCheckUFloat16Consts,
//! WriteUFloat16, ReadUFloat16 and RoundTripUFloat16 are not ported, as UFloat16 is not (quic_data_reader.rs).

use super::quic_connection_id::empty_quic_connection_id;
use super::quic_data_reader::QuicDataReader;
use super::quic_data_writer::QuicDataWriter;
use crate::quiche::common::quiche_endian::Endianness;
use crate::quiche::quic::test_tools::mock_random::MockRandom;
use crate::quiche::quic::test_tools::quic_test_utils::test_connection_id;

const ENDIANNESSES: [Endianness; 2] = [Endianness::NetworkByteOrder, Endianness::HostByteOrder];

/// quic_constants.h's kConnectionIdLengthSize: the one byte before a length-prefixed connection ID.
const CONNECTION_ID_LENGTH_SIZE: usize = 1;

/// Big endian for network order; the reverse, the host's little-endian order, otherwise.
fn expected(endianness: Endianness, big_endian: &[u8]) -> Vec<u8> {
    match endianness {
        Endianness::NetworkByteOrder => big_endian.to_vec(),
        Endianness::HostByteOrder => big_endian.iter().rev().copied().collect(),
    }
}

#[test]
fn write_connection_id() {
    for e in ENDIANNESSES {
        let connection_id = test_connection_id(0x0011_2233_4455_6677);
        let big_endian = [0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77];
        assert_eq!(usize::from(connection_id.length()), big_endian.len());
        let mut buffer = [0u8; 255];
        let len = usize::from(connection_id.length());
        let mut writer = QuicDataWriter::with_endianness(&mut buffer[..len], e);
        assert!(writer.write_connection_id(&connection_id));
        assert_eq!(big_endian, buffer[..len], "connection_id");

        let mut reader = QuicDataReader::with_endianness(&buffer[..len], e);
        assert_eq!(
            Some(connection_id),
            reader.read_connection_id(big_endian.len() as u8)
        );
    }
}

#[test]
fn length_prefixed_connection_id() {
    for _e in ENDIANNESSES {
        let connection_id = test_connection_id(0x0011_2233_4455_6677);
        let length_prefixed_connection_id = [0x08, 0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77];
        assert_eq!(
            length_prefixed_connection_id.len(),
            CONNECTION_ID_LENGTH_SIZE + usize::from(connection_id.length())
        );
        let mut buffer = [0u8; CONNECTION_ID_LENGTH_SIZE + 255];
        let mut writer = QuicDataWriter::new(&mut buffer);
        assert!(writer.write_length_prefixed_connection_id(&connection_id));
        let n = writer.length();
        assert_eq!(
            length_prefixed_connection_id,
            buffer[..n],
            "WriteLengthPrefixedConnectionId"
        );

        // Writing the length and then the connection ID gives the same bytes.
        buffer.fill(0);
        let mut writer2 = QuicDataWriter::new(&mut buffer);
        assert!(writer2.write_uint8(connection_id.length()));
        assert!(writer2.write_connection_id(&connection_id));
        let n2 = writer2.length();
        assert_eq!(
            length_prefixed_connection_id,
            buffer[..n2],
            "Write length then ConnectionId"
        );

        let mut reader = QuicDataReader::new(&buffer);
        assert_eq!(
            Some(connection_id.clone()),
            reader.read_length_prefixed_connection_id()
        );

        // Reading the length and then the connection ID gives the same ID.
        let mut reader2 = QuicDataReader::new(&buffer);
        let read_connection_id_length2 = reader2.read_uint8().expect("a length");
        assert_eq!(connection_id.length(), read_connection_id_length2);
        assert_eq!(
            Some(connection_id),
            reader2.read_connection_id(read_connection_id_length2)
        );
    }
}

#[test]
fn empty_connection_ids() {
    for e in ENDIANNESSES {
        let empty_connection_id = empty_quic_connection_id();
        let mut buffer = [0u8; 2];
        let mut writer = QuicDataWriter::with_endianness(&mut buffer, e);
        assert!(writer.write_connection_id(&empty_connection_id));
        assert!(writer.write_uint8(1));
        assert!(writer.write_connection_id(&empty_connection_id));
        assert!(writer.write_uint8(2));
        assert!(writer.write_connection_id(&empty_connection_id));
        assert!(!writer.write_uint8(3));

        assert_eq!(buffer[0], 1);
        assert_eq!(buffer[1], 2);

        // A read of length 0 gives the empty ID, which replaces whatever the caller held.
        let mut reader = QuicDataReader::with_endianness(&buffer, e);
        assert_eq!(
            Some(empty_connection_id.clone()),
            reader.read_connection_id(0)
        );
        assert_eq!(Some(1), reader.read_uint8());
        assert_eq!(
            Some(empty_connection_id.clone()),
            reader.read_connection_id(0)
        );
        assert_eq!(Some(2), reader.read_uint8());
        assert_eq!(Some(empty_connection_id), reader.read_connection_id(0));
        assert_eq!(None, reader.read_uint8());
    }
}

#[test]
fn write_tag() {
    for e in ENDIANNESSES {
        // crypto_protocol.h's kCHLO, MakeQuicTag('C', 'H', 'L', 'O'): a tag's first character is its low byte.
        let chlo: u32 =
            u32::from(b'C') | u32::from(b'H') << 8 | u32::from(b'L') << 16 | u32::from(b'O') << 24;
        let mut buffer = [0u8; 4];
        let mut writer = QuicDataWriter::with_endianness(&mut buffer, e);
        writer.write_tag(chlo);
        assert_eq!(*b"CHLO", buffer, "CHLO");

        let mut reader = QuicDataReader::with_endianness(&buffer, e);
        assert_eq!(Some(chlo), reader.read_tag());
    }
}

#[test]
fn write_16_bit_unsigned_integers() {
    for e in ENDIANNESSES {
        let big_endian16 = [0x11, 0x22];
        let mut buffer16 = [0u8; 2];
        {
            let in_memory16: u16 = 0x1122;
            let mut writer = QuicDataWriter::with_endianness(&mut buffer16, e);
            writer.write_uint16(in_memory16);
            assert_eq!(expected(e, &big_endian16), buffer16, "uint16_t");

            let mut reader = QuicDataReader::with_endianness(&buffer16, e);
            assert_eq!(Some(in_memory16), reader.read_uint16());
        }
        check_n_bit(e, 0x0000_0000_0000_1122, &big_endian16, "uint16_t");
    }
}

/// WriteBytesToUInt64 then ReadBytesToUInt64 of `in_memory` in `big_endian.len()` bytes.
fn check_n_bit(e: Endianness, in_memory: u64, big_endian: &[u8], name: &str) {
    let n = big_endian.len();
    let mut buffer = vec![0u8; n];
    let mut writer = QuicDataWriter::with_endianness(&mut buffer, e);
    writer.write_bytes_to_uint64(n, in_memory);
    assert_eq!(expected(e, big_endian), buffer, "{name}");

    let mut reader = QuicDataReader::with_endianness(&buffer, e);
    assert_eq!(Some(in_memory), reader.read_bytes_to_uint64(n), "{name}");
}

#[test]
fn write_24_bit_unsigned_integers() {
    for e in ENDIANNESSES {
        check_n_bit(e, 0x0000_0000_0011_2233, &[0x11, 0x22, 0x33], "uint24");
    }
}

#[test]
fn write_32_bit_unsigned_integers() {
    for e in ENDIANNESSES {
        let big_endian32 = [0x11, 0x22, 0x33, 0x44];
        let mut buffer32 = [0u8; 4];
        {
            let in_memory32: u32 = 0x1122_3344;
            let mut writer = QuicDataWriter::with_endianness(&mut buffer32, e);
            writer.write_uint32(in_memory32);
            assert_eq!(expected(e, &big_endian32), buffer32, "uint32_t");

            let mut reader = QuicDataReader::with_endianness(&buffer32, e);
            assert_eq!(Some(in_memory32), reader.read_uint32());
        }
        check_n_bit(e, 0x1122_3344, &big_endian32, "uint32_t");
    }
}

#[test]
fn write_40_bit_unsigned_integers() {
    for e in ENDIANNESSES {
        check_n_bit(
            e,
            0x0000_0011_2233_4455,
            &[0x11, 0x22, 0x33, 0x44, 0x55],
            "uint40",
        );
    }
}

#[test]
fn write_48_bit_unsigned_integers() {
    for e in ENDIANNESSES {
        check_n_bit(
            e,
            0x0000_1122_3344_5566,
            &[0x11, 0x22, 0x33, 0x44, 0x55, 0x66],
            "uint48",
        );
    }
}

#[test]
fn write_56_bit_unsigned_integers() {
    for e in ENDIANNESSES {
        check_n_bit(
            e,
            0x0011_2233_4455_6677,
            &[0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77],
            "uint56",
        );
    }
}

#[test]
fn write_64_bit_unsigned_integers() {
    for e in ENDIANNESSES {
        let in_memory64: u64 = 0x1122_3344_5566_7788;
        let big_endian64 = [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88];
        check_n_bit(e, in_memory64, &big_endian64, "uint64_t");

        let mut buffer64 = [0u8; 8];
        let mut writer2 = QuicDataWriter::with_endianness(&mut buffer64, e);
        writer2.write_uint64(in_memory64);
        assert_eq!(expected(e, &big_endian64), buffer64, "uint64_t");
        let mut reader2 = QuicDataReader::with_endianness(&buffer64, e);
        assert_eq!(Some(in_memory64), reader2.read_uint64());
    }
}

// quiche's buffer is 43 bytes under a writer and reader told 46, and the writes fill 43; here the buffer is the
// 46 bytes the writer is told.
#[test]
fn write_integers() {
    for e in ENDIANNESSES {
        let mut buf = [0u8; 46];
        let i8v: u8 = 0x01;
        let i16v: u16 = 0x0123;
        let i32v: u32 = 0x0123_4567;
        let i64v: u64 = 0x0123_4567_89AB_CDEF;
        let mut writer = QuicDataWriter::with_endianness(&mut buf, e);
        for i in 0..10usize {
            match i {
                0 => assert!(writer.write_bytes_to_uint64(i, i64v)),
                1 => {
                    assert!(writer.write_uint8(i8v));
                    assert!(writer.write_bytes_to_uint64(i, i64v));
                }
                2 => {
                    assert!(writer.write_uint16(i16v));
                    assert!(writer.write_bytes_to_uint64(i, i64v));
                }
                3 => assert!(writer.write_bytes_to_uint64(i, i64v)),
                4 => {
                    assert!(writer.write_uint32(i32v));
                    assert!(writer.write_bytes_to_uint64(i, i64v));
                }
                5..=8 => assert!(writer.write_bytes_to_uint64(i, i64v)),
                _ => assert!(!writer.write_bytes_to_uint64(i, i64v)),
            }
        }

        let mut reader = QuicDataReader::with_endianness(&buf, e);
        for i in 0..10usize {
            match i {
                0 => assert_eq!(Some(0), reader.read_bytes_to_uint64(i)),
                1 => {
                    assert_eq!(Some(i8v), reader.read_uint8());
                    assert_eq!(Some(0xEF), reader.read_bytes_to_uint64(i));
                }
                2 => {
                    assert_eq!(Some(i16v), reader.read_uint16());
                    assert_eq!(Some(0xCDEF), reader.read_bytes_to_uint64(i));
                }
                3 => assert_eq!(Some(0xAB_CDEF), reader.read_bytes_to_uint64(i)),
                4 => {
                    assert_eq!(Some(i32v), reader.read_uint32());
                    assert_eq!(Some(0x89AB_CDEF), reader.read_bytes_to_uint64(i));
                }
                5 => assert_eq!(Some(0x67_89AB_CDEF), reader.read_bytes_to_uint64(i)),
                6 => assert_eq!(Some(0x4567_89AB_CDEF), reader.read_bytes_to_uint64(i)),
                7 => assert_eq!(Some(0x23_4567_89AB_CDEF), reader.read_bytes_to_uint64(i)),
                8 => assert_eq!(Some(0x0123_4567_89AB_CDEF), reader.read_bytes_to_uint64(i)),
                _ => assert_eq!(None, reader.read_bytes_to_uint64(i)),
            }
        }
    }
}

#[test]
fn write_bytes() {
    for e in ENDIANNESSES {
        let bytes = [0u8, 1, 2, 3, 4, 5, 6, 7, 8];
        let mut buf = [0u8; 9];
        let mut writer = QuicDataWriter::with_endianness(&mut buf, e);
        assert!(writer.write_bytes(&bytes));
        assert_eq!(bytes, buf);
    }
}

const MULTI_VAR_COUNT: usize = 1000;

/// Writes `value_in` as a variable-length integer and reads it back as a stream ID.
fn encode_decode_stream_id(value_in: u64) {
    let mut buffer = [0u8; MULTI_VAR_COUNT];
    let mut writer = QuicDataWriter::with_endianness(&mut buffer, Endianness::NetworkByteOrder);
    assert!(writer.write_var_int62(value_in));

    let mut reader = QuicDataReader::with_endianness(&buffer, Endianness::NetworkByteOrder);
    // A QuicStreamId is 32 bits.
    let received_stream_id = reader.read_var_int62().expect("a stream ID") as u32;
    assert_eq!(value_in, u64::from(received_stream_id));
}

// Stream IDs of each encoded length.
#[test]
fn stream_id1() {
    for _e in ENDIANNESSES {
        encode_decode_stream_id(0x15);
        encode_decode_stream_id(0x1567);
        encode_decode_stream_id(0x3456_7890);
        encode_decode_stream_id(0xf456_7890);
    }
}

#[test]
fn write_random_bytes() {
    for e in ENDIANNESSES {
        let mut buffer = [0u8; 20];
        let expected = [b'r'; 20];
        let random = MockRandom::default();
        let mut writer = QuicDataWriter::with_endianness(&mut buffer, e);
        assert!(!writer.write_random_bytes(&random, 30));
        assert!(writer.write_random_bytes(&random, 20));
        assert_eq!(expected, buffer, "random");
    }
}

#[test]
fn write_insecure_random_bytes() {
    for e in ENDIANNESSES {
        let mut buffer = [0u8; 20];
        let expected = [b'r'; 20];
        let random = MockRandom::default();
        let mut writer = QuicDataWriter::with_endianness(&mut buffer, e);
        assert!(!writer.write_insecure_random_bytes(&random, 30));
        assert!(writer.write_insecure_random_bytes(&random, 20));
        assert_eq!(expected, buffer, "random");
    }
}

#[test]
fn peek_var_int62_length() {
    for _e in ENDIANNESSES {
        // [0, 63]: 1 byte.
        let mut buffer = [0u8; 20];
        let mut writer = QuicDataWriter::with_endianness(&mut buffer, Endianness::NetworkByteOrder);
        assert!(writer.write_var_int62(50));
        let reader = QuicDataReader::with_endianness(&buffer, Endianness::NetworkByteOrder);
        assert_eq!(1, reader.peek_var_int62_length().0);
        // (63, 16383]: 2 bytes.
        let mut buffer2 = [0u8; 20];
        let mut writer2 =
            QuicDataWriter::with_endianness(&mut buffer2, Endianness::NetworkByteOrder);
        assert!(writer2.write_var_int62(100));
        let reader2 = QuicDataReader::with_endianness(&buffer2, Endianness::NetworkByteOrder);
        assert_eq!(2, reader2.peek_var_int62_length().0);
        // (16383, 1073741823]: 4 bytes.
        let mut buffer3 = [0u8; 20];
        let mut writer3 =
            QuicDataWriter::with_endianness(&mut buffer3, Endianness::NetworkByteOrder);
        assert!(writer3.write_var_int62(20000));
        let reader3 = QuicDataReader::with_endianness(&buffer3, Endianness::NetworkByteOrder);
        assert_eq!(4, reader3.peek_var_int62_length().0);
        // (1073741823, 4611686018427387903]: 8 bytes.
        let mut buffer4 = [0u8; 20];
        let mut writer4 =
            QuicDataWriter::with_endianness(&mut buffer4, Endianness::NetworkByteOrder);
        assert!(writer4.write_var_int62(2_000_000_000));
        let reader4 = QuicDataReader::with_endianness(&buffer4, Endianness::NetworkByteOrder);
        assert_eq!(8, reader4.peek_var_int62_length().0);
    }
}

#[test]
fn valid_stream_count() {
    for _e in ENDIANNESSES {
        let mut buffer = [0u8; 1024];
        let write_stream_count: u32 = 0xffee_ddcc;
        let mut writer = QuicDataWriter::with_endianness(&mut buffer, Endianness::NetworkByteOrder);
        assert!(writer.write_var_int62(u64::from(write_stream_count)));
        let mut reader = QuicDataReader::new(&buffer);
        let read_stream_count = reader.read_var_int62().expect("a stream count") as u32;
        assert_eq!(write_stream_count, read_stream_count);
    }
}

#[test]
fn seek() {
    for e in ENDIANNESSES {
        let mut buffer = [0u8; 3];
        let mut writer = QuicDataWriter::with_endianness(&mut buffer, e);
        assert!(writer.write_uint8(42));
        assert!(writer.seek(1));
        assert!(writer.write_uint8(3));

        assert_eq!([42, 0, 3], buffer);
    }
}

#[test]
fn seek_too_far_fails() {
    for e in ENDIANNESSES {
        let mut buffer = [0u8; 20];

        // One can seek to the end of the writer, but not past.
        {
            let mut writer = QuicDataWriter::with_endianness(&mut buffer, e);
            assert!(writer.seek(20));
            assert!(!writer.seek(1));
        }

        // Seeking several bytes past the end fails.
        {
            let mut writer = QuicDataWriter::with_endianness(&mut buffer, e);
            assert!(!writer.seek(100));
        }

        // Seeking so far that arithmetic could overflow also fails.
        {
            let mut writer = QuicDataWriter::with_endianness(&mut buffer, e);
            assert!(writer.seek(10));
            assert!(!writer.seek(usize::MAX));
        }
    }
}

#[test]
fn payload_reads() {
    for _e in ENDIANNESSES {
        let buffer: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
        let expected_first_read = [1u8, 2, 3, 4];
        let expected_remaining = [5u8, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
        let mut reader = QuicDataReader::new(&buffer);
        let mut first_read_buffer = [0u8; 4];
        assert!(reader.read_bytes(&mut first_read_buffer));
        assert_eq!(expected_first_read, first_read_buffer, "first read");
        assert_eq!(
            expected_remaining,
            reader.peek_remaining_payload(),
            "peeked_remaining_payload"
        );
        assert_eq!(buffer, reader.full_payload(), "full_payload");
        assert_eq!(
            expected_remaining,
            reader.read_remaining_payload(),
            "read_remaining_payload"
        );
        assert!(reader.is_done_reading());
        assert_eq!(buffer, reader.full_payload(), "full_payload2");
    }
}

#[test]
fn string_piece_var_int62() {
    for _e in ENDIANNESSES {
        let inner_buffer: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
        let mut buffer = [0u8; 17];
        let mut writer = QuicDataWriter::new(&mut buffer);
        assert!(writer.write_string_piece_var_int62(&inner_buffer));
        assert_eq!(0, writer.remaining());
        let mut reader = QuicDataReader::new(&buffer);
        assert_eq!(
            Some(&inner_buffer[..]),
            reader.read_string_piece_var_int62(),
            "inner_payload"
        );
    }
}
