//! Shapes without smoothed edges: each pixel whose middle is within is all of it, `SkScan::FillPath` with `SkEdge`.
//!
//! Residual. Not covered: `SkQuadraticEdge` and `SkCubicEdge`, whose lines along a curve go by differences in whole numbers: here they go from
//! point to point of it. The next diff builds: those two. Absence shows as: a pixel at the edge of a sharp circle that is there or not.

use crate::path::{Area, Path, Point, Rule, Step};
use crate::rows::Sink;

/// A coordinate in the 64ths of a pixel that an edge has.
fn sixtyfourth(v: f32) -> f64 {
    (f64::from(v) * 64.0).round_ties_even() / 64.0
}

/// The pixel from whose middle on something is.
fn round(v: f64) -> i32 {
    (v + 0.5).floor().clamp(-1e9, 1e9) as i32
}

/// Goes down, over the rows whose middles are between its ends.
struct Edge {
    rows: [i32; 2],
    /// Where it is on the middle of its first row, and how much further on the next, in 2^16ths of a pixel.
    x: i64,
    slope: i64,
    winds: i32,
}

impl Edge {
    fn new(from: Point, to: Point, area: Area) -> Option<Edge> {
        let (mut from, mut to, mut winds) = (from, to, 1);
        if from.y > to.y {
            (from, to, winds) = (to, from, -1);
        }
        // SkEdge::setLine: ends in 64ths of a pixel, cut.
        let whole = |v: f32| (v * 64.0).clamp(-1e12, 1e12) as i64;
        let [x, y, right, bottom] = [from.x, from.y, to.x, to.y].map(whole);
        let row = |v: i64| (v + 32) >> 6;
        let first = row(y);
        if first >= row(bottom) {
            return None;
        }
        let slope = ((right - x) << 16) / (bottom - y);
        let down = (first << 6) + 32 - y;
        let start = (x + ((slope * down) >> 16)) << 10;
        let rows = [first, row(bottom)].map(|v| v.clamp(area.top.into(), area.bottom.into()));
        let x = start + slope * (rows[0] - first);
        let rows = rows.map(|v| v as i32);
        (rows[0] < rows[1]).then_some(Edge {
            rows,
            x,
            slope,
            winds,
        })
    }
}

/// Where a curve from a point on is.
fn along(from: Point, step: &Step, t: f32) -> Point {
    let left = 1.0 - t;
    let sum = |all: &[(f32, Point)]| {
        let (x, y) = all.iter().fold((0.0, 0.0), |(x, y), (by, of)| {
            (x + by * of.x, y + by * of.y)
        });
        Point::new(x, y)
    };
    match step {
        Step::Move(to) | Step::Line(to) => sum(&[(left, from), (t, *to)]),
        Step::Quadratic([a, b]) => sum(&[(left * left, from), (2.0 * left * t, *a), (t * t, *b)]),
        Step::Conic([a, b], weight) => {
            let middle = 2.0 * left * t * weight;
            let whole = left * left + middle + t * t;
            sum(&[
                (left * left / whole, from),
                (middle / whole, *a),
                (t * t / whole, *b),
            ])
        }
        Step::Cubic([a, b, c]) => sum(&[
            (left * left * left, from),
            (3.0 * left * left * t, *a),
            (3.0 * left * t * t, *b),
            (t * t * t, *c),
        ]),
        Step::Close => from,
    }
}

/// The edges of a path, whose contours are closed.
fn edges(path: &Path, area: Area) -> Vec<Edge> {
    let mut all = Vec::new();
    let (mut first, mut at) = (Point::default(), Point::default());
    let mut put = |from: Point, to: Point| all.extend(Edge::new(from, to, area));
    for step in path.steps() {
        let to = match step {
            Step::Move(to) => {
                put(at, first);
                first = *to;
                *to
            }
            Step::Close => {
                put(at, first);
                first
            }
            Step::Line(to) => {
                put(at, *to);
                *to
            }
            _ => {
                let points = step.points();
                let far = points
                    .iter()
                    .map(|p| (p.x - at.x).abs().max((p.y - at.y).abs()));
                let far = far.fold(0.0, f32::max);
                let count = (far.sqrt() * 2.0).clamp(4.0, 256.0) as i32;
                let mut last = at;
                for part in 1..=count {
                    let next = along(at, step, part as f32 / count as f32);
                    put(last, next);
                    last = next;
                }
                last
            }
        };
        at = to;
    }
    put(at, first);
    all
}

/// Fills a shape on the screen.
pub fn fill_path(path: &Path, rule: Rule, area: Area, sink: &mut dyn Sink) {
    let mut all = edges(path, area);
    all.sort_by_key(|edge| edge.rows[0]);
    let mut waits = all.into_iter().peekable();
    let mut here: Vec<Edge> = Vec::new();
    let mut y = area.top;
    let is_in = |winds: i32| match rule {
        Rule::NonZero => winds != 0,
        Rule::EvenOdd => winds & 1 != 0,
    };
    while y < area.bottom {
        here.retain(|edge| edge.rows[1] > y);
        if here.is_empty() {
            match waits.peek() {
                None => return,
                Some(next) => y = y.max(next.rows[0]),
            }
        }
        while let Some(next) = waits.next_if(|edge| edge.rows[0] <= y) {
            here.push(next);
        }
        here.sort_by_key(|edge| edge.x);
        let (mut winds, mut left) = (0, 0);
        for edge in &mut here {
            let was_in = is_in(winds);
            winds += edge.winds;
            let x = ((edge.x + (1 << 15)) >> 16).clamp(-1 << 30, 1 << 30) as i32;
            match (was_in, is_in(winds)) {
                (false, true) => left = x,
                (true, false) => {
                    let row = Area {
                        left: left.max(area.left),
                        top: y,
                        right: x.min(area.right),
                        bottom: y + 1,
                    };
                    if !row.is_empty() {
                        sink.block(row, 255);
                    }
                }
                _ => {}
            }
            edge.x += edge.slope;
        }
        y += 1;
    }
}

/// Fills a shape of four corners that turns to one side only.
pub fn fill(corners: [Point; 4], area: Area, sink: &mut dyn Sink) {
    let corners = corners.map(|p| [sixtyfourth(p.x), sixtyfourth(p.y)]);
    let rows = corners.map(|p| p[1]);
    let top = rows.iter().copied().fold(f64::INFINITY, f64::min);
    let bottom = rows.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if !(bottom - top).is_finite() {
        return;
    }
    for y in round(top).max(area.top)..round(bottom).min(area.bottom) {
        let middle = f64::from(y) + 0.5;
        let (mut left, mut right) = (f64::INFINITY, f64::NEG_INFINITY);
        for (i, from) in corners.iter().enumerate() {
            let to = corners[(i + 1) % 4];
            // The rows of an edge go by its ends as they are rounded.
            if (round(from[1]) <= y) == (round(to[1]) <= y) {
                continue;
            }
            let x = from[0] + (middle - from[1]) / (to[1] - from[1]) * (to[0] - from[0]);
            (left, right) = (left.min(x), right.max(x));
        }
        let row = Area {
            left: round(left).max(area.left),
            top: y,
            right: round(right).min(area.right),
            bottom: y + 1,
        };
        if !row.is_empty() {
            sink.block(row, 255);
        }
    }
}
