//! ISO/IEC 14496-12 §8.3 Track Structure and §8.5.2 Sample Description Box: the tracks of a movie box whose codecs somebody may play.

use super::tables::Samples;
use super::{Boxes, find, length};
use crate::track::{Codec, Track};
use crate::{flac, number};

/// One of a movie, whose bytes it reads as they are asked for.
pub struct Trak<'a> {
    pub track: Track,
    table: &'a [u8],
    pub(super) skips: i64,
}

impl<'a> Trak<'a> {
    /// None of a file in fragments, which has them there.
    pub fn samples(&self) -> Option<Samples<'a>> {
        Samples::of(self.table, self.skips)
    }
}

/// The tracks of what is in a movie box, in its order.
pub fn tracks(movie: &[u8]) -> impl Iterator<Item = Trak<'_>> {
    let scale = find(movie, &[b"mvhd"]).and_then(length);
    let scale = scale.map_or(1, |(_, scale)| scale.max(1));
    let all = Boxes(movie).filter(|(name, _)| *name == b"trak");
    all.filter_map(move |(_, trak)| one(trak, scale))
}

fn one(trak: &[u8], movie_scale: u64) -> Option<Trak<'_>> {
    let header = find(trak, &[b"tkhd"])?;
    let id = number(header, if header.first() == Some(&1) { 20 } else { 12 }, 4)?;
    let media = find(trak, &[b"mdia"])?;
    let (_, scale) = length(find(media, &[b"mdhd"])?)?;
    let scale = u32::try_from(scale).ok()?.max(1);
    let table = find(media, &[b"minf", b"stbl"])?;
    let entries = find(table, &[b"stsd"])?.get(8..)?;
    let (name, entry) = Boxes(entries).next()?;
    let edits = find(trak, &[b"edts", b"elst"]);
    let edits = edits.and_then(|of| skips(of, movie_scale, scale));
    let entry = described(name, entry)?;
    Some(Trak {
        track: Track {
            id: id as u32,
            codec: entry.codec,
            is_encrypted: entry.is_encrypted,
            scale,
            coded: entry.coded,
        },
        table,
        skips: edits.unwrap_or(0),
    })
}

/// §8.6.6 Edit List Box, for as much of it as Chrome 159 keeps to (`TrackRunIterator::Init`): a first edit of nothing has the track begin later, and
/// where the next one begins is what is shown first.
fn skips(list: &[u8], movie_scale: u64, scale: u32) -> Option<i64> {
    let wide = if list.first()? == &1 { 8 } else { 4 };
    let count = usize::try_from(number(list, 4, 4)?).ok()?;
    let rows = list.get(8..)?.chunks_exact(2 * wide + 4).take(count);
    let mut rows = rows.map(|row| {
        let from = number(row, wide, wide).expect("a whole row");
        let from = if wide == 4 {
            i64::from(from as u32 as i32)
        } else {
            from as i64
        };
        (number(row, 0, wide).expect("a whole row"), from)
    });
    let (long, from) = rows.next()?;
    if from >= 0 {
        return Some(from);
    }
    let later = u128::from(long) * u128::from(scale) / u128::from(movie_scale);
    let later = i64::try_from(later).ok()?;
    let from = rows.next().map_or(0, |(_, from)| from.max(0));
    Some(from - later)
}

struct Described {
    codec: Codec,
    is_encrypted: bool,
    coded: Option<[u32; 2]>,
}

/// §12.1.3 and §12.2.3 Sample entry, or none of a codec that is not known here.
fn described(name: &[u8], entry: &[u8]) -> Option<Described> {
    let is_encrypted = matches!(name, b"encv" | b"enca");
    let (is_video, more) = match name {
        b"mp4a" | b"Opus" | b"fLaC" | b".mp3" | b"enca" => (false, of_sound(entry)?),
        _ => (true, entry.get(78..)?),
    };
    let format = match is_encrypted {
        // ISO/IEC 23001-7 and §8.12: what the entry was before.
        true => find(more, &[b"sinf", b"frma"])?.get(..4)?,
        false => name,
    };
    let own = |name| find(more, &[name]).map(Box::from);
    let codec = match format {
        b"avc1" | b"avc3" => Codec::Avc(own(b"avcC")?),
        b"vp08" => Codec::Vp8,
        b"vp09" => Codec::Vp9,
        b"av01" => Codec::Av1(own(b"av1C")?),
        b"Opus" => Codec::Opus(headed(find(more, &[b"dOps"])?)?),
        // Encapsulation of FLAC in ISOBMFF §3.3.2 FLAC Specific Box.
        b"fLaC" => Codec::Flac(flac::info(find(more, &[b"dfLa"])?.get(4..)?)?),
        b".mp3" => Codec::Mp3,
        // Of QuickTime's version 1 the box lies in another one.
        b"mp4a" => of_mpeg(find(more, &[b"esds"]).or_else(|| find(more, &[b"wave", b"esds"]))?)?,
        _ => return None,
    };
    let side = |at| number(entry, at, 2).map(|of| of as u32);
    let coded = is_video.then(|| Some([side(24)?, side(26)?])).flatten();
    Some(Described {
        codec,
        is_encrypted,
        coded,
    })
}

/// The boxes in the entry of a sound, which QuickTime has behind more numbers of its versions 1 and 2.
fn of_sound(entry: &[u8]) -> Option<&[u8]> {
    match number(entry, 8, 2)? {
        1 => entry.get(44..),
        2 => entry.get(64..),
        _ => entry.get(28..),
    }
}

/// ISO/IEC 14496-1 §7.2.6 Object Descriptor Components: the DecoderConfigDescriptor of an elementary stream.
fn of_mpeg(stream: &[u8]) -> Option<Codec> {
    /// "ES_DescrTag", "DecoderConfigDescrTag" and "DecSpecificInfoTag".
    const STREAM: u8 = 3;
    const DECODER: u8 = 4;
    const SPECIFIC: u8 = 5;
    let stream = descriptor(stream.get(4..)?, STREAM)?;
    let flags = *stream.get(2)?;
    let mut at = 3 + if flags & 0x80 != 0 { 2 } else { 0 };
    if flags & 0x40 != 0 {
        at += 1 + usize::from(*stream.get(at)?);
    }
    at += if flags & 0x20 != 0 { 2 } else { 0 };
    let decoder = descriptor(stream.get(at..)?, DECODER)?;
    match decoder.first()? {
        0x40 | 0x66..=0x68 => {
            let specific = descriptor(decoder.get(13..)?, SPECIFIC)?;
            Some(Codec::Aac(specific.into()))
        }
        0x69 | 0x6B => Some(Codec::Mp3),
        _ => None,
    }
}

/// What is in the first descriptor of this tag: §8.3.3 "Expandable classes".
fn descriptor(mut bytes: &[u8], tag: u8) -> Option<&[u8]> {
    loop {
        let own = *bytes.first()?;
        let (mut size, mut head) = (0usize, 1);
        loop {
            let next = *bytes.get(head)?;
            head += 1;
            size = size << 7 | usize::from(next & 0x7F);
            if next & 0x80 == 0 || head > 4 {
                break;
            }
        }
        let end = (head + size).min(bytes.len());
        if own == tag {
            return Some(&bytes[head..end]);
        }
        bytes = &bytes[end..];
    }
}

/// Encapsulation of Opus in ISOBMFF §4.3.2 Opus Specific Box, as the header that RFC 7845 §5.1 has for the same: of another version, and with its numbers from the lowest byte on.
fn headed(own: &[u8]) -> Option<Box<[u8]>> {
    let ([version, count, skip, skip2, rate @ .., gain, gain2], rest) =
        own.split_first_chunk::<10>()?;
    if *version != 0 {
        return None;
    }
    let mut all = b"OpusHead\x01".to_vec();
    all.extend([*count, *skip2, *skip]);
    all.extend(rate.iter().rev());
    all.extend([*gain2, *gain]);
    all.extend(rest);
    Some(all.into())
}
