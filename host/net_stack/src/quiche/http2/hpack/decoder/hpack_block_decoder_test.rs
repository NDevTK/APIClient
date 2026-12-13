//! quiche/http2/hpack/decoder/hpack_block_decoder_test.cc at 0b2bc13f, case for case: the RFC 7541 Appendix C.2,
//! C.3.1 and C.5.1 blocks and a shuffled computed block, each decoded at every RandomDecoderTest cut. The
//! collector listens directly, where quiche wraps it in a logging listener, and the decoder's DebugString,
//! which quiche only checks does not crash, is not ported. A negative control checks that a wrong expected
//! block fails.

use super::hpack_block_decoder::HpackBlockDecoder;
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::hpack::http2_hpack_constants::HpackEntryType;
use crate::quiche::http2::test_tools::hpack_block_builder::HpackBlockBuilder;
use crate::quiche::http2::test_tools::hpack_block_collector::HpackBlockCollector;
use crate::quiche::http2::test_tools::hpack_example::hpack_example_to_string_or_die;
use crate::quiche::http2::test_tools::random_decoder_test_base::{
    NoArgValidator, RandomDecoderTest, RandomDecoderTestBase, validate_done_and_empty_no_arg,
};
use crate::quiche::http2::test_tools::verify_macros::{AssertionResult, expect_success};
use std::rc::Rc;

struct HpackBlockDecoderTest {
    base: RandomDecoderTestBase,
    collector: HpackBlockCollector,
    decoder: HpackBlockDecoder,
}

impl Default for HpackBlockDecoderTest {
    fn default() -> Self {
        Self {
            base: RandomDecoderTestBase {
                stop_decode_on_done: false,
                ..Default::default()
            },
            collector: HpackBlockCollector::default(),
            decoder: HpackBlockDecoder::default(),
        }
    }
}

impl RandomDecoderTest for HpackBlockDecoderTest {
    fn base(&mut self) -> &mut RandomDecoderTestBase {
        &mut self.base
    }

    fn start_decoding(&mut self, db: &mut DecodeBuffer<'_>) -> DecodeStatus {
        self.collector.clear();
        self.decoder.reset();
        self.resume_decoding(db)
    }

    fn resume_decoding(&mut self, db: &mut DecodeBuffer<'_>) -> DecodeStatus {
        self.decoder.decode(db, &mut self.collector)
    }
}

impl HpackBlockDecoderTest {
    /// Decodes `input` every way, checking each decoding is done with the input consumed and passes `do_check`,
    /// and then that the collector still passes it.
    fn check(&mut self, input: &[u8], do_check: NoArgValidator<'_, Self>) -> AssertionResult {
        let return_non_zero_on_first = false;
        let mut db = DecodeBuffer::new(input);
        let do_check = Rc::new(do_check);
        let inner = do_check.clone();
        let validator = validate_done_and_empty_no_arg(Box::new(move |t| inner(t)));
        self.decode_and_validate_several_ways(&mut db, return_non_zero_on_first, &validator)?;
        do_check(self)
    }

    fn check_example(
        &mut self,
        hpack_example: &str,
        do_check: NoArgValidator<'_, Self>,
    ) -> AssertionResult {
        let input = hpack_example_to_string_or_die(hpack_example.as_bytes());
        self.check(&input, do_check)
    }

    fn rand8(&mut self) -> u8 {
        self.random().rand8()
    }

    fn rand8_string(&mut self) -> Vec<u8> {
        let len = usize::from(self.rand8());
        self.random().rand_string(len)
    }
}

#[test]
fn spec_example_c_2_1() {
    let mut t = HpackBlockDecoderTest::default();
    let hpack_example = r#"
      40                                      | == Literal indexed ==
      0a                                      |   Literal name (len = 10)
      6375 7374 6f6d 2d6b 6579                | custom-key
      0d                                      |   Literal value (len = 13)
      6375 7374 6f6d 2d68 6561 6465 72        | custom-header
                                              | -> custom-key:
                                              |   custom-header
      "#;
    expect_success(t.check_example(
        hpack_example,
        Box::new(|t| {
            t.collector.validate_sole_literal_name_value_header(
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
fn spec_example_c_2_2() {
    let mut t = HpackBlockDecoderTest::default();
    let hpack_example = r#"
      04                                      | == Literal not indexed ==
                                              |   Indexed name (idx = 4)
                                              |     :path
      0c                                      |   Literal value (len = 12)
      2f73 616d 706c 652f 7061 7468           | /sample/path
                                              | -> :path: /sample/path
      "#;
    expect_success(t.check_example(
        hpack_example,
        Box::new(|t| {
            t.collector.validate_sole_literal_value_header(
                HpackEntryType::UnindexedLiteralHeader,
                4,
                false,
                b"/sample/path",
            )
        }),
    ));
}

#[test]
fn spec_example_c_2_3() {
    let mut t = HpackBlockDecoderTest::default();
    let hpack_example = r#"
      10                                      | == Literal never indexed ==
      08                                      |   Literal name (len = 8)
      7061 7373 776f 7264                     | password
      06                                      |   Literal value (len = 6)
      7365 6372 6574                          | secret
                                              | -> password: secret
      "#;
    expect_success(t.check_example(
        hpack_example,
        Box::new(|t| {
            t.collector.validate_sole_literal_name_value_header(
                HpackEntryType::NeverIndexedLiteralHeader,
                false,
                b"password",
                false,
                b"secret",
            )
        }),
    ));
}

#[test]
fn spec_example_c_2_4() {
    let mut t = HpackBlockDecoderTest::default();
    let hpack_example = r#"
      82                                      | == Indexed - Add ==
                                              |   idx = 2
                                              | -> :method: GET
      "#;
    expect_success(t.check_example(
        hpack_example,
        Box::new(|t| t.collector.validate_sole_indexed_header(2)),
    ));
}

const SPEC_EXAMPLE_C_3_1: &str = r#"
      82                                      | == Indexed - Add ==
                                              |   idx = 2
                                              | -> :method: GET
      86                                      | == Indexed - Add ==
                                              |   idx = 6
                                              | -> :scheme: http
      84                                      | == Indexed - Add ==
                                              |   idx = 4
                                              | -> :path: /
      41                                      | == Literal indexed ==
                                              |   Indexed name (idx = 1)
                                              |     :authority
      0f                                      |   Literal value (len = 15)
      7777 772e 6578 616d 706c 652e 636f 6d   | www.example.com
                                              | -> :authority:
                                              |   www.example.com
      "#;

#[test]
fn spec_example_c_3_1() {
    let mut t = HpackBlockDecoderTest::default();
    let mut expected = HpackBlockCollector::default();
    expected.expect_indexed_header(2);
    expected.expect_indexed_header(6);
    expected.expect_indexed_header(4);
    expected.expect_name_index_and_literal_value(
        HpackEntryType::IndexedLiteralHeader,
        1,
        false,
        b"www.example.com",
    );
    expect_success(t.check_example(
        SPEC_EXAMPLE_C_3_1,
        Box::new(move |t| t.collector.verify_eq(&expected)),
    ));
}

#[test]
fn spec_example_c_5_1() {
    let mut t = HpackBlockDecoderTest::default();
    let example = r#"
      48                                      | == Literal indexed ==
                                              |   Indexed name (idx = 8)
                                              |     :status
      03                                      |   Literal value (len = 3)
      3330 32                                 | 302
                                              | -> :status: 302
      58                                      | == Literal indexed ==
                                              |   Indexed name (idx = 24)
                                              |     cache-control
      07                                      |   Literal value (len = 7)
      7072 6976 6174 65                       | private
                                              | -> cache-control: private
      61                                      | == Literal indexed ==
                                              |   Indexed name (idx = 33)
                                              |     date
      1d                                      |   Literal value (len = 29)
      4d6f 6e2c 2032 3120 4f63 7420 3230 3133 | Mon, 21 Oct 2013
      2032 303a 3133 3a32 3120 474d 54        |  20:13:21 GMT
                                              | -> date: Mon, 21 Oct 2013
                                              |   20:13:21 GMT
      6e                                      | == Literal indexed ==
                                              |   Indexed name (idx = 46)
                                              |     location
      17                                      |   Literal value (len = 23)
      6874 7470 733a 2f2f 7777 772e 6578 616d | https://www.exam
      706c 652e 636f 6d                       | ple.com
                                              | -> location:
                                              |   https://www.example.com
      "#;
    let mut expected = HpackBlockCollector::default();
    let e = HpackEntryType::IndexedLiteralHeader;
    expected.expect_name_index_and_literal_value(e, 8, false, b"302");
    expected.expect_name_index_and_literal_value(e, 24, false, b"private");
    expected.expect_name_index_and_literal_value(e, 33, false, b"Mon, 21 Oct 2013 20:13:21 GMT");
    expected.expect_name_index_and_literal_value(e, 46, false, b"https://www.example.com");
    expect_success(t.check_example(example, Box::new(move |t| t.collector.verify_eq(&expected))));
}

#[test]
fn computed() {
    let mut t = HpackBlockDecoderTest::default();
    let mut expected = HpackBlockCollector::default();
    for index in [0, 1, 126, 127, 128] {
        expected.expect_indexed_header(index);
    }
    for size in [0, 1, 14, 15, 30, 31, 4095, 4096, 8192] {
        expected.expect_dynamic_table_size_update(size);
    }
    for entry_type in [
        HpackEntryType::IndexedLiteralHeader,
        HpackEntryType::UnindexedLiteralHeader,
        HpackEntryType::NeverIndexedLiteralHeader,
    ] {
        for value_huffman in [false, true] {
            // An entry with a name index, made non-zero by adding one.
            let index = usize::from(t.rand8()) + 1;
            let value = t.rand8_string();
            expected.expect_name_index_and_literal_value(entry_type, index, value_huffman, &value);
            // Two entries with literal names, one plain and one Huffman encoded.
            let (name, value) = (t.rand8_string(), t.rand8_string());
            expected.expect_literal_name_and_value(entry_type, false, &name, value_huffman, &value);
            let (name, value) = (t.rand8_string(), t.rand8_string());
            expected.expect_literal_name_and_value(entry_type, true, &name, value_huffman, &value);
        }
    }

    // The entries, shuffled, as an HPACK block.
    expected.shuffle_entries(t.random());
    let mut hbb = HpackBlockBuilder::default();
    expected.append_to_hpack_block_builder(&mut hbb);

    expect_success(t.check(
        hbb.buffer(),
        Box::new(move |t| t.collector.verify_eq(&expected)),
    ));
}

/// Negative control: C.3.1 is not decoded as a block whose last value differs by a byte.
#[test]
fn wrong_expectation_fails() {
    let mut t = HpackBlockDecoderTest::default();
    let mut expected = HpackBlockCollector::default();
    expected.expect_indexed_header(2);
    expected.expect_indexed_header(6);
    expected.expect_indexed_header(4);
    expected.expect_name_index_and_literal_value(
        HpackEntryType::IndexedLiteralHeader,
        1,
        false,
        b"www.example.org",
    );
    assert!(
        t.check_example(
            SPEC_EXAMPLE_C_3_1,
            Box::new(move |t| t.collector.verify_eq(&expected))
        )
        .is_err()
    );
}
