//! quiche/http2/core/spdy_protocol_test.cc at 0b2bc13f: the cases for the items spdy_protocol.rs holds, case for
//! case. An EXPECT_QUICHE_BUG is the debug assert's message in a debug build and the clamped value in a release
//! build. SpdySerializedFrame's begin() and end() are its slice's bounds, so Basic checks its size and bytes.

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
