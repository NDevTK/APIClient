//! The patterns that a page asks a text by, and the groups of their matches that its texts are cut out by. What is asked of such a group the string domain
//! asks of any text ([`renderer_string_domain::Capture`]); here is where it lies in the text at hand.

use renderer_base::{Text, Work};
use renderer_js::pattern;
use renderer_js::store::Store;
use renderer_regexp::{Compiler, Match, Outcome, Program, Step};
use renderer_string_domain::Capture;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// A pattern as the page wrote it, or as the engine did for a question of its own.
#[derive(Clone, Debug)]
pub(crate) struct Pattern {
    pub number: u32,
    pub source: Text,
    /// The texts that it has, where it is a question for one of a table's names.
    pub names: Option<Rc<[Text]>>,
}

impl Pattern {
    pub fn of(store: &Store, number: u32) -> Pattern {
        let source = store.text(store.pattern(number).source).clone();
        let names = pattern::names_of(store, number);
        let names = names.map(|all| all.iter().map(|name| store.text(*name).clone()).collect());
        Pattern {
            number,
            source,
            names,
        }
    }
}

/// The number says it all.
impl PartialEq for Pattern {
    fn eq(&self, other: &Pattern) -> bool {
        self.number == other.number
    }
}

impl Eq for Pattern {}

impl Hash for Pattern {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.number.hash(state);
    }
}

/// A group of the match that a pattern has in a text, looked for from a unit on.
#[derive(Clone)]
pub(crate) struct Group {
    pattern: Pattern,
    pub of: Capture,
    pub at: u32,
}

impl Group {
    pub fn of(store: &Store, pattern: u32, group: u32, at: u32) -> Group {
        let made = store.pattern(pattern).made().map(|made| &made.program);
        let Some(Ok(program)) = made else {
            unreachable!("a pattern that has a match has a program")
        };
        Group {
            pattern: Pattern::of(store, pattern),
            of: Capture {
                program: program.clone(),
                group,
            },
            at,
        }
    }

    /// Where it lies in this text: its first unit, and how many it has. `None` where there is no match or it takes no part.
    pub fn place(&self, units: &[u16]) -> Option<(u32, u32)> {
        let at = self.at.min(units.len() as u32);
        let found = find(&self.of.program, &Text::from_units(units), at)?;
        let (from, to) = found.group(self.of.group)?;
        Some((from, to - from))
    }

    fn key(&self) -> (&Pattern, u32, u32) {
        (&self.pattern, self.of.group, self.at)
    }
}

pub(crate) fn find(program: &Program, text: &Text, at: u32) -> Option<Match> {
    let mut found = Match::new(at);
    loop {
        match found.step(program, text, &mut Work::new(u32::MAX)) {
            Outcome::More => {}
            Outcome::Found => break Some(found),
            Outcome::None => break None,
        }
    }
}

/// The program is that of the pattern.
impl PartialEq for Group {
    fn eq(&self, other: &Group) -> bool {
        self.key() == other.key()
    }
}

impl Eq for Group {}

impl Hash for Group {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.key().hash(state);
    }
}

impl std::fmt::Debug for Group {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (group, source) = (self.of.group, &self.pattern.source);
        write!(f, "Group({group} of /{source}/ from {})", self.at)
    }
}

pub(crate) fn program(source: &str) -> Option<Program> {
    let mut compiler = Compiler::new(Text::from(source), Text::from(""));
    loop {
        match compiler.step(&mut Work::new(u32::MAX)) {
            Step::More => {}
            Step::Done(program) => break Some(program),
            Step::Wrong(_) => break None,
        }
    }
}
