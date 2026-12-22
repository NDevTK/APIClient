//! net/dns/dns_hosts_unittest.cc at 159.0.8154.112, case for case. The histogram expectations are not ported:
//! the stack records no UMA. ParseHosts_CommaModeByPlatform is the Linux arm. The nine HostsParser_* cases are
//! the rows of hosts_parser_cases.

use super::dns_hosts::{DnsHosts, ParseHostsCommaMode, parse_hosts, parse_hosts_with_comma_mode};
use crate::base::address_family::AddressFamily;
use crate::base::ip_address::IpAddress;

/// PopulateExpectedHosts.
fn expected_hosts(entries: &[(&str, AddressFamily, &str)]) -> DnsHosts {
    let mut expected = DnsHosts::new();
    for &(host, family, ip) in entries {
        let ip = IpAddress::from_ip_literal(ip.as_bytes()).expect("a literal");
        let size = if family == AddressFamily::Ipv4 { 4 } else { 16 };
        assert_eq!(ip.bytes().len(), size);
        assert!(
            expected
                .insert((host.as_bytes().to_vec(), family), ip)
                .is_none()
        );
    }
    expected
}

fn parsed(contents: &str) -> DnsHosts {
    let mut hosts = DnsHosts::new();
    parse_hosts(contents.as_bytes(), &mut hosts);
    hosts
}

#[test]
fn parse_hosts_test() {
    let contents = concat!(
        "127.0.0.1       localhost # standard\n",
        "\n",
        "1.0.0.1 localhost # ignored, first hit above\n",
        "fe00::x example company # ignored, malformed IPv6\n",
        "1.0.0.300 company # ignored, malformed IPv4\n",
        "1.0.0.1 # ignored, missing hostname\n",
        "1.0.0.1\t CoMpANy # normalized to 'company' \n",
        "::1\tlocalhost ip6-localhost ip6-loopback # comment # within a comment\n",
        "\t fe00::0 ip6-localnet\r\n",
        "2048::2 example\n",
        "2048::1 company example # ignored for 'example' \n",
        "127.0.0.1 cache1\n",
        "127.0.0.1 cache2 # should reuse parsed IP\n",
        "256.0.0.0 cache3 # bogus IP should not clear parsed IP cache\n",
        "127.0.0.1 cache4 # should still be reused\n",
        "127.0.0.2 cache5\n",
        "127.0.0.3 .foo # entries with leading dot are ignored\n",
        "127.0.0.3 . # just a dot is ignored\n",
        "127.0.0.4 bar. # trailing dot is allowed, for now\n",
        "gibberish\n",
        "127.0.0.5 fóó.test # canonicalizes to 'xn--f-vgaa.test' due to RFC3490\n",
        "127.0.0.6 127.0.0.1 # ignore IP host\n",
        "2048::3 [::1] # ignore IP host",
    );
    use AddressFamily::{Ipv4, Ipv6};
    let expected = expected_hosts(&[
        ("localhost", Ipv4, "127.0.0.1"),
        ("company", Ipv4, "1.0.0.1"),
        ("localhost", Ipv6, "::1"),
        ("ip6-localhost", Ipv6, "::1"),
        ("ip6-loopback", Ipv6, "::1"),
        ("ip6-localnet", Ipv6, "fe00::0"),
        ("company", Ipv6, "2048::1"),
        ("example", Ipv6, "2048::2"),
        ("cache1", Ipv4, "127.0.0.1"),
        ("cache2", Ipv4, "127.0.0.1"),
        ("cache4", Ipv4, "127.0.0.1"),
        ("cache5", Ipv4, "127.0.0.2"),
        ("bar.", Ipv4, "127.0.0.4"),
        ("xn--f-vgaa.test", Ipv4, "127.0.0.5"),
    ]);
    assert_eq!(parsed(contents), expected);
}

#[test]
fn parse_hosts_comma_is_token() {
    let mut actual_hosts = DnsHosts::new();
    parse_hosts_with_comma_mode(
        b"127.0.0.1 comma1,comma2",
        &mut actual_hosts,
        ParseHostsCommaMode::CommaIsToken,
    );
    assert!(actual_hosts.is_empty());
}

#[test]
fn parse_hosts_comma_is_whitespace() {
    let expected = expected_hosts(&[
        ("comma1", AddressFamily::Ipv4, "127.0.0.1"),
        ("comma2", AddressFamily::Ipv4, "127.0.0.1"),
    ]);
    let mut actual_hosts = DnsHosts::new();
    parse_hosts_with_comma_mode(
        b"127.0.0.1 comma1,comma2",
        &mut actual_hosts,
        ParseHostsCommaMode::CommaIsWhitespace,
    );
    assert_eq!(actual_hosts, expected);
}

#[test]
fn parse_hosts_comma_mode_by_platform() {
    assert!(parsed("127.0.0.1 comma1,comma2").is_empty());
}

#[test]
fn hosts_parser_cases() {
    for (contents, size) in [
        ("", 0),
        (" ", 0),
        ("127.0.0.1 localhost", 1),
        ("127.0.0.1 localhost ", 1),
        ("127.0.0.1 localhost # comment", 1),
        ("127.0.0.1 localhost\n", 1),
        ("127.0.0.1 localhost\n\n", 1),
        ("127.0.0.1 localhost\n ", 1),
        ("127.0.0.1 localhost\ntoken", 1),
    ] {
        assert_eq!(parsed(contents).len(), size, "{contents:?}");
    }
}
