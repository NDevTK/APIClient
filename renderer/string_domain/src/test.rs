//! The questions a page asks of a string, but for those of a pattern, as automata over its units.

use crate::number::{Interval, Number};
use crate::pattern::Automaton;
use renderer_base::{Text, json};
use renderer_regexp::Program;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Where a text stands in the string, for [`Test::Holds`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Place {
    /// It begins at the unit: ECMA-262 §22.1.3.24 String.prototype.startsWith.
    At(u32),
    /// The string ends with it: §22.1.3.7 String.prototype.endsWith.
    End,
    /// Its first occurrence that begins at `from` or later begins at `least` to `most`: §22.1.3.8 includes, and §22.1.3.9
    /// indexOf compared with a number.
    First { from: u32, least: u32, most: u32 },
    /// Its last occurrence that begins at `until` or earlier begins at `least` to `most`: §22.1.3.11 lastIndexOf.
    Last { until: u32, least: u32, most: u32 },
}

/// A question about a string that is answered yes or no.
#[derive(Clone, PartialEq, Debug)]
pub enum Test {
    /// It is the text.
    Equal(Text),
    /// The text stands there in it.
    Holds { text: Text, place: Place },
    /// Its length in units is `least` to `most`.
    Length { least: u32, most: u32 },
    /// Its unit at `index` lies in one of the ranges, first and last. A string that ends before has none there.
    Unit {
        index: u32,
        ranges: Box<[(u16, u16)]>,
    },
    /// The number it converts to lies in the interval, or is NaN where `nan` says so. Only some spellings of a number are held
    /// (number.rs), so a search with this test proves nothing by finding no text.
    Number { interval: Interval, nan: bool },
    /// It is JSON, so that ECMA-262 §25.5.1 JSON.parse does not throw. One that nests very deep is held by neither answer.
    Json,
    /// The pattern matches it, searched from its beginning: §22.2.6.16 RegExp.prototype.test.
    Pattern(Arc<Program>),
}

impl Test {
    /// The answer for every text that begins with this one, where they all have the same; with `is_all` that for the text itself,
    /// `None` where neither answer holds it.
    pub fn decided_by(&self, begins: &Text, is_all: bool) -> Option<bool> {
        if let Some(counter) = Counter::new(self) {
            let step = |state, unit| counter.step(state, unit);
            let state = begins.units().fold(counter.begin(), step);
            return match is_all {
                true => counter.answer(state),
                false => counter.decided(state),
            };
        }
        let Test::Pattern(program) = self else {
            unreachable!("every other test counts")
        };
        let mut automaton = Automaton::new(program.clone())?;
        let mut state = automaton.begin();
        let units: Vec<u16> = begins.units().collect();
        let mut at = 0;
        while at < units.len() && automaton.decided(state).is_none() {
            let (mut c, mut length) = (u32::from(units[at]), 1);
            if automaton.code_points() && (0xD800..0xDC00).contains(&c) {
                // What follows may be the other half.
                let next = units.get(at + 1).map(|next| u32::from(*next));
                if next.is_none() && !is_all {
                    return None;
                }
                if let Some(next @ 0xDC00..0xE000) = next {
                    c = 0x10000 + ((c - 0xD800) << 10) + (next - 0xDC00);
                    length = 2;
                }
            }
            state = automaton.step(state, c);
            at += length;
        }
        let decided = automaton.decided(state);
        decided.or_else(|| is_all.then(|| automaton.matches(state)))
    }
}

impl Hash for Test {
    /// Two patterns that differ are told apart by who holds them: their programs are long.
    fn hash<H: Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            Test::Equal(text) => text.hash(state),
            Test::Holds { text, place } => (text, place).hash(state),
            Test::Length { least, most } => (least, most).hash(state),
            Test::Unit { index, ranges } => (index, ranges).hash(state),
            Test::Number { interval, nan } => (interval, nan).hash(state),
            Test::Json | Test::Pattern(_) => {}
        }
    }
}

/// A test's state is two numbers. `OVER.0` in the first: the answer stands whatever follows, 1 in the second for yes.
pub(crate) type State = (u32, u32);
const OVER: u32 = u32::MAX;

/// The text and its failure function: how long a beginning of it ends at each of its places, itself aside.
#[derive(Debug)]
pub(crate) struct Occurrences {
    text: Box<[u16]>,
    shorter: Box<[u32]>,
}

impl Occurrences {
    fn new(text: &Text) -> Occurrences {
        let text: Box<[u16]> = text.units().collect();
        let mut shorter = vec![0; text.len() + 1];
        let mut k = 0;
        for i in 1..text.len() {
            while k > 0 && text[i] != text[k] {
                k = shorter[k] as usize;
            }
            k += usize::from(text[i] == text[k]);
            shorter[i + 1] = k as u32;
        }
        Occurrences {
            text,
            shorter: shorter.into(),
        }
    }

    /// How many of the text's units end at `unit`, where `matched` ended before it.
    fn step(&self, matched: u32, unit: u16) -> u32 {
        let mut k = matched as usize;
        loop {
            if self.text.get(k) == Some(&unit) {
                return k as u32 + 1;
            }
            if k == 0 {
                return 0;
            }
            k = self.shorter[k] as usize;
        }
    }

    fn length(&self) -> u32 {
        self.text.len() as u32
    }
}

/// A test but a pattern's, ready to run.
#[derive(Debug)]
pub(crate) enum Counter {
    Equal(Box<[u16]>),
    Holds(Occurrences, Place),
    Length {
        least: u32,
        most: u32,
    },
    Unit {
        index: u32,
        ranges: Box<[(u16, u16)]>,
    },
    Number(Number),
    Json,
}

fn over(yes: bool) -> State {
    (OVER, u32::from(yes))
}

impl Counter {
    pub fn new(test: &Test) -> Option<Counter> {
        Some(match test {
            Test::Equal(text) => Counter::Equal(text.units().collect()),
            Test::Holds { text, place } => Counter::Holds(Occurrences::new(text), *place),
            Test::Length { least, most } => Counter::Length {
                least: *least,
                most: *most,
            },
            Test::Unit { index, ranges } => Counter::Unit {
                index: *index,
                ranges: ranges.clone(),
            },
            Test::Number { interval, nan } => Counter::Number(Number::new(*interval, *nan)),
            Test::Json => Counter::Json,
            Test::Pattern(_) => return None,
        })
    }

    /// The units it tells apart, as ranges.
    pub fn units(&self) -> Vec<(u16, u16)> {
        match self {
            Counter::Equal(text) | Counter::Holds(Occurrences { text, .. }, _) => {
                text.iter().map(|&unit| (unit, unit)).collect()
            }
            Counter::Length { .. } => Vec::new(),
            Counter::Json => json::units(),
            Counter::Number(_) => "0123456789-."
                .bytes()
                .map(|b| (b.into(), b.into()))
                .chain([(0x61, 0x7A)])
                .collect(),
            Counter::Unit { ranges, .. } => ranges.to_vec(),
        }
    }

    /// The state before the first unit: how many units were read as far as that tells, and how many of a text's match.
    pub fn begin(&self) -> State {
        match self {
            // The empty text's one place that counts is known before the string is, or at its end.
            Counter::Holds(text, Place::First { from: 0, least, .. }) if text.length() == 0 => {
                over(*least == 0)
            }
            Counter::Holds(text, Place::At(_) | Place::End) if text.length() == 0 => over(true),
            Counter::Length {
                least: 0,
                most: u32::MAX,
            } => over(true),
            Counter::Number(_) => Number::begin(),
            Counter::Json => json::begin(),
            _ => (0, 0),
        }
    }

    pub fn step(&self, (read, matched): State, unit: u16) -> State {
        if read == OVER {
            return (read, matched);
        }
        match self {
            Counter::Number(number) => number.step((read, matched), unit),
            Counter::Json => json::step((read, matched), unit),
            Counter::Equal(text) => {
                if text.get(read as usize) == Some(&unit) {
                    (read + 1, 0)
                } else {
                    over(false)
                }
            }
            Counter::Length { least, most } => {
                let read = read + 1;
                match () {
                    () if read > *most => over(false),
                    () if read >= *least && *most == u32::MAX => over(true),
                    () => (read, 0),
                }
            }
            Counter::Unit { index, ranges } => {
                if read < *index {
                    return (read + 1, 0);
                }
                over(
                    ranges
                        .iter()
                        .any(|range| (range.0..=range.1).contains(&unit)),
                )
            }
            Counter::Holds(text, Place::At(from)) => {
                let read = read + 1;
                match () {
                    () if read <= *from => (read, 0),
                    () if text.text.get((read - 1 - from) as usize) != Some(&unit) => over(false),
                    () if read == from + text.length() => over(true),
                    () => (read, 0),
                }
            }
            Counter::Holds(text, Place::End) => (0, text.step(matched, unit)),
            Counter::Holds(text, Place::First { from, least, most }) => {
                let (read, length) = (read + 1, text.length());
                if length == 0 {
                    return if read == *from {
                        over((least..=most).contains(&from))
                    } else {
                        (read, 0)
                    };
                }
                let matched = text.step(matched, unit);
                if matched == length && read - length >= *from {
                    return over((least..=most).contains(&&(read - length)));
                }
                // Past every bound no place is told from the next.
                let bound = if *most == u32::MAX { *least } else { *most };
                if *most != u32::MAX && read - matched > *most {
                    return over(false);
                }
                (read.min((*from).max(bound).saturating_add(length)), matched)
            }
            Counter::Holds(text, Place::Last { until, least, most }) => {
                // Whether the last occurrence so far lies in the range is the matched count's lowest bit.
                let (read, length) = (read + 1, text.length());
                if length == 0 && read > *until {
                    return over((least..=most).contains(&until));
                }
                let mut hit = matched & 1;
                let matched = if length == 0 {
                    0
                } else {
                    text.step(matched >> 1, unit)
                };
                if length > 0 && matched == length && read - length <= *until {
                    hit = u32::from((least..=most).contains(&&(read - length)));
                }
                let bound = if *most == u32::MAX { *least } else { *most };
                let bound = if *until == u32::MAX {
                    bound
                } else {
                    bound.max(*until)
                };
                if *until != u32::MAX && read - matched > *until {
                    return over(hit == 1);
                }
                (
                    read.min(bound.saturating_add(length).saturating_add(1)),
                    matched << 1 | hit,
                )
            }
        }
    }

    /// The answer for the string that ends here; `None` for one the test does not hold.
    pub fn answer(&self, (read, matched): State) -> Option<bool> {
        if read == OVER {
            return Some(matched == 1);
        }
        Some(match self {
            Counter::Number(number) => return number.answer((read, matched)),
            Counter::Json => return json::answer((read, matched)),
            Counter::Equal(text) => read as usize == text.len(),
            Counter::Length { least, most } => (least..=most).contains(&&read),
            Counter::Unit { .. } | Counter::Holds(_, Place::At(_)) => false,
            Counter::Holds(text, Place::End) => matched == text.length(),
            // An empty text's first occurrence is no later than the string's end.
            Counter::Holds(text, Place::First { least, most, .. }) => {
                text.length() == 0 && (least..=most).contains(&&read)
            }
            Counter::Holds(text, Place::Last { until, least, most }) => {
                if text.length() == 0 {
                    (least..=most).contains(&&read.min(*until))
                } else {
                    matched & 1 == 1
                }
            }
        })
    }

    /// The answer, where no unit can change it any more.
    pub fn decided(&self, state: State) -> Option<bool> {
        match self {
            Counter::Json => json::decided(state),
            _ => (state.0 == OVER).then_some(state.1 == 1),
        }
    }

    /// Whether the test holds no text that goes on from here.
    pub fn is_outside(&self, state: State) -> bool {
        match self {
            Counter::Number(_) => Number::is_outside(state),
            Counter::Json => json::is_outside(state),
            _ => false,
        }
    }
}
