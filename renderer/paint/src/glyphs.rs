//! The glyphs of a text as paths, or as the pictures that a font has of them.

use crate::paint::Pictures;
use raster::image::{Source, Stretched};
use raster::matrix::Matrix;
use raster::path::{Path, Rect};
use renderer_canvas::text::{Glyph, Set};
use renderer_faces::FaceTable;
use renderer_layout::lines::Faces;
use renderer_layout::style::TextStyle;
use std::ops::Range;

/// The glyphs of a range of a text.
#[derive(Default)]
pub struct Glyphs {
    pub outlines: Vec<Path>,
    /// Whether each of them is drawn as a mask.
    pub is_masked: bool,
    /// Each over this rectangle.
    pub pictures: Vec<(Rect, Stretched)>,
}

/// Those that this range of a text has, from the left end of its baseline on. `alpha`: that of the text's colour.
pub fn drawn(
    (faces, pictures): (&mut FaceTable, Pictures<'_>),
    style: &TextStyle,
    units: &[u16],
    range: Range<usize>,
    at: [f32; 2],
    alpha: u8,
) -> Glyphs {
    let set = Set::new(style.font.size.get(), &Matrix::IDENTITY);
    let mut drawn = Glyphs {
        is_masked: set.is_masked,
        ..Glyphs::default()
    };
    for glyph in faces.glyphs(style, units, range) {
        let at = [at[0] + glyph.at[0], at[1] + glyph.at[1]];
        match set.glyph(&glyph.face, glyph.glyph, at) {
            None => {}
            Some(Glyph::Outline(path)) => drawn.outlines.push(path),
            Some(Glyph::Picture(picture, onto)) => {
                let Some((name, size)) = pictures(&picture) else {
                    continue;
                };
                let [left, top, right, bottom] = picture.sides(size);
                let to = onto.map_rect(Rect::new(left, top, right, bottom));
                let size = size.map(|side| side as f32);
                let picture = Stretched {
                    image: Source::Named(name),
                    size,
                    from: Rect::new(0.0, 0.0, size[0], size[1]),
                    is_smooth: true,
                    alpha,
                };
                drawn.pictures.push((to, picture));
            }
        }
    }
    drawn
}
