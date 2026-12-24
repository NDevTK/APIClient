//! Pieces cut to the area that is drawn: Skia's `SkEdgeClipper.cpp` and `SkLineClipper.cpp`. What is left of the area becomes a
//! line down its left side, since the shape is inside behind it. What is right of it goes, unless the shape is convex, whose
//! filling needs its right edge.

use crate::curve::{
    halves_of_cubic, halves_of_quadratic, turns_of_cubic, turns_of_quadratic, unit_roots,
};
use crate::matrix::NEARLY;
use crate::path::{Piece, Point, Rect};

pub struct Cut<'g> {
    pub to: Rect,
    pub keeps_right: bool,
    pub give: &'g mut dyn FnMut(Piece),
}

/// Curves are not cut whose points lie beyond this, since their numbers do not hold.
const FAR: f32 = (1 << 22) as f32;

fn pinned(v: f64, a: f64, b: f64) -> f64 {
    v.max(a.min(b)).min(a.max(b))
}

fn x_at([a, b]: [Point; 2], y: f32) -> f32 {
    let [ax, ay, bx, by] = [a.x, a.y, b.x, b.y].map(f64::from);
    if (b.y - a.y).abs() <= NEARLY {
        return ((ax + bx) * 0.5) as f32;
    }
    pinned(ax + (f64::from(y) - ay) * (bx - ax) / (by - ay), ax, bx) as f32
}

fn y_at([a, b]: [Point; 2], x: f32) -> f32 {
    let [ax, ay, bx, by] = [a.x, a.y, b.x, b.y].map(f64::from);
    if (b.x - a.x).abs() <= NEARLY {
        return ((ay + by) * 0.5) as f32;
    }
    let y = (ay + (f64::from(x) - ax) * (by - ay) / (bx - ax)) as f32;
    y.max(a.y.min(b.y)).min(a.y.max(b.y))
}

impl Cut<'_> {
    pub fn line(&mut self, p: [Point; 2]) {
        let to = self.to;
        let (upper, lower) = if p[0].y < p[1].y { (0, 1) } else { (1, 0) };
        if p[lower].y <= to.top || p[upper].y >= to.bottom {
            return;
        }
        let mut q = p;
        if p[upper].y < to.top {
            q[upper] = Point::new(x_at(p, to.top), to.top);
        }
        if p[lower].y > to.bottom {
            q[lower] = Point::new(x_at(p, to.bottom), to.bottom);
        }
        let (left, right) = if p[0].x < p[1].x { (0, 1) } else { (1, 0) };
        if q[right].x <= to.left {
            return self.upright(to.left, q[0].y, q[1].y);
        }
        if q[left].x >= to.right {
            if self.keeps_right {
                self.upright(to.right, q[0].y, q[1].y);
            }
            return;
        }
        let mut points = Vec::with_capacity(4);
        if q[left].x < to.left {
            points.push(Point::new(to.left, q[left].y));
            points.push(Point::new(to.left, y_at(q, to.left)));
        } else {
            points.push(q[left]);
        }
        if q[right].x > to.right {
            points.push(Point::new(to.right, y_at(q, to.right)));
            points.push(Point::new(to.right, q[right].y));
        } else {
            points.push(q[right]);
        }
        if left == 1 {
            points.reverse();
        }
        for p in points.windows(2) {
            (self.give)(Piece::Line([p[0], p[1]]));
        }
    }

    fn upright(&mut self, x: f32, from: f32, to: f32) {
        (self.give)(Piece::Line([Point::new(x, from), Point::new(x, to)]));
    }

    /// A line down a side of the area in the place of a curve that goes from the upper to the lower y, or back.
    fn beside(&mut self, x: f32, [upper, lower]: [f32; 2], is_back: bool) {
        match is_back {
            true => self.upright(x, lower, upper),
            false => self.upright(x, upper, lower),
        }
    }

    pub fn quadratic(&mut self, p: [Point; 3]) {
        if self.is_past(&p) {
            return;
        }
        turns_of_quadratic(p, |p| {
            turns_of_quadratic(p.map(Point::turned), |p| {
                self.even_quadratic(p.map(Point::turned))
            });
        });
    }

    /// Whether it lies above or below.
    fn is_past(&self, p: &[Point]) -> bool {
        p.iter().all(|p| p.y <= self.to.top) || p.iter().all(|p| p.y >= self.to.bottom)
    }

    /// One that turns in neither direction.
    fn even_quadratic(&mut self, mut p: [Point; 3]) {
        let to = self.to;
        let mut is_back = p[0].y > p[2].y;
        if is_back {
            p.reverse();
        }
        if p[2].y <= to.top || p[0].y >= to.bottom {
            return;
        }
        if p[0].y < to.top {
            match root_of_quadratic(p.map(|p| p.y), to.top) {
                Some(t) => {
                    let q = halves_of_quadratic(p, t);
                    p = [
                        Point::new(q[2].x, to.top),
                        Point::new(q[3].x, q[3].y.max(to.top)),
                        p[2],
                    ];
                }
                None => p.iter_mut().for_each(|p| p.y = p.y.max(to.top)),
            }
        }
        if p[2].y > to.bottom {
            match root_of_quadratic(p.map(|p| p.y), to.bottom) {
                Some(t) => {
                    let q = halves_of_quadratic(p, t);
                    p = [
                        p[0],
                        Point::new(q[1].x, q[1].y.min(to.bottom)),
                        Point::new(q[2].x, to.bottom),
                    ];
                }
                None => p.iter_mut().for_each(|p| p.y = p.y.min(to.bottom)),
            }
        }
        if p[0].x > p[2].x {
            p.reverse();
            is_back = !is_back;
        }
        if p[2].x <= to.left {
            return self.beside(to.left, [p[0].y, p[2].y], is_back);
        }
        if p[0].x >= to.right {
            if self.keeps_right {
                self.beside(to.right, [p[0].y, p[2].y], is_back);
            }
            return;
        }
        if p[0].x < to.left {
            let Some(t) = root_of_quadratic(p.map(|p| p.x), to.left) else {
                return self.beside(to.left, [p[0].y, p[2].y], is_back);
            };
            let q = halves_of_quadratic(p, t);
            self.beside(to.left, [q[0].y, q[2].y], is_back);
            p = [
                Point::new(to.left, q[2].y),
                Point::new(q[3].x.max(to.left), q[3].y),
                p[2],
            ];
        }
        let mut beside = None;
        if p[2].x > to.right {
            if let Some(t) = root_of_quadratic(p.map(|p| p.x), to.right) {
                let q = halves_of_quadratic(p, t);
                beside = Some([q[2].y, q[4].y]);
                p = [
                    q[0],
                    Point::new(q[1].x.min(to.right), q[1].y),
                    Point::new(to.right, q[2].y),
                ];
            } else {
                p[1].x = p[1].x.min(to.right);
                p[2].x = p[2].x.min(to.right);
            }
        }
        if is_back {
            p.reverse();
        }
        (self.give)(Piece::Quadratic(p));
        if let Some(y) = beside {
            self.beside(to.right, y, is_back);
        }
    }

    pub fn cubic(&mut self, p: [Point; 4]) {
        if self.is_past(&p) {
            return;
        }
        if p.iter().any(|p| p.x.abs() > FAR || p.y.abs() > FAR) {
            return self.line([p[0], p[3]]);
        }
        turns_of_cubic(p, |p| {
            turns_of_cubic(p.map(Point::turned), |p| {
                self.even_cubic(p.map(Point::turned))
            });
        });
    }

    fn even_cubic(&mut self, mut p: [Point; 4]) {
        let to = self.to;
        let mut is_back = p[0].y > p[3].y;
        if is_back {
            p.reverse();
        }
        if p[3].y <= to.top || p[0].y >= to.bottom {
            return;
        }
        if p[0].y < to.top {
            let q = cubic_cut(p, to.top, |p| p.y);
            p = [
                Point::new(q[3].x, to.top),
                Point::new(q[4].x, q[4].y.max(to.top)),
                q[5],
                p[3],
            ];
        }
        if p[3].y > to.bottom {
            let q = cubic_cut(p, to.bottom, |p| p.y);
            let last = Point::new(q[2].x, q[2].y.min(to.bottom));
            p = [p[0], q[1], last, Point::new(q[3].x, to.bottom)];
        }
        if p[0].x > p[3].x {
            p.reverse();
            is_back = !is_back;
        }
        if p[3].x <= to.left {
            return self.beside(to.left, [p[0].y, p[3].y], is_back);
        }
        if p[0].x >= to.right {
            if self.keeps_right {
                self.beside(to.right, [p[0].y, p[3].y], is_back);
            }
            return;
        }
        if p[0].x < to.left {
            let q = cubic_cut(p, to.left, |p| p.x);
            self.beside(to.left, [q[0].y, q[3].y], is_back);
            p = [
                Point::new(to.left, q[3].y),
                Point::new(q[4].x.max(to.left), q[4].y),
                q[5],
                p[3],
            ];
        }
        let mut beside = None;
        if p[3].x > to.right {
            let q = cubic_cut(p, to.right, |p| p.x);
            beside = Some([q[3].y, q[6].y]);
            let last = Point::new(q[2].x.min(to.right), q[2].y);
            p = [q[0], q[1], last, Point::new(to.right, q[3].y)];
        }
        if is_back {
            p.reverse();
        }
        (self.give)(Piece::Cubic(p));
        if let Some(y) = beside {
            self.beside(to.right, y, is_back);
        }
    }
}

/// Where a quadratic curve that does not turn has the value.
fn root_of_quadratic([a, b, c]: [f32; 3], at: f32) -> Option<f32> {
    let (count, roots) = unit_roots(a - b - b + c, 2.0 * (b - a), a - at);
    (count > 0).then_some(roots[0])
}

/// A cubic curve that does not turn along an axis, cut where it has the value there. Skia finds the place with the C library's
/// cosine; here it is halved to until the numbers do not change.
fn cubic_cut(p: [Point; 4], at: f32, axis: fn(&Point) -> f32) -> [Point; 7] {
    let [a, b, c, d] = p.map(|p| f64::from(axis(&p)));
    let is_down = a > d;
    let (mut from, mut to) = (0.0, 1.0);
    let t = loop {
        let t = (from + to) * 0.5;
        if t <= from || t >= to {
            break t;
        }
        let s = 1.0 - t;
        let v = a * s * s * s + 3.0 * b * s * s * t + 3.0 * c * s * t * t + d * t * t * t;
        if (v < f64::from(at)) != is_down {
            from = t;
        } else {
            to = t;
        }
    };
    halves_of_cubic(p, t)
}
