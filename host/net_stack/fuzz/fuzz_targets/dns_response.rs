//! net/dns/dns_response_fuzzer.cc's checks over DnsResponse: InitParseWithoutQuery over a response, then, when
//! the rest of the input parses as a query, InitParse of the same response against it, and the empty response
//! the writer builds for that query. The input is a big-endian two-byte length, that many octets of response
//! (fewer if the input ends), then the query; Chrome's FuzzedDataProvider split is not ported, as the split is
//! the harness's and not the parser's.
//!
//! Nothing panics. A valid response has an ID and a name and type per question, its parser's offset grows with
//! each record it reads and it reads nothing after the first failure; matched against a query, the response
//! has that query's ID, name and type.

#![no_main]

use apiclient_net_stack::dns::dns_names_util::network_to_dotted_name;
use apiclient_net_stack::dns::dns_query::DnsQuery;
use apiclient_net_stack::dns::dns_response::{DnsResourceRecord, DnsResponse};
use apiclient_net_stack::dns::public::dns_protocol;

use libfuzzer_sys::fuzz_target;

/// ValidateParsedResponse.
fn validate_parsed_response(response: &DnsResponse, packet: &[u8], query: Option<&DnsQuery>) {
    assert_eq!(response.io_buffer(), packet);
    assert_eq!(response.io_buffer_size(), packet.len());
    let _ = response.id();
    if !response.is_valid() {
        return;
    }
    assert!(response.id().is_some());
    let _ = (response.flags(), response.rcode());
    assert_eq!(response.dotted_qnames().len(), response.question_count());
    assert_eq!(response.qtypes().len(), response.question_count());
    if response.question_count() == 1 {
        let _ = (
            response.get_single_dotted_name(),
            response.get_single_qtype(),
        );
    }
    let _ = (
        response.answer_count(),
        response.authority_count(),
        response.additional_answer_count(),
    );

    let mut parser = response.parser();
    let mut last_offset = 0;
    loop {
        let mut record = DnsResourceRecord::default();
        let success = parser.read_record(&mut record);
        assert!(!success || parser.get_offset() > last_offset);
        last_offset = parser.get_offset();
        if !success {
            break;
        }
    }
    for _ in 0..10 {
        assert!(!parser.read_record(&mut DnsResourceRecord::default()));
    }

    if let Some(query) = query {
        assert_eq!(response.question_count(), 1);
        assert_eq!(response.id(), Some(query.id()));
        let dotted_qname =
            network_to_dotted_name(query.qname(), true).expect("a matched query's name");
        assert_eq!(response.get_single_dotted_name(), dotted_qname);
        assert_eq!(response.get_single_qtype(), query.qtype());
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((length, rest)) = data.split_first_chunk::<2>() else {
        return;
    };
    let (response_packet, query_packet) =
        rest.split_at(usize::from(u16::from_be_bytes(*length)).min(rest.len()));

    let mut received_response = DnsResponse::from_buffer(response_packet.to_vec());
    received_response.init_parse_without_query(response_packet.len());
    validate_parsed_response(&received_response, response_packet, None);

    let mut query = DnsQuery::from_buffer(query_packet.to_vec());
    if !query.parse(query_packet.len()) {
        return;
    }
    let mut received_response_with_query = DnsResponse::from_buffer(response_packet.to_vec());
    received_response_with_query.init_parse(response_packet.len(), &query);
    validate_parsed_response(&received_response_with_query, response_packet, Some(&query));

    let response = DnsResponse::new(
        query.id(),
        true,
        &[],
        &[],
        &[],
        Some(&query),
        dns_protocol::RCODE_NOERROR,
        true,
        true,
    );
    let _ = response.io_buffer();
});
