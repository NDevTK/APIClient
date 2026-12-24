//! The glyphs of a text as paths, each filled by itself as Chrome's are.
//!
//! Residual. Not covered: a glyph's coverage kept by its face, size and place, so each is filled anew wherever it stands. The next diff
//! builds: that cache in `raster`. Absence shows as: a page of much text whose tiles take longer than Chrome's by a multiple.
//!
//! Residual. Not covered: how Skia rounds the outline of a glyph above 256 pixels, of which the curves are off by a part of a pixel. The
//! next diff builds: that outline, measured. Absence shows as: soft edges on such a letter that differ from Chrome's by up to 40 of 255.

use fonts::{Drawing, Piece};
use raster::path::{Path, Point, Step};
use renderer_faces::FaceTable;
use renderer_layout::style::TextStyle;
use std::ops::Range;

/// Above this size Chrome draws the outline that a glyph has at `LARGE`, made larger.
const MASKED: f32 = 256.0;
const LARGE: f32 = 64.0;

/// The outlines of the glyphs that this range of a text has, from the left end of its baseline on, and whether each is drawn as a mask.
pub fn outlines(
    faces: &mut FaceTable,
    style: &TextStyle,
    units: &[u16],
    range: Range<usize>,
    at: [f32; 2],
) -> (Vec<Path>, bool) {
    let size = style.font.size.get();
    let is_masked = size <= MASKED;
    let (drawn, scale) = match is_masked {
        true => (size, 1.0),
        false => (LARGE, size / LARGE),
    };
    let mut all = Vec::new();
    for glyph in faces.glyphs(style, units, range) {
        let Drawing::Outline(pieces) = glyph.face.drawing(glyph.glyph, drawn) else {
            continue;
        };
        let origin = [at[0] + glyph.at[0], at[1] + glyph.at[1]];
        // SkGlyphPositionRoundingSpec: a mask stands at a quarter of a pixel, and on a whole one downwards.
        let origin = match is_masked {
            true => [
                (origin[0] * 4.0 + 0.5).floor() / 4.0,
                (origin[1] + 0.5).floor(),
            ],
            false => origin,
        };
        let place = |[x, y]: [f32; 2]| Point::new(origin[0] + x * scale, origin[1] + y * scale);
        let mut path = Path::new();
        for piece in pieces {
            match piece {
                Piece::Move(to) => path.move_to(place(to)),
                Piece::Line(to) => path.line_to(place(to)),
                Piece::Quad(points) => path.go(Step::Quadratic(points.map(place))),
                Piece::Cubic(points) => path.go(Step::Cubic(points.map(place))),
                Piece::Close => path.close(),
            }
        }
        all.push(path);
    }
    (all, is_masked)
}
