//! Chromium net/filter/filter_source_stream_unittest.cc at 159.0.8154.112, case for case. Each FilterSourceStreamTest
//! case runs with the upstream's reads synchronous and asynchronous, as the C++ suite's parameter does.

use std::cell::Cell;
use std::rc::Rc;

use super::filter_source_stream::{
    Filter, FilterSourceStream, create_decoding_source_stream, get_content_encoding_types,
};
use super::mock_source_stream::{MockSourceStream, Mode};
use super::source_stream::SourceStream;
use super::source_stream_type::SourceStreamType;
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::net_errors::{ERR_CONTENT_DECODING_FAILED, ERR_IO_PENDING, NetError, OK};
use crate::http::http_response_headers::HttpResponseHeaders;
use crate::http::http_util::assemble_raw_headers;

const DEFAULT_BUFFER_SIZE: usize = 4096;
const SMALL_BUFFER_SIZE: usize = 1;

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

/// The test streams' FilterData, each a subclass in the C++ suite.
enum Kind {
    /// NeedsAllInputFilterSourceStream: no output until the upstream ended, with the input still expected.
    NeedsAllInput { expected_input_bytes: usize },
    /// MultiplySourceStream: every input byte repeated.
    Multiply { multiplier: usize },
    /// PassThroughFilterSourceStream.
    PassThrough,
    /// ThrottleSourceStream: one byte of output a call.
    Throttle,
    /// NoOutputSourceStream: consumes all input and outputs none.
    NoOutput {
        expected_input_size: usize,
        consumed_all_input: bool,
    },
    /// ErrorFilterSourceStream.
    Error,
}

/// TestFilterSourceStreamBase: the bytes yet to be returned, and the type string.
struct TestFilter {
    kind: Kind,
    buffer: Vec<u8>,
    type_string: String,
}

impl TestFilter {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            buffer: Vec::new(),
            type_string: String::new(),
        }
    }

    /// WriteBufferToOutput.
    fn write_buffer_to_output(
        &mut self,
        output_buffer: &IoBuffer,
        output_buffer_size: usize,
    ) -> usize {
        let n = self.buffer.len().min(output_buffer_size);
        output_buffer.span_mut()[..n].copy_from_slice(&self.buffer[..n]);
        self.buffer.drain(..n);
        n
    }
}

impl Drop for TestFilter {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert!(self.buffer.is_empty(), "every filtered byte was returned");
        }
    }
}

impl Filter for TestFilter {
    fn filter_data(
        &mut self,
        output_buffer: &IoBuffer,
        output_buffer_size: usize,
        input_buffer: &IoBuffer,
        input_buffer_size: usize,
        consumed_bytes: &mut usize,
        upstream_eof_reached: bool,
    ) -> Result<usize, NetError> {
        let input = input_buffer.span()[..input_buffer_size].to_vec();
        match &mut self.kind {
            Kind::NeedsAllInput {
                expected_input_bytes,
            } => {
                self.buffer.extend_from_slice(&input);
                assert!(*expected_input_bytes >= input_buffer_size);
                *expected_input_bytes -= input_buffer_size;
                *consumed_bytes = input_buffer_size;
                if !upstream_eof_reached {
                    return Ok(0);
                }
                assert_eq!(*expected_input_bytes, 0);
                Ok(self.write_buffer_to_output(output_buffer, output_buffer_size))
            }
            Kind::Multiply { multiplier } => {
                let multiplier = *multiplier;
                for b in input {
                    self.buffer.extend(std::iter::repeat_n(b, multiplier));
                }
                *consumed_bytes = input_buffer_size;
                Ok(self.write_buffer_to_output(output_buffer, output_buffer_size))
            }
            Kind::PassThrough => {
                self.buffer.extend_from_slice(&input);
                *consumed_bytes = input_buffer_size;
                Ok(self.write_buffer_to_output(output_buffer, output_buffer_size))
            }
            Kind::Throttle => {
                self.buffer.extend_from_slice(&input);
                *consumed_bytes = input_buffer_size;
                Ok(self.write_buffer_to_output(output_buffer, 1))
            }
            Kind::NoOutput {
                expected_input_size,
                consumed_all_input,
            } => {
                assert!(*expected_input_size >= input_buffer_size);
                *expected_input_size -= input_buffer_size;
                *consumed_bytes = input_buffer_size;
                *consumed_all_input = *expected_input_size == 0;
                Ok(0)
            }
            Kind::Error => Err(ERR_CONTENT_DECODING_FAILED),
        }
    }

    fn type_as_string(&self) -> String {
        self.type_string.clone()
    }
}

fn stream(upstream: Rc<dyn SourceStream>, kind: Kind) -> Rc<FilterSourceStream<TestFilter>> {
    FilterSourceStream::new(SourceStreamType::None, upstream, TestFilter::new(kind))
}

/// CompleteReadIfAsync: for an ASYNC upstream, completes `num_reads` of its reads and answers the stream's result.
fn complete_read_if_async(
    mode: Mode,
    previous_result: NetError,
    callback: &TestCompletionCallback,
    mock_stream: &MockSourceStream,
    num_reads: usize,
) -> NetError {
    if mode != Mode::Async {
        return previous_result;
    }
    assert_eq!(previous_result, ERR_IO_PENDING);
    for _ in 0..num_reads {
        mock_stream.complete_next_read();
    }
    callback.wait_for_result()
}

/// The input as reads of `read_size` bytes, then the end; the number of reads.
fn add_reads(source: &MockSourceStream, input: &[u8], read_size: usize, mode: Mode) -> usize {
    let mut num_reads = 0;
    for chunk in input.chunks(read_size) {
        source.add_read_result(chunk, OK, mode);
        num_reads += 1;
    }
    source.add_read_result(&[], OK, mode);
    num_reads + 1
}

/// Reads `stream` to its end through `output_buffer`, completing `num_reads` upstream reads whenever a read is
/// pending, each read's count checked by `check`.
fn read_all(
    mode: Mode,
    stream: &dyn SourceStream,
    output_buffer: &IoBuffer,
    mock_stream: &MockSourceStream,
    num_reads: usize,
    check: impl Fn(NetError),
) -> Vec<u8> {
    let callback = TestCompletionCallback::default();
    let mut actual_output = Vec::new();
    loop {
        let mut rv = stream.read(output_buffer, output_buffer.size(), callback.callback());
        if rv == ERR_IO_PENDING {
            rv = complete_read_if_async(mode, rv, &callback, mock_stream, num_reads);
        }
        if rv == OK {
            return actual_output;
        }
        assert!(rv > OK, "a read answered {rv}");
        check(rv);
        actual_output.extend_from_slice(&output_buffer.span()[..rv as usize]);
    }
}

const INPUT: &[u8] = b"hello, world!";

macro_rules! sync_and_async {
    ($name:ident) => {
        mod $name {
            use super::Mode;

            #[test]
            fn sync() {
                super::$name(Mode::Sync);
            }

            #[test]
            fn r#async() {
                super::$name(Mode::Async);
            }
        }
    };
}

/// FilterDataReturnNoBytesExceptLast: a filter answering 0 until the upstream ended is read until it ends.
fn filter_data_return_no_bytes_except_last(mode: Mode) {
    let source = Rc::new(MockSourceStream::new());
    let num_reads = add_reads(&source, INPUT, 2, mode);
    let stream = stream(
        source.clone(),
        Kind::NeedsAllInput {
            expected_input_bytes: INPUT.len(),
        },
    );
    let output_buffer = IoBuffer::new(DEFAULT_BUFFER_SIZE);
    let out = read_all(mode, &*stream, &output_buffer, &source, num_reads, |_| {});
    assert_eq!(out, INPUT);
}
sync_and_async!(filter_data_return_no_bytes_except_last);

/// FilterDataReturnNoByte: the upstream's end is the stream's.
fn filter_data_return_no_byte(mode: Mode) {
    let source = Rc::new(MockSourceStream::new());
    source.add_read_result(&[], OK, mode);
    let stream = stream(source.clone(), Kind::PassThrough);
    let output_buffer = IoBuffer::new(DEFAULT_BUFFER_SIZE);
    let callback = TestCompletionCallback::default();
    let rv = stream.read(&output_buffer, output_buffer.size(), callback.callback());
    let rv = complete_read_if_async(mode, rv, &callback, &source, 1);
    assert_eq!(rv, OK);
}
sync_and_async!(filter_data_return_no_byte);

/// FilterDataOutputNoData: a filter that outputs nothing consumes all the upstream's data.
fn filter_data_output_no_data(mode: Mode) {
    let source = Rc::new(MockSourceStream::new());
    let num_reads = add_reads(&source, INPUT, 2, mode);
    let stream = stream(
        source.clone(),
        Kind::NoOutput {
            expected_input_size: INPUT.len(),
            consumed_all_input: false,
        },
    );
    let output_buffer = IoBuffer::new(DEFAULT_BUFFER_SIZE);
    let callback = TestCompletionCallback::default();
    let rv = stream.read(&output_buffer, output_buffer.size(), callback.callback());
    let rv = complete_read_if_async(mode, rv, &callback, &source, num_reads);
    assert_eq!(rv, OK);
    assert!(matches!(
        stream.filter().kind,
        Kind::NoOutput {
            consumed_all_input: true,
            ..
        }
    ));
}
sync_and_async!(filter_data_output_no_data);

/// FilterDataReturnData: each upstream read's bytes are returned.
fn filter_data_return_data(mode: Mode) {
    let source = Rc::new(MockSourceStream::new());
    add_reads(&source, INPUT, 2, mode);
    let stream = stream(source.clone(), Kind::PassThrough);
    let output_buffer = IoBuffer::new(DEFAULT_BUFFER_SIZE);
    let out = read_all(mode, &*stream, &output_buffer, &source, 1, |rv| {
        assert!(rv <= 2)
    });
    assert_eq!(out, INPUT);
}
sync_and_async!(filter_data_return_data);

/// FilterDataReturnMoreData: a filter returns more than it consumed.
fn filter_data_return_more_data(mode: Mode) {
    let source = Rc::new(MockSourceStream::new());
    add_reads(&source, INPUT, 2, mode);
    let multiplier = 2;
    let stream = stream(source.clone(), Kind::Multiply { multiplier });
    let output_buffer = IoBuffer::new(DEFAULT_BUFFER_SIZE);
    let out = read_all(mode, &*stream, &output_buffer, &source, 1, |rv| {
        assert!(rv <= 2 * multiplier as NetError)
    });
    assert_eq!(out, b"hheelllloo,,  wwoorrlldd!!");
}
sync_and_async!(filter_data_return_more_data);

/// FilterDataOutputSpace: an output buffer smaller than each upstream read.
fn filter_data_output_space(mode: Mode) {
    let source = Rc::new(MockSourceStream::new());
    add_reads(&source, INPUT, 2, mode);
    let output_buffer = IoBuffer::new(SMALL_BUFFER_SIZE);
    let stream = stream(source.clone(), Kind::PassThrough);
    let out = read_all(mode, &*stream, &output_buffer, &source, 1, |rv| {
        assert!(rv as usize <= SMALL_BUFFER_SIZE)
    });
    assert_eq!(out, INPUT);
}
sync_and_async!(filter_data_output_space);

/// FilterDataReturnError: FilterData's error is Read's, and again on the next Read.
fn filter_data_return_error(mode: Mode) {
    let source = Rc::new(MockSourceStream::new());
    source.add_read_result(&[], OK, mode);
    let output_buffer = IoBuffer::new(DEFAULT_BUFFER_SIZE);
    let stream = stream(source.clone(), Kind::Error);
    let callback = TestCompletionCallback::default();
    let rv = stream.read(&output_buffer, output_buffer.size(), callback.callback());
    let rv = complete_read_if_async(mode, rv, &callback, &source, 1);
    assert_eq!(rv, ERR_CONTENT_DECODING_FAILED);
    let rv = stream.read(&output_buffer, output_buffer.size(), callback.callback());
    assert_eq!(rv, ERR_CONTENT_DECODING_FAILED);
}
sync_and_async!(filter_data_return_error);

/// FilterChaining: three filters over one upstream, described in the order data flows.
fn filter_chaining(mode: Mode) {
    let source = Rc::new(MockSourceStream::new());
    source.add_read_result(INPUT, OK, mode);
    source.add_read_result(&[], OK, mode);
    let pass_through_source = stream(source.clone(), Kind::PassThrough);
    pass_through_source.filter_mut().type_string = "FIRST_PASS_THROUGH".to_owned();
    let needs_all_input_source = stream(
        pass_through_source,
        Kind::NeedsAllInput {
            expected_input_bytes: INPUT.len(),
        },
    );
    needs_all_input_source.filter_mut().type_string = "NEEDS_ALL".to_owned();
    let second_pass_through_source = stream(needs_all_input_source, Kind::PassThrough);
    second_pass_through_source.filter_mut().type_string = "SECOND_PASS_THROUGH".to_owned();
    let output_buffer = IoBuffer::new(DEFAULT_BUFFER_SIZE);
    let out = read_all(
        mode,
        &*second_pass_through_source,
        &output_buffer,
        &source,
        2,
        |_| {},
    );
    assert_eq!(out, INPUT);
    assert_eq!(
        second_pass_through_source.description(),
        "FIRST_PASS_THROUGH,NEEDS_ALL,SECOND_PASS_THROUGH"
    );
}
sync_and_async!(filter_chaining);

/// OutputSpaceForOneRead: one upstream read filtered over several Reads, for want of output space.
fn output_space_for_one_read(mode: Mode) {
    let source = Rc::new(MockSourceStream::new());
    source.add_read_result(INPUT, OK, mode);
    source.add_read_result(&[], OK, mode);
    let output_buffer = IoBuffer::new(SMALL_BUFFER_SIZE);
    let stream = stream(source.clone(), Kind::PassThrough);
    let out = read_all(mode, &*stream, &output_buffer, &source, 1, |rv| {
        assert!(rv as usize <= SMALL_BUFFER_SIZE)
    });
    assert_eq!(out, INPUT);
}
sync_and_async!(output_space_for_one_read);

/// ThrottleSourceStream: one upstream read filtered over several Reads, the filter returning a byte at a time.
fn throttle_source_stream(mode: Mode) {
    let source = Rc::new(MockSourceStream::new());
    source.add_read_result(INPUT, OK, mode);
    source.add_read_result(&[], OK, mode);
    let output_buffer = IoBuffer::new(DEFAULT_BUFFER_SIZE);
    let stream = stream(source.clone(), Kind::Throttle);
    let out = read_all(mode, &*stream, &output_buffer, &source, 1, |rv| {
        assert!(rv <= 1)
    });
    assert_eq!(out, INPUT);
}
sync_and_async!(throttle_source_stream);

#[test]
fn get_content_encoding_types_cases() {
    use SourceStreamType::*;
    let cases: &[(&str, &[SourceStreamType], &str)] = &[
        ("HTTP/1.1 200 OK\n", &[], "No Content-Encoding header"),
        (
            "HTTP/1.1 200 OK\nContent-Encoding: deflate\n",
            &[Deflate],
            "Single deflate encoding",
        ),
        (
            "HTTP/1.1 200 OK\nContent-Encoding: gzip\n",
            &[Gzip],
            "Single gzip encoding",
        ),
        (
            "HTTP/1.1 200 OK\nContent-Encoding: x-gzip\n",
            &[Gzip],
            "Single x-gzip encoding",
        ),
        (
            "HTTP/1.1 200 OK\nContent-Encoding: br\n",
            &[Brotli],
            "Single br encoding",
        ),
        (
            "HTTP/1.1 200 OK\nContent-Encoding: zstd\n",
            &[Zstd],
            "Single zstd encoding",
        ),
        (
            "HTTP/1.1 200 OK\nContent-Encoding: br, gzip\n",
            &[Brotli, Gzip],
            "Multiple encodings (brotli and gzip)",
        ),
        (
            "HTTP/1.1 200 OK\nContent-Encoding: gzip, br\n",
            &[Gzip, Brotli],
            "Multiple encodings (gzip and brotli) - different order",
        ),
        (
            "HTTP/1.1 200 OK\nContent-Encoding: unknown\n",
            &[],
            "Unknown encoding",
        ),
        (
            "HTTP/1.1 200 OK\nContent-Encoding: identity\n",
            &[],
            "Identity encoding",
        ),
        (
            "HTTP/1.1 200 OK\nContent-Encoding: gzip, unknown\n",
            &[],
            "Unknown encoding after gzip",
        ),
        (
            "HTTP/1.1 200 OK\nContent-Encoding:  gzip, br\n",
            &[Gzip, Brotli],
            "Extra spaces between encodings",
        ),
        (
            "HTTP/1.1 200 OK\ncontent-encoding: GZip\n",
            &[Gzip],
            "Case-insensitive gzip",
        ),
        (
            "HTTP/1.1 200 OK\nContent-Encoding: BR\n",
            &[Brotli],
            "Case-insensitive brotli",
        ),
        (
            "HTTP/1.1 200 OK\nContent-Encoding: deflate, gzip, br\n",
            &[Deflate, Gzip, Brotli],
            "Three encodings",
        ),
    ];
    for (headers, expected, comment) in cases {
        let headers = HttpResponseHeaders::new(&assemble_raw_headers(headers.as_bytes()));
        assert_eq!(get_content_encoding_types(&headers), *expected, "{comment}");
    }
}

/// `content` as a zstd frame of raw blocks (RFC 8878 §3.1.1.2.2 Block_Type), 1 KiB each, window 2^17.
fn raw_zstd_frame(content: &[u8]) -> Vec<u8> {
    let mut f = 0xFD2F_B528u32.to_le_bytes().to_vec();
    f.extend_from_slice(&[0x00, 7 << 3]);
    let blocks: Vec<&[u8]> = if content.is_empty() {
        vec![&[]]
    } else {
        content.chunks(1024).collect()
    };
    for (i, block) in blocks.iter().enumerate() {
        let last = u32::from(i + 1 == blocks.len());
        f.extend_from_slice(&(last | ((block.len() as u32) << 3)).to_le_bytes()[..3]);
        f.extend_from_slice(block);
    }
    f
}

/// CreateDecodingSourceStream, which the C++ suite does not test: each arm, and chains decoded last coding
/// first.
#[test]
fn create_decoding_source_stream_chains() {
    use SourceStreamType::*;
    let ramp: Vec<u8> = (0..4032u32).map(|i| i as u8).collect();
    let deflate = include_bytes!("testdata/deflate.bin");
    let google_txt = include_bytes!("../../../compression/src/brotli/filter_unittests/google.txt");
    let google_br = include_bytes!("../../../compression/src/brotli/filter_unittests/google.br");
    let gzip_hello = [
        0x1f, 0x8b, 0x08, 0x00, 0x2b, 0x02, 0x84, 0x55, 0x00, 0x03, 0xf3, 0x48, 0xcd, 0xc9, 0xc9,
        0xd7, 0x51, 0x08, 0xcf, 0x2f, 0xca, 0x49, 0x51, 0x04, 0x00, 0xd0, 0xc3, 0x4a, 0xec, 0x0d,
        0x00, 0x00, 0x00,
    ];
    let cases: [(&[SourceStreamType], Vec<u8>, &[u8]); 5] = [
        (&[Gzip], gzip_hello.to_vec(), b"Hello, World!"),
        (&[Brotli], google_br.to_vec(), google_txt),
        (&[Brotli, Zstd], raw_zstd_frame(google_br), google_txt),
        (
            &[Deflate, Zstd, Zstd],
            raw_zstd_frame(&raw_zstd_frame(deflate)),
            &ramp,
        ),
        (&[], b"identity".to_vec(), b"identity"),
    ];
    for (types, body, want) in cases {
        let source = Rc::new(MockSourceStream::new());
        source.add_read_result(&body, OK, Mode::Sync);
        source.add_read_result(&[], OK, Mode::Sync);
        let stream = create_decoding_source_stream(source, types);
        let out = IoBuffer::new(1000);
        let mut decoded = Vec::new();
        loop {
            let rv = stream.read(
                &out,
                1000,
                Box::new(|_| unreachable!("every read is synchronous")),
            );
            assert!(rv >= OK, "{types:?} answered {rv}");
            if rv == OK {
                break;
            }
            decoded.extend_from_slice(&out.span()[..rv as usize]);
        }
        assert!(decoded == want, "{types:?}");
    }
}
