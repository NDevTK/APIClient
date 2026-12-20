//! net/dns/nsswitch_reader_fuzzer.cc's input over NsswitchReader's parse: the whole input is nsswitch.conf.
//!
//! Nothing panics, and the parser's debug assertions hold. An empty file reads as "files dns".

#![no_main]

use apiclient_net_stack::dns::nsswitch_reader::{Service, parse_hosts};

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let services = parse_hosts(data);
    if data.is_empty() {
        let names: Vec<Service> = services.iter().map(|spec| spec.service).collect();
        assert_eq!(names, [Service::Files, Service::Dns]);
    }
});
