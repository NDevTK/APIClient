//! The decoders of compressed bytes the host's sandboxed processes share: a network reply's content codings
//! (net_stack's filter/) and what an image or a font file holds compressed; and deflate, for a WebSocket's messages.
//! Each is a port of the library Chrome 159.0.8154.112 builds, in a tree that mirrors that library's. They hold no
//! state outside the caller's and make no OS call, and none runs in the trusted zone.

pub mod brotli;
pub mod zlib;
pub mod zstd;
