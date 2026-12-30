//! §4.6.18.5 "HF generation": the bands that are not coded, made of the lower ones.

use super::bands::Tables;
use super::{AHEAD, COLUMNS, High, Low};
use crate::mdct::{Pair, times};

/// "bs_invf_mode" and what it was in the frame before: how much of a tone is left out.
const CHIRPS: [[f32; 4]; 4] = [
    [0.0, 0.6, 0.9, 0.98],
    [0.6, 0.75, 0.9, 0.98],
    [0.0, 0.75, 0.9, 0.98],
    [0.0, 0.75, 0.9, 0.98],
];

/// §4.6.18.5.4: that of each band of the noise, which goes over from the last one.
pub fn chirps(last: &mut Vec<f32>, modes: &mut Vec<u8>, next: &[u8]) {
    last.resize(next.len(), 0.0);
    modes.resize(next.len(), 0);
    for ((chirp, mode), next) in last.iter_mut().zip(&*modes).zip(next) {
        let new = CHIRPS[usize::from(*mode)][usize::from(*next)];
        let own = match new < *chirp {
            true => 0.75 * new + 0.25 * *chirp,
            false => 0.906_25 * new + 0.093_75 * *chirp,
        };
        *chirp = match own {
            ..0.015_625 => 0.0,
            own => own.min(0.996_093_75),
        };
    }
    modes.copy_from_slice(next);
}

/// Sum of the products of one band's samples, so many columns before, by those of others.
fn product(low: &Low, band: usize, [one, other]: [usize; 2]) -> Pair {
    let mut sum = [0.0f32; 2];
    for at in 2..COLUMNS + 8 {
        let [ar, ai] = low[at - one][band];
        let [br, bi] = low[at - other][band];
        sum[0] += ar * br + ai * bi;
        sum[1] += ai * br - ar * bi;
    }
    sum
}

/// §4.6.18.5.3 "Inverse filtering": by what the two columns before say each one.
fn predictors(low: &Low, band: usize) -> [Pair; 2] {
    let of = |one, other| product(low, band, [one, other]);
    let (p01, p02, p11, p12, p22) = (of(0, 1), of(0, 2), of(1, 1)[0], of(1, 2), of(2, 2)[0]);
    let size = |of: Pair| of[0] * of[0] + of[1] * of[1];
    let whole = p22 * p11 - size(p12) / (1.0 + 1e-6);
    let second = match whole {
        0.0 => [0.0; 2],
        _ => {
            let both = times(p01, p12);
            [
                (both[0] - p02[0] * p11) / whole,
                (both[1] - p02[1] * p11) / whole,
            ]
        }
    };
    let first = match p11 {
        0.0 => [0.0; 2],
        _ => {
            let own = times(second, [p12[0], -p12[1]]);
            [-(p01[0] + own[0]) / p11, -(p01[1] + own[1]) / p11]
        }
    };
    let is_tame = |of| size(of) < 16.0;
    match is_tame(first) && is_tame(second) {
        true => [first, second],
        false => [[0.0; 2]; 2],
    }
}

/// §4.6.18.5.5 "HF generator", of the columns of the frame's envelopes.
pub fn makes(
    low: &Low,
    tables: &Tables,
    chirps: &[f32],
    columns: std::ops::Range<usize>,
    to: &mut High,
) {
    for patch in &tables.patches {
        for at in 0..patch.count {
            let (source, band) = (patch.source + at, patch.from + at);
            let noise = tables.noises.partition_point(|of| *of <= band) - 1;
            let chirp = chirps[noise.min(chirps.len() - 1)];
            let [first, second] = match chirp {
                0.0 => [[0.0; 2]; 2],
                _ => predictors(low, source),
            };
            let first = first.map(|of| of * chirp);
            let second = second.map(|of| of * chirp * chirp);
            for column in columns.clone() {
                let own = low[column + AHEAD][source];
                let one = times(first, low[column + AHEAD - 1][source]);
                let two = times(second, low[column + AHEAD - 2][source]);
                to[column][band] = [own[0] + one[0] + two[0], own[1] + one[1] + two[1]];
            }
        }
    }
}
