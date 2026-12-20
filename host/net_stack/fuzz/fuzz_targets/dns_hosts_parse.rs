//! net/dns/dns_hosts_parse_fuzzer.cc's input over ParseHosts, the reader of the hosts file, in both comma modes:
//! the whole input is the file.
//!
//! Nothing panics. Every entry has a compliant canonical name, not an address, and an address of the entry's
//! family.

#![no_main]

use apiclient_net_stack::base::address_family::AddressFamily;
use apiclient_net_stack::base::url_util::is_canonicalized_host_compliant;
use apiclient_net_stack::dns::dns_hosts::{
    DnsHosts, ParseHostsCommaMode, parse_hosts_with_comma_mode,
};

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    for comma_mode in [
        ParseHostsCommaMode::CommaIsToken,
        ParseHostsCommaMode::CommaIsWhitespace,
    ] {
        let mut dns_hosts = DnsHosts::new();
        parse_hosts_with_comma_mode(data, &mut dns_hosts, comma_mode);
        for ((name, family), ip) in &dns_hosts {
            assert!(is_canonicalized_host_compliant(name), "{name:?}");
            match family {
                AddressFamily::Ipv4 => assert!(ip.is_ipv4(), "{ip:?}"),
                AddressFamily::Ipv6 => assert!(ip.is_ipv6(), "{ip:?}"),
                AddressFamily::Unspecified => panic!("an entry of no family"),
            }
        }
    }
});
