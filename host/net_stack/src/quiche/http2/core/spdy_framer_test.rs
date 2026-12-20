//! quiche/http2/core/spdy_framer_test.cc at 0b2bc13f, case for case: the cases that serialize frames and compare
//! them with the expected bytes, and the cases that read frames through Http2DecoderAdapter. Each runs once, since
//! its USE/NOT_USE parameter picks the ZeroCopyOutputBuffer overloads, which are not ported; for the same reason
//! SpdyFramerPeer::SerializeHeaders and SerializePushPromise are the framer's own methods here, without the
//! iterator they cross-check. Left out: the iterator cases (MultipleContinuationFramesWithIterator,
//! PushPromiseFramesWithIterator, SpdyControlFrameIteratorTest), since the iterators are not ported;
//! CreateDataFrame's checks of SerializeDataFrameHeaderWithPaddingLengthField, likewise; and the checks of
//! TestSpdyVisitor's counters no call writes (zero_length_control_frame_header_data_count_ and the like), which
//! always read 0. A StrictMock's expectations are an exact call sequence here (assert_calls!). Added: negative
//! controls.

use std::cell::RefCell;
use std::ops::{Deref, DerefMut};
use std::rc::Rc;

use super::http2_frame_decoder_adapter::{
    ExtensionVisitorInterface, Http2DecoderAdapter, SpdyFramerError, SpdyFramerVisitorInterface,
    SpdyState,
};
use super::recording_headers_handler::RecordingHeadersHandler;
use super::spdy_alt_svc_wire_format::{AlternativeService, AlternativeServiceVector};
use super::spdy_bitmasks::STREAM_ID_MASK;
use super::spdy_frame_builder::SpdyFrameBuilder;
use super::spdy_framer::{CompressionOption, SpdyFramer};
use super::spdy_headers_handler_interface::SpdyHeadersHandlerInterface;
use super::spdy_protocol::*;
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::quiche::http2::hpack::hpack_encoder::HpackEncoder;
use crate::quiche::http2::test_tools::http2_random::Http2Random;
use crate::quiche::http2::test_tools::mock_spdy_framer_visitor::{
    Call, MockSpdyFramerVisitor, assert_calls,
};

/// CompareFrame: the frame's bytes are `expected`.
fn compare_frame(description: &str, actual_frame: &SpdySerializedFrame, expected: &[u8]) {
    assert_eq!(expected, actual_frame.data(), "{description}");
}

fn framer() -> SpdyFramer {
    SpdyFramer::new(CompressionOption::EnableCompression)
}

#[test]
fn create_data_frame() {
    {
        let description = "'hello' data frame, no FIN";
        let h2_frame_data: &[u8] = &[
            0x00, 0x00, 0x05, // Length: 5
            0x00, //            Type: DATA
            0x00, //            Flags: none
            0x00, 0x00, 0x00, 0x01, // Stream: 1
            b'h', b'e', b'l', b'l', b'o', // Payload
        ];
        let data_ir = SpdyDataIR::new(1, "hello");
        let frame = SpdyFramer::serialize_data(&data_ir);
        compare_frame(description, &frame, h2_frame_data);
    }

    {
        let description = "'hello' data frame with more padding, no FIN";
        let mut h2_frame_data = vec![
            0x00, 0x00, 0xfd, // Length: 253
            0x00, //            Type: DATA
            0x08, //            Flags: PADDED
            0x00, 0x00, 0x00, 0x01, // Stream: 1
            0xf7, //            PadLen: 247 trailing bytes
            b'h', b'e', b'l', b'l', b'o', // Payload
        ];
        h2_frame_data.extend([0u8; 247]);
        let mut data_ir = SpdyDataIR::new(1, "hello");
        // 247 zeros and the pad length field make 248 octets of padding.
        data_ir.set_padding_len(248);
        let frame = SpdyFramer::serialize_data(&data_ir);
        compare_frame(description, &frame, &h2_frame_data);
    }

    {
        let description = "'hello' data frame with few padding, no FIN";
        let h2_frame_data: &[u8] = &[
            0x00, 0x00, 0x0d, // Length: 13
            0x00, //            Type: DATA
            0x08, //            Flags: PADDED
            0x00, 0x00, 0x00, 0x01, // Stream: 1
            0x07, //            PadLen: 7 trailing bytes
            b'h', b'e', b'l', b'l', b'o', // Payload
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // Padding
        ];
        let mut data_ir = SpdyDataIR::new(1, "hello");
        // 7 zeros and the pad length field make 8 octets of padding.
        data_ir.set_padding_len(8);
        let frame = SpdyFramer::serialize_data(&data_ir);
        compare_frame(description, &frame, h2_frame_data);
    }

    {
        let description = "'hello' data frame with 1 byte padding, no FIN";
        let h2_frame_data: &[u8] = &[
            0x00, 0x00, 0x06, // Length: 6
            0x00, //            Type: DATA
            0x08, //            Flags: PADDED
            0x00, 0x00, 0x00, 0x01, // Stream: 1
            0x00, //            PadLen: 0 trailing bytes
            b'h', b'e', b'l', b'l', b'o', // Payload
        ];
        let mut data_ir = SpdyDataIR::new(1, "hello");
        // The pad length field is the 1 octet of padding.
        data_ir.set_padding_len(1);
        let frame = SpdyFramer::serialize_data(&data_ir);
        compare_frame(description, &frame, h2_frame_data);
    }

    {
        let description = "Data frame with negative data byte, no FIN";
        let h2_frame_data: &[u8] = &[
            0x00, 0x00, 0x01, // Length: 1
            0x00, //            Type: DATA
            0x00, //            Flags: none
            0x00, 0x00, 0x00, 0x01, // Stream: 1
            0xff, //            Payload
        ];
        let data_ir = SpdyDataIR::new(1, b"\xff".as_slice());
        let frame = SpdyFramer::serialize_data(&data_ir);
        compare_frame(description, &frame, h2_frame_data);
    }

    {
        let description = "'hello' data frame, with FIN";
        let h2_frame_data: &[u8] = &[
            0x00, 0x00, 0x05, // Length: 5
            0x00, //            Type: DATA
            0x01, //            Flags: END_STREAM
            0x00, 0x00, 0x00, 0x01, // Stream: 1
            0x68, 0x65, 0x6c, 0x6c, 0x6f, // Payload
        ];
        let mut data_ir = SpdyDataIR::new(1, "hello");
        data_ir.set_fin(true);
        let frame = SpdyFramer::serialize_data(&data_ir);
        compare_frame(description, &frame, h2_frame_data);
    }

    {
        let description = "Empty data frame";
        let h2_frame_data: &[u8] = &[
            0x00, 0x00, 0x00, // Length: 0
            0x00, //            Type: DATA
            0x00, //            Flags: none
            0x00, 0x00, 0x00, 0x01, // Stream: 1
        ];
        let data_ir = SpdyDataIR::new(1, "");
        let frame = SpdyFramer::serialize_data(&data_ir);
        compare_frame(description, &frame, h2_frame_data);
    }

    {
        let description = "Data frame with max stream ID";
        let h2_frame_data: &[u8] = &[
            0x00, 0x00, 0x05, // Length: 5
            0x00, //            Type: DATA
            0x01, //            Flags: END_STREAM
            0x7f, 0xff, 0xff, 0xff, // Stream: 0x7fffffff
            0x68, 0x65, 0x6c, 0x6c, 0x6f, // Payload
        ];
        let mut data_ir = SpdyDataIR::new(0x7fffffff, "hello");
        data_ir.set_fin(true);
        let frame = SpdyFramer::serialize_data(&data_ir);
        compare_frame(description, &frame, h2_frame_data);
    }
}

#[test]
fn create_rst_stream() {
    let framer = framer();
    let cases: [(&str, SpdyStreamId, SpdyErrorCode, [u8; 13]); 3] = [
        (
            "RST_STREAM frame",
            1,
            SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR,
            [0, 0, 4, 0x03, 0, 0, 0, 0, 1, 0, 0, 0, 1],
        ),
        (
            "RST_STREAM frame with max stream ID",
            0x7FFFFFFF,
            SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR,
            [0, 0, 4, 0x03, 0, 0x7f, 0xff, 0xff, 0xff, 0, 0, 0, 1],
        ),
        (
            "RST_STREAM frame with max status code",
            0x7FFFFFFF,
            SpdyErrorCode::ERROR_CODE_INTERNAL_ERROR,
            [0, 0, 4, 0x03, 0, 0x7f, 0xff, 0xff, 0xff, 0, 0, 0, 2],
        ),
    ];
    for (description, stream_id, error_code, h2_frame_data) in cases {
        let rst_stream = SpdyRstStreamIR::new(stream_id, error_code);
        let frame = framer.serialize_rst_stream(&rst_stream);
        compare_frame(description, &frame, &h2_frame_data);
    }
}

#[test]
fn create_settings() {
    let framer = framer();
    {
        let description = "Network byte order SETTINGS frame";
        let h2_frame_data: &[u8] = &[
            0x00, 0x00, 0x06, // Length: 6
            0x04, //            Type: SETTINGS
            0x00, //            Flags: none
            0x00, 0x00, 0x00, 0x00, // Stream: 0
            0x00, 0x04, //      Param: INITIAL_WINDOW_SIZE
            0x0a, 0x0b, 0x0c, 0x0d, // Value: 168496141
        ];
        let value = 0x0a0b0c0d;
        let mut settings_ir = SpdySettingsIR::new();
        settings_ir.add_setting(SETTINGS_INITIAL_WINDOW_SIZE, value);
        let frame = framer.serialize_settings(&settings_ir);
        compare_frame(description, &frame, h2_frame_data);
    }

    {
        // The parameters go out in SettingsMap's order, which HTTP/2 does not constrain.
        let description = "Basic SETTINGS frame";
        let h2_frame_data: &[u8] = &[
            0x00, 0x00, 0x18, // Length: 24
            0x04, //            Type: SETTINGS
            0x00, //            Flags: none
            0x00, 0x00, 0x00, 0x00, // Stream: 0
            0x00, 0x01, //      Param: HEADER_TABLE_SIZE
            0x00, 0x00, 0x00, 0x05, // Value: 5
            0x00, 0x02, //      Param: ENABLE_PUSH
            0x00, 0x00, 0x00, 0x06, // Value: 6
            0x00, 0x03, //      Param: MAX_CONCURRENT_STREAMS
            0x00, 0x00, 0x00, 0x07, // Value: 7
            0x00, 0x04, //      Param: INITIAL_WINDOW_SIZE
            0x00, 0x00, 0x00, 0x08, // Value: 8
        ];
        let mut settings_ir = SpdySettingsIR::new();
        settings_ir.add_setting(SETTINGS_HEADER_TABLE_SIZE, 5);
        settings_ir.add_setting(SETTINGS_ENABLE_PUSH, 6);
        settings_ir.add_setting(SETTINGS_MAX_CONCURRENT_STREAMS, 7);
        settings_ir.add_setting(SETTINGS_INITIAL_WINDOW_SIZE, 8);
        let frame = framer.serialize_settings(&settings_ir);
        compare_frame(description, &frame, h2_frame_data);
    }

    {
        let description = "Empty SETTINGS frame";
        let h2_frame_data: &[u8] = &[
            0x00, 0x00, 0x00, // Length: 0
            0x04, //            Type: SETTINGS
            0x00, //            Flags: none
            0x00, 0x00, 0x00, 0x00, // Stream: 0
        ];
        let settings_ir = SpdySettingsIR::new();
        let frame = framer.serialize_settings(&settings_ir);
        compare_frame(description, &frame, h2_frame_data);
    }
}

#[test]
fn create_ping_frame() {
    let framer = framer();
    let description = "PING frame";
    let h2_frame_data: &[u8] = &[
        0x00, 0x00, 0x08, // Length: 8
        0x06, //            Type: PING
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x00, // Stream: 0
        0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xff, // Opaque Data
    ];
    let h2_frame_data_with_ack: &[u8] = &[
        0x00, 0x00, 0x08, // Length: 8
        0x06, //            Type: PING
        0x01, //            Flags: ACK
        0x00, 0x00, 0x00, 0x00, // Stream: 0
        0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xff, // Opaque Data
    ];
    let ping_id: SpdyPingId = 0x123456789abcdeff;
    let mut ping_ir = SpdyPingIR::new(ping_id);
    // Not an ack.
    assert!(!ping_ir.is_ack());
    let frame = framer.serialize_ping(&ping_ir);
    compare_frame(description, &frame, h2_frame_data);

    // An ack.
    ping_ir.set_is_ack(true);
    let frame = framer.serialize_ping(&ping_ir);
    compare_frame(description, &frame, h2_frame_data_with_ack);
}

#[test]
fn create_go_away() {
    let framer = framer();
    {
        let description = "GOAWAY frame";
        let h2_frame_data: &[u8] = &[
            0x00, 0x00, 0x0a, // Length: 10
            0x07, //            Type: GOAWAY
            0x00, //            Flags: none
            0x00, 0x00, 0x00, 0x00, // Stream: 0
            0x00, 0x00, 0x00, 0x00, // Last: 0
            0x00, 0x00, 0x00, 0x00, // Error: NO_ERROR
            0x47, 0x41, //      Description
        ];
        let goaway_ir = SpdyGoAwayIR::new(0, SpdyErrorCode::ERROR_CODE_NO_ERROR, "GA");
        let frame = framer.serialize_go_away(&goaway_ir);
        compare_frame(description, &frame, h2_frame_data);
    }

    {
        let description = "GOAWAY frame with max stream ID, status";
        let h2_frame_data: &[u8] = &[
            0x00, 0x00, 0x0a, // Length: 10
            0x07, //            Type: GOAWAY
            0x00, //            Flags: none
            0x00, 0x00, 0x00, 0x00, // Stream: 0
            0x7f, 0xff, 0xff, 0xff, // Last: 0x7fffffff
            0x00, 0x00, 0x00, 0x02, // Error: INTERNAL_ERROR
            0x47, 0x41, //      Description
        ];
        let goaway_ir =
            SpdyGoAwayIR::new(0x7FFFFFFF, SpdyErrorCode::ERROR_CODE_INTERNAL_ERROR, "GA");
        let frame = framer.serialize_go_away(&goaway_ir);
        compare_frame(description, &frame, h2_frame_data);
    }
}

/// The uncompressed block of the fields bar: foo and foo: bar, each an unindexed literal with a literal name.
const BAR_FOO_FOO_BAR: &[u8] = &[
    0x00, 0x03, b'b', b'a', b'r', 0x03, b'f', b'o', b'o', //
    0x00, 0x03, b'f', b'o', b'o', 0x03, b'b', b'a', b'r',
];

/// The uncompressed block of the fields bar: foo and foo with an empty value.
const BAR_FOO_FOO_EMPTY: &[u8] = &[
    0x00, 0x03, b'b', b'a', b'r', 0x03, b'f', b'o', b'o', //
    0x00, 0x03, b'f', b'o', b'o', 0x00,
];

/// The uncompressed block of an empty name with value foo, then foo: bar.
const EMPTY_FOO_FOO_BAR: &[u8] = &[
    0x00, 0x00, 0x03, b'f', b'o', b'o', //
    0x00, 0x03, b'f', b'o', b'o', 0x03, b'b', b'a', b'r',
];

/// A prioritized HEADERS case: its description, the exclusive flag and parent stream set, if any, and the Stream
/// Dependency field they serialize to.
type PriorityCase = (&'static str, Option<(bool, SpdyStreamId)>, [u8; 4]);

#[test]
fn create_headers_uncompressed() {
    let mut framer = SpdyFramer::new(CompressionOption::DisableCompression);

    {
        let description = "HEADERS frame, no FIN";
        let mut h2_frame_data = vec![
            0x00, 0x00, 0x12, // Length: 18
            0x01, //            Type: HEADERS
            0x04, //            Flags: END_HEADERS
            0x00, 0x00, 0x00, 0x01, // Stream: 1
        ];
        h2_frame_data.extend_from_slice(BAR_FOO_FOO_BAR);
        let mut headers = SpdyHeadersIR::new(1);
        headers.set_header(b"bar", b"foo");
        headers.set_header(b"foo", b"bar");
        let frame = framer.serialize_headers(&headers);
        compare_frame(description, &frame, &h2_frame_data);
    }

    {
        let description = "HEADERS frame with a 0-length header name, FIN, max stream ID";
        let mut h2_frame_data = vec![
            0x00, 0x00, 0x0f, // Length: 15
            0x01, //            Type: HEADERS
            0x05, //            Flags: END_STREAM|END_HEADERS
            0x7f, 0xff, 0xff, 0xff, // Stream: 0x7fffffff
        ];
        h2_frame_data.extend_from_slice(EMPTY_FOO_FOO_BAR);
        let mut headers = SpdyHeadersIR::new(0x7fffffff);
        headers.set_fin(true);
        headers.set_header(b"", b"foo");
        headers.set_header(b"foo", b"bar");
        let frame = framer.serialize_headers(&headers);
        compare_frame(description, &frame, &h2_frame_data);
    }

    {
        let description = "HEADERS frame with a 0-length header val, FIN, max stream ID";
        let mut h2_frame_data = vec![
            0x00, 0x00, 0x0f, // Length: 15
            0x01, //            Type: HEADERS
            0x05, //            Flags: END_STREAM|END_HEADERS
            0x7f, 0xff, 0xff, 0xff, // Stream: 0x7fffffff
        ];
        h2_frame_data.extend_from_slice(BAR_FOO_FOO_EMPTY);
        let mut headers_ir = SpdyHeadersIR::new(0x7fffffff);
        headers_ir.set_fin(true);
        headers_ir.set_header(b"bar", b"foo");
        headers_ir.set_header(b"foo", b"");
        let frame = framer.serialize_headers(&headers_ir);
        compare_frame(description, &frame, &h2_frame_data);
    }

    // With priority: exclusive (bit 31) and parent stream in the Stream Dependency field, weight 220 as 0xdb.
    let priority_cases: [PriorityCase; 3] = [
        (
            "HEADERS frame with a 0-length header val, FIN, max stream ID, pri",
            None,
            [0x00, 0x00, 0x00, 0x00],
        ),
        (
            "HEADERS frame with a 0-length header val, FIN, max stream ID, pri, exclusive=true, \
             parent_stream=0",
            Some((true, 0)),
            [0x80, 0x00, 0x00, 0x00],
        ),
        (
            "HEADERS frame with a 0-length header val, FIN, max stream ID, pri, exclusive=false, \
             parent_stream=max stream ID",
            Some((false, 0x7fffffff)),
            [0x7f, 0xff, 0xff, 0xff],
        ),
    ];
    for (description, dependency, dependency_field) in priority_cases {
        let mut h2_frame_data = vec![
            0x00, 0x00, 0x14, // Length: 20
            0x01, //            Type: HEADERS
            0x25, //            Flags: END_STREAM|END_HEADERS|PRIORITY
            0x7f, 0xff, 0xff, 0xff, // Stream: 0x7fffffff
        ];
        h2_frame_data.extend_from_slice(&dependency_field);
        h2_frame_data.push(0xdb); // Weight: 220
        h2_frame_data.extend_from_slice(BAR_FOO_FOO_EMPTY);
        let mut headers_ir = SpdyHeadersIR::new(0x7fffffff);
        headers_ir.set_fin(true);
        headers_ir.set_has_priority(true);
        headers_ir.set_weight(220);
        if let Some((exclusive, parent_stream_id)) = dependency {
            headers_ir.set_exclusive(exclusive);
            headers_ir.set_parent_stream_id(parent_stream_id);
        }
        headers_ir.set_header(b"bar", b"foo");
        headers_ir.set_header(b"foo", b"");
        let frame = framer.serialize_headers(&headers_ir);
        compare_frame(description, &frame, &h2_frame_data);
    }

    {
        let description = "HEADERS frame with a 0-length header name, FIN, max stream ID, padded";
        let mut h2_frame_data = vec![
            0x00, 0x00, 0x15, // Length: 21
            0x01, //            Type: HEADERS
            0x0d, //            Flags: END_STREAM|END_HEADERS|PADDED
            0x7f, 0xff, 0xff, 0xff, // Stream: 0x7fffffff
            0x05, //            PadLen: 5 trailing bytes
        ];
        h2_frame_data.extend_from_slice(EMPTY_FOO_FOO_BAR);
        h2_frame_data.extend([0u8; 5]); // Padding
        let mut headers_ir = SpdyHeadersIR::new(0x7fffffff);
        headers_ir.set_fin(true);
        headers_ir.set_header(b"", b"foo");
        headers_ir.set_header(b"foo", b"bar");
        headers_ir.set_padding_len(6);
        let frame = framer.serialize_headers(&headers_ir);
        compare_frame(description, &frame, &h2_frame_data);
    }
}

#[test]
fn create_window_update() {
    let cases: [(&str, SpdyStreamId, i32, [u8; 13]); 3] = [
        (
            "WINDOW_UPDATE frame",
            1,
            1,
            [0, 0, 4, 0x08, 0, 0, 0, 0, 1, 0, 0, 0, 1],
        ),
        (
            "WINDOW_UPDATE frame with max stream ID",
            0x7FFFFFFF,
            1,
            [0, 0, 4, 0x08, 0, 0x7f, 0xff, 0xff, 0xff, 0, 0, 0, 1],
        ),
        (
            "WINDOW_UPDATE frame with max window delta",
            1,
            0x7FFFFFFF,
            [0, 0, 4, 0x08, 0, 0, 0, 0, 1, 0x7f, 0xff, 0xff, 0xff],
        ),
    ];
    for (description, stream_id, delta, h2_frame_data) in cases {
        let frame = SpdyFramer::serialize_window_update(&SpdyWindowUpdateIR::new(stream_id, delta));
        compare_frame(description, &frame, &h2_frame_data);
    }
}

#[test]
fn create_push_promise_uncompressed() {
    {
        let mut framer = SpdyFramer::new(CompressionOption::DisableCompression);
        let description = "PUSH_PROMISE frame without padding";
        let mut frame_data = vec![
            0x00, 0x00, 0x16, // Length: 22
            0x05, //            Type: PUSH_PROMISE
            0x04, //            Flags: END_HEADERS
            0x00, 0x00, 0x00, 0x29, // Stream: 41
            0x00, 0x00, 0x00, 0x3a, // Promise: 58
        ];
        frame_data.extend_from_slice(BAR_FOO_FOO_BAR);
        let mut push_promise = SpdyPushPromiseIR::new(41, 58);
        push_promise.set_header(b"bar", b"foo");
        push_promise.set_header(b"foo", b"bar");
        let frame = framer.serialize_push_promise(&push_promise);
        compare_frame(description, &frame, &frame_data);
    }

    {
        let mut framer = SpdyFramer::new(CompressionOption::DisableCompression);
        let description = "PUSH_PROMISE frame with one byte of padding";
        let mut frame_data = vec![
            0x00, 0x00, 0x17, // Length: 23
            0x05, //            Type: PUSH_PROMISE
            0x0c, //            Flags: END_HEADERS|PADDED
            0x00, 0x00, 0x00, 0x29, // Stream: 41
            0x00, //            PadLen: 0 trailing bytes
            0x00, 0x00, 0x00, 0x3a, // Promise: 58
        ];
        frame_data.extend_from_slice(BAR_FOO_FOO_BAR);
        let mut push_promise = SpdyPushPromiseIR::new(41, 58);
        push_promise.set_padding_len(1);
        push_promise.set_header(b"bar", b"foo");
        push_promise.set_header(b"foo", b"bar");
        let frame = framer.serialize_push_promise(&push_promise);
        compare_frame(description, &frame, &frame_data);
    }

    {
        let mut framer = SpdyFramer::new(CompressionOption::DisableCompression);
        let description = "PUSH_PROMISE frame with 177 bytes of padding";
        let mut frame_data = vec![
            0x00, 0x00, 0xc7, // Length: 199
            0x05, //            Type: PUSH_PROMISE
            0x0c, //            Flags: END_HEADERS|PADDED
            0x00, 0x00, 0x00, 0x2a, // Stream: 42
            0xb0, //            PadLen: 176 trailing bytes
            0x00, 0x00, 0x00, 0x39, // Promise: 57
        ];
        frame_data.extend_from_slice(BAR_FOO_FOO_BAR);
        frame_data.extend([0u8; 176]); // Padding
        let mut push_promise = SpdyPushPromiseIR::new(42, 57);
        push_promise.set_padding_len(177);
        push_promise.set_header(b"bar", b"foo");
        push_promise.set_header(b"foo", b"bar");
        let frame = framer.serialize_push_promise(&push_promise);
        compare_frame(description, &frame, &frame_data);
    }
}

/// A regression test for https://crbug.com/464748.
#[test]
fn get_number_required_continuation_frames_test() {
    assert_eq!(1, get_number_required_continuation_frames(16383 + 16374));
    assert_eq!(
        2,
        get_number_required_continuation_frames(16383 + 16374 + 1)
    );
    assert_eq!(
        2,
        get_number_required_continuation_frames(16383 + 2 * 16374)
    );
    assert_eq!(
        3,
        get_number_required_continuation_frames(16383 + 2 * 16374 + 1)
    );
}

#[test]
fn create_continuation_uncompressed() {
    let framer = SpdyFramer::new(CompressionOption::DisableCompression);
    let description = "CONTINUATION frame";
    let mut frame_data = vec![
        0x00, 0x00, 0x12, // Length: 18
        0x09, //            Type: CONTINUATION
        0x04, //            Flags: END_HEADERS
        0x00, 0x00, 0x00, 0x2a, // Stream: 42
    ];
    frame_data.extend_from_slice(BAR_FOO_FOO_BAR);
    let mut header_block = HttpHeaderBlock::new();
    header_block.value_proxy(b"bar").assign(b"foo");
    header_block.value_proxy(b"foo").assign(b"bar");
    let mut encoder = HpackEncoder::new();
    encoder.disable_compression();
    let buffer = encoder.encode_header_block(&header_block);
    let mut continuation = SpdyContinuationIR::new(42);
    continuation.take_encoding(buffer);
    continuation.set_end_headers(true);
    let frame = framer.serialize_continuation(&continuation);
    compare_frame(description, &frame, &frame_data);
}

#[test]
fn create_push_promise_then_continuation_uncompressed() {
    let mut framer = SpdyFramer::new(CompressionOption::DisableCompression);
    let description = "PUSH_PROMISE and CONTINUATION frames with one byte of padding";
    let mut partial_push_promise_frame_data = vec![
        0x00, 0x3f, 0xf6, // Length: 16374
        0x05, //            Type: PUSH_PROMISE
        0x08, //            Flags: PADDED
        0x00, 0x00, 0x00, 0x2a, // Stream: 42
        0x00, //            PadLen: 0 trailing bytes
        0x00, 0x00, 0x00, 0x39, // Promise: 57
        0x00, //            Unindexed Entry
        0x03, //            Name Len: 3
        0x78, 0x78, 0x78, // xxx
        0x7f, 0x80, 0x7f, // Value Len: 16383
    ];
    partial_push_promise_frame_data.extend([0x78u8; 84]); // x
    let mut continuation_frame_data = vec![
        0x00, 0x00, 0x16, // Length: 22
        0x09, //            Type: CONTINUATION
        0x04, //            Flags: END_HEADERS
        0x00, 0x00, 0x00, 0x2a, // Stream: 42
    ];
    continuation_frame_data.extend([0x78u8; 22]); // x

    let mut push_promise = SpdyPushPromiseIR::new(42, 57);
    push_promise.set_padding_len(1);
    let big_value = vec![b'x'; HTTP2_MAX_CONTROL_FRAME_SEND_SIZE];
    push_promise.set_header(b"xxx", &big_value);
    let frame = framer.serialize_push_promise(&push_promise);

    // The first frame holds 9 octets of frame header, 1 of Pad Length, 4 of Promised Stream ID, and 1 + 1 + 3
    // + 3 of the literal's opcode, name length, name and value length; the second frame's header is 9 more.
    let len_non_data_payload = 31;
    assert_eq!(
        HTTP2_MAX_CONTROL_FRAME_SEND_SIZE + len_non_data_payload,
        frame.size()
    );
    let frame_data = frame.data();
    assert_eq!(
        partial_push_promise_frame_data.as_slice(),
        &frame_data[..partial_push_promise_frame_data.len()],
        "{description}"
    );
    let frame_data = &frame_data[HTTP2_MAX_CONTROL_FRAME_SEND_SIZE..];
    assert_eq!(
        continuation_frame_data.as_slice(),
        &frame_data[..continuation_frame_data.len()],
        "{description}"
    );
}

#[test]
fn create_alt_svc() {
    let mut framer = framer();
    let description = "ALTSVC frame";
    let ty = serialize_frame_type(SpdyFrameType::ALTSVC);
    let mut frame_data = vec![
        0x00, 0x00, 0x49, ty, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x06,
    ];
    frame_data.extend_from_slice(b"origin");
    frame_data.extend_from_slice(
        b"pid1=\"host:443\"; ma=5,p%22%3Di%3Ad=\"h_\\\\o\\\"st:123\"; ma=42; v=\"24\"",
    );
    let mut altsvc_ir = SpdyAltSvcIR::new(3);
    altsvc_ir.set_origin("origin");
    altsvc_ir.add_altsvc(AlternativeService::new(b"pid1", b"host", 443, 5, vec![]));
    altsvc_ir.add_altsvc(AlternativeService::new(
        b"p\"=i:d",
        b"h_\\o\"st",
        123,
        42,
        vec![24],
    ));
    let frame = framer.serialize_frame(&altsvc_ir);
    compare_frame(description, &frame, &frame_data);
}

#[test]
fn create_priority() {
    let mut framer = framer();
    let description = "PRIORITY frame";
    let frame_data: &[u8] = &[
        0x00, 0x00, 0x05, // Length: 5
        0x02, //            Type: PRIORITY
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x02, // Stream ID = 2
        0x80, 0x00, 0x00, 0x01, // Exclusive dependency, parent stream ID = 1
        0x10, //            Weight = 16
    ];
    let priority_ir = SpdyPriorityIR::new(2, 1, 17, true);
    let frame = framer.serialize_frame(&priority_ir);
    compare_frame(description, &frame, frame_data);
}

#[test]
fn create_priority_update() {
    let mut framer = framer();
    let description = "PRIORITY_UPDATE frame";
    let ty = serialize_frame_type(SpdyFrameType::PRIORITY_UPDATE);
    let frame_data: &[u8] = &[
        0x00, 0x00, 0x07, // Length: 7
        ty,   //            Type: PRIORITY_UPDATE
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x00, // Stream ID: 0
        0x00, 0x00, 0x00, 0x03, // Prioritized Stream ID: 3
        b'u', b'=', b'0', // Priority Field Value
    ];
    let priority_update_ir = SpdyPriorityUpdateIR::new(0, 3, "u=0");
    let frame = framer.serialize_frame(&priority_update_ir);
    compare_frame(description, &frame, frame_data);
}

#[test]
fn create_accept_ch() {
    let mut framer = framer();
    let description = "ACCEPT_CH frame";
    let ty = serialize_frame_type(SpdyFrameType::ACCEPT_CH);
    let mut frame_data = vec![
        0x00, 0x00, 0x2d, // Length: 45
        ty,   //            Type: ACCEPT_CH
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x00, // Stream ID: 0
        0x00, 0x0f, //      Origin length: 15
    ];
    frame_data.extend_from_slice(b"www.example.com");
    frame_data.extend_from_slice(&[0x00, 0x03]); // Value length: 3
    frame_data.extend_from_slice(b"foo");
    frame_data.extend_from_slice(&[0x00, 0x10]); // Origin length: 16
    frame_data.extend_from_slice(b"mail.example.com");
    frame_data.extend_from_slice(&[0x00, 0x03]); // Value length: 3
    frame_data.extend_from_slice(b"bar");
    let accept_ch_ir = SpdyAcceptChIR::new(vec![
        AcceptChOriginValuePair {
            origin: b"www.example.com".to_vec(),
            value: b"foo".to_vec(),
        },
        AcceptChOriginValuePair {
            origin: b"mail.example.com".to_vec(),
            value: b"bar".to_vec(),
        },
    ]);
    let frame = framer.serialize_frame(&accept_ch_ir);
    compare_frame(description, &frame, &frame_data);
}

#[test]
fn create_unknown() {
    let mut framer = framer();
    let description = "Unknown frame";
    let ty: u8 = 0xaf;
    let flags: u8 = 0x11;
    let length = description.len() as u8;
    let mut frame_data = vec![
        0x00, 0x00, length, // Length
        ty,     //              Type
        flags,  //             Flags
        0x00, 0x00, 0x00, 0x02, // Stream: 2
    ];
    frame_data.extend_from_slice(description.as_bytes()); // Payload
    let unknown_ir = SpdyUnknownIR::new(2, ty, flags, description);
    let frame = framer.serialize_frame(&unknown_ir);
    compare_frame(description, &frame, &frame_data);
}

/// A SpdyUnknownIR with a defined type, a Length field that does not match the payload and exceeds the
/// framer's limits, and a stream id that sets the reserved bit.
#[test]
fn create_unknown_unchecked() {
    let mut framer = framer();
    let description = "Unknown frame";
    let ty: u8 = 0x00;
    let flags: u8 = 0x11;
    let length: u8 = u8::MAX;
    let stream_id: u32 = STREAM_ID_MASK + 42;
    let mut frame_data = vec![
        0x00, 0x00, length, // Length: 255
        ty,     //              Type: DATA
        flags,  //             Flags
        0x80, 0x00, 0x00, 0x29, // Stream: 41, with the reserved bit
    ];
    frame_data.extend_from_slice(description.as_bytes()); // Payload
    let mut unknown_ir = SpdyUnknownIR::new(stream_id, ty, flags, description);
    unknown_ir.set_length(usize::from(length));
    let frame = framer.serialize_frame(&unknown_ir);
    compare_frame(description, &frame, &frame_data);
}

/// Negative control: serialization is compared octet for octet, so a frame one flag or one octet off fails.
#[test]
fn negative_control_one_octet_off() {
    let mut data_ir = SpdyDataIR::new(1, "hello");
    data_ir.set_fin(true);
    let frame = SpdyFramer::serialize_data(&data_ir);
    let mut wrong_flags = frame.data().to_vec();
    wrong_flags[4] = DATA_FLAG_NONE;
    assert_ne!(wrong_flags.as_slice(), frame.data());
    let mut wrong_payload = frame.data().to_vec();
    wrong_payload[9] ^= 1;
    assert_ne!(wrong_payload.as_slice(), frame.data());
}

/// The state TestSpdyVisitor's calls write, apart from its framer and deframer so the deframer can borrow it.
struct TestSpdyVisitorState {
    error_count: i32,
    headers_frame_count: i32,
    push_promise_frame_count: i32,
    goaway_count: i32,
    setting_count: i32,
    settings_ack_sent: i32,
    settings_ack_received: i32,
    continuation_count: i32,
    altsvc_count: i32,
    priority_count: i32,
    test_altsvc_ir: Option<SpdyAltSvcIR>,
    unknown_frame_count: i32,
    on_unknown_frame_result: bool,
    last_window_update_stream: SpdyStreamId,
    last_window_update_delta: i32,
    last_push_promise_stream: SpdyStreamId,
    last_push_promise_promised_stream: SpdyStreamId,
    data_bytes: i32,
    /// The count of RST_STREAM frames.
    fin_frame_count: i32,
    /// The count of HEADERS frames with END_STREAM.
    fin_flag_count: i32,
    /// The count of on_stream_end calls.
    end_of_stream_count: i32,
    data_frame_count: i32,
    unknown_payload_len: usize,
    /// The header block's size bound, which quiche's visitor allocates and this one only states.
    header_buffer_size: usize,
    header_bytes_received: usize,
    header_stream_id: SpdyStreamId,
    header_control_type: SpdyFrameType,
    header_buffer_valid: bool,
    headers_handler: Option<RecordingHeadersHandler>,
    headers: HttpHeaderBlock,
    header_has_priority: bool,
    header_parent_stream_id: SpdyStreamId,
    header_exclusive: bool,
    extension: Option<TestExtension>,
}

/// quiche's TestSpdyVisitor: a deframer, and the visitor that counts what it reports.
struct TestSpdyVisitor {
    deframer: Http2DecoderAdapter,
    /// The chunk sizes simulate_in_framer feeds, quiche's rand(): a fixed sequence.
    random: Http2Random,
    v: TestSpdyVisitorState,
}

impl Deref for TestSpdyVisitor {
    type Target = TestSpdyVisitorState;
    fn deref(&self) -> &TestSpdyVisitorState {
        &self.v
    }
}

impl DerefMut for TestSpdyVisitor {
    fn deref_mut(&mut self) -> &mut TestSpdyVisitorState {
        &mut self.v
    }
}

impl TestSpdyVisitor {
    /// Larger than the maximum frame size, since a header block can continue in CONTINUATION frames.
    const DEFAULT_HEADER_BUFFER_SIZE: usize = 16 * 1024 * 1024;

    /// `option` is the compression of quiche's visitor's own framer, which no case here uses.
    fn new(_option: CompressionOption) -> Self {
        Self {
            deframer: Http2DecoderAdapter::new(),
            random: Http2Random::with_key(
                "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            ),
            v: TestSpdyVisitorState {
                error_count: 0,
                headers_frame_count: 0,
                push_promise_frame_count: 0,
                goaway_count: 0,
                setting_count: 0,
                settings_ack_sent: 0,
                settings_ack_received: 0,
                continuation_count: 0,
                altsvc_count: 0,
                priority_count: 0,
                test_altsvc_ir: None,
                unknown_frame_count: 0,
                on_unknown_frame_result: false,
                last_window_update_stream: 0,
                last_window_update_delta: 0,
                last_push_promise_stream: 0,
                last_push_promise_promised_stream: 0,
                data_bytes: 0,
                fin_frame_count: 0,
                fin_flag_count: 0,
                end_of_stream_count: 0,
                data_frame_count: 0,
                unknown_payload_len: 0,
                header_buffer_size: Self::DEFAULT_HEADER_BUFFER_SIZE,
                header_bytes_received: 0,
                header_stream_id: SpdyStreamId::MAX,
                header_control_type: SpdyFrameType::DATA,
                header_buffer_valid: false,
                headers_handler: None,
                headers: HttpHeaderBlock::new(),
                header_has_priority: false,
                header_parent_stream_id: 0,
                header_exclusive: false,
                extension: None,
            },
        }
    }

    /// Runs `input` through the deframer in small chunks of random size, as a socket's reads might come.
    fn simulate_in_framer(&mut self, mut input: &[u8]) {
        const MAX_READ_SIZE: usize = 32;
        while !input.is_empty()
            && self.deframer.spdy_framer_error() == SpdyFramerError::SPDY_NO_ERROR
        {
            let bytes_read =
                self.random.uniform(input.len().min(MAX_READ_SIZE) as u32) as usize + 1;
            let bytes_processed = self
                .deframer
                .process_input(&input[..bytes_read], &mut self.v);
            input = &input[bytes_processed..];
        }
    }

    fn set_extension_visitor(&mut self, extension: TestExtension) {
        self.v.extension = Some(extension);
    }

    /// Overrides the default header buffer size; before the deframer runs.
    fn set_header_buffer_size(&mut self, header_buffer_size: usize) {
        self.v.header_buffer_size = header_buffer_size;
    }
}

impl TestSpdyVisitorState {
    fn init_header_streaming(
        &mut self,
        header_control_type: SpdyFrameType,
        stream_id: SpdyStreamId,
    ) {
        assert!(
            is_defined_frame_type(serialize_frame_type(header_control_type)),
            "header streaming for an undefined frame type {header_control_type:?}"
        );
        self.header_stream_id = stream_id;
        self.header_control_type = header_control_type;
        self.header_buffer_valid = true;
    }
}

impl SpdyFramerVisitorInterface for TestSpdyVisitorState {
    fn on_error(&mut self, _error: SpdyFramerError, _detailed_error: &str) {
        self.error_count += 1;
    }

    fn on_data_frame_header(&mut self, stream_id: SpdyStreamId, _length: usize, _fin: bool) {
        self.data_frame_count += 1;
        self.header_stream_id = stream_id;
    }

    fn on_stream_frame_data(&mut self, stream_id: SpdyStreamId, data: &[u8]) {
        assert_eq!(self.header_stream_id, stream_id);
        self.data_bytes += data.len() as i32;
    }

    fn on_stream_end(&mut self, stream_id: SpdyStreamId) {
        assert_eq!(self.header_stream_id, stream_id);
        self.end_of_stream_count += 1;
    }

    fn on_stream_pad_length(&mut self, stream_id: SpdyStreamId, _value: usize) {
        assert_eq!(self.header_stream_id, stream_id);
        // The Pad Length field counts among the data bytes.
        self.data_bytes += 1;
    }

    fn on_stream_padding(&mut self, stream_id: SpdyStreamId, len: usize) {
        assert_eq!(self.header_stream_id, stream_id);
        self.data_bytes += len as i32;
    }

    fn on_header_frame_start(&mut self, _stream_id: SpdyStreamId) {
        self.headers_handler.get_or_insert_default();
    }

    fn headers_handler(&mut self) -> &mut dyn SpdyHeadersHandlerInterface {
        self.headers_handler
            .as_mut()
            .expect("on_header_frame_start made the handler")
    }

    fn on_header_frame_end(&mut self, _stream_id: SpdyStreamId) {
        let handler = self
            .headers_handler
            .take()
            .expect("on_header_frame_start made the handler");
        self.headers = handler.decoded_block().clone();
        self.header_bytes_received = handler.uncompressed_header_bytes();
    }

    fn on_rst_stream(&mut self, _stream_id: SpdyStreamId, _error_code: SpdyErrorCode) {
        self.fin_frame_count += 1;
    }

    fn on_setting(&mut self, _id: SpdySettingsId, _value: u32) {
        self.setting_count += 1;
    }

    fn on_settings_ack(&mut self) {
        self.settings_ack_received += 1;
    }

    fn on_settings_end(&mut self) {
        self.settings_ack_sent += 1;
    }

    fn on_ping(&mut self, unique_id: SpdyPingId, is_ack: bool) {
        panic!("OnPing({unique_id}, {is_ack}) reached a visitor that expects no PING");
    }

    fn on_go_away(&mut self, _last_accepted_stream_id: SpdyStreamId, _error_code: SpdyErrorCode) {
        self.goaway_count += 1;
    }

    fn on_headers(
        &mut self,
        stream_id: SpdyStreamId,
        _payload_length: usize,
        has_priority: bool,
        _weight: i32,
        parent_stream_id: SpdyStreamId,
        exclusive: bool,
        fin: bool,
        _end: bool,
    ) {
        self.headers_frame_count += 1;
        self.init_header_streaming(SpdyFrameType::HEADERS, stream_id);
        if fin {
            self.fin_flag_count += 1;
        }
        self.header_has_priority = has_priority;
        self.header_parent_stream_id = parent_stream_id;
        self.header_exclusive = exclusive;
    }

    fn on_window_update(&mut self, stream_id: SpdyStreamId, delta_window_size: i32) {
        self.last_window_update_stream = stream_id;
        self.last_window_update_delta = delta_window_size;
    }

    fn on_push_promise(
        &mut self,
        stream_id: SpdyStreamId,
        promised_stream_id: SpdyStreamId,
        _end: bool,
    ) {
        self.push_promise_frame_count += 1;
        self.init_header_streaming(SpdyFrameType::PUSH_PROMISE, stream_id);
        self.last_push_promise_stream = stream_id;
        self.last_push_promise_promised_stream = promised_stream_id;
    }

    fn on_continuation(&mut self, _stream_id: SpdyStreamId, _payload_size: usize, _end: bool) {
        self.continuation_count += 1;
    }

    fn on_alt_svc(
        &mut self,
        stream_id: SpdyStreamId,
        origin: &[u8],
        altsvc_vector: &AlternativeServiceVector,
    ) {
        let mut ir = SpdyAltSvcIR::new(stream_id);
        if !origin.is_empty() {
            ir.set_origin(origin);
        }
        for altsvc in altsvc_vector {
            ir.add_altsvc(altsvc.clone());
        }
        self.test_altsvc_ir = Some(ir);
        self.altsvc_count += 1;
    }

    fn on_priority(
        &mut self,
        _stream_id: SpdyStreamId,
        _parent_stream_id: SpdyStreamId,
        _weight: i32,
        _exclusive: bool,
    ) {
        self.priority_count += 1;
    }

    fn on_priority_update(
        &mut self,
        _prioritized_stream_id: SpdyStreamId,
        _priority_field_value: &[u8],
    ) {
    }

    fn on_unknown_frame(&mut self, _stream_id: SpdyStreamId, _frame_type: u8) -> bool {
        self.on_unknown_frame_result
    }

    fn on_unknown_frame_start(
        &mut self,
        _stream_id: SpdyStreamId,
        _length: usize,
        _frame_type: u8,
        _flags: u8,
    ) {
        self.unknown_frame_count += 1;
    }

    fn on_unknown_frame_payload(&mut self, _stream_id: SpdyStreamId, payload: &[u8]) {
        self.unknown_payload_len += payload.len();
    }

    fn extension_visitor(&mut self) -> Option<&mut dyn ExtensionVisitorInterface> {
        self.extension
            .as_mut()
            .map(|e| e as &mut dyn ExtensionVisitorInterface)
    }
}

/// quiche's TestExtension: keeps what it is given.
#[derive(Default)]
struct TestExtension {
    settings_received: Vec<(SpdySettingsId, u32)>,
    stream_id: SpdyStreamId,
    length: usize,
    type_: u8,
    flags: u8,
    payload: Vec<u8>,
}

impl ExtensionVisitorInterface for TestExtension {
    fn on_setting(&mut self, id: SpdySettingsId, value: u32) {
        self.settings_received.push((id, value));
    }

    fn on_frame_header(
        &mut self,
        stream_id: SpdyStreamId,
        length: usize,
        frame_type: u8,
        flags: u8,
    ) -> bool {
        self.stream_id = stream_id;
        self.length = length;
        self.type_ = frame_type;
        self.flags = flags;
        true
    }

    fn on_frame_payload(&mut self, data: &[u8]) {
        self.payload.extend_from_slice(data);
    }
}

/// A HEADERS frame's block decodes back into the block serialized.
#[test]
fn header_block_in_buffer() {
    let mut framer = SpdyFramer::new(CompressionOption::DisableCompression);
    let mut headers = SpdyHeadersIR::new(1);
    headers.set_header(b"alpha", b"beta");
    headers.set_header(b"gamma", b"charlie");
    headers.set_header(b"cookie", b"key1=value1; key2=value2");
    let frame = framer.serialize_headers(&headers);

    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(frame.data());

    assert_eq!(*headers.header_block(), visitor.headers);
}

/// A frame cut short yields no header block.
#[test]
fn undersized_header_block_in_buffer() {
    let mut framer = SpdyFramer::new(CompressionOption::DisableCompression);
    let mut headers = SpdyHeadersIR::new(1);
    headers.set_header(b"alpha", b"beta");
    headers.set_header(b"gamma", b"charlie");
    let frame = framer.serialize_headers(&headers);

    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(&frame.data()[..frame.size() - 2]);

    assert!(visitor.headers.is_empty());
}

/// A HEADERS frame's stream dependency decodes back.
#[test]
fn header_stream_dependency_values() {
    let mut framer = SpdyFramer::new(CompressionOption::DisableCompression);
    for parent_stream_id in [0, 3] {
        for exclusive in [true, false] {
            let mut headers = SpdyHeadersIR::new(1);
            headers.set_has_priority(true);
            headers.set_parent_stream_id(parent_stream_id);
            headers.set_exclusive(exclusive);
            let frame = framer.serialize_headers(&headers);

            let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
            visitor.simulate_in_framer(frame.data());

            assert!(visitor.header_has_priority);
            assert_eq!(parent_stream_id, visitor.header_parent_stream_id);
            assert_eq!(exclusive, visitor.header_exclusive);
        }
    }
}

/// A DATA frame whose length is the default maximum frame size is no error.
#[test]
fn accept_max_frame_size_setting() {
    let mut visitor = MockSpdyFramerVisitor::default();
    let mut deframer = Http2DecoderAdapter::new();
    let h2_frame_data: &[u8] = &[
        0x00, 0x40, 0x00, // Length: 2^14
        0x00, //            Type: DATA
        0x00, //            Flags: None
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x00, 0x00, 0x00, 0x00, // Junk payload
    ];
    deframer.process_input(h2_frame_data, &mut visitor);
    assert_calls!(
        visitor.take(),
        [
            Call::CommonHeader(1, 16384, 0x0, 0x0),
            Call::DataFrameHeader(1, 16384, false),
            Call::StreamFrameData(1, d) if d.len() == 4,
        ]
    );
    assert!(!deframer.has_error());
}

/// A DATA frame longer than the default maximum frame size is SPDY_OVERSIZED_PAYLOAD.
#[test]
fn exceed_max_frame_size_setting() {
    let mut visitor = MockSpdyFramerVisitor::default();
    let mut deframer = Http2DecoderAdapter::new();
    let h2_frame_data: &[u8] = &[
        0x00, 0x40, 0x01, // Length: 2^14 + 1
        0x00, //            Type: DATA
        0x00, //            Flags: None
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x00, 0x00, 0x00, 0x00, // Junk payload
    ];
    deframer.process_input(h2_frame_data, &mut visitor);
    assert_calls!(
        visitor.take(),
        [
            Call::CommonHeader(1, 16385, 0x0, 0x0),
            Call::Error(SpdyFramerError::SPDY_OVERSIZED_PAYLOAD, _),
        ]
    );
    assert!(deframer.has_error());
    assert_eq!(
        SpdyFramerError::SPDY_OVERSIZED_PAYLOAD,
        deframer.spdy_framer_error()
    );
}

/// Past a larger maximum frame size set first, a DATA frame of that length is no error.
#[test]
fn accept_larger_max_frame_size_setting() {
    let mut visitor = MockSpdyFramerVisitor::default();
    let mut deframer = Http2DecoderAdapter::new();
    const BIG_FRAME_SIZE: usize = (1 << 14) + 1;
    deframer.set_max_frame_size(BIG_FRAME_SIZE);
    let h2_frame_data: &[u8] = &[
        0x00, 0x40, 0x01, // Length: 2^14 + 1
        0x00, //            Type: DATA
        0x00, //            Flags: None
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x00, 0x00, 0x00, 0x00, // Junk payload
    ];
    deframer.process_input(h2_frame_data, &mut visitor);
    assert_calls!(
        visitor.take(),
        [
            Call::CommonHeader(1, BIG_FRAME_SIZE, 0x0, 0x0),
            Call::DataFrameHeader(1, BIG_FRAME_SIZE, false),
            Call::StreamFrameData(1, d) if d.len() == 4,
        ]
    );
    assert!(!deframer.has_error());
}

/// A DATA frame whose Pad Length exceeds its payload is SPDY_INVALID_PADDING.
#[test]
fn oversized_data_padding_error() {
    let mut visitor = MockSpdyFramerVisitor::default();
    let mut deframer = Http2DecoderAdapter::new();
    let h2_frame_data: &[u8] = &[
        0x00, 0x00, 0x05, // Length: 5
        0x00, //            Type: DATA
        0x09, //            Flags: END_STREAM|PADDED
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0xff, //            PadLen: 255 trailing bytes (Too Long)
        0x00, 0x00, 0x00, 0x00, // Padding
    ];
    assert!(h2_frame_data.len() > deframer.process_input(h2_frame_data, &mut visitor));
    assert_calls!(
        visitor.take(),
        [
            Call::CommonHeader(1, 5, 0x0, 0x9),
            Call::DataFrameHeader(1, 5, true),
            Call::StreamPadding(1, 1),
            Call::Error(SpdyFramerError::SPDY_INVALID_PADDING, _),
        ]
    );
    assert!(deframer.has_error());
    assert_eq!(
        SpdyFramerError::SPDY_INVALID_PADDING,
        deframer.spdy_framer_error()
    );
}

/// A DATA frame whose Pad Length fits its payload is no error.
#[test]
fn correctly_sized_data_padding_no_error() {
    let mut visitor = MockSpdyFramerVisitor::default();
    let mut deframer = Http2DecoderAdapter::new();
    let h2_frame_data: &[u8] = &[
        0x00, 0x00, 0x05, // Length: 5
        0x00, //            Type: DATA
        0x08, //            Flags: PADDED
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x04, //            PadLen: 4 trailing bytes
        0x00, 0x00, 0x00, 0x00, // Padding
    ];
    assert_eq!(
        h2_frame_data.len(),
        deframer.process_input(h2_frame_data, &mut visitor)
    );
    // No on_stream_frame_data, since there is only padding.
    assert_calls!(
        visitor.take(),
        [
            Call::CommonHeader(1, 5, 0x0, 0x8),
            Call::DataFrameHeader(1, 5, false),
            Call::StreamPadLength(1, 4),
            Call::StreamPadding(1, 4),
        ]
    );
    assert!(!deframer.has_error());
    assert_eq!(SpdyFramerError::SPDY_NO_ERROR, deframer.spdy_framer_error());
}

/// A HEADERS frame whose Pad Length exceeds its payload is SPDY_INVALID_PADDING, and the rest of it is consumed.
#[test]
fn oversized_headers_padding_error() {
    let mut visitor = MockSpdyFramerVisitor::default();
    let mut deframer = Http2DecoderAdapter::new();
    let h2_frame_data: &[u8] = &[
        0x00, 0x00, 0x05, // Length: 5
        0x01, //            Type: HEADERS
        0x08, //            Flags: PADDED
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0xff, //            PadLen: 255 trailing bytes (Too Long)
        0x00, 0x00, 0x00, 0x00, // Padding
    ];
    assert_eq!(
        h2_frame_data.len(),
        deframer.process_input(h2_frame_data, &mut visitor)
    );
    assert_calls!(
        visitor.take(),
        [
            Call::CommonHeader(1, 5, 0x1, 0x8),
            Call::Headers(1, 5, false, 0, 0, false, false, false),
            Call::HeaderFrameStart(1),
            Call::Error(SpdyFramerError::SPDY_INVALID_PADDING, _),
        ]
    );
    assert!(deframer.has_error());
    assert_eq!(
        SpdyFramerError::SPDY_INVALID_PADDING,
        deframer.spdy_framer_error()
    );
}

/// A HEADERS frame whose Pad Length fits its payload is no error.
#[test]
fn correctly_sized_headers_padding_no_error() {
    let mut visitor = MockSpdyFramerVisitor::default();
    let mut deframer = Http2DecoderAdapter::new();
    let h2_frame_data: &[u8] = &[
        0x00, 0x00, 0x05, // Length: 5
        0x01, //            Type: HEADERS
        0x08, //            Flags: PADDED
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x04, //            PadLen: 4 trailing bytes
        0x00, 0x00, 0x00, 0x00, // Padding
    ];
    assert_eq!(
        h2_frame_data.len(),
        deframer.process_input(h2_frame_data, &mut visitor)
    );
    assert_calls!(
        visitor.take(),
        [
            Call::CommonHeader(1, 5, 0x1, 0x8),
            Call::Headers(1, 5, false, 0, 0, false, false, false),
            Call::HeaderFrameStart(1),
        ]
    );
    assert!(!deframer.has_error());
    assert_eq!(SpdyFramerError::SPDY_NO_ERROR, deframer.spdy_framer_error());
}

/// Reads `frame` through a new deframer and expects the error `error` from its common header alone, before the
/// whole frame is read: the shared shape of the stream-id cases.
fn expect_error_at_common_header(
    frame: &[u8],
    stream_id: SpdyStreamId,
    frame_type: u8,
    error: SpdyFramerError,
) {
    let mut visitor = MockSpdyFramerVisitor::default();
    let mut deframer = Http2DecoderAdapter::new();
    assert!(frame.len() > deframer.process_input(frame, &mut visitor));
    assert_calls!(
        visitor.take(),
        [
            Call::CommonHeader(s, _, t, _) if *s == stream_id && *t == frame_type,
            Call::Error(e, _) if *e == error,
        ]
    );
    assert!(deframer.has_error());
    assert_eq!(error, deframer.spdy_framer_error());
}

/// DATA on stream 0 is SPDY_INVALID_STREAM_ID.
#[test]
fn data_with_stream_id_zero() {
    let data_ir = SpdyDataIR::new(0, "hello");
    let frame = SpdyFramer::serialize_data(&data_ir);
    expect_error_at_common_header(
        frame.data(),
        0,
        0x0,
        SpdyFramerError::SPDY_INVALID_STREAM_ID,
    );
}

/// HEADERS on stream 0 is SPDY_INVALID_STREAM_ID.
#[test]
fn headers_with_stream_id_zero() {
    let mut headers = SpdyHeadersIR::new(0);
    headers.set_header(b"alpha", b"beta");
    let frame = framer().serialize_headers(&headers);
    expect_error_at_common_header(
        frame.data(),
        0,
        0x1,
        SpdyFramerError::SPDY_INVALID_STREAM_ID,
    );
}

/// PRIORITY on stream 0 is SPDY_INVALID_STREAM_ID.
#[test]
fn priority_with_stream_id_zero() {
    let priority_ir = SpdyPriorityIR::new(0, 1, 16, true);
    let frame = framer().serialize_frame(&priority_ir);
    expect_error_at_common_header(
        frame.data(),
        0,
        0x2,
        SpdyFramerError::SPDY_INVALID_STREAM_ID,
    );
}

/// RST_STREAM on stream 0 is SPDY_INVALID_STREAM_ID.
#[test]
fn rst_stream_with_stream_id_zero() {
    let rst_stream_ir = SpdyRstStreamIR::new(0, SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR);
    let frame = framer().serialize_rst_stream(&rst_stream_ir);
    expect_error_at_common_header(
        frame.data(),
        0,
        0x3,
        SpdyFramerError::SPDY_INVALID_STREAM_ID,
    );
}

/// SETTINGS off stream 0 is SPDY_INVALID_STREAM_ID.
#[test]
fn settings_with_stream_id_not_zero() {
    let h2_frame_data: &[u8] = &[
        0x00, 0x00, 0x06, // Length: 6
        0x04, //            Type: SETTINGS
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x00, 0x04, //      Param: INITIAL_WINDOW_SIZE
        0x0a, 0x0b, 0x0c, 0x0d, // Value: 168496141
    ];
    expect_error_at_common_header(
        h2_frame_data,
        1,
        0x4,
        SpdyFramerError::SPDY_INVALID_STREAM_ID,
    );
}

/// GOAWAY off stream 0 is SPDY_INVALID_STREAM_ID.
#[test]
fn goaway_with_stream_id_not_zero() {
    let h2_frame_data: &[u8] = &[
        0x00, 0x00, 0x0a, // Length: 10
        0x07, //            Type: GOAWAY
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x00, 0x00, 0x00, 0x00, // Last: 0
        0x00, 0x00, 0x00, 0x00, // Error: NO_ERROR
        0x47, 0x41, //      Description
    ];
    expect_error_at_common_header(
        h2_frame_data,
        1,
        0x7,
        SpdyFramerError::SPDY_INVALID_STREAM_ID,
    );
}

/// CONTINUATION on stream 0 is SPDY_INVALID_STREAM_ID.
#[test]
fn continuation_with_stream_id_zero() {
    let mut continuation = SpdyContinuationIR::new(0);
    continuation.take_encoding(b"some nonsense encoding".to_vec());
    continuation.set_end_headers(true);
    let frame = framer().serialize_continuation(&continuation);
    expect_error_at_common_header(
        frame.data(),
        0,
        0x9,
        SpdyFramerError::SPDY_INVALID_STREAM_ID,
    );
}

/// PUSH_PROMISE on stream 0 is SPDY_INVALID_STREAM_ID.
#[test]
fn push_promise_with_stream_id_zero() {
    let mut push_promise = SpdyPushPromiseIR::new(0, 4);
    push_promise.set_header(b"alpha", b"beta");
    let frame = framer().serialize_push_promise(&push_promise);
    expect_error_at_common_header(
        frame.data(),
        0,
        0x5,
        SpdyFramerError::SPDY_INVALID_STREAM_ID,
    );
}

/// PUSH_PROMISE promising stream 0 is SPDY_INVALID_CONTROL_FRAME.
#[test]
fn push_promise_with_promised_stream_id_zero() {
    let mut visitor = MockSpdyFramerVisitor::default();
    let mut deframer = Http2DecoderAdapter::new();
    let mut push_promise = SpdyPushPromiseIR::new(3, 0);
    push_promise.set_header(b"alpha", b"beta");
    let frame = framer().serialize_push_promise(&push_promise);
    deframer.process_input(frame.data(), &mut visitor);
    assert_calls!(
        visitor.take(),
        [
            Call::CommonHeader(3, _, 0x5, _),
            Call::Error(SpdyFramerError::SPDY_INVALID_CONTROL_FRAME, _),
        ]
    );
    assert!(deframer.has_error());
    assert_eq!(
        SpdyFramerError::SPDY_INVALID_CONTROL_FRAME,
        deframer.spdy_framer_error()
    );
}

/// A value holding a NUL decodes back whole.
#[test]
fn multi_value_header() {
    let value: &[u8] = b"value1\0value2";
    let mut header_set = HttpHeaderBlock::new();
    header_set.insert((b"name".as_slice(), value));
    let mut encoder = HpackEncoder::new();
    encoder.disable_compression();
    let buffer = encoder.encode_header_block(&header_set);
    let mut frame = SpdyFrameBuilder::new(1024);
    frame.begin_new_frame_with_length(
        SpdyFrameType::HEADERS,
        HEADERS_FLAG_PRIORITY | HEADERS_FLAG_END_HEADERS,
        3,
        buffer.len() + 5, // The priority fields.
    );
    frame.write_uint32(0); // Exclusive flag and parent stream.
    frame.write_uint8(255); // Weight.
    frame.write_bytes(&buffer);
    let control_frame = frame.take();

    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(control_frame.data());

    let headers: Vec<(&[u8], &[u8])> = visitor.headers.iter().collect();
    assert_eq!(vec![(b"name".as_slice(), value)], headers);
}

/// A block with an empty value serializes (https://crbug.com/172383).
#[test]
fn compress_empty_headers() {
    let mut headers = SpdyHeadersIR::new(1);
    headers.set_header(b"server", b"SpdyServer 1.0");
    headers.set_header(b"date", b"Mon 12 Jan 2009 12:12:12 PST");
    headers.set_header(b"status", b"200");
    headers.set_header(b"version", b"HTTP/1.1");
    headers.set_header(b"content-type", b"text/html");
    headers.set_header(b"content-length", b"12");
    headers.set_header(b"x-empty-header", b"");

    let mut framer = SpdyFramer::new(CompressionOption::EnableCompression);
    framer.serialize_headers(&headers);
}

/// HEADERS, DATA and RST_STREAM frames on two streams: HEADERS with PRIORITY and END_HEADERS first.
const BASIC_H2_INPUT: [&[u8]; 9] = [
    &[
        0x00, 0x00, 0x05, // Length: 5
        0x01, //            Type: HEADERS
        0x24, //            Flags: END_HEADERS|PRIORITY
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x00, 0x00, 0x00, 0x00, // Parent: 0
        0x82, //            Weight: 131
    ],
    &[
        0x00, 0x00, 0x01, // Length: 1
        0x01, //            Type: HEADERS
        0x04, //            Flags: END_HEADERS
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x8c, //            :status: 200
    ],
    &[
        0x00, 0x00, 0x0c, // Length: 12
        0x00, //            Type: DATA
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0xde, 0xad, 0xbe, 0xef, // Payload
        0xde, 0xad, 0xbe, 0xef, //
        0xde, 0xad, 0xbe, 0xef, //
    ],
    &[
        0x00, 0x00, 0x05, // Length: 5
        0x01, //            Type: HEADERS
        0x24, //            Flags: END_HEADERS|PRIORITY
        0x00, 0x00, 0x00, 0x03, // Stream: 3
        0x00, 0x00, 0x00, 0x00, // Parent: 0
        0x82, //            Weight: 131
    ],
    &[
        0x00, 0x00, 0x08, // Length: 8
        0x00, //            Type: DATA
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x03, // Stream: 3
        0xde, 0xad, 0xbe, 0xef, // Payload
        0xde, 0xad, 0xbe, 0xef, //
    ],
    &[
        0x00, 0x00, 0x04, // Length: 4
        0x00, //            Type: DATA
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0xde, 0xad, 0xbe, 0xef, // Payload
    ],
    &[
        0x00, 0x00, 0x04, // Length: 4
        0x03, //            Type: RST_STREAM
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x00, 0x00, 0x00, 0x08, // Error: CANCEL
    ],
    &[
        0x00, 0x00, 0x00, // Length: 0
        0x00, //            Type: DATA
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x03, // Stream: 3
    ],
    &[
        0x00, 0x00, 0x04, // Length: 4
        0x03, //            Type: RST_STREAM
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x03, // Stream: 3
        0x00, 0x00, 0x00, 0x08, // Error: CANCEL
    ],
];

#[test]
fn basic() {
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(&BASIC_H2_INPUT.concat());

    assert_eq!(24, visitor.data_bytes);
    assert_eq!(0, visitor.error_count);
    assert_eq!(2, visitor.fin_frame_count);
    assert_eq!(3, visitor.headers_frame_count);
    assert_eq!(0, visitor.fin_flag_count);
    assert_eq!(0, visitor.end_of_stream_count);
    assert_eq!(4, visitor.data_frame_count);
}

/// The deframer reports nothing after the visitor stops it. quiche's visitor calls StopProcessing from inside
/// on_data_frame_header; here the input is cut just after that frame's header, and stop_processing comes between
/// the two process_input calls, at the same point.
#[test]
fn basic_with_error() {
    let frames: &[&[u8]] = &[
        &[
            0x00, 0x00, 0x01, // Length: 1
            0x01, //            Type: HEADERS
            0x04, //            Flags: END_HEADERS
            0x00, 0x00, 0x00, 0x01, // Stream: 1
            0x8c, //            :status: 200
        ],
        &[
            0x00, 0x00, 0x0c, // Length: 12
            0x00, //            Type: DATA
            0x00, //            Flags: none
            0x00, 0x00, 0x00, 0x01, // Stream: 1
            0xde, 0xad, 0xbe, 0xef, // Payload
            0xde, 0xad, 0xbe, 0xef, //
            0xde, 0xad, 0xbe, 0xef, //
        ],
        &[
            0x00, 0x00, 0x06, // Length: 6
            0x01, //            Type: HEADERS
            0x24, //            Flags: END_HEADERS|PRIORITY
            0x00, 0x00, 0x00, 0x03, // Stream: 3
            0x00, 0x00, 0x00, 0x00, // Parent: 0
            0x82, //            Weight: 131
            0x8c, //            :status: 200
        ],
        &[
            0x00, 0x00, 0x08, // Length: 8
            0x00, //            Type: DATA
            0x00, //            Flags: none
            0x00, 0x00, 0x00, 0x03, // Stream: 3
            0xde, 0xad, 0xbe, 0xef, // Payload
            0xde, 0xad, 0xbe, 0xef, //
        ],
        &[
            0x00, 0x00, 0x04, // Length: 4
            0x00, //            Type: DATA
            0x00, //            Flags: none
            0x00, 0x00, 0x00, 0x01, // Stream: 1
            0xde, 0xad, 0xbe, 0xef, // Payload
        ],
        &[
            0x00, 0x00, 0x04, // Length: 4
            0x03, //            Type: RST_STREAM
            0x00, //            Flags: none
            0x00, 0x00, 0x00, 0x01, // Stream: 1
            0x00, 0x00, 0x00, 0x08, // Error: CANCEL
        ],
        &[
            0x00, 0x00, 0x00, // Length: 0
            0x00, //            Type: DATA
            0x00, //            Flags: none
            0x00, 0x00, 0x00, 0x03, // Stream: 3
        ],
        &[
            0x00, 0x00, 0x04, // Length: 4
            0x03, //            Type: RST_STREAM
            0x00, //            Flags: none
            0x00, 0x00, 0x00, 0x03, // Stream: 3
            0x00, 0x00, 0x00, 0x08, // Error: CANCEL
        ],
    ];
    let h2_input = frames.concat();
    // The end of stream 3's DATA frame header.
    let cut = 10 + 21 + 15 + 9;

    let mut visitor = MockSpdyFramerVisitor::default();
    let mut deframer = Http2DecoderAdapter::new();
    let mut processed = deframer.process_input(&h2_input[..cut], &mut visitor);
    deframer.stop_processing(&mut visitor);
    processed += deframer.process_input(&h2_input[cut..], &mut visitor);
    assert_calls!(
        visitor.take(),
        [
            Call::CommonHeader(1, 1, 0x1, 0x4),
            Call::Headers(1, 1, false, 0, 0, false, false, true),
            Call::HeaderFrameStart(1),
            Call::HeaderFrameEnd(1),
            Call::CommonHeader(1, 12, 0x0, 0x0),
            Call::DataFrameHeader(1, 12, false),
            Call::StreamFrameData(1, d) if d.len() == 12,
            Call::CommonHeader(3, 6, 0x1, 0x24),
            Call::Headers(3, 6, true, 131, 0, false, false, true),
            Call::HeaderFrameStart(3),
            Call::HeaderFrameEnd(3),
            Call::CommonHeader(3, 8, 0x0, 0x0),
            Call::DataFrameHeader(3, 8, false),
            // The rest of the frames are not processed.
            Call::Error(SpdyFramerError::SPDY_STOP_PROCESSING, m)
            if m == "Ignoring further events on this connection.",
        ]
    );
    assert!(processed < h2_input.len());
}

/// END_STREAM on a DATA frame ends the stream.
#[test]
fn fin_on_data_frame() {
    let frames: &[&[u8]] = &[
        &[
            0x00, 0x00, 0x05, // Length: 5
            0x01, //            Type: HEADERS
            0x24, //            Flags: END_HEADERS|PRIORITY
            0x00, 0x00, 0x00, 0x01, // Stream: 1
            0x00, 0x00, 0x00, 0x00, // Parent: 0
            0x82, //            Weight: 131
        ],
        &[
            0x00, 0x00, 0x01, // Length: 1
            0x01, //            Type: HEADERS
            0x04, //            Flags: END_HEADERS
            0x00, 0x00, 0x00, 0x01, // Stream: 1
            0x8c, //            :status: 200
        ],
        &[
            0x00, 0x00, 0x0c, // Length: 12
            0x00, //            Type: DATA
            0x00, //            Flags: none
            0x00, 0x00, 0x00, 0x01, // Stream: 1
            0xde, 0xad, 0xbe, 0xef, // Payload
            0xde, 0xad, 0xbe, 0xef, //
            0xde, 0xad, 0xbe, 0xef, //
        ],
        &[
            0x00, 0x00, 0x04, // Length: 4
            0x00, //            Type: DATA
            0x01, //            Flags: END_STREAM
            0x00, 0x00, 0x00, 0x01, // Stream: 1
            0xde, 0xad, 0xbe, 0xef, // Payload
        ],
    ];
    let h2_input = frames.concat();
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(&h2_input);

    assert_eq!(0, visitor.error_count);
    assert_eq!(2, visitor.headers_frame_count);
    assert_eq!(16, visitor.data_bytes);
    assert_eq!(0, visitor.fin_frame_count);
    assert_eq!(0, visitor.fin_flag_count);
    assert_eq!(1, visitor.end_of_stream_count);
    assert_eq!(2, visitor.data_frame_count);
}

/// END_STREAM on a HEADERS frame ends the stream.
#[test]
fn fin_on_headers_frame() {
    let frames: &[&[u8]] = &[
        &[
            0x00, 0x00, 0x05, // Length: 5
            0x01, //            Type: HEADERS
            0x24, //            Flags: END_HEADERS|PRIORITY
            0x00, 0x00, 0x00, 0x01, // Stream: 1
            0x00, 0x00, 0x00, 0x00, // Parent: 0
            0x82, //            Weight: 131
        ],
        &[
            0x00, 0x00, 0x01, // Length: 1
            0x01, //            Type: HEADERS
            0x05, //            Flags: END_STREAM|END_HEADERS
            0x00, 0x00, 0x00, 0x01, // Stream: 1
            0x8c, //            :status: 200
        ],
    ];
    let h2_input = frames.concat();
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(&h2_input);

    assert_eq!(0, visitor.error_count);
    assert_eq!(2, visitor.headers_frame_count);
    assert_eq!(0, visitor.data_bytes);
    assert_eq!(0, visitor.fin_frame_count);
    assert_eq!(1, visitor.fin_flag_count);
    assert_eq!(1, visitor.end_of_stream_count);
    assert_eq!(0, visitor.data_frame_count);
}

/// The block decompresses when handed to the deframer one byte at a time.
#[test]
fn unclosed_stream_data_compressors_one_byte_at_a_time() {
    let mut framer = framer();
    let mut headers = SpdyHeadersIR::new(1);
    headers.set_header(b"header1", b"value1");
    headers.set_header(b"header2", b"value2");
    let headers_frame = framer.serialize_headers(&headers);

    // quiche's array holds the literal's terminating NUL.
    let bytes: &[u8] = b"this is a test test test test test!\0";
    let mut data_ir = SpdyDataIR::new(1, bytes);
    data_ir.set_fin(true);
    let send_frame = SpdyFramer::serialize_data(&data_ir);

    let mut visitor = TestSpdyVisitor::new(CompressionOption::EnableCompression);
    for idx in 0..headers_frame.size() {
        visitor.simulate_in_framer(&headers_frame.data()[idx..idx + 1]);
        assert_eq!(0, visitor.error_count);
    }
    for idx in 0..send_frame.size() {
        visitor.simulate_in_framer(&send_frame.data()[idx..idx + 1]);
        assert_eq!(0, visitor.error_count);
    }

    assert_eq!(0, visitor.error_count);
    assert_eq!(1, visitor.headers_frame_count);
    assert_eq!(bytes.len(), visitor.data_bytes as usize);
    assert_eq!(0, visitor.fin_frame_count);
    assert_eq!(0, visitor.fin_flag_count);
    assert_eq!(1, visitor.end_of_stream_count);
    assert_eq!(1, visitor.data_frame_count);
}

#[test]
fn window_update_frame() {
    let window_update = SpdyWindowUpdateIR::new(1, 0x12345678);
    let frame = SpdyFramer::serialize_window_update(&window_update);
    let h2_frame_data: &[u8] = &[
        0x00, 0x00, 0x04, // Length: 4
        0x08, //            Type: WINDOW_UPDATE
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x12, 0x34, 0x56, 0x78, // Increment: 305419896
    ];
    compare_frame(
        "WINDOW_UPDATE frame, stream 1, delta 0x12345678",
        &frame,
        h2_frame_data,
    );
}

/// Unexpected CONTINUATION is SPDY_UNEXPECTED_FRAME, before the whole frame is read.
#[test]
fn send_unexpected_continuation() {
    let h2_frame_data: &[u8] = &[
        0x00, 0x00, 0x12, // Length: 18
        0x09, //            Type: CONTINUATION
        0x04, //            Flags: END_HEADERS
        0x00, 0x00, 0x00, 0x2a, // Stream: 42
        0x00, //            Unindexed Entry
        0x03, //            Name Len: 3
        0x62, 0x61, 0x72, // bar
        0x03, //            Value Len: 3
        0x66, 0x6f, 0x6f, // foo
        0x00, //            Unindexed Entry
        0x03, //            Name Len: 3
        0x66, 0x6f, 0x6f, // foo
        0x03, //            Value Len: 3
        0x62, 0x61, 0x72, // bar
    ];
    let mut visitor = MockSpdyFramerVisitor::default();
    let mut deframer = Http2DecoderAdapter::new();
    assert!(h2_frame_data.len() > deframer.process_input(h2_frame_data, &mut visitor));
    assert_calls!(
        visitor.take(),
        [
            Call::CommonHeader(42, 18, 0x9, 0x4),
            Call::Error(SpdyFramerError::SPDY_UNEXPECTED_FRAME, _),
        ]
    );
    assert!(deframer.has_error());
    assert_eq!(
        SpdyFramerError::SPDY_UNEXPECTED_FRAME,
        deframer.spdy_framer_error()
    );
}

#[test]
fn sizes_test() {
    assert_eq!(9, FRAME_HEADER_SIZE);
    assert_eq!(9, DATA_FRAME_MINIMUM_SIZE);
    assert_eq!(9, HEADERS_FRAME_MINIMUM_SIZE);
    assert_eq!(14, PRIORITY_FRAME_SIZE);
    assert_eq!(13, RST_STREAM_FRAME_SIZE);
    assert_eq!(9, SETTINGS_FRAME_MINIMUM_SIZE);
    assert_eq!(13, PUSH_PROMISE_FRAME_MINIMUM_SIZE);
    assert_eq!(17, PING_FRAME_SIZE);
    assert_eq!(17, GOAWAY_FRAME_MINIMUM_SIZE);
    assert_eq!(13, WINDOW_UPDATE_FRAME_SIZE);
    assert_eq!(9, CONTINUATION_FRAME_MINIMUM_SIZE);
    assert_eq!(11, GET_ALT_SVC_FRAME_MINIMUM_SIZE);
    assert_eq!(9, FRAME_MINIMUM_SIZE);

    assert_eq!(16384, HTTP2_DEFAULT_FRAME_PAYLOAD_LIMIT);
    assert_eq!(16393, HTTP2_DEFAULT_FRAME_SIZE_LIMIT);
}

#[test]
fn state_to_string_test() {
    let cases = [
        ("ERROR", SpdyState::SPDY_ERROR),
        ("FRAME_COMPLETE", SpdyState::SPDY_FRAME_COMPLETE),
        ("READY_FOR_FRAME", SpdyState::SPDY_READY_FOR_FRAME),
        (
            "READING_COMMON_HEADER",
            SpdyState::SPDY_READING_COMMON_HEADER,
        ),
        (
            "CONTROL_FRAME_PAYLOAD",
            SpdyState::SPDY_CONTROL_FRAME_PAYLOAD,
        ),
        (
            "IGNORE_REMAINING_PAYLOAD",
            SpdyState::SPDY_IGNORE_REMAINING_PAYLOAD,
        ),
        ("FORWARD_STREAM_FRAME", SpdyState::SPDY_FORWARD_STREAM_FRAME),
        (
            "SPDY_CONTROL_FRAME_BEFORE_HEADER_BLOCK",
            SpdyState::SPDY_CONTROL_FRAME_BEFORE_HEADER_BLOCK,
        ),
        (
            "SPDY_CONTROL_FRAME_HEADER_BLOCK",
            SpdyState::SPDY_CONTROL_FRAME_HEADER_BLOCK,
        ),
        (
            "SPDY_SETTINGS_FRAME_PAYLOAD",
            SpdyState::SPDY_SETTINGS_FRAME_PAYLOAD,
        ),
        (
            "SPDY_ALTSVC_FRAME_PAYLOAD",
            SpdyState::SPDY_ALTSVC_FRAME_PAYLOAD,
        ),
    ];
    for (name, state) in cases {
        assert_eq!(name, Http2DecoderAdapter::state_to_string(state as i32));
    }
    assert_eq!(
        "UNKNOWN_STATE",
        Http2DecoderAdapter::state_to_string(SpdyState::SPDY_ALTSVC_FRAME_PAYLOAD as i32 + 1)
    );
}

/// quiche also checks LAST_ERROR + 1, which a Rust enum cannot hold.
#[test]
fn spdy_framer_error_to_string_test() {
    let cases = [
        ("NO_ERROR", SpdyFramerError::SPDY_NO_ERROR),
        ("INVALID_STREAM_ID", SpdyFramerError::SPDY_INVALID_STREAM_ID),
        (
            "INVALID_CONTROL_FRAME",
            SpdyFramerError::SPDY_INVALID_CONTROL_FRAME,
        ),
        (
            "CONTROL_PAYLOAD_TOO_LARGE",
            SpdyFramerError::SPDY_CONTROL_PAYLOAD_TOO_LARGE,
        ),
        (
            "DECOMPRESS_FAILURE",
            SpdyFramerError::SPDY_DECOMPRESS_FAILURE,
        ),
        ("INVALID_PADDING", SpdyFramerError::SPDY_INVALID_PADDING),
        (
            "INVALID_DATA_FRAME_FLAGS",
            SpdyFramerError::SPDY_INVALID_DATA_FRAME_FLAGS,
        ),
        ("UNEXPECTED_FRAME", SpdyFramerError::SPDY_UNEXPECTED_FRAME),
        (
            "INTERNAL_FRAMER_ERROR",
            SpdyFramerError::SPDY_INTERNAL_FRAMER_ERROR,
        ),
        (
            "INVALID_CONTROL_FRAME_SIZE",
            SpdyFramerError::SPDY_INVALID_CONTROL_FRAME_SIZE,
        ),
        ("OVERSIZED_PAYLOAD", SpdyFramerError::SPDY_OVERSIZED_PAYLOAD),
        ("UNKNOWN_ERROR", SpdyFramerError::LAST_ERROR),
    ];
    for (name, error) in cases {
        assert_eq!(
            name,
            Http2DecoderAdapter::spdy_framer_error_to_string(error)
        );
    }
}

/// Control: the stream-id cases' expectations are armed. The same DATA frame on stream 1 reads without error,
/// and assert_calls! refuses a list with a call missing or one call too many.
#[test]
fn negative_control_stream_id_and_call_list() {
    let frame = SpdyFramer::serialize_data(&SpdyDataIR::new(1, "hello"));
    let mut visitor = MockSpdyFramerVisitor::default();
    let mut deframer = Http2DecoderAdapter::new();
    assert_eq!(
        frame.size(),
        deframer.process_input(frame.data(), &mut visitor)
    );
    assert!(!deframer.has_error());
    let calls = visitor.take();
    assert_calls!(
        calls,
        [
            Call::CommonHeader(1, 5, 0x0, 0x0),
            Call::DataFrameHeader(1, 5, false),
            Call::StreamFrameData(1, d) if d == b"hello",
        ]
    );
    let short = std::panic::catch_unwind(|| {
        assert_calls!(
            calls,
            [
                Call::CommonHeader(1, 5, 0x0, 0x0),
                Call::DataFrameHeader(1, 5, false)
            ]
        )
    });
    assert!(short.is_err(), "a call too many is refused");
    let long = std::panic::catch_unwind(|| {
        assert_calls!(
            calls,
            [
                Call::CommonHeader(1, 5, 0x0, 0x0),
                Call::DataFrameHeader(1, 5, false),
                Call::StreamFrameData(1, _),
                Call::StreamEnd(1),
            ]
        )
    });
    assert!(long.is_err(), "a missing call is refused");
}

#[test]
fn read_compressed_headers_header_block() {
    let mut headers_ir = SpdyHeadersIR::new(1);
    headers_ir.set_header(b"alpha", b"beta");
    headers_ir.set_header(b"gamma", b"delta");
    let control_frame = framer().serialize_headers(&headers_ir);
    let mut visitor = TestSpdyVisitor::new(CompressionOption::EnableCompression);
    visitor.simulate_in_framer(control_frame.data());
    assert_eq!(1, visitor.headers_frame_count);
    assert_eq!(0, visitor.end_of_stream_count);
    assert_eq!(*headers_ir.header_block(), visitor.headers);
}

#[test]
fn read_compressed_headers_header_block_with_half_close() {
    let mut headers_ir = SpdyHeadersIR::new(1);
    headers_ir.set_fin(true);
    headers_ir.set_header(b"alpha", b"beta");
    headers_ir.set_header(b"gamma", b"delta");
    let control_frame = framer().serialize_headers(&headers_ir);
    let mut visitor = TestSpdyVisitor::new(CompressionOption::EnableCompression);
    visitor.simulate_in_framer(control_frame.data());
    assert_eq!(1, visitor.headers_frame_count);
    assert_eq!(1, visitor.end_of_stream_count);
    assert_eq!(*headers_ir.header_block(), visitor.headers);
}

#[test]
fn too_large_headers_frame_uses_continuation() {
    let mut framer = SpdyFramer::new(CompressionOption::DisableCompression);
    let mut headers = SpdyHeadersIR::new(1);
    headers.set_padding_len(256);
    // Long enough to overflow one frame whatever HPACK makes of it.
    let big_value = vec![b'x'; HTTP2_MAX_CONTROL_FRAME_SEND_SIZE];
    headers.set_header(b"aa", &big_value);
    let control_frame = framer.serialize_headers(&headers);
    assert!(control_frame.size() > HTTP2_MAX_CONTROL_FRAME_SEND_SIZE);

    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(control_frame.data());
    assert!(visitor.header_buffer_valid);
    assert_eq!(0, visitor.error_count);
    assert_eq!(1, visitor.headers_frame_count);
    assert_eq!(1, visitor.continuation_count);
}

#[test]
fn too_large_push_promise_frame_uses_continuation() {
    let mut framer = SpdyFramer::new(CompressionOption::DisableCompression);
    let mut push_promise = SpdyPushPromiseIR::new(1, 2);
    push_promise.set_padding_len(256);
    // Long enough to overflow one frame whatever HPACK makes of it.
    let big_value = vec![b'x'; HTTP2_MAX_CONTROL_FRAME_SEND_SIZE];
    push_promise.set_header(b"aa", &big_value);
    let control_frame = framer.serialize_push_promise(&push_promise);
    assert!(control_frame.size() > HTTP2_MAX_CONTROL_FRAME_SEND_SIZE);

    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(control_frame.data());
    assert!(visitor.header_buffer_valid);
    assert_eq!(0, visitor.error_count);
    assert_eq!(1, visitor.push_promise_frame_count);
    assert_eq!(1, visitor.continuation_count);
}

/// The deframer delivers a block past the visitor's header buffer whole; ignoring the excess is the visitor's
/// job, which guards against zip bombs.
#[test]
fn control_frame_much_too_large() {
    const HEADER_BUFFER_CHUNKS: usize = 4;
    const HEADER_BUFFER_SIZE: usize =
        HTTP2_DEFAULT_FRAME_PAYLOAD_LIMIT as usize / HEADER_BUFFER_CHUNKS;
    let big_value = vec![b'x'; HEADER_BUFFER_SIZE * 2];
    let mut headers = SpdyHeadersIR::new(1);
    headers.set_fin(true);
    headers.set_header(b"aa", &big_value);
    let control_frame = framer().serialize_headers(&headers);
    let mut visitor = TestSpdyVisitor::new(CompressionOption::EnableCompression);
    visitor.set_header_buffer_size(HEADER_BUFFER_SIZE);
    visitor.simulate_in_framer(control_frame.data());
    assert!(visitor.header_bytes_received > visitor.header_buffer_size);
    assert_eq!(1, visitor.end_of_stream_count);
}

/// A GOAWAY frame shorter than its fixed fields is refused (GOAWAY is otherwise bound only by a minimum, since
/// it carries opaque data).
#[test]
fn control_frame_sizes_are_validated() {
    const LENGTH: usize = 20;
    const _: () = assert!(GOAWAY_FRAME_MINIMUM_SIZE > FRAME_HEADER_SIZE);
    const LESS_THAN_MIN_LENGTH: usize = GOAWAY_FRAME_MINIMUM_SIZE - FRAME_HEADER_SIZE - 1;
    const _: () = assert!(LESS_THAN_MIN_LENGTH <= u8::MAX as usize);
    let h2_frame_data: &[u8] = &[
        0x00,
        0x00,
        LESS_THAN_MIN_LENGTH as u8, // Length: min length - 1
        0x07,                       //            Type: GOAWAY
        0x00,                       //            Flags: none
        0x00,
        0x00,
        0x00,
        0x00, // Stream: 0
        0x00,
        0x00,
        0x00,
        0x00, // Last: 0
        0x00,
        0x00,
        0x00, //      Truncated Status Field
    ];
    let pad = vec![b'A'; LENGTH + FRAME_HEADER_SIZE - h2_frame_data.len()];
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(h2_frame_data);
    visitor.simulate_in_framer(&pad);

    assert_eq!(1, visitor.error_count);
    assert_eq!(
        SpdyFramerError::SPDY_INVALID_CONTROL_FRAME,
        visitor.deframer.spdy_framer_error()
    );
    assert_eq!(0, visitor.goaway_count); // The frame is not parsed.
}

/// SetFrameLength: rewrites the frame's Length field.
fn set_frame_length(frame: &mut SpdySerializedFrame, length: usize) {
    assert!(length <= SPDY_MAX_FRAME_SIZE_LIMIT as usize);
    let mut bytes = frame.data().to_vec();
    bytes[..3].copy_from_slice(&(length as u32).to_be_bytes()[1..]);
    *frame = SpdySerializedFrame::new(bytes);
}

/// SetFrameFlags: rewrites the frame's Flags field.
fn set_frame_flags(frame: &mut SpdySerializedFrame, flags: u8) {
    let mut bytes = frame.data().to_vec();
    bytes[4] = flags;
    *frame = SpdySerializedFrame::new(bytes);
}

/// An empty SETTINGS frame is allowed (RFC 9113 §6.5 SETTINGS).
#[test]
fn read_zero_len_settings_frame() {
    let settings_ir = SpdySettingsIR::new();
    let mut control_frame = framer().serialize_settings(&settings_ir);
    set_frame_length(&mut control_frame, 0);
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(&control_frame.data()[..FRAME_HEADER_SIZE]);
    assert_eq!(0, visitor.error_count);
}

/// A SETTINGS frame whose length is not a multiple of a setting's is SPDY_INVALID_CONTROL_FRAME_SIZE.
#[test]
fn read_bogus_len_settings_frame() {
    // Distinct parameters, since SpdySettingsIR keeps one value per parameter, more than fill the new length.
    let mut settings_ir = SpdySettingsIR::new();
    settings_ir.add_setting(SETTINGS_INITIAL_WINDOW_SIZE, 0x00000002);
    settings_ir.add_setting(SETTINGS_MAX_CONCURRENT_STREAMS, 0x00000002);
    let mut control_frame = framer().serialize_settings(&settings_ir);
    const NEW_LENGTH: usize = 8;
    set_frame_length(&mut control_frame, NEW_LENGTH);
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(&control_frame.data()[..FRAME_HEADER_SIZE + NEW_LENGTH]);
    assert_eq!(1, visitor.error_count);
    assert_eq!(
        SpdyFramerError::SPDY_INVALID_CONTROL_FRAME_SIZE,
        visitor.deframer.spdy_framer_error()
    );
}

/// A SETTINGS frame of several settings reads whole and in five-byte chunks.
#[test]
fn read_large_settings_frame() {
    let mut settings_ir = SpdySettingsIR::new();
    settings_ir.add_setting(SETTINGS_HEADER_TABLE_SIZE, 5);
    settings_ir.add_setting(SETTINGS_ENABLE_PUSH, 6);
    settings_ir.add_setting(SETTINGS_MAX_CONCURRENT_STREAMS, 7);
    let control_frame = framer().serialize_settings(&settings_ir);

    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(control_frame.data());
    assert_eq!(0, visitor.error_count);
    assert_eq!(3, visitor.setting_count);
    assert_eq!(1, visitor.settings_ack_sent);

    const READ_CHUNK_SIZE: usize = 5;
    for chunk in control_frame.data().chunks(READ_CHUNK_SIZE) {
        visitor.simulate_in_framer(chunk);
    }
    assert_eq!(0, visitor.error_count);
    assert_eq!(3 * 2, visitor.setting_count);
    assert_eq!(2, visitor.settings_ack_sent);
}

/// Duplicate settings are allowed; each replaces the last value.
#[test]
fn read_duplicate_settings() {
    let h2_frame_data: &[u8] = &[
        0x00, 0x00, 0x12, // Length: 18
        0x04, //            Type: SETTINGS
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x00, // Stream: 0
        0x00, 0x01, //      Param: HEADER_TABLE_SIZE
        0x00, 0x00, 0x00, 0x02, // Value: 2
        0x00, 0x01, //      Param: HEADER_TABLE_SIZE
        0x00, 0x00, 0x00, 0x03, // Value: 3
        0x00, 0x03, //      Param: MAX_CONCURRENT_STREAMS
        0x00, 0x00, 0x00, 0x03, // Value: 3
    ];
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(h2_frame_data);
    assert_eq!(3, visitor.setting_count);
    assert_eq!(0, visitor.error_count);
    assert_eq!(1, visitor.settings_ack_sent);
}

/// An unknown setting is passed to the visitor, which decides what to do with it.
#[test]
fn read_unknown_settings_id() {
    let h2_frame_data: &[u8] = &[
        0x00, 0x00, 0x06, // Length: 6
        0x04, //            Type: SETTINGS
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x00, // Stream: 0
        0x00, 0x10, //      Param: 16
        0x00, 0x00, 0x00, 0x02, // Value: 2
    ];
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(h2_frame_data);
    assert_eq!(1, visitor.setting_count);
    assert_eq!(0, visitor.error_count);
}

/// The extension receives only the settings quiche does not know; the visitor receives all.
#[test]
fn read_known_and_unknown_settings_with_extension() {
    let h2_frame_data: &[u8] = &[
        0x00, 0x00, 0x18, // Length: 24
        0x04, //            Type: SETTINGS
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x00, // Stream: 0
        0x00, 0x10, //      Param: 16
        0x00, 0x00, 0x00, 0x02, // Value: 2
        0x00, 0x5f, //      Param: 95
        0x00, 0x01, 0x00, 0x02, // Value: 65538
        0x00, 0x02, //      Param: ENABLE_PUSH
        0x00, 0x00, 0x00, 0x01, // Value: 1
        0x00, 0x08, //      Param: ENABLE_CONNECT_PROTOCOL
        0x00, 0x00, 0x00, 0x01, // Value: 1
    ];
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.set_extension_visitor(TestExtension::default());
    visitor.simulate_in_framer(h2_frame_data);
    assert_eq!(4, visitor.setting_count);
    assert_eq!(0, visitor.error_count);
    let extension = visitor.extension.as_ref().expect("set above");
    assert_eq!(vec![(16, 2), (95, 65538)], extension.settings_received);
}

/// Settings may come in any order.
#[test]
fn read_out_of_order_settings() {
    let h2_frame_data: &[u8] = &[
        0x00, 0x00, 0x12, // Length: 18
        0x04, //            Type: SETTINGS
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x00, // Stream: 0
        0x00, 0x02, //      Param: ENABLE_PUSH
        0x00, 0x00, 0x00, 0x02, // Value: 2
        0x00, 0x01, //      Param: HEADER_TABLE_SIZE
        0x00, 0x00, 0x00, 0x03, // Value: 3
        0x00, 0x03, //      Param: MAX_CONCURRENT_STREAMS
        0x00, 0x00, 0x00, 0x03, // Value: 3
    ];
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(h2_frame_data);
    assert_eq!(3, visitor.setting_count);
    assert_eq!(0, visitor.error_count);
}

#[test]
fn process_settings_ack_frame() {
    let frame_data: &[u8] = &[
        0x00, 0x00, 0x00, // Length: 0
        0x04, //            Type: SETTINGS
        0x01, //            Flags: ACK
        0x00, 0x00, 0x00, 0x00, // Stream: 0
    ];
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(frame_data);
    assert_eq!(0, visitor.error_count);
    assert_eq!(0, visitor.setting_count);
    assert_eq!(1, visitor.settings_ack_received);
}

/// A padded DATA frame fed in pieces passes through each state, reporting each piece as it comes.
#[test]
fn process_data_frame_with_padding() {
    const PADDING_LEN: usize = 119;
    let data_payload = b"hello";
    let mut visitor = MockSpdyFramerVisitor::default();
    let mut deframer = Http2DecoderAdapter::new();
    let mut data_ir = SpdyDataIR::new(1, data_payload.as_slice());
    data_ir.set_padding_len(PADDING_LEN as i32);
    let frame = SpdyFramer::serialize_data(&data_ir);
    let length = PADDING_LEN + data_payload.len();
    let mut bytes_consumed = 0;
    let mut feed =
        |n: usize, deframer: &mut Http2DecoderAdapter, visitor: &mut MockSpdyFramerVisitor| {
            assert_eq!(
                n,
                deframer.process_input(&frame.data()[bytes_consumed..bytes_consumed + n], visitor)
            );
            assert_eq!(SpdyFramerError::SPDY_NO_ERROR, deframer.spdy_framer_error());
            bytes_consumed += n;
        };

    // The frame header.
    feed(DATA_FRAME_MINIMUM_SIZE, &mut deframer, &mut visitor);
    assert_calls!(
        visitor.take(),
        [
            Call::CommonHeader(1, l, 0x0, 0x8) if *l == length,
            Call::DataFrameHeader(1, l, false) if *l == length,
        ]
    );
    assert_eq!(
        SpdyState::SPDY_READ_DATA_FRAME_PADDING_LENGTH,
        deframer.state()
    );

    // The Pad Length field.
    feed(1, &mut deframer, &mut visitor);
    assert_calls!(
        visitor.take(),
        [Call::StreamPadLength(1, p) if *p == PADDING_LEN - 1]
    );
    assert_eq!(SpdyState::SPDY_FORWARD_STREAM_FRAME, deframer.state());

    // "he".
    feed(2, &mut deframer, &mut visitor);
    assert_calls!(visitor.take(), [Call::StreamFrameData(1, d) if d == b"he"]);
    assert_eq!(SpdyState::SPDY_FORWARD_STREAM_FRAME, deframer.state());

    // "llo".
    feed(3, &mut deframer, &mut visitor);
    assert_calls!(visitor.take(), [Call::StreamFrameData(1, d) if d == b"llo"]);
    assert_eq!(SpdyState::SPDY_CONSUME_PADDING, deframer.state());

    // The first 100 bytes of padding.
    feed(100, &mut deframer, &mut visitor);
    assert_calls!(visitor.take(), [Call::StreamPadding(1, 100)]);
    assert_eq!(SpdyState::SPDY_CONSUME_PADDING, deframer.state());

    // The rest of the padding.
    feed(18, &mut deframer, &mut visitor);
    assert_calls!(visitor.take(), [Call::StreamPadding(1, 18)]);
    assert_eq!(SpdyState::SPDY_READY_FOR_FRAME, deframer.state());
}

#[test]
fn read_window_update() {
    let control_frame = SpdyFramer::serialize_window_update(&SpdyWindowUpdateIR::new(1, 2));
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(control_frame.data());
    assert_eq!(1, visitor.last_window_update_stream);
    assert_eq!(2, visitor.last_window_update_delta);
}

#[test]
fn read_compressed_push_promise() {
    let mut push_promise = SpdyPushPromiseIR::new(42, 57);
    push_promise.set_header(b"foo", b"bar");
    push_promise.set_header(b"bar", b"foofoo");
    let frame = framer().serialize_push_promise(&push_promise);
    let mut visitor = TestSpdyVisitor::new(CompressionOption::EnableCompression);
    visitor.simulate_in_framer(frame.data());
    assert_eq!(42, visitor.last_push_promise_stream);
    assert_eq!(57, visitor.last_push_promise_promised_stream);
    assert_eq!(*push_promise.header_block(), visitor.headers);
}

/// The CONTINUATION frames shared by the three continued-block cases: the rest of a cookie, a name split across
/// them, and a last field.
const CONTINUATION_FRAMES: [&[u8]; 2] = [
    &[
        0x00, 0x00, 0x14, // Length: 20
        0x09, //            Type: CONTINUATION
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x00, //            Unindexed Entry
        0x06, //            Name Len: 6
        b'c', b'o', b'o', b'k', b'i', b'e', // Name
        0x08, //            Value Len: 8
        b'b', b'a', b'z', b'=', b'b', b'i', b'n', b'g', // Value
        0x00, //            Unindexed Entry
        0x06, //            Name Len: 6
        b'c', //            Name (split)
    ],
    &[
        0x00, 0x00, 0x12, // Length: 18
        0x09, //            Type: CONTINUATION
        0x04, //            Flags: END_HEADERS
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        b'o', b'o', b'k', b'i', b'e', // Name (continued)
        0x00, //            Value Len: 0
        0x00, //            Unindexed Entry
        0x04, //            Name Len: 4
        b'n', b'a', b'm', b'e', // Name
        0x05, //            Value Len: 5
        b'v', b'a', b'l', b'u', b'e', // Value
    ],
];

/// The fields the continued blocks decode to, the cookie's values joined.
fn expect_continued_block(headers: &HttpHeaderBlock) {
    let fields: Vec<(&[u8], &[u8])> = headers.iter().collect();
    assert_eq!(
        vec![
            (b"cookie".as_slice(), b"foo=bar; baz=bing; ".as_slice()),
            (b"name", b"value")
        ],
        fields
    );
}

#[test]
fn read_headers_with_continuation() {
    let headers: &[u8] = &[
        0x00, 0x00, 0x14, // Length: 20
        0x01, //            Type: HEADERS
        0x08, //            Flags: PADDED
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x03, //            PadLen: 3 trailing bytes
        0x00, //            Unindexed Entry
        0x06, //            Name Len: 6
        b'c', b'o', b'o', b'k', b'i', b'e', // Name
        0x07, //            Value Len: 7
        b'f', b'o', b'o', b'=', b'b', b'a', b'r', // Value
        0x00, 0x00, 0x00, // Padding
    ];
    let input = [headers, CONTINUATION_FRAMES[0], CONTINUATION_FRAMES[1]].concat();
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(&input);

    assert_eq!(0, visitor.error_count);
    assert_eq!(1, visitor.headers_frame_count);
    assert_eq!(2, visitor.continuation_count);
    assert_eq!(0, visitor.end_of_stream_count);
    expect_continued_block(&visitor.headers);
}

#[test]
fn read_headers_with_continuation_and_fin() {
    let headers: &[u8] = &[
        0x00, 0x00, 0x10, // Length: 16
        0x01, //            Type: HEADERS
        0x01, //            Flags: END_STREAM
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x00, //            Unindexed Entry
        0x06, //            Name Len: 6
        b'c', b'o', b'o', b'k', b'i', b'e', // Name
        0x07, //            Value Len: 7
        b'f', b'o', b'o', b'=', b'b', b'a', b'r', // Value
    ];
    let input = [headers, CONTINUATION_FRAMES[0], CONTINUATION_FRAMES[1]].concat();
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(&input);

    assert_eq!(0, visitor.error_count);
    assert_eq!(1, visitor.headers_frame_count);
    assert_eq!(2, visitor.continuation_count);
    assert_eq!(1, visitor.fin_flag_count);
    assert_eq!(1, visitor.end_of_stream_count);
    expect_continued_block(&visitor.headers);
}

#[test]
fn read_push_promise_with_continuation() {
    let push_promise: &[u8] = &[
        0x00, 0x00, 0x17, // Length: 23
        0x05, //            Type: PUSH_PROMISE
        0x08, //            Flags: PADDED
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x02, //            PadLen: 2 trailing bytes
        0x00, 0x00, 0x00, 0x2a, // Promise: 42
        0x00, //            Unindexed Entry
        0x06, //            Name Len: 6
        b'c', b'o', b'o', b'k', b'i', b'e', // Name
        0x07, //            Value Len: 7
        b'f', b'o', b'o', b'=', b'b', b'a', b'r', // Value
        0x00, 0x00, //      Padding
    ];
    let input = [push_promise, CONTINUATION_FRAMES[0], CONTINUATION_FRAMES[1]].concat();
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(&input);

    assert_eq!(0, visitor.error_count);
    assert_eq!(1, visitor.last_push_promise_stream);
    assert_eq!(42, visitor.last_push_promise_promised_stream);
    assert_eq!(2, visitor.continuation_count);
    assert_eq!(0, visitor.end_of_stream_count);
    expect_continued_block(&visitor.headers);
}

/// A HEADERS frame without END_HEADERS, whose block continues.
const OPEN_HEADERS_FRAME: &[u8] = &[
    0x00, 0x00, 0x10, // Length: 16
    0x01, //            Type: HEADERS
    0x00, //            Flags: none
    0x00, 0x00, 0x00, 0x01, // Stream: 1
    0x00, 0x06, 0x63, 0x6f, // HPACK
    0x6f, 0x6b, 0x69, 0x65, //
    0x07, 0x66, 0x6f, 0x6f, //
    0x3d, 0x62, 0x61, 0x72, //
];

/// An unknown frame of type 169 on stream 1.
const UNKNOWN_FRAME_169: &[u8] = &[
    0x00, 0x00, 0x14, // Length: 20
    0xa9, //            Type: UnknownFrameType(169)
    0x00, //            Flags: none
    0x00, 0x00, 0x00, 0x01, // Stream: 1
    0x00, 0x06, 0x63, 0x6f, // Payload
    0x6f, 0x6b, 0x69, 0x65, //
    0x08, 0x62, 0x61, 0x7a, //
    0x3d, 0x62, 0x69, 0x6e, //
    0x67, 0x00, 0x06, 0x63, //
];

/// An unknown frame where a CONTINUATION is expected is SPDY_UNEXPECTED_FRAME, though the visitor allows it.
#[test]
fn receive_unknown_mid_continuation() {
    let input = [OPEN_HEADERS_FRAME, UNKNOWN_FRAME_169].concat();
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.on_unknown_frame_result = true;
    visitor.simulate_in_framer(&input);

    assert_eq!(1, visitor.error_count);
    assert_eq!(
        SpdyFramerError::SPDY_UNEXPECTED_FRAME,
        visitor.deframer.spdy_framer_error()
    );
    assert_eq!(1, visitor.headers_frame_count);
    assert_eq!(0, visitor.continuation_count);
}

/// The same with an extension visitor, which would take the unknown frame.
#[test]
fn receive_unknown_mid_continuation_with_extension() {
    let input = [OPEN_HEADERS_FRAME, UNKNOWN_FRAME_169].concat();
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.set_extension_visitor(TestExtension::default());
    visitor.simulate_in_framer(&input);

    assert_eq!(1, visitor.error_count);
    assert_eq!(
        SpdyFramerError::SPDY_UNEXPECTED_FRAME,
        visitor.deframer.spdy_framer_error()
    );
    assert_eq!(1, visitor.headers_frame_count);
    assert_eq!(0, visitor.continuation_count);
}

#[test]
fn receive_continuation_on_wrong_stream() {
    let continuation: &[u8] = &[
        0x00, 0x00, 0x14, // Length: 20
        0x09, //            Type: CONTINUATION
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x02, // Stream: 2
        0x00, 0x06, 0x63, 0x6f, // HPACK
        0x6f, 0x6b, 0x69, 0x65, //
        0x08, 0x62, 0x61, 0x7a, //
        0x3d, 0x62, 0x69, 0x6e, //
        0x67, 0x00, 0x06, 0x63, //
    ];
    let input = [OPEN_HEADERS_FRAME, continuation].concat();
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(&input);

    assert_eq!(1, visitor.error_count);
    assert_eq!(
        SpdyFramerError::SPDY_UNEXPECTED_FRAME,
        visitor.deframer.spdy_framer_error()
    );
    assert_eq!(1, visitor.headers_frame_count);
    assert_eq!(0, visitor.continuation_count);
}

#[test]
fn read_continuation_out_of_order() {
    let input: &[u8] = &[
        0x00, 0x00, 0x18, // Length: 24
        0x09, //            Type: CONTINUATION
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x00, 0x06, 0x63, 0x6f, // HPACK
        0x6f, 0x6b, 0x69, 0x65, //
        0x07, 0x66, 0x6f, 0x6f, //
        0x3d, 0x62, 0x61, 0x72, //
    ];
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(input);

    assert_eq!(1, visitor.error_count);
    assert_eq!(
        SpdyFramerError::SPDY_UNEXPECTED_FRAME,
        visitor.deframer.spdy_framer_error()
    );
    assert_eq!(0, visitor.continuation_count);
}

#[test]
fn expect_continuation_receive_data() {
    let data: &[u8] = &[
        0x00, 0x00, 0x00, // Length: 0
        0x00, //            Type: DATA
        0x01, //            Flags: END_STREAM
        0x00, 0x00, 0x00, 0x04, // Stream: 4
        0xde, 0xad, 0xbe, 0xef, // Truncated Frame Header
    ];
    let input = [OPEN_HEADERS_FRAME, data].concat();
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(&input);

    assert_eq!(1, visitor.error_count);
    assert_eq!(
        SpdyFramerError::SPDY_UNEXPECTED_FRAME,
        visitor.deframer.spdy_framer_error()
    );
    assert_eq!(1, visitor.headers_frame_count);
    assert_eq!(0, visitor.continuation_count);
    assert_eq!(0, visitor.data_frame_count);
}

#[test]
fn expect_continuation_receive_control_frame() {
    let input = [OPEN_HEADERS_FRAME, OPEN_HEADERS_FRAME].concat();
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(&input);

    assert_eq!(1, visitor.error_count);
    assert_eq!(
        SpdyFramerError::SPDY_UNEXPECTED_FRAME,
        visitor.deframer.spdy_framer_error()
    );
    assert_eq!(1, visitor.headers_frame_count);
    assert_eq!(0, visitor.continuation_count);
    assert_eq!(0, visitor.data_frame_count);
}

#[test]
fn read_garbage() {
    let garbage_frame = [0xffu8; 256];
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(&garbage_frame);
    assert_eq!(1, visitor.error_count);
}

/// An unknown frame of type 255 with all flags, the reserved bit and 8 bytes of payload.
const UNKNOWN_FRAME_255: &[u8] = &[
    0x00, 0x00, 0x08, // Length: 8
    0xff, //            Type: UnknownFrameType(255)
    0xff, //            Flags: 0xff
    0xff, 0xff, 0xff, 0xff, // Stream: 0x7fffffff (R-bit set)
    0xff, 0xff, 0xff, 0xff, // Payload
    0xff, 0xff, 0xff, 0xff, //
];

/// An unknown frame type with a valid length is skipped when the visitor finds its stream valid, and the next
/// frame reads.
#[test]
fn read_unknown_extension_frame() {
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.on_unknown_frame_result = true;
    visitor.simulate_in_framer(UNKNOWN_FRAME_255);
    assert_eq!(0, visitor.error_count);
    assert_eq!(1, visitor.unknown_frame_count);
    assert_eq!(8, visitor.unknown_payload_len);

    let mut settings_ir = SpdySettingsIR::new();
    settings_ir.add_setting(SETTINGS_HEADER_TABLE_SIZE, 10);
    let control_frame = framer().serialize_settings(&settings_ir);
    visitor.simulate_in_framer(control_frame.data());
    assert_eq!(0, visitor.error_count);
    assert_eq!(1, visitor.setting_count);
    assert_eq!(1, visitor.settings_ack_sent);
}

/// An extension visitor takes an unknown frame whole, and the next frame reads.
#[test]
fn read_unknown_extension_frame_with_extension() {
    let unknown_frame: &[u8] = &[
        0x00, 0x00, 0x14, // Length: 20
        0xff, //            Type: UnknownFrameType(255)
        0xff, //            Flags: 0xff
        0xff, 0xff, 0xff, 0xff, // Stream: 0x7fffffff (R-bit set)
        0xff, 0xff, 0xff, 0xff, // Payload
        0xff, 0xff, 0xff, 0xff, //
        0xff, 0xff, 0xff, 0xff, //
        0xff, 0xff, 0xff, 0xff, //
        0xff, 0xff, 0xff, 0xff, //
    ];
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.set_extension_visitor(TestExtension::default());
    visitor.simulate_in_framer(unknown_frame);
    assert_eq!(0, visitor.error_count);
    let extension = visitor.extension.as_ref().expect("set above");
    assert_eq!(0x7fffffff, extension.stream_id);
    assert_eq!(20, extension.length);
    assert_eq!(255, extension.type_);
    assert_eq!(0xff, extension.flags);
    assert_eq!(vec![0xffu8; 20], extension.payload);

    let mut settings_ir = SpdySettingsIR::new();
    settings_ir.add_setting(SETTINGS_HEADER_TABLE_SIZE, 10);
    let control_frame = framer().serialize_settings(&settings_ir);
    visitor.simulate_in_framer(control_frame.data());
    assert_eq!(0, visitor.error_count);
    assert_eq!(1, visitor.setting_count);
    assert_eq!(1, visitor.settings_ack_sent);
}

/// The same unknown frame is an error when the visitor refuses its stream.
#[test]
fn read_garbage_with_valid_length() {
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(UNKNOWN_FRAME_255);
    assert_eq!(1, visitor.error_count);
}

#[test]
fn read_garbage_hpack_encoding() {
    let input: &[u8] = &[
        0x00, 0x12, 0x01, // Length: 4609
        0x04, //            Type: SETTINGS
        0x00, //            Flags: none
        0x00, 0x00, 0x01, 0xef, // Stream: 495
        0xef, 0xff, //      Param: 61439
        0xff, 0xff, 0xff, 0xff, // Value: 4294967295
        0xff, 0xff, //      Param: 0xffff
        0xff, 0xff, 0xff, 0xff, // Value: 4294967295
        0xff, 0xff, 0xff, 0xff, // Settings (Truncated)
        0xff, //
    ];
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(input);
    assert_eq!(1, visitor.error_count);
}

/// Each flag octet on a DATA frame: undefined flags are refused, PADDED reads 'h' as a Pad Length too long for
/// the payload, and otherwise the data and END_STREAM come through.
#[test]
fn data_frame_flags_v4() {
    let valid_data_flags = DATA_FLAG_FIN | DATA_FLAG_PADDED;
    for flags in 0..=u8::MAX {
        let mut visitor = MockSpdyFramerVisitor::default();
        let mut deframer = Http2DecoderAdapter::new();
        let mut frame = SpdyFramer::serialize_data(&SpdyDataIR::new(1, "hello"));
        set_frame_flags(&mut frame, flags);

        deframer.process_input(frame.data(), &mut visitor);
        let fin = flags & DATA_FLAG_FIN != 0;
        let calls = visitor.take();
        if flags & !valid_data_flags != 0 {
            assert_calls!(
                calls,
                [
                    Call::CommonHeader(1, 5, 0x0, f) if *f == flags,
                    Call::Error(_, _),
                ]
            );
            assert_eq!(SpdyState::SPDY_ERROR, deframer.state());
            assert_eq!(
                SpdyFramerError::SPDY_INVALID_DATA_FRAME_FLAGS,
                deframer.spdy_framer_error()
            );
        } else if flags & DATA_FLAG_PADDED != 0 {
            // The frame ends before the padding 'h' (0x68) names.
            assert_calls!(
                calls,
                [
                    Call::CommonHeader(1, 5, 0x0, f) if *f == flags,
                    Call::DataFrameHeader(1, 5, x) if *x == fin,
                    Call::StreamPadding(_, 1),
                    Call::Error(_, _),
                ]
            );
            assert_eq!(SpdyState::SPDY_ERROR, deframer.state());
            assert_eq!(
                SpdyFramerError::SPDY_INVALID_PADDING,
                deframer.spdy_framer_error()
            );
        } else {
            if fin {
                assert_calls!(
                    calls,
                    [
                        Call::CommonHeader(1, 5, 0x0, f) if *f == flags,
                        Call::DataFrameHeader(1, 5, true),
                        Call::StreamFrameData(_, d) if d.len() == 5,
                        Call::StreamEnd(_),
                    ]
                );
            } else {
                assert_calls!(
                    calls,
                    [
                        Call::CommonHeader(1, 5, 0x0, f) if *f == flags,
                        Call::DataFrameHeader(1, 5, false),
                        Call::StreamFrameData(_, d) if d.len() == 5,
                    ]
                );
            }
            assert_eq!(SpdyState::SPDY_READY_FOR_FRAME, deframer.state());
            assert_eq!(SpdyFramerError::SPDY_NO_ERROR, deframer.spdy_framer_error());
        }
    }
}

/// Reads `frame` through a new deframer, hands its calls to `expected`, and checks it ended cleanly.
fn read_cleanly(frame: &[u8], expected: impl FnOnce(Vec<Call>)) {
    let mut visitor = MockSpdyFramerVisitor::default();
    let mut deframer = Http2DecoderAdapter::new();
    deframer.process_input(frame, &mut visitor);
    expected(visitor.take());
    assert_eq!(SpdyState::SPDY_READY_FOR_FRAME, deframer.state());
    assert_eq!(SpdyFramerError::SPDY_NO_ERROR, deframer.spdy_framer_error());
}

#[test]
fn rst_stream_frame_flags() {
    for flags in 0..=u8::MAX {
        let rst_stream = SpdyRstStreamIR::new(13, SpdyErrorCode::ERROR_CODE_CANCEL);
        let mut frame = framer().serialize_rst_stream(&rst_stream);
        set_frame_flags(&mut frame, flags);
        read_cleanly(frame.data(), |calls| {
            assert_calls!(
                calls,
                [
                    Call::CommonHeader(13, 4, 0x3, f) if *f == flags,
                    Call::RstStream(13, SpdyErrorCode::ERROR_CODE_CANCEL),
                ]
            )
        });
    }
}

/// ACK makes a SETTINGS frame with a payload invalid.
#[test]
fn settings_frame_flags() {
    for flags in 0..=u8::MAX {
        let mut visitor = MockSpdyFramerVisitor::default();
        let mut deframer = Http2DecoderAdapter::new();
        let mut settings_ir = SpdySettingsIR::new();
        settings_ir.add_setting(SETTINGS_INITIAL_WINDOW_SIZE, 16);
        let mut frame = framer().serialize_settings(&settings_ir);
        set_frame_flags(&mut frame, flags);

        deframer.process_input(frame.data(), &mut visitor);
        let calls = visitor.take();
        if flags & SETTINGS_FLAG_ACK != 0 {
            assert_calls!(
                calls,
                [
                    Call::CommonHeader(0, 6, 0x4, f) if *f == flags,
                    Call::Error(_, _),
                ]
            );
            assert_eq!(SpdyState::SPDY_ERROR, deframer.state());
            assert_eq!(
                SpdyFramerError::SPDY_INVALID_CONTROL_FRAME_SIZE,
                deframer.spdy_framer_error()
            );
        } else {
            assert_calls!(
                calls,
                [
                    Call::CommonHeader(0, 6, 0x4, f) if *f == flags,
                    Call::Settings,
                    Call::Setting(SETTINGS_INITIAL_WINDOW_SIZE, 16),
                    Call::SettingsEnd,
                ]
            );
            assert_eq!(SpdyState::SPDY_READY_FOR_FRAME, deframer.state());
            assert_eq!(SpdyFramerError::SPDY_NO_ERROR, deframer.spdy_framer_error());
        }
    }
}

/// quiche lets on_go_away_frame_data come any number of times; here the debug data comes whole, then the empty
/// chunk that ends it.
#[test]
fn goaway_frame_flags() {
    for flags in 0..=u8::MAX {
        let goaway_ir = SpdyGoAwayIR::new(97, SpdyErrorCode::ERROR_CODE_NO_ERROR, "test");
        let mut frame = framer().serialize_go_away(&goaway_ir);
        set_frame_flags(&mut frame, flags);
        read_cleanly(frame.data(), |calls| {
            assert_calls!(
                calls,
                [
                    Call::CommonHeader(0, _, 0x7, f) if *f == flags,
                    Call::GoAway(97, SpdyErrorCode::ERROR_CODE_NO_ERROR),
                    Call::GoAwayFrameData(d) if d == b"test",
                    Call::GoAwayFrameData(d) if d.is_empty(),
                ]
            )
        });
    }
}

/// HEADERS flags, PADDED cleared: END_HEADERS ends the block, END_STREAM with it ends the stream, PRIORITY
/// brings the priority fields.
#[test]
fn headers_frame_flags() {
    for flags in 0..=u8::MAX {
        let mut framer = SpdyFramer::new(CompressionOption::EnableCompression);
        let mut headers_ir = SpdyHeadersIR::new(57);
        if flags & HEADERS_FLAG_PRIORITY != 0 {
            headers_ir.set_weight(3);
            headers_ir.set_has_priority(true);
            headers_ir.set_parent_stream_id(5);
            headers_ir.set_exclusive(true);
        }
        headers_ir.set_header(b"foo", b"bar");
        let mut frame = framer.serialize_headers(&headers_ir);
        let set_flags = flags & !HEADERS_FLAG_PADDED;
        set_frame_flags(&mut frame, set_flags);

        let priority = if flags & HEADERS_FLAG_PRIORITY != 0 {
            (true, 3, 5, true)
        } else {
            (false, 0, 0, false)
        };
        let fin = flags & CONTROL_FLAG_FIN != 0;
        let end = flags & HEADERS_FLAG_END_HEADERS != 0;
        read_cleanly(frame.data(), |calls| {
            if end && fin {
                assert_calls!(
                    calls,
                    [
                        Call::CommonHeader(57, _, 0x1, f) if *f == set_flags,
                        Call::Headers(57, _, h, w, p, e, true, true) if (*h, *w, *p, *e) == priority,
                        Call::HeaderFrameStart(57),
                        Call::HeaderFrameEnd(57),
                        Call::StreamEnd(_),
                    ]
                );
            } else if end {
                assert_calls!(
                    calls,
                    [
                        Call::CommonHeader(57, _, 0x1, f) if *f == set_flags,
                        Call::Headers(57, _, h, w, p, e, false, true) if (*h, *w, *p, *e) == priority,
                        Call::HeaderFrameStart(57),
                        Call::HeaderFrameEnd(57),
                    ]
                );
            } else {
                // No stream end while a CONTINUATION is expected.
                assert_calls!(
                    calls,
                    [
                        Call::CommonHeader(57, _, 0x1, f) if *f == set_flags,
                        Call::Headers(57, _, h, w, p, e, x, false)
                        if (*h, *w, *p, *e) == priority && *x == fin,
                        Call::HeaderFrameStart(57),
                    ]
                );
            }
        });
    }
}

#[test]
fn ping_frame_flags() {
    for flags in 0..=u8::MAX {
        let mut frame = framer().serialize_ping(&SpdyPingIR::new(42));
        set_frame_flags(&mut frame, flags);
        let is_ack = flags & PING_FLAG_ACK != 0;
        read_cleanly(frame.data(), |calls| {
            assert_calls!(
                calls,
                [
                    Call::CommonHeader(0, 8, 0x6, f) if *f == flags,
                    Call::Ping(42, a) if *a == is_ack,
                ]
            )
        });
    }
}

#[test]
fn window_update_frame_flags() {
    for flags in 0..=u8::MAX {
        let mut frame = SpdyFramer::serialize_window_update(&SpdyWindowUpdateIR::new(4, 1024));
        set_frame_flags(&mut frame, flags);
        read_cleanly(frame.data(), |calls| {
            assert_calls!(
                calls,
                [
                    Call::CommonHeader(4, 4, 0x8, f) if *f == flags,
                    Call::WindowUpdate(4, 1024),
                ]
            )
        });
    }
}

#[derive(Clone, PartialEq, Debug)]
enum DebugCall {
    SendCompressedFrame(SpdyStreamId, SpdyFrameType, usize, usize),
    ReceiveCompressedFrame(SpdyStreamId, SpdyFrameType, usize),
}

/// quiche's MockDebugVisitor: records its calls, in a list the framer's copy and the deframer's share.
#[derive(Clone, Default)]
struct MockDebugVisitor(Rc<RefCell<Vec<DebugCall>>>);

impl MockDebugVisitor {
    fn take(&self) -> Vec<DebugCall> {
        std::mem::take(&mut self.0.borrow_mut())
    }
}

impl SpdyFramerDebugVisitorInterface for MockDebugVisitor {
    fn on_send_compressed_frame(
        &mut self,
        stream_id: SpdyStreamId,
        frame_type: SpdyFrameType,
        payload_len: usize,
        frame_len: usize,
    ) {
        self.0.borrow_mut().push(DebugCall::SendCompressedFrame(
            stream_id,
            frame_type,
            payload_len,
            frame_len,
        ));
    }

    fn on_receive_compressed_frame(
        &mut self,
        stream_id: SpdyStreamId,
        frame_type: SpdyFrameType,
        frame_len: usize,
    ) {
        self.0.borrow_mut().push(DebugCall::ReceiveCompressedFrame(
            stream_id, frame_type, frame_len,
        ));
    }
}

/// A mock visitor and a framer that both report to one debug visitor, as quiche's flags cases set them up.
fn with_debug_visitor() -> (MockDebugVisitor, MockSpdyFramerVisitor, SpdyFramer) {
    let debug_visitor = MockDebugVisitor::default();
    let visitor = MockSpdyFramerVisitor {
        debug: Some(Box::new(debug_visitor.clone())),
        ..Default::default()
    };
    let mut framer = SpdyFramer::new(CompressionOption::EnableCompression);
    framer.set_debug_visitor(Some(Box::new(debug_visitor.clone())));
    (debug_visitor, visitor, framer)
}

/// PUSH_PROMISE flags, PADDED cleared, with the debug visitor on both sides.
#[test]
fn push_promise_frame_flags() {
    const CLIENT_ID: SpdyStreamId = 123; // Odd.
    const PROMISED_ID: SpdyStreamId = 22; // Even.
    for flags in 0..=u8::MAX {
        let (debug_visitor, mut visitor, mut framer) = with_debug_visitor();
        let mut deframer = Http2DecoderAdapter::new();
        let mut push_promise = SpdyPushPromiseIR::new(CLIENT_ID, PROMISED_ID);
        push_promise.set_header(b"foo", b"bar");
        let mut frame = framer.serialize_push_promise(&push_promise);
        // quiche frames no padding for a SpdyPushPromiseIR yet.
        let set_flags = flags & !HEADERS_FLAG_PADDED;
        set_frame_flags(&mut frame, set_flags);
        let end = flags & PUSH_PROMISE_FLAG_END_PUSH_PROMISE != 0;

        deframer.process_input(frame.data(), &mut visitor);
        assert!(matches!(
            &debug_visitor.take()[..],
            [
                DebugCall::SendCompressedFrame(CLIENT_ID, SpdyFrameType::PUSH_PROMISE, _, _),
                DebugCall::ReceiveCompressedFrame(CLIENT_ID, SpdyFrameType::PUSH_PROMISE, _),
            ]
        ));
        if end {
            assert_calls!(
                visitor.take(),
                [
                    Call::CommonHeader(CLIENT_ID, _, 0x5, f) if *f == set_flags,
                    Call::PushPromise(CLIENT_ID, PROMISED_ID, true),
                    Call::HeaderFrameStart(CLIENT_ID),
                    Call::HeaderFrameEnd(CLIENT_ID),
                ]
            );
        } else {
            assert_calls!(
                visitor.take(),
                [
                    Call::CommonHeader(CLIENT_ID, _, 0x5, f) if *f == set_flags,
                    Call::PushPromise(CLIENT_ID, PROMISED_ID, false),
                    Call::HeaderFrameStart(CLIENT_ID),
                ]
            );
        }
        assert_eq!(SpdyState::SPDY_READY_FOR_FRAME, deframer.state());
        assert_eq!(SpdyFramerError::SPDY_NO_ERROR, deframer.spdy_framer_error());
    }
}

/// CONTINUATION flags after a HEADERS frame without END_HEADERS, with the debug visitor on both sides.
#[test]
fn continuation_frame_flags() {
    for flags in 0..=u8::MAX {
        let (debug_visitor, mut visitor, mut framer) = with_debug_visitor();
        let mut deframer = Http2DecoderAdapter::new();
        let mut headers_ir = SpdyHeadersIR::new(42);
        headers_ir.set_header(b"foo", b"bar");
        let mut frame0 = framer.serialize_headers(&headers_ir);
        set_frame_flags(&mut frame0, 0);
        let mut frame1 = framer.serialize_continuation(&SpdyContinuationIR::new(42));
        set_frame_flags(&mut frame1, flags);
        let end = flags & HEADERS_FLAG_END_HEADERS != 0;

        deframer.process_input(frame0.data(), &mut visitor);
        deframer.process_input(frame1.data(), &mut visitor);
        assert!(matches!(
            &debug_visitor.take()[..],
            [
                DebugCall::SendCompressedFrame(42, SpdyFrameType::HEADERS, _, _),
                DebugCall::ReceiveCompressedFrame(42, SpdyFrameType::HEADERS, _),
                DebugCall::ReceiveCompressedFrame(42, SpdyFrameType::CONTINUATION, _),
            ]
        ));
        if end {
            assert_calls!(
                visitor.take(),
                [
                    Call::CommonHeader(42, _, 0x1, 0),
                    Call::Headers(42, _, false, 0, 0, false, false, false),
                    Call::HeaderFrameStart(42),
                    Call::CommonHeader(42, _, 0x9, f) if *f == flags,
                    Call::Continuation(42, _, true),
                    Call::HeaderFrameEnd(42),
                ]
            );
        } else {
            assert_calls!(
                visitor.take(),
                [
                    Call::CommonHeader(42, _, 0x1, 0),
                    Call::Headers(42, _, false, 0, 0, false, false, false),
                    Call::HeaderFrameStart(42),
                    Call::CommonHeader(42, _, 0x9, f) if *f == flags,
                    Call::Continuation(42, _, false),
                ]
            );
        }
        assert_eq!(SpdyState::SPDY_READY_FOR_FRAME, deframer.state());
        assert_eq!(SpdyFramerError::SPDY_NO_ERROR, deframer.spdy_framer_error());
    }
}

/// An error code past the known ones reads as INTERNAL_ERROR.
#[test]
fn rst_stream_status_bounds() {
    let h2_rst_stream_invalid: &[u8] = &[
        0x00, 0x00, 0x04, // Length: 4
        0x03, //            Type: RST_STREAM
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x00, 0x00, 0x00, 0x00, // Error: NO_ERROR
    ];
    let h2_rst_stream_num_status_codes: &[u8] = &[
        0x00, 0x00, 0x04, // Length: 4
        0x03, //            Type: RST_STREAM
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x00, 0x00, 0x00, 0xff, // Error: 255
    ];
    read_cleanly(h2_rst_stream_invalid, |calls| {
        assert_calls!(
            calls,
            [
                Call::CommonHeader(1, 4, 0x3, 0x0),
                Call::RstStream(1, SpdyErrorCode::ERROR_CODE_NO_ERROR),
            ]
        )
    });
    read_cleanly(h2_rst_stream_num_status_codes, |calls| {
        assert_calls!(
            calls,
            [
                Call::CommonHeader(1, 4, 0x3, 0x0),
                Call::RstStream(1, SpdyErrorCode::ERROR_CODE_INTERNAL_ERROR),
            ]
        )
    });
}

#[test]
fn go_away_status_bounds() {
    let h2_frame_data: &[u8] = &[
        0x00, 0x00, 0x0a, // Length: 10
        0x07, //            Type: GOAWAY
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x00, // Stream: 0
        0x00, 0x00, 0x00, 0x01, // Last: 1
        0xff, 0xff, 0xff, 0xff, // Error: 0xffffffff
        0x47, 0x41, //      Description
    ];
    read_cleanly(h2_frame_data, |calls| {
        assert_calls!(
            calls,
            [
                Call::CommonHeader(0, 10, 0x7, 0x0),
                Call::GoAway(1, SpdyErrorCode::ERROR_CODE_INTERNAL_ERROR),
                Call::GoAwayFrameData(d) if d == b"GA",
                Call::GoAwayFrameData(d) if d.is_empty(),
            ]
        )
    });
}

/// The last stream id's reserved bit is cleared.
#[test]
fn go_away_stream_id_bounds() {
    let h2_frame_data: &[u8] = &[
        0x00, 0x00, 0x08, // Length: 8
        0x07, //            Type: GOAWAY
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x00, // Stream: 0
        0xff, 0xff, 0xff, 0xff, // Last: 0x7fffffff (R-bit set)
        0x00, 0x00, 0x00, 0x00, // Error: NO_ERROR
    ];
    read_cleanly(h2_frame_data, |calls| {
        assert_calls!(
            calls,
            [
                Call::CommonHeader(0, 8, 0x7, 0x0),
                Call::GoAway(0x7fffffff, SpdyErrorCode::ERROR_CODE_NO_ERROR),
                Call::GoAwayFrameData(d) if d.is_empty(),
            ]
        )
    });
}

/// The two alternative services the ALTSVC cases frame.
fn altsvcs() -> (AlternativeService, AlternativeService) {
    (
        AlternativeService::new(b"pid1", b"host", 443, 5, vec![]),
        AlternativeService::new(b"p\"=i:d", b"h_\\o\"st", 123, 42, vec![24]),
    )
}

#[test]
fn on_alt_svc_with_origin() {
    const STREAM_ID: SpdyStreamId = 0; // An origin needs stream 0.
    let (altsvc1, altsvc2) = altsvcs();
    let altsvc_vector = vec![altsvc1.clone(), altsvc2.clone()];
    let mut altsvc_ir = SpdyAltSvcIR::new(STREAM_ID);
    altsvc_ir.set_origin("o_r|g!n");
    altsvc_ir.add_altsvc(altsvc1);
    altsvc_ir.add_altsvc(altsvc2);
    let frame = framer().serialize_frame(&altsvc_ir);
    read_cleanly(frame.data(), |calls| {
        assert_calls!(
            calls,
            [
                Call::CommonHeader(STREAM_ID, _, 0x0a, 0x0),
                Call::AltSvc(STREAM_ID, o, v) if o == b"o_r|g!n" && *v == altsvc_vector,
            ]
        )
    });
}

#[test]
fn on_alt_svc_no_origin() {
    const STREAM_ID: SpdyStreamId = 1;
    let (altsvc1, altsvc2) = altsvcs();
    let altsvc_vector = vec![altsvc1.clone(), altsvc2.clone()];
    let mut altsvc_ir = SpdyAltSvcIR::new(STREAM_ID);
    altsvc_ir.add_altsvc(altsvc1);
    altsvc_ir.add_altsvc(altsvc2);
    let frame = framer().serialize_frame(&altsvc_ir);
    read_cleanly(frame.data(), |calls| {
        assert_calls!(
            calls,
            [
                Call::CommonHeader(STREAM_ID, _, 0x0a, 0x0),
                Call::AltSvc(STREAM_ID, o, v) if o.is_empty() && *v == altsvc_vector,
            ]
        )
    });
}

/// An empty protocol id makes the value invalid: SPDY_INVALID_CONTROL_FRAME.
#[test]
fn on_alt_svc_empty_protocol_id() {
    const STREAM_ID: SpdyStreamId = 0; // An origin needs stream 0.
    let mut visitor = MockSpdyFramerVisitor::default();
    let mut deframer = Http2DecoderAdapter::new();
    let mut altsvc_ir = SpdyAltSvcIR::new(STREAM_ID);
    altsvc_ir.set_origin("o1");
    altsvc_ir.add_altsvc(AlternativeService::new(b"pid1", b"host", 443, 5, vec![]));
    altsvc_ir.add_altsvc(AlternativeService::new(b"", b"h1", 443, 10, vec![]));
    let frame = framer().serialize_frame(&altsvc_ir);
    deframer.process_input(frame.data(), &mut visitor);
    assert_calls!(
        visitor.take(),
        [
            Call::CommonHeader(STREAM_ID, _, 0x0a, 0x0),
            Call::Error(SpdyFramerError::SPDY_INVALID_CONTROL_FRAME, _),
        ]
    );
    assert_eq!(SpdyState::SPDY_ERROR, deframer.state());
    assert_eq!(
        SpdyFramerError::SPDY_INVALID_CONTROL_FRAME,
        deframer.spdy_framer_error()
    );
}

/// An origin length past the frame is SPDY_INVALID_CONTROL_FRAME.
#[test]
fn on_alt_svc_bad_lengths() {
    let ty = serialize_frame_type(SpdyFrameType::ALTSVC);
    let frame_data_origin_len_larger_than_frame: &[u8] = &[
        0x00, 0x00, 0x05, ty, 0x00, 0x00, 0x00, //
        0x00, 0x03, 0x42, 0x42, b'f', b'o', b'o',
    ];
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(frame_data_origin_len_larger_than_frame);
    assert_eq!(1, visitor.error_count);
    assert_eq!(
        SpdyFramerError::SPDY_INVALID_CONTROL_FRAME,
        visitor.deframer.spdy_framer_error()
    );
}

/// An ALTSVC frame read in five-byte chunks.
#[test]
fn read_chunked_alt_svc_frame() {
    let (altsvc1, altsvc2) = altsvcs();
    let mut altsvc_ir = SpdyAltSvcIR::new(1);
    altsvc_ir.add_altsvc(altsvc1.clone());
    altsvc_ir.add_altsvc(altsvc2.clone());
    let control_frame = framer().serialize_alt_svc(&altsvc_ir);
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    const READ_CHUNK_SIZE: usize = 5;
    for chunk in control_frame.data().chunks(READ_CHUNK_SIZE) {
        visitor.simulate_in_framer(chunk);
    }
    assert_eq!(0, visitor.error_count);
    assert_eq!(1, visitor.altsvc_count);
    let ir = visitor.test_altsvc_ir.as_ref().expect("on_alt_svc ran");
    assert_eq!(2, ir.altsvc_vector().len());
    assert_eq!(altsvc1, ir.altsvc_vector()[0]);
    assert_eq!(altsvc2, ir.altsvc_vector()[1]);
}

/// RFC 7838 §4 The ALTSVC HTTP/2 Frame has an ALTSVC frame on stream 0 with an empty origin ignored; the
/// deframer passes it on, and ignoring it is the visitor's job.
#[test]
fn read_alt_svc_frame() {
    let test_cases: [(SpdyStreamId, &str); 4] = [
        (0, ""),
        (1, ""),
        (0, "https://www.example.com"),
        (1, "https://www.example.com"),
    ];
    for (stream_id, origin) in test_cases {
        let mut altsvc_ir = SpdyAltSvcIR::new(stream_id);
        altsvc_ir.add_altsvc(AlternativeService::new(b"pid1", b"host", 443, 5, vec![]));
        altsvc_ir.set_origin(origin);
        let frame = framer().serialize_alt_svc(&altsvc_ir);

        let mut visitor = TestSpdyVisitor::new(CompressionOption::EnableCompression);
        let mut deframer = Http2DecoderAdapter::new();
        deframer.process_input(frame.data(), &mut visitor.v);

        assert_eq!(0, visitor.error_count);
        assert_eq!(1, visitor.altsvc_count);
        assert_eq!(SpdyState::SPDY_READY_FOR_FRAME, deframer.state());
        assert_eq!(SpdyFramerError::SPDY_NO_ERROR, deframer.spdy_framer_error());
    }
}

/// An Alt-Svc-Field-Value that is neither "clear" nor holds an "=" (RFC 7838 §3 The Alt-Svc HTTP Header Field)
/// is SPDY_INVALID_CONTROL_FRAME.
#[test]
fn error_on_alt_svc_frame_with_invalid_value() {
    let frame_data: &[u8] = &[
        0x00, 0x00, 0x16, // Length: 22
        0x0a, //            Type: ALTSVC
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x00, 0x00, //      Origin-Len: 0
        0x74, 0x68, 0x69, 0x73, // thisisnotavalidvalue
        0x69, 0x73, 0x6e, 0x6f, 0x74, 0x61, 0x76, 0x61, //
        0x6c, 0x69, 0x64, 0x76, 0x61, 0x6c, 0x75, 0x65, //
    ];
    let mut visitor = TestSpdyVisitor::new(CompressionOption::EnableCompression);
    let mut deframer = Http2DecoderAdapter::new();
    deframer.process_input(frame_data, &mut visitor.v);

    assert_eq!(1, visitor.error_count);
    assert_eq!(0, visitor.altsvc_count);
    assert_eq!(SpdyState::SPDY_ERROR, deframer.state());
    assert_eq!(
        SpdyFramerError::SPDY_INVALID_CONTROL_FRAME,
        deframer.spdy_framer_error()
    );
}

/// Reads one frame through a new deframer, returning its calls and whether it ended in error.
fn read_frame(frame: &[u8]) -> (Vec<Call>, bool) {
    let mut visitor = MockSpdyFramerVisitor::default();
    let mut deframer = Http2DecoderAdapter::new();
    deframer.process_input(frame, &mut visitor);
    (visitor.take(), deframer.has_error())
}

#[test]
fn read_priority_update_frame() {
    let frame_data: &[u8] = &[
        0x00, 0x00, 0x07, // payload length
        0x10, //            frame type PRIORITY_UPDATE
        0x00, //            flags
        0x00, 0x00, 0x00, 0x00, // stream ID, must be 0
        0x00, 0x00, 0x00, 0x03, // prioritized stream ID, must not be zero
        b'f', b'o', b'o', // priority field value
    ];
    let (calls, has_error) = read_frame(frame_data);
    assert_calls!(
        calls,
        [
            Call::CommonHeader(0, 7, 0x10, 0x0),
            Call::PriorityUpdate(3, v) if v == b"foo",
        ]
    );
    assert!(!has_error);
}

#[test]
fn read_priority_update_frame_with_empty_priority_field_value() {
    let frame_data: &[u8] = &[
        0x00, 0x00, 0x04, // payload length
        0x10, //            frame type PRIORITY_UPDATE
        0x00, //            flags
        0x00, 0x00, 0x00, 0x00, // stream ID, must be 0
        0x00, 0x00, 0x00, 0x03, // prioritized stream ID, must not be zero
    ];
    let (calls, has_error) = read_frame(frame_data);
    assert_calls!(
        calls,
        [
            Call::CommonHeader(0, 4, 0x10, 0x0),
            Call::PriorityUpdate(3, v) if v.is_empty(),
        ]
    );
    assert!(!has_error);
}

#[test]
fn priority_update_frame_with_empty_payload() {
    let frame_data: &[u8] = &[
        0x00, 0x00, 0x00, // payload length
        0x10, //            frame type PRIORITY_UPDATE
        0x00, //            flags
        0x00, 0x00, 0x00, 0x00, // stream ID, must be 0
    ];
    let (calls, has_error) = read_frame(frame_data);
    assert_calls!(
        calls,
        [
            Call::CommonHeader(0, 0, 0x10, 0x0),
            Call::Error(SpdyFramerError::SPDY_INVALID_CONTROL_FRAME_SIZE, _),
        ]
    );
    assert!(has_error);
}

#[test]
fn priority_update_frame_with_short_payload() {
    let frame_data: &[u8] = &[
        0x00, 0x00, 0x02, // payload length
        0x10, //            frame type PRIORITY_UPDATE
        0x00, //            flags
        0x00, 0x00, 0x00, 0x00, // stream ID, must be 0
        0x00, 0x01, //      too short for the 32-bit prioritized stream ID
    ];
    let (calls, has_error) = read_frame(frame_data);
    assert_calls!(
        calls,
        [
            Call::CommonHeader(0, 2, 0x10, 0x0),
            Call::Error(SpdyFramerError::SPDY_INVALID_CONTROL_FRAME_SIZE, _),
        ]
    );
    assert!(has_error);
}

#[test]
fn priority_update_frame_on_incorrect_stream() {
    let frame_data: &[u8] = &[
        0x00, 0x00, 0x04, // payload length
        0x10, //            frame type PRIORITY_UPDATE
        0x00, //            flags
        0x00, 0x00, 0x00, 0x01, // invalid stream ID, must be 0
        0x00, 0x00, 0x00, 0x01, // prioritized stream ID, must not be zero
    ];
    let (calls, has_error) = read_frame(frame_data);
    assert_calls!(
        calls,
        [
            Call::CommonHeader(1, 4, 0x10, 0x0),
            Call::Error(SpdyFramerError::SPDY_INVALID_STREAM_ID, _),
        ]
    );
    assert!(has_error);
}

#[test]
fn priority_update_frame_prioritizing_incorrect_stream() {
    let frame_data: &[u8] = &[
        0x00, 0x00, 0x04, // payload length
        0x10, //            frame type PRIORITY_UPDATE
        0x00, //            flags
        0x00, 0x00, 0x00, 0x00, // stream ID, must be 0
        0x00, 0x00, 0x00, 0x00, // prioritized stream ID, must not be zero
    ];
    let (calls, has_error) = read_frame(frame_data);
    assert_calls!(
        calls,
        [
            Call::CommonHeader(0, 4, 0x10, 0x0),
            Call::Error(SpdyFramerError::SPDY_INVALID_STREAM_ID, _),
        ]
    );
    assert!(has_error);
}

#[test]
fn read_priority() {
    let priority = SpdyPriorityIR::new(3, 1, 256, false);
    let frame = framer().serialize_priority(&priority);
    read_cleanly(frame.data(), |calls| {
        assert_calls!(
            calls,
            [
                Call::CommonHeader(3, 5, 0x2, 0x0),
                Call::Priority(3, 1, 256, false),
            ]
        )
    });
}

/// Reads `frame_data` and expects SPDY_INVALID_CONTROL_FRAME_SIZE: the incorrectly sized cases.
fn expect_invalid_control_frame_size(frame_data: &[u8]) {
    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    visitor.simulate_in_framer(frame_data);
    assert_eq!(SpdyState::SPDY_ERROR, visitor.deframer.state());
    assert_eq!(
        SpdyFramerError::SPDY_INVALID_CONTROL_FRAME_SIZE,
        visitor.deframer.spdy_framer_error()
    );
}

#[test]
fn read_incorrectly_sized_priority() {
    expect_invalid_control_frame_size(&[
        0x00, 0x00, 0x04, // Length: 4
        0x02, //            Type: PRIORITY
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x03, // Stream: 3
        0x00, 0x00, 0x00, 0x01, // Priority (Truncated)
    ]);
}

#[test]
fn read_incorrectly_sized_ping() {
    expect_invalid_control_frame_size(&[
        0x00, 0x00, 0x04, // Length: 4
        0x06, //            Type: PING
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x00, // Stream: 0
        0x00, 0x00, 0x00, 0x01, // Ping (Truncated)
    ]);
}

#[test]
fn read_incorrectly_sized_window_update() {
    expect_invalid_control_frame_size(&[
        0x00, 0x00, 0x03, // Length: 3
        0x08, //            Type: WINDOW_UPDATE
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x03, // Stream: 3
        0x00, 0x00, 0x01, // WindowUpdate (Truncated)
    ]);
}

#[test]
fn read_incorrectly_sized_rst_stream() {
    expect_invalid_control_frame_size(&[
        0x00, 0x00, 0x03, // Length: 3
        0x03, //            Type: RST_STREAM
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x03, // Stream: 3
        0x00, 0x00, 0x01, // RstStream (Truncated)
    ]);
}

/// A RST_STREAM frame with a payload past its error code is refused (https://crbug.com/548674).
#[test]
fn read_invalid_rst_stream_with_payload() {
    expect_invalid_control_frame_size(&[
        0x00, 0x00, 0x07, // Length: 7
        0x03, //            Type: RST_STREAM
        0x00, //            Flags: none
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x00, 0x00, 0x00, 0x00, // Error: NO_ERROR
        b'f', b'o', b'o', // Payload: "foo"
    ]);
}

/// One process_input call consumes all of two frames.
#[test]
fn process_all_input() {
    let mut framer = framer();
    let mut headers = SpdyHeadersIR::new(1);
    headers.set_header(b"alpha", b"beta");
    headers.set_header(b"gamma", b"charlie");
    headers.set_header(b"cookie", b"key1=value1; key2=value2");
    let headers_frame = framer.serialize_headers(&headers);
    let four_score = b"Four score and seven years ago";
    let four_score_frame = SpdyFramer::serialize_data(&SpdyDataIR::new(1, four_score.as_slice()));
    let input_buffer = [headers_frame.data(), four_score_frame.data()].concat();

    let mut visitor = TestSpdyVisitor::new(CompressionOption::DisableCompression);
    let mut deframer = Http2DecoderAdapter::new();
    let processed = deframer.process_input(&input_buffer, &mut visitor.v);
    assert_eq!(input_buffer.len(), processed);
    assert_eq!(SpdyState::SPDY_READY_FOR_FRAME, deframer.state());
    assert_eq!(1, visitor.headers_frame_count);
    assert_eq!(1, visitor.data_frame_count);
    assert_eq!(four_score.len(), visitor.data_bytes as usize);
}

/// CheckFrameAndIRSize: an IR's size is its frame's, or within 10% of it for a compressed header block.
fn check_frame_and_ir_size(ir: &dyn SpdyFrameIR, framer: &mut SpdyFramer) {
    let frame_type = ir.frame_type();
    let ir_size = ir.size();
    let size = framer.serialize_frame(ir).size();
    if frame_type == SpdyFrameType::HEADERS || frame_type == SpdyFrameType::PUSH_PROMISE {
        assert!(ir_size >= size * 9 / 10, "{ir_size} vs {size}");
        assert!(ir_size < size * 11 / 10, "{ir_size} vs {size}");
    } else {
        assert_eq!(ir_size, size);
    }
}

/// quiche serializes into an ArrayOutputBuffer, which is not ported; the frame's size is the same.
#[test]
fn spdy_frame_ir_size() {
    let mut framer = SpdyFramer::new(CompressionOption::DisableCompression);

    // quiche's array holds the literal's terminating NUL.
    let data_ir = SpdyDataIR::new(1, b"this is a very short data frame\0".as_slice());
    check_frame_and_ir_size(&data_ir, &mut framer);

    let rst_ir = SpdyRstStreamIR::new(1, SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR);
    check_frame_and_ir_size(&rst_ir, &mut framer);

    let mut settings_ir = SpdySettingsIR::new();
    settings_ir.add_setting(SETTINGS_HEADER_TABLE_SIZE, 5);
    settings_ir.add_setting(SETTINGS_ENABLE_PUSH, 6);
    settings_ir.add_setting(SETTINGS_MAX_CONCURRENT_STREAMS, 7);
    check_frame_and_ir_size(&settings_ir, &mut framer);

    check_frame_and_ir_size(&SpdyPingIR::new(42), &mut framer);

    let goaway_ir = SpdyGoAwayIR::new(97, SpdyErrorCode::ERROR_CODE_NO_ERROR, "Goaway description");
    check_frame_and_ir_size(&goaway_ir, &mut framer);

    let mut headers_ir = SpdyHeadersIR::new(1);
    headers_ir.set_header(b"alpha", b"beta");
    headers_ir.set_header(b"gamma", b"charlie");
    headers_ir.set_header(b"cookie", b"key1=value1; key2=value2");
    check_frame_and_ir_size(&headers_ir, &mut framer);

    let big = vec![b'x'; 100000];
    let mut headers_ir_with_continuation = SpdyHeadersIR::new(1);
    headers_ir_with_continuation.set_header(b"alpha", &big);
    headers_ir_with_continuation.set_header(b"beta", &big);
    headers_ir_with_continuation.set_header(b"cookie", b"key1=value1; key2=value2");
    check_frame_and_ir_size(&headers_ir_with_continuation, &mut framer);

    check_frame_and_ir_size(&SpdyWindowUpdateIR::new(4, 1024), &mut framer);

    let mut push_promise_ir = SpdyPushPromiseIR::new(3, 8);
    push_promise_ir.set_header(b"alpha", &big);
    push_promise_ir.set_header(b"beta", &big);
    push_promise_ir.set_header(b"cookie", b"key1=value1; key2=value2");
    check_frame_and_ir_size(&push_promise_ir, &mut framer);

    let (altsvc1, altsvc2) = altsvcs();
    let mut altsvc_ir = SpdyAltSvcIR::new(0);
    altsvc_ir.set_origin("o_r|g!n");
    altsvc_ir.add_altsvc(altsvc1);
    altsvc_ir.add_altsvc(altsvc2);
    check_frame_and_ir_size(&altsvc_ir, &mut framer);

    check_frame_and_ir_size(&SpdyPriorityIR::new(3, 1, 256, false), &mut framer);

    let unknown_ir = SpdyUnknownIR::new(2, 0xaf, 0x11, "Unknown frame");
    check_frame_and_ir_size(&unknown_ir, &mut framer);
}
