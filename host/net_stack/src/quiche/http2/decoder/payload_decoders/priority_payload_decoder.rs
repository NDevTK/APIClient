//! quiche/http2/decoder/payload_decoders/priority_payload_decoder.cc at 0b2bc13f: decodes the payload of a PRIORITY frame
//! (RFC 9113 §6.3 PRIORITY), exactly one Http2PriorityFields.

use crate::quiche::http2::core::http2_constants::Http2FrameType;
use crate::quiche::http2::core::http2_structures::Http2PriorityFields;
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::decoder::frame_decoder_state::FrameDecoderState;
use crate::quiche::http2::decoder::http2_frame_decoder_listener::Http2FrameDecoderListener;

#[derive(Default)]
pub struct PriorityPayloadDecoder {
    priority_fields: Http2PriorityFields,
}

impl PriorityPayloadDecoder {
    pub fn start_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        let frame_header = *state.frame_header();
        let total_length = frame_header.payload_length as usize;
        debug_assert_eq!(Http2FrameType::PRIORITY, frame_header.r#type);
        debug_assert!(db.remaining() <= total_length);
        debug_assert_eq!(0, frame_header.flags);

        state.initialize_remainders();
        let status =
            state.start_decoding_structure_in_payload(&mut self.priority_fields, listener, db);
        self.handle_status(state, listener, status)
    }

    pub fn resume_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        debug_assert_eq!(Http2FrameType::PRIORITY, state.frame_header().r#type);
        debug_assert!(db.remaining() <= state.frame_header().payload_length as usize);
        let status =
            state.resume_decoding_structure_in_payload(&mut self.priority_fields, listener, db);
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
                listener.on_priority_frame(&frame_header, &self.priority_fields);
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
