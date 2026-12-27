//! A blurred shape in one colour, as Skia has it on the processor: that of a rectangle is computed (`SkBlurMask.cpp`), and that of any other
//! is its coverage, blurred along the rows and then down (`SkMaskBlurFilter.cpp`). Measured in Chrome 159 drawing in software.

use crate::image::Album;
use crate::list::{Plain, Shape, draw_alone};
use crate::matrix::Matrix;
use crate::path::{Area, Path};
use crate::tile::{Pixel, Tile, premultiplied};

/// What the area of an item is filled with: css-backgrounds-3 §6.1.2.
#[derive(Clone, PartialEq, Debug)]
pub struct Shadow {
    pub of: Shape,
    /// The standard deviation of the blur.
    pub sigma: f32,
    pub color: [u8; 4],
}

/// One as it is on the screen.
pub struct Made {
    mask: Mask,
    pub(crate) color: Pixel,
}

/// How much of the shadow each pixel has.
enum Mask {
    /// From a corner on: the product of what its column and its row have.
    Rect([i32; 2], [Side; 2]),
    Any(Area, Vec<u8>),
    Nothing,
}

/// What a row over a blurred rectangle has, but for so many pixels in its middle, where all is as there.
struct Side {
    row: Vec<u8>,
    more: i32,
}

impl Side {
    fn new(length: i32, sigma: f32) -> Side {
        let kept = length.min(2 * (6.0 * sigma).ceil() as i32 + 4);
        Side {
            row: scanline(kept, sigma),
            more: length - kept,
        }
    }

    fn at(&self, x: i32) -> u8 {
        let middle = self.row.len() as i32 / 2;
        let x = match x {
            _ if x <= middle => x,
            _ => x.saturating_sub(self.more).max(middle),
        };
        let at = usize::try_from(x).ok().and_then(|x| self.row.get(x));
        at.copied().unwrap_or(0)
    }
}

/// gaussianIntegral of SkBlurMask.cpp: how much of a blurred edge is there, so far from it in parts of two deviations.
fn integral(x: f32) -> f32 {
    let (x2, x3) = (x * x, x * x * x);
    match x {
        _ if x > 1.5 => 0.0,
        _ if x < -1.5 => 1.0,
        _ if x > 0.5 => 0.5625 - (x3 / 6.0 - 3.0 * x2 * 0.25 + 1.125 * x),
        _ if x > -0.5 => 0.5 - (0.75 * x - x3 / 3.0),
        _ => 0.4375 + (-x3 / 6.0 - 3.0 * x2 * 0.25 - 1.125 * x),
    }
}

/// ComputeBlurProfile and ComputeBlurredScanline: a row over a rectangle that is so wide.
fn scanline(width: i32, sigma: f32) -> Vec<u8> {
    let size = (6.0 * sigma).ceil() as i32;
    let (blurred, by) = (width + 2 * (size / 2), 1.0 / (2.0 * sigma));
    let byte = |v: f32| (255.0 * v) as u8;
    debug_assert!(size <= width, "a smaller one is blurred as any shape");
    let center = size >> 1;
    let profile = |x: i32| match x {
        0 => 255,
        x => 255 - byte(integral((center as f32 - x as f32 - 0.5) * by)),
    };
    let profile: Vec<u8> = (0..size).map(profile).collect();
    // How far each is from the edge, inside of which all is there.
    let of = |x: i32| {
        let far = ((x << 1) + 1 - blurred).abs() - (width - (size & !1));
        profile[(far >> 1).clamp(0, size - 1) as usize]
    };
    (0..blurred).map(of).collect()
}

/// The weights of a narrow blur, from the middle on: calculate_bessel_factors of SkGaussFilter.cpp.
fn narrow(sigma: f64) -> Vec<u32> {
    let variance = sigma * sigma;
    let mut term = 1.0;
    let mut whole = 1.0;
    for k in 1..40 {
        term *= variance / f64::from(k);
        whole += term;
    }
    // The modified Bessel function of the first kind, over e to its argument.
    let weight = |n: i32| {
        let half = variance / 2.0;
        let mut term = (1..=n).fold(1.0, |term, k| term * half / f64::from(k));
        let mut sum = term;
        for k in 1..40 {
            term *= half * half / (f64::from(k) * f64::from(k + n));
            sum += term;
        }
        sum / whole
    };
    let mut weights = vec![weight(0)];
    while weights.len() < 6 {
        let next = weight(weights.len() as i32);
        if next <= 0.01 {
            break;
        }
        weights.push(next);
    }
    let rest: f64 = weights[1..].iter().sum();
    let whole = weights[0] + 2.0 * rest;
    let parts = |weight: &f64| (weight / whole * 65536.0).round() as u32;
    weights.iter().map(parts).collect()
}

/// PlanGauss of SkMaskBlurFilter.cpp and GaussPass of SkBlurEngine.cpp: three boxes behind each other, each so long.
pub(crate) struct Boxes(usize);

impl Boxes {
    pub(crate) fn new(sigma: f32) -> Boxes {
        let window = f64::from(sigma) * 3.0 * (2.0 * std::f64::consts::PI).sqrt() / 4.0 + 0.5;
        Boxes((window.floor() as usize).max(1))
    }

    /// How long each is.
    pub(crate) fn lengths(&self) -> [usize; 3] {
        let window = self.0;
        [
            window,
            window,
            window + usize::from(window.is_multiple_of(2)),
        ]
    }

    /// What a sum of all three is multiplied by, in parts of 2^32.
    pub(crate) fn weight(&self) -> u64 {
        let [first, second, third] = self.lengths();
        ((1u64 << 32) as f64 / (first * second * third) as f64).round() as u64
    }

    /// How much longer a row becomes at each end.
    pub(crate) fn reach(&self) -> usize {
        match self.0 {
            window if window % 2 == 1 => 3 * ((window - 1) / 2),
            window => 3 * (window / 2) - 1,
        }
    }

    pub(crate) fn row(&self, from: &[u8]) -> Vec<u8> {
        let mut row: Vec<u64> = from.iter().map(|v| u64::from(*v)).collect();
        for size in self.lengths() {
            let mut sum = 0;
            let one = |x: usize| {
                sum += row.get(x).copied().unwrap_or(0);
                if x >= size {
                    sum -= row.get(x - size).copied().unwrap_or(0);
                }
                sum
            };
            row = (0..row.len() + size - 1).map(one).collect();
        }
        let length = from.len() + 2 * self.reach();
        debug_assert_eq!(row.len(), length, "three boxes reach as far as it says");
        let weight = self.weight();
        let whole = |sum: u64| ((sum * weight + (1 << 31)) >> 32) as u8;
        row.into_iter().map(whole).collect()
    }
}

/// How far a blur reaches, and one of a row that is longer by that at both ends.
enum Blur {
    /// Weights in parts of 2^16, from the middle on.
    Narrow(Vec<u32>),
    Wide(Boxes),
}

impl Blur {
    fn new(sigma: f32) -> Blur {
        if sigma < 2.0 {
            return Blur::Narrow(narrow(f64::from(sigma)));
        }
        Blur::Wide(Boxes::new(sigma))
    }

    fn reach(&self) -> usize {
        match self {
            Blur::Narrow(weights) => weights.len() - 1,
            Blur::Wide(boxes) => boxes.reach(),
        }
    }

    fn row(&self, from: &[u8]) -> Vec<u8> {
        let weights = match self {
            Blur::Narrow(weights) => weights,
            Blur::Wide(boxes) => return boxes.row(from),
        };
        let reach = self.reach();
        let at = |x: isize| match usize::try_from(x) {
            Ok(x) => from.get(x).copied().map_or(0, u32::from),
            Err(_) => 0,
        };
        let one = |x: usize| {
            let x = x as isize - reach as isize;
            let sides = weights.iter().zip(0..).skip(1);
            // In parts of 256, each product without what it has beyond them.
            let part = |v: u32, weight: u32| (v * weight) >> 8;
            let sides = sides.map(|(w, by)| part(at(x - by), *w) + part(at(x + by), *w));
            ((part(at(x), weights[0]) + sides.sum::<u32>() + 128) >> 8).min(255) as u8
        };
        (0..from.len() + 2 * reach).map(one).collect()
    }
}

/// The rows of a picture of coverage as its columns.
fn turned(pixels: &[u8], width: usize) -> Vec<u8> {
    let height = pixels.len() / width;
    let of = |x: usize| (0..height).map(move |y| pixels[y * width + x]);
    (0..width).flat_map(of).collect()
}

fn along(pixels: &[u8], width: usize, blur: &Blur) -> Vec<u8> {
    let rows = pixels.chunks_exact(width);
    rows.flat_map(|row| blur.row(row)).collect()
}

/// So much of the shape is blurred as reaches what is seen: ComputeMaskBounds of SkMaskFilterBase.cpp.
fn blurred(path: &Path, rule: crate::path::Rule, sigma: f32, seen: Area) -> Mask {
    let blur = (3.0 * sigma > 1.0).then(|| Blur::new(sigma));
    let reach = blur.as_ref().map_or(0, Blur::reach);
    let slop = (3.0 * sigma).ceil().min(128.0) as i32;
    let near = Area {
        left: seen.left - slop,
        top: seen.top - slop,
        right: seen.right + slop,
        bottom: seen.bottom + slop,
    };
    let around = path.bounds().map(|of| of.outside().meet(near));
    let Some(around) = around.filter(|area| !area.is_empty()) else {
        return Mask::Nothing;
    };
    let shape = Shape::Path(path.clone(), rule);
    let mut tile = Tile::new(around);
    draw_alone(
        (&shape, Plain::Color([255; 4])),
        &Matrix::IDENTITY,
        &Album::empty(),
        &mut tile,
    );
    let cover: Vec<u8> = tile.pixels.iter().map(|pixel| pixel[3]).collect();
    // SkMaskBlurFilter::hasNoBlur.
    let Some(blur) = blur else {
        return Mask::Any(around, cover);
    };
    let (width, height) = (around.width() as usize, around.height() as usize);
    let across = along(&cover, width, &blur);
    let down = along(&turned(&across, width + 2 * reach), height, &blur);
    let reach = reach as i32;
    let area = Area {
        left: around.left - reach,
        top: around.top - reach,
        right: around.right + reach,
        bottom: around.bottom + reach,
    };
    Mask::Any(area, turned(&down, height + 2 * reach as usize))
}

impl Shadow {
    /// `matrix` leads from the item to the screen, of which this area is seen.
    pub(crate) fn made(&self, matrix: &Matrix, seen: Area) -> Made {
        // SkMatrix::mapRadius, the mean of how much longer both directions become.
        let area = (matrix.a * matrix.d - matrix.b * matrix.c).abs();
        // SkBlurMF::computeXformedSigma.
        let sigma = (self.sigma * area.sqrt()).min(128.0);
        let (path, rule) = self.of.on_screen(matrix);
        let mask = match path.behind_points().as_rect() {
            Some(of) if sigma > 0.0 => {
                let reach = (6.0 * sigma).ceil() as i32 / 2;
                let corner = [of.left, of.top].map(|v| (v - reach as f32 + 0.5).floor() as i32);
                let size = [(of.left, of.right), (of.top, of.bottom)]
                    .map(|(from, to)| ((to + 0.5).floor() - (from + 0.5).floor()) as i32);
                // SkBlurMF::filterRectsToNine: one that is small beside its blur is blurred as any shape.
                match size.iter().all(|side| *side > 2 * reach + 2) {
                    true => Mask::Rect(corner, size.map(|side| Side::new(side, sigma))),
                    false => blurred(&path, rule, sigma, seen),
                }
            }
            _ => blurred(&path, rule, sigma, seen),
        };
        Made {
            mask,
            color: premultiplied(self.color),
        }
    }
}

impl Made {
    /// How much of the colour a pixel has.
    pub(crate) fn at(&self, x: i32, y: i32) -> u8 {
        match &self.mask {
            Mask::Nothing => 0,
            Mask::Rect([left, top], [across, down]) => {
                let (x, y) = (x.saturating_sub(*left), y.saturating_sub(*top));
                crate::tile::product(across.at(x), down.at(y))
            }
            Mask::Any(area, pixels) => {
                let is_in = area.left <= x && x < area.right && area.top <= y && y < area.bottom;
                match is_in {
                    true => {
                        let row = (y - area.top) as usize * area.width() as usize;
                        pixels[row + (x - area.left) as usize]
                    }
                    false => 0,
                }
            }
        }
    }
}
