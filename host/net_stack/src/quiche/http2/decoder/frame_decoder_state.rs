//! quiche/http2/decoder/frame_decoder_state.cc at ac027f30: the state every payload decoder shares: the frame
//! header just decoded, how much of the payload and of its trailing padding remain, and the decoder of fixed-size
//! structures that may be split across buffers.
//!
//! The listener is not held here: each call that reports to it takes it, as Http2FrameDecoder::decode_frame
//! does (http2_frame_decoder_listener.rs).

use super::decode_buffer::DecodeBuffer;
use super::decode_http2_structures::DoDecode;
use super::decode_status::DecodeStatus;
use super::http2_frame_decoder_listener::Http2FrameDecoderListener;
use super::http2_structure_decoder::Http2StructureDecoder;
use crate::quiche::http2::core::http2_constants::Http2FrameType;
use crate::quiche::http2::core::http2_structures::Http2FrameHeader;

#[derive(Default)]
pub struct FrameDecoderState {
    pub(in crate::quiche::http2) frame_header: Http2FrameHeader,
    /// The payload bytes left to decode; once ReadPadLength has run, the trailing padding is not counted.
    pub(in crate::quiche::http2) remaining_payload: u32,
    /// The trailing padding left to skip, set by ReadPadLength.
    pub(in crate::quiche::http2) remaining_padding: u32,
    pub(in crate::quiche::http2) structure_decoder: Http2StructureDecoder,
}

impl FrameDecoderState {
    /// The most recently decoded frame header.
    pub fn frame_header(&self) -> &Http2FrameHeader {
        &self.frame_header
    }

    /// Decodes a structure in the payload, reducing the remaining payload by what it consumes. DecodeError (after
    /// on_frame_size_error) when the payload ends before the structure; DecodeInProgress when the buffer does.
    pub fn start_decoding_structure_in_payload<S: DoDecode>(
        &mut self,
        out: &mut S,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        let status = self.structure_decoder.start_with_remaining_payload(
            out,
            db,
            &mut self.remaining_payload,
        );
        if status != DecodeStatus::DecodeError {
            return status;
        }
        self.report_frame_size_error(listener)
    }

    /// Resumes a structure split across buffers; the results are as for start_decoding_structure_in_payload.
    pub fn resume_decoding_structure_in_payload<S: DoDecode>(
        &mut self,
        out: &mut S,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        if self.structure_decoder.resume_with_remaining_payload(
            out,
            db,
            &mut self.remaining_payload,
        ) {
            DecodeStatus::DecodeDone
        } else if self.remaining_payload > 0 {
            DecodeStatus::DecodeInProgress
        } else {
            self.report_frame_size_error(listener)
        }
    }

    /// Sets the remaining payload to the whole payload and the remaining padding to zero, which
    /// remaining_total_payload relies on for frames without padding.
    pub fn initialize_remainders(&mut self) {
        self.remaining_payload = self.frame_header.payload_length;
        self.remaining_padding = 0;
    }

    /// The payload left to decode, trailing padding included.
    pub fn remaining_total_payload(&self) -> usize {
        debug_assert!(
            self.is_paddable() || self.remaining_padding == 0,
            "{}",
            self.frame_header
        );
        self.remaining_payload as usize + self.remaining_padding as usize
    }

    /// The payload left to decode, trailing padding (and, once read, the Pad Length field) excluded.
    pub fn remaining_payload(&self) -> usize {
        self.remaining_payload as usize
    }

    /// As remaining_total_payload, for a frame type that can be padded.
    pub fn remaining_payload_and_padding(&self) -> usize {
        debug_assert!(self.is_paddable(), "{}", self.frame_header);
        self.remaining_payload as usize + self.remaining_padding as usize
    }

    pub fn remaining_padding(&self) -> u32 {
        debug_assert!(self.is_paddable(), "{}", self.frame_header);
        self.remaining_padding
    }

    /// How much of the remaining payload `db` holds.
    pub fn available_payload(&self, db: &DecodeBuffer<'_>) -> usize {
        db.min_length_remaining(self.remaining_payload as usize)
    }

    /// How much of the remaining payload and padding `db` holds, for a frame type that can be padded.
    pub fn available_payload_and_padding(&self, db: &DecodeBuffer<'_>) -> usize {
        debug_assert!(self.is_paddable(), "{}", self.frame_header);
        db.min_length_remaining(self.remaining_payload as usize + self.remaining_padding as usize)
    }

    /// How much of the padding not yet skipped `db` holds; only once the payload is all decoded.
    pub fn available_padding(&self, db: &DecodeBuffer<'_>) -> usize {
        debug_assert!(self.is_paddable(), "{}", self.frame_header);
        debug_assert_eq!(self.remaining_payload, 0);
        db.min_length_remaining(self.remaining_padding as usize)
    }

    /// Accounts for `amount` bytes of variable-length payload a decoder has passed to the listener; fixed-size
    /// structures and padding are accounted for where they are decoded.
    pub fn consume_payload(&mut self, amount: usize) {
        debug_assert!(
            amount <= self.remaining_payload as usize,
            "amount {amount} <= remaining_payload_ {}",
            self.remaining_payload
        );
        self.remaining_payload -= amount as u32;
    }

    /// Reads the Pad Length field, always the payload's first byte, and splits the rest of the payload into
    /// payload and padding (RFC 9113 §6.1 DATA). DecodeError (after on_padding_too_long) when the padding does
    /// not fit, or when the payload is empty; DecodeInProgress when `db` is empty but the payload is not.
    pub fn read_pad_length(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
        report_pad_length: bool,
    ) -> DecodeStatus {
        debug_assert!(self.is_paddable());
        debug_assert!(self.frame_header.is_padded());
        let total_payload = self.frame_header.payload_length;
        debug_assert_eq!(total_payload, self.remaining_payload);
        debug_assert_eq!(0, self.remaining_padding);

        if db.has_data() {
            let pad_length = u32::from(db.decode_uint8());
            let total_padding = pad_length + 1;
            if total_padding <= total_payload {
                self.remaining_padding = pad_length;
                self.remaining_payload = total_payload - total_padding;
                if report_pad_length {
                    listener.on_pad_length(pad_length as usize);
                }
                return DecodeStatus::DecodeDone;
            }
            let missing_length = total_padding - total_payload;
            // The rest of the (invalid) payload, less the Pad Length field, so the frame can be skipped.
            self.remaining_payload = total_payload - 1;
            self.remaining_padding = 0;
            listener.on_padding_too_long(&self.frame_header, missing_length as usize);
            return DecodeStatus::DecodeError;
        }

        if total_payload == 0 {
            self.remaining_payload = 0;
            self.remaining_padding = 0;
            listener.on_padding_too_long(&self.frame_header, 1);
            return DecodeStatus::DecodeError;
        }
        DecodeStatus::DecodeInProgress
    }

    /// Skips trailing padding, once the payload is all decoded, without checking that it is zero; true when all
    /// of it has been skipped.
    pub fn skip_padding(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> bool {
        debug_assert_eq!(self.remaining_payload, 0);
        debug_assert!(self.is_paddable(), "header: {}", self.frame_header);
        debug_assert!(
            self.remaining_padding == 0 || self.frame_header.is_padded(),
            "remaining_padding_={}, header: {}",
            self.remaining_padding,
            self.frame_header
        );
        let avail = self.available_padding(db);
        if avail > 0 {
            listener.on_padding(&db.cursor()[..avail]);
            db.advance_cursor(avail);
            self.remaining_padding -= avail as u32;
        }
        self.remaining_padding == 0
    }

    pub fn report_frame_size_error(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
    ) -> DecodeStatus {
        listener.on_frame_size_error(&self.frame_header);
        DecodeStatus::DecodeError
    }

    pub(super) fn start_decoding_frame_header(&mut self, db: &mut DecodeBuffer<'_>) -> bool {
        self.structure_decoder.start(&mut self.frame_header, db)
    }

    pub(super) fn resume_decoding_frame_header(&mut self, db: &mut DecodeBuffer<'_>) -> bool {
        self.structure_decoder.resume(&mut self.frame_header, db)
    }

    /// Clears the flags not in `valid_flags`.
    pub(super) fn retain_flags(&mut self, valid_flags: u8) {
        self.frame_header.retain_flags(valid_flags);
    }

    /// Clears every flag, for frame types that define none.
    pub(super) fn clear_flags(&mut self) {
        self.frame_header.flags = 0;
    }

    fn is_paddable(&self) -> bool {
        let t = self.frame_header.r#type;
        t == Http2FrameType::DATA
            || t == Http2FrameType::HEADERS
            || t == Http2FrameType::PUSH_PROMISE
    }
}
