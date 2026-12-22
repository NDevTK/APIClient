//! quiche/quic/core/quic_tag.cc at ac027f30: QuicTag, a four-byte label whose first character is its low byte,
//! as a connection option or a transport parameter's Google tag carries it.

pub type QuicTag = u32;
pub type QuicTagVector = Vec<QuicTag>;

/// The tag whose bytes, low first, are `a`, `b`, `c`, `d`.
pub const fn make_quic_tag(a: u8, b: u8, c: u8, d: u8) -> QuicTag {
    a as u32 | (b as u32) << 8 | (c as u32) << 16 | (d as u32) << 24
}

pub fn contains_quic_tag(tag_vector: &[QuicTag], tag: QuicTag) -> bool {
    tag_vector.contains(&tag)
}

/// The first of `our_tags` that `their_tags` also holds, with its index in `their_tags`.
pub fn find_mutual_quic_tag(
    our_tags: &[QuicTag],
    their_tags: &[QuicTag],
) -> Option<(QuicTag, usize)> {
    our_tags.iter().find_map(|&ours| {
        their_tags
            .iter()
            .position(|&theirs| theirs == ours)
            .map(|j| (ours, j))
    })
}

/// absl::ascii_isprint: ' ' through '~'.
fn ascii_isprint(c: u8) -> bool {
    (0x20..=0x7e).contains(&c)
}

/// absl::StripAsciiWhitespace, whose whitespace is absl::ascii_isspace's.
pub(crate) fn strip_ascii_whitespace(s: &[u8]) -> &[u8] {
    let space = |c: &u8| matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r');
    let start = s.iter().position(|c| !space(c)).unwrap_or(s.len());
    let end = s.iter().rposition(|c| !space(c)).map_or(start, |i| i + 1);
    &s[start..end]
}

/// absl::HexStringToBytes: the bytes an even number of hex digits spell, or None.
fn hex_string_to_bytes(s: &[u8]) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    s.chunks(2)
        .map(|pair| {
            let hi = char::from(pair[0]).to_digit(16)?;
            let lo = char::from(pair[1]).to_digit(16)?;
            Some((hi * 16 + lo) as u8)
        })
        .collect()
}

/// The tag's four characters when each is printable, a last NUL or 0xff shown as a space; otherwise its bytes,
/// low first, in hex. The zero tag is "0".
pub fn quic_tag_to_string(tag: QuicTag) -> String {
    if tag == 0 {
        return "0".into();
    }
    let mut chars = tag.to_le_bytes();
    if matches!(chars[3], 0 | 0xff) {
        chars[3] = b' ';
    }
    if chars.iter().all(|&c| ascii_isprint(c)) {
        return chars.iter().map(|&c| char::from(c)).collect();
    }
    tag.to_le_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A tag from up to four characters, or from eight hex digits; whitespace around it is ignored, and characters
/// past the fourth fall off the high end.
pub fn parse_quic_tag(tag_string: &[u8]) -> QuicTag {
    let mut tag_string = strip_ascii_whitespace(tag_string).to_vec();
    if tag_string.len() == 8
        && let Some(bytes) = hex_string_to_bytes(&tag_string)
    {
        tag_string = bytes;
    }
    tag_string
        .iter()
        .rev()
        .fold(0u32, |tag, &c| (tag << 8) | u32::from(c))
}

/// The tags of a comma-separated list; an empty item is the zero tag.
pub fn parse_quic_tag_vector(tags_string: &[u8]) -> QuicTagVector {
    let tags_string = strip_ascii_whitespace(tags_string);
    if tags_string.is_empty() {
        return Vec::new();
    }
    tags_string
        .split(|&c| c == b',')
        .map(parse_quic_tag)
        .collect()
}
