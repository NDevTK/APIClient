//! quiche/http2/core/spdy_alt_svc_wire_format_test.cc at ac027f30, case for case; the private helpers are
//! reached through the wire format's cfg(test) peers. Negative controls check that a value one byte off a
//! valid one is refused and that a wrong expected serialization fails.

use super::spdy_alt_svc_wire_format::{
    AlternativeService, AlternativeServiceVector, SpdyAltSvcWireFormat as W,
};

/// Generates a header field value, possibly with multiply defined parameters and random case, and its
/// AlternativeService entry, as quiche's FuzzHeaderFieldValue does from the bits of `i`.
fn fuzz_header_field_value(
    i: i32,
    header_field_value: &mut Vec<u8>,
    expected_altsvc: &mut AlternativeService,
) {
    if !header_field_value.is_empty() {
        header_field_value.push(b',');
    }
    let is_ietf_format_quic = (i & 1 << 0) != 0;
    if i & 1 << 0 != 0 {
        expected_altsvc.protocol_id = b"hq".to_vec();
        header_field_value.extend_from_slice(b"hq=\"");
    } else {
        expected_altsvc.protocol_id = b"a=b%c".to_vec();
        header_field_value.extend_from_slice(b"a%3Db%25c=\"");
    }
    if i & 1 << 1 != 0 {
        expected_altsvc.host = b"foo\"bar\\baz".to_vec();
        header_field_value.extend_from_slice(b"foo\\\"bar\\\\baz");
    } else {
        expected_altsvc.host = b"".to_vec();
    }
    expected_altsvc.port = 42;
    header_field_value.extend_from_slice(b":42\"");
    if i & 1 << 2 != 0 {
        header_field_value.extend_from_slice(b" ");
    }
    if i & 3 << 3 != 0 {
        expected_altsvc.max_age_seconds = 1111;
        header_field_value.extend_from_slice(b";");
        if i & 1 << 3 != 0 {
            header_field_value.extend_from_slice(b" ");
        }
        header_field_value.extend_from_slice(b"mA=1111");
        if i & 2 << 3 != 0 {
            header_field_value.extend_from_slice(b" ");
        }
    }
    if i & 1 << 5 != 0 {
        header_field_value.extend_from_slice(b"; J=s");
    }
    if i & 1 << 6 != 0 {
        if is_ietf_format_quic {
            if i & 1 << 7 != 0 {
                expected_altsvc.version.push(0x923457e);
                header_field_value.extend_from_slice(b"; quic=923457E");
            } else {
                expected_altsvc.version.push(1);
                expected_altsvc.version.push(0xFFFFFFFF);
                header_field_value.extend_from_slice(b"; quic=1; quic=fFfFffFf");
            }
        } else if i & (i << 7) != 0 {
            // quiche's test writes `i & i << 7` here, which C++ parses as this.
            expected_altsvc.version.push(24);
            header_field_value.extend_from_slice(b"; v=\"24\"");
        } else {
            expected_altsvc.version.push(1);
            expected_altsvc.version.push(65535);
            header_field_value.extend_from_slice(b"; v=\"1,65535\"");
        }
    }
    if i & 1 << 8 != 0 {
        expected_altsvc.max_age_seconds = 999999999;
        header_field_value.extend_from_slice(b"; Ma=999999999");
    }
    if i & 1 << 9 != 0 {
        header_field_value.extend_from_slice(b";");
    }
    if i & 1 << 10 != 0 {
        header_field_value.extend_from_slice(b" ");
    }
    if i & 1 << 11 != 0 {
        header_field_value.extend_from_slice(b",");
    }
    if i & 1 << 12 != 0 {
        header_field_value.extend_from_slice(b" ");
    }
}

/// Generates an AlternativeService entry and its value in canonical form, what serialize_header_field_value
/// should output, as quiche's FuzzAlternativeService does from the bits of `i`.
fn fuzz_alternative_service(
    i: i32,
    altsvc: &mut AlternativeService,
    expected_header_field_value: &mut Vec<u8>,
) {
    if !expected_header_field_value.is_empty() {
        expected_header_field_value.push(b',');
    }
    altsvc.protocol_id = b"a=b%c".to_vec();
    altsvc.port = 42;
    expected_header_field_value.extend_from_slice(b"a%3Db%25c=\"");
    if i & 1 << 0 != 0 {
        altsvc.host = b"foo\"bar\\baz".to_vec();
        expected_header_field_value.extend_from_slice(b"foo\\\"bar\\\\baz");
    }
    expected_header_field_value.extend_from_slice(b":42\"");
    if i & 1 << 1 != 0 {
        altsvc.max_age_seconds = 1111;
        expected_header_field_value.extend_from_slice(b"; ma=1111");
    }
    if i & 1 << 2 != 0 {
        altsvc.version.push(24);
        altsvc.version.push(25);
        expected_header_field_value.extend_from_slice(b"; v=\"24,25\"");
    }
}

/// Every field of `expected` and `actual` agrees, entry by entry, as the C++ cases compare them.
fn expect_entries_eq(expected: &[AlternativeService], actual: &[AlternativeService]) {
    assert_eq!(expected.len(), actual.len());
    for (e, a) in expected.iter().zip(actual) {
        assert_eq!(e.protocol_id, a.protocol_id);
        assert_eq!(e.host, a.host);
        assert_eq!(e.port, a.port);
        assert_eq!(e.max_age_seconds, a.max_age_seconds);
        assert_eq!(e.version, a.version);
    }
}

// Tests of the public API.

#[test]
fn default_values() {
    let altsvc = AlternativeService::default();
    assert_eq!(b"".as_slice(), altsvc.protocol_id);
    assert_eq!(b"".as_slice(), altsvc.host);
    assert_eq!(0, altsvc.port);
    assert_eq!(86400, altsvc.max_age_seconds);
    assert!(altsvc.version.is_empty());
}

#[test]
fn parse_invalid_empty_header_field_value() {
    assert!(W::parse_header_field_value(b"").is_none());
}

#[test]
fn parse_header_field_value_clear() {
    let altsvc_vector = W::parse_header_field_value(b"clear").unwrap();
    assert_eq!(0, altsvc_vector.len());
}

/// ParseHeaderFieldValue with optional whitespace, ignored parameters, duplicate parameters, trailing space, a
/// trailing alternative service separator and the rest, one alternative service at a time.
#[test]
fn parse_header_field_value() {
    for i in 0..1 << 13 {
        let mut header_field_value = Vec::new();
        let mut expected_altsvc = AlternativeService::default();
        fuzz_header_field_value(i, &mut header_field_value, &mut expected_altsvc);
        let altsvc_vector = W::parse_header_field_value(&header_field_value).unwrap();
        assert_eq!(1, altsvc_vector.len());
        expect_entries_eq(&[expected_altsvc.clone()], &altsvc_vector);

        // Round trip starting with altsvc_vector.
        let reserialized_header_field_value = W::serialize_header_field_value(&altsvc_vector);
        let roundtrip_altsvc_vector =
            W::parse_header_field_value(&reserialized_header_field_value).unwrap();
        assert_eq!(1, roundtrip_altsvc_vector.len());
        expect_entries_eq(&[expected_altsvc], &roundtrip_altsvc_vector);
    }
}

/// As parse_header_field_value, with possibly several alternative services at a time.
#[test]
fn parse_header_field_value_multiple() {
    let mut i = 0;
    while i < 1 << 13 {
        let mut header_field_value = Vec::new();
        let mut expected_altsvc_vector = AlternativeServiceVector::new();
        // This generates almost two hundred values with two to seven alternative services each, and thousands
        // with a single one.
        loop {
            let mut expected_altsvc = AlternativeService::default();
            fuzz_header_field_value(i, &mut header_field_value, &mut expected_altsvc);
            expected_altsvc_vector.push(expected_altsvc);
            i += 1;
            if i % 6 >= i % 7 {
                break;
            }
        }
        let altsvc_vector = W::parse_header_field_value(&header_field_value).unwrap();
        expect_entries_eq(&expected_altsvc_vector, &altsvc_vector);

        // Round trip starting with altsvc_vector.
        let reserialized_header_field_value = W::serialize_header_field_value(&altsvc_vector);
        let roundtrip_altsvc_vector =
            W::parse_header_field_value(&reserialized_header_field_value).unwrap();
        expect_entries_eq(&expected_altsvc_vector, &roundtrip_altsvc_vector);
    }
}

#[test]
fn serialize_empty_header_field_value() {
    let altsvc_vector = AlternativeServiceVector::new();
    assert_eq!(
        b"clear".as_slice(),
        W::serialize_header_field_value(&altsvc_vector)
    );
}

/// ParseHeaderFieldValue and SerializeHeaderFieldValue on one pair of value and entry, with and without a host
/// and each parameter, one alternative service at a time.
#[test]
fn round_trip() {
    for i in 0..1 << 3 {
        let mut altsvc = AlternativeService::default();
        let mut expected_header_field_value = Vec::new();
        fuzz_alternative_service(i, &mut altsvc, &mut expected_header_field_value);

        let parsed_altsvc_vector =
            W::parse_header_field_value(&expected_header_field_value).unwrap();
        assert_eq!(1, parsed_altsvc_vector.len());
        expect_entries_eq(&[altsvc.clone()], &parsed_altsvc_vector);

        let altsvc_vector = vec![altsvc];
        assert_eq!(
            expected_header_field_value,
            W::serialize_header_field_value(&altsvc_vector)
        );
    }
}

/// As round_trip, with several alternative services at a time.
#[test]
fn round_trip_multiple() {
    let mut altsvc_vector = AlternativeServiceVector::new();
    let mut expected_header_field_value = Vec::new();
    for i in 0..1 << 3 {
        let mut altsvc = AlternativeService::default();
        fuzz_alternative_service(i, &mut altsvc, &mut expected_header_field_value);
        altsvc_vector.push(altsvc);
    }

    let parsed_altsvc_vector = W::parse_header_field_value(&expected_header_field_value).unwrap();
    expect_entries_eq(&altsvc_vector, &parsed_altsvc_vector);

    assert_eq!(
        expected_header_field_value,
        W::serialize_header_field_value(&altsvc_vector)
    );
}

/// Malformed values are refused: invalid percent encoding, an unmatched quotation mark, an empty port,
/// non-numeric characters in numeric fields.
#[test]
fn parse_header_field_value_invalid() {
    let invalid_field_value_array: [&[u8]; 24] = [
        b"a%",
        b"a%x",
        b"a%b",
        b"a%9z",
        b"a=",
        b"a=\"",
        b"a=\"b\"",
        b"a=\":\"",
        b"a=\"c:\"",
        b"a=\"c:foo\"",
        b"a=\"c:42foo\"",
        b"a=\"b:42\"bar",
        b"a=\"b:42\" ; m",
        b"a=\"b:42\" ; min-age",
        b"a=\"b:42\" ; ma",
        b"a=\"b:42\" ; ma=",
        b"a=\"b:42\" ; v=\"..\"",
        b"a=\"b:42\" ; ma=ma",
        b"a=\"b:42\" ; ma=123bar",
        b"a=\"b:42\" ; v=24",
        b"a=\"b:42\" ; v=24,25",
        b"a=\"b:42\" ; v=\"-3\"",
        b"a=\"b:42\" ; v=\"1.2\"",
        b"a=\"b:42\" ; v=\"24,\"",
    ];
    for invalid_field_value in invalid_field_value_array {
        assert!(
            W::parse_header_field_value(invalid_field_value).is_none(),
            "{:?}",
            String::from_utf8_lossy(invalid_field_value)
        );
    }
}

/// A value cut before its closing quotation mark is refused without reading past the end of the input.
#[test]
fn parse_truncated_header_field_value() {
    let field_value_array: [&[u8]; 3] = [
        b"a=\":137\"",
        b"a=\"foo:137\"",
        b"a%25=\"foo\\\"bar\\\\baz:137\"",
    ];
    for field_value in field_value_array {
        for len in 1..field_value.len() {
            assert!(
                W::parse_header_field_value(&field_value[..len]).is_none(),
                "{len}"
            );
        }
    }
}

// Tests of the private helpers.

#[test]
fn skip_white_space() {
    let input = b"a \tb  ";
    let mut c = 0;
    W::peer_skip_white_space(input, &mut c, input.len());
    assert_eq!(0, c);
    c += 1;
    W::peer_skip_white_space(input, &mut c, input.len());
    assert_eq!(3, c);
    c += 1;
    W::peer_skip_white_space(input, &mut c, input.len());
    assert_eq!(input.len(), c);
}

#[test]
fn percent_decode_valid() {
    assert_eq!(Some(b"".to_vec()), W::peer_percent_decode(b""));
    assert_eq!(Some(b"foo".to_vec()), W::peer_percent_decode(b"foo"));
    assert_eq!(Some(b",a\\b".to_vec()), W::peer_percent_decode(b"%2ca%5Cb"));
}

#[test]
fn percent_decode_invalid() {
    let invalid_input_array: [&[u8]; 5] = [b"a%", b"a%x", b"a%b", b"%J22", b"%9z"];
    for invalid_input in invalid_input_array {
        assert!(
            W::peer_percent_decode(invalid_input).is_none(),
            "{:?}",
            String::from_utf8_lossy(invalid_input)
        );
    }
}

#[test]
fn parse_alt_authority_valid() {
    let (host, port) = W::peer_parse_alt_authority(b":42").unwrap();
    assert!(host.is_empty());
    assert_eq!(42, port);

    let (host, port) = W::peer_parse_alt_authority(b"foo:137").unwrap();
    assert_eq!(b"foo".as_slice(), host);
    assert_eq!(137, port);

    let (host, port) = W::peer_parse_alt_authority(b"[2003:8:0:16::509d:9615]:443").unwrap();
    assert_eq!(b"[2003:8:0:16::509d:9615]".as_slice(), host);
    assert_eq!(443, port);
}

/// An empty string, no port, a zero port, and non-digits after the port are refused.
#[test]
fn parse_alt_authority_invalid() {
    let invalid_input_array: [&[u8]; 16] = [
        b"",
        b":",
        b"foo:",
        b":bar",
        b":0",
        b"foo:0",
        b":12bar",
        b"foo:23bar",
        b" ",
        b":12 ",
        b"foo:12 ",
        b"[2003:8:0:16::509d:9615]",
        b"[2003:8:0:16::509d:9615]:",
        b"[2003:8:0:16::509d:9615]foo:443",
        b"[2003:8:0:16::509d:9615:443",
        b"2003:8:0:16::509d:9615]:443",
    ];
    for invalid_input in invalid_input_array {
        assert!(
            W::peer_parse_alt_authority(invalid_input).is_none(),
            "{:?}",
            String::from_utf8_lossy(invalid_input)
        );
    }
}

#[test]
fn parse_integer_valid() {
    assert_eq!(Some(3), W::peer_parse_positive_integer16(b"3"));
    assert_eq!(Some(1337), W::peer_parse_positive_integer16(b"1337"));
}

/// Empty, zero, non-numeric and trailing non-numeric input is refused.
#[test]
fn parse_integer_invalid() {
    let invalid_input_array: [&[u8]; 7] = [b"", b" ", b"a", b"0", b"00", b"1 ", b"12b"];
    for invalid_input in invalid_input_array {
        assert!(
            W::peer_parse_positive_integer16(invalid_input).is_none(),
            "{:?}",
            String::from_utf8_lossy(invalid_input)
        );
    }
}

#[test]
fn parse_integer_overflow() {
    // The largest u16.
    assert_eq!(Some(65535), W::peer_parse_positive_integer16(b"65535"));
    // One past it overflows.
    assert_eq!(None, W::peer_parse_positive_integer16(b"65536"));
    // Unchecked, 65536 would wrap to 0, which is refused anyway; 65537 would wrap to 1.
    assert_eq!(None, W::peer_parse_positive_integer16(b"65537"));

    // The largest u32.
    assert_eq!(
        Some(4294967295),
        W::peer_parse_positive_integer32(b"4294967295")
    );
    assert_eq!(None, W::peer_parse_positive_integer32(b"4294967296"));
    assert_eq!(None, W::peer_parse_positive_integer32(b"4294967297"));
}

/// An entry with an IP literal host (https://crbug.com/664173).
#[test]
fn parse_ip_literal() {
    let input = b"quic=\"[2003:8:0:16::509d:9615]:443\"; v=\"36,35\"; ma=60";
    let altsvc_vector = W::parse_header_field_value(input).unwrap();
    assert_eq!(1, altsvc_vector.len());
    assert_eq!(b"quic".as_slice(), altsvc_vector[0].protocol_id);
    assert_eq!(
        b"[2003:8:0:16::509d:9615]".as_slice(),
        altsvc_vector[0].host
    );
    assert_eq!(443, altsvc_vector[0].port);
    assert_eq!(60, altsvc_vector[0].max_age_seconds);
    assert_eq!(vec![36, 35], altsvc_vector[0].version);
}

#[test]
fn hex_digit_to_int() {
    for (digit, value) in b"0123456789".iter().zip(0..) {
        assert_eq!(value, W::peer_hex_digit_to_int(*digit));
    }
    for (digit, value) in b"abcdef".iter().zip(10..) {
        assert_eq!(value, W::peer_hex_digit_to_int(*digit));
    }
    for (digit, value) in b"ABCDEF".iter().zip(10..) {
        assert_eq!(value, W::peer_hex_digit_to_int(*digit));
    }
}

#[test]
fn hex_decode_to_uint32() {
    assert_eq!(Some(0), W::peer_hex_decode_to_uint32(b"0"));
    assert_eq!(Some(0), W::peer_hex_decode_to_uint32(b"00"));
    assert_eq!(Some(0), W::peer_hex_decode_to_uint32(b"0000000"));
    assert_eq!(Some(0), W::peer_hex_decode_to_uint32(b"00000000"));
    assert_eq!(Some(1), W::peer_hex_decode_to_uint32(b"1"));
    assert_eq!(Some(0xFFFFFFF), W::peer_hex_decode_to_uint32(b"ffffFFF"));
    assert_eq!(Some(0xFFFFFFFF), W::peer_hex_decode_to_uint32(b"fFfFffFf"));
    assert_eq!(Some(0x1AEF), W::peer_hex_decode_to_uint32(b"01AEF"));
    assert_eq!(Some(0xABCDE), W::peer_hex_decode_to_uint32(b"abcde"));
    assert_eq!(Some(0x1234ABCD), W::peer_hex_decode_to_uint32(b"1234abcd"));

    assert_eq!(None, W::peer_hex_decode_to_uint32(b""));
    assert_eq!(None, W::peer_hex_decode_to_uint32(b"111111111"));
    assert_eq!(None, W::peer_hex_decode_to_uint32(b"1111111111"));
    assert_eq!(None, W::peer_hex_decode_to_uint32(b"0x1111"));
}

// Negative controls.

/// Each value here is one byte off a value the parser accepts, and is refused: the controls show that
/// parse_header_field_value_invalid's refusals come from the byte that differs.
#[test]
fn negative_control_one_byte_off() {
    let pairs: [(&[u8], &[u8]); 6] = [
        (b"a=\"b:42\"", b"a=\"b:4x\""),
        (b"a=\"b:42\"; ma=5", b"a=\"b:42\"; ma=0"),
        (b"a=\"b:42\"; v=\"24,25\"", b"a=\"b:42\"; v=\"24,,5\""),
        (b"hq=\":443\"; quic=1", b"hq=\":443\"; quic=01"),
        (b"a%25=\":1\"", b"a%2=\":1\""),
        (b"a=\"[::1]:1\"", b"a=\"[::1:1\""),
    ];
    for (valid, invalid) in pairs {
        assert!(
            W::parse_header_field_value(valid).is_some(),
            "{:?}",
            String::from_utf8_lossy(valid)
        );
        assert!(
            W::parse_header_field_value(invalid).is_none(),
            "{:?}",
            String::from_utf8_lossy(invalid)
        );
    }
}

/// A wrong expected serialization fails the comparison round_trip makes: lowercase percent-encoding, which RFC
/// 7838 §3 forbids, and an "ma" written for the default max age.
#[test]
fn negative_control_wrong_serialization() {
    let altsvc = AlternativeService::new(b"a=b%c", b"", 42, 86400, vec![]);
    let serialized = W::serialize_header_field_value(&[altsvc]);
    assert_eq!(b"a%3Db%25c=\":42\"".as_slice(), serialized);
    assert_ne!(b"a%3db%25c=\":42\"".as_slice(), serialized);
    assert_ne!(b"a%3Db%25c=\":42\"; ma=86400".as_slice(), serialized);
}
