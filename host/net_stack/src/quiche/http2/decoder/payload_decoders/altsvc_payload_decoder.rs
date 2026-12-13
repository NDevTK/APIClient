//! quiche/http2/decoder/payload_decoders/altsvc_payload_decoder.cc at 0b2bc13f: decodes the payload of an
//! ALTSVC frame (RFC 7838 §4 The ALTSVC HTTP/2 Frame): the Origin Length, the Origin, then the
//! Alt-Svc-Field-Value.

use crate::quiche::http2::core::http2_constants::Http2FrameType;
use crate::quiche::http2::core::http2_structures::{Http2AltSvcFields, Http2Structure};
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::decoder::frame_decoder_state::FrameDecoderState;
use crate::quiche::http2::decoder::http2_frame_decoder_listener::Http2FrameDecoderListener;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum PayloadState {
    /// The fixed-size Http2AltSvcFields at the start of the payload are next.
    #[default]
    StartDecodingStruct,
    /// Handles the status of decoding Http2AltSvcFields; calls on_alt_svc_start once they are decoded.
    MaybeDecodedStruct,
    /// Reporting the origin and the value.
    DecodingStrings,
    /// Http2AltSvcFields were split across buffers.
    ResumeDecodingStruct,
}

#[derive(Default)]
pub struct AltSvcPayloadDecoder {
    altsvc_fields: Http2AltSvcFields,
    payload_state: PayloadState,
}

impl AltSvcPayloadDecoder {
    pub fn start_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        debug_assert_eq!(Http2FrameType::ALTSVC, state.frame_header().r#type);
        debug_assert!(db.remaining() <= state.frame_header().payload_length as usize);
        debug_assert_eq!(0, state.frame_header().flags);
        state.initialize_remainders();
        self.payload_state = PayloadState::StartDecodingStruct;
        self.resume_decoding_payload(state, listener, db)
    }

    pub fn resume_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        let frame_header = *state.frame_header();
        debug_assert_eq!(Http2FrameType::ALTSVC, frame_header.r#type);
        debug_assert!(state.remaining_payload() <= frame_header.payload_length as usize);
        debug_assert!(db.remaining() <= state.remaining_payload());
        debug_assert_ne!(PayloadState::MaybeDecodedStruct, self.payload_state);
        // Written by each arm that reaches MaybeDecodedStruct, which is never the entry state.
        let mut status = DecodeStatus::DecodeError;
        loop {
            match self.payload_state {
                PayloadState::StartDecodingStruct => {
                    status = state.start_decoding_structure_in_payload(
                        &mut self.altsvc_fields,
                        listener,
                        db,
                    );
                    self.payload_state = PayloadState::MaybeDecodedStruct;
                }
                PayloadState::MaybeDecodedStruct => {
                    let origin_length = usize::from(self.altsvc_fields.origin_length);
                    if status == DecodeStatus::DecodeDone
                        && origin_length <= state.remaining_payload()
                    {
                        let value_length = state.remaining_payload() - origin_length;
                        listener.on_alt_svc_start(&frame_header, origin_length, value_length);
                    } else if status != DecodeStatus::DecodeDone {
                        debug_assert!(
                            state.remaining_payload() > 0 || status == DecodeStatus::DecodeError,
                            "remaining_payload: {} status: {status} header: {frame_header}",
                            state.remaining_payload()
                        );
                        self.payload_state = PayloadState::ResumeDecodingStruct;
                        return status;
                    } else {
                        // The origin is longer than the rest of the payload.
                        return state.report_frame_size_error(listener);
                    }
                    self.payload_state = PayloadState::DecodingStrings;
                }
                PayloadState::DecodingStrings => return self.decode_strings(state, listener, db),
                PayloadState::ResumeDecodingStruct => {
                    status = state.resume_decoding_structure_in_payload(
                        &mut self.altsvc_fields,
                        listener,
                        db,
                    );
                    self.payload_state = PayloadState::MaybeDecodedStruct;
                }
            }
        }
    }

    /// Reports the origin, then the value. How far through the origin decoding is follows from the remaining
    /// payload and the origin's decoded length.
    fn decode_strings(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        let origin_length = usize::from(self.altsvc_fields.origin_length);
        let value_length = state.frame_header().payload_length as usize
            - origin_length
            - Http2AltSvcFields::ENCODED_SIZE;
        if state.remaining_payload() > value_length {
            let remaining_origin_length = state.remaining_payload() - value_length;
            // Called even when the buffer holds none of the origin.
            let avail = db.min_length_remaining(remaining_origin_length);
            listener.on_alt_svc_origin_data(&db.cursor()[..avail]);
            db.advance_cursor(avail);
            state.consume_payload(avail);
            if remaining_origin_length > avail {
                self.payload_state = PayloadState::DecodingStrings;
                return DecodeStatus::DecodeInProgress;
            }
        }
        // All that is left is the value.
        debug_assert!(state.remaining_payload() <= value_length);
        debug_assert!(db.remaining() <= state.remaining_payload());
        if db.has_data() {
            let avail = db.remaining();
            listener.on_alt_svc_value_data(&db.cursor()[..avail]);
            db.advance_cursor(avail);
            state.consume_payload(avail);
        }
        if state.remaining_payload() == 0 {
            listener.on_alt_svc_end();
            return DecodeStatus::DecodeDone;
        }
        self.payload_state = PayloadState::DecodingStrings;
        DecodeStatus::DecodeInProgress
    }
}
