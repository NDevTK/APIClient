//! quiche/http2/decoder/payload_decoders/continuation_payload_decoder.cc at 0b2bc13f: decodes the payload of a
//! CONTINUATION frame (RFC 9113 §6.10 CONTINUATION), all of it an HPACK fragment.

use crate::quiche::http2::core::http2_constants::{Http2FrameFlag, Http2FrameType};
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::decoder::frame_decoder_state::FrameDecoderState;
use crate::quiche::http2::decoder::http2_frame_decoder_listener::Http2FrameDecoderListener;

#[derive(Default)]
pub struct ContinuationPayloadDecoder;

impl ContinuationPayloadDecoder {
    pub fn start_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        let frame_header = *state.frame_header();
        debug_assert_eq!(Http2FrameType::CONTINUATION, frame_header.r#type);
        debug_assert!(db.remaining() <= frame_header.payload_length as usize);
        debug_assert_eq!(0, frame_header.flags & !Http2FrameFlag::END_HEADERS);
        state.initialize_remainders();
        listener.on_continuation_start(&frame_header);
        self.resume_decoding_payload(state, listener, db)
    }

    pub fn resume_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        debug_assert_eq!(Http2FrameType::CONTINUATION, state.frame_header().r#type);
        debug_assert!(state.remaining_payload() <= state.frame_header().payload_length as usize);
        debug_assert!(db.remaining() <= state.remaining_payload());
        let avail = db.remaining();
        if avail > 0 {
            listener.on_hpack_fragment(&db.cursor()[..avail]);
            db.advance_cursor(avail);
            state.consume_payload(avail);
        }
        if state.remaining_payload() == 0 {
            listener.on_continuation_end();
            return DecodeStatus::DecodeDone;
        }
        DecodeStatus::DecodeInProgress
    }
}
