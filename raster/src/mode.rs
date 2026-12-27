//! compositing-1 §9.1 The Porter Duff Compositing Operators, §10.1 Separable blend modes and §10.2 Non-separable blend modes, with the numbers
//! that Skia has for them in `SkRasterPipeline_opts.h`: of eight bits where all it does is there with those, and else of single floats.

use crate::lanes::alone as fused;
use crate::tile::{Pixel, product};

/// How a colour is laid on what is below it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Mode {
    #[default]
    SrcOver,
    Clear,
    Src,
    Dst,
    DstOver,
    SrcIn,
    DstIn,
    SrcOut,
    DstOut,
    SrcAtop,
    DstAtop,
    Xor,
    Plus,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

/// Skia's div255, of what is no single product: a number of 255 times 255 parts, by a cut.
fn cut(v: u32) -> u32 {
    v.div_ceil(256)
}

/// A colour multiplied by its alpha, from 0 to 1.
pub type Laid = [f32; 4];

impl Mode {
    /// By the names of `globalCompositeOperation` and `mix-blend-mode`.
    pub fn named(name: &str) -> Option<Mode> {
        Some(match name {
            "source-over" | "normal" => Mode::SrcOver,
            "clear" => Mode::Clear,
            "copy" => Mode::Src,
            "destination-over" => Mode::DstOver,
            "source-in" => Mode::SrcIn,
            "destination-in" => Mode::DstIn,
            "source-out" => Mode::SrcOut,
            "destination-out" => Mode::DstOut,
            "source-atop" => Mode::SrcAtop,
            "destination-atop" => Mode::DstAtop,
            "xor" => Mode::Xor,
            "lighter" | "plus-lighter" => Mode::Plus,
            "multiply" => Mode::Multiply,
            "screen" => Mode::Screen,
            "overlay" => Mode::Overlay,
            "darken" => Mode::Darken,
            "lighten" => Mode::Lighten,
            "color-dodge" => Mode::ColorDodge,
            "color-burn" => Mode::ColorBurn,
            "hard-light" => Mode::HardLight,
            "soft-light" => Mode::SoftLight,
            "difference" => Mode::Difference,
            "exclusion" => Mode::Exclusion,
            "hue" => Mode::Hue,
            "saturation" => Mode::Saturation,
            "color" => Mode::Color,
            "luminosity" => Mode::Luminosity,
            _ => return None,
        })
    }

    /// Whether nothing of a colour changes what is below: then what a shape does not cover changes as well, as far as a clip lets it.
    pub fn reaches_outside(self) -> bool {
        matches!(
            self,
            Mode::Clear | Mode::Src | Mode::SrcIn | Mode::DstIn | Mode::SrcOut | Mode::DstAtop
        )
    }

    /// SkBlendMode_ShouldPreScaleCoverage: whether a part of a shape is that part of its colour, or a part of the way to the new one.
    fn scales(self) -> bool {
        matches!(
            self,
            Mode::Dst
                | Mode::DstOver
                | Mode::Plus
                | Mode::DstOut
                | Mode::SrcAtop
                | Mode::SrcOver
                | Mode::Xor
        )
    }

    /// Whether Skia has it with eight bits.
    pub fn is_short(self) -> bool {
        !matches!(
            self,
            Mode::ColorDodge
                | Mode::ColorBurn
                | Mode::SoftLight
                | Mode::Hue
                | Mode::Saturation
                | Mode::Color
                | Mode::Luminosity
        )
    }

    /// Lays a colour of single floats on a pixel.
    pub fn lay_exact(self, color: Laid, cover: u8, below: Pixel) -> Pixel {
        let below = below.map(|v| f32::from(v) * PART);
        let laid = self.lay_floats(color, f32::from(cover) * PART, below);
        laid.map(rounded)
    }

    /// Lays a pixel on another, with a part of a shape that covers it.
    pub fn lay(self, color: Pixel, cover: u8, below: Pixel) -> Pixel {
        if !self.is_short() {
            return self.lay_exact(color.map(|v| f32::from(v) * PART), cover, below);
        }
        let cover = u32::from(cover);
        let mut color = color.map(u32::from);
        let below = below.map(u32::from);
        if self.scales() && cover < 255 {
            color = color.map(|v| cut(v * cover));
        }
        let mut laid = self.short(color, below);
        if !self.scales() && cover < 255 {
            laid = std::array::from_fn(|i| cut(below[i] * (255 - cover) + laid[i] * cover));
        }
        laid.map(|v| v.min(255) as u8)
    }

    fn short(self, s: [u32; 4], d: [u32; 4]) -> [u32; 4] {
        let (sa, da) = (s[3], d[3]);
        let (left, right) = (255 - sa, 255 - da);
        let each = |of: &dyn Fn(u32, u32) -> u32| std::array::from_fn(|i| of(s[i], d[i]));
        let near = |a: u32, b: u32| u32::from(product(a as u8, b as u8));
        // The colours by the mode, and the alpha as one over the other.
        let colors = |of: &dyn Fn(u32, u32) -> u32| {
            let mut all = each(of);
            all[3] = sa + cut(da * left);
            all
        };
        let both = |s: u32, d: u32| s * right + d * left;
        match self {
            Mode::Clear => [0; 4],
            Mode::Src => s,
            Mode::Dst => d,
            Mode::SrcOver => each(&|s, d| s + near(d, left)),
            Mode::DstOver => each(&|s, d| d + near(s, right)),
            Mode::SrcIn => each(&|s, _| near(s, da)),
            Mode::DstIn => each(&|_, d| near(d, sa)),
            Mode::SrcOut => each(&|s, _| near(s, right)),
            Mode::DstOut => each(&|_, d| near(d, left)),
            Mode::SrcAtop => each(&|s, d| cut(s * da + d * left)),
            Mode::DstAtop => each(&|s, d| cut(d * sa + s * right)),
            Mode::Xor => each(&|s, d| cut(both(s, d))),
            Mode::Plus => each(&|s, d| (s + d).min(255)),
            Mode::Multiply => each(&|s, d| cut(both(s, d) + s * d)),
            Mode::Screen => each(&|s, d| s + d - near(s, d)),
            Mode::Darken => colors(&|s, d| s + d - cut((s * da).max(d * sa))),
            Mode::Lighten => colors(&|s, d| s + d - cut((s * da).min(d * sa))),
            Mode::Difference => colors(&|s, d| s + d - 2 * cut((s * da).min(d * sa))),
            Mode::Exclusion => colors(&|s, d| s + d - 2 * cut(s * d)),
            Mode::HardLight => colors(&|s, d| {
                cut(both(s, d)
                    + match 2 * s <= sa {
                        true => 2 * s * d,
                        false => sa * da - 2 * (sa - s) * (da - d),
                    })
            }),
            Mode::Overlay => colors(&|s, d| {
                cut(both(s, d)
                    + match 2 * d <= da {
                        true => 2 * s * d,
                        false => sa * da - 2 * (sa - s) * (da - d),
                    })
            }),
            _ => unreachable!("{self:?} is of floats"),
        }
    }

    /// The same of numbers that are no bytes yet.
    pub fn lay_floats(self, mut color: Laid, cover: f32, below: Laid) -> Laid {
        if self.scales() && cover < 1.0 {
            color = color.map(|v| v * cover);
        }
        let laid = self.long(color, below);
        match !self.scales() && cover < 1.0 {
            true => std::array::from_fn(|i| fused(laid[i] - below[i], cover, below[i])),
            false => laid,
        }
    }

    fn long(self, s: Laid, d: Laid) -> Laid {
        let (sa, da) = (s[3], d[3]);
        let (left, right) = (1.0 - sa, 1.0 - da);
        let each = |of: &dyn Fn(f32, f32) -> f32| std::array::from_fn(|i| of(s[i], d[i]));
        let colors = |of: &dyn Fn(f32, f32) -> f32| {
            let mut all: Laid = each(of);
            all[3] = fused(da, left, sa);
            all
        };
        let both = |s: f32, d: f32| fused(s, right, d * left);
        match self {
            Mode::Clear => [0.0; 4],
            Mode::Src => s,
            Mode::Dst => d,
            Mode::SrcOver => each(&|s, d| fused(d, left, s)),
            Mode::DstOver => each(&|s, d| fused(s, right, d)),
            Mode::SrcIn => each(&|s, _| s * da),
            Mode::DstIn => each(&|_, d| d * sa),
            Mode::SrcOut => each(&|s, _| s * right),
            Mode::DstOut => each(&|_, d| d * left),
            Mode::SrcAtop => each(&|s, d| fused(s, da, d * left)),
            Mode::DstAtop => each(&|s, d| fused(d, sa, s * right)),
            Mode::Xor => each(&both),
            Mode::Plus => each(&|s, d| (s + d).min(1.0)),
            Mode::Multiply => each(&|s, d| fused(s, d, both(s, d))),
            Mode::Screen => each(&|s, d| fused(-s, d, s + d)),
            Mode::Darken => colors(&|s, d| s + d - (s * da).max(d * sa)),
            Mode::Lighten => colors(&|s, d| s + d - (s * da).min(d * sa)),
            Mode::Difference => colors(&|s, d| s + d - 2.0 * (s * da).min(d * sa)),
            Mode::Exclusion => colors(&|s, d| s + d - 2.0 * (s * d)),
            Mode::ColorBurn => colors(&|s, d| match () {
                () if d == da => fused(s, right, d),
                () if s == 0.0 => d * left,
                () => fused(sa, da - da.min((da - d) * sa * (1.0 / s)), both(s, d)),
            }),
            Mode::ColorDodge => colors(&|s, d| match () {
                () if d == 0.0 => s * right,
                () if s == sa => fused(d, left, s),
                () => fused(sa, da.min((d * sa) * (1.0 / (sa - s))), both(s, d)),
            }),
            Mode::HardLight => colors(&|s, d| {
                both(s, d)
                    + match 2.0 * s <= sa {
                        true => 2.0 * (s * d),
                        false => sa * da - 2.0 * ((da - d) * (sa - s)),
                    }
            }),
            Mode::Overlay => colors(&|s, d| {
                both(s, d)
                    + match 2.0 * d <= da {
                        true => 2.0 * (s * d),
                        false => sa * da - 2.0 * ((da - d) * (sa - s)),
                    }
            }),
            Mode::SoftLight => colors(&|s, d| {
                let (m, twice) = (if da > 0.0 { d / da } else { 0.0 }, 2.0 * s);
                let lit = match twice <= sa {
                    true => d * fused(twice - sa, 1.0 - m, sa),
                    false => {
                        let four = 4.0 * m;
                        let by = match 4.0 * d <= da {
                            true => fused(fused(four, four, four), m - 1.0, 7.0 * m),
                            false => m.sqrt() - m,
                        };
                        fused(d, sa, da * (twice - sa) * by)
                    }
                };
                both(s, d) + lit
            }),
            Mode::Hue | Mode::Saturation | Mode::Color | Mode::Luminosity => {
                let whole = |of: Laid, by: f32| [of[0] * by, of[1] * by, of[2] * by];
                let mixed = match self {
                    Mode::Hue => with_saturation(whole(s, sa), saturation(d) * sa),
                    Mode::Saturation => with_saturation(whole(d, sa), saturation(s) * da),
                    Mode::Color => whole(s, da),
                    _ => whole(d, sa),
                };
                let light = match self {
                    Mode::Luminosity => lightness(s) * da,
                    _ => lightness(d) * sa,
                };
                let mixed = with_lightness(mixed, light, sa * da);
                let of = |i: usize| fused(s[i], right, fused(d[i], left, mixed[i]));
                [of(0), of(1), of(2), sa + da - sa * da]
            }
        }
    }
}

const PART: f32 = 1.0 / 255.0;

/// A number as a byte, an even one from the middle.
pub fn rounded(v: f32) -> u8 {
    const WHOLE: f32 = (1 << 23) as f32;
    ((v * 255.0).clamp(0.0, 255.0) + WHOLE).to_bits() as u8
}

fn saturation(of: Laid) -> f32 {
    let [r, g, b, _] = of;
    r.max(g.max(b)) - r.min(g.min(b))
}

fn lightness(of: Laid) -> f32 {
    let [r, g, b, _] = of;
    fused(r, 0.30, fused(g, 0.59, b * 0.11))
}

fn with_saturation(of: [f32; 3], wanted: f32) -> [f32; 3] {
    let [r, g, b] = of;
    let (least, most) = (r.min(g.min(b)), r.max(g.max(b)));
    let own = most - least;
    of.map(|v| match own == 0.0 {
        true => 0.0,
        false => (v - least) * wanted / own,
    })
}

/// "SetLum" and "ClipColor".
fn with_lightness([r, g, b]: [f32; 3], wanted: f32, alpha: f32) -> [f32; 3] {
    let change = wanted - lightness([r, g, b, 0.0]);
    let of = [r, g, b].map(|v| v + change);
    let [r, g, b] = of;
    let (least, most) = (r.min(g.min(b)), r.max(g.max(b)));
    let light = lightness([r, g, b, 0.0]);
    of.map(|mut v| {
        if least < 0.0 && light != least {
            v = light + (v - light) * light / (light - least);
        }
        if most > alpha && light != most {
            v = light + (v - light) * (alpha - light) / (most - light);
        }
        v.max(0.0)
    })
}
