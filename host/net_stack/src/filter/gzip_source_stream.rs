//! Chromium net/filter/gzip_source_stream.cc at 159.0.8154.112: Content-Encoding `gzip` (RFC 1952) and `deflate`
//! (RFC 1950's zlib stream, or a raw RFC 1951 stream as some servers send it), decoded by third_party/zlib's
//! inflate. A gzip member's header is skipped by GZipHeader and its footer is skipped unchecked; bytes after
//! the stream are ignored, as other browsers ignore them.

use std::rc::Rc;

use super::filter_source_stream::{Filter, FilterSourceStream};
use super::gzip_header::{GZipHeader, Status};
use super::source_stream::SourceStream;
use super::source_stream_type::SourceStreamType;
use crate::base::io_buffer::IoBuffer;
use crate::base::net_errors::{ERR_CONTENT_DECODING_FAILED, NetError};
use apiclient_compression::zlib::contrib::optimizations::inflate::InflateState;
use apiclient_compression::zlib::{MAX_WBITS, Z_OK, Z_STREAM_END};

/// kMaxZlibHeaderSniffBytes: a deflate stream that inflated this much without output or error is taken to have
/// its zlib header; the bytes kept for a replay are let go then.
const MAX_ZLIB_HEADER_SNIFF_BYTES: usize = 1000;

/// The gzip footer's CRC-32 and length.
const GZIP_FOOTER_BYTES: usize = 8;

/// GzipSourceStream::InputState.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InputState {
    Start,
    GzipHeader,
    /// A deflate stream inflating as a zlib stream until it most likely has a zlib header, its input kept for a
    /// replay in case it has none (crbug.com/677001).
    SniffingDeflateHeader,
    /// Replaying the sniffed input after a zlib header was inserted.
    ReplayData,
    CompressedBody,
    GzipFooter,
    IgnoringExtraBytes,
}

/// GzipSourceStream's decoding.
pub struct GzipFilter {
    source_type: SourceStreamType,
    zlib_stream: InflateState,
    input_state: InputState,
    /// The state the replay resumes in once its data is consumed.
    replay_state: InputState,
    replay_data: Vec<u8>,
    gzip_header: GZipHeader,
    gzip_footer_bytes_left: usize,
}

impl GzipFilter {
    /// Init: raw inflate for gzip, whose header GZipHeader reads; a zlib stream for deflate.
    fn new(source_type: SourceStreamType) -> Self {
        let window_bits = if source_type == SourceStreamType::Gzip {
            -MAX_WBITS
        } else {
            MAX_WBITS
        };
        Self {
            source_type,
            zlib_stream: InflateState::new(window_bits).expect("15 window bits are valid"),
            input_state: InputState::Start,
            replay_state: InputState::CompressedBody,
            replay_data: Vec::new(),
            gzip_header: GZipHeader::new(),
            gzip_footer_bytes_left: 0,
        }
    }

    /// FilterData over byte slices: `output`'s room, `input`'s bytes.
    fn filter(
        &mut self,
        output: &mut [u8],
        input: &[u8],
        consumed_bytes: &mut usize,
    ) -> Result<usize, NetError> {
        *consumed_bytes = 0;
        // The part of `input` not yet processed.
        let mut input_data = input;
        let mut bytes_out = 0;
        let mut state_compressed_entered = false;
        let out_len = output.len();
        while !input_data.is_empty() && bytes_out < output.len() {
            match self.input_state {
                InputState::Start => {
                    self.input_state = if self.source_type == SourceStreamType::Deflate {
                        InputState::SniffingDeflateHeader
                    } else {
                        InputState::GzipHeader
                    };
                }
                InputState::GzipHeader => {
                    debug_assert_ne!(self.source_type, SourceStreamType::Deflate);
                    let mut header_end = 0;
                    match self.gzip_header.read_more(input_data, &mut header_end) {
                        Status::IncompleteHeader => input_data = &input_data[input_data.len()..],
                        Status::CompleteHeader => {
                            // A valid header means a footer follows the body.
                            self.gzip_footer_bytes_left = GZIP_FOOTER_BYTES;
                            input_data = &input_data[header_end..];
                            self.input_state = InputState::CompressedBody;
                        }
                        Status::InvalidHeader => return Err(ERR_CONTENT_DECODING_FAILED),
                    }
                }
                InputState::SniffingDeflateHeader => {
                    debug_assert_eq!(self.source_type, SourceStreamType::Deflate);
                    let mut next_in = input_data;
                    let mut next_out = &mut output[..];
                    let ret = self.zlib_stream.inflate(&mut next_in, &mut next_out);
                    // On an error, insert a zlib header and replay the bytes taken so far; this call's bytes are
                    // still in `input_data`.
                    if ret != Z_STREAM_END && ret != Z_OK {
                        if !self.insert_zlib_header() {
                            return Err(ERR_CONTENT_DECODING_FAILED);
                        }
                        self.input_state = InputState::ReplayData;
                        debug_assert_eq!(self.replay_state, InputState::CompressedBody);
                        continue;
                    }
                    let bytes_used = input_data.len() - next_in.len();
                    bytes_out = out_len - next_out.len();
                    // Output, enough input, or the stream's end means the zlib header was there.
                    if bytes_out > 0
                        || bytes_used + self.replay_data.len() >= MAX_ZLIB_HEADER_SNIFF_BYTES
                        || ret == Z_STREAM_END
                    {
                        self.replay_data.clear();
                        self.input_state = if ret == Z_STREAM_END {
                            InputState::GzipFooter
                        } else {
                            InputState::CompressedBody
                        };
                    } else {
                        self.replay_data
                            .extend_from_slice(&input_data[..bytes_used]);
                    }
                    input_data = &input_data[bytes_used..];
                }
                InputState::ReplayData => {
                    debug_assert_eq!(self.source_type, SourceStreamType::Deflate);
                    if self.replay_data.is_empty() {
                        self.input_state = self.replay_state;
                        continue;
                    }
                    // The replayed bytes are filtered by a call of their own, in the state the replay resumes in.
                    self.input_state = self.replay_state;
                    let replay = std::mem::take(&mut self.replay_data);
                    let mut bytes_used = 0;
                    let result = self.filter(output, &replay, &mut bytes_used);
                    debug_assert!(self.replay_data.is_empty(), "a replay sniffs nothing");
                    self.replay_data = replay[bytes_used..].to_vec();
                    self.replay_state = self.input_state;
                    self.input_state = InputState::ReplayData;
                    if result != Ok(0) {
                        return result;
                    }
                }
                InputState::CompressedBody => {
                    debug_assert!(!state_compressed_entered, "one inflate per call");
                    state_compressed_entered = true;
                    let mut next_in = input_data;
                    let mut next_out = &mut output[..];
                    let ret = self.zlib_stream.inflate(&mut next_in, &mut next_out);
                    if ret != Z_STREAM_END && ret != Z_OK {
                        return Err(ERR_CONTENT_DECODING_FAILED);
                    }
                    let bytes_used = input_data.len() - next_in.len();
                    bytes_out = out_len - next_out.len();
                    input_data = &input_data[bytes_used..];
                    if ret == Z_STREAM_END {
                        self.input_state = InputState::GzipFooter;
                    }
                }
                InputState::GzipFooter => {
                    let to_read = self.gzip_footer_bytes_left.min(input_data.len());
                    self.gzip_footer_bytes_left -= to_read;
                    input_data = &input_data[to_read..];
                    if self.gzip_footer_bytes_left == 0 {
                        self.input_state = InputState::IgnoringExtraBytes;
                    }
                }
                InputState::IgnoringExtraBytes => input_data = &input_data[input_data.len()..],
            }
        }
        *consumed_bytes = input.len() - input_data.len();
        Ok(bytes_out)
    }

    /// InsertZlibHeader: restarts the zlib stream and feeds it a zlib header, so the raw deflate replayed after it
    /// decodes. Whether inflate took the header.
    fn insert_zlib_header(&mut self) -> bool {
        let mut dummy_output = [0u8; 4];
        self.zlib_stream.reset();
        let mut next_in = &[0x78u8, 0x01][..];
        let mut next_out = &mut dummy_output[..];
        self.zlib_stream.inflate(&mut next_in, &mut next_out) == Z_OK
    }
}

impl Filter for GzipFilter {
    fn filter_data(
        &mut self,
        output_buffer: &IoBuffer,
        output_buffer_size: usize,
        input_buffer: &IoBuffer,
        input_buffer_size: usize,
        consumed_bytes: &mut usize,
        _upstream_end_reached: bool,
    ) -> Result<usize, NetError> {
        let input = input_buffer.span();
        let mut output = output_buffer.span_mut();
        self.filter(
            &mut output[..output_buffer_size],
            &input[..input_buffer_size],
            consumed_bytes,
        )
    }

    fn type_as_string(&self) -> String {
        match self.source_type {
            SourceStreamType::Gzip => "GZIP",
            SourceStreamType::Deflate => "DEFLATE",
            t => unreachable!("a gzip stream of type {t:?}"),
        }
        .to_owned()
    }
}

/// GzipSourceStream::Create: a stream decoding `upstream`'s `gzip` or `deflate` bytes. Chrome answers nullptr
/// where zlib cannot initialize (memory or a version mismatch), which this port cannot reach.
pub fn create_gzip_source_stream(
    upstream: Rc<dyn SourceStream>,
    source_type: SourceStreamType,
) -> Rc<dyn SourceStream> {
    assert!(
        matches!(
            source_type,
            SourceStreamType::Gzip | SourceStreamType::Deflate
        ),
        "a gzip stream decodes gzip or deflate, not {source_type:?}"
    );
    FilterSourceStream::new(source_type, upstream, GzipFilter::new(source_type))
}
