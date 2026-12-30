//! §2.4.3.4.8 to §2.4.3.4.10: from the lines of a granule to eighteen samples of each of 32 bands.

use super::side::{Block, Granule};
use super::{BANDS, Header, LINES, Lines, STEPS};

/// Half as many as a band has.
const HALF: usize = STEPS / 2;

/// `overlap`: of each band what the granule before left for this one, and then what this one leaves.
pub fn to_bands(header: &Header, own: &Granule, lines: &mut Lines, overlap: &mut [f32; LINES / 2]) {
    let long = own.long_bands(header);
    let mut smooth = BANDS - 1;
    if own.block == Block::Short {
        smooth = long.saturating_sub(1);
        orders(&mut lines[long * STEPS..], &own.bands[own.long..]);
    }
    removes_alias(lines, smooth);
    let bands = lines.as_chunks_mut::<STEPS>().0.iter_mut();
    let bands = bands.zip(overlap.as_chunks_mut::<HALF>().0).enumerate();
    for (at, (band, overlap)) in bands {
        match own.block {
            _ if at < long => wide(band, overlap, &WINDOWS[0]),
            Block::Short => three(band, overlap),
            Block::Stops => wide(band, overlap, &WINDOWS[1]),
            Block::Long | Block::Starts => wide(band, overlap, &WINDOWS[0]),
        }
        if at % 2 == 1 {
            // §2.4.3.4.10.4 "Compensation for frequency inversion of polyphase filterbank".
            for of in band.iter_mut().skip(1).step_by(2) {
                *of = -*of;
            }
        }
    }
}

/// Lays the lines of short blocks, which come window by window in each band, by their frequency.
fn orders(lines: &mut [f32], bands: &[u8]) {
    let old = lines.to_vec();
    let mut at = 0;
    for size in bands.iter().step_by(3) {
        let size = usize::from(*size);
        for line in 0..size {
            for window in 0..3 {
                lines[at + 3 * line + window] = old[at + window * size + line];
            }
        }
        at += 3 * size;
    }
}

/// Table B.9 "Coefficients for aliasing reduction".
const ALIAS: [[f32; 2]; 8] = [
    [0.857_492_93, 0.514_495_76],
    [0.881_742, 0.471_731_97],
    [0.949_628_65, 0.313_377_45],
    [0.983_314_6, 0.181_913_2],
    [0.995_517_8, 0.094_574_19],
    [0.999_160_56, 0.040_965_58],
    [0.999_899_2, 0.014_198_56],
    [0.999_993_15, 0.003_699_97],
];

fn removes_alias(lines: &mut Lines, bands: usize) {
    for band in 1..=bands {
        for (at, [own, other]) in ALIAS.into_iter().enumerate() {
            let (up, down) = (band * STEPS + at, band * STEPS - 1 - at);
            let (above, below) = (lines[up], lines[down]);
            lines[up] = above * own - below * other;
            lines[down] = above * other + below * own;
        }
    }
}

/// How the second half of one block goes over into the first of the next: of long ones, and where one of long ones follows short ones.
const WINDOWS: [[f32; STEPS]; 2] = [
    [
        0.999_048_2,
        0.991_444_9,
        0.976_296,
        0.953_716_95,
        0.923_879_5,
        0.887_010_8,
        0.843_391_45,
        0.793_353_34,
        0.737_277_34,
        0.043_619_38,
        0.130_526_19,
        0.216_439_61,
        0.300_705_8,
        0.382_683_43,
        0.461_748_6,
        0.537_299_6,
        0.608_761_43,
        0.675_590_2,
    ],
    [
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        0.991_444_9,
        0.923_879_5,
        0.793_353_34,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.130_526_19,
        0.382_683_43,
        0.608_761_43,
    ],
];

/// A DCT of the third kind, of nine.
fn cosines(y: &mut [f32; HALF]) {
    let [s0, s1, s2, s3, s4, s5, s6, s7, s8] = *y;
    let half = s0 + s6 * 0.5;
    let whole = s0 - s6;
    let a = (s4 + s2) * 0.939_692_6;
    let b = (s8 + s2) * 0.766_044_4;
    let c = (s4 - s8) * 0.173_648_18;
    let d = s4 + s8 - s2;
    let e2 = whole - d * 0.5;
    let (e8, e0, e4) = (half - b + c, half - a + b, half + a - c);
    let third = s3 * 0.866_025_4;
    let f = (s5 + s1) * 0.984_807_75;
    let g = (s5 - s7) * 0.342_020_15;
    let h = (s1 + s7) * 0.642_787_6;
    let o1 = (s1 - s5 - s7) * 0.866_025_4;
    let (o5, o7, o3) = (f - third - h, g - third - f, g + third - h);
    *y = [
        e4 - o7,
        e2 + o1,
        e0 - o3,
        e8 + o5,
        d + whole,
        e8 - o5,
        e0 + o3,
        e2 - o1,
        e4 + o7,
    ];
}

/// §2.4.3.4.10.2 "IMDCT" of 18 lines, with what the block before left.
fn wide(band: &mut [f32; STEPS], overlap: &mut [f32; HALF], window: &[f32; STEPS]) {
    const TURNS: [f32; STEPS] = [
        0.737_277_34,
        0.793_353_34,
        0.843_391_45,
        0.887_010_8,
        0.923_879_5,
        0.953_716_95,
        0.976_296,
        0.991_444_9,
        0.999_048_2,
        0.675_590_2,
        0.608_761_43,
        0.537_299_6,
        0.461_748_6,
        0.382_683_43,
        0.300_705_8,
        0.216_439_61,
        0.130_526_19,
        0.043_619_38,
    ];
    let (mut co, mut si) = ([0.0; HALF], [0.0; HALF]);
    (co[0], si[0]) = (-band[0], band[17]);
    for i in 0..4 {
        si[8 - 2 * i] = band[4 * i + 1] - band[4 * i + 2];
        co[1 + 2 * i] = band[4 * i + 1] + band[4 * i + 2];
        si[7 - 2 * i] = band[4 * i + 4] - band[4 * i + 3];
        co[2 + 2 * i] = -(band[4 * i + 3] + band[4 * i + 4]);
    }
    cosines(&mut co);
    cosines(&mut si);
    for of in si.iter_mut().skip(1).step_by(2) {
        *of = -*of;
    }
    for i in 0..HALF {
        let before = overlap[i];
        let sum = co[i] * TURNS[9 + i] + si[i] * TURNS[i];
        overlap[i] = co[i] * TURNS[i] - si[i] * TURNS[9 + i];
        band[i] = before * window[i] - sum * window[9 + i];
        band[17 - i] = before * window[9 + i] + sum * window[i];
    }
}

/// The same of three short blocks, which lie behind six samples.
fn three(band: &mut [f32; STEPS], overlap: &mut [f32; HALF]) {
    let old = *band;
    band[..6].copy_from_slice(&overlap[..6]);
    let mut left = [overlap[6], overlap[7], overlap[8]];
    let window = |at: usize| std::array::from_fn(|line| old[at + 3 * line]);
    band[6..12].copy_from_slice(&short(window(0), &mut left));
    band[12..].copy_from_slice(&short(window(1), &mut left));
    overlap[..6].copy_from_slice(&short(window(2), &mut left));
    overlap[6..].copy_from_slice(&left);
}

fn short(x: [f32; 6], left: &mut [f32; 3]) -> [f32; 6] {
    const TURNS: [f32; 6] = [
        0.793_353_34,
        0.923_879_5,
        0.991_444_9,
        0.608_761_43,
        0.382_683_43,
        0.130_526_19,
    ];
    let cosines = |x0: f32, x1: f32, x2: f32| {
        let (m, a) = (x1 * 0.866_025_4, x0 - x2 * 0.5);
        [a + m, x0 + x2, a - m]
    };
    let co = cosines(-x[0], x[2] + x[1], x[4] + x[3]);
    let mut si = cosines(x[5], x[4] - x[3], x[2] - x[1]);
    si[1] = -si[1];
    let mut to = [0.0; 6];
    for i in 0..3 {
        let before = left[i];
        let sum = co[i] * TURNS[3 + i] + si[i] * TURNS[i];
        left[i] = co[i] * TURNS[i] - si[i] * TURNS[3 + i];
        to[i] = before * TURNS[2 - i] - sum * TURNS[5 - i];
        to[5 - i] = before * TURNS[5 - i] + sum * TURNS[2 - i];
    }
    to
}
