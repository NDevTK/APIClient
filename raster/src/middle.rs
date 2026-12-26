//! Shapes without smoothed edges: each pixel whose middle is within is all of it, `SkScan::FillPath` with `SkEdge`.

use crate::path::{Area, Point};
use crate::rows::Sink;

/// A coordinate in the 64ths of a pixel that an edge has.
fn sixtyfourth(v: f32) -> f64 {
    (f64::from(v) * 64.0).round_ties_even() / 64.0
}

/// Fills a shape of four corners that turns to one side only.
pub fn fill(corners: [Point; 4], area: Area, sink: &mut dyn Sink) {
    let corners = corners.map(|p| [sixtyfourth(p.x), sixtyfourth(p.y)]);
    let round = |v: f64| (v + 0.5).floor().clamp(-1e9, 1e9) as i32;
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
