//! net/dns/record_parsed_unittest.cc at 159.0.8154.112, case for case.

use super::dns_response::DnsRecordParser;
use super::dns_test_util::{T1_CANON_NAME, T1_RECORD_COUNT, T1_RESPONSE_DATAGRAM};
use super::public::dns_protocol;
use super::record_parsed::RecordParsed;
use super::record_rdata::{ARecordRdata, CnameRecordRdata, SrvRecordRdata};
use crate::base::time::Time;

/// T1's CNAME answer alone, its class with the mDNS cache-flush bit set.
const T1_RESPONSE_WITH_CACHE_FLUSH_BIT: &[u8] = &[
    0x0a, b'c', b'o', b'd', b'e', b'r', b'e', b'v', b'i', b'e', b'w', 0x08, b'c', b'h', b'r', b'o',
    b'm', b'i', b'u', b'm', 0x03, b'o', b'r', b'g', 0x00, 0x00, 0x05, // TYPE is CNAME.
    0x80, 0x01, // CLASS is IN with the cache-flush bit set.
    0x00, 0x01, 0x24, 0x74, // TTL
    0x00, 0x12, // RDLENGTH is 18 bytes.
    0x03, b'g', b'h', b's', 0x01, b'l', 0x06, b'g', b'o', b'o', b'g', b'l', b'e', 0x03, b'c', b'o',
    b'm', 0x00,
];

/// A parser over T1's records, past its question.
fn t1_parser() -> DnsRecordParser<'static> {
    let mut parser = DnsRecordParser::new(
        T1_RESPONSE_DATAGRAM,
        dns_protocol::HEADER_SIZE,
        T1_RECORD_COUNT,
    );
    let (mut dotted_qname, mut qtype) = (Vec::new(), 0);
    assert!(parser.read_question(&mut dotted_qname, &mut qtype));
    parser
}

#[test]
fn parse_single_record() {
    let mut parser = t1_parser();
    let record = RecordParsed::create_from(&mut parser, Time::default()).expect("parses");
    assert_eq!(record.name(), b"codereview.chromium.org");
    assert_eq!(record.type_(), dns_protocol::TYPE_CNAME);
    assert_eq!(record.klass(), dns_protocol::CLASS_IN);
    let rdata = record.rdata::<CnameRecordRdata>().expect("a CNAME");
    assert_eq!(rdata.cname(), T1_CANON_NAME);
    assert!(record.rdata::<SrvRecordRdata>().is_none());
    assert!(record.is_equal(&record, true));
}

#[test]
fn cache_flush_bit_compare() {
    let mut parser1 = t1_parser();
    let record1 = RecordParsed::create_from(&mut parser1, Time::default()).expect("parses");
    let mut parser2 = DnsRecordParser::new(T1_RESPONSE_WITH_CACHE_FLUSH_BIT, 0, T1_RECORD_COUNT);
    let record2 = RecordParsed::create_from(&mut parser2, Time::default()).expect("parses");
    assert!(!record1.is_equal(&record2, false));
    assert!(record1.is_equal(&record2, true));
    assert!(!record2.is_equal(&record1, false));
    assert!(record2.is_equal(&record1, true));
}

/// foo.test of type MD (3), a type Chrome does not read, with 12 octets of RDATA.
const UNKNOWN_RECORD: &[u8] =
    b"\x03foo\x04test\x00\x00\x03\x00\x01\x00\x00\x00\x1e\x00\x0cgarbage data";

#[test]
fn parse_unknown_rdata() {
    let mut parser = DnsRecordParser::new(UNKNOWN_RECORD, 0, 1);
    let record = RecordParsed::create_from(&mut parser, Time::default()).expect("parses");
    assert_eq!(record.name(), b"foo.test");
    assert_eq!(record.type_(), 3);
    assert_eq!(record.klass(), dns_protocol::CLASS_IN);
    assert_eq!(record.ttl(), 30);
    assert!(record.rdata::<ARecordRdata>().is_none());
    assert!(record.rdata_for_testing().is_none());
}

#[test]
fn equality_handles_unknown_rdata() {
    let mut data = UNKNOWN_RECORD.to_vec();
    // foo.test A IN, TTL 30 s, 8.8.8.8.
    data.extend_from_slice(
        b"\x03foo\x04test\x00\x00\x01\x00\x01\x00\x00\x00\x1e\x00\x04\x08\x08\x08\x08",
    );
    let mut parser = DnsRecordParser::new(&data, 0, 2);
    let unknown_record = RecordParsed::create_from(&mut parser, Time::default()).expect("parses");
    assert!(unknown_record.rdata_for_testing().is_none());
    let known_record = RecordParsed::create_from(&mut parser, Time::default()).expect("parses");
    assert!(known_record.rdata_for_testing().is_some());

    for is_mdns in [false, true] {
        assert!(unknown_record.is_equal(&unknown_record, is_mdns));
        assert!(known_record.is_equal(&known_record, is_mdns));
        assert!(!unknown_record.is_equal(&known_record, is_mdns));
        assert!(!known_record.is_equal(&unknown_record, is_mdns));
    }
}

#[test]
fn reject_malformed_rdata() {
    // foo.test PTR IN, TTL 31 s, RDATA a truncated name.
    let data = b"\x03foo\x04test\x00\x00\x0c\x00\x01\x00\x00\x00\x1f\x00\x01\x01";
    let mut parser = DnsRecordParser::new(data, 0, 1);
    assert!(RecordParsed::create_from(&mut parser, Time::default()).is_none());
}
