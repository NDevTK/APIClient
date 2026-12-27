//! Whether a point is in a path: `SkPath::contains`, for which one on the line is, unless the line goes back along itself there.

use crate::path::{Path, Piece, Point, Rule};

/// How near a point is on a curve that it is taken to be on it.
const NEAR: f32 = 1.0 / 4096.0;
/// How far along a curve before and behind a point it is looked at for its way there.
const BESIDE: f32 = 1.0 / 1024.0;

/// How often the pieces wind around a point, and which way each goes that it is on.
struct Around {
    point: Point,
    winds: i32,
    on: Vec<Point>,
}

fn between(v: f32, a: f32, b: f32) -> bool {
    a.min(b) <= v && v <= a.max(b)
}

impl Around {
    /// A piece that goes only up or only down, `x` being where it is at the height of the point and which way it goes there.
    fn cross(&mut self, from: Point, to: Point, x: impl FnOnce(f32) -> (f32, Point)) {
        let p = self.point;
        if !between(p.y, from.y, to.y) {
            return;
        }
        if from.y == to.y {
            let is_on = between(p.x, from.x, to.x) && p != to;
            self.on.extend(is_on.then_some(to - from));
            return;
        }
        let (x, way) = x(p.y);
        if (x - p.x).abs() <= NEAR && p != to {
            self.on.push(way);
            return;
        }
        // Its lower end belongs to the next piece.
        if p.y != from.y.max(to.y) && x < p.x {
            self.winds += if from.y < to.y { 1 } else { -1 };
        }
    }

    fn line(&mut self, [a, b]: [Point; 2]) {
        let x = |y: f32| a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x);
        self.cross(a, b, |y| (x(y), b - a));
    }

    /// A curve by where it is at each part of it, cut where its height turns.
    fn curve(&mut self, at: impl Fn(f32) -> Point, turns: impl Iterator<Item = f32>) {
        let turns = turns.filter(|t| *t > 0.0 && *t < 1.0);
        let mut cuts: Vec<f32> = [0.0].into_iter().chain(turns).chain([1.0]).collect();
        cuts.sort_by(f32::total_cmp);
        for part in cuts.windows(2) {
            let (mut low, mut high) = (part[0], part[1]);
            let (from, to) = (at(low), at(high));
            let is_down = from.y < to.y;
            self.cross(from, to, |y| {
                // Each step has half of what is left, as much as a float tells apart.
                for _ in 0..f32::MANTISSA_DIGITS {
                    let middle = (low + high) / 2.0;
                    match (at(middle).y < y) == is_down {
                        true => low = middle,
                        false => high = middle,
                    }
                }
                let t = (low + high) / 2.0;
                let [before, behind] = [(t - BESIDE).max(0.0), (t + BESIDE).min(1.0)].map(&at);
                (at(t).x, behind - before)
            });
        }
    }

    /// Whether it is in for the pieces that it is on. Two that go there and back again are none.
    fn is_on(&self, rule: Rule) -> bool {
        if self.on.len() % 2 == 1 || rule == Rule::EvenOdd {
            return self.on.len() % 2 == 1;
        }
        let mut left: Vec<Point> = Vec::new();
        for way in &self.on {
            let is_back = |of: &Point| {
                let across = of.x * way.y - of.y * way.x;
                across.abs() <= NEAR && of.x * way.x <= 0.0 && of.y * way.y <= 0.0
            };
            match left.iter().position(is_back) {
                Some(at) => {
                    left.swap_remove(at);
                }
                None => left.push(*way),
            }
        }
        !left.is_empty()
    }
}

fn mix(a: Point, b: Point, t: f32) -> Point {
    a + (b - a) * t
}

impl Path {
    pub fn holds(&self, point: Point, rule: Rule) -> bool {
        let mut around = Around {
            point,
            winds: 0,
            on: Vec::new(),
        };
        self.pieces(|piece| match piece {
            Piece::Line(points) => around.line(points),
            Piece::Quadratic([a, b, c]) => {
                let turn = (a.y - b.y) / (a.y - 2.0 * b.y + c.y);
                let at = |t: f32| mix(mix(a, b, t), mix(b, c, t), t);
                around.curve(at, [turn].into_iter());
            }
            Piece::Cubic([a, b, c, d]) => {
                let (p, q, r) = (b.y - a.y, c.y - b.y, d.y - c.y);
                let (square, once) = (p - 2.0 * q + r, 2.0 * (q - p));
                let root = (once * once - 4.0 * square * p).sqrt();
                let turns = match square == 0.0 {
                    true => [-p / once, f32::NAN],
                    false => [-once + root, -once - root].map(|v| v / (2.0 * square)),
                };
                let at = |t: f32| {
                    let (ab, bc, cd) = (mix(a, b, t), mix(b, c, t), mix(c, d, t));
                    mix(mix(ab, bc, t), mix(bc, cd, t), t)
                };
                around.curve(at, turns.into_iter());
            }
        });
        let is_in = match rule {
            Rule::NonZero => around.winds != 0,
            Rule::EvenOdd => around.winds % 2 != 0,
        };
        is_in || around.is_on(rule)
    }
}
