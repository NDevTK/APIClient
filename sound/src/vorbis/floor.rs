//! Vorbis I §6 and §7: the curve that says how loud a block is at each of its lines.

use super::book::{Book, ilog};
use crate::low::Low;

pub enum Floor {
    Filter(Filter),
    Lines(Lines),
}

/// What a packet has of a channel's curve.
pub enum Said {
    Filter { amplitude: f64, turns: Vec<f64> },
    Lines(Vec<u16>),
}

/// §6 Floor type 0: the frequency response of a filter.
pub struct Filter {
    order: usize,
    rate: f64,
    map: f64,
    amplitude_bits: u32,
    amplitude_offset: f64,
    books: Vec<u8>,
}

/// §7 Floor type 1: lines from one point to the next.
pub struct Lines {
    /// The class of each partition.
    partitions: Vec<u8>,
    classes: Vec<Class>,
    multiplier: usize,
    points: Vec<usize>,
    /// The numbers of the points, from the lowest on.
    order: Vec<usize>,
    /// Of each point behind the first two those that it lies between, among the ones before it.
    between: Vec<[usize; 2]>,
}

#[derive(Default)]
struct Class {
    dimensions: usize,
    subclasses: u32,
    master: Option<u8>,
    books: Vec<Option<u8>>,
}

/// §7.2.3: how many values there are by the multiplier.
const RANGES: [usize; 4] = [256, 128, 86, 64];

/// §10.1 floor1_inverse_dB_table, whose steps are of the same size and end with 1.
pub fn decibels() -> [f32; 256] {
    std::array::from_fn(|at| {
        let below = (255 - at) as f64 * (140.0 / 256.0);
        math::exp(-below / 20.0 * std::f64::consts::LN_10) as f32
    })
}

impl Floor {
    pub fn read(bits: &mut Low<'_>, books: usize) -> Option<Floor> {
        match bits.take(16)? {
            0 => Filter::read(bits, books).map(Floor::Filter),
            1 => Lines::read(bits, books).map(Floor::Lines),
            _ => None,
        }
    }

    /// Of a channel in a packet, or none of one that is silent.
    pub fn hears(&self, bits: &mut Low<'_>, books: &[Book]) -> Option<Said> {
        match self {
            Floor::Filter(own) => own.hears(bits, books),
            Floor::Lines(own) => own.hears(bits, books).map(Said::Lines),
        }
    }

    /// Makes each line as loud as the curve says.
    pub fn shapes(&self, said: &Said, decibels: &[f32; 256], to: &mut [f32]) {
        match (self, said) {
            (Floor::Filter(own), Said::Filter { amplitude, turns }) => {
                own.shapes(*amplitude, turns, to);
            }
            (Floor::Lines(own), Said::Lines(said)) => own.shapes(said, decibels, to),
            _ => unreachable!("it said that itself"),
        }
    }
}

impl Filter {
    fn read(bits: &mut Low<'_>, books: usize) -> Option<Filter> {
        let order = bits.take(8)? as usize;
        let [rate, map] = [bits.take(16)?, bits.take(16)?].map(f64::from);
        let amplitude_bits = bits.take(6)?;
        let amplitude_offset = f64::from(bits.take(8)?);
        let count = bits.take(4)? + 1;
        let own = (0..count).map(|_| {
            let own = bits.take(8)?;
            ((own as usize) < books).then_some(own as u8)
        });
        let books = own.collect::<Option<_>>()?;
        (rate > 0.0 && map > 0.0 && order > 0 && amplitude_bits <= 32).then_some(Filter {
            order,
            rate,
            map,
            amplitude_bits,
            amplitude_offset,
            books,
        })
    }

    /// §6.2.2 packet decode
    fn hears(&self, bits: &mut Low<'_>, books: &[Book]) -> Option<Said> {
        let amplitude = bits.take(self.amplitude_bits)?;
        if amplitude == 0 {
            return None;
        }
        let number = bits.take(ilog(self.books.len()))? as usize;
        let book = &books[usize::from(*self.books.get(number)?)];
        if !book.has_values() {
            return None;
        }
        let mut turns = Vec::with_capacity(self.order + book.dimensions);
        let mut last = 0.0;
        while turns.len() < self.order {
            book.vector(bits, |_, of| turns.push(f64::from(of) + last))?;
            last = turns[turns.len() - 1];
        }
        turns.truncate(self.order);
        let most = (1u64 << self.amplitude_bits) - 1;
        Some(Said::Filter {
            amplitude: f64::from(amplitude) * self.amplitude_offset / most as f64,
            turns,
        })
    }

    /// §6.2.3 curve computation
    fn shapes(&self, amplitude: f64, turns: &[f64], to: &mut [f32]) {
        let bark = |of: f64| {
            13.1 * math::atan(0.00074 * of)
                + 2.24 * math::atan(0.000_000_018_5 * of * of)
                + 0.0001 * of
        };
        let count = to.len() as f64;
        let place = |at: usize| {
            let own = bark(self.rate * at as f64 / (2.0 * count));
            (own * self.map / bark(0.5 * self.rate))
                .floor()
                .min(self.map - 1.0)
        };
        let cosines: Vec<f64> = turns.iter().map(|of| math::cos(*of)).collect();
        let (mut last, mut value) = (-1.0, 0.0);
        for (at, to) in to.iter_mut().enumerate() {
            let own = place(at);
            if own != last {
                last = own;
                let cosine = math::cos(std::f64::consts::PI * own / self.map);
                let product = |from: usize| {
                    let all = cosines.iter().skip(from).step_by(2);
                    all.map(|of| 4.0 * (of - cosine) * (of - cosine))
                        .product::<f64>()
                };
                let (odd, even) = (product(1), product(0));
                let sum = match self.order % 2 {
                    1 => (1.0 - cosine * cosine) * odd + even / 4.0,
                    _ => (1.0 - cosine) / 2.0 * odd + (1.0 + cosine) / 2.0 * even,
                };
                let power = amplitude / sum.sqrt() - self.amplitude_offset;
                value = math::exp(0.11512925 * power) as f32;
            }
            *to *= value;
        }
    }
}

impl Lines {
    /// §7.2.2 header decode
    fn read(bits: &mut Low<'_>, books: usize) -> Option<Lines> {
        let is_one = |of: &u32| (*of as usize) < books;
        let count = bits.take(5)?;
        let partitions = (0..count).map(|_| bits.take(4).map(|of| of as u8));
        let partitions: Vec<u8> = partitions.collect::<Option<_>>()?;
        let most = partitions.iter().max().map_or(0, |of| usize::from(*of) + 1);
        let mut classes = Vec::with_capacity(most);
        for _ in 0..most {
            let dimensions = bits.take(3)? as usize + 1;
            let subclasses = bits.take(2)?;
            let master = match subclasses {
                0 => None,
                _ => Some(bits.take(8).filter(is_one)? as u8),
            };
            let own = (0..1 << subclasses).map(|_| match bits.take(8)? {
                0 => Some(None),
                of => Some(Some(Some(of - 1).filter(is_one)? as u8)),
            });
            let books = own.collect::<Option<_>>()?;
            classes.push(Class {
                dimensions,
                subclasses,
                master,
                books,
            });
        }
        let multiplier = bits.take(2)? as usize + 1;
        let wide = bits.take(4)?;
        let mut points = vec![0, 1 << wide];
        for class in &partitions {
            for _ in 0..classes[usize::from(*class)].dimensions {
                points.push(bits.take(wide)? as usize);
            }
        }
        let mut order: Vec<usize> = (0..points.len()).collect();
        order.sort_by_key(|at| points[*at]);
        let is_twice = |of: &[usize]| points[of[0]] == points[of[1]];
        if points.len() > 65 || order.windows(2).any(is_twice) {
            return None;
        }
        let between = (2..points.len()).map(|at| {
            let (own, all) = (points[at], 0..at);
            let low = all.clone().filter(|of| points[*of] < own);
            let high = all.filter(|of| points[*of] > own);
            // The second is above all others: they are read in as many bits as it has below it.
            let low = low.max_by_key(|of| points[*of]).expect("the first is 0");
            let high = high.min_by_key(|of| points[*of]).expect("one is above");
            [low, high]
        });
        Some(Lines {
            between: between.collect(),
            partitions,
            classes,
            multiplier,
            points,
            order,
        })
    }

    /// §7.2.3 packet decode
    fn hears(&self, bits: &mut Low<'_>, books: &[Book]) -> Option<Vec<u16>> {
        if !bits.flag()? {
            return None;
        }
        let wide = ilog(RANGES[self.multiplier - 1] - 1);
        let mut all = Vec::with_capacity(self.points.len());
        for _ in 0..2 {
            all.push(bits.take(wide)? as u16);
        }
        for class in &self.partitions {
            let class = &self.classes[usize::from(*class)];
            let mut which = match class.master {
                Some(book) => books[usize::from(book)].entry(bits)?,
                None => 0,
            };
            for _ in 0..class.dimensions {
                let book = class.books[which & ((1 << class.subclasses) - 1)];
                which >>= class.subclasses;
                let value = match book {
                    Some(book) => books[usize::from(book)].entry(bits)?,
                    None => 0,
                };
                all.push(value.min(usize::from(u16::MAX)) as u16);
            }
        }
        Some(all)
    }

    /// §7.2.4 curve computation, step 1: how high each point is, or none where it is no end of a line.
    fn heights(&self, said: &[u16]) -> Vec<(i32, bool)> {
        let range = RANGES[self.multiplier - 1] as i32;
        let mut all: Vec<(i32, bool)> = said[..2].iter().map(|of| (i32::from(*of), true)).collect();
        for ((at, own), between) in (2..).zip(&said[2..]).zip(&self.between) {
            let [low, high] = between.map(|of| (self.points[of] as i32, all[of].0));
            // §9.2.6 render_point
            let up = high.1 - low.1;
            let off = up.abs() * (self.points[at] as i32 - low.0) / (high.0 - low.0);
            let predicted = low.1 + off * up.signum();
            let own = i32::from(*own);
            let (above, below) = (range - predicted, predicted);
            let height = if own >= 2 * above.min(below) {
                match above > below {
                    true => own - below + predicted,
                    false => predicted - own + above - 1,
                }
            } else if own % 2 == 1 {
                predicted - (own + 1) / 2
            } else {
                predicted + own / 2
            };
            if own != 0 {
                between.iter().for_each(|of| all[*of].1 = true);
                all.push((height.clamp(0, range - 1), true));
            } else {
                all.push((predicted.clamp(0, range - 1), false));
            }
        }
        all
    }

    /// Step 2: the lines.
    fn shapes(&self, said: &[u16], decibels: &[f32; 256], to: &mut [f32]) {
        let heights = self.heights(said);
        let multiplier = self.multiplier as i32;
        let mut last = (0, heights[self.order[0]].0 * multiplier);
        for at in &self.order[1..] {
            let (height, is_end) = heights[*at];
            if is_end {
                let next = (self.points[*at], height * multiplier);
                line(last, next, decibels, to);
                last = next;
            }
        }
        if last.0 < to.len() {
            line(last, (to.len(), last.1), decibels, to);
        }
    }
}

/// §9.2.7 render_line, of which what is behind the last place is cut off.
fn line(from: (usize, i32), to: (usize, i32), decibels: &[f32; 256], all: &mut [f32]) {
    let up = to.1 - from.1;
    let long = (to.0 - from.0) as i32;
    let base = up / long;
    let step = base + if up < 0 { -1 } else { 1 };
    let more = up.abs() - base.abs() * long;
    let (mut height, mut error) = (from.1, 0);
    let ends = to.0.min(all.len());
    for own in &mut all[from.0.min(ends)..ends] {
        *own *= decibels[height.clamp(0, 255) as usize];
        error += more;
        if error >= long {
            error -= long;
            height += step;
        } else {
            height += base;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Its first numbers and its last in §10.1.
    #[test]
    fn the_table_is_that_of_the_standard() {
        let own = decibels();
        let wanted = [
            (0, 1.064_986_3e-07),
            (1, 1.134_195_1e-07),
            (128, 0.000_336_778_14),
            (254, 0.938_979_8),
            (255, 1.0),
        ];
        for (at, wanted) in wanted {
            let apart: f32 = own[at] / wanted - 1.0;
            assert!(apart.abs() < 1e-6, "{at}: {} {wanted}", own[at]);
        }
    }
}
