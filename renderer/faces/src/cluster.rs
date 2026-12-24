//! Which characters choose no face: those that stand in the face of the one before them, and those that show nothing.

use unicode::Property;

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

/// Whether a character is shown as an emoji: UTS #51 §4.3 Emoji and Text Presentation Selectors, by the character behind it.
pub fn is_emoji(c: char, next: Option<char>) -> bool {
    const TEXT: char = '\u{FE0E}';
    const EMOJI: char = '\u{FE0F}';
    match next {
        Some(TEXT) => false,
        Some(EMOJI) => is("Emoji", c),
        // Most text has none of them: there is none below, and none between these two.
        _ if c < '\u{231A}' || ('\u{2B56}'..'\u{1F004}').contains(&c) => false,
        _ => is("Emoji_Presentation", c),
    }
}

fn is(property: &str, c: char) -> bool {
    let Some(Property::Set(set)) = unicode::property(None, property) else {
        panic!("Unicode has no property {property}");
    };
    let c = u32::from(c);
    set.ranges()
        .any(|(first, last)| (first..=last).contains(&c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emoji() {
        for (c, next, stated) in [
            ('\u{1F600}', None, true),
            ('\u{1F600}', Some('\u{FE0E}'), false),
            ('\u{2603}', None, false),
            ('\u{2603}', Some('\u{FE0F}'), true),
            ('1', Some('\u{FE0F}'), true),
            ('1', Some('2'), false),
            ('\u{4E00}', None, false),
        ] {
            assert_eq!(is_emoji(c, next), stated, "{c} {next:?}");
        }
        let none = (0..0x231A).chain(0x2B56..0x1_F004);
        assert!(
            !none
                .filter_map(char::from_u32)
                .any(|c| is("Emoji_Presentation", c))
        );
    }
}
