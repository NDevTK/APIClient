//! RFC 6716 §4.3.4 Shape Decoding: the lines of each band, whose size is one. It is `quant_all_bands` of the reference code (`bands.c`), with RFC 8251 §9.

use super::allocation::Allocation;
use super::pulses::{Spread, fills, sizes};
use super::tables::{BANDS, CACHE, CACHE_AT, LOGS};
use super::{COUNT, Frame, Lines};
use crate::opus::range::{Range, ilog};

/// What stays as it is over the parts of a band.
struct Band<'a, 'b> {
    range: &'a mut Range<'b>,
    number: usize,
    /// How many eighths of a bit there are yet.
    left: i32,
    spread: Spread,
    /// §4.3.4.5: how often its lines are put together, or taken apart where it is less than 0.
    change: i32,
    intensity: usize,
    seed: &'a mut u32,
}

/// The next number that is as good as none.
pub fn noise(seed: &mut u32) -> u32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    *seed
}

/// How many pulses the entry of `CACHE` of this number stands for.
fn pulses(at: usize) -> usize {
    if at < 8 {
        at
    } else {
        (8 + (at & 7)) << ((at >> 3) - 1)
    }
}

/// How some lines of one channel are read.
#[derive(Clone, Copy)]
struct Part<'a> {
    bits: i32,
    blocks: usize,
    /// How often they may be halved yet, less one.
    size: i32,
    /// The lines of a lower band that they come from where they have no pulses of their own, and which blocks of those have any.
    below: Option<&'a [f32]>,
    fill: u32,
    gain: f32,
}

/// What a band has by its bits (`compute_theta`).
struct Angle {
    /// How the size is shared, from 0 for all to the first to 16384 for all to the second.
    angle: i32,
    /// Both parts have their sizes by this.
    sizes: [f32; 2],
    /// How many more bits the first one is to have.
    apart: i32,
    is_turned: bool,
    used: i32,
}

/// `FRAC_MUL16`
fn part(a: i32, b: i32) -> i32 {
    (16384 + a * b) >> 15
}

/// `bitexact_cos`, of an angle whose quarter turn is 16384.
fn cosine(of: i32) -> i32 {
    let square = (4096 + of * of) >> 13;
    let own = part(square, -7651 + part(square, 8277 + part(-626, square)));
    1 + (32767 - square) + own
}

/// `bitexact_log2tan`
fn tangent(sine: i32, cosine: i32) -> i32 {
    let [(a, long_a), (b, long_b)] = [sine, cosine].map(|of| {
        let long = ilog(of as u32) as i32;
        let of = of << (15 - long);
        (part(of, part(of, -2597) + 7932), long)
    });
    (long_a - long_b) * 2048 + a - b
}

impl Band<'_, '_> {
    /// How the size of a band is shared by its two channels, or by the two halves of one, of so many lines each.
    fn angle(
        &mut self,
        lines: usize,
        bits: i32,
        blocks: usize,
        size: i32,
        is_stereo: bool,
    ) -> Angle {
        let most = LOGS[self.number] + size * 8;
        let is_pair = is_stereo && lines == 2;
        let offset = (most >> 1) - if is_pair { 16 } else { 4 };
        // `compute_qn`: how many steps there are.
        let free = 2 * lines as i32 - 1 - i32::from(is_pair);
        let each = (bits - most - 32)
            .min((bits + free * offset) / free)
            .min(64);
        let mut steps = match each < 4 {
            true => 1,
            false => {
                const PARTS: [i32; 8] = [16384, 17866, 19483, 21247, 23170, 25267, 27554, 30048];
                let own = PARTS[(each & 7) as usize] >> (14 - (each >> 3));
                (own + 1) >> 1 << 1
            }
        };
        if is_stereo && self.number >= self.intensity {
            steps = 1;
        }
        let before = self.range.tell_eighths();
        let (mut angle, mut is_turned) = (0, false);
        if steps != 1 {
            let own = self.step(steps, (is_stereo, lines, blocks));
            angle = own * 16384 / steps;
        } else if is_stereo && bits > 16 && self.left > 16 {
            is_turned = self.range.bit(2);
        }
        let used = self.range.tell_eighths() - before;
        let (sizes, apart) = match angle {
            0 => ([32767, 0], -16384),
            16384 => ([0, 32767], 16384),
            _ => {
                let [first, second] = [cosine(angle), cosine(16384 - angle)];
                let apart = part((lines as i32 - 1) << 7, tangent(second, first));
                ([first, second], apart)
            }
        };
        Angle {
            angle,
            sizes: sizes.map(|of| of as f32 / 32768.0),
            apart,
            is_turned,
            used,
        }
    }

    /// Which of so many steps it is, from 0 up to that.
    fn step(&mut self, steps: i32, (is_stereo, lines, blocks): (bool, usize, usize)) -> i32 {
        let half = steps / 2;
        if is_stereo && lines > 2 {
            // The first half is three times as likely.
            let near = 3 * (half + 1);
            let all = near + half;
            let place = self.range.place(all as u32) as i32;
            let (own, from, to) = match place < near {
                true => (place / 3, place / 3 * 3, place / 3 * 3 + 3),
                false => (half + 1 + place - near, place, place + 1),
            };
            self.range.takes(from as u32, to as u32, all as u32);
            return own;
        }
        if blocks > 1 || is_stereo {
            return self.range.uniform(steps as u32 + 1) as i32;
        }
        // The middle is the most likely.
        let all = (half + 1) * (half + 1);
        let place = self.range.place(all as u32) as i32;
        let root = |of: i32| (8 * of as u32 + 1).isqrt() as i32;
        let (own, from, likely) = if place < (half * (half + 1)) >> 1 {
            let own = (root(place) - 1) >> 1;
            (own, (own * (own + 1)) >> 1, own + 1)
        } else {
            let own = (2 * (steps + 1) - root(all - place - 1)) >> 1;
            let likely = steps + 1 - own;
            (own, all - ((likely * (likely + 1)) >> 1), likely)
        };
        let to = from + likely;
        self.range.takes(from as u32, to as u32, all as u32);
        own
    }

    /// Lines of one channel, some of which come from those of a lower band. Which blocks have any.
    fn lines(&mut self, to: &mut [f32], part: Part<'_>) -> u32 {
        let Part {
            bits,
            blocks,
            size,
            below,
            mut fill,
            gain,
        } = part;
        let at = CACHE_AT[(size + 1) as usize][self.number] as usize;
        let cache = &CACHE[at..];
        let most = usize::from(cache[0]);
        if size != -1 && bits > i32::from(cache[most]) + 12 && to.len() > 2 {
            return self.halves(to, part);
        }
        // `bits2pulses`
        let cost = |at: usize| if at == 0 { 0 } else { i32::from(cache[at]) + 1 };
        let (mut low, mut high) = (0, most);
        for _ in 0..6 {
            let middle = (low + high + 1) >> 1;
            match i32::from(cache[middle]) >= bits - 1 {
                true => high = middle,
                false => low = middle,
            }
        }
        let below_it = if low == 0 { -1 } else { i32::from(cache[low]) };
        let mut own = match bits - 1 - below_it <= i32::from(cache[high]) - (bits - 1) {
            true => low,
            false => high,
        };
        while own > 0 && self.left < cost(own) {
            own -= 1;
        }
        self.left -= cost(own);
        if own > 0 {
            return fills(self.range, pulses(own), (self.spread, blocks), gain, to);
        }
        let all = (1 << blocks) - 1;
        fill &= all;
        if fill == 0 {
            to.fill(0.0);
            return 0;
        }
        match below {
            None => {
                for to in to.iter_mut() {
                    *to = (noise(self.seed) as i32 >> 20) as f32;
                }
                fill = all;
            }
            Some(below) => {
                for (to, below) in to.iter_mut().zip(below) {
                    let more = if noise(self.seed) & 0x8000 != 0 {
                        1.0
                    } else {
                        -1.0
                    };
                    *to = below + more / 256.0;
                }
            }
        }
        sizes(to, gain);
        fill
    }

    /// §4.3.4.4 Split Decoding, of one channel.
    fn halves(&mut self, to: &mut [f32], part: Part<'_>) -> u32 {
        let Part {
            bits,
            blocks,
            size,
            below,
            mut fill,
            gain,
        } = part;
        let half = to.len() / 2;
        let (first, second) = to.split_at_mut(half);
        let size = size - 1;
        if blocks == 1 {
            fill = (fill & 1) | fill << 1;
        }
        let own_blocks = blocks.div_ceil(2);
        let own = self.angle(half, bits, blocks, size, false);
        let bits = bits - own.used;
        self.left -= own.used;
        let mut apart = own.apart;
        if blocks > 1 && own.angle & 0x3FFF != 0 {
            if own.angle > 8192 {
                apart -= apart >> (4 - size);
            } else {
                apart = (apart + ((half as i32) << 3 >> (5 - size))).min(0);
            }
        }
        // Those that all of the size goes to are the only ones that are filled.
        let low = (1 << own_blocks) - 1;
        fill &= match own.angle {
            0 => low,
            16384 => low << own_blocks,
            _ => u32::MAX,
        };
        let one = ((bits - apart) / 2).min(bits).max(0);
        let [mut one, mut other] = [one, bits - one];
        let (below_first, below_second) = below.map(|of| of.split_at(half)).unzip();
        let shift = blocks >> 1;
        let left = self.left;
        let part = |which: usize, bits: i32| Part {
            bits,
            blocks: own_blocks,
            size,
            below: [below_first, below_second][which],
            fill: fill >> (which * own_blocks),
            gain: own.sizes[which] * gain,
        };
        if one >= other {
            let has = self.lines(first, part(0, one));
            let spare = one - (left - self.left);
            if spare > 24 && own.angle != 0 {
                other += spare - 24;
            }
            has | self.lines(second, part(1, other)) << shift
        } else {
            let has = self.lines(second, part(1, other)) << shift;
            let spare = other - (left - self.left);
            if spare > 24 && own.angle != 16384 {
                one += spare - 24;
            }
            has | self.lines(first, part(0, one))
        }
    }

    /// A band of one channel. `keeps`: what the bands above it are filled from, where that is wanted.
    fn channel(
        &mut self,
        (to, keeps): (&mut [f32], Option<&mut Vec<f32>>),
        bits: i32,
        (blocks, size): (usize, i32),
        below: Option<&[f32]>,
        mut fill: u32,
    ) -> u32 {
        let count = to.len();
        if count == 1 {
            self.sign(&mut to[0]);
            if let Some(keeps) = keeps {
                keeps.extend_from_slice(to);
            }
            return 1;
        }
        let is_long = blocks == 1;
        let together = self.change.max(0) as u32;
        let mut below = below.map(<[f32]>::to_vec);
        for step in 0..together {
            if let Some(below) = &mut below {
                haar(below, 1 << step);
            }
            const MOVED: [u32; 16] = [0, 1, 1, 1, 2, 3, 3, 3, 2, 3, 3, 3, 2, 3, 3, 3];
            fill = MOVED[(fill & 0xF) as usize] | MOVED[(fill >> 4) as usize] << 2;
        }
        let mut own_blocks = blocks >> together;
        let mut long = (count / blocks) << together;
        let mut apart = 0;
        while long % 2 == 0 && self.change + apart < 0 {
            if let Some(below) = &mut below {
                haar(below, own_blocks);
            }
            fill |= fill << own_blocks;
            own_blocks *= 2;
            long /= 2;
            apart += 1;
        }
        let stride = own_blocks << together;
        if own_blocks > 1 {
            below = below.map(|own| gathered(&own, stride, is_long));
        }
        let part = Part {
            bits,
            blocks: own_blocks,
            size,
            below: below.as_deref(),
            fill,
            gain: 1.0,
        };
        let mut has = self.lines(to, part);
        if own_blocks > 1 {
            let own = scattered(to, stride, is_long);
            to.copy_from_slice(&own);
        }
        for _ in 0..apart {
            own_blocks /= 2;
            has |= has >> own_blocks;
            haar(to, own_blocks);
        }
        for step in 0..together {
            // Each bit is two now.
            has = (0..4).fold(0, |all, at| all | ((has >> at & 1) * 3) << (2 * at));
            haar(to, 1 << step);
        }
        if let Some(keeps) = keeps {
            let by = (count as f32).sqrt();
            keeps.extend(to.iter().map(|of| of * by));
        }
        has & ((1 << (own_blocks << together)) - 1)
    }

    fn sign(&mut self, to: &mut f32) {
        let mut is_less = false;
        if self.left >= 8 {
            is_less = self.range.raw(1) == 1;
            self.left -= 8;
        }
        *to = if is_less { -1.0 } else { 1.0 };
    }

    /// A band of two channels that have some of their lines from each other.
    fn both(
        &mut self,
        ([one, other], keeps): ([&mut [f32]; 2], &mut Vec<f32>),
        bits: i32,
        own: (usize, i32),
        below: Option<&[f32]>,
        mut fill: u32,
    ) -> u32 {
        let count = one.len();
        if count == 1 {
            self.sign(&mut one[0]);
            self.sign(&mut other[0]);
            keeps.push(one[0]);
            return 1;
        }
        let blocks = own.0;
        let shared = self.angle(count, bits, blocks, own.1, true);
        let bits = bits - shared.used;
        let whole = fill;
        let low = (1 << blocks) - 1;
        fill &= match shared.angle {
            0 => low,
            16384 => low << blocks,
            _ => u32::MAX,
        };
        let has;
        if count == 2 {
            let sign = if shared.angle & 0x3FFF != 0 { 8 } else { 0 };
            self.left -= shared.used + sign;
            let is_other = shared.angle > 8192;
            let is_less = sign != 0 && self.range.raw(1) == 1;
            let (large, small) = match is_other {
                true => (&mut *other, &mut *one),
                false => (&mut *one, &mut *other),
            };
            has = self.channel((large, Some(keeps)), bits - sign, own, below, whole);
            let by = if is_less { -1.0 } else { 1.0 };
            (small[0], small[1]) = (-by * large[1], by * large[0]);
            for (one, other) in one.iter_mut().zip(&mut *other) {
                let (a, b) = (shared.sizes[0] * *one, shared.sizes[1] * *other);
                (*one, *other) = (a - b, a + b);
            }
        } else {
            let first = ((bits - shared.apart) / 2).min(bits).max(0);
            let [mut first, mut second] = [first, bits - first];
            self.left -= shared.used;
            let left = self.left;
            let gain = shared.sizes[1];
            if first >= second {
                let own_has = self.channel((one, Some(keeps)), first, own, below, fill);
                let spare = first - (left - self.left);
                if spare > 24 && shared.angle != 0 {
                    second += spare - 24;
                }
                has = own_has | self.side(other, second, own, gain, fill >> blocks);
            } else {
                let own_has = self.side(other, second, own, gain, fill >> blocks);
                let spare = second - (left - self.left);
                if spare > 24 && shared.angle != 16384 {
                    first += spare - 24;
                }
                has = own_has | self.channel((one, Some(keeps)), first, own, below, fill);
            }
            merges(one, other, shared.sizes[0]);
        }
        if shared.is_turned {
            other.iter_mut().for_each(|of| *of = -*of);
        }
        has
    }

    /// How far two channels are apart, which is as large as `gain`.
    fn side(&mut self, to: &mut [f32], bits: i32, own: (usize, i32), gain: f32, fill: u32) -> u32 {
        let has = self.channel((to, None), bits, own, None, fill);
        to.iter_mut().for_each(|of| *of *= gain);
        has
    }
}

/// `stereo_merge`: both channels of what they have together, whose size is `middle`, and how far they are apart.
fn merges(one: &mut [f32], other: &mut [f32], middle: f32) {
    let sum = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
    let (both, side) = (middle * sum(one, other), sum(other, other));
    let powers = [-2.0, 2.0].map(|by| middle * middle + side + by * both);
    if powers.iter().any(|of| *of < 6e-4) {
        return other.copy_from_slice(one);
    }
    let [left, right] = powers.map(|of| 1.0 / of.sqrt());
    for (one, other) in one.iter_mut().zip(other) {
        let (a, b) = (middle * *one, *other);
        (*one, *other) = (left * (a - b), right * (a + b));
    }
}

/// `haar1`: the sum and the difference of each two that are `stride` apart.
fn haar(all: &mut [f32], stride: usize) {
    for part in all.chunks_exact_mut(2 * stride) {
        let (first, second) = part.split_at_mut(stride);
        for (a, b) in first.iter_mut().zip(second) {
            let (x, y) = (
                *a * std::f32::consts::FRAC_1_SQRT_2,
                *b * std::f32::consts::FRAC_1_SQRT_2,
            );
            (*a, *b) = (x + y, x - y);
        }
    }
}

/// `ordery_table`: the order of the parts of a Hadamard transform, of 2, 4, 8 and 16.
const ORDER: [&[usize]; 4] = [
    &[1, 0],
    &[3, 0, 2, 1],
    &[7, 0, 4, 3, 6, 1, 5, 2],
    &[15, 0, 8, 7, 12, 3, 11, 4, 14, 1, 9, 6, 13, 2, 10, 5],
];

/// Where the part of each number stands.
fn place(part: usize, stride: usize, is_long: bool) -> usize {
    if is_long {
        ORDER[stride.ilog2() as usize - 1][part]
    } else {
        part
    }
}

/// The lines of each of `stride` parts beside each other.
fn gathered(all: &[f32], stride: usize, is_long: bool) -> Vec<f32> {
    let long = all.len() / stride;
    let mut to = vec![0.0; all.len()];
    for part in 0..stride {
        let to = &mut to[place(part, stride, is_long) * long..][..long];
        to.iter_mut()
            .zip(all[part..].iter().step_by(stride))
            .for_each(|(to, of)| *to = *of);
    }
    to
}

/// And back.
fn scattered(all: &[f32], stride: usize, is_long: bool) -> Vec<f32> {
    let long = all.len() / stride;
    let mut to = vec![0.0; all.len()];
    for part in 0..stride {
        let own = &all[place(part, stride, is_long) * long..][..long];
        to[part..]
            .iter_mut()
            .step_by(stride)
            .zip(own)
            .for_each(|(to, of)| *to = *of);
    }
    to
}

/// How the bands of a frame are read.
pub struct How {
    pub spread: Spread,
    pub changes: [i32; COUNT],
    pub blocks: usize,
    /// How many eighths of a bit the frame has.
    pub total: i32,
}

/// The lines of all bands. Which blocks of each have any, by its channels.
pub fn read(
    range: &mut Range<'_>,
    frame: &Frame,
    bits: &Allocation,
    how: &How,
    seed: &mut u32,
    to: &mut Lines,
) -> [[u32; 2]; COUNT] {
    let size = frame.size;
    let at = |band: usize| BANDS[band] << size;
    let bands = frame.bands.clone();
    let start = bands.start;
    let mut below = [vec![0.0f32; at(COUNT)], vec![0.0f32; at(COUNT)]];
    let mut has = [[0u32; 2]; COUNT];
    let mut balance = bits.balance;
    let mut is_dual = bits.is_dual;
    // The band whose lines and those before it fill the next ones.
    let (mut source, mut is_new) = (0, true);
    for band in bands {
        let lines = at(band)..at(band + 1);
        let count = lines.len();
        let used = range.tell_eighths();
        if band != start {
            balance -= used;
        }
        let left = how.total - used - 1;
        let own = match band < bits.end {
            true => {
                let share = balance / (bits.end - band).min(3) as i32;
                (bits.shapes[band] + share).min(left + 1).clamp(0, 16383)
            }
            false => 0,
        };
        let has_enough = lines.start - at(start) >= count || band == start + 1;
        if has_enough && (is_new || source == 0) && band > start {
            source = band;
        }
        if band == start + 1 {
            // Enough of the first band stands twice for the second one, which is wider in a hybrid frame.
            let (first, from) = (at(band) - at(start), at(start));
            if let Some(more) = count.checked_sub(first) {
                for own in &mut below {
                    let copied = from + first - more..from + first;
                    own.copy_within(copied, from + first);
                }
            }
        }
        let change = how.changes[band];
        let mut fill = [(1u32 << how.blocks) - 1; 2];
        let is_folded = how.spread != Some(5) || how.blocks > 1 || change < 0;
        let from = (source != 0 && is_folded).then(|| {
            let from = at(start).max(at(source).saturating_sub(count));
            let first = (start..source)
                .rev()
                .find(|of| at(*of) <= from)
                .unwrap_or(start);
            let last = (source..band)
                .find(|of| at(*of) >= from + count)
                .unwrap_or(band);
            fill = [0, 1].map(|channel| {
                let channel = channel.min(frame.channels - 1);
                (first..last.max(first + 1)).fold(0, |all, of| all | has[of][channel])
            });
            from
        });
        if is_dual && band == bits.intensity {
            is_dual = false;
            let (one, other) = below.split_at_mut(1);
            for (one, other) in one[0][at(start)..lines.start]
                .iter_mut()
                .zip(&other[0][at(start)..])
            {
                *one = (*one + *other) / 2.0;
            }
        }
        let mut state = Band {
            range,
            number: band,
            left,
            spread: how.spread,
            change,
            intensity: bits.intensity,
            seed,
        };
        let blocks = (how.blocks, size as i32);
        let mut kept = [Vec::with_capacity(count), Vec::with_capacity(count)];
        let [keeps, keeps_other] = &mut kept;
        let sources = below
            .each_ref()
            .map(|own| from.map(|from| &own[from..from + count]));
        let [one, other] = to.each_mut().map(|own| &mut own[lines.clone()]);
        if frame.channels == 1 {
            has[band][0] = state.channel((one, Some(keeps)), own, blocks, sources[0], fill[0]);
        } else if is_dual {
            has[band][0] = state.channel((one, Some(keeps)), own / 2, blocks, sources[0], fill[0]);
            has[band][1] = state.channel(
                (other, Some(keeps_other)),
                own / 2,
                blocks,
                sources[1],
                fill[1],
            );
        } else {
            let own = state.both(
                ([one, other], keeps),
                own,
                blocks,
                sources[0],
                fill[0] | fill[1],
            );
            has[band] = [own; 2];
        }
        for (below, kept) in below.iter_mut().zip(&kept) {
            below[lines.start..][..kept.len()].copy_from_slice(kept);
        }
        balance += bits.shapes[band] + used;
        is_new = own > (count as i32) << 3;
    }
    has
}
