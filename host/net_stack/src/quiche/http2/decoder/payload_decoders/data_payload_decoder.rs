//! quiche/http2/decoder/payload_decoders/data_payload_decoder.cc at ac027f30: decodes the payload of a DATA
//! frame (RFC 9113 §6.1 DATA).

use crate::quiche::http2::core::http2_constants::{Http2FrameFlag, Http2FrameType};
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::decoder::frame_decoder_state::FrameDecoderState;
use crate::quiche::http2::decoder::http2_frame_decoder_listener::Http2FrameDecoderListener;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum PayloadState {
    /// The frame is padded and the Pad Length field is next.
    #[default]
    ReadPadLength,
    /// Passing the non-padding payload to on_data_payload.
    ReadPayload,
    /// The non-padding payload is done; skipping any trailing padding.
    SkipPadding,
}

#[derive(Default)]
pub struct DataPayloadDecoder {
    payload_state: PayloadState,
}

impl DataPayloadDecoder {
    /// Starts decoding a DATA frame's payload, and completes it if `db` holds all of it.
    pub fn start_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        let frame_header = *state.frame_header();
        let total_length = frame_header.payload_length as usize;
        debug_assert_eq!(Http2FrameType::DATA, frame_header.r#type);
        debug_assert!(db.remaining() <= total_length);
        debug_assert_eq!(
            0,
            frame_header.flags & !(Http2FrameFlag::END_STREAM | Http2FrameFlag::PADDED)
        );

        // An unpadded frame whose payload is all in `db` takes three calls and no state.
        if !frame_header.is_padded() {
            if db.remaining() == total_length {
                listener.on_data_start(&frame_header);
                if total_length > 0 {
                    listener.on_data_payload(&db.cursor()[..total_length]);
                    db.advance_cursor(total_length);
                }
                listener.on_data_end();
                return DecodeStatus::DecodeDone;
            }
            self.payload_state = PayloadState::ReadPayload;
        } else {
            self.payload_state = PayloadState::ReadPadLength;
        }
        state.initialize_remainders();
        listener.on_data_start(&frame_header);
        self.resume_decoding_payload(state, listener, db)
    }

    /// Resumes decoding a DATA frame's payload split across buffers.
    pub fn resume_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        let frame_header = *state.frame_header();
        debug_assert_eq!(Http2FrameType::DATA, frame_header.r#type);
        debug_assert!(
            state.remaining_payload_and_padding() <= frame_header.payload_length as usize
        );
        debug_assert!(db.remaining() <= state.remaining_payload_and_padding());
        let mut payload_state = self.payload_state;
        loop {
            match payload_state {
                PayloadState::ReadPadLength => {
                    // On padding too long for the payload, read_pad_length reports it and returns DecodeError.
                    let status = state.read_pad_length(listener, db, true);
                    if status != DecodeStatus::DecodeDone {
                        return status;
                    }
                    payload_state = PayloadState::ReadPayload;
                }
                PayloadState::ReadPayload => {
                    let avail = state.available_payload(db);
                    if avail > 0 {
                        listener.on_data_payload(&db.cursor()[..avail]);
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
                        listener.on_data_end();
                        return DecodeStatus::DecodeDone;
                    }
                    self.payload_state = PayloadState::SkipPadding;
                    return DecodeStatus::DecodeInProgress;
                }
            }
        }
    }
}
