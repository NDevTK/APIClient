//! Chromium net/base/host_port_pair.h at 159.0.8154.112: a host and a port, the server a connection is for.

/// HostPortPair. An IPv6 literal host is held without its brackets. Ordered by port, then host, as the C++
/// class's defaulted comparison orders its members.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HostPortPair {
    port: u16,
    host: String,
}

impl HostPortPair {
    pub fn new(host: &str, port: u16) -> Self {
        debug_assert!(
            !host.starts_with('['),
            "HostPortPair holds an IPv6 literal without its brackets, not {host:?}"
        );
        Self {
            port,
            host: host.to_owned(),
        }
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}

/// ToString: `host:port`, an IPv6 literal bracketed (HostForURL).
impl std::fmt::Display for HostPortPair {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.host.contains(':') {
            write!(f, "[{}]:{}", self.host, self.port)
        } else {
            write!(f, "{}:{}", self.host, self.port)
        }
    }
}
