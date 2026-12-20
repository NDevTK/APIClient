//! Chromium net/spdy/buffered_spdy_framer_unittest.cc at 155.0.8059.84, case for case. SpdyTestUtil, of
//! spdy_test_util_common, is not ported: its kMaxHeaderListSizeForTest is restated here, and ConstructSpdyReply,
//! a HEADERS frame of the block from a framer of its own, is construct_spdy_reply. The visitor's chunk sizes,
//! quiche's rand(), are a fixed sequence. Added: a control that the coalescer's refusal is what the
//! invalid-header case counts.

use std::ops::{Deref, DerefMut};

use super::buffered_spdy_framer::{BufferedSpdyFramer, BufferedSpdyFramerVisitorInterface};
use crate::base::time::{Clock, Time, TimeTicks};
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::quiche::http2::core::http2_frame_decoder_adapter::SpdyFramerError;
use crate::quiche::http2::core::spdy_alt_svc_wire_format::{
    AlternativeService, AlternativeServiceVector,
};
use crate::quiche::http2::core::spdy_framer::{CompressionOption, SpdyFramer};
use crate::quiche::http2::core::spdy_protocol::{
    SETTINGS_INITIAL_WINDOW_SIZE, SETTINGS_MAX_CONCURRENT_STREAMS, SpdyAltSvcIR, SpdyErrorCode,
    SpdyGoAwayIR, SpdyHeadersIR, SpdyPingId, SpdyPushPromiseIR, SpdySerializedFrame,
    SpdySettingsIR, SpdySettingsId, SpdyStreamId,
};
use crate::quiche::http2::test_tools::http2_random::Http2Random;

/// spdy_test_util_common.h's bound on a header list in the tests.
const MAX_HEADER_LIST_SIZE_FOR_TEST: u32 = 1024;

/// The tests' clock, whose time no case reads.
struct ZeroClock;

impl Clock for ZeroClock {
    fn now(&mut self) -> Time {
        Time::UNIX_EPOCH
    }
    fn now_ticks(&mut self) -> TimeTicks {
        TimeTicks::from_microseconds(0)
    }
}

fn buffered_spdy_framer() -> BufferedSpdyFramer {
    BufferedSpdyFramer::new(MAX_HEADER_LIST_SIZE_FOR_TEST, Box::new(ZeroClock))
}

/// What TestBufferedSpdyVisitor's calls record, apart from its framer so the framer can borrow it.
struct TestBufferedSpdyVisitorState {
    error_count: i32,
    setting_count: i32,
    headers_frame_count: i32,
    push_promise_frame_count: i32,
    goaway_count: i32,
    altsvc_count: i32,
    header_stream_id: SpdyStreamId,
    promised_stream_id: SpdyStreamId,
    /// The block of the last on_headers or on_push_promise.
    headers: HttpHeaderBlock,
    goaway_last_accepted_stream_id: SpdyStreamId,
    goaway_error_code: SpdyErrorCode,
    goaway_debug_data: Vec<u8>,
    altsvc_stream_id: SpdyStreamId,
    altsvc_origin: Vec<u8>,
    altsvc_vector: AlternativeServiceVector,
}

/// quiche's TestBufferedSpdyVisitor: a BufferedSpdyFramer and the visitor that counts what it reports.
struct TestBufferedSpdyVisitor {
    buffered_spdy_framer: BufferedSpdyFramer,
    random: Http2Random,
    v: TestBufferedSpdyVisitorState,
}

impl Deref for TestBufferedSpdyVisitor {
    type Target = TestBufferedSpdyVisitorState;
    fn deref(&self) -> &TestBufferedSpdyVisitorState {
        &self.v
    }
}

impl DerefMut for TestBufferedSpdyVisitor {
    fn deref_mut(&mut self) -> &mut TestBufferedSpdyVisitorState {
        &mut self.v
    }
}

impl TestBufferedSpdyVisitor {
    fn new() -> Self {
        Self {
            buffered_spdy_framer: buffered_spdy_framer(),
            random: Http2Random::with_key(
                "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            ),
            v: TestBufferedSpdyVisitorState {
                error_count: 0,
                setting_count: 0,
                headers_frame_count: 0,
                push_promise_frame_count: 0,
                goaway_count: 0,
                altsvc_count: 0,
                header_stream_id: SpdyStreamId::MAX,
                promised_stream_id: SpdyStreamId::MAX,
                headers: HttpHeaderBlock::new(),
                goaway_last_accepted_stream_id: 0,
                goaway_error_code: SpdyErrorCode::ERROR_CODE_NO_ERROR,
                goaway_debug_data: Vec::new(),
                altsvc_stream_id: 0,
                altsvc_origin: Vec::new(),
                altsvc_vector: AlternativeServiceVector::new(),
            },
        }
    }

    /// Runs `frame` through the framer in small chunks of random size, as a socket's reads might come.
    fn simulate_in_framer(&mut self, frame: &SpdySerializedFrame) {
        const MAX_READ_SIZE: usize = 32;
        let mut input = frame.data();
        while !input.is_empty()
            && self.buffered_spdy_framer.spdy_framer_error() == SpdyFramerError::SPDY_NO_ERROR
        {
            let bytes_read =
                self.random.uniform(input.len().min(MAX_READ_SIZE) as u32) as usize + 1;
            let bytes_processed = self
                .buffered_spdy_framer
                .process_input(&input[..bytes_read], &mut self.v);
            input = &input[bytes_processed..];
        }
    }
}

impl BufferedSpdyFramerVisitorInterface for TestBufferedSpdyVisitorState {
    fn on_error(&mut self, _spdy_framer_error: SpdyFramerError) {
        self.error_count += 1;
    }

    fn on_stream_error(&mut self, _stream_id: SpdyStreamId, _description: &str) {
        self.error_count += 1;
    }

    fn on_headers(
        &mut self,
        stream_id: SpdyStreamId,
        _has_priority: bool,
        _weight: i32,
        _parent_stream_id: SpdyStreamId,
        _exclusive: bool,
        _fin: bool,
        headers: HttpHeaderBlock,
        _recv_first_byte_time: TimeTicks,
    ) {
        self.header_stream_id = stream_id;
        self.headers_frame_count += 1;
        self.headers = headers;
    }

    fn on_data_frame_header(&mut self, _stream_id: SpdyStreamId, _length: usize, _fin: bool) {
        panic!("Unexpected OnDataFrameHeader call.");
    }

    fn on_stream_frame_data(&mut self, _stream_id: SpdyStreamId, _data: &[u8]) {
        panic!("Unexpected OnStreamFrameData call.");
    }

    fn on_stream_end(&mut self, _stream_id: SpdyStreamId) {
        panic!("Unexpected OnStreamEnd call.");
    }

    fn on_stream_padding(&mut self, _stream_id: SpdyStreamId, _len: usize) {
        panic!("Unexpected OnStreamPadding call.");
    }

    fn on_settings(&mut self) {}

    fn on_setting(&mut self, _id: SpdySettingsId, _value: u32) {
        self.setting_count += 1;
    }

    fn on_settings_ack(&mut self) {}

    fn on_settings_end(&mut self) {}

    fn on_ping(&mut self, _unique_id: SpdyPingId, _is_ack: bool) {}

    fn on_rst_stream(&mut self, _stream_id: SpdyStreamId, _error_code: SpdyErrorCode) {}

    fn on_go_away(
        &mut self,
        last_accepted_stream_id: SpdyStreamId,
        error_code: SpdyErrorCode,
        debug_data: &[u8],
    ) {
        self.goaway_count += 1;
        self.goaway_last_accepted_stream_id = last_accepted_stream_id;
        self.goaway_error_code = error_code;
        self.goaway_debug_data = debug_data.to_vec();
    }

    fn on_window_update(&mut self, _stream_id: SpdyStreamId, _delta_window_size: i32) {}

    fn on_push_promise(
        &mut self,
        stream_id: SpdyStreamId,
        promised_stream_id: SpdyStreamId,
        headers: HttpHeaderBlock,
    ) {
        self.header_stream_id = stream_id;
        self.push_promise_frame_count += 1;
        self.promised_stream_id = promised_stream_id;
        self.headers = headers;
    }

    fn on_alt_svc(
        &mut self,
        stream_id: SpdyStreamId,
        origin: &[u8],
        altsvc_vector: &AlternativeServiceVector,
    ) {
        self.altsvc_count += 1;
        self.altsvc_stream_id = stream_id;
        self.altsvc_origin = origin.to_vec();
        self.altsvc_vector = altsvc_vector.clone();
    }

    fn on_unknown_frame(&mut self, _stream_id: SpdyStreamId, _frame_type: u8) -> bool {
        true
    }
}

/// SpdyTestUtil::ConstructSpdyReply: a HEADERS frame of `headers` on `stream_id`, from its response framer.
fn construct_spdy_reply(stream_id: SpdyStreamId, headers: HttpHeaderBlock) -> SpdySerializedFrame {
    let mut response_spdy_framer = SpdyFramer::new(CompressionOption::EnableCompression);
    response_spdy_framer.serialize_frame(&SpdyHeadersIR::with_header_block(stream_id, headers))
}

#[test]
fn on_setting() {
    let framer = SpdyFramer::new(CompressionOption::EnableCompression);
    let mut settings_ir = SpdySettingsIR::new();
    settings_ir.add_setting(SETTINGS_INITIAL_WINDOW_SIZE, 2);
    settings_ir.add_setting(SETTINGS_MAX_CONCURRENT_STREAMS, 3);
    let control_frame = framer.serialize_settings(&settings_ir);
    let mut visitor = TestBufferedSpdyVisitor::new();

    visitor.simulate_in_framer(&control_frame);
    assert_eq!(0, visitor.error_count);
    assert_eq!(2, visitor.setting_count);
}

/// A block past the header list limit is an error, and no headers are reported.
#[test]
fn header_list_too_large() {
    let mut headers = HttpHeaderBlock::new();
    let long_header_value = vec![b'x'; 256 * 1024];
    headers.insert((b"foo".as_slice(), long_header_value.as_slice()));
    let headers_ir = SpdyHeadersIR::with_header_block(1, headers);
    let mut framer = buffered_spdy_framer();
    let control_frame = framer.serialize_frame(&headers_ir);

    let mut visitor = TestBufferedSpdyVisitor::new();
    visitor.simulate_in_framer(&control_frame);
    assert_eq!(1, visitor.error_count);
    assert_eq!(0, visitor.headers_frame_count);
    assert_eq!(0, visitor.push_promise_frame_count);
    assert_eq!(HttpHeaderBlock::new(), visitor.headers);
}

/// A block the coalescer refuses is a stream error, after which a valid block reads. Chromium's case sets
/// "alpha" on the first block where it meant the second, which leaves the second empty; so does this one.
#[test]
fn valid_headers_after_invalid_headers() {
    let mut headers = HttpHeaderBlock::new();
    headers.insert((b"invalid".as_slice(), b"\r\n\r\n".as_slice()));
    let headers2 = HttpHeaderBlock::new();
    headers.insert((b"alpha".as_slice(), b"beta".as_slice()));
    let headers_frame = construct_spdy_reply(1, headers);
    let headers_frame2 = construct_spdy_reply(2, headers2);

    let mut visitor = TestBufferedSpdyVisitor::new();
    visitor.simulate_in_framer(&headers_frame);
    assert_eq!(1, visitor.error_count);
    assert_eq!(0, visitor.headers_frame_count);

    visitor.simulate_in_framer(&headers_frame2);
    assert_eq!(1, visitor.error_count);
    assert_eq!(1, visitor.headers_frame_count);
}

#[test]
fn read_headers_header_block() {
    let mut headers = HttpHeaderBlock::new();
    headers.insert((b"alpha".as_slice(), b"beta".as_slice()));
    headers.insert((b"gamma".as_slice(), b"delta".as_slice()));
    let headers_ir = SpdyHeadersIR::with_header_block(1, headers.clone());
    let mut framer = buffered_spdy_framer();
    let control_frame = framer.serialize_frame(&headers_ir);

    let mut visitor = TestBufferedSpdyVisitor::new();
    visitor.simulate_in_framer(&control_frame);
    assert_eq!(0, visitor.error_count);
    assert_eq!(1, visitor.headers_frame_count);
    assert_eq!(0, visitor.push_promise_frame_count);
    assert_eq!(headers, visitor.headers);
}

#[test]
fn read_push_promise_header_block() {
    let mut headers = HttpHeaderBlock::new();
    headers.insert((b"alpha".as_slice(), b"beta".as_slice()));
    headers.insert((b"gamma".as_slice(), b"delta".as_slice()));
    let mut framer = buffered_spdy_framer();
    let push_promise_ir = SpdyPushPromiseIR::with_header_block(1, 2, headers.clone());
    let control_frame = framer.serialize_frame(&push_promise_ir);

    let mut visitor = TestBufferedSpdyVisitor::new();
    visitor.simulate_in_framer(&control_frame);
    assert_eq!(0, visitor.error_count);
    assert_eq!(0, visitor.headers_frame_count);
    assert_eq!(1, visitor.push_promise_frame_count);
    assert_eq!(headers, visitor.headers);
    assert_eq!(1, visitor.header_stream_id);
    assert_eq!(2, visitor.promised_stream_id);
}

#[test]
fn go_away_debug_data() {
    let go_ir = SpdyGoAwayIR::new(2, SpdyErrorCode::ERROR_CODE_FRAME_SIZE_ERROR, "foo");
    let mut framer = buffered_spdy_framer();
    let goaway_frame = framer.serialize_frame(&go_ir);

    let mut visitor = TestBufferedSpdyVisitor::new();
    visitor.simulate_in_framer(&goaway_frame);
    assert_eq!(0, visitor.error_count);
    assert_eq!(1, visitor.goaway_count);
    assert_eq!(2, visitor.goaway_last_accepted_stream_id);
    assert_eq!(
        SpdyErrorCode::ERROR_CODE_FRAME_SIZE_ERROR,
        visitor.goaway_error_code
    );
    assert_eq!(b"foo".as_slice(), visitor.goaway_debug_data);
}

fn alternative_service() -> AlternativeService {
    AlternativeService::new(b"quic", b"alternative.example.org", 443, 86400, vec![])
}

/// An ALTSVC frame on stream 0 has an origin.
#[test]
fn on_alt_svc_on_stream_zero() {
    const ALTSVC_STREAM_ID: SpdyStreamId = 0;
    let mut altsvc_ir = SpdyAltSvcIR::new(ALTSVC_STREAM_ID);
    altsvc_ir.add_altsvc(alternative_service());
    let altsvc_origin = b"https://www.example.org";
    altsvc_ir.set_origin(altsvc_origin.as_slice());
    let mut framer = buffered_spdy_framer();
    let altsvc_frame = framer.serialize_frame(&altsvc_ir);

    let mut visitor = TestBufferedSpdyVisitor::new();
    visitor.simulate_in_framer(&altsvc_frame);
    assert_eq!(0, visitor.error_count);
    assert_eq!(1, visitor.altsvc_count);
    assert_eq!(ALTSVC_STREAM_ID, visitor.altsvc_stream_id);
    assert_eq!(altsvc_origin.as_slice(), visitor.altsvc_origin);
    assert_eq!(1, visitor.altsvc_vector.len());
    assert_eq!(alternative_service(), visitor.altsvc_vector[0]);
}

/// An ALTSVC frame on a stream other than 0 has no origin.
#[test]
fn on_alt_svc_on_nonzero_stream() {
    const ALTSVC_STREAM_ID: SpdyStreamId = 1;
    let mut altsvc_ir = SpdyAltSvcIR::new(ALTSVC_STREAM_ID);
    altsvc_ir.add_altsvc(alternative_service());
    let mut framer = buffered_spdy_framer();
    let altsvc_frame = framer.serialize_frame(&altsvc_ir);

    let mut visitor = TestBufferedSpdyVisitor::new();
    visitor.simulate_in_framer(&altsvc_frame);
    assert_eq!(0, visitor.error_count);
    assert_eq!(1, visitor.altsvc_count);
    assert_eq!(ALTSVC_STREAM_ID, visitor.altsvc_stream_id);
    assert!(visitor.altsvc_origin.is_empty());
    assert_eq!(1, visitor.altsvc_vector.len());
    assert_eq!(alternative_service(), visitor.altsvc_vector[0]);
}

/// Control: without the invalid value, the first block of ValidHeadersAfterInvalidHeaders reads, so the error
/// that case counts is the coalescer's refusal.
#[test]
fn negative_control_valid_headers_without_the_invalid_value() {
    let mut headers = HttpHeaderBlock::new();
    headers.insert((b"alpha".as_slice(), b"beta".as_slice()));
    let mut visitor = TestBufferedSpdyVisitor::new();
    visitor.simulate_in_framer(&construct_spdy_reply(1, headers.clone()));
    assert_eq!(0, visitor.error_count);
    assert_eq!(1, visitor.headers_frame_count);
    assert_eq!(1, visitor.header_stream_id);
    assert_eq!(headers, visitor.headers);
}
