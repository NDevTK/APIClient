//! "Colour transforms": the samples of a frame made those that its image states, and those made bytes.

use super::Fault;
use super::Fault::Broken;
use super::header::{Curve, Encoding, Image};
use super::plane::Plane;
use super::weights::power;

type Matrix = [[f64; 3]; 3];

fn times(a: &Matrix, b: &Matrix) -> Matrix {
    a.map(|row| std::array::from_fn(|x| (0..3).map(|i| row[i] * b[i][x]).sum()))
}

fn on(a: &Matrix, of: [f64; 3]) -> [f64; 3] {
    a.map(|row| row.iter().zip(of).map(|(a, b)| a * b).sum())
}

fn inverse(of: &Matrix) -> Option<Matrix> {
    let part = |y: usize, x: usize| {
        let at = |i: usize, j: usize| of[(y + i) % 3][(x + j) % 3];
        at(1, 1) * at(2, 2) - at(1, 2) * at(2, 1)
    };
    let all: f64 = (0..3).map(|x| of[0][x] * part(0, x)).sum();
    if all.abs() < 1e-12 || !all.is_finite() {
        return None;
    }
    Some(std::array::from_fn(|y| {
        std::array::from_fn(|x| part(x, y) / all)
    }))
}

const GAMUT: Fault = Broken("colours that span no space");

/// From light of the primaries to XYZ.
fn to_xyz(primaries: [[f32; 2]; 3], white: [f32; 2]) -> Result<Matrix, Fault> {
    let all = primaries.map(|of| of.map(f64::from));
    let columns = all.map(|[x, y]| [x, y, 1.0 - x - y]);
    let of: Matrix = std::array::from_fn(|y| std::array::from_fn(|x| columns[x][y]));
    let own = on(&inverse(&of).ok_or(GAMUT)?, point(white)?);
    Ok(of.map(|row| std::array::from_fn(|x| row[x] * own[x])))
}

/// XYZ of a white.
fn point(white: [f32; 2]) -> Result<[f64; 3], Fault> {
    let [x, y] = white.map(f64::from);
    if !(0.0..=1.0).contains(&x) || !(y > 0.0 && y <= 1.0) {
        return Err(GAMUT);
    }
    Ok([x / y, 1.0, (1.0 - x - y) / y])
}

/// Bradford's, from a white to D50's.
pub fn adapted(white: [f32; 2]) -> Result<Matrix, Fault> {
    const TO: Matrix = [
        [0.8951, 0.2664, -0.1614],
        [-0.7502, 1.7135, 0.0367],
        [0.0389, -0.0685, 1.0296],
    ];
    const BACK: Matrix = [
        [0.986_992_9, -0.147_054_3, 0.159_962_7],
        [0.432_305_3, 0.518_360_3, 0.049_291_2],
        [-0.008_528_7, 0.040_042_8, 0.968_486_7],
    ];
    let own = on(&TO, point(white)?);
    let d50 = on(&TO, [0.96422, 1.0, 0.82521]);
    if own.contains(&0.0) {
        return Err(GAMUT);
    }
    let scaled: Matrix = std::array::from_fn(|y| TO[y].map(|of| of * (d50[y] / own[y])));
    Ok(times(&BACK, &scaled))
}

/// From light of an encoding's primaries to XYZ for D50.
pub fn to_d50(of: &Encoding) -> Result<Matrix, Fault> {
    Ok(times(&adapted(of.white)?, &to_xyz(of.primaries, of.white)?))
}

/// From XYB to an encoding's samples.
pub struct Opsin {
    matrix: [f32; 9],
    roots: [f32; 3],
    biases: [f32; 3],
    scale: f32,
    curve: Curve,
}

impl Opsin {
    pub fn new(image: &Image) -> Result<Opsin, Fault> {
        const LIGHTS: [f64; 3] = [0.2126, 0.7152, 0.0722];
        // An image whose colours cannot be made is made sRGB.
        let to = match image.encoding.is_made() {
            true => image.encoding,
            false => Encoding::srgb(image.encoding.is_grey),
        };
        let own = &image.opsin.inverse;
        let mut matrix: Matrix =
            std::array::from_fn(|y| std::array::from_fn(|x| own[3 * y + x].into()));
        if image.encoding.is_grey && !image.encoding.has_profile {
            matrix = times(&[LIGHTS; 3], &matrix);
        } else if to.gamut != Some(1) {
            let srgb = to_d50(&Encoding::srgb(false))?;
            let back = inverse(&to_d50(&to)?).ok_or(GAMUT)?;
            matrix = times(&times(&back, &srgb), &matrix);
        }
        let scale = 255.0 / image.brightest;
        Ok(Opsin {
            matrix: std::array::from_fn(|i| matrix[i / 3][i % 3] as f32),
            roots: image.opsin.biases.map(|of| math::cbrt(of.into()) as f32),
            biases: image.opsin.biases.map(|of| of * scale),
            scale,
            curve: to.curve,
        })
    }

    pub fn convert(&self, planes: &mut [Plane]) {
        let [x, y, b] = planes.first_chunk_mut().expect("the colours");
        let m = &self.matrix;
        for ((x, y), b) in x.rows_mut().zip(y.rows_mut()).zip(b.rows_mut()) {
            for ((x, y), b) in x.iter_mut().zip(y).zip(b) {
                let own = [
                    *y + *x - self.roots[0],
                    *y - *x - self.roots[1],
                    *b - self.roots[2],
                ];
                let mut light = [0.0; 3];
                for i in 0..3 {
                    light[i] = own[i] * own[i] * (own[i] * self.scale) + self.biases[i];
                }
                let [l, m2, s] = light;
                let of = [0, 3, 6].map(|i| m[i] * l + (m[i + 1] * m2 + m[i + 2] * s));
                [*x, *y, *b] = of.map(|of| self.encoded(of));
            }
        }
    }

    fn encoded(&self, of: f32) -> f32 {
        let x = of.abs();
        let made = match self.curve {
            Curve::Linear => return of,
            Curve::Srgb if x < 0.003_130_8 => x * 12.92,
            Curve::Srgb => ratio(x.sqrt(), &SRGB),
            Curve::Camera if x < 0.018 => x * 4.5,
            Curve::Camera => ratio(x.sqrt(), &CAMERA),
            Curve::Dci => power(x, 1.0 / 2.6),
            Curve::Gamma(by) => power(x, by),
        };
        made.copysign(of)
    }
}

/// One polynomial by another, the lowest powers first.
type Ratio = [[f32; 5]; 2];

const SRGB: Ratio = [
    [
        -0.000_513_515_24,
        0.005_287_254_6,
        0.390_384_3,
        1.474_205_4,
        0.735_263,
    ],
    [
        0.010_045_196,
        0.303_667_54,
        1.340_817,
        0.925_848_2,
        0.024_248_678,
    ],
];
const CAMERA: Ratio = [
    [
        -0.096_253_1,
        -0.226_354_57,
        19.357_748,
        58.978_863,
        23.947_298,
    ],
    [1.0, 18.776_632, 55.292_45, 26.565_317, 0.326_904_98],
];
fn ratio(of: f32, by: &Ratio) -> f32 {
    let [above, below] = by.map(|all| all.iter().rev().fold(0.0, |sum, part| sum * of + part));
    above / below
}

/// "Inverse YCbCr transform".
pub fn from_luma(planes: &mut [Plane]) {
    let [cb, y, cr] = planes.first_chunk_mut().expect("the colours");
    for ((cb, y), cr) in cb.rows_mut().zip(y.rows_mut()).zip(cr.rows_mut()) {
        for ((cb, y), cr) in cb.iter_mut().zip(y).zip(cr) {
            let luma = *y + 128.0 / 255.0;
            let (blue, red) = (*cb, *cr);
            *cb = red * 1.402 + luma;
            *y = red * (-0.299 * 1.402 / 0.587) + (blue * (-0.114 * 1.772 / 0.587) + luma);
            *cr = blue * 1.772 + luma;
        }
    }
}

/// An ICC profile of an encoding, with what is read of one.
pub fn profile(of: &Encoding) -> Result<Vec<u8>, Fault> {
    let fixed = |of: f64| ((of * 65_536.0).round() as i32).to_be_bytes();
    let mut tags: Vec<([u8; 4], Vec<u8>)> = Vec::new();
    let mut tag = |name: &[u8; 4], kind: &[u8; 4], bytes: &[u8]| {
        let mut all = [&kind[..], &[0; 4], bytes].concat();
        all.resize(all.len().next_multiple_of(4), 0);
        tags.push((*name, all));
    };
    let number = match of.curve {
        Curve::Camera => Some(1),
        Curve::Linear => Some(8),
        Curve::Srgb => Some(13),
        Curve::Dci => Some(17),
        Curve::Gamma(_) => None,
    };
    let curve: &[f64] = match of.curve {
        Curve::Gamma(by) => &[f64::from(1.0 / by)],
        Curve::Srgb => &[2.4, 1.0 / 1.055, 0.055 / 1.055, 1.0 / 12.92, 0.04045],
        Curve::Camera => &[1.0 / 0.45, 1.0 / 1.099, 0.099 / 1.099, 1.0 / 4.5, 0.081],
        Curve::Linear => &[1.0, 1.0, 0.0, 1.0, 0.0],
        Curve::Dci => &[2.6, 1.0, 0.0, 1.0, 0.0],
    };
    let kind: u8 = if curve.len() == 1 { 0 } else { 3 };
    let mut bytes = vec![0, kind, 0, 0];
    bytes.extend(curve.iter().flat_map(|of| fixed(*of)));
    let curve: &[u8] = &bytes;
    if of.is_grey {
        let white = point(of.white)?;
        tag(b"wtpt", b"XYZ ", &white.map(fixed).concat());
        tag(b"kTRC", b"para", curve);
    } else {
        tag(
            b"wtpt",
            b"XYZ ",
            &[0.964_203, 1.0, 0.824_905].map(fixed).concat(),
        );
        if let (Some(gamut), Some(number)) = (of.gamut, number) {
            tag(b"cicp", b"cicp", &[gamut, number, 0, 1]);
        }
        let matrix = to_d50(of)?;
        for (x, name) in [b"rXYZ", b"gXYZ", b"bXYZ"].into_iter().enumerate() {
            tag(
                name,
                b"XYZ ",
                &matrix.map(|row| fixed(f64::from(row[x] as f32))).concat(),
            );
        }
        for name in [b"rTRC", b"gTRC", b"bTRC"] {
            tag(name, b"para", curve);
        }
    }
    let mut all = vec![0; 128];
    all[8] = 4;
    all[12..16].copy_from_slice(b"mntr");
    all[16..20].copy_from_slice(if of.is_grey { b"GRAY" } else { b"RGB " });
    all[20..24].copy_from_slice(b"XYZ ");
    all[36..40].copy_from_slice(b"acsp");
    all[68..80].copy_from_slice(&[0.964_203, 1.0, 0.824_905].map(fixed).concat());
    all.extend((tags.len() as u32).to_be_bytes());
    let mut at = all.len() + 12 * tags.len();
    for (name, bytes) in &tags {
        all.extend(name);
        all.extend((at as u32).to_be_bytes());
        all.extend((bytes.len() as u32).to_be_bytes());
        at += bytes.len();
    }
    all.extend(tags.into_iter().flat_map(|(_, bytes)| bytes));
    let len = all.len() as u32;
    all[..4].copy_from_slice(&len.to_be_bytes());
    Ok(all)
}
