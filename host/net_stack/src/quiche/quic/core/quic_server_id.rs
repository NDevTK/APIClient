//! quiche/quic/core/quic_server_id.cc at ac027f30: the id a QUIC session and its cached crypto state are known
//! by, a host and port, and the cache key that orders and compares them.

use crate::url::third_party::mozilla::url_parse::{
    Component, ParserMode, parse_authority, parse_port,
};

/// QuicServerId. Its order is (port, host, cache key), as operator< ties them.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct QuicServerId {
    host: String,
    port: u16,
    /// The key ordering, equality and hashing read.
    cache_key: String,
}

impl QuicServerId {
    /// ParseFromHostPortString: "host:port" and nothing more or less, the port above 0.
    pub fn parse_from_host_port_string(host_port_string: &str) -> Option<QuicServerId> {
        let spec = host_port_string.as_bytes();
        let mut username_component = Component::default();
        let mut password_component = Component::default();
        let mut host_component = Component::default();
        let mut port_component = Component::default();
        // quiche_googleurl's ParseAuthority over a char pointer parses as a special URL's authority.
        parse_authority(
            spec,
            Component::whole(spec),
            ParserMode::SpecialUrl,
            &mut username_component,
            &mut password_component,
            &mut host_component,
            &mut port_component,
        );
        if username_component.is_valid()
            || password_component.is_valid()
            || !host_component.is_nonempty()
            || !port_component.is_nonempty()
        {
            return None;
        }
        let begin = usize::try_from(host_component.begin)
            .expect("a component that is there starts in the spec");
        let hostname = &host_port_string[begin..host_component.checked_end()];
        // A negative port is invalid or unspecified; port 0 is reserved and refused too.
        let parsed_port_number = parse_port(spec, port_component);
        if parsed_port_number <= 0 {
            return None;
        }
        let port = u16::try_from(parsed_port_number).expect("ParsePort answers at most 65535");
        Some(QuicServerId::new(hostname, port))
    }

    /// QuicServerId(host, port): the cache key is "host:port".
    pub fn new(host: &str, port: u16) -> Self {
        Self::with_cache_key(host, port, &format!("{host}:{port}"))
    }

    pub fn with_cache_key(host: &str, port: u16, cache_key: &str) -> Self {
        Self {
            host: host.to_owned(),
            port,
            cache_key: cache_key.to_owned(),
        }
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// cache_key: the key SessionCache retrieves the cached session by.
    pub fn cache_key(&self) -> &str {
        &self.cache_key
    }

    /// ToHostPortString: "host:port", an IPv6 literal always in brackets.
    pub fn to_host_port_string(&self) -> String {
        format!("{}:{}", self.get_host_with_ipv6_brackets(), self.port)
    }

    /// GetHostWithoutIpv6Brackets: the host without the brackets around an IPv6 literal.
    pub fn get_host_without_ipv6_brackets(&self) -> &str {
        if self.host.len() > 2 && self.host.starts_with('[') && self.host.ends_with(']') {
            &self.host[1..self.host.len() - 1]
        } else {
            &self.host
        }
    }

    /// GetHostWithIpv6Brackets: an IPv6 literal host wrapped in brackets if it is not already.
    pub fn get_host_with_ipv6_brackets(&self) -> String {
        if !self.host.contains(':')
            || self.host.len() <= 2
            || (self.host.starts_with('[') && self.host.ends_with(']'))
        {
            self.host.clone()
        } else {
            format!("[{}]", self.host)
        }
    }
}

impl Default for QuicServerId {
    /// QuicServerId(): the empty host and port 0.
    fn default() -> Self {
        Self::new("", 0)
    }
}

impl Ord for QuicServerId {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.port, &self.host, &self.cache_key).cmp(&(other.port, &other.host, &other.cache_key))
    }
}

impl PartialOrd for QuicServerId {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
