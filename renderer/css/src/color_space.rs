//! css-color-4 §10 Predefined Color Spaces and §13 Color Interpolation, and what css-color-5 makes of colours: mixes, relative colours, and those that
//! depend on the scheme or on another one. The conversions are those of css-color-4 §19; where Chrome 159 has other constants, by which
//! the sixth digit of a mix differs, they are Chrome's as far as its results show them.

use crate::calc::evaluate;
use crate::color::{hsl_to_rgb, hwb_to_rgb};
use crate::keywords::{Keyword, kw};
use crate::numeric::Unit;
use crate::value::{Item, Values};
use crate::value_text::behind;

/// A function that names a space, or `color()` with the space's name.
type Space = Keyword;

/// A colour: its space, its components with none for a missing one, and its alpha.
#[derive(Clone, Copy, Debug)]
pub struct Color {
    pub space: Space,
    pub parts: [Option<f32>; 3],
    pub alpha: Option<f32>,
}

/// As many digits as Chrome 159 computes with, which a page sees in the last ones.
type Row = [f32; 3];
type Matrix = [Row; 3];

fn times(matrix: &Matrix, row: Row) -> Row {
    matrix.map(|of| of[0] * row[0] + of[1] * row[1] + of[2] * row[2])
}

/// To XYZ with the white of D50, from linear light, and what turns each matrix round.
const SRGB: Matrix = [
    [0.436_065_67, 0.385_147_1, 0.143_066_4],
    [0.222_488_4, 0.716_873_17, 0.060_607_91],
    [0.013916016, 0.097076416, 0.714_096_07],
];
const P3: Matrix = [
    [0.515102, 0.291965, 0.157153],
    [0.241182, 0.692236, 0.0665819],
    [-0.00104941, 0.0418818, 0.784378],
];
const A98: Matrix = [
    [0.609_741_2, 0.205_276_49, 0.149_185_18],
    [0.31111145, 0.625_671_4, 0.063_217_16],
    [0.019_470_215, 0.060_867_31, 0.744_567_9],
];
const REC2020: Matrix = [
    [0.673459, 0.165661, 0.125100],
    [0.279033, 0.675338, 0.0456288],
    [-0.00193139, 0.0299794, 0.797162],
];
const PROPHOTO: Matrix = [
    [0.797_670_07, 0.135_193_96, 0.031_355_962],
    [0.288_039_03, 0.711_874_4, 8.661_18e-5],
    [2.7398767e-07, -1.440_522_6e-6, 0.825_211_1],
];
/// From the white of D50 to that of D65.
const TO_D65: Matrix = [
    [0.955_536_66, -0.023_060_093, 0.063_218_445],
    [-0.028_315_378, 1.009_951_4, 0.021_026_002],
    [0.012_308_774, -0.020_500_535, 1.330_194_7],
];
const TO_LMS: Matrix = [
    [0.819_022_4, 0.361_906_26, -0.128_873_78],
    [0.032_983_653, 0.929_286_84, 0.036_144_666],
    [0.048_177_19, 0.264_239_52, 0.633_547_84],
];
const TO_OKLAB: Matrix = [
    [0.210_454_27, 0.793_617_8, -0.004_072_043],
    [1.977_998_5, -2.428_592_2, 0.450_593_7],
    [0.025_904_043, 0.782_771_7, -0.808_675_77],
];
const D50: Row = [0.9642, 1.0, 0.8251];

fn turned(m: &Matrix) -> Matrix {
    let minor = |a: usize, b: usize, c: usize, d: usize| m[a][b] * m[c][d] - m[a][d] * m[c][b];
    let whole =
        m[0][0] * minor(1, 1, 2, 2) - m[0][1] * minor(1, 0, 2, 2) + m[0][2] * minor(1, 0, 2, 1);
    [
        [minor(1, 1, 2, 2), minor(2, 1, 0, 2), minor(0, 1, 1, 2)],
        [minor(2, 0, 1, 2), minor(0, 0, 2, 2), minor(1, 0, 0, 2)],
        [minor(1, 0, 2, 1), minor(2, 0, 0, 1), minor(0, 0, 1, 1)],
    ]
    .map(|row| row.map(|value| value / whole))
}

/// A function of doubles in single floats, rounded once.
fn power(base: f32, exponent: f32) -> f32 {
    math::pow(base.into(), exponent.into()) as f32
}

fn root(v: f32) -> f32 {
    math::cbrt(v.into()) as f32
}

fn cube(v: f32) -> f32 {
    v * v * v
}

fn signed(value: f32, curve: impl Fn(f32) -> f32) -> f32 {
    curve(value.abs()).copysign(value)
}

/// The curves of the spaces of red, green and blue: to linear light, and back. In Chrome 159 that of prophoto-rgb has no straight part.
fn linear(space: &str, value: f32) -> f32 {
    signed(value, |v| match space {
        "srgb" | "display-p3" if v <= 0.04045 => v / 12.92,
        "srgb" | "display-p3" => power((v + 0.055) / 1.055, 2.4),
        "a98-rgb" => power(v, 2.2),
        "prophoto-rgb" => power(v, 1.8),
        "rec2020" if v < 0.081_242_86 => v / 4.5,
        "rec2020" => power((v + 0.099_296_82) / 1.099_296_8, 1.0 / 0.45),
        _ => v,
    })
}

fn curved(space: &str, value: f32) -> f32 {
    signed(value, |v| match space {
        "srgb" | "display-p3" if v <= 0.003_130_8 => v * 12.92,
        "srgb" | "display-p3" => 1.055 * power(v, 1.0 / 2.4) - 0.055,
        "a98-rgb" => power(v, 1.0 / 2.2),
        "prophoto-rgb" => power(v, 1.0 / 1.8),
        "rec2020" if v < 0.018_053_97 => v * 4.5,
        "rec2020" => 1.099_296_8 * power(v, 0.45) - 0.099_296_82,
        _ => v,
    })
}

fn name(space: Space) -> &'static str {
    crate::grammar::Grammar::get().keywords.name(space)
}

fn matrix(space: &str) -> Option<&'static Matrix> {
    Some(match space {
        "srgb" | "srgb-linear" => &SRGB,
        "display-p3" | "display-p3-linear" => &P3,
        "a98-rgb" => &A98,
        "prophoto-rgb" => &PROPHOTO,
        "rec2020" => &REC2020,
        _ => return None,
    })
}

/// The place of the hue among the components.
fn hue(space: Space) -> Option<usize> {
    match space {
        kw::HSL | kw::HWB => Some(0),
        kw::LCH | kw::OKLCH => Some(2),
        _ => None,
    }
}

/// css-color-4 §4.4: chroma up to this says no hue. The standard leaves the number open; Chrome 159 has this one for both polar spaces.
const GRAY: f32 = 0.02;

fn polar([l, a, b]: Row) -> [Option<f32>; 3] {
    let [a, b] = [a, b].map(f64::from);
    let chroma = (a * a + b * b).sqrt() as f32;
    let hue = (math::atan2(b, a) as f32).to_degrees().rem_euclid(360.0);
    [Some(l), Some(chroma), (chroma > GRAY).then_some(hue)]
}

fn unpolar([l, c, h]: Row) -> Row {
    let h = f64::from(h.to_radians());
    [l, c * math::cos(h) as f32, c * math::sin(h) as f32]
}

/// One of the old spaces in red, green and blue.
fn old(by: fn(f64, f64, f64) -> [f64; 3], parts: Row) -> Row {
    let [hue, a, b] = parts.map(f64::from);
    by(hue, a / 100.0, b / 100.0).map(|value| value as f32)
}

const E: f32 = 216.0 / 24389.0;
const K: f32 = 24389.0 / 27.0;

/// Hue, saturation and lightness of red, green and blue, the last two in percent.
fn to_hsl([r, g, b]: Row) -> [Option<f32>; 3] {
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let (light, range) = ((most + least) / 2.0, most - least);
    if range.abs() < 1e-6 {
        return [None, Some(0.0), Some(light * 100.0)];
    }
    let share = if light == 0.0 || light == 1.0 {
        0.0
    } else {
        (most - light) / light.min(1.0 - light)
    };
    let hue = 60.0
        * if most == r {
            (g - b) / range + if g < b { 6.0 } else { 0.0 }
        } else if most == g {
            (b - r) / range + 2.0
        } else {
            (r - g) / range + 4.0
        };
    [
        Some(hue.rem_euclid(360.0)),
        Some(share * 100.0),
        Some(light * 100.0),
    ]
}

impl Color {
    fn known(&self) -> Row {
        self.parts.map(|part| part.unwrap_or(0.0))
    }

    /// The colour in XYZ with the white of D50.
    fn xyz(&self) -> Row {
        let parts = self.known();
        match self.space {
            kw::LAB => lab_to_xyz(parts),
            kw::LCH => lab_to_xyz(unpolar(parts)),
            kw::OKLAB => oklab_to_xyz(parts),
            kw::OKLCH => oklab_to_xyz(unpolar(parts)),
            space => {
                let space = name(space);
                match (matrix(space), space) {
                    (Some(matrix), _) => times(matrix, parts.map(|v| linear(space, v))),
                    (None, "xyz-d50") => parts,
                    _ => times(&turned(&TO_D65), parts),
                }
            }
        }
    }

    /// Red, green and blue.
    fn srgb(&self) -> Row {
        let parts = self.known();
        match self.space {
            kw::SRGB => parts,
            kw::HSL => old(hsl_to_rgb, parts),
            kw::HWB => old(hwb_to_rgb, parts),
            _ => times(&turned(&SRGB), self.xyz()).map(|v| curved("srgb", v)),
        }
    }

    /// Red, green, blue and alpha of sRGB, which one of another space may go beyond.
    pub fn floats(&self) -> [f32; 4] {
        let [r, g, b] = self.to(kw::SRGB).known();
        [r, g, b, self.alpha.unwrap_or(0.0)]
    }

    /// The colour in another space.
    pub fn to(&self, space: Space) -> Color {
        if space == self.space {
            return *self;
        }
        let from = match self.space {
            kw::HSL | kw::HWB => Color {
                space: kw::SRGB,
                parts: self.srgb().map(Some),
                alpha: self.alpha,
            },
            _ => *self,
        };
        let mut parts = match space {
            kw::SRGB => from.srgb().map(Some),
            kw::HSL => {
                // A saturation below nothing is one of the hue across.
                let [hue, share, light] = to_hsl(from.srgb());
                match share {
                    Some(share) if share < 0.0 => {
                        let across = hue.map(|hue| (hue + 180.0).rem_euclid(360.0));
                        [across, Some(-share), light]
                    }
                    _ => [hue, share, light],
                }
            }
            kw::HWB => {
                let rgb = from.srgb();
                let share = |value: f32| Some(value * 100.0);
                let (most, least) = (
                    rgb[0].max(rgb[1]).max(rgb[2]),
                    rgb[0].min(rgb[1]).min(rgb[2]),
                );
                [to_hsl(rgb)[0], share(least), share(1.0 - most)]
            }
            kw::LAB => xyz_to_lab(from.xyz()).map(Some),
            kw::LCH => match from.space {
                kw::LAB => polar(from.known()),
                _ => polar(xyz_to_lab(from.xyz())),
            },
            kw::OKLAB => match from.space {
                kw::OKLCH => unpolar(from.known()).map(Some),
                _ => xyz_to_oklab(from.xyz()).map(Some),
            },
            kw::OKLCH => match from.space {
                kw::OKLAB => polar(from.known()),
                _ => polar(xyz_to_oklab(from.xyz())),
            },
            space => {
                let space = name(space);
                match (matrix(space), space) {
                    (Some(matrix), _) => {
                        times(&turned(matrix), from.xyz()).map(|v| Some(curved(space, v)))
                    }
                    (None, "xyz-d50") => from.xyz().map(Some),
                    _ => times(&TO_D65, from.xyz()).map(Some),
                }
            }
        };
        // §13.4: a missing component stays missing where the other space has its like.
        for (at, part) in parts.iter_mut().enumerate() {
            let own = like(space, at);
            let same = |other: &usize| own.is_some() && like(self.space, *other) == own;
            if let Some(other) = (0..3).find(same)
                && self.parts[other].is_none()
            {
                *part = None;
            }
        }
        Color {
            space,
            parts,
            alpha: self.alpha,
        }
    }
}

/// §13.4: what the component is, among those that have their like in other spaces.
fn like(space: Space, at: usize) -> Option<&'static str> {
    let all: [Option<&'static str>; 3] = match space {
        kw::HSL => [Some("hue"), Some("chroma"), Some("light")],
        kw::HWB => [Some("hue"), None, None],
        kw::LAB | kw::OKLAB => [Some("light"), Some("a"), Some("b")],
        kw::LCH | kw::OKLCH => [Some("light"), Some("chroma"), Some("hue")],
        _ => [Some("red"), Some("green"), Some("blue")],
    };
    all[at]
}

fn lab_to_xyz([l, a, b]: Row) -> Row {
    let y = (l + 16.0) / 116.0;
    let of = [y + a / 500.0, y, y - b / 200.0];
    let back = |f: f32| {
        if cube(f) > E {
            cube(f)
        } else {
            (116.0 * f - 16.0) / K
        }
    };
    let light = if l > K * E { cube(y) } else { l / K };
    [back(of[0]) * D50[0], light * D50[1], back(of[2]) * D50[2]]
}

fn xyz_to_lab(xyz: Row) -> Row {
    let f = [0, 1, 2].map(|i| {
        let share = xyz[i] / D50[i];
        if share > E {
            root(share)
        } else {
            (K * share + 16.0) / 116.0
        }
    });
    [
        116.0 * f[1] - 16.0,
        500.0 * (f[0] - f[1]),
        200.0 * (f[1] - f[2]),
    ]
}

fn xyz_to_oklab(xyz: Row) -> Row {
    times(&TO_OKLAB, times(&TO_LMS, times(&TO_D65, xyz)).map(root))
}

fn oklab_to_xyz(lab: Row) -> Row {
    let lms = times(&turned(&TO_OKLAB), lab).map(cube);
    times(&turned(&TO_D65), times(&turned(&TO_LMS), lms))
}

/// The colour that the items are, none where they wait for the element's own or for something unbuilt.
pub fn read(items: &[Item], values: &Values) -> Option<Color> {
    let (function, arguments) = match items {
        [Item::Color([r, g, b, a])] => {
            return Some(Color {
                space: kw::SRGB,
                parts: [r, g, b].map(|v| Some(f32::from(*v) / 255.0)),
                alpha: Some(f32::from(*a) / 255.0),
            });
        }
        [Item::Function(function, _), arguments @ ..] => (*function, arguments),
        _ => return None,
    };
    let (mut space, mut parts, mut count) = (function, [None; 4], 0);
    parts[3] = Some(1.0);
    for item in arguments {
        let part = match item {
            Item::Slash | Item::Comma => continue,
            Item::Keyword(kw::NONE) => None,
            Item::Keyword(word) if function == kw::COLOR => {
                space = *word;
                continue;
            }
            item => match values.number(*item)? {
                (value, Unit::Percent) if count == 3 => Some((value / 100.0) as f32),
                (value, _) => Some(value as f32),
            },
        };
        *parts.get_mut(count)? = part;
        count += 1;
    }
    if function == kw::SRGB {
        space = function;
    }
    let known = matches!(
        function,
        kw::SRGB | kw::HSL | kw::HWB | kw::LAB | kw::LCH | kw::OKLAB | kw::OKLCH | kw::COLOR
    );
    let space = if space == kw::XYZ { kw::XYZ_D65 } else { space };
    (known && count >= 3).then_some(Color {
        space,
        parts: [parts[0], parts[1], parts[2]],
        alpha: parts[3],
    })
}

/// What a computed colour of any space is in sRGB, as bytes of red, green, blue and alpha: each component is cut to what a byte says.
/// None for one that waits for the element's own.
pub fn bytes(items: &[Item], values: &Values) -> Option<[u8; 4]> {
    let of = read(items, values)?.floats();
    Some(of.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8))
}

/// css-color-4 §15: the items of a colour that no old form writes.
fn write(color: Color, values: &mut Values) -> Vec<Item> {
    // One of the old spaces is no longer in it once it was computed with.
    let color = match color.space {
        kw::HSL | kw::HWB if color.alpha.is_some() && color.parts.iter().all(Option::is_some) => {
            color.to(kw::SRGB)
        }
        _ => color,
    };
    let is_old = matches!(color.space, kw::HSL | kw::HWB);
    let is_own = is_old || matches!(color.space, kw::LAB | kw::LCH | kw::OKLAB | kw::OKLCH);
    let mut items = Vec::new();
    if !is_own {
        items.push(Item::Keyword(color.space));
    }
    let mut write = |value: Option<f32>, unit: Unit| match value {
        Some(value) => values.numeric(f64::from(value), unit),
        None => Item::Keyword(kw::NONE),
    };
    for (at, part) in color.parts.into_iter().enumerate() {
        let is_share = is_old && at > 0;
        items.push(write(
            part,
            if is_share {
                Unit::Percent
            } else {
                Unit::Number
            },
        ));
    }
    if color.alpha.is_none_or(|alpha| alpha < 1.0) {
        items.push(Item::Slash);
        items.push(write(
            color.alpha.map(|alpha| alpha.clamp(0.0, 1.0)),
            Unit::Number,
        ));
    }
    let function = if is_own { color.space } else { kw::COLOR };
    items.insert(0, Item::Function(function, items.len() as u32));
    items
}

/// What a function of css-color-5 comes to, or none where it is no such, or one of its colours is not known.
pub fn resolved(
    function: Keyword,
    arguments: &[Item],
    values: &mut Values,
    dark: bool,
) -> Option<Vec<Item>> {
    match function {
        kw::COLOR_MIX => mixed(arguments, values),
        kw::LIGHT_DARK => {
            let middle = behind(arguments, 0);
            let one = if dark {
                &arguments[middle + 1..]
            } else {
                &arguments[..middle]
            };
            Some(one.to_vec())
        }
        kw::CONTRAST_COLOR => {
            let light = |v: f32| linear("srgb", v.clamp(0.0, 1.0));
            let [r, g, b] = read(arguments, values)?.srgb().map(light);
            let light = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            // Of the two, the one with the greater ratio of css-color-5 §8 against it.
            let is_light = 1.05 / (light + 0.05) < (light + 0.05) / 0.05;
            let gray = if is_light { 0 } else { 255 };
            Some(vec![Item::Color([gray, gray, gray, 255])])
        }
        _ if arguments.first() == Some(&Item::Keyword(kw::FROM)) => {
            relative(function, &arguments[1..], values)
        }
        _ => None,
    }
}

/// The arguments of a function, each of which may be a function with commas of its own.
fn between_commas(items: &[Item]) -> Vec<&[Item]> {
    let (mut all, mut start, mut at) = (Vec::new(), 0, 0);
    while at < items.len() {
        if items[at] == Item::Comma {
            all.push(&items[start..at]);
            start = at + 1;
        }
        at = behind(items, at);
    }
    all.push(&items[start..]);
    all
}

/// css-color-5 §3 Mixing Colors.
fn mixed(arguments: &[Item], values: &mut Values) -> Option<Vec<Item>> {
    let (mut space, mut way) = (kw::OKLAB, "shorter");
    let mut parts = between_commas(arguments).into_iter().peekable();
    if let Some([Item::Keyword(first), Item::Keyword(named), rest @ ..]) = parts.peek()
        && name(*first) == "in"
    {
        space = *named;
        if let [Item::Keyword(word), ..] = rest {
            way = name(*word);
        }
        parts.next();
    }
    let mut colors = Vec::new();
    for part in parts {
        let end = behind(part, 0);
        let share = part.get(end..).filter(|rest| !rest.is_empty());
        let share = match share {
            Some(items) => Some(evaluate(items, values, |_, _| None)?.0 as f32),
            None => None,
        };
        colors.push((read(&part[..end], values)?, share));
    }
    let [(first, one), (second, two)] = colors[..] else {
        return None;
    };
    // §3.2: what is not said is what the other leaves, and less than all in sum is less alpha.
    let (one, two) = match (one, two) {
        (None, None) => (50.0, 50.0),
        (Some(one), None) => (one, 100.0 - one),
        (None, Some(two)) => (100.0 - two, two),
        (Some(one), Some(two)) => (one, two),
    };
    let sum = one + two;
    if sum == 0.0 {
        return None;
    }
    let (space, share) = (
        if space == kw::XYZ { kw::XYZ_D65 } else { space },
        two / sum,
    );
    let mut color = mixture([first, second], space, way, share);
    color.alpha = color.alpha.map(|alpha| alpha * (sum / 100.0).min(1.0));
    Some(write(color, values))
}

/// Between two colours for an animation: css-color-4 §13, in Oklab where one of them is of no old form.
pub fn between(from: &[Item], to: &[Item], share: f32, values: &mut Values) -> Option<Vec<Item>> {
    let colors = [read(from, values)?, read(to, values)?];
    let mut color = mixture(colors, kw::OKLAB, "shorter", share);
    color.alpha = color.alpha.map(|alpha| alpha.clamp(0.0, 1.0));
    Some(write(color, values))
}

/// css-color-4 §13 Color Interpolation: so much of the way from one colour to another in a space, by a way round for its hue.
pub fn mixture([first, second]: [Color; 2], space: Space, way: &str, share: f32) -> Color {
    let (mut a, mut b) = (first.to(space), second.to(space));
    for (a, b) in a.parts.iter_mut().zip(&mut b.parts) {
        *a = a.or(*b);
        *b = b.or(*a);
    }
    let alphas = [a.alpha.or(b.alpha), b.alpha.or(a.alpha)];
    let [from, to] = alphas.map(|alpha| alpha.unwrap_or(1.0));
    let between = |a: f32, b: f32| match a == b {
        true => a,
        false => a * (1.0 - share) + b * share,
    };
    let alpha = between(from, to);
    let turn = hue(space);
    let mut parts = [None; 3];
    for (at, part) in parts.iter_mut().enumerate() {
        let (Some(a), Some(b)) = (a.parts[at], b.parts[at]) else {
            continue;
        };
        *part = Some(if turn == Some(at) {
            let (a, b) = turns(a, b, way);
            between(a, b).rem_euclid(360.0)
        } else if alpha == 0.0 {
            // css-color-4 §13.5: nothing is left to divide by.
            between(a * from, b * to)
        } else {
            between(a * from, b * to) / alpha
        });
    }
    Color {
        space,
        parts,
        alpha: alphas[0].map(|_| alpha),
    }
}

/// css-color-4 §13.6 Hue Interpolation.
fn turns(a: f32, b: f32, way: &str) -> (f32, f32) {
    let turn = b - a;
    match way {
        "longer" if (0.0..180.0).contains(&turn) && turn > 0.0 => (a + 360.0, b),
        "longer" if turn > -180.0 && turn <= 0.0 => (a, b + 360.0),
        "increasing" if turn < 0.0 => (a, b + 360.0),
        "decreasing" if turn > 0.0 => (a + 360.0, b),
        "shorter" if turn > 180.0 => (a + 360.0, b),
        "shorter" if turn < -180.0 => (a, b + 360.0),
        _ => (a, b),
    }
}

/// css-color-5 §4 Relative Colors: `from` is left out.
fn relative(function: Keyword, arguments: &[Item], values: &mut Values) -> Option<Vec<Item>> {
    let end = behind(arguments, 0);
    let origin = read(&arguments[..end], values)?;
    let mut rest = &arguments[end..];
    if function == kw::ALPHA {
        let mut color = origin;
        let share = number(&rest[1..], &[(kw::ALPHA, origin.alpha)], values)?;
        color.alpha = share.map(|(value, unit)| {
            if unit == Unit::Percent {
                value / 100.0
            } else {
                value
            }
        });
        return Some(write(color, values));
    }
    let space = match function {
        kw::RGB | kw::RGBA => kw::SRGB,
        kw::COLOR => {
            let [Item::Keyword(space), behind @ ..] = rest else {
                return None;
            };
            rest = behind;
            if *space == kw::XYZ {
                kw::XYZ_D65
            } else {
                *space
            }
        }
        space => space,
    };
    // What `rgb()` counts to 255 a share of one is.
    let whole = if space == kw::SRGB && function != kw::COLOR {
        255.0
    } else {
        1.0
    };
    let color = origin.to(space);
    let names = match space {
        kw::HSL => [kw::H, kw::S, kw::L],
        kw::HWB => [kw::H, kw::W, kw::B],
        kw::LAB | kw::OKLAB => [kw::L, kw::A, kw::B],
        kw::LCH | kw::OKLCH => [kw::L, kw::C, kw::H],
        space if name(space).starts_with("xyz") => [kw::X, kw::Y, kw::Z],
        _ => [kw::R, kw::G, kw::B],
    };
    let part = |at: usize| (names[at], color.parts[at].map(|value| value * whole));
    let channels = [part(0), part(1), part(2), (kw::ALPHA, color.alpha)];
    // How much a hundred percent of each are.
    let full = match space {
        kw::LAB => [100.0, 125.0, 125.0],
        kw::OKLAB => [1.0, 0.4, 0.4],
        kw::LCH => [100.0, 150.0, 360.0],
        kw::OKLCH => [1.0, 0.4, 360.0],
        kw::HSL | kw::HWB => [360.0, 100.0, 100.0],
        _ => [whole; 3],
    };
    let (mut parts, mut count, mut at) = ([None, None, None, color.alpha], 0, 0);
    while at < rest.len() {
        let next = behind(rest, at);
        if rest[at] != Item::Slash {
            let share = full.get(count).copied().unwrap_or(1.0);
            let part = number(&rest[at..next], &channels, values)?;
            *parts.get_mut(count)? = part.map(|(value, unit)| match unit {
                Unit::Percent => value * share / 100.0,
                _ => value,
            });
            count += 1;
        }
        at = next;
    }
    let mut color = Color {
        space,
        parts: [parts[0], parts[1], parts[2]].map(|part| part.map(|value| value / whole)),
        alpha: parts[3],
    };
    let most = match space {
        kw::LAB | kw::LCH => 100.0,
        kw::OKLAB | kw::OKLCH => 1.0,
        _ => f32::INFINITY,
    };
    if most.is_finite() {
        color.parts[0] = color.parts[0].map(|light| light.clamp(0.0, most));
    }
    if matches!(space, kw::LCH | kw::OKLCH) {
        color.parts[1] = color.parts[1].map(|chroma| chroma.max(0.0));
        color.parts[2] = color.parts[2].map(|hue| hue.rem_euclid(360.0));
    }
    Some(write(color, values))
}

/// The number that the items are where the words are these; within, none is `none`.
fn number(
    items: &[Item],
    channels: &[(Keyword, Option<f32>)],
    values: &mut Values,
) -> Option<Option<(f32, Unit)>> {
    // §4.1: a missing one stays so where it is asked alone, and is zero in a calculation.
    let is_none = |word: &Keyword| {
        *word == kw::NONE
            || channels
                .iter()
                .any(|(own, value)| own == word && value.is_none())
    };
    if matches!(items, [Item::Keyword(word)] if is_none(word)) {
        return Some(None);
    }
    let put = items.iter().map(|item| {
        let channel = channels
            .iter()
            .find(|(word, _)| *item == Item::Keyword(*word));
        channel.map_or(*item, |(_, value)| {
            values.numeric(f64::from(value.unwrap_or(0.0)), Unit::Number)
        })
    });
    let items: Vec<Item> = put.collect();
    let (value, unit) = evaluate(&items, values, |_, _| None)?;
    Some(Some((value as f32, unit)))
}
