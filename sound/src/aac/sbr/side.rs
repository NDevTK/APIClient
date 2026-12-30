//! §4.4.2.8 "Payloads for spectral band replication", from the header on: what is said of the bands above those that are coded.

use super::bands::Tables;
use super::tables::{LEVELS, NOISES};
use crate::Wrong;
use crate::bits::Bits;

/// How many steps of time a frame has, each of two columns of samples.
pub const SLOTS: usize = 16;

/// sbr_header().
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Header {
    /// "bs_amp_res": steps of 3 dB.
    is_coarse: bool,
    /// "bs_start_freq", "bs_stop_freq", "bs_xover_band", "bs_freq_scale", "bs_alter_scale", "bs_noise_bands".
    pub start: u8,
    pub stop: u8,
    pub cross: u8,
    pub scale: u8,
    pub is_altered: bool,
    pub noises: u8,
    /// "bs_limiter_bands", "bs_limiter_gains", "bs_interpol_freq", "bs_smoothing_mode".
    pub limits: u8,
    pub loudest: u8,
    pub is_each: bool,
    pub is_sharp: bool,
}

impl Header {
    pub fn read(bits: &mut Bits<'_>) -> Header {
        let is_coarse = bits.flag();
        let mut some = |count| bits.take(count) as u8;
        let (start, stop, cross) = (some(4), some(4), some(3));
        some(2);
        let more = [some(1), some(1)];
        let mut own = Header {
            is_coarse,
            start,
            stop,
            cross,
            scale: 2,
            is_altered: true,
            noises: 2,
            limits: 2,
            loudest: 2,
            is_each: true,
            is_sharp: true,
        };
        if more[0] == 1 {
            (own.scale, own.is_altered, own.noises) = (some(2), some(1) == 1, some(2));
        }
        if more[1] == 1 {
            (own.limits, own.loudest) = (some(2), some(2));
            (own.is_each, own.is_sharp) = (some(1) == 1, some(1) == 1);
        }
        own
    }

    /// Whether the tables of the bands are those of this one too.
    pub fn is_same(&self, other: &Header) -> bool {
        Header {
            is_coarse: other.is_coarse,
            limits: other.limits,
            loudest: other.loudest,
            is_each: other.is_each,
            is_sharp: other.is_sharp,
            ..*self
        } == *other
    }
}

/// sbr_grid(): the envelopes of a frame, by the time.
#[derive(Clone, Debug, Default)]
pub struct Grid {
    /// Where each begins and the last one ends, and whether it has many bands.
    pub borders: Vec<usize>,
    pub is_fine: Vec<bool>,
    /// The same of the one or two of the noise.
    pub noises: Vec<usize>,
    /// "l_A": the one that something loud begins with.
    pub loud: Option<usize>,
    /// It is one envelope of a frame of steps that are all the same.
    is_one: bool,
}

impl Grid {
    fn read(bits: &mut Bits<'_>) -> Result<Grid, Wrong> {
        const EQUAL: u32 = 0;
        const LATE: u32 = 1;
        const EARLY: u32 = 2;
        let class = bits.take(2);
        if class == EQUAL {
            let count = 1usize << bits.take(2);
            if count > 4 {
                return Err(Wrong::Broken);
            }
            let borders: Vec<_> = (0..=count).map(|at| at * SLOTS / count).collect();
            let noises = match count {
                1 => borders.clone(),
                _ => vec![0, borders[count / 2], SLOTS],
            };
            return Ok(Grid {
                is_fine: vec![bits.flag(); count],
                borders,
                noises,
                loud: None,
                is_one: count == 1,
            });
        }
        let first = if class == LATE {
            0
        } else {
            bits.take(2) as usize
        };
        let last = SLOTS
            + if class == EARLY {
                0
            } else {
                bits.take(2) as usize
            };
        let before = if class == LATE { 0 } else { bits.take(2) };
        let behind = if class == EARLY { 0 } else { bits.take(2) };
        let count = (before + behind + 1) as usize;
        if count > 5 {
            return Err(Wrong::Broken);
        }
        let mut step = || 2 * bits.take(2) as usize + 2;
        let mut borders = vec![first];
        for _ in 0..before {
            borders.push(borders[borders.len() - 1] + step());
        }
        let mut late = vec![last];
        for _ in 0..behind {
            let next = late[late.len() - 1].checked_sub(step());
            late.push(next.ok_or(Wrong::Broken)?);
        }
        borders.extend(late.into_iter().rev());
        let pointer = bits.take([0, 1, 2, 2, 3, 3][count]) as usize;
        let mut is_fine: Vec<_> = (0..count).map(|_| bits.flag()).collect();
        if class == LATE {
            is_fine.reverse();
        }
        if !borders.is_sorted_by(|a, b| a < b) || pointer > count + 1 {
            return Err(Wrong::Broken);
        }
        let (loud, middle) = match (class, pointer) {
            (EARLY, 0) => (None, 1),
            (EARLY, 1) => (None, count - 1),
            (EARLY, pointer) => (Some(pointer - 1), pointer - 1),
            (_, 0) => (None, count - 1),
            (_, 1) => (Some(count), count - 1),
            (_, pointer) => (Some(count + 1 - pointer), count + 1 - pointer),
        };
        let noises = match count {
            1 => borders.clone(),
            _ => vec![borders[0], borders[middle], borders[count]],
        };
        match noises.is_sorted_by(|a, b| a < b) {
            true => Ok(Grid {
                borders,
                is_fine,
                noises,
                loud,
                is_one: false,
            }),
            false => Err(Wrong::Broken),
        }
    }

    pub fn count(&self) -> usize {
        self.is_fine.len()
    }
}

/// What the numbers of the next frame may be told from: the last ones of the envelopes, with whether these had many bands, and of the noise.
#[derive(Clone, Default)]
pub struct Before {
    levels: Vec<i32>,
    is_fine: bool,
    noises: Vec<i32>,
}

/// What is said of one channel for one frame.
#[derive(Clone, Default)]
pub struct Side {
    pub grid: Grid,
    /// How much of a tone is taken from what the bands are made of, of each band of the noise.
    pub inverse: Vec<u8>,
    /// Of each envelope its loudness in each band, and of the noise how much more loud the rest is.
    pub levels: Vec<Vec<f32>>,
    pub noises: Vec<Vec<f32>>,
    /// Which of the many bands have a tone.
    pub tones: Vec<bool>,
}

/// Steps of each envelope and of each noise, before they are loudness.
struct Steps {
    is_coarse: bool,
    levels: Vec<Vec<i32>>,
    noises: Vec<Vec<i32>>,
}

/// sbr_dtdf(): whether each is told from the one before it in time.
fn directions(bits: &mut Bits<'_>, grid: &Grid) -> [Vec<bool>; 2] {
    let mut some = |count: usize| (0..count).map(|_| bits.flag()).collect();
    let levels = some(grid.count());
    [levels, some(grid.noises.len() - 1)]
}

fn inverses(bits: &mut Bits<'_>, tables: &Tables) -> Vec<u8> {
    let count = tables.noises.len() - 1;
    (0..count).map(|_| bits.take(2) as u8).collect()
}

/// sbr_envelope() and §4.6.18.3.5. Of a balance each step counts twice.
fn levels(
    bits: &mut Bits<'_>,
    (tables, grid): (&Tables, &Grid),
    (by_time, is_coarse, is_balance): (&[bool], bool, bool),
    before: &mut Before,
) -> Vec<Vec<i32>> {
    let row = 4 * usize::from(is_balance) + 2 * usize::from(is_coarse);
    let least = [60, 31, 24, 12][row / 2];
    let twice = 1 + i32::from(is_balance);
    let width = [7, 6, 6, 5][row / 2];
    let mut all = Vec::new();
    for (is_fine, by_time) in grid.is_fine.iter().zip(by_time) {
        let own = &tables.borders[usize::from(*is_fine)];
        let old = &tables.borders[usize::from(before.is_fine)];
        let next = |bits: &mut Bits<'_>, by: usize| {
            (i32::from(LEVELS[row + by].read(bits)) - least) * twice
        };
        let mut levels: Vec<i32> = Vec::with_capacity(own.len());
        if *by_time {
            for border in &own[..own.len() - 1] {
                let at = old.partition_point(|of| of <= border).saturating_sub(1);
                let last = before.levels.get(at).copied().unwrap_or(0);
                levels.push(last + next(bits, 0));
            }
        } else {
            let mut last = bits.take(width) as i32 * twice;
            levels.push(last);
            for _ in 2..own.len() {
                last += next(bits, 1);
                levels.push(last);
            }
        }
        (before.levels, before.is_fine) = (levels.clone(), *is_fine);
        all.push(levels);
    }
    all
}

/// sbr_noise(), in the same way.
fn noises(
    bits: &mut Bits<'_>,
    tables: &Tables,
    (by_time, is_balance): (&[bool], bool),
    before: &mut Before,
) -> Vec<Vec<i32>> {
    let twice = 1 + i32::from(is_balance);
    let least = if is_balance { 12 } else { 31 };
    before.noises.resize(tables.noises.len() - 1, 0);
    let mut all = Vec::new();
    for by_time in by_time {
        if *by_time {
            for of in &mut before.noises {
                let step = i32::from(NOISES[usize::from(is_balance)].read(bits)) - least;
                *of += step * twice;
            }
        } else {
            let mut last = 0;
            for (at, of) in before.noises.iter_mut().enumerate() {
                let step = match at {
                    0 => bits.take(5) as i32,
                    _ => i32::from(LEVELS[3 + 4 * usize::from(is_balance)].read(bits)) - least,
                };
                last += step * twice;
                *of = last;
            }
        }
        all.push(before.noises.clone());
    }
    all
}

/// sbr_sinusoidal_coding().
fn tones(bits: &mut Bits<'_>, tables: &Tables) -> Vec<bool> {
    let count = tables.borders[1].len() - 1;
    match bits.flag() {
        true => (0..count).map(|_| bits.flag()).collect(),
        false => vec![false; count],
    }
}

/// 2 to the power of a step in 1.5 dB or in 3 dB, within what is not beyond all sound.
fn power(of: f64) -> f64 {
    math::pow(2.0, of.clamp(-100.0, 100.0))
}

impl Steps {
    fn read(
        bits: &mut Bits<'_>,
        (header, tables, grid): (&Header, &Tables, &Grid),
        by_time: &[Vec<bool>; 2],
        before: &mut Before,
        is_balance: bool,
    ) -> Steps {
        let is_coarse = header.is_coarse && !grid.is_one;
        let how = (&by_time[0][..], is_coarse, is_balance);
        Steps {
            is_coarse,
            levels: levels(bits, (tables, grid), how, before),
            noises: noises(bits, tables, (&by_time[1], is_balance), before),
        }
    }

    /// §4.6.18.3.5 "Dequantization and stereo decoding" of a channel that is alone.
    fn alone(&self) -> [Vec<Vec<f32>>; 2] {
        let every = if self.is_coarse { 1.0 } else { 0.5 };
        let level = |of: &i32| (64.0 * power(f64::from(*of) * every)) as f32;
        let noise = |of: &i32| power(f64::from(6 - of)) as f32;
        let levels = self.levels.iter();
        let noises = self.noises.iter();
        [
            levels.map(|all| all.iter().map(level).collect()).collect(),
            noises.map(|all| all.iter().map(noise).collect()).collect(),
        ]
    }

    /// Of two that are told by both together and how much the left one has of that.
    fn both(&self, balance: &Steps) -> [[Vec<Vec<f32>>; 2]; 2] {
        let every = if self.is_coarse { 1.0 } else { 0.5 };
        let split = |all: &[Vec<i32>], other: &[Vec<i32>], of: &dyn Fn(i32, i32) -> [f64; 2]| {
            let mut both = [Vec::new(), Vec::new()];
            for (all, other) in all.iter().zip(other) {
                let pairs: Vec<_> = all.iter().zip(other).map(|(a, b)| of(*a, *b)).collect();
                for (side, to) in both.iter_mut().enumerate() {
                    to.push(pairs.iter().map(|pair| pair[side] as f32).collect());
                }
            }
            both
        };
        let level = |all: i32, balance: i32| {
            let all = 64.0 * power(f64::from(all) * every + 1.0);
            let other = f64::from(balance) * every - 12.0;
            [all / (1.0 + power(-other)), all / (1.0 + power(other))]
        };
        let noise = |all: i32, balance: i32| {
            let all = power(f64::from(7 - all));
            let other = f64::from(balance - 12);
            [all / (1.0 + power(-other)), all / (1.0 + power(other))]
        };
        let [left, right] = split(&self.levels, &balance.levels, &level);
        let [low, high] = split(&self.noises, &balance.noises, &noise);
        [[left, low], [right, high]]
    }
}

/// sbr_single_channel_element(), up to the extended data.
pub fn single(
    bits: &mut Bits<'_>,
    header: &Header,
    tables: &Tables,
    before: &mut Before,
) -> Result<Side, Wrong> {
    if bits.flag() {
        bits.skip(4);
    }
    let grid = Grid::read(bits)?;
    let by_time = directions(bits, &grid);
    let inverse = inverses(bits, tables);
    let steps = Steps::read(bits, (header, tables, &grid), &by_time, before, false);
    let [levels, noises] = steps.alone();
    Ok(Side {
        tones: tones(bits, tables),
        grid,
        inverse,
        levels,
        noises,
    })
}

/// sbr_channel_pair_element(), up to the extended data.
pub fn pair(
    bits: &mut Bits<'_>,
    header: &Header,
    tables: &Tables,
    [left, right]: &mut [Before; 2],
) -> Result<[Side; 2], Wrong> {
    if bits.flag() {
        bits.skip(8);
    }
    if bits.flag() {
        // "bs_coupling": the two have one grid.
        let grid = Grid::read(bits)?;
        let by_time = [directions(bits, &grid), directions(bits, &grid)];
        let inverse = inverses(bits, tables);
        let how = (header, tables, &grid);
        let all = Steps::read(bits, how, &by_time[0], left, false);
        let balance = Steps::read(bits, how, &by_time[1], right, true);
        let sides = all.both(&balance).map(|[levels, noises]| Side {
            grid: grid.clone(),
            inverse: inverse.clone(),
            levels,
            noises,
            tones: tones(bits, tables),
        });
        return Ok(sides);
    }
    let grids = [Grid::read(bits)?, Grid::read(bits)?];
    let by_time = grids.each_ref().map(|grid| directions(bits, grid));
    let inverse = [inverses(bits, tables), inverses(bits, tables)];
    let steps = [(0, &mut *left), (1, &mut *right)].map(|(at, before)| {
        let is_coarse = header.is_coarse && !grids[at].is_one;
        let how = (&by_time[at][0][..], is_coarse, false);
        Steps {
            is_coarse,
            levels: levels(bits, (tables, &grids[at]), how, before),
            noises: Vec::new(),
        }
    });
    let mut steps = steps.into_iter();
    let mut sides = Vec::new();
    for (at, before) in [left, right].into_iter().enumerate() {
        let mut own = steps.next().expect("one of each");
        own.noises = noises(bits, tables, (&by_time[at][1], false), before);
        let [levels, noises] = own.alone();
        sides.push(Side {
            grid: grids[at].clone(),
            inverse: inverse[at].clone(),
            levels,
            noises,
            tones: Vec::new(),
        });
    }
    for side in &mut sides {
        side.tones = tones(bits, tables);
    }
    Ok(sides.try_into().unwrap_or_else(|_| unreachable!("two")))
}
