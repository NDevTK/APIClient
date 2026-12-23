//! Chromium net/filter/brotli_source_stream.cc at 159.0.8154.112: Content-Encoding `br` (RFC 7932), decoded by
//! brotli/'s port of the decoder Chrome links. The compression ratio Chrome counts feeds only a histogram
//! (BrotliFilter.CompressionPercent), so it is not kept.

use std::rc::Rc;

use super::filter_source_stream::{Filter, FilterSourceStream};
use super::source_stream::SourceStream;
use super::source_stream_type::SourceStreamType;
use crate::base::io_buffer::IoBuffer;
use crate::base::net_errors::{ERR_CONTENT_DECODING_FAILED, NetError};
use apiclient_compression::brotli::dec::decode::BrotliDecoderResult;
use apiclient_compression::brotli::dec::state::BrotliDecoderState;

/// DecodingStatus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DecodingStatus {
    InProgress,
    Done,
    Error,
}

/// BrotliSourceStream's decoding.
pub struct BrotliFilter {
    brotli_state: BrotliDecoderState,
    decoding_status: DecodingStatus,
}

impl BrotliFilter {
    /// A decoder with no parameter set, as BrotliDecoderCreateInstance(nullptr, nullptr, nullptr) makes it, with
    /// `dictionary` attached as a raw shared dictionary.
    fn new(dictionary: Option<Rc<[u8]>>) -> Self {
        let mut brotli_state = BrotliDecoderState::new();
        if let Some(dictionary) = dictionary {
            assert!(
                brotli_state.attach_dictionary(dictionary),
                "a fresh decoder takes one raw dictionary"
            );
        }
        Self {
            brotli_state,
            decoding_status: DecodingStatus::InProgress,
        }
    }
}

impl Filter for BrotliFilter {
    fn filter_data(
        &mut self,
        output_buffer: &IoBuffer,
        output_buffer_size: usize,
        input_buffer: &IoBuffer,
        input_buffer_size: usize,
        consumed_bytes: &mut usize,
        _upstream_eof_reached: bool,
    ) -> Result<usize, NetError> {
        if self.decoding_status == DecodingStatus::Done {
            // Bytes after the stream are ignored (crbug.com/659311).
            *consumed_bytes = input_buffer_size;
            return Ok(0);
        }
        if self.decoding_status != DecodingStatus::InProgress {
            return Err(ERR_CONTENT_DECODING_FAILED);
        }
        let input = input_buffer.span();
        let mut output = output_buffer.span_mut();
        let mut next_in = &input[..input_buffer_size];
        let mut next_out = &mut output[..output_buffer_size];
        let result = self
            .brotli_state
            .decompress_stream(&mut next_in, &mut next_out);
        let bytes_used = input_buffer_size - next_in.len();
        let bytes_written = output_buffer_size - next_out.len();
        *consumed_bytes = bytes_used;
        match result {
            BrotliDecoderResult::NeedsMoreOutput => Ok(bytes_written),
            BrotliDecoderResult::Success => {
                self.decoding_status = DecodingStatus::Done;
                // The rest of the input follows the stream and is ignored.
                *consumed_bytes = input_buffer_size;
                Ok(bytes_written)
            }
            BrotliDecoderResult::NeedsMoreInput => {
                debug_assert_eq!(
                    *consumed_bytes, input_buffer_size,
                    "the decoder needs more input only once it consumed all of it"
                );
                Ok(bytes_written)
            }
            BrotliDecoderResult::Error => {
                self.decoding_status = DecodingStatus::Error;
                Err(ERR_CONTENT_DECODING_FAILED)
            }
        }
    }

    fn type_as_string(&self) -> String {
        "BROTLI".to_owned()
    }
}

/// CreateBrotliSourceStream.
pub fn create_brotli_source_stream(previous: Rc<dyn SourceStream>) -> Rc<dyn SourceStream> {
    FilterSourceStream::new(SourceStreamType::Brotli, previous, BrotliFilter::new(None))
}

/// CreateBrotliSourceStreamWithDictionary: `dictionary` is a raw prefix (Compression Dictionary Transport's
/// `dcb`), shared with the decoder for its life.
pub fn create_brotli_source_stream_with_dictionary(
    previous: Rc<dyn SourceStream>,
    dictionary: Rc<[u8]>,
) -> Rc<dyn SourceStream> {
    FilterSourceStream::new(
        SourceStreamType::Brotli,
        previous,
        BrotliFilter::new(Some(dictionary)),
    )
}
