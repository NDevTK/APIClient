//! Chromium net/base/url_util.cc at 155.0.8059.84: canonicalizing a bare host, and the DNS compliance check
//! over a canonical one.

use crate::url::url_canon_host::{
    canonicalize_file_host_verbose, canonicalize_special_host_verbose,
};
use crate::url::url_canon_ip::{CanonHostInfo, Family};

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
    let raw_host_component = Some((0, host.len()));
    let mut canon_host = Vec::new();
    if is_file_scheme {
        canonicalize_file_host_verbose(host, raw_host_component, &mut canon_host, host_info);
    } else {
        canonicalize_special_host_verbose(host, raw_host_component, &mut canon_host, host_info);
    }
    match host_info.out_host {
        Some((begin, len)) if len > 0 && host_info.family != Family::Broken => {
            debug_assert_eq!(
                (begin, len),
                (0, canon_host.len()),
                "the canonical host is the whole output"
            );
            canon_host
        }
        _ => Vec::new(),
    }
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
