//! net/dns/dns_query_parse_fuzzer.cc's input over DnsQuery::Parse: the whole input is the packet.
//!
//! Nothing panics. A query that parses holds one question whose name is a wire-form name of at most
//! MAX_NAME_LENGTH octets before its root label, and its accessors read the packet's own bytes: the ID, the
//! question after the header, and the type after the name.

#![no_main]

use apiclient_net_stack::dns::dns_query::DnsQuery;
use apiclient_net_stack::dns::public::dns_protocol::{HEADER_SIZE, MAX_NAME_LENGTH};

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut query = DnsQuery::from_buffer(data.to_vec());
    if !query.parse(data.len()) {
        return;
    }
    let qname = query.qname();
    assert!(qname.len() <= MAX_NAME_LENGTH + 1, "{qname:x?}");
    assert_eq!(qname.last(), Some(&0));
    assert_eq!(query.id(), u16::from_be_bytes([data[0], data[1]]));
    assert_eq!(
        query.question(),
        &data[HEADER_SIZE..HEADER_SIZE + query.question_size()]
    );
    let at = HEADER_SIZE + qname.len();
    assert_eq!(query.qtype(), u16::from_be_bytes([data[at], data[at + 1]]));
});
