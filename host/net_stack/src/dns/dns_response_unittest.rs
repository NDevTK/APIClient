//! net/dns/dns_response_unittest.cc at 159.0.8154.112, case for case. A response that shares a buffer with the
//! test (resp2 over resp1's, and MalformedThenValid's reload) is written through io_buffer_mut. The two
//! DnsResourceRecordTest cases check a moved C++ record keeps no pointer to freed RDATA; here they check a
//! moved record still owns its RDATA and the source is gone.

use std::borrow::Cow;

use super::dns_names_util::dotted_name_to_network;
use super::dns_query::{DnsQuery, PaddingStrategy};
use super::dns_response::{DnsRecordParser, DnsResourceRecord, DnsResponse};
use super::dns_test_util::{
    T0_HOST_NAME, T0_QTYPE, T0_RECORD_COUNT, T0_RESPONSE_DATAGRAM, build_test_opt_record,
};
use super::opt_record_rdata::{OptRecordRdata, UnknownOpt};
use super::public::dns_protocol;

fn query(id: u16, qname: &[u8], qtype: u16) -> DnsQuery {
    DnsQuery::new(id, qname, qtype, None, PaddingStrategy::None)
}

/// A default response, its buffer starting with `data`.
fn response_with(data: &[u8]) -> DnsResponse {
    let mut resp = DnsResponse::default();
    resp.io_buffer_mut()[..data.len()].copy_from_slice(data);
    resp
}

fn read_name(parser: &DnsRecordParser<'_>, pos: &[u8]) -> (usize, Vec<u8>) {
    let mut out = Vec::new();
    let consumed = parser.read_name(pos, Some(&mut out));
    (consumed, out)
}

#[test]
fn record_parser_constructor() {
    let data = [0u8];
    assert!(!DnsRecordParser::default().is_valid());
    assert!(DnsRecordParser::new(&data, 0, 0).is_valid());
    assert!(DnsRecordParser::new(&data, 1, 0).is_valid());
    assert!(!DnsRecordParser::new(&data, 0, 0).at_end());
    assert!(DnsRecordParser::new(&data, 1, 0).at_end());
}

#[test]
fn record_parser_read_name() {
    let data: &[u8] = &[
        // 0x00: all labels, "foo.example.com".
        0x03, b'f', b'o', b'o', 0x07, b'e', b'x', b'a', b'm', b'p', b'l', b'e', 0x03, b'c', b'o',
        b'm', // 0x10
        0x00, // 0x11: part label, part pointer, "bar.example.com".
        0x03, b'b', b'a', b'r', 0xc0, 0x04,
        // 0x17: all pointer to "bar.example.com", two jumps.
        0xc0, 0x11,
    ];
    let parser = DnsRecordParser::new(data, 0, 0);
    assert!(parser.is_valid());

    assert_eq!(
        read_name(&parser, &data[0x00..]),
        (0x11, b"foo.example.com".to_vec())
    );
    // The last "." is never stored.
    assert_eq!(read_name(&parser, &data[0x10..]), (0x1, Vec::new()));
    assert_eq!(
        read_name(&parser, &data[0x11..]),
        (0x6, b"bar.example.com".to_vec())
    );
    assert_eq!(
        read_name(&parser, &data[0x17..]),
        (0x2, b"bar.example.com".to_vec())
    );

    // Without storing the name.
    assert_eq!(parser.read_name(&data[0x00..], None), 0x11);
    assert_eq!(parser.read_name(&data[0x10..], None), 0x1);
    assert_eq!(parser.read_name(&data[0x11..], None), 0x6);
    assert_eq!(parser.read_name(&data[0x17..], None), 0x2);

    // From another initial position.
    let parser = DnsRecordParser::new(data, 0x12, 0);
    assert_eq!(parser.read_name(&data[0x11..], None), 0x6);
}

#[test]
fn record_parser_read_name_fail() {
    let data: &[u8] = &[
        // Label length beyond the packet.
        0x30, b'x', b'x', 0x00, // Pointer offset beyond the packet.
        0xc0, 0x20, // Pointer loop.
        0xc0, 0x08, 0xc0, 0x06, // A reserved label type.
        0x80, 0x00, // A truncated name, without its root label.
        0x02, b'x', b'x',
    ];
    let parser = DnsRecordParser::new(data, 0, 0);
    assert!(parser.is_valid());
    for offset in [0x00, 0x04, 0x08, 0x0a, 0x0c, 0x0e] {
        assert_eq!(read_name(&parser, &data[offset..]).0, 0, "{offset}");
    }
}

/// BuildRfc1034Name: a name in wire form of `name_len` octets before its root label, with labels of printable
/// letters, and its dotted form.
fn build_rfc1034_name(name_len: usize) -> (Vec<u8>, Vec<u8>) {
    // A length of one leaves room for a length octet but no label.
    assert_ne!(name_len, 1);
    let choose_printable_char = |n: usize| b'A' + u8::try_from(n % 26).expect("under 26");
    const MAX_LABEL_LEN: usize = 63;
    let mut data = Vec::new();
    let mut dotted_str = Vec::new();
    while data.len() < name_len {
        let mut label_len = (name_len - data.len() - 1).min(MAX_LABEL_LEN);
        // A remainder of one would leave room for a length octet but no label.
        if name_len - data.len() - label_len - 1 == 1 {
            assert!(label_len > 1);
            label_len -= 1;
        }
        data.push(u8::try_from(label_len).expect("at most 63"));
        let size_with_label = data.len() + label_len;
        while data.len() < size_with_label {
            let chr = choose_printable_char(data.len());
            data.push(chr);
            dotted_str.push(chr);
            assert!(data.len() <= name_len);
        }
        dotted_str.push(b'.');
    }
    dotted_str.pop();
    assert_eq!(data.len(), name_len);
    data.push(0);
    (data, dotted_str)
}

#[test]
fn record_parser_read_name_good_length() {
    for name_len in [2, 10, 40, 250, 254, 255] {
        let (data, expected_name) = build_rfc1034_name(name_len);
        assert_eq!(data.len(), name_len + 1);
        let parser = DnsRecordParser::new(&data, 0, 0);
        assert!(parser.is_valid());
        assert_eq!(read_name(&parser, &data), (data.len(), expected_name));
    }
}

/// NAME:WRECK anti-pattern #3: incorrect name length validation.
#[test]
fn record_parser_read_name_too_long_fail() {
    for name_len in [256, 257, 258, 300, 10000] {
        let (data, _) = build_rfc1034_name(name_len);
        assert_eq!(data.len(), name_len + 1);
        let parser = DnsRecordParser::new(&data, 0, 0);
        assert!(parser.is_valid());
        assert_eq!(read_name(&parser, &data).0, 0, "{name_len}");
    }
}

/// NAME:WRECK anti-pattern #6: incorrect compression pointer validation.
#[test]
fn record_parser_rejects_names_with_loops() {
    // www.example with a pointer to byte 25, garbage, then foo with a pointer to byte 4.
    let data = b"\x03www\x07example\xc0\x19aaaaaaaaaaa\x03foo\xc0\x04";
    let parser = DnsRecordParser::new(data, 0, 0);
    assert!(parser.is_valid());
    assert_eq!(read_name(&parser, data).0, 0);
}

/// NAME:WRECK anti-pattern #6.
#[test]
fn record_parser_rejects_names_pointing_outside_data() {
    let data = b"\x03www\x07example\xc0\x19";
    let parser = DnsRecordParser::new(data, 0, 0);
    assert!(parser.is_valid());
    assert_eq!(read_name(&parser, data).0, 0);
}

#[test]
fn record_parser_parses_valid_pointer() {
    // www.example with a pointer to byte 18, garbage, then .test.
    let data = b"\x03www\x07example\xc0\x12aaaa\x04test\x00";
    let parser = DnsRecordParser::new(data, 0, 0);
    assert!(parser.is_valid());
    assert_eq!(read_name(&parser, data), (14, b"www.example.test".to_vec()));
}

/// RFC 1035 §4.1.4 Message compression: a label's top bits 01 or 10 are reserved, not a pointer (NAME:WRECK
/// anti-pattern #6).
#[test]
fn record_parser_rejects_names_with_invalid_label_type_as_pointer() {
    let data = b"\x03www\x07example\x80\x12aaaa\x04test\x00";
    let parser = DnsRecordParser::new(data, 0, 0);
    assert!(parser.is_valid());
    assert_eq!(read_name(&parser, data).0, 0);
}

/// RFC 1035 §4.1.4 Message compression: 01 is not a length either (NAME:WRECK anti-pattern #6).
#[test]
fn record_parser_rejects_names_with_invalid_label_type_as_length() {
    // Zeroes follow in case \x44 is read as a long length.
    let mut data = b"\x03www\x07example\x44test\x00".to_vec();
    data.extend(std::iter::repeat_n(0u8, 256));
    let parser = DnsRecordParser::new(&data, 0, 0);
    assert!(parser.is_valid());
    assert_eq!(read_name(&parser, &data).0, 0);
}

#[test]
fn record_parser_read_record() {
    let data: &[u8] = &[
        // A CNAME record.
        0x07, b'e', b'x', b'a', b'm', b'p', b'l', b'e', 0x03, b'c', b'o', b'm', 0x00, 0x00, 0x05,
        0x00, 0x01, // CLASS is IN.
        0x00, 0x01, 0x24, 0x74, // TTL is 0x00012474.
        0x00, 0x06, // RDLENGTH is 6 bytes.
        0x03, b'f', b'o', b'o', 0xc0, 0x00, // A compressed name.
        // An A record.
        0x03, b'b', b'a', b'r', 0xc0, 0x00, // A compressed owner name.
        0x00, 0x01, // TYPE is A.
        0x00, 0x01, // CLASS is IN.
        0x00, 0x20, 0x13, 0x55, // TTL is 0x00201355.
        0x00, 0x04, // RDLENGTH is 4 bytes.
        0x7f, 0x02, 0x04, 0x01, // 127.2.4.1
    ];
    let mut parser = DnsRecordParser::new(data, 0, 2);
    let mut record = DnsResourceRecord::default();
    assert!(parser.read_record(&mut record));
    assert_eq!(record.name, b"example.com");
    assert_eq!(record.type_, dns_protocol::TYPE_CNAME);
    assert_eq!(record.klass, dns_protocol::CLASS_IN);
    assert_eq!(record.ttl, 0x00012474);
    assert_eq!(record.rdata.len(), 6);
    let rdata = record.rdata.clone();
    assert_eq!(read_name(&parser, &rdata), (6, b"foo.example.com".to_vec()));
    assert!(!parser.at_end());

    assert!(parser.read_record(&mut record));
    assert_eq!(record.name, b"bar.example.com");
    assert_eq!(record.type_, dns_protocol::TYPE_A);
    assert_eq!(record.klass, dns_protocol::CLASS_IN);
    assert_eq!(record.ttl, 0x00201355);
    assert_eq!(record.rdata.len(), 4);
    assert_eq!(*record.rdata, [0x7f, 0x02, 0x04, 0x01]);
    assert!(parser.at_end());

    // A truncated record.
    let mut parser = DnsRecordParser::new(&data[..data.len() - 2], 0, 2);
    assert!(parser.read_record(&mut record));
    assert!(!parser.at_end());
    assert!(!parser.read_record(&mut record));
}

/// TYPE A, CLASS IN, a TTL of one day, and 192.168.0.1.
const A_RECORD_TAIL: &[u8] = b"\x00\x01\x00\x01\x00\x01\x51\x80\x00\x04\xc0\xa8\x00\x01";

#[test]
fn record_parser_reads_record_with_long_name() {
    let (mut data, _) = build_rfc1034_name(dns_protocol::MAX_NAME_LENGTH);
    data.extend_from_slice(A_RECORD_TAIL);
    let mut parser = DnsRecordParser::new(&data, 0, 1);
    assert!(parser.read_record(&mut DnsResourceRecord::default()));
}

/// NAME:WRECK anti-pattern #3.
#[test]
fn record_parser_reject_record_with_too_long_name() {
    let (mut data, _) = build_rfc1034_name(dns_protocol::MAX_NAME_LENGTH + 1);
    data.extend_from_slice(A_RECORD_TAIL);
    let mut parser = DnsRecordParser::new(&data, 0, 1);
    assert!(!parser.read_record(&mut DnsResourceRecord::default()));
}

/// A name running past the end of the data (NAME:WRECK anti-pattern #3).
#[test]
fn record_parser_reject_record_with_nonended_name() {
    let data = b"\x03www\x06google\x06www";
    let mut parser = DnsRecordParser::new(data, 0, 1);
    assert!(!parser.read_record(&mut DnsResourceRecord::default()));
}

/// A name without its root label reads TYPE as a label, leaving the rest unparsable (NAME:WRECK anti-pattern #4).
#[test]
fn record_parser_reject_record_name_missing_null_termination() {
    let mut data = b"\x03www\x06google\x04test".to_vec();
    data.extend_from_slice(A_RECORD_TAIL);
    let mut parser = DnsRecordParser::new(&data, 0, 1);
    assert!(!parser.read_record(&mut DnsResourceRecord::default()));
}

/// Two A records, www.google.test 192.168.0.1 and www.chromium.test 192.168.0.2.
fn two_a_records() -> Vec<u8> {
    let mut data = b"\x03www\x06google\x04test\x00".to_vec();
    data.extend_from_slice(A_RECORD_TAIL);
    data.extend_from_slice(b"\x03www\x08chromium\x04test\x00");
    data.extend_from_slice(b"\x00\x01\x00\x01\x00\x01\x51\x80\x00\x04\xc0\xa8\x00\x02");
    data
}

/// No record past the claimed count is read.
#[test]
fn record_parser_reject_reading_too_many_records() {
    let data = two_a_records();
    let mut parser = DnsRecordParser::new(&data, 0, 1);
    assert!(parser.read_record(&mut DnsResourceRecord::default()));
    assert!(!parser.read_record(&mut DnsResourceRecord::default()));
}

/// No record past the end of the buffer is read, whatever the count claims.
#[test]
fn record_parser_reject_reading_past_end() {
    let data = two_a_records();
    let mut parser = DnsRecordParser::new(&data, 0, 3);
    let mut record = DnsResourceRecord::default();
    assert!(parser.read_record(&mut record));
    assert!(parser.read_record(&mut record));
    assert!(!parser.read_record(&mut record));
}

/// codereview.chromium.org in wire form, with its root label.
const CODEREVIEW_QNAME: &[u8] = b"\x0acodereview\x08chromium\x03org\0";

#[test]
fn response_init_parse() {
    let query = query(0xcafe, CODEREVIEW_QNAME, dns_protocol::TYPE_A);
    let response_data: &[u8] = &[
        0xca, 0xfe, // ID
        0x81, 0x80, // Standard query response, RA, no error
        0x00, 0x01, // 1 question
        0x00, 0x02, // 2 RRs (answers)
        0x00, 0x00, // 0 authority RRs
        0x00, 0x01, // 1 additional RRs
        // The question, echoed from the query.
        0x0a, b'c', b'o', b'd', b'e', b'r', b'e', b'v', b'i', b'e', b'w', 0x08, b'c', b'h', b'r',
        b'o', b'm', b'i', b'u', b'm', 0x03, b'o', b'r', b'g', 0x00, 0x00, 0x01, 0x00, 0x01,
        // Answer 1: a pointer to the question's name, CNAME, IN, TTL, RDLENGTH 18.
        0xc0, 0x0c, 0x00, 0x05, 0x00, 0x01, 0x00, 0x01, 0x24, 0x74, 0x00, 0x12, //
        0x03, b'g', b'h', b's', 0x01, b'l', 0x06, b'g', b'o', b'o', b'g', b'l', b'e', 0x03, b'c',
        b'o', b'm', 0x00,
        // Answer 2: a pointer to answer 1's name, A, IN, TTL 53 s, 74.125.95.121.
        0xc0, 0x35, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x35, 0x00, 0x04, 0x4a, 0x7d, 0x5f,
        0x79, // Additional 1: OPT with one option.
        0x00, 0x00, 0x29, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0xFF, 0x00, 0x04,
        0xDE, 0xAD, 0xBE, 0xEF,
    ];
    let mut resp = response_with(response_data);
    assert_eq!(resp.id(), None);

    // Too short.
    assert!(!resp.init_parse(query.io_buffer().len() - 1, &query));
    assert!(!resp.is_valid());
    assert_eq!(resp.id(), None);

    // A wrong ID.
    let other_query = query.clone_with_new_id(0xbeef);
    assert!(!resp.init_parse(response_data.len(), &other_query));
    assert!(!resp.is_valid());
    assert_eq!(resp.id(), Some(0xcafe));

    // A wrong question.
    let wrong_query = self::query(0xcafe, CODEREVIEW_QNAME, dns_protocol::TYPE_CNAME);
    assert!(!resp.init_parse(response_data.len(), &wrong_query));
    assert!(!resp.is_valid());
    assert_eq!(resp.id(), Some(0xcafe));

    // The matching question.
    assert!(resp.init_parse(response_data.len(), &query));
    assert!(resp.is_valid());

    assert_eq!(resp.id(), Some(0xcafe));
    assert_eq!(resp.flags(), 0x8180);
    assert_eq!(resp.rcode(), 0);
    assert_eq!(resp.answer_count(), 2);
    assert_eq!(resp.additional_answer_count(), 1);

    let response_qname =
        dotted_name_to_network(resp.get_single_dotted_name(), false).expect("a valid name");
    assert_eq!(query.qname(), response_qname);
    assert_eq!(resp.get_single_qtype(), query.qtype());
    assert_eq!(resp.get_single_dotted_name(), b"codereview.chromium.org");

    let mut record = DnsResourceRecord::default();
    let mut parser = resp.parser();
    assert!(parser.read_record(&mut record));
    assert!(!parser.at_end());
    assert!(parser.read_record(&mut record));
    assert!(!parser.at_end());
    assert!(parser.read_record(&mut record));
    assert!(parser.at_end());
    assert!(!parser.read_record(&mut record));
}

#[test]
fn response_init_parse_invalid_flags() {
    let query = query(0xcafe, CODEREVIEW_QNAME, dns_protocol::TYPE_A);
    let response_data: &[u8] = &[
        0xca, 0xfe, // ID
        0x01, 0x80, // RA, no error, without the required QR bit.
        0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, //
        0x0a, b'c', b'o', b'd', b'e', b'r', b'e', b'v', b'i', b'e', b'w', 0x08, b'c', b'h', b'r',
        b'o', b'm', b'i', b'u', b'm', 0x03, b'o', b'r', b'g', 0x00, 0x00, 0x01, 0x00, 0x01, //
        0xc0, 0x0c, 0x00, 0x05, 0x00, 0x01, 0x00, 0x01, 0x24, 0x74, 0x00, 0x12, //
        0x03, b'g', b'h', b's', 0x01, b'l', 0x06, b'g', b'o', b'o', b'g', b'l', b'e', 0x03, b'c',
        b'o', b'm', 0x00,
    ];
    let mut resp = response_with(response_data);
    assert!(!resp.init_parse(response_data.len(), &query));
    assert!(!resp.is_valid());
    assert_eq!(resp.id(), Some(0xcafe));
}

#[test]
fn response_init_parse_rejects_response_without_questions() {
    let response: &[u8] = b"\x02\x45\x81\x80\x00\x00\x00\x01\x00\x00\x00\x00\
                            \x03www\x06google\x04test\x00\
                            \x00\x01\x00\x01\x00\x00\x2a\x30\x00\x04\xa0\xa0\xa0\xa0";
    let mut resp = response_with(response);
    // Fine when not matched against a query.
    assert!(resp.init_parse_without_query(response.len()));
    let query = query(581, b"\x03www\x06google\x04test\0", dns_protocol::TYPE_A);
    assert!(!resp.init_parse(response.len(), &query));
}

#[test]
fn response_init_parse_rejects_response_with_too_many_questions() {
    let response: &[u8] = b"\x02\x46\x81\x80\x00\x02\x00\x00\x00\x00\x00\x00\
                            \x03www\x06google\x04test\x00\x00\x01\x00\x01\
                            \x03www\x08chromium\x04test\x00\x00\x01\x00\x01";
    let mut resp = response_with(response);
    assert!(resp.init_parse_without_query(response.len()));
    let query = query(582, b"\x03www\x06google\x04test\0", dns_protocol::TYPE_A);
    assert!(!resp.init_parse(response.len(), &query));
}

#[test]
fn response_init_parse_without_query() {
    let mut resp = response_with(T0_RESPONSE_DATAGRAM);
    assert!(resp.init_parse_without_query(T0_RESPONSE_DATAGRAM.len()));
    assert!(resp.is_valid());
    assert_eq!(resp.flags(), 0x8180);
    assert_eq!(resp.rcode(), 0);
    assert_eq!(resp.answer_count(), T0_RECORD_COUNT);
    assert_eq!(resp.get_single_qtype(), T0_QTYPE);
    assert_eq!(resp.get_single_dotted_name(), T0_HOST_NAME);

    let mut record = DnsResourceRecord::default();
    let mut parser = resp.parser();
    for _ in 0..T0_RECORD_COUNT {
        assert!(!parser.at_end());
        assert!(parser.read_record(&mut record));
    }
    assert!(parser.at_end());
    assert!(!parser.read_record(&mut record));
}

/// A header with `flags` and no question, and one A record for codereview.chromium.org with TTL 53 s.
fn no_question_response(flags: [u8; 2]) -> Vec<u8> {
    let mut data = vec![0xca, 0xfe, flags[0], flags[1], 0, 0, 0, 1, 0, 0, 0, 0];
    data.extend_from_slice(CODEREVIEW_QNAME);
    data.extend_from_slice(&[
        0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x35, 0x00, 0x04, 0x4a, 0x7d, 0x5f, 0x79,
    ]);
    data
}

#[test]
fn response_init_parse_without_query_no_questions() {
    let response_data = no_question_response([0x81, 0x80]);
    let mut resp = response_with(&response_data);
    assert!(resp.init_parse_without_query(response_data.len()));
    assert_eq!(resp.id(), Some(0xcafe));
    assert_eq!(resp.flags(), 0x8180);
    assert_eq!(resp.rcode(), 0);
    assert_eq!(resp.question_count(), 0);
    assert_eq!(resp.answer_count(), 1);
    assert!(resp.dotted_qnames().is_empty());
    assert!(resp.qtypes().is_empty());

    let mut record = DnsResourceRecord::default();
    let mut parser = resp.parser();
    assert!(!parser.at_end());
    assert!(parser.read_record(&mut record));
    assert_eq!(record.name, b"codereview.chromium.org");
    assert_eq!(record.ttl, 0x00000035);
    assert_eq!(record.type_, dns_protocol::TYPE_A);
    assert!(parser.at_end());
    assert!(!parser.read_record(&mut record));
}

#[test]
fn response_init_parse_without_query_invalid_flags() {
    // Without the required QR bit.
    let response_data = no_question_response([0x01, 0x80]);
    let mut resp = response_with(&response_data);
    assert!(!resp.init_parse_without_query(response_data.len()));
    assert_eq!(resp.id(), Some(0xcafe));
}

#[test]
fn response_init_parse_without_query_two_questions() {
    let mut response_data = vec![
        0xca, 0xfe, 0x81, 0x80, 0x00, 0x02, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00,
    ];
    // Question 1, codereview.chromium.org A IN.
    response_data.extend_from_slice(CODEREVIEW_QNAME);
    response_data.extend_from_slice(&[0x00, 0x01, 0x00, 0x01]);
    // Question 2, codereview2 then a pointer to "chromium.org", A IN.
    response_data.extend_from_slice(b"\x0bcodereview2\xc0\x17\x00\x01\x00\x01");
    // Answer 1, a pointer to question 1's name, A IN, TTL 53 s, 74.125.95.121.
    response_data.extend_from_slice(&[
        0xc0, 0x0c, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x35, 0x00, 0x04, 0x4a, 0x7d, 0x5f,
        0x79,
    ]);
    let mut resp = response_with(&response_data);
    assert!(resp.init_parse_without_query(response_data.len()));
    assert_eq!(resp.flags(), 0x8180);
    assert_eq!(resp.rcode(), 0);
    assert_eq!(resp.question_count(), 2);
    assert_eq!(resp.answer_count(), 1);
    assert_eq!(
        resp.dotted_qnames(),
        [
            b"codereview.chromium.org".to_vec(),
            b"codereview2.chromium.org".to_vec()
        ]
    );
    assert_eq!(resp.qtypes(), [dns_protocol::TYPE_A, dns_protocol::TYPE_A]);

    let mut record = DnsResourceRecord::default();
    let mut parser = resp.parser();
    assert!(!parser.at_end());
    assert!(parser.read_record(&mut record));
    assert_eq!(record.name, b"codereview.chromium.org");
    assert_eq!(record.ttl, 0x35);
    assert_eq!(record.type_, dns_protocol::TYPE_A);
    assert!(parser.at_end());
    assert!(!parser.read_record(&mut record));
}

#[test]
fn response_init_parse_without_query_packet_too_short() {
    let response_data = [0xca, 0xfe, 0x81, 0x80, 0x00, 0x00];
    let mut resp = response_with(&response_data);
    assert!(!resp.init_parse_without_query(response_data.len()));
}

/// ID 581, a standard response with RA and no error, one question and no records.
const ONE_QUESTION_HEADER: &[u8] = b"\x02\x45\x81\x80\x00\x01\x00\x00\x00\x00\x00\x00";

#[test]
fn response_init_parse_allows_question_with_long_name() {
    let (dns_name, _) = build_rfc1034_name(dns_protocol::MAX_NAME_LENGTH);
    let mut response_data = ONE_QUESTION_HEADER.to_vec();
    response_data.extend_from_slice(&dns_name);
    response_data.extend_from_slice(b"\x00\x01\x00\x01");

    let mut resp1 = response_with(&response_data);
    assert!(resp1.init_parse_without_query(response_data.len()));

    let query = query(581, &dns_name, dns_protocol::TYPE_A);
    let mut resp2 = DnsResponse::from_buffer(resp1.io_buffer()[..response_data.len()].to_vec());
    assert!(resp2.init_parse(response_data.len(), &query));
}

/// NAME:WRECK anti-pattern #3. DnsQuery takes no name that long, so InitParse is tried with another valid name.
#[test]
fn response_init_parse_rejects_question_with_too_long_name() {
    let (dns_name, _) = build_rfc1034_name(dns_protocol::MAX_NAME_LENGTH + 1);
    let mut response_data = ONE_QUESTION_HEADER.to_vec();
    response_data.extend_from_slice(&dns_name);
    response_data.extend_from_slice(b"\x00\x01\x00\x01");

    let mut resp = response_with(&response_data);
    assert!(!resp.init_parse_without_query(response_data.len()));
    let query = query(581, b"\x05query\x04test\0", dns_protocol::TYPE_A);
    assert!(!resp.init_parse(response_data.len(), &query));
}

/// A question name running past the end of the response (NAME:WRECK anti-pattern #3).
#[test]
fn response_init_parse_rejects_question_with_nonended_name() {
    let mut response = ONE_QUESTION_HEADER.to_vec();
    response.extend_from_slice(b"\x03www\x06google\x06test");
    let mut resp = response_with(&response);
    assert!(!resp.init_parse_without_query(response.len()));
    let query = query(581, b"\x03www\x06google\x06testtt\0", dns_protocol::TYPE_A);
    assert!(!resp.init_parse(response.len(), &query));
}

/// Fewer questions than the header claims (NAME:WRECK anti-pattern #5).
#[test]
fn response_init_parse_rejects_response_with_missing_questions() {
    let response: &[u8] = b"\x02\x45\x81\x80\x00\x03\x00\x00\x00\x00\x00\x00\
                            \x03www\x06google\x04test\x00\x00\x01\x00\x01\
                            \x03www\x08chromium\x04test\x00\x00\x01\x00\x01";
    let mut resp = response_with(response);
    assert!(!resp.init_parse_without_query(response.len()));
    let query = query(581, b"\x03www\x06google\x04test\0", dns_protocol::TYPE_A);
    assert!(!resp.init_parse(response.len(), &query));
}

/// A response with one question, claiming one answer, two authority and one additional record, followed by the
/// A records of `names` with addresses 192.168.0.1 onwards.
fn claimed_four_records(names: &[&[u8]]) -> Vec<u8> {
    let mut data = b"\x02\x45\x81\x80\x00\x01\x00\x01\x00\x02\x00\x01\
                     \x03www\x06google\x04test\x00\x00\x01\x00\x01"
        .to_vec();
    for (i, name) in names.iter().enumerate() {
        data.extend_from_slice(name);
        data.extend_from_slice(b"\x00\x01\x00\x01\x00\x01\x51\x80\x00\x04\xc0\xa8\x00");
        data.push(u8::try_from(i + 1).expect("a few records"));
    }
    data
}

/// The parser reads no more records than the header claims (NAME:WRECK anti-pattern #5).
#[test]
fn response_parser_limited_to_num_claimed_records() {
    let response = claimed_four_records(&[
        b"\x03www\x06google\x04test\x00",
        b"\x03www\x08chromium\x04test\x00",
        b"\x03www\x07google1\x04test\x00",
        b"\x03www\x09chromium1\x04test\x00",
        b"\x03www\x07google2\x04test\x00",
        b"\x03www\x09chromium2\x04test\x00",
    ]);
    let mut resp1 = response_with(&response);
    assert!(resp1.init_parse_without_query(response.len()));
    let mut parser1 = resp1.parser();
    assert!(parser1.is_valid());
    let mut record1 = DnsResourceRecord::default();
    for _ in 0..4 {
        assert!(parser1.read_record(&mut record1));
    }
    assert!(!parser1.read_record(&mut record1));
    assert!(!parser1.read_record(&mut record1));

    // Again through InitParse.
    let mut resp2 = response_with(&response);
    let query = query(581, b"\x03www\x06google\x04test\0", dns_protocol::TYPE_A);
    assert!(resp2.init_parse(response.len(), &query));
    let mut parser2 = resp2.parser();
    assert!(parser2.is_valid());
    let mut record2 = DnsResourceRecord::default();
    for _ in 0..4 {
        assert!(parser2.read_record(&mut record2));
    }
    assert!(!parser2.read_record(&mut record2));
    assert!(!parser2.read_record(&mut record2));
}

/// The parser reads no record past the end of the input, whatever the header claims (NAME:WRECK anti-pattern
/// #5). The second half repeats InitParseWithoutQuery, as Chrome's test does.
#[test]
fn response_parser_limited_to_buffer_size() {
    let response = claimed_four_records(&[
        b"\x03www\x06google\x04test\x00",
        b"\x03www\x08chromium\x04test\x00",
    ]);
    for _ in 0..2 {
        let mut resp = response_with(&response);
        assert!(resp.init_parse_without_query(response.len()));
        let mut parser = resp.parser();
        assert!(parser.is_valid());
        let mut record = DnsResourceRecord::default();
        assert!(parser.read_record(&mut record));
        assert!(parser.read_record(&mut record));
        assert!(!parser.read_record(&mut record));
        assert!(!parser.read_record(&mut record));
    }
}

/// An IN record for `name` of `type_` with TTL `ttl` owning `rdata`.
fn record(name: &[u8], type_: u16, ttl: u32, rdata: &[u8]) -> DnsResourceRecord<'static> {
    let mut record = DnsResourceRecord {
        name: name.to_vec(),
        type_,
        klass: dns_protocol::CLASS_IN,
        ttl,
        ..Default::default()
    };
    record.set_owned_rdata(rdata);
    record
}

/// DnsResponse's constructor with validation on.
fn build(
    id: u16,
    is_authoritative: bool,
    answers: &[DnsResourceRecord<'_>],
    authority_records: &[DnsResourceRecord<'_>],
    additional_records: &[DnsResourceRecord<'_>],
    query: Option<&DnsQuery>,
    rcode: u8,
) -> DnsResponse {
    DnsResponse::new(
        id,
        is_authoritative,
        answers,
        authority_records,
        additional_records,
        query,
        rcode,
        true,
        true,
    )
}

const WWW_EXAMPLE_COM: &[u8] = b"\x03www\x07example\x03com\x00";
const IPV4_RDATA: &[u8] = &[0xc0, 0xa8, 0x00, 0x01];
const IPV6_RDATA: &[u8] = &[
    0xfd, 0x12, 0x34, 0x56, 0x78, 0x9a, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01,
];

/// The header for ID 0x1234, an authoritative response with `counts` questions, answers, authority and
/// additional records.
fn authoritative_header(counts: [u8; 4]) -> Vec<u8> {
    vec![
        0x12, 0x34, 0x84, 0x00, 0, counts[0], 0, counts[1], 0, counts[2], 0, counts[3],
    ]
}

/// www.example.com A IN, TTL 120 s, 192.168.0.1.
fn www_example_com_a_answer() -> Vec<u8> {
    let mut data = WWW_EXAMPLE_COM.to_vec();
    data.extend_from_slice(&[0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x78, 0x00, 0x04]);
    data.extend_from_slice(IPV4_RDATA);
    data
}

#[test]
fn write_single_a_record_answer() {
    let mut response_data = authoritative_header([0, 1, 0, 0]);
    response_data.extend_from_slice(&www_example_com_a_answer());
    let answers = [record(
        b"www.example.com",
        dns_protocol::TYPE_A,
        120,
        IPV4_RDATA,
    )];
    let response = build(0x1234, true, &answers, &[], &[], None, 0);
    assert!(response.is_valid());
    assert_eq!(response.io_buffer(), response_data);
}

#[test]
fn write_single_a_record_answer_with_final_dot_in_name() {
    let mut response_data = authoritative_header([0, 1, 0, 0]);
    response_data.extend_from_slice(&www_example_com_a_answer());
    // A fully qualified name, with its final dot.
    let answers = [record(
        b"www.example.com.",
        dns_protocol::TYPE_A,
        120,
        IPV4_RDATA,
    )];
    let response = build(0x1234, true, &answers, &[], &[], None, 0);
    assert!(response.is_valid());
    assert_eq!(response.io_buffer(), response_data);
}

/// The response with www.example.com's question and A answer.
fn question_and_a_answer() -> Vec<u8> {
    let mut response_data = authoritative_header([1, 1, 0, 0]);
    response_data.extend_from_slice(WWW_EXAMPLE_COM);
    response_data.extend_from_slice(&[0x00, 0x01, 0x00, 0x01]);
    response_data.extend_from_slice(&www_example_com_a_answer());
    response_data
}

#[test]
fn write_single_a_record_answer_with_question() {
    let dns_name = dotted_name_to_network(b"www.example.com", false).expect("a valid name");
    let mut opt_rdata = OptRecordRdata::new();
    opt_rdata.add_opt(UnknownOpt::create_for_testing(
        255,
        &[0xde, 0xad, 0xbe, 0xef],
    ));
    let query = DnsQuery::new(
        0x1234,
        &dns_name,
        dns_protocol::TYPE_A,
        Some(&opt_rdata),
        PaddingStrategy::None,
    );
    let answers = [record(
        b"www.example.com",
        dns_protocol::TYPE_A,
        120,
        IPV4_RDATA,
    )];
    let response = build(0x1234, true, &answers, &[], &[], Some(&query), 0);
    assert!(response.is_valid());
    assert_eq!(response.io_buffer(), question_and_a_answer());
}

#[test]
fn write_single_answer_with_question_constructed_from_size_inflated_query() {
    let dns_name = dotted_name_to_network(b"www.example.com", false).expect("a valid name");
    // The query, then ten zero octets that inflate its buffer.
    let mut buf = vec![0x12, 0x34, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    buf.extend_from_slice(&dns_name);
    buf.extend_from_slice(&dns_protocol::TYPE_A.to_be_bytes());
    buf.extend_from_slice(&dns_protocol::CLASS_IN.to_be_bytes());
    buf.extend_from_slice(&[0; 10]);
    let buf_size = buf.len();
    let mut query = DnsQuery::from_buffer(buf);
    assert!(query.parse(buf_size));
    let answers = [record(
        b"www.example.com",
        dns_protocol::TYPE_A,
        120,
        IPV4_RDATA,
    )];
    let response = build(0x1234, true, &answers, &[], &[], Some(&query), 0);
    assert!(response.is_valid());
    assert_eq!(response.io_buffer(), question_and_a_answer());
}

#[test]
fn write_single_quad_a_record_answer() {
    let mut response_data = authoritative_header([0, 1, 0, 0]);
    response_data.extend_from_slice(WWW_EXAMPLE_COM);
    response_data.extend_from_slice(&[0x00, 0x1c, 0x00, 0x01, 0x00, 0x00, 0x00, 0x78, 0x00, 0x10]);
    response_data.extend_from_slice(IPV6_RDATA);
    let answers = [record(
        b"www.example.com",
        dns_protocol::TYPE_AAAA,
        120,
        IPV6_RDATA,
    )];
    let response = build(0x1234, true, &answers, &[], &[], None, 0);
    assert!(response.is_valid());
    assert_eq!(response.io_buffer(), response_data);
}

#[test]
fn write_single_a_record_answer_with_question_and_nsec_additional_record() {
    let mut response_data = question_and_a_answer();
    response_data[11] = 1; // One additional record.
    response_data.extend_from_slice(WWW_EXAMPLE_COM);
    // NSEC IN, TTL 120 s, RDLENGTH 5: a pointer to www.example.com, then block 0 of one octet with type A set.
    response_data.extend_from_slice(&[
        0x00, 0x2f, 0x00, 0x01, 0x00, 0x00, 0x00, 0x78, 0x00, 0x05, 0xc0, 0x0c, 0x00, 0x01, 0x40,
    ]);
    let dns_name = dotted_name_to_network(b"www.example.com", false).expect("a valid name");
    let query = query(0x1234, &dns_name, dns_protocol::TYPE_A);
    let answers = [record(
        b"www.example.com",
        dns_protocol::TYPE_A,
        120,
        IPV4_RDATA,
    )];
    let additional_records = [record(
        b"www.example.com",
        dns_protocol::TYPE_NSEC,
        120,
        &[0xc0, 0x0c, 0x00, 0x01, 0x40],
    )];
    let response = build(
        0x1234,
        true,
        &answers,
        &[],
        &additional_records,
        Some(&query),
        0,
    );
    assert!(response.is_valid());
    assert_eq!(response.io_buffer(), response_data);
}

#[test]
fn write_two_answers_with_a_and_quad_a_records() {
    let mut response_data = authoritative_header([0, 2, 0, 0]);
    response_data.extend_from_slice(&www_example_com_a_answer());
    response_data.extend_from_slice(b"\x07example\x03org\x00");
    response_data.extend_from_slice(&[0x00, 0x1c, 0x00, 0x01, 0x00, 0x00, 0x00, 0x3c, 0x00, 0x10]);
    response_data.extend_from_slice(IPV6_RDATA);
    let answers = [
        record(b"www.example.com", dns_protocol::TYPE_A, 120, IPV4_RDATA),
        record(b"example.org", dns_protocol::TYPE_AAAA, 60, IPV6_RDATA),
    ];
    let response = build(0x1234, true, &answers, &[], &[], None, 0);
    assert!(response.is_valid());
    assert_eq!(response.io_buffer(), response_data);
}

#[test]
fn write_answer_with_authority_record() {
    let mut response_data = authoritative_header([0, 0, 1, 0]);
    response_data[1] = 0x35; // ID 0x1235.
    response_data.extend_from_slice(&www_example_com_a_answer());
    let authority_records = [record(
        b"www.example.com",
        dns_protocol::TYPE_A,
        120,
        IPV4_RDATA,
    )];
    let response = build(0x1235, true, &[], &authority_records, &[], None, 0);
    assert!(response.is_valid());
    assert_eq!(response.io_buffer(), response_data);
}

#[test]
fn write_answer_with_rcode() {
    // ID 0x1212, a response with a non-existent domain.
    let response_data = [0x12, 0x12, 0x80, 0x03, 0, 0, 0, 0, 0, 0, 0, 0];
    let response = build(
        0x1212,
        false,
        &[],
        &[],
        &[],
        None,
        dns_protocol::RCODE_NXDOMAIN,
    );
    assert!(response.is_valid());
    assert_eq!(response.io_buffer(), response_data);
    assert_eq!(response.rcode(), dns_protocol::RCODE_NXDOMAIN);
}

/// A CNAME answers any question.
#[test]
fn write_aaaa_question_and_cname_answer() {
    let dns_name = dotted_name_to_network(b"www.example.com", false).expect("a valid name");
    let answers = [record(
        b"www.example.com",
        dns_protocol::TYPE_CNAME,
        120,
        &dns_name,
    )];
    let query = query(114, &dns_name, dns_protocol::TYPE_AAAA);
    let response = build(114, true, &answers, &[], &[], Some(&query), 0);
    assert!(response.is_valid());
}

#[test]
fn write_written_response_can_be_parsed() {
    let answer = record(b"www.example.com", dns_protocol::TYPE_A, 120, IPV4_RDATA);
    let additional_record = record(
        b"www.example.com",
        dns_protocol::TYPE_NSEC,
        120,
        &[0xc0, 0x0c, 0x00, 0x01, 0x04],
    );
    let response = build(
        0x1234,
        true,
        std::slice::from_ref(&answer),
        &[],
        std::slice::from_ref(&additional_record),
        None,
        0,
    );
    assert!(response.is_valid());
    assert_eq!(response.id(), Some(0x1234));
    assert_eq!(response.answer_count(), 1);
    assert_eq!(response.additional_answer_count(), 1);
    let mut parser = response.parser();
    let mut parsed_record = DnsResourceRecord::default();
    for expected in [&answer, &additional_record] {
        assert!(parser.read_record(&mut parsed_record));
        assert_eq!(parsed_record.name, expected.name);
        assert_eq!(parsed_record.type_, expected.type_);
        assert_eq!(parsed_record.klass, expected.klass);
        assert_eq!(parsed_record.ttl, expected.ttl);
        assert_eq!(parsed_record.rdata, expected.rdata);
        assert!(!parsed_record.owns_rdata());
    }
}

#[test]
fn write_create_empty_no_data_response() {
    let response = DnsResponse::create_empty_no_data_response(
        4,
        true,
        b"\x04name\x04test\x00",
        dns_protocol::TYPE_A,
    );
    assert!(response.is_valid());
    assert_eq!(response.id(), Some(4));
    assert_ne!(response.flags() & dns_protocol::FLAG_AA, 0);
    assert_eq!(response.question_count(), 1);
    assert_eq!(response.answer_count(), 0);
    assert_eq!(response.authority_count(), 0);
    assert_eq!(response.additional_answer_count(), 0);
    assert_eq!(response.qtypes(), [dns_protocol::TYPE_A]);
    assert_eq!(response.dotted_qnames(), [b"name.test".to_vec()]);
}

#[test]
fn write_opt_record_with_root_name_field() {
    let response_data: &[u8] = &[
        0x00, 0x01, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, //
        0x00, // NAME is the root domain.
        0x00, 0x29, // TYPE is OPT.
        0x10, 0x00, // CLASS is the max UDP payload size, 4096.
        0x00, 0x00, 0x00, 0x00, // TTL, the extended RCODE and flags.
        0x00, 0x04, 0xDE, 0xAD, 0xBE, 0xEF,
    ];
    let opt_record = build_test_opt_record(0x1000, 0, &[0xDE, 0xAD, 0xBE, 0xEF]);
    let response = build(0x0001, false, &[], &[], &[opt_record], None, 0);
    assert!(response.is_valid());
    assert_eq!(response.io_buffer(), response_data);
}

/// A malformed parse leaves nothing behind for a later one to add to.
#[test]
fn response_malformed_then_valid_no_tail_accumulated() {
    let malformed_response: &[u8] = &[
        0x00, 0x00, 0x81, 0x80, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, //
        0x04, b'n', b'a', b'm', b'e', 0x04, b't', b'e', b's', b't', 0x00, 0x00, 0x01, 0x00, 0x01,
        // Q2: no root label, type or class.
        0x03, b'b', b'a', b'd',
    ];
    let valid_response: &[u8] = &[
        0x00, 0x01, 0x81, 0x80, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, //
        0x04, b'n', b'a', b'm', b'e', 0x04, b't', b'e', b's', b't', 0x00, 0x00, 0x01, 0x00, 0x01,
    ];
    let buffer_capacity = malformed_response.len().max(valid_response.len());
    let mut buffer = vec![0u8; buffer_capacity];
    buffer[..malformed_response.len()].copy_from_slice(malformed_response);
    let mut response = DnsResponse::from_buffer(buffer[..malformed_response.len()].to_vec());
    assert!(!response.is_valid());

    response.io_buffer_mut()[..valid_response.len()].copy_from_slice(valid_response);
    assert!(response.init_parse_without_query(valid_response.len()));
    assert!(response.is_valid());
    assert_eq!(response.qtypes(), [dns_protocol::TYPE_A]);
    assert_eq!(response.dotted_qnames(), [b"name.test".to_vec()]);
}

#[test]
fn resource_record_no_dangling_ptr_on_move_assignment() {
    let mut record1 = DnsResourceRecord::default();
    record1.set_owned_rdata(&[1, 2, 3, 4]);
    let mut record2 = DnsResourceRecord::default();
    assert!(record2.rdata.is_empty());
    record2 = record1;
    assert!(matches!(&record2.rdata, Cow::Owned(rdata) if *rdata == [1, 2, 3, 4]));
    drop(record2);
}

#[test]
fn resource_record_no_dangling_ptr_on_move_constructor() {
    let mut record1 = DnsResourceRecord::default();
    record1.set_owned_rdata(&[1, 2, 3, 4]);
    let record2 = record1;
    assert!(record2.owns_rdata());
    assert_eq!(*record2.rdata, [1, 2, 3, 4]);
}
