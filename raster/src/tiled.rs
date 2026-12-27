//! A picture repeated in one or both directions or not at all, by its own pixels: Skia's shader for pictures with a tile mode for each
//! direction, `SkTileMode::kRepeat` or `kDecal`.

use crate::image::Pixels;
use crate::matrix::Matrix;
use crate::path::Point;
use crate::tile::{Pixel, product};
use std::sync::Arc;

#[derive(Clone, PartialEq, Debug)]
pub struct Tiled {
    pub image: Arc<Pixels>,
    pub repeats: [bool; 2],
    /// What maps the picture to the coordinates of the item.
    pub matrix: Matrix,
    /// Whether a pixel is made of the four that are near, and not of the nearest one.
    pub is_smooth: bool,
    pub alpha: u8,
}

/// One as it is drawn in one place.
pub struct Made<'t> {
    of: &'t Tiled,
    /// From the pixels of the tile that is drawn to those of the picture.
    inverse: Matrix,
    is_smooth: bool,
}

impl Tiled {
    /// `matrix` leads to the screen. None where the picture has no area there.
    pub(crate) fn made(&self, matrix: &Matrix) -> Option<Made<'_>> {
        let whole = matrix.after(&self.matrix);
        // Nothing is between two pixels where each is on one.
        let is_even = whole.is_straight()
            && whole.a == 1.0
            && whole.d == 1.0
            && whole.e.fract() == 0.0
            && whole.f.fract() == 0.0;
        Some(Made {
            of: self,
            inverse: whole.inverse()?,
            is_smooth: self.is_smooth && !is_even,
        })
    }
}

/// A place along one side of a picture that goes on both ways, as SkBitmapProcState counts it: in 2^32 parts of the side, of which it
/// looks at the first sixteen bits.
#[derive(Clone, Copy)]
struct Around {
    start: i64,
    step: i64,
    /// A pixel in 2^16 parts of the side.
    one: i64,
    side: i64,
}

impl Around {
    fn new(place: f32, step: f32, side: i32, is_smooth: bool) -> Around {
        let fixed = |v: f32| (f64::from(v) * 65536.0 * 65536.0) as i64;
        let one = 65536 / i64::from(side);
        let bias = if is_smooth { one >> 1 } else { 1 };
        Around {
            start: fixed(place) - (bias << 16),
            step: fixed(step),
            one,
            side: side.into(),
        }
    }

    /// The pixel there and the next one, and how much of that shows in sixteenths.
    fn at(&self, index: i64) -> ([i32; 2], u32) {
        let place = self.start.wrapping_add(self.step.wrapping_mul(index)) >> 16;
        let of = |place: i64| (place & 0xFFFF) * self.side;
        let pixel = |place: i64| (of(place) >> 16) as i32;
        let part = of(place) >> 12 & 15;
        ([pixel(place), pixel(place + self.one)], part as u32)
    }
}

impl Made<'_> {
    /// A pixel of the picture or of one beside it.
    fn at(&self, at: [f32; 2]) -> Pixel {
        let size = self.of.image.size;
        let mut place = [0; 2];
        for axis in [0, 1] {
            let (v, side) = (at[axis], size[axis] as f32);
            place[axis] = match self.of.repeats[axis] {
                true => ((v - (v / side).floor() * side) as i32).min(size[axis] - 1),
                false if v < 0.0 || v >= side => return [0; 4],
                false => v as i32,
            };
        }
        self.of.image.at(place[0], place[1])
    }

    /// As SkRasterPipeline has it.
    fn color(&self, at: Point) -> Pixel {
        match self.is_smooth {
            true => self.mixed(at).map(|v| (v + 0.5) as u8),
            false => self.at([at.x, at.y]),
        }
    }

    /// The same before it is rounded, in parts of one and with a share of its alpha: what a pixel of the tile is, as SkRasterPipeline's stages of high
    /// precision have it.
    pub(crate) fn exact(&self, [x, y]: [i32; 2], alpha: f32) -> [f32; 4] {
        let at = Point::new(x as f32 + 0.5, y as f32 + 0.5);
        let at = self.inverse.map(at);
        let color = match self.is_smooth {
            true => self.mixed(at),
            false => self.at([at.x, at.y]).map(f32::from),
        };
        color.map(|v| v / 255.0 * alpha)
    }

    /// Of the four pixels that are near.
    fn mixed(&self, at: Point) -> [f32; 4] {
        let (left, top) = (at.x - 0.5, at.y - 0.5);
        let part = [left - left.floor(), top - top.floor()];
        let corner = [left.floor() + 0.5, top.floor() + 0.5];
        let mut sum = [0.0f32; 4];
        for (right, down) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let share = |step: f32, part: f32| if step == 0.0 { 1.0 - part } else { part };
            let by = share(right, part[0]) * share(down, part[1]);
            let of = self.at([corner[0] + right, corner[1] + down]);
            for (sum, of) in sum.iter_mut().zip(of) {
                *sum += by * f32::from(of);
            }
        }
        sum
    }

    /// `first` is where the whole piece of the row begins.
    pub(crate) fn row(&self, [x, y]: [i32; 2], first: i32, to: &mut [Pixel]) {
        let m = &self.inverse;
        if m.is_straight() && self.of.repeats == [true; 2] {
            self.straight([x, y], first, to);
        } else {
            for (x, pixel) in (x..).zip(to.iter_mut()) {
                *pixel = self.color(m.map(Point::new(x as f32 + 0.5, y as f32 + 0.5)));
            }
        }
        if self.of.alpha < 255 {
            let less = |v: &mut u8| *v = product(*v, self.of.alpha);
            to.as_flattened_mut().iter_mut().for_each(less);
        }
    }

    fn straight(&self, [x, y]: [i32; 2], first: i32, to: &mut [Pixel]) {
        let (m, image) = (&self.inverse, &self.of.image);
        let [width, height] = image.size;
        let by = Matrix {
            a: m.a / width as f32,
            d: m.d / height as f32,
            e: m.e / width as f32,
            f: m.f / height as f32,
            ..*m
        };
        let start = by.map(Point::new(first as f32 + 0.5, y as f32 + 0.5));
        let across = Around::new(start.x, by.a, width, self.is_smooth);
        let down = Around::new(start.y, 0.0, height, self.is_smooth);
        let ([above, below], wy) = down.at(0);
        for (index, pixel) in (i64::from(x - first)..).zip(to) {
            let ([left, right], wx) = across.at(index);
            if !self.is_smooth {
                *pixel = image.at(left, above);
                continue;
            }
            let row = |y: i32| {
                let (left, right) = (image.at(left, y), image.at(right, y));
                std::array::from_fn::<_, 4, _>(|i| {
                    u32::from(left[i]) * (16 - wx) + u32::from(right[i]) * wx
                })
            };
            let (above, below) = (row(above), row(below));
            *pixel = std::array::from_fn(|i| ((above[i] * (16 - wy) + below[i] * wy) >> 8) as u8);
        }
    }
}
