//! quiche/http2/decoder/payload_decoders/headers_payload_decoder.cc at 0b2bc13f: decodes the payload of a
//! HEADERS frame (RFC 9113 §6.2 HEADERS): the optional Pad Length and priority fields, then the HPACK fragment.

use crate::quiche::http2::core::http2_constants::{Http2FrameFlag, Http2FrameType};
use crate::quiche::http2::core::http2_structures::Http2PriorityFields;
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::decoder::frame_decoder_state::FrameDecoderState;
use crate::quiche::http2::decoder::http2_frame_decoder_listener::Http2FrameDecoderListener;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum PayloadState {
    /// PADDED is set and the Pad Length field is next.
    #[default]
    ReadPadLength,
    /// PRIORITY is set and its fixed fields are next; on_headers_priority follows them.
    StartDecodingPriorityFields,
    /// Passing the HPACK block fragment to on_hpack_fragment.
    ReadPayload,
    /// The fragment is done; skipping any trailing padding.
    SkipPadding,
    /// The priority fields were split across buffers.
    ResumeDecodingPriorityFields,
}

#[derive(Default)]
pub struct HeadersPayloadDecoder {
    payload_state: PayloadState,
    priority_fields: Http2PriorityFields,
}

impl HeadersPayloadDecoder {
    pub fn start_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        let frame_header = *state.frame_header();
        let total_length = frame_header.payload_length as usize;
        debug_assert_eq!(Http2FrameType::HEADERS, frame_header.r#type);
        debug_assert!(db.remaining() <= total_length);
        debug_assert_eq!(
            0,
            frame_header.flags
                & !(Http2FrameFlag::END_STREAM
                    | Http2FrameFlag::END_HEADERS
                    | Http2FrameFlag::PADDED
                    | Http2FrameFlag::PRIORITY)
        );

        // A frame that is only an HPACK fragment, all in `db`, takes three calls and no state.
        let payload_flags = Http2FrameFlag::PADDED | Http2FrameFlag::PRIORITY;
        if !frame_header.has_any_flags(payload_flags) {
            if db.remaining() == total_length {
                listener.on_headers_start(&frame_header);
                if total_length > 0 {
                    listener.on_hpack_fragment(&db.cursor()[..total_length]);
                    db.advance_cursor(total_length);
                }
                listener.on_headers_end();
                return DecodeStatus::DecodeDone;
            }
            self.payload_state = PayloadState::ReadPayload;
        } else if frame_header.is_padded() {
            self.payload_state = PayloadState::ReadPadLength;
        } else {
            debug_assert!(frame_header.has_priority(), "{frame_header}");
            self.payload_state = PayloadState::StartDecodingPriorityFields;
        }
        state.initialize_remainders();
        listener.on_headers_start(&frame_header);
        self.resume_decoding_payload(state, listener, db)
    }

    pub fn resume_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        let frame_header = *state.frame_header();
        debug_assert_eq!(Http2FrameType::HEADERS, frame_header.r#type);
        debug_assert!(
            state.remaining_payload_and_padding() <= frame_header.payload_length as usize
        );
        debug_assert!(db.remaining() <= state.remaining_payload_and_padding());
        let mut payload_state = self.payload_state;
        loop {
            match payload_state {
                PayloadState::ReadPadLength => {
                    let status = state.read_pad_length(listener, db, true);
                    if status != DecodeStatus::DecodeDone {
                        return status;
                    }
                    payload_state = if frame_header.has_priority() {
                        PayloadState::StartDecodingPriorityFields
                    } else {
                        PayloadState::ReadPayload
                    };
                }
                PayloadState::StartDecodingPriorityFields => {
                    let status = state.start_decoding_structure_in_payload(
                        &mut self.priority_fields,
                        listener,
                        db,
                    );
                    if status != DecodeStatus::DecodeDone {
                        self.payload_state = PayloadState::ResumeDecodingPriorityFields;
                        return status;
                    }
                    listener.on_headers_priority(&self.priority_fields);
                    payload_state = PayloadState::ReadPayload;
                }
                PayloadState::ReadPayload => {
                    let avail = state.available_payload(db);
                    if avail > 0 {
                        listener.on_hpack_fragment(&db.cursor()[..avail]);
                        db.advance_cursor(avail);
                        state.consume_payload(avail);
                    }
                    if state.remaining_payload() > 0 {
                        self.payload_state = PayloadState::ReadPayload;
                        return DecodeStatus::DecodeInProgress;
                    }
                    payload_state = PayloadState::SkipPadding;
                }
                PayloadState::SkipPadding => {
                    if state.skip_padding(listener, db) {
                        listener.on_headers_end();
                        return DecodeStatus::DecodeDone;
                    }
                    self.payload_state = PayloadState::SkipPadding;
                    return DecodeStatus::DecodeInProgress;
                }
                PayloadState::ResumeDecodingPriorityFields => {
                    let status = state.resume_decoding_structure_in_payload(
                        &mut self.priority_fields,
                        listener,
                        db,
                    );
                    if status != DecodeStatus::DecodeDone {
                        return status;
                    }
                    listener.on_headers_priority(&self.priority_fields);
                    payload_state = PayloadState::ReadPayload;
                }
            }
        }
    }
}
