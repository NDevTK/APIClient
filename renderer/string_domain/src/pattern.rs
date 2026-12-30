//! A compiled pattern as an automaton over a text's characters, read off the instructions the matcher runs.
//!
//! A thread is one way through the program: where it stands, the counts and marks of the loops it is in, and what it owes.
//! What it owes are looks: each a set of threads of its own, one of which has to match, or for an inverted look none. All ways
//! stand side by side in a set, so nothing is tried twice, and captures, which no yes or no depends on, are left out. A look
//! behind runs beside the pattern from the text's beginning on, forwards, and is asked wherever the pattern asks it.
//!
//! Sets are kept once and named by number, and so is what stands behind a text, so an automaton's state is one number.

use renderer_base::hash::{Numbered, Seeded};
use renderer_regexp::{Flags, Instruction, Program};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// A count no text is long enough to reach: a loop that may run as often is without an end.
const ENDLESS: u32 = 1 << 30;
/// Where a thread stands that has matched and only owes.
const HELD: u32 = u32::MAX;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
struct Thread {
    at: u32,
    /// The registers of the loops it is in, each with its value, in order. A mark holds 0 until a character is read.
    registers: Vec<(u32, u32)>,
    owes: Vec<Owed>,
}

/// A look: one thread of the set has to match, or with `inverted` none.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
struct Owed {
    set: u32,
    inverted: bool,
}

/// What a set of threads comes to when a character is read or the text ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Came {
    /// One matched and owes nothing.
    Matched,
    /// None can match.
    Failed,
    On(u32),
}

/// The states in which the pattern has matched, or never will, whatever follows.
const MATCHED: u32 = u32::MAX;
const NEVER: u32 = u32::MAX - 1;
/// What the character before says to an assertion, in the first number of what a state is.
const BEGINNING: u32 = 1;
const LINE: u32 = 2;

pub(crate) struct Automaton {
    program: Arc<Program>,
    /// The registers that hold a mark the end of a loop's body asks for.
    marks: HashSet<u32>,
    /// The sets the pattern's assertions `\b` ask.
    boundaries: Vec<u32>,
    sets: Vec<Box<[Thread]>>,
    numbers: HashMap<Box<[Thread]>, u32>,
    /// The threads each part begins with: the pattern, then each look behind.
    begins: Vec<u32>,
    /// What a text left behind it: what the character before says, and the numbers of the sets that each part stands in. A state is the number of one.
    states: Vec<Box<[u32]>>,
    named: HashMap<Box<[u32]>, u32, Seeded>,
    /// Where each state came to by a character: a search comes to the same state by many texts. It follows from the pattern alone, and is the
    /// search's own as the numbers of the sets are.
    steps: Numbered<(u32, u32), u32>,
    /// Threads visited since the last ask. A step that is found again visits none.
    pub visited: u64,
}

/// One place of the text: what was read before it, and the character read next, `None` at the end.
#[derive(Clone, Copy)]
struct Here {
    before: u32,
    next: Option<u32>,
}

impl Automaton {
    /// `None` for a pattern no automaton can hold: a back reference compares two parts of the text of any length.
    pub fn new(program: Arc<Program>) -> Option<Automaton> {
        let (mut marks, mut boundaries) = (HashSet::new(), Vec::new());
        for instruction in &program.code {
            match *instruction {
                Instruction::Reference { .. } => return None,
                Instruction::Next { mark, .. } => {
                    marks.insert(mark);
                }
                Instruction::Boundary { set, .. } if !boundaries.contains(&set) => {
                    boundaries.push(set)
                }
                _ => {}
            }
        }
        // One bit each in the state, beside the two that are always there.
        assert!(
            boundaries.len() < 30,
            "a pattern has as many sets of word characters as it has settings of its flags"
        );
        let mut automaton = Automaton {
            program,
            marks,
            boundaries,
            sets: Vec::new(),
            numbers: HashMap::new(),
            begins: Vec::new(),
            states: Vec::new(),
            named: HashMap::default(),
            steps: Numbered::default(),
            visited: 0,
        };
        let starts: Vec<u32> = [0]
            .into_iter()
            .chain(automaton.program.behinds.iter().copied())
            .collect();
        for at in starts {
            let begin = automaton.number(vec![Thread {
                at,
                registers: Vec::new(),
                owes: Vec::new(),
            }]);
            automaton.begins.push(begin);
        }
        Some(automaton)
    }

    pub fn begin(&mut self) -> u32 {
        let first = [BEGINNING | LINE].into_iter();
        let state = first.chain(self.begins.iter().copied()).collect();
        self.state(state)
    }

    fn state(&mut self, state: Box<[u32]>) -> u32 {
        if let Some(&number) = self.named.get(&state) {
            return number;
        }
        let number = u32::try_from(self.states.len()).expect("2^32 states");
        self.states.push(state.clone());
        self.named.insert(state, number);
        number
    }

    pub fn code_points(&self) -> bool {
        self.program.flags.code_points()
    }

    fn number(&mut self, mut threads: Vec<Thread>) -> u32 {
        threads.sort_unstable();
        threads.dedup();
        let threads: Box<[Thread]> = threads.into();
        if let Some(&number) = self.numbers.get(&threads) {
            return number;
        }
        let number =
            u32::try_from(self.sets.len()).expect("2^32 sets of threads, more than memory holds");
        self.sets.push(threads.clone());
        self.numbers.insert(threads, number);
        number
    }

    /// What an assertion can ask of the character `c`.
    fn said(&self, c: u32) -> u32 {
        let line = matches!(c, 0x0A | 0x0D | 0x2028 | 0x2029);
        let words = self.boundaries.iter().enumerate();
        words.fold(if line { LINE } else { 0 }, |bits, (i, &set)| {
            bits | u32::from(self.program.sets[set as usize].has(c)) << (i + 2)
        })
    }

    /// Reads a character.
    pub fn step(&mut self, state: u32, c: u32) -> u32 {
        if self.decided(state).is_some() {
            return state;
        }
        if let Some(&to) = self.steps.get(&(state, c)) {
            return to;
        }
        let mut on = self.states[state as usize].clone();
        self.goes_on(&mut on, c);
        let to = match on[0] {
            decided @ (MATCHED | NEVER) => decided,
            _ => self.state(on),
        };
        self.steps.insert((state, c), to);
        to
    }

    fn goes_on(&mut self, state: &mut [u32], c: u32) {
        let (asked, on) = self.behinds(state, Some(c));
        let came = self.came(
            state[1],
            Here {
                before: state[0],
                next: Some(c),
            },
            &asked,
            false,
        );
        match came {
            Came::Matched => return state.fill(MATCHED),
            Came::Failed if !self.begins_later() => return state.fill(NEVER),
            _ => {}
        }
        for (part, came) in [came].into_iter().chain(on).enumerate() {
            state[part + 1] = self.with_begin(came, part);
        }
        state[0] = self.said(c);
    }

    /// Whether the pattern matches, where no character can change that any more.
    pub fn decided(&self, state: u32) -> Option<bool> {
        match state {
            MATCHED => Some(true),
            NEVER => Some(false),
            _ => None,
        }
    }

    /// Whether the pattern matches the text that ends here.
    pub fn matches(&mut self, state: u32) -> bool {
        self.decided(state).unwrap_or_else(|| {
            let state = self.states[state as usize].clone();
            let asked = self.behinds(&state, None).0;
            self.came(
                state[1],
                Here {
                    before: state[0],
                    next: None,
                },
                &asked,
                false,
            ) == Came::Matched
        })
    }

    /// Whether a match may begin behind the text's beginning.
    fn begins_later(&self) -> bool {
        !self.program.anchored && !self.program.flags.has(Flags::STICKY)
    }

    /// A part's threads one character on, with one that begins there if one may.
    fn with_begin(&mut self, came: Came, part: usize) -> u32 {
        let begins = part > 0 || self.begins_later();
        let mut threads = match came {
            Came::On(set) => self.sets[set as usize].to_vec(),
            Came::Matched | Came::Failed => Vec::new(),
        };
        if begins {
            threads.extend_from_slice(&self.sets[self.begins[part] as usize]);
        }
        self.number(threads)
    }

    /// Where each look behind stands: what a thread that asks it here owes, and what its own threads come to one character on.
    /// One inside another is asked first, and stands behind it in the program.
    fn behinds(&mut self, state: &[u32], next: Option<u32>) -> (Vec<Came>, Vec<Came>) {
        let count = self.begins.len() - 1;
        let (mut asked, mut on) = (vec![Came::Failed; count], vec![Came::Failed; count]);
        for part in (0..count).rev() {
            let here = Here {
                before: state[0],
                next,
            };
            let set = state[part + 2];
            let held = self.held(set, here, &asked);
            asked[part] = held;
            if next.is_some() {
                on[part] = self.came(set, here, &asked, true);
            }
        }
        (asked, on)
    }

    /// The threads of the set that have matched here, as what they still owe.
    fn held(&mut self, set: u32, here: Here, behinds: &[Came]) -> Came {
        let ways = self.ways(set, here, behinds);
        let held: Vec<Thread> = ways
            .into_iter()
            .filter(|thread| thread.at == HELD)
            .collect();
        match () {
            () if held.iter().any(|thread| thread.owes.is_empty()) => Came::Matched,
            () if held.is_empty() => Came::Failed,
            () => Came::On(self.number(held)),
        }
    }

    /// Where a set of threads comes to over the next character, or at the text's end. What a thread owes is taken first; a look
    /// holds looks of its own no deeper than the pattern does, and what is open stands in a list.
    ///
    /// With `on`, the set's own threads that have matched are left out: a look behind may match here and again further on.
    fn came(&mut self, set: u32, here: Here, behinds: &[Came], on: bool) -> Came {
        let mut known: HashMap<u32, Came> = HashMap::new();
        let mut ways: HashMap<u32, Vec<Thread>> = HashMap::new();
        let mut open = vec![set];
        while let Some(&set) = open.last() {
            if known.contains_key(&set) {
                open.pop();
                continue;
            }
            if let Some(all) = ways.remove(&set) {
                let came = self.over(all, here, &known);
                known.insert(set, came);
                open.pop();
                continue;
            }
            let mut all = self.ways(set, here, behinds);
            if on && open.len() == 1 {
                all.retain(|thread| thread.at != HELD);
            }
            let owed = all
                .iter()
                .flat_map(|thread| thread.owes.iter().map(|owed| owed.set));
            open.extend(owed.filter(|set| !known.contains_key(set)));
            ways.insert(set, all);
        }
        known[&set]
    }

    /// The ways of a set taken one character on, every look they owe being known.
    fn over(&mut self, ways: Vec<Thread>, here: Here, known: &HashMap<u32, Came>) -> Came {
        let mut threads = Vec::new();
        'ways: for mut thread in ways {
            if thread.at != HELD {
                let reads =
                    here.next
                        .is_some_and(|c| match self.program.code[thread.at as usize] {
                            Instruction::Character { character, .. } => c == character,
                            Instruction::Set { set, .. } | Instruction::Run { set, .. } => {
                                self.program.sets[set as usize].has(c)
                            }
                            instruction => unreachable!("a thread rests at {instruction:?}"),
                        });
                if !reads {
                    continue;
                }
            }
            let mut owes = Vec::new();
            for owed in &thread.owes {
                match (known[&owed.set], owed.inverted) {
                    (Came::Matched, false) | (Came::Failed, true) => {}
                    (Came::Matched, true) | (Came::Failed, false) => continue 'ways,
                    (Came::On(set), inverted) => owes.push(Owed { set, inverted }),
                }
            }
            owes.sort_unstable();
            owes.dedup();
            if thread.at == HELD && owes.is_empty() {
                return Came::Matched;
            }
            thread.owes = owes;
            if thread.at != HELD {
                self.read(&mut thread);
            }
            threads.push(thread);
        }
        if threads.is_empty() || here.next.is_none() {
            return Came::Failed;
        }
        Came::On(self.number(threads))
    }

    /// The thread has read a character: every mark it holds lies behind it.
    fn read(&self, thread: &mut Thread) {
        for (register, value) in &mut thread.registers {
            if self.marks.contains(register) {
                *value = 1;
            }
        }
        match self.program.code[thread.at as usize] {
            // The count of a run stands under the place of the run itself, from the last number down.
            Instruction::Run { min, max, .. } => {
                let name = u32::MAX - thread.at;
                let most = if max >= ENDLESS { min } else { max };
                let count = value_of(&thread.registers, name) + 1;
                put(&mut thread.registers, name, count.min(most));
            }
            _ => thread.at += 1,
        }
    }

    /// Follows every way on from a set's threads to where it reads a character or has matched.
    fn ways(&mut self, set: u32, here: Here, behinds: &[Came]) -> Vec<Thread> {
        let mut open: Vec<Thread> = self.sets[set as usize].to_vec();
        let mut seen: HashSet<Thread> = open.iter().cloned().collect();
        let mut ways = Vec::new();
        while let Some(thread) = open.pop() {
            self.visited += 1;
            let mut on = |thread: Thread| {
                if !seen.contains(&thread) {
                    seen.insert(thread.clone());
                    open.push(thread);
                }
            };
            if thread.at == HELD {
                ways.push(thread);
                continue;
            }
            let at = |at: u32| Thread {
                at,
                ..thread.clone()
            };
            let next = thread.at + 1;
            match self.program.code[thread.at as usize] {
                Instruction::Character { .. } | Instruction::Set { .. } => ways.push(thread),
                Instruction::Run { min, max, .. } => {
                    let name = u32::MAX - thread.at;
                    let count = value_of(&thread.registers, name);
                    if count >= min {
                        let mut out = at(next);
                        out.registers.retain(|pair| pair.0 != name);
                        on(out);
                    }
                    if count < max {
                        ways.push(thread);
                    }
                }
                Instruction::Start { lines } => {
                    if here.before & BEGINNING != 0 || lines && here.before & LINE != 0 {
                        on(at(next));
                    }
                }
                Instruction::End { lines } => {
                    let line = here.next.is_none_or(|c| lines && self.said(c) & LINE != 0);
                    if line {
                        on(at(next));
                    }
                }
                Instruction::Boundary { set, inverted } => {
                    let bit = self
                        .boundaries
                        .iter()
                        .position(|&s| s == set)
                        .expect("every boundary's set was listed")
                        + 2;
                    let before = here.before >> bit & 1 != 0;
                    let behind = here
                        .next
                        .is_some_and(|c| self.program.sets[set as usize].has(c));
                    if (before != behind) != inverted {
                        on(at(next));
                    }
                }
                Instruction::Jump { to } => on(at(to)),
                Instruction::Split { later } => {
                    on(at(next));
                    on(at(later));
                }
                Instruction::Mark { register } => {
                    let mut out = at(next);
                    if self.marks.contains(&register) {
                        put(&mut out.registers, register, 0);
                    }
                    on(out);
                }
                Instruction::Zero { register } => {
                    let mut out = at(next);
                    put(&mut out.registers, register, 0);
                    on(out);
                }
                Instruction::Capture { .. } | Instruction::Clear { .. } => on(at(next)),
                Instruction::Loop {
                    count,
                    min,
                    max,
                    exit,
                    ..
                } => {
                    let run = value_of(&thread.registers, count);
                    if run >= min {
                        let mut out = at(exit);
                        out.registers.retain(|pair| pair.0 != count);
                        on(out);
                    }
                    if run < max {
                        on(at(next));
                    }
                }
                Instruction::Repeat { exit, .. } => {
                    on(at(exit));
                    on(at(next));
                }
                Instruction::Next {
                    count,
                    min,
                    most,
                    mark,
                    head,
                } => {
                    let run = count.map_or(0, |count| value_of(&thread.registers, count));
                    if run >= min && value_of(&thread.registers, mark) == 0 {
                        continue;
                    }
                    let mut out = at(head);
                    out.registers.retain(|pair| pair.0 != mark);
                    if let Some(count) = count {
                        let most = if most >= ENDLESS { min } else { most };
                        put(&mut out.registers, count, (run + 1).min(most));
                    }
                    on(out);
                }
                Instruction::Look {
                    inverted,
                    after,
                    behind,
                    ..
                } => {
                    let owed = match behind {
                        None => {
                            let body = Thread {
                                at: next,
                                registers: Vec::new(),
                                owes: Vec::new(),
                            };
                            Came::On(self.number(vec![body]))
                        }
                        Some(part) => behinds[part as usize],
                    };
                    let mut out = at(after);
                    match owed {
                        Came::Matched if inverted => continue,
                        Came::Failed if !inverted => continue,
                        Came::Matched | Came::Failed => {}
                        Came::On(set) => {
                            let owed = Owed { set, inverted };
                            if let Err(place) = out.owes.binary_search(&owed) {
                                out.owes.insert(place, owed);
                            }
                        }
                    }
                    on(out);
                }
                Instruction::Held | Instruction::Match => {
                    on(Thread {
                        at: HELD,
                        registers: Vec::new(),
                        owes: thread.owes,
                    });
                }
                Instruction::Reference { .. } => {
                    unreachable!("a pattern with a reference has no automaton")
                }
            }
        }
        ways
    }
}

fn value_of(registers: &[(u32, u32)], register: u32) -> u32 {
    registers
        .binary_search_by_key(&register, |pair| pair.0)
        .map_or(0, |at| registers[at].1)
}

fn put(registers: &mut Vec<(u32, u32)>, register: u32, value: u32) {
    match registers.binary_search_by_key(&register, |pair| pair.0) {
        Ok(at) => registers[at].1 = value,
        Err(at) => registers.insert(at, (register, value)),
    }
}
