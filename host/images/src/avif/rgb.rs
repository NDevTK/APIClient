//! A picture's luma and chroma as RGBA8, as Chrome 159 makes them: by libyuv's arithmetic of 6 bits (row_common.cc, scale_row.cc)
//! where it has the matrix, and by libavif's of floats (reformat.c) where it has not. Both take a sample of halved chroma from
//! the four that are nearest, 9, 3, 3 and 1 sixteenths of each.

use super::properties::Nclx;
use crate::av1::{Color, Frame};

/// YuvConstants of libyuv: luma's factor and bias, then what is taken of U for blue and green, and of V for green and red.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fixed([i32; 6]);

/// By the matrix, for samples of the full range and of the restricted one.
const BT601: [Fixed; 2] = [
    Fixed([16320, 32, 113, 22, 46, 90]),
    Fixed([18997, -1160, 128, 25, 52, 102]),
];
const BT709: [Fixed; 2] = [
    Fixed([16320, 32, 119, 12, 30, 101]),
    Fixed([18997, -1160, 128, 14, 34, 115]),
];
const BT2020: [Fixed; 2] = [
    Fixed([16320, 32, 120, 11, 37, 94]),
    Fixed([19003, -1160, 128, 12, 42, 107]),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Matrix {
    Fixed(Fixed),
    /// Red's and blue's part of luma.
    Weights(f32, f32),
    /// The planes are green, blue and red.
    Identity,
    YCgCo,
}

/// What makes a picture RGBA8.
#[derive(Clone, Debug)]
pub struct Conversion {
    matrix: Matrix,
    color: Color,
    is_full_range: bool,
    /// How many bits a sample loses before it is converted.
    dropped: u8,
    /// Chroma as it is halved, for the one form that libyuv does not smooth.
    is_blocky: bool,
}

impl Conversion {
    /// None is a matrix that Chrome draws nothing with.
    pub fn new(color: Color, stated: Option<Nclx>) -> Option<Conversion> {
        let of = stated.unwrap_or(Nclx::of(&color));
        let range = usize::from(!of.is_full_range);
        let matrix = match (of.matrix, of.primaries) {
            (0, _) if !color.is_mono && color.subsampling == [0, 0] => Matrix::Identity,
            (0, _) if color.is_mono => Matrix::Fixed(BT601[range]),
            (1, _) | (12, 1..=3 | 13..=21 | 23..) => Matrix::Fixed(BT709[range]),
            (2 | 5 | 6 | 15 | 18.., _) | (12, 5 | 6) => Matrix::Fixed(BT601[range]),
            (9, _) | (12, 9) => Matrix::Fixed(BT2020[range]),
            (12, 0) => Matrix::Weights(0.2126, 0.0722),
            (4, _) => Matrix::Weights(0.30, 0.11),
            (7, _) | (12, 7) => Matrix::Weights(0.212, 0.087),
            (8, _) if of.is_full_range => Matrix::YCgCo,
            (12, primaries) => {
                let [r, b] = weights(primaries)?;
                Matrix::Weights(r, b)
            }
            _ => return None,
        };
        let is_fixed = matches!(matrix, Matrix::Fixed(_));
        let is_quarter = !color.is_mono && color.subsampling == [1, 1];
        let is_whole = color.depth == 8 || color.depth == 10 && !color.is_mono || is_quarter;
        Some(Conversion {
            matrix,
            color,
            is_full_range: of.is_full_range,
            dropped: if is_fixed && !is_whole {
                color.depth - 8
            } else {
                0
            },
            is_blocky: is_fixed && color.depth == 12 && is_quarter,
        })
    }

    /// Makes a row of the picture. Its colours are multiplied by the alpha where there is one and `multiplies`.
    pub fn row(
        &self,
        frame: &Frame,
        alpha: Option<&Frame>,
        multiplies: bool,
        y: usize,
        to: &mut [[u8; 4]],
    ) {
        let planes = &frame.planes;
        match alpha {
            Some(alpha) => self.alpha(alpha, y, to),
            None => to.iter_mut().for_each(|pixel| pixel[3] = 255),
        }
        let luma = &planes[0].row(y)[..to.len()];
        // Alpha as it was before it had 8 bits, which only the forms that multiply by it want.
        let part = |x: usize| match alpha {
            Some(of) if multiplies && self.multiplies_floats() => {
                let most = (1 << of.color.depth) - 1;
                whole(&of.color, of.planes[0].row(y)[x]) as f32 / most as f32
            }
            _ => 1.0,
        };
        if self.color.is_mono {
            let none = [1 << (self.color.depth - 1); 4];
            for (x, (to, luma)) in to.iter_mut().zip(luma).enumerate() {
                let rgb = match self.matrix {
                    Matrix::Fixed(of) => self.fixed(of, *luma, none, none),
                    _ => [byte(self.level(*luma).clamp(0.0, 1.0) * part(x)); 3],
                };
                to[..3].copy_from_slice(&rgb);
            }
        } else {
            let halves = self.color.subsampling.map(usize::from);
            let [width, height] = [planes[1].width, planes[1].height];
            let rows = match (halves[1] == 1, self.is_blocky) {
                (false, _) => [y, y],
                (true, true) => [y / 2, y / 2],
                (true, false) => beside(y, height),
            };
            let [u, v] = [&planes[1], &planes[2]].map(|plane| rows.map(|row| plane.row(row)));
            let is_fixed = matches!(self.matrix, Matrix::Fixed(_));
            for (x, (to, luma)) in to.iter_mut().zip(luma).enumerate() {
                let columns = match halves[0] == 1 {
                    false => [x, x],
                    // libyuv has nothing to mix the last column with.
                    true if self.is_blocky || is_fixed && x + 1 == planes[0].width => {
                        [x / 2, x / 2]
                    }
                    true => beside(x, width),
                };
                let four = |of: &[&[u16]; 2]| {
                    let [a, b] = of.map(|row| columns.map(|column| row[column]));
                    [a[0], a[1], b[0], b[1]]
                };
                let rgb = match self.matrix {
                    Matrix::Fixed(of) => self.fixed(of, *luma, four(&u), four(&v)),
                    _ => {
                        let part = part(x);
                        let rgb = self.floats(*luma, four(&u), four(&v));
                        rgb.map(|of| byte(of.clamp(0.0, 1.0) * part))
                    }
                };
                to[..3].copy_from_slice(&rgb);
            }
        }
        if alpha.is_some() && multiplies && !self.multiplies_floats() {
            multiply(to);
        }
    }

    /// Whether libavif multiplies by alpha before it rounds: where it has no faster form.
    fn multiplies_floats(&self) -> bool {
        match self.matrix {
            Matrix::Identity => self.color.depth > 8 || !self.is_full_range,
            Matrix::YCgCo => true,
            Matrix::Weights(..) => !self.color.is_mono && self.color.subsampling != [0, 0],
            Matrix::Fixed(_) => false,
        }
    }

    /// libyuv's, of a sample of luma and the four nearest of each chroma plane.
    #[inline]
    fn fixed(&self, of: Fixed, y: u16, u: [u16; 4], v: [u16; 4]) -> [u8; 3] {
        let Fixed([by_y, bias, u_blue, u_green, v_green, v_red]) = of;
        let depth = self.color.depth - self.dropped;
        // ScaleRowUp2_Bilinear, and the 8 bits that are left of what it makes.
        let smooth = |of: [u16; 4]| {
            let [a, b, c, d] = of.map(|sample| i32::from(sample >> self.dropped));
            (((9 * a + 3 * b + 3 * c + d + 8) >> 4) >> (depth - 8)) - 128
        };
        let (u, v) = (smooth(u), smooth(v));
        // Luma as 16 bits, its upper ones again below.
        let y = u32::from(y >> self.dropped);
        let y = y << (16 - depth) | y >> (2 * depth - 16);
        let y = ((y * by_y as u32) >> 16) as i32 + bias;
        [y + v * v_red, y - u * u_green - v * v_green, y + u * u_blue]
            .map(|of| (of >> 6).clamp(0, 255) as u8)
    }

    /// libavif's, of the same.
    fn floats(&self, y: u16, u: [u16; 4], v: [u16; 4]) -> [f32; 3] {
        let y = self.level(y);
        let mix = |of: [u16; 4]| {
            let [a, b, c, d] = of.map(|sample| self.difference(sample));
            a * (9.0 / 16.0) + b * (3.0 / 16.0) + c * (3.0 / 16.0) + d * (1.0 / 16.0)
        };
        let [u, v] = match (self.matrix, self.color.subsampling) {
            (Matrix::Identity, _) => [self.level(u[0]), self.level(v[0])],
            (_, [0, _]) => [self.difference(u[0]), self.difference(v[0])],
            _ => [mix(u), mix(v)],
        };
        match self.matrix {
            Matrix::Weights(r, b) => {
                let g = 1.0 - r - b;
                [
                    y + (2.0 * (1.0 - r)) * v,
                    y - (2.0 * ((r * (1.0 - r) * v) + (b * (1.0 - b) * u))) / g,
                    y + (2.0 * (1.0 - b)) * u,
                ]
            }
            Matrix::YCgCo => {
                let t = y - u;
                [t + v, y + u, t - v]
            }
            Matrix::Identity | Matrix::Fixed(_) => [v, y, u],
        }
    }

    /// A sample of luma as a part of its range.
    fn level(&self, sample: u16) -> f32 {
        let shift = self.color.depth - 8;
        let (from, range) = match self.is_full_range {
            true => (0, (1 << self.color.depth) - 1),
            false => (16 << shift, 219 << shift),
        };
        (f32::from(sample) - from as f32) / range as f32
    }

    /// One of chroma, which is none in the middle.
    fn difference(&self, sample: u16) -> f32 {
        let range = match self.is_full_range {
            true => (1 << self.color.depth) - 1,
            false => 224 << (self.color.depth - 8),
        };
        (f32::from(sample) - (1 << (self.color.depth - 1)) as f32) / range as f32
    }

    /// Makes a row of alpha from the luma of its own picture.
    fn alpha(&self, of: &Frame, y: usize, to: &mut [[u8; 4]]) {
        let color = &of.color;
        let depth = u32::from(color.depth);
        let most = (1 << depth) - 1;
        // libyuv takes the upper bits, but where it has no form with alpha.
        let is_cut =
            matches!(self.matrix, Matrix::Fixed(_)) && !self.is_blocky && !self.color.is_mono;
        for (to, sample) in to.iter_mut().zip(of.planes[0].row(y)) {
            let alpha = whole(color, *sample);
            to[3] = match is_cut || depth == 8 {
                true => (alpha >> (depth - 8)) as u8,
                false => byte(alpha as f32 / most as f32),
            };
        }
    }
}

/// ARGBAttenuate: the colours multiplied by their alpha.
fn multiply(pixels: &mut [[u8; 4]]) {
    for [color @ .., alpha] in pixels {
        for part in color {
            *part = ((u32::from(*part) * u32::from(*alpha) + 255) >> 8) as u8;
        }
    }
}

/// Of a part that is from 0 to 1.
fn byte(of: f32) -> u8 {
    (0.5 + of * 255.0) as u8
}

/// avifLimitedToFullY, of a sample of alpha that has the restricted range.
fn whole(color: &Color, sample: u16) -> i32 {
    let sample = i32::from(sample);
    if color.is_full_range {
        return sample;
    }
    let (from, range, most) = (
        16 << (color.depth - 8),
        219 << (color.depth - 8),
        (1 << color.depth) - 1,
    );
    (((sample - from) * most + range / 2) / range).clamp(0, most)
}

/// Of a sample's place, those of the nearest and the next nearest of a halved plane's `count`.
fn beside(at: usize, count: usize) -> [usize; 2] {
    let near = at / 2;
    let next = if at % 2 == 0 {
        near.saturating_sub(1)
    } else {
        (near + 1).min(count - 1)
    };
    [near, next]
}

/// The parts of luma that follow from H.273's primaries: its equations 32 to 37.
fn weights(primaries: u16) -> Option<[f32; 2]> {
    let [rx, ry, gx, gy, bx, by, wx, wy] = match primaries {
        4 => [0.67, 0.33, 0.21, 0.71, 0.14, 0.08, 0.31, 0.316],
        8 => [0.681, 0.319, 0.243, 0.692, 0.145, 0.049, 0.310, 0.316],
        10 => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.3333, 0.3333],
        11 => [0.680, 0.320, 0.265, 0.690, 0.150, 0.060, 0.314, 0.351],
        12 => [0.680, 0.320, 0.265, 0.690, 0.150, 0.060, 0.3127, 0.3290],
        22 => [0.630, 0.340, 0.295, 0.605, 0.155, 0.077, 0.3127, 0.3290],
        _ => return None,
    };
    let [rz, gz, bz, wz]: [f32; 4] = [1.0 - rx - ry, 1.0 - gx - gy, 1.0 - bx - by, 1.0 - wx - wy];
    let below =
        wy * (rx * (gy * bz - by * gz) + gx * (by * rz - ry * bz) + bx * (ry * gz - gy * rz));
    let r = ry * (wx * (gy * bz - by * gz) + wy * (bx * gz - gx * bz) + wz * (gx * by - bx * gy))
        / below;
    let b = by * (wx * (ry * gz - gy * rz) + wy * (gx * rz - rx * gz) + wz * (rx * gy - gx * ry))
        / below;
    Some([r, b])
}
