//! quiche/http2/hpack/hpack_output_stream_test.cc at ac027f30, case for case. Negative controls check that a
//! wrong expected integer encoding fails and that bits outside bit_size are refused.

use super::hpack_output_stream::HpackOutputStream;

/// AppendBits appends from the most significant bit, and crosses a byte boundary.
#[test]
fn append_bits() {
    let mut output_stream = HpackOutputStream::new();
    let mut expected_str: Vec<u8> = Vec::new();

    output_stream.append_bits(0x1, 1);
    expected_str.push(0x00);
    *expected_str.last_mut().unwrap() |= 0x1 << 7;

    output_stream.append_bits(0x0, 1);

    output_stream.append_bits(0x3, 2);
    *expected_str.last_mut().unwrap() |= 0x3 << 4;

    output_stream.append_bits(0x0, 2);

    // Byte-crossing append.
    output_stream.append_bits(0x7, 3);
    *expected_str.last_mut().unwrap() |= 0x7 >> 1;
    expected_str.push(0x00);
    *expected_str.last_mut().unwrap() |= 0x7 << 7;

    output_stream.append_bits(0x0, 7);

    let str = output_stream.take_string();
    assert_eq!(expected_str, str);
}

/// `i` encoded with an `n`-bit prefix.
fn encode_uint32(n: u8, i: u32) -> Vec<u8> {
    let mut output_stream = HpackOutputStream::new();
    if n < 8 {
        output_stream.append_bits(0x00, usize::from(8 - n));
    }
    output_stream.append_uint32(i);
    output_stream.take_string()
}

// The {Number}ByteIntegers tests check that integers are encoded with an 8-bit prefix, or each N-bit prefix
// for N in 1 to 7, in exactly {Number} bytes.

#[test]
fn one_byte_integers_eight_bit_prefix() {
    // Minimum.
    assert_eq!(b"\x00".as_slice(), encode_uint32(8, 0x00));
    assert_eq!(b"\x7f".as_slice(), encode_uint32(8, 0x7f));
    // Maximum.
    assert_eq!(b"\xfe".as_slice(), encode_uint32(8, 0xfe));
}

#[test]
fn two_byte_integers_eight_bit_prefix() {
    // Minimum.
    assert_eq!(b"\xff\x00".as_slice(), encode_uint32(8, 0xff));
    assert_eq!(b"\xff\x01".as_slice(), encode_uint32(8, 0x0100));
    // Maximum.
    assert_eq!(b"\xff\x7f".as_slice(), encode_uint32(8, 0x017e));
}

#[test]
fn three_byte_integers_eight_bit_prefix() {
    // Minimum.
    assert_eq!(b"\xff\x80\x01".as_slice(), encode_uint32(8, 0x017f));
    assert_eq!(b"\xff\x80\x1e".as_slice(), encode_uint32(8, 0x0fff));
    // Maximum.
    assert_eq!(b"\xff\xff\x7f".as_slice(), encode_uint32(8, 0x40fe));
}

#[test]
fn four_byte_integers_eight_bit_prefix() {
    // Minimum.
    assert_eq!(b"\xff\x80\x80\x01".as_slice(), encode_uint32(8, 0x40ff));
    assert_eq!(b"\xff\x80\xfe\x03".as_slice(), encode_uint32(8, 0xffff));
    // Maximum.
    assert_eq!(b"\xff\xff\xff\x7f".as_slice(), encode_uint32(8, 0x002000fe));
}

#[test]
fn five_byte_integers_eight_bit_prefix() {
    // Minimum.
    assert_eq!(
        b"\xff\x80\x80\x80\x01".as_slice(),
        encode_uint32(8, 0x002000ff)
    );
    assert_eq!(
        b"\xff\x80\xfe\xff\x07".as_slice(),
        encode_uint32(8, 0x00ffffff)
    );
    // Maximum.
    assert_eq!(
        b"\xff\xff\xff\xff\x7f".as_slice(),
        encode_uint32(8, 0x100000fe)
    );
}

#[test]
fn six_byte_integers_eight_bit_prefix() {
    // Minimum.
    assert_eq!(
        b"\xff\x80\x80\x80\x80\x01".as_slice(),
        encode_uint32(8, 0x100000ff)
    );
    // Maximum.
    assert_eq!(
        b"\xff\x80\xfe\xff\xff\x0f".as_slice(),
        encode_uint32(8, 0xffffffff)
    );
}

#[test]
fn one_byte_integers_one_to_seven_bit_prefixes() {
    // Minimums.
    assert_eq!(b"\x00".as_slice(), encode_uint32(7, 0x00));
    assert_eq!(b"\x00".as_slice(), encode_uint32(6, 0x00));
    assert_eq!(b"\x00".as_slice(), encode_uint32(5, 0x00));
    assert_eq!(b"\x00".as_slice(), encode_uint32(4, 0x00));
    assert_eq!(b"\x00".as_slice(), encode_uint32(3, 0x00));
    assert_eq!(b"\x00".as_slice(), encode_uint32(2, 0x00));
    assert_eq!(b"\x00".as_slice(), encode_uint32(1, 0x00));

    // Maximums.
    assert_eq!(b"\x7e".as_slice(), encode_uint32(7, 0x7e));
    assert_eq!(b"\x3e".as_slice(), encode_uint32(6, 0x3e));
    assert_eq!(b"\x1e".as_slice(), encode_uint32(5, 0x1e));
    assert_eq!(b"\x0e".as_slice(), encode_uint32(4, 0x0e));
    assert_eq!(b"\x06".as_slice(), encode_uint32(3, 0x06));
    assert_eq!(b"\x02".as_slice(), encode_uint32(2, 0x02));
    assert_eq!(b"\x00".as_slice(), encode_uint32(1, 0x00));
}

#[test]
fn two_byte_integers_one_to_seven_bit_prefixes() {
    // Minimums.
    assert_eq!(b"\x7f\x00".as_slice(), encode_uint32(7, 0x7f));
    assert_eq!(b"\x3f\x00".as_slice(), encode_uint32(6, 0x3f));
    assert_eq!(b"\x1f\x00".as_slice(), encode_uint32(5, 0x1f));
    assert_eq!(b"\x0f\x00".as_slice(), encode_uint32(4, 0x0f));
    assert_eq!(b"\x07\x00".as_slice(), encode_uint32(3, 0x07));
    assert_eq!(b"\x03\x00".as_slice(), encode_uint32(2, 0x03));
    assert_eq!(b"\x01\x00".as_slice(), encode_uint32(1, 0x01));

    // Maximums.
    assert_eq!(b"\x7f\x7f".as_slice(), encode_uint32(7, 0xfe));
    assert_eq!(b"\x3f\x7f".as_slice(), encode_uint32(6, 0xbe));
    assert_eq!(b"\x1f\x7f".as_slice(), encode_uint32(5, 0x9e));
    assert_eq!(b"\x0f\x7f".as_slice(), encode_uint32(4, 0x8e));
    assert_eq!(b"\x07\x7f".as_slice(), encode_uint32(3, 0x86));
    assert_eq!(b"\x03\x7f".as_slice(), encode_uint32(2, 0x82));
    assert_eq!(b"\x01\x7f".as_slice(), encode_uint32(1, 0x80));
}

#[test]
fn three_byte_integers_one_to_seven_bit_prefixes() {
    // Minimums.
    assert_eq!(b"\x7f\x80\x01".as_slice(), encode_uint32(7, 0xff));
    assert_eq!(b"\x3f\x80\x01".as_slice(), encode_uint32(6, 0xbf));
    assert_eq!(b"\x1f\x80\x01".as_slice(), encode_uint32(5, 0x9f));
    assert_eq!(b"\x0f\x80\x01".as_slice(), encode_uint32(4, 0x8f));
    assert_eq!(b"\x07\x80\x01".as_slice(), encode_uint32(3, 0x87));
    assert_eq!(b"\x03\x80\x01".as_slice(), encode_uint32(2, 0x83));
    assert_eq!(b"\x01\x80\x01".as_slice(), encode_uint32(1, 0x81));

    // Maximums.
    assert_eq!(b"\x7f\xff\x7f".as_slice(), encode_uint32(7, 0x407e));
    assert_eq!(b"\x3f\xff\x7f".as_slice(), encode_uint32(6, 0x403e));
    assert_eq!(b"\x1f\xff\x7f".as_slice(), encode_uint32(5, 0x401e));
    assert_eq!(b"\x0f\xff\x7f".as_slice(), encode_uint32(4, 0x400e));
    assert_eq!(b"\x07\xff\x7f".as_slice(), encode_uint32(3, 0x4006));
    assert_eq!(b"\x03\xff\x7f".as_slice(), encode_uint32(2, 0x4002));
    assert_eq!(b"\x01\xff\x7f".as_slice(), encode_uint32(1, 0x4000));
}

#[test]
fn four_byte_integers_one_to_seven_bit_prefixes() {
    // Minimums.
    assert_eq!(b"\x7f\x80\x80\x01".as_slice(), encode_uint32(7, 0x407f));
    assert_eq!(b"\x3f\x80\x80\x01".as_slice(), encode_uint32(6, 0x403f));
    assert_eq!(b"\x1f\x80\x80\x01".as_slice(), encode_uint32(5, 0x401f));
    assert_eq!(b"\x0f\x80\x80\x01".as_slice(), encode_uint32(4, 0x400f));
    assert_eq!(b"\x07\x80\x80\x01".as_slice(), encode_uint32(3, 0x4007));
    assert_eq!(b"\x03\x80\x80\x01".as_slice(), encode_uint32(2, 0x4003));
    assert_eq!(b"\x01\x80\x80\x01".as_slice(), encode_uint32(1, 0x4001));

    // Maximums.
    assert_eq!(b"\x7f\xff\xff\x7f".as_slice(), encode_uint32(7, 0x20007e));
    assert_eq!(b"\x3f\xff\xff\x7f".as_slice(), encode_uint32(6, 0x20003e));
    assert_eq!(b"\x1f\xff\xff\x7f".as_slice(), encode_uint32(5, 0x20001e));
    assert_eq!(b"\x0f\xff\xff\x7f".as_slice(), encode_uint32(4, 0x20000e));
    assert_eq!(b"\x07\xff\xff\x7f".as_slice(), encode_uint32(3, 0x200006));
    assert_eq!(b"\x03\xff\xff\x7f".as_slice(), encode_uint32(2, 0x200002));
    assert_eq!(b"\x01\xff\xff\x7f".as_slice(), encode_uint32(1, 0x200000));
}

#[test]
fn five_byte_integers_one_to_seven_bit_prefixes() {
    // Minimums.
    assert_eq!(
        b"\x7f\x80\x80\x80\x01".as_slice(),
        encode_uint32(7, 0x20007f)
    );
    assert_eq!(
        b"\x3f\x80\x80\x80\x01".as_slice(),
        encode_uint32(6, 0x20003f)
    );
    assert_eq!(
        b"\x1f\x80\x80\x80\x01".as_slice(),
        encode_uint32(5, 0x20001f)
    );
    assert_eq!(
        b"\x0f\x80\x80\x80\x01".as_slice(),
        encode_uint32(4, 0x20000f)
    );
    assert_eq!(
        b"\x07\x80\x80\x80\x01".as_slice(),
        encode_uint32(3, 0x200007)
    );
    assert_eq!(
        b"\x03\x80\x80\x80\x01".as_slice(),
        encode_uint32(2, 0x200003)
    );
    assert_eq!(
        b"\x01\x80\x80\x80\x01".as_slice(),
        encode_uint32(1, 0x200001)
    );

    // Maximums.
    assert_eq!(
        b"\x7f\xff\xff\xff\x7f".as_slice(),
        encode_uint32(7, 0x1000007e)
    );
    assert_eq!(
        b"\x3f\xff\xff\xff\x7f".as_slice(),
        encode_uint32(6, 0x1000003e)
    );
    assert_eq!(
        b"\x1f\xff\xff\xff\x7f".as_slice(),
        encode_uint32(5, 0x1000001e)
    );
    assert_eq!(
        b"\x0f\xff\xff\xff\x7f".as_slice(),
        encode_uint32(4, 0x1000000e)
    );
    assert_eq!(
        b"\x07\xff\xff\xff\x7f".as_slice(),
        encode_uint32(3, 0x10000006)
    );
    assert_eq!(
        b"\x03\xff\xff\xff\x7f".as_slice(),
        encode_uint32(2, 0x10000002)
    );
    assert_eq!(
        b"\x01\xff\xff\xff\x7f".as_slice(),
        encode_uint32(1, 0x10000000)
    );
}

#[test]
fn six_byte_integers_one_to_seven_bit_prefixes() {
    // Minimums.
    assert_eq!(
        b"\x7f\x80\x80\x80\x80\x01".as_slice(),
        encode_uint32(7, 0x1000007f)
    );
    assert_eq!(
        b"\x3f\x80\x80\x80\x80\x01".as_slice(),
        encode_uint32(6, 0x1000003f)
    );
    assert_eq!(
        b"\x1f\x80\x80\x80\x80\x01".as_slice(),
        encode_uint32(5, 0x1000001f)
    );
    assert_eq!(
        b"\x0f\x80\x80\x80\x80\x01".as_slice(),
        encode_uint32(4, 0x1000000f)
    );
    assert_eq!(
        b"\x07\x80\x80\x80\x80\x01".as_slice(),
        encode_uint32(3, 0x10000007)
    );
    assert_eq!(
        b"\x03\x80\x80\x80\x80\x01".as_slice(),
        encode_uint32(2, 0x10000003)
    );
    assert_eq!(
        b"\x01\x80\x80\x80\x80\x01".as_slice(),
        encode_uint32(1, 0x10000001)
    );

    // Maximums.
    assert_eq!(
        b"\x7f\x80\xff\xff\xff\x0f".as_slice(),
        encode_uint32(7, 0xffffffff)
    );
    assert_eq!(
        b"\x3f\xc0\xff\xff\xff\x0f".as_slice(),
        encode_uint32(6, 0xffffffff)
    );
    assert_eq!(
        b"\x1f\xe0\xff\xff\xff\x0f".as_slice(),
        encode_uint32(5, 0xffffffff)
    );
    assert_eq!(
        b"\x0f\xf0\xff\xff\xff\x0f".as_slice(),
        encode_uint32(4, 0xffffffff)
    );
    assert_eq!(
        b"\x07\xf8\xff\xff\xff\x0f".as_slice(),
        encode_uint32(3, 0xffffffff)
    );
    assert_eq!(
        b"\x03\xfc\xff\xff\xff\x0f".as_slice(),
        encode_uint32(2, 0xffffffff)
    );
    assert_eq!(
        b"\x01\xfe\xff\xff\xff\x0f".as_slice(),
        encode_uint32(1, 0xffffffff)
    );
}

/// An integer with an N-bit prefix keeps the upper 8-N bits of the first byte.
#[test]
fn append_uint32_preserves_upper_bits() {
    let mut output_stream = HpackOutputStream::new();
    output_stream.append_bits(0x7f, 7);
    output_stream.append_uint32(0x01);
    let str = output_stream.take_string();
    assert_eq!(b"\xff\x00".as_slice(), str);
}

#[test]
fn append_bytes() {
    let mut output_stream = HpackOutputStream::new();

    output_stream.append_bytes(b"buffer1");
    output_stream.append_bytes(b"buffer2");

    let str = output_stream.take_string();
    assert_eq!(b"buffer1buffer2".as_slice(), str);
}

#[test]
fn bounded_take_string() {
    let mut output_stream = HpackOutputStream::new();

    output_stream.append_bytes(b"buffer12");
    output_stream.append_bytes(b"buffer456");

    let str = output_stream.bounded_take_string(9);
    assert_eq!(b"buffer12b".as_slice(), str);

    output_stream.append_bits(0x7f, 7);
    output_stream.append_uint32(0x11);
    let str = output_stream.bounded_take_string(9);
    assert_eq!(b"uffer456\xff".as_slice(), str);

    let str = output_stream.bounded_take_string(9);
    assert_eq!(b"\x10".as_slice(), str);
}

#[test]
fn mutable_string() {
    let mut output_stream = HpackOutputStream::new();

    output_stream.append_bytes(b"1");
    output_stream.mutable_string().extend_from_slice(b"2");

    output_stream.append_bytes(b"foo");
    output_stream.mutable_string().extend_from_slice(b"bar");

    let str = output_stream.take_string();
    assert_eq!(b"12foobar".as_slice(), str);
}

#[test]
#[should_panic(expected = "assertion `left == right` failed")]
fn negative_control_wrong_expected_integer() {
    assert_eq!(
        b"\xff\x80\xfe\xff\xff\x0e".as_slice(),
        encode_uint32(8, 0xffffffff)
    );
}

#[test]
#[should_panic(expected = "bits 0x4 exceed bit_size 2")]
fn negative_control_bits_outside_bit_size() {
    HpackOutputStream::new().append_bits(0x4, 2);
}
