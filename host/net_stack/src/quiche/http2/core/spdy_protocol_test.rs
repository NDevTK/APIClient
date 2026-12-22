//! quiche/http2/core/spdy_protocol_test.cc at ac027f30: the cases for the items spdy_protocol.rs holds, case for
//! case; the SpdyStreamPrecedenceTest cases are not ported, since StreamPrecedence is not. An EXPECT_QUICHE_BUG
//! is the debug assert's message in a debug build and the clamped value in a release build. SpdySerializedFrame's
//! begin() and end() are its slice's bounds, so Basic checks its size and bytes.

use super::spdy_protocol::*;

#[test]
fn clamp_spdy3_priority_test() {
    assert_eq!(V3_LOWEST_PRIORITY, clamp_spdy3_priority(V3_LOWEST_PRIORITY));
    assert_eq!(
        V3_HIGHEST_PRIORITY,
        clamp_spdy3_priority(V3_HIGHEST_PRIORITY)
    );
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "Invalid priority: 8")]
fn clamp_spdy3_priority_bug() {
    clamp_spdy3_priority(8);
}

#[test]
#[cfg(not(debug_assertions))]
fn clamp_spdy3_priority_bug() {
    assert_eq!(7, clamp_spdy3_priority(8));
}

#[test]
fn clamp_http2_weight_test() {
    assert_eq!(
        HTTP2_MIN_STREAM_WEIGHT,
        clamp_http2_weight(HTTP2_MIN_STREAM_WEIGHT)
    );
    assert_eq!(
        HTTP2_MAX_STREAM_WEIGHT,
        clamp_http2_weight(HTTP2_MAX_STREAM_WEIGHT)
    );
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "Invalid weight: 0")]
fn clamp_http2_weight_bug_low() {
    clamp_http2_weight(0);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "Invalid weight: 300")]
fn clamp_http2_weight_bug_high() {
    clamp_http2_weight(300);
}

#[test]
#[cfg(not(debug_assertions))]
fn clamp_http2_weight_bug() {
    assert_eq!(HTTP2_MIN_STREAM_WEIGHT, clamp_http2_weight(0));
    assert_eq!(HTTP2_MAX_STREAM_WEIGHT, clamp_http2_weight(300));
}

#[test]
fn spdy3_priority_to_http2_weight_test() {
    assert_eq!(256, spdy3_priority_to_http2_weight(0));
    assert_eq!(220, spdy3_priority_to_http2_weight(1));
    assert_eq!(183, spdy3_priority_to_http2_weight(2));
    assert_eq!(147, spdy3_priority_to_http2_weight(3));
    assert_eq!(110, spdy3_priority_to_http2_weight(4));
    assert_eq!(74, spdy3_priority_to_http2_weight(5));
    assert_eq!(37, spdy3_priority_to_http2_weight(6));
    assert_eq!(1, spdy3_priority_to_http2_weight(7));
}

#[test]
fn http2_weight_to_spdy3_priority_test() {
    assert_eq!(0, http2_weight_to_spdy3_priority(256));
    assert_eq!(0, http2_weight_to_spdy3_priority(221));
    assert_eq!(1, http2_weight_to_spdy3_priority(220));
    assert_eq!(1, http2_weight_to_spdy3_priority(184));
    assert_eq!(2, http2_weight_to_spdy3_priority(183));
    assert_eq!(2, http2_weight_to_spdy3_priority(148));
    assert_eq!(3, http2_weight_to_spdy3_priority(147));
    assert_eq!(3, http2_weight_to_spdy3_priority(111));
    assert_eq!(4, http2_weight_to_spdy3_priority(110));
    assert_eq!(4, http2_weight_to_spdy3_priority(75));
    assert_eq!(5, http2_weight_to_spdy3_priority(74));
    assert_eq!(5, http2_weight_to_spdy3_priority(38));
    assert_eq!(6, http2_weight_to_spdy3_priority(37));
    assert_eq!(6, http2_weight_to_spdy3_priority(2));
    assert_eq!(7, http2_weight_to_spdy3_priority(1));
}

#[test]
fn spdy_serialized_frame_basic() {
    let data = b"0123456789";
    let frame = SpdySerializedFrame::new(data.to_vec());
    assert_eq!(data.len(), frame.size());
    assert_eq!(data, frame.data());
}

/// The armed control: a weight the mapping does not produce fails the comparison.
#[test]
#[should_panic(expected = "assertion `left == right` failed")]
fn negative_control_wrong_weight() {
    assert_eq!(219, spdy3_priority_to_http2_weight(1));
}

/// Not in quiche's file: IsDefinedFrameType names the thirteen types and no other octet.
#[test]
fn is_defined_frame_type_test() {
    let defined: Vec<u8> = (0..=u8::MAX)
        .filter(|&t| is_defined_frame_type(t))
        .collect();
    assert_eq!(
        vec![
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x10, 0x89
        ],
        defined
    );
}

#[test]
fn is_valid_http2_frame_stream_id_test() {
    // Stream-specific frames must have non-zero stream ids.
    assert!(is_valid_http2_frame_stream_id(1, SpdyFrameType::DATA));
    assert!(!is_valid_http2_frame_stream_id(0, SpdyFrameType::DATA));
    assert!(is_valid_http2_frame_stream_id(1, SpdyFrameType::HEADERS));
    assert!(!is_valid_http2_frame_stream_id(0, SpdyFrameType::HEADERS));
    assert!(is_valid_http2_frame_stream_id(1, SpdyFrameType::PRIORITY));
    assert!(!is_valid_http2_frame_stream_id(0, SpdyFrameType::PRIORITY));
    assert!(is_valid_http2_frame_stream_id(1, SpdyFrameType::RST_STREAM));
    assert!(!is_valid_http2_frame_stream_id(
        0,
        SpdyFrameType::RST_STREAM
    ));
    assert!(is_valid_http2_frame_stream_id(
        1,
        SpdyFrameType::CONTINUATION
    ));
    assert!(!is_valid_http2_frame_stream_id(
        0,
        SpdyFrameType::CONTINUATION
    ));
    assert!(is_valid_http2_frame_stream_id(
        1,
        SpdyFrameType::PUSH_PROMISE
    ));
    assert!(!is_valid_http2_frame_stream_id(
        0,
        SpdyFrameType::PUSH_PROMISE
    ));

    // Connection-level frames must have zero stream ids.
    assert!(!is_valid_http2_frame_stream_id(1, SpdyFrameType::GOAWAY));
    assert!(is_valid_http2_frame_stream_id(0, SpdyFrameType::GOAWAY));
    assert!(!is_valid_http2_frame_stream_id(1, SpdyFrameType::SETTINGS));
    assert!(is_valid_http2_frame_stream_id(0, SpdyFrameType::SETTINGS));
    assert!(!is_valid_http2_frame_stream_id(1, SpdyFrameType::PING));
    assert!(is_valid_http2_frame_stream_id(0, SpdyFrameType::PING));

    // Frames that are neither stream-specific nor connection-level do not have their stream id declared
    // invalid.
    assert!(is_valid_http2_frame_stream_id(
        1,
        SpdyFrameType::WINDOW_UPDATE
    ));
    assert!(is_valid_http2_frame_stream_id(
        0,
        SpdyFrameType::WINDOW_UPDATE
    ));
}

#[test]
fn parse_settings_id_test() {
    assert_eq!(None, parse_settings_id(0));
    assert_eq!(Some(SETTINGS_HEADER_TABLE_SIZE), parse_settings_id(1));
    assert_eq!(Some(SETTINGS_ENABLE_PUSH), parse_settings_id(2));
    assert_eq!(Some(SETTINGS_MAX_CONCURRENT_STREAMS), parse_settings_id(3));
    assert_eq!(Some(SETTINGS_INITIAL_WINDOW_SIZE), parse_settings_id(4));
    assert_eq!(Some(SETTINGS_MAX_FRAME_SIZE), parse_settings_id(5));
    assert_eq!(Some(SETTINGS_MAX_HEADER_LIST_SIZE), parse_settings_id(6));
    assert_eq!(None, parse_settings_id(7));
    assert_eq!(Some(SETTINGS_ENABLE_CONNECT_PROTOCOL), parse_settings_id(8));
    assert_eq!(
        Some(SETTINGS_DEPRECATE_HTTP2_PRIORITIES),
        parse_settings_id(9)
    );
    assert_eq!(None, parse_settings_id(10));
    assert_eq!(None, parse_settings_id(0xFF44));
    assert_eq!(
        Some(SETTINGS_EXPERIMENT_SCHEDULER),
        parse_settings_id(0xFF45)
    );
    assert_eq!(None, parse_settings_id(0xFF46));
}

#[test]
fn settings_id_to_string_test() {
    let test_cases: [(SpdySettingsId, &str); 14] = [
        (0, "SETTINGS_UNKNOWN_0"),
        (SETTINGS_HEADER_TABLE_SIZE, "SETTINGS_HEADER_TABLE_SIZE"),
        (SETTINGS_ENABLE_PUSH, "SETTINGS_ENABLE_PUSH"),
        (
            SETTINGS_MAX_CONCURRENT_STREAMS,
            "SETTINGS_MAX_CONCURRENT_STREAMS",
        ),
        (SETTINGS_INITIAL_WINDOW_SIZE, "SETTINGS_INITIAL_WINDOW_SIZE"),
        (SETTINGS_MAX_FRAME_SIZE, "SETTINGS_MAX_FRAME_SIZE"),
        (
            SETTINGS_MAX_HEADER_LIST_SIZE,
            "SETTINGS_MAX_HEADER_LIST_SIZE",
        ),
        (7, "SETTINGS_UNKNOWN_7"),
        (
            SETTINGS_ENABLE_CONNECT_PROTOCOL,
            "SETTINGS_ENABLE_CONNECT_PROTOCOL",
        ),
        (
            SETTINGS_DEPRECATE_HTTP2_PRIORITIES,
            "SETTINGS_DEPRECATE_HTTP2_PRIORITIES",
        ),
        (0xa, "SETTINGS_UNKNOWN_a"),
        (0xFF44, "SETTINGS_UNKNOWN_ff44"),
        (0xFF45, "SETTINGS_EXPERIMENT_SCHEDULER"),
        (0xFF46, "SETTINGS_UNKNOWN_ff46"),
    ];
    for (setting_id, expected_string) in test_cases {
        assert_eq!(expected_string, settings_id_to_string(setting_id));
    }
}

/// SpdyDataIRTest.Construct. A slice is never null, so the C++ checks that an empty view still gives a non-null
/// data() have no counterpart; nor has the check that a moved-from string is left empty.
#[test]
fn spdy_data_ir_construct() {
    // An empty payload.
    let d1 = SpdyDataIR::new(1, b"".as_slice());
    assert_eq!(0, d1.data_len());

    // A copy of a byte array.
    let s2 = b"something";
    let d2 = SpdyDataIR::new(2, s2.as_slice());
    assert_eq!(s2.as_slice(), d2.data());
    assert_ne!(s2.as_slice(), d1.data());
    assert_eq!(d1.data_len() as i32, d1.flow_control_window_consumed());

    // A copy of a borrowed string.
    let foo = String::from("foo");
    let d3 = SpdyDataIR::new(3, foo.as_bytes());
    assert_eq!(foo.as_bytes(), d3.data());
    assert_eq!(d3.data_len() as i32, d3.flow_control_window_consumed());

    // The source is left as it was.
    let bar = String::from("bar");
    let d4 = SpdyDataIR::new(4, bar.as_bytes());
    assert_eq!("bar", bar);
    assert_eq!(b"bar".as_slice(), d4.data());

    // A moved string.
    let baz = String::from("the quick brown fox");
    let d5 = SpdyDataIR::new(5, baz);
    assert_eq!(b"the quick brown fox".as_slice(), d5.data());

    // A copy of a literal.
    let d7 = SpdyDataIR::new(7, "something else");
    assert_eq!(b"something else".as_slice(), d7.data());

    let mut d8 = SpdyDataIR::new(8, "shawarma");
    d8.set_padding_len(20);
    assert_eq!(28, d8.flow_control_window_consumed());
}

/// Added: ParseErrorCode reads a code past HTTP_1_1_REQUIRED as INTERNAL_ERROR (RFC 9113 §7 Error Codes), and
/// ErrorCodeToString names each code.
#[test]
fn parse_error_code_test() {
    for wire in 0..=0xd {
        let error_code = parse_error_code(wire);
        assert_eq!(wire, error_code as u32);
    }
    assert_eq!(
        SpdyErrorCode::ERROR_CODE_INTERNAL_ERROR,
        parse_error_code(0xe)
    );
    assert_eq!(
        SpdyErrorCode::ERROR_CODE_INTERNAL_ERROR,
        parse_error_code(u32::MAX)
    );
    assert_eq!("NO_ERROR", error_code_to_string(parse_error_code(0)));
    assert_eq!(
        "HTTP_1_1_REQUIRED",
        error_code_to_string(parse_error_code(0xd))
    );
}

/// Negative control: an unknown id is spelled in lowercase hex, so the uppercase and decimal spellings fail.
#[test]
fn settings_id_to_string_negative_control() {
    assert_ne!("SETTINGS_UNKNOWN_FF44", settings_id_to_string(0xFF44));
    assert_ne!("SETTINGS_UNKNOWN_65348", settings_id_to_string(0xFF44));
}
