//! Chromium url/scheme_host_port.cc at 159.0.8154.112: the (scheme, host, port) tuple of a URL with a standard
//! scheme, the network authority a connection or a server's properties are keyed by. It is not an origin: an
//! invalid tuple stands for every URL that has none, and invalid tuples equal each other.
//!
//! Not ported: EstimateMemoryUsage, which feeds memory tracing only.

use std::fmt;

use super::gurl::Gurl;
use super::third_party::mozilla::url_parse::{Component, PORT_UNSPECIFIED, Parsed};
use super::url_canon::SchemeType;
use super::url_canon_host::{canonicalize_file_host_verbose, canonicalize_special_host_verbose};
use super::url_canon_ip::{CanonHostInfo, Family};
use super::url_canon_stdurl::default_port_for_scheme;
use super::url_constants::{FILE_SCHEME, STANDARD_SCHEME_SEPARATOR};
use super::url_util::{
    allow_non_standard_schemes_for_android_web_view, get_local_schemes, get_no_access_schemes,
    get_standard_scheme_type, is_android_web_view_hack_enabled_scheme, is_standard_scheme,
};

/// ConstructPolicy: whether the constructor checks that the host is canonical.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConstructPolicy {
    CheckCanonicalization,
    AlreadyCanonicalized,
}

/// SchemeHostPort. The fields are in the order Chrome declares them, the port first, so the derived order is
/// its defaulted operator<=>.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SchemeHostPort {
    port: u16,
    scheme: String,
    host: String,
}

/// IsCanonicalHost: `host` is what host canonicalization of it gives.
fn is_canonical_host(host: &str, is_file_scheme: bool) -> bool {
    let mut canon_host = Vec::new();
    let raw_host_component = Component::whole(host.as_bytes());
    let mut host_info = CanonHostInfo::default();
    if is_file_scheme {
        canonicalize_file_host_verbose(
            host.as_bytes(),
            raw_host_component,
            &mut canon_host,
            &mut host_info,
        );
    } else {
        canonicalize_special_host_verbose(
            host.as_bytes(),
            raw_host_component,
            &mut canon_host,
            &mut host_info,
        );
    }
    if host_info.out_host.is_nonempty() && host_info.family != Family::Broken {
        debug_assert_eq!(
            usize::try_from(host_info.out_host.len).expect("a nonempty component has a length"),
            canon_host.len(),
            "the canonical host is all of the output"
        );
    } else {
        canon_host.clear();
    }
    host.as_bytes() == canon_host
}

/// IsValidInput.
fn is_valid_input(scheme: &str, host: &str, port: u16, policy: ConstructPolicy) -> bool {
    if scheme.is_empty() {
        return false;
    }
    // about:blank and the other no-access schemes are opaque origins.
    if get_no_access_schemes().iter().any(|s| s == scheme) {
        return false;
    }
    let mut scheme_type = SchemeType::SchemeWithHostPortAndUserInformation;
    if !get_standard_scheme_type(Some(scheme.as_bytes()), &mut scheme_type) {
        // A local non-standard scheme may be a tuple, its host and port unchecked; any other only under the
        // Android WebView workaround.
        if get_local_schemes().iter().any(|s| s == scheme) {
            return true;
        }
        return allow_non_standard_schemes_for_android_web_view();
    }
    let canonical_host_unless_checked = || {
        debug_assert!(
            policy == ConstructPolicy::CheckCanonicalization
                || is_canonical_host(host, scheme == FILE_SCHEME),
            "{host:?} was said to be canonical"
        );
        policy != ConstructPolicy::CheckCanonicalization
            || is_canonical_host(host, scheme == FILE_SCHEME)
    };
    match scheme_type {
        // The host is required; a valid port is always given, a missing one replaced by the default.
        SchemeType::SchemeWithHostAndPort | SchemeType::SchemeWithHostPortAndUserInformation => {
            !host.is_empty() && canonical_host_unless_checked()
        }
        // Such a scheme never has a port, and only a file: URL's host may be empty.
        SchemeType::SchemeWithHost => {
            port == 0
                && (!host.is_empty() || scheme == FILE_SCHEME)
                && canonical_host_unless_checked()
        }
        SchemeType::SchemeWithoutAuthority => false,
    }
}

impl SchemeHostPort {
    /// SchemeHostPort(scheme, host, port, policy): the tuple, or the invalid one when the input is not a
    /// standard scheme's canonical host and port.
    pub fn with_policy(scheme: &str, host: &str, port: u16, policy: ConstructPolicy) -> Self {
        let (host, port) = if Self::should_discard_host_and_port(scheme) {
            ("", 0)
        } else {
            (host, port)
        };
        if !is_valid_input(scheme, host, port, policy) {
            return Self::default();
        }
        let tuple = Self {
            port,
            scheme: scheme.to_owned(),
            host: host.to_owned(),
        };
        debug_assert!(tuple.is_valid(), "{tuple:?} is valid");
        tuple
    }

    /// SchemeHostPort(scheme, host, port): `host` must be a canonical A-label and is checked to be.
    pub fn new(scheme: &str, host: &str, port: u16) -> Self {
        Self::with_policy(scheme, host, port, ConstructPolicy::CheckCanonicalization)
    }

    /// SchemeHostPort(const GURL&) (RFC 6454 §4): invalid for an invalid or non-standard URL.
    pub fn from_url(url: &Gurl) -> Self {
        if !url.is_valid() {
            return Self::default();
        }
        let scheme = url.scheme();
        // A valid GURL never answers PORT_INVALID.
        let port = match url.effective_int_port() {
            PORT_UNSPECIFIED => 0,
            port => u16::try_from(port).expect("a valid URL's port is in 0..=65535"),
        };
        let (host, port) = if Self::should_discard_host_and_port(scheme) {
            ("", 0)
        } else {
            (url.host(), port)
        };
        if !is_valid_input(scheme, host, port, ConstructPolicy::AlreadyCanonicalized) {
            return Self::default();
        }
        Self {
            port,
            scheme: scheme.to_owned(),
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
            !self.scheme.is_empty() || self.host.is_empty(),
            "{self:?} has a host without a scheme"
        );
        debug_assert!(
            !self.scheme.is_empty() || self.port == 0,
            "{self:?} has a port without a scheme"
        );
        !self.scheme.is_empty()
    }

    /// Serialize: "scheme://host[:port]", the port omitted when it is the scheme's default; the empty string for
    /// an invalid tuple.
    pub fn serialize(&self) -> String {
        self.serialize_internal(&mut Parsed::default())
    }

    /// GetURL: what GURL(Serialize()) gives, without parsing it again where the tuple has a host.
    pub fn get_url(&self) -> Gurl {
        let mut parsed = Parsed::default();
        let mut serialized = self.serialize_internal(&mut parsed);
        if !self.is_valid() {
            return Gurl::from_canonical(serialized, &parsed, false);
        }
        // A file: URL and one of a non-standard scheme, whose hosts may be empty, have parsing rules of their own:
        // `file://` becomes `file:///`.
        if self.host.is_empty() {
            assert!(
                self.scheme == FILE_SCHEME || !is_standard_scheme(&self.scheme),
                "a valid {}: tuple has a host",
                self.scheme
            );
            return Gurl::new(&serialized);
        }
        // Parsing adds the empty path "/" to a special URL alone.
        debug_assert!(!parsed.path.is_valid(), "the serialization has no path");
        if is_standard_scheme(&self.scheme) {
            parsed.path = Component::create(serialized.len(), 1);
            serialized.push('/');
        }
        Gurl::from_canonical(serialized, &parsed, true)
    }

    /// SerializeInternal: the serialization, with each component's place in it written to `parsed`.
    pub fn serialize_internal(&self, parsed: &mut Parsed) -> String {
        let mut result = String::new();
        if !self.is_valid() {
            return result;
        }
        parsed.scheme = Component::create(0, self.scheme.len());
        result.push_str(&self.scheme);
        result.push_str(STANDARD_SCHEME_SEPARATOR);
        if !self.host.is_empty() {
            parsed.host = Component::create(result.len(), self.host.len());
            result.push_str(&self.host);
        }
        let default_port = default_port_for_scheme(self.scheme.as_bytes());
        if default_port == PORT_UNSPECIFIED {
            return result;
        }
        if i32::from(self.port) != default_port {
            result.push(':');
            let port = self.port.to_string();
            parsed.port = Component::create(result.len(), port.len());
            result.push_str(&port);
        }
        result
    }

    /// ShouldDiscardHostAndPort: the Android WebView workaround keeps no host or port for a non-special URL.
    pub fn should_discard_host_and_port(scheme: &str) -> bool {
        is_android_web_view_hack_enabled_scheme(scheme)
    }
}

/// operator<<: the serialization.
impl fmt::Display for SchemeHostPort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.serialize())
    }
}
