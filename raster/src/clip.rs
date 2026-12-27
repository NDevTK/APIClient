//! What a clip leaves of a picture, with a coverage for each pixel where a side lies between pixels: Skia's `SkRasterClip.cpp` and
//! `SkAAClip.cpp`. It is made for the whole picture, since the shapes in it are cut where it begins and ends.

use crate::fill::fill;
use crate::list::Shape;
use crate::matrix::Matrix;
use crate::middle;
use crate::path::{Area, Path, Rect, Rule};
use crate::rows::Sink;
use crate::tile::product;

#[derive(Clone)]
pub struct Region {
    pub area: Area,
    /// None where every pixel of the area is whole.
    pub mask: Option<Mask>,
}

/// Coverage from the top of an area to its bottom, in bands of equal rows.
#[derive(Clone, Default)]
pub struct Mask {
    bands: Vec<Band>,
}

#[derive(Clone, PartialEq)]
struct Band {
    top: i32,
    bottom: i32,
    /// Where each run ends, from the left side of the area to its right side, and its coverage.
    runs: Vec<(i32, u8)>,
}

/// Whether a side is so near to the one between two pixels that Skia takes it for that.
fn is_whole(v: f32) -> bool {
    let v = v + 0.125;
    v - v.floor() < 0.25
}

impl Region {
    /// What the shape holds of this.
    pub fn cut(&mut self, shape: &Shape, matrix: &Matrix) {
        if self.area.is_empty() {
            return;
        }
        let of_path;
        let (path, rule) = match shape {
            Shape::Rect(of) if matrix.is_straight() => {
                let of = matrix.map_rect(*of);
                let sides = [of.left, of.top, of.right, of.bottom];
                if self.mask.is_none() && sides.into_iter().all(is_whole) {
                    let [left, top, right, bottom] = sides.map(|v| (v + 0.5).floor() as i32);
                    self.area = self.area.meet(Area {
                        left,
                        top,
                        right,
                        bottom,
                    });
                    return;
                }
                if of.meet(self.area.into()) == self.area.into() {
                    return;
                }
                of_path = Path::rect(of);
                (&of_path, Rule::NonZero)
            }
            of => {
                let rule;
                (of_path, rule) = of.on_screen(matrix);
                (&of_path, rule)
            }
        };
        let around = path.bounds().map_or(Area::default(), Rect::outside);
        let area = self.area.meet(around);
        let mut builder = Builder::new(area);
        match shape {
            Shape::Whole(of) => middle::fill(of.corners(matrix), area, &mut builder),
            Shape::Sharp(..) => middle::fill_path(path, rule, area, &mut builder),
            _ => fill(path, rule, area, true, &mut builder),
        }
        let (area, mask) = match &self.mask {
            None => builder.mask(),
            Some(before) => {
                let (area, mask) = builder.mask();
                before.over(&mask, area)
            }
        };
        // Skia sees that of a rectangle at the top of the picture only.
        let is_whole = area.top == 0 && mask.is_whole();
        (self.area, self.mask) = (area, (!is_whole).then_some(mask));
    }
}

/// Makes a mask of what comes from the top to the bottom, and in each row from the left to the right.
struct Builder {
    area: Area,
    bands: Vec<Band>,
}

impl Builder {
    fn new(area: Area) -> Builder {
        Builder {
            area,
            bands: Vec::new(),
        }
    }

    fn put(&mut self, area: Area, cover: u8) {
        let area = area.meet(self.area);
        if area.is_empty() {
            return;
        }
        if self.bands.last().is_none_or(|band| band.top != area.top) {
            let end = self.bands.last().map_or(area.top, |band| band.bottom);
            debug_assert!(end <= area.top, "rows come in their order");
            if end < area.top {
                self.bands.push(Band {
                    top: end,
                    bottom: area.top,
                    runs: vec![(self.area.right, 0)],
                });
            }
            self.bands.push(Band {
                top: area.top,
                bottom: area.bottom,
                runs: Vec::new(),
            });
        }
        let start = self.area.left;
        let band = self.bands.last_mut().expect("pushed just now");
        debug_assert_eq!(
            band.bottom, area.bottom,
            "what stands beside each other is as high"
        );
        let end = band.runs.last().map_or(start, |run| run.0);
        debug_assert!(end <= area.left, "no pixel comes twice");
        if end < area.left {
            add(&mut band.runs, area.left, 0);
        }
        add(&mut band.runs, area.right, cover);
    }

    /// The mask, and the least area around what is covered.
    fn mask(mut self) -> (Area, Mask) {
        for band in &mut self.bands {
            if band.runs.last().is_none_or(|run| run.0 < self.area.right) {
                add(&mut band.runs, self.area.right, 0);
            }
        }
        trimmed(self.area.left, self.bands)
    }
}

/// Goes on with a row up to a place.
fn add(runs: &mut Vec<(i32, u8)>, end: i32, cover: u8) {
    match runs.last_mut() {
        Some(last) if last.1 == cover => last.0 = end,
        _ => runs.push((end, cover)),
    }
}

/// Without what is empty at the sides; equal rows are one band.
fn trimmed(left: i32, bands: Vec<Band>) -> (Area, Mask) {
    let covered = |band: &Band| {
        let first = band.runs.iter().position(|run| run.1 > 0)?;
        let last = band.runs.iter().rposition(|run| run.1 > 0)?;
        let from = if first == 0 {
            left
        } else {
            band.runs[first - 1].0
        };
        Some((from, band.runs[last].0))
    };
    let mut area: Option<Area> = None;
    for band in &bands {
        if let Some((from, to)) = covered(band) {
            let of = area.get_or_insert(Area {
                left: from,
                top: band.top,
                right: to,
                bottom: band.bottom,
            });
            of.left = of.left.min(from);
            of.right = of.right.max(to);
            of.bottom = band.bottom;
        }
    }
    let Some(area) = area else {
        return (Area::default(), Mask::default());
    };
    let mut kept: Vec<Band> = Vec::new();
    for mut band in bands {
        if band.top < area.top || band.top >= area.bottom {
            continue;
        }
        band.runs.retain(|run| run.0 > area.left);
        let end = band.runs.iter().position(|run| run.0 >= area.right);
        let end = end.expect("a row goes to the right side");
        band.runs.truncate(end + 1);
        band.runs[end].0 = area.right;
        match kept.last_mut() {
            Some(last) if last.runs == band.runs => last.bottom = band.bottom,
            _ => kept.push(band),
        }
    }
    (area, Mask { bands: kept })
}

impl Sink for Builder {
    fn row(&mut self, x: i32, y: i32, cover: &[u8]) {
        let mut left = x;
        for same in cover.chunk_by(|a, b| a == b) {
            let right = left + same.len() as i32;
            let area = Area {
                left,
                top: y,
                right,
                bottom: y + 1,
            };
            self.put(area, same[0]);
            left = right;
        }
    }

    fn block(&mut self, area: Area, cover: u8) {
        self.put(area, cover);
    }

    fn one(&mut self, x: i32, y: i32, cover: u8) {
        self.row(x, y, &[cover]);
    }
}

impl Mask {
    fn is_whole(&self) -> bool {
        matches!(&self.bands[..], [band] if matches!(band.runs[..], [(_, 255)]))
    }

    /// The product with another one whose area lies in that of this one.
    fn over(&self, other: &Mask, area: Area) -> (Area, Mask) {
        let mut bands = Vec::new();
        for below in &other.bands {
            for above in &self.bands[self.band_at(below.top)..] {
                let (top, bottom) = (below.top.max(above.top), below.bottom.min(above.bottom));
                if top >= bottom {
                    break;
                }
                let mut runs = Vec::new();
                let first = above.runs.partition_point(|run| run.0 <= area.left);
                let mut of_above = &above.runs[first..];
                for (end, cover) in &below.runs {
                    while of_above[0].0 < *end {
                        add(&mut runs, of_above[0].0, product(*cover, of_above[0].1));
                        of_above = &of_above[1..];
                    }
                    add(&mut runs, *end, product(*cover, of_above[0].1));
                    if of_above[0].0 == *end {
                        of_above = &of_above[1..];
                    }
                }
                bands.push(Band { top, bottom, runs });
            }
        }
        trimmed(area.left, bands)
    }

    /// The band that a row is in, or the first below it.
    fn band_at(&self, y: i32) -> usize {
        self.bands.partition_point(|band| band.bottom <= y)
    }
}

/// Lets through what a mask leaves.
pub struct Masked<'m> {
    pub mask: &'m Mask,
    pub sink: &'m mut dyn Sink,
}

impl Sink for Masked<'_> {
    fn row(&mut self, x: i32, y: i32, cover: &[u8]) {
        let Some(band) = self.mask.bands.get(self.mask.band_at(y)) else {
            return;
        };
        if band.top > y {
            return;
        }
        let mut both = cover.to_vec();
        let mut left = x;
        let last = x + cover.len() as i32;
        let first = band.runs.partition_point(|run| run.0 <= x);
        for (end, of) in &band.runs[first..] {
            let right = last.min(*end);
            for cover in &mut both[(left - x) as usize..(right - x) as usize] {
                *cover = product(*cover, *of);
            }
            left = right;
            if left == last {
                break;
            }
        }
        both.truncate((left - x) as usize);
        self.sink.row(x, y, &both);
    }

    fn block(&mut self, area: Area, cover: u8) {
        for band in &self.mask.bands[self.mask.band_at(area.top)..] {
            if band.top >= area.bottom {
                break;
            }
            let first = band.runs.partition_point(|run| run.0 <= area.left);
            let mut left = area.left;
            for (end, of) in &band.runs[first..] {
                let part = Area {
                    left,
                    top: band.top.max(area.top),
                    right: area.right.min(*end),
                    bottom: band.bottom.min(area.bottom),
                };
                if part.left >= part.right {
                    break;
                }
                self.sink.block(part, product(cover, *of));
                left = part.right;
            }
        }
    }

    fn one(&mut self, x: i32, y: i32, cover: u8) {
        self.row(x, y, &[cover]);
    }
}
