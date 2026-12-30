//! The patterns of regular expressions as contents: found by source and flags, and the program of each is made once.

use crate::store::{Name, Store};
use renderer_base::{Shelf, Text, Work};
use renderer_regexp::{Compiler, Program, Step, SyntaxError};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// ECMAScript §22.2.3.2 RegExpInitialize ( obj, pattern, flags ), of a pattern and flags that are texts.
pub struct Pattern {
    pub source: Name,
    pub flags: Name,
    /// The capturing group that every match is to have, or 0.
    pub group: u32,
    made: OnceLock<Made>,
}

/// What a compiler came to.
pub struct Made {
    /// The program, or why there is a SyntaxError.
    pub program: Result<Arc<Program>, SyntaxError>,
    /// What making it took. Each path that asks for the pattern is charged that, whoever made it, so that its work does not
    /// tell which path came first.
    pub work: u64,
}

impl Pattern {
    /// `None` until [`make`] was called for it.
    pub fn made(&self) -> Option<&Made> {
        self.made.get()
    }
}

/// The patterns of a store.
#[derive(Default)]
pub struct Patterns {
    all: Shelf<Pattern>,
    index: Mutex<HashMap<(Name, Name, u32), u32>>,
    /// See `one_of`.
    choices: Mutex<HashMap<Box<[Name]>, u32>>,
    /// The names of each of those.
    chosen: Mutex<HashMap<u32, Box<[Name]>>>,
}

impl Store {
    /// The number of the pattern with this source and these flags.
    pub fn pattern_of(&self, source: Name, flags: Name) -> u32 {
        self.pattern_with(source, flags, 0)
    }

    /// The number of the pattern that matches as this one does with a match that has the group.
    pub fn pattern_taking(&self, id: u32, group: u32) -> u32 {
        let of = self.pattern(id);
        self.pattern_with(of.source, of.flags, group)
    }

    fn pattern_with(&self, source: Name, flags: Name, group: u32) -> u32 {
        let index = &self.patterns.index;
        let mut index = index.lock().unwrap_or_else(PoisonError::into_inner);
        let next = u32::try_from(index.len()).expect("2^32 patterns");
        *index.entry((source, flags, group)).or_insert_with(|| {
            let pattern = Pattern {
                source,
                flags,
                group,
                made: OnceLock::new(),
            };
            self.patterns.all.put(next, pattern);
            next
        })
    }

    pub fn pattern(&self, id: u32) -> &Pattern {
        self.patterns.all.get(id)
    }
}

/// What a pattern says for this text and no other.
pub fn literal(text: &Text) -> String {
    let mut out = String::new();
    spells(&mut out, text.units());
    out
}

fn spells(out: &mut String, units: impl Iterator<Item = u16>) {
    for unit in units {
        match u8::try_from(unit) {
            Ok(unit) if unit.is_ascii_alphanumeric() => out.push(unit.into()),
            _ => out.push_str(&format!("\\u{unit:04x}")),
        }
    }
}

/// The names that the pattern was made of, if `one_of` made it.
pub fn names_of(store: &Store, id: u32) -> Option<Box<[Name]>> {
    let chosen = &store.patterns.chosen;
    let chosen = chosen.lock().unwrap_or_else(PoisonError::into_inner);
    chosen.get(&id).cloned()
}

/// The pattern of the texts that are one of these, with its program. It is found by the names, so that it is written once.
pub fn one_of(store: &Store, names: &[Name]) -> u32 {
    let choices = &store.patterns.choices;
    let lock = || choices.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = lock().get(names) {
        return *known;
    }
    let texts = names.iter().map(|name| store.text(*name).units().collect());
    let id = ready(store, &choice(texts.collect()), "");
    lock().insert(names.into(), id);
    let chosen = &store.patterns.chosen;
    let mut chosen = chosen.lock().unwrap_or_else(PoisonError::into_inner);
    chosen.entry(id).or_insert_with(|| names.into());
    id
}

/// What texts begin with alike is written once, so that whoever runs the pattern is at one place of it behind each unit and not at one
/// of each text.
fn choice(mut texts: Vec<Vec<u16>>) -> String {
    enum Part {
        Says(&'static str),
        /// These texts from this unit on.
        Rest(Range<usize>, usize),
    }
    texts.sort();
    texts.dedup();
    let mut out = "^".to_owned();
    let mut left = vec![Part::Says("$"), Part::Rest(0..texts.len(), 0)];
    while let Some(part) = left.pop() {
        let (of, from) = match part {
            Part::Rest(of, from) => (of, from),
            Part::Says(text) => {
                out.push_str(text);
                continue;
            }
        };
        let (first, last) = (&texts[of.start][from..], &texts[of.end - 1][from..]);
        let alike = first.iter().zip(last).take_while(|(a, b)| a == b).count();
        spells(&mut out, first[..alike].iter().copied());
        if of.len() == 1 {
            continue;
        }
        let from = from + alike;
        let mut word = "(?:";
        let mut parts = Vec::new();
        for all in texts[of.clone()].chunk_by(|a, b| a.get(from) == b.get(from)) {
            let start = parts
                .last()
                .map_or(of.start, |last: &Range<usize>| last.end);
            parts.push(start..start + all.len());
        }
        let mut ways = Vec::new();
        for part in parts {
            ways.extend([Part::Says(word), Part::Rest(part, from)]);
            word = "|";
        }
        left.push(Part::Says(")"));
        left.extend(ways.into_iter().rev());
    }
    out
}

/// The pattern of these texts with its program, made in one go: the solver's own patterns are short.
pub fn ready(store: &Store, source: &str, flags: &str) -> u32 {
    made(
        store,
        store.pattern_of(store.name(source), store.name(flags)),
    )
}

/// The same pattern, made if it was not.
pub(crate) fn made(store: &Store, id: u32) -> u32 {
    if store.pattern(id).made().is_none() {
        make(store, id, u32::MAX >> 1);
    }
    id
}

/// Makes the program of a pattern, `quantum` units of work at a time.
pub fn make(store: &Store, id: u32, quantum: u32) {
    let pattern = store.pattern(id);
    let text = |name| store.text(name).clone();
    let group = Some(pattern.group).filter(|group| *group != 0);
    let mut compiler = Compiler::taking(text(pattern.source), text(pattern.flags), group);
    let mut charged = 0;
    let program = loop {
        let mut work = Work::new(quantum);
        let step = compiler.step(&mut work);
        charged += work.charged();
        match step {
            Step::More => {}
            Step::Done(program) => break Ok(Arc::new(program)),
            Step::Wrong(error) => break Err(error),
        }
    };
    // Another thread may have made the same one meanwhile.
    let _ = pattern.made.set(Made {
        program,
        work: charged,
    });
}

#[cfg(test)]
mod tests {
    use super::{choice, make};
    use crate::store::Store;

    #[test]
    fn texts_that_begin_alike_are_written_once() {
        let of =
            |texts: &[&str]| choice(texts.iter().map(|s| s.encode_utf16().collect()).collect());
        assert_eq!(of(&["ab"]), "^ab$");
        assert_eq!(of(&["b", "", "a", "b"]), "^(?:|a|b)$");
        assert_eq!(
            of(&["p-12", "p-1", "p-20", "q"]),
            "^(?:p\\u002d(?:1(?:|2)|20)|q)$"
        );
    }

    #[test]
    fn a_pattern_is_found_and_made_once_with_one_charge() {
        let store = Store::new();
        let id = |source, flags| store.pattern_of(store.name(source), store.name(flags));
        let (one, other, wrong) = (id("a+(b)", ""), id("a+(b)", "i"), id("a(", ""));
        assert_eq!([id("a+(b)", ""), id("a+(b)", "i")], [one, other]);
        assert_ne!(one, other);
        assert!(store.pattern(one).made().is_none());
        for (id, quantum) in [(one, 1 << 20), (one, 1), (wrong, 1)] {
            make(&store, id, quantum);
        }
        let made = store.pattern(one).made().expect("just made");
        assert_eq!(made.program.as_ref().map(|program| program.groups), Ok(1));
        let again = Store::new();
        let same = again.pattern_of(again.name("a+(b)"), again.name(""));
        make(&again, same, 1);
        assert_eq!(
            again.pattern(same).made().map(|made| made.work),
            Some(made.work)
        );
        let wrong = store.pattern(wrong).made().expect("just made");
        assert!(wrong.program.is_err() && wrong.work > 0);
    }
}
