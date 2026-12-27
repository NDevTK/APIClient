//! Parts of ellipses as conics: Skia's `SkPathBuilder.cpp`.

use crate::matrix::{Matrix, NEARLY};
use crate::path::{Path, Point, Rect, Step};
use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI};

/// How an arc goes from where the path is, as an elliptical arc of SVG 2 §9.3.8 says it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Arc {
    pub radii: [f32; 2],
    /// The turn of the ellipse, in degrees.
    pub angle: f32,
    pub is_large: bool,
    pub is_clockwise: bool,
}

/// What is nearly zero is that: SkScalarSinSnapToZero.
fn snapped(v: f32) -> f32 {
    if v.abs() <= NEARLY { 0.0 } else { v }
}

fn sine(v: f32) -> f32 {
    snapped(math::sin(f64::from(v)) as f32)
}

fn cosine(v: f32) -> f32 {
    snapped(math::cos(f64::from(v)) as f32)
}

/// SkMatrix::setRotate.
fn turned(degrees: f32) -> Matrix {
    let angle = degrees * (PI / 180.0);
    let (sine, cosine) = (sine(angle), cosine(angle));
    Matrix {
        a: cosine,
        b: sine,
        c: -sine,
        d: cosine,
        e: 0.0,
        f: 0.0,
    }
}

impl Path {
    pub fn arc_to(&mut self, arc: &Arc, to: Point) {
        let from = self.last().unwrap_or_default();
        let [mut rx, mut ry] = arc.radii.map(f32::abs);
        if rx == 0.0 || ry == 0.0 || from == to {
            return self.line_to(to);
        }
        let half = turned(-arc.angle).map((from - to) * 0.5);
        let scale = half.x * half.x / (rx * rx) + half.y * half.y / (ry * ry);
        if scale > 1.0 {
            (rx, ry) = (rx * scale.sqrt(), ry * scale.sqrt());
        }
        let onto = Matrix::scale(1.0 / rx, 1.0 / ry).after(&turned(-arc.angle));
        let [one, two] = [from, to].map(|p| onto.map(p));
        let across = two - one;
        let mut by = (1.0 / across.squared() - 0.25).max(0.0).sqrt();
        if arc.is_clockwise == arc.is_large {
            by = -by;
        }
        let across = across * by;
        let center = (one + two) * 0.5 + Point::new(-across.y, across.x);
        let [first, last] = [one, two]
            .map(|p| p - center)
            .map(|p| math::atan2(f64::from(p.y), f64::from(p.x)) as f32);
        let mut whole = last - first;
        if whole < 0.0 && arc.is_clockwise {
            whole += PI * 2.0;
        } else if whole > 0.0 && !arc.is_clockwise {
            whole -= PI * 2.0;
        }
        if whole.is_nan() || whole.abs() < PI / 1_000_000.0 {
            return self.line_to(to);
        }
        let back = turned(arc.angle).after(&Matrix::scale(rx, ry));
        let count = (whole / (2.0 * PI / 3.0)).abs().ceil();
        let part = whole / count;
        let slope = math::tan(f64::from(0.5 * part)) as f32;
        if !slope.is_finite() {
            return;
        }
        let weight = (0.5 + math::cos(f64::from(part)) as f32 * 0.5).sqrt();
        let is_whole = (FRAC_PI_2 - part.abs()).abs() <= NEARLY
            && [rx, ry, to.x, to.y].iter().all(|v| *v == v.floor());
        let mut angle = first;
        for _ in 0..count as usize {
            angle += part;
            let (sine, cosine) = (sine(angle), cosine(angle));
            let end = Point::new(cosine, sine) + center;
            let control = Point::new(end.x + slope * sine, end.y - slope * cosine);
            let points = [control, end].map(|p| back.map(p));
            let points = match is_whole {
                true => points.map(|p| Point::new((p.x + 0.5).floor(), (p.y + 0.5).floor())),
                false => points,
            };
            self.go(Step::Conic(points, weight));
        }
        self.set_last(to);
    }

    /// Adds the ellipse that fills a rectangle.
    pub fn add_oval(&mut self, of: Rect) {
        let was_empty = self.steps().is_empty();
        let (x, y) = ((of.left + of.right) * 0.5, (of.top + of.bottom) * 0.5);
        self.move_to(Point::new(of.right, y));
        for [control, to] in [
            [(of.right, of.bottom), (x, of.bottom)],
            [(of.left, of.bottom), (of.left, y)],
            [(of.left, of.top), (x, of.top)],
            [(of.right, of.top), (of.right, y)],
        ] {
            let points = [control, to].map(|(x, y)| Point::new(x, y));
            self.go(Step::Conic(points, FRAC_1_SQRT_2));
        }
        self.close();
        self.is_known_convex = was_empty;
    }
}
