//! ISO/IEC 14496-12 ISO base media file format: the boxes, and what the movie box says of a file.

pub mod fragment;
pub mod movie;
pub mod tables;
#[cfg(test)]
mod tests;

use crate::track::{Codec, Sample, Track};
use crate::{Facts, Pictures, number};

/// The boxes of a run of bytes: the name of each, and what is in it.
pub(crate) struct Boxes<'a>(pub(crate) &'a [u8]);

impl<'a> Iterator for Boxes<'a> {
    type Item = (&'a [u8], &'a [u8]);

    /// §4.2 Object Structure. A box that says more than there is holds what there is.
    fn next(&mut self) -> Option<Self::Item> {
        let (size, name) = (number(self.0, 0, 4)?, self.0.get(4..8)?);
        let (size, head) = match size {
            0 => (self.0.len() as u64, 8),
            1 => (number(self.0, 8, 8)?, 16),
            size => (size, 8),
        };
        let end = usize::try_from(size).ok()?.min(self.0.len());
        let content = self.0.get(head..end)?;
        self.0 = &self.0[end..];
        Some((name, content))
    }
}

/// How a box begins: its name, how many bytes stand before its content, and how many it has with them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Head {
    pub name: [u8; 4],
    pub head: usize,
    pub size: u64,
}

/// The head of the box that begins there, or none while not all of it came. One that is to have what is left has a size of 0.
pub fn head(bytes: &[u8]) -> Option<Head> {
    let name = *bytes.get(4..)?.first_chunk()?;
    let (size, head) = match number(bytes, 0, 4)? {
        1 => (number(bytes, 8, 8)?, 16),
        size => (size, 8),
    };
    Some(Head { name, head, size })
}

/// What is in each box of this name that no other is around, with where the box begins: of the last as much as there is.
pub fn outer<'a>(file: &'a [u8], name: &'static [u8; 4]) -> impl Iterator<Item = (u64, &'a [u8])> {
    let mut boxes = Boxes(file);
    let all = std::iter::from_fn(move || {
        let at = file.len() - boxes.0.len();
        boxes.next().map(|(own, content)| (at as u64, own, content))
    });
    all.filter_map(move |(at, own, content)| (own == name).then_some((at, content)))
}

/// The first track of a file whose codec is one of these and which is not encrypted, and its samples, in the order in which they are decoded: those of its tables, and then those
/// of its fragments up to one that is none.
pub fn samples(file: &[u8], is_one: impl Fn(&Codec) -> bool) -> Option<(Track, Vec<Sample>)> {
    let movie = outer(file, b"moov").next()?.1;
    let tracks: Vec<_> = movie::tracks(movie).collect();
    let is_one = |of: &&movie::Trak<'_>| is_one(&of.track.codec) && !of.track.is_encrypted;
    let own = tracks.iter().find(is_one)?;
    let mut samples: Vec<_> = own.samples().into_iter().flatten().collect();
    for (at, content) in outer(file, b"moof") {
        let Ok(all) = fragment::samples(content, at, (movie, &tracks)) else {
            break;
        };
        let its = all.into_iter().filter(|(id, _)| *id == own.track.id);
        samples.extend(its.flat_map(|(_, all)| all));
    }
    Some((own.track.clone(), samples))
}

/// The first box of that way of names.
pub(crate) fn find<'a>(mut bytes: &'a [u8], way: &[&[u8; 4]]) -> Option<&'a [u8]> {
    for name in way {
        bytes = Boxes(bytes).find(|of| of.0 == *name)?.1;
    }
    Some(bytes)
}

/// Units and units of a second, where a box has them behind two dates: §8.2.2 Movie Header Box, §8.4.2 Media Header Box.
fn length(header: &[u8]) -> Option<(u64, u64)> {
    let (at, wide) = match header.first()? {
        1 => (20, 8),
        _ => (12, 4),
    };
    let (scale, units) = (number(header, at, 4)?, number(header, at + 4, wide)?);
    let is_unknown = units == u64::MAX >> (64 - 8 * wide);
    Some((if is_unknown { 0 } else { units }, scale))
}

/// The codecs that Chrome 159 has a decoder for on Linux, by the names of their sample entries.
const VIDEOS: [(&[u8; 4], Option<Pictures>); 6] = [
    (b"avc1", Some(Pictures::H264)),
    (b"avc3", Some(Pictures::H264)),
    (b"av01", Some(Pictures::Av1)),
    (b"vp08", Some(Pictures::Vp8)),
    (b"vp09", Some(Pictures::Vp9)),
    // It says behind which key.
    (b"encv", None),
];
const SOUNDS: [&[u8; 4]; 5] = [b"mp4a", b"fLaC", b"Opus", b".mp3", b"enca"];

pub fn facts(bytes: &[u8]) -> Option<Facts> {
    let first = Boxes(bytes).next()?.0;
    if !matches!(
        first,
        b"ftyp" | b"styp" | b"moov" | b"wide" | b"free" | b"mdat" | b"skip"
    ) {
        return None;
    }
    let movie = find(bytes, &[b"moov"])?;
    let (_, movie_scale) = length(find(movie, &[b"mvhd"])?)?;
    let (mut facts, mut end) = (Facts::default(), 0f64);
    for (_, track) in Boxes(movie).filter(|of| of.0 == b"trak") {
        let Some(entry) = find(track, &[b"mdia", b"minf", b"stbl", b"stsd"]) else {
            continue;
        };
        let codec = entry.get(8..).and_then(|entries| Boxes(entries).next());
        let Some((codec, _)) = codec else {
            continue;
        };
        let video = VIDEOS.iter().find(|(of, _)| *of == codec);
        let is_video = video.is_some();
        if !is_video && !SOUNDS.iter().any(|of| *of == codec) {
            continue;
        }
        if let Some((_, pictures)) = video.filter(|_| facts.size.is_none()) {
            facts.size = find(track, &[b"tkhd"]).and_then(size);
            facts.pictures = *pictures;
        }
        facts.has_sound |= !is_video;
        let header = find(track, &[b"mdia", b"mdhd"]).and_then(length);
        if let Some((units, scale)) = header.filter(|of| of.1 != 0) {
            let shown = find(track, &[b"edts", b"elst"]).and_then(edited);
            let shown = shown.map(|of| (of * scale as f64 / movie_scale.max(1) as f64).round());
            let units = units as f64;
            end = end.max(shown.map_or(units, |shown| shown.min(units)) / scale as f64);
        }
    }
    if end == 0.0
        && let Some(more) = find(movie, &[b"mvex", b"mehd"])
    {
        let units = extended(more).unwrap_or(0);
        end = units as f64 / movie_scale.max(1) as f64;
    }
    // Chrome counts in microseconds.
    let end = (end * 1e6).round() / 1e6;
    facts.duration = if end > 0.0 { end } else { f64::INFINITY };
    Some(facts)
}

/// How many seconds the presentation of a movie box has, for a MediaSource: `mp4_stream_parser.cc`. Infinite for one that does not say.
pub fn duration(movie: &[u8]) -> f64 {
    let header = find(movie, &[b"mvhd"]).and_then(length);
    let (units, scale) = header.unwrap_or((0, 1));
    let extended = find(movie, &[b"mvex", b"mehd"]).and_then(extended);
    let units = extended.filter(|units| *units > 0).unwrap_or(units);
    match units {
        0 => f64::INFINITY,
        units => (units as f64 / scale.max(1) as f64 * 1e6).round() / 1e6,
    }
}

/// §8.8.2 Movie Extends Header Box: how long the fragments are together.
fn extended(header: &[u8]) -> Option<u64> {
    let wide = if header.first() == Some(&1) { 8 } else { 4 };
    number(header, 4, wide)
}

/// §8.6.6 Edit List Box: how long the edits are together, in the units of the movie.
fn edited(list: &[u8]) -> Option<f64> {
    let wide = if list.first()? == &1 { 8 } else { 4 };
    let count = number(list, 4, 4)?;
    let mut all = 0.0;
    for entry in list
        .get(8..)?
        .chunks_exact(2 * wide + 4)
        .take(usize::try_from(count).ok()?)
    {
        all += number(entry, 0, wide)? as f64;
    }
    (all > 0.0).then_some(all)
}

/// §8.3.2 Track Header Box: the size, on its side where the matrix turns the picture by a quarter.
fn size(header: &[u8]) -> Option<[u32; 2]> {
    let at = if header.first() == Some(&1) { 52 } else { 40 };
    let turns = number(header, at, 4)? == 0 && number(header, at + 4, 4)? != 0;
    let side = |at| number(header, at, 4).map(|side| (side >> 16) as u32);
    let (width, height) = (side(at + 36)?, side(at + 40)?);
    Some(if turns {
        [height, width]
    } else {
        [width, height]
    })
}
