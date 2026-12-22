//! quiche/http2/hpack/hpack_decoder_adapter_test.cc at ac027f30, case for case. Each TEST_P runs under both
//! INSTANTIATE_TEST_SUITE_P suites, NoHandler and WithHandler, which instantiate the same ::testing::Bool() at this
//! revision: the input whole and randomly split, each with a fresh fixture. HpackDecoderAdapterPeer's reads and
//! calls are the adapter's cfg(test) accessors. The RFC 7541 examples' blocks are cited by section in place of
//! quiche's byte-by-byte annotations. A negative control checks that the fixture's decoded-size check fails a block
//! whose repeated name is joined, and a control pins the limits at their boundaries.

use super::decoder::hpack_decoding_error::HpackDecodingError;
use super::hpack_constants::{DEFAULT_HEADER_TABLE_SIZE_SETTING, HEADER_TABLE_SIZE_UPDATE_OPCODE};
use super::hpack_decoder_adapter::HpackDecoderAdapter;
use super::hpack_encoder::HpackEncoder;
use super::hpack_output_stream::HpackOutputStream;
use super::http2_hpack_constants::HpackEntryType;
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::quiche::http2::core::recording_headers_handler::RecordingHeadersHandler;
use crate::quiche::http2::test_tools::hpack_block_builder::HpackBlockBuilder;
use crate::quiche::http2::test_tools::http2_random::Http2Random;
use crate::quiche::http2::test_tools::quiche_test::expect_debug_death;

const NO_CHECK_DECODED_SIZE: bool = false;
const COOKIE_KEY: &[u8] = b"cookie";

fn hex(s: &str) -> Vec<u8> {
    assert!(s.len().is_multiple_of(2), "{s}");
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// `headers[key] = value`.
fn set(headers: &mut HttpHeaderBlock, key: &str, value: &str) {
    headers.value_proxy(key.as_bytes()).assign(value.as_bytes());
}

/// The block's iteration, as ElementsAre(Pair(...)) reads it.
fn elements(block: &HttpHeaderBlock) -> Vec<(Vec<u8>, Vec<u8>)> {
    block
        .iter()
        .map(|(k, v)| (k.to_vec(), v.to_vec()))
        .collect()
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(Vec<u8>, Vec<u8>)> {
    expected
        .iter()
        .map(|(k, v)| (k.as_bytes().to_vec(), v.as_bytes().to_vec()))
        .collect()
}

fn make_header_block(headers: &[(&str, &str)]) -> HttpHeaderBlock {
    let mut result = HttpHeaderBlock::new();
    for (name, value) in headers {
        result.append_value_or_add_header(name.as_bytes(), value.as_bytes());
    }
    result
}

/// The bytes of the names and values the adapter reports for `headers`, a cookie counted crumb by crumb.
fn size_of_headers(headers: &HttpHeaderBlock) -> usize {
    let mut size = 0;
    for (key, value) in headers.iter() {
        if key == COOKIE_KEY {
            for crumb in HpackEncoder::peer_cookie_to_crumbs(value) {
                size += key.len() + crumb.len();
            }
        } else {
            size += key.len() + value.len();
        }
    }
    size
}

struct HpackDecoderAdapterTest {
    random: Http2Random,
    decoder: HpackDecoderAdapter,
    handler: RecordingHeadersHandler,
    randomly_split_input_buffer: bool,
    decode_has_failed: bool,
    bytes_passed_in: usize,
}

impl HpackDecoderAdapterTest {
    fn new(randomly_split_input_buffer: bool) -> Self {
        Self {
            random: Http2Random::new(),
            decoder: HpackDecoderAdapter::new(),
            handler: RecordingHeadersHandler::default(),
            randomly_split_input_buffer,
            decode_has_failed: false,
            bytes_passed_in: 0,
        }
    }

    fn handle_control_frame_headers_start(&mut self) {
        self.bytes_passed_in = 0;
        self.decoder.handle_control_frame_headers_start();
    }

    fn handle_control_frame_headers_data(&mut self, str: &[u8]) -> bool {
        self.bytes_passed_in += str.len();
        self.decoder
            .handle_control_frame_headers_data(str, &mut self.handler)
    }

    fn handle_control_frame_headers_complete(&mut self) -> bool {
        self.decoder
            .handle_control_frame_headers_complete(&mut self.handler)
    }

    fn decode_header_block(&mut self, mut str: &[u8], check_decoded_size: bool) -> bool {
        // Not called again once HandleControlFrameHeadersData failed.
        assert!(!self.decode_has_failed);
        self.handle_control_frame_headers_start();
        if self.randomly_split_input_buffer {
            loop {
                // Decode some fragment of the remaining bytes.
                let mut bytes = str.len();
                if !str.is_empty() {
                    let len = u32::try_from(str.len()).expect("a test's block fits in 32 bits");
                    bytes = self.random.uniform(len) as usize + 1;
                }
                assert!(bytes <= str.len());
                if !self.handle_control_frame_headers_data(&str[..bytes]) {
                    self.decode_has_failed = true;
                    return false;
                }
                str = &str[bytes..];
                if str.is_empty() {
                    break;
                }
            }
        } else if !self.handle_control_frame_headers_data(str) {
            self.decode_has_failed = true;
            return false;
        }
        if !self.handle_control_frame_headers_complete() {
            self.decode_has_failed = true;
            return false;
        }
        assert_eq!(self.handler.compressed_header_bytes(), self.bytes_passed_in);
        if check_decoded_size {
            assert_eq!(
                self.handler.uncompressed_header_bytes(),
                size_of_headers(self.decoded_block()),
                "the decoded size"
            );
        }
        true
    }

    fn encode_and_decode_dynamic_table_size_updates(&mut self, first: u64, second: u64) -> bool {
        let mut hbb = HpackBlockBuilder::default();
        hbb.append_dynamic_table_size_update(first);
        if second != first {
            hbb.append_dynamic_table_size_update(second);
        }
        self.decode_header_block(hbb.buffer(), true)
    }

    fn decoded_block(&self) -> &HttpHeaderBlock {
        self.handler.decoded_block()
    }

    fn decode_block_expecting_success(&mut self, str: &[u8]) -> &HttpHeaderBlock {
        assert!(self.decode_header_block(str, true));
        self.decoded_block()
    }

    fn expect_entry(&mut self, index: usize, size: usize, name: &str, value: &str) {
        let entry = self
            .decoder
            .peer_decoder_tables()
            .lookup(index)
            .unwrap_or_else(|| panic!("no entry at index {index}"));
        assert_eq!(name.as_bytes(), entry.name(), "index {index}");
        assert_eq!(value.as_bytes(), entry.value());
        assert_eq!(size, entry.size());
    }

    /// HpackDecoderAdapterPeer::HandleHeaderRepresentation.
    fn handle_header_representation(&mut self, name: &[u8], value: &[u8]) {
        self.decoder
            .peer_handle_header_representation(name, value, &mut self.handler);
    }

    fn current_header_table_size(&mut self) -> usize {
        self.decoder
            .peer_decoder_tables()
            .current_header_table_size()
    }

    fn header_table_size_limit(&mut self) -> usize {
        self.decoder.peer_decoder_tables().header_table_size_limit()
    }

    fn set_header_table_size_limit(&mut self, size: usize) {
        self.decoder
            .peer_decoder_tables()
            .dynamic_table_size_update(size);
    }
}

/// Names a failing instantiation and its generator's key, as quiche's test name and Http2Random's log do.
struct Instantiation {
    suite: &'static str,
    randomly_split_input_buffer: bool,
    key: String,
}

impl Drop for Instantiation {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!(
                "failed in {}/{} with Http2Random key {}",
                self.suite, self.randomly_split_input_buffer, self.key
            );
        }
    }
}

/// Runs `case` on a fresh fixture under each instantiation.
fn all_instantiations(case: impl Fn(&mut HpackDecoderAdapterTest)) {
    for suite in ["NoHandler", "WithHandler"] {
        for randomly_split_input_buffer in [false, true] {
            let mut t = HpackDecoderAdapterTest::new(randomly_split_input_buffer);
            let _instantiation = Instantiation {
                suite,
                randomly_split_input_buffer,
                key: t.random.key(),
            };
            case(&mut t);
        }
    }
}

#[test]
fn apply_header_table_size_setting() {
    all_instantiations(|t| {
        assert_eq!(4096, t.decoder.get_current_header_table_size_setting());
        t.decoder.apply_header_table_size_setting(12 * 1024);
        assert_eq!(12288, t.decoder.get_current_header_table_size_setting());
    });
}

#[test]
fn add_header_data_with_handle_control_frame_headers_data() {
    all_instantiations(|t| {
        // The decode buffer is limited in size: data under the limit is accepted, and data over it refused.
        t.handle_control_frame_headers_start();
        const MAX_BUFFER_SIZE_BYTES: usize = 50;
        let a_value = "x".repeat(49);
        t.decoder
            .set_max_decode_buffer_size_bytes(MAX_BUFFER_SIZE_BYTES);
        let mut hbb = HpackBlockBuilder::default();
        hbb.append_literal_name_and_value(
            HpackEntryType::NeverIndexedLiteralHeader,
            false,
            b"a",
            false,
            a_value.as_bytes(),
        );
        let s = hbb.buffer();
        assert!(s.len() > MAX_BUFFER_SIZE_BYTES);

        // No one input buffer may exceed MAX_BUFFER_SIZE_BYTES.
        assert!(t.handle_control_frame_headers_data(&s[..s.len() / 2]));
        assert!(t.handle_control_frame_headers_data(&s[s.len() / 2..]));

        assert!(!t.handle_control_frame_headers_data(s));
        let expected_block = make_header_block(&[("a", &a_value)]);
        assert_eq!(expected_block, *t.decoded_block());
    });
}

#[test]
fn name_too_long() {
    all_instantiations(|t| {
        // A name longer than the allowed size is an error.
        const MAX_BUFFER_SIZE_BYTES: usize = 50;
        let name = vec![b'x'; 2 * MAX_BUFFER_SIZE_BYTES];
        let value = b"abc";

        t.decoder
            .set_max_decode_buffer_size_bytes(MAX_BUFFER_SIZE_BYTES);

        let mut hbb = HpackBlockBuilder::default();
        hbb.append_literal_name_and_value(
            HpackEntryType::NeverIndexedLiteralHeader,
            false,
            &name,
            false,
            value,
        );

        let fragment_size = (3 * MAX_BUFFER_SIZE_BYTES) / 2;
        let fragment = &hbb.buffer()[..fragment_size];

        t.handle_control_frame_headers_start();
        assert!(!t.handle_control_frame_headers_data(fragment));
    });
}

#[test]
fn header_too_long_to_buffer() {
    all_instantiations(|t| {
        // A header longer than the allowed size is an error if it isn't all in one input buffer.
        let name = b"some-key";
        let value = b"some-value";
        let max_buffer_size_bytes = name.len() + value.len() - 2;
        t.decoder
            .set_max_decode_buffer_size_bytes(max_buffer_size_bytes);

        let mut hbb = HpackBlockBuilder::default();
        hbb.append_literal_name_and_value(
            HpackEntryType::NeverIndexedLiteralHeader,
            false,
            name,
            false,
            value,
        );
        let fragment_size = hbb.size() - 1;
        let fragment = &hbb.buffer()[..fragment_size];

        t.handle_control_frame_headers_start();
        assert!(!t.handle_control_frame_headers_data(fragment));
    });
}

/// A header block that exceeds the maximum length is rejected.
#[test]
fn header_block_too_long() {
    all_instantiations(|t| {
        let name = b"some-key";
        let value = b"some-value";
        const MAX_BUFFER_SIZE_BYTES: usize = 1024;

        let mut hbb = HpackBlockBuilder::default();
        hbb.append_literal_name_and_value(
            HpackEntryType::IndexedLiteralHeader,
            false,
            name,
            false,
            value,
        );
        while hbb.size() < MAX_BUFFER_SIZE_BYTES {
            hbb.append_literal_name_and_value(
                HpackEntryType::IndexedLiteralHeader,
                false,
                b"",
                false,
                b"",
            );
        }
        // With no limit on the block's size, the decoder handles the whole block.
        t.handle_control_frame_headers_start();
        assert!(t.handle_control_frame_headers_data(hbb.buffer()));
        assert!(t.handle_control_frame_headers_complete());

        // Under a total byte limit, the decoder bails before the end of the block.
        t.decoder.set_max_header_block_bytes(MAX_BUFFER_SIZE_BYTES);
        t.handle_control_frame_headers_start();
        assert!(!t.handle_control_frame_headers_data(hbb.buffer()));
    });
}

/// Decode with incomplete data in buffer.
#[test]
fn decode_with_incomplete_data() {
    all_instantiations(|t| {
        t.handle_control_frame_headers_start();

        // No need to wait for more data.
        assert!(t.handle_control_frame_headers_data(b"\x82\x85\x82"));
        let mut expected_headers = vec![
            (":method", "GET"),
            (":path", "/index.html"),
            (":method", "GET"),
        ];

        let expected_block1 = make_header_block(&expected_headers);
        assert_eq!(expected_block1, *t.decoded_block());

        // Full and partial headers; the partial one is not added.
        assert!(t.handle_control_frame_headers_data(b"\x40\x03goo\x03gar\xbe\x40\x04spam"));
        expected_headers.push(("goo", "gar"));
        expected_headers.push(("goo", "gar"));

        let expected_block2 = make_header_block(&expected_headers);
        assert_eq!(expected_block2, *t.decoded_block());

        // Add the needed data.
        assert!(t.handle_control_frame_headers_data(b"\x04gggs"));

        assert!(t.handle_control_frame_headers_complete());

        expected_headers.push(("spam", "gggs"));

        let expected_block3 = make_header_block(&expected_headers);
        assert_eq!(expected_block3, *t.decoded_block());
    });
}

#[test]
fn handle_header_representation() {
    all_instantiations(|t| {
        // Make sure the decoder is properly initialized.
        t.handle_control_frame_headers_start();
        t.handle_control_frame_headers_data(b"");

        // All cookie crumbs are joined.
        t.handle_header_representation(b"cookie", b" part 1");
        t.handle_header_representation(b"cookie", b"part 2 ");
        t.handle_header_representation(b"cookie", b"part3");

        // Already-delimited headers are passed through.
        t.handle_header_representation(b"passed-through", b"foo\0baz");

        // Other headers are joined on \0, their names compared ignoring case.
        t.handle_header_representation(b"joined", b"joined");
        t.handle_header_representation(b"joineD", b"value 1");
        t.handle_header_representation(b"joineD", b"value 2");

        // Empty headers remain empty.
        t.handle_header_representation(b"empty", b"");

        // Joined empty headers work as expected.
        t.handle_header_representation(b"empty-joined", b"");
        t.handle_header_representation(b"empty-joined", b"foo");
        t.handle_header_representation(b"empty-joined", b"");
        t.handle_header_representation(b"empty-joined", b"");

        // Non-contiguous cookie crumb.
        t.handle_header_representation(b"cookie", b" fin!");

        // Finish and emit all headers.
        t.decoder
            .handle_control_frame_headers_complete(&mut t.handler);

        // The decoded headers are in the order of the inputs.
        assert_eq!(
            elements(t.decoded_block()),
            pairs(&[
                ("cookie", " part 1; part 2 ; part3;  fin!"),
                ("passed-through", "foo\0baz"),
                ("joined", "joined\0value 1\0value 2"),
                ("empty", ""),
                ("empty-joined", "\0foo\0\0"),
            ])
        );
    });
}

#[test]
fn total_uncompressed_bytes() {
    all_instantiations(|t| {
        t.handle_control_frame_headers_start();
        // Static table entries 2 and 5: ":method: GET" (7+3=10) and ":path: /index.html" (5+11=16).
        assert!(t.handle_control_frame_headers_data(b"\x82\x85"));
        assert!(t.handle_control_frame_headers_complete());

        assert_eq!(26, t.decoder.current_header_block_uncompressed_bytes());

        t.handle_control_frame_headers_start();
        // A literal header with indexing, "foo: bar" (3+3=6).
        assert!(t.handle_control_frame_headers_data(b"\x40\x03foo\x03bar"));
        assert!(t.handle_control_frame_headers_complete());

        assert_eq!(6, t.decoder.current_header_block_uncompressed_bytes());
    });
}

#[test]
fn many_references_to_dynamic_entry() {
    all_instantiations(|t| {
        // First, add an entry to the dynamic table.
        t.handle_control_frame_headers_start();
        assert!(t.handle_control_frame_headers_data(b"\x40\x03foo\x03bar"));
        assert!(t.handle_control_frame_headers_complete());

        // Now reference it, index 62, many times in a new block.
        t.handle_control_frame_headers_start();
        let bomb = vec![0xbe; 1000];
        assert!(t.handle_control_frame_headers_data(&bomb));
        assert!(t.handle_control_frame_headers_complete());

        // Each reference to "foo: bar" adds 6 bytes: 1000 references, 6000 bytes.
        assert_eq!(6000, t.decoder.current_header_block_uncompressed_bytes());
    });
}

/// Decoding indexed static table fields works.
#[test]
fn indexed_header_static() {
    all_instantiations(|t| {
        // Static table entries 2 and 5.
        let header_set1 = t.decode_block_expecting_success(b"\x82\x85");
        let mut expected_header_set1 = HttpHeaderBlock::new();
        set(&mut expected_header_set1, ":method", "GET");
        set(&mut expected_header_set1, ":path", "/index.html");
        assert_eq!(expected_header_set1, *header_set1);

        // Static table entry 2.
        let header_set2 = t.decode_block_expecting_success(b"\x82");
        let mut expected_header_set2 = HttpHeaderBlock::new();
        set(&mut expected_header_set2, ":method", "GET");
        assert_eq!(expected_header_set2, *header_set2);
    });
}

#[test]
fn indexed_header_dynamic() {
    all_instantiations(|t| {
        // First header block: add an entry to the header table.
        let header_set1 = t.decode_block_expecting_success(b"\x40\x03foo\x03bar");
        let mut expected_header_set1 = HttpHeaderBlock::new();
        set(&mut expected_header_set1, "foo", "bar");
        assert_eq!(expected_header_set1, *header_set1);

        // Second header block: add another entry to the header table.
        let header_set2 = t.decode_block_expecting_success(b"\xbe\x40\x04spam\x04eggs");
        let mut expected_header_set2 = HttpHeaderBlock::new();
        set(&mut expected_header_set2, "foo", "bar");
        set(&mut expected_header_set2, "spam", "eggs");
        assert_eq!(expected_header_set2, *header_set2);

        // Third header block: refer to the most recently added entry.
        let header_set3 = t.decode_block_expecting_success(b"\xbe");
        let mut expected_header_set3 = HttpHeaderBlock::new();
        set(&mut expected_header_set3, "spam", "eggs");
        assert_eq!(expected_header_set3, *header_set3);
    });
}

/// A too-large indexed header.
#[test]
fn invalid_indexed_header() {
    all_instantiations(|t| {
        // High bit set, and an index one past the static entries.
        assert!(!t.decode_header_block(b"\xbe", true));
    });
}

/// An update to `size`, as the block's only entry.
fn table_size_update(size: u32) -> Vec<u8> {
    let mut output_stream = HpackOutputStream::new();
    output_stream.append_prefix(HEADER_TABLE_SIZE_UPDATE_OPCODE);
    output_stream.append_uint32(size);
    output_stream.take_string()
}

#[test]
fn context_update_maximum_size() {
    all_instantiations(|t| {
        let default_setting = DEFAULT_HEADER_TABLE_SIZE_SETTING as usize;
        assert_eq!(default_setting, t.header_table_size_limit());
        // A maximum-size update to 126 succeeds.
        assert!(t.decode_header_block(&table_size_update(126), true));
        assert_eq!(126, t.header_table_size_limit());

        // A maximum-size update to kDefaultHeaderTableSizeSetting succeeds.
        let input = table_size_update(DEFAULT_HEADER_TABLE_SIZE_SETTING);
        assert!(t.decode_header_block(&input, true));
        assert_eq!(default_setting, t.header_table_size_limit());

        // A maximum-size update to kDefaultHeaderTableSizeSetting + 1 fails.
        let input = table_size_update(DEFAULT_HEADER_TABLE_SIZE_SETTING + 1);
        assert!(!t.decode_header_block(&input, true));
        assert_eq!(default_setting, t.header_table_size_limit());
    });
}

/// Two HeaderTableSizeUpdates may begin the block.
#[test]
fn two_table_size_updates() {
    all_instantiations(|t| {
        // Both are accepted, and the second is the size.
        let mut output_stream = HpackOutputStream::new();
        output_stream.append_prefix(HEADER_TABLE_SIZE_UPDATE_OPCODE);
        output_stream.append_uint32(0);
        output_stream.append_prefix(HEADER_TABLE_SIZE_UPDATE_OPCODE);
        output_stream.append_uint32(122);

        let input = output_stream.take_string();
        assert!(t.decode_header_block(&input, true));
        assert_eq!(122, t.header_table_size_limit());
    });
}

/// Three HeaderTableSizeUpdates are an error.
#[test]
fn three_table_size_updates_error() {
    all_instantiations(|t| {
        // The third is refused, after the second applied.
        let mut output_stream = HpackOutputStream::new();
        output_stream.append_prefix(HEADER_TABLE_SIZE_UPDATE_OPCODE);
        output_stream.append_uint32(5);
        output_stream.append_prefix(HEADER_TABLE_SIZE_UPDATE_OPCODE);
        output_stream.append_uint32(10);
        output_stream.append_prefix(HEADER_TABLE_SIZE_UPDATE_OPCODE);
        output_stream.append_uint32(15);

        let input = output_stream.take_string();

        assert!(!t.decode_header_block(&input, true));
        assert_eq!(10, t.header_table_size_limit());
    });
}

/// A HeaderTableSizeUpdate only begins a block; one anywhere else is an error.
#[test]
fn table_size_update_second_error() {
    all_instantiations(|t| {
        // An update after another entry is refused, and the size stays the default.
        let mut output_stream = HpackOutputStream::new();
        output_stream.append_bytes(b"\x82\x85");
        output_stream.append_prefix(HEADER_TABLE_SIZE_UPDATE_OPCODE);
        output_stream.append_uint32(123);

        let input = output_stream.take_string();

        assert!(!t.decode_header_block(&input, true));
        assert_eq!(
            DEFAULT_HEADER_TABLE_SIZE_SETTING as usize,
            t.header_table_size_limit()
        );
    });
}

/// A HeaderTableSizeUpdate only begins a block; one anywhere else is an error.
#[test]
fn table_size_update_first_third_error() {
    all_instantiations(|t| {
        // The second update, after another entry, is refused; the first applied.
        let mut output_stream = HpackOutputStream::new();
        output_stream.append_prefix(HEADER_TABLE_SIZE_UPDATE_OPCODE);
        output_stream.append_uint32(60);
        output_stream.append_bytes(b"\x82\x85");
        output_stream.append_prefix(HEADER_TABLE_SIZE_UPDATE_OPCODE);
        output_stream.append_uint32(125);

        let input = output_stream.take_string();

        assert!(!t.decode_header_block(&input, true));
        assert_eq!(60, t.header_table_size_limit());
    });
}

/// Two valid literal headers with no indexing decode.
#[test]
fn literal_header_no_indexing() {
    all_instantiations(|t| {
        // The first header with an indexed name, the second with a literal name.
        let input = b"\x04\x0c/sample/path\x00\x06:path2\x0e/sample/path/2";
        let header_set = t.decode_block_expecting_success(input);

        let mut expected_header_set = HttpHeaderBlock::new();
        set(&mut expected_header_set, ":path", "/sample/path");
        set(&mut expected_header_set, ":path2", "/sample/path/2");
        assert_eq!(expected_header_set, *header_set);
    });
}

/// Two valid literal headers with incremental indexing and literal names decode.
#[test]
fn literal_header_incremental_indexing() {
    all_instantiations(|t| {
        let input = b"\x44\x0c/sample/path\x40\x06:path2\x0e/sample/path/2";
        let header_set = t.decode_block_expecting_success(input);

        let mut expected_header_set = HttpHeaderBlock::new();
        set(&mut expected_header_set, ":path", "/sample/path");
        set(&mut expected_header_set, ":path2", "/sample/path/2");
        assert_eq!(expected_header_set, *header_set);
    });
}

#[test]
fn literal_header_with_indexing_invalid_name_index() {
    all_instantiations(|t| {
        t.decoder.apply_header_table_size_setting(0);
        assert!(t.encode_and_decode_dynamic_table_size_updates(0, 0));

        // The name is the last static index: works.
        assert!(t.decode_header_block(b"\x7d\x03ooo", true));
        // The name is one past the last static index: fails.
        assert!(!t.decode_header_block(b"\x7e\x03ooo", true));
    });
}

#[test]
fn literal_header_no_indexing_invalid_name_index() {
    all_instantiations(|t| {
        // The name is the last static index: works.
        assert!(t.decode_header_block(b"\x0f\x2e\x03ooo", true));
        // The name is one past the last static index: fails.
        assert!(!t.decode_header_block(b"\x0f\x2f\x03ooo", true));
    });
}

#[test]
fn literal_header_never_indexed_invalid_name_index() {
    all_instantiations(|t| {
        // The name is the last static index: works.
        assert!(t.decode_header_block(b"\x1f\x2e\x03ooo", true));
        // The name is one past the last static index: fails.
        assert!(!t.decode_header_block(b"\x1f\x2f\x03ooo", true));
    });
}

#[test]
fn truncated_index() {
    all_instantiations(|t| {
        // An indexed header whose index's varint needs more bytes than the one given.
        assert!(!t.decode_header_block(b"\xff", true));
    });
}

#[test]
fn truncated_huffman_literal() {
    all_instantiations(|t| {
        // :authority (static index 1) with incremental indexing, its value "www.example.com" Huffman encoded
        // in 12 bytes; then the same with the value's last byte, ff, dropped.
        let mut first = hex("418cf1e3c2e5f23a6ba0ab90f4ff");
        assert!(t.decode_header_block(&first, true));
        first.pop();
        assert!(!t.decode_header_block(&first, true));
    });
}

#[test]
fn huffman_eos_error() {
    all_instantiations(|t| {
        // :authority (static index 1) with incremental indexing, its value "www.example.com" Huffman encoded
        // in 12 bytes; then the same with an ff byte added to the string, an EOS longer than permitted.
        let first = hex("418cf1e3c2e5f23a6ba0ab90f4ff");
        assert!(t.decode_header_block(&first, true));
        let first = hex("418df1e3c2e5f23a6ba0ab90f4ffff");
        assert!(!t.decode_header_block(&first, true));
    });
}

/// The header set of RFC 7541 §C.3.1 First Request round-trips.
#[test]
fn basic_c31() {
    all_instantiations(|t| {
        let mut encoder = HpackEncoder::new();

        let mut expected_header_set = HttpHeaderBlock::new();
        set(&mut expected_header_set, ":method", "GET");
        set(&mut expected_header_set, ":scheme", "http");
        set(&mut expected_header_set, ":path", "/");
        set(&mut expected_header_set, ":authority", "www.example.com");

        let encoded_header_set = encoder.encode_header_block(&expected_header_set);

        assert!(t.decode_header_block(&encoded_header_set, true));
        assert_eq!(expected_header_set, *t.decoded_block());
    });
}

/// RFC 7541 §C.4 Request Examples with Huffman Coding.
#[test]
fn section_c4_request_huffman_examples() {
    all_instantiations(|t| {
        // RFC 7541 §C.4.1 First Request's block.
        let first = hex("828684418cf1e3c2e5f23a6ba0ab90f4ff");
        let first_header_set = t.decode_block_expecting_success(&first);

        assert_eq!(
            elements(first_header_set),
            pairs(&[
                (":method", "GET"),
                (":scheme", "http"),
                (":path", "/"),
                (":authority", "www.example.com"),
            ])
        );

        t.expect_entry(62, 57, ":authority", "www.example.com");
        assert_eq!(57, t.current_header_table_size());

        // RFC 7541 §C.4.2 Second Request's block.
        let second = hex("828684be5886a8eb10649cbf");
        let second_header_set = t.decode_block_expecting_success(&second);

        assert_eq!(
            elements(second_header_set),
            pairs(&[
                (":method", "GET"),
                (":scheme", "http"),
                (":path", "/"),
                (":authority", "www.example.com"),
                ("cache-control", "no-cache"),
            ])
        );

        t.expect_entry(62, 53, "cache-control", "no-cache");
        t.expect_entry(63, 57, ":authority", "www.example.com");
        assert_eq!(110, t.current_header_table_size());

        // RFC 7541 §C.4.3 Third Request's block.
        let third = hex("828785bf408825a849e95ba97d7f8925a849e95bb8e8b4bf");
        let third_header_set = t.decode_block_expecting_success(&third);

        assert_eq!(
            elements(third_header_set),
            pairs(&[
                (":method", "GET"),
                (":scheme", "https"),
                (":path", "/index.html"),
                (":authority", "www.example.com"),
                ("custom-key", "custom-value"),
            ])
        );

        t.expect_entry(62, 54, "custom-key", "custom-value");
        t.expect_entry(63, 53, "cache-control", "no-cache");
        t.expect_entry(64, 57, ":authority", "www.example.com");
        assert_eq!(164, t.current_header_table_size());
    });
}

/// RFC 7541 §C.6 Response Examples with Huffman Coding.
#[test]
fn section_c6_response_huffman_examples() {
    all_instantiations(|t| {
        // The example's dynamic table is at most 256 bytes, so it evicts.
        t.set_header_table_size_limit(256);

        // RFC 7541 §C.6.1 First Response's block.
        let first = hex(concat!(
            "488264025885aec3771a4b6196d07abe941054d444a8200595040b8166e082a62d1bff6e",
            "919d29ad171863c78f0b97c8e9ae82ae43d3"
        ));
        let first_header_set = t.decode_block_expecting_success(&first);

        assert_eq!(
            elements(first_header_set),
            pairs(&[
                (":status", "302"),
                ("cache-control", "private"),
                ("date", "Mon, 21 Oct 2013 20:13:21 GMT"),
                ("location", "https://www.example.com"),
            ])
        );

        t.expect_entry(62, 63, "location", "https://www.example.com");
        t.expect_entry(63, 65, "date", "Mon, 21 Oct 2013 20:13:21 GMT");
        t.expect_entry(64, 52, "cache-control", "private");
        t.expect_entry(65, 42, ":status", "302");
        assert_eq!(222, t.current_header_table_size());

        // RFC 7541 §C.6.2 Second Response's block: ":status: 307" evicts ":status: 302".
        let second = hex("4883640effc1c0bf");
        let second_header_set = t.decode_block_expecting_success(&second);

        assert_eq!(
            elements(second_header_set),
            pairs(&[
                (":status", "307"),
                ("cache-control", "private"),
                ("date", "Mon, 21 Oct 2013 20:13:21 GMT"),
                ("location", "https://www.example.com"),
            ])
        );

        t.expect_entry(62, 42, ":status", "307");
        t.expect_entry(63, 63, "location", "https://www.example.com");
        t.expect_entry(64, 65, "date", "Mon, 21 Oct 2013 20:13:21 GMT");
        t.expect_entry(65, 52, "cache-control", "private");
        assert_eq!(222, t.current_header_table_size());

        // RFC 7541 §C.6.3 Third Response's block, which evicts four entries.
        let third = hex(concat!(
            "88c16196d07abe941054d444a8200595040b8166e084a62d1bffc05a839bd9ab77ad94e7",
            "821dd7f2e6c7b335dfdfcd5b3960d5af27087f3672c1ab270fb5291f9587316065c003ed",
            "4ee5b1063d5007"
        ));
        let third_header_set = t.decode_block_expecting_success(&third);

        assert_eq!(
            elements(third_header_set),
            pairs(&[
                (":status", "200"),
                ("cache-control", "private"),
                ("date", "Mon, 21 Oct 2013 20:13:22 GMT"),
                ("location", "https://www.example.com"),
                ("content-encoding", "gzip"),
                (
                    "set-cookie",
                    "foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU; max-age=3600; version=1"
                ),
            ])
        );

        t.expect_entry(
            62,
            98,
            "set-cookie",
            "foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU; max-age=3600; version=1",
        );
        t.expect_entry(63, 52, "content-encoding", "gzip");
        t.expect_entry(64, 65, "date", "Mon, 21 Oct 2013 20:13:22 GMT");
        assert_eq!(215, t.current_header_table_size());
    });
}

/// The block of reuse_name_of_evicted_entry: three values of one name, each added to a table that holds one
/// entry, with an indexed name evicted as it is reused, and each read back.
fn reused_name_block(name: &[u8], values: [&[u8]; 3]) -> Vec<u8> {
    let mut hbb = HpackBlockBuilder::default();
    hbb.append_dynamic_table_size_update(0);
    hbb.append_dynamic_table_size_update(63);

    // Add an entry that will become the first in the dynamic table, entry 62.
    hbb.append_literal_name_and_value(
        HpackEntryType::IndexedLiteralHeader,
        false,
        name,
        false,
        values[0],
    );

    // Confirm that entry has been added by re-using it.
    hbb.append_indexed_header(62);

    // Add another entry referring to the name of the first. This will evict the first.
    hbb.append_name_index_and_literal_value(
        HpackEntryType::IndexedLiteralHeader,
        62,
        false,
        values[1],
    );

    // Confirm that entry has been added by re-using it.
    hbb.append_indexed_header(62);

    // Add another entry referring to the name of the second. This will evict the second.
    hbb.append_name_index_and_literal_value(
        HpackEntryType::IndexedLiteralHeader,
        62,
        false,
        values[2],
    );

    // Confirm that entry has been added by re-using it.
    hbb.append_indexed_header(62);
    hbb.buffer().to_vec()
}

/// Entries with dynamic indexed names and literal values once read a name that was evicted as it was reused.
#[test]
fn reuse_name_of_evicted_entry() {
    all_instantiations(|t| {
        // Each entry is 32 bytes plus its name and value: room for at most one, and a small one (31 characters).
        t.decoder.apply_header_table_size_setting(63);

        let name = "some-name";
        let value1 = "some-value";
        let value2 = "another-value";
        let value3 = "yet-another-value";
        let block = reused_name_block(
            name.as_bytes(),
            [value1.as_bytes(), value2.as_bytes(), value3.as_bytes()],
        );

        // HttpHeaderBlock joins a repeated name's values into one entry, so the decoded size would count the name
        // once: the default check is off.
        assert!(t.decode_header_block(&block, NO_CHECK_DECODED_SIZE));

        let mut expected_header_set = HttpHeaderBlock::new();
        for value in [value1, value1, value2, value2, value3, value3] {
            expected_header_set.append_value_or_add_header(name.as_bytes(), value.as_bytes());
        }

        // HttpHeaderBlock stores these 6 strings as NUL-separated values.
        let joined_values = expected_header_set.value_proxy(name.as_bytes()).as_string();
        assert_eq!(
            joined_values.len(),
            2 * value1.len() + 2 * value2.len() + 2 * value3.len() + 5
        );

        assert_eq!(expected_header_set, *t.decoded_block());

        assert_eq!(
            t.handler.uncompressed_header_bytes(),
            6 * name.len() + 2 * value1.len() + 2 * value2.len() + 2 * value3.len()
        );
    });
}

/// https://crbug.com/747395: two cookie fields join with "; ".
#[test]
fn cookies() {
    all_instantiations(|t| {
        let mut expected_header_set = HttpHeaderBlock::new();
        set(&mut expected_header_set, "cookie", "foo; bar");

        let encoded_block = hex("608294e76003626172");
        assert!(t.decode_header_block(&encoded_block, true));
        assert_eq!(expected_header_set, *t.decoded_block());
    });
}

/// Negative control: the decoded-size check is armed. reuse_name_of_evicted_entry's block, whose repeated name is
/// joined into one entry, fails it.
#[test]
fn the_decoded_size_check_fails_a_joined_name() {
    expect_debug_death(
        || {
            let mut t = HpackDecoderAdapterTest::new(false);
            t.decoder.apply_header_table_size_setting(63);
            let block = reused_name_block(b"some-name", [b"v1", b"v2", b"v3"]);
            t.decode_header_block(&block, true)
        },
        "the decoded size",
    );
}

/// Control: a fragment as long as the decode buffer and a block as long as the block limit are accepted; one byte
/// more of either is refused with its error.
#[test]
fn limits_hold_at_their_boundaries() {
    let mut hbb = HpackBlockBuilder::default();
    hbb.append_literal_name_and_value(
        HpackEntryType::UnindexedLiteralHeader,
        false,
        b"name",
        false,
        b"value",
    );
    let block = hbb.buffer();
    let at_limit = |set_limit: fn(&mut HpackDecoderAdapter, usize), extra: usize| {
        let mut decoder = HpackDecoderAdapter::new();
        let mut handler = RecordingHeadersHandler::default();
        set_limit(&mut decoder, block.len() - extra);
        decoder.handle_control_frame_headers_start();
        let ok = decoder.handle_control_frame_headers_data(block, &mut handler)
            && decoder.handle_control_frame_headers_complete(&mut handler);
        (ok, decoder.error())
    };
    let fragment = HpackDecoderAdapter::set_max_decode_buffer_size_bytes;
    let whole_block = HpackDecoderAdapter::set_max_header_block_bytes;
    assert_eq!(at_limit(fragment, 0), (true, HpackDecodingError::Ok));
    assert_eq!(
        at_limit(fragment, 1),
        (false, HpackDecodingError::FragmentTooLong)
    );
    assert_eq!(at_limit(whole_block, 0), (true, HpackDecodingError::Ok));
    assert_eq!(
        at_limit(whole_block, 1),
        (false, HpackDecodingError::CompressedHeaderSizeExceedsLimit)
    );
}
