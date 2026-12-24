//! The patterns of regular expressions as contents: found by source and flags, and the program of each is made once.

use crate::store::{Name, Store};
use renderer_base::{Shelf, Text, Work};
use renderer_regexp::{Compiler, Program, Step, SyntaxError};
use std::collections::HashMap;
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
    text.units().map(|unit| format!("\\u{unit:04x}")).collect()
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
    use super::make;
    use crate::store::Store;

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
