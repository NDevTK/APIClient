//! Chromium 159.0.8154.112's third_party/zstd (zstd at 10da6ba6, the revision DEPS pins): the decompression half
//! net/filter's ZstdSourceStream links, ported. The tree mirrors zstd's src/lib: common/ and decompress/.
//!
//! Chrome's BUILD.gn compiles the decoder with ZSTD_STRIP_ERROR_STRINGS and no legacy formats. The port is that
//! decoder as zstd's own build macros HUF_FORCE_DECOMPRESS_X1, HUF_DISABLE_FAST_DECODE and
//! ZSTD_FORCE_DECOMPRESS_SEQUENCES_SHORT configure it: the two-symbol Huffman tables, the fast four-stream loops
//! (and their x86-64 assembly) and the prefetching sequence decoder are speed paths over the same bitstreams.
//! The fast Huffman loops differ in one observable way: they do not check that each stream ends exactly, which
//! RFC 8878 §4.2.2 Huffman-Coded Streams requires; that difference is unmeasured in Chrome, so the port follows
//! the RFC, as Chrome's own fallback loop does.
//!
//! Not ported, because ZstdSourceStream reaches none of them: compression, the bufferless and one-shot entry
//! points other than the streaming one, the magicless format, the stable output buffer, multiple dictionaries,
//! the dictionary format with entropy tables (Chrome loads raw content only), the custom allocator and trace
//! hooks.

pub mod common;
pub mod decompress;

/// ZSTD_ErrorCode (zstd_errors.h), the codes this decoder returns; a failing call answers one in place of a
/// size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum ErrorCode {
    Generic = 1,
    PrefixUnknown = 10,
    FrameParameterUnsupported = 14,
    FrameParameterWindowTooLarge = 16,
    CorruptionDetected = 20,
    ChecksumWrong = 22,
    LiteralsHeaderWrong = 24,
    DictionaryCorrupted = 30,
    DictionaryWrong = 32,
    TableLogTooLarge = 44,
    MaxSymbolValueTooLarge = 46,
    MaxSymbolValueTooSmall = 48,
    DstSizeTooSmall = 70,
    SrcSizeWrong = 72,
    NoForwardProgressDestFull = 80,
    NoForwardProgressInputEmpty = 82,
}

/// A size, or the error ZSTD_isError would find in its place.
pub type ZstdResult<T> = Result<T, ErrorCode>;
