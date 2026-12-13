//! quiche/http2/hpack/decoder/hpack_decoder.cc at 0b2bc13f: decodes HPACK blocks into header lists (RFC 7541 §3
//! Header Block Decoding). HpackBlockDecoder splits a block into entry parts, HpackWholeEntryBuffer assembles
//! them into whole entries, and HpackDecoderState resolves those against the tables for the listener.
//!
//! The listener is borrowed by each call, where quiche's decoder keeps a pointer to it.

use super::hpack_block_decoder::HpackBlockDecoder;
use super::hpack_decoder_listener::HpackDecoderListener;
use super::hpack_decoder_state::HpackDecoderState;
use super::hpack_decoding_error::{HpackDecodingError, hpack_decoding_error_to_string};
use super::hpack_whole_entry_buffer::HpackWholeEntryBuffer;
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;

pub struct HpackDecoder {
    decoder_state: HpackDecoderState,
    entry_buffer: HpackWholeEntryBuffer,
    block_decoder: HpackBlockDecoder,
    /// The last error reported to the listener, or Ok; see report_error.
    error: HpackDecodingError,
}

impl HpackDecoder {
    /// `max_string_size` is the longest on-the-wire string accepted (RFC 7541 §5.2 String Literal Representation),
    /// a defence against memory exhaustion: HTTP/2 lets a decoder refuse header lists of any size.
    pub fn new(max_string_size: usize) -> Self {
        Self {
            decoder_state: HpackDecoderState::default(),
            entry_buffer: HpackWholeEntryBuffer::new(max_string_size),
            block_decoder: HpackBlockDecoder::default(),
            error: HpackDecodingError::Ok,
        }
    }

    pub fn set_max_string_size_bytes(&mut self, max_string_size_bytes: usize) {
        self.entry_buffer
            .set_max_string_size_bytes(max_string_size_bytes);
    }

    /// Notes a SETTINGS_HEADER_TABLE_SIZE the peer acknowledged; see
    /// HpackDecoderState::apply_header_table_size_setting.
    pub fn apply_header_table_size_setting(&mut self, max_header_table_size: u32) {
        self.decoder_state
            .apply_header_table_size_setting(max_header_table_size);
    }

    pub fn get_current_header_table_size_setting(&self) -> usize {
        self.decoder_state.get_current_header_table_size_setting()
    }

    /// Prepares for a new block and announces it to `listener`; false when an earlier block failed.
    pub fn start_decoding_block(&mut self, listener: &mut dyn HpackDecoderListener) -> bool {
        if self.detect_error() {
            return false;
        }
        self.block_decoder.reset();
        self.decoder_state.on_header_block_start(listener);
        true
    }

    /// Decodes the fragment in `db`, some or all of the rest of the block, reporting the header fields it
    /// completes to `listener`; false when an error was detected in it or before it.
    pub fn decode_fragment(
        &mut self,
        db: &mut DecodeBuffer<'_>,
        listener: &mut dyn HpackDecoderListener,
    ) -> bool {
        if self.detect_error() {
            return false;
        }
        // Every part the block decoder reports lies in this input, against which unbuffered strings are read.
        let input = db.cursor();
        let status = {
            let mut state = self.decoder_state.with_listener(listener);
            let mut entry_buffer = self.entry_buffer.with_listener(&mut state, input);
            self.block_decoder.decode(db, &mut entry_buffer)
        };
        if status == DecodeStatus::DecodeError {
            self.report_error(self.block_decoder.error(), listener);
            return false;
        } else if self.detect_error() {
            return false;
        }
        // Between entries exactly when the fragment was decoded whole.
        debug_assert_eq!(
            self.block_decoder.before_entry(),
            status == DecodeStatus::DecodeDone,
            "{status:?}"
        );
        if !self.block_decoder.before_entry() {
            // The entry continues in the next fragment, after this input is gone.
            self.entry_buffer.buffer_strings_if_unbuffered(input);
        }
        true
    }

    /// Ends the block: announces the end of the header list to `listener` and returns true if the block ended
    /// between entries and decoded without error.
    pub fn end_decoding_block(&mut self, listener: &mut dyn HpackDecoderListener) -> bool {
        if self.detect_error() {
            return false;
        }
        if !self.block_decoder.before_entry() {
            self.report_error(HpackDecodingError::TruncatedBlock, listener);
            return false;
        }
        self.decoder_state.on_header_block_end(listener);
        // An error here was reported by the state.
        !self.detect_error()
    }

    /// Whether an error was ever detected, taking up one the state detected.
    pub fn detect_error(&mut self) -> bool {
        if self.error != HpackDecodingError::Ok {
            return true;
        }
        if self.decoder_state.error() != HpackDecodingError::Ok {
            self.error = self.decoder_state.error();
        }
        self.error != HpackDecodingError::Ok
    }

    pub fn get_dynamic_table_size(&self) -> usize {
        self.decoder_state.get_dynamic_table_size()
    }

    /// The last error reported to the listener, or Ok.
    pub fn error(&self) -> HpackDecodingError {
        self.error
    }

    /// The state, as quiche's tests reach it through HpackDecoderPeer.
    #[cfg(test)]
    pub(crate) fn decoder_state_mut_for_test(&mut self) -> &mut HpackDecoderState {
        &mut self.decoder_state
    }

    /// Reports `error` to `listener` if it is the first this decoder detected. The state may already have
    /// reported one in the same fragment, which the decoder has not yet taken up; quiche then reports both.
    fn report_error(&mut self, error: HpackDecodingError, listener: &mut dyn HpackDecoderListener) {
        if self.error == HpackDecodingError::Ok {
            self.error = error;
            listener.on_header_error_detected(hpack_decoding_error_to_string(error));
        }
    }
}
