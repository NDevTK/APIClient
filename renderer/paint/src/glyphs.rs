//! The glyphs of a text as paths, or as the pictures that a font has of them.

use crate::paint::Pictures;
use fonts::Picture;
use raster::image::{Source, Stretched};
use raster::matrix::Matrix;
use raster::path::{Path, Rect};
use renderer_canvas::text::{Glyph, Set};
use renderer_faces::FaceTable;
use renderer_layout::lines::{self, Faces, Units};
use renderer_layout::style::TextStyle;

/// The glyphs of a range of a text.
#[derive(Default)]
pub struct Glyphs {
    pub outlines: Vec<Path>,
    /// Whether each of them is drawn as a mask.
    pub is_masked: bool,
    /// Each over this rectangle.
    pub pictures: Vec<(Rect, Stretched)>,
}

/// Those that these units of a text have, from the left end of its baseline on. `alpha`: that of the text's colour.
pub fn drawn(
    (faces, pictures): (&mut FaceTable, Pictures<'_>),
    style: &TextStyle,
    text: &[u16],
    units: Units,
    at: [f32; 2],
    alpha: u8,
) -> Glyphs {
    placed(faces.glyphs(style, text, units), style, pictures, at, alpha)
}

/// The same of glyphs that have their places.
pub fn placed(
    glyphs: Vec<lines::Drawn>,
    style: &TextStyle,
    pictures: Pictures<'_>,
    at: [f32; 2],
    alpha: u8,
) -> Glyphs {
    let set = Set::new(style.font.size.get(), &Matrix::IDENTITY);
    let mut drawn = Glyphs {
        is_masked: set.is_masked,
        ..Glyphs::default()
    };
    for glyph in glyphs {
        let at = [at[0] + glyph.at[0], at[1] + glyph.at[1]];
        match set.glyph(&glyph.face, glyph.glyph, at) {
            None => {}
            Some(Glyph::Outline(path)) => drawn.outlines.push(path),
            Some(Glyph::Picture(own, onto)) => {
                drawn.pictures.extend(picture(&own, &onto, pictures, alpha));
            }
        }
    }
    drawn
}

/// The picture that a font has of a glyph, and the rectangle that it is laid on.
pub fn picture(
    picture: &Picture,
    onto: &Matrix,
    pictures: Pictures<'_>,
    alpha: u8,
) -> Option<(Rect, Stretched)> {
    let (name, size) = pictures(picture)?;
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
    Some((to, picture))
}
