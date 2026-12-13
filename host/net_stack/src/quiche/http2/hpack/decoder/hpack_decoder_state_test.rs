//! quiche/http2/hpack/decoder/hpack_decoder_state_test.cc at 0b2bc13f, case for case. quiche's StrictMock listener
//! is a recording listener whose whole call list is compared where quiche verifies and clears its expectations,
//! and once more at the end of each case. The test's strings are written into one input of fixed capacity, which
//! stands for the decode call's input and is handed with each string and each read. A control shows that the
//! rows expecting no call after an error are armed: without the error the same calls are reported.

use super::hpack_decoder_listener::HpackDecoderListener;
use super::hpack_decoder_state::{HpackDecoderState, HpackDecoderStateListener};
use super::hpack_decoder_string_buffer::HpackDecoderStringBuffer;
use super::hpack_decoder_tables::HpackDecoderTables;
use super::hpack_decoding_error::HpackDecodingError;
use super::hpack_whole_entry_listener::HpackWholeEntryListener;
use crate::quiche::http2::core::http2_constants::Http2SettingsInfo;
use crate::quiche::http2::hpack::hpack_entry::HpackEntry;
use crate::quiche::http2::hpack::http2_hpack_constants::{
    FIRST_DYNAMIC_TABLE_INDEX, HpackEntryType,
};
use crate::quiche::http2::test_tools::verify_macros::{
    AssertionResult, expect_success, http2_verify_eq, http2_verify_success, http2_verify_true,
};

#[derive(Debug, PartialEq)]
enum Call {
    HeaderListStart,
    Header(Vec<u8>, Vec<u8>),
    HeaderListEnd,
    HeaderErrorDetected(String),
}

fn header(name: &str, value: &str) -> Call {
    Call::Header(name.as_bytes().to_vec(), value.as_bytes().to_vec())
}

fn error_detected(message: &str) -> Call {
    Call::HeaderErrorDetected(message.to_string())
}

#[derive(Default)]
struct RecordingListener {
    calls: Vec<Call>,
}

impl RecordingListener {
    fn take(&mut self) -> Vec<Call> {
        std::mem::take(&mut self.calls)
    }
}

impl HpackDecoderListener for RecordingListener {
    fn on_header_list_start(&mut self) {
        self.calls.push(Call::HeaderListStart);
    }

    fn on_header(&mut self, name: &[u8], value: &[u8]) {
        self.calls.push(Call::Header(name.to_vec(), value.to_vec()));
    }

    fn on_header_list_end(&mut self) {
        self.calls.push(Call::HeaderListEnd);
    }

    fn on_header_error_detected(&mut self, error_message: &str) {
        self.calls.push(error_detected(error_message));
    }
}

#[derive(Clone, Copy, PartialEq)]
enum StringBacking {
    Unbuffered,
    Buffered,
}
use StringBacking::{Buffered, Unbuffered};

const INPUT_CAPACITY: usize = 4096;

struct HpackDecoderStateTest {
    listener: RecordingListener,
    decoder_state: HpackDecoderState,
    name_buffer: HpackDecoderStringBuffer,
    value_buffer: HpackDecoderStringBuffer,
    /// Every string the case sets, at a fixed address.
    input: Vec<u8>,
}

impl HpackDecoderStateTest {
    fn new() -> Self {
        Self {
            listener: RecordingListener::default(),
            decoder_state: HpackDecoderState::default(),
            name_buffer: HpackDecoderStringBuffer::default(),
            value_buffer: HpackDecoderStringBuffer::default(),
            input: Vec::with_capacity(INPUT_CAPACITY),
        }
    }

    fn state(&mut self) -> HpackDecoderStateListener<'_> {
        self.decoder_state.with_listener(&mut self.listener)
    }

    fn get_decoder_tables(&mut self) -> &mut HpackDecoderTables {
        self.decoder_state.decoder_tables_mut_for_test()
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

    /// Delivers `s` whole to the name or value buffer, from the input.
    fn set_string_buffer(&mut self, s: &str, backing: StringBacking, name: bool) {
        assert!(self.input.len() + s.len() <= INPUT_CAPACITY);
        let start = self.input.len();
        self.input.extend_from_slice(s.as_bytes());
        let input = &self.input[..];
        let string_buffer = if name {
            &mut self.name_buffer
        } else {
            &mut self.value_buffer
        };
        string_buffer.on_start(false, s.len());
        assert!(string_buffer.on_data(&input[start..], input));
        assert!(string_buffer.on_end());
        if backing == Buffered {
            string_buffer.buffer_string_if_unbuffered(input);
        }
    }

    fn set_name(&mut self, s: &str, backing: StringBacking) {
        self.set_string_buffer(s, backing, true);
    }

    fn set_value(&mut self, s: &str, backing: StringBacking) {
        self.set_string_buffer(s, backing, false);
    }

    fn on_name_index_and_literal_value(&mut self, entry_type: HpackEntryType, name_index: usize) {
        self.decoder_state
            .with_listener(&mut self.listener)
            .on_name_index_and_literal_value(
                entry_type,
                name_index,
                &mut self.value_buffer,
                &self.input,
            );
    }

    fn on_literal_name_and_value(&mut self, entry_type: HpackEntryType) {
        self.decoder_state
            .with_listener(&mut self.listener)
            .on_literal_name_and_value(
                entry_type,
                &mut self.name_buffer,
                &mut self.value_buffer,
                &self.input,
            );
    }

    fn send_start_and_verify_callback(&mut self) {
        self.decoder_state.on_header_block_start(&mut self.listener);
        assert_eq!(self.listener.take(), [Call::HeaderListStart]);
    }

    fn send_size_update(&mut self, size: usize) {
        self.state().on_dynamic_table_size_update(size);
        assert_eq!(self.listener.take(), []);
    }

    fn send_index_and_verify_callback(
        &mut self,
        index: usize,
        _expected_type: HpackEntryType,
        expected_name: &str,
        expected_value: &str,
    ) {
        self.state().on_indexed_header(index);
        assert_eq!(
            self.listener.take(),
            [header(expected_name, expected_value)]
        );
    }

    fn send_value_and_verify_callback(
        &mut self,
        name_index: usize,
        entry_type: HpackEntryType,
        name: &str,
        value: &str,
        value_backing: StringBacking,
    ) {
        self.set_value(value, value_backing);
        self.on_name_index_and_literal_value(entry_type, name_index);
        assert_eq!(self.listener.take(), [header(name, value)]);
    }

    fn send_name_and_value_and_verify_callback(
        &mut self,
        entry_type: HpackEntryType,
        name: &str,
        name_backing: StringBacking,
        value: &str,
        value_backing: StringBacking,
    ) {
        self.set_name(name, name_backing);
        self.set_value(value, value_backing);
        self.on_literal_name_and_value(entry_type);
        assert_eq!(self.listener.take(), [header(name, value)]);
    }

    fn send_end_and_verify_callback(&mut self) {
        self.decoder_state.on_header_block_end(&mut self.listener);
        assert_eq!(self.listener.take(), [Call::HeaderListEnd]);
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

    /// The end of a case: no call the case did not expect.
    fn finish(mut self) {
        assert_eq!(self.listener.take(), []);
    }
}

// Test based on RFC 7541, section C.3: Request Examples without Huffman Coding.
// This section shows several consecutive header lists, corresponding to HTTP
// requests, on the same connection.
#[test]
fn c3_request_examples() {
    let mut t = HpackDecoderStateTest::new();
    // C.3.1 First Request
    //
    // Header list to encode:
    //
    //   :method: GET
    //   :scheme: http
    //   :path: /
    //   :authority: www.example.com

    t.send_start_and_verify_callback();
    t.send_index_and_verify_callback(2, HpackEntryType::IndexedHeader, ":method", "GET");
    t.send_index_and_verify_callback(6, HpackEntryType::IndexedHeader, ":scheme", "http");
    t.send_index_and_verify_callback(4, HpackEntryType::IndexedHeader, ":path", "/");
    t.send_value_and_verify_callback(
        1,
        HpackEntryType::IndexedLiteralHeader,
        ":authority",
        "www.example.com",
        Unbuffered,
    );
    t.send_end_and_verify_callback();

    // Dynamic Table (after decoding):
    //
    //   [  1] (s =  57) :authority: www.example.com
    //         Table size:  57

    expect_success(t.verify_dynamic_table_contents(&[(":authority", "www.example.com")]));
    assert_eq!(57, t.current_header_table_size());

    // C.3.2 Second Request
    //
    // Header list to encode:
    //
    //   :method: GET
    //   :scheme: http
    //   :path: /
    //   :authority: www.example.com
    //   cache-control: no-cache

    t.send_start_and_verify_callback();
    t.send_index_and_verify_callback(2, HpackEntryType::IndexedHeader, ":method", "GET");
    t.send_index_and_verify_callback(6, HpackEntryType::IndexedHeader, ":scheme", "http");
    t.send_index_and_verify_callback(4, HpackEntryType::IndexedHeader, ":path", "/");
    t.send_index_and_verify_callback(
        62,
        HpackEntryType::IndexedHeader,
        ":authority",
        "www.example.com",
    );
    t.send_value_and_verify_callback(
        24,
        HpackEntryType::IndexedLiteralHeader,
        "cache-control",
        "no-cache",
        Unbuffered,
    );
    t.send_end_and_verify_callback();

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

    // C.3.3 Third Request
    //
    // Header list to encode:
    //
    //   :method: GET
    //   :scheme: https
    //   :path: /index.html
    //   :authority: www.example.com
    //   custom-key: custom-value

    t.send_start_and_verify_callback();
    t.send_index_and_verify_callback(2, HpackEntryType::IndexedHeader, ":method", "GET");
    t.send_index_and_verify_callback(7, HpackEntryType::IndexedHeader, ":scheme", "https");
    t.send_index_and_verify_callback(5, HpackEntryType::IndexedHeader, ":path", "/index.html");
    t.send_index_and_verify_callback(
        63,
        HpackEntryType::IndexedHeader,
        ":authority",
        "www.example.com",
    );
    t.send_name_and_value_and_verify_callback(
        HpackEntryType::IndexedLiteralHeader,
        "custom-key",
        Unbuffered,
        "custom-value",
        Unbuffered,
    );
    t.send_end_and_verify_callback();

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
    t.finish();
}

// Test based on RFC 7541, section C.5: Response Examples without Huffman
// Coding. This section shows several consecutive header lists, corresponding
// to HTTP responses, on the same connection. The HTTP/2 setting parameter
// SETTINGS_HEADER_TABLE_SIZE is set to the value of 256 octets, causing
// some evictions to occur.
#[test]
fn c5_response_examples() {
    let mut t = HpackDecoderStateTest::new();
    t.set_header_table_size_limit(256);

    // C.5.1 First Response
    //
    // Header list to encode:
    //
    //   :status: 302
    //   cache-control: private
    //   date: Mon, 21 Oct 2013 20:13:21 GMT
    //   location: https://www.example.com

    t.send_start_and_verify_callback();
    t.send_value_and_verify_callback(
        8,
        HpackEntryType::IndexedLiteralHeader,
        ":status",
        "302",
        Buffered,
    );
    t.send_value_and_verify_callback(
        24,
        HpackEntryType::IndexedLiteralHeader,
        "cache-control",
        "private",
        Unbuffered,
    );
    t.send_value_and_verify_callback(
        33,
        HpackEntryType::IndexedLiteralHeader,
        "date",
        "Mon, 21 Oct 2013 20:13:21 GMT",
        Unbuffered,
    );
    t.send_value_and_verify_callback(
        46,
        HpackEntryType::IndexedLiteralHeader,
        "location",
        "https://www.example.com",
        Unbuffered,
    );
    t.send_end_and_verify_callback();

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

    t.send_start_and_verify_callback();
    t.send_value_and_verify_callback(
        8,
        HpackEntryType::IndexedLiteralHeader,
        ":status",
        "307",
        Buffered,
    );
    t.send_index_and_verify_callback(
        65,
        HpackEntryType::IndexedHeader,
        "cache-control",
        "private",
    );
    t.send_index_and_verify_callback(
        64,
        HpackEntryType::IndexedHeader,
        "date",
        "Mon, 21 Oct 2013 20:13:21 GMT",
    );
    t.send_index_and_verify_callback(
        63,
        HpackEntryType::IndexedHeader,
        "location",
        "https://www.example.com",
    );
    t.send_end_and_verify_callback();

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

    t.send_start_and_verify_callback();
    t.send_index_and_verify_callback(8, HpackEntryType::IndexedHeader, ":status", "200");
    t.send_index_and_verify_callback(
        65,
        HpackEntryType::IndexedHeader,
        "cache-control",
        "private",
    );
    t.send_value_and_verify_callback(
        33,
        HpackEntryType::IndexedLiteralHeader,
        "date",
        "Mon, 21 Oct 2013 20:13:22 GMT",
        Buffered,
    );
    t.send_index_and_verify_callback(
        64,
        HpackEntryType::IndexedHeader,
        "location",
        "https://www.example.com",
    );
    t.send_value_and_verify_callback(
        26,
        HpackEntryType::IndexedLiteralHeader,
        "content-encoding",
        "gzip",
        Unbuffered,
    );
    t.send_value_and_verify_callback(
        55,
        HpackEntryType::IndexedLiteralHeader,
        "set-cookie",
        "foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU; max-age=3600; version=1",
        Buffered,
    );
    t.send_end_and_verify_callback();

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
    t.finish();
}

// Confirm that the table size can be changed, but at most twice.
#[test]
fn optional_table_size_changes() {
    let mut t = HpackDecoderStateTest::new();
    t.send_start_and_verify_callback();
    assert_eq!(
        Http2SettingsInfo::default_header_table_size() as usize,
        t.header_table_size_limit()
    );
    t.send_size_update(1024);
    assert_eq!(1024, t.header_table_size_limit());
    t.send_size_update(0);
    assert_eq!(0, t.header_table_size_limit());

    // Three updates aren't allowed.
    t.state().on_dynamic_table_size_update(0);
    assert_eq!(
        t.listener.take(),
        [error_detected("Dynamic table size update not allowed")]
    );
    t.finish();
}

// Confirm that required size updates are indeed required before headers.
#[test]
fn required_table_size_change_before_header() {
    let mut t = HpackDecoderStateTest::new();
    assert_eq!(
        4096,
        t.decoder_state.get_current_header_table_size_setting()
    );
    t.decoder_state.apply_header_table_size_setting(1024);
    t.decoder_state.apply_header_table_size_setting(2048);
    assert_eq!(
        2048,
        t.decoder_state.get_current_header_table_size_setting()
    );

    // First provide the required update, and an allowed second update.
    t.send_start_and_verify_callback();
    assert_eq!(
        Http2SettingsInfo::default_header_table_size() as usize,
        t.header_table_size_limit()
    );
    t.send_size_update(1024);
    assert_eq!(1024, t.header_table_size_limit());
    t.send_size_update(1500);
    assert_eq!(1500, t.header_table_size_limit());
    t.send_end_and_verify_callback();

    // Another HPACK block, but this time missing the required size update.
    t.decoder_state.apply_header_table_size_setting(1024);
    assert_eq!(
        1024,
        t.decoder_state.get_current_header_table_size_setting()
    );
    t.send_start_and_verify_callback();
    t.state().on_indexed_header(1);
    assert_eq!(
        t.listener.take(),
        [error_detected("Missing dynamic table size update")]
    );

    // Further decoded entries are ignored.
    t.state().on_indexed_header(1);
    t.state().on_dynamic_table_size_update(1);
    t.set_value("value", Unbuffered);
    t.on_name_index_and_literal_value(HpackEntryType::IndexedLiteralHeader, 4);
    t.set_name("name", Unbuffered);
    t.on_literal_name_and_value(HpackEntryType::IndexedLiteralHeader);
    t.decoder_state.on_header_block_end(&mut t.listener);
    t.state()
        .on_hpack_decode_error(HpackDecodingError::IndexVarintError);
    t.finish();
}

// Confirm that required size updates are validated.
#[test]
fn invalid_required_size_update() {
    let mut t = HpackDecoderStateTest::new();
    // Require a size update, but provide one that isn't small enough.
    t.decoder_state.apply_header_table_size_setting(1024);
    t.send_start_and_verify_callback();
    assert_eq!(
        Http2SettingsInfo::default_header_table_size() as usize,
        t.header_table_size_limit()
    );
    t.state().on_dynamic_table_size_update(2048);
    assert_eq!(
        t.listener.take(),
        [error_detected(
            "Initial dynamic table size update is above low water mark"
        )]
    );
    t.finish();
}

// Confirm that required size updates are indeed required before the end.
#[test]
fn required_table_size_change_before_end() {
    let mut t = HpackDecoderStateTest::new();
    t.decoder_state.apply_header_table_size_setting(1024);
    t.send_start_and_verify_callback();
    t.decoder_state.on_header_block_end(&mut t.listener);
    assert_eq!(
        t.listener.take(),
        [error_detected("Missing dynamic table size update")]
    );
    t.finish();
}

// Confirm that optional size updates are validated.
#[test]
fn invalid_optional_size_update() {
    let mut t = HpackDecoderStateTest::new();
    // Require a size update, but provide one that isn't small enough.
    t.send_start_and_verify_callback();
    assert_eq!(
        Http2SettingsInfo::default_header_table_size() as usize,
        t.header_table_size_limit()
    );
    t.state()
        .on_dynamic_table_size_update(Http2SettingsInfo::default_header_table_size() as usize + 1);
    assert_eq!(
        t.listener.take(),
        [error_detected(
            "Dynamic table size update is above acknowledged setting"
        )]
    );
    t.finish();
}

#[test]
fn invalid_static_index() {
    let mut t = HpackDecoderStateTest::new();
    t.send_start_and_verify_callback();
    t.state().on_indexed_header(0);
    assert_eq!(
        t.listener.take(),
        [error_detected(
            "Invalid index in indexed header field representation"
        )]
    );
    t.finish();
}

#[test]
fn invalid_dynamic_index() {
    let mut t = HpackDecoderStateTest::new();
    t.send_start_and_verify_callback();
    t.state().on_indexed_header(FIRST_DYNAMIC_TABLE_INDEX);
    assert_eq!(
        t.listener.take(),
        [error_detected(
            "Invalid index in indexed header field representation"
        )]
    );
    t.finish();
}

#[test]
fn invalid_name_index() {
    let mut t = HpackDecoderStateTest::new();
    t.send_start_and_verify_callback();
    t.set_value("value", Unbuffered);
    t.on_name_index_and_literal_value(
        HpackEntryType::IndexedLiteralHeader,
        FIRST_DYNAMIC_TABLE_INDEX,
    );
    assert_eq!(
        t.listener.take(),
        [error_detected(
            "Invalid index in literal header field with indexed name representation"
        )]
    );
    t.finish();
}

#[test]
fn errors_suppress_callbacks() {
    let mut t = HpackDecoderStateTest::new();
    t.send_start_and_verify_callback();
    t.state()
        .on_hpack_decode_error(HpackDecodingError::NameHuffmanError);
    assert_eq!(
        t.listener.take(),
        [error_detected("Name Huffman encoding error")]
    );

    // Further decoded entries are ignored.
    t.state().on_indexed_header(1);
    t.state().on_dynamic_table_size_update(1);
    t.set_value("value", Unbuffered);
    t.on_name_index_and_literal_value(HpackEntryType::IndexedLiteralHeader, 4);
    t.set_name("name", Unbuffered);
    t.on_literal_name_and_value(HpackEntryType::IndexedLiteralHeader);
    t.decoder_state.on_header_block_end(&mut t.listener);
    t.state()
        .on_hpack_decode_error(HpackDecodingError::IndexVarintError);
    t.finish();
}

/// Control for errors_suppress_callbacks: the same calls without the error are reported, the size update being
/// refused only because it follows a header field.
#[test]
fn calls_without_an_error_are_reported() {
    let mut t = HpackDecoderStateTest::new();
    t.send_start_and_verify_callback();
    t.state().on_indexed_header(1);
    t.set_value("value", Unbuffered);
    t.on_name_index_and_literal_value(HpackEntryType::IndexedLiteralHeader, 4);
    t.set_name("name", Unbuffered);
    t.set_value("value", Unbuffered);
    t.on_literal_name_and_value(HpackEntryType::IndexedLiteralHeader);
    t.decoder_state.on_header_block_end(&mut t.listener);
    assert_eq!(
        t.listener.take(),
        [
            header(":authority", ""),
            header(":path", "value"),
            header("name", "value"),
            Call::HeaderListEnd,
        ]
    );
    t.state().on_dynamic_table_size_update(1);
    assert_eq!(
        t.listener.take(),
        [error_detected("Dynamic table size update not allowed")]
    );
    t.finish();
}
