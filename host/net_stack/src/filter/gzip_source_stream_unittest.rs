//! Chromium net/filter/gzip_source_stream_unittest.cc at 159.0.8154.112, case for case, over each of its eight
//! parameters: an output buffer of 4096 or 1 byte, synchronous or asynchronous reads, and the encoded data in one
//! read or a byte a read. The cases also cover GZipHeader::HasGZipHeader.
//!
//! The C++ fixture compresses its source (bytes `i % 256`, 4032 of them) with zlib's deflate at the default
//! level, which this crate does not port, so testdata/ carries the result, made once by Python's zlib:
//! `zlib.compressobj(6, zlib.DEFLATED, 15)` for deflate.bin (a zlib stream), and the RFC 1952 header
//! `1f 8b 08 00 00 00 00 00 00 ff` then `zlib.compressobj(6, zlib.DEFLATED, -15)`'s raw stream for gzip.bin, with
//! no footer, as CompressGzip frames it. Any deflate encoder's bytes decode to the same source.

use std::cell::Cell;
use std::rc::Rc;

use super::gzip_header::GZipHeader;
use super::gzip_source_stream::create_gzip_source_stream;
use super::mock_source_stream::{MockSourceStream, Mode};
use super::source_stream::SourceStream;
use super::source_stream_type::SourceStreamType;
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::net_errors::{ERR_CONTENT_DECODING_FAILED, ERR_IO_PENDING, NetError, OK};

const BIG_BUFFER_SIZE: usize = 4096;
const SMALL_BUFFER_SIZE: usize = 1;
const EOF_MARGIN: usize = 64;

const DEFLATE_ENCODED: &[u8] = include_bytes!("testdata/deflate.bin");
const GZIP_ENCODED: &[u8] = include_bytes!("testdata/gzip.bin");

/// `echo -n 'Hello, World!' | gzip`; the footer is the last 8 bytes.
const GZIP_DATA: &[u8] = &[
    0x1f, 0x8b, 0x08, 0x00, 0x2b, 0x02, 0x84, 0x55, 0x00, 0x03, 0xf3, 0x48, 0xcd, 0xc9, 0xc9, 0xd7,
    0x51, 0x08, 0xcf, 0x2f, 0xca, 0x49, 0x51, 0x04, 0x00, 0xd0, 0xc3, 0x4a, 0xec, 0x0d, 0x00, 0x00,
    0x00,
];
const DECOMPRESSED_DATA: &[u8] = b"Hello, World!";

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

/// GzipTestParam.
#[derive(Clone, Copy, Debug)]
struct Param {
    buffer_size: usize,
    mode: Mode,
    one_byte_at_a_time: bool,
}

const PARAMS: [Param; 8] = {
    const fn p(buffer_size: usize, mode: Mode, one_byte_at_a_time: bool) -> Param {
        Param {
            buffer_size,
            mode,
            one_byte_at_a_time,
        }
    }
    [
        p(BIG_BUFFER_SIZE, Mode::Sync, false),
        p(SMALL_BUFFER_SIZE, Mode::Sync, false),
        p(BIG_BUFFER_SIZE, Mode::Async, false),
        p(SMALL_BUFFER_SIZE, Mode::Async, false),
        p(BIG_BUFFER_SIZE, Mode::Sync, true),
        p(SMALL_BUFFER_SIZE, Mode::Sync, true),
        p(BIG_BUFFER_SIZE, Mode::Async, true),
        p(SMALL_BUFFER_SIZE, Mode::Async, true),
    ]
};

/// GzipSourceStreamTest's fixture after Init.
struct Fixture {
    param: Param,
    source_data: Vec<u8>,
    encoded_data: Vec<u8>,
    output_buffer: IoBuffer,
    source: Rc<MockSourceStream>,
    stream: Rc<dyn SourceStream>,
}

impl Fixture {
    /// Init.
    fn new(param: Param, source_type: SourceStreamType) -> Self {
        let source_data: Vec<u8> = (0..BIG_BUFFER_SIZE - EOF_MARGIN).map(|i| i as u8).collect();
        let encoded_data = if source_type == SourceStreamType::Deflate {
            DEFLATE_ENCODED
        } else {
            GZIP_ENCODED
        }
        .to_vec();
        let source = Rc::new(MockSourceStream::new());
        source.set_read_one_byte_at_a_time(param.one_byte_at_a_time);
        let stream = create_gzip_source_stream(source.clone(), source_type);
        Self {
            param,
            source_data,
            encoded_data,
            output_buffer: IoBuffer::new(param.buffer_size),
            source,
            stream,
        }
    }

    fn add(&self, data: &[u8]) {
        self.source.add_read_result(data, OK, self.param.mode);
    }

    /// CompleteReadsIfAsync.
    fn complete_reads_if_async(
        &self,
        previous_result: NetError,
        callback: &TestCompletionCallback,
    ) -> NetError {
        if self.param.mode != Mode::Async {
            return previous_result;
        }
        assert_eq!(previous_result, ERR_IO_PENDING);
        while self.source.awaiting_completion() {
            self.source.complete_next_read();
        }
        callback.wait_for_result()
    }

    /// ReadStream: the bytes read to the end, or the error.
    fn read_stream(&self, output: &mut Vec<u8>) -> NetError {
        let mut bytes_read = 0;
        loop {
            let callback = TestCompletionCallback::default();
            let mut rv = self.stream.read(
                &self.output_buffer,
                self.param.buffer_size,
                callback.callback(),
            );
            if rv == ERR_IO_PENDING {
                rv = self.complete_reads_if_async(rv, &callback);
            }
            if rv == OK {
                return bytes_read;
            }
            if rv < OK {
                return rv;
            }
            bytes_read += rv;
            output.extend_from_slice(&self.output_buffer.span()[..rv as usize]);
        }
    }
}

/// Runs `case` over every parameter.
fn each(case: fn(Param)) {
    for p in PARAMS {
        case(p);
    }
}

#[test]
fn empty_stream() {
    each(|p| {
        let f = Fixture::new(p, SourceStreamType::Deflate);
        f.add(&[]);
        let mut actual_output = Vec::new();
        assert_eq!(f.read_stream(&mut actual_output), OK, "{p:?}");
        assert_eq!(f.stream.description(), "DEFLATE");
        assert!(!GZipHeader::has_gzip_header(&[]));
    });
}

#[test]
fn deflate_one_block() {
    each(|p| {
        let f = Fixture::new(p, SourceStreamType::Deflate);
        f.add(&f.encoded_data);
        f.add(&[]);
        let mut actual_output = Vec::new();
        assert_eq!(
            f.read_stream(&mut actual_output) as usize,
            f.source_data.len(),
            "{p:?}"
        );
        assert_eq!(actual_output, f.source_data);
        assert_eq!(f.stream.description(), "DEFLATE");
        assert!(!GZipHeader::has_gzip_header(&f.encoded_data));
    });
}

#[test]
fn gzip_one_bloc() {
    each(|p| {
        let f = Fixture::new(p, SourceStreamType::Gzip);
        f.add(&f.encoded_data);
        f.add(&[]);
        let mut actual_output = Vec::new();
        assert_eq!(
            f.read_stream(&mut actual_output) as usize,
            f.source_data.len(),
            "{p:?}"
        );
        assert_eq!(actual_output, f.source_data);
        assert_eq!(f.stream.description(), "GZIP");
        assert!(GZipHeader::has_gzip_header(&f.encoded_data));
    });
}

#[test]
fn deflate_two_reads() {
    each(|p| {
        let f = Fixture::new(p, SourceStreamType::Deflate);
        f.add(&f.encoded_data[..10]);
        f.add(&f.encoded_data[10..]);
        f.add(&[]);
        let mut actual_output = Vec::new();
        assert_eq!(
            f.read_stream(&mut actual_output) as usize,
            f.source_data.len(),
            "{p:?}"
        );
        assert_eq!(actual_output, f.source_data);
        assert_eq!(f.stream.description(), "DEFLATE");
    });
}

/// IgnoreDataAfterEof: bytes after the stream are ignored.
#[test]
fn ignore_data_after_eof() {
    each(|p| {
        let f = Fixture::new(p, SourceStreamType::Deflate);
        let mut with_trailing_data = f.encoded_data.clone();
        // sizeof("Hello, World!"), its NUL included.
        with_trailing_data.extend_from_slice(b"Hello, World!\0");
        f.add(&with_trailing_data);
        f.add(&[]);
        let mut actual_output = Vec::new();
        assert_eq!(
            f.read_stream(&mut actual_output) as usize,
            f.source_data.len(),
            "{p:?}"
        );
        assert_eq!(actual_output, f.source_data);
        assert_eq!(f.stream.description(), "DEFLATE");
    });
}

/// MissingZlibHeader: a raw deflate stream labelled `deflate` decodes once a zlib header is inserted.
#[test]
fn missing_zlib_header() {
    each(|p| {
        let f = Fixture::new(p, SourceStreamType::Deflate);
        const ZLIB_HEADER_LEN: usize = 2;
        f.add(&f.encoded_data[ZLIB_HEADER_LEN..]);
        f.add(&[]);
        let mut actual_output = Vec::new();
        assert_eq!(
            f.read_stream(&mut actual_output) as usize,
            f.source_data.len(),
            "{p:?}"
        );
        assert_eq!(actual_output, f.source_data);
        assert_eq!(f.stream.description(), "DEFLATE");
        assert!(!GZipHeader::has_gzip_header(
            &f.encoded_data[..ZLIB_HEADER_LEN]
        ));
    });
}

#[test]
fn corrupt_gzip_header() {
    each(|p| {
        let mut f = Fixture::new(p, SourceStreamType::Gzip);
        f.encoded_data[1] = 0;
        // A byte a read stops at the second byte, so every queued read is consumed.
        let read_span = if p.one_byte_at_a_time {
            &f.encoded_data[..2]
        } else {
            &f.encoded_data[..]
        };
        f.add(read_span);
        let mut actual_output = Vec::new();
        assert_eq!(
            f.read_stream(&mut actual_output),
            ERR_CONTENT_DECODING_FAILED,
            "{p:?}"
        );
        assert_eq!(f.stream.description(), "GZIP");
        assert!(!GZipHeader::has_gzip_header(&f.encoded_data));
    });
}

/// GzipCorrectness: gzip(1)'s output.
#[test]
fn gzip_correctness() {
    each(|p| {
        let f = Fixture::new(p, SourceStreamType::Gzip);
        f.add(GZIP_DATA);
        f.add(&[]);
        let mut actual_output = Vec::new();
        assert_eq!(
            f.read_stream(&mut actual_output) as usize,
            DECOMPRESSED_DATA.len(),
            "{p:?}"
        );
        assert_eq!(actual_output, DECOMPRESSED_DATA);
        assert_eq!(f.stream.description(), "GZIP");
        assert!(GZipHeader::has_gzip_header(GZIP_DATA));
    });
}

/// GzipCorrectnessWithoutFooter: the same without its 8 footer bytes.
#[test]
fn gzip_correctness_without_footer() {
    each(|p| {
        let f = Fixture::new(p, SourceStreamType::Gzip);
        let data = &GZIP_DATA[..GZIP_DATA.len() - 8];
        f.add(data);
        f.add(&[]);
        let mut actual_output = Vec::new();
        assert_eq!(
            f.read_stream(&mut actual_output) as usize,
            DECOMPRESSED_DATA.len(),
            "{p:?}"
        );
        assert_eq!(actual_output, DECOMPRESSED_DATA);
        assert_eq!(f.stream.description(), "GZIP");
        assert!(GZipHeader::has_gzip_header(data));
    });
}

const ZLIB_DATA: &[u8] = &[
    0x78, 0x01, 0xf3, 0x48, 0xcd, 0xc9, 0xc9, 0xd7, 0x51, 0x08, 0xcf, 0x2f, 0xca, 0x49, 0x51, 0x04,
    0x00, 0x1f, 0x9e, 0x04, 0x6a,
];

/// The zlib stream with its Adler-32 replaced.
fn bad_adler32(data: &[u8]) -> Vec<u8> {
    let mut d = data.to_vec();
    let n = d.len();
    d[n - 4..].fill(0xff);
    d
}

/// Decodes `data` as deflate: Ok with the output, or the error.
fn deflate_case(p: Param, data: &[u8], end: bool) -> Result<Vec<u8>, NetError> {
    let f = Fixture::new(p, SourceStreamType::Deflate);
    f.add(data);
    if end {
        f.add(&[]);
    }
    let mut actual_output = Vec::new();
    let rv = f.read_stream(&mut actual_output);
    assert_eq!(f.stream.description(), "DEFLATE");
    assert!(!GZipHeader::has_gzip_header(data));
    if rv < 0 {
        Err(rv)
    } else {
        assert_eq!(rv as usize, actual_output.len());
        Ok(actual_output)
    }
}

/// DeflateWithAdler32: the zlib stream ends within the sniff (its Z_STREAM_END case).
#[test]
fn deflate_with_adler32() {
    each(|p| {
        assert_eq!(
            deflate_case(p, ZLIB_DATA, true),
            Ok(DECOMPRESSED_DATA.to_vec()),
            "{p:?}"
        )
    });
}

#[test]
fn deflate_with_bad_adler32() {
    each(|p| {
        assert_eq!(
            deflate_case(p, &bad_adler32(ZLIB_DATA), false),
            Err(ERR_CONTENT_DECODING_FAILED),
            "{p:?}"
        )
    });
}

#[test]
fn deflate_without_header_with_adler32() {
    each(|p| {
        assert_eq!(
            deflate_case(p, &ZLIB_DATA[2..], true),
            Ok(DECOMPRESSED_DATA.to_vec()),
            "{p:?}"
        )
    });
}

#[test]
fn deflate_without_header_with_bad_adler32() {
    each(|p| {
        assert_eq!(
            deflate_case(p, &bad_adler32(&ZLIB_DATA[2..]), false),
            Err(ERR_CONTENT_DECODING_FAILED),
            "{p:?}"
        )
    });
}
