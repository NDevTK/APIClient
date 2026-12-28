//! "Splines": lines through points, whose colour and breadth change along them.

use super::Fault;
use super::Fault::Broken;
use super::bits::Bits;
use super::entropy::{Code, Symbols, signed};
use super::plane::Plane;
use std::f32::consts::{FRAC_1_SQRT_2, PI, SQRT_2};

type Point = [f32; 2];

/// A line as the file has it: where each point lies, by what its step differs from the last one, and the cosines of its colours and breadth.
struct Line {
    from: Point,
    steps: Vec<[i32; 2]>,
    cosines: [[i32; 32]; 4],
}

/// All of them, by a number that says how finely they are kept.
pub struct Splines {
    finer: i32,
    all: Vec<Line>,
}

/// A coordinate is less.
const FAR: i64 = 1 << 23;

const BROKEN: Fault = Broken("a line");

/// A round part of a line.
struct Spot {
    at: Point,
    colors: [f32; 3],
    /// How far from its middle there is anything of it.
    reach: f32,
    sigma: f32,
    strength: f32,
}

impl Splines {
    /// `area`: how many samples the frame has.
    pub fn next(bits: &mut Bits, area: usize) -> Result<Splines, Fault> {
        let code = Code::next(bits, 6)?;
        let mut symbols = Symbols::new(&code, bits, 0)?;
        let mut next = |bits: &mut Bits, context| symbols.read(&code, bits, context);
        let most = (area / 2).min(1 << 20);
        let count = next(bits, 2) as usize;
        if count >= most {
            return Err(Broken("more lines than Chrome draws"));
        }
        let mut from: Vec<[i64; 2]> = Vec::new();
        for _ in 0..=count {
            let own = [next(bits, 1), next(bits, 1)];
            let at = match from.last() {
                None => own.map(i64::from),
                Some(last) => [0, 1].map(|i| last[i] + i64::from(signed(own[i]))),
            };
            if at.iter().any(|of| of.abs() >= FAR) {
                return Err(BROKEN);
            }
            bits.check()?;
            from.push(at);
        }
        let finer = signed(next(bits, 0));
        let mut all = Vec::new();
        let mut points = 0usize;
        for from in from {
            let count = next(bits, 3) as usize;
            points += count;
            if points > most {
                return Err(Broken("more points of lines than Chrome draws"));
            }
            let mut steps = Vec::new();
            for _ in 0..count {
                let step = [signed(next(bits, 4)), signed(next(bits, 4))];
                if step.iter().any(|of| of.unsigned_abs() >= 1 << 30) {
                    return Err(BROKEN);
                }
                steps.push(step);
            }
            let mut cosines = [[0; 32]; 4];
            for of in cosines.iter_mut().flatten() {
                *of = signed(next(bits, 5));
            }
            bits.check()?;
            all.push(Line {
                from: from.map(|of| of as f32),
                steps,
                cosines,
            });
        }
        symbols.end(&code, bits)?;
        Ok(Splines { finer, all })
    }

    /// What each row of a frame has of them. `more`: how much of the luma is in X and B.
    pub fn draw(&self, planes: &mut [Plane], more: [f32; 2]) -> Result<(), Fault> {
        let (width, height) = (planes[0].width, planes[0].height);
        let most = (8 * (width * height) as u64 + (1 << 25)).min(1 << 30);
        let by = match self.finer {
            0.. => 1.0 / (1.0 + 0.125 * self.finer as f32),
            _ => 1.0 - 0.125 * self.finer as f32,
        };
        let mut covered = 0u64;
        let mut spots = Vec::new();
        for line in &self.all {
            let (points, way) = line.points(most)?;
            covered = covered.saturating_add(line.covers(by, more, way, most));
            if covered > most {
                return Err(Broken("lines larger than Chrome draws"));
            }
            line.spots(&points, &line.cosines(by, more), &mut spots);
        }
        // Those of a row, in their order.
        let mut rows: Vec<Vec<u32>> = vec![Vec::new(); height];
        for (i, spot) in spots.iter().enumerate() {
            let first = (spot.at[1] - spot.reach).round().max(0.0) as usize;
            let last = (spot.at[1] + spot.reach).round() as i64;
            for row in rows
                .iter_mut()
                .take(usize::try_from(last + 1).unwrap_or(0))
                .skip(first)
            {
                row.push(i as u32);
            }
        }
        for (y, row) in rows.iter().enumerate() {
            for i in row {
                spots[*i as usize].draw(planes, y);
            }
        }
        Ok(())
    }
}

impl Line {
    /// Its points, and how far apart they are in all, along the rows and columns.
    fn points(&self, most: u64) -> Result<(Vec<Point>, u64), Fault> {
        let mut at = self.from.map(|of| of as i64);
        let mut step = [0i64; 2];
        let mut way = 0u64;
        let mut points = vec![self.from];
        for more in &self.steps {
            for i in 0..2 {
                step[i] += i64::from(more[i]);
                at[i] += step[i];
                way += step[i].unsigned_abs();
            }
            if [step, at]
                .iter()
                .flatten()
                .any(|of| !(-FAR..FAR).contains(of))
            {
                return Err(BROKEN);
            }
            if way > most {
                return Err(Broken("a line longer than Chrome draws"));
            }
            points.push(at.map(|of| of as f32));
        }
        if points.windows(2).any(|two| two[0] == two[1]) {
            return Err(Broken("a line with a point twice"));
        }
        Ok((points, way))
    }

    fn cosines(&self, by: f32, more: [f32; 2]) -> [[f32; 32]; 4] {
        const WEIGHTS: [f32; 4] = [0.0042, 0.075, 0.07, 0.3333];
        let mut all = [[0.0; 32]; 4];
        for ((to, of), weight) in all.iter_mut().zip(&self.cosines).zip(WEIGHTS) {
            for (i, (to, of)) in to.iter_mut().zip(of).enumerate() {
                let first = if i == 0 { FRAC_1_SQRT_2 } else { 1.0 };
                *to = *of as f32 * first * weight * by;
            }
        }
        for i in 0..32 {
            all[0][i] += more[0] * all[1][i];
            all[2][i] += more[1] * all[1][i];
        }
        all
    }

    /// "total_estimated_area_reached": about how many samples it covers.
    fn covers(&self, by: f32, more: [f32; 2], way: u64, most: u64) -> u64 {
        let sum = |of: &[i32; 32]| {
            let all = of
                .iter()
                .map(|of| (by * of.unsigned_abs() as f32).ceil() as u64);
            all.fold(0u64, u64::saturating_add)
        };
        let [mut x, y, mut b] = [0, 1, 2].map(|c| sum(&self.cosines[c]));
        x = x.saturating_add((more[0].abs().ceil() as u64).saturating_mul(y));
        b = b.saturating_add((more[1].abs().ceil() as u64).saturating_mul(y));
        let brightest = x.max(y).max(b).saturating_add(1);
        let log = u64::from(
            brightest
                .checked_next_power_of_two()
                .map_or(64, u64::trailing_zeros),
        )
        .max(1);
        let widest = ((most as f32 / log as f32) / way.max(1) as f32)
            .sqrt()
            .ceil();
        let of = |of: &i32| {
            let own = (by * of.unsigned_abs() as f32).ceil().max(1.0);
            let own = widest.min(own) as u64;
            own.saturating_mul(own).saturating_mul(log)
        };
        let all = self.cosines[3]
            .iter()
            .map(of)
            .fold(0u64, u64::saturating_add);
        all.saturating_mul(way)
    }

    fn spots(&self, points: &[Point], cosines: &[[f32; 32]; 4], to: &mut Vec<Spot>) {
        let spots = apart(&curve(points));
        let Some((_, last)) = spots.last() else {
            return;
        };
        let length = (spots.len() as f32 - 2.0) + last;
        if length <= 0.0 {
            return;
        }
        let part = 1.0 / length;
        for (i, (at, strength)) in spots.iter().enumerate() {
            let along = 31.0 * (i as f32 * part).min(1.0) + 0.5;
            let angles: [f32; 32] = std::array::from_fn(|i| cosine(PI / 32.0 * i as f32 * along));
            let value =
                |of: &[f32; 32]| of.iter().zip(angles).map(|(a, b)| a * b).sum::<f32>() * SQRT_2;
            let colors = [0, 1, 2].map(|c| value(&cosines[c]));
            let sigma = value(&cosines[3]);
            if sigma.is_infinite()
                || sigma == 0.0
                || (1.0 / sigma).is_infinite()
                || strength.is_infinite()
            {
                continue;
            }
            let brightest = colors
                .iter()
                .map(|of| (of * strength).abs())
                .fold((0.01 * strength).abs(), f32::max);
            let reach = (-2.0 * sigma * sigma * (log(0.1) * 3.0 - log(brightest))).sqrt();
            to.push(Spot {
                at: *at,
                colors,
                reach,
                sigma,
                strength: *strength,
            });
        }
    }
}

/// An approximation of the cosine, which is part of what a line looks like.
fn cosine(of: f32) -> f32 {
    let of = of - (of * (0.5 / PI)).floor() * (2.0 * PI);
    let of = of.min(2.0 * PI - of);
    let is_behind = of >= PI / 2.0;
    let of = if is_behind { PI - of } else { of } * 0.25;
    let two = of * of;
    let part = two * two * 0.069_604_38 + (two * -0.840_873_7 + 1.681_792_7);
    let part = part * part - SQRT_2;
    let part = part * part - 1.0;
    if is_behind { -part } else { part }
}

/// The same of the error function.
fn error(of: f32) -> f32 {
    let x = of.abs();
    let part = (((x * 0.077_739_44 + 0.000_205_26) * x + 0.232_120_22) * x + 0.277_820_8) * x + 1.0;
    let part = 1.0 / (part * part);
    (1.0 - part * part).copysign(of)
}

fn log(of: f32) -> f32 {
    math::log(of.into()) as f32
}

fn plus(a: Point, b: Point, by: f32) -> Point {
    [a[0] + b[0] * by, a[1] + b[1] * by]
}

fn minus(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn length(of: Point) -> f32 {
    math::hypot(of[0].into(), of[1].into()) as f32
}

/// "Centripetal Catmull-Rom splines": sixteen points for each of a line's.
fn curve(points: &[Point]) -> Vec<Point> {
    let [first, second, ..] = points else {
        return points.to_vec();
    };
    let [.., before, last] = points else {
        unreachable!("there are two")
    };
    let mut all = vec![plus(*first, minus(*first, *second), 1.0)];
    all.extend_from_slice(points);
    all.push(plus(*last, minus(*last, *before), 1.0));
    let mut made = Vec::new();
    for four in all.windows(4) {
        let apart = [0, 1, 2].map(|i| length(minus(four[i + 1], four[i])).sqrt());
        made.push(four[1]);
        let ends = [0.0, apart[0], apart[0] + apart[1]];
        for i in 1..16 {
            let at = apart[0] + i as f32 / 16.0 * apart[1];
            let between =
                |a: Point, b: Point, from: f32, len: f32| plus(a, minus(b, a), (at - from) / len);
            let one = [0, 1, 2].map(|k| between(four[k], four[k + 1], ends[k], apart[k]));
            let two = [0, 1].map(|k| between(one[k], one[k + 1], ends[k], apart[k] + apart[k + 1]));
            made.push(between(two[0], two[1], ends[1], apart[1]));
        }
    }
    made.push(*last);
    made
}

/// Points along a line that lie one apart from each other, each with how much of the line it stands for.
fn apart(points: &[Point]) -> Vec<(Point, f32)> {
    let mut all = vec![(points[0], 1.0)];
    let mut gone = 0.0;
    for two in points.windows(2) {
        let mut at = two[0];
        let step = minus(two[1], two[0]);
        let len = length(step);
        let part = 1.0 / len;
        let step = [step[0] * part, step[1] * part];
        if gone + len >= 1.0 {
            at = plus(at, step, 1.0 - gone);
            all.push((at, 1.0));
            gone -= 1.0;
        }
        gone += len;
        while gone >= 1.0 {
            at = plus(at, step, 1.0);
            all.push((at, 1.0));
            gone -= 1.0;
        }
    }
    if let [_, .., last] = points {
        all.push((*last, gone));
    }
    all
}

impl Spot {
    fn draw(&self, planes: &mut [Plane], y: usize) {
        let [x, reach] = [self.at[0], self.reach];
        let first = (x - reach).round() as usize;
        let last = ((x + reach).round() as usize + 1).min(planes[0].width);
        let down = y as f32 - self.at[1];
        for i in first..last {
            let across = i as f32 - x;
            let far = (across * across + down * down).sqrt() * 0.5;
            let side = |of: f32| error((far + of) * (1.0 / self.sigma));
            let one = side(0.353_553_38) - side(-0.353_553_38);
            let own = 0.25 * self.sigma * self.strength * one * one;
            for (plane, color) in planes.iter_mut().zip(self.colors) {
                plane.row_mut(y)[i] += color * own;
            }
        }
    }
}
