//! The families that Chrome 159.0.8154.112 names on macOS (chrome/app/resources/locale_settings_mac.grd), and for a character those that
//! macOS comes with for its script, where Chrome asks Core Text (font_cache_mac.mm's GetSubstituteFont).

use apiclient_messages::fonts::Generic;

use crate::families::{Han, IsThere, System, is_of};

pub static SYSTEM: System = System {
    generic,
    emoji: &["Apple Color Emoji"],
    character,
};

fn generic(kind: Generic) -> &'static [&'static str] {
    match kind {
        Generic::Standard | Generic::Serif => &["Times", "Times New Roman"],
        Generic::SansSerif => &["Helvetica", "Arial"],
        Generic::Monospace => &["Menlo"],
        Generic::Cursive => &["Apple Chancery"],
        Generic::Fantasy => &["Papyrus"],
        Generic::Math => &["STIX Two Math"],
        // The system's own font by the names that its file has had.
        Generic::SystemUi => &["System Font", ".SF NS", ".SF NS Text", "Helvetica Neue"],
    }
}

/// The families that macOS has for a script (Apple's list of the fonts included with macOS).
#[rustfmt::skip]
pub const SCRIPTS: &[(&str, &[&str])] = &[
    ("Latin", &["Helvetica", "Lucida Grande"]),
    ("Greek", &["Helvetica", "Lucida Grande"]),
    ("Cyrillic", &["Helvetica", "Lucida Grande"]),
    ("Arabic", &["Geeza Pro", "Al Nile"]),
    ("Hebrew", &["Lucida Grande", "Arial Hebrew"]),
    ("Armenian", &["Mshtakan"]),
    ("Georgian", &["Helvetica Neue", "Arial Unicode MS"]),
    ("Thai", &["Thonburi"]),
    ("Lao", &["Lao Sangam MN"]),
    ("Khmer", &["Khmer Sangam MN"]),
    ("Myanmar", &["Myanmar Sangam MN"]),
    ("Tibetan", &["Kailasa"]),
    ("Devanagari", &["Kohinoor Devanagari", "Devanagari Sangam MN"]),
    ("Bengali", &["Kohinoor Bangla", "Bangla Sangam MN"]),
    ("Gurmukhi", &["Gurmukhi Sangam MN", "Gurmukhi MN"]),
    ("Gujarati", &["Kohinoor Gujarati", "Gujarati Sangam MN"]),
    ("Oriya", &["Oriya Sangam MN"]),
    ("Tamil", &["Tamil Sangam MN"]),
    ("Telugu", &["Kohinoor Telugu", "Telugu Sangam MN"]),
    ("Kannada", &["Noto Sans Kannada", "Kannada Sangam MN"]),
    ("Malayalam", &["Malayalam Sangam MN"]),
    ("Sinhala", &["Sinhala Sangam MN"]),
    ("Ethiopic", &["Kefa"]),
    ("Cherokee", &["Galvji", "Plantagenet Cherokee"]),
    ("Canadian_Aboriginal", &["Euphemia UCAS"]),
    ("Hangul", &["Apple SD Gothic Neo"]),
    ("Hiragana", &["Hiragino Sans", "Hiragino Kaku Gothic ProN"]),
    ("Katakana", &["Hiragino Sans", "Hiragino Kaku Gothic ProN"]),
    ("Bopomofo", &["PingFang TC", "Heiti TC"]),
];

fn character(character: u32, language: &str, _: IsThere<'_>) -> Vec<&'static str> {
    let is_han = matches!(character, 0x3000..=0x303F | 0x3200..=0x33FF | 0xFE30..=0xFE4F | 0xFF01..=0xFF5E)
        || is_of("Han", character);
    let named: &[&str] = match Han::of(language) {
        _ if !is_han => {
            let row = SCRIPTS.iter().find(|(script, _)| is_of(script, character));
            row.map_or(&[], |(_, families)| *families)
        }
        Han::Simplified => &["PingFang SC", "Heiti SC", "Songti SC"],
        Han::Traditional => &["PingFang TC", "Heiti TC", "Songti TC"],
        Han::Japanese => &["Hiragino Sans", "Hiragino Kaku Gothic ProN"],
        Han::Korean => &["Apple SD Gothic Neo"],
    };
    let mut families = named.to_vec();
    families.extend(["Apple Symbols", "STIX Two Math", "Arial Unicode MS"]);
    families
}
