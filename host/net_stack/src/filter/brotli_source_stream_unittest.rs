//! Chromium net/filter/brotli_source_stream_unittest.cc at 159.0.8154.112, case for case, over the files of its
//! net/data/filter_unittests that the compression crate carries.

use std::cell::Cell;
use std::rc::Rc;

use super::brotli_source_stream::{
    create_brotli_source_stream, create_brotli_source_stream_with_dictionary,
};
use super::mock_source_stream::{MockSourceStream, Mode};
use super::source_stream::SourceStream;
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::net_errors::{ERR_CONTENT_DECODING_FAILED, ERR_IO_PENDING, NetError, OK};

const DEFAULT_BUFFER_SIZE: usize = 4096;
const SMALL_BUFFER_SIZE: usize = 128;

const SOURCE_DATA: &[u8] =
    include_bytes!("../../../compression/src/brotli/filter_unittests/google.txt");
const ENCODED: &[u8] = include_bytes!("../../../compression/src/brotli/filter_unittests/google.br");
const ENCODED_WITH_DICTIONARY: &[u8] =
    include_bytes!("../../../compression/src/brotli/filter_unittests/google.sbr");
const DICTIONARY: &[u8] =
    include_bytes!("../../../compression/src/brotli/filter_unittests/test.dict");

/// TestCompletionCallback: the result its callback was run with, not yet taken.
#[derive(Clone, Default)]
struct TestCompletionCallback(Rc<Cell<Option<NetError>>>);

impl TestCompletionCallback {
    fn callback(&self) -> CompletionOnceCallback {
        let result = self.0.clone();
        Box::new(move |rv| {
            assert_eq!(result.replace(Some(rv)), None, "the callback runs once");
        })
    }

    fn wait_for_result(&self) -> NetError {
        self.0.take().expect("the callback ran")
    }
}

/// BrotliSourceStreamTest's fixture: a brotli stream over a mock source, and its output buffer.
struct Fixture {
    source: Rc<MockSourceStream>,
    brotli_stream: Rc<dyn SourceStream>,
    out_buffer: IoBuffer,
}

impl Fixture {
    fn new() -> Self {
        assert!(SOURCE_DATA.len() <= DEFAULT_BUFFER_SIZE);
        assert!(ENCODED.len() <= DEFAULT_BUFFER_SIZE);
        let source = Rc::new(MockSourceStream::new());
        let brotli_stream = create_brotli_source_stream(source.clone());
        Self {
            source,
            brotli_stream,
            out_buffer: IoBuffer::new(DEFAULT_BUFFER_SIZE),
        }
    }

    fn read_stream(&self, callback: CompletionOnceCallback) -> NetError {
        self.brotli_stream
            .read(&self.out_buffer, self.out_buffer.size(), callback)
    }

    fn out(&self, n: NetError) -> Vec<u8> {
        self.out_buffer.span()[..usize::try_from(n).expect("a count")].to_vec()
    }

    /// Reads to the end, each read's count at most `most`, through `complete` when one is pending.
    fn read_all(&self, most: usize, complete: bool) -> Vec<u8> {
        let mut decoded = Vec::new();
        loop {
            let callback = TestCompletionCallback::default();
            let mut bytes_read = self.read_stream(callback.callback());
            if complete && bytes_read == ERR_IO_PENDING {
                self.source.complete_next_read();
                bytes_read = callback.wait_for_result();
            }
            assert!(bytes_read >= OK, "a read answered {bytes_read}");
            assert!(bytes_read as usize <= most);
            if bytes_read == OK {
                return decoded;
            }
            decoded.extend(self.out(bytes_read));
        }
    }
}

/// DecodeBrotliOneBlockSync.
#[test]
fn decode_brotli_one_block_sync() {
    let f = Fixture::new();
    f.source.add_read_result(ENCODED, OK, Mode::Sync);
    let callback = TestCompletionCallback::default();
    let bytes_read = f.read_stream(callback.callback());
    assert_eq!(bytes_read as usize, SOURCE_DATA.len());
    assert_eq!(f.out(bytes_read), SOURCE_DATA);
    assert_eq!(f.brotli_stream.description(), "BROTLI");
}

/// IgnoreExtraData (crbug.com/659311): the decoder consumes the first of six bytes and answers 0.
#[test]
fn ignore_extra_data() {
    let f = Fixture::new();
    f.source
        .add_read_result(&[0x1A, 0xDF, 0x6E, 0x74, 0x74, 0x68], OK, Mode::Sync);
    f.source.add_read_result(&[], OK, Mode::Sync);
    let callback = TestCompletionCallback::default();
    assert_eq!(f.read_stream(callback.callback()), 0);
    assert_eq!(f.brotli_stream.description(), "BROTLI");
}

/// IgnoreExtraDataInOneRead: bytes after the stream in its last read are ignored.
#[test]
fn ignore_extra_data_in_one_read() {
    let f = Fixture::new();
    let mut response_with_extra_data = ENCODED.to_vec();
    response_with_extra_data.extend([b'x'; 1000]);
    f.source
        .add_read_result(&response_with_extra_data, OK, Mode::Sync);
    f.source.add_read_result(&[], OK, Mode::Sync);
    assert_eq!(f.read_all(DEFAULT_BUFFER_SIZE, false), SOURCE_DATA);
    assert_eq!(f.brotli_stream.description(), "BROTLI");
}

/// IgnoreExtraDataInDifferentRead: a read after the stream is ignored.
#[test]
fn ignore_extra_data_in_different_read() {
    let f = Fixture::new();
    f.source.add_read_result(ENCODED, OK, Mode::Sync);
    f.source.add_read_result(&[b'x'; 1000], OK, Mode::Sync);
    f.source.add_read_result(&[], OK, Mode::Sync);
    assert_eq!(f.read_all(DEFAULT_BUFFER_SIZE, false), SOURCE_DATA);
    assert_eq!(f.brotli_stream.description(), "BROTLI");
}

/// DecodeBrotliTwoBlockSync: the stream over two reads is decoded in one Read.
#[test]
fn decode_brotli_two_block_sync() {
    let f = Fixture::new();
    f.source.add_read_result(&ENCODED[..10], OK, Mode::Sync);
    f.source.add_read_result(&ENCODED[10..], OK, Mode::Sync);
    let callback = TestCompletionCallback::default();
    let bytes_read = f.read_stream(callback.callback());
    assert_eq!(bytes_read as usize, SOURCE_DATA.len());
    assert_eq!(f.out(bytes_read), SOURCE_DATA);
    assert_eq!(f.brotli_stream.description(), "BROTLI");
}

/// DecodeBrotliOneBlockAsync.
#[test]
fn decode_brotli_one_block_async() {
    let f = Fixture::new();
    f.source.add_read_result(ENCODED, OK, Mode::Async);
    let callback = TestCompletionCallback::default();
    assert_eq!(f.read_stream(callback.callback()), ERR_IO_PENDING);
    f.source.complete_next_read();
    let rv = callback.wait_for_result();
    assert_eq!(rv as usize, SOURCE_DATA.len());
    assert_eq!(f.out(rv), SOURCE_DATA);
    assert_eq!(f.brotli_stream.description(), "BROTLI");
}

/// DecodeWithSmallBufferSync: an output buffer too small for the data, read repeatedly.
#[test]
fn decode_with_small_buffer_sync() {
    let mut f = Fixture::new();
    f.source.add_read_result(ENCODED, OK, Mode::Sync);
    f.source.add_read_result(&[], OK, Mode::Sync);
    f.out_buffer = IoBuffer::new(SMALL_BUFFER_SIZE);
    assert_eq!(f.read_all(SMALL_BUFFER_SIZE, false), SOURCE_DATA);
    assert_eq!(f.brotli_stream.description(), "BROTLI");
}

/// DecodeWithSmallBufferAsync.
#[test]
fn decode_with_small_buffer_async() {
    let mut f = Fixture::new();
    f.source.add_read_result(ENCODED, OK, Mode::Async);
    f.source.add_read_result(&[], OK, Mode::Async);
    f.out_buffer = IoBuffer::new(SMALL_BUFFER_SIZE);
    assert_eq!(f.read_all(SMALL_BUFFER_SIZE, true), SOURCE_DATA);
    assert_eq!(f.brotli_stream.description(), "BROTLI");
}

/// DecodeWithOneByteBuffer: the decoder sometimes consumes input without output, which the stream handles.
#[test]
fn decode_with_one_byte_buffer() {
    let mut f = Fixture::new();
    f.source.add_read_result(ENCODED, OK, Mode::Sync);
    f.source.add_read_result(&[], OK, Mode::Sync);
    f.out_buffer = IoBuffer::new(1);
    assert_eq!(f.read_all(1, false), SOURCE_DATA);
    assert_eq!(f.brotli_stream.description(), "BROTLI");
}

/// Reads until a read answers no bytes; its answer, never pending.
fn read_until_error(f: &Fixture) -> NetError {
    loop {
        let callback = TestCompletionCallback::default();
        let error = f.read_stream(callback.callback());
        assert_ne!(error, ERR_IO_PENDING);
        if error <= 0 {
            return error;
        }
    }
}

/// DecodeCorruptedData: a flipped byte fails decoding, and the next Read fails the same way.
#[test]
fn decode_corrupted_data() {
    let f = Fixture::new();
    let mut corrupt_data = ENCODED.to_vec();
    let pos = corrupt_data.len() / 2;
    // C++'s `!c` on a char: 0 for a non-zero byte, 1 for zero.
    corrupt_data[pos] = u8::from(corrupt_data[pos] == 0);
    f.source.add_read_result(&corrupt_data, OK, Mode::Sync);
    assert_eq!(read_until_error(&f), ERR_CONTENT_DECODING_FAILED);
    let callback = TestCompletionCallback::default();
    assert_eq!(
        f.read_stream(callback.callback()),
        ERR_CONTENT_DECODING_FAILED
    );
    assert_eq!(f.brotli_stream.description(), "BROTLI");
}

/// DecodeMissingData: a removed byte fails decoding.
#[test]
fn decode_missing_data() {
    let f = Fixture::new();
    let mut corrupt_data = ENCODED.to_vec();
    let pos = corrupt_data.len() / 2;
    corrupt_data.remove(pos);
    f.source.add_read_result(&corrupt_data, OK, Mode::Sync);
    assert_eq!(read_until_error(&f), ERR_CONTENT_DECODING_FAILED);
    assert_eq!(f.brotli_stream.description(), "BROTLI");
}

/// DecodeEmptyData: WBITS 16, ISLAST 1, ISLASTEMPTY 1 decodes to nothing.
#[test]
fn decode_empty_data() {
    let f = Fixture::new();
    f.source.add_read_result(&[6], OK, Mode::Sync);
    f.source.add_read_result(&[], OK, Mode::Sync);
    let callback = TestCompletionCallback::default();
    assert_eq!(f.read_stream(callback.callback()), OK);
    assert_eq!(f.brotli_stream.description(), "BROTLI");
}

/// WithDictionary: a stream compressed against a raw dictionary.
#[test]
fn with_dictionary() {
    let f = Fixture::new();
    let source = Rc::new(MockSourceStream::new());
    source.add_read_result(ENCODED_WITH_DICTIONARY, OK, Mode::Sync);
    let brotli_stream = create_brotli_source_stream_with_dictionary(source, Rc::from(DICTIONARY));
    let callback = TestCompletionCallback::default();
    let bytes_read = brotli_stream.read(&f.out_buffer, DEFAULT_BUFFER_SIZE, callback.callback());
    assert_eq!(bytes_read as usize, SOURCE_DATA.len());
    assert_eq!(f.out(bytes_read), SOURCE_DATA);
    assert_eq!(brotli_stream.description(), "BROTLI");
}
