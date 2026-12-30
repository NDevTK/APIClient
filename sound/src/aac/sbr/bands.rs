//! §4.6.18.3.2 "Frequency band tables": where the bands of an envelope, of the noise and of the limiter begin, from what the header says.

use super::Header;
use super::bank::BANDS;
use crate::Wrong;

/// The bands that a frame may have, by the bits that say them.
const MOST: usize = 48;

/// Whose bands from `from` on are made of as many from `source` on.
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub source: usize,
    pub from: usize,
    pub count: usize,
}

#[derive(Clone, Debug)]
pub struct Tables {
    /// "k_x" and the band behind the last one.
    pub from: usize,
    pub to: usize,
    /// The borders of the bands of an envelope: of few bands and of many.
    pub borders: [Vec<usize>; 2],
    pub noises: Vec<usize>,
    pub patches: Vec<Patch>,
    /// Of the limiter, each between two of these.
    pub limits: Vec<usize>,
}

fn nearest(of: f64) -> i32 {
    (of + 0.5).floor() as i32
}

/// §4.6.18.3.2.1: the first band and the one behind the last, for a sound of so many samples a second.
fn ends(header: &Header, rate: u32) -> [i32; 2] {
    const STARTS: [[i32; 16]; 7] = [
        [-8, -7, -6, -5, -4, -3, -2, -1, 0, 1, 2, 3, 4, 5, 6, 7],
        [-5, -4, -3, -2, -1, 0, 1, 2, 3, 4, 5, 6, 7, 9, 11, 13],
        [-5, -3, -2, -1, 0, 1, 2, 3, 4, 5, 6, 7, 9, 11, 13, 16],
        [-6, -4, -2, -1, 0, 1, 2, 3, 4, 5, 6, 7, 9, 11, 13, 16],
        [-4, -2, -1, 0, 1, 2, 3, 4, 5, 6, 7, 9, 11, 13, 16, 20],
        [-2, -1, 0, 1, 2, 3, 4, 5, 6, 7, 9, 11, 13, 16, 20, 24],
        [0, 1, 2, 3, 4, 5, 6, 7, 9, 11, 13, 16, 20, 24, 28, 33],
    ];
    let row = [16000, 22050, 24000, 32000, 64000, 96000];
    let row = row.partition_point(|of| *of < rate);
    let hertz = match rate {
        0..32000 => 3000,
        32000..64000 => 4000,
        _ => 5000,
    };
    let band = |hertz: i32| nearest(f64::from(hertz) * 128.0 / f64::from(rate));
    let start = band(hertz) + STARTS[row][header.start as usize];
    let stop = match header.stop {
        14 => 2 * start,
        15 => 3 * start,
        stop => {
            let least = band(2 * hertz);
            let mut steps = steps(least, 64, 13);
            steps.sort_unstable();
            least + steps[..stop as usize].iter().sum::<i32>()
        }
    };
    [start, stop.min(BANDS as i32)]
}

/// How far each of so many steps goes that lead from one band to another, each as many times as high as the one before.
fn steps(from: i32, to: i32, count: i32) -> Vec<i32> {
    let ratio = f64::from(to) / f64::from(from);
    let at = |step: i32| {
        let power = math::pow(ratio, f64::from(step) / f64::from(count));
        nearest(f64::from(from) * power)
    };
    (0..count).map(|step| at(step + 1) - at(step)).collect()
}

fn borders(from: i32, steps: &[i32]) -> impl Iterator<Item = i32> {
    steps.iter().scan(from, |at, step| {
        *at += step;
        Some(*at)
    })
}

/// §4.6.18.3.2.1 "Master frequency band table".
fn master(header: &Header, [start, stop]: [i32; 2]) -> Vec<i32> {
    let octaves = |from: i32, to: i32| math::log2(f64::from(to) / f64::from(from));
    let mut all = vec![start];
    if header.scale == 0 {
        let step = if header.is_altered { 2 } else { 1 };
        let count = match header.is_altered {
            true => 2 * ((stop - start + 2) / 4),
            false => 2 * ((stop - start) / 2),
        };
        let mut steps = vec![step; count as usize];
        let mut rest = stop - (start + count * step);
        let mut at = if rest < 0 { 0 } else { steps.len() };
        while rest != 0 && !steps.is_empty() {
            if rest < 0 {
                steps[at] -= 1;
                (at, rest) = (at + 1, rest + 1);
            } else {
                at -= 1;
                steps[at] += 1;
                rest -= 1;
            }
        }
        all.extend(borders(start, &steps));
        return all;
    }
    let every = f64::from([12, 10, 8][usize::from(header.scale) - 1]);
    let is_two = f64::from(stop) / f64::from(start) > 2.2449;
    let middle = if is_two { 2 * start } else { stop };
    let count = 2 * nearest(every * octaves(start, middle) / 2.0);
    let mut low = steps(start, middle, count);
    low.sort_unstable();
    all.extend(borders(start, &low));
    if is_two {
        let wide = if header.is_altered { 1.3 } else { 1.0 };
        let count = 2 * nearest(every * octaves(middle, stop) / (2.0 * wide));
        let mut high = steps(middle, stop, count);
        high.sort_unstable();
        if let (Some(most), [first, .., last]) = (low.last(), &mut high[..])
            && *first < *most
        {
            let more = (most - *first).min((*last - *first) / 2);
            *first += more;
            *last -= more;
            high.sort_unstable();
        }
        all.extend(borders(middle, &high));
    }
    all
}

impl Tables {
    /// `rate`: the samples a second of what comes out.
    pub fn new(header: &Header, rate: u32) -> Result<Tables, Wrong> {
        let [start, stop] = ends(header, rate);
        let most = match rate {
            0..=32000 => 48,
            32001..=44100 => 35,
            _ => 32,
        };
        if start < 1 || stop <= start || stop - start > most {
            return Err(Wrong::Broken);
        }
        let master = master(header, [start, stop]);
        let is_up = master.is_sorted_by(|a, b| a < b);
        let high = master.get(usize::from(header.cross)..).unwrap_or(&[]);
        if !is_up || high.len() < 2 || high.len() > MOST + 1 || high[0] > 32 {
            return Err(Wrong::Broken);
        }
        let up = |of: &i32| *of as usize;
        let high: Vec<usize> = high.iter().map(up).collect();
        let odd = (high.len() - 1) % 2;
        let first = high[..odd].iter();
        let low: Vec<usize> = first
            .chain(high[odd..].iter().step_by(2))
            .copied()
            .collect();
        let (from, to) = (high[0], high[high.len() - 1]);
        let master: Vec<usize> = master.iter().map(up).collect();
        let patches = patches(&master, from, to, rate)?;
        let mut limits = low.clone();
        limits.extend(patches[1..].iter().map(|of| of.from));
        Ok(Tables {
            from,
            to,
            noises: noises(header, &low, stop as usize),
            limits: limited(header, limits, &patches, [from, to]),
            borders: [low, high],
            patches,
        })
    }

    pub fn count(&self) -> usize {
        self.to - self.from
    }
}

/// §4.6.18.3.2.2: some of the borders of an envelope with few bands.
fn noises(header: &Header, low: &[usize], stop: usize) -> Vec<usize> {
    let octaves = math::log2(stop as f64 / low[0] as f64);
    let count = nearest(f64::from(header.noises) * octaves).clamp(1, 5) as usize;
    let count = count.min(low.len() - 1);
    let mut at = 0;
    let rest = (0..count).map(|k| {
        at += (low.len() - 1 - at) / (count - k);
        low[at]
    });
    std::iter::once(low[0]).chain(rest).collect()
}

/// §4.6.18.6.3 "HF generation", figure 4.48: which bands are made of which.
fn patches(master: &[usize], from: usize, to: usize, rate: u32) -> Result<Vec<Patch>, Wrong> {
    let first = master[0];
    let goal = nearest(2.048e6 / f64::from(rate)) as usize;
    let last = master.len() - 1;
    let mut k = match goal < to {
        true => master.iter().position(|of| *of >= goal).unwrap_or(last),
        false => last,
    };
    let (mut lowest, mut at) = (first, from);
    let mut all: Vec<Patch> = Vec::new();
    loop {
        let odd = |border: usize| (border + first) % 2;
        let fits = |border: &&usize| **border + odd(**border) <= first - 1 + lowest;
        let border = *master[..=k].iter().rev().find(fits).ok_or(Wrong::Broken)?;
        let odd = odd(border);
        if border > at {
            let count = border - at;
            let source = (first - odd).checked_sub(count).ok_or(Wrong::Broken)?;
            all.push(Patch {
                source,
                from: at,
                count,
            });
            (at, lowest) = (border, border);
        } else {
            if lowest == from {
                return Err(Wrong::Broken);
            }
            lowest = from;
        }
        if master[k] < border + 3 {
            k = last;
        }
        if border == to {
            break;
        }
        if all.len() > 5 {
            return Err(Wrong::Broken);
        }
    }
    if all.len() > 1 && all.last().is_some_and(|of| of.count < 3) {
        all.pop();
    }
    match all.is_empty() || all.len() > 5 {
        true => Err(Wrong::Broken),
        false => Ok(all),
    }
}

/// §4.6.18.3.2.3 "Limiter frequency band table": the borders of few bands and those of the patches, without the ones that are too near to another.
fn limited(
    header: &Header,
    mut all: Vec<usize>,
    patches: &[Patch],
    [from, to]: [usize; 2],
) -> Vec<usize> {
    let every = match header.limits {
        0 => return vec![from, to],
        1 => 1.2,
        2 => 2.0,
        _ => 3.0,
    };
    all.sort_unstable();
    let is_patch = |border: usize| {
        let mut borders = patches.iter().flat_map(|of| [of.from, of.from + of.count]);
        borders.any(|of| of == border)
    };
    let mut at = 1;
    while at < all.len() {
        let (before, own) = (all[at - 1], all[at]);
        if math::log2(own as f64 / before as f64) * every >= 0.49 {
            at += 1;
        } else if own == before || !is_patch(own) {
            all.remove(at);
        } else if !is_patch(before) {
            all.remove(at - 1);
        } else {
            at += 1;
        }
    }
    all
}
