//! quiche/http2/test_tools/http2_frame_builder_test.cc at ac027f30, case for case. EXPECT_NONFATAL_FAILURE
//! reads as the builder's one recorded failure, taken and matched by `expect_one_failure`.

use super::http2_frame_builder::Http2FrameBuilder;
use crate::quiche::http2::core::http2_constants::{
    Http2ErrorCode, Http2FrameFlag, Http2FrameType, Http2SettingsParameter, stream_id_mask,
};
use crate::quiche::http2::core::http2_structures::{
    Http2AltSvcFields, Http2FrameHeader, Http2GoAwayFields, Http2PingFields,
    Http2PushPromiseFields, Http2RstStreamFields, Http2SettingFields, Http2Structure,
    Http2WindowUpdateFields,
};

const HIGH_BIT_SET_MSG: &str = "High-bit of uint32_t should be clear";

pub fn hex(s: &str) -> Vec<u8> {
    assert!(s.len().is_multiple_of(2), "hex of odd length: {s}");
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex digits"))
        .collect()
}

fn expect_one_failure(fb: &mut Http2FrameBuilder, substr: &str) {
    let failures = fb.take_failures();
    assert_eq!(failures.len(), 1, "one failure, saw {failures:?}");
    assert!(
        failures[0].contains(substr),
        "{:?} contains {substr:?}",
        failures[0]
    );
}

#[test]
fn constructors() {
    {
        let fb = Http2FrameBuilder::new();
        assert_eq!(0, fb.size());
    }
    {
        let fb = Http2FrameBuilder::with_header(Http2FrameType::DATA, 0, 123);
        assert_eq!(9, fb.size());

        let expected_data = hex(concat!(
            "000000",   // Payload length: 0 (unset)
            "00",       // Frame type: DATA
            "00",       // Flags: none
            "0000007b", // Stream ID: 123
        ));
        assert_eq!(expected_data, fb.buffer());
    }
    {
        let header = Http2FrameHeader {
            payload_length: (1 << 24) - 1,
            r#type: Http2FrameType::HEADERS,
            flags: Http2FrameFlag::END_HEADERS,
            stream_id: stream_id_mask(),
        };
        let fb = Http2FrameBuilder::from_header(&header);
        assert_eq!(9, fb.size());

        let expected_data = hex(concat!(
            "ffffff",   // Payload length: 2^24 - 1 (max uint24)
            "01",       // Frame type: HEADER
            "04",       // Flags: END_HEADERS
            "7fffffff", // Stream ID: stream id mask
        ));
        assert_eq!(expected_data, fb.buffer());
    }
}

#[test]
fn set_payload_length() {
    let mut fb =
        Http2FrameBuilder::with_header(Http2FrameType::DATA, Http2FrameFlag::PADDED, 20000);
    assert_eq!(9, fb.size());

    fb.append_uint8(50); // Trailing payload length
    assert_eq!(10, fb.size());

    fb.append_str(b"ten bytes.");
    assert_eq!(20, fb.size());

    fb.append_zeroes(50);
    assert_eq!(70, fb.size());

    fb.set_payload_length_to_rest();
    assert_eq!(70, fb.size());

    let expected_data = hex(concat!(
        "00003d",               // Payload length: 61
        "00",                   // Frame type: DATA
        "08",                   // Flags: PADDED
        "00004e20",             // Stream ID: 20000
        "32",                   // Padding Length: 50
        "74656e2062797465732e", // "ten bytes."
        "00000000000000000000", // Padding bytes
        "00000000000000000000", // Padding bytes
        "00000000000000000000", // Padding bytes
        "00000000000000000000", // Padding bytes
        "00000000000000000000", // Padding bytes
    ));
    assert_eq!(expected_data, fb.buffer());
}

#[test]
fn settings() {
    let mut fb = Http2FrameBuilder::with_header(Http2FrameType::SETTINGS, 0, 0);
    let mut sf = Http2SettingFields {
        parameter: Http2SettingsParameter::HEADER_TABLE_SIZE,
        value: 1 << 12,
    };
    fb.append(&sf);

    sf.parameter = Http2SettingsParameter::ENABLE_PUSH;
    sf.value = 0;
    fb.append(&sf);

    sf.parameter = Http2SettingsParameter::MAX_CONCURRENT_STREAMS;
    sf.value = !0;
    fb.append(&sf);

    sf.parameter = Http2SettingsParameter::INITIAL_WINDOW_SIZE;
    sf.value = 1 << 16;
    fb.append(&sf);

    sf.parameter = Http2SettingsParameter::MAX_FRAME_SIZE;
    sf.value = 1 << 14;
    fb.append(&sf);

    sf.parameter = Http2SettingsParameter::MAX_HEADER_LIST_SIZE;
    sf.value = 1 << 10;
    fb.append(&sf);

    let payload_size = 6 * Http2SettingFields::ENCODED_SIZE;
    assert_eq!(Http2FrameHeader::ENCODED_SIZE + payload_size, fb.size());

    fb.set_payload_length(payload_size as u32);

    let expected_data = hex(concat!(
        "000024",   // Payload length: 36
        "04",       // Frame type: SETTINGS
        "00",       // Flags: none
        "00000000", // Stream ID: 0
        "0001", "00001000", // HEADER_TABLE_SIZE 4096
        "0002", "00000000", // ENABLE_PUSH 0
        "0003", "ffffffff", // MAX_CONCURRENT_STREAMS 0xffffffff (max uint32)
        "0004", "00010000", // INITIAL_WINDOW_SIZE 4096
        "0005", "00004000", // MAX_FRAME_SIZE 4096
        "0006", "00000400", // MAX_HEADER_LIST_SIZE 1024
    ));
    assert_eq!(expected_data, fb.buffer());
}

#[test]
fn enhance_your_calm() {
    let expected_data = hex("0000000b");
    {
        let mut fb = Http2FrameBuilder::new();
        fb.append(&Http2ErrorCode::ENHANCE_YOUR_CALM);
        assert_eq!(expected_data, fb.buffer());
    }
    {
        let mut fb = Http2FrameBuilder::new();
        let rsp = Http2RstStreamFields {
            error_code: Http2ErrorCode::ENHANCE_YOUR_CALM,
        };
        fb.append(&rsp);
        assert_eq!(expected_data, fb.buffer());
    }
}

#[test]
fn push_promise() {
    let expected_data = hex("7fffffff");
    {
        let mut fb = Http2FrameBuilder::new();
        fb.append(&Http2PushPromiseFields {
            promised_stream_id: 0x7fff_ffff,
        });
        assert_eq!(expected_data, fb.buffer());
    }
    {
        let mut fb = Http2FrameBuilder::new();
        // A failure, because the high bit of the stream id is set.
        fb.append(&Http2PushPromiseFields {
            promised_stream_id: 0xffff_ffff,
        });
        expect_one_failure(&mut fb, HIGH_BIT_SET_MSG);
        assert_eq!(expected_data, fb.buffer());
    }
}

#[test]
fn ping() {
    let mut fb = Http2FrameBuilder::new();
    let ping = Http2PingFields {
        opaque_bytes: *b"8 bytes\0",
    };
    fb.append(&ping);
    let data: &[u8] = b"8 bytes\0";
    assert_eq!(data.len(), Http2PingFields::ENCODED_SIZE);
    assert_eq!(data, fb.buffer());
}

#[test]
fn go_away() {
    let expected_data = hex(concat!(
        "12345678", // Last Stream Id
        "00000001", // Error code
    ));
    assert_eq!(expected_data.len(), Http2GoAwayFields::ENCODED_SIZE);
    {
        let mut fb = Http2FrameBuilder::new();
        let ga = Http2GoAwayFields::new(0x1234_5678, Http2ErrorCode::PROTOCOL_ERROR);
        fb.append(&ga);
        assert_eq!(expected_data, fb.buffer());
    }
    {
        let mut fb = Http2FrameBuilder::new();
        // A failure, because the high bit of the stream id is set.
        let ga = Http2GoAwayFields::new(0x9234_5678, Http2ErrorCode::PROTOCOL_ERROR);
        fb.append(&ga);
        expect_one_failure(&mut fb, HIGH_BIT_SET_MSG);
        assert_eq!(expected_data, fb.buffer());
    }
}

#[test]
fn window_update() {
    let mut fb = Http2FrameBuilder::new();
    fb.append(&Http2WindowUpdateFields {
        window_size_increment: 123456,
    });

    // A failure, because the high bit of the increment is set.
    fb.append(&Http2WindowUpdateFields {
        window_size_increment: 0x8000_0001,
    });
    expect_one_failure(&mut fb, HIGH_BIT_SET_MSG);

    // A failure, because the increment is zero.
    fb.append(&Http2WindowUpdateFields {
        window_size_increment: 0,
    });
    expect_one_failure(&mut fb, "non-zero");

    let expected_data = hex(concat!(
        "0001e240", // Valid Window Size Increment
        "00000001", // High-bit cleared
        "00000000", // Invalid Window Size Increment
    ));
    assert_eq!(
        expected_data.len(),
        3 * Http2WindowUpdateFields::ENCODED_SIZE
    );
    assert_eq!(expected_data, fb.buffer());
}

#[test]
fn alt_svc() {
    let mut fb = Http2FrameBuilder::new();
    fb.append(&Http2AltSvcFields { origin_length: 99 });
    fb.append(&Http2AltSvcFields { origin_length: 0 }); // No optional origin
    let expected_data = hex(concat!(
        "0063", // Has origin.
        "0000", // Doesn't have origin.
    ));
    assert_eq!(expected_data.len(), 2 * Http2AltSvcFields::ENCODED_SIZE);
    assert_eq!(expected_data, fb.buffer());
}
