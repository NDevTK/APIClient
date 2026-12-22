//! quiche/http2/decoder/http2_frame_decoder.cc at ac027f30: decodes the input up to the end of the first frame
//! in it, reporting the frame to the listener as it goes.
//!
//! Validation is minimal: stream ids and the order of frames (CONTINUATION placement) are not checked. After
//! on_frame_size_error or on_padding_too_long the decoder discards the rest of the frame's payload; it treats
//! each such error as a connection error, never only a stream error.

use std::fmt;

use super::decode_buffer::{DecodeBuffer, DecodeBufferSubset};
use super::decode_status::DecodeStatus;
use super::frame_decoder_state::FrameDecoderState;
use super::http2_frame_decoder_listener::Http2FrameDecoderListener;
use super::payload_decoders::altsvc_payload_decoder::AltSvcPayloadDecoder;
use super::payload_decoders::continuation_payload_decoder::ContinuationPayloadDecoder;
use super::payload_decoders::data_payload_decoder::DataPayloadDecoder;
use super::payload_decoders::goaway_payload_decoder::GoAwayPayloadDecoder;
use super::payload_decoders::headers_payload_decoder::HeadersPayloadDecoder;
use super::payload_decoders::ping_payload_decoder::PingPayloadDecoder;
use super::payload_decoders::priority_payload_decoder::PriorityPayloadDecoder;
use super::payload_decoders::priority_update_payload_decoder::PriorityUpdatePayloadDecoder;
use super::payload_decoders::push_promise_payload_decoder::PushPromisePayloadDecoder;
use super::payload_decoders::rst_stream_payload_decoder::RstStreamPayloadDecoder;
use super::payload_decoders::settings_payload_decoder::SettingsPayloadDecoder;
use super::payload_decoders::unknown_payload_decoder::UnknownPayloadDecoder;
use super::payload_decoders::window_update_payload_decoder::WindowUpdatePayloadDecoder;
use crate::quiche::http2::core::http2_constants::{
    Http2FrameFlag, Http2FrameType, Http2SettingsInfo,
};
use crate::quiche::http2::core::http2_structures::Http2FrameHeader;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// Ready to decode a new frame's header.
    StartDecodingHeader,
    /// The buffer ended inside the frame header.
    ResumeDecodingHeader,
    /// The buffer ended inside the frame's payload.
    ResumeDecodingPayload,
    /// on_padding_too_long or on_frame_size_error was called, or on_frame_header returned false: the rest of the
    /// frame's payload is skipped, and then the next frame is decoded.
    DiscardPayload,
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            State::StartDecodingHeader => "kStartDecodingHeader",
            State::ResumeDecodingHeader => "kResumeDecodingHeader",
            State::ResumeDecodingPayload => "kResumeDecodingPayload",
            State::DiscardPayload => "kDiscardPayload",
        })
    }
}

pub struct Http2FrameDecoder {
    pub(in crate::quiche::http2) frame_decoder_state: FrameDecoderState,
    // Only the decoder of the current frame's type is in use, as in quiche's union.
    altsvc_payload_decoder: AltSvcPayloadDecoder,
    continuation_payload_decoder: ContinuationPayloadDecoder,
    data_payload_decoder: DataPayloadDecoder,
    goaway_payload_decoder: GoAwayPayloadDecoder,
    headers_payload_decoder: HeadersPayloadDecoder,
    ping_payload_decoder: PingPayloadDecoder,
    priority_payload_decoder: PriorityPayloadDecoder,
    priority_update_payload_decoder: PriorityUpdatePayloadDecoder,
    push_promise_payload_decoder: PushPromisePayloadDecoder,
    rst_stream_payload_decoder: RstStreamPayloadDecoder,
    settings_payload_decoder: SettingsPayloadDecoder,
    unknown_payload_decoder: UnknownPayloadDecoder,
    window_update_payload_decoder: WindowUpdatePayloadDecoder,
    state: State,
    maximum_payload_size: usize,
}

impl Default for Http2FrameDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Http2FrameDecoder {
    pub fn new() -> Self {
        Self {
            frame_decoder_state: FrameDecoderState::default(),
            altsvc_payload_decoder: AltSvcPayloadDecoder::default(),
            continuation_payload_decoder: ContinuationPayloadDecoder,
            data_payload_decoder: DataPayloadDecoder::default(),
            goaway_payload_decoder: GoAwayPayloadDecoder::default(),
            headers_payload_decoder: HeadersPayloadDecoder::default(),
            ping_payload_decoder: PingPayloadDecoder::default(),
            priority_payload_decoder: PriorityPayloadDecoder::default(),
            priority_update_payload_decoder: PriorityUpdatePayloadDecoder::default(),
            push_promise_payload_decoder: PushPromisePayloadDecoder::default(),
            rst_stream_payload_decoder: RstStreamPayloadDecoder::default(),
            settings_payload_decoder: SettingsPayloadDecoder::default(),
            unknown_payload_decoder: UnknownPayloadDecoder,
            window_update_payload_decoder: WindowUpdatePayloadDecoder::default(),
            state: State::StartDecodingHeader,
            maximum_payload_size: Http2SettingsInfo::default_max_frame_size() as usize,
        }
    }

    /// Frames whose payload length exceeds this are refused with on_frame_size_error.
    pub fn set_maximum_payload_size(&mut self, v: usize) {
        self.maximum_payload_size = v;
    }

    pub fn maximum_payload_size(&self) -> usize {
        self.maximum_payload_size
    }

    /// Decodes `db` up to the next frame boundary, at most one frame, reporting to `listener`.
    ///
    /// DecodeDone when it decodes a frame's last byte, or finishes discarding an errored frame's payload.
    /// DecodeInProgress when it decodes all of `db` without reaching the frame's end, which includes an empty
    /// `db` at a frame boundary (quiche's header comment says DecodeDone there; its code returns this).
    /// DecodeError when the frame's padding or length is invalid, after on_padding_too_long or
    /// on_frame_size_error, or when on_frame_header returned false.
    ///
    /// When `db` holds the whole of a payload or field, its on_*_payload, on_hpack_fragment,
    /// on_go_away_opaque_data or on_alt_svc_value_data call is made once with all of it.
    pub fn decode_frame(
        &mut self,
        db: &mut DecodeBuffer<'_>,
        listener: &mut dyn Http2FrameDecoderListener,
    ) -> DecodeStatus {
        match self.state {
            State::StartDecodingHeader => {
                if self.frame_decoder_state.start_decoding_frame_header(db) {
                    return self.start_decoding_payload(db, listener);
                }
                self.state = State::ResumeDecodingHeader;
                DecodeStatus::DecodeInProgress
            }
            State::ResumeDecodingHeader => {
                if self.frame_decoder_state.resume_decoding_frame_header(db) {
                    return self.start_decoding_payload(db, listener);
                }
                DecodeStatus::DecodeInProgress
            }
            State::ResumeDecodingPayload => self.resume_decoding_payload(db, listener),
            State::DiscardPayload => self.discard_payload(db),
        }
    }

    /// Whether the rest of the frame's payload is being discarded.
    pub fn is_discarding_payload(&self) -> bool {
        self.state == State::DiscardPayload
    }

    /// The frame's payload left to decode, trailing padding excluded; only once the header is decoded and
    /// decode_frame has returned DecodeInProgress.
    pub fn remaining_payload(&self) -> usize {
        self.frame_decoder_state.remaining_payload()
    }

    /// The trailing padding left to decode, zero until the Pad Length field is decoded; only for a frame type
    /// that can be padded, once the header is decoded.
    pub fn remaining_padding(&self) -> u32 {
        self.frame_decoder_state.remaining_padding()
    }

    fn frame_header(&self) -> &Http2FrameHeader {
        self.frame_decoder_state.frame_header()
    }

    fn start_decoding_payload(
        &mut self,
        db: &mut DecodeBuffer<'_>,
        listener: &mut dyn Http2FrameDecoderListener,
    ) -> DecodeStatus {
        let header = *self.frame_header();

        if !listener.on_frame_header(&header) {
            self.state = State::DiscardPayload;
            self.frame_decoder_state.initialize_remainders();
            return DecodeStatus::DecodeError;
        }

        if header.payload_length as usize > self.maximum_payload_size {
            self.state = State::DiscardPayload;
            self.frame_decoder_state.initialize_remainders();
            listener.on_frame_size_error(&header);
            return DecodeStatus::DecodeError;
        }

        // `db` can run on into later frames; the payload decoder sees only this frame's payload.
        let mut subset = DecodeBufferSubset::new(db, header.payload_length as usize);
        let status = match header.r#type {
            Http2FrameType::DATA => self.start_decoding_data_payload(listener, &mut subset),
            Http2FrameType::HEADERS => self.start_decoding_headers_payload(listener, &mut subset),
            Http2FrameType::PRIORITY => self.start_decoding_priority_payload(listener, &mut subset),
            Http2FrameType::RST_STREAM => {
                self.start_decoding_rst_stream_payload(listener, &mut subset)
            }
            Http2FrameType::SETTINGS => self.start_decoding_settings_payload(listener, &mut subset),
            Http2FrameType::PUSH_PROMISE => {
                self.start_decoding_push_promise_payload(listener, &mut subset)
            }
            Http2FrameType::PING => self.start_decoding_ping_payload(listener, &mut subset),
            Http2FrameType::GOAWAY => self.start_decoding_goaway_payload(listener, &mut subset),
            Http2FrameType::WINDOW_UPDATE => {
                self.start_decoding_window_update_payload(listener, &mut subset)
            }
            Http2FrameType::CONTINUATION => {
                self.start_decoding_continuation_payload(listener, &mut subset)
            }
            Http2FrameType::ALTSVC => self.start_decoding_altsvc_payload(listener, &mut subset),
            Http2FrameType::PRIORITY_UPDATE => {
                self.start_decoding_priority_update_payload(listener, &mut subset)
            }
            _ => self.start_decoding_unknown_payload(listener, &mut subset),
        };

        self.state = match status {
            DecodeStatus::DecodeDone => State::StartDecodingHeader,
            DecodeStatus::DecodeInProgress => State::ResumeDecodingPayload,
            DecodeStatus::DecodeError => State::DiscardPayload,
        };
        status
    }

    fn resume_decoding_payload(
        &mut self,
        db: &mut DecodeBuffer<'_>,
        listener: &mut dyn Http2FrameDecoderListener,
    ) -> DecodeStatus {
        // `db` can run on into later frames; the payload decoder sees only this frame's payload.
        let remaining = self.frame_decoder_state.remaining_total_payload();
        debug_assert!(remaining <= self.frame_header().payload_length as usize);
        let mut subset = DecodeBufferSubset::new(db, remaining);
        let status = match self.frame_header().r#type {
            Http2FrameType::DATA => self.resume_decoding_data_payload(listener, &mut subset),
            Http2FrameType::HEADERS => self.resume_decoding_headers_payload(listener, &mut subset),
            Http2FrameType::PRIORITY => {
                self.resume_decoding_priority_payload(listener, &mut subset)
            }
            Http2FrameType::RST_STREAM => {
                self.resume_decoding_rst_stream_payload(listener, &mut subset)
            }
            Http2FrameType::SETTINGS => {
                self.resume_decoding_settings_payload(listener, &mut subset)
            }
            Http2FrameType::PUSH_PROMISE => {
                self.resume_decoding_push_promise_payload(listener, &mut subset)
            }
            Http2FrameType::PING => self.resume_decoding_ping_payload(listener, &mut subset),
            Http2FrameType::GOAWAY => self.resume_decoding_goaway_payload(listener, &mut subset),
            Http2FrameType::WINDOW_UPDATE => {
                self.resume_decoding_window_update_payload(listener, &mut subset)
            }
            Http2FrameType::CONTINUATION => {
                self.resume_decoding_continuation_payload(listener, &mut subset)
            }
            Http2FrameType::ALTSVC => self.resume_decoding_altsvc_payload(listener, &mut subset),
            Http2FrameType::PRIORITY_UPDATE => {
                self.resume_decoding_priority_update_payload(listener, &mut subset)
            }
            _ => self.resume_decoding_unknown_payload(listener, &mut subset),
        };

        match status {
            DecodeStatus::DecodeDone => self.state = State::StartDecodingHeader,
            DecodeStatus::DecodeInProgress => {}
            DecodeStatus::DecodeError => self.state = State::DiscardPayload,
        }
        status
    }

    fn start_decoding_altsvc_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        self.frame_decoder_state.clear_flags();
        self.altsvc_payload_decoder.start_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn resume_decoding_altsvc_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        // The frame is not paddable.
        debug_assert_eq!(
            self.frame_decoder_state.remaining_total_payload(),
            self.frame_decoder_state.remaining_payload()
        );
        self.altsvc_payload_decoder.resume_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn start_decoding_continuation_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        self.frame_decoder_state
            .retain_flags(Http2FrameFlag::END_HEADERS);
        self.continuation_payload_decoder.start_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn resume_decoding_continuation_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        // The frame is not paddable.
        debug_assert_eq!(
            self.frame_decoder_state.remaining_total_payload(),
            self.frame_decoder_state.remaining_payload()
        );
        self.continuation_payload_decoder.resume_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn start_decoding_data_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        self.frame_decoder_state
            .retain_flags(Http2FrameFlag::END_STREAM | Http2FrameFlag::PADDED);
        self.data_payload_decoder.start_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn resume_decoding_data_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        self.data_payload_decoder.resume_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn start_decoding_goaway_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        self.frame_decoder_state.clear_flags();
        self.goaway_payload_decoder.start_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn resume_decoding_goaway_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        // The frame is not paddable.
        debug_assert_eq!(
            self.frame_decoder_state.remaining_total_payload(),
            self.frame_decoder_state.remaining_payload()
        );
        self.goaway_payload_decoder.resume_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn start_decoding_headers_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        self.frame_decoder_state.retain_flags(
            Http2FrameFlag::END_STREAM
                | Http2FrameFlag::END_HEADERS
                | Http2FrameFlag::PADDED
                | Http2FrameFlag::PRIORITY,
        );
        self.headers_payload_decoder.start_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn resume_decoding_headers_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        debug_assert!(
            self.frame_decoder_state.remaining_payload_and_padding()
                <= self.frame_decoder_state.frame_header().payload_length as usize
        );
        self.headers_payload_decoder.resume_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn start_decoding_ping_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        self.frame_decoder_state.retain_flags(Http2FrameFlag::ACK);
        self.ping_payload_decoder.start_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn resume_decoding_ping_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        // The frame is not paddable.
        debug_assert_eq!(
            self.frame_decoder_state.remaining_total_payload(),
            self.frame_decoder_state.remaining_payload()
        );
        self.ping_payload_decoder.resume_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn start_decoding_priority_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        self.frame_decoder_state.clear_flags();
        self.priority_payload_decoder.start_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn resume_decoding_priority_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        // The frame is not paddable.
        debug_assert_eq!(
            self.frame_decoder_state.remaining_total_payload(),
            self.frame_decoder_state.remaining_payload()
        );
        self.priority_payload_decoder.resume_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn start_decoding_priority_update_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        self.frame_decoder_state.clear_flags();
        self.priority_update_payload_decoder.start_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn resume_decoding_priority_update_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        // The frame is not paddable.
        debug_assert_eq!(
            self.frame_decoder_state.remaining_total_payload(),
            self.frame_decoder_state.remaining_payload()
        );
        self.priority_update_payload_decoder
            .resume_decoding_payload(&mut self.frame_decoder_state, listener, db)
    }

    fn start_decoding_push_promise_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        self.frame_decoder_state
            .retain_flags(Http2FrameFlag::END_HEADERS | Http2FrameFlag::PADDED);
        self.push_promise_payload_decoder.start_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn resume_decoding_push_promise_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        debug_assert!(
            self.frame_decoder_state.remaining_payload_and_padding()
                <= self.frame_decoder_state.frame_header().payload_length as usize
        );
        self.push_promise_payload_decoder.resume_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn start_decoding_rst_stream_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        self.frame_decoder_state.clear_flags();
        self.rst_stream_payload_decoder.start_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn resume_decoding_rst_stream_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        // The frame is not paddable.
        debug_assert_eq!(
            self.frame_decoder_state.remaining_total_payload(),
            self.frame_decoder_state.remaining_payload()
        );
        self.rst_stream_payload_decoder.resume_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn start_decoding_settings_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        self.frame_decoder_state.retain_flags(Http2FrameFlag::ACK);
        self.settings_payload_decoder.start_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn resume_decoding_settings_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        // The frame is not paddable.
        debug_assert_eq!(
            self.frame_decoder_state.remaining_total_payload(),
            self.frame_decoder_state.remaining_payload()
        );
        self.settings_payload_decoder.resume_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn start_decoding_unknown_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        // The type is unknown, so which flags are valid is too, and they are left as they are.
        self.unknown_payload_decoder.start_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn resume_decoding_unknown_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        // The type is unknown, so it is treated as not paddable.
        debug_assert_eq!(
            self.frame_decoder_state.remaining_total_payload(),
            self.frame_decoder_state.remaining_payload()
        );
        self.unknown_payload_decoder.resume_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn start_decoding_window_update_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        self.frame_decoder_state.clear_flags();
        self.window_update_payload_decoder.start_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn resume_decoding_window_update_payload(
        &mut self,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        // The frame is not paddable.
        debug_assert_eq!(
            self.frame_decoder_state.remaining_total_payload(),
            self.frame_decoder_state.remaining_payload()
        );
        self.window_update_payload_decoder.resume_decoding_payload(
            &mut self.frame_decoder_state,
            listener,
            db,
        )
    }

    fn discard_payload(&mut self, db: &mut DecodeBuffer<'_>) -> DecodeStatus {
        let state = &mut self.frame_decoder_state;
        state.remaining_payload += state.remaining_padding;
        state.remaining_padding = 0;
        let avail = state.available_payload(db);
        if avail > 0 {
            state.consume_payload(avail);
            db.advance_cursor(avail);
        }
        if state.remaining_payload == 0 {
            self.state = State::StartDecodingHeader;
            return DecodeStatus::DecodeDone;
        }
        DecodeStatus::DecodeInProgress
    }
}
