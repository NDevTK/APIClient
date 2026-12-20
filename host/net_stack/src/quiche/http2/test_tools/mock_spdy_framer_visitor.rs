//! quiche/http2/test_tools/mock_spdy_framer_visitor.h at 0b2bc13f: a SpdyFramerVisitorInterface that records its
//! calls. quiche's is a gmock mock; here a test reads the record with assert_calls!, which, like a StrictMock
//! under InSequence, fails on a call missing, extra or out of order. Header blocks go to a RecordingHeadersHandler
//! made at on_header_frame_start and dropped at on_header_frame_end, as DelegateHeaderHandling arranges.
//! OnUnknownFrame and OnGoAwayFrameData answer gmock's default, false, unless a test sets the answer.

use crate::quiche::http2::core::http2_frame_decoder_adapter::{
    ExtensionVisitorInterface, SpdyFramerError, SpdyFramerVisitorInterface,
};
use crate::quiche::http2::core::recording_headers_handler::RecordingHeadersHandler;
use crate::quiche::http2::core::spdy_alt_svc_wire_format::AlternativeServiceVector;
use crate::quiche::http2::core::spdy_headers_handler_interface::SpdyHeadersHandlerInterface;
use crate::quiche::http2::core::spdy_protocol::{
    SpdyErrorCode, SpdyFramerDebugVisitorInterface, SpdyPingId, SpdySettingsId, SpdyStreamId,
};

/// One call, with its arguments; a byte argument is copied.
#[derive(Clone, PartialEq, Debug)]
pub enum Call {
    Error(SpdyFramerError, String),
    CommonHeader(SpdyStreamId, usize, u8, u8),
    DataFrameHeader(SpdyStreamId, usize, bool),
    StreamFrameData(SpdyStreamId, Vec<u8>),
    StreamEnd(SpdyStreamId),
    StreamPadLength(SpdyStreamId, usize),
    StreamPadding(SpdyStreamId, usize),
    HeaderFrameStart(SpdyStreamId),
    HeaderFrameEnd(SpdyStreamId),
    RstStream(SpdyStreamId, SpdyErrorCode),
    Settings,
    Setting(SpdySettingsId, u32),
    Ping(SpdyPingId, bool),
    SettingsEnd,
    SettingsAck,
    GoAway(SpdyStreamId, SpdyErrorCode),
    GoAwayFrameData(Vec<u8>),
    /// stream_id, payload_length, has_priority, weight, parent_stream_id, exclusive, fin, end.
    Headers(
        SpdyStreamId,
        usize,
        bool,
        i32,
        SpdyStreamId,
        bool,
        bool,
        bool,
    ),
    WindowUpdate(SpdyStreamId, i32),
    PushPromise(SpdyStreamId, SpdyStreamId, bool),
    Continuation(SpdyStreamId, usize, bool),
    AltSvc(SpdyStreamId, Vec<u8>, AlternativeServiceVector),
    Priority(SpdyStreamId, SpdyStreamId, i32, bool),
    PriorityUpdate(SpdyStreamId, Vec<u8>),
    UnknownFrame(SpdyStreamId, u8),
    UnknownFrameStart(SpdyStreamId, usize, u8, u8),
    UnknownFramePayload(SpdyStreamId, Vec<u8>),
}

#[derive(Default)]
pub struct MockSpdyFramerVisitor {
    pub calls: Vec<Call>,
    /// What on_unknown_frame answers.
    pub unknown_frame_result: bool,
    /// What on_go_away_frame_data answers.
    pub go_away_frame_data_result: bool,
    pub headers_handler: Option<RecordingHeadersHandler>,
    /// The extension and debug visitors the adapter reaches through this one.
    pub extension: Option<Box<dyn ExtensionVisitorInterface>>,
    pub debug: Option<Box<dyn SpdyFramerDebugVisitorInterface>>,
}

impl MockSpdyFramerVisitor {
    /// The calls recorded since the last take.
    pub fn take(&mut self) -> Vec<Call> {
        std::mem::take(&mut self.calls)
    }
}

/// Asserts that a call list is exactly the given patterns, in order; a pattern may carry an `if` guard.
macro_rules! assert_calls {
    ($calls:expr, [$($p:pat $(if $g:expr)?),* $(,)?]) => {{
        let calls: &[$crate::quiche::http2::test_tools::mock_spdy_framer_visitor::Call] = &$calls;
        let mut i = 0usize;
        $(
            assert!(
                i < calls.len() && matches!(&calls[i], $p $(if $g)?),
                "call {i} is not {}: {calls:#?}",
                stringify!($p $(if $g)?)
            );
            i += 1;
        )*
        assert_eq!(i, calls.len(), "unexpected calls after {i}: {calls:#?}");
    }};
}
pub(crate) use assert_calls;

impl SpdyFramerVisitorInterface for MockSpdyFramerVisitor {
    fn on_error(&mut self, error: SpdyFramerError, detailed_error: &str) {
        self.calls
            .push(Call::Error(error, detailed_error.to_owned()));
    }
    fn on_common_header(
        &mut self,
        stream_id: SpdyStreamId,
        length: usize,
        frame_type: u8,
        flags: u8,
    ) {
        self.calls
            .push(Call::CommonHeader(stream_id, length, frame_type, flags));
    }
    fn on_data_frame_header(&mut self, stream_id: SpdyStreamId, length: usize, fin: bool) {
        self.calls
            .push(Call::DataFrameHeader(stream_id, length, fin));
    }
    fn on_stream_frame_data(&mut self, stream_id: SpdyStreamId, data: &[u8]) {
        self.calls
            .push(Call::StreamFrameData(stream_id, data.to_vec()));
    }
    fn on_stream_end(&mut self, stream_id: SpdyStreamId) {
        self.calls.push(Call::StreamEnd(stream_id));
    }
    fn on_stream_pad_length(&mut self, stream_id: SpdyStreamId, value: usize) {
        self.calls.push(Call::StreamPadLength(stream_id, value));
    }
    fn on_stream_padding(&mut self, stream_id: SpdyStreamId, len: usize) {
        self.calls.push(Call::StreamPadding(stream_id, len));
    }
    fn on_header_frame_start(&mut self, stream_id: SpdyStreamId) {
        self.calls.push(Call::HeaderFrameStart(stream_id));
        self.headers_handler.get_or_insert_default();
    }
    fn headers_handler(&mut self) -> &mut dyn SpdyHeadersHandlerInterface {
        self.headers_handler
            .as_mut()
            .expect("on_header_frame_start made the handler")
    }
    fn on_header_frame_end(&mut self, stream_id: SpdyStreamId) {
        self.calls.push(Call::HeaderFrameEnd(stream_id));
        self.headers_handler = None;
    }
    fn on_rst_stream(&mut self, stream_id: SpdyStreamId, error_code: SpdyErrorCode) {
        self.calls.push(Call::RstStream(stream_id, error_code));
    }
    fn on_settings(&mut self) {
        self.calls.push(Call::Settings);
    }
    fn on_setting(&mut self, id: SpdySettingsId, value: u32) {
        self.calls.push(Call::Setting(id, value));
    }
    fn on_ping(&mut self, unique_id: SpdyPingId, is_ack: bool) {
        self.calls.push(Call::Ping(unique_id, is_ack));
    }
    fn on_settings_end(&mut self) {
        self.calls.push(Call::SettingsEnd);
    }
    fn on_settings_ack(&mut self) {
        self.calls.push(Call::SettingsAck);
    }
    fn on_go_away(&mut self, last_accepted_stream_id: SpdyStreamId, error_code: SpdyErrorCode) {
        self.calls
            .push(Call::GoAway(last_accepted_stream_id, error_code));
    }
    fn on_go_away_frame_data(&mut self, goaway_data: &[u8]) -> bool {
        self.calls.push(Call::GoAwayFrameData(goaway_data.to_vec()));
        self.go_away_frame_data_result
    }
    fn on_headers(
        &mut self,
        stream_id: SpdyStreamId,
        payload_length: usize,
        has_priority: bool,
        weight: i32,
        parent_stream_id: SpdyStreamId,
        exclusive: bool,
        fin: bool,
        end: bool,
    ) {
        self.calls.push(Call::Headers(
            stream_id,
            payload_length,
            has_priority,
            weight,
            parent_stream_id,
            exclusive,
            fin,
            end,
        ));
    }
    fn on_window_update(&mut self, stream_id: SpdyStreamId, delta_window_size: i32) {
        self.calls
            .push(Call::WindowUpdate(stream_id, delta_window_size));
    }
    fn on_push_promise(
        &mut self,
        stream_id: SpdyStreamId,
        promised_stream_id: SpdyStreamId,
        end: bool,
    ) {
        self.calls
            .push(Call::PushPromise(stream_id, promised_stream_id, end));
    }
    fn on_continuation(&mut self, stream_id: SpdyStreamId, payload_length: usize, end: bool) {
        self.calls
            .push(Call::Continuation(stream_id, payload_length, end));
    }
    fn on_alt_svc(
        &mut self,
        stream_id: SpdyStreamId,
        origin: &[u8],
        altsvc_vector: &AlternativeServiceVector,
    ) {
        self.calls.push(Call::AltSvc(
            stream_id,
            origin.to_vec(),
            altsvc_vector.clone(),
        ));
    }
    fn on_priority(
        &mut self,
        stream_id: SpdyStreamId,
        parent_stream_id: SpdyStreamId,
        weight: i32,
        exclusive: bool,
    ) {
        self.calls.push(Call::Priority(
            stream_id,
            parent_stream_id,
            weight,
            exclusive,
        ));
    }
    fn on_priority_update(
        &mut self,
        prioritized_stream_id: SpdyStreamId,
        priority_field_value: &[u8],
    ) {
        self.calls.push(Call::PriorityUpdate(
            prioritized_stream_id,
            priority_field_value.to_vec(),
        ));
    }
    fn on_unknown_frame(&mut self, stream_id: SpdyStreamId, frame_type: u8) -> bool {
        self.calls.push(Call::UnknownFrame(stream_id, frame_type));
        self.unknown_frame_result
    }
    fn on_unknown_frame_start(
        &mut self,
        stream_id: SpdyStreamId,
        length: usize,
        frame_type: u8,
        flags: u8,
    ) {
        self.calls.push(Call::UnknownFrameStart(
            stream_id, length, frame_type, flags,
        ));
    }
    fn on_unknown_frame_payload(&mut self, stream_id: SpdyStreamId, payload: &[u8]) {
        self.calls
            .push(Call::UnknownFramePayload(stream_id, payload.to_vec()));
    }
    fn extension_visitor(&mut self) -> Option<&mut dyn ExtensionVisitorInterface> {
        self.extension
            .as_deref_mut()
            .map(|e| e as &mut dyn ExtensionVisitorInterface)
    }
    fn debug_visitor(&mut self) -> Option<&mut dyn SpdyFramerDebugVisitorInterface> {
        self.debug
            .as_deref_mut()
            .map(|d| d as &mut dyn SpdyFramerDebugVisitorInterface)
    }
}
