//! What filters do to colours: a matrix (`SkMatrixColorFilter.cpp`), tables (`SkTableColorFilter.cpp`) and the way between sRGB and the same
//! with a straight curve (`SkColorSpaceXformColorFilter.cpp`), each as SkRasterPipeline's stages of high precision have it.

use crate::tile::{Pixel, Tile};
use std::sync::Arc;

/// Each is of the colour itself, not multiplied by its alpha, in parts of one.
#[derive(Clone, PartialEq, Debug)]
pub enum Coloring {
    /// Four rows for red, green, blue and alpha, each with what is added.
    Matrix([[f32; 5]; 4]),
    /// What each of 256 steps becomes, for the four.
    Tables(Arc<[[u8; 256]; 4]>),
    ToLinear,
    ToSrgb,
}

/// skcms's approx_powf.
fn power(v: f32, by: f32) -> f32 {
    if v == 0.0 || v == 1.0 {
        return v;
    }
    let whole = v.to_bits() as f32 * (1.0 / (1 << 23) as f32);
    let part = f32::from_bits((v.to_bits() & 0x007F_FFFF) | 0x3F00_0000);
    let log = whole - 124.225_52 - 1.498_030_3 * part - 1.725_88 / (0.352_088_7 + part);
    let v = log * by;
    let rest = v - v.floor();
    let power = v + 121.274_06 - 1.490_129_1 * rest + 27.728_024 / (4.842_525_5 - rest);
    let bits = (power * (1 << 23) as f32).clamp(0.0, 0x7F80_0000 as f32);
    f32::from_bits(bits.round_ties_even() as u32)
}

/// A curve of skcms_TransferFunction that begins as a line.
fn curved(v: f32, [g, a, b, c, d, e]: [f32; 6]) -> f32 {
    let of = v.abs();
    let to = match of <= d {
        true => c * of,
        false => power(a * of + b, g) + e,
    };
    to.copysign(v)
}

const LINEAR: [f32; 6] = [2.4, 1.0 / 1.055, 0.055 / 1.055, 1.0 / 12.92, 0.04045, 0.0];
const SRGB: [f32; 6] = [1.0 / 2.4, 1.137_118_9, 0.0, 12.92, 0.003_130_8, -0.055];

impl Coloring {
    /// Whether it makes something of nothing.
    pub fn fills(&self) -> bool {
        match self {
            Coloring::Matrix(rows) => rows[3][4] > 0.0,
            Coloring::Tables(all) => all[3][0] > 0,
            Coloring::ToLinear | Coloring::ToSrgb => false,
        }
    }

    pub fn of(&self, [r, g, b, a]: [f32; 4]) -> [f32; 4] {
        let each = |curve| {
            let of = |v| curved(v, curve);
            [of(r), of(g), of(b), a]
        };
        match self {
            Coloring::Matrix(rows) => rows.map(|row| {
                let from = [r, g, b, a, 1.0];
                let sum: f32 = row.iter().zip(from).map(|(m, v)| m * v).sum();
                sum.clamp(0.0, 1.0)
            }),
            Coloring::Tables(all) => {
                let from = [r, g, b, a].map(crate::mode::rounded);
                std::array::from_fn(|at| f32::from(all[at][from[at] as usize]) / 255.0)
            }
            Coloring::ToLinear => each(LINEAR),
            Coloring::ToSrgb => each(SRGB),
        }
    }
}

/// One behind the other, by which a colour is rounded once.
#[derive(Clone)]
pub struct Colors<'c> {
    all: &'c [Coloring],
    /// A pixel that it was asked for, as the next is often the same.
    last: Option<(Pixel, [f32; 4])>,
}

impl<'c> Colors<'c> {
    pub fn new(all: &'c [Coloring]) -> Colors<'c> {
        Colors { all, last: None }
    }

    /// In parts of 255, multiplied.
    pub fn of(&mut self, pixel: Pixel) -> [f32; 4] {
        if self.all.is_empty() {
            return pixel.map(f32::from);
        }
        if let Some((known, to)) = self.last
            && known == pixel
        {
            return to;
        }
        let mut color = pixel.map(|v| f32::from(v) / 255.0);
        for step in self.all {
            let [r, g, b, a] = color;
            let by = if a > 0.0 { 1.0 / a } else { 0.0 };
            let [r, g, b, a] = step.of([r * by, g * by, b * by, a]);
            color = [r * a, g * a, b * a, a];
        }
        let to = color.map(|v| v * 255.0);
        self.last = Some((pixel, to));
        to
    }

    pub fn run(&mut self, tile: &mut Tile) {
        if self.all.is_empty() {
            return;
        }
        for pixel in &mut tile.pixels {
            *pixel = self.of(*pixel).map(|v| (v + 0.5) as u8);
        }
    }

    /// Lays a pixel on another. Skia colours it only then, so that it is rounded once.
    pub fn lay(&mut self, pixel: Pixel, below: Pixel) -> Pixel {
        if self.all.is_empty() {
            let rest = 256 - u32::from(pixel[3]);
            return std::array::from_fn(|at| {
                pixel[at] + ((u32::from(below[at]) * rest) >> 8) as u8
            });
        }
        let own = self.of(pixel);
        let rest = 1.0 - own[3] / 255.0;
        std::array::from_fn(|at| (own[at] + f32::from(below[at]) * rest + 0.5) as u8)
    }
}
