//! quiche/http2/test_tools/payload_decoder_base_test_util.cc at 0b2bc13f: the base of the payload decoders'
//! tests. AbstractPayloadDecoderTest decodes one frame's payload at many cuts with a fresh decoder, state and
//! listener each time, the frame header injected as the frame decoder would have decoded it, and checks the
//! FrameParts the listener collected. AbstractPaddablePayloadDecoderTest adds a total padding length.
//!
//! quiche's DecoderPeer class supplies the frame type and the flags that change how a payload decodes; here the
//! fixture takes them as values, since the unknown-type test picks its type at random.

use std::ops::{Deref, DerefMut};

use super::frame_decoder_state_test_util;
use super::frame_parts::FrameParts;
use super::frame_parts_collector::FramePartsCollector;
use super::http2_constants_test_util::{
    invalid_flag_mask_for_frame_type, known_flags_mask_for_frame_type,
};
use super::http2_frame_builder::Http2FrameBuilder;
use super::http2_structures_test_util::Randomize;
use super::random_decoder_test_base::{
    RandomDecoderTest, RandomDecoderTestBase, Validator, to_validator,
    validate_done_and_empty_no_arg,
};
use super::verify_macros::{
    AssertionResult, http2_verify_eq, http2_verify_false, http2_verify_success, http2_verify_true,
};
use crate::quiche::http2::core::http2_constants::{
    Http2FrameFlag, Http2FrameType, is_supported_http2_frame_type,
};
use crate::quiche::http2::core::http2_structures::Http2FrameHeader;
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::decoder::frame_decoder_state::FrameDecoderState;
use crate::quiche::http2::decoder::http2_frame_decoder_listener::Http2FrameDecoderListener;
use crate::quiche::http2::decoder::payload_decoders::{
    altsvc_payload_decoder::AltSvcPayloadDecoder,
    continuation_payload_decoder::ContinuationPayloadDecoder,
    data_payload_decoder::DataPayloadDecoder, goaway_payload_decoder::GoAwayPayloadDecoder,
    headers_payload_decoder::HeadersPayloadDecoder, ping_payload_decoder::PingPayloadDecoder,
    priority_payload_decoder::PriorityPayloadDecoder,
    priority_update_payload_decoder::PriorityUpdatePayloadDecoder,
    push_promise_payload_decoder::PushPromisePayloadDecoder,
    rst_stream_payload_decoder::RstStreamPayloadDecoder,
    settings_payload_decoder::SettingsPayloadDecoder,
    unknown_payload_decoder::UnknownPayloadDecoder,
    window_update_payload_decoder::WindowUpdatePayloadDecoder,
};

/// The two calls every payload decoder has, which the tests drive.
pub trait PayloadDecoder: Default {
    fn start_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus;
    fn resume_decoding_payload(
        &mut self,
        state: &mut FrameDecoderState,
        listener: &mut dyn Http2FrameDecoderListener,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus;
}

macro_rules! payload_decoder {
    ($($t:ty),*) => {$(
        impl PayloadDecoder for $t {
            fn start_decoding_payload(
                &mut self,
                state: &mut FrameDecoderState,
                listener: &mut dyn Http2FrameDecoderListener,
                db: &mut DecodeBuffer<'_>,
            ) -> DecodeStatus {
                <$t>::start_decoding_payload(self, state, listener, db)
            }
            fn resume_decoding_payload(
                &mut self,
                state: &mut FrameDecoderState,
                listener: &mut dyn Http2FrameDecoderListener,
                db: &mut DecodeBuffer<'_>,
            ) -> DecodeStatus {
                <$t>::resume_decoding_payload(self, state, listener, db)
            }
        }
    )*};
}

payload_decoder!(
    AltSvcPayloadDecoder,
    ContinuationPayloadDecoder,
    DataPayloadDecoder,
    GoAwayPayloadDecoder,
    HeadersPayloadDecoder,
    PingPayloadDecoder,
    PriorityPayloadDecoder,
    PriorityUpdatePayloadDecoder,
    PushPromisePayloadDecoder,
    RstStreamPayloadDecoder,
    SettingsPayloadDecoder,
    UnknownPayloadDecoder,
    WindowUpdatePayloadDecoder
);

/// A listener the tests read back: a FramePartsCollector that answers the calls its test expects.
pub trait CollectorListener:
    Http2FrameDecoderListener + Default + DerefMut<Target = FramePartsCollector>
{
}
impl<T: Http2FrameDecoderListener + Default + DerefMut<Target = FramePartsCollector>>
    CollectorListener for T
{
}

pub struct AbstractPayloadDecoderTest<D: PayloadDecoder, L: CollectorListener> {
    base: RandomDecoderTestBase,
    /// Payloads decoded, or found in error, by start_decoding_payload alone.
    pub fast_decode_count: usize,
    /// Payloads that needed resume_decoding_payload.
    pub slow_decode_count: usize,
    frame_header_is_set: bool,
    frame_header: Http2FrameHeader,
    frame_decoder_state: FrameDecoderState,
    pub listener: L,
    payload_decoder: D,
    frame_type: Http2FrameType,
    flags_affecting_payload_decoding: u8,
}

impl<D: PayloadDecoder, L: CollectorListener> AbstractPayloadDecoderTest<D, L> {
    /// A fixture for frames of `frame_type`, whose `flags_affecting_payload_decoding` (PADDED, PRIORITY, ACK)
    /// add fields or padding; `supported_frame_type` is false only for the unknown-type decoder. Runs the C++
    /// SetUp's checks.
    pub fn new(
        frame_type: Http2FrameType,
        flags_affecting_payload_decoding: u8,
        supported_frame_type: bool,
    ) -> Self {
        // If a test adds data after the payload, decoding stops at the payload's end.
        let mut base = RandomDecoderTestBase {
            stop_decode_on_done: true,
            ..Default::default()
        };
        let mut frame_header = Http2FrameHeader::default();
        frame_header.randomize(&mut base.random);
        assert_eq!(
            supported_frame_type,
            is_supported_http2_frame_type(u32::from(frame_type.0)),
            "{frame_type}"
        );
        let known_flags = known_flags_mask_for_frame_type(frame_type);
        assert_eq!(
            flags_affecting_payload_decoding,
            flags_affecting_payload_decoding & known_flags
        );
        Self {
            base,
            fast_decode_count: 0,
            slow_decode_count: 0,
            frame_header_is_set: false,
            frame_header,
            frame_decoder_state: FrameDecoderState::default(),
            listener: L::default(),
            payload_decoder: D::default(),
            frame_type,
            flags_affecting_payload_decoding,
        }
    }

    /// Records the frame header each StartDecoding injects.
    pub fn set_frame_header(&mut self, header: &Http2FrameHeader) {
        assert_eq!(
            0,
            invalid_flag_mask_for_frame_type(header.r#type) & header.flags
        );
        self.frame_header = *header;
        self.frame_header_is_set = true;
    }

    pub fn reset_decode_speed_counters(&mut self) {
        self.fast_decode_count = 0;
        self.slow_decode_count = 0;
    }

    /// Random flags valid for the frame type, except those that change how the payload decodes.
    pub fn rand_flags(&mut self) -> u8 {
        self.random().rand8()
            & known_flags_mask_for_frame_type(self.frame_type)
            & !self.flags_affecting_payload_decoding
    }

    /// Decodes `payload` (the frame's without its header) at several cuts, validating each.
    pub fn decode_payload_and_validate_several_ways_with(
        &mut self,
        mut payload: &[u8],
        validator: Validator<'_, Self>,
    ) -> AssertionResult {
        http2_verify_true!(self.frame_header_is_set);
        // A payload decoder is never handed more than the declared payload; a shorter payload is left for the
        // validator to check.
        let payload_length = self.frame_header.payload_length as usize;
        if payload.len() > payload_length {
            payload = &payload[..payload_length];
        }
        let mut db = DecodeBuffer::new(payload);
        self.reset_decode_speed_counters();
        const MAY_RETURN_ZERO_ON_FIRST: bool = false;
        self.decode_and_validate_several_ways(&mut db, MAY_RETURN_ZERO_ON_FIRST, &validator)
    }

    /// Decodes one frame's payload at several cuts, checking each time that the listener collected `expected`
    /// and nothing else.
    pub fn decode_payload_and_validate_several_ways(
        &mut self,
        payload: &[u8],
        expected: &FrameParts,
    ) -> AssertionResult {
        let validator = validate_done_and_empty_no_arg(Box::new(|t: &Self| {
            http2_verify_false!(t.listener.is_in_progress());
            http2_verify_eq!(1, t.listener.size());
            expected.verify_equals(t.listener.frame(0).unwrap())
        }));
        self.decode_payload_and_validate_several_ways_with(payload, validator)
    }

    /// Decodes one frame's payload at several cuts, expecting DecodeError after on_frame_size_error, then runs
    /// `wrapped_validator`.
    pub fn verify_detects_frame_size_error(
        &mut self,
        payload: &[u8],
        header: &Http2FrameHeader,
        wrapped_validator: Option<Validator<'_, Self>>,
    ) -> AssertionResult {
        self.set_frame_header(header);
        let header = *header;
        let wrapped = to_validator(wrapped_validator);
        let validator: Validator<'_, Self> = Box::new(move |t, input, status| {
            http2_verify_eq!(DecodeStatus::DecodeError, status);
            http2_verify_false!(t.listener.is_in_progress());
            http2_verify_eq!(1, t.listener.size());
            let frame = t.listener.frame(0).unwrap();
            http2_verify_eq!(header, *frame.get_frame_header());
            http2_verify_true!(frame.get_has_frame_size_error());
            // Only one of the two errors is reported for a frame.
            http2_verify_false!(frame.get_opt_missing_length().is_some());
            wrapped(t, input, status)
        });
        self.decode_payload_and_validate_several_ways_with(payload, validator)
    }

    /// Checks that on_frame_size_error is reported for each prefix of `unpadded_payload` that `approve_size`
    /// approves, with `total_pad_length` bytes of padding (Pad Length field included) when it is non-zero. The
    /// flags are `required_flags`, PADDED when padded, and random flags that do not change the decoding.
    pub fn verify_detects_multiple_frame_size_errors(
        &mut self,
        mut required_flags: u8,
        unpadded_payload: &[u8],
        approve_size: Option<&dyn Fn(usize) -> bool>,
        total_pad_length: usize,
    ) -> AssertionResult {
        // A required flag is one the frame type defines and one that changes the decoding.
        let frame_type = self.frame_type;
        http2_verify_eq!(
            required_flags,
            required_flags & known_flags_mask_for_frame_type(frame_type)
        );
        http2_verify_eq!(
            required_flags,
            required_flags & self.flags_affecting_payload_decoding
        );

        if Http2FrameFlag::PADDED & known_flags_mask_for_frame_type(frame_type) != 0 {
            if total_pad_length == 0 {
                required_flags &= !Http2FrameFlag::PADDED;
            } else {
                required_flags |= Http2FrameFlag::PADDED;
            }
        } else {
            http2_verify_eq!(0, total_pad_length);
        }

        let mut validated = false;
        for real_payload_size in 0..=unpadded_payload.len() {
            if let Some(approve_size) = approve_size
                && !approve_size(real_payload_size)
            {
                continue;
            }
            let flags = required_flags | self.rand_flags();
            let mut fb = Http2FrameBuilder::new();
            if total_pad_length > 0 {
                // The Pad Length field: total_pad_length counts it, so ranges up to 256 for Pad Length 255.
                fb.append_uint8((total_pad_length - 1) as u8);
            }
            // A prefix of the payload, which the decoder should find is the wrong size.
            fb.append_str(&unpadded_payload[..real_payload_size]);
            if total_pad_length > 0 {
                fb.append_zeroes(total_pad_length - 1);
            }
            // Payload decoders do not check stream ids, so any will do.
            let stream_id = self.rand_stream_id();
            let header = Http2FrameHeader::new(fb.size() as u32, frame_type, flags, stream_id);
            http2_verify_success!(self.verify_detects_frame_size_error(fb.buffer(), &header, None));
            validated = true;
        }
        http2_verify_true!(validated);
        Ok(())
    }

    /// As verify_detects_multiple_frame_size_errors, for a frame type without padding.
    pub fn verify_detects_frame_size_error_unpadded(
        &mut self,
        required_flags: u8,
        unpadded_payload: &[u8],
        approve_size: Option<&dyn Fn(usize) -> bool>,
    ) -> AssertionResult {
        let known_flags = known_flags_mask_for_frame_type(self.frame_type);
        http2_verify_eq!(0, known_flags & Http2FrameFlag::PADDED);
        http2_verify_eq!(0, required_flags & Http2FrameFlag::PADDED);
        self.verify_detects_multiple_frame_size_errors(
            required_flags,
            unpadded_payload,
            approve_size,
            0,
        )
    }
}

impl<D: PayloadDecoder, L: CollectorListener> RandomDecoderTest
    for AbstractPayloadDecoderTest<D, L>
{
    fn base(&mut self) -> &mut RandomDecoderTestBase {
        &mut self.base
    }

    /// A fresh payload decoder, state and listener, the frame header injected, then the decoder's start.
    fn start_decoding(&mut self, db: &mut DecodeBuffer<'_>) -> DecodeStatus {
        assert!(self.frame_header_is_set, "frame_header_ is not set");
        // Payload decoders are never handed a buffer that runs past the frame.
        assert!(
            db.remaining() <= self.frame_header.payload_length as usize,
            "DecodeBuffer has too much data: {} > {}",
            db.remaining(),
            self.frame_header.payload_length
        );
        self.payload_decoder = D::default();
        self.frame_decoder_state = FrameDecoderState::default();
        self.listener.reset();
        // The header is the only state a payload decoder may expect to be valid when it starts.
        frame_decoder_state_test_util::set_frame_header(
            &self.frame_header,
            &mut self.frame_decoder_state,
        );
        let status = self.payload_decoder.start_decoding_payload(
            &mut self.frame_decoder_state,
            &mut self.listener,
            db,
        );
        if status != DecodeStatus::DecodeInProgress {
            self.fast_decode_count += 1;
        }
        status
    }

    fn resume_decoding(&mut self, db: &mut DecodeBuffer<'_>) -> DecodeStatus {
        let status = self.payload_decoder.resume_decoding_payload(
            &mut self.frame_decoder_state,
            &mut self.listener,
            db,
        );
        if status != DecodeStatus::DecodeInProgress {
            self.slow_decode_count += 1;
        }
        status
    }
}

/// A payload decoder test parameterized by the total padding length, the Pad Length field included, so 0 is
/// unpadded and 256 is a Pad Length of 255. The frame type must allow padding.
pub struct AbstractPaddablePayloadDecoderTest<D: PayloadDecoder, L: CollectorListener> {
    pub t: AbstractPayloadDecoderTest<D, L>,
    pub total_pad_length: usize,
    pub frame_builder: Http2FrameBuilder,
}

impl<D: PayloadDecoder, L: CollectorListener> Deref for AbstractPaddablePayloadDecoderTest<D, L> {
    type Target = AbstractPayloadDecoderTest<D, L>;
    fn deref(&self) -> &Self::Target {
        &self.t
    }
}

impl<D: PayloadDecoder, L: CollectorListener> DerefMut
    for AbstractPaddablePayloadDecoderTest<D, L>
{
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.t
    }
}

impl<D: PayloadDecoder, L: CollectorListener> AbstractPaddablePayloadDecoderTest<D, L> {
    pub fn new(
        frame_type: Http2FrameType,
        flags_affecting_payload_decoding: u8,
        total_pad_length: usize,
    ) -> Self {
        Self {
            t: AbstractPayloadDecoderTest::new(frame_type, flags_affecting_payload_decoding, true),
            total_pad_length,
            frame_builder: Http2FrameBuilder::new(),
        }
    }

    pub fn is_padded(&self) -> bool {
        self.total_pad_length > 0
    }

    /// The Pad Length field's value; only when padded.
    pub fn pad_length(&self) -> usize {
        assert!(self.is_padded());
        self.total_pad_length - 1
    }

    /// Clears the frame builder and appends the Pad Length field when padded.
    pub fn reset(&mut self) {
        self.frame_builder = Http2FrameBuilder::new();
        if self.is_padded() {
            let pad_length = self.pad_length();
            self.frame_builder.append_uint8(pad_length as u8);
        }
    }

    pub fn maybe_append_trailing_padding(&mut self) {
        if self.is_padded() {
            let pad_length = self.pad_length();
            self.frame_builder.append_zeroes(pad_length);
        }
    }

    /// The base's random flags, with PADDED set exactly when padded.
    pub fn rand_flags(&mut self) -> u8 {
        let flags = self.t.rand_flags();
        if self.is_padded() {
            flags | Http2FrameFlag::PADDED
        } else {
            flags & !Http2FrameFlag::PADDED
        }
    }

    /// Checks on_padding_too_long with `expected_missing_length` for `payload`, which with `header` (PADDED) is
    /// empty or has a Pad Length too large for it.
    pub fn verify_detects_padding_too_long_for(
        &mut self,
        payload: &[u8],
        header: &Http2FrameHeader,
        expected_missing_length: usize,
    ) -> AssertionResult {
        self.t.set_frame_header(header);
        let header = *header;
        let validator: Validator<'_, AbstractPayloadDecoderTest<D, L>> =
            Box::new(move |t, _, status| {
                http2_verify_eq!(DecodeStatus::DecodeError, status);
                http2_verify_false!(t.listener.is_in_progress());
                http2_verify_eq!(1, t.listener.size());
                let frame = t.listener.frame(0).unwrap();
                http2_verify_eq!(header, *frame.get_frame_header());
                http2_verify_true!(frame.get_opt_missing_length().is_some());
                http2_verify_eq!(
                    expected_missing_length,
                    frame.get_opt_missing_length().unwrap()
                );
                // on_frame_size_error was not reported.
                http2_verify_false!(frame.get_has_frame_size_error());
                Ok(())
            });
        self.t
            .decode_payload_and_validate_several_ways_with(payload, validator)
    }

    /// Checks on_padding_too_long for a padded payload cut to a random length shorter than its padding, with
    /// random flags (PADDED set) and a random stream id.
    pub fn verify_detects_padding_too_long(&mut self) -> AssertionResult {
        let flags = self.rand_flags() | Http2FrameFlag::PADDED;

        // A payload that is all padding.
        let mut payload_length = 0;
        let mut fb = Http2FrameBuilder::new();
        if self.is_padded() {
            fb.append_uint8(self.pad_length() as u8);
            fb.append_zeroes(self.pad_length());
            payload_length = self.random().uniform(fb.size() as u32) as usize;
        }
        let payload = fb.buffer()[..payload_length].to_vec();

        // The missing length is what was cut off, except that from an empty payload the decoder knows only that
        // the Pad Length field is missing.
        let missing_length = if payload_length == 0 {
            1
        } else {
            fb.size() - payload_length
        };
        let stream_id = self.rand_stream_id();
        let header =
            Http2FrameHeader::new(payload_length as u32, self.t.frame_type, flags, stream_id);
        self.verify_detects_padding_too_long_for(&payload, &header, missing_length)
    }
}

/// Declares `$name`, a FramePartsCollector that a test's listener is built on, as a C++ test's
/// `struct Listener : public FramePartsCollector`.
macro_rules! collector_listener {
    ($name:ident) => {
        #[derive(Default)]
        struct $name($crate::quiche::http2::test_tools::frame_parts_collector::FramePartsCollector);

        impl std::ops::Deref for $name {
            type Target =
                $crate::quiche::http2::test_tools::frame_parts_collector::FramePartsCollector;
            fn deref(&self) -> &Self::Target {
                &self.0
            }
        }

        impl std::ops::DerefMut for $name {
            fn deref_mut(&mut self) -> &mut Self::Target {
                &mut self.0
            }
        }
    };
}

pub(crate) use collector_listener;

/// The pad lengths quiche's paddable tests are instantiated with (INSTANTIATE_TEST_SUITE_P VariousPadLengths).
pub const VARIOUS_PAD_LENGTHS: [usize; 8] = [0, 1, 2, 3, 4, 254, 255, 256];
