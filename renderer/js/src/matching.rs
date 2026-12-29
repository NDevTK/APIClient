//! The match of a pattern in a text of a world: a record it rests as, so that a fork copies it and any thread goes on with it.

use crate::store::Store;
use crate::text::{self, View};
use renderer_base::{Text, Work};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_regexp::{Match, Matcher, Outcome, Program, Space};

record! {
    /// A match in progress: the seven numbers of a `Matcher`, and its words.
    pub struct Matching = 15 {
        gap: u16,
        start: u32,
        at: u32,
        next: u32,
        done: u32,
        kept: u32,
        look: u32,
        stage: u32,
        words: List<u32>,
    }
}

struct InWorld<'a> {
    mem: &'a mut Mem,
    text: View<'a>,
    length: u32,
    words: List<u32>,
}

impl Space for InWorld<'_> {
    #[inline]
    fn length(&self) -> u32 {
        self.length
    }

    #[inline]
    fn unit(&self, at: u32) -> u32 {
        self.text.unit(self.mem, at).into()
    }

    #[inline]
    fn words(&self) -> usize {
        self.words.len() as usize
    }

    #[inline]
    fn word(&self, at: usize) -> u32 {
        let word = self.words.get(self.mem, at as u32);
        word.expect("a match reads no word that it has not")
    }

    #[inline]
    fn set(&mut self, at: usize, word: u32) {
        self.words.set(self.mem, at as u32, word);
    }

    #[inline]
    fn push(&mut self, word: u32) {
        self.words = std::mem::take(&mut self.words).push(self.mem, word);
    }

    #[inline]
    fn cut(&mut self, length: usize) {
        self.words = std::mem::take(&mut self.words).cut(self.mem, length as u32);
    }
}

/// A match that begins at `at` or behind it: see [`Matcher::new`].
pub fn begin(mem: &mut Mem, at: u32) -> Ref<Matching> {
    let (r, new) = mem.make::<Matching>(0);
    new.keep(Matcher::new(at));
    r
}

/// Goes on until the work is used up or the match is decided. `v` is the same text at every step, a short one or one that was
/// laid flat.
pub fn step(
    store: &Store,
    mem: &mut Mem,
    matching: Ref<Matching>,
    program: &Program,
    v: Value,
    work: &mut Work,
) -> Outcome {
    let words = std::mem::take(&mut mem.edit(matching).words);
    let mut space = InWorld {
        text: text::view(store, mem, v),
        length: text::len(store, mem, v),
        words,
        mem,
    };
    let mut matcher = space.mem.get(matching).matcher();
    let outcome = matcher.step(program, &mut space, work);
    let InWorld { mem, words, .. } = space;
    let record = mem.edit(matching);
    record.words = words;
    record.keep(matcher);
    outcome
}

/// Where the group begins and ends once the pattern is found: see [`Matcher::group`].
pub fn group(mem: &Mem, matching: Ref<Matching>, group: u32) -> Option<(u32, u32)> {
    let record = mem.get(matching);
    let word = |at| record.words.get(mem, at).expect("a group has two words");
    record
        .matcher()
        .bounds((word(group * 2), word(group * 2 + 1)))
}

/// Whether the pattern numbered so matches the text from there on, found in one go: the solver's own work on an example, which
/// no path is charged for or rests in, and the patterns of HTML's own.
pub fn at_once(store: &Store, pattern: u32, text: &Text, at: u32) -> bool {
    let Some(program) = program(store, pattern) else {
        return false;
    };
    let mut search = Match::new(at);
    loop {
        match search.step(program, text, &mut Work::new(1 << 20)) {
            Outcome::More => {}
            outcome => return outcome == Outcome::Found,
        }
    }
}

/// The program of a pattern that was made and is one: a RegExp exists of no other.
fn program(store: &Store, pattern: u32) -> Option<&Program> {
    let made = store.pattern(pattern).made();
    made.expect("a pattern is asked for behind its program's making")
        .program
        .as_deref()
        .ok()
}

impl Matching {
    fn matcher(&self) -> Matcher {
        Matcher::of([
            self.start, self.at, self.next, self.done, self.kept, self.look, self.stage,
        ])
    }

    fn keep(&mut self, matcher: Matcher) {
        [
            self.start, self.at, self.next, self.done, self.kept, self.look, self.stage,
        ] = matcher.numbers();
    }
}
