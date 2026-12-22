//! net/dns/opt_record_rdata_unittest.cc at 159.0.8154.112, case for case. The two cases that build a
//! DnsRecordParser they never read leave it out. Options compare as Opt::operator== does, by code and data.

use super::opt_record_rdata::{
    EdeInfoCode, EdeOpt, FilteringDetails, Opt, OptRecordRdata, PaddingOpt, UnknownOpt,
};
use super::public::dns_protocol;
use crate::base::features::ScopedUseStructuredDnsErrors;
use crate::base::string_util::is_string_utf8;

fn unknown(code: u16, data: &[u8]) -> Box<dyn Opt> {
    UnknownOpt::create_for_testing(code, data)
}

#[test]
fn parse_opt_record() {
    let rdata = [
        0x00, 0x01, 0x00, 0x02, 0xDE, 0xAD, // First OPT
        0x00, 0xFF, 0x00, 0x04, 0xDE, 0xAD, 0xBE, 0xEF, // Second OPT
    ];
    let rdata_obj = OptRecordRdata::create(&rdata).expect("parses");
    assert_eq!(rdata_obj.opt_count(), 2);
    assert!(rdata_obj.contains_opt_code(1));
    assert!(!rdata_obj.contains_opt_code(30));
    assert!(*rdata_obj.get_opts()[0] == *unknown(1, &[0xde, 0xad]));
    assert!(*rdata_obj.get_opts()[1] == *unknown(255, &[0xde, 0xad, 0xbe, 0xef]));
}

#[test]
fn parse_opt_record_with_shorter_size_than_data() {
    // OPT data size 2 where the data is 4.
    let rdata = [0x00, 0xFF, 0x00, 0x02, 0xDE, 0xAD, 0xBE, 0xEF];
    assert!(OptRecordRdata::create(&rdata).is_none());
}

#[test]
fn parse_opt_record_with_longer_size_than_data() {
    let rdata = [0x00, 0xFF, 0x00, 0x04, 0xDE, 0xAD];
    assert!(OptRecordRdata::create(&rdata).is_none());
}

#[test]
fn create_ede_opt() {
    let opt0 = EdeOpt::new(22, "Don Quixote".to_owned());
    let expected_data = b"\x00\x16Don Quixote";
    let expected_data1 = b"\x00\x08Manhattan";
    assert_eq!(opt0.data(), expected_data);
    assert_eq!(opt0.info_code(), 22);
    assert_eq!(opt0.extra_text(), "Don Quixote");

    let opt1 = EdeOpt::create(expected_data1).expect("parses");
    assert_eq!(opt1.data(), expected_data1);
    assert_eq!(opt1.info_code(), 8);
    assert_eq!(opt1.extra_text(), "Manhattan");
}

#[test]
fn test_ede_info_code() {
    let ede_opt0 = EdeOpt::new(0, "bullettrain".to_owned());
    let ede_opt1 = EdeOpt::new(27, "ferrari".to_owned());
    let ede_opt2 = EdeOpt::new(28, "sukrit ganesh".to_owned());
    assert_eq!(ede_opt0.get_enum_from_info_code(), EdeInfoCode::OtherError);
    assert_eq!(
        ede_opt1.get_enum_from_info_code(),
        EdeInfoCode::UnsupportedNsec3IterationsValue
    );
    assert_eq!(
        ede_opt2.get_enum_from_info_code(),
        EdeInfoCode::UnrecognizedErrorCode
    );
    assert_eq!(EdeOpt::enum_from_info_code(15), EdeInfoCode::Blocked);
}

#[test]
fn parse_ede_opt_records() {
    let rdata = [
        0x00, 0x06, 0x00, 0x04, 0xB0, 0xBA, 0xFE, 0x77, // non-EDE
        0x00, 0x0F, 0x00, 0x05, 0x00, 0x0D, b'M', b'T', b'A', // EDE 13, "MTA"
        0x00, 0x0F, 0x00, 0x06, 0x00, 0x10, b'M', b'B', b'T', b'A', // EDE 16, "MBTA"
    ];
    let rdata_obj = OptRecordRdata::create(&rdata).expect("parses");
    assert_eq!(rdata_obj.opt_count(), 3);
    assert_eq!(rdata_obj.get_opts().len(), 3);
    assert!(*rdata_obj.get_opts()[0] == *unknown(6, &[0xb0, 0xba, 0xfe, 0x77]));

    let ede_opt0 = EdeOpt::new(13, "MTA".to_owned());
    let ede_opt1 = EdeOpt::new(16, "MBTA".to_owned());
    let ede = rdata_obj.get_ede_opts();
    assert_eq!(ede.len(), 2);
    assert!(ede[0] as &dyn Opt == &ede_opt0 as &dyn Opt);
    assert!(ede[1] as &dyn Opt == &ede_opt1 as &dyn Opt);
    assert_eq!(ede[0].data(), ede_opt0.data());
    assert_eq!(ede[1].data(), ede_opt1.data());
    assert_eq!(ede[0].extra_text(), "MTA");
    assert_eq!(ede[1].extra_text(), "MBTA");
    assert_eq!(ede[0].info_code(), ede_opt0.info_code());
    assert_eq!(ede[1].info_code(), ede_opt1.info_code());
}

#[test]
fn serialize_ede_request() {
    // The rdata that says Structured DNS Errors are read: EDE, two octets, Other Error, no extra text.
    let rdata = [0x00, 0x0F, 0x00, 0x02, 0x00, 0x00];
    let request_rdata = EdeOpt::create_structured_errors_request();
    assert_eq!(
        request_rdata.get_code(),
        dns_protocol::EDNS_EXTENDED_DNS_ERROR
    );
    assert_eq!(
        request_rdata.get_enum_from_info_code(),
        EdeInfoCode::OtherError
    );
    assert!(request_rdata.extra_text().is_empty());
    let mut opt_rdata = OptRecordRdata::new();
    opt_rdata.add_opt(Box::new(request_rdata));
    assert_eq!(opt_rdata.buf(), rdata);

    // Create parses what it serialized.
    let parsed_rdata = OptRecordRdata::create(opt_rdata.buf()).expect("parses");
    assert_eq!(parsed_rdata.opt_count(), 1);
    let parsed_ede_opts = parsed_rdata.get_ede_opts();
    assert_eq!(parsed_ede_opts.len(), 1);
    assert_eq!(
        parsed_ede_opts[0].get_enum_from_info_code(),
        EdeInfoCode::OtherError
    );
    assert_eq!(parsed_ede_opts[0].extra_text(), "");
}

/// FilteringDetailsParsingTest's rdata: one EDE option, info code 15 (Blocked), with `json` as its extra text.
fn blocked_with_extra_text(json: &str) -> Vec<u8> {
    let mut rdata = vec![
        0x00,
        0x0F,
        0x00,
        u8::try_from(2 + json.len()).expect("under 256"),
        0x00,
        0x0F,
    ];
    rdata.extend_from_slice(json.as_bytes());
    rdata
}

/// The filtering details of the one EDE option `json`'s rdata holds, read under kUseStructuredDnsErrors.
fn filtering_details(json: &str) -> Vec<FilteringDetails> {
    let _features = ScopedUseStructuredDnsErrors::new(true);
    let rdata_obj = OptRecordRdata::create(&blocked_with_extra_text(json)).expect("parses");
    let ede_opts = rdata_obj.get_ede_opts();
    assert_eq!(ede_opts.len(), 1);
    ede_opts[0].filtering_details().to_vec()
}

#[test]
fn filtering_details_parse_filtering_details_opt_records() {
    let incidents = filtering_details(concat!(
        r#"{"fdbs":[{"db":"example","id":"abc123"},"#,
        r#"{"db":"second-example","id":"456","r":"ignored"}],"#,
        r#""j":"should be ignored","c":["mailto:ignored@example.com"]}"#
    ));
    assert_eq!(incidents.len(), 2);
    assert_eq!(incidents[0].database_operator_id, "example");
    assert_eq!(incidents[0].incident_id, "abc123");
    assert_eq!(incidents[1].database_operator_id, "second-example");
    assert_eq!(incidents[1].incident_id, "456");
}

#[test]
fn filtering_details_missing_ro_rejected() {
    assert!(filtering_details(r#"{"fdbs":[{"db":"only-db"}]}"#).is_empty());
}

#[test]
fn filtering_details_utf8_emoji_accepted() {
    assert!(!filtering_details(r#"{"fdbs":[{"db":"💡","id":"123"}]}"#).is_empty());
}

#[test]
fn filtering_details_surrogate_pair_accepted() {
    assert!(!filtering_details(r#"{"fdbs":[{"db":"\uD83D\uDCA9","id":"pile"}]}"#).is_empty());
}

#[test]
fn filtering_details_unpaired_high_surrogate_rejected() {
    assert!(filtering_details(r#"{"fdbs":[{"db":"\uD800","id":"x"}]}"#).is_empty());
}

#[test]
fn filtering_details_unpaired_low_surrogate_rejected() {
    // The JSON is malformed as well, as in Chrome's test.
    assert!(filtering_details(r#""fdbs"[{"db":"\uDEAD","id":"x"}]}"#).is_empty());
}

#[test]
fn filtering_details_swapped_surrogate_rejected() {
    assert!(filtering_details(r#"{"fdbs":[{"db":"\uDEAD\uD800","id":"x"}]}"#).is_empty());
}

#[test]
fn filtering_details_non_string_inc_rejected() {
    assert!(filtering_details(r#"{"fdbs":[{"db":"db","id":false}]}"#).is_empty());
}

#[test]
fn filtering_details_key_order_variant_accepted() {
    assert!(!filtering_details(r#"{"fdbs":[{"id":"incident","db":"database"}]}"#).is_empty());
}

#[test]
fn filtering_details_unicode_non_character_fdd0_rejected() {
    assert!(filtering_details(r#"{"fdbs":[{"db":"\uFDD0","id":"ok"}]}"#).is_empty());
}

#[test]
fn filtering_details_unicode_non_character_fffe_rejected() {
    assert!(filtering_details(r#"{"fdbs":[{"db":"\uFFFE","id":"ok"}]}"#).is_empty());
}

/// With kUseStructuredDnsErrors disabled the details are not read.
#[test]
fn filtering_details_feature_disabled() {
    let _features = ScopedUseStructuredDnsErrors::new(false);
    let rdata = blocked_with_extra_text(r#"{"fdbs":[{"db":"exampleResolver","id":"abc123"}]}"#);
    let rdata_obj = OptRecordRdata::create(&rdata).expect("parses");
    let ede_opts = rdata_obj.get_ede_opts();
    assert_eq!(ede_opts.len(), 1);
    assert!(ede_opts[0].filtering_details().is_empty());
}

#[test]
fn opt_equality() {
    // The two share two options and differ in the third's extra text, BIOS and BIOO.
    let data = [0xb0, 0xba, 0xfe, 0x77];
    let mut rdata_obj0 = OptRecordRdata::new();
    rdata_obj0.add_opt(unknown(6, &data));
    rdata_obj0.add_opt(Box::new(EdeOpt::new(13, "USA".to_owned())));
    rdata_obj0.add_opt(Box::new(EdeOpt::new(16, "BIOS".to_owned())));
    assert_eq!(rdata_obj0.opt_count(), 3);

    let mut rdata_obj1 = OptRecordRdata::new();
    rdata_obj1.add_opt(unknown(6, &data));
    rdata_obj1.add_opt(Box::new(EdeOpt::new(13, "USA".to_owned())));
    rdata_obj1.add_opt(Box::new(EdeOpt::new(16, "BIOO".to_owned())));
    assert_eq!(rdata_obj1.opt_count(), 3);

    let opts0 = rdata_obj0.get_opts();
    let opts1 = rdata_obj1.get_opts();
    let ede_opts0: Vec<&dyn Opt> = rdata_obj0
        .get_ede_opts()
        .into_iter()
        .map(|o| o as &dyn Opt)
        .collect();
    let ede_opts1: Vec<&dyn Opt> = rdata_obj1
        .get_ede_opts()
        .into_iter()
        .map(|o| o as &dyn Opt)
        .collect();
    assert_eq!(opts0.len(), 3);
    assert_eq!(opts1.len(), 3);
    assert_eq!(ede_opts0.len(), 2);
    assert_eq!(ede_opts1.len(), 2);

    // Opt equality.
    assert!(*opts0[0] == *opts1[0]);
    assert!(*opts0[1] == *opts1[1]);
    assert!(*opts0[0] != *opts1[1]);
    // EdeOpt equality.
    assert!(*ede_opts0[0] == *ede_opts1[0]);
    assert!(*ede_opts0[1] != *ede_opts1[1]);
    // EdeOpt against Opt, and Opt against EdeOpt: equal where the raw data are.
    assert!(*ede_opts0[0] == *opts1[1]);
    assert!(*ede_opts0[1] != *opts1[2]);
    assert!(*opts1[1] == *ede_opts0[0]);
    assert!(*opts1[2] != *ede_opts0[1]);
}

/// An EDE option's data shorter than an info code.
#[test]
fn ede_record_too_small() {
    let rdata = [0x00, 0x0F, 0x00, 0x01, 0x00];
    assert!(OptRecordRdata::create(&rdata).is_none());
}

#[test]
fn ede_record_no_extra_text() {
    let rdata = [0x00, 0x0F, 0x00, 0x02, 0x00, 0x05];
    let rdata_obj = OptRecordRdata::create(&rdata).expect("parses");
    let ede = rdata_obj.get_ede_opts();
    assert_eq!(ede.len(), 1);
    assert_eq!(ede[0].data(), [0x00, 0x05]);
    assert_eq!(ede[0].info_code(), 5);
    assert_eq!(ede[0].extra_text(), "");
}

#[test]
fn ede_record_extra_text_non_utf8() {
    let rdata = [0x00, 0x0F, 0x00, 0x06, 0x00, 0x05, 0xB1, 0x05, 0xF0, 0x0D];
    assert!(!is_string_utf8(b"\xb1\x05\xf0\x0d"));
    assert!(OptRecordRdata::create(&rdata).is_none());
}

#[test]
fn ede_record_unknown_info_code() {
    let rdata = [
        0x00, 0x0F, 0x00, 0x08, 0x00, 0x44, b'B', b'O', b'S', b'T', b'O', b'N',
    ];
    let rdata_obj = OptRecordRdata::create(&rdata).expect("parses");
    let ede = rdata_obj.get_ede_opts();
    assert_eq!(ede.len(), 1);
    assert_eq!(ede[0].data(), b"\x00\x44BOSTON");
    assert_eq!(ede[0].info_code(), 68);
    assert_eq!(ede[0].extra_text(), "BOSTON");
    assert_eq!(
        ede[0].get_enum_from_info_code(),
        EdeInfoCode::UnrecognizedErrorCode
    );
}

#[test]
fn create_padding_opt() {
    let opt0 = PaddingOpt::with_len(12);
    assert_eq!(opt0.data(), [0u8; 12]);
    assert_eq!(opt0.data().len(), 12);
    let opt1 = PaddingOpt::new(b"MASSACHUSETTS");
    assert_eq!(opt1.data(), b"MASSACHUSETTS");
    assert_eq!(opt1.data().len(), 13);
}

#[test]
fn parse_padding_opt() {
    let padding = [0xb0, 0x03, 0x0f, 0xb0, 0xba, 0xfe, 0x77];
    let mut rdata = vec![0x00, 0x0C, 0x00, 7];
    rdata.extend_from_slice(&padding);
    let rdata_obj = OptRecordRdata::create(&rdata).expect("parses");
    assert_eq!(rdata_obj.opt_count(), 1);
    assert_eq!(rdata_obj.get_opts().len(), 1);
    assert_eq!(rdata_obj.get_padding_opts().len(), 1);
    let opt0 = PaddingOpt::new(&padding);
    assert!(rdata_obj.get_opts()[0] == &opt0 as &dyn Opt);
    assert!(rdata_obj.get_padding_opts()[0] as &dyn Opt == &opt0 as &dyn Opt);
    assert_eq!(opt0.data().len(), 7);
}

#[test]
fn add_opt_to_opt_record() {
    let expected_rdata = [0x00, 0xFF, 0x00, 0x04, 0xDE, 0xAD, 0xBE, 0xEF];
    let mut rdata = OptRecordRdata::new();
    rdata.add_opt(unknown(255, &[0xde, 0xad, 0xbe, 0xef]));
    assert_eq!(rdata.buf(), expected_rdata);
}

/// Equality is by the wire form, so it depends on the options' order.
#[test]
fn equality_is_opt_order_sensitive() {
    let data0 = [0xb0, 0xba, 0xfe, 0x77];
    let data1 = [0xb1, 0x05, 0xf0, 0x0d];
    let mut rdata_obj0 = OptRecordRdata::new();
    rdata_obj0.add_opt(unknown(1, &data0));
    rdata_obj0.add_opt(unknown(2, &data1));
    assert_eq!(rdata_obj0.opt_count(), 2);

    let mut rdata_obj1 = OptRecordRdata::new();
    rdata_obj1.add_opt(unknown(1, &data0));
    rdata_obj1.add_opt(unknown(2, &data1));
    assert_eq!(rdata_obj1.opt_count(), 2);
    assert_eq!(rdata_obj0, rdata_obj1);

    let mut rdata_obj2 = OptRecordRdata::new();
    rdata_obj2.add_opt(unknown(2, &data1));
    rdata_obj2.add_opt(unknown(1, &data0));
    assert_eq!(rdata_obj2.opt_count(), 2);
    assert!(!super::record_rdata::RecordRdata::is_equal(
        &rdata_obj0,
        &rdata_obj2
    ));

    let mut rdata_obj3 = OptRecordRdata::new();
    rdata_obj3.add_opt(unknown(1, &data0));
    assert_eq!(rdata_obj3.opt_count(), 1);
    assert!(!super::record_rdata::RecordRdata::is_equal(
        &rdata_obj0,
        &rdata_obj3
    ));
    rdata_obj3.add_opt(unknown(2, &data1));
    assert!(super::record_rdata::RecordRdata::is_equal(
        &rdata_obj0,
        &rdata_obj3
    ));

    assert!(rdata_obj0 == rdata_obj1);
    assert_eq!(rdata_obj0, rdata_obj1);
    assert_ne!(rdata_obj0, rdata_obj2);
}

/// GetOpts orders by code, then by insertion.
#[test]
fn test_get_opts_order() {
    let mut rdata_obj0 = OptRecordRdata::new();
    rdata_obj0.add_opt(unknown(10, &[0x33, 0x33]));
    rdata_obj0.add_opt(unknown(5, &[0x11, 0x11]));
    rdata_obj0.add_opt(unknown(5, &[0x22, 0x22]));
    assert_eq!(rdata_obj0.opt_count(), 3);
    let opts = rdata_obj0.get_opts();
    assert_eq!(opts[0].data(), [0x11, 0x11]);
    assert_eq!(opts[1].data(), [0x22, 0x22]);
    assert_eq!(opts[2].data(), [0x33, 0x33]);
}
