//! net/dns/dns_names_util.cc at 159.0.8154.112: DNS names between dotted form and wire form (RFC 1035 §3.1 Name
//! space definitions), and the length-prefixed reads a record's fields use. A name's labels are bytes, not text:
//! a server may send any octet in one. A reader is a `&[u8]` that each read advances past what it took.
//! DomainNameComparator lands with HostCache, its first user.

use super::public::dns_protocol;
use crate::base::ip_address::{IpAddress, parse_url_hostname_to_address};
use crate::base::url_util::{host_string_is_localhost, is_canonicalized_host_compliant};
use crate::url::third_party::mozilla::url_parse::Component;
use crate::url::url_canon_host::canonicalize_special_host_verbose;
use crate::url::url_canon_ip::{CanonHostInfo, Family};

/// IsValidDnsName: `dotted_form_name` has a wire form.
pub fn is_valid_dns_name(dotted_form_name: &[u8]) -> bool {
    dotted_name_to_network(dotted_form_name, false).is_some()
}

/// IsValidDnsRecordName: a valid DNS name that is not localhost and not an IP address, so a record may name it.
pub fn is_valid_dns_record_name(dotted_form_name: &[u8]) -> bool {
    is_valid_dns_name(dotted_form_name)
        && !host_string_is_localhost(dotted_form_name)
        && IpAddress::from_ip_literal(dotted_form_name).is_none()
        && parse_url_hostname_to_address(dotted_form_name).is_none()
}

/// DottedNameToNetwork: `dotted_form_name`'s wire form, each label after its length and the root label last;
/// None for an empty label, a label over 63 octets, a name over 255, or the empty name. With
/// `require_valid_internet_hostname`, a name IsCanonicalizedHostCompliant refuses is None too.
pub fn dotted_name_to_network(
    dotted_form_name: &[u8],
    require_valid_internet_hostname: bool,
) -> Option<Vec<u8>> {
    if require_valid_internet_hostname && !is_canonicalized_host_compliant(dotted_form_name) {
        return None;
    }
    let mut name = Vec::with_capacity(dns_protocol::MAX_NAME_LENGTH);
    let mut rest = dotted_form_name;
    while !rest.is_empty() {
        let pos = rest.iter().position(|&c| c == b'.');
        let label = &rest[..pos.unwrap_or(rest.len())];
        // A compliant hostname has no empty label (crbug.com/456391) and fits the limits below.
        if label.is_empty() {
            debug_assert!(
                !require_valid_internet_hostname,
                "a compliant host has an empty label"
            );
            return None;
        }
        // 2: the length byte and the terminating root label.
        if name.len() + label.len() + 2 > dns_protocol::MAX_NAME_LENGTH
            || label.len() > dns_protocol::MAX_LABEL_LENGTH
        {
            debug_assert!(
                !require_valid_internet_hostname,
                "a compliant host is too long"
            );
            return None;
        }
        name.push(u8::try_from(label.len()).expect("a label of at most 63 octets"));
        name.extend_from_slice(label);
        match pos {
            Some(pos) => rest = &rest[pos + 1..],
            None => break,
        }
    }
    // "" and "." have no label.
    if name.is_empty() {
        debug_assert!(
            !require_valid_internet_hostname,
            "a compliant host is empty"
        );
        return None;
    }
    name.push(0);
    Some(name)
}

/// NetworkToDottedName over a reader: the wire-form name at `reader`'s front in dotted form, the reader advanced
/// past what was read. A compression pointer, a label over 63 octets or a name over 255 is None, and so is input
/// that ends before the root label when `require_complete`; otherwise the labels read so far are the name.
pub fn network_to_dotted_name_from(reader: &mut &[u8], require_complete: bool) -> Option<Vec<u8>> {
    let mut ret = Vec::new();
    let mut octets_read = 0usize;
    while let Some(&first) = reader.first() {
        // Compression needs the whole message, which this reader does not have.
        if first & dns_protocol::LABEL_MASK == dns_protocol::LABEL_POINTER {
            return None;
        }
        let label = read_u8_length_prefixed(reader)?;
        // The root label does not count against the limit.
        if !label.is_empty() {
            octets_read += label.len() + 1;
        }
        if label.len() > dns_protocol::MAX_LABEL_LENGTH
            || octets_read > dns_protocol::MAX_NAME_LENGTH
        {
            return None;
        }
        if label.is_empty() {
            return Some(ret);
        }
        if !ret.is_empty() {
            ret.push(b'.');
        }
        ret.extend_from_slice(label);
    }
    if require_complete {
        return None;
    }
    Some(ret)
}

/// NetworkToDottedName over a span: as network_to_dotted_name_from over the whole of `span`.
pub fn network_to_dotted_name(span: &[u8], require_complete: bool) -> Option<Vec<u8>> {
    let mut reader = span;
    network_to_dotted_name_from(&mut reader, require_complete)
}

/// ReadU8LengthPrefixed: the bytes after a one-byte length; None, the reader unmoved, when fewer remain.
pub fn read_u8_length_prefixed<'a>(reader: &mut &'a [u8]) -> Option<&'a [u8]> {
    let (&len, rest) = reader.split_first()?;
    let bytes = rest.get(..usize::from(len))?;
    *reader = &rest[usize::from(len)..];
    Some(bytes)
}

/// ReadU16LengthPrefixed: the bytes after a big-endian two-byte length; None, the reader unmoved, when fewer
/// remain.
pub fn read_u16_length_prefixed<'a>(reader: &mut &'a [u8]) -> Option<&'a [u8]> {
    let len = usize::from(u16::from_be_bytes([*reader.first()?, *reader.get(1)?]));
    let bytes = reader.get(2..2 + len)?;
    *reader = &reader[2 + len..];
    Some(bytes)
}

/// UrlCanonicalizeNameIfAble: `name` canonicalized as a special URL's host, or `name` itself where that
/// canonicalization finds it broken.
pub fn url_canonicalize_name_if_able(name: &[u8]) -> Vec<u8> {
    let mut canonicalized = Vec::new();
    let mut host_info = CanonHostInfo::default();
    canonicalize_special_host_verbose(
        name,
        Component::create(0, name.len()),
        &mut canonicalized,
        &mut host_info,
    );
    if host_info.family == Family::Broken {
        return name.to_vec();
    }
    canonicalized
}
