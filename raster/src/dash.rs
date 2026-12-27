//! Lines of dashes: the parts of a path by how far along it they are, as Skia's `SkContourMeasure.cpp` finds them and `SkDashPath.cpp`
//! takes them.
//!
//! Residual. Not covered: how the corner of a rectangle whose first and last dash meet there is covered where the dashes have round or
//! square ends, which is off by up to 48 of 255. The next diff builds: what Skia's stroker makes of it, measured. Absence shows as: a
//! darker or a lighter pixel at that corner of a dashed frame.

use crate::bend::Curve;
use crate::curve::{cut_cubic, halves_of_quadratic};
use crate::path::{Path, Point, Step};

/// Skia draws no dashes of a line that has more of them.
const MOST: f32 = 1_000_000.0;

/// All of a curve, in the parts that Skia counts with.
const WHOLE: u32 = 0x3FFF_FFFF;

/// How far a curve may be off the line between two of its points, for a path that is as large on the screen as it is.
const OFF: f32 = 0.5;

#[derive(Clone, Copy)]
enum Part {
    Line([Point; 2]),
    Curve(Curve),
}

/// A place on a contour.
#[derive(Clone, Copy)]
struct Mark {
    /// How far it is there along the contour.
    distance: f32,
    /// The number of the part, and where on it.
    part: usize,
    at: u32,
}

/// A contour with its length.
#[derive(Default)]
struct Contour {
    parts: Vec<Part>,
    marks: Vec<Mark>,
    length: f32,
    is_closed: bool,
    /// How much larger the path is on the screen.
    scale: f32,
}

fn long(from: Point, to: Point) -> f32 {
    let (x, y) = (to.x - from.x, to.y - from.y);
    let sum = x * x + y * y;
    match sum.is_finite() {
        true => sum.sqrt(),
        false => {
            let (x, y) = (f64::from(x), f64::from(y));
            (x * x + y * y).sqrt() as f32
        }
    }
}

fn between(a: Point, b: Point, t: f32) -> Point {
    a + (b - a) * t
}

fn share(at: u32) -> f32 {
    // WHOLE as a float is a power of two.
    at as f32 * (1.0 / (1 << 30) as f32)
}

impl Contour {
    fn mark(&mut self, length: f32, at: u32) {
        let before = self.length;
        self.length += length;
        if self.length > before {
            let (distance, part) = (self.length, self.parts.len());
            self.marks.push(Mark { distance, part, at });
        }
    }

    fn line(&mut self, from: Point, to: Point) {
        let before = self.length;
        self.mark(long(from, to), WHOLE);
        if self.length > before {
            self.parts.push(Part::Line([from, to]));
        }
    }

    fn is_far(&self, p: Point, from: Point) -> bool {
        (p.x - from.x).abs().max((p.y - from.y).abs()) > OFF * (1.0 / self.scale)
    }

    /// Marks a curve so often that the lines between the marks are nearly it. Each half of it is again a curve of its own; a conic is
    /// asked where it is instead.
    fn curve(&mut self, whole: Curve) {
        let before = self.length;
        let mut open = vec![(whole, 0, WHOLE)];
        while let Some((curve, from, to)) = open.pop() {
            let half = u32::midpoint(from, to);
            let is_big = (to - from) >> 10 != 0;
            let (first, last, halves) = match curve {
                Curve::Quadratic(p) => {
                    let middle = p[1] * 0.5 - (p[0] + p[2]) * 0.25;
                    let bends = self.is_far(middle, Point::default());
                    let halves = (is_big && bends).then(|| {
                        let [a, b, c, d, e] = halves_of_quadratic(p, 0.5);
                        [[a, b, c], [c, d, e]].map(Curve::Quadratic)
                    });
                    (p[0], p[2], halves)
                }
                Curve::Cubic(p) => {
                    let bends = self.is_far(p[1], between(p[0], p[3], 1.0 / 3.0))
                        || self.is_far(p[2], between(p[0], p[3], 2.0 / 3.0));
                    let halves = (is_big && bends).then(|| {
                        let [a, b, c, d, e, f, g] = cut_cubic(p, 0.5);
                        [[a, b, c, d], [d, e, f, g]].map(Curve::Cubic)
                    });
                    (p[0], p[3], halves)
                }
                Curve::Conic(..) => {
                    let [first, middle, last] = [from, half, to].map(|at| whole.at(share(at)));
                    let bends = self.is_far(middle, (first + last) * 0.5);
                    (first, last, (is_big && bends).then_some([curve; 2]))
                }
            };
            match halves {
                Some([one, two]) => open.extend([(two, half, to), (one, from, half)]),
                None => self.mark(long(first, last), to),
            }
        }
        if self.length > before {
            self.parts.push(Part::Curve(whole));
        }
    }

    /// The part of the contour that is so far along it, and where on that.
    fn at(&self, distance: f32) -> (usize, f32) {
        let next = self.marks.partition_point(|mark| mark.distance < distance);
        let next = next.min(self.marks.len() - 1);
        let mark = self.marks[next];
        let before = next.checked_sub(1).map(|at| self.marks[at]);
        let (mut from, far) = (0.0, before.map_or(0.0, |before| before.distance));
        if let Some(before) = before.filter(|before| before.part == mark.part) {
            from = share(before.at);
        }
        let by = (distance - far) / (mark.distance - far);
        (mark.part, from + (share(mark.at) - from) * by)
    }

    /// Adds what lies between two distances. `begins`: as a contour of its own.
    fn put(&self, from: f32, to: f32, begins: bool, path: &mut Path) {
        let (from, to) = (from.max(0.0), to.min(self.length));
        if from.is_nan() || to.is_nan() || from > to || self.marks.is_empty() {
            return;
        }
        let ((first, mut start), (last, stop)) = (self.at(from), self.at(to));
        if begins {
            path.move_to(match self.parts[first] {
                Part::Line([a, b]) => between(a, b, start),
                Part::Curve(curve) => curve.at(start),
            });
        }
        for part in self.parts.iter().take(last).skip(first) {
            part.put(start, 1.0, path);
            start = 0.0;
        }
        self.parts[last].put(start, stop, path);
    }
}

impl Part {
    fn put(self, from: f32, to: f32, path: &mut Path) {
        if from == to {
            // Something is there all the same, so that a cap may be drawn.
            if let Some(last) = path.last() {
                path.line_to(last);
            }
            return;
        }
        // Where the end lies on what is behind the beginning.
        let rest = (to - from) / (1.0 - from);
        path.go(match self {
            Part::Line([a, b]) => Step::Line(if to == 1.0 { b } else { between(a, b, to) }),
            Part::Curve(Curve::Quadratic(p)) => {
                let [mut a, mut b, mut c] = p;
                if from != 0.0 {
                    [_, _, a, b, c] = halves_of_quadratic(p, from);
                }
                if to != 1.0 {
                    [_, b, c, ..] = halves_of_quadratic([a, b, c], rest);
                }
                Step::Quadratic([b, c])
            }
            Part::Curve(Curve::Conic(p, weight)) => {
                let (p, weight) = match from == 0.0 && to == 1.0 {
                    true => (p, weight),
                    false => part_of_conic(p, weight, from, to),
                };
                Step::Conic([p[1], p[2]], weight)
            }
            Part::Curve(Curve::Cubic(p)) => {
                let [_, b, c, d] = match (from == 0.0, to == 1.0) {
                    (true, true) => p,
                    (true, false) => {
                        let [a, b, c, d, ..] = cut_cubic(p, to);
                        [a, b, c, d]
                    }
                    (false, true) => {
                        let [.., d, e, f, g] = cut_cubic(p, from);
                        [d, e, f, g]
                    }
                    (false, false) => {
                        let [.., d, e, f, g] = cut_cubic(p, from);
                        let [a, b, c, d, ..] = cut_cubic([d, e, f, g], rest);
                        [a, b, c, d]
                    }
                };
                Step::Cubic([b, c, d])
            }
        });
    }
}

/// SkConic::chopAt of two places.
fn part_of_conic([a, b, c]: [Point; 3], weight: f32, from: f32, to: f32) -> ([Point; 3], f32) {
    let weighed = b * weight;
    let over = |t: f32| {
        let of = |a: f32, b: f32, c: f32| ((c - 2.0 * b + a) * t + 2.0 * (b - a)) * t + a;
        let x = of(a.x, weighed.x, c.x);
        (Point::new(x, of(a.y, weighed.y, c.y)), of(1.0, weight, 1.0))
    };
    let [(first, one), (middle, half), (last, two)] = [from, (from + to) * 0.5, to].map(over);
    let control = middle * 2.0 - (first + last) * 0.5;
    let under = half * 2.0 - (one + two) * 0.5;
    let points = [
        first * (1.0 / one),
        control * (1.0 / under),
        last * (1.0 / two),
    ];
    (points, under / (one * two).sqrt())
}

/// Where the dashes begin: the number of the first length, and how much of it is left. SkDashPath::CalcDashParameters.
fn begin(lengths: &[f32], shift: f32) -> (usize, f32) {
    let all: f32 = lengths.iter().sum();
    let mut shift = match shift {
        _ if shift < 0.0 => {
            let back = if -shift > all { -shift % all } else { -shift };
            if all - back == all { 0.0 } else { all - back }
        }
        _ if shift >= all => shift % all,
        _ => shift,
    };
    for (at, length) in lengths.iter().enumerate() {
        if shift > *length || shift == *length && *length != 0.0 {
            shift -= length;
        } else {
            return (at, length - shift);
        }
    }
    (0, lengths[0])
}

impl Path {
    /// How long it is. `scale`: as for `dashed`.
    pub fn length(&self, scale: f32) -> f32 {
        self.contours(scale)
            .iter()
            .map(|contour| contour.length)
            .sum()
    }

    /// The point that is so far along it: its first or its last for one that is not on it, and none where it has no length.
    pub fn point_at(&self, distance: f32, scale: f32) -> Option<Point> {
        let all = self.contours(scale);
        let mut left = distance.max(0.0);
        let last = all.len().checked_sub(1)?;
        for (i, contour) in all.iter().enumerate() {
            if left <= contour.length || i == last {
                let (part, at) = contour.at(left.min(contour.length));
                return Some(match contour.parts[part] {
                    Part::Line([a, b]) => between(a, b, at),
                    Part::Curve(curve) => curve.at(at),
                });
            }
            left -= contour.length;
        }
        None
    }

    /// The dashes along the path: by turns a length that is drawn and one that is not, an even count of them that come to something,
    /// from `shift` on. `scale`: how much larger the path is on the screen.
    pub fn dashed(&self, lengths: &[f32], shift: f32, scale: f32) -> Path {
        debug_assert!(lengths.len().is_multiple_of(2), "each is followed by a gap");
        let mut path = Path::new();
        let all: f32 = lengths.iter().sum();
        if all.is_nan() || all <= 0.0 || all.is_infinite() {
            return self.clone();
        }
        let (first, left) = begin(lengths, shift);
        let mut count = 0.0;
        for contour in self.contours(scale) {
            count += contour.length * (lengths.len() / 2) as f32 / all;
            if count > MOST {
                return Path::new();
            }
            // Whether the dash that a closed contour begins with goes on where the contour ends.
            let mut waits = contour.is_closed;
            let mut has_last = false;
            let (mut at, mut far, mut length) = (first, 0.0f64, f64::from(left));
            while far < f64::from(contour.length) {
                has_last = at.is_multiple_of(2) && !waits;
                if has_last {
                    contour.put(far as f32, (far + length) as f32, true, &mut path);
                }
                far += length;
                waits = false;
                at = (at + 1) % lengths.len();
                length = f64::from(lengths[at]);
            }
            if contour.is_closed && first.is_multiple_of(2) {
                contour.put(0.0, left, !has_last, &mut path);
                // Where that joins them on a rectangle, Chrome 159 has a dot as well, which shows if the dashes have ends.
                if has_last && self.as_rect().is_some() {
                    let corner = self.steps()[0].points()[0];
                    path.move_to(corner);
                    path.line_to(corner);
                }
            }
        }
        path
    }

    /// Those that have a length.
    fn contours(&self, scale: f32) -> Vec<Contour> {
        let mut all = Vec::new();
        let new = || Contour {
            scale,
            ..Contour::default()
        };
        let (mut contour, mut from, mut at) = (new(), Point::default(), Point::default());
        let mut done = |contour: &mut Contour| {
            let contour = std::mem::replace(contour, new());
            if contour.length > 0.0 && contour.length.is_finite() {
                all.push(contour);
            }
        };
        for step in self.steps() {
            match *step {
                Step::Move(p) => {
                    done(&mut contour);
                    (from, at) = (p, p);
                }
                Step::Line(p) => {
                    contour.line(at, p);
                    at = p;
                }
                Step::Quadratic([p, q]) => {
                    contour.curve(Curve::Quadratic([at, p, q]));
                    at = q;
                }
                Step::Conic([p, q], weight) => {
                    contour.curve(Curve::Conic([at, p, q], weight));
                    at = q;
                }
                Step::Cubic([p, q, r]) => {
                    contour.curve(Curve::Cubic([at, p, q, r]));
                    at = r;
                }
                Step::Close => {
                    contour.line(at, from);
                    contour.is_closed = true;
                    at = from;
                    done(&mut contour);
                }
            }
        }
        done(&mut contour);
        all
    }
}
