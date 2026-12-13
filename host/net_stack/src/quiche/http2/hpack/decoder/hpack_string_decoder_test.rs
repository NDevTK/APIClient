//! quiche/http2/hpack/decoder/hpack_string_decoder_test.cc at 0b2bc13f, case for case. The collector listens
//! directly, where quiche wraps it in a logging listener. The validator does not clear the collector after
//! checking it, as quiche's does: start_decoding clears it before each decoding. A negative control checks
//! that a wrong expected string, or a wrong H bit, fails.

use super::hpack_string_decoder::HpackStringDecoder;
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::test_tools::hpack_block_builder::HpackBlockBuilder;
use crate::quiche::http2::test_tools::hpack_string_collector::HpackStringCollector;
use crate::quiche::http2::test_tools::random_decoder_test_base::{
    RandomDecoderTest, RandomDecoderTestBase, Validator, validate_done_and_empty,
    validate_done_and_offset, validate_error,
};
use crate::quiche::http2::test_tools::verify_macros::{
    expect_success, http2_verify_eq, http2_verify_ne,
};

const MAY_RETURN_ZERO_ON_FIRST: bool = false;
const COMPRESSED: bool = true;
const UNCOMPRESSED: bool = false;

#[derive(Default)]
struct HpackStringDecoderTest {
    base: RandomDecoderTestBase,
    decoder: HpackStringDecoder,
    collector: HpackStringCollector,
    start_decoding_calls: usize,
}

impl RandomDecoderTest for HpackStringDecoderTest {
    fn base(&mut self) -> &mut RandomDecoderTestBase {
        &mut self.base
    }

    fn start_decoding(&mut self, b: &mut DecodeBuffer<'_>) -> DecodeStatus {
        self.start_decoding_calls += 1;
        self.collector.clear();
        self.decoder.start(b, &mut self.collector)
    }

    fn resume_decoding(&mut self, b: &mut DecodeBuffer<'_>) -> DecodeStatus {
        self.decoder.resume(b, &mut self.collector)
    }
}

/// Checks that the collector holds `expected_str`, and that it equals a collector built from it exactly when
/// it does.
fn make_validator<'v>(
    expected_str: &'v [u8],
    expected_huffman: bool,
) -> Validator<'v, HpackStringDecoderTest> {
    Box::new(move |t, _, _| {
        let result = t.collector.collected(expected_str, expected_huffman);
        let expected = HpackStringCollector::new(expected_str, expected_huffman);
        if result.is_ok() {
            http2_verify_eq!(t.collector, expected);
        } else {
            http2_verify_ne!(t.collector, expected);
        }
        result
    })
}

#[test]
fn decode_empty_string() {
    let mut t = HpackStringDecoderTest::default();
    {
        let validator = validate_done_and_empty(Some(make_validator(b"", COMPRESSED)));
        let data = [0x80u8];
        let mut b = DecodeBuffer::new(&data);
        expect_success(t.decode_and_validate_several_ways(
            &mut b,
            MAY_RETURN_ZERO_ON_FIRST,
            &validator,
        ));
    }
    {
        // Decoding stops after the empty string.
        let validator = validate_done_and_offset(1, Some(make_validator(b"", UNCOMPRESSED)));
        let data = [0x00u8, 0xff];
        let mut b = DecodeBuffer::new(&data);
        assert_eq!(2, b.remaining());
        expect_success(t.decode_and_validate_several_ways(
            &mut b,
            MAY_RETURN_ZERO_ON_FIRST,
            &validator,
        ));
        assert_eq!(1, b.remaining());
    }
}

#[test]
fn decode_short_string() {
    let mut t = HpackStringDecoderTest::default();
    {
        // Decoding stops after the string.
        let validator =
            validate_done_and_offset(11, Some(make_validator(b"start end.", COMPRESSED)));
        let data = b"\x8astart end.Don't peek at this.\0";
        let mut b = DecodeBuffer::new(data);
        expect_success(t.decode_and_validate_several_ways(
            &mut b,
            MAY_RETURN_ZERO_ON_FIRST,
            &validator,
        ));
    }
    {
        let validator =
            validate_done_and_offset(11, Some(make_validator(b"start end.", UNCOMPRESSED)));
        let data = b"\x0astart end.";
        let mut b = DecodeBuffer::new(data);
        expect_success(t.decode_and_validate_several_ways(
            &mut b,
            MAY_RETURN_ZERO_ON_FIRST,
            &validator,
        ));
    }
}

#[test]
fn decode_long_strings() {
    let mut t = HpackStringDecoderTest::default();
    let name = t.random().rand_string(1024);
    let value = t.random().rand_string(65536);
    let mut hbb = HpackBlockBuilder::default();

    hbb.append_string(false, &name);
    let offset_after_name = hbb.size();
    assert_eq!(3 + name.len(), offset_after_name);

    hbb.append_string(true, &value);
    let offset_after_value = hbb.size();
    assert_eq!(3 + name.len() + 4 + value.len(), offset_after_value);

    let mut b = DecodeBuffer::new(hbb.buffer());

    // The name...
    expect_success(t.decode_and_validate_several_ways(
        &mut b,
        MAY_RETURN_ZERO_ON_FIRST,
        &validate_done_and_offset(offset_after_name, Some(make_validator(&name, UNCOMPRESSED))),
    ));
    assert_eq!(offset_after_name, b.offset());
    assert_eq!(offset_after_value - offset_after_name, b.remaining());

    // ...then the value.
    expect_success(t.decode_and_validate_several_ways(
        &mut b,
        MAY_RETURN_ZERO_ON_FIRST,
        &validate_done_and_offset(
            offset_after_value - offset_after_name,
            Some(make_validator(&value, COMPRESSED)),
        ),
    ));
    assert_eq!(offset_after_value, b.offset());
    assert_eq!(0, b.remaining());
}

#[test]
fn error_on_excessively_long_strings() {
    let mut t = HpackStringDecoderTest::default();
    // Not Huffman encoded, and a length of 2^63 + 17.
    let mut input = vec![
        0x7f, 0x92, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00,
    ];
    let partial_string = t.random().rand_string(1024);
    input.extend_from_slice(&partial_string);
    let mut b = DecodeBuffer::new(&input);
    expect_success(t.decode_and_validate_several_ways(
        &mut b,
        MAY_RETURN_ZERO_ON_FIRST,
        &validate_error(),
    ));
}

/// Negative controls: a string that differs from the expected one in a byte, or in its H bit, fails, and a
/// valid string is not a DecodeError.
#[test]
fn wrong_expectation_fails() {
    let mut t = HpackStringDecoderTest::default();
    let data = b"\x0astart end.";
    for validator in [
        validate_done_and_offset(11, Some(make_validator(b"start end!", UNCOMPRESSED))),
        validate_done_and_offset(11, Some(make_validator(b"start end.", COMPRESSED))),
        validate_error(),
    ] {
        let mut b = DecodeBuffer::new(data);
        assert!(
            t.decode_and_validate_several_ways(&mut b, MAY_RETURN_ZERO_ON_FIRST, &validator)
                .is_err()
        );
    }
}
