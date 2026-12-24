//! URL §3 Hosts (domains and IP addresses).

use crate::percent::{self, C0_CONTROL};
use std::fmt;
use std::net::Ipv4Addr;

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

impl Host {
    /// §3.5 Host parsing: the host parser.
    pub fn parse(input: &str, is_opaque: bool) -> Option<Host> {
        if let Some(rest) = input.strip_prefix('[') {
            return v6(rest.strip_suffix(']')?).map(Host::V6);
        }
        if is_opaque {
            return opaque(input);
        }
        debug_assert!(!input.is_empty(), "the parser has refused a missing host");
        let domain = percent::text_of(percent::decode(input.as_bytes(), false));
        let domain = ascii(&domain)?;
        if ends_in_number(&domain) {
            return v4(&domain).map(Host::V4);
        }
        Some(Host::Domain(domain))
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

/// §3.3 IDNA: the domain parser with `beStrict` false.
fn ascii(domain: &str) -> Option<String> {
    let domain = if domain.is_ascii() {
        domain.to_ascii_lowercase()
    } else {
        renderer_unicode::idna::to_ascii(domain)?
    };
    let is_one = !domain.is_empty() && !domain.contains(is_forbidden_in_domain);
    // Where the standard refuses a space, and leaves a `*`, Chrome 159 escapes both.
    is_one.then(|| domain.replace(' ', "%20").replace('*', "%2A"))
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
    let input = input.as_bytes();
    let at = |i: usize| input.get(i).copied();
    let (mut address, mut piece, mut compress, mut i) = ([0_u16; 8], 0, None, 0);
    if at(0) == Some(b':') {
        if at(1) != Some(b':') {
            return None;
        }
        (i, piece, compress) = (2, 1, Some(1));
    }
    while let Some(c) = at(i) {
        if piece == 8 {
            return None;
        }
        if c == b':' {
            if compress.is_some() {
                return None;
            }
            i += 1;
            piece += 1;
            compress = Some(piece);
            continue;
        }
        let digits = input[i..].iter().take(4);
        let length = digits.take_while(|c| c.is_ascii_hexdigit()).count();
        let value = input[i..i + length].iter().fold(0, |value, c| {
            value * 16 + char::from(*c).to_digit(16).expect("a digit") as u16
        });
        match at(i + length) {
            Some(b'.') => {
                if length == 0 || piece > 6 {
                    return None;
                }
                let [high, low] = v4_in_v6(&input[i..])?;
                (address[piece], address[piece + 1]) = (high, low);
                piece += 2;
                break;
            }
            Some(b':') => {
                i += length + 1;
                at(i)?;
            }
            Some(_) => return None,
            None => i += length,
        }
        address[piece] = value;
        piece += 1;
    }
    match compress {
        // The pieces behind the `::` go to the end.
        Some(compress) => address[compress..].rotate_right(8 - piece),
        None if piece != 8 => return None,
        None => {}
    }
    Some(address)
}

/// The end of an IPv6 address that is written as an IPv4 one: the steps of the IPv6 parser behind a `.`.
fn v4_in_v6(input: &[u8]) -> Option<[u16; 2]> {
    let mut parts = input.split(|c| *c == b'.');
    let mut bytes = [0_u16; 4];
    for byte in &mut bytes {
        let part = parts.next()?;
        let is_one = match part {
            [b'0'] => true,
            [b'1'..=b'9', rest @ ..] => rest.len() < 3 && rest.iter().all(u8::is_ascii_digit),
            _ => false,
        };
        if !is_one {
            return None;
        }
        let value = part
            .iter()
            .fold(0, |value, c| value * 10 + u16::from(c - b'0'));
        *byte = Some(value).filter(|value| *value < 256)?;
    }
    let [a, b, c, d] = bytes;
    parts.next().is_none().then_some([a << 8 | b, c << 8 | d])
}

/// The opaque-host parser.
fn opaque(input: &str) -> Option<Host> {
    if input.contains(is_forbidden) {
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
