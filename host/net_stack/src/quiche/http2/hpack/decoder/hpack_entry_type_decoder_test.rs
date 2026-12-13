//! quiche/http2/hpack/decoder/hpack_entry_type_decoder_test.cc at 0b2bc13f, case for case, plus every first byte
//! checked against the RFC 7541 §6 Binary Format pattern of its kind. A negative control checks that a wrong
//! expected kind or integer fails.

use super::hpack_entry_type_decoder::HpackEntryTypeDecoder;
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::hpack::http2_hpack_constants::HpackEntryType;
use crate::quiche::http2::test_tools::hpack_block_builder::HpackBlockBuilder;
use crate::quiche::http2::test_tools::random_decoder_test_base::{
    RandomDecoderTest, RandomDecoderTestBase, validate_done_and_empty_no_arg,
};
use crate::quiche::http2::test_tools::verify_macros::{
    AssertionResult, expect_success, http2_verify_eq,
};

const RETURN_NON_ZERO_ON_FIRST: bool = true;

#[derive(Default)]
struct HpackEntryTypeDecoderTest {
    base: RandomDecoderTestBase,
    decoder: HpackEntryTypeDecoder,
}

impl RandomDecoderTest for HpackEntryTypeDecoderTest {
    fn base(&mut self) -> &mut RandomDecoderTestBase {
        &mut self.base
    }

    fn start_decoding(&mut self, b: &mut DecodeBuffer<'_>) -> DecodeStatus {
        assert!(0 < b.remaining());
        self.decoder.start(b)
    }

    fn resume_decoding(&mut self, b: &mut DecodeBuffer<'_>) -> DecodeStatus {
        self.decoder.resume(b)
    }
}

fn verify(
    t: &HpackEntryTypeDecoderTest,
    entry_type: HpackEntryType,
    varint: u64,
) -> AssertionResult {
    http2_verify_eq!(entry_type, t.decoder.entry_type());
    http2_verify_eq!(varint, t.decoder.varint());
    Ok(())
}

/// Encodes `entry_type` with `varint`, decodes it every way, and checks the decoding.
fn check(
    t: &mut HpackEntryTypeDecoderTest,
    entry_type: HpackEntryType,
    varint: u64,
    expected: (HpackEntryType, u64),
) -> AssertionResult {
    let mut bb = HpackBlockBuilder::default();
    bb.append_entry_type_and_varint(entry_type, varint);
    let mut db = DecodeBuffer::new(bb.buffer());
    let validator =
        validate_done_and_empty_no_arg(Box::new(move |t| verify(t, expected.0, expected.1)));
    t.decode_and_validate_several_ways(&mut db, RETURN_NON_ZERO_ON_FIRST, &validator)
        .map_err(|e| format!("{e}\nentry_type={entry_type}, varint={varint}"))?;
    // The decoder holds the last decoding's result.
    verify(t, expected.0, expected.1)
}

#[test]
fn dynamic_table_size_update() {
    let mut t = HpackEntryTypeDecoderTest::default();
    for size in (0..1000 * 1000).step_by(256) {
        let e = HpackEntryType::DynamicTableSizeUpdate;
        expect_success(check(&mut t, e, size, (e, size)));
    }
}

#[test]
fn header_with_index() {
    let mut t = HpackEntryTypeDecoderTest::default();
    for entry_type in [
        HpackEntryType::IndexedHeader,
        HpackEntryType::IndexedLiteralHeader,
        HpackEntryType::UnindexedLiteralHeader,
        HpackEntryType::NeverIndexedLiteralHeader,
    ] {
        let first = if entry_type == HpackEntryType::IndexedHeader {
            1
        } else {
            0
        };
        for index in first..1000 {
            expect_success(check(&mut t, entry_type, index, (entry_type, index)));
        }
    }
}

/// Every first byte decodes to the kind whose RFC 7541 §6 pattern it matches: 1xxxxxxx indexed, 01xxxxxx
/// literal with incremental indexing, 0000xxxx without indexing, 0001xxxx never indexed, 001xxxxx a table
/// size update.
#[test]
fn every_first_byte() {
    for byte in 0..=255u8 {
        let (want, prefix_length) = if byte & 0x80 != 0 {
            (HpackEntryType::IndexedHeader, 7)
        } else if byte & 0x40 != 0 {
            (HpackEntryType::IndexedLiteralHeader, 6)
        } else if byte & 0x20 != 0 {
            (HpackEntryType::DynamicTableSizeUpdate, 5)
        } else if byte & 0x10 != 0 {
            (HpackEntryType::NeverIndexedLiteralHeader, 4)
        } else {
            (HpackEntryType::UnindexedLiteralHeader, 4)
        };
        let mask = ((1u16 << prefix_length) - 1) as u8;
        // An all-ones prefix is followed by an extension byte of zero.
        let input = [byte, 0];
        let mut db = DecodeBuffer::new(&input);
        let mut decoder = HpackEntryTypeDecoder::default();
        assert_eq!(
            DecodeStatus::DecodeDone,
            decoder.start(&mut db),
            "{byte:#04x}"
        );
        assert_eq!(want, decoder.entry_type(), "{byte:#04x}");
        assert_eq!(u64::from(byte & mask), decoder.varint(), "{byte:#04x}");
        let consumed = if byte & mask == mask { 2 } else { 1 };
        assert_eq!(consumed, db.offset(), "{byte:#04x}");
    }
}

/// Negative control: a wrong expected kind, or index, fails.
#[test]
fn wrong_expectation_fails() {
    let mut t = HpackEntryTypeDecoderTest::default();
    let e = HpackEntryType::IndexedLiteralHeader;
    assert!(check(&mut t, e, 70, (HpackEntryType::UnindexedLiteralHeader, 70)).is_err());
    assert!(check(&mut t, e, 70, (e, 71)).is_err());
}
