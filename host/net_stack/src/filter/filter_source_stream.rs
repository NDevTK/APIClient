//! Chromium net/filter/filter_source_stream.cc at 159.0.8154.112: a SourceStream that reads its upstream into a
//! buffer of its own and hands those bytes to a filter, which decodes them into the caller's buffer.
//!
//! Chrome's subclasses override FilterData and GetTypeAsString; here they are a Filter the stream owns. The
//! stream lives in an Rc (`new`), since its upstream's pending read completes through a callback that re-enters
//! it.

use std::cell::{Cell, Ref, RefCell, RefMut};
use std::rc::{Rc, Weak};

use super::brotli_source_stream::create_brotli_source_stream;
use super::gzip_source_stream::create_gzip_source_stream;
use super::source_stream::SourceStream;
use super::source_stream_type::SourceStreamType;
use super::zstd_source_stream::create_zstd_source_stream;
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::{DrainableIoBuffer, IoBuffer};
use crate::base::net_errors::{ERR_IO_PENDING, NetError, OK};
use crate::http::http_response_headers::HttpResponseHeaders;

/// kBufferSize: the input buffer's size, the most one upstream read asks.
const BUFFER_SIZE: usize = 32 * 1024;

/// A FilterSourceStream subclass's decoding: FilterData and GetTypeAsString.
pub trait Filter {
    /// FilterData: decodes from the first `input_buffer_size` bytes of `input_buffer` into at most
    /// `output_buffer_size` bytes of `output_buffer`, setting `consumed_bytes` to the input it took. The count
    /// written, or ERR_CONTENT_DECODING_FAILED or a more specific error; never ERR_IO_PENDING. A count of 0 means
    /// every input byte was consumed. `upstream_eof_reached` once the upstream ended.
    fn filter_data(
        &mut self,
        output_buffer: &IoBuffer,
        output_buffer_size: usize,
        input_buffer: &IoBuffer,
        input_buffer_size: usize,
        consumed_bytes: &mut usize,
        upstream_eof_reached: bool,
    ) -> Result<usize, NetError>;

    /// GetTypeAsString: this filter's name in Description.
    fn type_as_string(&self) -> String;
}

/// FilterSourceStream::State.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    None,
    /// Reading from the upstream into the input buffer.
    ReadData,
    ReadDataComplete,
    /// Filtering the input buffer's unconsumed bytes.
    FilterData,
}

/// FilterSourceStream.
pub struct FilterSourceStream<F: Filter> {
    source_type: SourceStreamType,
    this: Weak<Self>,
    upstream: Rc<dyn SourceStream>,
    filter: RefCell<F>,
    next_state: Cell<State>,
    /// Made on the first Read, which therefore starts by reading the upstream.
    input_buffer: RefCell<Option<IoBuffer>>,
    /// The input buffer's bytes the filter has not consumed; kept across reads, since a filter need not drain
    /// its input in one call.
    drainable_input_buffer: RefCell<Option<DrainableIoBuffer>>,
    /// The pending Read's buffer and size.
    output_buffer: RefCell<Option<IoBuffer>>,
    output_buffer_size: Cell<usize>,
    callback: RefCell<Option<CompletionOnceCallback>>,
    /// The upstream answered its end or an error.
    upstream_end_reached: Cell<bool>,
}

impl<F: Filter + 'static> FilterSourceStream<F> {
    /// A stream of `source_type` that decodes `upstream`'s bytes through `filter`.
    pub fn new(
        source_type: SourceStreamType,
        upstream: Rc<dyn SourceStream>,
        filter: F,
    ) -> Rc<Self> {
        Rc::new_cyclic(|this| Self {
            source_type,
            this: this.clone(),
            upstream,
            filter: RefCell::new(filter),
            next_state: Cell::new(State::None),
            input_buffer: RefCell::new(None),
            drainable_input_buffer: RefCell::new(None),
            output_buffer: RefCell::new(None),
            output_buffer_size: Cell::new(0),
            callback: RefCell::new(None),
            upstream_end_reached: Cell::new(false),
        })
    }

    /// The subclass's own state, for its owner.
    pub fn filter(&self) -> Ref<'_, F> {
        self.filter.borrow()
    }

    pub fn filter_mut(&self) -> RefMut<'_, F> {
        self.filter.borrow_mut()
    }

    fn do_loop(&self, result: NetError) -> NetError {
        debug_assert_ne!(self.next_state.get(), State::None);
        let mut rv = result;
        loop {
            let state = self.next_state.replace(State::None);
            rv = match state {
                State::ReadData => self.do_read_data(),
                State::ReadDataComplete => self.do_read_data_complete(rv),
                State::FilterData => {
                    debug_assert!(rv >= 0, "filtering after the upstream answered {rv}");
                    self.do_filter_data()
                }
                State::None => unreachable!("the loop runs no state it did not set"),
            };
            if rv == ERR_IO_PENDING || self.next_state.get() == State::None {
                return rv;
            }
        }
    }

    fn do_read_data(&self) -> NetError {
        // Reading more means the filter consumed all input, or this is the first read.
        debug_assert!(
            self.drainable_input_buffer
                .borrow()
                .as_ref()
                .is_none_or(|b| b.bytes_remaining() == 0),
            "reading the upstream while the filter has input left"
        );
        self.next_state.set(State::ReadDataComplete);
        let input = self
            .input_buffer
            .borrow()
            .clone()
            .expect("the first Read made the input buffer");
        let this = self.this.clone();
        self.upstream.read(
            &input,
            BUFFER_SIZE,
            Box::new(move |result| {
                this.upgrade()
                    .expect("a stream outlives its upstream's pending read")
                    .on_io_complete(result)
            }),
        )
    }

    fn do_read_data_complete(&self, result: NetError) -> NetError {
        debug_assert_ne!(result, ERR_IO_PENDING);
        if result >= OK {
            let input = self
                .input_buffer
                .borrow()
                .clone()
                .expect("the first Read made the input buffer");
            let read = usize::try_from(result).expect("a count is not negative");
            self.drainable_input_buffer
                .replace(Some(DrainableIoBuffer::new(input, read)));
            self.next_state.set(State::FilterData);
        }
        if result <= OK {
            self.upstream_end_reached.set(true);
        }
        result
    }

    fn do_filter_data(&self) -> NetError {
        let output = self
            .output_buffer
            .borrow()
            .clone()
            .expect("a Read is pending");
        let input = self
            .drainable_input_buffer
            .borrow()
            .as_ref()
            .expect("the upstream answered bytes before they are filtered")
            .data();
        let bytes_remaining = input.size();
        let mut consumed_bytes = 0;
        let bytes_output = self.filter.borrow_mut().filter_data(
            &output,
            self.output_buffer_size.get(),
            &input,
            bytes_remaining,
            &mut consumed_bytes,
            self.upstream_end_reached.get(),
        );
        if bytes_output == Ok(0) {
            debug_assert_eq!(
                consumed_bytes, bytes_remaining,
                "a filter that wrote nothing consumed all its input"
            );
        } else {
            debug_assert!(
                consumed_bytes <= bytes_remaining,
                "a filter consumed {consumed_bytes} of {bytes_remaining} bytes"
            );
        }
        debug_assert_ne!(
            bytes_output,
            Err(ERR_IO_PENDING),
            "FilterData completes synchronously"
        );
        if consumed_bytes > 0 {
            self.drainable_input_buffer
                .borrow_mut()
                .as_mut()
                .expect("the buffer filtered above")
                .did_consume(consumed_bytes);
        }
        let written = match bytes_output {
            Err(error) => {
                assert!(error < 0, "a filter's error {error} is a net error");
                return error;
            }
            Ok(written) => written,
        };
        if written != 0 {
            return NetError::try_from(written).expect("a filter writes at most a read's size");
        }
        // No output: read more if the upstream has more.
        if self.need_more_data() {
            debug_assert_eq!(input.size() - consumed_bytes, 0);
            self.next_state.set(State::ReadData);
        }
        OK
    }

    fn on_io_complete(&self, result: NetError) {
        debug_assert_eq!(self.next_state.get(), State::ReadDataComplete);
        let rv = self.do_loop(result);
        if rv == ERR_IO_PENDING {
            return;
        }
        self.output_buffer.replace(None);
        self.output_buffer_size.set(0);
        let callback = self
            .callback
            .borrow_mut()
            .take()
            .expect("a pending Read holds its callback");
        callback(rv);
    }

    /// NeedMoreData: read the upstream until it answers its end or an error.
    fn need_more_data(&self) -> bool {
        !self.upstream_end_reached.get()
    }
}

impl<F: Filter + 'static> SourceStream for FilterSourceStream<F> {
    fn read(
        &self,
        read_buffer: &IoBuffer,
        read_buffer_size: usize,
        callback: CompletionOnceCallback,
    ) -> NetError {
        debug_assert_eq!(self.next_state.get(), State::None, "one Read at a time");
        assert!(
            read_buffer_size > 0 && read_buffer_size <= read_buffer.size(),
            "a read of {read_buffer_size} bytes into a buffer of {}",
            read_buffer.size()
        );
        if self.input_buffer.borrow().is_none() {
            self.input_buffer.replace(Some(IoBuffer::new(BUFFER_SIZE)));
            self.next_state.set(State::ReadData);
        } else {
            // Filtering first tells whether the filter needs input.
            self.next_state.set(State::FilterData);
        }
        self.output_buffer.replace(Some(read_buffer.clone()));
        self.output_buffer_size.set(read_buffer_size);
        let rv = self.do_loop(OK);
        if rv == ERR_IO_PENDING {
            self.callback.replace(Some(callback));
        }
        rv
    }

    fn description(&self) -> String {
        let next_type_string = self.upstream.description();
        let type_string = self.filter.borrow().type_as_string();
        if next_type_string.is_empty() {
            return type_string;
        }
        format!("{next_type_string},{type_string}")
    }

    fn may_have_more_bytes(&self) -> bool {
        !self.upstream_end_reached.get()
    }

    fn source_type(&self) -> SourceStreamType {
        self.source_type
    }
}

/// ParseEncodingType: a Content-Encoding token's type, ASCII case-insensitively; kNone for the empty token and
/// kUnknown for any token not listed.
pub fn parse_encoding_type(encoding: &[u8]) -> SourceStreamType {
    match encoding.to_ascii_lowercase().as_slice() {
        b"" => SourceStreamType::None,
        b"br" => SourceStreamType::Brotli,
        b"deflate" => SourceStreamType::Deflate,
        b"gzip" | b"x-gzip" => SourceStreamType::Gzip,
        b"zstd" => SourceStreamType::Zstd,
        _ => SourceStreamType::Unknown,
    }
}

/// GetContentEncodingTypes: the codings `Content-Encoding` lists, in its order. Empty where it is absent or
/// lists an identity or unknown coding, so the body passes through raw.
pub fn get_content_encoding_types(headers: &HttpResponseHeaders) -> Vec<SourceStreamType> {
    let mut types = Vec::new();
    let mut iter = 0;
    while let Some(value) = headers.enumerate_header(&mut iter, b"Content-Encoding") {
        match parse_encoding_type(value) {
            t @ (SourceStreamType::Brotli
            | SourceStreamType::Deflate
            | SourceStreamType::Gzip
            | SourceStreamType::Zstd) => types.push(t),
            SourceStreamType::None | SourceStreamType::Unknown => return Vec::new(),
        }
    }
    types
}

/// CreateDecodingSourceStream: `upstream` decoded through each coding of `types` (Content-Encoding's order),
/// the last applied coding decoded first. Every type is one get_content_encoding_types answers; kNone and
/// kUnknown never reach here. Chrome answers nullptr only for zstd in a build without it, which this port is not.
pub fn create_decoding_source_stream(
    mut upstream: Rc<dyn SourceStream>,
    types: &[SourceStreamType],
) -> Rc<dyn SourceStream> {
    for &ty in types.iter().rev() {
        upstream = match ty {
            SourceStreamType::Brotli => create_brotli_source_stream(upstream),
            SourceStreamType::Gzip | SourceStreamType::Deflate => {
                create_gzip_source_stream(upstream, ty)
            }
            SourceStreamType::Zstd => create_zstd_source_stream(upstream),
            SourceStreamType::None | SourceStreamType::Unknown => {
                unreachable!("{ty:?} is no coding to decode")
            }
        };
    }
    upstream
}
