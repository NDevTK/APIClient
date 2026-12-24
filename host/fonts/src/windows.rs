//! The families that Chrome 159.0.8154.112 names on Windows: chrome/app/resources/locale_settings_win.grd for the generic ones, and for a
//! character the port of GetFallbackFamily (font_fallback_win.cc) and of the lists behind it (font_cache_skia_win.cc).

use apiclient_messages::fonts::Generic;

use crate::families::{Han, IsThere, System, is_of};

pub static SYSTEM: System = System {
    generic,
    emoji: &["Segoe UI Emoji", "Segoe UI Symbol"],
    character,
};

/// With Consolas for monospace, which Chrome takes where ClearType is on, as it is unless the person turned it off.
fn generic(kind: Generic) -> &'static [&'static str] {
    match kind {
        Generic::Standard | Generic::Serif => &["Times New Roman"],
        Generic::SansSerif => &["Arial"],
        Generic::Monospace => &["Consolas", "Courier New"],
        Generic::Cursive => &["Comic Sans MS"],
        Generic::Fantasy => &["Impact"],
        Generic::Math => &["Cambria Math"],
        Generic::SystemUi => &["Segoe UI"],
    }
}

/// InitializeScriptFontMap: the families of a script, of which the first that is there is taken.
#[rustfmt::skip]
pub const SCRIPTS: &[(&str, &[&str])] = &[
    ("Arabic", &["Tahoma", "Segoe UI"]),
    ("Armenian", &["Segoe UI", "Sylfaen"]),
    ("Bengali", &["Nirmala UI", "Vrinda"]),
    ("Brahmi", &["Segoe UI Historic"]),
    ("Braille", &["Segoe UI Symbol"]),
    ("Buginese", &["Leelawadee UI"]),
    ("Canadian_Aboriginal", &["Gadugi", "Euphemia"]),
    ("Carian", &["Segoe UI Historic"]),
    ("Cherokee", &["Gadugi", "Plantagenet"]),
    ("Coptic", &["Segoe UI Symbol"]),
    ("Cuneiform", &["Segoe UI Historic"]),
    ("Cypriot", &["Segoe UI Historic"]),
    ("Cyrillic", &["Times New Roman"]),
    ("Deseret", &["Segoe UI Symbol"]),
    ("Devanagari", &["Nirmala UI", "Mangal"]),
    ("Egyptian_Hieroglyphs", &["Segoe UI Historic"]),
    ("Ethiopic", &["Nyala", "Abyssinica SIL", "Ethiopia Jiret", "Visual Geez Unicode", "GF Zemen Unicode", "Ebrima"]),
    ("Georgian", &["Sylfaen", "Segoe UI"]),
    ("Glagolitic", &["Segoe UI Historic", "Segoe UI Symbol"]),
    ("Gothic", &["Segoe UI Historic", "Segoe UI Symbol"]),
    ("Greek", &["Times New Roman"]),
    ("Gujarati", &["Nirmala UI", "Shruti"]),
    ("Gurmukhi", &["Nirmala UI", "Raavi"]),
    ("Hangul", &["Noto Sans KR", "Noto Sans CJK KR", "Malgun Gothic", "Gulim"]),
    ("Hebrew", &["David", "Segoe UI"]),
    ("Hiragana", &["Noto Sans JP", "Noto Sans CJK JP", "Meiryo", "Yu Gothic", "MS PGothic", "Microsoft YaHei"]),
    ("Imperial_Aramaic", &["Segoe UI Historic"]),
    ("Inscriptional_Pahlavi", &["Segoe UI Historic"]),
    ("Inscriptional_Parthian", &["Segoe UI Historic"]),
    ("Javanese", &["Javanese Text"]),
    ("Kannada", &["Tunga", "Nirmala UI"]),
    ("Katakana", &["Noto Sans JP", "Noto Sans CJK JP", "Meiryo", "Yu Gothic", "MS PGothic", "Microsoft YaHei"]),
    ("Kharoshthi", &["Segoe UI Historic"]),
    ("Khmer", &["Leelawadee UI", "Khmer UI", "Khmer OS", "MoolBoran", "DaunPenh"]),
    ("Lao", &["Leelawadee UI", "Lao UI", "DokChampa", "Saysettha OT", "Phetsarath OT", "Code2000"]),
    ("Latin", &["Times New Roman"]),
    ("Lisu", &["Segoe UI"]),
    ("Lycian", &["Segoe UI Historic"]),
    ("Lydian", &["Segoe UI Historic"]),
    ("Malayalam", &["Nirmala UI", "Kartika"]),
    ("Meetei_Mayek", &["Nirmala UI"]),
    ("Meroitic_Cursive", &["Segoe UI Historic", "Segoe UI Symbol"]),
    ("Mongolian", &["Mongolian Baiti"]),
    ("Myanmar", &["Myanmar Text", "Padauk", "Parabaik", "Myanmar3", "Code2000"]),
    ("New_Tai_Lue", &["Microsoft New Tai Lue"]),
    ("Nko", &["Ebrima"]),
    ("Ogham", &["Segoe UI Historic", "Segoe UI Symbol"]),
    ("Ol_Chiki", &["Nirmala UI"]),
    ("Old_Italic", &["Segoe UI Historic", "Segoe UI Symbol"]),
    ("Old_Persian", &["Segoe UI Historic"]),
    ("Old_South_Arabian", &["Segoe UI Historic"]),
    ("Oriya", &["Kalinga", "ori1Uni", "Lohit Oriya", "Nirmala UI"]),
    ("Old_Turkic", &["Segoe UI Historic", "Segoe UI Symbol"]),
    ("Osmanya", &["Ebrima"]),
    ("Phags_Pa", &["Microsoft PhagsPa"]),
    ("Runic", &["Segoe UI Historic", "Segoe UI Symbol"]),
    ("Shavian", &["Segoe UI Historic"]),
    ("Sinhala", &["Iskoola Pota", "AksharUnicode", "Nirmala UI"]),
    ("Sora_Sompeng", &["Nirmala UI"]),
    ("Syriac", &["Estrangelo Edessa", "Estrangelo Nisibin", "Code2000"]),
    ("Tai_Le", &["Microsoft Tai Le"]),
    ("Tamil", &["Nirmala UI", "Latha"]),
    ("Telugu", &["Nirmala UI", "Gautami"]),
    ("Thaana", &["MV Boli"]),
    ("Thai", &["Tahoma", "Leelawadee UI", "Leelawadee"]),
    ("Tibetan", &["Microsoft Himalaya", "Jomolhari", "Tibetan Machine Uni"]),
    ("Tifinagh", &["Ebrima"]),
    ("Bopomofo", &["Noto Sans TC", "Noto Sans CJK TC", "Microsoft JhengHei", "pmingli"]),
    ("Vai", &["Ebrima"]),
    ("Yi", &["Microsoft Yi Baiti", "Nuosu SIL", "Code2000"]),
];

fn han(of: Han) -> &'static [&'static str] {
    match of {
        Han::Simplified => &[
            "Noto Sans SC",
            "Noto Sans CJK SC",
            "Microsoft YaHei",
            "simsun",
        ],
        Han::Traditional => &[
            "Noto Sans TC",
            "Noto Sans CJK TC",
            "Microsoft JhengHei",
            "pmingli",
        ],
        Han::Japanese => &[
            "Noto Sans JP",
            "Noto Sans CJK JP",
            "Meiryo",
            "Yu Gothic",
            "MS PGothic",
            "Microsoft YaHei",
        ],
        Han::Korean => &["Noto Sans KR", "Noto Sans CJK KR", "Malgun Gothic", "Gulim"],
    }
}

/// GetFontBasedOnUnicodeBlock, for a text that asks for no emoji.
fn of_block(character: u32) -> Option<&'static [&'static str]> {
    Some(match character {
        // Emoticons and Enclosed Alphanumeric Supplement.
        0x1F600..=0x1F64F | 0x1F100..=0x1F1FF => &["Segoe UI Symbol", "Segoe UI Emoji"],
        // Playing Cards, Miscellaneous Symbols (and Arrows, and Pictographs), Transport and Map Symbols, Alchemical Symbols, Dingbats
        // and Gothic.
        0x1F0A0..=0x1F0FF
        | 0x2600..=0x26FF
        | 0x2B00..=0x2BFF
        | 0x1F300..=0x1F5FF
        | 0x1F680..=0x1F6FF
        | 0x1F700..=0x1F77F
        | 0x2700..=0x27BF
        | 0x10330..=0x1034F => &["Segoe UI Symbol"],
        // Arrows, Mathematical Operators, Miscellaneous Technical, Geometric Shapes, the mathematical symbols and the supplemental
        // arrows, the mathematical alphanumerics, Latin's and Arabic's, and Geometric Shapes Extended.
        0x2190..=0x21FF
        | 0x2200..=0x22FF
        | 0x2300..=0x23FF
        | 0x25A0..=0x25FF
        | 0x27C0..=0x27FF
        | 0x2900..=0x2AFF
        | 0x1D400..=0x1D7FF
        | 0x1EE00..=0x1EEFF
        | 0x1F780..=0x1F7FF => &["Cambria Math", "Segoe UI Symbol", "Code2000"],
        _ => return None,
    })
}

/// Whether the character is one of Han, or of no script and between them (GetScriptBasedOnUnicodeBlock).
fn is_han(character: u32) -> bool {
    matches!(character, 0x3000..=0x303F | 0x3200..=0x33FF | 0xFE30..=0xFE4F | 0xFF01..=0xFF5E)
        || is_of("Han", character)
}

fn character(character: u32, language: &str, is_there: IsThere<'_>) -> Vec<&'static str> {
    let is_han = is_han(character);
    let of_script = || match character {
        0x1_0000.. => None,
        _ if is_han => Some(han(Han::of(language))),
        _ => {
            let row = SCRIPTS.iter().find(|(script, _)| is_of(script, character));
            row.map(|(_, families)| *families)
        }
    };
    let first = |families: &'static [&'static str]| families.iter().find(|name| is_there(name));
    let named = of_block(character).and_then(first);
    let named = named.or_else(|| of_script().and_then(first));
    let last = match character {
        0x2_EBF0..=0x2_EE5F | 0x3_0000..=0x3_FFFF => "SimSun-ExtG",
        0x2_0000..=0x2_FFFF if Han::of(language) == Han::Traditional => "PMingLiU-ExtB",
        0x2_0000..=0x2_FFFF => "SimSun-ExtB",
        0x1_0000..=0x1_FFFF => "Code2001",
        _ => "Lucida Sans Unicode",
    };
    let mut families = vec![*named.unwrap_or(&last)];
    // Where that one does not have it, the ones of a wide coverage.
    families.extend(match is_han {
        true => CJK,
        false => COMMON,
    });
    families
}

/// kCjkFonts and kCommonFonts.
const CJK: &[&str] = &[
    "Arial Unicode MS",
    "MS PGothic",
    "SimSun",
    "Gulim",
    "PMingLiU",
    "WenQuanYi Zen Hei",
    "AR PL ShanHeiSun Uni",
    "AR PL ZenKai Uni",
    "Han Nom A",
    "Code2000",
];
const COMMON: &[&str] = &[
    "Tahoma",
    "Arial Unicode MS",
    "Lucida Sans Unicode",
    "Microsoft Sans Serif",
    "Palatino Linotype",
    "DejaVu Serif",
    "FreeSerif",
    "FreeSans",
    "Gentium",
    "GentiumAlt",
    "MS PGothic",
    "SimSun",
    "Gulim",
    "PMingLiU",
    "Code2000",
];
