//! quiche/http2/core/http2_constants_test.cc at 0b2bc13f, case for case. The C++ cases that cast an integer to
//! an enum read here as the newtype built from that integer.

use super::http2_constants::*;

use super::http2_constants::Http2ErrorCode as E;
use super::http2_constants::Http2FrameType as T;
use super::http2_constants::Http2SettingsParameter as P;

#[test]
fn http2_frame_type() {
    assert_eq!(T::DATA, T(0));
    assert_eq!(T::HEADERS, T(1));
    assert_eq!(T::PRIORITY, T(2));
    assert_eq!(T::RST_STREAM, T(3));
    assert_eq!(T::SETTINGS, T(4));
    assert_eq!(T::PUSH_PROMISE, T(5));
    assert_eq!(T::PING, T(6));
    assert_eq!(T::GOAWAY, T(7));
    assert_eq!(T::WINDOW_UPDATE, T(8));
    assert_eq!(T::CONTINUATION, T(9));
    assert_eq!(T::ALTSVC, T(10));
}

#[test]
fn http2_frame_type_to_string_test() {
    let f = http2_frame_type_to_string;
    assert_eq!("DATA", f(T::DATA));
    assert_eq!("HEADERS", f(T::HEADERS));
    assert_eq!("PRIORITY", f(T::PRIORITY));
    assert_eq!("RST_STREAM", f(T::RST_STREAM));
    assert_eq!("SETTINGS", f(T::SETTINGS));
    assert_eq!("PUSH_PROMISE", f(T::PUSH_PROMISE));
    assert_eq!("PING", f(T::PING));
    assert_eq!("GOAWAY", f(T::GOAWAY));
    assert_eq!("WINDOW_UPDATE", f(T::WINDOW_UPDATE));
    assert_eq!("CONTINUATION", f(T::CONTINUATION));
    assert_eq!("ALTSVC", f(T::ALTSVC));

    assert_eq!("DATA", f(T(0)));
    assert_eq!("HEADERS", f(T(1)));
    assert_eq!("PRIORITY", f(T(2)));
    assert_eq!("RST_STREAM", f(T(3)));
    assert_eq!("SETTINGS", f(T(4)));
    assert_eq!("PUSH_PROMISE", f(T(5)));
    assert_eq!("PING", f(T(6)));
    assert_eq!("GOAWAY", f(T(7)));
    assert_eq!("WINDOW_UPDATE", f(T(8)));
    assert_eq!("CONTINUATION", f(T(9)));
    assert_eq!("ALTSVC", f(T(10)));

    assert_eq!("UnknownFrameType(99)", f(T(99)));
}

#[test]
fn http2_frame_flag() {
    assert_eq!(Http2FrameFlag::END_STREAM, 0x01);
    assert_eq!(Http2FrameFlag::ACK, 0x01);
    assert_eq!(Http2FrameFlag::END_HEADERS, 0x04);
    assert_eq!(Http2FrameFlag::PADDED, 0x08);
    assert_eq!(Http2FrameFlag::PRIORITY, 0x20);
}

#[test]
fn http2_frame_flags_to_string_test() {
    let f = http2_frame_flags_to_string;
    // Single flags...

    // 0b00000001
    assert_eq!("END_STREAM", f(T::DATA, Http2FrameFlag::END_STREAM));
    assert_eq!("END_STREAM", f(T::HEADERS, 0x01));
    assert_eq!("ACK", f(T::SETTINGS, Http2FrameFlag::ACK));
    assert_eq!("ACK", f(T::PING, 0x01));

    // 0b00000010
    assert_eq!("0x02", f(T(0xff), 0x02));

    // 0b00000100
    assert_eq!("END_HEADERS", f(T::HEADERS, Http2FrameFlag::END_HEADERS));
    assert_eq!("END_HEADERS", f(T::PUSH_PROMISE, 0x04));
    assert_eq!("END_HEADERS", f(T(0x09), 0x04));
    assert_eq!("0x04", f(T(0xff), 0x04));

    // 0b00001000
    assert_eq!("PADDED", f(T::DATA, Http2FrameFlag::PADDED));
    assert_eq!("PADDED", f(T::HEADERS, 0x08));
    assert_eq!("PADDED", f(T(0x05), 0x08));
    assert_eq!("0x08", f(T(0xff), Http2FrameFlag::PADDED));

    // 0b00010000
    assert_eq!("0x10", f(T::SETTINGS, 0x10));

    // 0b00100000
    assert_eq!("PRIORITY", f(T::HEADERS, 0x20));
    assert_eq!("0x20", f(T::PUSH_PROMISE, 0x20));

    // 0b01000000
    assert_eq!("0x40", f(T(0xff), 0x40));

    // 0b10000000
    assert_eq!("0x80", f(T(0xff), 0x80));

    // Combined flags...

    assert_eq!("END_STREAM|PADDED|0xf6", f(T::DATA, 0xff));
    assert_eq!(
        "END_STREAM|END_HEADERS|PADDED|PRIORITY|0xd2",
        f(T::HEADERS, 0xff)
    );
    assert_eq!("0xff", f(T::PRIORITY, 0xff));
    assert_eq!("0xff", f(T::RST_STREAM, 0xff));
    assert_eq!("ACK|0xfe", f(T::SETTINGS, 0xff));
    assert_eq!("END_HEADERS|PADDED|0xf3", f(T::PUSH_PROMISE, 0xff));
    assert_eq!("ACK|0xfe", f(T::PING, 0xff));
    assert_eq!("0xff", f(T::GOAWAY, 0xff));
    assert_eq!("0xff", f(T::WINDOW_UPDATE, 0xff));
    assert_eq!("END_HEADERS|0xfb", f(T::CONTINUATION, 0xff));
    assert_eq!("0xff", f(T::ALTSVC, 0xff));
    assert_eq!("0xff", f(T(0xff), 0xff));
}

#[test]
fn http2_error_code() {
    assert_eq!(E::HTTP2_NO_ERROR, E(0x0));
    assert_eq!(E::PROTOCOL_ERROR, E(0x1));
    assert_eq!(E::INTERNAL_ERROR, E(0x2));
    assert_eq!(E::FLOW_CONTROL_ERROR, E(0x3));
    assert_eq!(E::SETTINGS_TIMEOUT, E(0x4));
    assert_eq!(E::STREAM_CLOSED, E(0x5));
    assert_eq!(E::FRAME_SIZE_ERROR, E(0x6));
    assert_eq!(E::REFUSED_STREAM, E(0x7));
    assert_eq!(E::CANCEL, E(0x8));
    assert_eq!(E::COMPRESSION_ERROR, E(0x9));
    assert_eq!(E::CONNECT_ERROR, E(0xa));
    assert_eq!(E::ENHANCE_YOUR_CALM, E(0xb));
    assert_eq!(E::INADEQUATE_SECURITY, E(0xc));
    assert_eq!(E::HTTP_1_1_REQUIRED, E(0xd));
}

#[test]
fn http2_error_code_to_string_test() {
    let f = http2_error_code_to_string;
    let e = |v: E| v.to_string();
    assert_eq!("NO_ERROR", e(E::HTTP2_NO_ERROR));
    assert_eq!("NO_ERROR", f(0x0));
    assert_eq!("PROTOCOL_ERROR", e(E::PROTOCOL_ERROR));
    assert_eq!("PROTOCOL_ERROR", f(0x1));
    assert_eq!("INTERNAL_ERROR", e(E::INTERNAL_ERROR));
    assert_eq!("INTERNAL_ERROR", f(0x2));
    assert_eq!("FLOW_CONTROL_ERROR", e(E::FLOW_CONTROL_ERROR));
    assert_eq!("FLOW_CONTROL_ERROR", f(0x3));
    assert_eq!("SETTINGS_TIMEOUT", e(E::SETTINGS_TIMEOUT));
    assert_eq!("SETTINGS_TIMEOUT", f(0x4));
    assert_eq!("STREAM_CLOSED", e(E::STREAM_CLOSED));
    assert_eq!("STREAM_CLOSED", f(0x5));
    assert_eq!("FRAME_SIZE_ERROR", e(E::FRAME_SIZE_ERROR));
    assert_eq!("FRAME_SIZE_ERROR", f(0x6));
    assert_eq!("REFUSED_STREAM", e(E::REFUSED_STREAM));
    assert_eq!("REFUSED_STREAM", f(0x7));
    assert_eq!("CANCEL", e(E::CANCEL));
    assert_eq!("CANCEL", f(0x8));
    assert_eq!("COMPRESSION_ERROR", e(E::COMPRESSION_ERROR));
    assert_eq!("COMPRESSION_ERROR", f(0x9));
    assert_eq!("CONNECT_ERROR", e(E::CONNECT_ERROR));
    assert_eq!("CONNECT_ERROR", f(0xa));
    assert_eq!("ENHANCE_YOUR_CALM", e(E::ENHANCE_YOUR_CALM));
    assert_eq!("ENHANCE_YOUR_CALM", f(0xb));
    assert_eq!("INADEQUATE_SECURITY", e(E::INADEQUATE_SECURITY));
    assert_eq!("INADEQUATE_SECURITY", f(0xc));
    assert_eq!("HTTP_1_1_REQUIRED", e(E::HTTP_1_1_REQUIRED));
    assert_eq!("HTTP_1_1_REQUIRED", f(0xd));

    assert_eq!("UnknownErrorCode(0x123)", f(0x123));
}

#[test]
fn http2_settings_parameter() {
    assert_eq!(P::HEADER_TABLE_SIZE, P(0x1));
    assert_eq!(P::ENABLE_PUSH, P(0x2));
    assert_eq!(P::MAX_CONCURRENT_STREAMS, P(0x3));
    assert_eq!(P::INITIAL_WINDOW_SIZE, P(0x4));
    assert_eq!(P::MAX_FRAME_SIZE, P(0x5));
    assert_eq!(P::MAX_HEADER_LIST_SIZE, P(0x6));

    assert!(is_supported_http2_settings_parameter(P::HEADER_TABLE_SIZE));
    assert!(is_supported_http2_settings_parameter(P::ENABLE_PUSH));
    assert!(is_supported_http2_settings_parameter(
        P::MAX_CONCURRENT_STREAMS
    ));
    assert!(is_supported_http2_settings_parameter(
        P::INITIAL_WINDOW_SIZE
    ));
    assert!(is_supported_http2_settings_parameter(P::MAX_FRAME_SIZE));
    assert!(is_supported_http2_settings_parameter(
        P::MAX_HEADER_LIST_SIZE
    ));

    assert!(!is_supported_http2_settings_parameter(P(0)));
    assert!(!is_supported_http2_settings_parameter(P(7)));
}

#[test]
fn http2_settings_parameter_to_string_test() {
    let f = http2_settings_parameter_to_string;
    let p = |v: P| v.to_string();
    assert_eq!("HEADER_TABLE_SIZE", p(P::HEADER_TABLE_SIZE));
    assert_eq!("HEADER_TABLE_SIZE", f(0x1));
    assert_eq!("ENABLE_PUSH", p(P::ENABLE_PUSH));
    assert_eq!("ENABLE_PUSH", f(0x2));
    assert_eq!("MAX_CONCURRENT_STREAMS", p(P::MAX_CONCURRENT_STREAMS));
    assert_eq!("MAX_CONCURRENT_STREAMS", f(0x3));
    assert_eq!("INITIAL_WINDOW_SIZE", p(P::INITIAL_WINDOW_SIZE));
    assert_eq!("INITIAL_WINDOW_SIZE", f(0x4));
    assert_eq!("MAX_FRAME_SIZE", p(P::MAX_FRAME_SIZE));
    assert_eq!("MAX_FRAME_SIZE", f(0x5));
    assert_eq!("MAX_HEADER_LIST_SIZE", p(P::MAX_HEADER_LIST_SIZE));
    assert_eq!("MAX_HEADER_LIST_SIZE", f(0x6));

    assert_eq!("UnknownSettingsParameter(0x123)", f(0x123));
}
