//! A picture drawn at another size, as Skia draws one with linear filtering and the nearest mipmap: SkMipmap's halvings
//! (SkMipmapHQDownSampler.cpp) and the 16.16 coordinates with weights of four bits of SkBitmapProcState. A slanted one goes through
//! Skia's raster pipeline, whose weights are not rounded.
//!
//! Named residual. Not covered: the raster pipeline's own rounding, and a glyph more than 256 pixels wide or high, which Chrome
//! draws at 256 and enlarges. Next diff builds: the pipeline's lowp stages. Absence shows as: a slanted emoji whose edge pixels
//! differ from Chrome's by a few levels.

use super::Asked;
use super::embedded::Embedded;

/// Skia's 16.16 and 32.32 fixed point numbers.
const ONE: i64 = 1 << 32;
const FIXED_ONE: i32 = 1 << 16;

/// A picture's pixels, premultiplied, four bytes each.
struct Picture {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

/// Where a glyph's picture goes: x' = scale * x + skew * y + across and y' = scale * y + down, from the pen's whole pixel.
pub struct Placed {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
    scale: f32,
    skew: f32,
    across: f32,
    down: f32,
}

impl Placed {
    /// None for a picture that touches no pixel, or that SkGlyph has no numbers for.
    pub fn new(found: &Embedded, asked: Asked, natural: (u32, u32)) -> Option<Placed> {
        let lean = if asked.slanted { -0.25 } else { 0.0 };
        let units = asked.size / found.units_per_em;
        let scale = asked.size / found.ppem;
        let (width, height) = (natural.0 as f32, natural.1 as f32);
        let mut at = (f32::from(asked.quarters) * 0.25, 0.0);
        let mut go = |x: f32, y: f32| at = (x + lean * y + at.0, y + at.1);
        go(found.bearing.0 * units, -found.bearing.1 * units);
        go(found.inner.0 * scale, -found.inner.1 * scale);
        go(
            0.0,
            if found.from_bottom {
                -height * scale
            } else {
                0.0
            },
        );
        let skew = lean * scale;
        let xs = [0.0, width * scale].map(|x| [x + at.0, x + skew * height + at.0]);
        let xs = xs.as_flattened().iter().copied();
        let (left, right) = (
            xs.clone().fold(f32::INFINITY, f32::min).floor(),
            xs.fold(f32::NEG_INFINITY, f32::max).ceil(),
        );
        let (top, bottom) = (at.1.floor(), (height * scale + at.1).ceil());
        let limit = f32::from(i16::MAX);
        let fits = [left, right, top, bottom].iter().all(|v| v.abs() <= limit);
        (fits && left < right && top < bottom).then_some(Placed {
            left: left as i32,
            top: top as i32,
            width: (right - left) as u32,
            height: (bottom - top) as u32,
            scale,
            skew,
            across: at.0 - left,
            down: at.1 - top,
        })
    }

    /// Draws a picture of `natural` size over `to`, which is `width * height * 4` zeroes.
    pub fn draw(&self, natural: (u32, u32), rgba: Vec<u8>, to: &mut [u8]) {
        let base = Picture {
            width: natural.0 as usize,
            height: natural.1 as usize,
            rgba,
        };
        let sides = (base.width as f32, base.height as f32);
        let level = base.halved(self.scale);
        let from = (level.width as f32 / sides.0, level.height as f32 / sides.1);
        let row_bytes = self.width as usize * 4;
        for (y, row) in to.chunks_exact_mut(row_bytes).enumerate() {
            let y = y as f32 + 0.5;
            let up = (y - self.down) / self.scale;
            if self.skew == 0.0 {
                self.row(&level, sides, from, y, row);
                continue;
            }
            for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let along =
                    (x as f32 + 0.5 - self.across) / self.scale - up * self.skew / self.scale;
                if (0.0..sides.0).contains(&along) && (0.0..sides.1).contains(&up) {
                    *pixel = level.between(along * from.0, up * from.1);
                }
            }
        }
    }

    /// One row of pixels of a picture that stands upright, as SkBitmapProcState's filter_scale and S32_alpha_D32_filter_DX make it.
    fn row(&self, level: &Picture, sides: (f32, f32), from: (f32, f32), y: f32, row: &mut [u8]) {
        let round = |v: f32| (f64::from(v) + 0.5).floor() as i64;
        let covered = |at: f32, side: f32| round(at)..round(side * self.scale + at);
        if !covered(self.down, sides.1).contains(&(y as i64)) {
            return;
        }
        let xs = covered(self.across, sides.0);
        let xs = xs.start.max(0) as usize..(xs.end as usize).min(row.len() / 4);
        let back = 1.0 / self.scale;
        let line = |at: f32, from: f32| (back * from, -at * back * from);
        let ((step_x, x0), (step_y, y0)) = (line(self.across, from.0), line(self.down, from.1));
        let whole = |v: f32| (f64::from(v) + 0.5).floor() as f32;
        let still = |v: f32| (v - whole(v)).abs() <= 1.0 / 256.0;
        let unscaled = |step: f32| (1.0 / step - 1.0).abs() <= 1.0 / 32768.0;
        let (step_x, step_y) = if unscaled(step_x) && unscaled(step_y) {
            (1.0, 1.0)
        } else {
            (step_x, step_y)
        };
        /* A picture moved by whole pixels is copied. */
        let copied = (step_x, step_y) == (1.0, 1.0) && still(x0) && still(y0);
        let fixed = |v: f32| (f64::from(v) * ONE as f64) as i64;
        let half = if copied { 0 } else { ONE / 2 };
        let shown = |at: i64| {
            let at = at.clamp(i64::from(i16::MIN) * ONE, i64::from(i16::MAX) * ONE);
            let at = (at >> 16) as i32;
            if copied { at & !0xffff } else { at }
        };
        let rows = Between::new(shown(fixed(step_y * y + y0) - half), level.height);
        let mut x = fixed(step_x * (xs.start as f32 + 0.5) + x0) - half;
        for pixel in row[4 * xs.start..4 * xs.end].as_chunks_mut::<4>().0 {
            let columns = Between::new(shown(x), level.width);
            let (wx, wy) = (columns.weight, rows.weight);
            let weights = [
                (rows.first, columns.first, (16 - wx) * (16 - wy)),
                (rows.first, columns.second, wx * (16 - wy)),
                (rows.second, columns.first, (16 - wx) * wy),
                (rows.second, columns.second, wx * wy),
            ];
            let mut sum = [0; 4];
            for (row, column, weight) in weights {
                for (sum, c) in sum.iter_mut().zip(level.at(column, row)) {
                    *sum += u32::from(c) * weight;
                }
            }
            *pixel = sum.map(|s| (s >> 8) as u8);
            x = x.wrapping_add(fixed(step_x));
        }
    }
}

/// The two of a line of pixels a 16.16 coordinate lies between, and how far in sixteenths.
struct Between {
    first: usize,
    second: usize,
    weight: u32,
}

impl Between {
    fn new(at: i32, len: usize) -> Between {
        let pixel = |at: i32| usize::try_from(at >> 16).unwrap_or(0).min(len - 1);
        Between {
            first: pixel(at),
            second: pixel(at.saturating_add(FIXED_ONE)),
            weight: ((at >> 12) & 15) as u32,
        }
    }
}

impl Picture {
    fn at(&self, x: usize, y: usize) -> [u8; 4] {
        let at = 4 * (y * self.width + x);
        self.rgba[at..at + 4].try_into().expect("four bytes")
    }

    /// The colour at a point, by the four pixels' centres round it.
    fn between(&self, x: f32, y: f32) -> [u8; 4] {
        let side = |v: f32, len: usize| {
            let v = v - 0.5;
            let pixel = |v: f32| (v.max(0.0) as usize).min(len - 1);
            (pixel(v.floor()), pixel(v.floor() + 1.0), v - v.floor())
        };
        let ((x0, x1, wx), (y0, y1, wy)) = (side(x, self.width), side(y, self.height));
        let row = |y| (self.at(x0, y), self.at(x1, y));
        let (above, below) = (row(y0), row(y1));
        let mix = |a: f32, b: f32, w: f32| a + (b - a) * w;
        std::array::from_fn(|c| {
            let line = |r: &([u8; 4], [u8; 4])| mix(r.0[c].into(), r.1[c].into(), wx);
            (mix(line(&above), line(&below), wy) + 0.5) as u8
        })
    }

    /// SkMipmapAccessor's level for a picture drawn at `scale`: the halving nearest it, half a level towards the larger. The picture
    /// itself where Skia makes no such level.
    fn halved(self, scale: f32) -> Picture {
        let levels = self.width.max(self.height).ilog2();
        /* SkMipmap::ComputeLevel and sk_float_round2int. */
        let level = ((-scale.log2() - 0.5).max(0.0) + 0.5).floor() as u32;
        if level > levels {
            return self;
        }
        (0..level).fold(self, |picture, _| picture.half())
    }

    /// SkMipmapHQDownSampler: a side is halved by two pixels alike, an odd one by three weighted 1, 2, 1 of which the outer are shared.
    fn half(&self) -> Picture {
        let weights = |len: usize| match len {
            1 => &[1][..],
            _ if len % 2 == 1 => &[1, 2, 1],
            _ => &[1, 1],
        };
        let (across, down) = (weights(self.width), weights(self.height));
        let total: u32 = across.iter().sum::<u32>() * down.iter().sum::<u32>();
        let (width, height) = ((self.width / 2).max(1), (self.height / 2).max(1));
        let mut rgba = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                let mut sum = [0; 4];
                for (j, wy) in down.iter().enumerate() {
                    for (i, wx) in across.iter().enumerate() {
                        for (sum, c) in sum.iter_mut().zip(self.at(2 * x + i, 2 * y + j)) {
                            *sum += u32::from(c) * wx * wy;
                        }
                    }
                }
                rgba.extend(sum.map(|s| (s / total) as u8));
            }
        }
        Picture {
            width,
            height,
            rgba,
        }
    }
}
