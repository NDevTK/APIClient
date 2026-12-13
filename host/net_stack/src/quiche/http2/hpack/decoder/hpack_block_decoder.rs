//! quiche/http2/hpack/decoder/hpack_block_decoder.cc at 0b2bc13f: decodes the entries of an HPACK block (RFC 7541
//! §3.2 Header Block Decoding), fragment by fragment, reporting each to an HpackEntryDecoderListener. Tables and
//! string decoding are its listener's job.
//!
//! The listener is borrowed by each call to `decode`, where quiche's decoder keeps a pointer to it.

use super::hpack_decoding_error::HpackDecodingError;
use super::hpack_entry_decoder::HpackEntryDecoder;
use super::hpack_entry_decoder_listener::HpackEntryDecoderListener;
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;

pub struct HpackBlockDecoder {
    entry_decoder: HpackEntryDecoder,
    /// Whether the last fragment ended between entries.
    before_entry: bool,
}

impl Default for HpackBlockDecoder {
    fn default() -> Self {
        Self {
            entry_decoder: HpackEntryDecoder::default(),
            before_entry: true,
        }
    }
}

impl HpackBlockDecoder {
    /// Prepares for a new block.
    pub fn reset(&mut self) {
        self.before_entry = true;
    }

    /// Decodes the fragment in `db`: DecodeDone when it ends between entries, DecodeInProgress when it ends
    /// inside one, DecodeError for a bad entry.
    pub fn decode(
        &mut self,
        db: &mut DecodeBuffer<'_>,
        listener: &mut dyn HpackEntryDecoderListener,
    ) -> DecodeStatus {
        if !self.before_entry {
            match self.entry_decoder.resume(db, listener) {
                DecodeStatus::DecodeDone => self.before_entry = true,
                DecodeStatus::DecodeInProgress => {
                    debug_assert_eq!(0, db.remaining());
                    return DecodeStatus::DecodeInProgress;
                }
                DecodeStatus::DecodeError => return DecodeStatus::DecodeError,
            }
        }
        debug_assert!(self.before_entry);
        while db.has_data() {
            match self.entry_decoder.start(db, listener) {
                DecodeStatus::DecodeDone => {}
                DecodeStatus::DecodeInProgress => {
                    debug_assert_eq!(0, db.remaining());
                    self.before_entry = false;
                    return DecodeStatus::DecodeInProgress;
                }
                DecodeStatus::DecodeError => return DecodeStatus::DecodeError,
            }
        }
        debug_assert!(self.before_entry);
        DecodeStatus::DecodeDone
    }

    pub fn before_entry(&self) -> bool {
        self.before_entry
    }

    pub fn error(&self) -> HpackDecodingError {
        self.entry_decoder.error()
    }
}
