//! The glyphs of a text as paths, or as the pictures that a font has of them.
//!
//! Residual. Not covered: a text that is turned or scaled, whose glyphs stand on the places where they would upright, as `Set` has them for a map.
//! The next diff builds: the origin of each glyph in `raster::list`, which knows where the text is on the screen. Absence shows as: a heading on
//! its side whose letters are up to a quarter of a pixel from where Chrome has them.

use crate::paint::Pictures;
use crate::style::Color;
use fonts::Picture;
use raster::image::{Source, Stretched};
use raster::list::{Paint, Shape};
use raster::matrix::Matrix;
use raster::path::{Path, Rect, Rule};
use raster::stroke::{Cap, Join, Pen};
use renderer_canvas::text::{Glyph, Set};
use renderer_faces::FaceTable;
use renderer_layout::justify::Spread;
use renderer_layout::lines::{self, Faces, Units};
use renderer_layout::style::TextStyle;

/// The glyphs of a range of a text.
#[derive(Clone, Default)]
pub struct Glyphs {
    pub outlines: Vec<Path>,
    /// Whether each of them is drawn as a mask.
    pub is_masked: bool,
    /// Each over this rectangle.
    pub pictures: Vec<(Rect, Stretched)>,
}

impl Glyphs {
    /// What is drawn of them: each filled, and each with a line around it that is so wide, and is below what fills the others as well where
    /// it comes first.
    pub fn shapes(
        self,
        fill: Option<Color>,
        line: Option<(Color, f32)>,
        is_line_first: bool,
    ) -> Vec<(Shape, Paint)> {
        let ink = |color| match self.is_masked {
            true => Paint::Text(color),
            false => Paint::Color(color),
        };
        let shape = |path| Shape::Path(path, Rule::NonZero);
        let lines = line.into_iter().flat_map(|(color, width)| {
            // The line that Skia draws where nothing is said but its width.
            let pen = Pen {
                width,
                cap: Cap::Butt,
                join: Join::Miter,
                limit: 4.0,
            };
            let all = self.outlines.iter();
            all.map(move |path| (shape(path.stroked(&pen, 1.0)), ink(color)))
        });
        let lines: Vec<(Shape, Paint)> = lines.collect();
        let mut all = Vec::new();
        if let Some(color) = fill {
            let pictures = self.pictures.into_iter();
            all.extend(
                self.outlines
                    .into_iter()
                    .map(|path| (shape(path), ink(color))),
            );
            all.extend(
                pictures.map(|(to, picture)| (Shape::Whole(to), Paint::Image(Box::new(picture)))),
            );
        }
        let at = if is_line_first { 0 } else { all.len() };
        all.splice(at..at, lines);
        all
    }
}

/// Those that these units of a text have, from the left end of its baseline on. `alpha`: that of the text's colour. `spread`: what their line
/// adds to them. `part`: only those of letters from the one unit to before the other.
pub fn drawn(
    (faces, pictures): (&mut FaceTable, Pictures<'_>),
    style: &TextStyle,
    text: &[u16],
    units: Units,
    at: [f32; 2],
    (alpha, spread, part): (u8, Option<&Spread>, [u32; 2]),
) -> Glyphs {
    let mut all = faces.glyphs(style, text, units.clone());
    if let Some(spread) = spread {
        let (start, end) = (units.range.start as u32, units.range.end as u32);
        let moves = spread.moves(start..end, units.is_rtl);
        for glyph in &mut all {
            glyph.at[0] += moves[(glyph.unit - start) as usize];
        }
    }
    all.retain(|glyph| (part[0]..part[1]).contains(&glyph.unit));
    placed(all, style, pictures, at, alpha)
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
