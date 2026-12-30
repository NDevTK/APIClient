//! RFC 9639 FLAC as a file of its own, whose frames say themselves where they are.

use crate::track::{Codec, Sample, Track};
use crate::{Facts, number};

/// §8.2 Streaminfo, by the metadata blocks of a stream, of which it is the first.
pub fn info(blocks: &[u8]) -> Option<Box<[u8]>> {
    let own = blocks.get(4..38).filter(|_| blocks[0] & 0x7F == 0);
    own.map(Box::from)
}

/// The samples of all and those of a second.
fn counts(bytes: &[u8]) -> Option<(u64, u32)> {
    let packed = number(bytes, 18, 8).filter(|_| bytes.starts_with(b"fLaC"))?;
    let rate = (packed >> 44) as u32;
    (rate > 0).then_some((packed & 0xF_FFFF_FFFF, rate))
}

/// A file that does not know how many samples it has is as long as it plays.
pub fn facts(bytes: &[u8]) -> Option<Facts> {
    let (samples, rate) = counts(bytes)?;
    let duration = match samples {
        0 => f64::INFINITY,
        samples => samples as f64 / f64::from(rate),
    };
    Some(Facts {
        duration: (duration * 1e6).round() / 1e6,
        size: None,
        pictures: None,
        has_sound: true,
    })
}

/// §9.1 Frame Header: how many samples it has, and its coded number, or none of bytes that are no such header.
pub fn header(bytes: &[u8]) -> Option<(u32, u64)> {
    let &[0xFF, second @ (0xF8 | 0xF9), third, fourth, first, ..] = bytes else {
        return None;
    };
    let (size, rate) = (third >> 4, third & 15);
    if size == 0 || rate == 15 || fourth >> 4 > 10 || fourth >> 1 & 7 == 3 || fourth & 1 != 0 {
        return None;
    }
    // §9.1.5 Coded Number
    let more = first.leading_ones() as usize;
    if more == 1 || more > 7 {
        return None;
    }
    let count = more.max(1);
    let mut coded = u64::from(first) & (0x7F >> more);
    for of in bytes.get(5..4 + count)? {
        coded = coded << 6 | u64::from(of & 0x3F);
    }
    let at = 4 + count;
    let (size, wide) = match size {
        1 => (192, 0),
        6 => (number(bytes, at, 1)? as u32 + 1, 1),
        7 => (number(bytes, at, 2)? as u32 + 1, 2),
        of @ 2..=5 => (144 << of, 0),
        of => (1 << of, 0),
    };
    let end = at
        + wide
        + match rate {
            12 => 1,
            13 | 14 => 2,
            _ => 0,
        };
    // §9.1.8 Frame Header CRC
    let sum = bytes.get(..end)?.iter().fold(0u8, |sum, of| {
        (0..8).fold(sum ^ of, |sum, _| {
            sum << 1 ^ if sum & 0x80 != 0 { 7 } else { 0 }
        })
    });
    // Of a stream whose frames are all as long it is the number of the frame.
    let first = if second & 1 == 0 {
        coded * u64::from(size)
    } else {
        coded
    };
    (bytes.get(end) == Some(&sum)).then_some((size, first))
}

/// The frames of a file. Each ends where the next one begins, which is the one that goes on with its samples.
pub fn samples(bytes: &[u8]) -> Option<(Track, Vec<Sample>)> {
    let (_, rate) = counts(bytes)?;
    let mut at = 4;
    loop {
        // §8.1 Metadata Block Header
        let head = number(bytes, at, 4)?;
        at += 4 + (head & 0xFF_FFFF) as usize;
        if head >> 31 != 0 {
            break;
        }
    }
    let mut all: Vec<Sample> = Vec::new();
    let is_one = |at: &usize| bytes[*at] == 0xFF;
    for at in (at..bytes.len()).filter(is_one) {
        let Some((count, first)) = header(&bytes[at..]) else {
            continue;
        };
        let first = i64::try_from(first).ok()?;
        if let Some(last) = all.last_mut() {
            // The last one of a stream whose frames are as long as each other may be shorter, and its number stands for more than its samples.
            let is_next = first == last.shown + i64::from(last.duration);
            let is_last = count < last.duration && first % i64::from(count) == 0;
            if !is_next && !is_last {
                continue;
            }
            last.length = (at as u64 - last.at) as u32;
        }
        let shown = all
            .last()
            .map_or(first, |of| of.shown + i64::from(of.duration));
        all.push(Sample {
            at: at as u64,
            length: (bytes.len() - at) as u32,
            decoded: shown,
            shown,
            duration: count,
            is_sync: true,
        });
    }
    let track = Track {
        id: 0,
        codec: Codec::Flac(info(bytes.get(4..)?)?),
        is_encrypted: false,
        scale: rate,
        coded: None,
    };
    Some((track, all))
}
