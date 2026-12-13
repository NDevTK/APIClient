//! quiche/http2/decoder/payload_decoders/window_update_payload_decoder.cc at 0b2bc13f: decodes the payload of a WINDOW_UPDATE frame
//! (RFC 9113 §6.9 WINDOW_UPDATE), exactly one Http2WindowUpdateFields.

use crate::quiche::http2::core::http2_constants::Http2FrameType;
use crate::quiche::http2::core::http2_structures::{Http2Structure, Http2WindowUpdateFields};
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_http2_structures::do_decode;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::decoder::frame_decoder_state::FrameDecoderState;
use crate::quiche::http2::decoder::http2_frame_decoder_listener::Http2FrameDecoderListener;

#[derive(Default)]
pub struct WindowUpdatePayloadDecoder {
    window_update_fields: Http2WindowUpdateFields,
}

impl WindowUpdatePayloadDecoder {
    pub fn start_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        let frame_header = *state.frame_header();
        let total_length = frame_header.payload_length as usize;
        debug_assert_eq!(Http2FrameType::WINDOW_UPDATE, frame_header.r#type);
        debug_assert!(db.remaining() <= total_length);
        debug_assert_eq!(0, frame_header.flags);
        // A whole, correctly sized payload in the buffer is decoded without the structure decoder.
        if db.remaining() == Http2WindowUpdateFields::ENCODED_SIZE
            && total_length == Http2WindowUpdateFields::ENCODED_SIZE
        {
            do_decode(&mut self.window_update_fields, db);
            listener.on_window_update(
                &frame_header,
                self.window_update_fields.window_size_increment,
            );
            return DecodeStatus::DecodeDone;
        }
        state.initialize_remainders();
        let status =
            state.start_decoding_structure_in_payload(&mut self.window_update_fields, listener, db);
        self.handle_status(state, listener, status)
    }

    pub fn resume_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        debug_assert_eq!(Http2FrameType::WINDOW_UPDATE, state.frame_header().r#type);
        debug_assert!(db.remaining() <= state.frame_header().payload_length as usize);
        let status = state.resume_decoding_structure_in_payload(
            &mut self.window_update_fields,
            listener,
            db,
        );
        self.handle_status(state, listener, status)
    }

    fn handle_status(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        status: DecodeStatus,
    ) -> DecodeStatus {
        if status == DecodeStatus::DecodeDone {
            if state.remaining_payload() == 0 {
                let frame_header = *state.frame_header();
                listener.on_window_update(
                    &frame_header,
                    self.window_update_fields.window_size_increment,
                );
                return DecodeStatus::DecodeDone;
            }
            // The payload is too long.
            return state.report_frame_size_error(listener);
        }
        // More payload is to come, or the payload is too short and on_frame_size_error has been called.
        debug_assert!(
            (status == DecodeStatus::DecodeInProgress && state.remaining_payload() > 0)
                || (status == DecodeStatus::DecodeError && state.remaining_payload() == 0),
            "status={status}; remaining_payload={}",
            state.remaining_payload()
        );
        status
    }
}
