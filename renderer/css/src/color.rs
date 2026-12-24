//! css-color-4 and css-color-5: the names of colours, and what the CSSOM writes in one of the old forms.

use crate::keywords::{Keyword, kw};
use crate::numeric::Unit;
use crate::parser::Text;
use crate::token::{Kind, Token};
use crate::unit::{Unit as CodeUnit, is_hex};
use crate::value::{Item, Values};

/// §6.1 Named Colors, with red, green, blue and alpha.
#[rustfmt::skip]
pub const NAMED: &[(&str, u32)] = &[
    ("aliceblue", 0xF0F8FFFF), ("antiquewhite", 0xFAEBD7FF), ("aqua", 0x00FFFFFF), ("aquamarine", 0x7FFFD4FF), ("azure",
    0xF0FFFFFF), ("beige", 0xF5F5DCFF), ("bisque", 0xFFE4C4FF), ("black", 0x000000FF), ("blanchedalmond", 0xFFEBCDFF),
    ("blue", 0x0000FFFF), ("blueviolet", 0x8A2BE2FF), ("brown", 0xA52A2AFF), ("burlywood", 0xDEB887FF), ("cadetblue",
    0x5F9EA0FF), ("chartreuse", 0x7FFF00FF), ("chocolate", 0xD2691EFF), ("coral", 0xFF7F50FF), ("cornflowerblue",
    0x6495EDFF), ("cornsilk", 0xFFF8DCFF), ("crimson", 0xDC143CFF), ("cyan", 0x00FFFFFF), ("darkblue", 0x00008BFF),
    ("darkcyan", 0x008B8BFF), ("darkgoldenrod", 0xB8860BFF), ("darkgray", 0xA9A9A9FF), ("darkgreen", 0x006400FF),
    ("darkgrey", 0xA9A9A9FF), ("darkkhaki", 0xBDB76BFF), ("darkmagenta", 0x8B008BFF), ("darkolivegreen", 0x556B2FFF),
    ("darkorange", 0xFF8C00FF), ("darkorchid", 0x9932CCFF), ("darkred", 0x8B0000FF), ("darksalmon", 0xE9967AFF),
    ("darkseagreen", 0x8FBC8FFF), ("darkslateblue", 0x483D8BFF), ("darkslategray", 0x2F4F4FFF), ("darkslategrey",
    0x2F4F4FFF), ("darkturquoise", 0x00CED1FF), ("darkviolet", 0x9400D3FF), ("deeppink", 0xFF1493FF), ("deepskyblue",
    0x00BFFFFF), ("dimgray", 0x696969FF), ("dimgrey", 0x696969FF), ("dodgerblue", 0x1E90FFFF), ("firebrick", 0xB22222FF),
    ("floralwhite", 0xFFFAF0FF), ("forestgreen", 0x228B22FF), ("fuchsia", 0xFF00FFFF), ("gainsboro", 0xDCDCDCFF),
    ("ghostwhite", 0xF8F8FFFF), ("gold", 0xFFD700FF), ("goldenrod", 0xDAA520FF), ("gray", 0x808080FF), ("green",
    0x008000FF), ("greenyellow", 0xADFF2FFF), ("grey", 0x808080FF), ("honeydew", 0xF0FFF0FF), ("hotpink", 0xFF69B4FF),
    ("indianred", 0xCD5C5CFF), ("indigo", 0x4B0082FF), ("ivory", 0xFFFFF0FF), ("khaki", 0xF0E68CFF), ("lavender",
    0xE6E6FAFF), ("lavenderblush", 0xFFF0F5FF), ("lawngreen", 0x7CFC00FF), ("lemonchiffon", 0xFFFACDFF), ("lightblue",
    0xADD8E6FF), ("lightcoral", 0xF08080FF), ("lightcyan", 0xE0FFFFFF), ("lightgoldenrodyellow", 0xFAFAD2FF), ("lightgray",
    0xD3D3D3FF), ("lightgreen", 0x90EE90FF), ("lightgrey", 0xD3D3D3FF), ("lightpink", 0xFFB6C1FF), ("lightsalmon",
    0xFFA07AFF), ("lightseagreen", 0x20B2AAFF), ("lightskyblue", 0x87CEFAFF), ("lightslategray", 0x778899FF),
    ("lightslategrey", 0x778899FF), ("lightsteelblue", 0xB0C4DEFF), ("lightyellow", 0xFFFFE0FF), ("lime", 0x00FF00FF),
    ("limegreen", 0x32CD32FF), ("linen", 0xFAF0E6FF), ("magenta", 0xFF00FFFF), ("maroon", 0x800000FF), ("mediumaquamarine",
    0x66CDAAFF), ("mediumblue", 0x0000CDFF), ("mediumorchid", 0xBA55D3FF), ("mediumpurple", 0x9370DBFF), ("mediumseagreen",
    0x3CB371FF), ("mediumslateblue", 0x7B68EEFF), ("mediumspringgreen", 0x00FA9AFF), ("mediumturquoise", 0x48D1CCFF),
    ("mediumvioletred", 0xC71585FF), ("midnightblue", 0x191970FF), ("mintcream", 0xF5FFFAFF), ("mistyrose", 0xFFE4E1FF),
    ("moccasin", 0xFFE4B5FF), ("navajowhite", 0xFFDEADFF), ("navy", 0x000080FF), ("oldlace", 0xFDF5E6FF), ("olive",
    0x808000FF), ("olivedrab", 0x6B8E23FF), ("orange", 0xFFA500FF), ("orangered", 0xFF4500FF), ("orchid", 0xDA70D6FF),
    ("palegoldenrod", 0xEEE8AAFF), ("palegreen", 0x98FB98FF), ("paleturquoise", 0xAFEEEEFF), ("palevioletred", 0xDB7093FF),
    ("papayawhip", 0xFFEFD5FF), ("peachpuff", 0xFFDAB9FF), ("peru", 0xCD853FFF), ("pink", 0xFFC0CBFF), ("plum", 0xDDA0DDFF),
    ("powderblue", 0xB0E0E6FF), ("purple", 0x800080FF), ("rebeccapurple", 0x663399FF), ("red", 0xFF0000FF), ("rosybrown",
    0xBC8F8FFF), ("royalblue", 0x4169E1FF), ("saddlebrown", 0x8B4513FF), ("salmon", 0xFA8072FF), ("sandybrown", 0xF4A460FF),
    ("seagreen", 0x2E8B57FF), ("seashell", 0xFFF5EEFF), ("sienna", 0xA0522DFF), ("silver", 0xC0C0C0FF), ("skyblue",
    0x87CEEBFF), ("slateblue", 0x6A5ACDFF), ("slategray", 0x708090FF), ("slategrey", 0x708090FF), ("snow", 0xFFFAFAFF),
    ("springgreen", 0x00FF7FFF), ("steelblue", 0x4682B4FF), ("tan", 0xD2B48CFF), ("teal", 0x008080FF), ("thistle",
    0xD8BFD8FF), ("tomato", 0xFF6347FF), ("turquoise", 0x40E0D0FF), ("violet", 0xEE82EEFF), ("wheat", 0xF5DEB3FF), ("white",
    0xFFFFFFFF), ("whitesmoke", 0xF5F5F5FF), ("yellow", 0xFFFF00FF), ("yellowgreen", 0x9ACD32FF),
];

/// §6.2 System Colors, the deprecated ones of appendix A, those of Chrome 159's own, and what is no fixed colour.
#[rustfmt::skip]
pub const SYSTEM: &[&str] = &[
    "accentcolor", "accentcolortext", "activetext", "buttonborder", "buttonface", "buttontext", "canvas", "canvastext",
    "field", "fieldtext", "graytext", "highlight", "highlighttext", "linktext", "mark", "marktext", "selecteditem",
    "selecteditemtext", "visitedtext", "activeborder", "activecaption", "appworkspace", "background", "buttonhighlight",
    "buttonshadow", "captiontext", "inactiveborder", "inactivecaption", "inactivecaptiontext", "infobackground", "infotext",
    "menu", "menutext", "scrollbar", "threeddarkshadow", "threedface", "threedhighlight", "threedlightshadow",
    "threedshadow", "window", "windowframe", "windowtext", "-webkit-link", "-webkit-activelink", "currentcolor",
    "transparent",
];

/// The channels of a color that is written with digits or by its name, for who has no more than a text of it.
///
/// Residual: `rgb()` and the other functions, for which the color of a declaration has to be computed here; a color input that is given
/// one is black until then.
pub fn known(text: &str) -> Option<[u8; 4]> {
    let text = text.trim_matches(|c: char| c.is_ascii_whitespace());
    let Some(digits) = text.strip_prefix('#') else {
        let text = text.to_ascii_lowercase();
        let named = NAMED.iter().find(|of| of.0 == text);
        return named.map(|of| of.1.to_be_bytes());
    };
    let digits: Option<Vec<u8>> = (digits.chars())
        .map(|c| c.to_digit(16).map(|digit| digit as u8))
        .collect();
    let two = |high: u8, low: u8| high << 4 | low;
    match digits?[..] {
        [r, g, b] => Some([two(r, r), two(g, g), two(b, b), 255]),
        [r, g, b, a] => Some([two(r, r), two(g, g), two(b, b), two(a, a)]),
        [r, s, g, h, b, c] => Some([two(r, s), two(g, h), two(b, c), 255]),
        [r, s, g, h, b, c, a, d] => Some([two(r, s), two(g, h), two(b, c), two(a, d)]),
        _ => None,
    }
}

/// §5.2 The RGB Hexadecimal Notations, and quirks §3.1 The hashless hex color quirk where it holds.
pub fn hex<U: CodeUnit>(text: Text<'_, U>, token: Token, quirk: bool) -> Option<[u8; 4]> {
    let units: Vec<u16> = match token.kind {
        Kind::Hash => text.source.name(token),
        Kind::Ident if quirk => text.source.name(token),
        Kind::Number | Kind::Dimension if quirk => {
            let units = &text.source.units[token.start as usize..token.end as usize];
            let zeros = std::iter::repeat_n(0x30, 6usize.saturating_sub(units.len()));
            zeros.chain(units.iter().map(|u| u.unit())).collect()
        }
        _ => return None,
    };
    if token.kind != Kind::Hash && !matches!(units.len(), 3 | 6)
        || !units.iter().all(|u| is_hex(*u))
    {
        return None;
    }
    let digits: Vec<u8> = (units.iter())
        .filter_map(|u| char::from_u32(u32::from(*u))?.to_digit(16))
        .map(|d| d as u8)
        .collect();
    let one = |i: usize| digits.get(i).map_or(255, |d| d * 17);
    let two = |i: usize| {
        digits
            .get(i * 2 + 1)
            .map_or(255, |low| digits[i * 2] * 16 + low)
    };
    match digits.len() {
        3 | 4 => Some([one(0), one(1), one(2), one(3)]),
        6 | 8 => Some([two(0), two(1), two(2), two(3)]),
        _ => None,
    }
}

/// A component of a colour.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Part<'a> {
    None,
    Number(f64, Unit),
    /// A calculation that stays one.
    Other(&'a [Item]),
}

impl Part<'_> {
    /// As a number, of which 100% are `whole`, up to `to` and from 0 where `to` is one.
    fn number(self, whole: f64, to: Option<f64>) -> Self {
        let Part::Number(value, unit) = self else {
            return self;
        };
        let value = if unit == Unit::Percent {
            value / 100.0 * whole
        } else {
            value
        };
        Part::Number(to.map_or(value, |to| value.clamp(0.0, to)), Unit::Number)
    }

    /// The hue of the polar spaces, whose unit Chrome 159 leaves out of account.
    fn polar_hue(self) -> Self {
        let Part::Number(value, _) = self else {
            return self;
        };
        let turned = if (0.0..=360.0).contains(&value) {
            value
        } else {
            value.rem_euclid(360.0)
        };
        Part::Number(turned, Unit::Number)
    }

    fn hue(self) -> Self {
        let Part::Number(value, unit) = self else {
            return self;
        };
        Part::Number(
            crate::calc::canonical(value, unit).0.rem_euclid(360.0),
            Unit::Number,
        )
    }
}

/// §15 Serializing <color> Values: what is kept of a colour function that is of no other colour: a colour of the old forms where
/// all is known, or the function with plain numbers within their ranges. None where it stays as it is written.
///
/// `within`: it stands in another function of colours, which computes with it as it is, so that one of the old forms is not rounded: it is
/// a function named `srgb`.
pub fn simplified(
    function: Keyword,
    arguments: &[Item],
    values: &mut Values,
    within: bool,
) -> Option<Vec<Item>> {
    if !matches!(
        function,
        kw::RGB | kw::HSL | kw::HWB | kw::LAB | kw::LCH | kw::OKLAB | kw::OKLCH | kw::COLOR
    ) {
        return None;
    }
    let old = matches!(function, kw::RGB | kw::HSL | kw::HWB);
    let mut parts = [Part::None; 4];
    let (mut count, mut at) = (0, 0);
    let mut space = kw::SRGB;
    while at < arguments.len() {
        let behind = crate::value_text::behind(arguments, at);
        let part = match arguments[at] {
            Item::Comma | Item::Slash => None,
            Item::Keyword(kw::NONE) => Some(Part::None),
            Item::Keyword(kw::FROM) => return None,
            Item::Keyword(keyword) => {
                space = keyword;
                None
            }
            Item::Calc(1) if old => values
                .number(arguments[at + 1])
                .map(|(value, unit)| Part::Number(value, unit)),
            item => match values.number(item) {
                Some((value, unit)) => Some(Part::Number(value, unit)),
                None => Some(Part::Other(&arguments[at..behind])),
            },
        };
        if let Some(part) = part {
            *parts.get_mut(count)? = part;
            count += 1;
        }
        at = behind;
    }
    if count == 3 {
        parts[3] = Part::Number(1.0, Unit::Number);
    }
    let alpha = parts[3].number(1.0, Some(1.0));
    let part = |i: usize, whole: f64, to: Option<f64>| parts[i].number(whole, to);
    let endless = Some(f64::INFINITY);
    let mut components = match function {
        kw::RGB => [0, 1, 2].map(|i| part(i, 255.0, Some(255.0))),
        kw::HSL => [
            parts[0].hue(),
            part(1, 100.0, endless),
            part(2, 100.0, endless),
        ],
        kw::HWB => [
            parts[0].hue(),
            part(1, 100.0, endless),
            part(2, 100.0, endless),
        ],
        kw::LAB => [
            part(0, 100.0, Some(100.0)),
            part(1, 125.0, None),
            part(2, 125.0, None),
        ],
        kw::OKLAB => [
            part(0, 1.0, Some(1.0)),
            part(1, 0.4, None),
            part(2, 0.4, None),
        ],
        kw::LCH => [
            part(0, 100.0, Some(100.0)),
            part(1, 150.0, endless),
            parts[2].polar_hue(),
        ],
        kw::OKLCH => [
            part(0, 1.0, Some(1.0)),
            part(1, 0.4, endless),
            parts[2].polar_hue(),
        ],
        _ => [0, 1, 2].map(|i| part(i, 1.0, None)),
    };
    let known = |part: Part| {
        if let Part::Number(value, _) = part {
            Some(value)
        } else {
            None
        }
    };
    if old
        && let (Some(a), Some(b), Some(c), Some(alpha)) = (
            known(components[0]),
            known(components[1]),
            known(components[2]),
            known(alpha),
        )
    {
        let rgb = match function {
            kw::RGB => [a, b, c].map(|v| v / 255.0),
            // A percentage above the whole is one, where a number is not.
            kw::HSL if matches!(parts[1], Part::Number(_, Unit::Percent)) => {
                hsl_to_rgb(a, b.min(100.0) / 100.0, c / 100.0)
            }
            kw::HSL => hsl_to_rgb(a, b / 100.0, c / 100.0),
            _ => hwb_to_rgb(a, b / 100.0, c / 100.0),
        };
        if within {
            let mut items = vec![Item::Function(kw::SRGB, 3)];
            items.extend(rgb.map(|v| values.numeric(v.clamp(0.0, 1.0), Unit::Number)));
            if alpha != 1.0 {
                items[0] = Item::Function(kw::SRGB, 5);
                items.push(Item::Slash);
                items.push(values.numeric(alpha, Unit::Number));
            }
            return Some(items);
        }
        // Chrome 159 has them as single floats.
        let byte = |v: f64| (v.clamp(0.0, 1.0) as f32 * 255.0).round() as u8;
        let [r, g, b] = rgb.map(byte);
        return Some(vec![Item::Color([r, g, b, byte(alpha)])]);
    }
    let other = components
        .iter()
        .chain([&alpha])
        .any(|part| matches!(part, Part::Other(_)));
    let mut function = function;
    if other && matches!(function, kw::HSL | kw::HWB) {
        // They stay the numbers that they are.
        components[0] = match parts[0] {
            Part::Number(value, _) => Part::Number(value, Unit::Number),
            part => part,
        };
    }
    if function == kw::RGB && !other {
        function = kw::COLOR;
        components = components.map(|part| match part {
            Part::Number(value, unit) => Part::Number((value / 255.0).clamp(0.0, 1.0), unit),
            part => part,
        });
    }
    let mut items = vec![Item::Function(function, 0)];
    if function == kw::COLOR {
        items.push(Item::Keyword(if space == kw::XYZ {
            kw::XYZ_D65
        } else {
            space
        }));
    }
    let shares = matches!(function, kw::HSL | kw::HWB) && !other;
    let mut put = |part: Part, unit: Unit| match part {
        Part::None => items.push(Item::Keyword(kw::NONE)),
        Part::Number(value, _) => items.push(values.numeric(value, unit)),
        Part::Other(calculation) => items.extend(calculation),
    };
    for (i, part) in components.into_iter().enumerate() {
        put(
            part,
            if i > 0 && shares {
                Unit::Percent
            } else {
                Unit::Number
            },
        );
    }
    let opaque = known(alpha) == Some(1.0);
    if !opaque {
        items.push(Item::Slash);
        match alpha {
            Part::None => items.push(Item::Keyword(kw::NONE)),
            Part::Number(value, _) => items.push(values.numeric(value, Unit::Number)),
            Part::Other(calculation) => items.extend(calculation),
        }
    }
    items[0] = Item::Function(function, items.len() as u32 - 1);
    Some(items)
}

/// css-color-5 §2.1 Percentage Normalization, of a mixture of two: the share that is not written, and none where both are halves.
pub fn shares(arguments: &[Item], values: &mut Values) -> Option<Vec<Item>> {
    let is_share = |item: &Item| {
        matches!(
            item,
            Item::Numeric(Unit::Percent, ..) | Item::Wide(Unit::Percent, _)
        )
    };
    let mut parts: Vec<&[Item]> = Vec::new();
    let (mut start, mut at) = (0, 0);
    while at < arguments.len() {
        if arguments[at] == Item::Comma {
            parts.push(&arguments[start..at]);
            start = at + 1;
        }
        at = crate::value_text::behind(arguments, at);
    }
    parts.push(&arguments[start..]);
    let [.., first, second] = parts[..] else {
        return None;
    };
    // A colour is one thing and a share another; a calculation is neither written nor left out.
    let share = |part: &[Item]| {
        part.last()
            .copied()
            .filter(is_share)
            .filter(|_| crate::value_text::behind(part, 0) + 1 == part.len())
    };
    let whole = |part: &[Item]| crate::value_text::behind(part, 0) == part.len();
    let shares = match (share(first), share(second)) {
        (Some(a), None) if whole(second) => [values.number(a)?.0, 100.0 - values.number(a)?.0],
        (None, Some(b)) if whole(first) => [100.0 - values.number(b)?.0, values.number(b)?.0],
        (Some(a), Some(b)) => [values.number(a)?.0, values.number(b)?.0],
        _ => return None,
    };
    let before = arguments.len() - first.len() - second.len() - 1;
    let mut items = arguments[..before].to_vec();
    for (i, part) in [first, second].into_iter().enumerate() {
        if i > 0 {
            items.push(Item::Comma);
        }
        items.extend(&part[..crate::value_text::behind(part, 0)]);
        if shares != [50.0, 50.0] {
            items.push(values.numeric(shares[i], Unit::Percent));
        }
    }
    Some(items)
}

/// Whether the function is one of colours, whose arguments are colours.
pub fn is_of_colors(function: Keyword) -> bool {
    matches!(
        function,
        kw::RGB
            | kw::HSL
            | kw::HWB
            | kw::LAB
            | kw::LCH
            | kw::OKLAB
            | kw::OKLCH
            | kw::COLOR
            | kw::ALPHA
            | kw::COLOR_MIX
            | kw::LIGHT_DARK
            | kw::CONTRAST_COLOR
    )
}

/// The colour that the arguments of a function named `srgb` are: see `simplified`.
pub fn rounded(arguments: &[Item], values: &Values) -> [u8; 4] {
    let mut color = [0, 0, 0, 255];
    let numbers = arguments.iter().filter_map(|item| values.number(*item));
    for (to, (value, _)) in color.iter_mut().zip(numbers) {
        *to = (value.clamp(0.0, 1.0) as f32 * 255.0).round() as u8;
    }
    color
}

/// §8.1 Converting HWB Colors to sRGB.
pub fn hwb_to_rgb(hue: f64, white: f64, black: f64) -> [f64; 3] {
    if white + black >= 1.0 {
        return [white / (white + black); 3];
    }
    hsl_to_rgb(hue, 1.0, 0.5).map(|v| v * (1.0 - white - black) + white)
}

/// §7.1 Converting HSL Colors to sRGB.
pub fn hsl_to_rgb(hue: f64, saturation: f64, lightness: f64) -> [f64; 3] {
    let hue = hue.rem_euclid(360.0);
    [0.0, 8.0, 4.0].map(|n| {
        let k = (n + hue / 30.0) % 12.0;
        let a = saturation * lightness.min(1.0 - lightness);
        lightness - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    })
}

/// cssom-1 §6.7.2: an sRGB colour of the old forms.
pub fn write([r, g, b, a]: [u8; 4], to: &mut String) {
    use std::fmt::Write;
    if a == 255 {
        return write!(to, "rgb({r}, {g}, {b})").expect("a String takes all");
    }
    write!(to, "rgba({r}, {g}, {b}, ").expect("a String takes all");
    // Two decimals where they are that alpha again, or three.
    let short = (f64::from(a) / 2.55).round() / 100.0;
    let long = (f64::from(a) / 0.255).round() / 1000.0;
    let is = (short * 255.0).round() as u8 == a;
    crate::numeric::write(if is { short } else { long }, to);
    to.push(')');
}
