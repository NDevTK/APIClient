//! The order of texts: UTS #10 Unicode Collation Algorithm with the root and the languages' orders of UTS #35 Part 5, as ICU applies
//! them. `collation.mjs` writes collation.bin.

use std::cmp::Ordering;
use unicode::normal::{Form, class, normalized};

const DATA: &[u8] = include_bytes!("collation.bin");

const fn word(at: usize) -> u32 {
    let at = 4 * at;
    u32::from_le_bytes([DATA[at], DATA[at + 1], DATA[at + 2], DATA[at + 3]])
}

/// The words of all behind the head.
const BODY: usize = 6;
const ROW: usize = BODY + word(1) as usize / 4;
const LIST: usize = 4 * BODY + word(2) as usize;
/// The highest primary of white space and punctuation.
const LAST_VARIABLE: u32 = word(4);
const ZERO: u32 = word(5);
const COMMON: [u32; 2] = [0x20 << 16, (2 << 16) << 2];
/// How many words a row has.
const FIELDS: usize = 14;
/// Bit 31 of a character whose value is a primary weight, with the common others.
const PLAIN: u32 = 1 << 31;

/// The mappings of the root, or those of an order that differ.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Table {
    row: usize,
}

/// A collation element: a primary weight, a secondary one, and a tertiary one with two bits that say whether it is a small letter's.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Element {
    primary: u32,
    secondary: u32,
    tertiary: u32,
}

impl Table {
    fn field(self, at: usize) -> usize {
        word(ROW + FIELDS * self.row + at) as usize
    }

    /// Where the words of a part begin.
    fn part(self, at: usize) -> usize {
        BODY + self.field(at) / 4
    }

    fn elements(self, value: u32, out: &mut Vec<Element>) {
        let (count, at) = (value >> 27, (value & 0x7FF_FFFF) as usize);
        for i in 0..count as usize {
            let at = self.part(7) + 3 * (at + i);
            out.push(Element {
                primary: word(at),
                secondary: word(at + 1),
                tertiary: word(at + 2),
            });
        }
    }

    /// The elements of a character.
    fn single(self, c: u32, out: &mut Vec<Element>) -> bool {
        let (from, count) = (self.part(2), self.field(0));
        let found = search(count, |i| (word(from + i) & !PLAIN).cmp(&c));
        let Some(i) = found else {
            return false;
        };
        let value = word(self.part(3) + i);
        if word(from + i) & PLAIN == 0 {
            self.elements(value, out);
        } else {
            out.push(Element {
                primary: value,
                secondary: COMMON[0],
                tertiary: COMMON[1],
            });
        }
        true
    }

    /// The characters of a text of several.
    fn several(self, i: usize) -> std::ops::Range<usize> {
        let (starts, texts) = (self.part(4), self.part(5));
        texts + word(starts + i) as usize..texts + word(starts + i + 1) as usize
    }

    fn compare(self, i: usize, with: &[u32]) -> Ordering {
        self.several(i).map(word).cmp(with.iter().copied())
    }

    /// The value of exactly this text of several characters.
    fn value(self, of: &[u32]) -> Option<u32> {
        let i = search(self.field(1), |i| self.compare(i, of))?;
        Some(word(self.part(6) + i))
    }

    /// Whether a text of several characters begins so.
    fn begins(self, with: &[u32]) -> bool {
        let count = self.field(1);
        let (mut from, mut to) = (0, count);
        while from < to {
            let middle = (from + to) / 2;
            match self.compare(middle, with) {
                Ordering::Less => from = middle + 1,
                _ => to = middle,
            }
        }
        from < count
            && self
                .several(from)
                .map(word)
                .take(with.len())
                .eq(with.iter().copied())
    }
}

fn search(count: usize, compare: impl Fn(usize) -> Ordering) -> Option<usize> {
    let (mut from, mut to) = (0, count);
    while from < to {
        let middle = (from + to) / 2;
        match compare(middle) {
            Ordering::Equal => return Some(middle),
            Ordering::Less => from = middle + 1,
            Ordering::Greater => to = middle,
        }
    }
    None
}

fn names() -> impl Iterator<Item = &'static str> {
    let text = std::str::from_utf8(&DATA[LIST..LIST + word(3) as usize]);
    text.expect("collation.mjs writes UTF-8").lines().skip(1)
}

/// ECMA-402 §10.4 Properties of Intl.Collator Instances: which differences count.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sensitivity {
    Base,
    Accent,
    Case,
    Variant,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CaseFirst {
    Upper,
    Lower,
    Neither,
}

#[derive(Clone, Debug)]
pub struct Collator {
    own: Option<Table>,
    pub sensitivity: Sensitivity,
    pub case_first: CaseFirst,
    pub is_numeric: bool,
    pub ignores_punctuation: bool,
    /// Whether accents are compared from the end.
    is_backwards: bool,
    has_case_level: bool,
    /// The primaries of the root from which on each segment lies, in the order that the language has them, and what is added there.
    segments: Vec<(u32, u32, u32)>,
    lost: Vec<u32>,
}

/// The type of a language's order that it has without being asked, by the locale's tag.
pub fn usual_type(tags: &[&str]) -> &'static str {
    let first = tags.iter().find_map(|tag| match *tag {
        "zh-Hant" => Some("stroke"),
        "zh" => Some("pinyin"),
        _ => None,
    });
    first.unwrap_or("standard")
}

/// Whether one of the tags, a locale and those above it, or the root has an order of the type.
pub fn has_type(tags: &[&str], kind: &str) -> bool {
    row(tags, kind).is_some()
}

fn row(tags: &[&str], kind: &str) -> Option<usize> {
    let find = |tag: &str| names().position(|name| name.split_once('/') == Some((tag, kind)));
    // Orders fall back to those of the language, whatever its script is.
    let language = tags.last().and_then(|tag| tag.split('-').next());
    let tags = tags.iter().copied().chain(language).chain([""]);
    tags.into_iter().find_map(find)
}

impl Collator {
    /// Of a locale, which comes with those above it but the root, and a type of UTS #35 Part 5 §3.1, `standard` where none is asked for.
    pub fn new(tags: &[&str], kind: &str) -> Collator {
        // The root's own order is the first row.
        let own = row(tags, kind)
            .filter(|row| *row != 0)
            .map(|row| Table { row });
        let bytes = |at: usize| {
            let own = own.expect("asked of an order");
            let from = 4 * BODY + own.field(at);
            &DATA[from..from + own.field(at + 1)]
        };
        let has = |flag: u8| own.is_some() && bytes(8).contains(&flag);
        let words = |at: usize| {
            let own = own.map(|own| own.part(at)..own.part(at) + own.field(at + 1));
            own.into_iter().flatten().map(word).collect::<Vec<u32>>()
        };
        let mut next = 0;
        let bounds = words(10);
        let segments = bounds.as_chunks::<2>().0.iter().map(|of| {
            let at = next;
            next += of[1] - of[0] + 1;
            (of[0], of[1], at)
        });
        Collator {
            segments: segments.collect(),
            lost: words(12),
            sensitivity: Sensitivity::Variant,
            case_first: if has(b'U') {
                CaseFirst::Upper
            } else {
                CaseFirst::Neither
            },
            is_numeric: false,
            ignores_punctuation: has(b'S'),
            is_backwards: has(b'B'),
            has_case_level: has(b'L'),
            own,
        }
    }

    /// The elements of a text: UTS #10 §7 Main Algorithm, steps 1 and 2.
    fn elements(&self, units: &[u16]) -> Vec<Element> {
        let characters = char::decode_utf16(units.iter().copied());
        let characters = characters
            .map(|c| c.map_or_else(|error| u32::from(error.unpaired_surrogate()), u32::from));
        let mut text = normalized(characters, Form::Nfd);
        let mut out = Vec::new();
        let mut at = 0;
        while at < text.len() {
            at += match self.number(&text[at..], &mut out) {
                0 => self.next(&mut text, at, &mut out),
                digits => digits,
            };
        }
        if self.ignores_punctuation {
            let mut is_behind = false;
            out.retain(|element| {
                match element.primary >> 16 {
                    0 => {}
                    primary => is_behind = primary <= LAST_VARIABLE,
                }
                !is_behind
            });
        }
        for element in &mut out {
            // The second element of an implicit weight has none but its primary, which says no segment.
            if element.secondary == 0 {
                continue;
            }
            let primary = element.primary >> 16;
            let segment = self
                .segments
                .iter()
                .find(|(from, to, _)| (*from..=*to).contains(&primary));
            if let Some((from, _, at)) = segment {
                element.primary = (at + primary - from) << 16 | element.primary & 0xFFFF;
            }
        }
        out
    }

    /// Of digits as one number: how many characters it takes. UTS #35 Part 5 §3.4 Collation Settings, `numericOrdering`.
    fn number(&self, text: &[u32], out: &mut Vec<Element>) -> usize {
        if !self.is_numeric {
            return 0;
        }
        let digit = |c: &u32| {
            let mut of = Vec::new();
            char::from_u32(*c).filter(|c| c.is_numeric())?;
            Table { row: 0 }.single(*c, &mut of);
            let [
                Element {
                    primary, tertiary, ..
                },
            ] = of[..]
            else {
                return None;
            };
            let value = (primary >> 16).checked_sub(ZERO)?;
            (value < 10 && tertiary == COMMON[1]).then_some(value)
        };
        let digits: Vec<u32> = text.iter().map_while(digit).collect();
        if digits.is_empty() {
            return 0;
        }
        let zeros = digits.iter().take_while(|digit| **digit == 0).count();
        let significant = &digits[zeros..];
        let mut push = |primary: u32| {
            out.push(Element {
                primary,
                secondary: COMMON[0],
                tertiary: COMMON[1],
            });
        };
        push(ZERO << 16 | 0x8000 | significant.len() as u32 & 0x7FFF);
        significant
            .iter()
            .for_each(|digit| push((ZERO + digit) << 16));
        digits.len()
    }

    /// The elements of what stands next, and how many characters that is: UTS #10 §7.2 Produce Collation Element Arrays. A mark that a
    /// text of several takes out of those behind it is gone from there.
    fn next(&self, text: &mut Vec<u32>, at: usize, out: &mut Vec<Element>) -> usize {
        let root = Table { row: 0 };
        let first = text[at];
        let tables = [self.own, (!self.lost.contains(&first)).then_some(root)];
        let tables = || tables.into_iter().flatten();
        let mut found = None::<(Table, u32)>;
        let mut len = 1;
        for end in 2..=text.len() - at {
            let part = &text[at..at + end];
            if let Some(value) = tables().find_map(|table| Some((table, table.value(part)?))) {
                (found, len) = (Some(value), end);
            }
            if !tables().any(|table| table.begins(part)) {
                break;
            }
        }
        let mut taken = text[at..at + len].to_vec();
        let mut behind = at + len;
        let mut last = 0;
        while let Some(c) = text.get(behind) {
            let class = class(*c);
            if class == 0 {
                break;
            }
            if class > last {
                taken.push(*c);
                if let Some(value) = tables().find_map(|table| Some((table, table.value(&taken)?)))
                {
                    found = Some(value);
                    text.remove(behind);
                    continue;
                }
                taken.pop();
            }
            last = class;
            behind += 1;
        }
        if let Some((table, value)) = found {
            table.elements(value, out);
        } else if !self.own.is_some_and(|own| own.single(first, out)) && !root.single(first, out) {
            implicit(first, out);
        }
        len
    }

    pub fn compare(&self, a: &[u16], b: &[u16]) -> Ordering {
        if a == b {
            return Ordering::Equal;
        }
        let (a, b) = (self.elements(a), self.elements(b));
        let by = |weight: &dyn Fn(&Element) -> u32| {
            let weights = |of: &[Element]| {
                of.iter()
                    .map(weight)
                    .filter(|weight| *weight != 0)
                    .collect::<Vec<_>>()
            };
            (weights(&a), weights(&b))
        };
        let (own, other) = by(&|element| element.primary);
        let mut order = own.cmp(&other);
        let has_accents = matches!(self.sensitivity, Sensitivity::Accent | Sensitivity::Variant);
        if order.is_eq() && has_accents {
            let (own, other) = by(&|element| element.secondary);
            order = match self.is_backwards {
                true => own.iter().rev().cmp(other.iter().rev()),
                false => own.cmp(&other),
            };
        }
        let case = |element: &Element| match self.case_first {
            CaseFirst::Upper => 3 - (element.tertiary & 3),
            _ => 1 + (element.tertiary & 3),
        };
        let is_variant = self.sensitivity == Sensitivity::Variant;
        if order.is_eq()
            && (self.sensitivity == Sensitivity::Case || is_variant && self.has_case_level)
        {
            let (own, other) = by(&|element| {
                if element.primary == 0 {
                    0
                } else {
                    case(element)
                }
            });
            order = own.cmp(&other);
        }
        if order.is_eq() && is_variant {
            let (own, other) = by(&|element| match (element.tertiary >> 2, self.case_first) {
                (0, _) => 0,
                (weight, CaseFirst::Neither) => weight,
                (weight, _) => case(element) << 28 | weight,
            });
            order = own.cmp(&other);
        }
        order
    }
}

/// UTS #10 §10.1.3 Implicit Weights.
fn implicit(c: u32, out: &mut Vec<Element>) {
    let is_core = matches!(c, 0x4E00..=0x9FFF | 0xFA0E..=0xFA29);
    let (base, offset) = match c {
        0xD800..=0xDFFF => (0xFFFD, 0),
        0x17000..=0x18AFF | 0x18D00..=0x18D7F | 0x18D80..=0x18DFF => (0xFB00, c - 0x17000),
        0x18B00..=0x18CFF => (0xFB02, c - 0x18B00),
        0x1B170..=0x1B2FF => (0xFB01, c - 0x1B170),
        _ if is_core => (0xFB40 + (c >> 15), c & 0x7FFF),
        0x3400..=0x4DBF | 0x20000..=0x2A6DF | 0x2A700..=0x2EE5D | 0x30000..=0x3347F => {
            (0xFB80 + (c >> 15), c & 0x7FFF)
        }
        _ => (0xFBC0 + (c >> 15), c & 0x7FFF),
    };
    out.push(Element {
        primary: base << 16,
        secondary: COMMON[0],
        tertiary: COMMON[1],
    });
    out.push(Element {
        primary: (offset | 0x8000) << 16,
        ..Element::default()
    });
}
