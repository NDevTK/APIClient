//! The search for a shortest text that every test answers as asked.

use crate::alphabet::{Alphabet, Classes, is_lead, is_trail, units};
use crate::pattern::Automaton;
use crate::test::{Counter, Test};
use renderer_base::{Text, Work};
use renderer_regexp::{Instruction, Program};
use std::collections::HashSet;
use std::sync::Arc;

/// What a step came to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Answer {
    /// The work given is used up. Who asked goes on without an example meanwhile.
    More,
    /// A text of the fewest characters that has every answer, but for those of the tests [`Search::held`] does not count.
    Text(Text),
    /// No text has.
    None,
    /// None was found, and texts were left out that a test does not hold: some text may still have every answer.
    Unproven,
}

/// A question a path asked, and the answer it took.
#[derive(Clone, Debug)]
pub struct Question {
    pub test: Test,
    pub yes: bool,
    /// Where the text sought is a part of the string the question was about: what stands before and behind it there.
    pub around: Option<(Text, Text)>,
}

impl From<(Test, bool)> for Question {
    fn from((test, yes): (Test, bool)) -> Question {
        Question {
            test,
            yes,
            around: None,
        }
    }
}

/// A test that runs beside the others, and the answer it has to give.
struct Runner {
    kind: Kind,
    yes: bool,
    /// The units before the text sought and behind it.
    before: Text,
    after: Text,
    /// Whether a text was left out that the test does not hold.
    left_out: bool,
}

enum Kind {
    Counter(Counter),
    Pattern(Automaton, Arc<Program>),
}

impl Runner {
    fn size(&self) -> usize {
        match &self.kind {
            Kind::Counter(_) => 2,
            Kind::Pattern(automaton, _) => automaton.size(),
        }
    }

    /// Reads a character; whether the answer can still come out as asked. Decided, the state is one for all.
    fn step(&mut self, state: &mut [u32], c: u32) -> bool {
        let decided = match &mut self.kind {
            Kind::Counter(counter) => {
                let read = units(c).fold((state[0], state[1]), |state, unit| {
                    counter.step(state, unit)
                });
                (state[0], state[1]) = read;
                if counter.is_outside(read) {
                    self.left_out = true;
                    return false;
                }
                counter.decided(read)
            }
            Kind::Pattern(automaton, _) => {
                if automaton.code_points() {
                    automaton.step(state, c);
                } else {
                    units(c).for_each(|unit| automaton.step(state, u32::from(unit)));
                }
                automaton.decided(state)
            }
        };
        decided.is_none_or(|yes| yes == self.yes)
    }

    /// The state the text sought begins in; `None` where the answer cannot come out as asked any more.
    fn begin(&mut self, work: &mut Work) -> Option<Vec<u32>> {
        let (mut state, decided) = match &self.kind {
            Kind::Counter(counter) => {
                let begin = counter.begin();
                (vec![begin.0, begin.1], counter.decided(begin))
            }
            Kind::Pattern(automaton, _) => (automaton.begin(), None),
        };
        if decided.is_some_and(|yes| yes != self.yes) {
            return None;
        }
        work.charge(self.before.len() as u64);
        let before = std::mem::replace(&mut self.before, Text::from_units(&[]));
        self.read(&mut state, &before).then_some(state)
    }

    /// Reads a text that is given; whether the answer can still come out as asked.
    fn read(&mut self, state: &mut [u32], text: &Text) -> bool {
        let mut characters = char::decode_utf16(text.units());
        characters.all(|c| {
            self.step(
                state,
                c.map_or_else(|e| u32::from(e.unpaired_surrogate()), u32::from),
            )
        })
    }

    /// Whether the text that ends here has the answer, with what stands behind it.
    fn ends(&mut self, state: &[u32], work: &mut Work) -> bool {
        if self.after.is_empty() {
            return self.answers(state);
        }
        work.charge(self.after.len() as u64);
        let (mut state, after) = (state.to_vec(), self.after.clone());
        self.read(&mut state, &after) && self.answers(&state)
    }

    fn answers(&mut self, state: &[u32]) -> bool {
        let answer = match &mut self.kind {
            Kind::Counter(counter) => counter.answer((state[0], state[1])),
            Kind::Pattern(automaton, _) => Some(automaton.matches(state)),
        };
        self.left_out |= answer.is_none();
        answer == Some(self.yes)
    }
}

/// A text found on the way: the one it goes on from, and the character more.
#[derive(Clone, Copy)]
struct Node {
    before: u32,
    character: u32,
}

/// No node: the empty text goes on from none.
const NONE: u32 = u32::MAX;
/// The payload, where a character is named.
const PAYLOAD: u32 = u32::MAX;

/// A search in progress. It is no path's state: it follows from the alphabet and the tests alone.
pub struct Search {
    alphabet: Alphabet,
    runners: Vec<Runner>,
    held: usize,
    classes: Classes,
    characters: Vec<u32>,
    nodes: Vec<Node>,
    /// What the text has to hold once, as it stands and whatever the alphabet is.
    payload: Option<Text>,
    /// Every node's state, in a row, `size` numbers each: the runners', then 1 once the payload was read.
    states: Vec<u32>,
    size: usize,
    seen: HashSet<Box<[u32]>>,
    stage: Stage,
}

enum Stage {
    /// Lists what the runner tells apart, from its instruction numbered so on.
    Classes {
        runner: usize,
        at: usize,
    },
    /// Goes on from the node by the character numbered so.
    Expand {
        node: usize,
        by: usize,
    },
    Ended(Answer),
}

impl Search {
    /// A search for a text over the alphabet that has the answer to each question.
    pub fn new<Q: Into<Question>>(
        alphabet: Alphabet,
        questions: impl IntoIterator<Item = Q>,
    ) -> Search {
        let mut runners = Vec::new();
        let mut held = 0;
        for Question { test, yes, around } in questions.into_iter().map(Q::into) {
            let (before, after) =
                around.unwrap_or_else(|| (Text::from_units(&[]), Text::from_units(&[])));
            let kind = match (&test, Counter::new(&test)) {
                (_, Some(counter)) => Some(Kind::Counter(counter)),
                (Test::Pattern(program), _) => Automaton::new(program.clone())
                    .map(|automaton| Kind::Pattern(automaton, program.clone())),
                _ => unreachable!("every test but a pattern has a counter"),
            };
            // A test no automaton holds counts as any text in both its answers.
            held += usize::from(kind.is_some());
            runners.extend(kind.map(|kind| Runner {
                kind,
                yes,
                before,
                after,
                left_out: false,
            }));
        }
        let size = runners.iter().map(Runner::size).sum::<usize>() + 1;
        Search {
            alphabet,
            runners,
            held,
            classes: Classes::default(),
            characters: Vec::new(),
            nodes: Vec::new(),
            payload: None,
            states: Vec::new(),
            size,
            seen: HashSet::new(),
            stage: Stage::Classes { runner: 0, at: 0 },
        }
    }

    /// Asks that the text hold these units once: an attack's, which stand as they are and are no choice of the search. Only
    /// before the first step.
    #[must_use]
    pub fn with_payload(mut self, payload: Text) -> Search {
        self.payload = Some(payload);
        self
    }

    /// How many of the tests the search counts. The others are any text's.
    pub fn held(&self) -> usize {
        self.held
    }

    /// Goes on until the work is used up or the answer is known.
    pub fn step(&mut self, work: &mut Work) -> Answer {
        while !work.is_done() && !matches!(self.stage, Stage::Ended(_)) {
            work.charge(1);
            match self.stage {
                Stage::Classes { runner, at } => self.list(runner, at, work),
                Stage::Expand { node, by } => self.expand(node, by, work),
                Stage::Ended(_) => unreachable!("the loop ends with the search"),
            }
        }
        match &self.stage {
            Stage::Ended(answer) => answer.clone(),
            _ => Answer::More,
        }
    }

    fn list(&mut self, runner: usize, at: usize, work: &mut Work) {
        let classes = &mut self.classes;
        let more = match self.runners.get(runner).map(|runner| &runner.kind) {
            None => {
                self.characters = classes.representatives(&self.alphabet);
                self.characters
                    .extend(self.payload.is_some().then_some(PAYLOAD));
                work.charge(self.characters.len() as u64);
                self.begin(work);
                return;
            }
            Some(Kind::Counter(counter)) => {
                counter.units().into_iter().for_each(|range| {
                    classes.units([(range.0.into(), range.1.into())]);
                    work.charge(1);
                });
                false
            }
            Some(Kind::Pattern(automaton, program)) => {
                let mut add = |ranges: &mut dyn Iterator<Item = (u32, u32)>| {
                    if automaton.code_points() {
                        classes.characters(ranges)
                    } else {
                        classes.units(ranges)
                    }
                };
                let sets = program.sets.len();
                if at < sets {
                    add(&mut program.sets[at].ranges().inspect(|_| work.charge(1)));
                } else if at == sets {
                    for end in [0x0A, 0x0D, 0x2028, 0x2029] {
                        add(&mut [(end, end)].into_iter());
                    }
                } else if let Instruction::Character { character, .. } = program.code[at - sets - 1]
                {
                    add(&mut [(character, character)].into_iter());
                }
                at < sets + program.code.len()
            }
        };
        self.stage = if more {
            Stage::Classes { runner, at: at + 1 }
        } else {
            Stage::Classes {
                runner: runner + 1,
                at: 0,
            }
        };
    }

    /// Begins at the empty text.
    fn begin(&mut self, work: &mut Work) {
        let states = self
            .runners
            .iter_mut()
            .map(|runner| runner.begin(work))
            .collect::<Option<Vec<_>>>();
        self.stage = Stage::Expand { node: 0, by: 0 };
        if let Some(states) = states {
            let read = u32::from(self.payload.is_none());
            self.take(
                Node {
                    before: NONE,
                    character: 0,
                },
                [states.concat(), vec![read]].concat().into(),
                work,
            );
        }
    }

    /// Takes a text that has not been seen to stand where this one does; it is the answer where every test ends as asked.
    fn take(&mut self, node: Node, state: Box<[u32]>, work: &mut Work) {
        if self.seen.contains(&state) {
            return;
        }
        let mut rest = &state[..];
        let whole = state[self.size - 1] == 1;
        let ends = whole
            && self.runners.iter_mut().all(|runner| {
                let (own, others) = rest.split_at(runner.size());
                rest = others;
                runner.ends(own, work)
            });
        self.nodes.push(node);
        if ends {
            self.stage = Stage::Ended(Answer::Text(self.text()));
            return;
        }
        self.states.extend_from_slice(&state);
        self.seen.insert(state);
    }

    /// The text of the node taken last.
    fn text(&self) -> Text {
        let mut characters = Vec::new();
        let mut node = self.nodes[self.nodes.len() - 1];
        while node.before != NONE {
            characters.push(node.character);
            node = self.nodes[node.before as usize];
        }
        let mut text: Vec<u16> = Vec::new();
        for character in characters.into_iter().rev() {
            match &self.payload {
                Some(payload) if character == PAYLOAD => text.extend(payload.units()),
                _ => text.extend(units(character)),
            }
        }
        Text::from_units(&text)
    }

    fn expand(&mut self, node: usize, by: usize, work: &mut Work) {
        if node == self.nodes.len() {
            let proven = !self.runners.iter().any(|runner| runner.left_out);
            self.stage = Stage::Ended(if proven {
                Answer::None
            } else {
                Answer::Unproven
            });
            return;
        }
        let Some(&character) = self.characters.get(by) else {
            self.stage = Stage::Expand {
                node: node + 1,
                by: 0,
            };
            return;
        };
        self.stage = Stage::Expand { node, by: by + 1 };
        // A lead and a trail beside each other are one character, which has its own.
        if is_trail(character) && is_lead(self.nodes[node].character) {
            return;
        }
        let mut state: Box<[u32]> = self.states[node * self.size..(node + 1) * self.size].into();
        if character == PAYLOAD {
            // Once.
            if std::mem::replace(&mut state[self.size - 1], 1) == 1 {
                return;
            }
            work.charge(
                self.payload
                    .as_ref()
                    .map_or(0, |payload| payload.len() as u64),
            );
        }
        let mut rest = &mut state[..];
        for runner in &mut self.runners {
            let (own, others) = std::mem::take(&mut rest).split_at_mut(runner.size());
            rest = others;
            let on = match &self.payload {
                Some(payload) if character == PAYLOAD => runner.read(own, payload),
                _ => runner.step(own, character),
            };
            if !on {
                return;
            }
        }
        for runner in &mut self.runners {
            if let Kind::Pattern(automaton, _) = &mut runner.kind {
                work.charge(std::mem::take(&mut automaton.visited));
            }
        }
        let before = u32::try_from(node).expect("2^32 texts, more than memory holds");
        self.take(Node { before, character }, state, work);
    }
}
