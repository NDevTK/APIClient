//! Which characters choose no face: those that stand in the face of the one before them, and those that show nothing.

/// Whether a character is drawn with the one before it: what UAX #29 calls Extend, and the joiners and selectors of emoji.
///
/// Residual. Not covered: marks beyond these ranges, which `unicode` has no table of yet. The next diff builds: its table of
/// Grapheme_Cluster_Break. Absence shows as: a vowel sign of an Indian script in another face than its letter.
pub fn goes_on(c: char) -> bool {
    matches!(u32::from(c),
        0x0300..=0x036F | 0x0483..=0x0489 | 0x0591..=0x05BD | 0x064B..=0x065F | 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E
        | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x200D | 0x20D0..=0x20FF | 0x302A..=0x302F | 0x3099 | 0x309A | 0xFE00..=0xFE0F
        | 0xFE20..=0xFE2F | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F | 0xE0100..=0xE01EF)
}

/// Whether a face is looked for that has it. The others show nothing in any face: css-text-3 §4.1.
pub fn is_drawn(c: char) -> bool {
    !(c.is_control()
        || c.is_whitespace()
        || matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}'))
}
