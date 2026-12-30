//! WAVE in the Resource Interchange File Format, and RFC 9639 FLAC.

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
    if !bytes.starts_with(b"RIFF") || bytes.get(8..12)? != b"WAVE" {
        return None;
    }
    let low = |at: usize| {
        let field = bytes.get(at..at + 4)?;
        Some(u32::from_le_bytes(field.try_into().ok()?))
    };
    let (mut at, mut rate) = (12, None);
    loop {
        let (name, size) = (bytes.get(at..at + 4)?, low(at + 4)? as usize);
        match name {
            b"fmt " => rate = low(at + 16).filter(|rate| *rate != 0),
            b"data" => {
                let size = size.min(bytes.len() - at - 8);
                return Some(size as f64 / f64::from(rate?));
            }
            _ => {}
        }
        at = at.checked_add(8)?.checked_add(size.next_multiple_of(2))?;
    }
}
