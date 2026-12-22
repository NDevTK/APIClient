//! net/dns/dns_hosts.cc at 159.0.8154.112: ParseHosts, the hosts file's contents as a map from a canonical name
//! and family to the first address listed for it. Reading the file (DnsHostsFileParser) is the caller's: this
//! crate does no I/O.

use std::collections::HashMap;

use crate::base::address_family::AddressFamily;
use crate::base::ip_address::IpAddress;
use crate::base::url_util::{canonicalize_host, is_canonicalized_host_compliant};
use crate::url::url_canon_ip::{CanonHostInfo, Family};

/// DnsHostsKey: a canonical host name and the family of its address.
pub type DnsHostsKey = (Vec<u8>, AddressFamily);

/// DnsHosts.
pub type DnsHosts = HashMap<DnsHostsKey, IpAddress>;

/// DnsHostsParser: a source of hosts for DnsConfigService's HostsReader. ParseHosts fills `dns_hosts` and answers
/// whether it could; DnsHostsFileParser, which reads the machine's file, is the zone's.
pub trait DnsHostsParser: Send {
    fn parse_hosts(&self, dns_hosts: &mut DnsHosts) -> bool;
}

/// ParseHostsCommaMode: whether a comma is part of a name (Linux) or separates names (macOS).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseHostsCommaMode {
    CommaIsToken,
    CommaIsWhitespace,
}

/// HostsParser: the file's tokens, an address first on each line, then names. A position past the end, as
/// std::string::npos, is None.
struct HostsParser<'a> {
    text: &'a [u8],
    pos: Option<usize>,
    token: &'a [u8],
    token_is_ip: bool,
    comma_mode: ParseHostsCommaMode,
}

/// find_first_of or find_first_not_of from `pos`.
fn find(text: &[u8], pos: usize, set: &[u8], in_set: bool) -> Option<usize> {
    text[pos..]
        .iter()
        .position(|c| set.contains(c) == in_set)
        .map(|at| pos + at)
}

impl<'a> HostsParser<'a> {
    fn new(text: &'a [u8], comma_mode: ParseHostsCommaMode) -> Self {
        Self {
            text,
            pos: Some(0),
            token: &[],
            token_is_ip: false,
            comma_mode,
        }
    }

    /// Advance: whether another token follows. A token is an address when it is the input's first or follows
    /// a line break this call passed.
    fn advance(&mut self) -> bool {
        let mut next_is_ip = self.pos == Some(0);
        while let Some(pos) = self.pos.filter(|&pos| pos < self.text.len()) {
            match self.text[pos] {
                b' ' | b'\t' => self.skip_whitespace(),
                b'\r' | b'\n' => {
                    next_is_ip = true;
                    self.pos = Some(pos + 1);
                }
                b'#' => self.skip_rest_of_line(),
                b',' if self.comma_mode == ParseHostsCommaMode::CommaIsWhitespace => {
                    self.skip_whitespace()
                }
                _ => {
                    self.skip_token();
                    let token_end = self.pos.unwrap_or(self.text.len());
                    self.token = &self.text[pos..token_end];
                    self.token_is_ip = next_is_ip;
                    return true;
                }
            }
        }
        false
    }

    /// SkipRestOfLine: to the line's break, which is the next token's start.
    fn skip_rest_of_line(&mut self) {
        self.pos = self.pos.and_then(|pos| find(self.text, pos, b"\n", true));
    }

    fn skip_token(&mut self) {
        let set: &[u8] = match self.comma_mode {
            ParseHostsCommaMode::CommaIsToken => b" \t\n\r#",
            ParseHostsCommaMode::CommaIsWhitespace => b" ,\t\n\r#",
        };
        self.pos = self.pos.and_then(|pos| find(self.text, pos, set, true));
    }

    fn skip_whitespace(&mut self) {
        let set: &[u8] = match self.comma_mode {
            ParseHostsCommaMode::CommaIsToken => b" \t",
            ParseHostsCommaMode::CommaIsWhitespace => b" ,\t",
        };
        self.pos = self.pos.and_then(|pos| find(self.text, pos, set, false));
    }
}

/// ParseHostsWithCommaMode: each name after a line's address, canonicalized; the first address for a name and
/// family counts. A line whose address does not parse is skipped, and so is a name that canonicalizes to an
/// address, is broken, or is not a compliant host.
pub fn parse_hosts_with_comma_mode(
    contents: &[u8],
    dns_hosts: &mut DnsHosts,
    comma_mode: ParseHostsCommaMode,
) {
    let mut ip_text: &[u8] = &[];
    let mut ip = IpAddress::default();
    let mut family = AddressFamily::Ipv4;
    let mut parser = HostsParser::new(contents, comma_mode);
    while parser.advance() {
        if parser.token_is_ip {
            let new_ip_text = parser.token;
            // An address repeated from the line above is not parsed again.
            if new_ip_text != ip_text {
                match IpAddress::from_ip_literal(new_ip_text) {
                    Some(new_ip) => {
                        ip_text = new_ip_text;
                        family = if new_ip.is_ipv4() {
                            AddressFamily::Ipv4
                        } else {
                            AddressFamily::Ipv6
                        };
                        ip = new_ip;
                    }
                    None => parser.skip_rest_of_line(),
                }
            }
        } else {
            let mut canonicalization_info = CanonHostInfo::default();
            let canonicalized_host = canonicalize_host(parser.token, &mut canonicalization_info);
            if canonicalization_info.family != Family::Neutral {
                continue;
            }
            if !is_canonicalized_host_compliant(&canonicalized_host) {
                continue;
            }
            let mapped_ip = dns_hosts.entry((canonicalized_host, family)).or_default();
            if mapped_ip.is_empty() {
                *mapped_ip = ip.clone();
            }
        }
    }
}

/// ParseHosts, with Linux's comma mode: a comma is part of a name.
pub fn parse_hosts(contents: &[u8], dns_hosts: &mut DnsHosts) {
    parse_hosts_with_comma_mode(contents, dns_hosts, ParseHostsCommaMode::CommaIsToken);
}
