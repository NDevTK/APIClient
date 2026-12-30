//! RFC 3533 The Ogg Encapsulation Format, of Vorbis, Opus (RFC 7845) and FLAC.

use crate::track::Codec;
use crate::{Facts, flac, number};

/// A stream of an Ogg file. Its packets may lie in pieces there, so here is a copy of them.
pub struct Stream {
    pub codec: Codec,
    pub bytes: Vec<u8>,
    /// Those behind its header.
    pub packets: Vec<Packet>,
}

pub struct Packet {
    pub at: usize,
    pub length: usize,
    /// The granule position of its page, where it is the last one that ends there.
    pub ends: Option<i64>,
}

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

/// The first stream of a file, of sound in Opus, Vorbis or FLAC. It is over where another one begins.
pub fn stream(file: &[u8]) -> Option<Stream> {
    let own = page(file, 0)?.1;
    let headers = match own {
        _ if own.starts_with(b"OpusHead") => 2,
        _ if own.starts_with(b"\x01vorbis") => 3,
        // RFC 9639 §10.1 Ogg Mapping: how many headers there are beside the first.
        _ if own.starts_with(b"\x7FFLAC") => 1 + number(own, 7, 2)? as usize,
        _ => return None,
    };
    let serial = file.get(14..18)?;
    let (mut bytes, mut all) = (Vec::new(), Vec::<Packet>::new());
    let (mut at, mut begins) = (0, 0);
    while let Some((position, content)) = page(file, at) {
        let (flags, sizes) = (
            file[at + 5],
            &file[at + 27..at + 27 + usize::from(file[at + 26])],
        );
        let is_own = &file[at + 14..at + 18] == serial;
        at += 27 + sizes.len() + content.len();
        if !is_own {
            continue;
        }
        if flags & 1 == 0 {
            // What the page before began and did not end is lost.
            bytes.truncate(begins);
        }
        let (mut rest, before) = (content, all.len());
        for size in sizes {
            let (own, more) = rest.split_at(rest.len().min((*size).into()));
            bytes.extend_from_slice(own);
            rest = more;
            if *size < 255 {
                let length = bytes.len() - begins;
                all.push(Packet {
                    at: begins,
                    length,
                    ends: None,
                });
                begins = bytes.len();
            }
        }
        if let Some(last) = all[before..].last_mut() {
            last.ends = i64::try_from(position).ok();
        }
    }
    bytes.truncate(begins);
    let packets = all.split_off(headers.min(all.len()));
    let mut own = all.iter().map(|of| &bytes[of.at..][..of.length]);
    let codec = match page(file, 0)?.1.first()? {
        b'O' => Codec::Opus(own.next()?.into()),
        0x7F => Codec::Flac(flac::info(own.next()?.get(13..)?)?),
        _ => {
            // As Matroska has the three.
            let all = [own.next()?, own.next()?, own.next()?];
            let mut record = vec![2];
            for of in &all[..2] {
                record.extend(std::iter::repeat_n(255, of.len() / 255));
                record.push((of.len() % 255) as u8);
            }
            Codec::Vorbis([&record, all[0], all[1], all[2]].concat().into())
        }
    };
    Some(Stream {
        codec,
        bytes,
        packets,
    })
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
