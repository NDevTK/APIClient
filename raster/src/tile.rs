//! The pixels of a tile and what is blended into them, as Skia does it on the processor: a colour by `SkBlitter_ARGB32.cpp`, a
//! gradient by `SkRasterPipelineBlitter.cpp`. Measured in Chrome 159, whose canvas drew in software.

use crate::gradient::Shades;
use crate::image::Made;
use crate::lanes::{Lanes, Once, lanes};
use crate::mode::{Laid, Mode, rounded};
use crate::path::Area;
use crate::repeat;
use crate::rows::Sink;
use crate::shadow;
use crate::spare;
use crate::tiled;
use std::ops::Range;

/// Red, green, blue and alpha of eight bits, the first three multiplied by the last.
pub type Pixel = [u8; 4];

/// A part of a picture.
#[derive(Clone)]
pub struct Tile {
    pub area: Area,
    /// Its rows, one behind the other.
    pub pixels: Vec<Pixel>,
}

impl Drop for Tile {
    fn drop(&mut self) {
        spare::give(std::mem::take(&mut self.pixels));
    }
}

impl Tile {
    pub fn new(area: Area) -> Tile {
        let count = area.width().max(0) as usize * area.height().max(0) as usize;
        Tile {
            area,
            pixels: spare::clear(count),
        }
    }

    /// What it has of an area that lies in its own.
    pub fn part(self, area: Area) -> Tile {
        match area == self.area {
            true => self,
            false => self.piece(area),
        }
    }

    /// A copy of what it has of an area that lies in its own.
    pub fn piece(&self, area: Area) -> Tile {
        let mut to = Tile::new(area);
        let rows = to.pixels.chunks_exact_mut(area.width().max(1) as usize);
        for (y, row) in (area.top..).zip(rows) {
            row.copy_from_slice(&self.pixels[self.within(y, area.left, area.right)]);
        }
        to
    }

    /// Has the pixels of another picture that lies in its area.
    pub fn put(&mut self, part: &Tile) {
        let rows = part.pixels.chunks_exact(part.area.width().max(1) as usize);
        for (y, row) in (part.area.top..).zip(rows) {
            let place = self.within(y, part.area.left, part.area.right);
            self.pixels[place].copy_from_slice(row);
        }
    }

    /// Its pixels, which are gone from it.
    pub fn take(mut self) -> Vec<Pixel> {
        std::mem::take(&mut self.pixels)
    }

    /// Lays this picture on another that has its area with an alpha, as SkBlendARGB32 does.
    pub(crate) fn lay_on(&self, below: &mut Tile, opacity: f32) {
        let part = (opacity.clamp(0.0, 1.0) * 255.0 + 0.5) as u32 + 1;
        let Area { left, right, .. } = self.area;
        let rows = self.pixels.chunks_exact((right - left).max(1) as usize);
        for (y, own) in (self.area.top..).zip(rows) {
            lay_group(own, part, below.row(y, left, right));
        }
    }

    /// The pixels of a row between two places, which lie inside.
    pub(crate) fn row(&mut self, y: i32, left: i32, right: i32) -> &mut [Pixel] {
        let within = self.within(y, left, right);
        &mut self.pixels[within]
    }

    /// The same to be read.
    pub(crate) fn seen(&self, y: i32, left: i32, right: i32) -> &[Pixel] {
        &self.pixels[self.within(y, left, right)]
    }

    /// The pixel at a place inside.
    pub(crate) fn at(&self, x: i32, y: i32) -> Pixel {
        self.pixels[self.within(y, x, x).start]
    }

    fn within(&self, y: i32, left: i32, right: i32) -> Range<usize> {
        let start = (y - self.area.top) as usize * self.area.width() as usize;
        let of = |x: i32| start + (x - self.area.left) as usize;
        of(left)..of(right)
    }
}

/// A row of a group on what is below it.
fn lay_group(all: &[Pixel], part: u32, below: &mut [Pixel]) {
    for (pixel, over) in below.iter_mut().zip(all) {
        // Most of a group is empty often, and that leaves what is below.
        if *over == [0; 4] {
            continue;
        }
        let rest = 0xFFFF - u32::from(over[3]) * part;
        let rest = (rest + (rest >> 8)) >> 8;
        for (own, over) in pixel.iter_mut().zip(over) {
            *own = ((u32::from(*over) * part + u32::from(*own) * rest) >> 8) as u8;
        }
    }
}

/// What a shape is filled with.
pub enum Ink<'s> {
    Flat(Pixel),
    /// For a glyph, whose mask Skia lays on by other numbers.
    Glyph(Pixel),
    /// With what is left of its alpha.
    Shades(&'s Shades, f32),
    Image(&'s Made),
    Repeated(&'s repeat::Made),
    Tiled(&'s tiled::Made<'s>),
    /// The same, whose colours are no bytes before they are laid on what is below.
    Pattern(&'s tiled::Made<'s>, f32),
    Shadow(&'s shadow::Made),
    /// The picture of a group, with a part of its alpha.
    Layer(&'s Tile, u8),
}

/// The product of two numbers of 255 parts, rounded.
pub fn product(a: u8, b: u8) -> u8 {
    let v = u32::from(a) * u32::from(b) + 128;
    ((v + (v >> 8)) >> 8) as u8
}

/// A colour of 255 parts, multiplied by its alpha.
pub fn premultiplied([r, g, b, a]: [u8; 4]) -> Pixel {
    [product(r, a), product(g, a), product(b, a), a]
}

/// A pixel with its colours no longer multiplied by its alpha, as SkRasterPipeline's `unpremul` has it.
pub fn straight([r, g, b, a]: Pixel) -> Pixel {
    const PART: f32 = 1.0 / 255.0;
    if a == 0 {
        return [0; 4];
    }
    let by = 1.0 / (f32::from(a) * PART);
    let of = |v: u8| (f32::from(v) * PART * by).clamp(0.0, 1.0) * 255.0;
    let [r, g, b] = [r, g, b].map(|v| of(v).round_ties_even() as u8);
    [r, g, b, a]
}

/// A share of 256 parts.
fn share(v: u8, of: u32) -> u8 {
    ((u32::from(v) * of) >> 8) as u8
}

/// blit_mask_d32_a8_general, whose shorter forms for black and for what has no alpha give the same.
fn mask_one(color: Pixel, cover: u8, pixel: &mut Pixel) {
    let of = |v: u8, part: u8| ((u32::from(v) * u32::from(part) + u32::from(v)) >> 8) as u8;
    let color = color.map(|v| of(v, cover));
    *pixel = std::array::from_fn(|at| color[at] + of(pixel[at], 255 - color[3]));
}

/// Lays a colour over pixels, all with the same coverage.
fn cover_with(color: Pixel, cover: u8, pixels: &mut [Pixel]) {
    let color = match cover {
        255 => color,
        cover => color.map(|v| share(v, u32::from(cover) + 1)),
    };
    match color[3] {
        0 => {}
        255 => pixels.fill(color),
        alpha => {
            // Several pixels at a time, which a processor does in one step.
            let left = 256 - u16::from(alpha);
            let lay =
                |byte: &mut u8, color: u8| *byte = color + ((u16::from(*byte) * left) >> 8) as u8;
            let colors: [u8; 32] = std::array::from_fn(|i| color[i % 4]);
            let (many, rest) = pixels.as_flattened_mut().as_chunks_mut::<32>();
            for bytes in many {
                for (byte, color) in bytes.iter_mut().zip(colors) {
                    lay(byte, color);
                }
            }
            for (byte, color) in rest.iter_mut().zip(colors) {
                lay(byte, color);
            }
        }
    }
}

/// Lays pixels over others, all with the same coverage: SkARGB32_Shader_Blitter, for a picture that may let something through, which
/// any is taken to do.
fn lay_row(own: &[Pixel], cover: u8, pixels: &mut [Pixel]) {
    let part = u32::from(cover) + 1;
    for (pixel, own) in pixels.iter_mut().zip(own) {
        let rest = match cover {
            255 => 256 - u32::from(own[3]),
            _ => {
                let rest = 0xFFFF - u32::from(own[3]) * part;
                (rest + (rest >> 8)) >> 8
            }
        };
        *pixel = std::array::from_fn(|i| {
            let (own, below) = (u32::from(own[i]), u32::from(pixel[i]));
            ((own * part + below * rest) >> 8) as u8
        });
    }
}

/// The same by SkRasterPipeline's stages of low precision, which draw what is turned or repeated.
fn lay_turned(own: &[Pixel], cover: u8, pixels: &mut [Pixel]) {
    let part = |a: u8, b: u8| (u32::from(a) * u32::from(b)).div_ceil(256) as u8;
    for (pixel, own) in pixels.iter_mut().zip(own) {
        let own = own.map(|v| part(v, cover));
        *pixel = std::array::from_fn(|i| own[i] + product(pixel[i], 255 - own[3]));
    }
}

/// The formula that Skia has for two pixels beside each other.
fn cover_one(color: Pixel, cover: u8, pixel: &mut Pixel) {
    let cover = u32::from(cover);
    let (own, other) = match color {
        [0, 0, 0, 255] => return cover_with(color, cover as u8, std::slice::from_mut(pixel)),
        [.., 255] => {
            let own = cover + (cover >> 7);
            (own, 256 - own)
        }
        [.., alpha] => {
            let own = cover + 1;
            let left = 0xFFFF - u32::from(alpha) * own;
            (own, (left + (left >> 8)) >> 8)
        }
    };
    let mix = |i: usize| (u32::from(color[i]) * own + u32::from(pixel[i]) * other) >> 8;
    *pixel = std::array::from_fn(|i| mix(i) as u8);
}

const PART: f32 = 1.0 / 255.0;

/// How much is added to a colour, half a step at most, by where the pixel is, so that a slow gradient has no bands: an ordered
/// dither of 8 by 8.
#[inline(always)]
fn dither(x: i32, y: i32) -> f32 {
    let (x, y) = (x as u32, (x ^ y) as u32);
    let place =
        (y & 1) << 5 | (x & 1) << 4 | (y & 2) << 2 | (x & 2) << 1 | (y & 4) >> 1 | (x & 4) >> 2;
    // Nothing of it is lost, so it is not rounded.
    place as f32 * (2.0 / 128.0) - 63.0 / 128.0
}

/// Lays a gradient over pixels that have the same coverage.
#[derive(Clone, Copy)]
struct Shading<'s> {
    shades: &'s Shades,
    alpha: f32,
    cover: f32,
    mode: Mode,
}

impl Shading<'_> {
    #[inline(always)]
    fn lay<const N: usize>(
        &self,
        x: i32,
        y: i32,
        pixels: &[Pixel; N],
        once: &mut Once,
    ) -> [Pixel; N] {
        let mut color = self.shades.colors::<N>(x, y, once);
        if self.alpha != 1.0 {
            color = color.map(|channel| lanes(|i| channel[i] * self.alpha));
        }
        let by = lanes(|i| dither(x + i as i32, y));
        let alpha = color[3];
        for channel in &mut color[..3] {
            let of = once.fused(&by, &[PART; N], channel);
            *channel = lanes(|i| of[i].min(alpha[i]).max(0.0));
        }
        let color = color.map(|channel| lanes(|i| channel[i].clamp(0.0, 1.0)));
        if self.mode != Mode::SrcOver {
            return std::array::from_fn(|i| {
                let color = [0, 1, 2, 3].map(|of| color[of][i]);
                let below = pixels[i].map(|v| f32::from(v) * PART);
                self.mode.lay_floats(color, self.cover, below).map(rounded)
            });
        }
        let replaces = self.shades.is_opaque && self.alpha == 1.0;
        let left = lanes(|i| 1.0 - color[3][i] * self.cover);
        let mixed: [Lanes<N>; 4] = std::array::from_fn(|of| {
            let color = &color[of];
            let below = lanes(|i| f32::from(pixels[i][of]) * PART);
            match replaces {
                true if self.cover == 1.0 => *color,
                true => once.fused(&lanes(|i| color[i] - below[i]), &[self.cover; N], &below),
                false => once.fused(&below, &left, &lanes(|i| color[i] * self.cover)),
            }
        });
        let mut laid = *pixels;
        for (of, channel) in mixed.iter().enumerate() {
            // The numbers are below 2^23, so what is added leaves them rounded to a whole one, to an even one from the middle.
            const WHOLE: f32 = (1 << 23) as f32;
            for (pixel, v) in laid.iter_mut().zip(channel) {
                pixel[of] = ((v * 255.0).clamp(0.0, 255.0) + WHOLE).to_bits() as u8;
            }
        }
        laid
    }

    fn row(&self, mut x: i32, y: i32, pixels: &mut [Pixel]) {
        const MANY: usize = 16;
        let (many, rest) = pixels.as_chunks_mut::<MANY>();
        for pixels in many {
            let mut once = Once::default();
            let laid = self.lay(x, y, pixels, &mut once);
            if once.is_unsure {
                self.each(x, y, pixels);
            } else {
                *pixels = laid;
            }
            x += MANY as i32;
        }
        self.each(x, y, rest);
    }

    #[inline(never)]
    fn each(&self, x: i32, y: i32, pixels: &mut [Pixel]) {
        for (x, pixel) in (x..).zip(pixels) {
            [*pixel] = self.lay(x, y, &[*pixel], &mut Once::default());
        }
    }
}

/// Fills what a shape covers of a tile.
pub struct Painter<'t> {
    pub tile: &'t mut Tile,
    pub ink: Ink<'t>,
    /// Where the origin of the shape's coordinates is.
    pub origin: [i32; 2],
    pub mode: Mode,
    /// The colour of a flat ink before it was one of bytes, which is what some modes are computed with.
    pub exact: Laid,
    /// Whether all is laid by SkRasterPipeline's stages, as in a picture whose bytes are in another order than those of the screen.
    pub has_stages: bool,
}

impl Painter<'_> {
    /// The colours of a row, but for a gradient's, which are no bytes.
    fn colors(&self, y: i32, [left, right]: [i32; 2], first: i32) -> Vec<Pixel> {
        let mut own = vec![[0; 4]; (right - left) as usize];
        let [x, down] = [left - self.origin[0], y - self.origin[1]];
        match self.ink {
            Ink::Flat(color) | Ink::Glyph(color) => own.fill(color),
            Ink::Image(made) => made.row([x, down], first, &mut own),
            Ink::Repeated(made) => made.row([x, down], &mut own),
            Ink::Tiled(made) => made.row([x, down], first, &mut own),
            Ink::Shadow(made) => {
                for (x, pixel) in (x..).zip(&mut own) {
                    *pixel = made.color.map(|v| product(v, made.at(x, down)));
                }
            }
            Ink::Layer(layer, alpha) => {
                own.copy_from_slice(&layer.pixels[layer.within(y, left, right)]);
                if alpha < 255 {
                    own.iter_mut()
                        .for_each(|pixel| *pixel = pixel.map(|v| product(v, alpha)));
                }
            }
            Ink::Shades(..) | Ink::Pattern(..) => {
                unreachable!("its colours are laid as they are made")
            }
        }
        own
    }

    fn span(&mut self, y: i32, [left, right]: [i32; 2], first: i32, cover: u8) {
        if let Ink::Pattern(made, alpha) = self.ink {
            let ([x, down], mode) = ([left - self.origin[0], y - self.origin[1]], self.mode);
            let cover = f32::from(cover) * PART;
            for (x, pixel) in (x..).zip(self.tile.row(y, left, right)) {
                let below = pixel.map(|v| f32::from(v) * PART);
                *pixel = mode
                    .lay_floats(made.exact([x, down], alpha), cover, below)
                    .map(rounded);
            }
            return;
        }
        let is_layer = matches!(self.ink, Ink::Layer(..));
        if (self.mode != Mode::SrcOver || is_layer) && !matches!(self.ink, Ink::Shades(..)) {
            if !self.mode.is_short() && matches!(self.ink, Ink::Flat(_)) {
                let (mode, exact) = (self.mode, self.exact);
                for pixel in self.tile.row(y, left, right) {
                    *pixel = mode.lay_exact(exact, cover, *pixel);
                }
                return;
            }
            let own = self.colors(y, [left, right], first);
            let is_plain = self.mode == Mode::SrcOver && cover == 255;
            let pixels = self.tile.row(y, left, right);
            for (pixel, own) in pixels.iter_mut().zip(own) {
                match own[3] {
                    255 if is_plain => {
                        *pixel = own;
                        continue;
                    }
                    0 if is_plain && own == [0; 4] => continue,
                    _ => {}
                }
                *pixel = self.mode.lay(own, cover, *pixel);
            }
            return;
        }
        let pixels = self.tile.row(y, left, right);
        match self.ink {
            Ink::Layer(..) | Ink::Pattern(..) => unreachable!("it was laid above"),
            Ink::Flat(color) | Ink::Glyph(color) if self.has_stages => {
                lay_turned(&vec![color; pixels.len()], cover, pixels);
            }
            Ink::Flat(color) => cover_with(color, cover, pixels),
            Ink::Glyph(color) => pixels.iter_mut().for_each(|p| mask_one(color, cover, p)),
            Ink::Image(made) => {
                let mut own = vec![[0; 4]; pixels.len()];
                let [x, y] = [left - self.origin[0], y - self.origin[1]];
                if cover == 255 && !self.has_stages && made.lay([x, y], pixels) {
                    return;
                }
                made.row([x, y], first, &mut own);
                match made.is_straight() && !self.has_stages {
                    true => lay_row(&own, cover, pixels),
                    false => lay_turned(&own, cover, pixels),
                }
            }
            Ink::Repeated(made) => {
                let mut own = vec![[0; 4]; pixels.len()];
                made.row([left - self.origin[0], y - self.origin[1]], &mut own);
                lay_turned(&own, cover, pixels);
            }
            Ink::Tiled(made) => {
                let mut own = vec![[0; 4]; pixels.len()];
                made.row([left - self.origin[0], y - self.origin[1]], first, &mut own);
                lay_row(&own, cover, pixels);
            }
            Ink::Shadow(made) => {
                let y = y - self.origin[1];
                for (x, pixel) in (left - self.origin[0]..).zip(pixels) {
                    mask_one(made.color, product(made.at(x, y), cover), pixel);
                }
            }
            Ink::Shades(shades, alpha) => {
                let shading = Shading {
                    shades,
                    alpha,
                    cover: f32::from(cover) * PART,
                    mode: self.mode,
                };
                shading.row(left - self.origin[0], y - self.origin[1], pixels);
            }
        }
    }

    /// The part of a row from x on that lies in the tile.
    fn part<'c>(&self, x: i32, y: i32, cover: &'c [u8]) -> Option<(i32, i32, &'c [u8])> {
        let (x, y) = (x + self.origin[0], y + self.origin[1]);
        let area = self.tile.area;
        let from = x.max(area.left);
        let to = (x + cover.len() as i32).min(area.right);
        if y < area.top || y >= area.bottom || from >= to {
            return None;
        }
        Some((from, y, &cover[(from - x) as usize..(to - x) as usize]))
    }
}

impl Sink for Painter<'_> {
    fn row(&mut self, x: i32, y: i32, cover: &[u8]) {
        let y = y + self.origin[1];
        let area = self.tile.area;
        if y < area.top || y >= area.bottom {
            return;
        }
        let mut first = x;
        for same in cover.chunk_by(|a, b| a == b) {
            let end = first + same.len() as i32;
            let [left, right] = [first, end].map(|x| x + self.origin[0]);
            let (left, right) = (left.max(area.left), right.min(area.right));
            if same[0] > 0 && left < right {
                self.span(y, [left, right], first, same[0]);
            }
            first = end;
        }
    }

    fn small(&mut self, x: i32, y: i32, cover: &[u8]) {
        let made = match self.ink {
            Ink::Image(made) if self.mode == Mode::SrcOver && !self.has_stages => made,
            _ => return self.row(x, y, cover),
        };
        if let Some((left, down, cover)) = self.part(x, y, cover) {
            let mut own = vec![[0; 4]; cover.len()];
            made.row([left - self.origin[0], y], x, &mut own);
            let pixels = self.tile.row(down, left, left + cover.len() as i32);
            for ((pixel, own), cover) in pixels.iter_mut().zip(own).zip(cover) {
                match made.is_straight() {
                    true => mask_one(own, *cover, pixel),
                    false => lay_turned(&[own], *cover, std::slice::from_mut(pixel)),
                }
            }
        }
    }

    fn block(&mut self, area: Area, cover: u8) {
        let [x, y] = self.origin;
        let first = area.left;
        let area = area.shifted(x, y).meet(self.tile.area);
        if area.left < area.right && cover > 0 {
            for y in area.top..area.bottom {
                self.span(y, [area.left, area.right], first, cover);
            }
        }
    }

    fn one(&mut self, x: i32, y: i32, cover: u8) {
        let color = match self.ink {
            Ink::Flat(color) if self.mode == Mode::SrcOver && !self.has_stages => color,
            _ => return self.row(x, y, &[cover]),
        };
        if let Some((x, y, _)) = self.part(x, y, &[cover]) {
            cover_one(color, cover, &mut self.tile.row(y, x, x + 1)[0]);
        }
    }
}
