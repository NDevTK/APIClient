//! quiche/http2/decoder/decode_buffer_test.cc at 0b2bc13f, case for case.
//! - NonNullBufferRequired has no counterpart, since a slice is never null.
//! - TwoSubsets and BaseCursorAdvanced are compile errors here. They run as compile_fail doctests on
//!   DecodeBufferSubset::new and DecodeBuffer::advance_cursor, and DecodeBufferSubset's doctest, which
//!   compiles, is their positive control.

use super::decode_buffer::{DecodeBuffer, DecodeBufferSubset};
#[cfg(debug_assertions)]
use crate::quiche::http2::test_tools::quiche_test::expect_debug_death;

#[test]
fn decodes_fixed_ints() {
    let data = b"\x01\x12\x23\x34\x45\x56\x67\x78\x89\x9a";
    let mut b1 = DecodeBuffer::new(data);
    assert_eq!(1, b1.decode_uint8());
    assert_eq!(0x1223, b1.decode_uint16());
    assert_eq!(0x34_4556, b1.decode_uint24());
    assert_eq!(0x6778_899A, b1.decode_uint32());
}

// The buffer points into its input and does not copy it.
#[test]
fn has_not_copied_input() {
    let data = b"ab";
    let mut b1 = DecodeBuffer::new(data);

    assert_eq!(2, b1.remaining());
    assert_eq!(0, b1.offset());
    assert!(!b1.empty());
    assert_eq!(data.as_ptr(), b1.cursor().as_ptr()); // cursor points to input buffer
    assert!(b1.has_data());

    b1.advance_cursor(1);

    assert_eq!(1, b1.remaining());
    assert_eq!(1, b1.offset());
    assert!(!b1.empty());
    assert_eq!(data[1..].as_ptr(), b1.cursor().as_ptr());
    assert!(b1.has_data());

    b1.advance_cursor(1);

    assert_eq!(0, b1.remaining());
    assert_eq!(2, b1.offset());
    assert!(b1.empty());
    assert_eq!(data[2..].as_ptr(), b1.cursor().as_ptr());
    assert!(!b1.has_data());

    let b2 = DecodeBuffer::new(&data[..0]);
    assert_eq!(0, b2.remaining());
    assert_eq!(0, b2.offset());
    assert!(b2.empty());
    assert_eq!(data.as_ptr(), b2.cursor().as_ptr());
    assert!(!b2.has_data());
}

// A subset can't go beyond the end of the base buffer.
#[test]
fn decode_buffer_subset_limited() {
    let data = b"abc";
    let mut base = DecodeBuffer::new(data);
    base.advance_cursor(1);
    let subset = DecodeBufferSubset::new(&mut base, 100);
    assert_eq!(2, subset.full_size());
}

// A subset advances the cursor of its base when it is dropped.
#[test]
fn decode_buffer_subset_advances_cursor() {
    let data = b"abc";
    let size = data.len();
    assert_eq!(3, size);
    let mut base = DecodeBuffer::new(data);
    let base_full_size = base.full_size();
    {
        // First no change to the cursor.
        let subset = DecodeBufferSubset::new(&mut base, size + 100);
        assert_eq!(size, subset.full_size());
        assert_eq!(base_full_size, subset.full_size());
        assert_eq!(0, subset.offset());
    }
    assert_eq!(0, base.offset());
    assert_eq!(size, base.remaining());
}

#[cfg(debug_assertions)]
#[test]
fn modest_buffer_size_required() {
    expect_debug_death(
        || {
            let data = vec![0u8; DecodeBuffer::MAX_DECODE_BUFFER_LENGTH + 1];
            DecodeBuffer::new(&data).full_size()
        },
        "Max.*Length",
    );
}

#[cfg(debug_assertions)]
#[test]
fn limited_advance() {
    {
        // Advancing right up to the end is OK.
        let data = b"abc";
        let mut b = DecodeBuffer::new(data);
        b.advance_cursor(3); // OK
        assert!(b.empty());
    }
    expect_debug_death(
        || {
            // Going beyond is not OK.
            let data = b"abc";
            let mut b = DecodeBuffer::new(data);
            b.advance_cursor(4);
        },
        "Remaining",
    );
}

#[cfg(debug_assertions)]
#[test]
fn decode_uint8_past_end() {
    let data = [0x12u8, 0x23];
    let mut b = DecodeBuffer::new(&data);
    assert_eq!(2, b.full_size());
    assert_eq!(0x1223, b.decode_uint16());
    expect_debug_death(move || b.decode_uint8(), "Remaining");
}

#[cfg(debug_assertions)]
#[test]
fn decode_uint16_over_end() {
    let data = [0x12u8, 0x23, 0x34];
    let mut b = DecodeBuffer::new(&data);
    assert_eq!(3, b.full_size());
    assert_eq!(0x1223, b.decode_uint16());
    expect_debug_death(move || b.decode_uint16(), "Remaining");
}
