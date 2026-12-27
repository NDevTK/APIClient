//! Gradients: the colour at a point, in numbers of 32 bits as Skia's raster pipeline computes them (`SkGradientBaseShader.cpp` and
//! the stages of `SkRasterPipeline_opts.h`) on a processor that multiplies and adds with one rounding.

use crate::circles::{self, Circles};
use crate::lanes::{Lanes, Once, alone, lanes};
use crate::matrix::{Matrix, NEARLY};
use crate::path::Point;

/// Red, green, blue and alpha, from 0 to 1.
pub type Color = [f32; 4];

#[derive(Clone, PartialEq, Debug)]
pub struct Gradient {
    pub line: Line,
    /// Places between 0 and 1, at least two of them.
    pub stops: Vec<(f32, Color)>,
    pub spread: Spread,
    /// Whether colours are multiplied by their alpha before they are mixed, as CSS has it, or after, as canvas has it.
    pub premultiplied: bool,
    /// What maps its points to those of the item.
    pub matrix: Matrix,
}

/// Along what the colours go.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Line {
    /// From a point to another.
    Linear(Point, Point),
    /// From a point outwards, to a circle of this radius.
    Radial(Point, f32),
    /// From a circle to another, of these middles and radii.
    Circles([Point; 2], [f32; 2]),
    /// Around a point, from the right by the bottom; between two parts of a turn.
    Conic(Point, [f32; 2]),
}

/// What is outside of the stops.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spread {
    Clamp,
    Repeat,
    Mirror,
}

/// A colour as a line: times the place, plus.
type Part = (Color, Color);

enum Ramp {
    /// As many equal parts, and one more for the end where there are several.
    Even(Vec<Part>),
    /// Parts, and where each begins but the first.
    Parts(Vec<f32>, Vec<Part>),
}

/// A gradient ready to be asked for colours in the coordinates of the picture.
pub struct Shades {
    line: Line,
    to_unit: Matrix,
    circles: Option<Circles>,
    spread: Spread,
    ramp: Ramp,
    premultiplies: bool,
    pub is_opaque: bool,
}

/// What a gradient is in a picture.
pub enum Made {
    Shades(Shades),
    /// One colour everywhere.
    Flat(Color),
    Nothing,
}

/// What is no longer than this has no direction.
const SAME: f32 = 1.0 / (1 << 15) as f32;

impl Gradient {
    /// `matrix` maps the item to the picture.
    ///
    /// Residual: one that has no length shows its last colour, also where it repeats. The diff that paints CSS's backgrounds gives
    /// those the average that css-images §3.4 Repeating Gradients has; until then such a one is not of that colour.
    pub fn made(&self, matrix: &Matrix) -> Made {
        let last = self.stops.last().expect("a gradient has stops").1;
        let has_length = match self.line {
            Line::Linear(from, to) => length(from, to) > SAME,
            Line::Radial(_, radius) => radius > SAME,
            Line::Circles(middles, radii) => Circles::new(middles, radii).is_some(),
            Line::Conic(_, [from, to]) => (to - from) * 360.0 > SAME,
        };
        if !has_length {
            return Made::Flat(last);
        }
        let Some(inverse) = matrix.after(&self.matrix).inverse() else {
            return Made::Nothing;
        };
        let premultiplied = |[r, g, b, a]: Color| match self.premultiplied {
            true => [r * a, g * a, b * a, a],
            false => [r, g, b, a],
        };
        let stops = self.stops.iter();
        let stops = stops.map(|(at, color)| (*at, premultiplied(*color)));
        // Between two circles there may be points that have no colour.
        let is_opaque = self.stops.iter().all(|(_, color)| color[3] == 1.0)
            && !matches!(self.line, Line::Circles(..));
        let spread = match self.line {
            Line::Conic(_, [from, to]) if from <= 0.0 && to >= 1.0 => Spread::Clamp,
            _ => self.spread,
        };
        let circles = match self.line {
            Line::Circles(middles, radii) => Circles::new(middles, radii),
            _ => None,
        };
        let own = circles.map_or_else(|| to_unit(self.line), |(_, map)| map);
        Made::Shades(Shades {
            line: self.line,
            to_unit: own.after(&inverse),
            circles: circles.map(|(of, _)| of),
            spread,
            ramp: ramp(stops.collect(), spread),
            premultiplies: !is_opaque && !self.premultiplied,
            is_opaque,
        })
    }
}

fn length(from: Point, to: Point) -> f32 {
    let (x, y) = (to.x - from.x, to.y - from.y);
    (x * x + y * y).sqrt()
}

/// The map after which the place is x, or the distance from the middle, or the angle there.
fn to_unit(line: Line) -> Matrix {
    match line {
        Line::Linear(from, to) => circles::to_axis(from, to),
        Line::Radial(middle, radius) => {
            let by = 1.0 / radius;
            Matrix::scale(by, by).after(&Matrix::shift(-middle.x, -middle.y))
        }
        Line::Circles(..) => unreachable!("these have a map of their own"),
        Line::Conic(middle, _) => Matrix::shift(-middle.x, -middle.y),
    }
}

/// The stops with one at either end, as lines between them.
fn ramp(mut stops: Vec<(f32, Color)>, spread: Spread) -> Ramp {
    let mut before = 0.0;
    for stop in &mut stops {
        stop.0 = stop.0.clamp(before, 1.0);
        before = stop.0;
    }
    if stops[0].0 > 0.0 {
        stops.insert(0, (0.0, stops[0].1));
    }
    if before != 1.0 {
        stops.push((1.0, stops[stops.len() - 1].1));
    }
    let step = stops[1].0;
    let mut steps = stops.windows(2).map(|pair| pair[1].0 - pair[0].0);
    if steps.all(|by| (by - step).abs() <= NEARLY) {
        return even(&stops);
    }
    // Of more than two at one place the first and the last count.
    let mut kept: Vec<(f32, Color)> = Vec::new();
    for same in stops.chunk_by(|a, b| a.0 == b.0) {
        let is_edge = |at: f32| same.len() > 1 && spread != Spread::Clamp && same[0].0 == at;
        if !is_edge(0.0) {
            kept.push(same[0]);
        }
        if same.len() > 1 && !is_edge(1.0) {
            kept.push(same[same.len() - 1]);
        }
    }
    let (mut from, mut to) = (0, kept.len() - 1);
    if kept.len() > 2 {
        // What comes before the first stop and behind the last one has their colours anyway.
        from += usize::from(kept[0].1 == kept[1].1);
        to -= usize::from(kept[to - 1].1 == kept[to].1);
    }
    let flat = |color: Color| ([0.0; 4], color);
    let (mut ats, mut parts) = (Vec::new(), vec![flat(kept[from].1)]);
    for pair in kept[from..=to].windows(2) {
        let [(at, left), (end, right)] = [pair[0], pair[1]];
        let by = 1.0 / (end - at);
        if at < end && by.is_finite() {
            let factor: Color = std::array::from_fn(|i| (right[i] - left[i]) * by);
            let bias = std::array::from_fn(|i| left[i] - factor[i] * at);
            ats.push(at);
            parts.push((factor, bias));
        }
    }
    ats.push(kept[to].0);
    parts.push(flat(kept[to].1));
    Ramp::Parts(ats, parts)
}

fn even(stops: &[(f32, Color)]) -> Ramp {
    let count = (stops.len() - 1) as f32;
    let parts = stops.windows(2).enumerate().map(|(i, pair)| {
        let (left, right) = (pair[0].1, pair[1].1);
        let factor: Color = std::array::from_fn(|i| (right[i] - left[i]) * count);
        let from = i as f32 / count;
        (factor, std::array::from_fn(|i| left[i] - factor[i] * from))
    });
    let mut parts: Vec<Part> = parts.collect();
    if parts.len() > 1 {
        parts.push(([0.0; 4], stops[stops.len() - 1].1));
    }
    Ramp::Even(parts)
}

/// How much of a turn the direction to a point is from the right by the bottom.
#[inline(always)]
fn turn(x: f32, y: f32) -> f32 {
    const PARTS: [f32; 4] = [0.159_121_17, -0.051_853_97, 0.024_761_02, -0.007_054_738_2];
    let (across, down) = (x.abs(), y.abs());
    let slope = across.min(down) / across.max(down);
    let s = slope * slope;
    let mut part = slope * (PARTS[0] + s * (PARTS[1] + s * (PARTS[2] + s * PARTS[3])));
    if across < down {
        part = 0.25 - part;
    }
    if x < 0.0 {
        part = 0.5 - part;
    }
    if y < 0.0 {
        part = 1.0 - part;
    }
    if part.is_nan() { 0.0 } else { part }
}

impl Shades {
    /// The colours in the middle of the pixels from here on, multiplied by their alpha.
    #[inline(always)]
    pub fn colors<const N: usize>(&self, x: i32, y: i32, once: &mut Once) -> [Lanes<N>; 4] {
        let x: Lanes<N> = lanes(|i| (x + i as i32) as f32 + 0.5);
        let (y, m) = (y as f32 + 0.5, &self.to_unit);
        // A coordinate behind the map, of which the part that comes from y is the same for all of them.
        let mut along = |across: f32, down: f32, from: f32| {
            let from = alone(y, down, from);
            match across {
                0.0 => [from; N],
                across => once.fused(&x, &[across; N], &[from; N]),
            }
        };
        let is_shift = m.is_straight() && m.a == 1.0 && m.d == 1.0;
        let across = match is_shift {
            true => lanes(|i| x[i] + m.e),
            false => along(m.a, m.c, m.e),
        };
        let (mut t, mut is_there) = (across, [true; N]);
        if !matches!(self.line, Line::Linear(..)) {
            let down = match is_shift {
                true => [y + m.f; N],
                false => along(m.b, m.d, m.f),
            };
            t = match self.line {
                Line::Circles(..) => {
                    let of = self.circles.as_ref().expect("it has them");
                    let places = of.places(&across, &down);
                    is_there = std::array::from_fn(|i| !places[i].is_nan());
                    lanes(|i| if is_there[i] { places[i] } else { 0.0 })
                }
                Line::Conic(_, [from, to]) => {
                    let by = 1.0 / (to - from);
                    let of = lanes(|i| turn(across[i], down[i]));
                    match by == 1.0 {
                        true => lanes(|i| of[i] + -from),
                        false => once.fused(&of, &[by; N], &[by * -from; N]),
                    }
                }
                _ => lanes(|i| (across[i] * across[i] + down[i] * down[i]).sqrt()),
            };
        }
        let is_even = matches!(self.ramp, Ramp::Even(_));
        t = match self.spread {
            Spread::Clamp if is_even => lanes(|i| t[i].clamp(0.0, 1.0)),
            Spread::Clamp => t,
            Spread::Repeat => lanes(|i| (t[i] - t[i].floor()).clamp(0.0, 1.0)),
            Spread::Mirror => lanes(|i| {
                let whole = ((t[i] - 1.0) * 0.5).floor();
                (t[i] - 1.0 - (whole + whole) - 1.0).abs().clamp(0.0, 1.0)
            }),
        };
        let (mut place, parts) = (
            [0_i32; N],
            match &self.ramp {
                Ramp::Even(parts) | Ramp::Parts(_, parts) => parts,
            },
        );
        match &self.ramp {
            Ramp::Even(parts) if parts.len() > 1 => {
                let count = (parts.len() - 1) as f32;
                for (place, t) in place.iter_mut().zip(t) {
                    *place = (t * count) as i32;
                }
            }
            Ramp::Even(_) => {}
            Ramp::Parts(ats, _) => {
                for at in ats {
                    for (place, t) in place.iter_mut().zip(t) {
                        *place += i32::from(t >= *at);
                    }
                }
            }
        }
        // Pixels beside each other are in one part nearly always.
        let first = &parts[place[0] as usize];
        let is_one = place.iter().fold(0, |all, of| all | (of ^ place[0])) == 0;
        let mut color: [Lanes<N>; 4] = std::array::from_fn(|channel| {
            if channel == 3 && self.is_opaque {
                return [1.0; N];
            }
            let (mut factor, mut bias) = ([first.0[channel]; N], [first.1[channel]; N]);
            if !is_one {
                factor = lanes(|i| parts[place[i] as usize].0[channel]);
                bias = lanes(|i| parts[place[i] as usize].1[channel]);
            }
            once.fused(&t, &factor, &bias)
        });
        if self.premultiplies {
            let alpha = color[3];
            for channel in &mut color[..3] {
                *channel = lanes(|i| channel[i] * alpha[i]);
            }
        }
        if is_there != [true; N] {
            for channel in &mut color {
                *channel = lanes(|i| if is_there[i] { channel[i] } else { 0.0 });
            }
        }
        color
    }
}
