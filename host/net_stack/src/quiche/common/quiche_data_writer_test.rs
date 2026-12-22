//! quiche/common/quiche_data_writer_test.cc at ac027f30, case for case. Each TEST_P case runs once per byte
//! order, as the suite's NetworkByteOrder and HostByteOrder instances do. MoqVarint is not ported, as the
//! writer's MoQ varints are not (quiche_data_writer.rs).

use super::quiche_data_reader::QuicheDataReader;
use super::quiche_data_writer::QuicheDataWriter;
use super::quiche_endian::{Endianness, QuicheVariableLengthIntegerLength};

const ENDIANNESSES: [Endianness; 2] = [Endianness::NetworkByteOrder, Endianness::HostByteOrder];

/// Big endian for network order; the reverse, the host's little-endian order, otherwise.
fn expected(endianness: Endianness, big_endian: &[u8]) -> Vec<u8> {
    match endianness {
        Endianness::NetworkByteOrder => big_endian.to_vec(),
        Endianness::HostByteOrder => big_endian.iter().rev().copied().collect(),
    }
}

#[test]
fn write_16_bit_unsigned_integers() {
    for e in ENDIANNESSES {
        let big_endian16 = [0x11, 0x22];
        let mut buffer16 = [0u8; 2];
        {
            let in_memory16: u16 = 0x1122;
            let mut writer = QuicheDataWriter::with_endianness(&mut buffer16, e);
            writer.write_uint16(in_memory16);
            assert_eq!(expected(e, &big_endian16), buffer16, "uint16_t");

            let mut reader = QuicheDataReader::with_endianness(&buffer16, e);
            assert_eq!(Some(in_memory16), reader.read_uint16());
        }
        {
            let in_memory16: u64 = 0x0000_0000_0000_1122;
            let mut writer = QuicheDataWriter::with_endianness(&mut buffer16, e);
            writer.write_bytes_to_uint64(2, in_memory16);
            assert_eq!(expected(e, &big_endian16), buffer16, "uint16_t");

            let mut reader = QuicheDataReader::with_endianness(&buffer16, e);
            assert_eq!(Some(in_memory16), reader.read_bytes_to_uint64(2));
        }
    }
}

/// WriteBytesToUInt64 then ReadBytesToUInt64 of `in_memory` in `big_endian.len()` bytes.
fn check_n_bit(e: Endianness, in_memory: u64, big_endian: &[u8], name: &str) {
    let n = big_endian.len();
    let mut buffer = vec![0u8; n];
    let mut writer = QuicheDataWriter::with_endianness(&mut buffer, e);
    writer.write_bytes_to_uint64(n, in_memory);
    assert_eq!(expected(e, big_endian), buffer, "{name}");

    let mut reader = QuicheDataReader::with_endianness(&buffer, e);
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
            let mut writer = QuicheDataWriter::with_endianness(&mut buffer32, e);
            writer.write_uint32(in_memory32);
            assert_eq!(expected(e, &big_endian32), buffer32, "uint32_t");

            let mut reader = QuicheDataReader::with_endianness(&buffer32, e);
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
        let mut writer2 = QuicheDataWriter::with_endianness(&mut buffer64, e);
        writer2.write_uint64(in_memory64);
        assert_eq!(expected(e, &big_endian64), buffer64, "uint64_t");
        let mut reader2 = QuicheDataReader::with_endianness(&buffer64, e);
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
        let mut writer = QuicheDataWriter::with_endianness(&mut buf, e);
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

        let mut reader = QuicheDataReader::with_endianness(&buf, e);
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
        let mut writer = QuicheDataWriter::with_endianness(&mut buf, e);
        assert!(writer.write_bytes(&bytes));
        assert_eq!(bytes, buf);
    }
}

const VAR_INT_BUFFER_LENGTH: usize = 1024;

/// Encodes `value_in` and decodes it back: true when the encoding's length is the one the value needs, the value
/// round-trips and the reader is left with nothing.
fn encode_decode_value(value_in: u64, buffer: &mut [u8]) -> bool {
    buffer.fill(0);
    let mut writer = QuicheDataWriter::with_endianness(buffer, Endianness::NetworkByteOrder);
    if !writer.write_var_int62(value_in) {
        return false;
    }
    let expected_length = if value_in <= 0x3f {
        1
    } else if value_in <= 0x3fff {
        2
    } else if value_in <= 0x3fff_ffff {
        4
    } else {
        8
    };
    if writer.length() != expected_length {
        return false;
    }

    // A reader over exactly the bytes used.
    let mut reader =
        QuicheDataReader::with_endianness(&buffer[..expected_length], Endianness::NetworkByteOrder);
    match reader.read_var_int62() {
        Some(value_out) if value_out == value_in => reader.is_done_reading(),
        _ => false,
    }
}

// An 8-byte variable-length integer's bytes, which are big endian whatever the writer's order.
#[test]
fn var_int8_layout() {
    for _e in ENDIANNESSES {
        let mut buffer = [0u8; 1024];
        let mut writer =
            QuicheDataWriter::with_endianness(&mut buffer, Endianness::NetworkByteOrder);
        assert!(writer.write_var_int62(0x3142_f3e4_d5c6_b7a8));
        assert_eq!(
            [0x31 + 0xc0, 0x42, 0xf3, 0xe4, 0xd5, 0xc6, 0xb7, 0xa8],
            writer.data()[..8]
        );
    }
}

#[test]
fn var_int4_layout() {
    for _e in ENDIANNESSES {
        let mut buffer = [0u8; 1024];
        let mut writer =
            QuicheDataWriter::with_endianness(&mut buffer, Endianness::NetworkByteOrder);
        assert!(writer.write_var_int62(0x3243_f4e5));
        assert_eq!([0x32 + 0x80, 0x43, 0xf4, 0xe5], writer.data()[..4]);
    }
}

#[test]
fn var_int2_layout() {
    for _e in ENDIANNESSES {
        let mut buffer = [0u8; 1024];
        let mut writer =
            QuicheDataWriter::with_endianness(&mut buffer, Endianness::NetworkByteOrder);
        assert!(writer.write_var_int62(0x3647));
        assert_eq!([0x36 + 0x40, 0x47], writer.data()[..2]);
    }
}

#[test]
fn var_int1_layout() {
    for _e in ENDIANNESSES {
        let mut buffer = [0u8; 1024];
        let mut writer =
            QuicheDataWriter::with_endianness(&mut buffer, Endianness::NetworkByteOrder);
        assert!(writer.write_var_int62(0x3f));
        assert_eq!(0x3f, writer.data()[0]);
    }
}

// Values around each length's boundary and each byte boundary, all valid.
#[test]
fn var_int_good_targeted_values() {
    for _e in ENDIANNESSES {
        let mut buffer = [0u8; VAR_INT_BUFFER_LENGTH];
        let passing_values: [u64; 44] = [
            0,
            1,
            0x3e,
            0x3f,
            0x40,
            0x41,
            0x3ffe,
            0x3fff,
            0x4000,
            0x4001,
            0x3fff_fffe,
            0x3fff_ffff,
            0x4000_0000,
            0x4000_0001,
            0x3fff_ffff_ffff_fffe,
            0x3fff_ffff_ffff_ffff,
            0xfe,
            0xff,
            0x100,
            0x101,
            0xfffe,
            0xffff,
            0x10000,
            0x10001,
            0xff_fffe,
            0xff_ffff,
            0x100_0000,
            0x100_0001,
            0xffff_fffe,
            0xffff_ffff,
            0x1_0000_0000,
            0x1_0000_0001,
            0xff_ffff_fffe,
            0xff_ffff_ffff,
            0x100_0000_0000,
            0x100_0000_0001,
            0xffff_ffff_fffe,
            0xffff_ffff_ffff,
            0x1_0000_0000_0000,
            0x1_0000_0000_0001,
            0xff_ffff_ffff_fffe,
            0xff_ffff_ffff_ffff,
            0x100_0000_0000_0000,
            0x100_0000_0000_0001,
        ];
        for test_val in passing_values {
            assert!(
                encode_decode_value(test_val, &mut buffer),
                " encode/decode of {test_val} failed"
            );
        }
    }
}

// Values past 2^62 - 1, which no encoding holds.
#[test]
fn var_int_bad_targeted_values() {
    for _e in ENDIANNESSES {
        let mut buffer = [0u8; VAR_INT_BUFFER_LENGTH];
        let failing_values: [u64; 4] = [
            0x4000_0000_0000_0000,
            0x4000_0000_0000_0001,
            0xffff_ffff_ffff_fffe,
            0xffff_ffff_ffff_ffff,
        ];
        for test_val in failing_values {
            assert!(
                !encode_decode_value(test_val, &mut buffer),
                " encode/decode of {test_val} succeeded, but was an invalid value"
            );
        }
    }
}

#[test]
fn write_var_int62_with_forced_length() {
    use QuicheVariableLengthIntegerLength as L;
    for _e in ENDIANNESSES {
        let mut buffer = [0u8; 90];
        let mut writer = QuicheDataWriter::new(&mut buffer);

        writer.write_var_int62_with_forced_length(1, L::VARIABLE_LENGTH_INTEGER_LENGTH_1);
        writer.write_var_int62_with_forced_length(1, L::VARIABLE_LENGTH_INTEGER_LENGTH_2);
        writer.write_var_int62_with_forced_length(1, L::VARIABLE_LENGTH_INTEGER_LENGTH_4);
        writer.write_var_int62_with_forced_length(1, L::VARIABLE_LENGTH_INTEGER_LENGTH_8);

        writer.write_var_int62_with_forced_length(63, L::VARIABLE_LENGTH_INTEGER_LENGTH_1);
        writer.write_var_int62_with_forced_length(63, L::VARIABLE_LENGTH_INTEGER_LENGTH_2);
        writer.write_var_int62_with_forced_length(63, L::VARIABLE_LENGTH_INTEGER_LENGTH_4);
        writer.write_var_int62_with_forced_length(63, L::VARIABLE_LENGTH_INTEGER_LENGTH_8);

        writer.write_var_int62_with_forced_length(64, L::VARIABLE_LENGTH_INTEGER_LENGTH_2);
        writer.write_var_int62_with_forced_length(64, L::VARIABLE_LENGTH_INTEGER_LENGTH_4);
        writer.write_var_int62_with_forced_length(64, L::VARIABLE_LENGTH_INTEGER_LENGTH_8);

        writer.write_var_int62_with_forced_length(16383, L::VARIABLE_LENGTH_INTEGER_LENGTH_2);
        writer.write_var_int62_with_forced_length(16383, L::VARIABLE_LENGTH_INTEGER_LENGTH_4);
        writer.write_var_int62_with_forced_length(16383, L::VARIABLE_LENGTH_INTEGER_LENGTH_8);

        writer.write_var_int62_with_forced_length(16384, L::VARIABLE_LENGTH_INTEGER_LENGTH_4);
        writer.write_var_int62_with_forced_length(16384, L::VARIABLE_LENGTH_INTEGER_LENGTH_8);

        writer
            .write_var_int62_with_forced_length(1_073_741_823, L::VARIABLE_LENGTH_INTEGER_LENGTH_4);
        writer
            .write_var_int62_with_forced_length(1_073_741_823, L::VARIABLE_LENGTH_INTEGER_LENGTH_8);

        writer
            .write_var_int62_with_forced_length(1_073_741_824, L::VARIABLE_LENGTH_INTEGER_LENGTH_8);

        let mut reader = QuicheDataReader::new(&buffer);
        for _ in 0..4 {
            assert_eq!(Some(1), reader.read_var_int62());
        }
        for _ in 0..4 {
            assert_eq!(Some(63), reader.read_var_int62());
        }
        for _ in 0..3 {
            assert_eq!(Some(64), reader.read_var_int62());
        }
        for _ in 0..3 {
            assert_eq!(Some(16383), reader.read_var_int62());
        }
        for _ in 0..2 {
            assert_eq!(Some(16384), reader.read_var_int62());
        }
        for _ in 0..2 {
            assert_eq!(Some(1_073_741_823), reader.read_var_int62());
        }
        assert_eq!(Some(1_073_741_824), reader.read_var_int62());

        // The writes filled the buffer, so there is nothing left to read.
        assert_eq!(None, reader.read_var_int62());
    }
}

const MULTI_VAR_COUNT: u64 = 1000;

/// Fills a buffer of `width` * MULTI_VAR_COUNT bytes with `value(i)`, one more write fails, and the values read
/// back in order before one more read fails.
fn multi_var_int(width: usize, value: impl Fn(u64) -> u64, extra: u64) {
    let mut buffer = vec![0u8; width * MULTI_VAR_COUNT as usize];
    let mut writer = QuicheDataWriter::with_endianness(&mut buffer, Endianness::NetworkByteOrder);
    // Each value differs, so an overwrite or a repeated read shows.
    for i in 0..MULTI_VAR_COUNT {
        assert!(writer.write_var_int62(value(i)));
    }
    assert_eq!(writer.length(), width * MULTI_VAR_COUNT as usize);

    // The buffer is full.
    assert!(!writer.write_var_int62(extra));

    let mut reader = QuicheDataReader::with_endianness(&buffer, Endianness::NetworkByteOrder);
    for i in 0..MULTI_VAR_COUNT {
        assert_eq!(Some(value(i)), reader.read_var_int62());
    }
    assert_eq!(None, reader.read_var_int62());
}

#[test]
fn multi_var_int8() {
    for _e in ENDIANNESSES {
        multi_var_int(8, |i| 0x3142_f3e4_d5c6_b7a8 + i, 0x3142_f3e4_d5c6_b7a8);
    }
}

#[test]
fn multi_var_int4() {
    for _e in ENDIANNESSES {
        multi_var_int(4, |i| 0x3142_f3e4 + i, 0x3142_f3e4);
    }
}

#[test]
fn multi_var_int2() {
    for _e in ENDIANNESSES {
        multi_var_int(2, |i| 0x3142 + i, 0x3142);
    }
}

#[test]
fn multi_var_int1() {
    for _e in ENDIANNESSES {
        // & 0xf keeps each value within the 1-byte encoding.
        multi_var_int(1, |i| 0x30 + (i & 0xf), 0x31);
    }
}

#[test]
fn seek() {
    for e in ENDIANNESSES {
        let mut buffer = [0u8; 3];
        let mut writer = QuicheDataWriter::with_endianness(&mut buffer, e);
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
            let mut writer = QuicheDataWriter::with_endianness(&mut buffer, e);
            assert!(writer.seek(20));
            assert!(!writer.seek(1));
        }

        // Seeking several bytes past the end fails.
        {
            let mut writer = QuicheDataWriter::with_endianness(&mut buffer, e);
            assert!(!writer.seek(100));
        }

        // Seeking so far that arithmetic could overflow also fails.
        {
            let mut writer = QuicheDataWriter::with_endianness(&mut buffer, e);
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
        let mut reader = QuicheDataReader::new(&buffer);
        assert!(reader.previously_read_payload().is_empty());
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
            first_read_buffer,
            reader.previously_read_payload(),
            "previously_read_payload2"
        );
        assert_eq!(
            expected_remaining,
            reader.read_remaining_payload(),
            "read_remaining_payload"
        );
        assert!(reader.is_done_reading());
        assert_eq!(buffer, reader.full_payload(), "full_payload2");
        assert_eq!(
            buffer,
            reader.previously_read_payload(),
            "previously_read_payload3"
        );
    }
}
