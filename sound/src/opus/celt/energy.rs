//! RFC 6716 §4.3.2 Energy Envelope Decoding: how loud each band is, as a logarithm to the base 2.

use super::tables::ENERGIES;
use super::{COUNT, Frame};
use crate::opus::range::Range;

pub type Energies = [[f32; COUNT]; 2];

/// The parts of the last frame's that the next has, and those of the band below, by the size of the frame.
const BEFORE: [f32; 4] = [29440.0, 26112.0, 21248.0, 16384.0];
const BELOW: [f32; 4] = [30147.0, 22282.0, 12124.0, 6554.0];
/// "beta=4915/32768 when using intra energy"
const BELOW_ALONE: f32 = 4915.0;

/// The most bits that the energy of a band has behind its first ones.
pub const MOST_FINE: i32 = 8;

/// §4.3.2.1 Coarse Energy Decoding
pub fn coarse(range: &mut Range<'_>, frame: &Frame, is_alone: bool, to: &mut Energies) {
    let [before, below] = match is_alone {
        true => [0.0, BELOW_ALONE],
        false => [BEFORE[frame.size], BELOW[frame.size]],
    }
    .map(|of| of / 32768.0);
    let mut last = [0.0; 2];
    for band in frame.bands.clone() {
        for channel in 0..frame.channels {
            let left = range.size() as i32 - range.tell() as i32;
            let step = match left {
                15.. => {
                    let [likely, falls] = ENERGIES[frame.size][usize::from(is_alone)][band];
                    laplace(range, u32::from(likely) << 7, u32::from(falls) << 6)
                }
                2.. => [0, -1, 1][range.symbol(&[2, 1, 0], 2)],
                1 => -i32::from(range.bit(1)),
                _ => -1,
            };
            let step = step as f32;
            let own = &mut to[channel][band];
            *own = own.max(-9.0) * before + last[channel] + step;
            last[channel] += step - below * step;
        }
    }
}

/// `ec_laplace_decode`: 0 is as likely as `likely` of 32768, and each that is further from it less so, by `falls`.
fn laplace(range: &mut Range<'_>, mut likely: u32, falls: u32) -> i32 {
    let place = range.place(1 << 15);
    let (mut value, mut from) = (0, 0);
    if place >= likely {
        value = 1;
        from = likely;
        likely = (((32768 - 32 - likely) * (16384 - falls)) >> 15) + 1;
        while likely > 1 && place >= from + 2 * likely {
            likely *= 2;
            from += likely;
            likely = (((likely - 2) * falls) >> 15) + 1;
            value += 1;
        }
        if likely <= 1 {
            let more = (place - from) >> 1;
            value += more as i32;
            from += 2 * more;
        }
        if place < from + likely {
            value = -value;
        } else {
            from += likely;
        }
    }
    range.takes(from, (from + likely).min(32768), 32768);
    value
}

/// §4.3.2.2 Fine Energy Quantization, with so many bits for each band.
pub fn fine(range: &mut Range<'_>, frame: &Frame, bits: &[i32; COUNT], to: &mut Energies) {
    for band in frame.bands.clone().filter(|band| bits[*band] > 0) {
        for own in &mut to[..frame.channels] {
            let more = range.raw(bits[band] as u32) as f32 + 0.5;
            own[band] += more / (1 << bits[band]) as f32 - 0.5;
        }
    }
}

/// The bits that are left at the end: one more for each of these bands, those of the first kind before the others.
pub fn finest(
    range: &mut Range<'_>,
    frame: &Frame,
    (bits, is_later): (&[i32; COUNT], &[bool; COUNT]),
    to: &mut Energies,
) {
    let mut left = range.size() as i32 - range.tell() as i32;
    let count = frame.channels as i32;
    for later in [false, true] {
        for band in frame.bands.clone() {
            if left < count {
                break;
            }
            if bits[band] >= MOST_FINE || is_later[band] != later {
                continue;
            }
            for own in &mut to[..frame.channels] {
                let more = range.raw(1) as f32 - 0.5;
                own[band] += more / (1 << (bits[band] + 1)) as f32;
            }
            left -= count;
        }
    }
}
