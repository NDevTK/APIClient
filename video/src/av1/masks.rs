//! By how much each sample of a block is that of one prediction and not of another (AV1 §7.11.3.11 "Wedge mask process" to §7.11.3.15 "Distance weights process").

use std::sync::LazyLock;

use super::size::Size;

/// The most that a weight is.
pub const WHOLE: i32 = 64;

const SIDE: usize = 64;

/// The directions of a wedge's edge, by the numbers of §7.11.3.11.
const HORIZONTAL: usize = 0;
const VERTICAL: usize = 1;
const OBLIQUE_27: usize = 2;
const OBLIQUE_63: usize = 3;
const OBLIQUE_117: usize = 4;
const OBLIQUE_153: usize = 5;

/// Wedge_Codebook, of blocks that are tall, wide and square: a direction, and where in eighths of a block's sides its edge goes through.
#[rustfmt::skip]
const WEDGES: [[[usize; 3]; 16]; 3] = [
    [
        [OBLIQUE_27, 4, 4], [OBLIQUE_63, 4, 4], [OBLIQUE_117, 4, 4], [OBLIQUE_153, 4, 4], [HORIZONTAL, 4, 2], [HORIZONTAL, 4, 4],
        [HORIZONTAL, 4, 6], [VERTICAL, 4, 4], [OBLIQUE_27, 4, 2], [OBLIQUE_27, 4, 6], [OBLIQUE_153, 4, 2], [OBLIQUE_153, 4, 6],
        [OBLIQUE_63, 2, 4], [OBLIQUE_63, 6, 4], [OBLIQUE_117, 2, 4], [OBLIQUE_117, 6, 4],
    ],
    [
        [OBLIQUE_27, 4, 4], [OBLIQUE_63, 4, 4], [OBLIQUE_117, 4, 4], [OBLIQUE_153, 4, 4], [VERTICAL, 2, 4], [VERTICAL, 4, 4],
        [VERTICAL, 6, 4], [HORIZONTAL, 4, 4], [OBLIQUE_27, 4, 2], [OBLIQUE_27, 4, 6], [OBLIQUE_153, 4, 2], [OBLIQUE_153, 4, 6],
        [OBLIQUE_63, 2, 4], [OBLIQUE_63, 6, 4], [OBLIQUE_117, 2, 4], [OBLIQUE_117, 6, 4],
    ],
    [
        [OBLIQUE_27, 4, 4], [OBLIQUE_63, 4, 4], [OBLIQUE_117, 4, 4], [OBLIQUE_153, 4, 4], [HORIZONTAL, 4, 2], [HORIZONTAL, 4, 6],
        [VERTICAL, 2, 4], [VERTICAL, 6, 4], [OBLIQUE_27, 4, 2], [OBLIQUE_27, 4, 6], [OBLIQUE_153, 4, 2], [OBLIQUE_153, 4, 6],
        [OBLIQUE_63, 2, 4], [OBLIQUE_63, 6, 4], [OBLIQUE_117, 2, 4], [OBLIQUE_117, 6, 4],
    ],
];

type Master = [[[u8; SIDE]; SIDE]; 6];

/// MasterMask, by a direction, a row and a column.
fn master() -> Box<Master> {
    let mut all: Box<Master> = Box::new([[[0; SIDE]; SIDE]; 6]);
    for i in 0..SIDE {
        for j in 0..SIDE {
            let shift = (SIDE / 4) as isize - i.div_ceil(2) as isize;
            let from = if i % 2 == 0 { &EVEN } else { &ODD };
            let at = (j as isize - shift).clamp(0, SIDE as isize - 1);
            let oblique = from[at as usize];
            all[OBLIQUE_63][i][j] = oblique;
            all[OBLIQUE_27][j][i] = oblique;
            all[OBLIQUE_117][i][SIDE - 1 - j] = WHOLE as u8 - oblique;
            all[OBLIQUE_153][SIDE - 1 - j][i] = WHOLE as u8 - oblique;
            all[VERTICAL][i][j] = UPRIGHT[j];
            all[HORIZONTAL][j][i] = UPRIGHT[j];
        }
    }
    all
}

/// WedgeMasks of each size that has any, each 16 that are not turned and 16 that are, row by row.
static MASKS: LazyLock<Vec<Vec<u8>>> = LazyLock::new(|| {
    let master = master();
    let of_size = |log: [u8; 2]| {
        let [w, h] = Size::new(log[0], log[1]).samples();
        let shape = match h.cmp(&w) {
            std::cmp::Ordering::Greater => 0,
            std::cmp::Ordering::Less => 1,
            std::cmp::Ordering::Equal => 2,
        };
        let one = |[direction, x, y]: [usize; 3], is_turned: bool| {
            let (left, top) = (SIDE / 2 - ((x * w) >> 3), SIDE / 2 - ((y * h) >> 3));
            let at = |i: usize, j: usize| u32::from(master[direction][top + i][left + j]);
            let sum: u32 =
                (0..w).map(|j| at(0, j)).sum::<u32>() + (1..h).map(|i| at(i, 0)).sum::<u32>();
            let count = (w + h - 1) as u32;
            let is_flipped = (sum + count / 2) / count < 32;
            let is_rest = is_flipped != is_turned;
            let all = (0..h).flat_map(move |i| (0..w).map(move |j| (i, j)));
            all.map(|(i, j)| match is_rest {
                true => WHOLE as u8 - at(i, j) as u8,
                false => at(i, j) as u8,
            })
            .collect::<Vec<_>>()
        };
        let turns = [false, true].into_iter();
        let all = turns.flat_map(|is_turned| WEDGES[shape].map(|of| one(of, is_turned)));
        all.flatten().collect()
    };
    SIZES.map(of_size).into()
});

/// Those that Wedge_Bits is not 0 of.
const SIZES: [[u8; 2]; 9] = [
    [1, 1],
    [1, 2],
    [2, 1],
    [2, 2],
    [2, 3],
    [3, 2],
    [3, 3],
    [1, 3],
    [3, 1],
];

/// The mask of a wedge for a block of luma, row by row: by how much each sample is the first prediction's.
pub fn wedge(size: Size, which: u8, is_turned: bool) -> &'static [u8] {
    let number = SIZES.iter().position(|of| *of == [size.w, size.h]);
    let all = &MASKS[number.expect("a block of this size has wedges")];
    let count = all.len() / 32;
    &all[(usize::from(is_turned) * 16 + usize::from(which)) * count..][..count]
}

/// §7.11.3.13 "Intra mode variant mask process", a sample's weight of a part of `sides`.
pub fn beside_intra(mode: u8, sides: [usize; 2], [x, y]: [usize; 2]) -> u8 {
    let scale = 128 / sides[0].max(sides[1]);
    match mode {
        1 => INTRA[y * scale],
        2 => INTRA[x * scale],
        3 => INTRA[x.min(y) * scale],
        _ => 32,
    }
}

/// §7.11.3.15: FwdWeight, by how far the two frames are from this one. BckWeight is 16 less that.
pub fn by_distance(apart: [i32; 2]) -> i32 {
    const WEIGHTS: [[i32; 2]; 3] = [[2, 3], [2, 5], [2, 7]];
    const SHARES: [[i32; 2]; 4] = [[9, 7], [11, 5], [12, 4], [13, 3]];
    let [d1, d0] = apart.map(|of| of.min(31));
    let order = usize::from(d0 <= d1);
    let mut which = 3;
    if d0 != 0 && d1 != 0 {
        let is_it = |[one, other]: [i32; 2]| match order {
            1 => d0 * other > d1 * one,
            _ => d0 * one < d1 * other,
        };
        which = WEIGHTS.into_iter().position(is_it).unwrap_or(3);
    }
    SHARES[which][order]
}

/// Ii_Weights_1d, Wedge_Master_Oblique_Odd, Wedge_Master_Oblique_Even and Wedge_Master_Vertical.
#[rustfmt::skip]
const INTRA: [u8; 128] = [
    60, 58, 56, 54, 52, 50, 48, 47, 45, 44, 42, 41, 39, 38, 37, 35, 34, 33, 32, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22,
    22, 21, 20, 19, 19, 18, 18, 17, 16, 16, 15, 15, 14, 14, 13, 13, 12, 12, 12, 11, 11, 10, 10, 10, 9, 9, 9, 8, 8, 8,
    8, 7, 7, 7, 7, 6, 6, 6, 6, 6, 5, 5, 5, 5, 5, 4, 4, 4, 4, 4, 4, 4, 4, 3, 3, 3, 3, 3, 3, 3, 3, 3, 2, 2, 2, 2, 2, 2,
    2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
];
#[rustfmt::skip]
const ODD: [u8; 64] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 6, 18, 37, 53, 60, 63,
    64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64,
];
#[rustfmt::skip]
const EVEN: [u8; 64] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 4, 11, 27, 46, 58, 62, 63,
    64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64,
];
#[rustfmt::skip]
const UPRIGHT: [u8; 64] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 7, 21, 43, 57, 62, 64,
    64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64,
];
