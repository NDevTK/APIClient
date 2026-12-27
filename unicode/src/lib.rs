//! The Unicode Character Database 17.0.0, the version test262 names, as far as ECMA-262 asks it: the properties of
//! §22.2.2.9.7 UnicodeMatchProperty and the case mappings of §22.2.2.7.3 Canonicalize. ../generate.mjs writes the tables.
#![forbid(unsafe_code)]

pub mod bidi;
pub mod character;
pub mod idna;
pub mod line_break;
mod names;
pub mod normal;
pub mod segment;
pub mod texts;

use std::sync::OnceLock;

/// A set that is asked again and again: the place of one that `names` has, or the name of one that `property` finds.
macro_rules! asked {
    ($set:expr) => {{
        static SET: std::sync::OnceLock<$crate::Asked> = std::sync::OnceLock::new();
        SET.get_or_init(|| $crate::Asked::of($crate::Set::from($set)))
    }};
}
use asked;

/// Every code point is below it.
pub const END: u32 = 0x11_0000;

static TABLES: &[u8] = include_bytes!("tables.bin");

/// The numbers of tables.bin from one place on: seven bits a byte, the lowest first, the high bit set where more follow.
#[derive(Clone, Debug)]
struct Numbers(usize);

impl Numbers {
    fn next(&mut self) -> u32 {
        let mut number = 0;
        for shift in (0..).step_by(7) {
            let byte = TABLES[self.0];
            self.0 += 1;
            number |= u32::from(byte & 127) << shift;
            if byte < 128 {
                break;
            }
        }
        number
    }
}

/// Runs of code points of one class: the first of each and the number of the class.
struct Runs(Vec<(u32, u8)>);

impl Runs {
    fn of(at: u32) -> Runs {
        let mut numbers = Numbers(at as usize);
        let count = numbers.next();
        let mut at = 0;
        let run = |_| {
            let (of, start) = (numbers.next() as u8, at);
            at += numbers.next();
            (start, of)
        };
        Runs((0..count).map(run).collect())
    }

    fn class(&self, code_point: u32) -> u8 {
        let at = self.0.partition_point(|run| run.0 <= code_point) - 1;
        self.0[at].1
    }
}

/// A set of code points.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Set(u32);

/// A set of strings of code points.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Strings(u32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Property {
    Set(Set),
    Strings(Strings),
}

fn find(names: &[(&str, u32)], name: &str) -> Option<u32> {
    let at = names.binary_search_by(|row| row.0.cmp(name)).ok()?;
    Some(names[at].1)
}

/// What `\p{value}` names, or `\p{name=value}`; `None` where ECMA-262 §22.2.1.1 Early Errors refuses it, but for the
/// strings, which are for the caller to refuse outside of `v`.
pub fn property(name: Option<&str>, value: &str) -> Option<Property> {
    let set = |names| find(names, value).map(|at| Property::Set(Set(at)));
    match name {
        Some("General_Category" | "gc") => set(names::CATEGORIES),
        Some("Script" | "sc") => set(names::SCRIPTS),
        Some("Script_Extensions" | "scx") => set(names::SCRIPT_EXTENSIONS),
        Some(_) => None,
        None => set(names::CATEGORIES)
            .or_else(|| set(names::BINARY))
            .or_else(|| find(names::STRINGS, value).map(|at| Property::Strings(Strings(at)))),
    }
}

impl Set {
    /// Its code points as ranges, first and last, in order and with a gap between any two.
    pub fn ranges(self) -> impl Iterator<Item = (u32, u32)> {
        let mut numbers = Numbers(self.0 as usize);
        let count = numbers.next();
        let mut at = 0;
        (0..count).map(move |_| {
            let first = at + numbers.next();
            at = first + numbers.next();
            (first, at - 1)
        })
    }
}

impl Strings {
    pub fn iter(self) -> impl Iterator<Item = Vec<u32>> {
        let mut numbers = Numbers(self.0 as usize);
        let count = numbers.next();
        (0..count).map(move |_| {
            let length = numbers.next();
            (0..length).map(|_| numbers.next()).collect()
        })
    }
}

/// The code points of `at`'s mapping that do not map to themselves, in order, each with where it goes.
fn mapping(at: u32) -> Box<[(u32, u32)]> {
    let mut numbers = Numbers(at as usize);
    let count = numbers.next();
    let mut from = 0;
    (0..count)
        .map(|_| {
            from += numbers.next();
            let step = numbers.next();
            let to = if step & 1 == 0 {
                from + step / 2
            } else {
                from - step / 2
            };
            (from, to)
        })
        .collect()
}

/// §22.2.2.7.3 Canonicalize's two mappings.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Case {
    /// Where neither `u` nor `v` is given: the uppercase, if it is one unit and does not lead into ASCII from outside.
    Upper,
    /// Where one is: simple case folding.
    Fold,
}

impl Case {
    /// The code points that do not map to themselves, in order, each with where it goes.
    pub fn moved(self) -> &'static [(u32, u32)] {
        static UPPER: OnceLock<Box<[(u32, u32)]>> = OnceLock::new();
        static FOLD: OnceLock<Box<[(u32, u32)]>> = OnceLock::new();
        match self {
            Case::Upper => UPPER.get_or_init(|| mapping(names::UPPERCASE)),
            Case::Fold => FOLD.get_or_init(|| mapping(names::FOLD)),
        }
    }

    /// The same pairs in the order of where they go, so that what maps to one code point stands together.
    pub fn arrived(self) -> &'static [(u32, u32)] {
        static UPPER: OnceLock<Box<[(u32, u32)]>> = OnceLock::new();
        static FOLD: OnceLock<Box<[(u32, u32)]>> = OnceLock::new();
        let slot = if self == Case::Upper { &UPPER } else { &FOLD };
        slot.get_or_init(|| {
            let mut pairs = self.moved().to_vec();
            pairs.sort_by_key(|&(from, to)| (to, from));
            pairs.into()
        })
    }

    /// Whether no other code point is one with it.
    pub fn is_alone(self, code_point: u32) -> bool {
        let arrived = self.arrived();
        let at = arrived.partition_point(|pair| pair.1 < code_point);
        self.map(code_point) == code_point
            && arrived.get(at).is_none_or(|pair| pair.1 != code_point)
    }

    pub fn map(self, code_point: u32) -> u32 {
        let moved = self.moved();
        moved
            .binary_search_by_key(&code_point, |pair| pair.0)
            .map_or(code_point, |at| moved[at].1)
    }
}

/// A set asked often of one code point at a time: a bit for each ASCII one, and the ranges of the others.
struct Asked {
    ascii: u128,
    ranges: Box<[(u32, u32)]>,
}

impl From<u32> for Set {
    fn from(at: u32) -> Set {
        Set(at)
    }
}

impl From<&str> for Set {
    fn from(name: &str) -> Set {
        match property(None, name) {
            Some(Property::Set(set)) => set,
            _ => panic!("no set of code points is named {name}"),
        }
    }
}

impl Asked {
    fn of(set: Set) -> Asked {
        let ranges: Box<[(u32, u32)]> = set.ranges().collect();
        let has = |c: u32| ranges.iter().any(|&(first, last)| first <= c && c <= last);
        let ascii = (0..128)
            .filter(|&c| has(c))
            .fold(0, |bits, c| bits | 1 << c);
        Asked { ascii, ranges }
    }

    fn has(&self, code_point: u32) -> bool {
        if code_point < 128 {
            return self.ascii >> code_point & 1 != 0;
        }
        let after = self.ranges.partition_point(|range| range.0 <= code_point);
        after > 0 && code_point <= self.ranges[after - 1].1
    }
}

/// Unicode's ID_Start: ECMA-262 §12.7 Names and Keywords adds `$` and `_`.
pub fn is_id_start(code_point: u32) -> bool {
    asked!("ID_Start").has(code_point)
}

/// Unicode's ID_Continue: ECMA-262 §12.7 Names and Keywords adds `$`.
pub fn is_id_continue(code_point: u32) -> bool {
    asked!("ID_Continue").has(code_point)
}

/// Unicode's Space_Separator, which ECMA-262 §12.2 White Space takes whole.
pub fn is_space_separator(code_point: u32) -> bool {
    asked!("Space_Separator").has(code_point)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(name: Option<&str>, value: &str) -> Vec<(u32, u32)> {
        match property(name, value) {
            Some(Property::Set(set)) => set.ranges().collect(),
            other => panic!("{value}: {other:?}"),
        }
    }

    #[test]
    fn a_name_finds_its_set_in_its_own_spelling_only() {
        assert_eq!(
            set(None, "ASCII_Hex_Digit"),
            [(0x30, 0x39), (0x41, 0x46), (0x61, 0x66)]
        );
        assert_eq!(set(None, "Any"), [(0, END - 1)]);
        assert_eq!(set(Some("sc"), "Grek"), set(Some("Script"), "Greek"));
        assert_ne!(set(Some("scx"), "Grek"), set(Some("sc"), "Grek"));
        assert_eq!(set(None, "Cs"), [(0xD800, 0xDFFF)]);
        for (name, value) in [
            (None, "ascii"),
            (None, "Greek"),
            (Some("GC"), "Lu"),
            (Some("ASCII"), "Y"),
            (None, ""),
        ] {
            assert_eq!(property(name, value), None, "{name:?}={value}");
        }
    }

    #[test]
    fn the_categories_part_the_code_points() {
        let letters = ["Lu", "Ll", "Lt", "Lm", "Lo", "M", "N", "P", "S", "Z", "C"];
        let mut ranges: Vec<_> = letters.iter().flat_map(|gc| set(Some("gc"), gc)).collect();
        ranges.sort_unstable();
        assert_eq!(
            ranges.iter().fold(0, |at, r| if r.0 == at {
                r.1 + 1
            } else {
                panic!("at {at:x}")
            }),
            END
        );
        let count = |name| set(None, name).iter().map(|r| r.1 - r.0 + 1).sum::<u32>();
        assert_eq!(count("Assigned") + count("Cn"), END);
    }

    #[test]
    fn strings_are_read_whole() {
        let count = |name| match property(None, name) {
            Some(Property::Strings(strings)) => strings.iter().count(),
            other => panic!("{other:?}"),
        };
        let parts = [
            "Basic_Emoji",
            "Emoji_Keycap_Sequence",
            "RGI_Emoji_Flag_Sequence",
            "RGI_Emoji_Modifier_Sequence",
            "RGI_Emoji_Tag_Sequence",
            "RGI_Emoji_ZWJ_Sequence",
        ];
        assert_eq!(count("Emoji_Keycap_Sequence"), 12);
        assert_eq!(
            count("RGI_Emoji"),
            parts.into_iter().map(count).sum::<usize>()
        );
    }

    #[test]
    fn a_case_mapping_leaves_what_the_standard_leaves() {
        assert_eq!(Case::Upper.map(0x61), 0x41);
        assert_eq!(
            Case::Upper.map(0xDF),
            0xDF,
            "two letters are no canonical form"
        );
        assert_eq!(Case::Upper.map(0x131), 0x131, "nothing leads into ASCII");
        assert_eq!(
            Case::Upper.map(0x10428),
            0x10428,
            "two units are two characters"
        );
        assert_eq!(
            (Case::Fold.map(0x10400), Case::Fold.map(0x212A)),
            (0x10428, 0x6B)
        );
        let of_k: Vec<_> = Case::Fold
            .arrived()
            .iter()
            .filter(|p| p.1 == 0x6B)
            .map(|p| p.0)
            .collect();
        assert_eq!(of_k, [0x4B, 0x212A]);
    }

    #[test]
    fn a_case_mapping_goes_one_step_and_keeps_the_length() {
        for case in [Case::Upper, Case::Fold] {
            for &(from, to) in case.moved() {
                assert_eq!(case.map(to), to, "{from:x} goes on from {to:x}");
                assert_eq!(
                    from > 0xFFFF,
                    to > 0xFFFF,
                    "{from:x} and {to:x} are not as many units"
                );
            }
        }
        assert!(
            Case::Upper.is_alone(0x31)
                && !Case::Upper.is_alone(0x41)
                && !Case::Upper.is_alone(0x61)
        );
    }

    #[test]
    fn identifiers_and_spaces() {
        assert!(is_id_start(0x61) && is_id_start(0x4E00) && is_id_start(0x2_0000));
        assert!(
            !is_id_start(0x30) && !is_id_start(0x24) && !is_id_start(0x5F) && !is_id_start(END - 1)
        );
        assert!(
            is_id_continue(0x30)
                && is_id_continue(0x5F)
                && !is_id_continue(0x24)
                && is_id_continue(0x200C)
        );
        assert!(is_space_separator(0x20) && is_space_separator(0x3000) && !is_space_separator(0x9));
    }
}
