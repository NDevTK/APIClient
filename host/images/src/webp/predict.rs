//! RFC 6386 §12 "Intraframe Prediction": the samples of a macroblock by those around it, which are not filtered yet.

/// The modes of a block of luma, the first four of which a macroblock has as well: §8.
pub const DC: u8 = 0;
pub const TRUE_MOTION: u8 = 1;
pub const ABOVE: u8 = 2;
pub const LEFT: u8 = 3;
pub const DOWN_RIGHT: u8 = 4;
pub const VERTICAL_RIGHT: u8 = 5;
pub const DOWN_LEFT: u8 = 6;
pub const VERTICAL_LEFT: u8 = 7;
pub const HORIZONTAL_DOWN: u8 = 8;
pub const HORIZONTAL_UP: u8 = 9;

/// A row of `Work`, and where the macroblock's luma and its two planes of chroma begin in it.
pub const SIDE: usize = 32;
pub const LUMA: usize = SIDE + 8;
pub const CHROMA: [usize; 2] = [SIDE * 18 + 8, SIDE * 18 + 24];

/// The samples of a macroblock with a row above it and a column to its left of each plane, and four more above and to the right of luma.
pub struct Work {
    pub samples: [u8; SIDE * 26],
    is_first: bool,
}

/// The samples above: those of luma, the four to their right, and of each chroma.
pub type Above = ([u8; 16], [u8; 4], [[u8; 8]; 2]);

const PLANES: [(usize, usize); 3] = [(LUMA, 16), (CHROMA[0], 8), (CHROMA[1], 8)];

impl Work {
    /// Before the first macroblock of a row: 127 stands above the picture, and 129 to its left.
    pub fn begins(row: usize) -> Work {
        let mut samples = [0; SIDE * 26];
        for (from, side) in PLANES {
            for y in 0..side {
                samples[from + y * SIDE - 1] = 129;
            }
            samples[from - SIDE - 1] = if row > 0 { 129 } else { 127 };
            if row == 0 {
                let more = if side == 16 { 4 } else { 0 };
                samples[from - SIDE..][..side + more].fill(127);
            }
        }
        Work {
            samples,
            is_first: true,
        }
    }

    /// Goes on to the next macroblock: the last column of this one is to its left.
    pub fn moves(&mut self, column: usize, above: Option<Above>) {
        debug_assert_eq!(self.is_first, column == 0, "each comes once");
        if !std::mem::take(&mut self.is_first) {
            for (from, side) in PLANES {
                for y in 0..=side {
                    let row = from - SIDE + y * SIDE;
                    self.samples[row - 1] = self.samples[row + side - 1];
                }
            }
        }
        if let Some((luma, next, chroma)) = above {
            let to = &mut self.samples;
            to[LUMA - SIDE..][..16].copy_from_slice(&luma);
            to[LUMA - SIDE + 16..][..4].copy_from_slice(&next);
            for (from, above) in CHROMA.into_iter().zip(chroma) {
                to[from - SIDE..][..8].copy_from_slice(&above);
            }
        }
    }

    /// The four samples above and to the right stand beside the other rows of blocks too: §12.3.
    pub fn spreads_corner(&mut self) {
        let from = LUMA - SIDE + 16;
        for row in [4, 8, 12] {
            self.samples.copy_within(from..from + 4, from + row * SIDE);
        }
    }
}

/// The true motion of a square: what is above and what is to the left, less the corner.
fn true_motion(work: &mut Work, from: usize, side: usize) {
    let samples = &mut work.samples;
    let corner = i32::from(samples[from - SIDE - 1]);
    for y in 0..side {
        let left = i32::from(samples[from + y * SIDE - 1]) - corner;
        for x in 0..side {
            let above = i32::from(samples[from - SIDE + x]);
            samples[from + y * SIDE + x] = (above + left).clamp(0, 255) as u8;
        }
    }
}

/// A plane of a macroblock by its one mode. `has`: whether there are samples to its left and above it.
pub fn whole(work: &mut Work, from: usize, side: usize, mode: u8, has: [bool; 2]) {
    let samples = &mut work.samples;
    match mode {
        TRUE_MOTION => true_motion(work, from, side),
        ABOVE => {
            for y in 0..side {
                samples.copy_within(from - SIDE..from - SIDE + side, from + y * SIDE);
            }
        }
        LEFT => {
            for y in 0..side {
                let row = from + y * SIDE;
                let left = samples[row - 1];
                samples[row..row + side].fill(left);
            }
        }
        _ => {
            let left = (0..side).map(|y| u32::from(samples[from + y * SIDE - 1]));
            let above = samples[from - SIDE..][..side]
                .iter()
                .map(|of| u32::from(*of));
            let side = side as u32;
            let mean = match has {
                [true, true] => (left.chain(above).sum::<u32>() + side) / (2 * side),
                [true, false] => (left.sum::<u32>() + side / 2) / side,
                [false, true] => (above.sum::<u32>() + side / 2) / side,
                [false, false] => 128,
            };
            let side = side as usize;
            for y in 0..side {
                samples[from + y * SIDE..][..side].fill(mean as u8);
            }
        }
    }
}

fn mean2(a: u8, b: u8) -> u8 {
    a.midpoint(b) + ((a ^ b) & 1)
}

fn mean3(a: u8, b: u8, c: u8) -> u8 {
    ((u32::from(a) + 2 * u32::from(b) + u32::from(c) + 2) >> 2) as u8
}

/// A block of luma by its mode: §12.3. Its names are the standard's: the samples from the last to the left up to the corner, and from there
/// to the right.
pub fn block(work: &mut Work, from: usize, mode: u8) {
    if mode == TRUE_MOTION {
        return true_motion(work, from, 4);
    }
    let samples = &mut work.samples;
    let above: [u8; 8] = *samples[from - SIDE..].first_chunk().expect("the row above");
    let [i, j, k, l] = [0, 1, 2, 3].map(|y| samples[from + y * SIDE - 1]);
    let x = samples[from - SIDE - 1];
    let [a, b, c, d, e, f, g, h] = above;
    let edge = [l, k, j, i, x, a, b, c, d];
    // Along each diagonal, down to the right, from the lowest row's first on.
    let down = |at: usize| mean3(edge[at], edge[at + 1], edge[at + 2]);
    let block: [[u8; 4]; 4] = match mode {
        ABOVE => {
            [[
                mean3(x, a, b),
                mean3(a, b, c),
                mean3(b, c, d),
                mean3(c, d, e),
            ]; 4]
        }
        LEFT => [
            mean3(x, i, j),
            mean3(i, j, k),
            mean3(j, k, l),
            mean3(k, l, l),
        ]
        .map(|of| [of; 4]),
        DOWN_RIGHT => [3, 2, 1, 0].map(|y| [0, 1, 2, 3].map(|x| down(y + x))),
        DOWN_LEFT => {
            let of = [a, b, c, d, e, f, g, h, h];
            [0, 1, 2, 3]
                .map(|y| [0, 1, 2, 3].map(|x| mean3(of[y + x], of[y + x + 1], of[y + x + 2])))
        }
        VERTICAL_RIGHT => {
            let first = [mean2(x, a), mean2(a, b), mean2(b, c), mean2(c, d)];
            let second = [
                mean3(i, x, a),
                mean3(x, a, b),
                mean3(a, b, c),
                mean3(b, c, d),
            ];
            [
                first,
                second,
                [mean3(j, i, x), first[0], first[1], first[2]],
                [mean3(k, j, i), second[0], second[1], second[2]],
            ]
        }
        VERTICAL_LEFT => [
            [mean2(a, b), mean2(b, c), mean2(c, d), mean2(d, e)],
            [
                mean3(a, b, c),
                mean3(b, c, d),
                mean3(c, d, e),
                mean3(d, e, f),
            ],
            [mean2(b, c), mean2(c, d), mean2(d, e), mean3(e, f, g)],
            [
                mean3(b, c, d),
                mean3(c, d, e),
                mean3(d, e, f),
                mean3(f, g, h),
            ],
        ],
        HORIZONTAL_UP => {
            let of = [
                mean2(i, j),
                mean3(i, j, k),
                mean2(j, k),
                mean3(j, k, l),
                mean2(k, l),
                mean3(k, l, l),
            ];
            [0, 1, 2, 3].map(|y| [0, 1, 2, 3].map(|x| of.get(2 * y + x).copied().unwrap_or(l)))
        }
        HORIZONTAL_DOWN => {
            let of = [
                [mean2(l, k), mean3(l, k, j)],
                [mean2(k, j), mean3(k, j, i)],
                [mean2(j, i), mean3(j, i, x)],
                [mean2(i, x), mean3(i, x, a)],
                [mean3(x, a, b), mean3(a, b, c)],
            ];
            [3, 2, 1, 0].map(|y| [of[y][0], of[y][1], of[y + 1][0], of[y + 1][1]])
        }
        _ => {
            let left = [i, j, k, l];
            let all = above[..4].iter().chain(&left);
            let sum: u32 = all.map(|of| u32::from(*of)).sum();
            [[((sum + 4) >> 3) as u8; 4]; 4]
        }
    };
    for (y, row) in block.iter().enumerate() {
        samples[from + y * SIDE..][..4].copy_from_slice(row);
    }
}
