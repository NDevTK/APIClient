//! quiche/http2/decoder/payload_decoders/settings_payload_decoder.cc at 0b2bc13f: decodes the payload of a
//! SETTINGS frame (RFC 9113 §6.5 SETTINGS): zero or more settings, or nothing when it is an ACK.

use crate::quiche::http2::core::http2_constants::{Http2FrameFlag, Http2FrameType};
use crate::quiche::http2::core::http2_structures::Http2SettingFields;
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::decoder::frame_decoder_state::FrameDecoderState;
use crate::quiche::http2::decoder::http2_frame_decoder_listener::Http2FrameDecoderListener;

#[derive(Default)]
pub struct SettingsPayloadDecoder {
    setting_fields: Http2SettingFields,
}

impl SettingsPayloadDecoder {
    pub fn start_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        let frame_header = *state.frame_header();
        let total_length = frame_header.payload_length;
        debug_assert_eq!(Http2FrameType::SETTINGS, frame_header.r#type);
        debug_assert!(db.remaining() <= total_length as usize);
        debug_assert_eq!(0, frame_header.flags & !Http2FrameFlag::ACK);
        if frame_header.is_ack() {
            if total_length == 0 {
                listener.on_settings_ack(&frame_header);
                return DecodeStatus::DecodeDone;
            }
            state.initialize_remainders();
            return state.report_frame_size_error(listener);
        }
        state.initialize_remainders();
        listener.on_settings_start(&frame_header);
        self.start_decoding_settings(state, listener, db)
    }

    pub fn resume_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        debug_assert_eq!(Http2FrameType::SETTINGS, state.frame_header().r#type);
        debug_assert!(db.remaining() <= state.frame_header().payload_length as usize);
        let status =
            state.resume_decoding_structure_in_payload(&mut self.setting_fields, listener, db);
        if status == DecodeStatus::DecodeDone {
            listener.on_setting(&self.setting_fields);
            return self.start_decoding_settings(state, listener, db);
        }
        Self::handle_not_done(state, status)
    }

    /// Decodes settings until the payload or the buffer ends.
    fn start_decoding_settings(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        while state.remaining_payload() > 0 {
            let status =
                state.start_decoding_structure_in_payload(&mut self.setting_fields, listener, db);
            if status == DecodeStatus::DecodeDone {
                listener.on_setting(&self.setting_fields);
                continue;
            }
            return Self::handle_not_done(state, status);
        }
        listener.on_settings_end();
        DecodeStatus::DecodeDone
    }

    fn handle_not_done(state: &FrameDecoderState, status: DecodeStatus) -> DecodeStatus {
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
