//! third_party/brotli at google/brotli cfa184a997ac19454d5a3ae97f6d600aac2445a6, the revision Chrome 155's
//! README.chromium records: the decoder (dec/) and the parts of common/ it reads, ported file for file into a tree
//! that mirrors brotli's c/ directory.
//!
//! The port follows Chrome's build: BUILD.gn defines neither BROTLI_EXPERIMENTAL nor
//! BROTLI_EXTERNAL_DICTIONARY_DATA, so the shared dictionary is RFC 7932's words and transforms plus the raw
//! prefixes BrotliSourceStream attaches, and the decoder state is created with no parameter set, as
//! BrotliSourceStream and DecompressBrotliCert create it: no large window, and the ring buffer grown as the stream
//! needs.

pub mod common;
pub mod dec;

#[cfg(test)]
mod decode_test;
#[cfg(test)]
mod synth_test;
