//! quiche/http2/core/spdy_framer_test.cc at 0b2bc13f: the cases that serialize frames and compare them with the
//! expected bytes, case for case. Each runs once, since its USE/NOT_USE parameter picks the ZeroCopyOutputBuffer
//! overloads, which are not ported; for the same reason SpdyFramerPeer::SerializeHeaders and SerializePushPromise
//! are the framer's own methods here, without the iterator they cross-check. The checks of
//! SerializeDataFrameHeaderWithPaddingLengthField, which is not ported, are left out of CreateDataFrame. The
//! cases that read frames back through Http2DecoderAdapter land with it. Added: negative controls.

use super::spdy_alt_svc_wire_format::AlternativeService;
use super::spdy_bitmasks::STREAM_ID_MASK;
use super::spdy_framer::{CompressionOption, SpdyFramer};
use super::spdy_protocol::*;
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::quiche::http2::hpack::hpack_encoder::HpackEncoder;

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
