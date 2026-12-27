//! What a group's picture goes through before it is laid on what is below: colours by a matrix (`SkColorFilter_Matrix.cpp`), a blur
//! (`SkBlurEngine.cpp`) and a shadow (`SkDropShadowImageFilter.cpp`). Measured in Chrome 159 drawing in software.

use crate::gauss;
use crate::list::{Node, Shape};
use crate::matrix::Matrix;
use crate::path::{Area, Point};
use crate::shadow::Boxes;
use crate::spare;
use crate::tile::{Pixel, Tile};
use std::ops::Range;

/// What is done to a picture, in the space of this transform.
#[derive(Clone, PartialEq, Debug)]
pub struct Filters {
    pub transform: Node,
    pub steps: Vec<Filter>,
}

/// filter-effects-2 §2.1 Filtering and Clipping: a group's picture begins as what is below it within a shape in the space of the filters,
/// which goes through them.
#[derive(Clone, PartialEq, Debug)]
pub struct Backdrop {
    pub filters: Filters,
    pub shape: Shape,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Filter {
    /// Four rows for red, green, blue and alpha of a colour that is not multiplied, each with what is added.
    Colors([[f32; 5]; 4]),
    /// By a standard deviation.
    Blur(f32),
    /// Of what is there, so far beside it, by a standard deviation and in a colour, below it.
    Shadow([f32; 2], f32, [u8; 4]),
}

/// The steps as they are on the screen.
pub struct Made(Vec<Step>);

enum Step {
    Colors([[f32; 5]; 4]),
    Blur([Blur; 2]),
    Shadow([i32; 2], [Blur; 2], [u8; 4]),
}

/// GaussPass of SkBlurEngine.cpp, or none where its boxes are a pixel long.
struct Blur(Option<Boxes>);

impl Blur {
    fn new(sigma: f32) -> Blur {
        // SkBlurImageFilter.cpp, kMaxSigma.
        let boxes = (sigma > 0.0).then(|| Boxes::new(sigma.min(532.0)));
        Blur(boxes.filter(|boxes| boxes.reach() > 0))
    }

    fn reach(&self) -> i32 {
        self.0.as_ref().map_or(0, |boxes| boxes.reach() as i32)
    }
}

/// Along the rows, and then down.
fn blur(tile: &mut Tile, [across, down]: &[Blur; 2]) {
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

/// SkColorFilter_Matrix, one behind the other: on the colour itself, not multiplied, each cut to what there is. In parts of 255.
#[derive(Clone, Copy)]
struct Coloring<'m> {
    all: &'m [Step],
    /// A pixel that it was asked for, as the next is often the same.
    last: Option<(Pixel, [f32; 4])>,
}

impl Coloring<'_> {
    fn of(&mut self, pixel: Pixel) -> [f32; 4] {
        if let Some((known, to)) = self.last
            && known == pixel
        {
            return to;
        }
        let mut color = pixel.map(|v| f32::from(v) / 255.0);
        for step in self.all {
            let Step::Colors(matrix) = step else {
                unreachable!("they are all of colours");
            };
            let [r, g, b, a] = color;
            let by = if a > 0.0 { 1.0 / a } else { 0.0 };
            let from = [r * by, g * by, b * by, a, 1.0];
            let [r, g, b, a] = matrix.map(|row| {
                let sum: f32 = row.iter().zip(from).map(|(m, v)| m * v).sum();
                sum.clamp(0.0, 1.0)
            });
            color = [r * a, g * a, b * a, a];
        }
        let to = color.map(|v| v * 255.0);
        self.last = Some((pixel, to));
        to
    }

    fn run(&mut self, tile: &mut Tile) {
        if self.all.is_empty() {
            return;
        }
        for pixel in &mut tile.pixels {
            *pixel = self.of(*pixel).map(|v| (v + 0.5) as u8);
        }
    }

    /// Lays a pixel on another. Skia colours it only then, so that it is rounded once.
    fn lay(&mut self, pixel: Pixel, below: Pixel) -> Pixel {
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

const FAR: f32 = 1e8;

impl Made {
    /// `matrix` leads to the screen.
    pub fn new(steps: &[Filter], matrix: &Matrix) -> Made {
        let zero = matrix.map(Point::default());
        let along = |x: f32, y: f32| matrix.map(Point::new(x, y)) - zero;
        let long = |by: Point| (by.x * by.x + by.y * by.y).sqrt();
        let scale = [long(along(1.0, 0.0)), long(along(0.0, 1.0))];
        let blur = |sigma: f32| scale.map(|scale| Blur::new(sigma * scale));
        let steps = steps.iter().map(|step| match step {
            Filter::Colors(matrix) => Step::Colors(*matrix),
            Filter::Blur(sigma) => Step::Blur(blur(*sigma)),
            Filter::Shadow([x, y], sigma, color) => {
                let by = along(*x, *y);
                // No picture is so large that one further away would be another.
                let by = [by.x, by.y].map(|v| v.round().clamp(-FAR, FAR) as i32);
                Step::Shadow(by, blur(*sigma), *color)
            }
        });
        Made(steps.collect())
    }

    /// Of which area the picture is needed, for one of this area.
    pub(crate) fn needs(&self, area: Area) -> Area {
        let around = |area: Area, blur: &[Blur; 2]| {
            let [x, y] = [blur[0].reach(), blur[1].reach()];
            Area {
                left: area.left.saturating_sub(x),
                top: area.top.saturating_sub(y),
                right: area.right.saturating_add(x),
                bottom: area.bottom.saturating_add(y),
            }
        };
        let beside = |area: Area, [x, y]: [i32; 2]| Area {
            left: area.left.saturating_sub(x),
            top: area.top.saturating_sub(y),
            right: area.right.saturating_sub(x),
            bottom: area.bottom.saturating_sub(y),
        };
        self.0.iter().rev().fold(area, |area, step| match step {
            Step::Colors(_) => area,
            Step::Blur(blur) => around(area, blur),
            Step::Shadow(by, blur, _) => area.with(around(beside(area, *by), blur)),
        })
    }

    /// What becomes of a picture but for the colours that come last, which are given. At its edges it is not what it would be with more of
    /// it: see `needs`.
    fn run(&self, tile: &mut Tile) -> Coloring<'_> {
        let mut first = 0;
        let colors = |steps: Range<usize>| Coloring {
            all: &self.0[steps],
            last: None,
        };
        for (at, step) in self.0.iter().enumerate() {
            match step {
                Step::Colors(_) => continue,
                Step::Blur(of) => {
                    colors(first..at).run(tile);
                    blur(tile, of);
                }
                Step::Shadow(by, of, color) => {
                    let below = shadow(tile, colors(first..at), *by, of, *color);
                    let mut own = colors(first..at);
                    for (pixel, below) in tile.pixels.iter_mut().zip(below) {
                        *pixel = own.lay(*pixel, below);
                    }
                }
            }
            first = at + 1;
        }
        colors(first..self.0.len())
    }

    /// Lays what becomes of a picture in an area on another, which has a part of its own.
    pub(crate) fn lay(&self, mut tile: Tile, below: &mut Tile, within: Area) {
        let mut colors = self.run(&mut tile);
        let area = below.area.meet(within);
        for y in area.top..area.bottom {
            let own = tile.row(y, area.left, area.right);
            let pixels = below.row(y, area.left, area.right);
            for (pixel, own) in pixels.iter_mut().zip(own) {
                *pixel = colors.lay(*own, *pixel);
            }
        }
    }

    /// How much work `behind` is for an area: its pixels with those that a blur or a shadow reaches, once for each step. A long blur is slower,
    /// since its sums are, and a shadow is one with a picture more.
    pub fn cost(&self, area: Area) -> u64 {
        let all = self.needs(area);
        let side = |from: i32, to: i32| u64::try_from(i64::from(to) - i64::from(from)).unwrap_or(0);
        let pixels = side(all.left, all.right).saturating_mul(side(all.top, all.bottom));
        let long = |of: &[Blur; 2]| {
            let is_long = |of: &Blur| of.0.as_ref().is_some_and(gauss::is_long);
            if of.iter().any(is_long) { 3 } else { 1 }
        };
        let steps = self.0.iter().map(|step| match step {
            Step::Colors(_) => 1,
            Step::Blur(of) => long(of),
            Step::Shadow(_, of, _) => 1 + long(of),
        });
        pixels.saturating_mul(steps.sum::<u64>().max(1))
    }

    /// Which part of what is below is needed for what a backdrop shows in an area: the bounds of its shape are a mirror to each side.
    pub fn needs_below(&self, area: Area, bounds: Area) -> Area {
        match area.meet(bounds) {
            area if area.is_empty() => area,
            area => self.needs(area).meet(bounds),
        }
    }

    /// How far a pixel below shows from its place at the most, the sides at which it is mirrored included.
    pub fn reach(&self) -> i32 {
        let one = self.needs(Area {
            left: 0,
            top: 0,
            right: 1,
            bottom: 1,
        });
        let ends = [
            one.left.saturating_neg(),
            one.top.saturating_neg(),
            one.right - 1,
            one.bottom - 1,
        ];
        ends.into_iter().fold(0, i32::max)
    }

    /// What becomes of what is below in an area within the bounds of a backdrop, at whose sides it is mirrored.
    pub fn behind(&self, below: &Tile, area: Area, bounds: Area) -> Tile {
        let mut own = Tile::new(self.needs(area));
        let mirrored = |at: i32, from: i32, to: i32| {
            let size = to - from;
            let within = (at - from).rem_euclid(2 * size);
            from + within.min(2 * size - 1 - within)
        };
        let from = below.area;
        let width = own.area.width() as usize;
        let columns: Vec<Option<usize>> = (own.area.left..own.area.right)
            .map(|x| mirrored(x, bounds.left, bounds.right))
            .map(|x| {
                (from.left..from.right)
                    .contains(&x)
                    .then(|| (x - from.left) as usize)
            })
            .collect();
        for (y, row) in (own.area.top..).zip(own.pixels.chunks_exact_mut(width)) {
            let y = mirrored(y, bounds.top, bounds.bottom);
            if !(from.top..from.bottom).contains(&y) {
                continue;
            }
            let below = &below.pixels[(y - from.top) as usize * from.width() as usize..];
            for (pixel, x) in row.iter_mut().zip(&columns) {
                *pixel = x.map_or([0; 4], |x| below[x]);
            }
        }
        self.part(own, area)
    }

    /// What becomes of a picture in a part of its area.
    pub(crate) fn part(&self, mut tile: Tile, area: Area) -> Tile {
        self.run(&mut tile).run(&mut tile);
        tile.part(area)
    }
}

/// SkDropShadowImageFilter: only how much is there counts for the shadow.
fn shadow(
    tile: &Tile,
    mut colors: Coloring<'_>,
    [x, y]: [i32; 2],
    of: &[Blur; 2],
    color: [u8; 4],
) -> Vec<Pixel> {
    let mut cover = tile.clone();
    colors.run(&mut cover);
    blur(&mut cover, of);
    let (width, height) = (tile.area.width(), tile.area.height());
    let alpha = f32::from(color[3]) / 255.0;
    let own = [color[0], color[1], color[2], 255];
    let one = |(x, y): (i32, i32)| {
        if !(0..width).contains(&x) || !(0..height).contains(&y) {
            return [0; 4];
        }
        let cover = cover.pixels[y as usize * width as usize + x as usize][3];
        let cover = alpha * f32::from(cover) / 255.0;
        own.map(|v| (f32::from(v) * cover + 0.5) as u8)
    };
    let places = (0..height).flat_map(|down| (0..width).map(move |across| (across - x, down - y)));
    places.map(one).collect()
}
