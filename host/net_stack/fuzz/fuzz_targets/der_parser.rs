//! BoringSSL pki/'s DER layer (pki/parser.rs and pki/parse_values.rs) over server bytes: the input is walked
//! element by element, constructed elements recursively, and every element's contents go through each value
//! parser. A read consumes one whole element or nothing, and an accepted value satisfies its type's DER rules.

#![no_main]

use apiclient_net_stack::pki::parse_values::{
    is_valid_integer, parse_bit_string, parse_bmp_string, parse_bool, parse_bool_relaxed,
    parse_generalized_time, parse_ia5_string, parse_printable_string,
    parse_teletex_string_as_latin1, parse_uint8, parse_uint64, parse_universal_string,
    parse_utc_time, parse_visible_string,
};
use apiclient_net_stack::pki::parser::Parser;
use apiclient_net_stack::ssl::bytestring::CBS_ASN1_CONSTRUCTED;

use libfuzzer_sys::fuzz_target;

fn values(v: &[u8]) {
    if let Some(b) = parse_bool(v) {
        assert_eq!(parse_bool_relaxed(v), Some(b));
    }
    if let Some(n) = parse_uint64(v) {
        assert_eq!(is_valid_integer(v), Some(false));
        assert_eq!(parse_uint8(v).is_some(), n <= 0xff);
    }
    if let Some(b) = parse_bit_string(v) {
        assert_eq!(b.bytes().len() + 1, v.len());
        assert!(!b.asserts_bit(b.bytes().len() * 8));
    }
    for t in [parse_utc_time(v), parse_generalized_time(v)]
        .into_iter()
        .flatten()
    {
        assert!((1..=12).contains(&t.month) && t.day >= 1 && t.hours < 24 && t.seconds <= 60);
    }
    for s in [
        parse_ia5_string(v),
        parse_visible_string(v),
        parse_printable_string(v),
    ]
    .into_iter()
    .flatten()
    {
        assert_eq!(s.as_bytes(), v);
    }
    assert_eq!(parse_teletex_string_as_latin1(v).chars().count(), v.len());
    if let Some(s) = parse_bmp_string(v) {
        assert_eq!(s.chars().count() * 2, v.len());
    }
    if let Some(s) = parse_universal_string(v) {
        assert_eq!(s.chars().count() * 4, v.len());
    }
}

fn walk(input: &[u8], depth: usize) {
    let mut p = Parser::new(input);
    while p.has_more() {
        let before = p.remaining_bytes().len();
        let mut peek = p;
        let Some(tlv) = peek.read_raw_tlv() else {
            assert!(p.read_tag_and_value().is_none());
            assert_eq!(
                p.remaining_bytes().len(),
                before,
                "a refused read consumes nothing"
            );
            return;
        };
        let (tag, value) = p.read_tag_and_value().expect("a raw TLV is an element");
        assert_eq!(before - p.remaining_bytes().len(), tlv.len());
        assert!(tlv.ends_with(value));
        values(value);
        if tag & CBS_ASN1_CONSTRUCTED != 0 && depth < 64 {
            walk(value, depth + 1);
        }
    }
}

fuzz_target!(|input: &[u8]| walk(input, 0));
