//! quiche/http2/hpack/decoder/hpack_whole_entry_buffer_test.cc at 0b2bc13f, case for case. quiche's StrictMock
//! listener is a recording listener whose whole call list is compared at each expectation, so an unexpected call
//! fails as it does under the mock. Each part is handed the input that holds it, here the test's own string. A
//! control shows the rows that expect no call after an error are armed: without the error the same call arrives.

use super::hpack_decoder_string_buffer::HpackDecoderStringBuffer;
use super::hpack_decoding_error::HpackDecodingError;
use super::hpack_entry_decoder_listener::HpackEntryDecoderListener;
use super::hpack_whole_entry_buffer::HpackWholeEntryBuffer;
use super::hpack_whole_entry_listener::HpackWholeEntryListener;
use crate::quiche::http2::hpack::http2_hpack_constants::HpackEntryType;

const MAX_STRING_SIZE: usize = 20;

/// A string buffer as quiche's matchers read it: its string and its buffered length.
#[derive(Debug, PartialEq)]
struct StringRead {
    str: Vec<u8>,
    buffered_length: usize,
}

impl StringRead {
    fn new(s: &[u8], buffered_length: usize) -> Self {
        Self {
            str: s.to_vec(),
            buffered_length,
        }
    }

    fn of(buffer: &HpackDecoderStringBuffer, input: &[u8]) -> Self {
        Self::new(buffer.str(input), buffer.buffered_length())
    }
}

#[derive(Debug, PartialEq)]
enum Call {
    IndexedHeader(usize),
    NameIndexAndLiteralValue(HpackEntryType, usize, StringRead),
    LiteralNameAndValue(HpackEntryType, StringRead, StringRead),
    DynamicTableSizeUpdate(usize),
    HpackDecodeError(HpackDecodingError),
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

impl HpackWholeEntryListener for RecordingListener {
    fn on_indexed_header(&mut self, index: usize) {
        self.calls.push(Call::IndexedHeader(index));
    }

    fn on_name_index_and_literal_value(
        &mut self,
        entry_type: HpackEntryType,
        name_index: usize,
        value_buffer: &mut HpackDecoderStringBuffer,
        input: &[u8],
    ) {
        self.calls.push(Call::NameIndexAndLiteralValue(
            entry_type,
            name_index,
            StringRead::of(value_buffer, input),
        ));
    }

    fn on_literal_name_and_value(
        &mut self,
        entry_type: HpackEntryType,
        name_buffer: &mut HpackDecoderStringBuffer,
        value_buffer: &mut HpackDecoderStringBuffer,
        input: &[u8],
    ) {
        self.calls.push(Call::LiteralNameAndValue(
            entry_type,
            StringRead::of(name_buffer, input),
            StringRead::of(value_buffer, input),
        ));
    }

    fn on_dynamic_table_size_update(&mut self, size: usize) {
        self.calls.push(Call::DynamicTableSizeUpdate(size));
    }

    fn on_hpack_decode_error(&mut self, error: HpackDecodingError) {
        self.calls.push(Call::HpackDecodeError(error));
    }
}

struct HpackWholeEntryBufferTest {
    listener: RecordingListener,
    entry_buffer: HpackWholeEntryBuffer,
}

impl HpackWholeEntryBufferTest {
    fn new() -> Self {
        Self {
            listener: RecordingListener::default(),
            entry_buffer: HpackWholeEntryBuffer::new(MAX_STRING_SIZE),
        }
    }

    /// The entry buffer as the block decoder sees it, reporting to the test's listener; `input` holds the data
    /// of the call made on it.
    fn on<'b>(&'b mut self, input: &'b [u8]) -> impl HpackEntryDecoderListener + 'b {
        self.entry_buffer.with_listener(&mut self.listener, input)
    }
}

// OnIndexedHeader is an immediate pass through.
#[test]
fn on_indexed_header() {
    let mut t = HpackWholeEntryBufferTest::new();
    for index in [17, 62, 62, 128] {
        t.on(b"").on_indexed_header(index);
        assert_eq!(t.listener.take(), [Call::IndexedHeader(index)]);
    }
    let mut listener2 = RecordingListener::default();
    t.entry_buffer
        .with_listener(&mut listener2, b"")
        .on_indexed_header(100);
    assert_eq!(listener2.take(), [Call::IndexedHeader(100)]);
    assert_eq!(t.listener.take(), []);
}

// OnDynamicTableSizeUpdate is an immediate pass through.
#[test]
fn on_dynamic_table_size_update() {
    let mut t = HpackWholeEntryBufferTest::new();
    for size in [4096, 0, 1024, 1024] {
        t.on(b"").on_dynamic_table_size_update(size);
        assert_eq!(t.listener.take(), [Call::DynamicTableSizeUpdate(size)]);
    }
    let mut listener2 = RecordingListener::default();
    t.entry_buffer
        .with_listener(&mut listener2, b"")
        .on_dynamic_table_size_update(0);
    assert_eq!(listener2.take(), [Call::DynamicTableSizeUpdate(0)]);
    assert_eq!(t.listener.take(), []);
}

#[test]
fn on_name_index_and_literal_value() {
    let mut t = HpackWholeEntryBufferTest::new();
    let data: &[u8] = b"some data.";
    t.on(b"")
        .on_start_literal_header(HpackEntryType::NeverIndexedLiteralHeader, 123);
    t.on(data).on_value_start(false, 10);
    t.on(data).on_value_data(data);

    // Force the value to be buffered.
    t.entry_buffer.buffer_strings_if_unbuffered(data);
    assert_eq!(t.listener.take(), []);

    t.on(data).on_value_end();
    assert_eq!(
        t.listener.take(),
        [Call::NameIndexAndLiteralValue(
            HpackEntryType::NeverIndexedLiteralHeader,
            123,
            StringRead::new(b"some data.", 10)
        )]
    );
}

#[test]
fn on_literal_name_and_value() {
    let mut t = HpackWholeEntryBufferTest::new();
    t.on(b"")
        .on_start_literal_header(HpackEntryType::IndexedLiteralHeader, 0);
    // Force the name to be buffered by delivering it in two pieces.
    t.on(b"").on_name_start(false, 9);
    t.on(b"some-").on_name_data(b"some-");
    t.on(b"name").on_name_data(b"name");
    t.on(b"").on_name_end();
    let value: &[u8] = b"Header Value";
    t.on(value).on_value_start(false, 12);
    t.on(value).on_value_data(value);
    assert_eq!(t.listener.take(), []);

    t.on(value).on_value_end();
    assert_eq!(
        t.listener.take(),
        [Call::LiteralNameAndValue(
            HpackEntryType::IndexedLiteralHeader,
            StringRead::new(b"some-name", 9),
            StringRead::new(b"Header Value", 0)
        )]
    );
}

// Verify that a name longer than the allowed size generates an error.
#[test]
fn name_too_long() {
    let mut t = HpackWholeEntryBufferTest::new();
    t.on(b"")
        .on_start_literal_header(HpackEntryType::IndexedLiteralHeader, 0);
    t.on(b"").on_name_start(false, MAX_STRING_SIZE + 1);
    assert_eq!(
        t.listener.take(),
        [Call::HpackDecodeError(HpackDecodingError::NameTooLong)]
    );
}

// Verify that a value longer than the allowed size generates an error.
#[test]
fn value_too_long() {
    let mut t = HpackWholeEntryBufferTest::new();
    t.on(b"")
        .on_start_literal_header(HpackEntryType::IndexedLiteralHeader, 0);
    t.on(b"path").on_name_start(false, 4);
    t.on(b"path").on_name_data(b"path");
    t.on(b"path").on_name_end();
    t.on(b"").on_value_start(false, MAX_STRING_SIZE + 1);
    assert_eq!(
        t.listener.take(),
        [Call::HpackDecodeError(HpackDecodingError::ValueTooLong)]
    );
}

// Regression test for b/162141899.
#[test]
fn value_too_long_without_name() {
    let mut t = HpackWholeEntryBufferTest::new();
    t.on(b"")
        .on_start_literal_header(HpackEntryType::IndexedLiteralHeader, 1);
    t.on(b"").on_value_start(false, MAX_STRING_SIZE + 1);
    assert_eq!(
        t.listener.take(),
        [Call::HpackDecodeError(HpackDecodingError::ValueTooLong)]
    );
}

// Verify that a Huffman encoded name with an explicit EOS generates an error
// for an explicit EOS.
#[test]
fn name_huffman_error() {
    let mut t = HpackWholeEntryBufferTest::new();
    let data: &[u8] = b"\xff\xff\xff";
    t.on(b"")
        .on_start_literal_header(HpackEntryType::UnindexedLiteralHeader, 0);
    t.on(data).on_name_start(true, 4);
    t.on(data).on_name_data(data);
    assert_eq!(t.listener.take(), []);

    t.on(data).on_name_data(&data[..1]);
    assert_eq!(
        t.listener.take(),
        [Call::HpackDecodeError(HpackDecodingError::NameHuffmanError)]
    );

    // After an error is reported, the listener is not called again.
    t.on(b"").on_dynamic_table_size_update(8096);
    assert_eq!(t.listener.take(), []);
}

// Verify that a Huffman encoded value that isn't properly terminated with
// a partial EOS symbol generates an error.
#[test]
fn value_huffman_error() {
    let mut t = HpackWholeEntryBufferTest::new();
    let data: &[u8] = b"\x00\x00\x00";
    t.on(b"")
        .on_start_literal_header(HpackEntryType::NeverIndexedLiteralHeader, 61);
    t.on(data).on_value_start(true, 3);
    t.on(data).on_value_data(data);
    assert_eq!(t.listener.take(), []);

    t.on(data).on_value_end();
    assert_eq!(
        t.listener.take(),
        [Call::HpackDecodeError(
            HpackDecodingError::ValueHuffmanError
        )]
    );

    // After an error is reported, the listener is not called again.
    t.on(b"").on_indexed_header(17);
    assert_eq!(t.listener.take(), []);
}

/// Control for the two rows above that expect no call after an error: the same steps with a properly encoded
/// Huffman name (RFC 7541 §C.4.3's "custom-key") report the entry, and the calls after it reach the listener.
#[test]
fn calls_after_a_valid_entry_reach_the_listener() {
    let mut t = HpackWholeEntryBufferTest::new();
    let name: &[u8] = b"\x25\xa8\x49\xe9\x5b\xa9\x7d\x7f";
    t.on(b"")
        .on_start_literal_header(HpackEntryType::UnindexedLiteralHeader, 0);
    t.on(name).on_name_start(true, name.len());
    t.on(name).on_name_data(&name[..3]);
    t.on(name).on_name_data(&name[3..]);
    t.on(name).on_name_end();
    t.on(b"").on_value_start(false, 0);
    t.on(b"").on_value_end();
    t.on(b"").on_dynamic_table_size_update(8096);
    t.on(b"").on_indexed_header(17);
    assert_eq!(
        t.listener.take(),
        [
            Call::LiteralNameAndValue(
                HpackEntryType::UnindexedLiteralHeader,
                StringRead::new(b"custom-key", 10),
                StringRead::new(b"", 0)
            ),
            Call::DynamicTableSizeUpdate(8096),
            Call::IndexedHeader(17),
        ]
    );
}
