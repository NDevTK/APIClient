//! RFC 6716 §4.3 CELT Decoder: frames of 2.5 ms to 20, at 48000 samples a second. It is as the reference code has it with numbers with a point, as Chrome builds it.

mod allocation;
mod bands;
mod energy;
mod pulses;
mod tables;

use super::range::Range;
use crate::mdct::Mdct;
use energy::Energies;
use std::ops::Range as Places;
use tables::{BANDS, MEANS};

/// How many bands there are, and how many lines the frame of 2.5 ms has, which is how far two frames lie over each other too.
pub const COUNT: usize = 21;
const SHORT: usize = 120;

/// The lines of both channels.
pub type Lines = [Vec<f32>; 2];

/// What is known of a frame before it is read.
pub struct Frame {
    /// The power of two of how many times 2.5 ms it has.
    pub size: usize,
    pub channels: usize,
    pub bands: Places<usize>,
}

/// §4.3.7.1 Post-Filter: how far back it hears, how loud, and which taps it has.
#[derive(Clone, Copy, Default)]
struct Comb {
    period: usize,
    gain: f32,
    taps: usize,
}

const TAPS: [[f32; 3]; 3] = [
    [0.306_640_62, 0.217_041_02, 0.129_638_67],
    [0.463_867_19, 0.268_066_4, 0.0],
    [0.799_804_7, 0.100_097_656, 0.0],
];
/// The longest and the shortest period that there is, with the taps beside it.
const LONGEST: usize = 1024 + 2;
const SHORTEST: usize = 15;

/// One channel as it is heard.
#[derive(Clone)]
struct Channel {
    /// The last samples before §4.3.7.2, and the ones over which the next frame lies.
    heard: Vec<f32>,
    over: [f32; SHORT],
    emphasis: f32,
}

/// How loud the bands were that nothing was said of.
const NONE: f32 = -28.0;

pub struct Celt {
    channels: Vec<Channel>,
    /// The energies of the last frame, and those of the last two that were no transients.
    last: Energies,
    before: [Energies; 2],
    /// Those of the last two frames.
    combs: [Comb; 2],
    seed: u32,
    transforms: Vec<Mdct>,
    window: [f32; SHORT],
}

/// §4.3.7: how two frames go over into each other, the first half of that.
pub fn window() -> [f32; SHORT] {
    use std::f64::consts::FRAC_PI_2;
    std::array::from_fn(|at| {
        let own = math::sin(FRAC_PI_2 * (at as f64 + 0.5) / SHORT as f64);
        math::sin(FRAC_PI_2 * own * own) as f32
    })
}

impl Celt {
    pub fn new(channels: usize) -> Celt {
        let channel = Channel {
            heard: vec![0.0; LONGEST],
            over: [0.0; SHORT],
            emphasis: 0.0,
        };
        Celt {
            channels: vec![channel; channels],
            last: [[0.0; COUNT]; 2],
            before: [[[NONE; COUNT]; 2]; 2],
            combs: [Comb::default(); 2],
            seed: 0,
            transforms: (0..4).map(|size| Mdct::new(SHORT << size)).collect(),
            window: window(),
        }
    }

    /// §4.5.2 State Reset
    pub fn resets(&mut self) {
        for own in &mut self.channels {
            own.heard.fill(0.0);
            (own.over, own.emphasis) = ([0.0; SHORT], 0.0);
        }
        self.last = [[0.0; COUNT]; 2];
        self.before = [[[NONE; COUNT]; 2]; 2];
        (self.combs, self.seed) = ([Comb::default(); 2], 0);
    }

    /// The samples of a frame, of each channel that is heard.
    pub fn decode(&mut self, range: &mut Range<'_>, frame: &Frame) -> Vec<Vec<f32>> {
        let size = frame.size;
        let total = range.size();
        if frame.channels == 1 {
            let [one, other] = &mut self.last;
            one.iter_mut()
                .zip(other)
                .for_each(|(one, other)| *one = one.max(*other));
        }
        // Table 56
        let is_silent = range.tell() >= total || range.tell() == 1 && range.bit(15);
        if is_silent {
            range.ends();
        }
        let mut comb = Comb::default();
        if frame.bands.start == 0 && range.tell() + 16 <= total && range.bit(1) {
            let octave = range.uniform(6);
            comb.period = (16 << octave) + range.raw(4 + octave) as usize - 1;
            let gain = range.raw(3) + 1;
            if range.tell() + 2 <= total {
                comb.taps = range.symbol(&[2, 1, 0], 2);
            }
            comb.gain = 0.09375 * gain as f32;
        }
        let is_transient = size > 0 && range.tell() + 3 <= total && range.bit(3);
        let is_alone = range.tell() + 3 <= total && range.bit(3);
        energy::coarse(range, frame, is_alone, &mut self.last);
        let changes = changes(range, frame, is_transient);
        let spread = match range.tell() + 4 <= total {
            true => [None, Some(15), Some(10), Some(5)][range.symbol(&[25, 23, 2, 0], 5)],
            false => Some(10),
        };
        let (boosts, room) = boosts(range, frame);
        let trim = match range.tell_eighths() + 48 <= room {
            true => range.symbol(&[126, 124, 119, 109, 87, 41, 19, 9, 4, 2, 0], 7) as i32,
            false => 5,
        };
        let mut bits = 8 * total as i32 - range.tell_eighths() - 1;
        // §4.3.5: a bit for that is kept.
        let has_more = is_transient && size >= 2 && bits >= (size as i32 + 2) * 8;
        let kept = if has_more { 8 } else { 0 };
        bits -= kept;
        let bits = allocation::allocate(range, frame, &boosts, trim, bits);
        energy::fine(range, frame, &bits.fine, &mut self.last);
        let mut lines = [vec![0.0; SHORT << size], vec![0.0; SHORT << size]];
        let how = bands::How {
            spread,
            changes,
            blocks: if is_transient { 1 << size } else { 1 },
            total: 8 * total as i32 - kept,
        };
        let has = bands::read(range, frame, &bits, &how, &mut self.seed, &mut lines);
        let is_filled = has_more && range.raw(1) == 1;
        energy::finest(range, frame, (&bits.fine, &bits.is_later), &mut self.last);
        if is_filled {
            self.fills(frame, &has, &bits.shapes, &mut lines);
        }
        if is_silent {
            lines.iter_mut().for_each(|of| of.fill(0.0));
            self.last[..frame.channels]
                .iter_mut()
                .for_each(|of| of.fill(NONE));
        } else {
            self.louder(frame, &mut lines);
        }
        let own = self.heard(frame, lines, how.blocks, comb);
        self.remembers(frame, is_transient);
        self.seed = range.seed();
        own
    }

    /// §4.3.5 Anti-collapse Processing
    fn fills(
        &mut self,
        frame: &Frame,
        has: &[[u32; 2]; COUNT],
        bits: &[i32; COUNT],
        lines: &mut Lines,
    ) {
        let blocks = 1 << frame.size;
        for band in frame.bands.clone() {
            let wide = BANDS[band + 1] - BANDS[band];
            let count = wide << frame.size;
            let depth = (1 + bits[band]) / count as i32;
            let most = 0.5 * exp2(-0.125 * depth as f32);
            for channel in 0..frame.channels {
                let mut before = self.before.map(|of| of[channel][band]);
                if frame.channels == 1 {
                    let other = self.before.map(|of| of[1][band]);
                    before = [before[0].max(other[0]), before[1].max(other[1])];
                }
                let less = (self.last[channel][band] - before[0].min(before[1])).max(0.0);
                let mut size = 2.0 * exp2(-less);
                if frame.size == 3 {
                    size *= std::f32::consts::SQRT_2;
                }
                let size = size.min(most) / (count as f32).sqrt();
                let own = &mut lines[channel][BANDS[band] << frame.size..][..count];
                let mut is_other = false;
                for block in (0..blocks).filter(|block| has[band][channel] >> block & 1 == 0) {
                    for own in own[block..].iter_mut().step_by(blocks) {
                        let is_up = bands::noise(&mut self.seed) & 0x8000 != 0;
                        *own = if is_up { size } else { -size };
                    }
                    is_other = true;
                }
                if is_other {
                    pulses::sizes(own, 1.0);
                }
            }
        }
    }

    /// §4.3.6 Denormalization
    fn louder(&self, frame: &Frame, lines: &mut Lines) {
        for (lines, last) in lines.iter_mut().zip(&self.last).take(frame.channels) {
            for band in frame.bands.clone() {
                // RFC 8251 §8 Cap on Band Energy
                let by = exp2((last[band] + MEANS[band]).min(32.0));
                let own = BANDS[band] << frame.size..BANDS[band + 1] << frame.size;
                lines[own].iter_mut().for_each(|of| *of *= by);
            }
        }
    }

    /// §4.3.7 Inverse MDCT and what comes behind it.
    fn heard(
        &mut self,
        frame: &Frame,
        mut lines: Lines,
        blocks: usize,
        comb: Comb,
    ) -> Vec<Vec<f32>> {
        match (self.channels.len(), frame.channels) {
            (2, 1) => lines[1] = lines[0].clone(),
            (1, 2) => {
                let [one, other] = &mut lines;
                one.iter_mut()
                    .zip(other)
                    .for_each(|(one, other)| *one = (*one + *other) / 2.0);
            }
            _ => {}
        }
        let count = SHORT << frame.size;
        let long = count / blocks;
        let transform = &self.transforms[(long / SHORT).ilog2() as usize];
        let mut made = vec![0.0; 2 * long];
        let combs = [self.combs[0], self.combs[1], comb].map(|own| Comb {
            period: own.period.max(SHORTEST),
            ..own
        });
        let mut all = Vec::with_capacity(self.channels.len());
        for (own, lines) in self.channels.iter_mut().zip(&lines) {
            let mut sound = vec![0.0; count + SHORT];
            sound[..SHORT].copy_from_slice(&own.over);
            for block in 0..blocks {
                let lines: Vec<f32> = lines[block..].iter().step_by(blocks).copied().collect();
                transform.inverse(&lines, 1.0, &mut made);
                // It is heard from where its window opens until that is closed.
                let flat = (long - SHORT) / 2;
                let heard = &made[flat..2 * long - flat];
                let to = &mut sound[block * long..][..long + SHORT];
                let last = heard.len() - SHORT;
                for (at, (to, own)) in to.iter_mut().zip(heard).enumerate() {
                    let by = match at {
                        ..SHORT => self.window[at],
                        _ if at >= last => self.window[SHORT - 1 - (at - last)],
                        _ => 1.0,
                    };
                    *to += own * by;
                }
            }
            own.over.copy_from_slice(&sound[count..]);
            own.heard.extend(&sound[..count]);
            let [first, rest] = [LONGEST, LONGEST + SHORT];
            filters(
                &mut own.heard[..rest],
                first,
                [combs[0], combs[1]],
                &self.window,
            );
            if frame.size > 0 {
                filters(&mut own.heard, rest, [combs[1], combs[2]], &self.window);
            }
            // §4.3.7.2 De-emphasis
            let sound = own.heard[LONGEST..].iter().map(|of| {
                let next = of + own.emphasis;
                own.emphasis = 0.850_006_1 * next;
                next / 32768.0
            });
            all.push(sound.collect());
            own.heard.drain(..count);
        }
        self.combs = match frame.size {
            0 => [self.combs[1], comb],
            _ => [comb; 2],
        };
        all
    }

    fn remembers(&mut self, frame: &Frame, is_transient: bool) {
        if frame.channels == 1 {
            self.last[1] = self.last[0];
        }
        if is_transient {
            for (before, last) in self.before[0]
                .iter_mut()
                .flatten()
                .zip(self.last.iter().flatten())
            {
                *before = before.min(*last);
            }
        } else {
            self.before = [self.last, self.before[0]];
        }
        for band in (0..COUNT).filter(|band| !frame.bands.contains(band)) {
            for channel in 0..2 {
                self.last[channel][band] = 0.0;
                self.before
                    .iter_mut()
                    .for_each(|of| of[channel][band] = NONE);
            }
        }
    }
}

fn exp2(of: f32) -> f32 {
    math::exp(f64::from(of) * std::f64::consts::LN_2) as f32
}

/// `comb_filter`: the samples from `from` on, each with those that were a period before it, by the first taps that go over into the second ones.
fn filters(all: &mut [f32], from: usize, combs: [Comb; 2], window: &[f32; SHORT]) {
    if combs.iter().all(|of| of.gain == 0.0) {
        return;
    }
    let taps = combs.map(|of| TAPS[of.taps].map(|tap| of.gain * tap));
    for at in from..all.len() {
        let near = |which: usize| {
            let (own, middle) = (&taps[which], at - combs[which].period);
            own[0] * all[middle]
                + own[1] * (all[middle - 1] + all[middle + 1])
                + own[2] * (all[middle - 2] + all[middle + 2])
        };
        let more = match window.get(at - from) {
            Some(by) => {
                let by = by * by;
                (1.0 - by) * near(0) + by * near(1)
            }
            None => near(1),
        };
        all[at] += more;
    }
}

/// §4.3.1 Transient Decoding and §4.3.4.5 Time-Frequency Change, by band.
fn changes(range: &mut Range<'_>, frame: &Frame, is_transient: bool) -> [i32; COUNT] {
    // Tables 60 to 63
    const CHANGES: [[[[i32; 2]; 2]; 2]; 4] = [
        [[[0, -1], [0, -1]], [[0, -1], [0, -1]]],
        [[[0, -1], [0, -2]], [[1, 0], [1, -1]]],
        [[[0, -2], [0, -3]], [[2, 0], [1, -1]]],
        [[[0, -2], [0, -3]], [[3, 0], [1, -1]]],
    ];
    let own = &CHANGES[frame.size][usize::from(is_transient)];
    let mut total = range.size();
    let mut rare = if is_transient { 2 } else { 4 };
    let has_choice = frame.size > 0 && range.tell() + rare < total;
    total -= usize::from(has_choice);
    let (mut all, mut is_one, mut is_any) = ([0; COUNT], false, false);
    for band in frame.bands.clone() {
        if range.tell() + rare <= total {
            is_one ^= range.bit(rare as u32);
            is_any |= is_one;
        }
        all[band] = usize::from(is_one);
        rare = if is_transient { 4 } else { 5 };
    }
    let is_any = usize::from(is_any);
    let is_second = has_choice && own[0][is_any] != own[1][is_any] && range.bit(1);
    all.map(|of| own[usize::from(is_second)][of])
}

/// §4.3.3, the band boosts: how many eighths of a bit more each band has, and how many all of them leave.
fn boosts(range: &mut Range<'_>, frame: &Frame) -> ([i32; COUNT], i32) {
    let mut all = [0; COUNT];
    let mut left = 8 * range.size() as i32;
    let caps = allocation::caps(frame);
    let mut rare = 6;
    for band in frame.bands.clone() {
        let lines = ((frame.channels * (BANDS[band + 1] - BANDS[band])) << frame.size) as i32;
        let step = (8 * lines).min(lines.max(48));
        let mut own_rare = rare;
        while range.tell_eighths() + (own_rare << 3) < left && all[band] < caps[band] {
            if !range.bit(own_rare as u32) {
                break;
            }
            all[band] += step;
            left -= step;
            own_rare = 1;
        }
        if all[band] > 0 {
            rare = (rare - 1).max(2);
        }
    }
    (all, left)
}
