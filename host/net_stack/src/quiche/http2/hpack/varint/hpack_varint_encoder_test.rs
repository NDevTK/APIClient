//! quiche/http2/hpack/varint/hpack_varint_encoder_test.cc at ac027f30, case for case. The rows were generated
//! from the fetched file (8 short, 41 long and 8 last-byte-zero rows). A negative control checks that a wrong
//! expected encoding fails.

use super::hpack_varint_encoder::encode;

fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

#[rustfmt::skip]
const SHORT_TEST_DATA: &[(u8, u8, u64, u8)] = &[
    (0b1011_0010, 1, 0, 0b1011_0010),
    (0b1010_1100, 2, 2, 0b1010_1110),
    (0b1010_0000, 3, 6, 0b1010_0110),
    (0b1011_0000, 4, 13, 0b1011_1101),
    (0b1010_0000, 5, 8, 0b1010_1000),
    (0b1100_0000, 6, 48, 0b1111_0000),
    (0b1000_0000, 7, 99, 0b1110_0011),
    (0b0000_0000, 5, 10, 0b0000_1010),
];

#[test]
fn short() {
    for &(high_bits, prefix_length, value, expected_encoding) in SHORT_TEST_DATA {
        let mut output = Vec::new();
        encode(high_bits, prefix_length, value, &mut output);
        assert_eq!(1, output.len());
        assert_eq!(expected_encoding, output[0]);
    }
}

#[rustfmt::skip]
const LONG_TEST_DATA: &[(u8, u8, u64, &str)] = &[
    (0b1001_1000, 3, 103, "9f60"),
    (0b1001_0000, 4, 57, "9f2a"),
    (0b1100_0000, 5, 158, "df7f"),
    (0b0100_0000, 6, 65, "7f02"),
    (0b0000_0000, 7, 200, "7f49"),
    (0b1001_1000, 3, 12345, "9fb260"),
    (0b1001_0000, 4, 5401, "9f8a2a"),
    (0b1100_0000, 5, 16327, "dfa87f"),
    (0b0100_0000, 6, 399, "7fd002"),
    (0b0000_0000, 7, 9598, "7fff49"),
    (0b1001_1000, 3, 1579281, "9f8ab260"),
    (0b1001_0000, 4, 689488, "9fc18a2a"),
    (0b1100_0000, 5, 2085964, "dfada87f"),
    (0b0100_0000, 6, 43103, "7fa0d002"),
    (0b0000_0000, 7, 1212541, "7ffeff49"),
    (0b1001_1000, 3, 202147110, "9f9f8ab260"),
    (0b1001_0000, 4, 88252593, "9fa2c18a2a"),
    (0b1100_0000, 5, 266999535, "dfd0ada87f"),
    (0b0100_0000, 6, 5509304, "7ff9a0d002"),
    (0b0000_0000, 7, 155189149, "7f9efeff49"),
    (0b1001_1000, 3, 3311978140938, "9f83aa9f8ab260"),
    (0b1001_0000, 4, 1445930244223, "9ff0b0a2c18a2a"),
    (0b1100_0000, 5, 4374519874169, "dfda84d0ada87f"),
    (0b0100_0000, 6, 90263420404, "7fb5fbf9a0d002"),
    (0b0000_0000, 7, 2542616951118, "7fcff19efeff49"),
    (0b1001_1000, 3, 54263449861016696, "9ff19883aa9f8ab260"),
    (0b1001_0000, 4, 23690121121119891, "9f84fdf0b0a2c18a2a"),
    (0b1100_0000, 5, 71672133617889215, "dfa0dfda84d0ada87f"),
    (0b0100_0000, 6, 1478875878881374, "7f9ff0b5fbf9a0d002"),
    (0b0000_0000, 7, 41658236125045114, "7ffbc1cff19efeff49"),
    (0b1001_1000, 3, 12832019021693745307, "9f94f1f19883aa9f8ab201"),
    (0b1001_0000, 4, 9980690937382242223, "9fa08f84fdf0b0a2c18a01"),
    (0b1100_0000, 5, 12131360551794650846, "dfbfdda0dfda84d0ada801"),
    (0b0100_0000, 6, 15006530362736632796, "7f9dc79ff0b5fbf9a0d001"),
    (0b0000_0000, 7, 18445754019193211014, "7f8790fbc1cff19efeff01"),
    (0b1001_1000, 3, 18446744073709551615, "9ff8ffffffffffffffff01"),
    (0b1001_0000, 4, 18446744073709551615, "9ff0ffffffffffffffff01"),
    (0b1100_0000, 5, 18446744073709551615, "dfe0ffffffffffffffff01"),
    (0b0100_0000, 6, 18446744073709551615, "7fc0ffffffffffffffff01"),
    (0b0000_0000, 7, 18446744073709551615, "7f80ffffffffffffffff01"),
    (0b0000_0000, 5, 1337, "1f9a0a"),
];

/// Encodes each long row and compares it with its expected bytes.
fn check_long(rows: &[(u8, u8, u64, &str)]) {
    for &(high_bits, prefix_length, value, expected_encoding) in rows {
        let mut output = Vec::new();
        encode(high_bits, prefix_length, value, &mut output);
        assert_eq!(hex(expected_encoding), output, "{value}");
    }
}

#[test]
fn long() {
    check_long(LONG_TEST_DATA);
}

#[rustfmt::skip]
const LAST_BYTE_IS_ZERO_TEST_DATA: &[(u8, u8, u64, u8)] = &[
    (0b1011_0010, 1, 1, 0b1011_0011),
    (0b1010_1100, 2, 3, 0b1010_1111),
    (0b1010_1000, 3, 7, 0b1010_1111),
    (0b1011_0000, 4, 15, 0b1011_1111),
    (0b1010_0000, 5, 31, 0b1011_1111),
    (0b1100_0000, 6, 63, 0b1111_1111),
    (0b1000_0000, 7, 127, 0b1111_1111),
    (0b0000_0000, 8, 255, 0b1111_1111),
];

#[test]
fn last_byte_is_zero() {
    for &(high_bits, prefix_length, value, expected_encoding_first_byte) in
        LAST_BYTE_IS_ZERO_TEST_DATA
    {
        let mut output = Vec::new();
        encode(high_bits, prefix_length, value, &mut output);
        assert_eq!(2, output.len());
        assert_eq!(expected_encoding_first_byte, output[0]);
        assert_eq!(0b0000_0000, output[1]);
    }
}

#[test]
fn append() {
    let mut output = b"foo".to_vec();
    assert_eq!(hex("666f6f"), output);

    encode(0b1001_1000, 3, 103, &mut output);
    assert_eq!(hex("666f6f9f60"), output);

    encode(0b1010_0000, 5, 8, &mut output);
    assert_eq!(hex("666f6f9f60a8"), output);

    encode(0b1001_1000, 3, 202147110, &mut output);
    assert_eq!(hex("666f6f9f60a89f9f8ab260"), output);
}

/// Negative control: a row whose expected encoding is one bit off fails.
#[test]
fn wrong_expectation_fails() {
    let wrong = std::panic::catch_unwind(|| check_long(&[(0b0000_0000, 5, 1337, "1f9a0b")]));
    assert!(wrong.is_err());
}
