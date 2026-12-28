//! The colour a file states its samples are in, and its samples made sRGB: Chromium's skia::ColorProfile (skia/ext/
//! color_profile.cc) with the parts of Skia's SkColorSpace it reads, over skcms's arithmetic.
//!
//! Chrome tags a frame with the profile's colour space where it is one, and paint converts it to the canvas's. Where it is only
//! near one, the decoder first converts the samples to that one, 8 bits a channel, so there are two conversions. Both are made here,
//! so nothing of a file's profile leaves the process that read it. Paint's rounds a sample another way at times.
//!
//! Named residual. Not covered: a canvas that is not sRGB, and Chrome's tone mapping of a PQ or HLG image. Next diff builds: a frame
//! with its colour space beside it, as numbers a sandbox checked, converted where it is drawn. Absence shows as: a wide-gamut image
//! drawn into a display-p3 canvas reads back sRGB's colours.

mod convert;
mod curve;
mod icc;
mod matrix;

use crate::{Color, Samples};
pub use convert::Conversion;
use curve::{Curve, Kind, Transfer, transfer};
use icc::{Profile, Space};
use matrix::Matrix;

/// SkNamedGamut's.
const SRGB: Matrix = Matrix([
    [0.436_065_67, 0.385_147_1, 0.143_066_4],
    [0.222_488_4, 0.716_873_17, 0.060_607_91],
    [0.013_916_016, 0.097_076_416, 0.714_096_07],
]);
const DISPLAY_P3: Matrix = Matrix([
    [0.515102, 0.291965, 0.157153],
    [0.241182, 0.692236, 0.0665819],
    [-0.00104941, 0.0418818, 0.784378],
]);
const REC2020: Matrix = Matrix([
    [0.673459, 0.165661, 0.125100],
    [0.279033, 0.675338, 0.0456288],
    [-0.00193139, 0.0299794, 0.797162],
]);

/// H.273's code point for what the profile's own tags state.
const UNSPECIFIED: u8 = 2;

/// SkNamedPrimaries::GetCicp: ITU-T H.273's table 2, with the gamut Skia has a name for in place of its numbers.
fn gamut(code: u8) -> Option<Matrix> {
    let d65 = |p: [f32; 6]| [p[0], p[1], p[2], p[3], p[4], p[5], 0.3127, 0.3290];
    Matrix::of_primaries(match code {
        1 => return Some(SRGB),
        9 => return Some(REC2020),
        12 => return Some(DISPLAY_P3),
        4 => [0.67, 0.33, 0.21, 0.71, 0.14, 0.08, 0.31, 0.316],
        5 => d65([0.64, 0.33, 0.29, 0.60, 0.15, 0.06]),
        6 | 7 => d65([0.630, 0.340, 0.310, 0.595, 0.155, 0.070]),
        8 => [0.681, 0.319, 0.243, 0.692, 0.145, 0.049, 0.310, 0.316],
        10 => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0 / 3.0, 1.0 / 3.0],
        11 => [0.680, 0.320, 0.265, 0.690, 0.150, 0.060, 0.314, 0.351],
        22 => d65([0.630, 0.340, 0.295, 0.605, 0.155, 0.077]),
        _ => return None,
    })
}

/// SkNamedTransferFn::GetCicp: H.273's table 3, as Skia approximates it.
fn named_curve(code: u8) -> Option<Transfer> {
    Some(match code {
        1 | 6 | 11 | 14 | 15 => Transfer::gamma(2.4),
        4 => Transfer::gamma(2.2),
        5 => Transfer::gamma(2.8),
        7 => transfer(
            2.222_222_3,
            0.899_626_7,
            0.100_373_32,
            0.25,
            0.091_286_34,
            0.0,
            0.0,
        ),
        8 => Transfer::gamma(1.0),
        13 => Transfer::SRGB,
        16 => transfer(-5.0, 203.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        17 => transfer(2.6, 1.034_080_5, 0.0, 0.0, 0.0, 0.0, 0.0),
        18 => transfer(-6.0, 203.0, 1000.0, 1.2, 0.0, 0.0, 0.0),
        _ => return None,
    })
}

/// An SkColorSpace.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ColorSpace {
    srgb: bool,
    curve: Transfer,
    to_xyz: Matrix,
}

const SRGB_SPACE: ColorSpace = ColorSpace {
    srgb: true,
    curve: Transfer::SRGB,
    to_xyz: SRGB,
};

impl ColorSpace {
    /// SkColorSpace::MakeRGB, which takes a curve near a named one for that.
    fn new(curve: Transfer, to_xyz: Matrix) -> Option<ColorSpace> {
        if curve.kind() == Kind::Invalid {
            return None;
        }
        let near = |a: f32, b: f32| (a - b).abs() < 0.001;
        let (t, s) = (curve, Transfer::SRGB);
        let pairs = [
            (s.a, t.a),
            (s.b, t.b),
            (s.c, t.c),
            (s.d, t.d),
            (s.e, t.e),
            (s.f, t.f),
            (s.g, t.g),
        ];
        let is_srgb = pairs.iter().all(|(a, b)| near(*a, *b));
        let power = |g: f32| {
            near(1.0, t.a) && near(0.0, t.b) && near(0.0, t.e) && near(g, t.g) && t.d <= 0.0
        };
        let linear = power(1.0) || (near(1.0, t.c) && near(0.0, t.f) && t.d >= 1.0);
        let mut both = to_xyz.0.iter().flatten().zip(SRGB.0.iter().flatten());
        Some(ColorSpace {
            srgb: is_srgb && both.all(|(a, b)| (a - b).abs() < 0.01),
            curve: if is_srgb {
                Transfer::SRGB
            } else if power(2.2) {
                Transfer::gamma(2.2)
            } else if linear {
                Transfer::gamma(1.0)
            } else {
                curve
            },
            to_xyz,
        })
    }

    /// SkColorSpace::MakeCICP.
    fn named(primaries: u8, curve: u8) -> Option<ColorSpace> {
        ColorSpace::new(named_curve(curve)?, gamut(primaries)?)
    }

    /// SkColorSpace::Make over a profile: its code points, then its matrix and the one curve its channels share.
    fn of(p: &Profile) -> Option<ColorSpace> {
        let cicp = p.cicp.filter(is_rgb);
        if cicp.is_some_and(|c| c[0] == 1 && c[1] == 11) || is_srgb(p) {
            return Some(SRGB_SPACE);
        }
        let own = || p.to_xyz.filter(|m| m.inverse().is_some());
        let to_xyz = match cicp {
            Some(c) => match gamut(c[0]) {
                Some(m) => m,
                None if c[0] == UNSPECIFIED => own()?,
                None => return None,
            },
            None => own()?,
        };
        let shared = || match p.curves.as_ref()? {
            [Curve::Stated(r), Curve::Stated(g), Curve::Stated(b)] if r == g && r == b => Some(*r),
            all => all
                .iter()
                .all(|c| c.is_undone_by(&Transfer::SRGB_INVERSE))
                .then_some(Transfer::SRGB),
        };
        let curve = match cicp {
            Some(c) => match named_curve(c[1]) {
                Some(t) => t,
                None if c[1] == UNSPECIFIED => shared()?,
                None => return None,
            },
            None => shared()?,
        };
        ColorSpace::new(curve, to_xyz)
    }

    /// SkColorSpace::toProfile.
    fn profile(&self) -> Profile {
        let code = match self.curve.kind() {
            Kind::Pq | Kind::Pqish => Some(16),
            Kind::Hlg | Kind::Hlgish => Some(18),
            _ => None,
        };
        Profile {
            space: Space::Rgb,
            lab: false,
            curves: Some(alike(self.curve)),
            to_xyz: Some(self.to_xyz),
            lut: None,
            cicp: code.map(|t| [UNSPECIFIED, t, 0, 1]),
        }
    }
}

fn alike(t: Transfer) -> [Curve; 3] {
    [Curve::Stated(t), Curve::Stated(t), Curve::Stated(t)]
}

/// Whether code points are of red, green and blue over the full range, the only ones an RGB file may state.
fn is_rgb(cicp: &[u8; 4]) -> bool {
    cicp[2] == 0 && cicp[3] == 1
}

/// skcms_ApproximatelyEqualProfiles against sRGB's: whether the samples it tries go to the same XYZ, one level apart at most.
fn is_srgb(p: &Profile) -> bool {
    if p.space == Space::Cmyk {
        return false;
    }
    let mut xyz = SRGB_SPACE.profile();
    xyz.curves = Some(alike(Transfer::gamma(1.0)));
    xyz.to_xyz = Some(Matrix([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]));
    let tried = |p: &Profile| {
        let pixels = TRIED.as_chunks::<3>().0;
        let mut rgba: Vec<u8> = pixels
            .iter()
            .flat_map(|[r, g, b]| [*r, *g, *b, 255])
            .collect();
        Conversion::new(p, &xyz)?.convert(&mut rgba);
        Some(rgba)
    };
    match (tried(p), tried(&SRGB_SPACE.profile())) {
        (Some(a), Some(b)) => a.iter().zip(&b).all(|(a, b)| a.abs_diff(*b) <= 1),
        _ => false,
    }
}

/// skcms_252_random_bytes.
#[rustfmt::skip]
const TRIED: [u8; 252] = [
    8, 179, 128, 204, 253, 38, 134, 184, 68, 102, 32, 138, 99, 39, 169, 215, 119, 26, 3, 223, 95,
    239, 52, 132, 114, 74, 81, 234, 97, 116, 244, 205, 30, 154, 173, 12, 51, 159, 122, 153, 61, 226,
    236, 178, 229, 55, 181, 220, 191, 194, 160, 126, 168, 82, 131, 18, 180, 245, 163, 22, 246, 69, 235,
    252, 57, 108, 14, 6, 152, 240, 255, 171, 242, 20, 227, 177, 238, 96, 85, 16, 211, 70, 200, 149,
    155, 146, 127, 145, 100, 151, 109, 19, 165, 208, 195, 164, 137, 254, 182, 248, 64, 201, 45, 209, 5,
    147, 207, 210, 113, 162, 83, 225, 9, 31, 15, 231, 115, 37, 58, 53, 24, 49, 197, 56, 120, 172,
    48, 21, 214, 129, 111, 11, 50, 187, 196, 34, 60, 103, 71, 144, 47, 203, 77, 80, 232, 140, 222,
    250, 206, 166, 247, 139, 249, 221, 72, 106, 27, 199, 117, 54, 219, 135, 118, 40, 79, 41, 251, 46,
    93, 212, 92, 233, 148, 28, 121, 63, 123, 158, 105, 59, 29, 42, 143, 23, 0, 107, 176, 87, 104,
    183, 156, 193, 189, 90, 188, 65, 190, 17, 198, 7, 186, 161, 1, 124, 78, 125, 170, 133, 174, 218,
    67, 157, 75, 101, 89, 217, 62, 33, 141, 228, 25, 35, 91, 230, 4, 2, 13, 73, 86, 167, 237,
    84, 243, 44, 185, 66, 130, 110, 150, 142, 216, 88, 112, 36, 224, 136, 202, 76, 94, 98, 175, 213,
];

/// The profile Skia's codecs make of what `color` states, as SkPngRustCodec's CreateColorProfile orders it.
fn profile(color: &Color) -> Option<Profile> {
    if let Some(c) = color.cicp.filter(is_rgb)
        && let Some(space) = ColorSpace::named(c[0], c[1])
    {
        return Some(space.profile());
    }
    if let Some(p) = color.icc.as_deref().and_then(icc::parse) {
        return Some(p);
    }
    if color.srgb {
        return None;
    }
    let gamma = 0.00001 * color.gamma? as f32;
    let to_xyz = match color.chromaticities {
        Some(c) => {
            let [wx, wy, rx, ry, gx, gy, bx, by] = c.map(|v| 0.00001 * v as f32);
            Matrix::of_primaries([rx, ry, gx, gy, bx, by, wx, wy])?
        }
        None => {
            // Within a twentieth of 1/2.2 it is sRGB's.
            let off = gamma * 2.2;
            if 0.95 < off && off < 1.05 {
                return None;
            }
            SRGB
        }
    };
    let mut p = SRGB_SPACE.profile();
    p.curves = Some(alike(Transfer::gamma(1.0 / gamma)));
    p.to_xyz = Some(to_xyz);
    Some(p)
}

/// What makes the samples of an image of `color`, a grey one or not, sRGB's: each conversion of the last one's 8-bit samples.
pub fn to_srgb(color: &Color, grey: bool) -> Vec<Conversion> {
    // SkPngCodecBase's isCompatibleColorProfileAndType.
    let fits = |p: &Profile| p.space != Space::Cmyk && (p.space != Space::Grey || grey);
    profile(color)
        .filter(fits)
        .map(|p| conversions(&p))
        .unwrap_or_default()
}

/// The same for a JPEG's or WebP's.
pub fn of_icc(icc: &[u8], samples: Samples) -> Vec<Conversion> {
    icc::parse(icc)
        .filter(|p| fits(p, samples))
        .map(|p| conversions(&p))
        .unwrap_or_default()
}

fn fits(p: &Profile, samples: Samples) -> bool {
    match samples {
        Samples::Rgb => p.space == Space::Rgb,
        Samples::Grey => matches!(p.space, Space::Grey | Space::Rgb),
        Samples::Cmyk => p.space == Space::Cmyk,
    }
}

/// Whether bytes are a profile of the samples.
pub fn is_of(icc: &[u8], samples: Samples) -> bool {
    icc::parse(icc).is_some_and(|p| fits(&p, samples))
}

/// The conversions from `p` to sRGB. One that skcms refuses to make is left out, as
/// TransformInPlace's release build leaves the samples as they are.
fn conversions(p: &Profile) -> Vec<Conversion> {
    // CICPGetSkColorSpace takes BT.709's camera curves for sRGB's.
    let named = p.cicp.filter(is_rgb).and_then(|c| {
        let curve = if matches!(c[1], 1 | 6 | 11) { 13 } else { c[1] };
        ColorSpace::named(c[0], curve)
    });
    let (space, exact) = if let Some(space) = named {
        (space, true)
    } else if let Some(space) = ColorSpace::of(p) {
        (space, p.lut.is_none())
    } else {
        // The profile's gamut under sRGB's curve, or sRGB where it has none.
        let mut near = p.clone();
        near.curves = Some(alike(Transfer::SRGB));
        let near = p.to_xyz.and_then(|_| ColorSpace::of(&near));
        (near.unwrap_or(SRGB_SPACE), false)
    };
    let mut made = Vec::new();
    if !exact {
        made.extend(Conversion::new(p, &space.profile()));
    }
    if !space.srgb {
        made.extend(Conversion::new(&space.profile(), &SRGB_SPACE.profile()));
    }
    made
}

#[cfg(test)]
mod tests {
    use crate::{End, Goal, decode};

    /// A picture of many pixels has the bytes that a few of its pixels have alone.
    #[test]
    fn many_as_few() {
        let steep = super::alike(super::Transfer::gamma(1.8));
        let mut from = super::SRGB_SPACE.profile();
        from.curves = Some(steep);
        for conversion in super::conversions(&from) {
            let mut many: Vec<u8> = (0..1u32 << 16)
                .flat_map(|i| (i * 40_503).to_le_bytes())
                .collect();
            let mut few = many.clone();
            conversion.convert(&mut many);
            let alone = &super::conversions(&from)[0];
            few.chunks_mut(256).for_each(|few| alone.convert(few));
            assert!(many == few);
        }
    }

    /// Each sample is Chrome's or one level off it: paint there rounds some of them another way.
    #[test]
    fn as_chrome() {
        let hex = |s: &str| -> Vec<u8> {
            (0..s.len() / 2)
                .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("a hex byte"))
                .collect()
        };
        let mut cases = 0;
        for case in include_str!("color/testdata/cases.txt")
            .lines()
            .filter(|l| !l.starts_with('#'))
        {
            let fields: Vec<&str> = case.split(' ').collect();
            let [name, file, chrome] = fields[..] else {
                panic!("{case}")
            };
            let (end, _, rgba, _) = decode(&hex(file), Goal::FirstFrame, usize::MAX);
            assert_eq!(end, End::Done, "{name}");
            let rgb: Vec<u8> = rgba
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|[r, g, b, _]| [*r, *g, *b])
                .collect();
            let chrome = hex(chrome);
            assert_eq!(rgb.len(), chrome.len(), "{name}");
            let most = rgb.iter().zip(&chrome).map(|(a, b)| a.abs_diff(*b)).max();
            assert!(most <= Some(1), "{name}: {most:?} levels off");
            cases += 1;
        }
        assert!(cases > 20, "only {cases} cases");
    }
}
