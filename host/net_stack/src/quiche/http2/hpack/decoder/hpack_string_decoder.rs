//! quiche/http2/hpack/decoder/hpack_string_decoder.h at 0b2bc13f: decodes an HPACK string literal (RFC 7541 §5.2
//! String Literal Representation), its H bit and 7-bit-prefix length and then its bytes, resumably across
//! buffers. The bytes go to the listener as they arrive, still Huffman encoded where the H bit says so.

use std::ops::ControlFlow;

use super::hpack_string_decoder_listener::HpackStringDecoderListener;
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::hpack::varint::hpack_varint_decoder::HpackVarintDecoder;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StringDecoderState {
    #[default]
    StartDecodingLength,
    DecodingString,
    ResumeDecodingLength,
}

#[derive(Default)]
pub struct HpackStringDecoder {
    length_decoder: HpackVarintDecoder,
    /// The encoded bytes not yet given to the listener.
    remaining: usize,
    state: StringDecoderState,
    huffman_encoded: bool,
}

impl HpackStringDecoder {
    /// Starts decoding a string at `db`'s cursor.
    pub fn start<L: HpackStringDecoderListener + ?Sized>(
        &mut self,
        db: &mut DecodeBuffer<'_>,
        cb: &mut L,
    ) -> DecodeStatus {
        // A length below 127 fits in the first byte; when the whole string is in the buffer too, it is decoded
        // without touching the state.
        if db.has_data() && (db.cursor()[0] & 0x7f) != 0x7f {
            let h_and_prefix = db.decode_uint8();
            let length = usize::from(h_and_prefix & 0x7f);
            let huffman_encoded = (h_and_prefix & 0x80) == 0x80;
            cb.on_string_start(huffman_encoded, length);
            if length <= db.remaining() {
                cb.on_string_data(&db.cursor()[..length]);
                db.advance_cursor(length);
                cb.on_string_end();
                return DecodeStatus::DecodeDone;
            }
            self.huffman_encoded = huffman_encoded;
            self.remaining = length;
            self.state = StringDecoderState::DecodingString;
            return self.resume(db, cb);
        }
        // The length is not in the buffer, or takes more than one byte.
        self.state = StringDecoderState::StartDecodingLength;
        self.resume(db, cb)
    }

    /// Continues after `start` or `resume` returned DecodeInProgress.
    pub fn resume<L: HpackStringDecoderListener + ?Sized>(
        &mut self,
        db: &mut DecodeBuffer<'_>,
        cb: &mut L,
    ) -> DecodeStatus {
        loop {
            match self.state {
                StringDecoderState::StartDecodingLength => {
                    if let ControlFlow::Break(status) = self.start_decoding_length(db, cb) {
                        return status;
                    }
                    // The length is decoded; the string most often follows in the same buffer.
                    return self.decode_string(db, cb);
                }
                StringDecoderState::DecodingString => return self.decode_string(db, cb),
                StringDecoderState::ResumeDecodingLength => {
                    if let ControlFlow::Break(status) = self.resume_decoding_length(db, cb) {
                        return status;
                    }
                }
            }
        }
    }

    /// Continues when the length is decoded, else breaks with the length decoder's status, having set the
    /// state to resume from.
    fn start_decoding_length<L: HpackStringDecoderListener + ?Sized>(
        &mut self,
        db: &mut DecodeBuffer<'_>,
        cb: &mut L,
    ) -> ControlFlow<DecodeStatus> {
        if db.empty() {
            self.state = StringDecoderState::StartDecodingLength;
            return ControlFlow::Break(DecodeStatus::DecodeInProgress);
        }
        let h_and_prefix = db.decode_uint8();
        self.huffman_encoded = (h_and_prefix & 0x80) == 0x80;
        let status = self.length_decoder.start(h_and_prefix, 7, db);
        if status == DecodeStatus::DecodeDone {
            return self.on_string_start(cb);
        }
        // For DecodeInProgress; after a DecodeError nothing resumes.
        self.state = StringDecoderState::ResumeDecodingLength;
        ControlFlow::Break(status)
    }

    /// As start_decoding_length, for a length begun in an earlier buffer.
    fn resume_decoding_length<L: HpackStringDecoderListener + ?Sized>(
        &mut self,
        db: &mut DecodeBuffer<'_>,
        cb: &mut L,
    ) -> ControlFlow<DecodeStatus> {
        debug_assert_eq!(self.state, StringDecoderState::ResumeDecodingLength);
        let status = self.length_decoder.resume(db);
        if status == DecodeStatus::DecodeDone {
            self.state = StringDecoderState::DecodingString;
            return self.on_string_start(cb);
        }
        ControlFlow::Break(status)
    }

    /// Tells the listener the string's length, or breaks with DecodeError for a length past 2^32 - 1, which the
    /// layers above refuse anyway and which might not fit a 32-bit usize.
    fn on_string_start<L: HpackStringDecoderListener + ?Sized>(
        &mut self,
        cb: &mut L,
    ) -> ControlFlow<DecodeStatus> {
        let Ok(length) = u32::try_from(self.length_decoder.value()) else {
            return ControlFlow::Break(DecodeStatus::DecodeError);
        };
        self.remaining = length as usize;
        cb.on_string_start(self.huffman_encoded, self.remaining);
        ControlFlow::Continue(())
    }

    /// Gives the listener the part of the string in `db`, and ends the string when it is all given.
    fn decode_string<L: HpackStringDecoderListener + ?Sized>(
        &mut self,
        db: &mut DecodeBuffer<'_>,
        cb: &mut L,
    ) -> DecodeStatus {
        let len = self.remaining.min(db.remaining());
        if len > 0 {
            cb.on_string_data(&db.cursor()[..len]);
            db.advance_cursor(len);
            self.remaining -= len;
        }
        if self.remaining == 0 {
            cb.on_string_end();
            return DecodeStatus::DecodeDone;
        }
        self.state = StringDecoderState::DecodingString;
        DecodeStatus::DecodeInProgress
    }
}
