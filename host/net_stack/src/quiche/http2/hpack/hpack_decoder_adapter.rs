//! quiche/http2/hpack/hpack_decoder_adapter.cc at ac027f30: decodes HPACK blocks (RFC 7541) with HpackDecoder for
//! a SpdyHeadersHandlerInterface, counting each block's encoded and decoded bytes, and refuses a fragment or a
//! block past the caller's limits (RFC 9113 §10.5.1 Limits on Field Block Size).
//!
//! The handler is borrowed by each call that can report to it. quiche's adapter instead keeps the pointer that
//! HandleControlFrameHeadersStart gives it until the block ends, and reports to its own NoOpHeadersHandler when it
//! has none; a caller with no use for the fields passes a handler that drops them.

use super::decoder::hpack_decoder::HpackDecoder;
use super::decoder::hpack_decoder_listener::HpackDecoderListener;
use super::decoder::hpack_decoding_error::HpackDecodingError;
use crate::quiche::http2::core::spdy_headers_handler_interface::SpdyHeadersHandlerInterface;
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;

/// The default bound on a fragment's length and on a string's (kMaxDecodeBufferSizeBytes).
const MAX_DECODE_BUFFER_SIZE_BYTES: usize = 32 * 1024;

/// The current block's counts, which quiche's ListenerAdapter keeps.
#[derive(Default)]
struct BlockCounts {
    /// The block's HPACK bytes received so far.
    total_hpack_bytes: usize,
    /// The bytes of the names and values of the block's fields decoded so far.
    current_header_block_uncompressed_bytes: usize,
}

/// quiche's ListenerAdapter: HpackDecoderListener calls, counted and passed on to the handler.
struct ListenerAdapter<'a> {
    counts: &'a mut BlockCounts,
    handler: &'a mut dyn SpdyHeadersHandlerInterface,
}

impl HpackDecoderListener for ListenerAdapter<'_> {
    fn on_header_list_start(&mut self) {
        *self.counts = BlockCounts::default();
        self.handler.on_header_block_start();
    }

    fn on_header(&mut self, name: &[u8], value: &[u8]) {
        self.counts.current_header_block_uncompressed_bytes += name.len() + value.len();
        self.handler.on_header(name, value);
    }

    fn on_header_list_end(&mut self) {
        self.handler.on_header_block_end(
            self.counts.current_header_block_uncompressed_bytes,
            self.counts.total_hpack_bytes,
        );
    }

    /// quiche only logs the message; the decoder keeps the error, which the adapter takes up.
    fn on_header_error_detected(&mut self, _error_message: &str) {}
}

pub struct HpackDecoderAdapter {
    counts: BlockCounts,
    hpack_decoder: HpackDecoder,
    /// The longest fragment accepted, and the longest string.
    max_decode_buffer_size_bytes: usize,
    /// The most HPACK bytes a block may have, or 0 for no limit.
    max_header_block_bytes: usize,
    /// Whether the current block's decoding has started: set by its first fragment, cleared when it ends whole.
    header_block_started: bool,
    /// The last error detected, or Ok.
    error: HpackDecodingError,
}

impl Default for HpackDecoderAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl HpackDecoderAdapter {
    pub fn new() -> Self {
        Self {
            counts: BlockCounts::default(),
            hpack_decoder: HpackDecoder::new(MAX_DECODE_BUFFER_SIZE_BYTES),
            max_decode_buffer_size_bytes: MAX_DECODE_BUFFER_SIZE_BYTES,
            max_header_block_bytes: 0,
            header_block_started: false,
            error: HpackDecodingError::Ok,
        }
    }

    /// Notes the acknowledgement of a SETTINGS_HEADER_TABLE_SIZE sent to the peer.
    pub fn apply_header_table_size_setting(&mut self, size_setting: u32) {
        self.hpack_decoder
            .apply_header_table_size_setting(size_setting);
    }

    /// The most recently applied SETTINGS_HEADER_TABLE_SIZE.
    pub fn get_current_header_table_size_setting(&self) -> usize {
        self.hpack_decoder.get_current_header_table_size_setting()
    }

    /// A block begins; its fragments follow. Optional: the first fragment starts the block's decoding.
    pub fn handle_control_frame_headers_start(&mut self) {
        debug_assert!(
            !self.header_block_started,
            "a block starts before the last one ended whole"
        );
    }

    /// Decodes the next fragment of the block, reporting the fields it completes to `handler`; the first fragment
    /// also reports the block's start. False when an error is detected, which error() names.
    pub fn handle_control_frame_headers_data(
        &mut self,
        headers_data: &[u8],
        handler: &mut dyn SpdyHeadersHandlerInterface,
    ) -> bool {
        let mut listener = ListenerAdapter {
            counts: &mut self.counts,
            handler,
        };
        if !self.header_block_started {
            self.header_block_started = true;
            if !self.hpack_decoder.start_decoding_block(&mut listener) {
                self.header_block_started = false;
                self.error = self.hpack_decoder.error();
                return false;
            }
        }
        if headers_data.is_empty() {
            return true;
        }
        if headers_data.len() > self.max_decode_buffer_size_bytes {
            self.error = HpackDecodingError::FragmentTooLong;
            return false;
        }
        listener.counts.total_hpack_bytes += headers_data.len();
        if self.max_header_block_bytes != 0
            && listener.counts.total_hpack_bytes > self.max_header_block_bytes
        {
            self.error = HpackDecodingError::CompressedHeaderSizeExceedsLimit;
            return false;
        }
        let mut db = DecodeBuffer::new(headers_data);
        let ok = self.hpack_decoder.decode_fragment(&mut db, &mut listener);
        debug_assert!(
            !ok || db.empty(),
            "a fragment decoded without error is consumed whole; remaining {}",
            db.remaining()
        );
        if !ok {
            self.error = self.hpack_decoder.error();
        }
        ok
    }

    /// The block's last fragment has been given: reports the block's end to `handler`. False when the block ended
    /// inside an entry or an error was detected, which error() names.
    pub fn handle_control_frame_headers_complete(
        &mut self,
        handler: &mut dyn SpdyHeadersHandlerInterface,
    ) -> bool {
        let mut listener = ListenerAdapter {
            counts: &mut self.counts,
            handler,
        };
        if !self.hpack_decoder.end_decoding_block(&mut listener) {
            self.error = self.hpack_decoder.error();
            return false;
        }
        self.header_block_started = false;
        true
    }

    /// The dynamic table's size, each entry with its 32 bytes of overhead (RFC 7541 §4.1 Calculating Table Size).
    pub fn get_dynamic_table_size(&self) -> usize {
        self.hpack_decoder.get_dynamic_table_size()
    }

    /// Bounds a fragment's length and a string's.
    pub fn set_max_decode_buffer_size_bytes(&mut self, max_decode_buffer_size_bytes: usize) {
        self.max_decode_buffer_size_bytes = max_decode_buffer_size_bytes;
        self.hpack_decoder
            .set_max_string_size_bytes(max_decode_buffer_size_bytes);
    }

    /// Bounds a block's HPACK bytes; 0 removes the bound.
    pub fn set_max_header_block_bytes(&mut self, max_header_block_bytes: usize) {
        self.max_header_block_bytes = max_header_block_bytes;
    }

    /// The last error detected, or Ok.
    pub fn error(&self) -> HpackDecodingError {
        self.error
    }

    /// The bytes of the names and values of the current block's fields decoded so far.
    pub fn current_header_block_uncompressed_bytes(&self) -> usize {
        self.counts.current_header_block_uncompressed_bytes
    }
}

/// HpackDecoderAdapterPeer's reads and calls.
#[cfg(test)]
impl HpackDecoderAdapter {
    /// Reports a field to `handler` as the decoder would.
    pub(crate) fn peer_handle_header_representation(
        &mut self,
        name: &[u8],
        value: &[u8],
        handler: &mut dyn SpdyHeadersHandlerInterface,
    ) {
        ListenerAdapter {
            counts: &mut self.counts,
            handler,
        }
        .on_header(name, value);
    }

    pub(crate) fn peer_decoder_tables(
        &mut self,
    ) -> &mut super::decoder::hpack_decoder_tables::HpackDecoderTables {
        self.hpack_decoder
            .decoder_state_mut_for_test()
            .decoder_tables_mut_for_test()
    }
}
