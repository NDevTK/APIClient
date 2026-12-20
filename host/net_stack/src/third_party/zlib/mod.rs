//! Chromium 155.0.8059.84's third_party/zlib (zlib 1.3.2, revision 09a1572a as README.chromium records), the
//! decompression half that net/filter's GzipSourceStream links: inflate with the zlib and raw wrappers, its
//! decoding tables and Adler-32. The tree mirrors zlib's: Chrome's x86-64 and ARM builds compile
//! contrib/optimizations/inflate.c and inffast_chunk.c in place of inflate.c and inffast.c (BUILD.gn's
//! zlib_data_chunk_simd), so those are what is ported.
//!
//! Not ported, because no caller here reaches them: deflate, the gzip wrapper inside inflate (windowBits above
//! 15; GZipHeader reads gzip's header itself), inflateBack, inflateSync, inflateSetDictionary, inflatePrime,
//! inflateCopy, inflateMark and the gz* file functions.

pub mod adler32;
pub mod contrib;
pub mod inftrees;

#[cfg(test)]
mod infcover_test;
#[cfg(test)]
mod inflate_test;

// zlib.h's return codes, as inflate() answers them.

pub const Z_OK: i32 = 0;
pub const Z_STREAM_END: i32 = 1;
pub const Z_NEED_DICT: i32 = 2;
pub const Z_STREAM_ERROR: i32 = -2;
pub const Z_DATA_ERROR: i32 = -3;
pub const Z_BUF_ERROR: i32 = -5;

/// Z_DEFLATED: the one compression method a zlib header names.
pub const Z_DEFLATED: u32 = 8;

/// MAX_WBITS: a 32 KiB window.
pub const MAX_WBITS: i32 = 15;
