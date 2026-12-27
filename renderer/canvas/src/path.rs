//! HTML §4.12.5.1.6 Building paths, as Blink's `CanvasPath` and `Path` do it over Skia's: a point is of single floats, and an arc is of
//! conics.

use crate::arcs::along;
use raster::matrix::Matrix;
use raster::path::{Path, Point, Rect, Step};
use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI};

const WHOLE: f32 = 2.0 * PI;

/// "Ensure there is a subpath".
fn ensure(path: &mut Path, at: Point) {
    if path.steps().is_empty() {
        path.move_to(at);
    }
}

pub fn line_to(path: &mut Path, to: Point) {
    match path.steps().is_empty() {
        true => path.move_to(to),
        false => path.line_to(to),
    }
}

pub fn quadratic_to(path: &mut Path, points: [Point; 2]) {
    ensure(path, points[0]);
    path.go(Step::Quadratic(points));
}

pub fn cubic_to(path: &mut Path, points: [Point; 3]) {
    ensure(path, points[0]);
    path.go(Step::Cubic(points));
}

/// `arcTo()`: Blink's `Path::AddArcTo`, which is `SkPath::arcTo` of a corner.
pub fn corner_to(path: &mut Path, [corner, to]: [Point; 2], radius: f32) {
    let Some(from) = path.last() else {
        return path.move_to(corner);
    };
    if corner == from || corner == to || radius == 0.0 {
        return path.line_to(corner);
    }
    let way = |from: Point, to: Point| {
        let (x, y) = (f64::from(to.x - from.x), f64::from(to.y - from.y));
        let by = 1.0 / (x * x + y * y).sqrt();
        [x * by, y * by]
    };
    let (before, after) = (way(from, corner), way(corner, to));
    let cosine = before[0] * after[0] + before[1] * after[1];
    let sine = before[0] * after[1] - before[1] * after[0];
    let is_finite = before.iter().chain(&after).all(|v| v.is_finite());
    if !is_finite || (sine as f32).abs() <= 1.0 / 4096.0 {
        return path.line_to(corner);
    }
    let far = ((f64::from(radius) * (1.0 - cosine) / sine) as f32).abs();
    path.line_to(Point::new(
        (f64::from(corner.x) - f64::from(far) * before[0]) as f32,
        (f64::from(corner.y) - f64::from(far) * before[1]) as f32,
    ));
    let [x, y] = after.map(|v| f64::from(v as f32));
    let by = f64::from(far) / (x * x + y * y).sqrt();
    let end = Point::new(corner.x + (x * by) as f32, corner.y + (y * by) as f32);
    let weight = (0.5 + cosine * 0.5) as f32;
    path.go(Step::Conic([corner, end], weight.sqrt()));
}

pub fn rect(path: &mut Path, [x, y, width, height]: [f32; 4]) {
    if width == 0.0 && height == 0.0 {
        return path.move_to(Point::new(x, y));
    }
    path.add_rect(Rect::new(x, y, x + width, y + height));
}

/// The part of an ellipse that `arc()` and `ellipse()` add.
#[derive(Clone, Copy, Debug)]
pub struct Ellipse {
    pub middle: Point,
    pub radii: [f32; 2],
    /// How it is turned, in radians.
    pub turn: f32,
    pub from: f32,
    pub to: f32,
    pub is_backwards: bool,
}

impl Ellipse {
    /// Blink's CanonicalizeAngle and AdjustEndAngle: a beginning on the first round, and an end at most a round from there.
    fn angles(&self) -> [f32; 2] {
        let mut start = self.from % WHOLE;
        if start < 0.0 {
            start += WHOLE;
            if start >= WHOLE {
                start -= WHOLE;
            }
        }
        let end = self.to + (start - self.from);
        let end = match self.is_backwards {
            false if end - start >= WHOLE => start + WHOLE,
            true if start - end >= WHOLE => start - WHOLE,
            false if start > end => start + (WHOLE - (start - end) % WHOLE),
            true if start < end => start - (WHOLE - (end - start) % WHOLE),
            _ => end,
        };
        [start, end]
    }

    pub fn add_to(&self, path: &mut Path) {
        let [start, end] = self.angles();
        let [x, y] = self.radii;
        let turn = Matrix {
            a: math::cos(f64::from(self.turn)) as f32,
            b: math::sin(f64::from(self.turn)) as f32,
            c: -math::sin(f64::from(self.turn)) as f32,
            d: math::cos(f64::from(self.turn)) as f32,
            e: self.middle.x,
            f: self.middle.y,
        };
        if x == 0.0 || y == 0.0 || start == end {
            return self.flat(path, &turn, [start, end]);
        }
        if self.turn == 0.0 {
            let (left, top) = (self.middle.x - x, self.middle.y - y);
            let of = Rect::new(left, top, self.middle.x + x, self.middle.y + y);
            return add(path, of, [start, end]);
        }
        let Some(back) = turn.inverse() else {
            return;
        };
        let mut own = path.mapped(&back);
        add(&mut own, Rect::new(-x, -y, x, y), [start, end]);
        *path = own.mapped(&turn);
    }

    /// Blink's DegenerateEllipse: one that is a line or a point goes from quarter to quarter.
    fn flat(&self, path: &mut Path, turn: &Matrix, [start, end]: [f32; 2]) {
        let [x, y] = self.radii;
        let mut to = |angle: f32| {
            let angle = f64::from(angle);
            let at = Point::new(x * math::cos(angle) as f32, y * math::sin(angle) as f32);
            line_to(path, turn.map(at));
        };
        to(start);
        if x == 0.0 && y == 0.0 || start == end {
            return;
        }
        let mut angle = start - start % FRAC_PI_2;
        match self.is_backwards {
            false => {
                angle += FRAC_PI_2;
                while angle < end {
                    to(angle);
                    angle += FRAC_PI_2;
                }
            }
            true => {
                while angle > end {
                    to(angle);
                    angle -= FRAC_PI_2;
                }
            }
        }
        to(end);
    }
}

/// Blink's `Path::AddEllipse`, which goes around in two halves.
fn add(path: &mut Path, oval: Rect, [start, end]: [f32; 2]) {
    let first = start * 180.0 / PI;
    let sweep = (end - start) * 180.0 / PI;
    let half = match sweep {
        _ if (sweep - 360.0).abs() <= 1.0 / 4096.0 => 180.0,
        _ if (sweep + 360.0).abs() <= 1.0 / 4096.0 => -180.0,
        _ => return along(path, oval, first, sweep),
    };
    along(path, oval, first, half);
    along(path, oval, first + half, half);
}

/// `roundRect()`: a rectangle with the radii of its corners, from the upper left one on in the order of a clock.
pub fn round_rect(path: &mut Path, [x, y, width, height]: [f32; 4], mut radii: [[f32; 2]; 4]) {
    let (left, right) = (x.min(x + width), x.max(x + width));
    let (top, bottom) = (y.min(y + height), y.max(y + height));
    // A side that goes backwards has its corners change places.
    let is_clockwise = (width < 0.0) == (height < 0.0);
    if width < 0.0 {
        radii = [radii[1], radii[0], radii[3], radii[2]];
    }
    if height < 0.0 {
        radii = [radii[3], radii[2], radii[1], radii[0]];
    }
    let sides = [right - left, bottom - top];
    let sum =
        |a: usize, b: usize, axis: usize| f64::from(radii[a][axis]) + f64::from(radii[b][axis]);
    let sums = [sum(0, 1, 0), sum(1, 2, 1), sum(3, 2, 0), sum(0, 3, 1)];
    let by = sums.iter().enumerate().fold(1.0f64, |by, (at, sum)| {
        let side = f64::from(sides[at % 2]);
        if *sum > side { by.min(side / sum) } else { by }
    });
    if by < 1.0 {
        radii = radii.map(|radii| radii.map(|v| (f64::from(v) * by) as f32));
    }
    if radii.as_flattened().iter().all(|v| *v == 0.0) {
        path.move_to(Point::new(left, top));
        let corners = [(right, top), (right, bottom), (left, bottom)];
        let mut corners = corners.map(|(x, y)| Point::new(x, y));
        if !is_clockwise {
            corners.reverse();
        }
        corners.into_iter().for_each(|to| path.line_to(to));
        return path.close();
    }
    let [upper_left, upper_right, lower_right, lower_left] = radii;
    // Of each corner where its side ends, the corner itself, and where the next one begins.
    let corners = [
        [
            (left, top + upper_left[1]),
            (left, top),
            (left + upper_left[0], top),
        ],
        [
            (right - upper_right[0], top),
            (right, top),
            (right, top + upper_right[1]),
        ],
        [
            (right, bottom - lower_right[1]),
            (right, bottom),
            (right - lower_right[0], bottom),
        ],
        [
            (left + lower_left[0], bottom),
            (left, bottom),
            (left, bottom - lower_left[1]),
        ],
    ];
    let mut corners = corners.map(|points| points.map(|(x, y)| Point::new(x, y)));
    if is_clockwise {
        path.move_to(corners[0][2]);
        corners.rotate_left(1);
    } else {
        path.move_to(corners[0][0]);
        corners.reverse();
        corners.iter_mut().for_each(|points| points.reverse());
    }
    for [from, corner, to] in corners {
        path.line_to(from);
        path.go(Step::Conic([corner, to], FRAC_1_SQRT_2));
    }
    path.close();
}
