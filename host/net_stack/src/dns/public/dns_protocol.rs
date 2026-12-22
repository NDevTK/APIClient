//! net/dns/public/dns_protocol.h at 159.0.8154.112: the DNS and mDNS protocols' constants (RFC 1035 §4.1 Format,
//! RFC 6762 Multicast DNS, and the IANA DNS parameters registries).

pub const DEFAULT_PORT: u16 = 53;
/// RFC 6762.
pub const DEFAULT_PORT_MULTICAST: u16 = 5353;
pub const MDNS_MULTICAST_GROUP_IPV4: &str = "224.0.0.251";
pub const MDNS_MULTICAST_GROUP_IPV6: &str = "FF02::FB";

/// The header (RFC 1035 §4.1.1 Header section format), its fields in host order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Header {
    pub id: u16,
    pub flags: u16,
    pub qdcount: u16,
    pub ancount: u16,
    pub nscount: u16,
    pub arcount: u16,
}

/// sizeof(Header): the header's size on the wire.
pub const HEADER_SIZE: usize = 12;

pub const LABEL_MASK: u8 = 0xc0;
pub const LABEL_POINTER: u8 = 0xc0;
pub const LABEL_DIRECT: u8 = 0x0;
pub const OFFSET_MASK: u16 = 0x3fff;

/// RFC 6762 §10.2 Announcements to Flush Outdated Cache Entries: mDNS's top class bit is the cache-flush bit.
pub const MDNS_CLASS_MASK: u16 = 0x7FFF;

/// RFC 1035 §3.1 Name space definitions: a name's wire form is at most 255 octets. Chrome reads the limit as RFC
/// 6762 Appendix C (Design Rationale for Maximum Multicast DNS Name Length) does, not counting the terminating
/// zero-length label, in all parsing.
pub const MAX_NAME_LENGTH: usize = 255;
/// The most characters a name in dotted form holds: MAX_NAME_LENGTH less the first length byte.
pub const MAX_CHAR_NAME_LENGTH: u16 = 254;
/// RFC 1035 §2.3.4 Size limits: a label is at most 63 octets.
pub const MAX_LABEL_LENGTH: usize = 63;
/// RFC 1035 §4.2.1 UDP usage: a message over UDP is at most 512 bytes.
pub const MAX_UDP_SIZE: usize = 512;
/// RFC 6762 §17 Multicast DNS Message Size: a message over the local link is under 9000 bytes.
pub const MAX_MULTICAST_SIZE: usize = 9000;
/// RFC 1035 §4.1.3 Resource record format: TYPE, CLASS, TTL and RDLENGTH.
pub const RESOURCE_RECORD_SIZE_IN_BYTES_WITHOUT_NAME_AND_RDATA: usize = 10;

pub const CLASS_IN: u16 = 1;
/// RFC 6762 §10.2's cache-flush bit.
pub const FLAG_CACHE_FLUSH: u16 = 0x8000;

pub const TYPE_A: u16 = 1;
pub const TYPE_CNAME: u16 = 5;
pub const TYPE_SOA: u16 = 6;
pub const TYPE_PTR: u16 = 12;
pub const TYPE_TXT: u16 = 16;
pub const TYPE_AAAA: u16 = 28;
pub const TYPE_SRV: u16 = 33;
pub const TYPE_OPT: u16 = 41;
pub const TYPE_NSEC: u16 = 47;
pub const TYPE_HTTPS: u16 = 65;
pub const TYPE_ANY: u16 = 255;

pub const RCODE_NOERROR: u8 = 0;
pub const RCODE_FORMERR: u8 = 1;
pub const RCODE_SERVFAIL: u8 = 2;
pub const RCODE_NXDOMAIN: u8 = 3;
pub const RCODE_NOTIMP: u8 = 4;
pub const RCODE_REFUSED: u8 = 5;

pub const EDNS_PADDING: u16 = 12;
pub const EDNS_EXTENDED_DNS_ERROR: u16 = 15;

pub const FLAG_RESPONSE: u16 = 0x8000;
/// Authoritative Answer, a response flag.
pub const FLAG_AA: u16 = 0x400;
/// Recursion Desired, a query flag.
pub const FLAG_RD: u16 = 0x100;
/// Truncated, a server flag.
pub const FLAG_TC: u16 = 0x200;

/// SVCB and HTTPS SvcParamKeys, with the values of draft-ietf-dnsop-svcb-https-08, which Chrome cites.
pub const HTTPS_SERVICE_PARAM_KEY_MANDATORY: u16 = 0;
pub const HTTPS_SERVICE_PARAM_KEY_ALPN: u16 = 1;
pub const HTTPS_SERVICE_PARAM_KEY_NO_DEFAULT_ALPN: u16 = 2;
pub const HTTPS_SERVICE_PARAM_KEY_PORT: u16 = 3;
pub const HTTPS_SERVICE_PARAM_KEY_IPV4_HINT: u16 = 4;
pub const HTTPS_SERVICE_PARAM_KEY_ECH_CONFIG: u16 = 5;
pub const HTTPS_SERVICE_PARAM_KEY_IPV6_HINT: u16 = 6;
pub const HTTPS_SERVICE_PARAM_KEY_TRUST_ANCHOR_IDS: u16 = 13930;
/// The default ALPN of HTTPS records (draft-ietf-dnsop-svcb-https-08, as Chrome cites it).
pub const HTTPS_SERVICE_DEFAULT_ALPN: &str = "http/1.1";
