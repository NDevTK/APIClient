//! quiche/http2/hpack/varint/hpack_varint_round_trip_test.cc at ac027f30, case for case: values at and around
//! each boundary of the number of extension bytes, for every prefix length, are encoded with HpackBlockBuilder
//! and decoded at every RandomDecoderTest cut, also with random bytes after them and with redundant extension
//! bytes. Its logging is not ported; the Encode case keeps EncodeNoRandom's checks. A negative control checks
//! that a wrong expected value fails.

use super::hpack_varint_decoder::HpackVarintDecoder;
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::test_tools::hpack_block_builder::HpackBlockBuilder;
use crate::quiche::http2::test_tools::random_decoder_test_base::{
    RandomDecoderTest, RandomDecoderTestBase, Validator, validate_done_and_offset,
};
use crate::quiche::http2::test_tools::verify_macros::{AssertionResult, expect_success};
use std::collections::BTreeSet;

/// The largest value whose encoding has `extension_bytes` extension bytes after a `prefix_length`-bit prefix.
fn hi_value_of_extension_bytes(extension_bytes: u32, prefix_length: u32) -> u64 {
    (1u64 << prefix_length) - 2
        + if extension_bytes == 0 {
            0
        } else {
            1u64 << (extension_bytes * 7)
        }
}

fn prefix_mask(prefix_length: u8) -> u8 {
    ((1u16 << prefix_length) - 1) as u8
}

#[derive(Default)]
struct HpackVarintRoundTripTest {
    base: RandomDecoderTestBase,
    decoder: HpackVarintDecoder,
    buffer: Vec<u8>,
    prefix_length: u8,
}

impl RandomDecoderTest for HpackVarintRoundTripTest {
    fn base(&mut self) -> &mut RandomDecoderTestBase {
        &mut self.base
    }

    fn start_decoding(&mut self, b: &mut DecodeBuffer<'_>) -> DecodeStatus {
        assert!(0 < b.remaining());
        let prefix = b.decode_uint8();
        self.decoder.start(prefix, self.prefix_length, b)
    }

    fn resume_decoding(&mut self, b: &mut DecodeBuffer<'_>) -> DecodeStatus {
        self.decoder.resume(b)
    }
}

impl HpackVarintRoundTripTest {
    /// Decodes the buffer every way, checking each decoding is done after `expected_offset` bytes with
    /// `expected_value`.
    fn decode_several_ways(
        &mut self,
        expected_value: u64,
        expected_offset: usize,
    ) -> AssertionResult {
        let validator: Validator<'_, Self> = Box::new(move |t, _, _| {
            if t.decoder.value() != expected_value {
                return Err(format!(
                    "Value doesn't match expected: {} != {expected_value}",
                    t.decoder.value()
                ));
            }
            Ok(())
        });
        let validator = validate_done_and_offset(expected_offset, Some(validator));
        // start_decoding needs the prefix byte in its first buffer.
        let return_non_zero_on_first = true;
        let buffer = self.buffer.clone();
        let mut b = DecodeBuffer::new(&buffer);
        self.decode_and_validate_several_ways(&mut b, return_non_zero_on_first, &validator)?;
        assert_eq!(expected_value, self.decoder.value());
        assert_eq!(expected_offset, b.offset());
        Ok(())
    }

    fn encode_no_random(&mut self, value: u64, prefix_length: u8) {
        assert!((3..=8).contains(&prefix_length));
        self.prefix_length = prefix_length;
        let mut bb = HpackBlockBuilder::default();
        bb.append_high_bits_and_varint(0, self.prefix_length, value);
        self.buffer = bb.buffer().to_vec();
        assert!(!self.buffer.is_empty());
        assert_eq!(
            self.buffer[0],
            self.buffer[0] & prefix_mask(self.prefix_length)
        );
    }

    /// As encode_no_random, with random bits above the prefix in the first byte.
    fn encode(&mut self, value: u64, prefix_length: u8) {
        self.encode_no_random(value, prefix_length);
        let prefix = self.buffer[0];
        let high = (u16::from(self.random().rand8()) << prefix_length) as u8;
        self.buffer[0] = prefix | high;
        assert_eq!(prefix, self.buffer[0] & prefix_mask(self.prefix_length));
    }

    /// Checks HpackBlockBuilder's encoding, which confirms that the values cover the range the case means.
    fn validate_encoding(&self, value: u64, minimum: u64, maximum: u64, expected_bytes: usize) {
        assert_eq!(expected_bytes, self.buffer.len());
        let mask = prefix_mask(self.prefix_length);
        if expected_bytes > 1 {
            assert_eq!(mask, self.buffer[0] & mask);
            let last = expected_bytes - 1;
            for (ndx, &byte) in self.buffer.iter().enumerate().take(last).skip(1) {
                // Every extension byte but the last has its high bit set.
                if value == minimum {
                    assert_eq!(0x80, byte, "ndx={ndx}");
                } else if value == maximum {
                    if expected_bytes < 11 {
                        assert_eq!(0xff, byte, "ndx={ndx}");
                    }
                } else {
                    assert_eq!(0x80, byte & 0x80, "ndx={ndx}");
                }
            }
            let byte = self.buffer[last];
            if value == minimum {
                if expected_bytes == 2 {
                    assert_eq!(0x00, byte);
                } else {
                    assert_eq!(0x01, byte);
                }
            } else if value == maximum {
                if expected_bytes < 11 {
                    assert_eq!(0x7f, byte);
                }
            } else {
                assert_eq!(0x00, byte & 0x80);
            }
        } else {
            assert_eq!(value, u64::from(self.buffer[0] & mask));
            assert!(value < u64::from(mask));
        }
    }

    fn encode_and_decode_values(
        &mut self,
        values: &BTreeSet<u64>,
        prefix_length: u8,
        expected_bytes: usize,
    ) {
        let minimum = *values.first().unwrap();
        let maximum = *values.last().unwrap();
        for &value in values {
            self.encode(value, prefix_length);
            let msg = format!(
                "value={value} (0x{value:x}), prefix_length={prefix_length}, expected_bytes={expected_bytes}\n{:02x?}",
                self.buffer
            );
            self.validate_encoding(value, minimum, maximum, expected_bytes);
            expect_success(
                self.decode_several_ways(value, expected_bytes)
                    .map_err(|e| format!("{e}\n{msg}")),
            );

            // Random bytes after the integer are ignored.
            let n = 1 + self.random().uniform(10) as usize;
            let extra = self.random().rand_string(n);
            self.buffer.extend_from_slice(&extra);
            expect_success(
                self.decode_several_ways(value, expected_bytes)
                    .map_err(|e| format!("{e}\n{msg}")),
            );

            // Extension bytes that add nothing leave the value as it is.
            if 1 < expected_bytes {
                self.buffer.truncate(expected_bytes);
                for total_bytes in expected_bytes + 1..=6 {
                    let back = self.buffer.last_mut().unwrap();
                    assert_eq!(0x00, 0x80 & *back);
                    *back |= 0x80;
                    self.buffer.push(0);
                    expect_success(
                        self.decode_several_ways(value, total_bytes)
                            .map_err(|e| format!("{e}\n{msg}")),
                    );
                }
            }
        }
    }

    /// Encodes and decodes all or some of the values in [start, start + range), the smallest and largest values
    /// encoded in `expected_bytes` unless that is the most there can be.
    fn encode_and_decode_values_in_range(
        &mut self,
        start: u64,
        range: u64,
        prefix_length: u8,
        expected_bytes: usize,
    ) {
        let beyond = start + range;
        if expected_bytes < 11 {
            // `beyond` needs one byte more.
            self.encode(beyond, prefix_length);
            assert_eq!(
                expected_bytes + 1,
                self.buffer.len(),
                "{:02x?}",
                self.buffer
            );
        }

        let mut values = BTreeSet::new();
        if range < 200 {
            values.extend(start..beyond);
        } else {
            // Some values of the range, with the smallest and largest that need exactly expected_bytes.
            values.extend([start, start + 1, beyond - 2, beyond - 1]);
            while values.len() < 100 {
                values.insert(self.random().uniform_in_range(start, beyond - 1));
            }
        }
        self.encode_and_decode_values(&values, prefix_length, expected_bytes);
    }
}

#[test]
fn encode() {
    let mut t = HpackVarintRoundTripTest::default();
    for prefix_length in 3..=8u8 {
        let hi: Vec<u64> = (0..10)
            .map(|n| hi_value_of_extension_bytes(n, u32::from(prefix_length)))
            .collect();
        let mut values = vec![0, 1];
        for v in hi {
            values.extend([v - 1, v, v + 1, v + 2, v + 3]);
        }
        for value in values {
            t.encode_no_random(value, prefix_length);
        }
    }
}

#[test]
fn from_spec_1337() {
    let mut t = HpackVarintRoundTripTest::default();
    let data = b"\x1f\x9a\x0a";
    let mut b = DecodeBuffer::new(data);
    let prefix_length = 5;
    let p = b.decode_uint8();
    assert_eq!(1, b.offset());
    assert_eq!(
        DecodeStatus::DecodeDone,
        t.decoder.start(p, prefix_length, &mut b)
    );
    assert_eq!(3, b.offset());
    assert_eq!(1337, t.decoder.value());

    t.encode_no_random(1337, prefix_length);
    assert_eq!(t.buffer, data);
}

#[test]
fn validate_prefix_only() {
    let mut t = HpackVarintRoundTripTest::default();
    for prefix_length in 3..=8u8 {
        let mask = prefix_mask(prefix_length);
        t.encode_and_decode_values_in_range(0, u64::from(mask), prefix_length, 1);
    }
}

/// The ValidateNExtensionBytes cases: for every prefix length, values from just past the largest with n - 1
/// extension bytes, over `range`.
fn validate_extension_bytes(n: u32, range: u64) {
    let mut t = HpackVarintRoundTripTest::default();
    for prefix_length in 3..=8u8 {
        let start = hi_value_of_extension_bytes(n - 1, u32::from(prefix_length)) + 1;
        let range = if range == 0 { u64::MAX - start } else { range };
        t.encode_and_decode_values_in_range(start, range, prefix_length, n as usize + 1);
    }
}

#[test]
fn validate_one_extension_byte() {
    validate_extension_bytes(1, 128);
}

#[test]
fn validate_two_extension_bytes() {
    validate_extension_bytes(2, 127 << 7);
}

#[test]
fn validate_three_extension_bytes() {
    validate_extension_bytes(3, 127 << 14);
}

#[test]
fn validate_four_extension_bytes() {
    validate_extension_bytes(4, 127 << 21);
}

#[test]
fn validate_five_extension_bytes() {
    validate_extension_bytes(5, 127 << 28);
}

#[test]
fn validate_six_extension_bytes() {
    validate_extension_bytes(6, 127 << 35);
}

#[test]
fn validate_seven_extension_bytes() {
    validate_extension_bytes(7, 127 << 42);
}

#[test]
fn validate_eight_extension_bytes() {
    validate_extension_bytes(8, 127 << 49);
}

#[test]
fn validate_nine_extension_bytes() {
    validate_extension_bytes(9, 127 << 56);
}

/// The range runs to 2^64 - 1, which `validate_extension_bytes` reads from a range of 0.
#[test]
fn validate_ten_extension_bytes() {
    validate_extension_bytes(10, 0);
}

/// Negative control: a value one off fails decode_several_ways.
#[test]
fn wrong_expectation_fails() {
    let mut t = HpackVarintRoundTripTest::default();
    t.encode(1337, 5);
    assert!(t.decode_several_ways(1338, 3).is_err());
}
