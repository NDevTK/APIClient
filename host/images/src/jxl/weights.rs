//! "Dequantization matrices": what a step of each coefficient is, by the kind of its block.

use super::Fault;
use super::bits::Bits;
use super::dct::AREA;
use super::header::BLOCK;
use super::modular::{self, Channel, Tree};
use std::f32::consts::SQRT_2;
use std::sync::OnceLock;

const LEAST: f32 = 1e-8;

const BROKEN: Fault = Fault::Broken("the steps of coefficients");

pub const TABLES: usize = 17;

/// How many blocks of eight by eight have a table, down and across.
const SIZES: [[usize; 2]; TABLES] = [
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [2, 2],
    [4, 4],
    [1, 2],
    [1, 4],
    [2, 4],
    [1, 1],
    [1, 1],
    [8, 8],
    [4, 8],
    [16, 16],
    [8, 16],
    [32, 32],
    [16, 32],
];

/// For X, Y and B, weights by how far a frequency is from the lowest: the first, and what each next one is to the one before it.
type Bands = [Vec<f32>; 3];

/// "Encodings".
enum Encoding {
    Hornuss([[f32; 3]; 3]),
    Two([[f32; 6]; 3]),
    Four([[f32; 2]; 3], Bands),
    Half([[f32; 1]; 3], Bands),
    Corner([[f32; 9]; 3], Bands, Bands),
    Cosines(Bands),
    Raw(f32, Vec<i32>),
}

/// A table for each of X, Y and B, one behind the other.
pub type Table = Vec<f32>;

fn of<const N: usize>(all: [[f32; N]; 3]) -> Bands {
    all.map(|of| of.to_vec())
}

fn scaled(by: f32, first: [f32; 3], rest: &[[f32; 7]; 3]) -> Encoding {
    let band = |i: usize| [&[by * first[i]][..], &rest[i]].concat();
    Encoding::Cosines([0, 1, 2].map(band))
}

/// The table of an image that states none.
#[rustfmt::skip]
fn library(table: usize) -> Encoding {
    const LARGE: [[f32; 7]; 3] = [
        [-1.025, -0.78, -0.65012, -0.190_415_74, -0.208_193_95, -0.421_064, -0.327_338_46],
        [-0.304_195_82, -0.363_303_65, -0.356_603_8, -0.344_307_45, -0.336_995_93, -0.301_808_67, -0.273_216_84],
        [-1.2, -1.2, -0.8, -0.7, -0.7, -0.4, -0.5],
    ];
    const SQUARE: [f32; 3] = [26_629.074, 9_311.324, 4_992.248_5];
    const OTHER: [f32; 3] = [23_629.074, 8_611.324, 4_492.248_5];
    let four = || of([[2200.0, 0.0, 0.0, 0.0], [392.0, 0.0, 0.0, 0.0], [112.0, -0.25, -0.25, -0.5]]);
    let half = || of([
        [2_198.050_5, -0.962_696_25, -0.761_942_5, -0.655_114_05],
        [764.365_54, -0.926_302, -0.967_522_9, -0.278_452_9],
        [527.107_6, -1.459_438_6, -1.450_082_1, -1.584_372_3],
    ]);
    match table {
        0 => Encoding::Cosines(of([
            [3150.0, 0.0, -0.4, -0.4, -0.4, -2.0],
            [560.0, 0.0, -0.3, -0.3, -0.3, -0.3],
            [512.0, -2.0, -1.0, 0.0, -1.0, -2.0],
        ])),
        1 => Encoding::Hornuss([[280.0, 3160.0, 3160.0], [60.0, 864.0, 864.0], [18.0, 200.0, 200.0]]),
        2 => Encoding::Two([
            [3840.0, 2560.0, 1280.0, 640.0, 480.0, 300.0],
            [960.0, 640.0, 320.0, 180.0, 140.0, 120.0],
            [640.0, 320.0, 128.0, 64.0, 32.0, 16.0],
        ]),
        3 => Encoding::Four([[1.0; 2]; 3], four()),
        4 => Encoding::Cosines(of([
            [8_996.873, -1.300_077_7, -0.494_245_3, -0.439_093_77, -0.635_010_2, -0.901_772_6, -1.616_21],
            [3_191.483_6, -0.674_245_83, -0.807_458_1, -0.449_258_4, -0.358_654_4, -0.313_223_9, -0.376_150_25],
            [1_157.504_1, -2.053_142_3, -1.4, -0.506_871_3, -0.427_087_3, -1.485_683_4, -4.920_914],
        ])),
        5 => Encoding::Cosines(of([
            [15_718.408, -1.025, -0.98, -0.9012, -0.4, -0.488_193_95, -0.421_064, -0.27],
            [7_305.763_7, -0.804_195_8, -0.763_303_64, -0.556_603_8, -0.497_853_05, -0.436_995_92, -0.401_808_68, -0.273_216_84],
            [3_803.531_7, -3.060_733_6, -2.041_327, -2.023_565, -0.549_538_97, -0.4, -0.4, -0.3],
        ])),
        6 => Encoding::Cosines(of([
            [7_240.773_4, -0.7, -0.7, -0.2, -0.2, -0.2, -0.5],
            [1_448.154_7, -0.5, -0.5, -0.5, -0.2, -0.2, -0.2],
            [506.854_13, -1.4, -0.2, -0.5, -0.5, -1.5, -3.6],
        ])),
        7 => Encoding::Cosines(of([
            [16_283.249, -1.781_284_6, -1.630_905_9, -1.038_217_9, -0.85, -0.7, -0.9, -1.236_063_8],
            [5_089.157_7, -0.320_049_4, -0.353_628_5, -0.3034, -0.61, -0.5, -0.5, -0.6],
            [3_397.776, -0.321_327_36, -0.345_076_2, -0.7034, -0.9, -1.0, -1.0, -1.175_460_6],
        ])),
        8 => Encoding::Cosines(of([
            [13_844.971, -0.971_138, -0.658, -0.42026, -0.22712, -0.2206, -0.226, -0.6],
            [4_798.964, -0.611_253_1, -0.837_707_9, -0.790_148_6, -0.269_272_74, -0.382_727_7, -0.229_242_22, -0.207_190_99],
            [1_807.236_9, -1.2, -1.2, -0.7, -0.7, -0.7, -0.4, -0.5],
        ])),
        9 => Encoding::Half([[1.0]; 3], half()),
        10 => Encoding::Corner([
            [3072.0, 3072.0, 256.0, 256.0, 256.0, 414.0, 0.0, 0.0, 0.0],
            [1024.0, 1024.0, 50.0, 50.0, 50.0, 58.0, 0.0, 0.0, 0.0],
            [384.0, 384.0, 12.0, 12.0, 12.0, 22.0, -0.25, -0.25, -0.25],
        ], half(), four()),
        11 => scaled(0.9, SQUARE, &LARGE),
        12 => scaled(0.65, OTHER, &LARGE),
        13 => scaled(1.8, SQUARE, &LARGE),
        14 => scaled(1.3, OTHER, &LARGE),
        15 => scaled(3.6, SQUARE, &LARGE),
        _ => scaled(2.6, OTHER, &LARGE),
    }
}

/// The table of a kind of block that states none.
pub fn usual(table: usize) -> &'static Table {
    static ALL: [OnceLock<Table>; TABLES] = [const { OnceLock::new() }; TABLES];
    ALL[table].get_or_init(|| {
        made(&library(table), table)
            .unwrap_or_else(|_| unreachable!("the usual steps are of a size"))
    })
}

/// All that a frame states, and none of one that states nothing. `stream`: that of the first of them which is a picture.
pub fn read(
    bits: &mut Bits,
    tree: Option<&Tree>,
    stream: usize,
) -> Result<[Option<Table>; TABLES], Fault> {
    let mut all = [const { None }; TABLES];
    if bits.flag()? {
        return Ok(all);
    }
    for (i, of) in all.iter_mut().enumerate() {
        *of = match next(bits, tree, stream + i, SIZES[i])? {
            None => None,
            Some(encoding) => Some(made(&encoding, i)?),
        };
    }
    Ok(all)
}

/// Weights that are of a size, the first `times` of them stated in so many times smaller numbers.
fn sized<const N: usize>(bits: &mut Bits, times: usize) -> Result<[[f32; N]; 3], Fault> {
    let mut all = [[0.0; N]; 3];
    for of in all.iter_mut().flatten().enumerate() {
        let (i, of) = of;
        *of = bits.float()?;
        if of.abs() < LEAST {
            return Err(BROKEN);
        }
        if i % N < times {
            *of *= 64.0;
        }
    }
    Ok(all)
}

fn bands(bits: &mut Bits) -> Result<Bands, Fault> {
    let count = bits.read(4)? as usize + 1;
    let mut all = Bands::default();
    for of in &mut all {
        for _ in 0..count {
            of.push(bits.float()?);
        }
        if of[0] < LEAST {
            return Err(BROKEN);
        }
        of[0] *= 64.0;
    }
    Ok(all)
}

fn next(
    bits: &mut Bits,
    tree: Option<&Tree>,
    stream: usize,
    [down, across]: [usize; 2],
) -> Result<Option<Encoding>, Fault> {
    let mode = bits.read(3)?;
    if (1..=5).contains(&mode) && down * across != 1 {
        return Err(BROKEN);
    }
    Ok(Some(match mode {
        0 => return Ok(None),
        1 => Encoding::Hornuss(sized(bits, 3)?),
        2 => Encoding::Two(sized(bits, 6)?),
        3 => Encoding::Four(sized(bits, 0)?, bands(bits)?),
        4 => Encoding::Half(sized(bits, 0)?, bands(bits)?),
        5 => {
            let mut own = [[0.0; 9]; 3];
            for of in &mut own {
                *of = bits.floats()?;
                of[..6].iter_mut().for_each(|of| *of *= 64.0);
            }
            Encoding::Corner(own, bands(bits)?, bands(bits)?)
        }
        6 => Encoding::Cosines(bands(bits)?),
        _ => {
            let least = bits.float()?;
            if least < LEAST {
                return Err(BROKEN);
            }
            // A table is as wide here as it is high in the picture.
            let channel = Channel::new(down * BLOCK, across * BLOCK, Some([0; 2]));
            let mut channels = vec![channel; 3];
            modular::whole(bits, tree, stream, &mut channels, 8)?;
            let all: Vec<i32> = channels.into_iter().flat_map(|of| of.data).collect();
            if all.iter().any(|of| *of <= 0) {
                return Err(BROKEN);
            }
            Encoding::Raw(least, all)
        }
    }))
}

fn made(of: &Encoding, table: usize) -> Result<Table, Fault> {
    let [down, across] = SIZES[table];
    let count = down * across * AREA;
    let mut all = vec![0.0f32; 3 * count];
    for (c, to) in all.chunks_mut(count).enumerate() {
        match of {
            Encoding::Hornuss(own) => {
                to.fill(own[c][0]);
                (to[1], to[8], to[9]) = (own[c][1], own[c][1], own[c][2]);
            }
            Encoding::Two(own) => {
                for (i, to) in to.iter_mut().enumerate() {
                    let (x, y) = (i % BLOCK, i / BLOCK);
                    // Of which size the pair is that the frequency is of, and whether it is of both its directions.
                    let size = x.max(y).checked_ilog2().unwrap_or(0) as usize;
                    let is_both = x.min(y) >> size == 1;
                    *to = if i == 0 {
                        1.0
                    } else {
                        own[c][2 * size + usize::from(is_both)]
                    };
                }
            }
            Encoding::Four(own, bands) => {
                let part = weights(4, 4, &bands[c])?;
                for (i, to) in to.iter_mut().enumerate() {
                    *to = part[i / 16 * 4 + i % 8 / 2];
                }
                to[1] /= own[c][0];
                to[8] /= own[c][0];
                to[9] /= own[c][1];
            }
            Encoding::Half(own, bands) => {
                let part = weights(4, 8, &bands[c])?;
                for (i, to) in to.iter_mut().enumerate() {
                    *to = part[i / 16 * 8 + i % 8];
                }
                to[8] /= own[c][0];
            }
            Encoding::Corner(own, half, four) => corner(
                to,
                &own[c],
                &weights(4, 8, &half[c])?,
                &weights(4, 4, &four[c])?,
            )?,
            Encoding::Cosines(bands) => {
                to.copy_from_slice(&weights(down * BLOCK, across * BLOCK, &bands[c])?)
            }
            Encoding::Raw(least, own) => {
                for (to, own) in to.iter_mut().zip(&own[c * count..]) {
                    *to = 1.0 / (least * *own as f32);
                }
            }
        }
    }
    for of in &mut all {
        if !(LEAST..=1.0 / LEAST).contains(of) {
            return Err(BROKEN);
        }
        *of = 1.0 / *of;
    }
    Ok(all)
}

/// "GetAFVWeights".
fn corner(to: &mut [f32], own: &[f32; 9], half: &[f32], four: &[f32]) -> Result<(), Fault> {
    /// How far each of the corner's own frequencies is from the lowest.
    const FAR: [f32; 16] = [
        0.0,
        0.0,
        0.851_777_9,
        5.377_784_3,
        0.0,
        0.0,
        4.734_748,
        5.449_245_5,
        1.659_827,
        4.0,
        7.275_749,
        10.423_227,
        2.662_932_3,
        7.630_658,
        8.962_389,
        12.971_662,
    ];
    let bands = steps(&own[5..])?;
    let most = FAR[15] - FAR[2] + 1e-6;
    for (i, to) in to.iter_mut().enumerate() {
        let (x, y) = (i % BLOCK, i / BLOCK);
        *to = match (x % 2, y % 2) {
            _ if i == 0 => 1.0,
            (_, 1) if i == 8 => own[0],
            (1, 0) if i == 1 => own[1],
            (_, 1) => half[y / 2 * 8 + x],
            (1, _) => four[y / 2 * 4 + x / 2],
            _ => match (x / 2, y / 2) {
                (0, 1) => own[2],
                (1, 0) => own[3],
                (1, 1) => own[4],
                (x, y) => {
                    let at = (FAR[y * 4 + x] - FAR[2]) * 3.0 / most;
                    let band = at as usize;
                    let (a, b) = (bands[band], bands[band + 1]);
                    a * power(b / a, at - band as f32)
                }
            },
        };
    }
    Ok(())
}

/// The weights of bands.
fn steps(of: &[f32]) -> Result<Vec<f32>, Fault> {
    let mut all: Vec<f32> = Vec::new();
    for by in of {
        let next = match all.last() {
            None => *by,
            Some(last) if *by > 0.0 => last * (1.0 + by),
            Some(last) => last * (1.0 / (1.0 - by)),
        };
        if next < LEAST {
            return Err(BROKEN);
        }
        all.push(next);
    }
    Ok(all)
}

/// The nearest there is to a power, which is the same on every system.
pub fn power(of: f32, by: f32) -> f32 {
    math::pow(of.into(), by.into()) as f32
}

/// "GetDCTQuantWeights".
fn weights(rows: usize, columns: usize, bands: &[f32]) -> Result<Vec<f32>, Fault> {
    let all = steps(bands)?;
    let scale = (all.len() - 1) as f32 / (SQRT_2 + 1e-6);
    let [right, down] = [columns, rows].map(|count| scale / (count - 1) as f32);
    let weight = |i: usize| {
        let (x, y) = ((i % columns) as f32 * right, (i / columns) as f32 * down);
        let at = (x * x + y * y).sqrt();
        let band = at.floor();
        let a = all[band as usize];
        // Of one band there is none behind it.
        let b = all.get(band as usize + 1).copied().unwrap_or(a);
        power(b / a, at - band) * a
    };
    Ok((0..rows * columns).map(weight).collect())
}
