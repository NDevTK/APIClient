//! css-text-decor-4 §2 Line Decoration: the lines along a text, placed and cut as Blink's TextDecorationInfo and TextPainter do.
//!
//! Residual. Not covered: lines that are not solid, a thickness that the font says; and texts of other sizes in one decorated box, each of
//! which has its own line. The next diff builds: the lines of DecorationLinePainter, and the metrics of the box that is decorated. Absence
//! shows as: a gap beside the picture, and an underline in steps.

use crate::style::{Color, color, has};
use raster::list::Shape;
use raster::path::{Path, Point, Rect, Step};
use renderer_css::numeric::Unit;
use renderer_css::style::Style;
use renderer_layout::stacking::is;
use std::collections::BTreeSet;

/// A text that a decoration goes along.
pub struct Along<'a> {
    /// Its upper left corner.
    pub at: [f32; 2],
    pub width: f32,
    pub ascent: f32,
    pub glyphs: &'a [Path],
}

type Line = (Shape, Color);

impl Along<'_> {
    /// The lines of a decorated box that are drawn below the text, and the one above it.
    pub fn lines(&self, of: &Style, gaps: &mut BTreeSet<&'static str>) -> [Vec<Line>; 2] {
        if !is(of.named("text-decoration-style"), "solid") {
            gaps.insert("`text-decoration-style`");
        }
        let size = of.named("font-size").number();
        let size = size.map_or(0.0, |(size, _)| size as f32);
        let length = |name| {
            let (value, unit) = of.named(name).number()?;
            Some(match unit {
                Unit::Percent => value as f32 / 100.0 * size,
                _ => value as f32,
            })
        };
        let mut lines = [Vec::new(), Vec::new()];
        let Some(color) = color(of, "text-decoration-color").filter(|color| color[3] > 0) else {
            return lines;
        };
        let thickness = length("text-decoration-thickness").map(f32::round);
        let thickness = thickness.unwrap_or_else(|| {
            if !is(of.named("text-decoration-thickness"), "auto") {
                gaps.insert("`text-decoration-thickness: from-font`");
            }
            size / 10.0
        });
        let thickness = thickness.max(1.0);
        let skips = !is(of.named("text-decoration-skip-ink"), "none");
        let has = |word| has(of, "text-decoration-line", word);
        if has("underline") {
            let gap = match length("text-underline-offset") {
                Some(offset) => offset.round(),
                None => (thickness / 2.0).ceil().max(1.0),
            };
            let line = self.line(self.ascent + gap, thickness, skips);
            lines[0].extend(line.map(|part| (part, color)));
        }
        if has("overline") {
            let line = self.line(-thickness.floor(), thickness, skips);
            lines[0].extend(line.map(|part| (part, color)));
        }
        if has("line-through") {
            let line = self.line(2.0 * self.ascent / 3.0 - thickness / 2.0, thickness, false);
            lines[1].extend(line.map(|part| (part, color)));
        }
        lines
    }

    /// The parts of a line so far below the text's top, without what is near the glyphs that go through it.
    fn line(&self, down: f32, thickness: f32, skips: bool) -> impl Iterator<Item = Shape> + use<> {
        /// kDecorationClipMaxDilation.
        const FARTHEST: f32 = 13.0;
        let at = self.at[1] + down;
        // SnapYAxis, behind what is asked of the glyphs.
        let top = (at + 0.5).floor();
        let bottom = top + thickness.floor();
        let mut holes = match skips {
            true => crossings(self.glyphs, at + 0.5, at + thickness - 0.5),
            false => Vec::new(),
        };
        holes.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let around = thickness.min(FARTHEST);
        let mut parts = Vec::new();
        let (mut from, right) = (self.at[0], self.at[0] + self.width);
        for hole in holes {
            // A clip without shades has whole pixels.
            let to = (hole[0] - around + 0.5).floor().min(right);
            if to > from {
                parts.push([from, to]);
            }
            from = from.max((hole[1] + around + 0.5).floor());
        }
        if right > from {
            parts.push([from, right]);
        }
        let shape = move |[left, right]: [f32; 2]| Shape::Rect(Rect::new(left, top, right, bottom));
        parts.into_iter().map(shape)
    }
}

/// How far each contour goes from left to right between two heights.
fn crossings(glyphs: &[Path], top: f32, bottom: f32) -> Vec<[f32; 2]> {
    const NONE: [f32; 2] = [f32::INFINITY, f32::NEG_INFINITY];
    let mut found: Vec<[f32; 2]> = Vec::new();
    let (mut from, mut at) = (Point::default(), Point::default());
    let along = |a: Point, b: Point, own: &mut [f32; 2]| {
        let (high, low) = if a.y < b.y { (a, b) } else { (b, a) };
        if low.y <= top || high.y >= bottom {
            return;
        }
        let at = |y: f32| match low.y == high.y {
            true => high.x,
            false => high.x + (low.x - high.x) * ((y - high.y) / (low.y - high.y)),
        };
        for x in [at(high.y.max(top)), at(low.y.min(bottom))] {
            *own = [own[0].min(x), own[1].max(x)];
        }
    };
    for step in glyphs.iter().flat_map(Path::steps) {
        if let Step::Move(to) = step {
            (from, at) = (*to, *to);
            found.push(NONE);
            continue;
        }
        let own = found.last_mut().expect("a contour begins with a move");
        let begin = at;
        let point = |t: f32, points: &[Point]| {
            // De Casteljau's algorithm.
            let mut left = [begin; 4];
            left[1..=points.len()].copy_from_slice(points);
            for count in (1..=points.len()).rev() {
                for i in 0..count {
                    let (a, b) = (left[i], left[i + 1]);
                    left[i] = Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                }
            }
            left[0]
        };
        let points: &[Point] = match step {
            Step::Line(to) => std::slice::from_ref(to),
            Step::Quadratic(points) => points,
            Step::Cubic(points) => points,
            Step::Close => std::slice::from_ref(&from),
            Step::Move(_) | Step::Conic(..) => unreachable!("no glyph has one here"),
        };
        /// Of a curve, which is as good as these for a gap of whole pixels.
        const CHORDS: u8 = 8;
        let count = if points.len() == 1 { 1 } else { CHORDS };
        for i in 1..=count {
            let next = point(f32::from(i) / f32::from(count), points);
            along(at, next, own);
            at = next;
        }
    }
    found.retain(|own| own[0] <= own[1]);
    found
}
