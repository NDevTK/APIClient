//! What is done to pictures: a blur (`SkBlurEngine.cpp`), a shadow (`SkDropShadowImageFilter.cpp`), the least or the most around a pixel
//! (`SkMorphologyImageFilter.cpp`), one repeated (`SkCropImageFilter.cpp`), and two as one (`SkBlendImageFilter.cpp`).

use super::color::Colors;
use crate::gauss;
use crate::mode::{Mode, rounded};
use crate::path::Area;
use crate::shadow::Boxes;
use crate::spare;
use crate::tile::{Pixel, Tile};

/// GaussPass of SkBlurEngine.cpp, or none where its boxes are a pixel long.
pub struct Blur(Option<Boxes>);

impl Blur {
    pub fn new(sigma: f32) -> Blur {
        // SkBlurImageFilter.cpp, kMaxSigma.
        let boxes = (sigma > 0.0).then(|| Boxes::new(sigma.min(532.0)));
        Blur(boxes.filter(|boxes| boxes.reach() > 0))
    }

    pub fn reach(&self) -> i32 {
        self.0.as_ref().map_or(0, |boxes| boxes.reach() as i32)
    }

    pub fn is_long(&self) -> bool {
        self.0.as_ref().is_some_and(gauss::is_long)
    }
}

/// Along the rows, and then down.
pub fn blur(tile: &mut Tile, [across, down]: &[Blur; 2]) {
    let width = tile.area.width() as usize;
    if width == 0 || tile.pixels.is_empty() {
        return;
    }
    if let Some(across) = &across.0 {
        let mut turned = spare::clear(tile.pixels.len());
        gauss::turn(&tile.pixels, width, &mut turned);
        let height = tile.area.height() as usize;
        gauss::down(across, turned.as_flattened_mut(), height * 4);
        gauss::turn(&turned, height, &mut tile.pixels);
        spare::give(turned);
    }
    if let Some(down) = &down.0 {
        gauss::down(down, tile.pixels.as_flattened_mut(), width * 4);
    }
}

/// The same of how much there is of each pixel alone.
fn blur_cover(cover: &mut Vec<u8>, width: usize, [across, down]: &[Blur; 2]) {
    if cover.is_empty() {
        return;
    }
    if let Some(across) = &across.0 {
        let height = cover.len() / width;
        let mut turned = gauss::turned(cover, width);
        gauss::down(across, &mut turned, height);
        gauss::turn(&turned, height, cover);
    }
    if let Some(down) = &down.0 {
        gauss::down(down, cover, width);
    }
}

/// How many whole pixels something is moved by, and what is left: none where that is next to nothing.
pub fn apart(by: [f32; 2]) -> ([i32; 2], [f32; 2]) {
    const LEAST: f32 = 1e-3;
    let whole = by.map(|by| (by + LEAST).floor());
    let rest = [0, 1].map(|axis| by[axis] - whole[axis]);
    let rest = rest.map(|rest| if rest < LEAST { 0.0 } else { rest });
    (whole.map(|whole| whole as i32), rest)
}

/// Only how much is there counts for the shadow.
pub fn shadow(
    tile: &Tile,
    mut colors: Colors<'_>,
    by: [f32; 2],
    of: &[Blur; 2],
    [r, g, b, alpha]: [f32; 4],
) -> Vec<Pixel> {
    let (width, height) = (tile.area.width(), tile.area.height());
    let mut cover: Vec<u8> = tile
        .pixels
        .iter()
        .map(|pixel| (colors.of(*pixel)[3] + 0.5) as u8)
        .collect();
    blur_cover(&mut cover, width as usize, of);
    let own = [r, g, b, 1.0].map(|v| v * 255.0);
    let seen = |x: i32, y: i32| {
        if !(0..width).contains(&x) || !(0..height).contains(&y) {
            return 0;
        }
        cover[y as usize * width as usize + x as usize]
    };
    let ([x, y], [across, down]) = apart(by);
    // Beside a whole number of pixels each is of those that it is between.
    let is_even = across == 0.0 && down == 0.0;
    let covered = |cover: f32| {
        let cover = alpha * cover / 255.0;
        own.map(|v| (v * cover + 0.5) as u8)
    };
    let places = (0..height).flat_map(|down| (0..width).map(move |across| (across - x, down - y)));
    if is_even {
        let all: [Pixel; 256] = std::array::from_fn(|cover| covered(cover as f32));
        return places.map(|(x, y)| all[usize::from(seen(x, y))]).collect();
    }
    let one = |(x, y): (i32, i32)| {
        let seen = |x, y| f32::from(seen(x, y));
        let row = |y| seen(x, y) * (1.0 - across) + seen(x - 1, y) * across;
        covered(row(y) * (1.0 - down) + row(y - 1) * down)
    };
    places.map(one).collect()
}

/// The most of each of the four around a pixel, or the least, so far to both sides. What is within that of an edge of the tile is wrong.
pub fn spread(tile: &mut Tile, is_most: bool, [across, down]: [i32; 2]) {
    let width = tile.area.width() as usize;
    if width == 0 || tile.pixels.is_empty() {
        return;
    }
    let one = |a: u8, b: u8| if is_most { a.max(b) } else { a.min(b) };
    // Of what begins at each pixel and is `stride` apart, for so many in a row: each step has twice as many, and the last those that are left.
    let along = |pixels: &mut [Pixel], stride: usize, reach: i32| {
        let whole = 2 * reach.max(0) as usize + 1;
        let mut has = 1;
        while has < whole {
            let step = has.min(whole - has) * stride;
            for at in 0..pixels.len().saturating_sub(step) {
                let next = pixels[at + step];
                pixels[at] = std::array::from_fn(|of| one(pixels[at][of], next[of]));
            }
            has += step / stride;
        }
    };
    for row in tile.pixels.chunks_exact_mut(width) {
        let reach = (across.max(0) as usize).min(width);
        along(row, 1, reach as i32);
        row.copy_within(..width - reach, reach);
    }
    let reach = down.max(0).min(tile.area.height());
    along(&mut tile.pixels, width, reach);
    let count = tile.pixels.len();
    let by = reach as usize * width;
    tile.pixels.copy_within(..count - by, by);
}

/// What is in `of` again and again, over an area.
pub fn repeated(tile: &Tile, of: Area, area: Area) -> Tile {
    let mut to = Tile::new(area);
    let seen = of.meet(tile.area);
    if seen.is_empty() || area.is_empty() {
        return to;
    }
    let within = |at: i32, from: i32, size: i32| from + (at - from).rem_euclid(size);
    for (y, row) in (area.top..).zip(to.pixels.chunks_exact_mut(area.width() as usize)) {
        let y = within(y, of.top, of.height());
        if !(seen.top..seen.bottom).contains(&y) {
            continue;
        }
        let from = &tile.pixels[(y - tile.area.top) as usize * tile.area.width() as usize..];
        for (x, pixel) in (area.left..).zip(row) {
            let x = within(x, of.left, of.width());
            if (seen.left..seen.right).contains(&x) {
                *pixel = from[(x - tile.area.left) as usize];
            }
        }
    }
    to
}

/// How two pictures are one.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mix {
    Mode(Mode),
    /// By what the product counts, the first, the second, and what is added.
    Sum([f32; 4]),
}

impl Mix {
    fn of(self, over: [f32; 4], below: [f32; 4]) -> [f32; 4] {
        match self {
            Mix::Mode(mode) => mode.lay_floats(over, 1.0, below),
            Mix::Sum([both, first, second, more]) => {
                let one = |at: usize| {
                    let sum = both * over[at] * below[at] + first * over[at] + second * below[at];
                    (sum + more).clamp(0.0, 1.0)
                };
                let alpha = one(3);
                // No colour is more than its alpha.
                [
                    one(0).min(alpha),
                    one(1).min(alpha),
                    one(2).min(alpha),
                    alpha,
                ]
            }
        }
    }
}

/// A picture with what its colours go through first.
pub type Colored<'t> = Option<(&'t Tile, Colors<'t>)>;

/// Two pictures as one, over an area.
pub fn mixed(mix: Mix, [over, below]: [Colored<'_>; 2], area: Area) -> Tile {
    let mut to = Tile::new(area);
    let mut all = [over, below];
    let width = area.width().max(1) as usize;
    for (y, row) in (area.top..).zip(to.pixels.chunks_exact_mut(width)) {
        for (x, pixel) in (area.left..).zip(row) {
            let [over, below] = all.each_mut().map(|of| match of {
                None => [0.0; 4],
                Some((tile, colors)) => colors.of(tile.at(x, y)).map(|v| v / 255.0),
            });
            *pixel = mix.of(over, below).map(rounded);
        }
    }
    to
}
