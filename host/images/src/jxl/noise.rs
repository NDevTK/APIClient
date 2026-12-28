//! "Noise": the grain of a picture, made anew from numbers that only look as if by chance.

use super::Fault;
use super::bits::Bits;
use super::plane::Plane;

/// How strong the grain is, by how bright a place is.
pub struct Noise([f32; 8]);

/// "Xorshift128+", eight beside each other.
struct Random {
    a: [u64; 8],
    b: [u64; 8],
}

/// "SplitMix64".
fn split(of: u64) -> u64 {
    let of = (of ^ of >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let of = (of ^ of >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
    of ^ of >> 31
}

impl Random {
    fn new(seeds: [u32; 4]) -> Random {
        let first = |high: u32, low: u32| {
            let all = u64::from(high) << 32 | u64::from(low);
            let mut last = split(all.wrapping_add(0x9e37_79b9_7f4a_7c15));
            std::array::from_fn(|i| {
                if i > 0 {
                    last = split(last);
                }
                last
            })
        };
        Random {
            a: first(seeds[0], seeds[1]),
            b: first(seeds[2], seeds[3]),
        }
    }

    /// The next sixteen numbers of sixteen bits.
    fn next(&mut self) -> [u16; 16] {
        let mut all = [0; 16];
        for (i, two) in all.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let (mut of, last) = (self.a[i], self.b[i]);
            self.a[i] = last;
            let bits = of.wrapping_add(last);
            of ^= of << 23;
            *two = [(bits >> 16) as u16, (bits >> 48) as u16];
            self.b[i] = of ^ last ^ of >> 18 ^ last >> 5;
        }
        all
    }
}

impl Noise {
    pub fn next(bits: &mut Bits) -> Result<Noise, Fault> {
        let mut all = [0.0; 8];
        for of in &mut all {
            *of = bits.read(10)? as f32 / 1024.0;
        }
        Ok(Noise(all))
    }

    fn strength(&self, light: f32) -> f32 {
        let at = (light * 6.0).max(0.0);
        let first = at.floor();
        let (first, part) = if first > 6.0 {
            (6.0, 1.0)
        } else {
            (first, at - first)
        };
        let [a, b] = [self.0[first as usize], self.0[first as usize + 1]];
        ((b - a) * part + a).clamp(0.0, 1.0)
    }

    /// Adds it to a frame's X, Y and B. `frames`: how many were shown and how many not since then, this one included. `side`: that of a
    /// group. `more`: how much of the luma is in X and B.
    pub fn draw(&self, planes: &mut [Plane], frames: [u32; 2], side: usize, more: [f32; 2]) {
        if self.0 == [0.0; 8] {
            return;
        }
        let (width, height) = (planes[0].width, planes[0].height);
        let mut grain = [0; 3].map(|_| Plane::new(width, height));
        for y in (0..height).step_by(side) {
            for x in (0..width).step_by(side) {
                let mut random = Random::new([frames[0], frames[1], x as u32, y as u32]);
                let (right, below) = (width.min(x + side), height.min(y + side));
                for of in &mut grain {
                    for y in y..below {
                        for to in of.row_mut(y)[x..right].chunks_mut(16) {
                            to.iter_mut()
                                .zip(random.next())
                                .for_each(|(to, of)| *to = of.into());
                        }
                    }
                }
            }
        }
        let grain = grain.map(|of| of.sharpened());
        let [x, y, b] = planes.first_chunk_mut().expect("the colours");
        for row in 0..height {
            let [red, green, both] = grain.each_ref().map(|of| of.row(row));
            let (x, y, b) = (x.row_mut(row), y.row_mut(row), b.row_mut(row));
            for i in 0..width {
                let strong = [(y[i] + x[i]) * 0.5, (y[i] - x[i]) * 0.5].map(|of| self.strength(of));
                let [red, green, both] = [red[i], green[i], both[i]].map(|of| of * 0.22);
                let of = |own: f32, strong: f32| strong * (own * 0.007_812_5 + both * 0.992_187_5);
                let (red, green) = (of(red, strong[0]), of(green, strong[1]));
                let all = red + green;
                x[i] += all * more[0] + (red - green);
                y[i] += all;
                b[i] += all * more[1];
            }
        }
    }
}
