//! A picture of a film as the window has it: in another size, and in red, green and blue.

use apiclient_messages::picture::{Number, TILE};
use std::sync::Arc;
use video::h264::Frame;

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
        let kg = 1.0 - kr - kb;
        let (luma, chroma, first) = match frame.color.is_full {
            true => (1.0, 1.0, 0.0),
            false => (255.0 / 219.0, 255.0 / 224.0, 16.0),
        };
        let (red, blue) = (2.0 * (1.0 - kr) * chroma, 2.0 * (1.0 - kb) * chroma);
        let green = [-blue * kb / kg, -red * kr / kg];
        let black = -first * luma;
        Colors {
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

    #[inline(always)]
    fn pixel(&self, y: f32, u: f32, v: f32) -> [u8; 4] {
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

    /// The same of the samples of chroma that belong to these.
    #[inline]
    fn halved(self) -> Between {
        Between {
            at: self.at.map(|at| at / 2),
            ..self
        }
    }

    #[inline]
    fn mix(self, first: f32, second: f32) -> f32 {
        first + (second - first) * self.part
    }
}

const WIDE: usize = TILE as usize;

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
    pub fn tile(&self, [left, top]: [u32; 2], to: &mut Pixels) {
        let along = |x: usize| (left as f32 + x as f32 + 0.5) / self.size[0];
        let columns: [Between; WIDE] = std::array::from_fn(|x| self.between(0, along(x)));
        let (first, end) = (columns[0].at[0], columns[WIDE - 1].at[1] + 1);
        let halves = columns.map(|of| of.halved());
        let mut lines = [[0f32; WIDE]; 3];
        let mut mixed = Vec::new();
        for (y, row) in to.as_chunks_mut::<WIDE>().0.iter_mut().enumerate() {
            let down = self.between(1, (top as f32 + y as f32 + 0.5) / self.size[1]);
            let planes = [
                (&columns, down, first, end),
                (&halves, down.halved(), first / 2, end.div_ceil(2)),
            ];
            for (i, line) in lines.iter_mut().enumerate() {
                let (columns, down, first, end) = planes[i.min(1)];
                let row = |y: usize| &self.of.row(i, y)[first..end];
                let [one, other] = down.at.map(row);
                let all = one.iter().zip(other);
                mixed.clear();
                mixed.extend(all.map(|(a, b)| down.mix(f32::from(*a), f32::from(*b))));
                for (to, of) in line.iter_mut().zip(columns) {
                    *to = of.mix(mixed[of.at[0] - first], mixed[of.at[1] - first]);
                }
            }
            let [y, u, v] = &lines;
            for (to, ((y, u), v)) in row.iter_mut().zip(y.iter().zip(u).zip(v)) {
                *to = self.colors.pixel(*y, *u, *v);
            }
        }
    }

    /// The same of a picture that goes through a map, whose way back this is.
    pub fn mapped(&self, [left, top]: [u32; 2], back: &Back, to: &mut Pixels) {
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
                let [across, down] = if i == 0 { of } else { of.map(Between::halved) };
                let row = |y: usize| {
                    let row = self.of.row(i, y);
                    let of = |x: usize| f32::from(row[x]);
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
