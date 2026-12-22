//! quiche/http2/decoder/payload_decoders/push_promise_payload_decoder.cc at ac027f30: decodes the payload of a
//! PUSH_PROMISE frame (RFC 9113 §6.6 PUSH_PROMISE): the optional Pad Length, the Promised Stream ID, then the
//! HPACK fragment.

use crate::quiche::http2::core::http2_constants::{Http2FrameFlag, Http2FrameType};
use crate::quiche::http2::core::http2_structures::{Http2PushPromiseFields, Http2Structure};
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::decoder::frame_decoder_state::FrameDecoderState;
use crate::quiche::http2::decoder::http2_frame_decoder_listener::Http2FrameDecoderListener;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum PayloadState {
    /// The frame is padded and the Pad Length field is next.
    #[default]
    ReadPadLength,
    /// The Promised Stream ID is next.
    StartDecodingPushPromiseFields,
    /// on_push_promise_start has been called; passing the HPACK fragment to on_hpack_fragment.
    ReadPayload,
    /// The fragment is done; skipping any trailing padding.
    SkipPadding,
    /// The Promised Stream ID was split across buffers.
    ResumeDecodingPushPromiseFields,
}

#[derive(Default)]
pub struct PushPromisePayloadDecoder {
    payload_state: PayloadState,
    push_promise_fields: Http2PushPromiseFields,
}

impl PushPromisePayloadDecoder {
    pub fn start_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        let frame_header = *state.frame_header();
        debug_assert_eq!(Http2FrameType::PUSH_PROMISE, frame_header.r#type);
        debug_assert!(db.remaining() <= frame_header.payload_length as usize);
        debug_assert_eq!(
            0,
            frame_header.flags & !(Http2FrameFlag::END_HEADERS | Http2FrameFlag::PADDED)
        );
        self.payload_state = if frame_header.is_padded() {
            PayloadState::ReadPadLength
        } else {
            PayloadState::StartDecodingPushPromiseFields
        };
        state.initialize_remainders();
        self.resume_decoding_payload(state, listener, db)
    }

    pub fn resume_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        let frame_header = *state.frame_header();
        let payload_length = frame_header.payload_length as usize;
        debug_assert_eq!(Http2FrameType::PUSH_PROMISE, frame_header.r#type);
        debug_assert!(state.remaining_payload() <= payload_length);
        debug_assert!(db.remaining() <= payload_length);
        let mut payload_state = self.payload_state;
        loop {
            match payload_state {
                PayloadState::ReadPadLength => {
                    debug_assert_eq!(state.remaining_payload(), payload_length);
                    // on_pad_length is not called: the Pad Length goes to on_push_promise_start, which waits for
                    // the Promised Stream ID.
                    let status = state.read_pad_length(listener, db, false);
                    if status != DecodeStatus::DecodeDone {
                        self.payload_state = PayloadState::ReadPadLength;
                        return status;
                    }
                    payload_state = PayloadState::StartDecodingPushPromiseFields;
                }
                PayloadState::StartDecodingPushPromiseFields => {
                    let status = state.start_decoding_structure_in_payload(
                        &mut self.push_promise_fields,
                        listener,
                        db,
                    );
                    if status != DecodeStatus::DecodeDone {
                        self.payload_state = PayloadState::ResumeDecodingPushPromiseFields;
                        return status;
                    }
                    self.report_push_promise(state, listener);
                    payload_state = PayloadState::ReadPayload;
                }
                PayloadState::ReadPayload => {
                    debug_assert!(state.remaining_payload() < payload_length);
                    debug_assert!(
                        state.remaining_payload()
                            <= payload_length - Http2PushPromiseFields::ENCODED_SIZE
                    );
                    debug_assert!(
                        state.remaining_payload()
                            <= payload_length
                                - Http2PushPromiseFields::ENCODED_SIZE
                                - if frame_header.is_padded() {
                                    1 + state.remaining_padding() as usize
                                } else {
                                    0
                                }
                    );
                    // Called even when the buffer holds none of the fragment, unlike the other decoders.
                    let avail = state.available_payload(db);
                    listener.on_hpack_fragment(&db.cursor()[..avail]);
                    db.advance_cursor(avail);
                    state.consume_payload(avail);
                    if state.remaining_payload() > 0 {
                        self.payload_state = PayloadState::ReadPayload;
                        return DecodeStatus::DecodeInProgress;
                    }
                    payload_state = PayloadState::SkipPadding;
                }
                PayloadState::SkipPadding => {
                    if state.skip_padding(listener, db) {
                        listener.on_push_promise_end();
                        return DecodeStatus::DecodeDone;
                    }
                    self.payload_state = PayloadState::SkipPadding;
                    return DecodeStatus::DecodeInProgress;
                }
                PayloadState::ResumeDecodingPushPromiseFields => {
                    let status = state.resume_decoding_structure_in_payload(
                        &mut self.push_promise_fields,
                        listener,
                        db,
                    );
                    if status == DecodeStatus::DecodeDone {
                        self.report_push_promise(state, listener);
                        payload_state = PayloadState::ReadPayload;
                        continue;
                    }
                    self.payload_state = PayloadState::ResumeDecodingPushPromiseFields;
                    return status;
                }
            }
        }
    }

    fn report_push_promise(
        &self,
        state: &FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
    ) {
        let frame_header = state.frame_header();
        let total_padding_length = if frame_header.is_padded() {
            1 + state.remaining_padding() as usize
        } else {
            0
        };
        listener.on_push_promise_start(
            frame_header,
            &self.push_promise_fields,
            total_padding_length,
        );
    }
}
