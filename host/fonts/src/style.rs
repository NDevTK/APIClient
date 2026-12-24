//! How a font looks, in Skia's terms, and what fontconfig's scales are of them (SkFontMgr_fontconfig.cpp).

/// SkFontStyle: a CSS weight of 1 to 1000, a width of 1 to 9 and a slant of 0 to 2, which are upright, italic and oblique.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    pub weight: i32,
    pub width: i32,
    pub slant: i32,
}

/// Skia's weightRanges: fontconfig's FC_WEIGHT_* and the CSS weight of each.
pub const WEIGHTS: [(f32, f32); 12] = [
    (0.0, 100.0),
    (40.0, 200.0),
    (50.0, 300.0),
    (55.0, 350.0),
    (75.0, 380.0),
    (80.0, 400.0),
    (100.0, 500.0),
    (180.0, 600.0),
    (200.0, 700.0),
    (205.0, 800.0),
    (210.0, 900.0),
    (215.0, 1000.0),
];

/// Its widthRanges: FC_WIDTH_* and SkFontStyle's nine widths.
pub const WIDTHS: [(f32, f32); 9] = [
    (50.0, 1.0),
    (63.0, 2.0),
    (75.0, 3.0),
    (87.0, 4.0),
    (100.0, 5.0),
    (113.0, 6.0),
    (125.0, 7.0),
    (150.0, 8.0),
    (200.0, 9.0),
];

/// Its FC_SLANT_* of the three slants.
pub const SLANTS: [i32; 3] = [0, 100, 110];

/// Skia's map_ranges, whose map_range answers an int: linear between two rows of `ranges`, and its ends past them.
pub fn map_ranges(v: f32, ranges: impl Iterator<Item = (f32, f32)>) -> i32 {
    let mut low: Option<(f32, f32)> = None;
    for (at, to) in ranges {
        if v < at {
            return match low {
                None => to as i32,
                Some((a, b)) => (b + (v - a) * (to - b) / (at - a)) as i32,
            };
        }
        low = Some((at, to));
    }
    low.expect("a range has rows").1 as i32
}

/// The CSS weight or width of one of fontconfig's. FcPatternGetInteger answers a double as an integer, so one between two of
/// fontconfig's is cut to the one below.
fn of_fontconfig(v: Option<f64>, none: i32, rows: &[(f32, f32)]) -> i32 {
    let v = v.map_or(none, |v| v as i32);
    map_ranges(v as f32, rows.iter().copied())
}

impl Style {
    /// Of fontconfig's numbers, a regular one for what is not said.
    pub fn of_fontconfig(weight: Option<f64>, width: Option<f64>, slant: i32) -> Style {
        Style {
            weight: of_fontconfig(weight, 80, &WEIGHTS).clamp(1, 1000),
            width: of_fontconfig(width, 100, &WIDTHS).clamp(1, 9),
            slant: SLANTS.iter().position(|&s| s == slant).unwrap_or(0) as i32,
        }
    }
}
