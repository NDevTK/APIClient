//! RFC 9559 Matroska, in the elements of RFC 8794 EBML: the segment's information, its tracks, and the frames in its clusters.

pub mod stream;

use crate::track::{Codec, Sample, Track};
use crate::{Facts, Pictures, flac, number};

/// The elements of a run of bytes: the ID of each with its marker, and what is in it. One of an unknown size holds all that follows.
struct Elements<'a>(&'a [u8]);

impl<'a> Iterator for Elements<'a> {
    type Item = (u64, &'a [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        let (id, head, size) = first(self.0)?;
        let content = &self.0[head..head + size];
        self.0 = &self.0[head + size..];
        Some((id, content))
    }
}

/// RFC 8794 §5 and §6: the ID of the element that begins here, how many bytes its head has, and how many its content has, if it says so. None where the head is
/// cut off, or is none.
fn head(bytes: &[u8]) -> Option<(u64, usize, Option<u64>)> {
    let wide = bytes.first()?.leading_zeros() as usize + 1;
    if wide > 4 {
        return None;
    }
    let id = number(bytes, 0, wide)?;
    let long = bytes.get(wide)?.leading_zeros() as usize + 1;
    if long > 8 {
        return None;
    }
    let mask = (1u64 << (7 * long)) - 1;
    let size = number(bytes, wide, long)? & mask;
    Some((id, wide + long, (size != mask).then_some(size)))
}

/// The element that begins here, whose content has no more bytes than there are.
fn first(bytes: &[u8]) -> Option<(u64, usize, usize)> {
    let (id, head, size) = head(bytes)?;
    let rest = bytes.len() - head;
    let size = size.and_then(|of| usize::try_from(of).ok());
    Some((id, head, size.map_or(rest, |size| size.min(rest))))
}

const HEADER: u64 = 0x1A45_DFA3;
const SEGMENT: u64 = 0x1853_8067;
const INFO: u64 = 0x1549_A966;
const SCALE: u64 = 0x2A_D7B1;
const DURATION: u64 = 0x4489;
const TRACKS: u64 = 0x1654_AE6B;
const TRACK: u64 = 0xAE;
const CODEC: u64 = 0x86;
const VIDEO: u64 = 0xE0;
/// PixelWidth and PixelHeight, and DisplayWidth and DisplayHeight.
const PIXELS: [u64; 2] = [0xB0, 0xBA];
const SHOWN: [u64; 2] = [0x54B0, 0x54BA];
const CLUSTER: u64 = 0x1F43_B675;
const TIMESTAMP: u64 = 0xE7;
const SIMPLE_BLOCK: u64 = 0xA3;
const BLOCK_GROUP: u64 = 0xA0;
const BLOCK: u64 = 0xA1;
/// DisplayUnit, which is 0 for pixels.
const UNIT: u64 = 0x54B2;
/// Of a track.
const NUMBER: u64 = 0xD7;
const PRIVATE: u64 = 0x63A2;
const DELAY: u64 = 0x56AA;
const USUAL: u64 = 0x23_E383;
const ENCODINGS: u64 = 0x6D80;
const ENCODING: u64 = 0x6240;
const ENCODING_TYPE: u64 = 0x5033;
const SOUND: u64 = 0xE1;
/// SamplingFrequency, Channels and BitDepth.
const RATE: u64 = 0xB5;
const CHANNELS: u64 = 0x9F;
const DEPTH: u64 = 0x6264;
/// Of a group with one block.
const LONG: u64 = 0x9B;
const REFERENCE: u64 = 0xFB;

fn find(bytes: &[u8], id: u64) -> Option<&[u8]> {
    Elements(bytes).find(|of| of.0 == id).map(|of| of.1)
}

fn unsigned(bytes: &[u8]) -> Option<u64> {
    (bytes.len() <= 8).then(|| number(bytes, 0, bytes.len()))?
}

fn float(bytes: &[u8]) -> Option<f64> {
    match bytes.len() {
        4 => Some(f64::from(f32::from_be_bytes(bytes.try_into().ok()?))),
        8 => Some(f64::from_be_bytes(bytes.try_into().ok()?)),
        _ => None,
    }
}

/// When the last block begins, for a file that was written as it came and does not say how long it is. A cluster in it need not say so
/// either, so what is in one is read as if it stood beside it.
fn last_block(mut rest: &[u8]) -> Option<f64> {
    let (mut last, mut from) = (None::<f64>, 0.0);
    while let Some((id, head, size)) = first(rest) {
        let content = &rest[head..head + size];
        let block = match id {
            CLUSTER | BLOCK_GROUP => {
                rest = &rest[head..];
                continue;
            }
            TIMESTAMP => {
                from = unsigned(content).unwrap_or(0) as f64;
                &[]
            }
            SIMPLE_BLOCK | BLOCK => content,
            _ => &[],
        };
        // §10.1 Block Structure: a track's number in one byte or more, and the time from the cluster's.
        if let Some(track) = block.first()
            && let Some(time) = number(block, track.leading_zeros() as usize + 1, 2)
        {
            last = Some(
                last.unwrap_or(0.0)
                    .max(from + f64::from(time as u16 as i16)),
            );
        }
        rest = &rest[head + size..];
    }
    last
}

/// A track, with what the times of its frames are reckoned with, in nanoseconds.
struct Own {
    number: u64,
    track: Track,
    /// CodecDelay: so much earlier is each heard than its block says.
    delay: i64,
    /// DefaultDuration
    usual: Option<i64>,
    /// TimestampScale
    scale: i64,
}

/// The times of a sample are in microseconds here, in which Chrome counts.
const MICROS: u32 = 1_000_000;

fn name(track: &[u8]) -> &[u8] {
    let codec = find(track, CODEC).unwrap_or(&[]);
    // RFC 8794 §7.4 String Element: zeros may be behind it.
    codec.split(|byte| *byte == 0).next().unwrap_or(codec)
}

/// What a decoder of a track needs, or none of one that nobody plays.
fn codec(track: &[u8]) -> Option<Codec> {
    let own = || find(track, PRIVATE).map(Box::from);
    Some(match name(track) {
        b"V_VP8" => Codec::Vp8,
        b"V_VP9" => Codec::Vp9,
        b"V_AV1" => Codec::Av1(own()?),
        b"V_MPEG4/ISO/AVC" => Codec::Avc(own()?),
        b"A_OPUS" => Codec::Opus(own()?),
        b"A_VORBIS" => Codec::Vorbis(own()?),
        b"A_FLAC" => Codec::Flac(flac::info(find(track, PRIVATE)?.get(4..)?)?),
        b"A_AAC" => Codec::Aac(own()?),
        b"A_MPEG/L3" => Codec::Mp3,
        b"A_PCM/INT/LIT" => Codec::Pcm(format(track, 1)?),
        b"A_PCM/FLOAT/IEEE" => Codec::Pcm(format(track, 3)?),
        _ => return None,
    })
}

/// The format chunk of a WAVE file for samples that are not coded, by the number of their format in that.
fn format(track: &[u8], format: u16) -> Option<Box<[u8]>> {
    let sound = find(track, SOUND)?;
    let side = |id| find(sound, id).and_then(unsigned);
    let rate = find(sound, RATE).and_then(float).unwrap_or(8000.0) as u32;
    let channels = u16::try_from(side(CHANNELS).unwrap_or(1)).ok()?;
    let bits = u16::try_from(side(DEPTH)?).ok()?;
    let block = channels.checked_mul(bits.div_ceil(8))?;
    let words = [format, channels];
    let mut all: Vec<u8> = words.iter().flat_map(|of| of.to_le_bytes()).collect();
    all.extend(rate.to_le_bytes());
    all.extend(rate.checked_mul(block.into())?.to_le_bytes());
    all.extend([block, bits].iter().flat_map(|of| of.to_le_bytes()));
    Some(all.into())
}

/// The tracks of a segment that somebody plays, by its information and its tracks.
///
/// Residual. Not covered: frames whose first bytes stand in the track alone (ContentCompAlgo 3), which Matroska files have and WebM's may not. The next diff builds: a
/// sample with bytes before its own. Absence shows as: a file of MKVToolNix that plays in Chrome and is broken here.
fn tracks(segment: &[u8]) -> Vec<Own> {
    let info = find(segment, INFO).unwrap_or(&[]);
    let signed = |of: u64| i64::try_from(of).ok();
    let scale = find(info, SCALE).and_then(unsigned).and_then(signed);
    let one = |(id, track): (u64, &'_ [u8])| {
        let codec = (id == TRACK).then(|| codec(track))??;
        let number = find(track, NUMBER).and_then(unsigned)?;
        let encodings = Elements(find(track, ENCODINGS).unwrap_or(&[]));
        let mut encodings = encodings.filter(|of| of.0 == ENCODING);
        let is_encrypted = match encodings.next() {
            None => false,
            Some((_, of)) if find(of, ENCODING_TYPE).and_then(unsigned) == Some(1) => true,
            Some(_) => return None,
        };
        let video = find(track, VIDEO).filter(|_| codec.is_video());
        let side = |id| find(video?, id).and_then(unsigned);
        let coded = video.map(|_| PIXELS.map(|id| side(id).unwrap_or(0) as u32));
        let time = |id| find(track, id).and_then(unsigned).and_then(signed);
        Some(Own {
            number,
            track: Track {
                id: u32::try_from(number).ok()?,
                codec,
                is_encrypted,
                scale: MICROS,
                coded,
            },
            delay: time(DELAY).unwrap_or(0),
            usual: time(USUAL).filter(|of| *of > 0),
            scale: scale.unwrap_or(1_000_000),
        })
    };
    let all = Elements(find(segment, TRACKS).unwrap_or(&[]));
    all.filter_map(one).collect()
}

/// §10.1 Block Structure: the track that a block is of, its time from the cluster's, its flags, and its frames, from where to where each lies in it.
fn block(bytes: &[u8]) -> Option<(u64, i64, u8, Vec<[usize; 2]>)> {
    let (track, wide) = size(bytes)?;
    let time = number(bytes, wide, 2)? as u16 as i16;
    let flags = *bytes.get(wide + 2)?;
    let frames = laced(bytes, wide + 3, flags >> 1 & 3)?;
    Some((track, time.into(), flags, frames))
}

/// RFC 8794 §4 Variable-Size Integer: its value, and how many bytes it has.
fn size(bytes: &[u8]) -> Option<(u64, usize)> {
    let wide = bytes.first()?.leading_zeros() as usize + 1;
    let own = (wide <= 8).then(|| number(bytes, 0, wide))??;
    Some((own & ((1 << (7 * wide)) - 1), wide))
}

/// §10.3 Block Lacing
fn laced(bytes: &[u8], mut at: usize, lacing: u8) -> Option<Vec<[usize; 2]>> {
    if lacing == 0 {
        return Some(vec![[at, bytes.len()]]);
    }
    let count = usize::from(*bytes.get(at)?) + 1;
    at += 1;
    let mut sizes: Vec<usize> = Vec::with_capacity(count);
    match lacing {
        2 => sizes.resize(count - 1, (bytes.len() - at) / count),
        1 => {
            for _ in 1..count {
                let more = bytes[at..].iter().take_while(|byte| **byte == 255).count();
                sizes.push(255 * more + usize::from(*bytes.get(at + more)?));
                at += more + 1;
            }
        }
        _ => {
            for own in 1..count {
                let (value, wide) = size(&bytes[at..])?;
                at += wide;
                let value = i64::try_from(value).ok()?;
                sizes.push(match own {
                    1 => usize::try_from(value).ok()?,
                    _ => {
                        let last = i64::try_from(*sizes.last()?).ok()?;
                        usize::try_from(last + value - ((1 << (7 * wide - 1)) - 1)).ok()?
                    }
                });
            }
        }
    }
    let mut all = Vec::with_capacity(count);
    for size in sizes {
        let end = at.checked_add(size).filter(|end| *end <= bytes.len())?;
        all.push([at, end]);
        at = end;
    }
    all.push([at, bytes.len()]);
    Some(all)
}

/// The frames of a track in the elements of `rest`, which stands at `at` in the file. What is in a cluster is read as if it stood beside it, as one that was written as it came
/// does not say where it ends. `from`: the time of the cluster.
fn frames(rest: &[u8], at: usize, from: &mut i64, own: &Own, to: &mut Vec<Sample>) {
    let mut place = 0;
    while let Some((id, head, size)) = first(&rest[place..]) {
        let begins = place + head;
        let content = &rest[begins..begins + size];
        place = begins + size;
        // How long it is and whether it needs none before it, as its group says.
        let (within, group) = match id {
            CLUSTER => {
                place = begins;
                continue;
            }
            TIMESTAMP => {
                *from = unsigned(content)
                    .and_then(|of| i64::try_from(of).ok())
                    .unwrap_or(0);
                continue;
            }
            SIMPLE_BLOCK => (content, None),
            BLOCK_GROUP => {
                let Some(within) = find(content, BLOCK) else {
                    continue;
                };
                let long = find(content, LONG).and_then(unsigned);
                (within, Some((long, find(content, REFERENCE).is_none())))
            }
            _ => continue,
        };
        let Some((track, time, flags, all)) = block(within) else {
            continue;
        };
        if track != own.number {
            continue;
        }
        let begins = at + (within.as_ptr() as usize - rest.as_ptr() as usize);
        let long = group.and_then(|(long, _)| i64::try_from(long?).ok()?.checked_mul(own.scale));
        let long = long
            .map(|long| long / all.len() as i64)
            .or(own.usual)
            .unwrap_or(0);
        let is_sync = group.map_or(flags & 0x80 != 0, |(_, is_sync)| is_sync);
        let time = from
            .saturating_add(time)
            .saturating_mul(own.scale)
            .saturating_sub(own.delay);
        for (at, [first, end]) in (0i64..).zip(all) {
            let own = |time: i64| time.div_euclid(1000);
            let shown = time.saturating_add(at.saturating_mul(long));
            to.push(Sample {
                at: (begins + first) as u64,
                length: (end - first).try_into().unwrap_or(u32::MAX),
                decoded: own(shown),
                shown: own(shown),
                duration: u32::try_from(own(long)).unwrap_or(0),
                is_sync,
            });
        }
    }
}

/// A frame of which nothing says how long it is lasts until the next one is shown, and the last one as long as the one before it.
fn lasts(all: &mut [Sample]) {
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by_key(|at| all[*at].shown);
    let mut last = 0;
    for pair in order.windows(2) {
        let long = all[pair[1]].shown.saturating_sub(all[pair[0]].shown);
        last = u32::try_from(long).unwrap_or(0);
        let own = &mut all[pair[0]].duration;
        *own = if *own == 0 { last } else { *own };
    }
    if let Some(own) = order
        .last()
        .map(|at| &mut all[*at].duration)
        .filter(|of| **of == 0)
    {
        *own = last;
    }
}

/// The first track of a file whose codec is one of these and which is not encrypted, and its frames, in the order in which they are decoded.
pub fn samples(file: &[u8], is_one: impl Fn(&Codec) -> bool) -> Option<(Track, Vec<Sample>)> {
    let segment = segment(file)?;
    let is_one = |of: &Own| is_one(&of.track.codec) && !of.track.is_encrypted;
    let own = tracks(segment).into_iter().find(is_one)?;
    let at = segment.as_ptr() as usize - file.as_ptr() as usize;
    let mut all = Vec::new();
    frames(segment, at, &mut 0, &own, &mut all);
    lasts(&mut all);
    Some((own.track, all))
}

fn segment(file: &[u8]) -> Option<&[u8]> {
    let mut all = Elements(file);
    all.next().filter(|of| of.0 == HEADER)?;
    Some(all.find(|of| of.0 == SEGMENT)?.1)
}

pub fn facts(bytes: &[u8]) -> Option<Facts> {
    let segment = segment(bytes)?;
    let mut facts = Facts {
        duration: f64::INFINITY,
        ..Facts::default()
    };
    if let Some(info) = find(segment, INFO) {
        let scale = find(info, SCALE).and_then(unsigned).unwrap_or(1_000_000);
        let units = find(info, DURATION).and_then(float);
        let units = units.filter(|units| *units > 0.0);
        if let Some(units) = units.or_else(|| last_block(segment)) {
            facts.duration = (units * scale as f64 / 1e3).round() / 1e6;
        }
    }
    let tracks = Elements(find(segment, TRACKS)?).filter(|of| of.0 == TRACK);
    for (_, track) in tracks {
        let codec = name(track);
        let pictures = match codec {
            b"V_VP8" => Some(Pictures::Vp8),
            b"V_VP9" => Some(Pictures::Vp9),
            b"V_AV1" => Some(Pictures::Av1),
            b"V_MPEG4/ISO/AVC" => Some(Pictures::H264),
            _ => None,
        };
        let sounds = [
            &b"A_OPUS"[..],
            b"A_VORBIS",
            b"A_FLAC",
            b"A_MPEG/L3",
            b"A_AAC",
        ];
        facts.has_sound |= sounds.contains(&codec) || codec.starts_with(b"A_PCM/");
        if pictures.is_some()
            && facts.size.is_none()
            && let Some(video) = find(track, VIDEO)
        {
            let side = |id| find(video, id).and_then(unsigned);
            let is_pixels = side(UNIT).unwrap_or(0) == 0;
            let [width, height] = [0, 1].map(|axis| {
                let shown = side(SHOWN[axis]).filter(|_| is_pixels);
                shown.or(side(PIXELS[axis])).unwrap_or(0) as u32
            });
            (facts.size, facts.pictures) = (Some([width, height]), pictures);
        }
    }
    Some(facts)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// §10.3.2 and §10.3.3 have this example: 800 bytes, 500 and 1000 in a block.
    #[test]
    fn frames_that_are_laced_are_told_apart() {
        let own = |head: &[u8]| {
            let mut all = head.to_vec();
            all.resize(head.len() + 2300, 0);
            all
        };
        let sizes = |all: Vec<[usize; 2]>| all.iter().map(|of| of[1] - of[0]).collect::<Vec<_>>();
        let xiph = own(&[0x81, 0, 5, 0x02, 2, 255, 255, 255, 35, 255, 245]);
        let ebml = own(&[0x81, 0xFF, 0xFB, 0x06, 2, 0x43, 0x20, 0x5E, 0xD3]);
        for (bytes, time) in [(xiph, 5), (ebml, -5)] {
            let (track, own, _, all) = block(&bytes).expect("a block");
            assert_eq!((track, own), (1, time));
            assert_eq!(sizes(all), [800, 500, 1000]);
        }
        let same = own(&[0x40, 0x81, 0, 0, 0x04, 3]);
        let (track, _, _, all) = block(&same).expect("a block");
        assert_eq!((track, sizes(all)), (0x81, vec![575; 4]));
        assert!(
            block(&[0x81, 0, 0, 0x02, 2, 9, 9]).is_none(),
            "it ends before"
        );
    }
}
