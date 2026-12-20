//! Chromium's contrib/optimizations: inflate.c and inffast_chunk.c, whose chunked copies are a speed choice that
//! writes the bytes inflate.c and inffast.c write. Here every copy is a slice copy.

mod inffast_chunk;
pub mod inflate;
