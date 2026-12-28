//! Pictures of pixels laid into a rectangle: which size of them is sampled, as cc's `software_image_decode_cache_utils.cc` has it, and
//! how, as Skia's `SkBitmapProcState.cpp` and `SkMipmap.cpp` do it. Measured in Chrome 159 drawing in software.

use crate::matrix::Matrix;
use crate::path::{Area, Rect};
use crate::tile::{Pixel, premultiplied};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

/// The pixels of a picture, its rows one behind the other.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Pixels {
    pub size: [i32; 2],
    pub pixels: Vec<Pixel>,
}

/// The pictures that lists name, by their numbers, each made of its file when it is drawn first. A list is drawn anew whenever its page
/// changes, so what is made of a picture outlives the list.
pub struct Album {
    make: Box<dyn Fn(u32) -> Option<Pixels> + Send + Sync>,
    kept: Mutex<Kept>,
}

#[derive(Default)]
struct Kept {
    /// How many lists were drawn.
    turn: u32,
    /// Each picture, and what was made of it.
    all: HashMap<(u32, Option<Making>), Known>,
}

struct Known {
    /// None for one that is no picture. Of several threads that ask for one that is not made, one makes it and the others wait.
    pixels: Arc<OnceLock<Option<Arc<Pixels>>>>,
    /// The turn that asked for it last.
    last: u32,
}

impl Album {
    /// `make` has the pixels of a picture, or none for what is no picture: nothing of it is drawn.
    pub fn new(make: Box<dyn Fn(u32) -> Option<Pixels> + Send + Sync>) -> Album {
        Album {
            make,
            kept: Mutex::default(),
        }
    }

    /// For lists without any.
    pub(crate) fn empty() -> Album {
        Album::new(Box::new(|_| None))
    }

    /// Another list is drawn from now on. What neither of the last two asked for is let go.
    pub fn turn(&self) {
        let mut kept = self.kept();
        kept.turn += 1;
        let turn = kept.turn;
        kept.all.retain(|_, made| made.last + 2 > turn);
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn keep(
        &self,
        key: (u32, Option<Making>),
        make: &dyn Fn() -> Option<Pixels>,
    ) -> Option<Arc<Pixels>> {
        let mut kept = self.kept();
        let turn = kept.turn;
        let known = kept.all.entry(key).or_insert_with(|| Known {
            pixels: Arc::default(),
            last: turn,
        });
        known.last = turn;
        let pixels = known.pixels.clone();
        drop(kept);
        pixels.get_or_init(|| make().map(Arc::new)).clone()
    }

    fn picture(&self, of: &Source) -> Option<Arc<Pixels>> {
        match of {
            Source::Named(image) => self.keep((*image, None), &|| (self.make)(*image)),
            Source::Own(pixels) => Some(pixels.clone()),
        }
    }

    fn made(&self, of: &Source, making: Making, make: &dyn Fn() -> Pixels) -> Arc<Pixels> {
        let Source::Named(image) = of else {
            return Arc::new(make());
        };
        let made = self.keep((*image, Some(making)), &|| Some(make()));
        made.expect("something is made of any picture")
    }
}

/// Which picture it is.
#[derive(Clone, PartialEq, Debug)]
pub enum Source {
    /// That of a file, which the `Album` knows by this number.
    Named(u32),
    /// One that the list has with it, a canvas.
    Own(Arc<Pixels>),
}

/// A part of a picture, stretched over the rectangle that is its item's shape.
#[derive(Clone, PartialEq, Debug)]
pub struct Stretched {
    pub image: Source,
    /// How large the picture is taken to be, whatever it has of pixels.
    pub size: [f32; 2],
    /// In that size, and within it.
    pub from: Rect,
    /// Whether a pixel is made of those that are near, and not of the nearest one.
    pub is_smooth: bool,
    /// Of all of it.
    pub alpha: u8,
}

/// What is made of a picture before it is drawn: a part of it, the size that this is scaled to, and a part of that.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Making {
    part: [i32; 4],
    size: [i32; 2],
    seen: [i32; 4],
}

impl Pixels {
    /// Of red, green, blue and alpha that are not multiplied.
    pub fn of(size: [i32; 2], mut pixels: Vec<Pixel>) -> Pixels {
        let multiplied = |pixel: &mut Pixel| *pixel = premultiplied(*pixel);
        pixels.iter_mut().for_each(multiplied);
        Pixels::multiplied(size, pixels)
    }

    /// Of those that are, by who decoded them: no colour is above its alpha, or what it covers would carry over.
    pub fn multiplied(size: [i32; 2], pixels: Vec<Pixel>) -> Pixels {
        let count = size[0] as usize * size[1] as usize;
        assert_eq!(pixels.len(), count, "a picture of {size:?} has each pixel");
        let is_within = |of: &Pixel| of[..3].iter().all(|part| *part <= of[3]);
        debug_assert!(pixels.iter().all(is_within), "a colour above its alpha");
        Pixels { size, pixels }
    }

    pub(crate) fn at(&self, x: i32, y: i32) -> Pixel {
        self.pixels[y as usize * self.size[0] as usize + x as usize]
    }

    fn part(&self, area: Area) -> Pixels {
        let row = |y: i32| {
            let start = y as usize * self.size[0] as usize;
            &self.pixels[start + area.left as usize..start + area.right as usize]
        };
        Pixels {
            size: [area.width(), area.height()],
            pixels: (area.top..area.bottom).flat_map(row).copied().collect(),
        }
    }

    /// Half as large in each direction, a side of one stays. An odd side has its pixels weighed 1, 2, 1, so that none is left out.
    fn halved(&self) -> Pixels {
        let size = self.size.map(|side| (side / 2).max(1));
        let weights = self.size.map(|side| match side {
            1 => &[1][..],
            side if side % 2 == 0 => &[1, 1],
            _ => &[1, 2, 1],
        });
        let all: u32 = weights.map(|of| of.iter().sum::<u32>()).iter().product();
        let one = |x: i32, y: i32| {
            let mut sum = [0; 4];
            for (down, wy) in (y * 2..).zip(weights[1]) {
                for (across, wx) in (x * 2..).zip(weights[0]) {
                    let pixel = self.at(across, down);
                    sum = std::array::from_fn(|i| sum[i] + u32::from(pixel[i]) * wx * wy);
                }
            }
            sum.map(|v| (v / all) as u8)
        };
        Pixels {
            size,
            pixels: (0..size[1])
                .flat_map(|y| (0..size[0]).map(move |x| (x, y)))
                .map(|(x, y)| one(x, y))
                .collect(),
        }
    }

    /// What is at the middle of a pixel, as SkRasterPipeline's bilerp_clamp_8888 finds it. `inverse` leads into this picture.
    fn between(&self, inverse: &Matrix, at: [i32; 2]) -> Pixel {
        let m = inverse;
        let [x, y] = at.map(|v| v as f32 + 0.5);
        let place = match m.is_straight() {
            true => [x * m.a + m.e, y * m.d + m.f],
            false => [x * m.a + (y * m.c + m.e), x * m.b + (y * m.d + m.f)],
        };
        let at = place.map(|v| (65536.0 * v + 0.5).floor() as i32 - 32768);
        let whole = at.map(|v| v >> 16);
        let pin = |axis: usize, v: i32| v.clamp(0, self.size[axis] - 1);
        // From -1 to 1, in parts of 2^15, as is what they are multiplied with.
        let share = at.map(|v| i32::from((v ^ 0x8000) as i16));
        let times = |share: i32, by: i32| (share * by + 0x4000) >> 15;
        let across = |y: i32, of: usize| {
            let [left, right] = [0, 1].map(|by| i32::from(self.at(pin(0, whole[0] + by), y)[of]));
            (times(share[0], (right - left) << 7) + ((right + left) << 7) + 1) >> 1
        };
        std::array::from_fn(|of| {
            let [above, below] = [0, 1].map(|by| across(pin(1, whole[1] + by), of));
            ((times(share[1], below - above) + below + above + 0x80) >> 8) as u8
        })
    }

    /// SkPixmap::scalePixels with a linear filter and the nearest level.
    fn scaled(&self, to: [i32; 2]) -> Pixels {
        let whole = |[w, h]: [i32; 2]| Rect::new(0.0, 0.0, w as f32, h as f32);
        let matrix = stretch(whole(self.size), whole(to));
        // How much smaller it becomes, as SkMipmap::ComputeLevel weighs both sides.
        let scale = (1.0 / (1.0 / matrix.a) * (1.0 / (1.0 / matrix.d))).sqrt();
        let level = (-scale.log2() - 0.5).max(0.0);
        let mut level = (level + 0.5).floor() as u32;
        let mut from = std::borrow::Cow::Borrowed(self);
        while level > 0 && from.size != [1, 1] {
            from = std::borrow::Cow::Owned(from.halved());
            level -= 1;
        }
        let own = [0, 1].map(|axis| from.size[axis] as f32 / self.size[axis] as f32);
        let mut pixels = Vec::with_capacity(to[0] as usize * to[1] as usize);
        if let Some(inverse) = matrix.inverse() {
            let inverse = Matrix::scale(own[0], own[1]).after(&inverse);
            let rows = (0..to[1]).flat_map(|y| (0..to[0]).map(move |x| [x, y]));
            pixels.extend(rows.map(|at| from.between(&inverse, at)));
        }
        Pixels { size: to, pixels }
    }
}

/// The map of one rectangle to another.
fn stretch(from: Rect, to: Rect) -> Matrix {
    let x = (to.right - to.left) / (from.right - from.left);
    let y = (to.bottom - to.top) / (from.bottom - from.top);
    Matrix {
        e: to.left - from.left * x,
        f: to.top - from.top * y,
        ..Matrix::scale(x, y)
    }
}

/// How large a side is so many halvings down: MipMapUtil's ScaleAxisToMipLevel.
fn halved(side: i32, level: u32) -> i32 {
    let side = i64::from(side) + (1 << level) - 1;
    ((side >> level) as i32).max(1)
}

/// MipMapUtil::GetLevelForSize: the last halving that leaves neither side smaller than what is drawn.
fn level(from: [i32; 2], to: [i32; 2]) -> u32 {
    let mut level = 0;
    loop {
        let now = from.map(|side| halved(side, level));
        let next = from.map(|side| halved(side, level + 1));
        if next[0] < to[0] || next[1] < to[1] || now == [1, 1] {
            return level;
        }
        level += 1;
    }
}

/// 32.32
type Fixed = i64;

fn fixed(v: f32) -> Fixed {
    (f64::from(v) * f64::from(1u32 << 16) * f64::from(1u32 << 16)) as Fixed
}

/// Where a pixel of the tile is in a picture.
#[derive(Clone, Copy, Debug)]
struct Sampler {
    inverse: Matrix,
    is_smooth: bool,
}

fn is_whole(v: f32) -> bool {
    (v - (v + 0.5).floor()).abs() <= 1.0 / 256.0
}

impl Sampler {
    /// Of a picture of this size, into which `inverse` leads.
    fn new(size: [i32; 2], mut inverse: Matrix, is_smooth: bool) -> Sampler {
        let is_shift = |m: &Matrix| m.is_straight() && m.a == 1.0 && m.d == 1.0;
        let is_one = |v: f32| (v - 1.0).abs() <= 1.0 / 32768.0;
        if inverse.is_straight()
            && !is_shift(&inverse)
            && let Some(forward) = inverse.inverse()
            && is_one(forward.a)
            && is_one(forward.d)
        {
            inverse = Matrix::shift(-forward.e, -forward.f);
        }
        // Its coordinates have fourteen bits there.
        let fits = (size[0] | size[1]) & !0x3FFF == 0;
        let is_same = is_shift(&inverse) && is_whole(inverse.e) && is_whole(inverse.f);
        Sampler {
            inverse,
            is_smooth: is_smooth && fits && !is_same,
        }
    }

    /// The pixels from one on. `first` is where the whole piece of the row begins: Skia finds the place of that one and counts from there.
    fn row(&self, from: &Pixels, [x, y]: [i32; 2], first: i32, to: &mut [Pixel]) {
        let m = &self.inverse;
        // A place in the middle of two is the one before it.
        let bias = if self.is_smooth { 1 << 31 } else { 1 << 16 };
        let start = m.map(crate::path::Point::new(first as f32 + 0.5, y as f32 + 0.5));
        let step = [fixed(m.a), fixed(m.b)];
        let start = [start.x, start.y].map(|v| fixed(v) - bias);
        let most = from.size.map(|side| i64::from(side) - 1);
        for (x, pixel) in (i64::from(x - first)..).zip(to) {
            let at = [0, 1].map(|axis| start[axis].wrapping_add(step[axis].wrapping_mul(x)));
            let whole = at.map(|v| v >> 32);
            let pin = |axis: usize, v: i64| v.clamp(0, most[axis]) as i32;
            if !self.is_smooth {
                *pixel = from.at(pin(0, whole[0]), pin(1, whole[1]));
                continue;
            }
            let [wx, wy] = at.map(|v| (v >> 28) as u32 & 15);
            let row = |y: i32| {
                let of = |x: i64| from.at(pin(0, x), y).map(u32::from);
                let (left, right) = (of(whole[0]), of(whole[0] + 1));
                std::array::from_fn::<_, 4, _>(|i| left[i] * (16 - wx) + right[i] * wx)
            };
            let (above, below) = (row(pin(1, whole[1])), row(pin(1, whole[1] + 1)));
            *pixel = std::array::from_fn(|i| ((above[i] * (16 - wy) + below[i] * wy) >> 8) as u8);
        }
    }
}

/// A picture as it is drawn in one place.
pub struct Made {
    pixels: Arc<Pixels>,
    sampler: Sampler,
    alpha: u8,
}

impl Made {
    /// `to` is where the part goes, and `matrix` leads from there to the pixels of the tile. None where nothing is drawn.
    pub(crate) fn new(album: &Album, of: &Stretched, to: Rect, matrix: &Matrix) -> Option<Made> {
        let pixels = album.picture(&of.image)?;
        let more = [0, 1].map(|axis| pixels.size[axis] as f32 / of.size[axis]);
        let from = Rect::new(
            of.from.left * more[0],
            of.from.top * more[1],
            of.from.right * more[0],
            of.from.bottom * more[1],
        );
        let total = matrix.after(&stretch(from, to));
        let whole = |from: Rect, size: [i32; 2]| Area {
            left: from.left.floor().max(0.0) as i32,
            top: from.top.floor().max(0.0) as i32,
            right: (from.right.ceil() as i32).min(size[0]),
            bottom: (from.bottom.ceil() as i32).min(size[1]),
        };
        let part = whole(from, pixels.size);
        if part.is_empty() {
            return None;
        }
        let side = |x: f32, y: f32| (x * x + y * y).sqrt();
        let scale = match total.is_straight() {
            true => [total.a, total.d],
            false => [side(total.a, total.b), side(total.c, total.d)],
        };
        let own = [part.width(), part.height()];
        let shown = [0, 1].map(|axis| (own[axis] as f32 * scale[axis]).abs());
        let shown = shown.map(|v| (v + 0.5).floor() as i32);
        if shown.contains(&0) {
            return None;
        }
        let level = if of.is_smooth { level(own, shown) } else { 0 };
        let (mut pixels, mut from) = (pixels, from);
        let sides = |area: Area| [area.left, area.top, area.right, area.bottom];
        let mut making = Making {
            part: [0, 0, pixels.size[0], pixels.size[1]],
            size: pixels.size,
            seen: [0, 0, pixels.size[0], pixels.size[1]],
        };
        if level > 0 {
            let size = own.map(|side| halved(side, level));
            making = Making {
                part: sides(part),
                size,
                seen: [0, 0, size[0], size[1]],
            };
            let whole = pixels.clone();
            pixels = album.made(&of.image, making, &|| whole.part(part).scaled(size));
            let by = [0, 1].map(|axis| size[axis] as f32 / own[axis] as f32);
            let (left, top) = (from.left - part.left as f32, from.top - part.top as f32);
            let (width, height) = (from.right - from.left, from.bottom - from.top);
            let (left, top) = (left * by[0], top * by[1]);
            from = Rect::new(left, top, left + width * by[0], top + height * by[1]);
        }
        let mut local = stretch(from, to);
        let seen = whole(from, pixels.size);
        if seen.is_empty() {
            return None;
        }
        // Nothing of what is beside the part shows at its edge.
        if [seen.width(), seen.height()] != pixels.size {
            local = local.after(&Matrix::shift(seen.left as f32, seen.top as f32));
            making.seen = sides(seen);
            let whole = pixels.clone();
            pixels = album.made(&of.image, making, &|| whole.part(seen));
        }
        let inverse = matrix.after(&local).inverse()?;
        let sampler = Sampler::new(pixels.size, inverse, of.is_smooth);
        Some(Made {
            pixels,
            sampler,
            alpha: of.alpha,
        })
    }

    /// Whether Skia's shader for pictures has it, which takes no turned ones, and not its raster pipeline.
    pub(crate) fn is_straight(&self) -> bool {
        self.sampler.inverse.is_straight()
    }

    pub(crate) fn row(&self, at: [i32; 2], first: i32, to: &mut [Pixel]) {
        let [x, y] = at;
        match self.is_straight() || !self.sampler.is_smooth {
            true => self.sampler.row(&self.pixels, at, first, to),
            false => {
                for (x, pixel) in (x..).zip(to.iter_mut()) {
                    *pixel = self.pixels.between(&self.sampler.inverse, [x, y]);
                }
            }
        }
        if self.alpha < 255 {
            let alpha = u32::from(self.alpha);
            let less = |v: u8| match self.is_straight() {
                true => (u32::from(v) * (alpha + 1)) >> 8,
                false => (u32::from(v) * alpha + 255) >> 8,
            };
            let all = to.as_flattened_mut().iter_mut();
            all.for_each(|v| *v = less(*v) as u8);
        }
    }

    /// The pixels of a row laid on others where each has one of its own and all are as faint: SkBlendARGB32, which has more of their
    /// digits than what lays a faint row. Whether it is so.
    pub(crate) fn lay(&self, [x, y]: [i32; 2], pixels: &mut [Pixel]) -> bool {
        let of = &self.sampler.inverse;
        let is_shift = of.is_straight() && of.a == 1.0 && of.d == 1.0;
        if self.alpha == 255 || !is_shift || [of.e, of.f] != [of.e.trunc(), of.f.trunc()] {
            return false;
        }
        let by = u32::from(self.alpha) + 1;
        let (left, top) = (x + of.e as i32, y + of.f as i32);
        for (x, pixel) in (left..).zip(pixels) {
            let own = self.pixels.at(x, top);
            let rest = 0xFFFF - u32::from(own[3]) * by;
            let rest = (rest + (rest >> 8)) >> 8;
            let of = |i: usize| (u32::from(own[i]) * by + u32::from(pixel[i]) * rest) >> 8;
            *pixel = [0, 1, 2, 3].map(|i| of(i) as u8);
        }
        true
    }
}
