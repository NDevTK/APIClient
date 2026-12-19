//! quiche/http2/core/spdy_headers_handler_interface.h at 0b2bc13f: what accepts a decoded field block (RFC 9113
//! §4.3 Field Section Compression and Decompression), the HpackDecoderAdapter's output.

pub trait SpdyHeadersHandlerInterface {
    /// A block begins, once per block however many CONTINUATION frames carry it.
    fn on_header_block_start(&mut self);

    /// A header field, in block order; each value of a repeated name is its own call.
    fn on_header(&mut self, key: &[u8], value: &[u8]);

    /// The block ended (the frame that carried its END_HEADERS flag) and decoded without error.
    /// `uncompressed_header_bytes` counts its names' and values' bytes, `compressed_header_bytes` its HPACK bytes.
    fn on_header_block_end(
        &mut self,
        uncompressed_header_bytes: usize,
        compressed_header_bytes: usize,
    );
}
