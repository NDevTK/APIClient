//! Which of a text's characters ask for a colour font: the tokens of Google's emoji-segmenter 0.4.0
//! (emoji_presentation_scanner.rl), whose grammar over UTS #51's classes Blink's SymbolsIterator splits a text by, the longest one
//! first.

use std::sync::OnceLock;

use renderer_unicode::{Property, property};

/// How a token is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text = 0,
    Emoji = 1,
    /// By a variation selector, which a font without colour does not answer.
    EmojiSelected = 2,
    TextSelected = 3,
}

/// Set in the first character of a token beside its kind.
pub const BEGINS: u8 = 0x80;

/// The scanner's categories, as Blink's GetEmojiSegmentationCategory gives them. The ones it needs no word for are None.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    KeycapBase,
    ModifierBase,
    /// UTS #51's Emoji_Presentation: shown as an emoji by itself.
    Presented,
    /// Any other emoji, a code point kept for one included.
    Shown,
    Modifier,
    Regional,
    Keycap,
    Circle,
    Joiner,
    TextSelector,
    EmojiSelector,
    TagBase,
    Tag,
    TagEnd,
}

/// The classes that are sets of Unicode's, each range with its class, in order.
fn sets() -> &'static [(u32, u32, Class)] {
    static SETS: OnceLock<Vec<(u32, u32, Class)>> = OnceLock::new();
    SETS.get_or_init(|| {
        let mut ranges: Vec<(u32, u32, Class)> = Vec::new();
        let mut of = |name, class| {
            let Some(Property::Set(set)) = property(None, name) else {
                panic!("{name} is a set of code points")
            };
            /* Each set after the first adds what none before it has. */
            for (first, last) in set.ranges() {
                for c in first..=last {
                    match ranges.binary_search_by_key(&c, |r| r.0) {
                        Ok(_) => (),
                        Err(at) => ranges.insert(at, (c, c, class)),
                    }
                }
            }
        };
        of("Emoji_Modifier_Base", Class::ModifierBase);
        of("Emoji_Presentation", Class::Presented);
        of("Emoji", Class::Shown);
        of("Extended_Pictographic", Class::Shown);
        ranges.dedup_by(|next, last| {
            let joins = next.2 == last.2 && next.0 == last.1 + 1;
            if joins {
                last.1 = next.1;
            }
            joins
        });
        ranges
    })
}

fn class(c: u32) -> Option<Class> {
    Some(match c {
        0x23 | 0x2a | 0x30..=0x39 => Class::KeycapBase,
        0..=0x7f => return None,
        0x20e3 => Class::Keycap,
        0x20e0 => Class::Circle,
        0x200d => Class::Joiner,
        0xfe0e => Class::TextSelector,
        0xfe0f => Class::EmojiSelector,
        0x1f3f4 => Class::TagBase,
        0xe0030..=0xe0039 | 0xe0061..=0xe007a => Class::Tag,
        0xe007f => Class::TagEnd,
        0x1f3fb..=0x1f3ff => Class::Modifier,
        0x1f1e6..=0x1f1ff => Class::Regional,
        _ => {
            let sets = sets();
            let after = sets.partition_point(|r| r.0 <= c);
            let range = sets[..after].last().filter(|r| c <= r.1)?;
            range.2
        }
    })
}

/// The token that begins where `text` answers a character's place from: its length and kind.
fn token(text: impl Fn(usize) -> Option<u32>) -> (usize, Kind) {
    use Class::*;
    let at = |i| text(i).and_then(class);
    let any = |i| {
        matches!(
            at(i),
            Some(KeycapBase | ModifierBase | Presented | Shown | TagBase)
        )
    };
    let Some(first) = at(0) else {
        return (1, Kind::Text);
    };
    if first == Regional && at(1) == Some(Regional) {
        return (2, Kind::Emoji);
    }
    if !any(0) {
        return (1, Kind::Text);
    }
    match (first, at(1), at(2)) {
        (KeycapBase, Some(TextSelector), Some(Keycap)) => return (3, Kind::TextSelected),
        (_, Some(TextSelector), _) => return (2, Kind::TextSelected),
        (KeycapBase, Some(EmojiSelector), Some(Keycap)) => return (3, Kind::EmojiSelected),
        (_, Some(Circle), _) => return (2, Kind::Emoji),
        (TagBase, Some(Tag), _) => {
            let tags = (1..).take_while(|&i| at(i) == Some(Tag)).count();
            if at(1 + tags) == Some(TagEnd) {
                return (2 + tags, Kind::Emoji);
            }
        }
        _ => (),
    }
    let element = |i| match (at(i), at(i + 1)) {
        (_, Some(EmojiSelector)) | (Some(ModifierBase), Some(Modifier)) => 2,
        _ => 1,
    };
    let one = element(0);
    let mut len = one;
    while at(len) == Some(Joiner) && any(len + 1) {
        len += 1 + element(len + 1);
    }
    let kind = match (len > one, at(1)) {
        (true, _) => Kind::Emoji,
        (_, Some(EmojiSelector)) => Kind::EmojiSelected,
        _ if one == 2 || matches!(first, Presented | ModifierBase | TagBase) => Kind::Emoji,
        _ => Kind::Text,
    };
    (len, kind)
}

/// The kind of each character of the text whose `i`th is `text(i)`, from the token at `from` on, to the first token that begins
/// `most` or more further.
pub fn segment(text: impl Fn(usize) -> Option<u32>, from: usize, most: usize) -> Vec<u8> {
    let mut kinds = Vec::new();
    while kinds.len() < most && text(from + kinds.len()).is_some() {
        let at = from + kinds.len();
        let (len, kind) = token(|i| text(at + i));
        kinds.push(kind as u8 | BEGINS);
        kinds.extend(std::iter::repeat_n(kind as u8, len - 1));
    }
    kinds
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How the text splits, each token's length and kind.
    fn split(text: &str) -> Vec<(usize, Kind)> {
        let text: Vec<u32> = text.chars().map(u32::from).collect();
        let mut at = 0;
        std::iter::from_fn(|| {
            let next = (at < text.len()).then(|| token(|i| text.get(at + i).copied()))?;
            at += next.0;
            Some(next)
        })
        .collect()
    }

    /// As Chrome 159.0.8154.112 draws them in a serif, an emoji being as wide as Noto Color Emoji's.
    #[test]
    fn as_chrome_draws() {
        use Kind::*;
        let one = |text: &str, kind| {
            assert_eq!(split(text), [(text.chars().count(), kind)], "{text:?}");
        };
        for text in [
            "\u{2b50}",
            "\u{261d}",
            "\u{1f44d}",
            "\u{1f3f4}",
            "\u{1f1eb}\u{1f1f7}",
            "\u{1f44d}\u{1f3fd}",
            "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
            "\u{2764}\u{200d}\u{1f525}",
            "\u{2764}\u{fe0f}\u{200d}\u{1f525}",
            "\u{1f3f4}\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}",
            "\u{1f44d}\u{20e0}",
        ] {
            one(text, Emoji);
        }
        for text in [
            "\u{2600}\u{fe0f}",
            "1\u{fe0f}",
            "1\u{fe0f}\u{20e3}",
            "\u{a9}\u{fe0f}",
        ] {
            one(text, EmojiSelected);
        }
        for text in ["\u{1f44d}\u{fe0e}", "1\u{fe0e}\u{20e3}"] {
            one(text, TextSelected);
        }
        for text in [
            "\u{2600}",
            "\u{1f3fd}",
            "\u{1f1eb}",
            "1",
            "a",
            "\u{fe0f}",
            "\u{a9}",
            "\u{1fa7f}",
        ] {
            one(text, Text);
        }
        assert_eq!(split("1\u{20e3}"), [(1, Text), (1, Text)]);
        assert_eq!(split("\u{2600}\u{1f3fd}"), [(1, Text), (1, Text)]);
        assert_eq!(
            split("\u{1f44d}\u{200d}a"),
            [(1, Emoji), (1, Text), (1, Text)]
        );
        assert_eq!(
            split("\u{1f3f4}\u{e0067}a"),
            [(1, Emoji), (1, Text), (1, Text)]
        );
        let flags = "\u{1f1eb}\u{1f1f7}\u{1f1eb}";
        assert_eq!(split(flags), [(2, Emoji), (1, Text)]);
    }

    /// The same in parts as at once.
    #[test]
    fn in_parts() {
        let text: Vec<u32> = "a\u{1f44d}\u{1f3fd}\u{1f1eb}\u{1f1f7}\u{2600}\u{fe0f}b"
            .chars()
            .map(u32::from)
            .collect();
        let whole = |most| {
            let mut kinds = Vec::new();
            while kinds.len() < text.len() {
                kinds.extend(segment(|i| text.get(i).copied(), kinds.len(), most));
            }
            kinds
        };
        assert_eq!(whole(1), [0x80, 0x81, 1, 0x81, 1, 0x82, 2, 0x80]);
        assert_eq!(whole(usize::MAX), whole(1));
    }
}
