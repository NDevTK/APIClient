//! A picture beside itself, as SkPictureShader has it: one of it is drawn as it is on the screen, and its pixels are repeated.
//!
//! Residual. Not covered: one whose sides are no whole pixels on the screen, of which SkPictureShader mixes those beside each other: here
//! each is the nearest. The next diff builds: `image::Sampler` with a place that goes around. Absence shows as: a seam between the pictures
//! that is off by a pixel under a transform.

use crate::gradient::Gradient;
use crate::image::{Pixels, Stretched};
use crate::list::{Paint, Plain};
use crate::matrix::Matrix;
use crate::path::{Point, Rect};
use crate::tile::Pixel;
use std::sync::Arc;

/// What is painted in this rectangle, and again a step on in each direction. A step without an end is none.
#[derive(Clone, PartialEq, Debug)]
pub struct Repeated {
    pub tile: Rect,
    pub step: [f32; 2],
    pub motif: Motif,
}

/// What a picture that is repeated shows.
#[derive(Clone, PartialEq, Debug)]
pub enum Motif {
    /// With an alpha for all of it.
    Gradient(Gradient, f32),
    Image(Stretched),
}

impl Motif {
    pub(crate) fn plain(&self) -> Plain<'_> {
        match self {
            Motif::Gradient(of, alpha) => Plain::Gradient(of, *alpha),
            Motif::Image(of) => Plain::Image(of),
        }
    }
}

/// Of one that stands once.
impl From<Motif> for Paint {
    fn from(of: Motif) -> Paint {
        match of {
            Motif::Gradient(of, alpha) => Paint::Gradient(Box::new(of), alpha),
            Motif::Image(of) => Paint::Image(Box::new(of)),
        }
    }
}

/// One as it is drawn in one place.
pub struct Made {
    pixels: Arc<Pixels>,
    /// From a pixel of the tile that is drawn to one of the picture.
    inverse: Matrix,
    step: [f32; 2],
}

impl Repeated {
    /// How many pixels one has on each side, and how many there are to one of its own. `matrix` leads to the screen.
    pub(crate) fn scale(&self, matrix: &Matrix) -> ([i32; 2], [f32; 2]) {
        let own = [
            self.tile.right - self.tile.left,
            self.tile.bottom - self.tile.top,
        ];
        let side = |x: f32, y: f32| (x * x + y * y).sqrt();
        let by = [side(matrix.a, matrix.b), side(matrix.c, matrix.d)];
        let size = [0, 1].map(|axis| ((own[axis] * by[axis]).round() as i32).max(1));
        (size, [0, 1].map(|axis| size[axis] as f32 / own[axis]))
    }

    /// None where a side of it is nothing on the screen.
    pub(crate) fn made(&self, matrix: &Matrix, pixels: Arc<Pixels>, by: [f32; 2]) -> Option<Made> {
        let back = Matrix::shift(-self.tile.left, -self.tile.top).after(&matrix.inverse()?);
        Some(Made {
            pixels,
            inverse: Matrix::scale(by[0], by[1]).after(&back),
            step: [0, 1].map(|axis| self.step[axis] * by[axis]),
        })
    }
}

impl Made {
    /// The pixels of a row from one on. None is there between two pictures that stand apart.
    pub(crate) fn row(&self, [x, y]: [i32; 2], to: &mut [Pixel]) {
        let size = self.pixels.size;
        for (x, pixel) in (x..).zip(to) {
            let at = Point::new(x as f32 + 0.5, y as f32 + 0.5);
            let at = self.inverse.map(at);
            let at = [at.x.rem_euclid(self.step[0]), at.y.rem_euclid(self.step[1])];
            let at = at.map(|v| v as i32);
            *pixel = match at[0] < size[0] && at[1] < size[1] {
                true => self.pixels.at(at[0], at[1]),
                false => [0; 4],
            };
        }
    }
}
