//! A picture of a film as the window has it: in another size, and in red, green and blue.

use apiclient_messages::picture::{Number, TILE};
use std::sync::Arc;
use video::{Frame, Sample};

/// The pixels of a tile, whose colours are multiplied by their alpha.
pub type Pixels = [[u8; 4]; (TILE * TILE) as usize];

/// What is seen of a picture, and how.
pub struct Look {
    of: Arc<Frame>,
    /// How many of its samples are shown.
    shown: [f32; 2],
    /// How large it is to be.
    size: [f32; 2],
    colors: Colors,
}

/// How a colour comes of its samples, which are from 0 to 255: each times these, and then what is added.
#[derive(Clone, Copy, Debug)]
struct Colors {
    /// The samples are those of green, blue and red themselves.
    are_own: bool,
    luma: f32,
    red: f32,
    green: [f32; 2],
    blue: f32,
    added: [f32; 3],
}

impl Colors {
    /// ITU-T H.273 §8.3 "Matrix coefficients", equations 38 to 43 with the ranges of 8.3's 20 to 31.
    /// `is_file`: see `Look::new`.
    fn of(frame: &Frame, height: usize, is_file: bool) -> Colors {
        let (kr, kb) = match frame.color.matrix {
            4 => (0.30, 0.11),
            5 | 6 => (0.299, 0.114),
            2 if is_file && height < 720 => (0.299, 0.114),
            7 => (0.212, 0.087),
            9 | 10 => (0.2627, 0.0593),
            _ => (0.2126, 0.0722),
        };
        let are_own = frame.color.matrix == 0 && frame.halves == [0, 0];
        let kg = 1.0 - kr - kb;
        let (luma, chroma, first) = match frame.color.is_full {
            true => (1.0, 1.0, 0.0),
            false => (255.0 / 219.0, 255.0 / 224.0, 16.0),
        };
        let (red, blue) = (2.0 * (1.0 - kr) * chroma, 2.0 * (1.0 - kb) * chroma);
        let green = [-blue * kb / kg, -red * kr / kg];
        let black = -first * luma;
        Colors {
            are_own,
            luma,
            red,
            green,
            blue,
            added: [
                black - 128.0 * red,
                black - 128.0 * (green[0] + green[1]),
                black - 128.0 * blue,
            ],
        }
    }

    /// The same for samples of `Line`.
    fn whole(&self) -> Whole {
        let by = |of: f32| (of * f32::from(1u16 << 13)).round() as i16;
        let added = |of: f32| ((of + 0.5) * f32::from(1i16 << BITS)).round() as i16;
        // What is added has the middle of chroma in it, which is taken from the samples before.
        let middle = |of: f32, by: f32| added(of + 128.0 * by);
        Whole {
            are_own: self.are_own,
            luma: by(2.0 * self.luma),
            red: by(self.red),
            green: self.green.map(by),
            blue: by(self.blue),
            added: [
                middle(self.added[0], self.red),
                middle(self.added[1], self.green[0] + self.green[1]),
                middle(self.added[2], self.blue),
            ],
        }
    }

    fn pixel(&self, y: f32, u: f32, v: f32) -> [u8; 4] {
        if self.are_own {
            let black = self.added[0] + 128.0 * self.red;
            let [red, green, blue] = [v, y, u].map(|of| (of * self.luma + black + 0.5) as u8);
            return [red, green, blue, 255];
        }
        let y = y * self.luma;
        let red = y + v * self.red + self.added[0];
        let green = y + u * self.green[0] + v * self.green[1] + self.added[1];
        let blue = y + u * self.blue + self.added[2];
        // Half of one is added, and what is left behind the point is cut off.
        [
            (red + 0.5) as u8,
            (green + 0.5) as u8,
            (blue + 0.5) as u8,
            255,
        ]
    }
}

/// Samples in whole numbers of 16 bits, of which so many are behind the point: eight of these are worked on at once.
type Line = [i16; WIDE];
const BITS: u32 = 6;

/// `Colors` for these, with 13 bits behind the point, and one more for luma, whose samples have no sign.
struct Whole {
    are_own: bool,
    luma: i16,
    red: i16,
    green: [i16; 2],
    blue: i16,
    added: [i16; 3],
}

impl Whole {
    /// The same of samples that are the colours: each is as light as a grey of it.
    fn own(&self, [green, blue, red]: [&Line; 3], to: &mut [[u8; 4]; WIDE]) {
        const GREY: Line = [128 << BITS; WIDE];
        for (i, of) in [red, green, blue].into_iter().enumerate() {
            let mut greys = [[0; 4]; WIDE];
            let grey = Whole {
                are_own: false,
                ..*self
            };
            grey.pixels([of, &GREY, &GREY], &mut greys);
            for (to, grey) in to.iter_mut().zip(&greys) {
                (to[i], to[3]) = (grey[1], 255);
            }
        }
    }

    fn pixels(&self, [y, u, v]: [&Line; 3], to: &mut [[u8; 4]; WIDE]) {
        if self.are_own {
            return self.own([y, u, v], to);
        }
        // The upper half of the product is all that is taken.
        let by = |of: i16, by: i16| ((i32::from(of) * i32::from(by)) >> 16) as i16;
        let part = |of: i16| (of >> (BITS - 1)).clamp(0, 255) as u8;
        let added = self.added.map(|of| of >> 1);
        // Each colour by itself, so that no step has more than 16 bits.
        let [mut red, mut green, mut blue] = [[0; WIDE]; 3];
        for x in 0..WIDE {
            // Half of each, so that none is too large.
            let y = by(y[x] << 1, self.luma);
            let [u, v] = [u[x], v[x]].map(|of| (of - (128 << BITS)) << 2);
            red[x] = part(y + by(v, self.red) + added[0]);
            green[x] = part(y + by(u, self.green[0]) + by(v, self.green[1]) + added[1]);
            blue[x] = part(y + by(u, self.blue) + added[2]);
        }
        for (x, to) in to.iter_mut().enumerate() {
            *to = [red[x], green[x], blue[x], 255];
        }
    }
}

/// Between which two samples of a row or a column a place is, and how far from the first.
#[derive(Clone, Copy, Default)]
struct Between {
    at: [usize; 2],
    part: f32,
}

impl Between {
    /// `place`: where it is among `count` samples behind the first `before`, whose middles are at halves.
    #[inline]
    fn of(place: f32, before: usize, count: usize) -> Between {
        let place = (place - 0.5).clamp(0.0, count as f32 - 1.0);
        let at = place as usize;
        Between {
            at: [before + at, before + (at + 1).min(count - 1)],
            part: place - at as f32,
        }
    }

    /// The same of the samples of chroma that belong to these, where that is halved so often.
    #[inline]
    fn halved(self, by: u8) -> Between {
        Between {
            at: self.at.map(|at| at >> by),
            ..self
        }
    }

    #[inline]
    fn mix(self, first: f32, second: f32) -> f32 {
        first + (second - first) * self.part
    }
}

const WIDE: usize = TILE as usize;

/// Where the pixels of a row of a tile are among the samples of a plane.
struct Columns {
    /// The first sample that one of them has something of, and the one behind the last.
    first: usize,
    end: usize,
    /// Behind which of those from the first on each pixel is, and how far, with 15 bits behind the point.
    at: [u32; WIDE],
    parts: Line,
}

impl Columns {
    fn of(all: &[Between; WIDE]) -> Columns {
        let first = all[0].at[0];
        // Both are one where a pixel lies beyond the last sample's middle, or two of luma have one of chroma: the next is no part of it then.
        let part = |of: Between| if of.at[0] == of.at[1] { 0.0 } else { of.part };
        Columns {
            first,
            end: all[WIDE - 1].at[1] + 1,
            at: all.map(|of| (of.at[0] - first) as u32),
            parts: all.map(|of| (part(of) * f32::from(i16::MAX)) as i16),
        }
    }

    /// The samples of a row of pixels that is so far from the first of two rows of these, whose samples have `behind` bits behind the point less than they are to
    /// have. `mixed` is room for what stands between the two.
    #[inline]
    fn line<S: Sample>(
        &self,
        [one, other]: [&[S]; 2],
        (part, behind): (f32, u32),
        mixed: &mut Vec<i16>,
        to: &mut Line,
    ) {
        let count = self.end - self.first;
        // One more is behind the last.
        mixed.resize(count + 1, 0);
        let part = (part * f32::from(1i16 << behind)).round() as i16;
        let all = one[self.first..self.end]
            .iter()
            .zip(&other[self.first..self.end]);
        for (to, (a, b)) in mixed.iter_mut().zip(all) {
            let (a, b) = (a.get() as i16, b.get() as i16);
            *to = (a << behind) + (b - a) * part;
        }
        let mut sides = [[0; WIDE]; 2];
        for x in 0..WIDE {
            let at = self.at[x] as usize;
            let pair: &[i16; 2] = mixed[at..]
                .first_chunk()
                .expect("one more is behind the last");
            (sides[0][x], sides[1][x]) = (pair[0], pair[1]);
        }
        let [before, behind] = &sides;
        for x in 0..WIDE {
            let far = (behind[x] - before[x]) << 1;
            to[x] = before[x] + ((i32::from(far) * i32::from(self.parts[x])) >> 16) as i16;
        }
    }
}

impl Look {
    /// `is_file`: whether the film came as a file. Of such a one that does not say how its colours are made Chrome 159 takes one that is less than 720 lines
    /// high for one of standard definition, and none that a page appends.
    pub fn new(of: Arc<Frame>, size: [u32; 2], is_file: bool) -> Look {
        let [left, right, top, bottom] = of.crop.map(|of| of as usize);
        let shown = [of.width - left - right, of.height - top - bottom];
        Look {
            colors: Colors::of(&of, shown[1], is_file),
            of,
            shown: shown.map(|side| side as f32),
            size: size.map(|side| side.max(1) as f32),
        }
    }

    /// Between which samples of luma a place is, by which part of the picture lies before it along an axis. Chroma has those of these, one for each two, since
    /// Chrome 159 has the picture in red, green and blue before it makes it larger or smaller.
    #[inline]
    fn between(&self, axis: usize, part: f32) -> Between {
        let before = self.of.crop[2 * axis] as usize;
        let count = self.shown[axis];
        Between::of(part * count, before, count as usize)
    }

    /// The tile that begins so many pixels from the left and the upper edge.
    pub fn tile(&self, at: [u32; 2], to: &mut Pixels) {
        match self.of.depth {
            8 => self.tile_of::<u8>(at, to),
            _ => self.tile_of::<u16>(at, to),
        }
    }

    fn tile_of<S: Sample>(&self, at: [u32; 2], to: &mut Pixels) {
        if self.size == self.shown {
            return self.same::<S>(at.map(|at| at as usize), to);
        }
        self.scaled::<S>(at, to);
    }

    /// How many bits are behind the point of a `Line` less than behind that of a sample.
    fn behind(&self) -> u32 {
        BITS - u32::from(self.of.depth - 8)
    }

    fn scaled<S: Sample>(&self, [left, top]: [u32; 2], to: &mut Pixels) {
        let along = |x: usize| (left as f32 + x as f32 + 0.5) / self.size[0];
        let all: [Between; WIDE] = std::array::from_fn(|x| self.between(0, along(x)));
        let ([x, y], behind) = (self.of.halves, self.behind());
        let planes = [Columns::of(&all), Columns::of(&all.map(|of| of.halved(x)))];
        let colors = self.colors.whole();
        let mut lines = [[0; WIDE]; 3];
        let mut mixed = Vec::new();
        for (at, row) in to.as_chunks_mut::<WIDE>().0.iter_mut().enumerate() {
            let down = self.between(1, (top as f32 + at as f32 + 0.5) / self.size[1]);
            for (i, line) in lines.iter_mut().enumerate() {
                let down = if i == 0 { down } else { down.halved(y) };
                planes[i.min(1)].line(
                    down.at.map(|y| self.of.row::<S>(i, y)),
                    (down.part, behind),
                    &mut mixed,
                    line,
                );
            }
            let [y, u, v] = &lines;
            colors.pixels([y, u, v], row);
        }
    }

    /// The same where each sample of luma is a pixel. What is beyond the last one is as that.
    fn same<S: Sample>(&self, at: [usize; 2], to: &mut Pixels) {
        let [across, down] = [0, 1].map(|axis| {
            let first = self.of.crop[2 * axis] as usize;
            let end = first + self.shown[axis] as usize;
            (first + at[axis], end)
        });
        let count = WIDE.min(across.1 - across.0);
        let colors = self.colors.whole();
        let ([wide, high], behind) = (self.of.halves, self.behind());
        let whole = |to: &mut Line, row: &[S]| {
            for (to, of) in to.iter_mut().zip(&row[across.0..across.1]) {
                *to = (of.get() as i16) << behind;
            }
        };
        let mut lines = [[0; WIDE]; 3];
        for (y, row) in to.as_chunks_mut::<WIDE>().0.iter_mut().enumerate() {
            let y = (down.0 + y).min(down.1 - 1);
            whole(&mut lines[0], self.of.row(0, y));
            let odd = across.0 % 2;
            for (i, line) in lines.iter_mut().enumerate().skip(1) {
                let chroma = self.of.row::<S>(i, y >> high);
                if wide == 0 {
                    whole(line, chroma);
                    continue;
                }
                let chroma = &chroma[across.0 / 2..across.1.div_ceil(2)];
                let sample = |of: S| (of.get() as i16) << behind;
                line[0] = sample(chroma[0]);
                let pairs = line[odd..].as_chunks_mut::<2>().0;
                for (to, of) in pairs.iter_mut().zip(&chroma[odd..]) {
                    *to = [sample(*of); 2];
                }
                if odd == 1 && count == WIDE {
                    line[WIDE - 1] = sample(chroma[WIDE / 2]);
                }
            }
            for line in &mut lines {
                let last = line[count - 1];
                line[count..].fill(last);
            }
            let [y, u, v] = &lines;
            colors.pixels([y, u, v], row);
        }
    }

    /// The same of a picture that goes through a map, whose way back this is.
    pub fn mapped(&self, at: [u32; 2], back: &Back, to: &mut Pixels) {
        match self.of.depth {
            8 => self.mapped_of::<u8>(at, back, to),
            _ => self.mapped_of::<u16>(at, back, to),
        }
    }

    fn mapped_of<S: Sample>(&self, [left, top]: [u32; 2], back: &Back, to: &mut Pixels) {
        let ([x_by, y_by], one) = (self.of.halves, f32::from(1u16 << (self.of.depth - 8)));
        for (i, to) in to.iter_mut().enumerate() {
            let x = left as f32 + (i % WIDE) as f32 + 0.5;
            let y = top as f32 + (i / WIDE) as f32 + 0.5;
            let at = back.at([x, y]);
            // How much of the pixel is in it, by how far that is from its sides.
            let along = |axis: usize| {
                let far = at[axis].min(self.size[axis] - at[axis]);
                (far / back.wide[axis] + 0.5).clamp(0.0, 1.0)
            };
            let alpha = along(0) * along(1);
            if alpha == 0.0 {
                *to = [0; 4];
                continue;
            }
            let of = [0, 1].map(|axis: usize| self.between(axis, at[axis] / self.size[axis]));
            let samples = [0, 1, 2].map(|i| {
                let [mut across, mut down] = of;
                if i > 0 {
                    (across, down) = (across.halved(x_by), down.halved(y_by));
                }
                let row = |y: usize| {
                    let row = self.of.row::<S>(i, y);
                    let of = |x: usize| row[x].get() as f32 / one;
                    across.mix(of(across.at[0]), of(across.at[1]))
                };
                down.mix(row(down.at[0]), row(down.at[1]))
            });
            let own = self.colors.pixel(samples[0], samples[1], samples[2]);
            *to = own.map(|part| (f32::from(part) * alpha + 0.5) as u8);
        }
    }
}

/// From a place of the window to one of the picture.
pub struct Back {
    map: [f32; 6],
    /// How far a pixel goes along each axis there.
    wide: [f32; 2],
}

impl Back {
    /// None where the map leaves nothing of the picture.
    pub fn new(map: &[Number; 6]) -> Option<Back> {
        let [a, b, c, d, e, f] = map.map(|of| f64::from(of.0));
        let by = a * d - b * c;
        let map = [
            d / by,
            -b / by,
            -c / by,
            a / by,
            (c * f - d * e) / by,
            (b * e - a * f) / by,
        ];
        let map = map.map(|of| of as f32);
        let is_one = by != 0.0 && map.iter().all(|of| of.is_finite());
        let wide = [map[0].hypot(map[2]), map[1].hypot(map[3])];
        is_one.then_some(Back { map, wide })
    }

    fn at(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [a, b, c, d, e, f] = self.map;
        [a * x + c * y + e, b * x + d * y + f]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use video::Plane;

    /// 64 columns of a grey each, and 16 rows.
    fn frame() -> Arc<Frame> {
        let plane = |stride: usize, of: fn(usize) -> u8| Plane {
            samples: (0..stride * stride / 4).map(of).collect(),
            stride,
        };
        let grey = plane(32, |_| 128);
        let luma = plane(64, |i| 16 + (i % 64) as u8 * 3);
        Arc::new(Frame::of([64, 16], &[luma, grey.clone(), grey]))
    }

    fn drawn(size: [u32; 2]) -> Box<Pixels> {
        let mut all = Box::new([[0; 4]; WIDE * WIDE]);
        Look::new(frame(), size, true).tile([0, 0], &mut all);
        all
    }

    #[test]
    fn a_grey_is_as_light_as_its_sample_says() {
        let all = drawn([64, 16]);
        for x in 0..64 {
            let grey = (x as f32 * 3.0 * 255.0 / 219.0 + 0.5) as u8;
            assert_eq!(all[5 * WIDE + x], [grey, grey, grey, 255], "{x}");
        }
    }

    #[test]
    fn a_larger_one_goes_from_one_sample_to_the_next() {
        let (one, two) = (drawn([64, 16]), drawn([128, 32]));
        // The middles of two pixels are a quarter of a sample beside that of it.
        let own = |x: usize| f32::from(one[x][0]);
        for x in 1..63 {
            let sides = [2 * x, 2 * x + 1].map(|x| f32::from(two[7 * WIDE + x][0]));
            assert!((sides[0] - (own(x) * 0.75 + own(x - 1) * 0.25)).abs() <= 1.0);
            assert!((sides[1] - (own(x) * 0.75 + own(x + 1) * 0.25)).abs() <= 1.0);
        }
    }

    /// 16 rows of three colours, whose samples are those themselves.
    fn own<S: Sample>(depth: u8) -> Box<Pixels> {
        let mut frame = Frame::like([64, 16], depth, [0, 0], None);
        (frame.color.is_full, frame.color.matrix) = (true, 0);
        let planes = [10, 200, 90].map(|of| Plane {
            samples: vec![S::of(of << (depth - 8)); 64 * 16],
            stride: 64,
        });
        let mut all = Box::new([[0; 4]; WIDE * WIDE]);
        Look::new(Arc::new(frame.filled(&planes)), [64, 16], true).tile([0, 0], &mut all);
        all
    }

    #[test]
    fn ten_bits_are_drawn_as_eight() {
        let (eight, ten) = (own::<u8>(8), own::<u16>(10));
        assert_eq!(eight[5 * WIDE + 7], [90, 10, 200, 255]);
        assert!(eight == ten);
    }

    #[test]
    fn one_in_its_own_size_is_as_any_other() {
        let plane = |stride: usize, by: usize| Plane {
            samples: (0..stride * stride).map(|i| (i * by % 251) as u8).collect(),
            stride,
        };
        for crop in [[0, 0, 0, 0], [1, 1, 3, 2], [2, 21, 1, 0]] {
            let mut frame = Frame::of([320, 280], &[plane(320, 7), plane(160, 3), plane(160, 5)]);
            frame.crop = crop;
            let size = [320 - crop[0] - crop[1], 280 - crop[2] - crop[3]];
            let look = Look::new(Arc::new(frame), size, true);
            for at in [[0, 0], [256, 0], [0, 256], [256, 256]] {
                let mut both = [(); 2].map(|()| Box::new([[0; 4]; WIDE * WIDE]));
                look.scaled::<u8>(at, &mut both[0]);
                look.same::<u8>(at.map(|at| at as usize), &mut both[1]);
                let [one, two] = &both;
                for (one, two) in one.as_flattened().iter().zip(two.as_flattened()) {
                    assert!(one.abs_diff(*two) <= 1, "{crop:?} {at:?}: {one} {two}");
                }
            }
        }
    }

    #[test]
    fn one_that_is_turned_is_seen_in_its_place_alone() {
        // A quarter of a turn, and 20 to the right.
        let map = [0.0, 1.0, -1.0, 0.0, 20.0, 0.0].map(Number);
        let back = Back::new(&map).expect("a way back");
        let (frame, straight) = (frame(), drawn([64, 16]));
        let mut all = Box::new([[0; 4]; WIDE * WIDE]);
        Look::new(frame, [64, 16], true).mapped([0, 0], &back, &mut all);
        for y in 0..64 {
            assert_eq!(all[y * WIDE + 10], straight[9 * WIDE + y]);
            assert_eq!([all[y * WIDE + 3], all[y * WIDE + 20]], [[0; 4]; 2]);
        }
        assert!(Back::new(&[Number(0.0); 6]).is_none());
    }
}
