//! net/dns/dns_query_unittest.cc at 159.0.8154.112, case for case. CopiesAreIndependent holds by Clone owning its
//! buffer; the test keeps its comparison of the two.

use super::dns_names_util::dotted_name_to_network;
use super::dns_query::{DnsQuery, PaddingStrategy};
use super::opt_record_rdata::{EdeOpt, OptRecordRdata, UnknownOpt};
use super::public::dns_protocol::{MAX_NAME_LENGTH, TYPE_A, TYPE_AAAA};
use crate::base::features::ScopedUseStructuredDnsErrors;

/// kQNameData, with the terminating NUL its C array carries.
const QNAME: &[u8] = b"\x03www\x07example\x03com\0";

fn parse_and_create_dns_query_from_raw_packet(data: &[u8]) -> (DnsQuery, bool) {
    let mut query = DnsQuery::from_buffer(data.to_vec());
    let parsed = query.parse(data.len());
    (query, parsed)
}

fn query(id: u16, qname: &[u8], qtype: u16) -> DnsQuery {
    DnsQuery::new(id, qname, qtype, None, PaddingStrategy::None)
}

#[test]
fn constructor() {
    let query_data: &[u8] = &[
        0xbe, 0xef, 0x01, 0x00, // Flags -- set RD (recursion desired) bit.
        0x00, 0x01, // QDCOUNT 1; the rest are 0 for a query.
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, //
        0x03, b'w', b'w', b'w', 0x07, b'e', b'x', b'a', b'm', b'p', b'l', b'e', 0x03, b'c', b'o',
        b'm', 0x00, //
        0x00, 0x01, // QTYPE: A query.
        0x00, 0x01, // QCLASS: IN class.
    ];
    let q1 = query(0xbeef, QNAME, TYPE_A);
    assert_eq!(q1.qtype(), TYPE_A);
    assert_eq!(q1.io_buffer(), query_data);
    assert_eq!(q1.qname(), QNAME);
    assert_eq!(q1.question(), &query_data[12..12 + 21]);
}

#[test]
fn copies_are_independent() {
    let q1 = query(26, QNAME, TYPE_AAAA);
    let q2 = q1.clone();
    assert_eq!(q1.id(), q2.id());
    assert_eq!(q1.io_buffer(), q2.io_buffer());
    assert_ne!(q1.io_buffer().as_ptr(), q2.io_buffer().as_ptr());
}

#[test]
fn clone() {
    let q1 = query(0, QNAME, TYPE_A);
    assert_eq!(q1.id(), 0);
    let q2 = q1.clone_with_new_id(42);
    assert_eq!(q2.id(), 42);
    assert_eq!(q1.io_buffer().len(), q2.io_buffer().len());
    assert_eq!(q1.qtype(), q2.qtype());
    assert_eq!(q1.question(), q2.question());
}

#[test]
fn edns0() {
    let query_data: &[u8] = &[
        0xbe, 0xef, 0x01, 0x00, // Flags -- set RD (recursion desired) bit.
        0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, // QDCOUNT and ARCOUNT 1.
        0x03, b'w', b'w', b'w', 0x07, b'e', b'x', b'a', b'm', b'p', b'l', b'e', 0x03, b'c', b'o',
        b'm', 0x00, //
        0x00, 0x01, // QTYPE: A query.
        0x00, 0x01, // QCLASS: IN class.
        0x00, // QNAME: empty (root domain)
        0x00, 0x29, // TYPE: OPT
        0x10, 0x00, // CLASS: max UDP payload size
        0x00, 0x00, 0x00, 0x00, // TTL: rcode, version and flags
        0x00, 0x08, // RDATA length
        0x00, 0xFF, // OPT code
        0x00, 0x04, // OPT data size
        0xDE, 0xAD, 0xBE, 0xEF, // OPT data
    ];
    let mut opt_rdata = OptRecordRdata::new();
    opt_rdata.add_opt(UnknownOpt::create_for_testing(
        255,
        &[0xde, 0xad, 0xbe, 0xef],
    ));
    let q1 = DnsQuery::new(
        0xbeef,
        QNAME,
        TYPE_A,
        Some(&opt_rdata),
        PaddingStrategy::None,
    );
    assert_eq!(q1.qtype(), TYPE_A);
    assert_eq!(q1.io_buffer(), query_data);
    assert_eq!(q1.question(), &query_data[12..12 + 21]);
}

#[test]
fn block128_padding() {
    let query = DnsQuery::new(46, QNAME, TYPE_AAAA, None, PaddingStrategy::BlockLength128);
    // Short enough for one 128-octet block.
    assert_eq!(query.io_buffer().len(), 128);
    let (parsed_query, parsed) = parse_and_create_dns_query_from_raw_packet(query.io_buffer());
    assert!(parsed);
    assert_eq!(parsed_query.qname(), QNAME);
    assert_eq!(parsed_query.qtype(), TYPE_AAAA);
}

#[test]
fn block128_padding_long_name() {
    let qname = dotted_name_to_network(
        b"really.long.domain.name.that.will.push.us.past.the.128.byte.block.\
          size.because.it.would.be.nice.to.test.something.realy.long.like.that.com",
        false,
    )
    .expect("a valid name");
    let query = DnsQuery::new(
        112,
        &qname,
        TYPE_AAAA,
        None,
        PaddingStrategy::BlockLength128,
    );
    // Pads into a second 128-octet block.
    assert_eq!(query.io_buffer().len(), 256);
    assert_eq!(query.qname(), qname);
    let (parsed_query, parsed) = parse_and_create_dns_query_from_raw_packet(query.io_buffer());
    assert!(parsed);
    assert_eq!(parsed_query.qname(), qname);
    assert_eq!(parsed_query.qtype(), TYPE_AAAA);
}

/// A header with ID 0x1234, no flags, `question_count` questions and no records.
fn header(question_count: u8) -> Vec<u8> {
    vec![
        0x12,
        0x34,
        0x00,
        0x00,
        0x00,
        question_count,
        0x00,
        0x00,
        0x00,
        0x00,
        0x00,
        0x00,
    ]
}

#[test]
fn single_question_for_type_a_record() {
    let mut data = header(1);
    data.extend_from_slice(b"\x03www\x07example\x03com\0\x00\x01\x00\x01");
    let (query, parsed) = parse_and_create_dns_query_from_raw_packet(&data);
    assert!(parsed);
    assert_eq!(query.id(), 0x1234);
    assert_eq!(query.qname(), QNAME);
    assert_eq!(query.qtype(), TYPE_A);
}

#[test]
fn single_question_for_type_aaaa_record() {
    let mut data = header(1);
    data.extend_from_slice(b"\x03www\x07example\x03com\0\x00\x1c\x00\x01");
    let (query, parsed) = parse_and_create_dns_query_from_raw_packet(&data);
    assert!(parsed);
    assert_eq!(query.id(), 0x1234);
    assert_eq!(query.qname(), QNAME);
    assert_eq!(query.qtype(), TYPE_AAAA);
}

#[test]
fn fails_invalid_queries() {
    // kQueryTruncatedQuestion: class IN truncated.
    let mut truncated_question = header(2);
    truncated_question.extend_from_slice(b"\x03www\x07example\x03com\0\x00\x01\x00");
    // kQueryTwoQuestions.
    let mut two_questions = header(2);
    two_questions.extend_from_slice(
        b"\x03www\x07example\x03com\0\x00\x01\x00\x01\x07example\x03org\0\x00\x1c\x00\x01",
    );
    // kQueryInvalidDNSDomainName1: wrong label length.
    let mut invalid_name1 = header(1);
    invalid_name1.extend_from_slice(b"\x02www\x07example\x03com\0\x00\x01\x00\x01");
    // kQueryInvalidDNSDomainName2: illegal name pointer.
    let mut invalid_name2 = header(1);
    invalid_name2.extend_from_slice(b"\xc0\x02\x00\x01\x00\x01");
    for testcase in [
        truncated_question,
        two_questions,
        invalid_name1,
        invalid_name2,
    ] {
        assert!(
            !parse_and_create_dns_query_from_raw_packet(&testcase).1,
            "{testcase:x?}"
        );
    }
}

/// A header with `id`, no flags, `questions` questions and no records.
fn header_with_id(id: [u8; 2], questions: u8) -> Vec<u8> {
    let mut data = id.to_vec();
    data.extend_from_slice(&[0, 0, 0, questions, 0, 0, 0, 0, 0, 0]);
    data
}

#[test]
fn parses_long_name() {
    let mut long_name = Vec::new();
    let mut i = 0;
    while i <= MAX_NAME_LENGTH - 10 {
        long_name.extend_from_slice(b"\x09loongname");
        i += 10;
    }
    let remaining = u8::try_from(MAX_NAME_LENGTH - long_name.len() - 1).expect("under 256");
    long_name.push(remaining);
    long_name.extend(std::iter::repeat_n(b'a', usize::from(remaining)));
    assert!(long_name.len() <= MAX_NAME_LENGTH);
    long_name.push(0);

    let mut data = header_with_id([0x6f, 0x15], 1);
    data.extend_from_slice(&long_name);
    data.extend_from_slice(b"\x00\x01\x00\x01");
    assert!(DnsQuery::from_buffer(data.clone()).parse(data.len()));
}

/// Anti-pattern #3 of the NAME:WRECK report: incorrect name length validation.
#[test]
fn fails_too_long_name() {
    let mut long_name = Vec::new();
    let mut i = 0;
    while i <= MAX_NAME_LENGTH {
        long_name.extend_from_slice(b"\x09loongname");
        i += 10;
    }
    assert!(long_name.len() > MAX_NAME_LENGTH);
    long_name.push(0);

    let mut data = header_with_id([0x5f, 0x15], 1);
    data.extend_from_slice(&long_name);
    data.extend_from_slice(b"\x00\x01\x00\x01");
    assert!(!DnsQuery::from_buffer(data.clone()).parse(data.len()));
}

/// Anti-pattern #3 of the NAME:WRECK report, in one label.
#[test]
fn fails_too_long_single_label_name() {
    let mut long_name = vec![u8::try_from(MAX_NAME_LENGTH).expect("255")];
    long_name.extend(std::iter::repeat_n(b'a', MAX_NAME_LENGTH));
    assert!(long_name.len() > MAX_NAME_LENGTH);
    long_name.push(0);

    let mut data = header_with_id([0x5f, 0x15], 1);
    data.extend_from_slice(&long_name);
    data.extend_from_slice(b"\x00\x01\x00\x01");
    assert!(!DnsQuery::from_buffer(data.clone()).parse(data.len()));
}

/// A name that runs past the end of the data (NAME:WRECK anti-pattern #3).
#[test]
fn fails_nonended_name() {
    let mut data = header_with_id([0x5f, 0x15], 1);
    data.extend_from_slice(b"\x03www\x06google\x06test");
    assert!(!DnsQuery::from_buffer(data.clone()).parse(data.len()));
}

/// A name without its root label reads the TYPE field as a label, leaving no type (NAME:WRECK anti-pattern #4).
#[test]
fn fails_name_without_terminator() {
    let mut data = header_with_id([0x5f, 0x15], 1);
    data.extend_from_slice(b"\x03www\x06google\x04test\x00\x01\x00\x01");
    assert!(!DnsQuery::from_buffer(data.clone()).parse(data.len()));
}

#[test]
fn fails_query_with_no_questions() {
    let data = header_with_id([0x5f, 0x15], 0);
    assert!(!DnsQuery::from_buffer(data.clone()).parse(data.len()));
}

#[test]
fn fails_query_with_multiple_questions() {
    let mut data = header_with_id([0x5f, 0x15], 2);
    data.extend_from_slice(b"\x03www\x06google\x04test\0\x00\x01\x00\x01");
    data.extend_from_slice(b"\x03www\x06google\x04test\0\x00\x1c\x00\x01");
    assert!(!DnsQuery::from_buffer(data.clone()).parse(data.len()));
}

/// Questions beyond the header's count are ignored.
#[test]
fn ignores_extra_question() {
    let mut data = header_with_id([0x5f, 0x15], 1);
    data.extend_from_slice(b"\x03www\x06google\x04test\0\x00\x01\x00\x01");
    data.extend_from_slice(b"\x03www\x06google\x04test\0\x00\x1c\x00\x01");
    let mut query = DnsQuery::from_buffer(data.clone());
    assert!(query.parse(data.len()));
    assert_eq!(query.qname(), b"\x03www\x06google\x04test\0");
    assert_eq!(query.qtype(), TYPE_A);
}

/// Fewer questions than the header claims (NAME:WRECK anti-pattern #5).
#[test]
fn fails_query_with_missing_question() {
    let data = header_with_id([0x5f, 0x15], 1);
    assert!(!DnsQuery::from_buffer(data.clone()).parse(data.len()));
}

/// A compression pointer in the question's name (NAME:WRECK anti-pattern #6).
#[test]
fn fails_query_with_name_pointer() {
    let mut data = header_with_id([0x5f, 0x15], 1);
    data.extend_from_slice(b"\x03www\x06google\xc0\x1d\x00\x01\x00\x01\x04test\0");
    assert!(!DnsQuery::from_buffer(data.clone()).parse(data.len()));
}

/// The header and question of www.example.com, its ARCOUNT 1, and the OPT record's fixed part with `rdlength`.
fn opt_query_prefix(qtype: u8, rdlength: u8) -> Vec<u8> {
    let mut data = vec![
        0xbe, 0xef, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01,
    ];
    data.extend_from_slice(b"\x03www\x07example\x03com\0");
    data.extend_from_slice(&[0x00, qtype, 0x00, 0x01]);
    data.extend_from_slice(&[
        0x00, 0x00, 0x29, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, rdlength,
    ]);
    data
}

#[test]
fn structured_dns_errors_enabled_extended_dns_error_request() {
    let _features = ScopedUseStructuredDnsErrors::new(true);
    let mut query_data = opt_query_prefix(0x01, 0x06);
    // EDE, two octets of data, info code Other Error.
    query_data.extend_from_slice(&[0x00, 0x0f, 0x00, 0x02, 0x00, 0x00]);
    let q1 = query(0xbeef, QNAME, TYPE_A);
    assert_eq!(q1.io_buffer(), query_data);
}

#[test]
fn structured_dns_errors_enabled_no_duplicate_ede() {
    let _features = ScopedUseStructuredDnsErrors::new(true);
    let mut query_data = opt_query_prefix(0x01, 0x06);
    query_data.extend_from_slice(&[0x00, 0x0f, 0x00, 0x02, 0x00, 0x00]);
    let mut opt_rdata = OptRecordRdata::new();
    opt_rdata.add_opt(Box::new(EdeOpt::create_structured_errors_request()));
    let q1 = DnsQuery::new(
        0xbeef,
        QNAME,
        TYPE_A,
        Some(&opt_rdata),
        PaddingStrategy::None,
    );
    assert_eq!(q1.io_buffer(), query_data);
}

#[test]
fn structured_dns_errors_enabled_block128_padding_ede() {
    let _features = ScopedUseStructuredDnsErrors::new(true);
    let mut prefix = opt_query_prefix(0x1c, 0x54);
    // EDE Other Error, then Padding of 0x4a octets up to 128.
    prefix.extend_from_slice(&[0x00, 0x0f, 0x00, 0x02, 0x00, 0x00, 0x00, 0x0c, 0x00, 0x4a]);
    let query = DnsQuery::new(
        0xbeef,
        QNAME,
        TYPE_AAAA,
        None,
        PaddingStrategy::BlockLength128,
    );
    assert_eq!(query.io_buffer().len(), 128);
    assert_eq!(&query.io_buffer()[..prefix.len()], prefix);
    let (parsed_query, parsed) = parse_and_create_dns_query_from_raw_packet(query.io_buffer());
    assert!(parsed);
    assert_eq!(parsed_query.qname(), QNAME);
    assert_eq!(parsed_query.qtype(), TYPE_AAAA);
}

#[test]
fn structured_errors_disabled_block128_padding_no_ede() {
    let _features = ScopedUseStructuredDnsErrors::new(false);
    let mut prefix = opt_query_prefix(0x1c, 0x54);
    // Padding of 0x50 octets up to 128, with no EDE.
    prefix.extend_from_slice(&[0x00, 0x0c, 0x00, 0x50]);
    let query = DnsQuery::new(
        0xbeef,
        QNAME,
        TYPE_AAAA,
        None,
        PaddingStrategy::BlockLength128,
    );
    assert_eq!(query.io_buffer().len(), 128);
    assert_eq!(&query.io_buffer()[..prefix.len()], prefix);
    let (parsed_query, parsed) = parse_and_create_dns_query_from_raw_packet(query.io_buffer());
    assert!(parsed);
    assert_eq!(parsed_query.qname(), QNAME);
    assert_eq!(parsed_query.qtype(), TYPE_AAAA);
}
