//! ISO/IEC 11172-3 and 13818-3 MPEG audio, of layer III, and ADTS of ISO/IEC 13818-7.

use crate::track::{Codec, Sample, Track};
use crate::{Facts, number};

/// Kilobits a second of layer III by the header's index, of MPEG-1 and of the others.
const RATES: [[u32; 15]; 2] = [
    [
        0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ],
    [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
];

/// Samples a second by an ADTS header's index.
const SOUNDS: [u32; 13] = [
    96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350,
];

/// A frame: how many bytes it has, how many samples, how many of them a second has, and where the tag of an encoder can be in it.
struct Frame {
    size: usize,
    /// Bits a second, or 0 where the header does not say.
    bits: u32,
    samples: u32,
    rate: u32,
    tag: usize,
}

fn layer_three(bytes: &[u8], at: usize) -> Option<Frame> {
    let head = number(bytes, at, 4)? as u32;
    if head >> 21 != 0x7FF || head >> 17 & 3 != 1 {
        return None;
    }
    let version = head >> 19 & 3;
    let is_first = version == 3;
    let rate = *[44100, 48000, 32000].get((head >> 10 & 3) as usize)?;
    let rate = match version {
        3 => rate,
        2 => rate / 2,
        0 => rate / 4,
        _ => return None,
    };
    let kilobits = *RATES[usize::from(!is_first)].get((head >> 12 & 15) as usize)?;
    if kilobits == 0 {
        return None;
    }
    let samples = if is_first { 1152 } else { 576 };
    let size = samples / 8 * kilobits * 1000 / rate + (head >> 9 & 1);
    let is_mono = head >> 6 & 3 == 3;
    let side = match (is_first, is_mono) {
        (true, false) => 32,
        (true, true) | (false, false) => 17,
        (false, true) => 9,
    };
    Some(Frame {
        size: size as usize,
        bits: kilobits * 1000,
        samples,
        rate,
        tag: 4 + side,
    })
}

fn adts(bytes: &[u8], at: usize) -> Option<Frame> {
    let head = number(bytes, at, 7)?;
    if head >> 44 != 0xFFF || head >> 49 & 3 != 0 {
        return None;
    }
    let size = (head >> 13 & 0x1FFF) as usize;
    let rate = *SOUNDS.get((head >> 34 & 15) as usize)?;
    (size >= 7).then_some(Frame {
        size,
        bits: 0,
        samples: 1024,
        rate,
        tag: 0,
    })
}

type Reads = fn(&[u8], usize) -> Option<Frame>;

/// Where the first frame begins, that, and what reads one.
fn begins(bytes: &[u8]) -> Option<(usize, Frame, Reads)> {
    let mut at = 0;
    // ID3v2, whose size has seven bits in each byte.
    while bytes.get(at..)?.starts_with(b"ID3") {
        let size = bytes.get(at + 6..at + 10)?.iter();
        let size = size.fold(0, |all, byte| all << 7 | usize::from(byte & 0x7F));
        at += 10 + size;
    }
    let reads: Reads = match layer_three(bytes, at) {
        Some(_) => layer_three,
        None => adts,
    };
    let first = reads(bytes, at)?;
    let behind = at + first.size;
    // Two frames in a row, where there is place for them, tell sound from any bytes that begin like it.
    let is_one = behind + 7 > bytes.len() || reads(bytes, behind).is_some();
    is_one.then_some((at, first, reads))
}

/// Its frames. What an encoder put before the first sample is before the beginning.
pub fn samples(bytes: &[u8]) -> Option<(Track, Vec<Sample>)> {
    let (mut at, first, reads) = begins(bytes)?;
    let rate = first.rate;
    let (codec, head) = match first.bits {
        // §1.6.2.1 AudioSpecificConfig, of the object type LC.
        0 => {
            let head = number(bytes, at, 4)?;
            let (row, channels) = (head >> 10 & 15, head >> 6 & 7);
            let config = (2 << 11 | row << 7 | channels << 3) as u16;
            let is_checked = head >> 16 & 1 == 0;
            (
                Codec::Aac(config.to_be_bytes().into()),
                if is_checked { 9 } else { 7 },
            )
        }
        _ => (Codec::Mp3, 0),
    };
    let mut next = 0;
    if let Some((_, before, _)) = tag(bytes, at, &first) {
        /// What a decoder of layer III is behind by.
        const DECODER: i64 = 529;
        next = before.map_or(0, |before| -i64::from(before) - DECODER);
        at += first.size;
    }
    let mut all = Vec::new();
    while at < bytes.len() {
        // What is no frame is passed over, as ffmpeg does.
        let Some(frame) = reads(bytes, at).filter(|of| at + of.size <= bytes.len()) else {
            at += 1;
            continue;
        };
        if frame.size > head {
            all.push(Sample {
                at: (at + head) as u64,
                length: (frame.size - head) as u32,
                decoded: next,
                shown: next,
                duration: frame.samples,
                is_sync: true,
            });
        }
        next += i64::from(frame.samples);
        at += frame.size;
    }
    let track = Track {
        id: 0,
        codec,
        is_encrypted: false,
        scale: rate,
        coded: None,
    };
    Some((track, all))
}

pub fn facts(bytes: &[u8]) -> Option<Facts> {
    let (at, first, reads) = begins(bytes)?;
    let seconds = |samples: f64| samples / f64::from(first.rate);
    let duration = match tagged(bytes, at, &first) {
        Some(samples) => seconds(samples),
        // As Chrome has it: by the first frame, for what need not be the same in all.
        None if first.bits != 0 => (bytes.len() - at) as f64 * 8.0 / f64::from(first.bits),
        None => {
            let (mut samples, mut at) = (0.0, at);
            while let Some(frame) = reads(bytes, at).filter(|of| at + of.size <= bytes.len()) {
                samples += f64::from(frame.samples);
                at += frame.size;
            }
            seconds(samples)
        }
    };
    Some(Facts {
        duration: (duration * 1e6).round() / 1e6,
        size: None,
        pictures: None,
        has_sound: true,
    })
}

/// How many samples the tag of the encoder in the first frame says there are: those of its count of frames, without the ones that were put before and behind.
fn tagged(bytes: &[u8], at: usize, first: &Frame) -> Option<f64> {
    let (frames, before, behind) = tag(bytes, at, first)?;
    let samples = f64::from(frames?) * f64::from(first.samples);
    Some((samples - f64::from(before.unwrap_or(0)) - f64::from(behind)).max(0.0))
}

/// The tag of the encoder: how many frames there are, if it says that, and how many samples LAME's part of it says were put before and behind, if it has that.
fn tag(bytes: &[u8], at: usize, first: &Frame) -> Option<(Option<u32>, Option<u32>, u32)> {
    let tag = at + first.tag;
    let name = bytes.get(tag..tag + 4)?;
    if first.tag == 0 || name != b"Xing" && name != b"Info" {
        return None;
    }
    let has = number(bytes, tag + 4, 4)?;
    let frames = number(bytes, tag + 8, 4).filter(|_| has & 1 != 0);
    let sizes = [(1, 4), (2, 4), (4, 100), (8, 4)];
    let more = sizes.iter().filter(|of| has & of.0 != 0).map(|of| of.1);
    let lame = tag + 8 + more.sum::<usize>();
    let name = bytes.get(lame..lame + 4);
    let is_lame = name.is_some_and(|of| [b"LAME", b"Lavc", b"Lavf"].iter().any(|it| *it == of));
    let around = number(bytes, lame + 21, 3).filter(|_| is_lame);
    let around = around.map(|of| of as u32);
    let frames = frames.map(|of| of as u32);
    Some((
        frames,
        around.map(|of| of >> 12),
        around.unwrap_or(0) & 0xFFF,
    ))
}
