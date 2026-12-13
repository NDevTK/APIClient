//! quiche/http2/decoder/payload_decoders/ping_payload_decoder.cc at 0b2bc13f: decodes the payload of a PING frame
//! (RFC 9113 §6.7 PING), exactly one Http2PingFields.

use crate::quiche::http2::core::http2_constants::{Http2FrameFlag, Http2FrameType};
use crate::quiche::http2::core::http2_structures::{Http2PingFields, Http2Structure};
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_http2_structures::do_decode;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::decoder::frame_decoder_state::FrameDecoderState;
use crate::quiche::http2::decoder::http2_frame_decoder_listener::Http2FrameDecoderListener;

#[derive(Default)]
pub struct PingPayloadDecoder {
    ping_fields: Http2PingFields,
}

impl PingPayloadDecoder {
    pub fn start_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        let frame_header = *state.frame_header();
        let total_length = frame_header.payload_length as usize;
        debug_assert_eq!(Http2FrameType::PING, frame_header.r#type);
        debug_assert!(db.remaining() <= total_length);
        debug_assert_eq!(0, frame_header.flags & !(Http2FrameFlag::ACK));
        // A whole, correctly sized payload in the buffer is reported from the buffer, with no copy into the
        // structure decoder.
        if db.remaining() == Http2PingFields::ENCODED_SIZE
            && total_length == Http2PingFields::ENCODED_SIZE
        {
            let mut ping = Http2PingFields::default();
            do_decode(&mut ping, db);
            if frame_header.is_ack() {
                listener.on_ping_ack(&frame_header, &ping);
            } else {
                listener.on_ping(&frame_header, &ping);
            }
            return DecodeStatus::DecodeDone;
        }
        state.initialize_remainders();
        let status = state.start_decoding_structure_in_payload(&mut self.ping_fields, listener, db);
        self.handle_status(state, listener, status)
    }

    pub fn resume_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        debug_assert_eq!(Http2FrameType::PING, state.frame_header().r#type);
        debug_assert!(db.remaining() <= state.frame_header().payload_length as usize);
        let status =
            state.resume_decoding_structure_in_payload(&mut self.ping_fields, listener, db);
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
                if frame_header.is_ack() {
                    listener.on_ping_ack(&frame_header, &self.ping_fields);
                } else {
                    listener.on_ping(&frame_header, &self.ping_fields);
                }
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
