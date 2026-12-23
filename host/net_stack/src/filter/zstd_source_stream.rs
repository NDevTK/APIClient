//! Chromium net/filter/zstd_source_stream.cc at 159.0.8154.112: Content-Encoding `zstd` (RFC 8878), and `dcz`
//! (a zstd stream against a shared dictionary), decoded by third_party/zstd's port of the decoder Chrome links.
//!
//! Chrome's custom allocator only counts memory for histograms and crash dumps, and its decoding status and
//! compression ratio feed histograms (Net.ZstdFilter.*), so none of them is kept.

use std::rc::Rc;

use super::filter_source_stream::{Filter, FilterSourceStream};
use super::source_stream::SourceStream;
use super::source_stream_type::SourceStreamType;
use crate::base::io_buffer::IoBuffer;
use crate::base::net_errors::{
    ERR_CONTENT_DECODING_FAILED, ERR_ZSTD_WINDOW_SIZE_TOO_BIG, NetError,
};
use apiclient_compression::zstd::ErrorCode;
use apiclient_compression::zstd::decompress::zstd_decompress::{DCtx, InBuffer, OutBuffer};

/// The window a stream without a dictionary may use: 2^23, the 8 MB RFC 9659 §3 lets a decoder limit
/// `zstd` to.
const WINDOW_LOG_MAX: u32 = 23;
/// With a shared dictionary the window may grow to 1.25 times the dictionary, up to 2^27 (128 MB).
const WINDOW_LOG_MAX_WITH_DICTIONARY: u32 = 27;

/// base::bits::Log2Ceiling: the smallest k with 2^k at least `n`, 0 for 0 and 1.
fn log2_ceiling(n: u32) -> u32 {
    if n <= 1 {
        0
    } else {
        32 - (n - 1).leading_zeros()
    }
}

/// ZstdSourceStream's decoding.
pub struct ZstdFilter {
    dctx: DCtx,
}

impl ZstdFilter {
    /// A decoder with ZSTD_d_windowLogMax set, and `dictionary` loaded by reference as raw content.
    fn new(dictionary: Option<Rc<[u8]>>) -> Self {
        let window_log_max = match &dictionary {
            None => WINDOW_LOG_MAX,
            // clamp(dictionary size * 1.25, 8MB, 128MB), computed as `* 5 / 4`
            // (https://github.com/httpwg/http-extensions/issues/2754).
            Some(d) => {
                let scaled = u32::try_from(d.len() * 5 / 4)
                    .expect("a shared dictionary is far smaller than 4 GB");
                log2_ceiling(scaled).clamp(WINDOW_LOG_MAX, WINDOW_LOG_MAX_WITH_DICTIONARY)
            }
        };
        let mut dctx = DCtx::new();
        dctx.set_window_log_max(window_log_max)
            .expect("windowLogMax 23 to 27 is within its bounds");
        if let Some(dictionary) = dictionary {
            dctx.load_dictionary_raw_content(dictionary);
        }
        Self { dctx }
    }
}

impl Filter for ZstdFilter {
    fn filter_data(
        &mut self,
        output_buffer: &IoBuffer,
        output_buffer_size: usize,
        input_buffer: &IoBuffer,
        input_buffer_size: usize,
        consumed_bytes: &mut usize,
        _upstream_eof_reached: bool,
    ) -> Result<usize, NetError> {
        let input_span = input_buffer.span();
        let mut output_span = output_buffer.span_mut();
        let mut input = InBuffer {
            src: &input_span[..input_buffer_size],
            pos: 0,
        };
        let mut output = OutBuffer {
            dst: &mut output_span[..output_buffer_size],
            pos: 0,
        };

        // FilterSourceStream lets a filter answer 0 bytes only once it consumed all its input, while zstd may
        // consume input without output (a skippable frame, or a frame header before the next frame). So
        // decoding goes on until there is output, the input is consumed, or nothing moves.
        let mut result;
        loop {
            let prev_input_pos = input.pos;
            result = self.dctx.decompress_stream(&mut output, &mut input);
            if result.is_err() || (input.pos == prev_input_pos && output.pos == 0) {
                break;
            }
            if !(output.pos == 0 && input.pos < input_buffer_size) {
                break;
            }
        }
        *consumed_bytes = input.pos;

        if let Err(e) = result {
            return Err(if e == ErrorCode::FrameParameterWindowTooLarge {
                ERR_ZSTD_WINDOW_SIZE_TOO_BIG
            } else {
                ERR_CONTENT_DECODING_FAILED
            });
        }
        // No output with input left: zstd made no progress, which the contract above cannot answer.
        if output.pos == 0 && input.pos < input_buffer_size {
            return Err(ERR_CONTENT_DECODING_FAILED);
        }
        // A frame cut short at the upstream's end only changes the status Chrome counts; its output stands.
        Ok(output.pos)
    }

    fn type_as_string(&self) -> String {
        "ZSTD".to_owned()
    }
}

/// CreateZstdSourceStream.
pub fn create_zstd_source_stream(previous: Rc<dyn SourceStream>) -> Rc<dyn SourceStream> {
    FilterSourceStream::new(SourceStreamType::Zstd, previous, ZstdFilter::new(None))
}

/// CreateZstdSourceStreamWithDictionary: `dictionary` is a raw-content dictionary (Compression Dictionary
/// Transport's `dcz`), shared with the decoder for its life.
pub fn create_zstd_source_stream_with_dictionary(
    previous: Rc<dyn SourceStream>,
    dictionary: Rc<[u8]>,
) -> Rc<dyn SourceStream> {
    FilterSourceStream::new(
        SourceStreamType::Zstd,
        previous,
        ZstdFilter::new(Some(dictionary)),
    )
}

#[cfg(test)]
mod tests {
    use super::log2_ceiling;

    #[test]
    fn log2_ceiling_values() {
        assert_eq!(
            [0, 1, 2, 3, 4, 5, 1 << 23, (1 << 23) + 1].map(log2_ceiling),
            [0, 0, 1, 2, 2, 3, 23, 24]
        );
    }
}
