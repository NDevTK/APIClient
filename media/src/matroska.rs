//! RFC 9559 Matroska, in the elements of RFC 8794 EBML: the segment's information and its tracks.

use crate::{Facts, Pictures, number};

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

/// The ID of the element that begins here, and how many bytes its head and its content have.
fn first(bytes: &[u8]) -> Option<(u64, usize, usize)> {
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
    let head = wide + long;
    let rest = bytes.len() - head;
    let size = match size == mask {
        true => rest,
        false => usize::try_from(size).map_or(rest, |size| size.min(rest)),
    };
    Some((id, head, size))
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

pub fn facts(bytes: &[u8]) -> Option<Facts> {
    let mut all = Elements(bytes);
    all.next().filter(|of| of.0 == HEADER)?;
    let segment = all.find(|of| of.0 == SEGMENT)?.1;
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
        let codec = find(track, CODEC).unwrap_or(&[]);
        // RFC 8794 §7.4 String Element: zeros may be behind it.
        let codec = codec.split(|byte| *byte == 0).next().unwrap_or(codec);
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
