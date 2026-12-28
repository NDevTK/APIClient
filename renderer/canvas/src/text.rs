//! The glyphs of a text as paths, each filled by itself as Chrome's are, or as the pictures that a font has of them.
//!
//! Residual. Not covered: a glyph's coverage kept by its face, size and place, so each is filled anew wherever it stands. The next diff
//! builds: that cache in `raster`. Absence shows as: a page of much text whose tiles take longer than Chrome's by a multiple.
//!
//! Residual. Not covered: how Skia rounds the outline of a glyph above 256 pixels, of which the curves are off by a part of a pixel. The
//! next diff builds: that outline, measured. Absence shows as: soft edges on such a letter that differ from Chrome's by up to 40 of 255.

use fonts::{Drawing, Face, Picture, Piece};
use raster::matrix::Matrix;
use raster::path::{Path, Point, Step};
use raster::stroke::{Cap, Join, Pen};

/// Above this size Chrome draws the outline that a glyph has at `LARGE`, made larger.
const MASKED: f32 = 256.0;
const LARGE: f32 = 64.0;

/// How a text is drawn under a map.
#[derive(Clone, Copy, Debug)]
pub struct Set {
    matrix: Matrix,
    /// The size of the text.
    own: f32,
    /// The size that outlines are asked for in, and the map from there to the screen but for its shift.
    size: f32,
    rest: Matrix,
    /// Whether each glyph is a mask, which stands at certain places only.
    pub is_masked: bool,
}

/// A glyph on the screen.
pub enum Glyph {
    Outline(Path),
    /// The map leads from the origin of the glyph, at which the picture says where it stands.
    Picture(Picture, Matrix),
}

impl Set {
    /// A text of this size, whose baseline is a line of the coordinates that `matrix` leads from.
    pub fn new(size: f32, matrix: &Matrix) -> Set {
        // SkScalerContextRec::computeMatrices: the font is made as high as it is on the screen, and what is left is a turn, a slant and
        // how much wider it is than high.
        let across = (matrix.a * matrix.a + matrix.b * matrix.b).sqrt();
        let high = match across > 0.0 {
            true => ((matrix.a * matrix.d - matrix.b * matrix.c) / across).abs(),
            false => 0.0,
        };
        let is_masked = high > 0.0 && size * high <= MASKED;
        let drawn = match is_masked {
            true if high != 1.0 => size * high,
            true => size,
            false => LARGE,
        };
        let by = size / drawn;
        let rest = Matrix {
            e: 0.0,
            f: 0.0,
            ..*matrix
        };
        Set {
            matrix: *matrix,
            own: size,
            size: drawn,
            rest: match drawn == size {
                true => rest,
                false => rest.after(&Matrix::scale(by, by)),
            },
            is_masked,
        }
    }

    /// None for a glyph of which nothing is seen.
    pub fn glyph(&self, face: &Face, glyph: u16, at: [f32; 2]) -> Option<Glyph> {
        let origin = self.origin(at);
        match face.drawing(glyph, self.size) {
            Drawing::Nothing => None,
            Drawing::Outline(pieces) => {
                let place = |[x, y]: [f32; 2]| origin + self.rest.map(Point::new(x, y));
                let more = self.more(face);
                if more <= 0.0 {
                    return Some(Glyph::Outline(path(&pieces, place)));
                }
                // As wide as that of the size that it has, in the one that it is drawn in.
                let size = if self.is_masked { self.own } else { LARGE };
                let more = face.made().thicker(size) * self.size / size;
                let path = path(&pieces, |[x, y]| Point::new(x, y));
                let onto = Matrix {
                    e: origin.x,
                    f: origin.y,
                    ..self.rest
                };
                Some(Glyph::Outline(thick(&path, more).mapped(&onto)))
            }
            Drawing::Picture(picture) => {
                let onto = Matrix {
                    e: origin.x,
                    f: origin.y,
                    ..self.rest
                };
                Some(Glyph::Picture(picture, onto))
            }
        }
    }

    /// How much wider the line along a glyph of a face is that is made bold, in the coordinates of the text. The fill has one so wide.
    pub fn more(&self, face: &Face) -> f32 {
        face.made().thicker(self.own)
    }

    /// The outline of a glyph on the screen, none for one that is drawn otherwise.
    pub fn outline(&self, face: &Face, glyph: u16, at: [f32; 2]) -> Option<Path> {
        match self.glyph(face, glyph, at)? {
            Glyph::Outline(path) => Some(path),
            Glyph::Picture(..) => None,
        }
    }

    /// The same of a line along the outline, which `line` draws in the coordinates of the text.
    pub fn lined(
        &self,
        face: &Face,
        glyph: u16,
        at: [f32; 2],
        line: impl FnOnce(Path) -> Path,
    ) -> Option<Path> {
        let origin = self.origin(at);
        let Drawing::Outline(pieces) = face.drawing(glyph, self.own) else {
            return None;
        };
        let path = path(&pieces, |[x, y]| Point::new(x, y));
        let onto = Matrix {
            e: origin.x,
            f: origin.y,
            ..self.matrix
        };
        Some(line(path).mapped(&onto))
    }

    /// SkGlyphPositionRoundingSpec: a mask stands at a quarter of a pixel along the baseline and on a whole one across it, and at a quarter
    /// of one both ways where that is neither a row nor a column.
    fn origin(&self, at: [f32; 2]) -> Point {
        let origin = self.matrix.map(Point::new(at[0], at[1]));
        let quarter = |v: f32| (v * 4.0 + 0.5).floor() / 4.0;
        let whole = |v: f32| (v + 0.5).floor();
        match (self.is_masked, self.matrix.b == 0.0, self.matrix.a == 0.0) {
            (false, _, _) => origin,
            (true, true, _) => Point::new(quarter(origin.x), whole(origin.y)),
            (true, false, true) => Point::new(whole(origin.x), quarter(origin.y)),
            (true, false, false) => Point::new(quarter(origin.x), quarter(origin.y)),
        }
    }
}

/// An outline with a line of this width along it.
pub fn thick(path: &Path, width: f32) -> Path {
    // SkPaint's own, which no text changes.
    let pen = Pen {
        width,
        cap: Cap::Butt,
        join: Join::Miter,
        limit: 4.0,
    };
    path.thickened(&pen, 1.0)
}

/// An outline with each of its points where `place` has it.
fn path(pieces: &[Piece], place: impl Fn([f32; 2]) -> Point) -> Path {
    let mut path = Path::new();
    for piece in pieces {
        match *piece {
            Piece::Move(to) => path.move_to(place(to)),
            Piece::Line(to) => path.line_to(place(to)),
            Piece::Quad(points) => path.go(Step::Quadratic(points.map(&place))),
            Piece::Cubic(points) => path.go(Step::Cubic(points.map(&place))),
            Piece::Close => path.close(),
        }
    }
    path
}
