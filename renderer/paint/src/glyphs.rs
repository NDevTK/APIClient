//! The glyphs of a text as paths.

use raster::matrix::Matrix;
use raster::path::Path;
use renderer_canvas::text::Set;
use renderer_faces::FaceTable;
use renderer_layout::lines::Faces;
use renderer_layout::style::TextStyle;
use std::ops::Range;

/// The outlines of the glyphs that this range of a text has, from the left end of its baseline on, and whether each is drawn as a mask.
pub fn outlines(
    faces: &mut FaceTable,
    style: &TextStyle,
    units: &[u16],
    range: Range<usize>,
    at: [f32; 2],
) -> (Vec<Path>, bool) {
    let set = Set::new(style.font.size.get(), &Matrix::IDENTITY);
    let glyphs = faces.glyphs(style, units, range);
    let all = glyphs.iter().filter_map(|glyph| {
        let at = [at[0] + glyph.at[0], at[1] + glyph.at[1]];
        set.outline(&glyph.face, glyph.glyph, at)
    });
    (all.collect(), set.is_masked)
}
