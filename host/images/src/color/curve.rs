//! A colour's transfer functions and tables, as skcms evaluates them: its own logarithm and power, so that a sample is converted to
//! the one Chrome converts it to.

/// The curves' numbers (skcms_TransferFunction): `(a*x + b)^g + e` from `d` on and `c*x + f` below it. A `g` of a small negative
/// whole number names another kind, which takes the other six as its own.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Transfer {
    pub g: f32,
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Srgbish,
    Pqish,
    Hlgish,
    HlgInvish,
    /// SMPTE ST 2084's and ARIB STD-B67's, named and not stated.
    Pq,
    Hlg,
    Invalid,
}

const PQISH: f32 = -2.0;
const HLGISH: f32 = -3.0;
const HLG_INVISH: f32 = -4.0;
const PQ: f32 = -5.0;
const HLG: f32 = -6.0;

pub const fn transfer(g: f32, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32) -> Transfer {
    Transfer {
        g,
        a,
        b,
        c,
        d,
        e,
        f,
    }
}

impl Transfer {
    pub const SRGB: Transfer = transfer(
        2.4,
        (1.0 / 1.055) as f32,
        (0.055 / 1.055) as f32,
        (1.0 / 12.92) as f32,
        0.04045,
        0.0,
        0.0,
    );
    /// skcms_sRGB_Inverse_TransferFunction.
    pub const SRGB_INVERSE: Transfer = transfer(
        0.416_666_66,
        1.137_283_3,
        -0.0,
        12.92,
        0.003_130_805,
        -0.054_969_788,
        -0.0,
    );

    pub const fn gamma(g: f32) -> Transfer {
        transfer(g, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0)
    }

    pub fn kind(&self) -> Kind {
        let rest_is = |n: usize| {
            [self.b, self.c, self.d, self.e, self.f][n..]
                .iter()
                .all(|v| *v == 0.0)
        };
        match self.g {
            PQISH => Kind::Pqish,
            HLGISH => Kind::Hlgish,
            HLG_INVISH => Kind::HlgInvish,
            PQ if rest_is(0) => Kind::Pq,
            HLG if rest_is(2) => Kind::Hlg,
            _ if (self.a + self.b + self.c + self.d + self.e + self.f + self.g).is_finite()
                && self.a >= 0.0
                && self.c >= 0.0
                && self.d >= 0.0
                && self.g >= 0.0
                && self.a * self.d + self.b >= 0.0 =>
            {
                Kind::Srgbish
            }
            _ => Kind::Invalid,
        }
    }

    pub fn is_gamma(&self) -> bool {
        self.g > 0.0 && *self == Transfer::gamma(self.g)
    }

    /// PQ as a light of the paper white's multiples: ST 2084's 10000 nits over ITU-R BT.2408's 203.
    pub fn pq_reference() -> Transfer {
        let f = 8192.0 / 1305.0;
        let white = powf(10000.0 / 203.0, 1.0 / f);
        transfer(
            PQISH,
            white * (-107.0 / 128.0),
            white * 1.0,
            32.0 / 2523.0,
            2413.0 / 128.0,
            -2392.0 / 128.0,
            f,
        )
    }

    /// HLG to its scene light, 0 to 1.
    pub fn hlg_scene() -> Transfer {
        transfer(
            HLGISH,
            2.0,
            2.0,
            1.0 / 0.178_832_77,
            0.284_668_92,
            0.559_910_7,
            1.0 / 12.0 - 1.0,
        )
    }

    pub fn eval(&self, x: f32) -> f32 {
        let sign = if x < 0.0 { -1.0 } else { 1.0 };
        let x = x * sign;
        let Transfer {
            g,
            a,
            b,
            c,
            d,
            e,
            f,
        } = *self;
        match self.kind() {
            Kind::Srgbish if x < d => sign * (c * x + f),
            Kind::Srgbish => sign * (powf(a * x + b, g) + e),
            Kind::Pqish => {
                let p = powf(x, c);
                sign * powf((a + b * p) / (d + e * p), f)
            }
            Kind::Hlgish => {
                let v = if x * a <= 1.0 {
                    powf(x * a, b)
                } else {
                    expf((x - e) * c) + d
                };
                (f + 1.0) * sign * v
            }
            Kind::HlgInvish => {
                let x = x / (f + 1.0);
                sign * if x <= 1.0 {
                    a * powf(x, b)
                } else {
                    c * logf(x - d) + e
                }
            }
            Kind::Pq => {
                let p = powf(x, 32.0 / 2523.0);
                powf(
                    (p - 107.0 / 128.0) / (2413.0 / 128.0 - 2392.0 / 128.0 * p),
                    8192.0 / 1305.0,
                )
            }
            Kind::Hlg if x <= 0.5 => sign * (x * x / 3.0),
            Kind::Hlg => sign * ((expf((x - 0.559_910_7) / 0.178_832_77) + 0.284_668_92) / 12.0),
            Kind::Invalid => 0.0,
        }
    }

    /// skcms_TransferFunction_invert.
    pub fn inverse(&self) -> Option<Transfer> {
        let Transfer {
            g,
            a,
            b,
            c,
            d,
            e,
            f,
        } = *self;
        match self.kind() {
            Kind::Invalid | Kind::Pq | Kind::Hlg => return None,
            Kind::Pqish => return Some(transfer(PQISH, -a, d, 1.0 / f, b, -e, 1.0 / c)),
            Kind::Hlgish => return Some(transfer(HLG_INVISH, 1.0 / a, 1.0 / b, 1.0 / c, d, e, f)),
            Kind::HlgInvish => return Some(transfer(HLGISH, 1.0 / a, 1.0 / b, 1.0 / c, d, e, f)),
            Kind::Srgbish => (),
        }
        let below = c * d + f;
        let above = powf(a * d + b, g) + e;
        if (below - above).abs() > 1.0 / 512.0 {
            return None;
        }
        let mut inv = Transfer {
            d: below,
            ..Transfer::default()
        };
        if inv.d > 0.0 {
            inv.c = 1.0 / c;
            inv.f = -f / c;
        }
        let k = powf(a, -g);
        inv.g = 1.0 / g;
        inv.a = k;
        inv.b = -k * e;
        inv.e = -b / a;
        if inv.a < 0.0 {
            return None;
        }
        if inv.a * inv.d + inv.b < 0.0 {
            inv.b = -inv.a * inv.d;
        }
        if inv.kind() != Kind::Srgbish {
            return None;
        }
        // 1 goes to 1 and back exactly.
        let one = self.eval(1.0);
        if !one.is_finite() {
            return None;
        }
        let sign = if one < 0.0 { -1.0 } else { 1.0 };
        let one = one * sign;
        if one < inv.d {
            inv.f = 1.0 - sign * inv.c * one;
        } else {
            inv.e = 1.0 - sign * powf(inv.a * one + inv.b, inv.g);
        }
        (inv.kind() == Kind::Srgbish).then_some(inv)
    }
}

/// One channel's curve of a profile.
#[derive(Clone, Debug, PartialEq)]
pub enum Curve {
    Stated(Transfer),
    /// Two entries or more, evenly over 0 to 1.
    Table(Table),
}

/// Numbers of 0 to 1 as a profile holds them, each in one byte or two.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub bytes: Vec<u8>,
    pub wide: bool,
}

impl Table {
    pub fn len(&self) -> usize {
        self.bytes.len() / if self.wide { 2 } else { 1 }
    }

    pub fn at(&self, i: usize) -> f32 {
        if self.wide {
            f32::from(u16::from_be_bytes([
                self.bytes[2 * i],
                self.bytes[2 * i + 1],
            ])) * (1.0 / 65535.0)
        } else {
            f32::from(self.bytes[i]) * (1.0 / 255.0)
        }
    }

    /// The value at `x`, between the two entries around it.
    pub fn between(&self, x: f32) -> f32 {
        let at = x.clamp(0.0, 1.0) * (self.len() - 1) as f32;
        let (low, high) = around(at);
        self.at(low) + (self.at(high) - self.at(low)) * (at - low as f32)
    }
}

impl Curve {
    pub fn eval(&self, x: f32) -> f32 {
        match self {
            Curve::Stated(t) => t.eval(x),
            Curve::Table(t) => t.between(x),
        }
    }

    /// skcms_AreApproximateInverses, over the round trip of every entry, or of as many as a 16-bit sample can tell apart.
    pub fn is_undone_by(&self, inverse: &Transfer) -> bool {
        let n = match self {
            Curve::Table(t) => t.len().clamp(256, 1 << 16),
            Curve::Stated(_) => 256,
        };
        let step = 1.0 / (n - 1) as f32;
        let error = |i: usize| {
            let x = i as f32 * step;
            (x - inverse.eval(self.eval(x))).abs()
        };
        (0..n).map(error).fold(0.0, f32::max) < 1.0 / 512.0
    }
}

/// The whole numbers around `at`, which are one where it is whole.
pub fn around(at: f32) -> (usize, usize) {
    // A NaN is 0 here, as `clamp` keeps one and a cast takes it to 0.
    (
        at as usize,
        f32::from_bits((at + 1.0).to_bits() - 1) as usize,
    )
}

pub fn log2f(x: f32) -> f32 {
    let bits = x.to_bits() as i32;
    let e = bits as f32 * (1.0 / (1 << 23) as f32);
    let m = f32::from_bits((bits & 0x007f_ffff | 0x3f00_0000) as u32);
    e - 124.225_52 - 1.498_030_3 * m - 1.725_88 / (0.352_088_72 + m)
}

pub fn exp2f(x: f32) -> f32 {
    let fract = x - x.floor();
    let bits = (1 << 23) as f32
        * (x + 121.274_055 - 1.490_129_1 * fract + 27.728_024 / (4.842_525_5 - fract));
    f32::from_bits(bits.clamp(0.0, f32::INFINITY.to_bits() as f32) as i32 as u32)
}

pub fn powf(x: f32, y: f32) -> f32 {
    if x <= 0.0 {
        0.0
    } else if x == 1.0 {
        1.0
    } else {
        exp2f(log2f(x) * y)
    }
}

pub fn logf(x: f32) -> f32 {
    std::f32::consts::LN_2 * log2f(x)
}

pub fn expf(x: f32) -> f32 {
    exp2f(std::f32::consts::LOG2_E * x)
}
