//! ISO/IEC 14496-3 §8 "Parametric stereo": two channels of one, by how loud each band is in either and how alike they are there. The lowest three bands are split once
//! more, a second sound that is as loud but not the same is made of the first, and each channel is some of both.
//!
//! Residual. Not covered: the 34 bands of a stream that says so many, which are taken as 20. The next diff builds: the filters of those (table 8.37). Absence
//! shows as: two channels of such a stream that are not quite those of Chrome.

mod side;
mod tables;

use super::sbr::{BEHIND, COLUMNS, Columns};
use crate::bits::Bits;
use crate::mdct::{Pair, times};
use side::{BANDS, Side};

/// The parts of the lowest three bands, and with the other 61 all that there are.
const PARTS: usize = 10;
const ALL: usize = PARTS + 61;
/// So many of these go through the filters that make the second sound; those from there on are only later, by 14 columns up to `SHORT` and by one behind that.
const FILTERED: usize = 30;
const SHORT: usize = 42;

type Column = [Pair; ALL];

/// §8.6.4.3: how each of the lowest bands is split, by the first seven of 13 numbers, which are the same from the other end.
const EIGHT: [f32; 7] = [
    0.007_460_829_5,
    0.022_704_21,
    0.045_468_66,
    0.072_661_14,
    0.098_851_085,
    0.117_937_106,
    0.125,
];
const TWO: [f32; 7] = [
    0.0,
    0.018_994_875,
    0.0,
    -0.072_931_39,
    0.0,
    0.305_966_3,
    0.5,
];

/// The middles of the parts, in bands and with their signs, by eights.
const MIDDLES: [i32; PARTS] = [-3, -1, 1, 3, 5, 7, 10, 14, 18, 22];

/// Which band of the numbers each part has.
fn band_of(part: usize) -> usize {
    const FIRST: [usize; PARTS] = [1, 0, 0, 1, 2, 3, 4, 5, 6, 7];
    /// The first of the bands of samples behind the third that each has, from the eighth on.
    const FROM: [usize; 12] = [3, 4, 5, 6, 7, 8, 9, 11, 14, 18, 23, 35];
    match FIRST.get(part) {
        Some(band) => *band,
        None => 7 + FROM.partition_point(|from| *from <= part - PARTS + 3),
    }
}

/// How the second sound is made.
struct Filters {
    /// What of the seven combinations of eight goes into each part.
    splits: [[Pair; 13]; 8],
    /// By how much a delay of less than a column turns each part, before the three filters and in each.
    turns: [[Pair; 4]; FILTERED],
    bands: [usize; ALL],
}

impl Filters {
    fn new() -> Filters {
        use std::f64::consts::PI;
        let turn = |angle: f64| [math::cos(angle) as f32, math::sin(angle) as f32];
        Filters {
            splits: std::array::from_fn(|split| {
                std::array::from_fn(|at| {
                    let by = EIGHT[at.min(12 - at)];
                    let angle = PI / 4.0 * (split as f64 + 0.5) * (at as f64 - 6.0);
                    turn(angle).map(|of| of * by)
                })
            }),
            turns: std::array::from_fn(|part| {
                let middle = match MIDDLES.get(part) {
                    Some(eighths) => f64::from(*eighths) / 8.0,
                    None => part as f64 - 6.5,
                };
                [0.39, 0.43, 0.75, 0.347].map(|by| turn(-PI * by * middle))
            }),
            bands: std::array::from_fn(band_of),
        }
    }
}

/// By how much a column of the first sound and of the second one go into the left channel and into the right one.
type Mix = [[Pair; 2]; 2];

/// The state of one stream.
pub struct Ps {
    filters: Filters,
    side: Side,
    is_begun: bool,
    /// The last columns of the lowest three bands.
    lowest: [[Pair; 3]; BEHIND],
    /// The last columns, the newest first, and those within each of the three filters.
    before: Vec<Column>,
    within: [Vec<[Pair; FILTERED]>; 3],
    /// §8.6.4.5.2: of each band the loudest, how loud it is, and how far below the loudest.
    loud: [[f32; 3]; BANDS],
    mixes: [Mix; BANDS],
    phases: [[i32; 4]; BANDS],
}

/// The delays of the three filters, in columns, and how much each keeps.
const WITHIN: [(usize, f32); 3] = [(3, 0.651_439_07), (4, 0.564_718_13), (5, 0.489_541_65)];

impl Ps {
    pub fn new() -> Ps {
        Ps {
            filters: Filters::new(),
            side: Side::default(),
            is_begun: false,
            lowest: [[[0.0; 2]; 3]; BEHIND],
            before: vec![[[0.0; 2]; ALL]; 14],
            within: WITHIN.map(|(delay, _)| vec![[[0.0; 2]; FILTERED]; delay]),
            loud: [[0.0; 3]; BANDS],
            mixes: [[[[0.0; 2]; 2]; 2]; BANDS],
            phases: [[0; 4]; BANDS],
        }
    }

    /// Reads what the next frame says.
    pub fn reads(&mut self, bits: &mut Bits<'_>) {
        self.is_begun |= self.side.reads(bits);
    }

    /// The two channels of a frame's columns, of which the first `count` bands are there.
    pub fn splits(&mut self, columns: &Columns) -> [Box<Columns>; 2] {
        let mut left = Box::new(*columns);
        if !self.is_begun {
            return [left.clone(), left];
        }
        let mut right: Box<Columns> = Box::new([[[0.0; 2]; 64]; COLUMNS + BEHIND]);
        let mut from = 0;
        let mut ends = self.side.ends.clone();
        // What stands behind the last one is as that is.
        if ends.last().is_none_or(|end| *end < COLUMNS) {
            ends.push(COLUMNS);
        }
        for (envelope, end) in ends.into_iter().enumerate() {
            let end = end.clamp(from, COLUMNS);
            let mixes = self.mix(envelope);
            let steps = (end - from).max(1) as f32;
            for at in from..end {
                let first = self.splits_lowest(columns, at);
                let second = self.other(&first);
                let part = (at + 1 - from) as f32 / steps;
                let [one, two] = self.mixed(&mixes, part, (&first, &second));
                (left[at], right[at]) = (joins(&one), joins(&two));
            }
            self.mixes = mixes;
            from = end;
        }
        [left, right]
    }

    /// §8.6.4.3 "Hybrid QMF analysis filterbank".
    fn splits_lowest(&mut self, columns: &Columns, at: usize) -> Column {
        let mut to = [[0.0; 2]; ALL];
        let sample = |back: usize, band: usize| match (at + back).checked_sub(BEHIND) {
            Some(at) => columns[at][band],
            None => self.lowest[at + back][band],
        };
        let mut eight = [[0.0f32; 2]; 8];
        for (split, by) in eight.iter_mut().zip(&self.filters.splits) {
            for (back, by) in by.iter().enumerate() {
                let own = times(sample(12 - back, 0), *by);
                *split = [split[0] + own[0], split[1] + own[1]];
            }
        }
        let sum = |a: Pair, b: Pair| [a[0] + b[0], a[1] + b[1]];
        to[0] = eight[6];
        to[1] = eight[7];
        to[2] = eight[0];
        to[3] = eight[1];
        to[4] = sum(eight[2], eight[5]);
        to[5] = sum(eight[3], eight[4]);
        for band in 1..3 {
            let mut odd = [0.0f32; 2];
            for back in (1..12).step_by(2) {
                let own = sample(back, band);
                let by = TWO[back.min(12 - back)];
                odd = [odd[0] + own[0] * by, odd[1] + own[1] * by];
            }
            let middle = sample(6, band).map(|of| of * TWO[6]);
            let less = [middle[0] - odd[0], middle[1] - odd[1]];
            // The second band lies the other way around.
            let own = if band == 1 {
                [less, sum(middle, odd)]
            } else {
                [sum(middle, odd), less]
            };
            to[4 + 2 * band..6 + 2 * band].copy_from_slice(&own);
        }
        to[PARTS..].copy_from_slice(&columns[at][3..]);
        if at + 1 == COLUMNS {
            for (own, column) in self.lowest.iter_mut().zip(&columns[COLUMNS - BEHIND..]) {
                own.copy_from_slice(&column[..3]);
            }
        }
        to
    }

    /// §8.6.4.5 "Decorrelation": a sound that is as loud as this one in each band, and not the same.
    fn other(&mut self, first: &Column) -> Column {
        let mut power = [0.0f32; BANDS];
        for ([re, im], band) in first.iter().zip(self.filters.bands) {
            power[band] += re * re + im * im;
        }
        let mut quieter = [0.0f32; BANDS];
        for ((quieter, power), loud) in quieter.iter_mut().zip(power).zip(&mut self.loud) {
            let [peak, smooth, below] = loud;
            *peak = (*peak * 0.765_928_33).max(power);
            *smooth += 0.25 * (power - *smooth);
            *below += 0.25 * (*peak - power - *below);
            let most = 1.5 * *below;
            *quieter = if most > *smooth { *smooth / most } else { 1.0 };
        }
        let mut to = [[0.0f32; 2]; ALL];
        for part in 0..FILTERED {
            let turns = &self.filters.turns[part];
            let slope = (1.0 - 0.05 * (part as f32 - 10.0)).clamp(0.0, 1.0);
            let mut own = times(self.before[1][part], turns[0]);
            for (filter, (delay, keeps)) in WITHIN.into_iter().enumerate() {
                let by = keeps * slope;
                let within = &mut self.within[filter];
                let late = times(within[delay - 1][part], turns[filter + 1]);
                let next = [late[0] - by * own[0], late[1] - by * own[1]];
                // The newest has its place once all parts are through.
                let kept = [own[0] + by * next[0], own[1] + by * next[1]];
                within[delay - 1][part] = kept;
                own = next;
            }
            to[part] = own;
        }
        for within in &mut self.within {
            within.rotate_right(1);
        }
        to[FILTERED..SHORT].copy_from_slice(&self.before[13][FILTERED..SHORT]);
        to[SHORT..].copy_from_slice(&self.before[0][SHORT..]);
        self.before.rotate_right(1);
        self.before[0] = *first;
        for (of, band) in to.iter_mut().zip(self.filters.bands) {
            *of = of.map(|of| of * quieter[band]);
        }
        to
    }

    /// §8.6.4.6 "Stereo processing": the mix at the end of an envelope.
    fn mix(&mut self, envelope: usize) -> [Mix; BANDS] {
        let row = self.side.row(envelope);
        let has_phases = self.side.has_phases();
        std::array::from_fn(|band| {
            let [level, likeness, phase, turn] = row[band];
            let mut own = mix(level, likeness, self.side.is_fine(), self.side.is_other());
            let last = &mut self.phases[band];
            let smooth = |last: [i32; 2], next: i32| {
                let mut sum = [0.0f64; 2];
                for (of, by) in [(last[0], 0.25), (last[1], 0.5), (next, 1.0)] {
                    let angle = f64::from(of) * std::f64::consts::FRAC_PI_4;
                    sum = [
                        sum[0] + by * math::cos(angle),
                        sum[1] + by * math::sin(angle),
                    ];
                }
                let size = (sum[0] * sum[0] + sum[1] * sum[1]).sqrt();
                sum.map(|of| (of / size) as f32)
            };
            if has_phases {
                let phase_now = smooth([last[0], last[1]], phase);
                let turn_now = smooth([last[2], last[3]], turn);
                *last = [last[1], phase, last[3], turn];
                let right = times(turn_now, [phase_now[0], -phase_now[1]]);
                own = own.map(|[left, other]| [times(left, turn_now), times(other, right)]);
            } else {
                *last = [0; 4];
            }
            own
        })
    }

    /// Both channels of a column, `part` of the way from the last mix to the next.
    fn mixed(
        &self,
        next: &[Mix; BANDS],
        part: f32,
        (first, second): (&Column, &Column),
    ) -> [Column; 2] {
        let mut to = [[[0.0f32; 2]; ALL]; 2];
        let between = |a: Pair, b: Pair| [a[0] + part * (b[0] - a[0]), a[1] + part * (b[1] - a[1])];
        let now: [Mix; BANDS] = std::array::from_fn(|band| {
            std::array::from_fn(|of| {
                std::array::from_fn(|side| {
                    between(self.mixes[band][of][side], next[band][of][side])
                })
            })
        });
        for at in 0..ALL {
            let mix = &now[self.filters.bands[at]];
            for (side, to) in to.iter_mut().enumerate() {
                // The first two lie below no frequency.
                let own = |of: usize| {
                    let [re, im] = mix[of][side];
                    [re, if at < 2 { -im } else { im }]
                };
                let (one, two) = (times(first[at], own(0)), times(second[at], own(1)));
                to[at] = [one[0] + two[0], one[1] + two[1]];
            }
        }
        to
    }
}

/// §8.6.4.4 "Hybrid QMF synthesis filterbank".
fn joins(from: &Column) -> [Pair; 64] {
    let mut to = [[0.0; 2]; 64];
    for (band, parts) in [(0, 0..6), (1, 6..8), (2, 8..10)] {
        for [re, im] in &from[parts] {
            to[band] = [to[band][0] + re, to[band][1] + im];
        }
    }
    to[3..].copy_from_slice(&from[PARTS..]);
    to
}

/// §8.6.4.6.2: of the first sound and of the second how much either channel has.
fn mix(level: i32, likeness: i32, is_fine: bool, is_other: bool) -> Mix {
    use std::f64::consts::SQRT_2;
    /// Tables 8.25 and 8.26, in decibels, and table 8.28.
    const COARSE: [f64; 8] = [0.0, 2.0, 4.0, 7.0, 10.0, 14.0, 18.0, 25.0];
    const FINE: [f64; 16] = [
        0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 13.0, 16.0, 19.0, 22.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0,
    ];
    const LIKE: [f64; 8] = [1.0, 0.937, 0.841_18, 0.600_92, 0.367_64, 0.0, -0.589, -1.0];
    let steps = if is_fine { &FINE[..] } else { &COARSE };
    let decibels = steps[level.unsigned_abs() as usize] * f64::from(level.signum());
    let louder = math::pow(10.0, decibels / 20.0);
    let like = LIKE[likeness as usize];
    let right = SQRT_2 / (1.0 + louder * louder).sqrt();
    let left = louder * right;
    let all = match is_other {
        false => {
            let alpha = 0.5 * math::acos(like);
            let beta = alpha * (right - left) / SQRT_2;
            [
                [
                    left * math::cos(alpha + beta),
                    right * math::cos(beta - alpha),
                ],
                [
                    left * math::sin(alpha + beta),
                    right * math::sin(beta - alpha),
                ],
            ]
        }
        true => {
            let like = like.max(0.05);
            let mut alpha = 0.5 * math::atan2(2.0 * louder * like, louder * louder - 1.0);
            let sum = louder + 1.0 / louder;
            let mu = (1.0 + (4.0 * like * like - 4.0) / (sum * sum)).sqrt();
            let gamma = math::atan(((1.0 - mu) / (1.0 + mu)).sqrt());
            alpha += if alpha < 0.0 {
                std::f64::consts::FRAC_PI_2
            } else {
                0.0
            };
            let (one, two) = (SQRT_2 * math::cos(gamma), SQRT_2 * math::sin(gamma));
            [
                [one * math::cos(alpha), one * math::sin(alpha)],
                [-two * math::sin(alpha), two * math::cos(alpha)],
            ]
        }
    };
    all.map(|of| of.map(|of| [of as f32, 0.0]))
}
