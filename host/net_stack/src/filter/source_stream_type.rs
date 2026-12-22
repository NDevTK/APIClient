//! Chromium net/filter/source_stream_type.h at 159.0.8154.112.

/// SourceStreamType: what a SourceStream decodes; kNone for one that passes its bytes through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceStreamType {
    Brotli,
    Deflate,
    Gzip,
    Zstd,
    Unknown,
    None,
}
