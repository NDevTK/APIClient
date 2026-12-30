//! RFC 6716 §4.3.3 Bit Allocation: how many eighths of a bit the shape of each band has, and how many bits its energy. It is the encoder's to the last one, so each step
//! rounds as the reference code does (`rate.c`).

use super::energy::MOST_FINE;
use super::tables::{ALLOCATIONS, BANDS, CAPS, LOGS};
use super::{COUNT, Frame};
use crate::opus::range::Range;

/// A bit has eight parts here.
const BIT: i32 = 8;
/// `LOG2_FRAC_TABLE`: what one of so many costs.
const CHOICE: [i32; 24] = [
    0, 8, 13, 16, 19, 21, 23, 24, 26, 27, 28, 29, 30, 31, 32, 32, 33, 34, 34, 35, 36, 36, 37, 37,
];

pub struct Allocation {
    pub shapes: [i32; COUNT],
    pub fine: [i32; COUNT],
    /// Whether a band has none of the last bits before all others had one.
    pub is_later: [bool; COUNT],
    /// Behind this band none has a shape.
    pub end: usize,
    /// From this band on both channels have one shape, and before that each its own, if `is_dual`.
    pub intensity: usize,
    pub is_dual: bool,
    pub balance: i32,
}

/// The lines of a band in a frame of 2.5 ms.
fn width(band: usize) -> i32 {
    (BANDS[band + 1] - BANDS[band]) as i32
}

/// `init_caps`
pub fn caps(frame: &Frame) -> [i32; COUNT] {
    let own = &CAPS[frame.size][frame.channels - 1];
    std::array::from_fn(|band| {
        let lines = width(band) << frame.size;
        ((i32::from(own[band]) + 64) * frame.channels as i32 * lines) >> 2
    })
}

/// `compute_allocation`, with `boosts` for each band and the trim, of `total` eighths of a bit.
pub fn allocate(
    range: &mut Range<'_>,
    frame: &Frame,
    boosts: &[i32; COUNT],
    trim: i32,
    total: i32,
) -> Allocation {
    let (count, size) = (frame.channels as i32, frame.size as i32);
    let (start, end) = (frame.bands.start, frame.bands.end);
    let caps = caps(frame);
    let mut total = total.max(0);
    let skips = if total >= BIT { BIT } else { 0 };
    total -= skips;
    let (mut intensity, mut dual) = (0, 0);
    if count == 2 {
        intensity = CHOICE[end - start];
        if intensity > total {
            intensity = 0;
        } else {
            total -= intensity;
            dual = if total >= BIT { BIT } else { 0 };
            total -= dual;
        }
    }
    let mut least = [0; COUNT];
    let mut trims = [0; COUNT];
    for band in start..end {
        let wide = width(band);
        least[band] = (count * BIT).max(((3 * wide) << size << 3) >> 4);
        let above = (end - band - 1) as i32;
        trims[band] = (count * wide * (trim - 5 - size) * above * (1 << (size + 3))) >> 6;
        if wide << size == 1 {
            trims[band] -= count * BIT;
        }
    }
    let of_quality = |quality: usize, band: usize| {
        let own = (count * width(band) * i32::from(ALLOCATIONS[quality][band])) << size >> 2;
        if own > 0 {
            (own + trims[band]).max(0)
        } else {
            own
        }
    };
    // What all bands have together, where each has what `own` says and the last ones that have too little have next to none.
    let sum = |own: &dyn Fn(usize) -> i32| {
        let (mut sum, mut is_in) = (0, false);
        for band in (start..end).rev() {
            let own = own(band);
            is_in |= own >= least[band];
            sum += match is_in {
                true => own.min(caps[band]),
                false if own >= count * BIT => count * BIT,
                false => 0,
            };
        }
        sum
    };
    let (mut low, mut high) = (1, ALLOCATIONS.len() - 1);
    while low <= high {
        let middle = (low + high) / 2;
        match sum(&|band| of_quality(middle, band) + boosts[band]) > total {
            true => high = middle - 1,
            false => low = middle + 1,
        }
    }
    let (low, high) = (low - 1, low);
    let mut first = [0; COUNT];
    let mut more = [0; COUNT];
    let mut boosted = start;
    for band in start..end {
        first[band] = of_quality(low, band) + if low > 0 { boosts[band] } else { 0 };
        let next = match high < ALLOCATIONS.len() {
            true => of_quality(high, band),
            false if caps[band] > 0 => (caps[band] + trims[band]).max(0),
            false => 0,
        };
        more[band] = (next + boosts[band] - first[band]).max(0);
        if boosts[band] > 0 {
            boosted = band;
        }
    }
    // `interp_bits2pulses`: between the two qualities, by 64ths.
    let between = |part: i32, band: usize| first[band] + ((part * more[band]) >> 6);
    let (mut low, mut high) = (0, 64);
    for _ in 0..6 {
        let middle = (low + high) / 2;
        match sum(&|band| between(middle, band)) > total {
            true => high = middle,
            false => low = middle,
        }
    }
    let mut own = Allocation {
        shapes: [0; COUNT],
        fine: [0; COUNT],
        is_later: [false; COUNT],
        end,
        intensity: 0,
        is_dual: false,
        balance: 0,
    };
    let (mut used, mut is_in) = (0, false);
    for band in (start..end).rev() {
        let mut bits = between(low, band);
        is_in |= bits >= least[band];
        if !is_in {
            bits = if bits >= count * BIT { count * BIT } else { 0 };
        }
        own.shapes[band] = bits.min(caps[band]);
        used += own.shapes[band];
    }
    // The last bands are passed over until the encoder says that it had no reason to.
    let lines = |to: usize| (BANDS[to] - BANDS[start]) as i32;
    loop {
        let band = own.end - 1;
        if band <= boosted {
            total += skips;
            break;
        }
        let left = total - used;
        let each = left / lines(own.end);
        let rest = (left - lines(own.end) * each - lines(band)).max(0);
        let mut bits = own.shapes[band] + each * width(band) + rest;
        if bits >= least[band].max(count * BIT + BIT) {
            if range.bit(1) {
                break;
            }
            used += BIT;
            bits -= BIT;
        }
        used -= own.shapes[band] + intensity;
        if intensity > 0 {
            intensity = CHOICE[band - start];
        }
        used += intensity;
        own.shapes[band] = if bits >= count * BIT { count * BIT } else { 0 };
        used += own.shapes[band];
        own.end = band;
    }
    if intensity > 0 {
        own.intensity = start + range.uniform((own.end + 1 - start) as u32) as usize;
    }
    if own.intensity <= start {
        total += dual;
        dual = 0;
    }
    own.is_dual = dual > 0 && range.bit(1);
    let mut left = total - used;
    let each = left / lines(own.end);
    left -= lines(own.end) * each;
    for band in start..own.end {
        own.shapes[band] += each * width(band);
    }
    for band in start..own.end {
        let more = left.min(width(band));
        own.shapes[band] += more;
        left -= more;
    }
    splits(&mut own, frame, &caps);
    own
}

/// How much of what a band has is for its energy.
fn splits(own: &mut Allocation, frame: &Frame, caps: &[i32; COUNT]) {
    let (count, size) = (frame.channels as i32, frame.size as i32);
    let both = i32::from(count > 1);
    let mut balance = 0;
    for band in frame.bands.start..own.end {
        let lines = width(band) << size;
        let bits = own.shapes[band] + balance;
        let mut excess;
        if lines > 1 {
            excess = (bits - caps[band]).max(0);
            let bits = bits - excess;
            let is_joint = count == 2 && lines > 2 && !own.is_dual && band < own.intensity;
            let parts = count * lines + i32::from(is_joint);
            let logs = parts * (LOGS[band] + size * BIT);
            let mut offset = (logs >> 1) - parts * 21;
            if lines == 2 {
                offset += (parts * BIT) >> 2;
            }
            if bits + offset < parts * 2 * BIT {
                offset += logs >> 2;
            } else if bits + offset < parts * 3 * BIT {
                offset += logs >> 3;
            }
            let mut fine = ((bits + offset + parts * BIT / 2) / (parts * BIT)).max(0);
            if count * fine > bits >> 3 {
                fine = bits >> both >> 3;
            }
            own.fine[band] = fine.min(MOST_FINE);
            own.is_later[band] = own.fine[band] * parts * BIT >= bits + offset;
            own.shapes[band] = bits - count * own.fine[band] * BIT;
        } else {
            excess = (bits - count * BIT).max(0);
            own.shapes[band] = bits - excess;
            own.fine[band] = 0;
            own.is_later[band] = true;
        }
        if excess > 0 {
            let more = (excess >> (both + 3)).min(MOST_FINE - own.fine[band]);
            own.fine[band] += more;
            let more = more * count * BIT;
            own.is_later[band] = more >= excess - balance;
            excess -= more;
        }
        balance = excess;
    }
    own.balance = balance;
    for band in own.end..frame.bands.end {
        own.fine[band] = own.shapes[band] >> both >> 3;
        own.shapes[band] = 0;
        own.is_later[band] = own.fine[band] < 1;
    }
}
