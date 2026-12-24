//! Chromium net/filter/zstd_source_stream_unittest.cc at 159.0.8154.112, case for case, over its
//! net/data/filter_unittests files: google.zst and google.szst in testdata/, and the google.txt and test.dict
//! brotli/'s copy of that directory carries (the same blobs). The histogram expectations are not ported, as
//! ZstdSourceStream keeps no histogram.

use std::cell::Cell;
use std::rc::Rc;

use super::mock_source_stream::{MockSourceStream, Mode};
use super::source_stream::SourceStream;
use super::zstd_source_stream::{
    create_zstd_source_stream, create_zstd_source_stream_with_dictionary,
};
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::net_errors::{
    ERR_CONTENT_DECODING_FAILED, ERR_IO_PENDING, ERR_ZSTD_WINDOW_SIZE_TOO_BIG, NetError, OK,
};

const DEFAULT_BUFFER_SIZE: usize = 4096;
const LARGE_BUFFER_SIZE: usize = 7168;

const SOURCE_DATA: &[u8] =
    include_bytes!("../../../compression/src/brotli/filter_unittests/google.txt");
const ENCODED: &[u8] = include_bytes!("testdata/google.zst");
const ENCODED_WITH_DICTIONARY: &[u8] = include_bytes!("testdata/google.szst");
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

/// ZstdSourceStreamTest's fixture: a zstd stream over a mock source that need not be read to its end.
struct Fixture {
    source: Rc<MockSourceStream>,
    zstd_stream: Rc<dyn SourceStream>,
    out_buffer: IoBuffer,
}

impl Fixture {
    fn new() -> Self {
        assert!(SOURCE_DATA.len() <= DEFAULT_BUFFER_SIZE);
        assert!(ENCODED.len() <= DEFAULT_BUFFER_SIZE);
        let source = Rc::new(MockSourceStream::new());
        source.set_expect_all_input_consumed(false);
        let zstd_stream = create_zstd_source_stream(source.clone());
        Self {
            source,
            zstd_stream,
            out_buffer: IoBuffer::new(DEFAULT_BUFFER_SIZE),
        }
    }

    fn read_stream(&self, callback: CompletionOnceCallback) -> NetError {
        self.zstd_stream
            .read(&self.out_buffer, self.out_buffer.size(), callback)
    }

    fn out(&self, n: NetError) -> Vec<u8> {
        self.out_buffer.span()[..usize::try_from(n).expect("a count")].to_vec()
    }

    /// ReadStreamUntilDone.
    fn read_stream_until_done(&self) -> Vec<u8> {
        read_until_done(&self.zstd_stream, &self.out_buffer)
    }
}

/// Reads `stream` into `out` until it answers 0 or an error.
fn read_until_done(stream: &Rc<dyn SourceStream>, out: &IoBuffer) -> Vec<u8> {
    let mut actual_output = Vec::new();
    loop {
        let callback = TestCompletionCallback::default();
        let bytes_read = stream.read(out, out.size(), callback.callback());
        if bytes_read <= OK {
            return actual_output;
        }
        actual_output.extend_from_slice(&out.span()[..bytes_read as usize]);
    }
}

/// EmptyStream.
#[test]
fn empty_stream() {
    let f = Fixture::new();
    f.source.add_read_result(&[], OK, Mode::Sync);
    let callback = TestCompletionCallback::default();
    assert_eq!(f.read_stream(callback.callback()), OK);
    assert_eq!(f.zstd_stream.description(), "ZSTD");
}

/// DecodeZstdOneBlockSync.
#[test]
fn decode_zstd_one_block_sync() {
    let f = Fixture::new();
    f.source.add_read_result(ENCODED, OK, Mode::Sync);
    let callback = TestCompletionCallback::default();
    let bytes_read = f.read_stream(callback.callback());
    assert_eq!(bytes_read as usize, SOURCE_DATA.len());
    assert_eq!(f.out(bytes_read), SOURCE_DATA);
}

/// IgnoreExtraDataInOneRead.
#[test]
fn ignore_extra_data_in_one_read() {
    let f = Fixture::new();
    let mut response_with_extra_data = ENCODED.to_vec();
    response_with_extra_data.extend([b'x'; 100]);
    f.source
        .add_read_result(&response_with_extra_data, OK, Mode::Sync);
    f.source.add_read_result(&[], OK, Mode::Sync);
    assert_eq!(f.read_stream_until_done(), SOURCE_DATA);
}

/// IgnoreExtraDataInDifferentRead.
#[test]
fn ignore_extra_data_in_different_read() {
    let f = Fixture::new();
    f.source.add_read_result(ENCODED, OK, Mode::Sync);
    f.source.add_read_result(&[b'x'; 100], OK, Mode::Sync);
    f.source.add_read_result(&[], OK, Mode::Sync);
    assert_eq!(f.read_stream_until_done(), SOURCE_DATA);
}

/// DecodeZstdTwoBlockSync.
#[test]
fn decode_zstd_two_block_sync() {
    let f = Fixture::new();
    f.source.add_read_result(&ENCODED[..10], OK, Mode::Sync);
    f.source.add_read_result(&ENCODED[10..], OK, Mode::Sync);
    let callback = TestCompletionCallback::default();
    let bytes_read = f.read_stream(callback.callback());
    assert_eq!(bytes_read as usize, SOURCE_DATA.len());
    assert_eq!(f.out(bytes_read), SOURCE_DATA);
}

/// DecodeZstdOneBlockAsync.
#[test]
fn decode_zstd_one_block_async() {
    let f = Fixture::new();
    f.source.add_read_result(ENCODED, OK, Mode::Async);
    f.source.add_read_result(&[], OK, Mode::Async);
    let mut actual_output = Vec::new();
    loop {
        let callback = TestCompletionCallback::default();
        let mut bytes_read = f.read_stream(callback.callback());
        if bytes_read == ERR_IO_PENDING {
            f.source.complete_next_read();
            bytes_read = callback.wait_for_result();
        }
        assert!(bytes_read as usize <= DEFAULT_BUFFER_SIZE);
        assert!(bytes_read >= 0);
        if bytes_read == 0 {
            break;
        }
        actual_output.extend(f.out(bytes_read));
    }
    assert_eq!(actual_output, SOURCE_DATA);
}

/// DecodeTwoConcatenatedFrames.
#[test]
fn decode_two_concatenated_frames() {
    let source_data = [SOURCE_DATA, SOURCE_DATA].concat();
    assert!(source_data.len() <= LARGE_BUFFER_SIZE);
    let encoded_buffer = [ENCODED, ENCODED].concat();
    assert!(encoded_buffer.len() <= LARGE_BUFFER_SIZE);
    let source = Rc::new(MockSourceStream::new());
    source.add_read_result(&encoded_buffer, OK, Mode::Sync);
    source.add_read_result(&[], OK, Mode::Sync);
    source.set_expect_all_input_consumed(false);
    let zstd_stream = create_zstd_source_stream(source);
    let out = IoBuffer::new(LARGE_BUFFER_SIZE);
    assert_eq!(read_until_done(&zstd_stream, &out), source_data);
}

/// WithDictionary.
#[test]
fn with_dictionary() {
    let source = Rc::new(MockSourceStream::new());
    source.add_read_result(ENCODED_WITH_DICTIONARY, OK, Mode::Sync);
    let zstd_stream = create_zstd_source_stream_with_dictionary(source, DICTIONARY.into());
    let out = IoBuffer::new(DEFAULT_BUFFER_SIZE);
    let callback = TestCompletionCallback::default();
    let bytes_read = zstd_stream.read(&out, DEFAULT_BUFFER_SIZE, callback.callback());
    assert_eq!(bytes_read as usize, SOURCE_DATA.len());
    assert_eq!(&out.span()[..SOURCE_DATA.len()], SOURCE_DATA);
}

/// kNineMegWindowZstd: a frame whose single segment, and so its window, is 9 MB.
const NINE_MEG_WINDOW_ZSTD: [u8; 309] = [
    0x28, 0xb5, 0x2f, 0xfd, 0xa4, 0x00, 0x00, 0x90, 0x00, 0x4c, 0x00, 0x00, 0x08, 0x00, 0x01, 0x00,
    0xfc, 0xff, 0x39, 0x10, 0x02, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10,
    0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10,
    0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10,
    0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10,
    0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10,
    0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10,
    0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10,
    0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10,
    0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10,
    0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10,
    0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10,
    0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10,
    0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10,
    0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10,
    0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10,
    0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10,
    0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10,
    0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x02, 0x00, 0x10, 0x00, 0x03, 0x00, 0x10,
    0x00, 0x6e, 0x70, 0x97, 0x34,
];

/// WindowSizeTooBig.
#[test]
fn window_size_too_big() {
    let f = Fixture::new();
    f.out_buffer.span_mut()[0] = b'e';
    f.source
        .add_read_result(&NINE_MEG_WINDOW_ZSTD, OK, Mode::Sync);
    let callback = TestCompletionCallback::default();
    assert_eq!(
        f.read_stream(callback.callback()),
        ERR_ZSTD_WINDOW_SIZE_TOO_BIG
    );
    assert_eq!(f.out_buffer.span()[0], b'e');
}

/// TruncatedInputSucceedsWithEmptyOutput: a frame header cut off early decodes to nothing, with no error.
#[test]
fn truncated_input_succeeds_with_empty_output() {
    let f = Fixture::new();
    f.source
        .add_read_result(&[0x28, 0xb5, 0x2f, 0xfd, 0x04], OK, Mode::Sync);
    f.source.add_read_result(&[], OK, Mode::Sync);
    assert!(f.read_stream_until_done().is_empty());
}

/// CorruptInputReturnsError.
#[test]
fn corrupt_input_returns_error() {
    let f = Fixture::new();
    let corrupt: Vec<u8> = [0xde, 0xad, 0xbe, 0xef].into_iter().chain(1..=12).collect();
    f.source.add_read_result(&corrupt, OK, Mode::Sync);
    f.source.add_read_result(&[], OK, Mode::Sync);
    let callback = TestCompletionCallback::default();
    assert_eq!(
        f.read_stream(callback.callback()),
        ERR_CONTENT_DECODING_FAILED
    );
}

/// SmallOutputBuffer.
#[test]
fn small_output_buffer() {
    let f = Fixture::new();
    f.source.add_read_result(ENCODED, OK, Mode::Sync);
    f.source.add_read_result(&[], OK, Mode::Sync);
    let small = IoBuffer::new(16);
    assert_eq!(read_until_done(&f.zstd_stream, &small), SOURCE_DATA);
}

/// SkippableFrameFollowedByCompressedFrame (crbug.com/513050932): a skippable frame consumed with no output
/// must not end the read while the next frame is unconsumed.
#[test]
fn skippable_frame_followed_by_compressed_frame() {
    let f = Fixture::new();
    let mut input = vec![
        0x50, 0x2a, 0x4d, 0x18, 0x04, 0x00, 0x00, 0x00, 0xde, 0xad, 0xbe, 0xef,
    ];
    input.extend_from_slice(ENCODED);
    f.source.add_read_result(&input, OK, Mode::Sync);
    f.source.add_read_result(&[], OK, Mode::Sync);
    assert_eq!(f.read_stream_until_done(), SOURCE_DATA);
}

/// CrossFormatDcbBytesInZstdWithDictionary: a `dcb` body (Brotli's dictionary format) sent as `dcz` fails.
#[test]
fn cross_format_dcb_bytes_in_zstd_with_dictionary() {
    let mut dcb_magic_and_garbage = vec![0xff, 0x44, 0x43, 0x42];
    dcb_magic_and_garbage.extend([0xaa; 32]);
    dcb_magic_and_garbage.extend([0x28, 0xb5, 0x2f, 0xfd, 0x00, 0x00, 0x00, 0x00]);
    dcb_magic_and_garbage.extend([0x45; 8]);
    dcb_magic_and_garbage.extend([0x01, 0x00, 0x00, 0x14, 0x45, 0x45, 0x00, 0x00]);
    let source = Rc::new(MockSourceStream::new());
    source.set_expect_all_input_consumed(false);
    source.add_read_result(&dcb_magic_and_garbage, OK, Mode::Sync);
    source.add_read_result(&[], OK, Mode::Sync);
    let zstd_stream = create_zstd_source_stream_with_dictionary(source, vec![b'D'; 256].into());
    let out = IoBuffer::new(DEFAULT_BUFFER_SIZE);
    let callback = TestCompletionCallback::default();
    assert_eq!(
        zstd_stream.read(&out, DEFAULT_BUFFER_SIZE, callback.callback()),
        ERR_CONTENT_DECODING_FAILED
    );
}

/// Decodes a frame of a 1024-byte window: RLE blocks of 1024 'A', 1024 'B' and 129 'C', after which the output
/// ring wraps, then a 16-byte match whose offset the last block's `offset_code` and `offset_bits` spell.
fn decode_match_after_ring_buffer_wrap(offset_code: u8, offset_bits: [u8; 2]) -> Vec<u8> {
    let mut frame = vec![
        0x28, 0xb5, 0x2f, 0xfd, // The magic number.
        0x00, 0x00, // Frame header descriptor and window descriptor: 1024 bytes.
        0x02, 0x20, 0x00, b'A', // An RLE block of 1024.
        0x02, 0x20, 0x00, b'B', // An RLE block of 1024.
        0x0a, 0x04, 0x00, b'C', // An RLE block of 129.
        0x45, 0x00, 0x00, // The last block, compressed, of 8 bytes.
        0x00, // No literals.
        0x01, 0x54, // One sequence, its tables in RLE mode.
    ];
    // No literal length, the offset's code, and match length code 13, a match of 16.
    frame.extend([0x00, offset_code, 0x0d]);
    frame.extend(offset_bits);
    let source = Rc::new(MockSourceStream::new());
    source.set_expect_all_input_consumed(false);
    source.add_read_result(&frame, OK, Mode::Sync);
    source.add_read_result(&[], OK, Mode::Sync);
    let stream = create_zstd_source_stream(source);
    let out = IoBuffer::new(DEFAULT_BUFFER_SIZE);
    let callback = TestCompletionCallback::default();
    let bytes_read = stream.read(&out, out.size(), callback.callback());
    assert_eq!(bytes_read, 2193);
    out.span()[..2193].to_vec()
}

/// OutOfWindowOffsetAfterRingBufferWrap: a match reaching past the window reads bytes the decoder never wrote as
/// zeros; one within it reads the window.
#[test]
fn out_of_window_offset_after_ring_buffer_wrap() {
    let expected_prefix = [vec![b'A'; 1024], vec![b'B'; 1024], vec![b'C'; 129]].concat();

    let out_of_window = decode_match_after_ring_buffer_wrap(0x0b, [0x84, 0x08]);
    assert_eq!(out_of_window[..2177], expected_prefix);
    assert_eq!(out_of_window[2177..], [0; 16]);

    let in_window = decode_match_after_ring_buffer_wrap(0x0a, [0x03, 0x04]);
    assert_eq!(in_window[..2177], expected_prefix);
    assert_eq!(in_window[2177..], [b'B'; 16]);
}
