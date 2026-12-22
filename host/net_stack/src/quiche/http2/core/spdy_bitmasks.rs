//! quiche/http2/core/spdy_bitmasks.h at ac027f30: the masks of a frame header's fields (RFC 9113 §4.1 Frame
//! Format).

/// The Stream Identifier's 31 bits, without the reserved bit.
pub const STREAM_ID_MASK: u32 = 0x7fffffff;

/// The Length field's 24 bits.
pub const LENGTH_MASK: u32 = 0xffffff;
