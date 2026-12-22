//! Chromium net/filter at 159.0.8154.112: the response body's content decoding, a chain of SourceStreams from the
//! body's bytes to the decoded ones, ported one component per file.

pub mod brotli_source_stream;
pub mod filter_source_stream;
pub mod gzip_header;
pub mod gzip_source_stream;
pub mod source_stream;
pub mod source_stream_type;
pub mod zstd_source_stream;

#[cfg(test)]
mod brotli_source_stream_unittest;
#[cfg(test)]
mod filter_source_stream_unittest;
#[cfg(test)]
mod gzip_source_stream_unittest;
#[cfg(test)]
pub(crate) mod mock_source_stream;
#[cfg(test)]
mod zstd_source_stream_unittest;
