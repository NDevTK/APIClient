//! net/dns/https_record_rdata_unittest.cc at 159.0.8154.112, case for case.

use std::collections::BTreeSet;

use super::https_record_rdata::{
    AliasFormHttpsRecordRdata, HttpsRecordRdata, ServiceFormHttpsRecordRdata,
};
use super::record_rdata::RecordRdata;
use crate::base::ip_address::IpAddress;

/// chromium.org in wire form.
const CHROMIUM_ORG: &[u8] = b"\x08chromium\x03org\x00";

fn rdata(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

fn alias(name: &[u8]) -> HttpsRecordRdata {
    HttpsRecordRdata::Alias(AliasFormHttpsRecordRdata::new(name.to_vec()))
}

#[test]
fn parses_alias() {
    let data = rdata(&[b"\x00\x00", CHROMIUM_ORG]);
    let rdata = HttpsRecordRdata::parse(&data).expect("parses");
    assert!(rdata.is_equal(&alias(b"chromium.org")));
    assert!(rdata.is_alias());
    assert_eq!(rdata.as_alias_form().alias_name(), b"chromium.org");
}

#[test]
fn parse_alias_with_empty_name() {
    let rdata = HttpsRecordRdata::parse(b"\x00\x00\x00").expect("parses");
    assert!(rdata.is_equal(&alias(b"")));
    assert!(rdata.is_alias());
    assert!(rdata.as_alias_form().alias_name().is_empty());
}

#[test]
fn ignore_alias_params() {
    // An alias with no-default-alpn.
    let data = rdata(&[b"\x00\x00", CHROMIUM_ORG, b"\x00\x02\x00\x00"]);
    let rdata = HttpsRecordRdata::parse(&data).expect("parses");
    assert!(rdata.is_equal(&alias(b"chromium.org")));
    assert!(rdata.is_alias());
    assert_eq!(rdata.as_alias_form().alias_name(), b"chromium.org");
}

/// mandatory=alpn,no-default-alpn,port,ipv4hint,echconfig,ipv6hint.
const MANDATORY: &[u8] = b"\x00\x00\x00\x0c\x00\x01\x00\x02\x00\x03\x00\x04\x00\x05\x00\x06";
/// alpn=foo,bar.
const ALPN: &[u8] = b"\x00\x01\x00\x08\x03foo\x03bar";
/// Unknown key7=foo.
const KEY7: &[u8] = b"\x00\x07\x00\x03foo";
/// tls-trust-anchors=32473.1,32473.2.1,32473.2.2.
const TRUST_ANCHORS: &[u8] =
    b"\x36\x6a\x00\x11\x04\x81\xfd\x59\x01\x05\x81\xfd\x59\x02\x01\x05\x81\xfd\x59\x02\x02";
/// Unknown key13940=bar.
const KEY13940: &[u8] = b"\x36\x74\x00\x03bar";

fn expected_trust_anchor_ids() -> Vec<Vec<u8>> {
    vec![
        vec![0x81, 0xfd, 0x59, 0x01],
        vec![0x81, 0xfd, 0x59, 0x02, 0x01],
        vec![0x81, 0xfd, 0x59, 0x02, 0x02],
    ]
}

#[test]
fn parses_service() {
    let data = rdata(&[
        b"\x00\x01",
        CHROMIUM_ORG,
        MANDATORY,
        ALPN,
        b"\x00\x02\x00\x00",                 // no-default-alpn
        b"\x00\x03\x00\x02\x00\x2e",         // port=46
        b"\x00\x04\x00\x04\x08\x08\x08\x08", // ipv4hint=8.8.8.8
        b"\x00\x05\x00\x05hello",            // echconfig=hello
        // ipv6hint=2001:4860:4860::8888
        b"\x00\x06\x00\x10\x20\x01\x48\x60\x48\x60\x00\x00\x00\x00\x00\x00\x00\x00\x88\x88",
        KEY7,
        TRUST_ANCHORS,
    ]);
    let ech_config_testdata = b"hello".to_vec();
    let rdata = HttpsRecordRdata::parse(&data).expect("parses");

    let expected_ipv6 = IpAddress::from_ip_literal(b"2001:4860:4860::8888").expect("a literal");
    let expected = HttpsRecordRdata::Service(ServiceFormHttpsRecordRdata::new(
        1,
        b"chromium.org".to_vec(),
        BTreeSet::from([1, 2, 3, 4, 5, 6]),
        vec![b"foo".to_vec(), b"bar".to_vec()],
        false,
        Some(46),
        vec![IpAddress::from_bytes(&[8, 8, 8, 8])],
        ech_config_testdata.clone(),
        vec![expected_ipv6.clone()],
        expected_trust_anchor_ids(),
    ));
    assert!(rdata.is_equal(&expected));

    assert!(!rdata.is_alias());
    let service_rdata = rdata.as_service_form();
    assert_eq!(service_rdata.priority(), 1);
    assert_eq!(service_rdata.service_name(), b"chromium.org");
    assert!(
        service_rdata
            .mandatory_keys()
            .iter()
            .eq(&[1, 2, 3, 4, 5, 6])
    );
    assert_eq!(service_rdata.alpn_ids(), [b"foo".to_vec(), b"bar".to_vec()]);
    assert!(!service_rdata.default_alpn());
    assert_eq!(service_rdata.port(), Some(46));
    assert_eq!(
        service_rdata.ipv4_hint(),
        [IpAddress::from_bytes(&[8, 8, 8, 8])]
    );
    assert_eq!(service_rdata.ech_config(), ech_config_testdata);
    assert_eq!(service_rdata.ipv6_hint(), [expected_ipv6]);
    assert_eq!(
        service_rdata.trust_anchor_ids(),
        expected_trust_anchor_ids()
    );
    assert!(service_rdata.is_compatible());
}

/// Unsupported keys may stand before and after supported ones.
#[test]
fn parses_service_with_multiple_unsupported_keys() {
    let data = rdata(&[
        b"\x00\x01",
        CHROMIUM_ORG,
        MANDATORY,
        ALPN,
        KEY7,
        TRUST_ANCHORS,
        KEY13940,
    ]);
    let rdata = HttpsRecordRdata::parse(&data).expect("parses");
    assert!(!rdata.is_alias());
    let service_rdata = rdata.as_service_form();
    assert_eq!(
        service_rdata.trust_anchor_ids(),
        expected_trust_anchor_ids()
    );
    assert!(service_rdata.is_compatible());
}

/// Malformed data after an otherwise well-formed record fails it.
#[test]
fn service_with_malformed_data_at_end() {
    // The repeated key fails the record.
    let data = rdata(&[
        b"\x00\x01",
        CHROMIUM_ORG,
        MANDATORY,
        ALPN,
        KEY7,
        TRUST_ANCHORS,
        KEY13940,
        KEY13940,
    ]);
    assert!(HttpsRecordRdata::parse(&data).is_none());
}

#[test]
fn reject_corrupt_rdata() {
    // Priority 5, then a malformed alpn.
    let data = rdata(&[b"\x00\x05", CHROMIUM_ORG, b"\x00\x01\x00\x05hi"]);
    assert!(HttpsRecordRdata::parse(&data).is_none());
}

fn alias_and_service() -> (HttpsRecordRdata, HttpsRecordRdata) {
    let alias = alias(b"alias.name.test");
    let service = HttpsRecordRdata::Service(ServiceFormHttpsRecordRdata::new(
        1,
        b"service.name.test".to_vec(),
        BTreeSet::new(),
        Vec::new(),
        true,
        None,
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    ));
    (alias, service)
}

#[test]
fn alias_is_equal_rejects_wrong_type() {
    let (alias, service) = alias_and_service();
    assert!(alias.is_equal(&alias));
    assert!(!alias.is_equal(&service));
}

#[test]
fn service_is_equal_rejects_wrong_type() {
    let (alias, service) = alias_and_service();
    assert!(!service.is_equal(&alias));
    assert!(service.is_equal(&service));
}
