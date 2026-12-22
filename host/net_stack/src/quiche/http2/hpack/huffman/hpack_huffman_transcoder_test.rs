//! quiche/http2/hpack/huffman/hpack_huffman_transcoder_test.cc at ac027f30, case for case: strings encoded with
//! the Huffman encoder decode to themselves, in buffers cut many ways. Each parameterized instantiation is one
//! loop iteration with a fresh fixture. A negative control checks that a wrong expectation fails.

use super::hpack_huffman_decoder::HpackHuffmanDecoder;
use super::hpack_huffman_encoder::{huffman_encode, huffman_size};
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::test_tools::random_decoder_test_base::{
    RandomDecoderTest, RandomDecoderTestBase, validate_done_and_empty_no_arg,
};
use crate::quiche::http2::test_tools::verify_macros::{
    AssertionResult, expect_success, http2_verify_eq,
};

/// The printable ASCII characters, ' ' to '~'.
fn gen_ascii_non_control_set() -> Vec<u8> {
    (b' '..0x7f).collect()
}

struct HpackHuffmanTranscoderTest {
    base: RandomDecoderTestBase,
    ascii_non_control_set: Vec<u8>,
    decoder: HpackHuffmanDecoder,
    output_buffer: Vec<u8>,
    input_bytes_seen: usize,
    input_bytes_expected: usize,
}

impl HpackHuffmanTranscoderTest {
    fn new() -> Self {
        Self {
            // The decoder may succeed with an empty accumulator at many boundaries before the whole string is
            // decoded.
            base: RandomDecoderTestBase {
                stop_decode_on_done: false,
                ..Default::default()
            },
            ascii_non_control_set: gen_ascii_non_control_set(),
            decoder: HpackHuffmanDecoder::default(),
            output_buffer: Vec::new(),
            input_bytes_seen: 0,
            input_bytes_expected: 0,
        }
    }

    fn transcode_and_validate_several_ways_expecting(
        &mut self,
        plain: &[u8],
        expected_huffman: &[u8],
    ) -> AssertionResult {
        let encoded_size = huffman_size(plain);
        let mut encoded = Vec::new();
        huffman_encode(plain, encoded_size, &mut encoded);
        http2_verify_eq!(encoded_size, encoded.len());
        if !expected_huffman.is_empty() || plain.is_empty() {
            http2_verify_eq!(encoded, expected_huffman);
        }
        self.input_bytes_expected = encoded.len();
        let validator = validate_done_and_empty_no_arg(Box::new(|t: &Self| {
            http2_verify_eq!(t.output_buffer.len(), plain.len());
            http2_verify_eq!(t.output_buffer, plain);
            Ok(())
        }));
        let mut db = DecodeBuffer::new(&encoded);
        let return_non_zero_on_first = false;
        self.decode_and_validate_several_ways(&mut db, return_non_zero_on_first, &validator)
    }

    fn transcode_and_validate_several_ways(&mut self, plain: &[u8]) -> AssertionResult {
        self.transcode_and_validate_several_ways_expecting(plain, b"")
    }

    fn random_ascii_non_control_string(&mut self, length: usize) -> Vec<u8> {
        let alphabet = self.ascii_non_control_set.clone();
        self.random().rand_string_with_alphabet(length, &alphabet)
    }

    fn random_bytes(&mut self, length: usize) -> Vec<u8> {
        self.random().rand_string(length)
    }
}

impl RandomDecoderTest for HpackHuffmanTranscoderTest {
    fn base(&mut self) -> &mut RandomDecoderTestBase {
        &mut self.base
    }

    fn start_decoding(&mut self, b: &mut DecodeBuffer<'_>) -> DecodeStatus {
        self.input_bytes_seen = 0;
        self.output_buffer.clear();
        self.decoder.reset();
        self.resume_decoding(b)
    }

    fn resume_decoding(&mut self, b: &mut DecodeBuffer<'_>) -> DecodeStatus {
        self.input_bytes_seen += b.remaining();
        let sp = &b.cursor()[..b.remaining()];
        if self.decoder.decode(sp, &mut self.output_buffer) {
            b.advance_cursor(b.remaining());
            // The bytes were decoded, or buffered.
            assert!(self.input_bytes_seen <= self.input_bytes_expected);
            // Whether the end of the encoded string is reached.
            if self.input_bytes_expected == self.input_bytes_seen {
                if self.decoder.input_properly_terminated() {
                    return DecodeStatus::DecodeDone;
                } else {
                    return DecodeStatus::DecodeError;
                }
            }
            return DecodeStatus::DecodeInProgress;
        }
        DecodeStatus::DecodeError
    }
}

#[test]
fn round_trip_random_ascii_non_control_string() {
    let mut t = HpackHuffmanTranscoderTest::new();
    for length in 0..20 {
        let s = t.random_ascii_non_control_string(length);
        expect_success(t.transcode_and_validate_several_ways(&s));
    }
}

#[test]
fn round_trip_random_bytes() {
    let mut t = HpackHuffmanTranscoderTest::new();
    for length in 0..20 {
        let s = t.random_bytes(length);
        expect_success(t.transcode_and_validate_several_ways(&s));
    }
}

/// Each character next to every other, before and after; one fixture per character, as quiche's Range(0, 256)
/// instantiates.
#[test]
fn round_trip_adjacent_char() {
    for c in 0..=255u8 {
        let mut t = HpackHuffmanTranscoderTest::new();
        let mut s = Vec::new();
        for a in 0..=255u8 {
            s.push(a);
            s.push(c);
            s.push(a);
        }
        expect_success(t.transcode_and_validate_several_ways(&s));
    }
}

/// Each character repeated; one fixture per (character, count), as quiche's Combine(Range(0, 256), Values(1, 2,
/// 3, 4, 8, 16, 32)) instantiates.
#[test]
fn round_trip_repeated_char() {
    for c in 0..=255u8 {
        for length in [1, 2, 3, 4, 8, 16, 32] {
            let mut t = HpackHuffmanTranscoderTest::new();
            expect_success(t.transcode_and_validate_several_ways(&vec![c; length]));
        }
    }
}

#[test]
fn negative_control_wrong_expected_huffman() {
    let mut t = HpackHuffmanTranscoderTest::new();
    let right = [0xa8, 0xeb, 0x10, 0x64, 0x9c, 0xbf];
    expect_success(t.transcode_and_validate_several_ways_expecting(b"no-cache", &right));
    let wrong = [0xa8, 0xeb, 0x10, 0x64, 0x9c, 0xbe];
    let r = t.transcode_and_validate_several_ways_expecting(b"no-cache", &wrong);
    assert!(r.unwrap_err().contains("expected_huffman"));
}
