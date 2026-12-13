//! quiche/http2/decoder/payload_decoders/priority_update_payload_decoder.cc at 0b2bc13f: decodes the payload of a
//! PRIORITY_UPDATE frame (RFC 9218 §7.1 HTTP/2 PRIORITY_UPDATE Frame): the fixed fields, then the Priority Field
//! Value.

use crate::quiche::http2::core::http2_constants::Http2FrameType;
use crate::quiche::http2::core::http2_structures::Http2PriorityUpdateFields;
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::decoder::frame_decoder_state::FrameDecoderState;
use crate::quiche::http2::decoder::http2_frame_decoder_listener::Http2FrameDecoderListener;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum PayloadState {
    /// The fixed-size fields at the start of the payload are next.
    #[default]
    StartDecodingFixedFields,
    /// Handles the status of decoding the fixed fields; calls on_priority_update_start once they are decoded.
    HandleFixedFieldsStatus,
    /// Passing the rest of the payload to on_priority_update_payload, then calling on_priority_update_end.
    ReadPriorityFieldValue,
    /// The fixed fields were split across buffers.
    ResumeDecodingFixedFields,
}

#[derive(Default)]
pub struct PriorityUpdatePayloadDecoder {
    priority_update_fields: Http2PriorityUpdateFields,
    payload_state: PayloadState,
}

impl PriorityUpdatePayloadDecoder {
    pub fn start_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        debug_assert_eq!(Http2FrameType::PRIORITY_UPDATE, state.frame_header().r#type);
        debug_assert!(db.remaining() <= state.frame_header().payload_length as usize);
        debug_assert_eq!(0, state.frame_header().flags);
        state.initialize_remainders();
        self.payload_state = PayloadState::StartDecodingFixedFields;
        self.resume_decoding_payload(state, listener, db)
    }

    pub fn resume_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        let frame_header = *state.frame_header();
        debug_assert_eq!(Http2FrameType::PRIORITY_UPDATE, frame_header.r#type);
        debug_assert!(db.remaining() <= frame_header.payload_length as usize);
        debug_assert_ne!(PayloadState::HandleFixedFieldsStatus, self.payload_state);
        // Written by each arm that reaches HandleFixedFieldsStatus, which is never the entry state.
        let mut status = DecodeStatus::DecodeError;
        loop {
            match self.payload_state {
                PayloadState::StartDecodingFixedFields => {
                    status = state.start_decoding_structure_in_payload(
                        &mut self.priority_update_fields,
                        listener,
                        db,
                    );
                    self.payload_state = PayloadState::HandleFixedFieldsStatus;
                }
                PayloadState::HandleFixedFieldsStatus => {
                    if status != DecodeStatus::DecodeDone {
                        // More payload is to come, or the payload is too short and on_frame_size_error has
                        // been called.
                        debug_assert!(
                            (status == DecodeStatus::DecodeInProgress
                                && state.remaining_payload() > 0)
                                || (status == DecodeStatus::DecodeError
                                    && state.remaining_payload() == 0),
                            "status={status}; remaining_payload={}",
                            state.remaining_payload()
                        );
                        self.payload_state = PayloadState::ResumeDecodingFixedFields;
                        return status;
                    }
                    listener.on_priority_update_start(&frame_header, &self.priority_update_fields);
                    self.payload_state = PayloadState::ReadPriorityFieldValue;
                }
                PayloadState::ReadPriorityFieldValue => {
                    // The rest of the payload is all the Priority Field Value, so is all that is left in the buffer.
                    let avail = db.remaining();
                    if avail > 0 {
                        listener.on_priority_update_payload(&db.cursor()[..avail]);
                        db.advance_cursor(avail);
                        state.consume_payload(avail);
                    }
                    if state.remaining_payload() > 0 {
                        return DecodeStatus::DecodeInProgress;
                    }
                    listener.on_priority_update_end();
                    return DecodeStatus::DecodeDone;
                }
                PayloadState::ResumeDecodingFixedFields => {
                    status = state.resume_decoding_structure_in_payload(
                        &mut self.priority_update_fields,
                        listener,
                        db,
                    );
                    self.payload_state = PayloadState::HandleFixedFieldsStatus;
                }
            }
        }
    }
}
