//! Chromium net/base/url_util.cc at 159.0.8154.112: canonicalizing a bare host, the DNS compliance check over a
//! canonical one, the URL a request names, a URL's host and port as a request's authority states them, and the
//! identity a URL carries.

use crate::url::url_canon_host::{
    canonicalize_file_host_verbose, canonicalize_special_host_verbose,
};
use public_suffix::{PrivateRegistryFilter, UnknownRegistryFilter, host_is_registry_identifier};

use super::escape::unescape_binary_url_component_safe;
use super::ip_address::IpAddress;
use super::registry_controlled_domains::host_has_registry_controlled_domain;
use crate::url::gurl::Gurl;
use crate::url::scheme_host_port::SchemeHostPort;
use crate::url::third_party::mozilla::url_parse::Component;
use crate::url::url_canon::Replacements;
use crate::url::url_canon_ip::{CanonHostInfo, Family};
use crate::url::url_canon_stdurl::default_port_for_scheme;

/// IsHostCharAlphanumeric: a lower-case ASCII letter or digit (the host is canonical, so lower case).
fn is_host_char_alphanumeric(c: u8) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit()
}

/// CanonicalizeHost(host, is_file_scheme, host_info): `host` canonicalized as a special (or file) URL's host,
/// with `host_info` stating what it is. Empty when the host is empty or broken.
fn canonicalize_host_impl(
    host: &[u8],
    is_file_scheme: bool,
    host_info: &mut CanonHostInfo,
) -> Vec<u8> {
    let raw_host_component = Component::create(0, host.len());
    let mut canon_host = Vec::new();
    if is_file_scheme {
        canonicalize_file_host_verbose(host, raw_host_component, &mut canon_host, host_info);
    } else {
        canonicalize_special_host_verbose(host, raw_host_component, &mut canon_host, host_info);
    }
    if host_info.out_host.is_nonempty() && host_info.family != Family::Broken {
        debug_assert_eq!(
            host_info.out_host,
            Component::create(0, canon_host.len()),
            "the canonical host is the whole output"
        );
        return canon_host;
    }
    Vec::new()
}

/// CanonicalizeHost: `host` canonicalized as a special URL's host; an IPv6 literal needs its brackets.
pub fn canonicalize_host(host: &[u8], host_info: &mut CanonHostInfo) -> Vec<u8> {
    canonicalize_host_impl(host, false, host_info)
}

/// CanonicalizeFileHost: `host` canonicalized as a file URL's host.
pub fn canonicalize_file_host(host: &[u8], host_info: &mut CanonHostInfo) -> Vec<u8> {
    canonicalize_host_impl(host, true, host_info)
}

/// CanonicalizeHostSupportsBareIPV6: CanonicalizeHost, with a host holding `:` bracketed first.
pub fn canonicalize_host_supports_bare_ipv6(host: &[u8], host_info: &mut CanonHostInfo) -> Vec<u8> {
    if host.contains(&b':') {
        let host_or_ip = [b"[".as_slice(), host, b"]"].concat();
        return canonicalize_host(&host_or_ip, host_info);
    }
    canonicalize_host(host, host_info)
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
    // CanonicalizeHost needs the brackets to read an IPv6 address.
    let host_or_ip = if hostname.contains(&b':') {
        [b"[".as_slice(), hostname, b"]"].concat()
    } else {
        hostname.to_vec()
    };
    let mut host_info = CanonHostInfo::default();
    let canonical_name = canonicalize_host(&host_or_ip, &mut host_info);
    if canonical_name.is_empty() {
        return false;
    }
    if host_info.is_ip_address() {
        // Chromium slices `hostname`, not the canonical name, by the canonical host's offsets, with
        // std::string_view::substr's clamping.
        debug_assert!(
            host_info.out_host.is_valid(),
            "an IP address has a canonical host"
        );
        let (begin, len) = (
            host_info.out_host.begin as usize,
            host_info.out_host.len as usize,
        );
        let begin = begin.min(hostname.len());
        let end = begin + len.min(hostname.len() - begin);
        let mut host_addr = IpAddress::default();
        if !host_addr.assign_from_ip_literal(&hostname[begin..end]) {
            return false;
        }
        return !host_addr.is_publicly_routable();
    }
    let canonical_name_str =
        std::str::from_utf8(&canonical_name).expect("CanonicalizeHost writes ASCII");
    !host_has_registry_controlled_domain(
        &canonical_name,
        UnknownRegistryFilter::ExcludeUnknownRegistries,
        PrivateRegistryFilter::ExcludePrivateRegistries,
    ) && !host_is_registry_identifier(
        canonical_name_str,
        PrivateRegistryFilter::ExcludePrivateRegistries,
    )
}

/// SimplifyUrlForRequest: `url` without its username, password and ref, which a request never carries.
pub fn simplify_url_for_request(url: &Gurl) -> Gurl {
    debug_assert!(url.is_valid(), "SimplifyUrlForRequest of the invalid {url}");
    if !url.has_username() && !url.has_password() && !url.has_ref() {
        return url.clone();
    }
    let mut replacements = Replacements::<u8>::default();
    replacements.clear_username();
    replacements.clear_password();
    replacements.clear_ref();
    url.replace_components(&replacements)
}

/// GetHostAndPort: "host:port", the port being the URL's or its scheme's default, or -1 when it has neither
/// (GURL::EffectiveIntPort's PORT_UNSPECIFIED). An IPv6 host keeps its brackets.
pub fn get_host_and_port(url: &Gurl) -> String {
    format!("{}:{}", url.host(), url.effective_int_port())
}

/// GetHostAndOptionalPort: "host[:port]", with the port only when the URL states one other than its scheme's
/// default (a canonical URL drops the default). An IPv6 host keeps its brackets.
pub fn get_host_and_optional_port(url: &Gurl) -> String {
    if url.has_port() {
        format!("{}:{}", url.host(), url.port())
    } else {
        url.host().to_owned()
    }
}

/// GetHostAndOptionalPort(const url::SchemeHostPort&): "host[:port]", with the port only when it is not the
/// scheme's default.
pub fn get_host_and_optional_port_for_scheme_host_port(
    scheme_host_port: &SchemeHostPort,
) -> String {
    let default_port = default_port_for_scheme(scheme_host_port.scheme().as_bytes());
    if default_port != i32::from(scheme_host_port.port()) {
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
pub fn get_identity_from_url(url: &Gurl) -> (String, String) {
    (
        unescape_identity_string(url.username()),
        unescape_identity_string(url.password()),
    )
}
