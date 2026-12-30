//! WAVE in the Resource Interchange File Format, and RFC 9639 FLAC.

use crate::track::{Codec, Sample, Track};
use crate::{Facts, number};

pub fn facts(bytes: &[u8]) -> Option<Facts> {
    let duration = match bytes.starts_with(b"fLaC") {
        true => lossless(bytes)?,
        false => wave(bytes)?,
    };
    Some(Facts {
        duration: (duration * 1e6).round() / 1e6,
        size: None,
        pictures: None,
        has_sound: true,
    })
}

/// §8.2 Streaminfo: the samples of all and those of a second. A file that does not know how many it has is as long as it plays.
fn lossless(bytes: &[u8]) -> Option<f64> {
    let packed = number(bytes, 18, 8)?;
    let (rate, samples) = (packed >> 44, packed & 0xF_FFFF_FFFF);
    if rate == 0 {
        return None;
    }
    Some(match samples {
        0 => f64::INFINITY,
        samples => samples as f64 / rate as f64,
    })
}

fn wave(bytes: &[u8]) -> Option<f64> {
    let (format, sound) = chunks(bytes)?;
    Some(sound.len() as f64 / f64::from(per_second(format)?))
}

/// "nAvgBytesPerSec".
fn per_second(format: &[u8]) -> Option<u32> {
    low(format, 8, 4).filter(|rate| *rate != 0)
}

fn low(bytes: &[u8], at: usize, count: usize) -> Option<u32> {
    let field = bytes.get(at..at + count)?.iter().rev();
    Some(field.fold(0, |all, byte| all << 8 | u32::from(*byte)))
}

/// The format chunk of a WAVE file, and where its sound is, as much of that as there is.
fn chunks(bytes: &[u8]) -> Option<(&[u8], std::ops::Range<usize>)> {
    if !bytes.starts_with(b"RIFF") || bytes.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut at, mut format) = (12, None);
    loop {
        let (name, size) = (bytes.get(at..at + 4)?, low(bytes, at + 4, 4)? as usize);
        let own = at + 8..bytes.len().min((at + 8).checked_add(size)?);
        match name {
            b"fmt " => format = bytes.get(own),
            b"data" => return Some((format?, own)),
            _ => {}
        }
        at = at.checked_add(8)?.checked_add(size.next_multiple_of(2))?;
    }
}

/// The sound of a WAVE file, in pieces of so many samples.
pub fn samples(bytes: &[u8]) -> Option<(Track, Vec<Sample>)> {
    const PIECE: u32 = 1024;
    let (format, sound) = chunks(bytes)?;
    // "nSamplesPerSec" and "nBlockAlign".
    let rate = low(format, 4, 4).filter(|of| *of != 0)?;
    let block = low(format, 12, 2).filter(|of| *of != 0)?;
    let count = (sound.len() / block as usize) as u64;
    let all = (0..count).step_by(PIECE as usize).map(|at| {
        let duration = PIECE.min((count - at) as u32);
        Sample {
            at: sound.start as u64 + at * u64::from(block),
            length: duration * block,
            decoded: at as i64,
            shown: at as i64,
            duration,
            is_sync: true,
        }
    });
    let track = Track {
        id: 0,
        codec: Codec::Pcm(format.into()),
        is_encrypted: false,
        scale: rate,
        coded: None,
    };
    Some((track, all.collect()))
}
