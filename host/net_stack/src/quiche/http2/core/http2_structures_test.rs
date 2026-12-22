//! quiche/http2/core/http2_structures_test.cc at ac027f30, case for case.
//! - EXPECT_QUICHE_DEBUG_DEATH reads as test_tools/quiche_test.rs's `expect_debug_death`.
//! - The value-parameterized suites run their (type, flags) pairs in a loop.

use super::http2_constants::*;
use super::http2_structures::*;
use crate::quiche::http2::test_tools::http2_random::Http2Random;
use crate::quiche::http2::test_tools::http2_structures_test_util::Randomize;
#[cfg(debug_assertions)]
use crate::quiche::http2::test_tools::quiche_test::{expect_debug_death, matches_dot_star};

fn verify_random_calls<T: Randomize + Default + PartialEq + std::fmt::Debug>() {
    let mut t1 = T::default();
    // A stable key, so the test cannot flake.
    let mut seq1 =
        Http2Random::with_key("6d9a61ddf2bc1fc0b8245505a1f28e324559d8b5c9c3268f38b42b1af3287c47");
    t1.randomize(&mut seq1);

    let mut t2 = T::default();
    let mut seq2 = Http2Random::with_key(&seq1.key());
    t2.randomize(&mut seq2);

    // The two randomize calls made the same number of draws, and applied them the same way.
    assert_eq!(seq1.rand64(), seq2.rand64());
    assert_eq!(t1, t2);

    t2.randomize(&mut seq2);
    assert_ne!(t1, t2);

    t1.randomize(&mut seq1);
    assert_eq!(t1, t2);

    assert_eq!(seq1.rand64(), seq2.rand64());
}

#[cfg(debug_assertions)]
fn valid_frame_types() -> Vec<Http2FrameType> {
    (Http2FrameType::DATA.0..=Http2FrameType::ALTSVC.0)
        .map(Http2FrameType)
        .collect()
}

#[test]
fn http2_frame_header_constructor() {
    let mut random = Http2Random::new();
    let mut frame_type: u8 = 0;
    loop {
        // Only the payload length is checked by the constructor, so it must fit 24 bits.
        let payload_length = random.rand32() & 0xff_ffff;
        let r#type = Http2FrameType(frame_type);
        let flags = random.rand8();
        let stream_id = random.rand32();

        let v = Http2FrameHeader::new(payload_length, r#type, flags, stream_id);

        assert_eq!(payload_length, v.payload_length);
        assert_eq!(r#type, v.r#type);
        assert_eq!(flags, v.flags);
        assert_eq!(stream_id, v.stream_id);
        if frame_type == 255 {
            break;
        }
        frame_type += 1;
    }

    #[cfg(debug_assertions)]
    expect_debug_death(
        || Http2FrameHeader::new(0x0100_0000, Http2FrameType::DATA, 0, 1),
        "payload_length",
    );
}

#[test]
#[allow(clippy::nonminimal_bool)]
fn http2_frame_header_eq() {
    let mut random = Http2Random::new();
    let payload_length = random.rand32() & 0xff_ffff;
    let r#type = Http2FrameType(random.rand8());
    let flags = random.rand8();
    let stream_id = random.rand32();

    let v = Http2FrameHeader::new(payload_length, r#type, flags, stream_id);

    assert_eq!(payload_length, v.payload_length);
    assert_eq!(r#type, v.r#type);
    assert_eq!(flags, v.flags);
    assert_eq!(stream_id, v.stream_id);

    let mut u = Http2FrameHeader::new(0, r#type, !flags, stream_id);

    assert_ne!(u, v);
    assert_ne!(v, u);
    assert!(!(u == v));
    assert!(!(v == u));
    assert!(u != v);
    assert!(v != u);

    u = v;

    assert_eq!(u, v);
    assert_eq!(v, u);
    assert!(u == v);
    assert!(v == u);
    assert!(!(u != v));
    assert!(!(v != u));

    verify_random_calls::<Http2FrameHeader>();
}

/// One suite of the (type, flags) tests: for each valid type and the flags `!flag` and 0xff, the accessor
/// answers for the types that define `flag` and is a debug death, matching `death`, for the others.
#[cfg(debug_assertions)]
fn type_and_flag_suite(
    flag: u8,
    name: &str,
    defined_for: &[Http2FrameType],
    accessor: fn(&Http2FrameHeader) -> bool,
    death: &str,
) {
    for r#type in valid_frame_types() {
        for flags in [!flag, 0xff] {
            let is_set = flags & flag == flag;
            let mut v = Http2FrameHeader::new(0, r#type, flags, 0);
            if defined_for.contains(&r#type) {
                assert_eq!(is_set, accessor(&v), "{v}");
                let flags_string = v.flags_to_string();
                if is_set {
                    assert!(
                        matches_dot_star(&flags_string, &format!("{name}|")),
                        "{flags_string}"
                    );
                } else {
                    assert!(!flags_string.contains(name), "{flags_string}");
                }
                v.retain_flags(flag);
                assert_eq!(is_set, accessor(&v), "{v}");
                let s = format!("{v}");
                assert_eq!(v.to_string(), s);
                if is_set {
                    assert!(s.contains(&format!("flags={name},")), "{s}");
                } else {
                    assert!(s.contains("flags=,"), "{s}");
                }
            } else {
                expect_debug_death(move || accessor(&v), death);
            }
        }
    }
}

#[cfg(debug_assertions)]
#[test]
fn is_end_stream() {
    type_and_flag_suite(
        Http2FrameFlag::END_STREAM,
        "END_STREAM",
        &[Http2FrameType::DATA, Http2FrameType::HEADERS],
        Http2FrameHeader::is_end_stream,
        "DATA.*HEADERS",
    );
}

#[cfg(debug_assertions)]
#[test]
fn is_ack() {
    type_and_flag_suite(
        Http2FrameFlag::ACK,
        "ACK",
        &[Http2FrameType::SETTINGS, Http2FrameType::PING],
        Http2FrameHeader::is_ack,
        "SETTINGS.*PING",
    );
}

#[cfg(debug_assertions)]
#[test]
fn is_end_headers() {
    type_and_flag_suite(
        Http2FrameFlag::END_HEADERS,
        "END_HEADERS",
        &[
            Http2FrameType::HEADERS,
            Http2FrameType::PUSH_PROMISE,
            Http2FrameType::CONTINUATION,
        ],
        Http2FrameHeader::is_end_headers,
        "HEADERS.*PUSH_PROMISE.*CONTINUATION",
    );
}

#[cfg(debug_assertions)]
#[test]
fn is_padded() {
    type_and_flag_suite(
        Http2FrameFlag::PADDED,
        "PADDED",
        &[
            Http2FrameType::DATA,
            Http2FrameType::HEADERS,
            Http2FrameType::PUSH_PROMISE,
        ],
        Http2FrameHeader::is_padded,
        "DATA.*HEADERS.*PUSH_PROMISE",
    );
}

#[cfg(debug_assertions)]
#[test]
fn has_priority() {
    type_and_flag_suite(
        Http2FrameFlag::PRIORITY,
        "PRIORITY",
        &[Http2FrameType::HEADERS],
        Http2FrameHeader::has_priority,
        "HEADERS",
    );
}

#[cfg(debug_assertions)]
#[test]
fn http2_priority_fields_constructor() {
    let mut random = Http2Random::new();
    let stream_dependency = random.rand32() & stream_id_mask();
    let weight = 1 + u32::from(random.rand8());
    let is_exclusive = random.one_in(2);

    let v = Http2PriorityFields::new(stream_dependency, weight, is_exclusive);

    assert_eq!(stream_dependency, v.stream_dependency);
    assert_eq!(weight, v.weight);
    assert_eq!(is_exclusive, v.is_exclusive);

    // The high bit must not be set on the stream id.
    expect_debug_death(
        move || Http2PriorityFields::new(stream_dependency | 0x8000_0000, weight, is_exclusive),
        "31-bit",
    );

    // The weight must be in the range 1-256.
    expect_debug_death(
        move || Http2PriorityFields::new(stream_dependency, 0, is_exclusive),
        "too small",
    );
    expect_debug_death(
        move || Http2PriorityFields::new(stream_dependency, weight + 256, is_exclusive),
        "too large",
    );

    verify_random_calls::<Http2PriorityFields>();
}

#[test]
fn http2_rst_stream_fields_is_supported() {
    let v = Http2RstStreamFields {
        error_code: Http2ErrorCode::HTTP2_NO_ERROR,
    };
    assert!(v.is_supported_error_code(), "{v}");

    let u = Http2RstStreamFields {
        error_code: Http2ErrorCode(!0),
    };
    assert!(!u.is_supported_error_code(), "{v}");

    verify_random_calls::<Http2RstStreamFields>();
}

#[test]
fn http2_setting_fields_misc() {
    let mut random = Http2Random::new();
    let parameter = Http2SettingsParameter(random.rand16());
    let value = random.rand32();

    let v = Http2SettingFields::new(parameter, value);

    assert_eq!(v, v);
    assert_eq!(parameter, v.parameter);
    assert_eq!(value, v.value);

    if parameter.0 < 7 {
        assert!(v.is_supported_parameter(), "{v}");
    } else {
        assert!(!v.is_supported_parameter(), "{v}");
    }

    let u = Http2SettingFields::new(parameter, !value);
    assert_ne!(v, u);
    assert_eq!(v.parameter, u.parameter);
    assert_ne!(v.value, u.value);

    let w = Http2SettingFields::new(Http2SettingsParameter(parameter.0.wrapping_add(1)), value);
    assert_ne!(v, w);
    assert_ne!(v.parameter, w.parameter);
    assert_eq!(v.value, w.value);

    let x = Http2SettingFields::new(Http2SettingsParameter::MAX_FRAME_SIZE, 123);
    assert_eq!("parameter=MAX_FRAME_SIZE, value=123", format!("{x}"));

    verify_random_calls::<Http2SettingFields>();
}

#[test]
fn http2_push_promise_misc() {
    let mut random = Http2Random::new();
    let mut promised_stream_id = random.rand32() & stream_id_mask();

    let mut v = Http2PushPromiseFields { promised_stream_id };
    assert_eq!(promised_stream_id, v.promised_stream_id);
    assert_eq!(v, v);

    assert_eq!(
        format!("promised_stream_id={promised_stream_id}"),
        format!("{v}")
    );

    // The high bit is reserved but not used, so it can be set.
    promised_stream_id |= 0x8000_0000;
    let w = Http2PushPromiseFields { promised_stream_id };
    assert_eq!(w, w);
    assert_ne!(v, w);

    v.promised_stream_id = promised_stream_id;
    assert_eq!(v, w);

    verify_random_calls::<Http2PushPromiseFields>();
}

#[test]
fn http2_ping_fields_misc() {
    let v = Http2PingFields {
        opaque_bytes: [b'8', b' ', b'b', b'y', b't', b'e', b's', 0],
    };
    assert_eq!("opaque_bytes=0x3820627974657300", format!("{v}"));

    verify_random_calls::<Http2PingFields>();
}

#[test]
fn http2_go_away_fields_misc() {
    let mut random = Http2Random::new();
    let last_stream_id = random.rand32() & stream_id_mask();
    let error_code = Http2ErrorCode(random.rand32());

    let v = Http2GoAwayFields::new(last_stream_id, error_code);
    assert_eq!(v, v);
    assert_eq!(last_stream_id, v.last_stream_id);
    assert_eq!(error_code, v.error_code);

    if error_code.0 < 14 {
        assert!(v.is_supported_error_code(), "{v}");
    } else {
        assert!(!v.is_supported_error_code(), "{v}");
    }

    let u = Http2GoAwayFields::new(!last_stream_id, error_code);
    assert_ne!(v, u);
    assert_ne!(v.last_stream_id, u.last_stream_id);
    assert_eq!(v.error_code, u.error_code);

    verify_random_calls::<Http2GoAwayFields>();
}

#[test]
fn http2_window_update_misc() {
    let mut random = Http2Random::new();
    let mut window_size_increment = random.rand32() & uint31_mask();

    let mut v = Http2WindowUpdateFields {
        window_size_increment,
    };
    assert_eq!(window_size_increment, v.window_size_increment);
    assert_eq!(v, v);

    assert_eq!(
        format!("window_size_increment={window_size_increment}"),
        format!("{v}")
    );

    // The high bit is reserved but not used, so it can be set.
    window_size_increment |= 0x8000_0000;
    let w = Http2WindowUpdateFields {
        window_size_increment,
    };
    assert_eq!(w, w);
    assert_ne!(v, w);

    v.window_size_increment = window_size_increment;
    assert_eq!(v, w);

    verify_random_calls::<Http2WindowUpdateFields>();
}

#[test]
fn http2_alt_svc_misc() {
    let mut random = Http2Random::new();
    let mut origin_length = random.rand16();

    let mut v = Http2AltSvcFields { origin_length };
    assert_eq!(origin_length, v.origin_length);
    assert_eq!(v, v);

    assert_eq!(format!("origin_length={origin_length}"), format!("{v}"));

    origin_length = origin_length.wrapping_add(1);
    let w = Http2AltSvcFields { origin_length };
    assert_eq!(w, w);
    assert_ne!(v, w);

    v.origin_length = w.origin_length;
    assert_eq!(v, w);

    verify_random_calls::<Http2AltSvcFields>();
}

#[test]
#[allow(clippy::nonminimal_bool)]
fn http2_priority_update_fields_eq() {
    let mut u = Http2PriorityUpdateFields::new(/* prioritized_stream_id = */ 1);
    let v = Http2PriorityUpdateFields::new(/* prioritized_stream_id = */ 3);

    assert_ne!(u, v);
    assert!(!(u == v));
    assert!(u != v);

    u = v;
    assert_eq!(u, v);
    assert!(u == v);
    assert!(!(u != v));
}

#[test]
fn http2_priority_update_fields_misc() {
    let u = Http2PriorityUpdateFields::new(/* prioritized_stream_id = */ 1);
    assert_eq!("prioritized_stream_id=1", u.to_string());

    verify_random_calls::<Http2PriorityUpdateFields>();
}
