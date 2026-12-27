//! What of a text is of one face and one script: its clusters, which no face takes apart, as Blink's RunSegmenter and HarfBuzzShaper cut it.

use crate::emoji::{self, token};
use fonts::Face;
use std::ops::Range;
use unicode::bidi::bracket;
use unicode::character::{Script, category, script, scripts};
use unicode::normal::composed;

pub use emoji::Kind as Sort;

pub struct Cluster {
    pub text: Vec<char>,
    pub sort: Sort,
    pub script: Script,
    /// Its units of the text.
    pub start: usize,
    pub end: usize,
}

/// Whether a character is drawn with the one before it.
fn goes_on(c: char) -> bool {
    let c = u32::from(c);
    c >= 0x300
        && (category(c).is_mark()
            || matches!(c, 0x1160..=0x11FF | 0xD7B0..=0xD7FF)
            || matches!(c, 0x200C | 0x200D | 0xFF9E | 0xFF9F | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F))
}

/// Whether a face is looked for that has it. The others show nothing in any face: css-text-3 §4.1.
pub fn is_drawn(c: char) -> bool {
    !(c.is_control()
        || c.is_whitespace()
        || matches!(c, '\u{AD}' | '\u{34F}' | '\u{61C}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{E0000}'..='\u{E0FFF}'))
}

/// Whether a face has each character of a cluster, or one that a letter and its mark become.
pub fn has_all(face: &Face, cluster: &[char]) -> bool {
    let mut last = u32::from(cluster[0]);
    cluster[1..].iter().all(|c| {
        if face.glyph(*c).is_some() {
            return true;
        }
        let one = composed(last, u32::from(*c)).and_then(char::from_u32);
        let one = one.filter(|one| face.glyph(*one).is_some());
        last = one.map_or(last, u32::from);
        one.is_some()
    })
}

/// The units of a text as a face is asked for them: every space is one, and other controls show nothing.
pub fn shown(units: &[u16]) -> Vec<u16> {
    let one = |unit: &u16| match unit {
        0x09..=0x0D => 0x20,
        0..=0x1F | 0x7F..=0x9F => 0x200B,
        unit => *unit,
    };
    units.iter().map(one).collect()
}

/// The clusters of a range of a text.
pub fn clusters(units: &[u16], range: Range<usize>) -> Vec<Cluster> {
    let read = |units: &[u16]| {
        let all = char::decode_utf16(units.iter().copied());
        all.map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect::<Vec<_>>()
    };
    let text = read(&units[range.clone()]);
    let mut of = Scripts::before(&units[..range.start]);
    let mut clusters: Vec<Cluster> = Vec::new();
    let (mut at, mut start) = (0, range.start);
    while at < text.len() {
        let (mut count, sort) =
            match text[at] < '\u{7F}' && text.get(at + 1).is_none_or(|c| *c < '\u{7F}') {
                true => (1, Sort::Text),
                false => token(|i| text.get(at + i).map(|c| u32::from(*c))),
            };
        count += text[at + count..]
            .iter()
            .take_while(|c| goes_on(**c))
            .count();
        let own = text[at..at + count].to_vec();
        let end = start + own.iter().map(|c| c.len_utf16()).sum::<usize>();
        let script = of.next(&own);
        clusters.push(Cluster {
            text: own,
            sort,
            script,
            start,
            end,
        });
        (at, start) = (at + count, end);
    }
    // What stands before the first letter is of its script.
    let shared = clusters
        .iter()
        .take_while(|cluster| cluster.script.is_shared())
        .count();
    let first = clusters.get(shared).map(|cluster| cluster.script);
    let first = first.or_else(|| first_script(&units[range.end..]));
    if let Some(first) = first {
        for cluster in &mut clusters[..shared] {
            cluster.script = first;
        }
    }
    clusters
}

/// The width of each ligature's glyph shared among its letters, as Blink places a caret in it.
///
/// `is_first` says of which units there is a glyph.
pub fn share(units: &[u16], is_first: &[bool], widths: &mut [f32]) {
    let mut start = 0;
    while start < units.len() {
        let rest = is_first[start + 1..].iter().position(|first| *first);
        let end = rest.map_or(units.len(), |rest| start + 1 + rest);
        if end - start > 1 && is_first[start] {
            let letters = clusters(units, start..end);
            let one = widths[start] / letters.len() as f32;
            letters.iter().for_each(|letter| widths[letter.start] = one);
        }
        start = end;
    }
}

/// How far a text is read for the script of what has none, and for the forms of its letters.
pub const NEAR: usize = 64;

/// The script of the first letter near the beginning of a text.
fn first_script(units: &[u16]) -> Option<Script> {
    let near = &units[..units.len().min(NEAR)];
    let mut all = char::decode_utf16(near.iter().copied()).flatten();
    all.find_map(|c| Some(script(c.into())).filter(|script| !script.is_shared()))
}

/// UAX #24 §5.1 Handling Characters with the Common Script Property and §5.2 Paired Punctuation.
struct Scripts {
    /// Those that the text may be of here: of a character with several each of them, until another one says which.
    now: Vec<Script>,
    /// The closing halves of the brackets that are open, each with its script.
    open: Vec<(u32, Script)>,
}

impl Scripts {
    fn before(units: &[u16]) -> Scripts {
        let near = &units[units.len().saturating_sub(NEAR)..];
        let mut last = None;
        for c in char::decode_utf16(near.iter().copied()).flatten() {
            let own = script(c.into());
            if !own.is_shared() {
                last = Some(own);
            }
        }
        Scripts {
            now: last.into_iter().collect(),
            open: Vec::new(),
        }
    }

    fn next(&mut self, cluster: &[char]) -> Script {
        let c = u32::from(cluster[0]);
        let own = script(c);
        let mut all: Vec<Script> = match scripts(c) {
            Some(all) => all.collect(),
            None => vec![own],
        };
        all.retain(|script| !script.is_shared());
        if !all.is_empty() {
            let both = self
                .now
                .iter()
                .copied()
                .filter(|script| all.contains(script));
            let both: Vec<Script> = both.collect();
            // One that is shared by some is of those that are there already.
            self.now = if both.is_empty() { all } else { both };
        }
        let now = self.now.first().copied().unwrap_or(own);
        // As many as Blink keeps.
        const MOST: usize = 32;
        match bracket(c) {
            Some((other, true)) => {
                if self.open.len() == MOST {
                    self.open.remove(0);
                }
                self.open.push((other, now));
                now
            }
            Some((_, false)) => {
                let at = self.open.iter().rposition(|(other, _)| *other == c);
                let Some(at) = at else {
                    return now;
                };
                let of = self.open[at].1;
                self.open.truncate(at);
                if !of.is_shared() {
                    self.now = vec![of];
                }
                of
            }
            None => now,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runs(text: &str) -> Vec<(String, &'static [u8; 4])> {
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut runs: Vec<(String, &'static [u8; 4])> = Vec::new();
        for cluster in clusters(&units, 0..units.len()) {
            let code = cluster.script.code();
            match runs.last_mut().filter(|last| last.1 == code) {
                Some(last) => last.0.extend(&cluster.text),
                None => runs.push((cluster.text.iter().collect(), code)),
            }
        }
        runs
    }

    #[test]
    fn what_has_no_script_is_of_what_is_beside_it() {
        let of = |text: &str, code: &'static [u8; 4]| (text.to_owned(), code);
        assert_eq!(runs("(1) a, b"), [of("(1) a, b", b"Latn")]);
        assert_eq!(
            runs("a (\u{5D0}) b"),
            [
                of("a (", b"Latn"),
                of("\u{5D0}", b"Hebr"),
                of(") b", b"Latn")
            ]
        );
        assert_eq!(runs("12 !"), [of("12 !", b"Zyyy")]);
        // A mark of prolonged sound is of both Japanese scripts.
        assert_eq!(runs("\u{30AB}\u{30FC}"), [of("\u{30AB}\u{30FC}", b"Kana")]);
    }

    #[test]
    fn a_range_is_as_it_is_in_the_whole() {
        let units: Vec<u16> = "\u{5D0} (1) a".encode_utf16().collect();
        let one = clusters(&units, 2..5);
        assert!(one.iter().all(|cluster| cluster.script.code() == b"Hebr"));
    }

    #[test]
    fn a_cluster_is_a_letter_with_its_marks_or_an_emoji() {
        let units: Vec<u16> = "e\u{301}\u{323}1\u{FE0F}\u{20E3}\u{1F468}\u{200D}\u{1F467}"
            .encode_utf16()
            .collect();
        let all = clusters(&units, 0..units.len());
        let all: Vec<_> = all
            .iter()
            .map(|one| (one.start, one.end, one.sort))
            .collect();
        assert_eq!(
            all,
            [
                (0, 3, Sort::Text),
                (3, 6, Sort::EmojiSelected),
                (6, 11, Sort::Emoji)
            ]
        );
    }
}
