//! §10.1 the orders in which the coefficients of a transform are read, each with those before it that its context is made from, by §9.3.2.

use super::tables::*;

/// A coefficient: where it is in its block, the two that its context is made from, and its band.
#[derive(Clone, Copy)]
pub struct Step {
    pub at: u16,
    pub near: [u16; 2],
    pub band: u8,
}

/// Table 10.1 "coefband_4x4", and the begin of "coefband_8x8plus", which goes on with 5.
const BANDS: [[u8; 21]; 2] = [
    [
        0, 1, 1, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 5, 5, 5, 5, 5, 5, 5, 5,
    ],
    [
        0, 1, 1, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
    ],
];

/// The kinds of a transform, by §3: its rows and columns with DCT, with ADST the columns, the rows, or both.
pub const DCT_DCT: usize = 0;
pub const ADST_DCT: usize = 1;
pub const DCT_ADST: usize = 2;

const fn steps<const N: usize>(scan: &[u16; N], kind: usize) -> [Step; N] {
    let wide = N.isqrt() as u16;
    let bands = &BANDS[(N > 16) as usize];
    let mut all = [Step {
        at: 0,
        near: [0; 2],
        band: 0,
    }; N];
    let mut c = 1;
    while c < N {
        let at = scan[c];
        let (above, left) = (at.wrapping_sub(wide), at.wrapping_sub(1));
        let near = match (at >= wide, !at.is_multiple_of(wide)) {
            (true, true) if kind == DCT_ADST => [above; 2],
            (true, true) if kind == ADST_DCT => [left; 2],
            (true, true) => [above, left],
            (true, false) => [above; 2],
            (false, _) => [left; 2],
        };
        let band = if c < bands.len() { bands[c] } else { 5 };
        all[c] = Step { at, near, band };
        c += 1;
    }
    all
}

/// §6.4.25 Get scan syntax: by the size of the transform and its kind.
pub static SCANS: [[&[Step]; 4]; 4] = {
    static FOUR: [[Step; 16]; 3] = [
        steps(&DEFAULT_SCAN_4, DCT_DCT),
        steps(&ROW_SCAN_4, ADST_DCT),
        steps(&COL_SCAN_4, DCT_ADST),
    ];
    static EIGHT: [[Step; 64]; 3] = [
        steps(&DEFAULT_SCAN_8, DCT_DCT),
        steps(&ROW_SCAN_8, ADST_DCT),
        steps(&COL_SCAN_8, DCT_ADST),
    ];
    static SIXTEEN: [[Step; 256]; 3] = [
        steps(&DEFAULT_SCAN_16, DCT_DCT),
        steps(&ROW_SCAN_16, ADST_DCT),
        steps(&COL_SCAN_16, DCT_ADST),
    ];
    static LARGE: [Step; 1024] = steps(&DEFAULT_SCAN_32, DCT_DCT);
    [
        [&FOUR[0], &FOUR[1], &FOUR[2], &FOUR[0]],
        [&EIGHT[0], &EIGHT[1], &EIGHT[2], &EIGHT[0]],
        [&SIXTEEN[0], &SIXTEEN[1], &SIXTEEN[2], &SIXTEEN[0]],
        [&LARGE; 4],
    ]
};

/// §9.3.2 the function pareto: the probabilities of the other nodes of a token by that of its second, from 1 on.
pub static TAILS: [[u8; 8]; 255] = {
    let mut all = [[0; 8]; 255];
    let mut p = 1;
    while p < 256 {
        let x = (p - 1) / 2;
        let mut i = 0;
        while i < 8 {
            all[p - 1][i] = if p & 1 != 0 {
                PARETO[x][i]
            } else {
                ((PARETO[x][i] as u16 + PARETO[x + 1][i] as u16) >> 1) as u8
            };
            i += 1;
        }
        p += 1;
    }
    all
};
