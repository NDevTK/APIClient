//! Chromium url/url_canon_ip.cc and url_canon_ip.h at 159.0.8154.112: recognizing a host as an IPv4 or IPv6
//! address and writing its canonical form (URL Standard §3.5 Host parsing, the IPv4 and IPv6 parsers).
//!
//! The parsers run over 8-bit units. A 16-bit host is narrowed first with every unit above ASCII made 0x80:
//! the templates test only ASCII classes and refuse any non-ASCII unit, so the answer is the same.

use std::borrow::Cow;

use super::third_party::mozilla::url_parse::Component;
use super::url_canon_internal::{CanonChar, string_to_uint64_with_base};

/// CanonHostInfo::Family.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Family {
    /// Not an IP address; a host name or empty.
    #[default]
    Neutral,
    /// Looks like an IP address but is not a valid one, or is a host name that cannot be canonicalized.
    Broken,
    Ipv4,
    Ipv6,
}

/// CanonHostInfo: what canonicalization found the host to be, and where its canonical form is in the output.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CanonHostInfo {
    pub family: Family,
    /// For an IPv4 address, how many dotted components it had (1 to 4).
    pub num_ipv4_components: i32,
    /// The canonical host's range in the output; not there when there is none.
    pub out_host: Component,
    /// The address in network order: the first 4 bytes for IPv4, all 16 for IPv6.
    pub address: [u8; 16],
}

impl CanonHostInfo {
    /// IsIPAddress.
    pub fn is_ip_address(&self) -> bool {
        matches!(self.family, Family::Ipv4 | Family::Ipv6)
    }

    /// AddressLength.
    pub fn address_length(&self) -> usize {
        match self.family {
            Family::Ipv4 => 4,
            Family::Ipv6 => 16,
            Family::Neutral | Family::Broken => 0,
        }
    }

    /// AddressSpan.
    pub fn address_span(&self) -> &[u8] {
        &self.address[..self.address_length()]
    }
}

fn is_digit_in_base(c: u8, base: u64) -> bool {
    match base {
        16 => c.is_ascii_hexdigit(),
        10 => c.is_ascii_digit(),
        8 => (b'0'..=b'7').contains(&c),
        _ => unreachable!("IPv4 component bases are 8, 10 and 16"),
    }
}

/// IPv4ComponentToNumber: Neutral for an empty or non-numeric component, Broken for one that is numeric but not
/// valid in its base (an octal one with 8 or 9) or exceeds 32 bits.
fn ipv4_component_to_number(component: &[u8], number: &mut u32) -> Family {
    if component.is_empty() {
        return Family::Neutral;
    }
    let len = component.len();
    let (base, mut base_prefix_len) = match component {
        [b'0'] => (10, 0),
        [b'0', b'X' | b'x', ..] => (16, 2),
        [b'0', ..] => (8, 1),
        _ => (10, 0),
    };
    while base_prefix_len < len && component[base_prefix_len] == b'0' {
        base_prefix_len += 1;
    }
    // Only the first 16 digits are kept: more than that overflows 32 bits however they read.
    const MAX_COMPONENT_LEN: usize = 16;
    let mut buf = [0u8; MAX_COMPONENT_LEN];
    let mut dest_i = 0;
    let mut may_be_broken_octal = false;
    for &input in &component[base_prefix_len..] {
        if input >= 0x80 {
            return Family::Neutral;
        }
        if !is_digit_in_base(input, base) {
            if input.is_ascii_digit() {
                may_be_broken_octal = true;
            } else {
                return Family::Neutral;
            }
        }
        if dest_i < MAX_COMPONENT_LEN {
            buf[dest_i] = input;
            dest_i += 1;
        }
    }
    if may_be_broken_octal {
        return Family::Broken;
    }
    let num = string_to_uint64_with_base(&buf[..dest_i], base);
    let Ok(num) = u32::try_from(num) else {
        return Family::Broken;
    };
    *number = num;
    Family::Ipv4
}

/// IPv4AddressToNumber: the family of `host` read as a dotted IPv4 address of one to four components, the last
/// filling the bytes the others leave, with the address written to `address` and the component count.
pub fn ipv4_address_to_number(
    host: &[u8],
    address: &mut [u8],
    num_ipv4_components: &mut i32,
) -> Family {
    assert!(address.len() >= 4, "an IPv4 address takes 4 bytes");
    let host = host.strip_suffix(b".").unwrap_or(host);
    if host.is_empty() {
        return Family::Neutral;
    }
    // Components from the last to the first.
    let mut component_values = [0u32; 4];
    let mut existing_components = 0usize;
    let mut current_component_end = host.len();
    let mut current_position = current_component_end;
    loop {
        if current_position != 0 && host[current_position - 1] != b'.' {
            current_position -= 1;
            continue;
        }
        let family = ipv4_component_to_number(
            &host[current_position..current_component_end],
            &mut component_values[existing_components],
        );
        // The last component decides whether this is an IPv4 address; after it, anything else is Broken.
        if family == Family::Neutral && existing_components == 0 {
            return Family::Neutral;
        }
        if family != Family::Ipv4 {
            return Family::Broken;
        }
        existing_components += 1;
        if current_position == 0 {
            break;
        }
        if existing_components == 4 {
            return Family::Broken;
        }
        current_component_end = current_position - 1;
        current_position -= 1;
    }
    // Each component but the last is one byte; the last fills the rest.
    for i in (1..existing_components).rev() {
        let Ok(byte) = u8::try_from(component_values[i]) else {
            return Family::Broken;
        };
        address[existing_components - i - 1] = byte;
    }
    let mut last_value = u64::from(component_values[0]);
    for i in (existing_components..=4).rev() {
        address[i - 1] = last_value as u8;
        last_value >>= 8;
    }
    if last_value != 0 {
        return Family::Broken;
    }
    *num_ipv4_components = existing_components as i32;
    Family::Ipv4
}

/// IPv6Parsed: the hex components' (begin, len), where the `::` falls among them, and a trailing IPv4 part.
#[derive(Default)]
struct Ipv6Parsed {
    hex_components: Vec<(usize, usize)>,
    index_of_contraction: Option<usize>,
    ipv4_component: Option<(usize, usize)>,
}

/// DoParseIPv6: `host` (without its brackets) split into components, or None when it is not IPv6's shape.
fn parse_ipv6(host: &[u8]) -> Option<Ipv6Parsed> {
    let mut parsed = Ipv6Parsed::default();
    if host.is_empty() {
        return None;
    }
    let end = host.len();
    let mut cur_component_begin = 0;
    let mut i = 0;
    loop {
        let is_colon = i < end && host[i] == b':';
        let is_contraction = is_colon && i + 1 < end && host[i + 1] == b':';
        if is_colon || i == end {
            let component_len = i - cur_component_begin;
            if component_len > 4 {
                return None;
            }
            // An empty component is allowed only for a leading `::` or after a trailing one.
            if component_len == 0
                && !((is_contraction && i == 0)
                    || (i == end
                        && parsed.index_of_contraction == Some(parsed.hex_components.len())))
            {
                return None;
            }
            if component_len > 0 {
                if parsed.hex_components.len() >= 8 {
                    return None;
                }
                parsed
                    .hex_components
                    .push((cur_component_begin, component_len));
            }
        }
        if i == end {
            break;
        }
        if is_contraction {
            if parsed.index_of_contraction.is_some() {
                return None;
            }
            parsed.index_of_contraction = Some(parsed.hex_components.len());
            i += 1;
        }
        if is_colon {
            cur_component_begin = i + 1;
        } else {
            let ch = host[i];
            if ch >= 0x80 {
                return None;
            }
            if !ch.is_ascii_hexdigit() {
                // CHAR_IPV4: a dotted IPv4 address may close the address.
                if ch == b'.' || ch.is_ascii_digit() || matches!(ch, b'X' | b'x') {
                    parsed.ipv4_component = Some((cur_component_begin, end - cur_component_begin));
                    break;
                }
                return None;
            }
        }
        i += 1;
    }
    Some(parsed)
}

/// CheckIPv6ComponentsSize: how many zero bytes the `::` stands for, or None when the parts do not make 16
/// bytes. A `::` stands for at least one 16-bit zero.
fn check_ipv6_components_size(parsed: &Ipv6Parsed) -> Option<usize> {
    let mut num_bytes_without_contraction = parsed.hex_components.len() * 2;
    if parsed.ipv4_component.is_some() {
        num_bytes_without_contraction += 4;
    }
    let num_bytes_of_contraction = match parsed.index_of_contraction {
        Some(_) => 16usize.saturating_sub(num_bytes_without_contraction).max(2),
        None => 0,
    };
    (num_bytes_without_contraction + num_bytes_of_contraction == 16)
        .then_some(num_bytes_of_contraction)
}

/// IPv6AddressToNumber: `host`, bracketed, read as an IPv6 address into `address`.
pub fn ipv6_address_to_number(host: &[u8], address: &mut [u8; 16]) -> bool {
    let Some(trimmed) = host.strip_prefix(b"[").and_then(|h| h.strip_suffix(b"]")) else {
        return false;
    };
    let Some(parsed) = parse_ipv6(trimmed) else {
        return false;
    };
    let Some(num_bytes_of_contraction) = check_ipv6_components_size(&parsed) else {
        return false;
    };
    let mut cur = 0;
    for i in 0..=parsed.hex_components.len() {
        if Some(i) == parsed.index_of_contraction {
            address[cur..cur + num_bytes_of_contraction].fill(0);
            cur += num_bytes_of_contraction;
        }
        if let Some(&(begin, len)) = parsed.hex_components.get(i) {
            let number = string_to_uint64_with_base(&trimmed[begin..begin + len], 16) as u16;
            address[cur..cur + 2].copy_from_slice(&number.to_be_bytes());
            cur += 2;
        }
    }
    if let Some((begin, len)) = parsed.ipv4_component {
        let component = &trimmed[begin..begin + len];
        let trailing_dot = component.last() == Some(&b'.');
        let mut num_ipv4_components = 0;
        if ipv4_address_to_number(component, &mut address[cur..], &mut num_ipv4_components)
            != Family::Ipv4
            || num_ipv4_components != 4
            || trailing_dot
        {
            return false;
        }
    }
    true
}

/// AppendIPv4Address: dotted decimal.
pub fn append_ipv4_address(address: &[u8], output: &mut Vec<u8>) {
    let text = format!(
        "{}.{}.{}.{}",
        address[0], address[1], address[2], address[3]
    );
    output.extend_from_slice(text.as_bytes());
}

/// ChooseIPv6ContractionRange: the longest run of zero 16-bit groups longer than one, the first of equals, as
/// (begin, len) in bytes.
fn choose_ipv6_contraction_range(address: &[u8; 16]) -> Option<(usize, usize)> {
    let mut max_range: Option<(usize, usize)> = None;
    let mut cur_range: Option<(usize, usize)> = None;
    for i in (0..16).step_by(2) {
        let is_zero = address[i] == 0 && address[i + 1] == 0;
        if is_zero {
            let range = cur_range.get_or_insert((i, 0));
            range.1 += 2;
        }
        if (!is_zero || i == 14)
            && let Some(range) = cur_range.take()
            && range.1 > 2
            && range.1 > max_range.map_or(0, |m| m.1)
        {
            max_range = Some(range);
        }
    }
    max_range
}

/// AppendIPv6Address: lower-case hex groups with the longest zero run contracted to `::`
/// (draft-kawamura-ipv6-text-representation-01 §4).
pub fn append_ipv6_address(address: &[u8; 16], output: &mut Vec<u8>) {
    let contraction_range = choose_ipv6_contraction_range(address);
    let mut i = 0;
    while i <= 14 {
        if let Some((begin, len)) = contraction_range
            && i == begin
        {
            if i == 0 {
                output.push(b':');
            }
            output.push(b':');
            i = begin + len;
        } else {
            let x = u16::from_be_bytes([address[i], address[i + 1]]);
            i += 2;
            output.extend_from_slice(format!("{x:x}").as_bytes());
            if i < 16 {
                output.push(b':');
            }
        }
    }
}

/// DoCanonicalizeIPv4Address: true when the host is decided (an IPv4 address or Broken).
fn canonicalize_ipv4_address(
    host: &[u8],
    output: &mut Vec<u8>,
    host_info: &mut CanonHostInfo,
) -> bool {
    host_info.family = ipv4_address_to_number(
        host,
        &mut host_info.address,
        &mut host_info.num_ipv4_components,
    );
    match host_info.family {
        Family::Ipv4 => {
            let begin = output.len();
            append_ipv4_address(&host_info.address, output);
            host_info.out_host = Component::create(begin, output.len() - begin);
            true
        }
        Family::Broken => true,
        Family::Neutral | Family::Ipv6 => false,
    }
}

/// DoCanonicalizeIPv6Address: true when the host is decided (an IPv6 address, or Broken for a host holding a
/// character only an IPv6 address may).
fn do_canonicalize_ipv6_address(
    host: &[u8],
    output: &mut Vec<u8>,
    host_info: &mut CanonHostInfo,
) -> bool {
    if !ipv6_address_to_number(host, &mut host_info.address) {
        if host.iter().any(|c| matches!(c, b'[' | b']' | b':')) {
            host_info.family = Family::Broken;
            return true;
        }
        host_info.family = Family::Neutral;
        return false;
    }
    let begin = output.len();
    output.push(b'[');
    append_ipv6_address(&host_info.address, output);
    output.push(b']');
    host_info.out_host = Component::create(begin, output.len() - begin);
    host_info.family = Family::Ipv6;
    true
}

/// CanonicalizeIPAddress: `host` as an IPv4 address, else as a bracketed IPv6 one, its canonical form appended
/// to `output` when it is one; host_info.family says which, or Neutral or Broken.
pub fn canonicalize_ip_address<C: CanonChar>(
    host: &[C],
    output: &mut Vec<u8>,
    host_info: &mut CanonHostInfo,
) {
    let host = narrow(host);
    if canonicalize_ipv4_address(&host, output, host_info) {
        return;
    }
    do_canonicalize_ipv6_address(&host, output, host_info);
}

/// CanonicalizeIPv6Address: `host` as a bracketed IPv6 address only, as a non-special URL's host is read.
pub fn canonicalize_ipv6_address<C: CanonChar>(
    host: &[C],
    output: &mut Vec<u8>,
    host_info: &mut CanonHostInfo,
) {
    do_canonicalize_ipv6_address(&narrow(host), output, host_info);
}

/// IPv4AddressToNumber over 8-bit or 16-bit units.
pub fn ipv4_address_to_number_generic<C: CanonChar>(
    host: &[C],
    address: &mut [u8; 16],
    num_ipv4_components: &mut i32,
) -> Family {
    ipv4_address_to_number(&narrow(host), address, num_ipv4_components)
}

/// IPv6AddressToNumber over 8-bit or 16-bit units.
pub fn ipv6_address_to_number_generic<C: CanonChar>(host: &[C], address: &mut [u8; 16]) -> bool {
    ipv6_address_to_number(&narrow(host), address)
}

/// The host as the 8-bit units the parsers read, every unit above ASCII made 0x80.
fn narrow<C: CanonChar>(host: &[C]) -> Cow<'_, [u8]> {
    if size_of::<C>() == 1 {
        return Cow::Owned(host.iter().map(|&c| c.into() as u8).collect());
    }
    Cow::Owned(
        host.iter()
            .map(|&c| u8::try_from(c.into()).map_or(0x80, |c| c.min(0x80)))
            .collect(),
    )
}
