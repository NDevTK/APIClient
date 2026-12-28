//! Where a person's words stand in what is seen of a page, as Blink's FindBuffer has it: over the edges of inline boxes and not over those of
//! blocks, whatever the case of the letters and the marks on them.
//!
//! Two texts are one here where the root collation of UTS #10 has them equal at its first level, by the characters' compatibility
//! decompositions instead of its table. Residual. Not covered: what only the table has as equal or as nothing, such as `ø` and `o`, or a
//! control among letters. The next diff builds: the table's first level, for Intl.Collator too. Absence shows as: a search for `soren` that
//! does not come to `Søren`.

use crate::caret_flow::{Flow, Place, Walk};
use renderer_dom::node::Node;
use renderer_heap::Ref;
use unicode::normal::{Form, class, normalized};

const OBJECT: u32 = 0xFFFC;

/// A text as it is compared, each character with the units that it stands for.
#[derive(Default)]
struct Folded {
    chars: Vec<u32>,
    from: Vec<[u32; 2]>,
}

/// The marks that make another letter of a kana. That is a number behind those of all characters, for each of the two.
const VOICED: [u32; 2] = [0x3099, 0x309A];
const APART: u32 = 0x11_0000;

/// The characters that one is looked for by, or none for one that nobody sees.
fn folded(c: u32, into: &mut Vec<u32>) {
    match c {
        // Below this only the letters are other than they stand.
        0..0x80 => return into.push(u32::from((c as u8).to_ascii_lowercase())),
        0xAD | 0x200B..=0x200F | 0x2060 | 0xFEFF => return,
        0x2018..=0x201B | 0x5F3 => return into.push('\''.into()),
        0x201C..=0x201F | 0x5F4 => return into.push('"'.into()),
        _ => {}
    }
    for c in normalized([c], Form::Nfkd) {
        if class(c) != 0 && !VOICED.contains(&c) {
            continue;
        }
        match c {
            0xDF => into.extend([u32::from('s'); 2]),
            // Katakana as Hiragana.
            0x30A1..=0x30F6 => into.push(c - 0x60),
            _ => match char::from_u32(c) {
                Some(c) => into.extend(c.to_lowercase().map(u32::from)),
                None => into.push(c),
            },
        }
    }
}

impl Folded {
    fn new(units: &[u16]) -> Folded {
        let (mut all, mut at) = (Folded::default(), 0);
        let mut of = Vec::new();
        for c in char::decode_utf16(units.iter().copied()) {
            let (c, size) = match c {
                Ok(c) => (u32::from(c), c.len_utf16() as u32),
                Err(half) => (half.unpaired_surrogate().into(), 1),
            };
            of.clear();
            folded(c, &mut of);
            let place = [at, at + size];
            // A mark belongs to the letter that it is on.
            if let ([], Some(last)) = (&of[..], all.from.last_mut()) {
                last[1] = place[1];
            }
            for c in &of {
                let voiced = VOICED.iter().position(|mark| mark == c);
                match (voiced, all.chars.last_mut().zip(all.from.last_mut())) {
                    (Some(which), Some((letter, from))) if *letter < APART => {
                        *letter += APART * (which as u32 + 1);
                        from[1] = place[1];
                    }
                    _ => {
                        all.chars.push(*c);
                        all.from.push(place);
                    }
                }
            }
            at += size;
        }
        all
    }
}

/// What is looked for.
pub struct Needle {
    chars: Vec<u32>,
    /// How much of its beginning also ends each part of it from the beginning on: the failure function of Knuth, Morris and Pratt.
    again: Vec<usize>,
}

impl Needle {
    /// None for a text that has nothing to look for.
    pub fn new(units: &[u16]) -> Option<Needle> {
        let chars = Folded::new(units).chars;
        let mut again = vec![0; chars.len()];
        let mut had = 0;
        for at in 1..chars.len() {
            while had > 0 && chars[at] != chars[had] {
                had = again[had - 1];
            }
            had += usize::from(chars[at] == chars[had]);
            again[at] = had;
        }
        (!chars.is_empty()).then_some(Needle { chars, again })
    }

    /// From where to where it stands in a text, each behind the one before.
    pub fn find(&self, units: &[u16]) -> Vec<[u32; 2]> {
        let text = Folded::new(units);
        let (mut all, mut had) = (Vec::new(), 0);
        for (at, c) in text.chars.iter().enumerate() {
            while had > 0 && (had == self.chars.len() || *c != self.chars[had]) {
                had = self.again[had - 1];
            }
            had += usize::from(*c == self.chars[had]);
            if had < self.chars.len() {
                continue;
            }
            // Not in a part of one character.
            let first = at + 1 - had;
            let begins = first == 0 || text.from[first - 1] != text.from[first];
            if begins && text.from.get(at + 1) != Some(&text.from[at]) {
                all.push([text.from[first][0], text.from[at][1]]);
                had = 0;
            }
        }
        all
    }
}

/// One place where it stands, by its parts in the nodes and fields that it goes through: from which unit of each to which.
pub type Match = Vec<(Ref<Node>, [u32; 2])>;

impl Walk<'_> {
    /// Where the words stand in a flow and in the fields that lie in it, in order.
    pub fn finds(&mut self, needle: &Needle, flow: &Flow<'_>) -> Vec<Match> {
        self.work += flow.units.len() as u64;
        let own = needle.find(&flow.units).into_iter();
        let mut all: Vec<(u32, Match)> = own
            .map(|[from, to]| (from, flow.nodes(self.laid, [from, to])))
            .collect();
        for (at, unit) in flow.units.iter().enumerate() {
            if u32::from(*unit) != OBJECT {
                continue;
            }
            let field = flow.boxed(at as u32);
            let lined = field.and_then(|field| self.laid.field_lines(field));
            let Some((field, lined)) = field.zip(lined) else {
                continue;
            };
            self.work += lined.inline.units.len() as u64;
            let own = needle.find(&lined.inline.units).into_iter();
            all.extend(own.map(|part| (at as u32, vec![(field, part)])));
        }
        all.sort_by_key(|(at, _)| *at);
        all.into_iter().map(|(_, of)| of).collect()
    }
}

/// The first unit of a part of a match, as a place, and the one behind its last.
pub fn places((r, [from, to]): (Ref<Node>, [u32; 2]), is_field: bool) -> [Place; 2] {
    [from, to].map(|at| match is_field {
        true => Place::Field(r, at),
        false => Place::Tree((r, at)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(text: &str, needle: &str) -> Vec<String> {
        let units: Vec<u16> = text.encode_utf16().collect();
        let needle: Vec<u16> = needle.encode_utf16().collect();
        let found = Needle::new(&needle).map_or(Vec::new(), |of| of.find(&units));
        let of = |[from, to]: [u32; 2]| String::from_utf16(&units[from as usize..to as usize]);
        found.into_iter().map(|part| of(part).unwrap()).collect()
    }

    /// Chrome 159 for each, by `window.find()`.
    #[test]
    fn letters_are_the_same_whatever_their_case_and_marks() {
        assert_eq!(find("One word and one Ône", "one"), ["One", "one", "Ône"]);
        assert_eq!(find("O\u{302}ne", "ON"), ["O\u{302}n"]);
        assert_eq!(find("aﬁn", "fi"), ["ﬁ"]);
        assert!(find("aﬁn", "f").is_empty());
        assert_eq!(find("Straße", "strasse"), ["Straße"]);
        assert_eq!(find("a\u{a0}b it\u{2019}s", "a b"), ["a\u{a0}b"]);
        assert_eq!(find("it\u{2019}s so\u{ad}ft", "it's"), ["it\u{2019}s"]);
        assert_eq!(find("so\u{ad}ft", "soft"), ["so\u{ad}ft"]);
        assert_eq!(find("カが", "か"), ["カ"]);
        assert_eq!(find("カが", "カ\u{3099}"), ["が"]);
        assert_eq!(find("😀x😀", "😀"), ["😀", "😀"]);
        assert!(find("abc", "").is_empty() && find("", "a").is_empty());
    }

    #[test]
    fn each_begins_behind_the_one_before() {
        assert_eq!(find("aaaa", "aa").len(), 2);
        assert_eq!(find("mañana", "ñ"), ["ñ", "n"]);
        assert_eq!(find("ab", "a\u{200b}b"), ["ab"]);
        assert!(find("a b", "a  b").is_empty());
        assert_eq!(find("ababcababd", "ababd"), ["ababd"]);
        assert_eq!(find("aabaabaac", "aabaac"), ["aabaac"]);
    }
}
