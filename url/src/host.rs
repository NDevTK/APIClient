//! URL §3 Hosts (domains and IP addresses).

use crate::percent::{self, C0_CONTROL};
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// §3.1 Host representation.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Host {
    Domain(String),
    V4(u32),
    V6([u16; 8]),
    Opaque(String),
    Empty,
}

/// §3.2 Host miscellaneous: a forbidden host code point.
fn is_forbidden(c: char) -> bool {
    matches!(
        c,
        '\0' | '\t'
            | '\n'
            | '\r'
            | ' '
            | '#'
            | '/'
            | ':'
            | '<'
            | '>'
            | '?'
            | '@'
            | '['
            | '\\'
            | ']'
            | '^'
            | '|'
    )
}

/// A forbidden domain code point, but for the space.
fn is_forbidden_in_domain(c: char) -> bool {
    c != ' ' && is_forbidden(c) || matches!(c, '\0'..='\x1F' | '%' | '\x7F')
}

/// What the host parser is asked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Domain,
    Opaque,
    /// The same of a whole address, which Chrome 159 reads by its UTF-16 units: see `opaque`.
    OpaqueOfUnits,
}

impl Host {
    /// §3.5 Host parsing: the host parser. An IPv6 address of a special scheme may have escapes in Chrome 159.
    pub(crate) fn parse(input: &str, kind: Kind) -> Option<Host> {
        if kind != Kind::Domain {
            return match input.strip_prefix('[') {
                Some(rest) => v6(rest.strip_suffix(']')?).map(Host::V6),
                None => opaque(input, kind),
            };
        }
        debug_assert!(!input.is_empty(), "the parser has refused a missing host");
        let domain = ascii(input)?;
        if let Some(rest) = domain.strip_prefix('[') {
            return v6(rest.strip_suffix(']')?).map(Host::V6);
        }
        if domain.is_empty() || domain.contains(['[', ':', ']']) {
            return None;
        }
        if ends_in_number(&domain) {
            return v4(&domain).map(Host::V4);
        }
        Some(Host::Domain(domain))
    }
}

impl Host {
    /// The host that was serialized so, of an address with a special scheme or another.
    pub(crate) fn of_serialized(text: &str, is_special: bool) -> Host {
        if let Some(pieces) = text.strip_prefix('[') {
            let pieces = pieces.strip_suffix(']').and_then(v6);
            return Host::V6(pieces.expect("an IPv6 address that was serialized"));
        }
        match is_special {
            _ if text.is_empty() => Host::Empty,
            true if ends_in_number(text) => {
                Host::V4(v4(text).expect("an IPv4 address that was serialized"))
            }
            true => Host::Domain(text.to_owned()),
            false => Host::Opaque(text.to_owned()),
        }
    }

    /// The host that an address with a special scheme has with this name, if it can have it: for a name that stands in no address.
    pub fn of_name(name: &[u8]) -> Option<Host> {
        let name = std::str::from_utf8(name)
            .ok()
            .filter(|name| !name.is_empty())?;
        Host::parse(name, Kind::Domain)
    }

    /// The IP address that a text is, an IPv6 one without its brackets.
    pub fn of_ip(text: &str) -> Option<Host> {
        match text.contains(':') {
            true => v6(text).map(Host::V6),
            false => ends_in_number(text).then(|| v4(text))?.map(Host::V4),
        }
    }

    /// The host as an IP address, if it is one.
    pub fn ip(&self) -> Option<IpAddr> {
        match self {
            Host::V4(address) => Some(Ipv4Addr::from(*address).into()),
            Host::V6(pieces) => Some(Ipv6Addr::from(*pieces).into()),
            Host::Domain(_) | Host::Opaque(_) | Host::Empty => None,
        }
    }
}

/// §3.6 Host serializing.
impl fmt::Display for Host {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Host::Domain(text) | Host::Opaque(text) => f.write_str(text),
            Host::V4(address) => write!(f, "{}", Ipv4Addr::from(*address)),
            Host::V6(pieces) => {
                f.write_str("[")?;
                write_v6(pieces, f)?;
                f.write_str("]")
            }
            Host::Empty => Ok(()),
        }
    }
}

/// §3.3 IDNA: the domain parser with `beStrict` false, of an input with its escapes.
///
/// Chrome 159 differs in what it does with the result of a domain that is not ASCII: it reads the escapes in that once more, so
/// that a fullwidth `%` begins one, and refuses what is forbidden before a mapping joins it with a mark.
fn ascii(input: &str) -> Option<String> {
    let domain = percent::text_of(percent::decode(input.as_bytes(), false));
    if domain.is_ascii() {
        return written(domain.bytes().map(Some));
    }
    let of_v6 = |c| matches!(c, '[' | ':' | ']');
    if domain.contains(|c| is_forbidden_in_domain(c) && !of_v6(c)) {
        return None;
    }
    // `written` escapes these, and Chrome does before a label with one is encoded.
    let domain = domain.replace(' ', "%20").replace('*', "%2A");
    let encoded = unicode::idna::to_ascii(&domain)?;
    let bytes = encoded.as_bytes();
    let mut at = 0;
    written(std::iter::from_fn(|| {
        let byte = *bytes.get(at)?;
        at += 1;
        if byte != b'%' {
            return Some(Some(byte));
        }
        let escaped = percent::byte_of(&bytes[at..]);
        at += 2;
        Some(escaped)
    }))
}

/// A domain as it is written, of its bytes, none for a `%` that begins no escape. The standard refuses a space, and leaves a `*`;
/// Chrome 159 escapes both.
fn written(bytes: impl Iterator<Item = Option<u8>>) -> Option<String> {
    let mut out = String::new();
    for byte in bytes {
        match char::from(byte?) {
            ' ' => out.push_str("%20"),
            '*' => out.push_str("%2A"),
            // Those of an IPv6 address, which the host parser takes from here.
            c @ ('[' | ':' | ']') => out.push(c),
            c if !c.is_ascii() || is_forbidden_in_domain(c) => return None,
            c => out.push(c.to_ascii_lowercase()),
        }
    }
    Some(out)
}

/// The ends in a number checker.
fn ends_in_number(domain: &str) -> bool {
    let domain = domain.strip_suffix('.').unwrap_or(domain);
    let last = domain.rsplit('.').next().expect("one part at least");
    !last.is_empty() && last.bytes().all(|b| b.is_ascii_digit()) || number(last).is_some()
}

/// The IPv4 number parser. What is past any address is as good as `u64::MAX`.
fn number(input: &str) -> Option<u64> {
    if input.is_empty() {
        return None;
    }
    let (digits, radix) = match input.as_bytes() {
        [b'0', b'x' | b'X', ..] => (&input[2..], 16),
        [b'0', _, ..] => (&input[1..], 8),
        _ => (input, 10),
    };
    digits.chars().try_fold(0_u64, |sum, c| {
        let digit = u64::from(c.to_digit(radix)?);
        Some(sum.saturating_mul(radix.into()).saturating_add(digit))
    })
}

/// The IPv4 parser.
fn v4(input: &str) -> Option<u32> {
    let input = input.strip_suffix('.').unwrap_or(input);
    if input.split('.').count() > 4 {
        return None;
    }
    let numbers: Vec<u64> = input.split('.').map(number).collect::<Option<_>>()?;
    let (last, others) = numbers.split_last().expect("one part at least");
    if others.iter().any(|n| *n > 255) || *last >= 1 << (8 * (5 - numbers.len())) {
        return None;
    }
    let places = others.iter().zip([24, 16, 8]);
    let address = places.fold(*last, |sum, (n, place)| sum + (n << place));
    Some(address as u32)
}

/// The IPv6 parser.
fn v6(input: &str) -> Option<[u16; 8]> {
    let (mut address, mut piece, mut compress) = ([0_u16; 8], 0, None);
    let mut rest = input;
    if let Some(behind) = rest.strip_prefix("::") {
        (rest, piece, compress) = (behind, 1, Some(1));
    }
    while !rest.is_empty() {
        if piece == 8 {
            return None;
        }
        if let Some(behind) = rest.strip_prefix(':') {
            if compress.is_some() || piece == 0 {
                return None;
            }
            (rest, piece) = (behind, piece + 1);
            compress = Some(piece);
            continue;
        }
        let (digits, behind) = match rest.split_once(':') {
            Some((digits, behind)) => (digits, Some(behind)),
            None => (rest, None),
        };
        if digits.contains('.') {
            if behind.is_some() || piece > 6 {
                return None;
            }
            let v4 = v4_in_v6(digits)?;
            (address[piece], address[piece + 1]) = ((v4 >> 16) as u16, v4 as u16);
            piece += 2;
            break;
        }
        if digits.len() > 4 || !digits.bytes().all(|c| c.is_ascii_hexdigit()) || behind == Some("")
        {
            return None;
        }
        address[piece] = u16::from_str_radix(digits, 16).ok()?;
        piece += 1;
        rest = behind.unwrap_or("");
    }
    match compress {
        // The pieces behind the `::` go to the end.
        Some(compress) => address[compress..].rotate_right(8 - piece),
        None if piece != 8 => return None,
        None => {}
    }
    Some(address)
}

/// The end of an IPv6 address that is written as an IPv4 one. The standard takes four decimal numbers without a leading zero; Chrome
/// 159 takes what is a number in an IPv4 address.
fn v4_in_v6(input: &str) -> Option<u32> {
    let parts: Vec<u64> = input.split('.').map(number).collect::<Option<_>>()?;
    let is_one = parts.len() == 4 && parts.iter().all(|part| *part < 256);
    is_one.then(|| parts.iter().fold(0, |sum, part| sum << 8 | *part as u32))
}

/// The opaque-host parser.
fn opaque(input: &str, kind: Kind) -> Option<Host> {
    // Chrome 159 looks at the lower byte alone of a character's first unit, so that U+0123 is as forbidden as `#`.
    let is_out = |c: char| match kind {
        Kind::OpaqueOfUnits => is_forbidden(char::from(c.encode_utf16(&mut [0; 2])[0] as u8)),
        _ => is_forbidden(c),
    };
    if input.contains(is_out) {
        return None;
    }
    if input.is_empty() {
        return Some(Host::Empty);
    }
    let mut out = String::new();
    percent::encode_all(input, C0_CONTROL, &mut out);
    Some(Host::Opaque(out))
}

/// The IPv6 serializer.
fn write_v6(pieces: &[u16; 8], f: &mut fmt::Formatter<'_>) -> fmt::Result {
    // Find the IPv6 address compressed piece index: the first of the longest runs of zeros, if two stand together.
    let zeros = |from: usize| pieces[from..].iter().take_while(|p| **p == 0).count();
    let longest = (0..8).map(zeros).max().filter(|count| *count > 1);
    let compress = longest.and_then(|count| (0..8).find(|from| zeros(*from) == count));
    let mut i = 0;
    while i < 8 {
        if compress == Some(i) {
            f.write_str(if i == 0 { "::" } else { ":" })?;
            i += zeros(i);
            continue;
        }
        write!(f, "{:x}", pieces[i])?;
        if i < 7 {
            f.write_str(":")?;
        }
        i += 1;
    }
    Ok(())
}
