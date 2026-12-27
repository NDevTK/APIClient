//! Chromium net/base/url_util.cc at 159.0.8154.112: canonicalizing a bare host, the DNS compliance check over a
//! canonical one, the URL a request names, a URL's host and port as a request's authority states them, and the
//! identity a URL carries.

use public_suffix::{PrivateRegistryFilter, UnknownRegistryFilter, host_is_registry_identifier};
use url::{Host, Url};

use super::escape::unescape_binary_url_component_safe;
use super::ip_address::IpAddress;
use super::registry_controlled_domains::host_has_registry_controlled_domain;
use super::scheme_host_port::SchemeHostPort;

/// IsHostCharAlphanumeric: a lower-case ASCII letter or digit (the host is canonical, so lower case).
fn is_host_char_alphanumeric(c: u8) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit()
}

/// CanonicalizeHost: the host that an address with a special scheme has with this name; none where it is empty or broken. An
/// IPv6 literal needs its brackets.
pub fn canonicalize_host(host: &[u8]) -> Option<Host> {
    Host::of_name(host)
}

/// CanonicalizeHostSupportsBareIPV6: CanonicalizeHost, with a host holding `:` bracketed first.
pub fn canonicalize_host_supports_bare_ipv6(host: &[u8]) -> Option<Host> {
    if host.contains(&b':') {
        return canonicalize_host(&[b"[".as_slice(), host, b"]"].concat());
    }
    canonicalize_host(host)
}

/// IsCanonicalizedHostCompliant: whether a canonical host is a DNS name of letters, digits, `-` and `_`, with
/// labels of 1 to 63 characters, each starting with a letter, digit, `-` or `_` and the last starting with a
/// letter or digit, at most 253 characters long (254 with a trailing dot).
pub fn is_canonicalized_host_compliant(host: &[u8]) -> bool {
    if host.is_empty() || host.len() > 254 || (host.last() != Some(&b'.') && host.len() == 254) {
        return false;
    }
    let mut in_component = false;
    let mut most_recent_component_started_alphanumeric = false;
    let mut label_size = 0usize;
    for &c in host {
        label_size += 1;
        if !in_component {
            most_recent_component_started_alphanumeric = is_host_char_alphanumeric(c);
            if !most_recent_component_started_alphanumeric && c != b'-' && c != b'_' {
                return false;
            }
            in_component = true;
        } else if c == b'.' {
            in_component = false;
            // Not empty and at most 63 characters; label_size counts the dot.
            if label_size > 64 || label_size == 1 {
                return false;
            }
            label_size = 0;
        } else if !is_host_char_alphanumeric(c) && c != b'-' && c != b'_' {
            return false;
        }
    }
    // A last label without a trailing dot.
    if label_size > 63 {
        return false;
    }
    most_recent_component_started_alphanumeric
}

/// HostStringIsLocalhost: `host` is a loopback IP literal, or a local hostname.
pub fn host_string_is_localhost(host: &[u8]) -> bool {
    match IpAddress::from_ip_literal(host) {
        Some(ip_address) => ip_address.is_loopback(),
        None => is_local_hostname(host),
    }
}

/// IsLocalHostname: `localhost` or a name under `.localhost` (RFC 6761 §6.3 Domain Name Reservation Considerations
/// for "localhost."), case-insensitively, with or without a trailing dot.
pub fn is_local_hostname(host: &[u8]) -> bool {
    let host = host.strip_suffix(b".").unwrap_or(host);
    host.eq_ignore_ascii_case(b"localhost")
        || (host.len() >= b".localhost".len()
            && host[host.len() - b".localhost".len()..].eq_ignore_ascii_case(b".localhost"))
}

/// IsHostnameNonUnique: whether `hostname` names no unique public host: an IP address in an IANA range reserved
/// for networks that are not publicly routable, or a name with no ICANN registry (private registries chain to
/// ICANN ones and so do not count) that is not itself a registry. A malformed name is treated as unique.
pub fn is_hostname_non_unique(hostname: &[u8]) -> bool {
    let Some(host) = canonicalize_host_supports_bare_ipv6(hostname) else {
        return false;
    };
    let canonical_name = host.to_string();
    if host.ip().is_some() {
        // Chromium slices `hostname`, not the canonical name, by the canonical host's length, with
        // std::string_view::substr's clamping.
        let literal = &hostname[..canonical_name.len().min(hostname.len())];
        return IpAddress::from_ip_literal(literal)
            .is_some_and(|address| !address.is_publicly_routable());
    }
    !host_has_registry_controlled_domain(
        canonical_name.as_bytes(),
        UnknownRegistryFilter::ExcludeUnknownRegistries,
        PrivateRegistryFilter::ExcludePrivateRegistries,
    ) && !host_is_registry_identifier(
        &canonical_name,
        PrivateRegistryFilter::ExcludePrivateRegistries,
    )
}

/// SimplifyUrlForRequest: `url` without its username, password and fragment, which a request never carries.
pub fn simplify_url_for_request(url: &Url) -> Url {
    let mut url = url.clone();
    url.set_username("");
    url.set_password("");
    url.set_fragment(None);
    url
}

/// GetHostAndPort: "host:port", the port being the URL's or its scheme's default. An IPv6 host keeps its brackets.
pub fn get_host_and_port(url: &Url) -> String {
    let port = url
        .port_or_default()
        .expect("a request's scheme has a default port");
    format!("{}:{port}", url.host_str().unwrap_or(""))
}

/// GetHostAndOptionalPort: "host[:port]", with the port only when the URL states one other than its scheme's
/// default. An IPv6 host keeps its brackets.
pub fn get_host_and_optional_port(url: &Url) -> String {
    let host = url.host_str().unwrap_or("");
    url.port()
        .map_or_else(|| host.to_owned(), |port| format!("{host}:{port}"))
}

/// GetHostAndOptionalPort(const url::SchemeHostPort&): "host[:port]", with the port only when it is not the
/// scheme's default.
pub fn get_host_and_optional_port_for_scheme_host_port(
    scheme_host_port: &SchemeHostPort,
) -> String {
    let default_port = url::default_port(scheme_host_port.scheme());
    if default_port != Some(scheme_host_port.port()) {
        format!("{}:{}", scheme_host_port.host(), scheme_host_port.port())
    } else {
        scheme_host_port.host().to_owned()
    }
}

/// UnescapeIdentityString: the text unescaped where that is safe (no escaped control byte) and makes UTF-8;
/// otherwise the text as it is.
fn unescape_identity_string(escaped_text: &str) -> String {
    unescape_binary_url_component_safe(escaped_text.as_bytes(), false)
        .and_then(|unescaped| String::from_utf8(unescaped).ok())
        .unwrap_or_else(|| escaped_text.to_owned())
}

/// GetIdentityFromURL: the URL's username and password, unescaped.
pub fn get_identity_from_url(url: &Url) -> (String, String) {
    (
        unescape_identity_string(url.username()),
        unescape_identity_string(url.password()),
    )
}
