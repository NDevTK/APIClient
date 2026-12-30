//! RFC 3533 The Ogg Encapsulation Format, of Vorbis, Opus (RFC 7845) and FLAC.

use crate::{Facts, number};

/// A page there: its granule position, and what it holds.
fn page(bytes: &[u8], at: usize) -> Option<(u64, &[u8])> {
    let page = bytes.get(at..)?;
    if !page.starts_with(b"OggS") {
        return None;
    }
    let position = u64::from_le_bytes(page.get(6..14)?.try_into().ok()?);
    let head = 27 + usize::from(*page.get(26)?);
    let size: usize = page.get(27..head)?.iter().map(|of| usize::from(*of)).sum();
    Some((position, page.get(head..(head + size).min(page.len()))?))
}

pub fn facts(bytes: &[u8]) -> Option<Facts> {
    let (_, first) = page(bytes, 0)?;
    // How many samples a second has, and how many of the first are not heard.
    let (rate, before) = if first.starts_with(b"\x01vorbis") {
        let rate = first.get(12..16)?;
        (u32::from_le_bytes(rate.try_into().ok()?), 0)
    } else if first.starts_with(b"OpusHead") {
        let before = first.get(10..12)?;
        (48000, u16::from_le_bytes(before.try_into().ok()?))
    } else if first.starts_with(b"\x7FFLAC") {
        ((number(first, 27, 4)? >> 12) as u32, 0)
    } else {
        return None;
    };
    let last = (0..bytes.len()).rev().filter(|at| bytes[*at] == b'O');
    let mut last = last.filter_map(|at| page(bytes, at));
    let last = last.find(|(position, _)| *position != u64::MAX);
    let samples = last
        .map_or(0, |(position, _)| position)
        .saturating_sub(before.into());
    let duration = samples as f64 / f64::from(rate.max(1));
    Some(Facts {
        duration: (duration * 1e6).round() / 1e6,
        size: None,
        pictures: None,
        has_sound: true,
    })
}
