//! quiche/http2/decoder/payload_decoders/unknown_payload_decoder.cc at 0b2bc13f: passes the payload of a frame
//! of an unknown type to the listener, which RFC 9113 §4.1 Frame Format has an endpoint ignore.

use crate::quiche::http2::core::http2_constants::is_supported_http2_frame_type;
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::decoder::frame_decoder_state::FrameDecoderState;
use crate::quiche::http2::decoder::http2_frame_decoder_listener::Http2FrameDecoderListener;

#[derive(Default)]
pub struct UnknownPayloadDecoder;

impl UnknownPayloadDecoder {
    pub fn start_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        let frame_header = *state.frame_header();
        debug_assert!(
            !is_supported_http2_frame_type(u32::from(frame_header.r#type.0)),
            "{frame_header}"
        );
        debug_assert!(db.remaining() <= frame_header.payload_length as usize);
        state.initialize_remainders();
        listener.on_unknown_start(&frame_header);
        self.resume_decoding_payload(state, listener, db)
    }

    pub fn resume_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        debug_assert!(
            !is_supported_http2_frame_type(u32::from(state.frame_header().r#type.0)),
            "{}",
            state.frame_header()
        );
        debug_assert!(state.remaining_payload() <= state.frame_header().payload_length as usize);
        debug_assert!(db.remaining() <= state.remaining_payload());
        let avail = db.remaining();
        if avail > 0 {
            listener.on_unknown_payload(&db.cursor()[..avail]);
            db.advance_cursor(avail);
            state.consume_payload(avail);
        }
        if state.remaining_payload() == 0 {
            listener.on_unknown_end();
            return DecodeStatus::DecodeDone;
        }
        DecodeStatus::DecodeInProgress
    }
}
