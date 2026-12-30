//! What a group of a match holds, asked while the text is read: ECMAScript §22.2.7.2 RegExpBuiltinExec takes the first way through the pattern that
//! matches, in the order in which its choices stand. So the ways stand in that order here, one that begins later behind all that began before it, and
//! each has with it how far the question about the group has come. One that has matched ends those behind it, and is the match once none is before it.
//!
//! Residual. Not covered: a group inside of a look, whose way ends with the look, and a pattern with a back reference. The next diff builds: ways of a
//! look that stand in their order too. Absence shows as: a question about such a group is asked of the units at hand alone ([`Capture::is_held`]).

use crate::pattern::{Automaton, Came, Here, On, Thread};
use crate::search::Runner;
use renderer_base::Work;
use renderer_base::hash::{Numbered, Seeded};
use renderer_regexp::{Instruction, Program};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// A group of the match that a pattern has in a text.
#[derive(Clone, Debug)]
pub struct Capture {
    pub program: Arc<Program>,
    /// 0 for the whole match.
    pub group: u32,
}

impl PartialEq for Capture {
    fn eq(&self, other: &Capture) -> bool {
        let is_same = Arc::ptr_eq(&self.program, &other.program) || self.program == other.program;
        is_same && self.group == other.group
    }
}

impl Eq for Capture {}

impl Capture {
    /// Whether a search can follow it.
    pub fn is_held(&self) -> bool {
        let code = self.program.code.iter();
        let mut all = code.map(|instruction| match *instruction {
            Instruction::Reference { .. } => false,
            Instruction::Look {
                groups_after,
                groups_to,
                ..
            } => !(groups_after + 1..=groups_to).contains(&self.group),
            _ => true,
        });
        all.all(|is_held| is_held)
    }
}

/// How far the question about the group is on a way.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Holds {
    /// The group has taken no part so far.
    Nothing,
    /// The way is in it, and the question is in the state of this number.
    Open(u32),
    /// It ended, and the answer is as asked, or is not.
    Is(bool),
}

/// One way through the pattern.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Way {
    pub thread: Thread,
    pub holds: Holds,
}

/// What a text left behind it: what the character before says and where each look behind stands, as in [`Automaton`], and the ways.
#[derive(Clone, PartialEq, Eq, Hash)]
struct State {
    head: Box<[u32]>,
    ways: Box<[Way]>,
}

/// The question about a group, from the text that the pattern reads on.
pub(crate) struct Captured {
    automaton: Automaton,
    group: u32,
    /// The registers that say where the group begins, one for each place of the pattern that writes it.
    begins: Vec<u32>,
    /// Whether a way may come to the group again, in a loop.
    is_again: bool,
    /// What is asked of the text of the group.
    inner: Box<Runner>,
    inners: Vec<Box<[u32]>>,
    inner_named: HashMap<Box<[u32]>, u32, Seeded>,
    states: Vec<State>,
    named: HashMap<State, u32, Seeded>,
    /// See `Automaton::steps`. The character has [`ALONE`] where it is a `%` that no digits follow.
    steps: Numbered<(u32, u32), u32>,
    /// What was read of the group's text since the last ask.
    asked: u64,
}

/// The states in which the match is known, with the answer as asked and with another. There is no match in the second either.
const IS: u32 = u32::MAX;
const IS_NOT: u32 = u32::MAX - 1;
/// The state of the question where the answer cannot come out as asked, whatever follows in the group.
const LOST: u32 = u32::MAX;
const ALONE: u32 = 1 << 31;

impl Captured {
    /// `None` where [`Capture::is_held`] does not hold.
    pub fn new(of: &Capture, inner: Runner) -> Option<Captured> {
        let automaton = Automaton::new(of.program.clone()).filter(|_| of.is_held())?;
        let code = &of.program.code;
        let begins = code.iter().filter_map(|instruction| match *instruction {
            Instruction::Capture { group, from, .. } if group == of.group => Some(from),
            _ => None,
        });
        let begins: Vec<u32> = begins.collect();
        let is_begin = |at: usize| match code[at] {
            Instruction::Mark { register } => begins.contains(&register),
            _ => false,
        };
        let is_again = (0..code.len()).any(|at| match code[at] {
            Instruction::Next { head, .. } => (head as usize..at).any(is_begin),
            _ => false,
        });
        Some(Captured {
            automaton,
            group: of.group,
            begins,
            is_again,
            inner: Box::new(inner),
            inners: Vec::new(),
            inner_named: HashMap::default(),
            states: Vec::new(),
            named: HashMap::default(),
            steps: Numbered::default(),
            asked: 0,
        })
    }

    pub fn inner(&self) -> &Runner {
        &self.inner
    }

    pub fn code_points(&self) -> bool {
        self.automaton.code_points()
    }

    /// The work that was done since the last ask.
    pub fn visited(&mut self) -> u64 {
        std::mem::take(&mut self.automaton.visited) + std::mem::take(&mut self.asked)
    }

    pub fn begin(&mut self) -> u32 {
        let head = self.automaton.head();
        let way = self.first();
        self.state(State {
            head,
            ways: [way].into(),
        })
    }

    /// The way that begins here.
    fn first(&mut self) -> Way {
        Way {
            thread: Thread::begin(),
            holds: match self.group {
                0 => self.open(),
                _ => Holds::Nothing,
            },
        }
    }

    /// The group begins.
    fn open(&mut self) -> Holds {
        let mut work = Work::new(u32::MAX);
        let begin = self.inner.begin(None, &mut work);
        self.asked += work.charged();
        Holds::Open(begin.map_or(LOST, |state| self.inner_state(state.into())))
    }

    /// It ends.
    fn close(&mut self, holds: Holds) -> Holds {
        let Holds::Open(state) = holds else {
            unreachable!("a group ends that has begun")
        };
        if state == LOST {
            return Holds::Is(false);
        }
        let mut work = Work::new(u32::MAX);
        let state = self.inners[state as usize].clone();
        let is = self.inner.ends(&state, &mut work);
        self.asked += work.charged();
        Holds::Is(is)
    }

    fn inner_state(&mut self, state: Box<[u32]>) -> u32 {
        if let Some(&number) = self.inner_named.get(&state) {
            return number;
        }
        let number = u32::try_from(self.inners.len()).expect("2^32 states");
        self.inners.push(state.clone());
        self.inner_named.insert(state, number);
        number
    }

    fn state(&mut self, state: State) -> u32 {
        if let [first, ..] = &state.ways[..]
            && first.thread.has_matched()
        {
            return if first.holds == Holds::Is(true) {
                IS
            } else {
                IS_NOT
            };
        }
        let is_lost = |way: &Way| matches!(way.holds, Holds::Open(LOST) | Holds::Is(false));
        if state.ways.is_empty() || !self.is_again && state.ways.iter().all(is_lost) {
            return IS_NOT;
        }
        if let Some(&number) = self.named.get(&state) {
            return number;
        }
        let number = u32::try_from(self.states.len()).expect("2^32 states");
        self.states.push(state.clone());
        self.named.insert(state, number);
        number
    }

    /// Reads a character.
    pub fn step(&mut self, state: u32, c: u32, is_alone: bool) -> u32 {
        if Self::decided(state).is_some() {
            return state;
        }
        let key = (state, if is_alone { c | ALONE } else { c });
        if let Some(&to) = self.steps.get(&key) {
            return to;
        }
        let State { mut head, ways } = self.states[state as usize].clone();
        let here = Here::new(head[0], Some(c));
        let behinds = self.automaton.reads(&mut head, c);
        let ways = self.ways(ways.into(), here, &behinds);
        let known = self
            .automaton
            .owed(ways.iter().map(|way| &way.thread), here, &behinds);
        let mut on: Vec<Way> = Vec::new();
        for Way { thread, holds } in ways {
            let was_held = thread.is_held();
            let Some(thread) = self.automaton.goes(thread, here, &known) else {
                continue;
            };
            let has_matched = thread.has_matched();
            if on.iter().any(|way| way.thread == thread) {
                continue;
            }
            let holds = match holds {
                Holds::Open(state) if !was_held && state != LOST => {
                    Holds::Open(self.asks(state, c, is_alone))
                }
                holds => holds,
            };
            on.push(Way { thread, holds });
            if has_matched {
                break;
            }
        }
        let is_open = !on.last().is_some_and(|way| way.thread.has_matched());
        if is_open && self.automaton.begins_later() {
            let first = self.first();
            on.extend((!on.iter().any(|way| way.thread == first.thread)).then_some(first));
        }
        let to = self.state(State {
            head,
            ways: on.into(),
        });
        self.steps.insert(key, to);
        to
    }

    /// The group has the character.
    fn asks(&mut self, state: u32, c: u32, is_alone: bool) -> u32 {
        self.asked += 1;
        let mut state = self.inners[state as usize].clone();
        self.inner.is_alone = is_alone;
        let is_on = self.inner.step(&mut state, 0, c, None);
        self.inner.is_alone = false;
        match is_on {
            true => self.inner_state(state),
            false => LOST,
        }
    }

    /// Follows the ways to where each reads a character or has matched, in their order.
    fn ways(&mut self, from: Vec<Way>, here: Here, behinds: &[Came]) -> Vec<Way> {
        // The next is on top, with whether it reads where it stands.
        let mut open: Vec<(Way, bool)> = from.into_iter().rev().map(|way| (way, false)).collect();
        let mut seen: HashSet<Thread> = HashSet::new();
        let mut ways = Vec::new();
        while let Some((way, reads)) = open.pop() {
            if reads {
                ways.push(way);
                continue;
            }
            // One that comes to where another was goes the same way behind it.
            if !seen.insert(way.thread.clone()) {
                continue;
            }
            if way.thread.is_held() {
                ways.push(way);
                continue;
            }
            let holds = match self.automaton.instruction(&way.thread) {
                Instruction::Mark { register } if self.begins.contains(&register) => self.open(),
                Instruction::Capture { group, .. } if group == self.group => self.close(way.holds),
                Instruction::Match if self.group == 0 => self.close(way.holds),
                Instruction::Clear { after, to } if (after + 1..=to).contains(&self.group) => {
                    Holds::Nothing
                }
                _ => way.holds,
            };
            let on = self.automaton.follow(&way.thread, here, behinds);
            open.extend(on.into_iter().rev().map(|on| match on {
                On::Reads => (way.clone(), true),
                On::To(thread) => (Way { thread, holds }, false),
            }));
        }
        ways
    }

    /// Whether the answer is as asked, where no character can change that any more.
    pub fn decided(state: u32) -> Option<bool> {
        match state {
            IS => Some(true),
            IS_NOT => Some(false),
            _ => None,
        }
    }

    /// Whether it is, of the text that ends here.
    pub fn answers(&mut self, state: u32) -> bool {
        if let Some(decided) = Self::decided(state) {
            return decided;
        }
        let State { head, ways } = self.states[state as usize].clone();
        let here = Here::new(head[0], None);
        let behinds = self.automaton.asked(&head);
        let ways = self.ways(ways.into(), here, &behinds);
        let known = self
            .automaton
            .owed(ways.iter().map(|way| &way.thread), here, &behinds);
        let mut ways = ways.into_iter();
        let first = ways.find(|way| {
            let thread = self.automaton.goes(way.thread.clone(), here, &known);
            thread.is_some_and(|thread| thread.has_matched())
        });
        first.is_some_and(|way| way.holds == Holds::Is(true))
    }
}
