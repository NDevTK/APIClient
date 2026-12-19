//! quiche/http2/core/recording_headers_handler.cc at 0b2bc13f: a SpdyHeadersHandlerInterface that keeps the last
//! block it was given as an HttpHeaderBlock, a repeated name's values joined, with the block's byte counts.
//!
//! The handler quiche's constructor can wrap and forward to is not ported: only Http2TraceLogger passes one, and
//! net/spdy uses no trace logger.

use super::spdy_headers_handler_interface::SpdyHeadersHandlerInterface;
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;

#[derive(Default)]
pub struct RecordingHeadersHandler {
    block: HttpHeaderBlock,
    uncompressed_header_bytes: usize,
    compressed_header_bytes: usize,
}

impl RecordingHeadersHandler {
    /// The current block's fields, or the last block's once it ended.
    pub fn decoded_block(&self) -> &HttpHeaderBlock {
        &self.block
    }

    /// The last ended block's counts, 0 before any block ends.
    pub fn uncompressed_header_bytes(&self) -> usize {
        self.uncompressed_header_bytes
    }

    pub fn compressed_header_bytes(&self) -> usize {
        self.compressed_header_bytes
    }
}

impl SpdyHeadersHandlerInterface for RecordingHeadersHandler {
    fn on_header_block_start(&mut self) {
        self.block.clear();
    }

    fn on_header(&mut self, key: &[u8], value: &[u8]) {
        self.block.append_value_or_add_header(key, value);
    }

    fn on_header_block_end(
        &mut self,
        uncompressed_header_bytes: usize,
        compressed_header_bytes: usize,
    ) {
        self.uncompressed_header_bytes = uncompressed_header_bytes;
        self.compressed_header_bytes = compressed_header_bytes;
    }
}
