//! §8.3 Intra prediction process: a block made of the samples beside it, which are in the plane already.

/// Samples of a plane, and where in it a block begins.
pub struct Place<'a> {
    pub plane: &'a mut [u8],
    pub stride: usize,
    pub at: usize,
}

/// Which neighbours of a block are there for it: those at its left, above it, above and to the right, and at its corner.
#[derive(Clone, Copy, Default, Debug)]
pub struct Beside {
    pub left: bool,
    pub above: bool,
    pub right: bool,
    pub corner: bool,
}

impl Place<'_> {
    #[inline]
    fn above<const N: usize>(&self) -> [u8; N] {
        let from = self.at - self.stride;
        let row = self.plane[from..].first_chunk();
        *row.expect("a row above it")
    }

    #[inline]
    fn left<const N: usize>(&self) -> [u8; N] {
        std::array::from_fn(|y| self.plane[self.at + y * self.stride - 1])
    }

    fn corner(&self) -> u8 {
        self.plane[self.at - self.stride - 1]
    }

    #[inline]
    fn fill<const N: usize>(&mut self, of: impl Fn(usize) -> [u8; N]) {
        let rows = self.plane[self.at..].chunks_mut(self.stride).take(N);
        for (y, row) in rows.enumerate() {
            *row.first_chunk_mut().expect("a block lies in its plane") = of(y);
        }
    }

    /// The mean of what is there of its left and upper samples, or the middle.
    fn mean<const N: usize>(&self, left: bool, above: bool) -> u8 {
        let sum = |all: [u8; N]| all.iter().map(|of| u32::from(*of)).sum::<u32>();
        let (mut all, mut count) = (0, 0);
        if left {
            (all, count) = (sum(self.left()), N as u32);
        }
        if above {
            (all, count) = (all + sum(self.above()), count + N as u32);
        }
        match count {
            0 => 128,
            count => ((all + count / 2) / count) as u8,
        }
    }
}

#[inline]
fn two(a: u8, b: u8) -> u8 {
    ((u16::from(a) + u16::from(b) + 1) >> 1) as u8
}

#[inline]
fn three(a: u8, b: u8, c: u8) -> u8 {
    ((u16::from(a) + 2 * u16::from(b) + u16::from(c) + 2) >> 2) as u8
}

/// The modes of §8.3.1.2 and §8.3.2.2 by their numbers.
const VERTICAL: u8 = 0;
const HORIZONTAL: u8 = 1;
const MEAN: u8 = 2;
const DOWN_LEFT: u8 = 3;
const DOWN_RIGHT: u8 = 4;
const VERTICAL_RIGHT: u8 = 5;
const HORIZONTAL_DOWN: u8 = 6;
const VERTICAL_LEFT: u8 = 7;
const HORIZONTAL_UP: u8 = 8;

/// The neighbours that a mode reads: false where one of them is not there, so that no block may have the mode.
pub fn may_be(mode: u8, beside: Beside) -> bool {
    match mode {
        VERTICAL | DOWN_LEFT | VERTICAL_LEFT => beside.above,
        HORIZONTAL | HORIZONTAL_UP => beside.left,
        MEAN => true,
        _ => beside.left && beside.above && beside.corner,
    }
}

/// A square of N by its samples above, twice as many as it is wide, at its left and at its corner. `mean`: its value for that mode.
#[inline(always)]
fn directed<const N: usize, const TWICE: usize>(
    mode: u8,
    above: &[u8; TWICE],
    left: &[u8; N],
    corner: u8,
) -> [[u8; N]; N] {
    // The samples from the lowest at the left over the corner to the last above, so that the corner has the place N.
    let around = |i: usize| match i {
        i if i < N => left[N - 1 - i],
        i if i == N => corner,
        i => above[i - N - 1],
    };
    let bent = |i: usize| three(around(i - 1), around(i), around(i + 1));
    let up = |i: usize| above[i.min(TWICE - 1)];
    std::array::from_fn(|y| {
        std::array::from_fn(|x| match mode {
            VERTICAL => above[x],
            HORIZONTAL => left[y],
            DOWN_LEFT => three(up(x + y), up(x + y + 1), up(x + y + 2)),
            DOWN_RIGHT => bent(N + x - y),
            VERTICAL_RIGHT => {
                let z = 2 * x as i32 - y as i32;
                let at = N + x - (y >> 1);
                match z {
                    z if z >= 0 && z % 2 == 0 => two(around(at), around(at + 1)),
                    z if z >= 0 => bent(at),
                    -1 => bent(N),
                    // Down the left side.
                    _ => bent(N + 2 * x + 1 - y),
                }
            }
            HORIZONTAL_DOWN => {
                let z = 2 * y as i32 - x as i32;
                match z {
                    z if z >= 0 && z % 2 == 0 => {
                        let at = N + (x >> 1) - y;
                        two(around(at), around(at - 1))
                    }
                    z if z >= 0 => bent(N + (x >> 1) - y),
                    -1 => bent(N),
                    _ => bent(N + x - 2 * y - 1),
                }
            }
            VERTICAL_LEFT => {
                let at = x + (y >> 1);
                match y % 2 {
                    0 => two(up(at), up(at + 1)),
                    _ => three(up(at), up(at + 1), up(at + 2)),
                }
            }
            _ => {
                let (z, at) = (x + 2 * y, y + (x >> 1));
                let down = |i: usize| left[i.min(N - 1)];
                match z {
                    z if z > 2 * N - 3 => left[N - 1],
                    z if z % 2 == 0 => two(down(at), down(at + 1)),
                    _ => three(down(at), down(at + 1), down(at + 2)),
                }
            }
        })
    })
}

/// §8.3.1.2 Intra_4x4 sample prediction.
pub fn four(place: &mut Place<'_>, mode: u8, beside: Beside) {
    if mode == MEAN {
        let mean = place.mean::<4>(beside.left, beside.above);
        return place.fill(|_| [mean; 4]);
    }
    let mut above = [0; 8];
    if beside.above {
        if beside.right {
            above = place.above();
        } else {
            let own: [u8; 4] = place.above();
            above[..4].copy_from_slice(&own);
            above[4..].fill(own[3]);
        }
    }
    let left = if beside.left { place.left() } else { [0; 4] };
    let corner = if beside.corner { place.corner() } else { 0 };
    let all = directed::<4, 8>(mode, &above, &left, corner);
    place.fill(|y| all[y]);
}

/// §8.3.2.2 Intra_8x8 sample prediction, whose neighbours are made smooth before (§8.3.2.2.1).
pub fn eight(place: &mut Place<'_>, mode: u8, beside: Beside) {
    let mut above = [0u8; 16];
    let corner = if beside.corner { place.corner() } else { 0 };
    if beside.above {
        let raw: [u8; 16] = if beside.right {
            place.above()
        } else {
            let own: [u8; 8] = place.above();
            std::array::from_fn(|x| own[x.min(7)])
        };
        above = std::array::from_fn(|x| {
            let before = match x {
                0 if beside.corner => corner,
                0 => raw[0],
                x => raw[x - 1],
            };
            three(before, raw[x], raw[(x + 1).min(15)])
        });
    }
    let mut left = [0u8; 8];
    if beside.left {
        let raw: [u8; 8] = place.left();
        left = std::array::from_fn(|y| {
            let before = match y {
                0 if beside.corner => corner,
                0 => raw[0],
                y => raw[y - 1],
            };
            three(before, raw[y], raw[(y + 1).min(7)])
        });
    }
    let corner = match (beside.corner, beside.left, beside.above) {
        (false, ..) => 0,
        (_, false, false) => corner,
        (_, false, true) => three(corner, corner, place.above::<1>()[0]),
        (_, true, false) => three(corner, corner, place.left::<1>()[0]),
        _ => three(place.above::<1>()[0], corner, place.left::<1>()[0]),
    };
    if mode == MEAN {
        let sum = |all: [u8; 8]| all.iter().map(|of| u32::from(*of)).sum::<u32>();
        let mean = match (beside.left, beside.above) {
            (true, true) => (sum(left) + sum(*above.first_chunk().expect("8")) + 8) >> 4,
            (true, false) => (sum(left) + 4) >> 3,
            (false, true) => (sum(*above.first_chunk().expect("8")) + 4) >> 3,
            _ => 128,
        };
        return place.fill(|_| [mean as u8; 8]);
    }
    let all = directed::<8, 16>(mode, &above, &left, corner);
    place.fill(|y| all[y]);
}

/// §8.3.3 Intra_16x16 prediction. False where a sample that the mode reads is not there.
pub fn sixteen(place: &mut Place<'_>, mode: u8, beside: Beside) -> bool {
    match mode {
        0 if beside.above => {
            let above: [u8; 16] = place.above();
            place.fill(|_| above);
        }
        1 if beside.left => {
            let left: [u8; 16] = place.left();
            place.fill(|y| [left[y]; 16]);
        }
        2 => {
            let mean = place.mean::<16>(beside.left, beside.above);
            place.fill(|_| [mean; 16]);
        }
        3 if beside.left && beside.above && beside.corner => plane::<16>(place, 5),
        _ => return false,
    }
    true
}

/// §8.3.3.4 and §8.3.4.4, the prediction by a plane.
fn plane<const N: usize>(place: &mut Place<'_>, by: i32) {
    let (above, left): ([u8; N], [u8; N]) = (place.above(), place.left());
    let corner = i32::from(place.corner());
    let slope = |of: &[u8; N]| {
        let half = N / 2;
        let at = |i: usize| i32::from(of[i]);
        let mut all = 0;
        for i in 0..half {
            let before = if i + 1 == half {
                corner
            } else {
                at(half - 2 - i)
            };
            all += (i as i32 + 1) * (at(half + i) - before);
        }
        (by * all + 32) >> 6
    };
    let (across, down) = (slope(&above), slope(&left));
    let middle = 16 * (i32::from(left[N - 1]) + i32::from(above[N - 1]));
    let begin = N as i32 / 2 - 1;
    place.fill::<N>(|y| {
        let row = middle + down * (y as i32 - begin) + 16;
        std::array::from_fn(|x| ((row + across * (x as i32 - begin)) >> 5).clamp(0, 255) as u8)
    });
}

/// §8.3.4 Intra prediction process for chroma samples, of a block of 8x8. False where a sample that the mode reads is not there.
pub fn chroma(place: &mut Place<'_>, mode: u8, beside: Beside) -> bool {
    match mode {
        0 => {
            // A mean for each quarter: of its own samples of both sides, or in the two others of one side where that is there.
            let at = place.at;
            for (x, y) in [(0, 0), (4, 0), (0, 4), (4, 4)] {
                let (left, above) = (beside.left, beside.above);
                let (left, above) = match (x, y) {
                    (4, 0) if above => (false, true),
                    (0, 4) if left => (true, false),
                    _ => (left, above),
                };
                let sum = |all: [u8; 4]| all.iter().map(|of| u32::from(*of)).sum::<u32>();
                let (mut all, mut count) = (0, 0);
                if left {
                    let own = Place {
                        plane: &mut *place.plane,
                        stride: place.stride,
                        at: at + y * place.stride,
                    };
                    (all, count) = (sum(own.left()), 4);
                }
                if above {
                    let own = Place {
                        plane: &mut *place.plane,
                        stride: place.stride,
                        at: at + x,
                    };
                    (all, count) = (all + sum(own.above()), count + 4);
                }
                let mean = match count {
                    0 => 128,
                    count => ((all + count / 2) / count) as u8,
                };
                let mut own = Place {
                    plane: &mut *place.plane,
                    stride: place.stride,
                    at: at + y * place.stride + x,
                };
                own.fill(|_| [mean; 4]);
            }
        }
        1 if beside.left => {
            let left: [u8; 8] = place.left();
            place.fill(|y| [left[y]; 8]);
        }
        2 if beside.above => {
            let above: [u8; 8] = place.above();
            place.fill(|_| above);
        }
        3 if beside.left && beside.above && beside.corner => plane::<8>(place, 34),
        _ => return false,
    }
    true
}
