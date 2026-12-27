//! What a shape covers, row by row: pieces of a row that are whole go on at once, the others are summed until the row is done.

use crate::fixed::{Fixed, MOST, ONE, ceil, ceil_int, floor, floor_int, mul, of_int, round_int};
use crate::path::Area;

/// Takes the coverage of pixels, 255 for a whole one. A pixel is given twice only where two edges are close.
pub trait Sink {
    fn row(&mut self, x: i32, y: i32, cover: &[u8]);
    /// A row of a small shape, which Skia lays on as a mask and a picture by other numbers.
    fn small(&mut self, x: i32, y: i32, cover: &[u8]) {
        self.row(x, y, cover);
    }
    /// The same coverage for a rectangle.
    fn block(&mut self, area: Area, cover: u8);
    /// One of two pixels beside each other, which Skia blends with a formula of their own.
    fn one(&mut self, x: i32, y: i32, cover: u8);
}

/// How the pieces of a row are summed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sum {
    /// A small shape: all of it, before it is given on.
    Small,
    /// One that is convex: only what does not fill its row, and what is nearly nothing or all is made that.
    Convex,
    /// The same, where pieces may overlap.
    Any,
}

impl Sum {
    /// Of a shape inside of this area.
    pub fn of(area: Area, is_convex: bool) -> Sum {
        let row = (i64::from(area.width()) + 3) & !3;
        if area.width() <= 32 && row * i64::from(area.height()) <= 1024 {
            return Sum::Small;
        }
        Sum::large(is_convex)
    }

    pub fn large(is_convex: bool) -> Sum {
        if is_convex { Sum::Convex } else { Sum::Any }
    }
}

/// The row that is summed, and where it goes.
pub struct Rows<'s> {
    pub sum: Sum,
    sink: &'s mut dyn Sink,
    area: Area,
    y: i32,
    row: Vec<u8>,
    /// Whether two pixels beside each other are given as such, which Skia does of a shape whose left and right side are inside.
    pub pairs: bool,
}

/// What a sum over a whole becomes.
fn one_over(v: u32) -> u8 {
    (v - (v >> 8)) as u8
}

impl<'s> Rows<'s> {
    pub fn new(sum: Sum, area: Area, sink: &'s mut dyn Sink) -> Rows<'s> {
        Rows {
            sum,
            sink,
            area,
            y: i32::MIN,
            row: vec![0; area.width() as usize],
            pairs: false,
        }
    }

    /// Gives on what was summed.
    pub fn done(&mut self) {
        if self.y == i32::MIN {
            return;
        }
        if self.sum != Sum::Small {
            for cover in &mut self.row {
                *cover = match *cover {
                    0..8 => 0,
                    248.. => 255,
                    cover => cover,
                };
            }
        }
        if self.row.iter().any(|cover| *cover != 0) {
            match self.sum {
                Sum::Small => self.sink.small(self.area.left, self.y, &self.row),
                _ => self.sink.row(self.area.left, self.y, &self.row),
            }
            self.row.fill(0);
        }
        self.y = i32::MIN;
    }

    /// Where whole pieces of a row go, behind all that was summed above it.
    fn direct(&mut self, y: i32) -> &mut dyn Sink {
        if self.y != y {
            self.done();
        }
        self.sink
    }

    /// The pixels of a row from x on that lie in the area.
    fn part(&mut self, x: i32, y: i32, width: i32) -> &mut [u8] {
        if self.y != y {
            self.done();
            self.y = y;
        }
        let from = (x - self.area.left).max(0);
        let to = (x - self.area.left)
            .saturating_add(width)
            .min(self.area.width());
        match from < to {
            true => &mut self.row[from as usize..to as usize],
            false => &mut [],
        }
    }

    /// Adds to pixels where no two pieces overlap.
    pub fn add(&mut self, x: i32, y: i32, width: i32, cover: u8) {
        let is_any = self.sum == Sum::Any;
        for of in self.part(x, y, width) {
            let sum = u32::from(*of) + u32::from(cover);
            *of = if is_any {
                sum.min(255) as u8
            } else {
                one_over(sum)
            };
        }
    }

    fn add_all(&mut self, x: i32, y: i32, cover: &[u8]) {
        let is_convex = self.sum == Sum::Convex;
        let skipped = (self.area.left - x).max(0) as usize;
        let part = self.part(x, y, cover.len() as i32);
        for (of, cover) in part.iter_mut().zip(cover.iter().skip(skipped)) {
            let sum = u32::from(*of) + u32::from(*cover);
            *of = if is_convex {
                one_over(sum)
            } else {
                sum.min(255) as u8
            };
        }
    }

    /// Whole rows of one coverage.
    pub fn block(&mut self, area: Area, cover: u8) {
        if cover == 0 || area.is_empty() {
            return;
        }
        if self.sum == Sum::Small {
            for y in area.top..area.bottom {
                self.part(area.left, y, area.width()).fill(cover);
            }
        } else {
            self.direct(area.top).block(area, cover);
        }
    }
}

/// A piece of a shape in one row of pixels: between two edges, from one y to another.
#[derive(Clone, Copy)]
pub struct Trapezoid {
    pub y: i32,
    /// Where the left and the right edge are, above and below.
    pub above: [Fixed; 2],
    pub below: [Fixed; 2],
    /// How far each falls in a pixel of x.
    pub falls: [Fixed; 2],
    /// The coverage of a pixel that is inside from its top to its bottom.
    pub full: u8,
    /// Whether another piece may be in one of its pixels.
    pub shares: bool,
}

pub fn part_of(cover: u8, height: Fixed) -> u8 {
    round_int(i32::from(cover).wrapping_mul(height)) as u8
}

pub fn whole(v: Fixed) -> u8 {
    part_of(255, v)
}

/// The coverage of a pixel in which one side is so long above and so long below.
fn between(above: Fixed, below: Fixed) -> u8 {
    ((above.wrapping_add(below) / 2) >> 8) as u8
}

/// That of a triangle with one side along x, whose other side falls so far in a pixel.
fn triangle(side: Fixed, fall: Fixed) -> u8 {
    ((side >> 11)
        .wrapping_mul(side >> 11)
        .wrapping_mul(fall >> 11)
        >> 8) as u8
}

fn scaled(cover: u8, full: u8) -> u8 {
    ((u32::from(cover) * u32::from(full)) >> 8) as u8
}

/// The coverage left of a line that goes from `from` in the first pixel to `to`.
fn before_line(cover: &mut [u8], from: Fixed, to: Fixed, fall: Fixed, full: u8) {
    match ceil_int(to) {
        0 => {}
        1 => cover[0] = scaled((((1 << 17) - from - to) >> 9) as u8, full),
        end => {
            let (first, last) = (ONE - from, to - of_int(end - 1));
            let height = mul(first, fall);
            cover[0] = (mul(first, height) >> 9) as u8;
            let mut sum = height.saturating_add(fall >> 1);
            for of in &mut cover[1..end as usize - 1] {
                *of = (sum >> 8) as u8;
                sum = sum.saturating_add(fall);
            }
            cover[end as usize - 1] = full.wrapping_sub(triangle(last, fall));
        }
    }
}

/// The coverage right of it.
fn behind_line(cover: &mut [u8], from: Fixed, to: Fixed, fall: Fixed, full: u8) {
    match ceil_int(to) {
        0 => {}
        1 => cover[0] = scaled(between(from, to), full),
        end => {
            let (first, last) = (ONE - from, to - of_int(end - 1));
            let height = mul(last, fall);
            cover[end as usize - 1] = (mul(last, height) >> 9) as u8;
            let mut sum = height.saturating_add(fall >> 1);
            for of in cover[1..end as usize - 1].iter_mut().rev() {
                *of = (sum >> 8) as u8;
                sum = sum.saturating_add(fall);
            }
            cover[0] = full.wrapping_sub(triangle(first, fall));
        }
    }
}

impl Rows<'_> {
    fn is_direct(&self, of: &Trapezoid) -> bool {
        of.full == 255 && !of.shares
    }

    fn single(&mut self, of: &Trapezoid, x: i32, cover: u8) {
        if self.is_direct(of) {
            let area = Area {
                left: x,
                top: of.y,
                right: x + 1,
                bottom: of.y + 1,
            };
            if self.sum == Sum::Small {
                self.part(x, of.y, 1).fill(cover);
            } else {
                self.block(area, cover);
            }
        } else {
            self.add_all(x, of.y, &[scaled(cover, of.full)]);
        }
    }

    fn pair(&mut self, of: &Trapezoid, x: i32, cover: [u8; 2]) {
        if self.is_direct(of) && self.sum != Sum::Small {
            match self.pairs {
                true => {
                    let sink = self.direct(of.y);
                    sink.one(x, of.y, cover[0]);
                    sink.one(x + 1, of.y, cover[1]);
                }
                false => self.direct(of.y).row(x, of.y, &cover),
            }
        } else {
            self.add_all(x, of.y, &cover);
        }
    }

    fn inside(&mut self, of: &Trapezoid, x: i32, end: i32) {
        if self.sum == Sum::Small {
            for of_row in self.part(x, of.y, end - x) {
                *of_row = of_row.saturating_add(of.full);
            }
        } else if self.is_direct(of) {
            let area = Area {
                left: x,
                top: of.y,
                right: end,
                bottom: of.y + 1,
            };
            self.direct(of.y).block(area, 255);
        } else {
            self.add(x, of.y, end - x, of.full);
        }
    }

    /// The pixels in which the left edge is, or the right one, or both, more than two of them.
    fn slanted(&mut self, of: &Trapezoid) {
        let ([ul, ur], [ll, lr]) = (of.above, of.below);
        let (left, right) = (floor_int(ul), ceil_int(lr));
        let len = right - left;
        if len == 1 {
            return self.single(of, left, between(ur - ul, lr - ll));
        }
        let mut cover = vec![of.full; len as usize];
        let (from, to) = (floor_int(ul), ceil_int(ll));
        let off = &mut cover[..];
        if from + 2 == to {
            let first = of_int(from) + ONE - ul;
            let second = ll - ul - first;
            let gone = of.full.wrapping_sub(triangle(first, of.falls[0]));
            off[0] = off[0].saturating_sub(gone);
            off[1] = off[1].saturating_sub(triangle(second, of.falls[0]));
        } else {
            let mut gone = vec![0; (to - from) as usize];
            let base = of_int(from);
            behind_line(&mut gone, ul - base, ll - base, of.falls[0], of.full);
            for (of, gone) in off.iter_mut().zip(gone) {
                *of = of.saturating_sub(gone);
            }
        }
        let (from, to) = (floor_int(ur), ceil_int(lr));
        if from + 2 == to {
            let first = of_int(from) + ONE - ur;
            let second = lr - ur - first;
            let gone = of.full.wrapping_sub(triangle(second, of.falls[1]));
            let len = off.len();
            off[len - 2] = off[len - 2].saturating_sub(triangle(first, of.falls[1]));
            off[len - 1] = off[len - 1].saturating_sub(gone);
        } else {
            let mut gone = vec![0; (to - from) as usize];
            let base = of_int(from);
            before_line(&mut gone, ur - base, lr - base, of.falls[1], of.full);
            for (of, gone) in off[(from - left) as usize..].iter_mut().zip(gone) {
                *of = of.saturating_sub(gone);
            }
        }
        if self.is_direct(of) && self.sum != Sum::Small {
            self.direct(of.y).row(left, of.y, &cover);
        } else {
            self.add_all(left, of.y, &cover);
        }
    }

    pub fn trapezoid(&mut self, mut of: Trapezoid) {
        let ([ul, ur], [ll, lr]) = (&mut of.above, &mut of.below);
        if ul > ur {
            return;
        }
        if ll > lr {
            // The edges cross in here, by what the numbers cannot hold: about in the middle of what they share.
            let from = (*ul).min(*ll).max((*ur).min(*lr));
            let to = (*ul).max(*ll).min((*ur).max(*lr));
            *ll = from.wrapping_add(to) / 2;
            *lr = *ll;
        }
        if ul == ur && ll == lr {
            return;
        }
        // Which end of an edge is above says nothing of what is on either side of it.
        if ul > ll {
            std::mem::swap(ul, ll);
        }
        if ur > lr {
            std::mem::swap(ur, lr);
        }
        let ([ul, ur], [ll, lr]) = (of.above, of.below);
        let (inner, outer) = (ceil(ll), floor(ur));
        if inner > outer {
            return self.slanted(&of);
        }
        if ul < inner {
            match ceil_int(inner - ul) {
                1 => self.single(&of, ul >> 16, between(inner - ul, inner - ll)),
                2 => {
                    let first = inner - ONE - ul;
                    let second = ll - ul - first;
                    let rest = of.full.wrapping_sub(triangle(second, of.falls[0]));
                    self.pair(&of, ul >> 16, [triangle(first, of.falls[0]), rest]);
                }
                _ => self.slanted(&Trapezoid {
                    above: [ul, inner],
                    below: [ll, inner],
                    falls: [of.falls[0], MOST],
                    ..of
                }),
            }
        }
        if inner < outer {
            self.inside(&of, floor_int(inner), floor_int(outer));
        }
        if lr > outer {
            match ceil_int(lr - outer) {
                1 => self.single(&of, outer >> 16, between(ur - outer, lr - outer)),
                2 => {
                    let first = outer + ONE - ur;
                    let second = lr - ur - first;
                    let rest = of.full.wrapping_sub(triangle(first, of.falls[1]));
                    self.pair(&of, outer >> 16, [rest, triangle(second, of.falls[1])]);
                }
                _ => self.slanted(&Trapezoid {
                    above: [outer, ur],
                    below: [outer, lr],
                    falls: [MOST, of.falls[1]],
                    ..of
                }),
            }
        }
    }
}
