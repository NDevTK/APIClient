//! Chromium net/spdy/alps_decoder_test.cc at 155.0.8059.84. MalformedAcceptChFrame keeps its Decode result; its
//! histogram half is not ported, nor is the histogram. Not ported: DisableAlpsParsing and
//! DisableAlpsClientHintParsing, since the stack's features are constants at their defaults.

use super::alps_decoder::{AlpsDecoder, Error};
use crate::quiche::http2::core::spdy_protocol::{AcceptChOriginValuePair, SettingsMap};
use crate::test::ct_test_util::hex_decode;

fn pair(origin: &str, value: &str) -> AcceptChOriginValuePair {
    AcceptChOriginValuePair {
        origin: origin.as_bytes().to_vec(),
        value: value.as_bytes().to_vec(),
    }
}

fn settings(pairs: &[(u16, u32)]) -> SettingsMap {
    pairs.iter().copied().collect()
}

#[test]
fn empty_input() {
    let mut decoder = AlpsDecoder::new();
    assert!(decoder.get_accept_ch().is_empty());
    assert!(decoder.get_settings().is_empty());
    assert_eq!(0, decoder.settings_frame_count());

    let error = decoder.decode(&[]);
    assert_eq!(Error::NoError, error);

    assert!(decoder.get_accept_ch().is_empty());
    assert!(decoder.get_settings().is_empty());
    assert_eq!(0, decoder.settings_frame_count());
}

#[test]
fn empty_accept_ch_frame() {
    let mut decoder = AlpsDecoder::new();
    let error = decoder.decode(&hex_decode(concat!(
        "000000",   // length
        "89",       // type ACCEPT_CH
        "00",       // flags
        "00000000"  // stream ID
    )));

    assert_eq!(Error::NoError, error);
    assert!(decoder.get_accept_ch().is_empty());
    assert!(decoder.get_settings().is_empty());
    assert_eq!(0, decoder.settings_frame_count());
}

#[test]
fn empty_settings_frame() {
    let mut decoder = AlpsDecoder::new();
    let error = decoder.decode(&hex_decode(concat!(
        "000000",   // length
        "04",       // type SETTINGS
        "00",       // flags
        "00000000"  // stream ID
    )));

    assert_eq!(Error::NoError, error);
    assert!(decoder.get_accept_ch().is_empty());
    assert!(decoder.get_settings().is_empty());
    assert_eq!(1, decoder.settings_frame_count());
}

#[test]
fn parse_settings_and_accept_ch_frames() {
    let mut decoder = AlpsDecoder::new();
    let error = decoder.decode(&hex_decode(concat!(
        // ACCEPT_CH frame
        "00003d",   // length
        "89",       // type ACCEPT_CH
        "00",       // flags
        "00000000", // stream ID
        "0017",     // origin length
        "68747470733a2f2f7777772e",
        "6578616d706c652e636f6d", // origin "https://www.example.com"
        "0003",                   // value length
        "666f6f",                 // value "foo"
        "0018",                   // origin length
        "68747470733a2f2f6d61696c",
        "2e6578616d706c652e636f6d", // origin "https://mail.example.com"
        "0003",                     // value length
        "626172",                   // value "bar"
        // SETTINGS frame
        "00000c",   // length
        "04",       // type
        "00",       // flags
        "00000000", // stream ID
        "0dab",     // identifier
        "01020304", // value
        "1234",     // identifier
        "fedcba98"  // value
    )));

    assert_eq!(Error::NoError, error);
    assert_eq!(
        decoder.get_accept_ch(),
        [
            pair("https://www.example.com", "foo"),
            pair("https://mail.example.com", "bar")
        ]
    );
    assert_eq!(
        *decoder.get_settings(),
        settings(&[(0x0dab, 0x01020304), (0x1234, 0xfedcba98)])
    );
    assert_eq!(1, decoder.settings_frame_count());
}

#[test]
fn parse_large_accept_ch_frame() {
    let mut frame = hex_decode(concat!(
        // ACCEPT_CH frame
        "0001ab",   // length: 427 total bytes
        "89",       // type ACCEPT_CH
        "00",       // flags
        "00000000", // stream ID
        "0017",     // origin length
        "68747470733a2f2f7777772e",
        "6578616d706c652e636f6d", // origin "https://www.example.com"
        "0190"                    // value length (400 in hex)
    ));

    // The Accept-CH tokens payload is a string of 400 'x' characters.
    let accept_ch_tokens = "x".repeat(400);
    frame.extend_from_slice(accept_ch_tokens.as_bytes());

    let mut decoder = AlpsDecoder::new();
    let error = decoder.decode(&frame);

    assert_eq!(Error::NoError, error);
    assert_eq!(
        decoder.get_accept_ch(),
        [pair("https://www.example.com", &accept_ch_tokens)]
    );
}

#[test]
fn incomplete_frame() {
    let mut decoder = AlpsDecoder::new();
    let error = decoder.decode(&hex_decode(concat!(
        "00000c",   // length
        "04",       // type
        "00",       // flags
        "00000000", // stream ID
        "0dab",     // identifier
        "01"        // first byte of value
    )));

    assert_eq!(Error::NotOnFrameBoundary, error);
}

#[test]
fn two_settings_frames() {
    let mut decoder = AlpsDecoder::new();
    let error = decoder.decode(&hex_decode(concat!(
        "000006",   // length
        "04",       // type SETTINGS
        "00",       // flags
        "00000000", // stream ID
        "0dab",     // identifier
        "01020304", // value
        "000006",   // length
        "04",       // type SETTINGS
        "00",       // flags
        "00000000", // stream ID
        "1234",     // identifier
        "fedcba98"  // value
    )));

    assert_eq!(Error::NoError, error);
    assert_eq!(2, decoder.settings_frame_count());
    assert_eq!(
        *decoder.get_settings(),
        settings(&[(0x0dab, 0x01020304), (0x1234, 0xfedcba98)])
    );
}

#[test]
fn accept_ch_on_invalid_stream() {
    let mut decoder = AlpsDecoder::new();
    let error = decoder.decode(&hex_decode(concat!(
        "00001e",   // length
        "89",       // type ACCEPT_CH
        "00",       // flags
        "00000001", // invalid stream ID: should be zero
        "0017",     // origin length
        "68747470733a2f2f7777772e",
        "6578616d706c652e636f6d", // origin "https://www.example.com"
        "0003",                   // value length
        "666f6f"                  // value "foo"
    )));

    assert_eq!(Error::AcceptChInvalidStream, error);
}

#[test]
fn accept_ch_with_invalid_flags() {
    let mut decoder = AlpsDecoder::new();
    let error = decoder.decode(&hex_decode(concat!(
        "00001e",   // length
        "89",       // type ACCEPT_CH
        "02",       // invalid flags: should be zero
        "00000000", // stream ID
        "0017",     // origin length
        "68747470733a2f2f7777772e",
        "6578616d706c652e636f6d", // origin "https://www.example.com"
        "0003",                   // value length
        "666f6f"                  // value "foo"
    )));

    assert_eq!(Error::AcceptChWithFlags, error);
}

#[test]
fn settings_on_invalid_stream() {
    let mut decoder = AlpsDecoder::new();
    let error = decoder.decode(&hex_decode(concat!(
        "000006",   // length
        "04",       // type SETTINGS
        "00",       // flags
        "00000001", // invalid stream ID: should be zero
        "1234",     // identifier
        "fedcba98"  // value
    )));

    assert_eq!(Error::FramingError, error);
}

#[test]
fn settings_ack() {
    let mut decoder = AlpsDecoder::new();
    let error = decoder.decode(&hex_decode(concat!(
        "000000",   // length
        "04",       // type SETTINGS
        "01",       // ACK flag
        "00000000"  // stream ID
    )));

    assert_eq!(Error::SettingsWithAck, error);
}

#[test]
fn settings_with_invalid_flags() {
    let mut decoder = AlpsDecoder::new();
    let error = decoder.decode(&hex_decode(concat!(
        "000006",   // length
        "04",       // type SETTINGS
        "02",       // invalid flag
        "00000000", // stream ID
        "1234",     // identifier
        "fedcba98"  // value
    )));

    assert_eq!(Error::NoError, error);
}

#[test]
fn forbidden_frame() {
    let mut decoder = AlpsDecoder::new();
    let error = decoder.decode(&hex_decode(concat!(
        "000003",   // length
        "00",       // frame type DATA
        "01",       // flags END_STREAM
        "00000001", // stream ID
        "666f6f"    // payload "foo"
    )));

    assert_eq!(Error::ForbiddenFrame, error);
}

#[test]
fn unknown_frame() {
    let mut decoder = AlpsDecoder::new();
    let error = decoder.decode(&hex_decode(concat!(
        "000003",   // length
        "2a",       // unknown frame type
        "ff",       // flags
        "00000008", // stream ID
        "666f6f"    // payload "foo"
    )));

    assert_eq!(Error::NoError, error);
    assert!(decoder.get_accept_ch().is_empty());
    assert!(decoder.get_settings().is_empty());
    assert_eq!(0, decoder.settings_frame_count());
}

#[test]
fn malformed_accept_ch_frame() {
    // Correct, complete payload.
    let payload = hex_decode(concat!(
        "0017", // origin length
        "68747470733a2f2f7777772e",
        "6578616d706c652e636f6d", // origin "https://www.example.com"
        "0003",                   // value length
        "666f6f"                  // value "foo"
    ));

    for payload_length in 1..payload.len() {
        // First two bytes of length.
        let mut frame = hex_decode("0000");
        // Last byte of length.
        frame.push(u8::try_from(payload_length).expect("the payload is shorter than 256"));
        frame.extend(hex_decode(concat!(
            "89",       // type ACCEPT_CH
            "00",       // flags
            "00000000"  // stream ID
        )));
        // Incomplete, malformed payload.
        frame.extend_from_slice(&payload[..payload_length]);

        let mut decoder = AlpsDecoder::new();
        let error = decoder.decode(&frame);
        assert_eq!(Error::NoError, error);
    }
}
