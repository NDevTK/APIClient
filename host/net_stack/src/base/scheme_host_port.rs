//! Chromium url/scheme_host_port.cc at 159.0.8154.112: the (scheme, host, port) tuple of a URL with a standard
//! scheme, the network authority a connection or a server's properties are keyed by. It is not an origin: an
//! invalid tuple stands for every URL that has none, and invalid tuples equal each other.

use std::fmt;

use url::{Host, Url, default_port};

/// SchemeHostPort. The fields are in the order Chrome declares them, the port first, so the derived order is
/// its defaulted operator<=>.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SchemeHostPort {
    port: u16,
    scheme: String,
    host: String,
}

/// IsValidInput of a scheme with a host and a port: `host` is what host canonicalization of it gives.
fn is_canonical_host(host: &str) -> bool {
    Host::of_name(host.as_bytes()).is_some_and(|canonical| canonical.to_string() == host)
}

impl SchemeHostPort {
    /// SchemeHostPort(scheme, host, port): the tuple, or the invalid one where the scheme is none this stack
    /// speaks or `host` is no canonical one.
    pub fn new(scheme: &str, host: &str, port: u16) -> Self {
        if default_port(scheme).is_none() || !is_canonical_host(host) {
            return Self::default();
        }
        Self {
            port,
            scheme: scheme.to_owned(),
            host: host.to_owned(),
        }
    }

    /// SchemeHostPort(const GURL&) (RFC 6454 §4): invalid for a URL of another scheme.
    pub fn from_url(url: &Url) -> Self {
        let (Some(port), Some(host)) = (url.port_or_default(), url.host_str()) else {
            return Self::default();
        };
        Self {
            port,
            scheme: url.scheme().to_owned(),
            host: host.to_owned(),
        }
    }

    /// The host in URL form: an IDN as A-labels, an IPv6 address in brackets.
    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// IsValid: the scheme alone says, since the other fields are never set without it.
    pub fn is_valid(&self) -> bool {
        debug_assert!(
            !self.scheme.is_empty() || self.host.is_empty() && self.port == 0,
            "{self:?} has a host or a port without a scheme"
        );
        !self.scheme.is_empty()
    }

    /// Serialize: "scheme://host[:port]", the port omitted when it is the scheme's default; the empty string for
    /// an invalid tuple.
    pub fn serialize(&self) -> String {
        if !self.is_valid() {
            return String::new();
        }
        let origin = format!("{}://{}", self.scheme, self.host);
        match default_port(&self.scheme) == Some(self.port) {
            true => origin,
            false => format!("{origin}:{}", self.port),
        }
    }
}

/// operator<<: the serialization.
impl fmt::Display for SchemeHostPort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.serialize())
    }
}

#[cfg(test)]
mod tests {
    use super::SchemeHostPort;
    use url::Url;

    #[test]
    fn a_tuple_is_that_of_a_canonical_host_and_a_scheme_with_a_port() {
        for (scheme, host, port, expected) in [
            ("http", "example.com", 80, "http://example.com"),
            ("http", "example.com", 0, "http://example.com:0"),
            ("https", "[::1]", 444, "https://[::1]:444"),
            ("wss", "example.com.", 443, "wss://example.com."),
            ("http", "", 80, ""),
            ("data", "example.com", 80, ""),
            ("git", "example.com", 80, ""),
            ("http", "\u{2603}.net", 80, ""),
            ("http", "EXAMPLE.com", 80, ""),
            ("http", "example.com\n", 80, ""),
            ("http", "example.com\0", 80, ""),
            ("http", "010.0.0.1", 80, ""),
            ("http\n", "example.com", 80, ""),
        ] {
            let tuple = SchemeHostPort::new(scheme, host, port);
            assert_eq!(tuple.serialize(), expected, "{scheme:?} {host:?}");
            assert_eq!(tuple.is_valid(), !expected.is_empty());
        }
    }

    #[test]
    fn a_url_gives_its_own() {
        for (url, expected) in [
            ("http://u:p@example.com:80/a?b#c", "http://example.com"),
            ("https://example.com:444/", "https://example.com:444"),
            ("ws://1.2.3.4/", "ws://1.2.3.4"),
            ("about:blank", ""),
            ("blob:https://example.com/x", ""),
            ("git://host/", ""),
        ] {
            let url = Url::parse(url, None).expect("an address");
            assert_eq!(SchemeHostPort::from_url(&url).serialize(), expected);
        }
    }
}
