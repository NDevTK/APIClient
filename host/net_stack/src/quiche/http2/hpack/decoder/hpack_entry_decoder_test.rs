//! quiche/http2/hpack/decoder/hpack_entry_decoder_test.cc at 0b2bc13f, case for case; each TEST_P loops over the
//! three literal kinds. The collector listens directly, where quiche wraps it in a logging listener. A negative
//! control checks that a wrong expected index, name or value fails.

use super::hpack_decoding_error::HpackDecodingError;
use super::hpack_entry_decoder::HpackEntryDecoder;
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::hpack::http2_hpack_constants::HpackEntryType;
use crate::quiche::http2::test_tools::hpack_block_builder::HpackBlockBuilder;
use crate::quiche::http2::test_tools::hpack_entry_collector::HpackEntryCollector;
use crate::quiche::http2::test_tools::random_decoder_test_base::{
    NoArgValidator, RandomDecoderTest, RandomDecoderTestBase, Validator,
    validate_done_and_empty_no_arg, validate_error,
};
use crate::quiche::http2::test_tools::verify_macros::{AssertionResult, expect_success};

#[derive(Default)]
struct HpackEntryDecoderTest {
    base: RandomDecoderTestBase,
    decoder: HpackEntryDecoder,
    collector: HpackEntryCollector,
}

impl RandomDecoderTest for HpackEntryDecoderTest {
    fn base(&mut self) -> &mut RandomDecoderTestBase {
        &mut self.base
    }

    fn start_decoding(&mut self, b: &mut DecodeBuffer<'_>) -> DecodeStatus {
        self.collector.clear();
        self.decoder.start(b, &mut self.collector)
    }

    fn resume_decoding(&mut self, b: &mut DecodeBuffer<'_>) -> DecodeStatus {
        self.decoder.resume(b, &mut self.collector)
    }
}

impl HpackEntryDecoderTest {
    /// start_decoding needs the entry's first byte in its first buffer.
    fn decode_several_ways(
        &mut self,
        db: &mut DecodeBuffer<'_>,
        validator: &Validator<'_, Self>,
    ) -> AssertionResult {
        self.decode_and_validate_several_ways(db, true, validator)
    }

    /// Decodes `bytes` every way, checking each decoding is done with the input consumed and passes `do_check`,
    /// and then that the collector still passes it.
    fn check(&mut self, bytes: &[u8], do_check: NoArgValidator<'_, Self>) -> AssertionResult {
        let mut db = DecodeBuffer::new(bytes);
        let do_check = std::rc::Rc::new(do_check);
        let inner = do_check.clone();
        self.decode_several_ways(
            &mut db,
            &validate_done_and_empty_no_arg(Box::new(move |t| inner(t))),
        )?;
        do_check(self)
    }
}

#[test]
fn indexed_header_literals() {
    let mut t = HpackEntryDecoderTest::default();
    // Index 2.
    expect_success(t.check(
        b"\x82",
        Box::new(|t| t.collector.validate_indexed_header(2)),
    ));
    t.collector.clear();
    // Index 126.
    expect_success(t.check(
        b"\xfe",
        Box::new(|t| t.collector.validate_indexed_header(126)),
    ));
    t.collector.clear();
    // Index 127.
    expect_success(t.check(
        b"\xff\x00",
        Box::new(|t| t.collector.validate_indexed_header(127)),
    ));
    t.collector.clear();
    // Index 2^63 + 17, past an index's 32 bits.
    let input = b"\xff\x92\xff\xff\xff\xff\xff\xff\xff\xff\x00";
    let mut b = DecodeBuffer::new(input);
    expect_success(t.decode_several_ways(&mut b, &validate_error()));
    assert_eq!(t.decoder.error(), HpackDecodingError::IndexVarintError);
}

#[test]
fn indexed_header_various() {
    let mut t = HpackEntryDecoderTest::default();
    // Indices at encoding and table boundaries.
    for ndx in [1u64, 2, 61, 62, 63, 126, 127, 254, 255, 256] {
        let mut hbb = HpackBlockBuilder::default();
        hbb.append_indexed_header(ndx);
        expect_success(t.check(
            hbb.buffer(),
            Box::new(move |t| t.collector.validate_indexed_header(ndx)),
        ));
    }
}

#[test]
fn indexed_literal_value_literal() {
    let mut t = HpackEntryDecoderTest::default();
    // Literal indexed with name index 0x40 (0x3f + 0x01), value length 13, value.
    let input = b"\x7f\x01\x0dcustom-header";
    expect_success(t.check(
        input,
        Box::new(|t| {
            t.collector.validate_literal_value_header(
                HpackEntryType::IndexedLiteralHeader,
                0x40,
                false,
                b"custom-header",
            )
        }),
    ));
}

#[test]
fn indexed_literal_name_value_literal() {
    let mut t = HpackEntryDecoderTest::default();
    // Literal indexed, name length 10, name, value length 13, value.
    let input = b"\x40\x0acustom-key\x0dcustom-header";
    expect_success(t.check(
        input,
        Box::new(|t| {
            t.collector.validate_literal_name_value_header(
                HpackEntryType::IndexedLiteralHeader,
                false,
                b"custom-key",
                false,
                b"custom-header",
            )
        }),
    ));
}

#[test]
fn dynamic_table_size_update_literal() {
    let mut t = HpackEntryDecoderTest::default();
    // A size update to 31.
    expect_success(t.check(
        b"\x3f\x00",
        Box::new(|t| t.collector.validate_dynamic_table_size_update(31)),
    ));
}

const ALL_LITERAL_TYPES: [HpackEntryType; 3] = [
    HpackEntryType::IndexedLiteralHeader,
    HpackEntryType::UnindexedLiteralHeader,
    HpackEntryType::NeverIndexedLiteralHeader,
];

#[test]
fn rand_name_index_and_literal_value() {
    for entry_type in ALL_LITERAL_TYPES {
        let mut t = HpackEntryDecoderTest::default();
        for n in 0..10 {
            let ndx = 1 + usize::from(t.random().rand8());
            let value_is_huffman_encoded = n % 2 == 0;
            let len = usize::from(t.random().rand8());
            let value = t.random().rand_string(len);
            let mut hbb = HpackBlockBuilder::default();
            hbb.append_name_index_and_literal_value(
                entry_type,
                ndx as u64,
                value_is_huffman_encoded,
                &value,
            );
            expect_success(t.check(
                hbb.buffer(),
                Box::new(move |t| {
                    t.collector.validate_literal_value_header(
                        entry_type,
                        ndx,
                        value_is_huffman_encoded,
                        &value,
                    )
                }),
            ));
        }
    }
}

#[test]
fn rand_literal_name_and_value() {
    for entry_type in ALL_LITERAL_TYPES {
        let mut t = HpackEntryDecoderTest::default();
        for n in 0..10 {
            let name_is_huffman_encoded = (n & 1) == 0;
            let name_len = 1 + usize::from(t.random().rand8());
            let name = t.random().rand_string(name_len);
            let value_is_huffman_encoded = (n & 2) == 0;
            let value_len = t.random().skewed(10) as usize;
            let value = t.random().rand_string(value_len);
            let mut hbb = HpackBlockBuilder::default();
            hbb.append_literal_name_and_value(
                entry_type,
                name_is_huffman_encoded,
                &name,
                value_is_huffman_encoded,
                &value,
            );
            expect_success(t.check(
                hbb.buffer(),
                Box::new(move |t| {
                    t.collector.validate_literal_name_value_header(
                        entry_type,
                        name_is_huffman_encoded,
                        &name,
                        value_is_huffman_encoded,
                        &value,
                    )
                }),
            ));
        }
    }
}

/// Negative controls: a wrong index, kind, name or H bit fails, and a valid entry is not a DecodeError.
#[test]
fn wrong_expectation_fails() {
    let mut t = HpackEntryDecoderTest::default();
    assert!(
        t.check(
            b"\x82",
            Box::new(|t| t.collector.validate_indexed_header(3))
        )
        .is_err()
    );
    assert!(
        t.check(
            b"\x3f\x00",
            Box::new(|t| t.collector.validate_indexed_header(31))
        )
        .is_err()
    );
    let input = b"\x40\x0acustom-key\x0dcustom-header";
    let e = HpackEntryType::IndexedLiteralHeader;
    assert!(
        t.check(
            input,
            Box::new(move |t| t.collector.validate_literal_name_value_header(
                e,
                false,
                b"custom-kex",
                false,
                b"custom-header"
            ))
        )
        .is_err()
    );
    assert!(
        t.check(
            input,
            Box::new(move |t| t.collector.validate_literal_name_value_header(
                e,
                true,
                b"custom-key",
                false,
                b"custom-header"
            ))
        )
        .is_err()
    );
    let mut b = DecodeBuffer::new(b"\x82");
    assert!(t.decode_several_ways(&mut b, &validate_error()).is_err());
}
