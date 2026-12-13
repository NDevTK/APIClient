//! quiche/http2/hpack/decoder/hpack_decoder_test.cc at 0b2bc13f, case for case; each TEST_P runs over its
//! INSTANTIATE values, whole and fragmented, each with a fresh fixture. quiche's fixture is its own listener and,
//! at the first error, swaps a StrictMock in as the state's listener; here the listener fails any call after an
//! error, and a control shows that check is armed. A second control decodes a literal whose name ends one
//! fragment, which is read after that fragment's input is gone.

use super::hpack_decoder::HpackDecoder;
use super::hpack_decoder_listener::HpackDecoderListener;
use super::hpack_decoder_tables::HpackDecoderTables;
use super::hpack_decoding_error::HpackDecodingError;
use crate::quiche::http2::core::http2_constants::Http2SettingsInfo;
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::hpack::hpack_entry::HpackEntry;
use crate::quiche::http2::hpack::http2_hpack_constants::{
    FIRST_DYNAMIC_TABLE_INDEX, HpackEntryType,
};
use crate::quiche::http2::test_tools::hpack_block_builder::HpackBlockBuilder;
use crate::quiche::http2::test_tools::hpack_example::hpack_example_to_string_or_die;
use crate::quiche::http2::test_tools::http2_random::Http2Random;
use crate::quiche::http2::test_tools::verify_macros::{
    AssertionResult, expect_success, http2_verify_eq, http2_verify_false, http2_verify_success,
    http2_verify_true,
};

type HpackHeaderEntry = (Vec<u8>, Vec<u8>);

fn entry(name: &str, value: &str) -> HpackHeaderEntry {
    (name.as_bytes().to_vec(), value.as_bytes().to_vec())
}

/// The fixture's listener half.
#[derive(Default)]
struct TestListener {
    header_entries: Vec<HpackHeaderEntry>,
    error_messages: Vec<String>,
    saw_start: bool,
    saw_end: bool,
}

impl TestListener {
    /// quiche's StrictMock, the listener after an error, fails any call.
    fn assert_no_error_reported(&self) {
        assert!(
            self.error_messages.is_empty(),
            "a call after the error {:?}",
            self.error_messages
        );
    }
}

impl HpackDecoderListener for TestListener {
    fn on_header_list_start(&mut self) {
        self.assert_no_error_reported();
        assert!(!self.saw_start);
        assert!(!self.saw_end);
        self.saw_start = true;
        self.header_entries.clear();
    }

    fn on_header(&mut self, name: &[u8], value: &[u8]) {
        self.assert_no_error_reported();
        assert!(self.saw_start);
        assert!(!self.saw_end);
        self.header_entries.push((name.to_vec(), value.to_vec()));
    }

    fn on_header_list_end(&mut self) {
        self.assert_no_error_reported();
        assert!(self.saw_start);
        assert!(!self.saw_end);
        self.saw_end = true;
    }

    fn on_header_error_detected(&mut self, error_message: &str) {
        self.assert_no_error_reported();
        assert!(self.saw_start);
        self.error_messages.push(error_message.to_string());
    }
}

struct HpackDecoderTest {
    random: Http2Random,
    decoder: HpackDecoder,
    listener: TestListener,
    fragment_the_hpack_block: bool,
}

impl HpackDecoderTest {
    fn new(fragment_the_hpack_block: bool) -> Self {
        Self {
            random: Http2Random::new(),
            decoder: HpackDecoder::new(4096),
            listener: TestListener::default(),
            fragment_the_hpack_block,
        }
    }

    fn decode_block(&mut self, mut block: &[u8]) -> AssertionResult {
        http2_verify_false!(self.decoder.detect_error());
        http2_verify_true!(self.listener.error_messages.is_empty());
        http2_verify_false!(self.listener.saw_start);
        http2_verify_false!(self.listener.saw_end);
        self.listener.header_entries.clear();

        http2_verify_false!(self.decoder.detect_error());
        http2_verify_true!(self.decoder.start_decoding_block(&mut self.listener));
        http2_verify_false!(self.decoder.detect_error());

        if self.fragment_the_hpack_block {
            while !block.is_empty() {
                let fragment_size = self.random.random_size_skewed_low(block.len() as u64) as usize;
                let mut db = DecodeBuffer::new(&block[..fragment_size]);
                http2_verify_true!(self.decoder.decode_fragment(&mut db, &mut self.listener));
                http2_verify_eq!(0, db.remaining());
                block = &block[fragment_size..];
            }
        } else {
            let mut db = DecodeBuffer::new(block);
            http2_verify_true!(self.decoder.decode_fragment(&mut db, &mut self.listener));
            http2_verify_eq!(0, db.remaining());
        }
        http2_verify_false!(self.decoder.detect_error());

        http2_verify_true!(self.decoder.end_decoding_block(&mut self.listener));
        if self.listener.saw_end {
            http2_verify_false!(self.decoder.detect_error());
            http2_verify_true!(self.listener.error_messages.is_empty());
        } else {
            http2_verify_true!(self.decoder.detect_error());
            http2_verify_false!(self.listener.error_messages.is_empty());
        }

        self.listener.saw_start = false;
        self.listener.saw_end = false;
        Ok(())
    }

    fn get_decoder_tables(&mut self) -> &mut HpackDecoderTables {
        self.decoder
            .decoder_state_mut_for_test()
            .decoder_tables_mut_for_test()
    }

    fn lookup(&mut self, index: usize) -> Option<&HpackEntry> {
        self.get_decoder_tables().lookup(index)
    }

    fn current_header_table_size(&mut self) -> usize {
        self.get_decoder_tables().current_header_table_size()
    }

    fn header_table_size_limit(&mut self) -> usize {
        self.get_decoder_tables().header_table_size_limit()
    }

    fn set_header_table_size_limit(&mut self, size: usize) {
        self.get_decoder_tables().dynamic_table_size_update(size);
    }

    /// `dynamic_index` is one-based, as RFC 7541 shows it.
    fn verify_entry(&mut self, dynamic_index: usize, name: &str, value: &str) -> AssertionResult {
        let entry = self.lookup(dynamic_index + FIRST_DYNAMIC_TABLE_INDEX - 1);
        http2_verify_true!(entry.is_some());
        let entry = entry.unwrap();
        http2_verify_eq!(entry.name(), name.as_bytes());
        http2_verify_eq!(entry.value(), value.as_bytes());
        Ok(())
    }

    fn verify_no_entry(&mut self, dynamic_index: usize) -> AssertionResult {
        let entry = self.lookup(dynamic_index + FIRST_DYNAMIC_TABLE_INDEX - 1);
        http2_verify_true!(entry.is_none());
        Ok(())
    }

    fn verify_dynamic_table_contents(&mut self, entries: &[(&str, &str)]) -> AssertionResult {
        let mut index = 1;
        for (name, value) in entries {
            http2_verify_success!(self.verify_entry(index, name, value));
            index += 1;
        }
        http2_verify_success!(self.verify_no_entry(index));
        Ok(())
    }
}

/// Runs `case` whole and fragmented, as INSTANTIATE_TEST_SUITE_P(AllWays, ..., ::testing::Bool()) does.
fn all_ways(case: impl Fn(&mut HpackDecoderTest)) {
    for fragment_the_hpack_block in [false, true] {
        let mut t = HpackDecoderTest::new(fragment_the_hpack_block);
        case(&mut t);
    }
}

// Test based on RFC 7541, section C.3: Request Examples without Huffman Coding.
// This section shows several consecutive header lists, corresponding to HTTP
// requests, on the same connection.
#[test]
fn c3_request_examples() {
    all_ways(|t| {
        // C.3.1 First Request
        let hpack_block = hpack_example_to_string_or_die(
            br#"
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
  "#,
        );
        expect_success(t.decode_block(&hpack_block));
        assert_eq!(
            t.listener.header_entries,
            [
                entry(":method", "GET"),
                entry(":scheme", "http"),
                entry(":path", "/"),
                entry(":authority", "www.example.com"),
            ]
        );

        // Dynamic Table (after decoding):
        //
        //   [  1] (s =  57) :authority: www.example.com
        //         Table size:  57
        expect_success(t.verify_dynamic_table_contents(&[(":authority", "www.example.com")]));
        assert_eq!(57, t.current_header_table_size());

        // C.3.2 Second Request
        let hpack_block = hpack_example_to_string_or_die(
            br#"
      82                                      | == Indexed - Add ==
                                              |   idx = 2
                                              | -> :method: GET
      86                                      | == Indexed - Add ==
                                              |   idx = 6
                                              | -> :scheme: http
      84                                      | == Indexed - Add ==
                                              |   idx = 4
                                              | -> :path: /
      be                                      | == Indexed - Add ==
                                              |   idx = 62
                                              | -> :authority:
                                              |   www.example.com
      58                                      | == Literal indexed ==
                                              |   Indexed name (idx = 24)
                                              |     cache-control
      08                                      |   Literal value (len = 8)
      6e6f 2d63 6163 6865                     | no-cache
                                              | -> cache-control: no-cache
  "#,
        );
        expect_success(t.decode_block(&hpack_block));
        assert_eq!(
            t.listener.header_entries,
            [
                entry(":method", "GET"),
                entry(":scheme", "http"),
                entry(":path", "/"),
                entry(":authority", "www.example.com"),
                entry("cache-control", "no-cache"),
            ]
        );

        // Dynamic Table (after decoding):
        //
        //   [  1] (s =  53) cache-control: no-cache
        //   [  2] (s =  57) :authority: www.example.com
        //         Table size: 110
        expect_success(t.verify_dynamic_table_contents(&[
            ("cache-control", "no-cache"),
            (":authority", "www.example.com"),
        ]));
        assert_eq!(110, t.current_header_table_size());

        // C.3.2 Third Request
        let hpack_block = hpack_example_to_string_or_die(
            br#"
      82                                      | == Indexed - Add ==
                                              |   idx = 2
                                              | -> :method: GET
      87                                      | == Indexed - Add ==
                                              |   idx = 7
                                              | -> :scheme: https
      85                                      | == Indexed - Add ==
                                              |   idx = 5
                                              | -> :path: /index.html
      bf                                      | == Indexed - Add ==
                                              |   idx = 63
                                              | -> :authority:
                                              |   www.example.com
      40                                      | == Literal indexed ==
      0a                                      |   Literal name (len = 10)
      6375 7374 6f6d 2d6b 6579                | custom-key
      0c                                      |   Literal value (len = 12)
      6375 7374 6f6d 2d76 616c 7565           | custom-value
                                              | -> custom-key:
                                              |   custom-value
  "#,
        );
        expect_success(t.decode_block(&hpack_block));
        assert_eq!(
            t.listener.header_entries,
            [
                entry(":method", "GET"),
                entry(":scheme", "https"),
                entry(":path", "/index.html"),
                entry(":authority", "www.example.com"),
                entry("custom-key", "custom-value"),
            ]
        );

        // Dynamic Table (after decoding):
        //
        //   [  1] (s =  54) custom-key: custom-value
        //   [  2] (s =  53) cache-control: no-cache
        //   [  3] (s =  57) :authority: www.example.com
        //         Table size: 164
        expect_success(t.verify_dynamic_table_contents(&[
            ("custom-key", "custom-value"),
            ("cache-control", "no-cache"),
            (":authority", "www.example.com"),
        ]));
        assert_eq!(164, t.current_header_table_size());
    });
}

// Test based on RFC 7541, section C.4 Request Examples with Huffman Coding.
// This section shows the same examples as the previous section but uses
// Huffman encoding for the literal values.
#[test]
fn c4_request_examples_with_huffman_encoding() {
    all_ways(|t| {
        // C.4.1 First Request
        let hpack_block = hpack_example_to_string_or_die(
            br#"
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
      8c                                      |   Literal value (len = 12)
                                              |     Huffman encoded:
      f1e3 c2e5 f23a 6ba0 ab90 f4ff           | .....:k.....
                                              |     Decoded:
                                              | www.example.com
                                              | -> :authority:
                                              |   www.example.com
  "#,
        );
        expect_success(t.decode_block(&hpack_block));
        assert_eq!(
            t.listener.header_entries,
            [
                entry(":method", "GET"),
                entry(":scheme", "http"),
                entry(":path", "/"),
                entry(":authority", "www.example.com"),
            ]
        );

        // Dynamic Table (after decoding):
        //
        //   [  1] (s =  57) :authority: www.example.com
        //         Table size:  57
        expect_success(t.verify_dynamic_table_contents(&[(":authority", "www.example.com")]));
        assert_eq!(57, t.current_header_table_size());

        // C.4.2 Second Request
        let hpack_block = hpack_example_to_string_or_die(
            br#"
      82                                      | == Indexed - Add ==
                                              |   idx = 2
                                              | -> :method: GET
      86                                      | == Indexed - Add ==
                                              |   idx = 6
                                              | -> :scheme: http
      84                                      | == Indexed - Add ==
                                              |   idx = 4
                                              | -> :path: /
      be                                      | == Indexed - Add ==
                                              |   idx = 62
                                              | -> :authority:
                                              |   www.example.com
      58                                      | == Literal indexed ==
                                              |   Indexed name (idx = 24)
                                              |     cache-control
      86                                      |   Literal value (len = 6)
                                              |     Huffman encoded:
      a8eb 1064 9cbf                          | ...d..
                                              |     Decoded:
                                              | no-cache
                                              | -> cache-control: no-cache
  "#,
        );
        expect_success(t.decode_block(&hpack_block));
        assert_eq!(
            t.listener.header_entries,
            [
                entry(":method", "GET"),
                entry(":scheme", "http"),
                entry(":path", "/"),
                entry(":authority", "www.example.com"),
                entry("cache-control", "no-cache"),
            ]
        );

        // Dynamic Table (after decoding):
        //
        //   [  1] (s =  53) cache-control: no-cache
        //   [  2] (s =  57) :authority: www.example.com
        //         Table size: 110
        expect_success(t.verify_dynamic_table_contents(&[
            ("cache-control", "no-cache"),
            (":authority", "www.example.com"),
        ]));
        assert_eq!(110, t.current_header_table_size());

        // C.4.2 Third Request
        let hpack_block = hpack_example_to_string_or_die(
            br#"
    82                                      | == Indexed - Add ==
                                            |   idx = 2
                                            | -> :method: GET
    87                                      | == Indexed - Add ==
                                            |   idx = 7
                                            | -> :scheme: https
    85                                      | == Indexed - Add ==
                                            |   idx = 5
                                            | -> :path: /index.html
    bf                                      | == Indexed - Add ==
                                            |   idx = 63
                                            | -> :authority:
                                            |   www.example.com
    40                                      | == Literal indexed ==
    88                                      |   Literal name (len = 8)
                                            |     Huffman encoded:
    25a8 49e9 5ba9 7d7f                     | %.I.[.}.
                                            |     Decoded:
                                            | custom-key
    89                                      |   Literal value (len = 9)
                                            |     Huffman encoded:
    25a8 49e9 5bb8 e8b4 bf                  | %.I.[....
                                            |     Decoded:
                                            | custom-value
                                            | -> custom-key:
                                            |   custom-value
  "#,
        );
        expect_success(t.decode_block(&hpack_block));
        assert_eq!(
            t.listener.header_entries,
            [
                entry(":method", "GET"),
                entry(":scheme", "https"),
                entry(":path", "/index.html"),
                entry(":authority", "www.example.com"),
                entry("custom-key", "custom-value"),
            ]
        );

        // Dynamic Table (after decoding):
        //
        //   [  1] (s =  54) custom-key: custom-value
        //   [  2] (s =  53) cache-control: no-cache
        //   [  3] (s =  57) :authority: www.example.com
        //         Table size: 164
        expect_success(t.verify_dynamic_table_contents(&[
            ("custom-key", "custom-value"),
            ("cache-control", "no-cache"),
            (":authority", "www.example.com"),
        ]));
        assert_eq!(164, t.current_header_table_size());
    });
}

/// The three response lists of RFC 7541 §C.5 and §C.6, decoded from `blocks`, with the tables after each.
fn verify_response_examples(t: &mut HpackDecoderTest, blocks: [&[u8]; 3]) {
    t.set_header_table_size_limit(256);

    // C.5.1 First Response
    //
    // Header list to encode:
    //
    //   :status: 302
    //   cache-control: private
    //   date: Mon, 21 Oct 2013 20:13:21 GMT
    //   location: https://www.example.com
    let hpack_block = hpack_example_to_string_or_die(blocks[0]);
    expect_success(t.decode_block(&hpack_block));
    assert_eq!(
        t.listener.header_entries,
        [
            entry(":status", "302"),
            entry("cache-control", "private"),
            entry("date", "Mon, 21 Oct 2013 20:13:21 GMT"),
            entry("location", "https://www.example.com"),
        ]
    );

    // Dynamic Table (after decoding):
    //
    //   [  1] (s =  63) location: https://www.example.com
    //   [  2] (s =  65) date: Mon, 21 Oct 2013 20:13:21 GMT
    //   [  3] (s =  52) cache-control: private
    //   [  4] (s =  42) :status: 302
    //         Table size: 222
    expect_success(t.verify_dynamic_table_contents(&[
        ("location", "https://www.example.com"),
        ("date", "Mon, 21 Oct 2013 20:13:21 GMT"),
        ("cache-control", "private"),
        (":status", "302"),
    ]));
    assert_eq!(222, t.current_header_table_size());

    // C.5.2 Second Response
    //
    // The (":status", "302") header field is evicted from the dynamic table to
    // free space to allow adding the (":status", "307") header field.
    //
    // Header list to encode:
    //
    //   :status: 307
    //   cache-control: private
    //   date: Mon, 21 Oct 2013 20:13:21 GMT
    //   location: https://www.example.com
    let hpack_block = hpack_example_to_string_or_die(blocks[1]);
    expect_success(t.decode_block(&hpack_block));
    assert_eq!(
        t.listener.header_entries,
        [
            entry(":status", "307"),
            entry("cache-control", "private"),
            entry("date", "Mon, 21 Oct 2013 20:13:21 GMT"),
            entry("location", "https://www.example.com"),
        ]
    );

    // Dynamic Table (after decoding):
    //
    //   [  1] (s =  42) :status: 307
    //   [  2] (s =  63) location: https://www.example.com
    //   [  3] (s =  65) date: Mon, 21 Oct 2013 20:13:21 GMT
    //   [  4] (s =  52) cache-control: private
    //         Table size: 222
    expect_success(t.verify_dynamic_table_contents(&[
        (":status", "307"),
        ("location", "https://www.example.com"),
        ("date", "Mon, 21 Oct 2013 20:13:21 GMT"),
        ("cache-control", "private"),
    ]));
    assert_eq!(222, t.current_header_table_size());

    // C.5.3 Third Response
    //
    // Several header fields are evicted from the dynamic table during the
    // processing of this header list.
    //
    // Header list to encode:
    //
    //   :status: 200
    //   cache-control: private
    //   date: Mon, 21 Oct 2013 20:13:22 GMT
    //   location: https://www.example.com
    //   content-encoding: gzip
    //   set-cookie: foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU; max-age=3600; version=1
    let hpack_block = hpack_example_to_string_or_die(blocks[2]);
    expect_success(t.decode_block(&hpack_block));
    assert_eq!(
        t.listener.header_entries,
        [
            entry(":status", "200"),
            entry("cache-control", "private"),
            entry("date", "Mon, 21 Oct 2013 20:13:22 GMT"),
            entry("location", "https://www.example.com"),
            entry("content-encoding", "gzip"),
            entry(
                "set-cookie",
                "foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU; max-age=3600; version=1"
            ),
        ]
    );

    // Dynamic Table (after decoding):
    //
    //   [  1] (s =  98) set-cookie: foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU;
    //                    max-age=3600; version=1
    //   [  2] (s =  52) content-encoding: gzip
    //   [  3] (s =  65) date: Mon, 21 Oct 2013 20:13:22 GMT
    //         Table size: 215
    expect_success(t.verify_dynamic_table_contents(&[
        (
            "set-cookie",
            "foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU; max-age=3600; version=1",
        ),
        ("content-encoding", "gzip"),
        ("date", "Mon, 21 Oct 2013 20:13:22 GMT"),
    ]));
    assert_eq!(215, t.current_header_table_size());
}

// Test based on RFC 7541, section C.5: Response Examples without Huffman
// Coding. This section shows several consecutive header lists, corresponding
// to HTTP responses, on the same connection. The HTTP/2 setting parameter
// SETTINGS_HEADER_TABLE_SIZE is set to the value of 256 octets, causing
// some evictions to occur.
#[test]
fn c5_response_examples() {
    all_ways(|t| {
        verify_response_examples(
            t,
            [
                br#"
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
  "#,
                br#"
      48                                      | == Literal indexed ==
                                              |   Indexed name (idx = 8)
                                              |     :status
      03                                      |   Literal value (len = 3)
      3330 37                                 | 307
                                              | - evict: :status: 302
                                              | -> :status: 307
      c1                                      | == Indexed - Add ==
                                              |   idx = 65
                                              | -> cache-control: private
      c0                                      | == Indexed - Add ==
                                              |   idx = 64
                                              | -> date: Mon, 21 Oct 2013
                                              |   20:13:21 GMT
      bf                                      | == Indexed - Add ==
                                              |   idx = 63
                                              | -> location:
                                              |   https://www.example.com
  "#,
                br#"
      88                                      | == Indexed - Add ==
                                              |   idx = 8
                                              | -> :status: 200
      c1                                      | == Indexed - Add ==
                                              |   idx = 65
                                              | -> cache-control: private
      61                                      | == Literal indexed ==
                                              |   Indexed name (idx = 33)
                                              |     date
      1d                                      |   Literal value (len = 29)
      4d6f 6e2c 2032 3120 4f63 7420 3230 3133 | Mon, 21 Oct 2013
      2032 303a 3133 3a32 3220 474d 54        |  20:13:22 GMT
                                              | - evict: cache-control:
                                              |   private
                                              | -> date: Mon, 21 Oct 2013
                                              |   20:13:22 GMT
      c0                                      | == Indexed - Add ==
                                              |   idx = 64
                                              | -> location:
                                              |   https://www.example.com
      5a                                      | == Literal indexed ==
                                              |   Indexed name (idx = 26)
                                              |     content-encoding
      04                                      |   Literal value (len = 4)
      677a 6970                               | gzip
                                              | - evict: date: Mon, 21 Oct
                                              |    2013 20:13:21 GMT
                                              | -> content-encoding: gzip
      77                                      | == Literal indexed ==
                                              |   Indexed name (idx = 55)
                                              |     set-cookie
      38                                      |   Literal value (len = 56)
      666f 6f3d 4153 444a 4b48 514b 425a 584f | foo=ASDJKHQKBZXO
      5157 454f 5049 5541 5851 5745 4f49 553b | QWEOPIUAXQWEOIU;
      206d 6178 2d61 6765 3d33 3630 303b 2076 |  max-age=3600; v
      6572 7369 6f6e 3d31                     | ersion=1
                                              | - evict: location:
                                              |   https://www.example.com
                                              | - evict: :status: 307
                                              | -> set-cookie: foo=ASDJKHQ
                                              |   KBZXOQWEOPIUAXQWEOIU; ma
                                              |   x-age=3600; version=1
  "#,
            ],
        );
    });
}

// Test based on RFC 7541, section C.6: Response Examples with Huffman Coding.
// This section shows the same examples as the previous section but uses Huffman
// encoding for the literal values. The HTTP/2 setting parameter
// SETTINGS_HEADER_TABLE_SIZE is set to the value of 256 octets, causing some
// evictions to occur. The eviction mechanism uses the length of the decoded
// literal values, so the same evictions occur as in the previous section.
//
// quiche's blocks here are §C.5's, without Huffman coding, and are ported as they are.
#[test]
fn c6_response_examples_with_huffman_encoding() {
    all_ways(|t| {
        verify_response_examples(
            t,
            [
                br#"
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
  "#,
                br#"
      48                                      | == Literal indexed ==
                                              |   Indexed name (idx = 8)
                                              |     :status
      03                                      |   Literal value (len = 3)
      3330 37                                 | 307
                                              | - evict: :status: 302
                                              | -> :status: 307
      c1                                      | == Indexed - Add ==
                                              |   idx = 65
                                              | -> cache-control: private
      c0                                      | == Indexed - Add ==
                                              |   idx = 64
                                              | -> date: Mon, 21 Oct 2013
                                              |   20:13:21 GMT
      bf                                      | == Indexed - Add ==
                                              |   idx = 63
                                              | -> location:
                                              |   https://www.example.com
  "#,
                br#"
      88                                      | == Indexed - Add ==
                                              |   idx = 8
                                              | -> :status: 200
      c1                                      | == Indexed - Add ==
                                              |   idx = 65
                                              | -> cache-control: private
      61                                      | == Literal indexed ==
                                              |   Indexed name (idx = 33)
                                              |     date
      1d                                      |   Literal value (len = 29)
      4d6f 6e2c 2032 3120 4f63 7420 3230 3133 | Mon, 21 Oct 2013
      2032 303a 3133 3a32 3220 474d 54        |  20:13:22 GMT
                                              | - evict: cache-control:
                                              |   private
                                              | -> date: Mon, 21 Oct 2013
                                              |   20:13:22 GMT
      c0                                      | == Indexed - Add ==
                                              |   idx = 64
                                              | -> location:
                                              |   https://www.example.com
      5a                                      | == Literal indexed ==
                                              |   Indexed name (idx = 26)
                                              |     content-encoding
      04                                      |   Literal value (len = 4)
      677a 6970                               | gzip
                                              | - evict: date: Mon, 21 Oct
                                              |    2013 20:13:21 GMT
                                              | -> content-encoding: gzip
      77                                      | == Literal indexed ==
                                              |   Indexed name (idx = 55)
                                              |     set-cookie
      38                                      |   Literal value (len = 56)
      666f 6f3d 4153 444a 4b48 514b 425a 584f | foo=ASDJKHQKBZXO
      5157 454f 5049 5541 5851 5745 4f49 553b | QWEOPIUAXQWEOIU;
      206d 6178 2d61 6765 3d33 3630 303b 2076 |  max-age=3600; v
      6572 7369 6f6e 3d31                     | ersion=1
                                              | - evict: location:
                                              |   https://www.example.com
                                              | - evict: :status: 307
                                              | -> set-cookie: foo=ASDJKHQ
                                              |   KBZXOQWEOPIUAXQWEOIU; ma
                                              |   x-age=3600; version=1
  "#,
            ],
        );
    });
}

// Confirm that the table size can be changed, but at most twice.
#[test]
fn processes_optional_table_size_updates() {
    all_ways(|t| {
        assert_eq!(
            Http2SettingsInfo::default_header_table_size() as usize,
            t.header_table_size_limit()
        );
        // One update allowed.
        {
            let mut hbb = HpackBlockBuilder::default();
            hbb.append_dynamic_table_size_update(3000);
            expect_success(t.decode_block(hbb.buffer()));
            assert_eq!(3000, t.header_table_size_limit());
            assert_eq!(0, t.current_header_table_size());
            assert!(t.listener.header_entries.is_empty());
        }
        // Two updates allowed.
        {
            let mut hbb = HpackBlockBuilder::default();
            hbb.append_dynamic_table_size_update(2000);
            hbb.append_dynamic_table_size_update(2500);
            expect_success(t.decode_block(hbb.buffer()));
            assert_eq!(2500, t.header_table_size_limit());
            assert_eq!(0, t.current_header_table_size());
            assert!(t.listener.header_entries.is_empty());
        }
        // A third update in the same HPACK block is rejected, so the final
        // size is 1000, not 500.
        {
            let mut hbb = HpackBlockBuilder::default();
            hbb.append_dynamic_table_size_update(1500);
            hbb.append_dynamic_table_size_update(1000);
            hbb.append_dynamic_table_size_update(500);
            assert!(t.decode_block(hbb.buffer()).is_err());
            assert_eq!(
                HpackDecodingError::DynamicTableSizeUpdateNotAllowed,
                t.decoder.error()
            );
            assert_eq!(1, t.listener.error_messages.len());
            assert_eq!(
                t.listener.error_messages[0],
                "Dynamic table size update not allowed"
            );
            assert_eq!(1000, t.header_table_size_limit());
            assert_eq!(0, t.current_header_table_size());
            assert!(t.listener.header_entries.is_empty());
        }
        // An error has been detected, so calls to HpackDecoder::DecodeFragment
        // should return immediately.
        let mut db = DecodeBuffer::new(b"\x80");
        assert!(!t.decoder.decode_fragment(&mut db, &mut t.listener));
        assert_eq!(0, db.offset());
        assert_eq!(1, t.listener.error_messages.len());
    });
}

// Confirm that the table size can be changed when required, but at most twice.
#[test]
fn processes_required_table_size_update() {
    all_ways(|t| {
        assert_eq!(4096, t.decoder.get_current_header_table_size_setting());
        // One update required, two allowed, one provided, followed by a header.
        t.decoder.apply_header_table_size_setting(1024);
        t.decoder.apply_header_table_size_setting(2048);
        assert_eq!(
            Http2SettingsInfo::default_header_table_size() as usize,
            t.header_table_size_limit()
        );
        assert_eq!(2048, t.decoder.get_current_header_table_size_setting());
        {
            let mut hbb = HpackBlockBuilder::default();
            hbb.append_dynamic_table_size_update(1024);
            hbb.append_indexed_header(4); // :path: /
            expect_success(t.decode_block(hbb.buffer()));
            assert_eq!(t.listener.header_entries, [entry(":path", "/")]);
            assert_eq!(1024, t.header_table_size_limit());
            assert_eq!(0, t.current_header_table_size());
        }
        // One update required, two allowed, two provided, followed by a header.
        t.decoder.apply_header_table_size_setting(1000);
        t.decoder.apply_header_table_size_setting(1500);
        assert_eq!(1500, t.decoder.get_current_header_table_size_setting());
        {
            let mut hbb = HpackBlockBuilder::default();
            hbb.append_dynamic_table_size_update(500);
            hbb.append_dynamic_table_size_update(1250);
            hbb.append_indexed_header(5); // :path: /index.html
            expect_success(t.decode_block(hbb.buffer()));
            assert_eq!(t.listener.header_entries, [entry(":path", "/index.html")]);
            assert_eq!(1250, t.header_table_size_limit());
            assert_eq!(0, t.current_header_table_size());
        }
        // One update required, two allowed, three provided, followed by a header.
        // The third update is rejected, so the final size is 1000, not 500.
        t.decoder.apply_header_table_size_setting(500);
        t.decoder.apply_header_table_size_setting(1000);
        assert_eq!(1000, t.decoder.get_current_header_table_size_setting());
        {
            let mut hbb = HpackBlockBuilder::default();
            hbb.append_dynamic_table_size_update(200);
            hbb.append_dynamic_table_size_update(700);
            hbb.append_dynamic_table_size_update(900);
            hbb.append_indexed_header(5); // Not decoded.
            assert!(t.decode_block(hbb.buffer()).is_err());
            assert!(!t.listener.saw_end);
            assert_eq!(
                HpackDecodingError::DynamicTableSizeUpdateNotAllowed,
                t.decoder.error()
            );
            assert_eq!(1, t.listener.error_messages.len());
            assert_eq!(
                t.listener.error_messages[0],
                "Dynamic table size update not allowed"
            );
            assert_eq!(700, t.header_table_size_limit());
            assert_eq!(0, t.current_header_table_size());
            assert!(t.listener.header_entries.is_empty());
        }
        assert_eq!(1000, t.decoder.get_current_header_table_size_setting());
        // Now that an error has been detected, StartDecodingBlock should return
        // false.
        assert!(!t.decoder.start_decoding_block(&mut t.listener));
    });
}

// Confirm that required size updates are validated.
#[test]
fn invalid_required_size_update() {
    all_ways(|t| {
        // Require a size update, but provide one that isn't small enough (must be
        // zero or one, in this case).
        t.decoder.apply_header_table_size_setting(1);
        t.decoder.apply_header_table_size_setting(1024);
        let mut hbb = HpackBlockBuilder::default();
        hbb.append_dynamic_table_size_update(2);
        assert!(t.decoder.start_decoding_block(&mut t.listener));
        let mut db = DecodeBuffer::new(hbb.buffer());
        assert!(!t.decoder.decode_fragment(&mut db, &mut t.listener));
        assert!(!t.listener.saw_end);
        assert_eq!(
            HpackDecodingError::InitialDynamicTableSizeUpdateIsAboveLowWaterMark,
            t.decoder.error()
        );
        assert_eq!(1, t.listener.error_messages.len());
        assert_eq!(
            t.listener.error_messages[0],
            "Initial dynamic table size update is above low water mark"
        );
        assert_eq!(
            Http2SettingsInfo::default_header_table_size() as usize,
            t.header_table_size_limit()
        );
    });
}

// Confirm that required size updates are indeed required before the end.
#[test]
fn required_table_size_change_before_end() {
    all_ways(|t| {
        t.decoder.apply_header_table_size_setting(1024);
        assert!(t.decode_block(b"").is_err());
        assert_eq!(
            HpackDecodingError::MissingDynamicTableSizeUpdate,
            t.decoder.error()
        );
        assert_eq!(1, t.listener.error_messages.len());
        assert_eq!(
            t.listener.error_messages[0],
            "Missing dynamic table size update"
        );
        assert!(!t.listener.saw_end);
    });
}

// Confirm that required size updates are indeed required before an
// indexed header.
#[test]
fn required_table_size_change_before_indexed_header() {
    all_ways(|t| {
        t.decoder.apply_header_table_size_setting(1024);
        let mut hbb = HpackBlockBuilder::default();
        hbb.append_indexed_header(1);
        assert!(t.decode_block(hbb.buffer()).is_err());
        assert_eq!(
            HpackDecodingError::MissingDynamicTableSizeUpdate,
            t.decoder.error()
        );
        assert_eq!(1, t.listener.error_messages.len());
        assert_eq!(
            t.listener.error_messages[0],
            "Missing dynamic table size update"
        );
        assert!(!t.listener.saw_end);
        assert!(t.listener.header_entries.is_empty());
    });
}

// Confirm that required size updates are indeed required before an indexed
// header name.
#[test]
fn required_table_size_change_before_indexed_header_name() {
    all_ways(|t| {
        t.decoder.apply_header_table_size_setting(1024);
        let mut hbb = HpackBlockBuilder::default();
        hbb.append_name_index_and_literal_value(
            HpackEntryType::IndexedLiteralHeader,
            2,
            false,
            b"PUT",
        );
        assert!(t.decode_block(hbb.buffer()).is_err());
        assert_eq!(
            HpackDecodingError::MissingDynamicTableSizeUpdate,
            t.decoder.error()
        );
        assert_eq!(1, t.listener.error_messages.len());
        assert_eq!(
            t.listener.error_messages[0],
            "Missing dynamic table size update"
        );
        assert!(!t.listener.saw_end);
        assert!(t.listener.header_entries.is_empty());
    });
}

// Confirm that required size updates are indeed required before a literal
// header name.
#[test]
fn required_table_size_change_before_literal_name() {
    all_ways(|t| {
        t.decoder.apply_header_table_size_setting(1024);
        let mut hbb = HpackBlockBuilder::default();
        hbb.append_literal_name_and_value(
            HpackEntryType::NeverIndexedLiteralHeader,
            false,
            b"name",
            false,
            b"some data.",
        );
        assert!(t.decode_block(hbb.buffer()).is_err());
        assert_eq!(
            HpackDecodingError::MissingDynamicTableSizeUpdate,
            t.decoder.error()
        );
        assert_eq!(1, t.listener.error_messages.len());
        assert_eq!(
            t.listener.error_messages[0],
            "Missing dynamic table size update"
        );
        assert!(!t.listener.saw_end);
        assert!(t.listener.header_entries.is_empty());
    });
}

// Confirm that an excessively long varint is detected, in this case an
// index of 127, but with lots of additional high-order 0 bits provided,
// too many to be allowed.
#[test]
fn invalid_indexed_header_varint() {
    all_ways(|t| {
        assert!(t.decoder.start_decoding_block(&mut t.listener));
        let mut db = DecodeBuffer::new(b"\xff\x80\x80\x80\x80\x80\x80\x80\x80\x80\x80\x00");
        assert!(!t.decoder.decode_fragment(&mut db, &mut t.listener));
        assert!(t.decoder.detect_error());
        assert!(!t.listener.saw_end);
        assert_eq!(HpackDecodingError::IndexVarintError, t.decoder.error());
        assert_eq!(1, t.listener.error_messages.len());
        assert_eq!(
            t.listener.error_messages[0],
            "Index varint beyond implementation limit"
        );
        assert!(t.listener.header_entries.is_empty());
        // Now that an error has been detected, EndDecodingBlock should not succeed.
        assert!(!t.decoder.end_decoding_block(&mut t.listener));
    });
}

// Confirm that an invalid index into the tables is detected, in this case an
// index of 0.
#[test]
fn invalid_index() {
    all_ways(|t| {
        assert!(t.decoder.start_decoding_block(&mut t.listener));
        let mut db = DecodeBuffer::new(b"\x80");
        assert!(!t.decoder.decode_fragment(&mut db, &mut t.listener));
        assert!(t.decoder.detect_error());
        assert!(!t.listener.saw_end);
        assert_eq!(HpackDecodingError::InvalidIndex, t.decoder.error());
        assert_eq!(1, t.listener.error_messages.len());
        assert_eq!(
            t.listener.error_messages[0],
            "Invalid index in indexed header field representation"
        );
        assert!(t.listener.header_entries.is_empty());
        // Now that an error has been detected, EndDecodingBlock should not succeed.
        assert!(!t.decoder.end_decoding_block(&mut t.listener));
    });
}

// Confirm that EndDecodingBlock detects a truncated HPACK block.
#[test]
fn truncated_block() {
    all_ways(|t| {
        let mut hbb = HpackBlockBuilder::default();
        hbb.append_dynamic_table_size_update(3000);
        assert_eq!(3, hbb.size());
        hbb.append_dynamic_table_size_update(4000);
        assert_eq!(6, hbb.size());
        // Decodes this block if the whole thing is provided.
        expect_success(t.decode_block(hbb.buffer()));
        assert_eq!(4000, t.header_table_size_limit());
        // Multiple times even.
        expect_success(t.decode_block(hbb.buffer()));
        assert_eq!(4000, t.header_table_size_limit());
        // But not if the block is truncated.
        assert!(t.decode_block(&hbb.buffer()[..hbb.size() - 1]).is_err());
        assert!(!t.listener.saw_end);
        assert_eq!(HpackDecodingError::TruncatedBlock, t.decoder.error());
        assert_eq!(1, t.listener.error_messages.len());
        assert_eq!(
            t.listener.error_messages[0],
            "Block ends in the middle of an instruction"
        );
        // The first update was decoded.
        assert_eq!(3000, t.header_table_size_limit());
        assert_eq!(0, t.current_header_table_size());
        assert!(t.listener.header_entries.is_empty());
    });
}

// Confirm that an oversized string is detected, ending decoding.
#[test]
fn oversize_string_detected() {
    all_ways(|t| {
        let mut hbb = HpackBlockBuilder::default();
        hbb.append_literal_name_and_value(
            HpackEntryType::NeverIndexedLiteralHeader,
            false,
            b"name",
            false,
            b"some data.",
        );
        hbb.append_literal_name_and_value(
            HpackEntryType::UnindexedLiteralHeader,
            false,
            b"name2",
            false,
            b"longer data",
        );

        // Normally able to decode this block.
        expect_success(t.decode_block(hbb.buffer()));
        assert_eq!(
            t.listener.header_entries,
            [entry("name", "some data."), entry("name2", "longer data")]
        );

        // But not if the maximum size of strings is less than the longest string.
        t.decoder.set_max_string_size_bytes(10);
        assert!(t.decode_block(hbb.buffer()).is_err());
        assert_eq!(t.listener.header_entries, [entry("name", "some data.")]);
        assert!(!t.listener.saw_end);
        assert_eq!(HpackDecodingError::ValueTooLong, t.decoder.error());
        assert_eq!(1, t.listener.error_messages.len());
        assert_eq!(
            t.listener.error_messages[0],
            "Value length exceeds buffer limit"
        );
    });
}

/// Control for the fixture: its listener fails any call after an error, as quiche's StrictMock does.
#[test]
fn the_listener_fails_a_call_after_an_error() {
    let mut listener = TestListener::default();
    listener.on_header_list_start();
    listener.on_header(b"name", b"value");
    listener.on_header_error_detected("an error");
    let refused = std::panic::catch_unwind(move || listener.on_header(b"name", b"value"));
    assert!(refused.is_err());
}

/// Control: a literal whose name ends one fragment and whose value is in the next. The name is read when the
/// value completes, after the first fragment's input is gone, from the copy the decoder made at its end.
#[test]
fn a_name_ending_a_fragment_outlives_its_input() {
    let mut hbb = HpackBlockBuilder::default();
    hbb.append_literal_name_and_value(
        HpackEntryType::UnindexedLiteralHeader,
        false,
        b"name",
        false,
        b"value",
    );
    let block = hbb.buffer();
    // The entry type, the name's length and the name; then the value's length and the value.
    let cut = 1 + 1 + 4;
    let mut t = HpackDecoderTest::new(true);
    assert!(t.decoder.start_decoding_block(&mut t.listener));
    let first = block[..cut].to_vec();
    let mut db = DecodeBuffer::new(&first);
    assert!(t.decoder.decode_fragment(&mut db, &mut t.listener));
    drop(first);
    let mut db = DecodeBuffer::new(&block[cut..]);
    assert!(t.decoder.decode_fragment(&mut db, &mut t.listener));
    assert!(t.decoder.end_decoding_block(&mut t.listener));
    assert_eq!(t.listener.header_entries, [entry("name", "value")]);
}
