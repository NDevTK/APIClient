//! The search for a shortest text that every test answers as asked.

use crate::alphabet::{Alphabet, Classes, is_lead, is_trail, units};
use crate::capture::Captured;
use crate::pattern::Automaton;
use crate::stage::{Stage, in_case, reach};
use crate::test::{Counter, Test};
use renderer_base::{Text, Work, decode};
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
    /// What lies between the text sought and the string the question was about, from the text on. [`crate::is_counted`] holds of them.
    pub stages: Vec<Stage>,
}

impl From<(Test, bool)> for Question {
    fn from((test, yes): (Test, bool)) -> Question {
        Question {
            test,
            yes,
            stages: Vec::new(),
        }
    }
}

/// A test that runs beside the others, and the answer it has to give.
pub(crate) struct Runner {
    kind: Kind,
    yes: bool,
    /// Those before the first group of a match, which has the others and the test in it.
    stages: Vec<Stage>,
    /// Whether a text was left out that the test does not hold.
    left_out: bool,
    /// Whether the unit at hand is a `%` by itself. A decoding does not take it: escapes come whole.
    pub is_alone: bool,
    /// Whether a stage puts it in a case.
    is_cased: bool,
}

enum Kind {
    Counter(Counter),
    Pattern(Automaton, Arc<Program>),
    Captured(Box<Captured>, Arc<Program>),
}

/// What a runner tells characters apart by. The characters of a decoded text have escapes too.
struct Teller {
    is_decoded: bool,
    /// Whether a stage puts them in a case.
    is_cased: bool,
    by: Tells,
}

enum Tells {
    /// Units, as ranges.
    Units(Vec<(u16, u16)>),
    /// How many escapes spell one, and the unit that may be a space.
    Escapes,
    /// A letter and the same in the other case are one behind it, and apart before.
    Case,
    /// What the instructions of a program read, a code point at a time or a unit.
    Program(Arc<Program>, bool),
}

/// What came of a unit at the stages.
enum Passed {
    /// It is not in the text that is asked about, or its escape goes on.
    Out,
    Through(u16),
    /// The decoding at the stage numbered so made this character.
    Decoded(usize, u32),
    /// The text has no decoding.
    Error,
}

/// How many units are left from one on, itself included; `None` for more than any stage asks.
type Left = Option<u32>;

impl Runner {
    /// `None` where no automaton holds the test or a group before it.
    fn new(test: &Test, yes: bool, stages: &[Stage]) -> Option<Runner> {
        let is_capture = |stage: &Stage| matches!(stage, Stage::Capture(_));
        let at = stages.iter().position(is_capture).unwrap_or(stages.len());
        let (kind, yes) = match (stages.get(at), test) {
            (Some(Stage::Capture(of)), _) => {
                let captured = Captured::new(of, Runner::new(test, yes, &stages[at + 1..])?)?;
                // A text without the group has neither answer, so the group's own is what is asked.
                (Kind::Captured(captured.into(), of.program.clone()), true)
            }
            (_, Test::Pattern(program)) => {
                let automaton = Automaton::new(program.clone())?;
                (Kind::Pattern(automaton, program.clone()), yes)
            }
            (_, test) => {
                let counter = Counter::new(test).expect("every test but a pattern has a counter");
                (Kind::Counter(counter), yes)
            }
        };
        let is_case = |stage: &Stage| matches!(stage, Stage::Case { .. });
        Some(Runner {
            is_cased: stages[..at].iter().any(is_case),
            kind,
            yes,
            stages: stages[..at].to_vec(),
            left_out: false,
            is_alone: false,
        })
    }

    /// Puts what it tells characters apart by to the others. `behind`: whether the text that comes to it is decoded, and whether it is in a case.
    fn tells(&self, (mut is_decoded, is_cased): (bool, bool), tellers: &mut Vec<Teller>) {
        let is_cased = is_cased || self.is_cased;
        let mut tell = |is_decoded, by| {
            tellers.push(Teller {
                is_decoded,
                is_cased,
                by,
            })
        };
        for stage in &self.stages {
            match stage {
                Stage::Split(split) => {
                    tell(is_decoded, Tells::Units(vec![(split.unit, split.unit)]));
                }
                Stage::Decode { .. } => {
                    is_decoded = true;
                    tell(is_decoded, Tells::Escapes);
                }
                Stage::Case { .. } => tell(is_decoded, Tells::Case),
                Stage::Around(..) | Stage::Cut(_) => {}
                Stage::Capture(_) => unreachable!("a group has what is behind it"),
            }
        }
        match &self.kind {
            Kind::Counter(counter) => tell(is_decoded, Tells::Units(counter.units())),
            Kind::Pattern(automaton, program) => tell(
                is_decoded,
                Tells::Program(program.clone(), automaton.code_points()),
            ),
            Kind::Captured(captured, program) => {
                tell(
                    is_decoded,
                    Tells::Program(program.clone(), captured.code_points()),
                );
                captured.inner().tells((is_decoded, is_cased), tellers);
            }
        }
    }

    /// Whether what is asked in it takes the two halves of a character for one.
    fn reads_code_points(&self) -> bool {
        match &self.kind {
            Kind::Counter(_) => false,
            Kind::Pattern(automaton, _) => automaton.code_points(),
            Kind::Captured(captured, _) => {
                captured.code_points() || captured.inner().reads_code_points()
            }
        }
    }

    fn has_left_out(&self) -> bool {
        self.left_out
            || match &self.kind {
                Kind::Captured(captured, _) => captured.inner().has_left_out(),
                Kind::Counter(_) | Kind::Pattern(..) => false,
            }
    }

    /// The numbers of its state: the test's, then for each stage the units that came to it, or those a split counts, as far as
    /// it counts them.
    fn size(&self) -> usize {
        self.test_size() + self.stages.len()
    }

    fn test_size(&self) -> usize {
        match &self.kind {
            Kind::Counter(_) => 2,
            Kind::Pattern(..) | Kind::Captured(..) => 1,
        }
    }

    /// Reads a character that comes to the stage numbered so; whether the answer can still come out as asked. Decided, the
    /// state is one for all.
    pub fn step(&mut self, state: &mut [u32], stage: usize, c: u32, left: Left) -> bool {
        // A character is two units at most, and each comes out as one, or as the two of a character it is the last escape of.
        let (mut passed, mut count) = ([0; 4], 0);
        self.left_out |= self.is_cased && c >= 0x80;
        for (i, unit) in units(c).enumerate() {
            let left = left.map(|left| left - i as u32);
            // Units that wait at a stage: a second one only where a decoding made two, and the halves of a character are none that another takes for more.
            let mut waiting = [(stage, unit, left); 2];
            let mut waits = 1;
            while waits > 0 {
                waits -= 1;
                let (from, unit, left) = waiting[waits];
                match self.pass(state, from, unit, left) {
                    Passed::Out => {}
                    Passed::Through(unit) => {
                        passed[count] = unit;
                        count += 1;
                    }
                    Passed::Decoded(at, character) => {
                        // The last first.
                        let units: Vec<u16> = units(character).collect();
                        for unit in units.into_iter().rev() {
                            waiting[waits] = (at + 1, unit, None);
                            waits += 1;
                        }
                    }
                    Passed::Error => return false,
                }
            }
        }
        let size = self.test_size();
        let state = &mut state[..size];
        let mut characters = char::decode_utf16(passed[..count].iter().copied());
        let is_pair = c > 0xFFFF;
        characters.all(|c| match c {
            Ok(c) => self.test(state, c.into()),
            Err(half) => {
                // Half of a character past the BMP: which others are like it the classes do not say of a pattern's.
                self.left_out |= is_pair && !matches!(self.kind, Kind::Counter(_));
                self.test(state, half.unpaired_surrogate().into())
            }
        })
    }

    /// Takes a unit through the stages from this one on, as far as it goes as it is.
    fn pass(&self, state: &mut [u32], from: usize, mut unit: u16, mut left: Left) -> Passed {
        let size = self.test_size();
        for (i, stage) in self.stages.iter().enumerate().skip(from) {
            let at = &mut state[size + i];
            match stage {
                Stage::Around(_, after) => left = left.map(|left| left + after.len() as u32),
                Stage::Cut(cut) => {
                    let inside = cut.has(*at, left);
                    if inside {
                        left = cut.left(*at, left);
                    }
                    *at = (*at + 1).min(cut.most());
                    if !inside {
                        return Passed::Out;
                    }
                }
                Stage::Split(split) => {
                    let inside = split.has(*at, unit);
                    *at = (*at + u32::from(unit == split.unit)).min(split.most());
                    if !inside {
                        return Passed::Out;
                    }
                }
                Stage::Case { upper } => unit = in_case(unit, *upper),
                Stage::Capture(_) => unreachable!("a group has what is behind it"),
                Stage::Decode { .. } if self.is_alone => return Passed::Error,
                Stage::Decode { plus } => {
                    let Some((next, character)) = decode::step(*at, unit, *plus) else {
                        return Passed::Error;
                    };
                    *at = next;
                    return character
                        .map_or(Passed::Out, |character| Passed::Decoded(i, character));
                }
            }
        }
        Passed::Through(unit)
    }

    fn test(&mut self, state: &mut [u32], c: u32) -> bool {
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
                    state[0] = automaton.step(state[0], c);
                } else {
                    units(c).for_each(|unit| state[0] = automaton.step(state[0], u32::from(unit)));
                }
                automaton.decided(state[0])
            }
            Kind::Captured(captured, _) => {
                if captured.code_points() {
                    state[0] = captured.step(state[0], c, self.is_alone);
                } else {
                    // Its halves come one by one to what is asked of the group.
                    self.left_out |= c > 0xFFFF && captured.inner().reads_code_points();
                    for unit in units(c) {
                        state[0] = captured.step(state[0], unit.into(), self.is_alone);
                    }
                }
                Captured::decided(state[0])
            }
        };
        decided.is_none_or(|yes| yes == self.yes)
    }

    /// The state that a text sought of this length begins in; `None` where the answer cannot come out as asked any more.
    pub fn begin(&mut self, length: Left, work: &mut Work) -> Option<Vec<u32>> {
        let (mut state, decided) = match &mut self.kind {
            Kind::Counter(counter) => {
                let begin = counter.begin();
                (vec![begin.0, begin.1], counter.decided(begin))
            }
            Kind::Pattern(automaton, _) => (vec![automaton.begin()], None),
            Kind::Captured(captured, _) => {
                let begin = captured.begin();
                (vec![begin], Captured::decided(begin))
            }
        };
        if decided.is_some_and(|yes| yes != self.yes) {
            return None;
        }
        state.resize(self.size(), 0);
        // What comes to each stage is this long.
        let mut lengths = vec![length];
        for stage in &self.stages {
            let length = lengths[lengths.len() - 1];
            lengths.push(match stage {
                Stage::Around(before, after) => {
                    length.map(|length| length + (before.len() + after.len()) as u32)
                }
                Stage::Cut(cut) => cut.length(length),
                Stage::Case { .. } => length,
                // No stage behind it asks: see `is_counted`.
                Stage::Split(_) | Stage::Decode { .. } | Stage::Capture(_) => None,
            });
        }
        // The text around the outermost comes first.
        for i in (0..self.stages.len()).rev() {
            if let Stage::Around(before, after) = &self.stages[i] {
                let left = lengths[i].map(|length| length + after.len() as u32);
                let before = before.clone();
                work.charge(before.len() as u64);
                if !self.read(&mut state, i + 1, &before, left) {
                    return None;
                }
            }
        }
        Some(state)
    }

    /// Reads a text that is given and comes to this stage, with so many units behind it; whether the answer can still come
    /// out as asked.
    fn read(&mut self, state: &mut [u32], stage: usize, text: &Text, behind: Left) -> bool {
        let mut left = behind.map(|behind| behind + text.len() as u32);
        let mut characters = char::decode_utf16(text.units());
        characters.all(|c| {
            let c = c.map_or_else(|e| u32::from(e.unpaired_surrogate()), u32::from);
            let on = self.step(state, stage, c, left);
            left = left.map(|left| left - units(c).count() as u32);
            on
        })
    }

    /// Whether the text that ends here has the answer, with what stands behind it.
    pub fn ends(&mut self, state: &[u32], work: &mut Work) -> bool {
        let mut state = state.to_vec();
        for i in 0..self.stages.len() {
            if let Stage::Around(_, after) = &self.stages[i]
                && !after.is_empty()
            {
                let after = after.clone();
                work.charge(after.len() as u64);
                if !self.read(&mut state, i + 1, &after, Some(0)) {
                    return false;
                }
            }
        }
        let size = self.test_size();
        // A text that ends in an escape spells none.
        let open = |(stage, at): (&Stage, &u32)| {
            matches!(stage, Stage::Decode { .. }) && !decode::ends(*at)
        };
        if self.stages.iter().zip(&state[size..]).any(open) {
            return false;
        }
        self.answers(&state[..size])
    }

    fn answers(&mut self, state: &[u32]) -> bool {
        let answer = match &mut self.kind {
            Kind::Counter(counter) => counter.answer((state[0], state[1])),
            Kind::Pattern(automaton, _) => Some(automaton.matches(state[0])),
            Kind::Captured(captured, _) => Some(captured.answers(state[0])),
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

const CAPITALS: (u32, u32) = (0x41, 0x5A);
const SMALL: (u32, u32) = (0x61, 0x7A);

/// The ASCII letters of these in the other case.
fn others((first, last): (u32, u32)) -> impl Iterator<Item = (u32, u32)> {
    let of = move |(from, to): (u32, u32)| {
        let (first, last) = (first.max(from), last.min(to));
        (first <= last).then_some((first ^ 0x20, last ^ 0x20))
    };
    [CAPITALS, SMALL].into_iter().filter_map(of)
}

/// No node: the empty text goes on from none.
const NONE: u32 = u32::MAX;
/// The payload, where a character is named.
const PAYLOAD: u32 = u32::MAX;
/// With this bit a character is spelled by its escapes.
///
/// Where a stage decodes, a text is sought whose escapes are whole, one character of each group for each length of escapes: any
/// other text that spells one gives the same answers, as long as no test looks at the escapes themselves.
const ESCAPED: u32 = 1 << 31;

fn escaped(character: u32) -> Option<Text> {
    let spelled = char::from_u32(character & !ESCAPED).filter(|_| character & ESCAPED != 0);
    spelled.map(decode::escapes)
}

/// A search in progress. It is no path's state: it follows from the alphabet and the tests alone.
pub struct Search {
    alphabet: Alphabet,
    runners: Vec<Runner>,
    held: usize,
    classes: Classes,
    /// What tells characters apart, those of a text that is not decoded first.
    tellers: Vec<Teller>,
    /// Where a text is decoded, the groups of the tests of a text that is not. Taken once the characters are listed.
    raw: Option<Classes>,
    /// Whether such a test looks at the digits of an escape, so that a text with others may have the answers that none has here.
    sees_escapes: bool,
    characters: Vec<u32>,
    nodes: Vec<Node>,
    /// What the text has to hold once, as it stands and whatever the alphabet is.
    payload: Option<Text>,
    /// The most units left that a stage asks for, if one counts from an end. A text then goes on in as many ways as it may
    /// come to that: at each character it either is so near its end or is not.
    reach: Option<u32>,
    /// Every node's state, in a row, `size` numbers each: the runners', then the units left, or `NONE` for more than `reach`,
    /// and 1 once the payload was read.
    states: Vec<u32>,
    size: usize,
    seen: HashSet<Box<[u32]>>,
    phase: Phase,
}

enum Phase {
    /// Lists what the teller tells apart, from its instruction numbered so on.
    Classes {
        teller: usize,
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
        // A test no automaton holds counts as any text in both its answers.
        let held = questions.into_iter().map(Q::into).filter_map(|asked| {
            let runner = Runner::new(&asked.test, asked.yes, &asked.stages)?;
            Some((runner, asked.stages))
        });
        let (mut runners, asked): (Vec<Runner>, Vec<Vec<Stage>>) = held.unzip();
        // Texts with broken escapes have a decoding as a form too. Those that are proposed for them have the same one, but another
        // length: only where nothing counts the text itself do they stand for all.
        let is_form = |stage: &Stage| matches!(stage, Stage::Decode { plus: true });
        let counts = |stages: &Vec<Stage>| {
            let before = stages.iter().take_while(|stage| !is_form(stage));
            let mut before = before.filter(|stage| match stage {
                Stage::Cut(cut) => cut.last.is_some() || cut.first.is_some() || cut.drop > 0,
                Stage::Decode { .. } => true,
                Stage::Around(..) | Stage::Split(_) | Stage::Capture(_) | Stage::Case { .. } => {
                    false
                }
            });
            before.next().is_some() || !stages.iter().any(is_form)
        };
        let has_form = asked.iter().any(|stages| stages.iter().any(is_form));
        // An escape that is known in part and sought in part is none of those proposed.
        let is_digit =
            |unit: u16| char::from_u32(unit.into()).is_some_and(|c| c.is_ascii_hexdigit());
        let is_parted = |stage: &Stage| match stage {
            Stage::Around(before, after) => {
                before.units().any(|unit| unit == u16::from(b'%'))
                    || after.unit(0).is_some_and(is_digit)
            }
            _ => false,
        };
        let parts = |stages: &Vec<Stage>| {
            let mut stages = stages.iter();
            stages.any(is_parted) && stages.any(|stage| matches!(stage, Stage::Decode { .. }))
        };
        // Of what is decoded twice, those that spell a `%` by three escapes are left out.
        let is_twice = |stages: &Vec<Stage>| {
            let decodes = stages
                .iter()
                .filter(|of| matches!(of, Stage::Decode { .. }));
            decodes.count() > 1
        };
        let sees_escapes = has_form && asked.iter().any(counts)
            || asked.iter().any(|stages| parts(stages) || is_twice(stages));
        let size = runners.iter().map(Runner::size).sum::<usize>() + 2;
        let reach = asked.iter().filter_map(|stages| reach(stages)).max();
        let mut tellers = Vec::new();
        for runner in &mut runners {
            runner.tells((false, false), &mut tellers);
        }
        tellers.sort_by_key(|teller| teller.is_decoded);
        Search {
            alphabet,
            held: runners.len(),
            runners,
            classes: Classes::default(),
            tellers,
            raw: None,
            sees_escapes,
            characters: Vec::new(),
            nodes: Vec::new(),
            payload: None,
            reach,
            states: Vec::new(),
            size,
            seen: HashSet::new(),
            phase: Phase::Classes { teller: 0, at: 0 },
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
        while !work.is_done() && !matches!(self.phase, Phase::Ended(_)) {
            work.charge(1);
            match self.phase {
                Phase::Classes { teller, at } => self.list(teller, at, work),
                Phase::Expand { node, by } => self.expand(node, by, work),
                Phase::Ended(_) => unreachable!("the loop ends with the search"),
            }
        }
        match &self.phase {
            Phase::Ended(answer) => answer.clone(),
            _ => Answer::More,
        }
    }

    fn list(&mut self, teller: usize, at: usize, work: &mut Work) {
        let classes = &mut self.classes;
        let Some(Teller {
            is_decoded,
            is_cased,
            by,
        }) = self.tellers.get(teller)
        else {
            self.characters = classes.representatives(&self.alphabet);
            if let Some(raw) = self.raw.take() {
                let spelled = |c: &u32| char::from_u32(*c).map(|c| ESCAPED | u32::from(c));
                let escaped: Vec<u32> = self.characters.iter().filter_map(spelled).collect();
                self.characters.extend(escaped);
                let digits = "0123456789abcdefABCDEF".bytes().map(u32::from);
                self.sees_escapes |= !raw.is_one(digits);
            }
            self.characters
                .extend(self.payload.is_some().then_some(PAYLOAD));
            work.charge(self.characters.len() as u64);
            self.begin(work);
            return;
        };
        if *is_decoded {
            self.raw.get_or_insert_with(|| classes.clone());
        }
        let more = match by {
            Tells::Units(ranges) => {
                for (first, last) in ranges {
                    let range = (u32::from(*first), u32::from(*last));
                    classes.units([range]);
                    if *is_cased {
                        classes.characters(others(range));
                    }
                    work.charge(1);
                }
                false
            }
            Tells::Escapes => {
                for range in [(0x80, 0x7FF), (0x800, 0xFFFF), (0x2B, 0x2B)] {
                    classes.characters([range]);
                }
                false
            }
            Tells::Case => {
                for range in [CAPITALS, SMALL] {
                    classes.characters([range]);
                }
                false
            }
            Tells::Program(program, code_points) => {
                let mut add = |ranges: &mut dyn Iterator<Item = (u32, u32)>| {
                    let ranges: Vec<(u32, u32)> = ranges.collect();
                    if *is_cased {
                        classes.characters(ranges.iter().copied().flat_map(others));
                    }
                    if *code_points {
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
        self.phase = if more {
            Phase::Classes { teller, at: at + 1 }
        } else {
            Phase::Classes {
                teller: teller + 1,
                at: 0,
            }
        };
    }

    /// Begins at the empty text, for texts of each length up to `reach` and for longer ones.
    fn begin(&mut self, work: &mut Work) {
        self.phase = Phase::Expand { node: 0, by: 0 };
        let lengths = self.reach.map_or(0..0, |reach| 0..reach + 1);
        for length in lengths.map(Some).chain([None]) {
            let states = self
                .runners
                .iter_mut()
                .map(|runner| runner.begin(length, work))
                .collect::<Option<Vec<_>>>();
            work.charge(1);
            let Some(states) = states else { continue };
            let ends = [length.unwrap_or(NONE), u32::from(self.payload.is_none())];
            let root = Node {
                before: NONE,
                character: 0,
            };
            self.take(root, [&states.concat()[..], &ends].concat().into(), work);
            if matches!(self.phase, Phase::Ended(_)) {
                return;
            }
        }
    }

    /// Takes a text that has not been seen to stand where this one does; it is the answer where every test ends as asked.
    fn take(&mut self, node: Node, state: Box<[u32]>, work: &mut Work) {
        if self.seen.contains(&state) {
            return;
        }
        let mut rest = &state[..];
        let left = state[self.size - 2];
        let whole = state[self.size - 1] == 1 && (left == 0 || self.reach.is_none());
        let ends = whole
            && self.runners.iter_mut().all(|runner| {
                let (own, others) = rest.split_at(runner.size());
                rest = others;
                runner.ends(own, work)
            });
        self.nodes.push(node);
        if ends {
            self.phase = Phase::Ended(Answer::Text(self.text()));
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
                _ => match escaped(character) {
                    Some(escapes) => text.extend(escapes.units()),
                    None => text.extend(units(character)),
                },
            }
        }
        Text::from_units(&text)
    }

    fn expand(&mut self, node: usize, by: usize, work: &mut Work) {
        if node == self.nodes.len() {
            let left_out = self.runners.iter().any(Runner::has_left_out);
            let proven = !left_out && !self.sees_escapes;
            self.phase = Phase::Ended(if proven {
                Answer::None
            } else {
                Answer::Unproven
            });
            return;
        }
        let Some(&character) = self.characters.get(by) else {
            self.phase = Phase::Expand {
                node: node + 1,
                by: 0,
            };
            return;
        };
        self.phase = Phase::Expand { node, by: by + 1 };
        // A lead and a trail beside each other are one character, which has its own.
        if is_trail(character) && is_lead(self.nodes[node].character) {
            return;
        }
        let from = node * self.size..(node + 1) * self.size;
        // What it stands for, where that is more than one character.
        let text = match character {
            PAYLOAD => self.payload.clone(),
            character => escaped(character),
        };
        let count = match &text {
            Some(text) => text.len() as u32,
            None => units(character).count() as u32,
        };
        work.charge(text.as_ref().map_or(0, |text| text.len() as u64));
        // The payload stands there once.
        if character == PAYLOAD && self.states[from.end - 1] == 1 {
            return;
        }
        // How many units are left before this character, where that is known.
        let known = Some(self.states[from.end - 2]).filter(|left| *left != NONE);
        let near = match (known, self.reach) {
            (Some(left), _) if left < count => return,
            (Some(left), _) => left..left + 1,
            (None, Some(reach)) => (reach + 1).max(count)..reach + 1 + count,
            (None, None) => 0..0,
        };
        let far = known.is_none().then_some(None);
        for left in near.map(Some).chain(far) {
            let state = self.states[from.clone()].into();
            self.go_on(node, character, text.as_ref(), (left, count), state, work);
            if matches!(self.phase, Phase::Ended(_)) {
                return;
            }
        }
    }

    /// The text of the node with the character more, `count` units, where so many are left before it.
    fn go_on(
        &mut self,
        node: usize,
        character: u32,
        text: Option<&Text>,
        (left, count): (Left, u32),
        mut state: Box<[u32]>,
        work: &mut Work,
    ) {
        let behind = left.map(|left| left - count);
        state[self.size - 2] = behind.unwrap_or(NONE);
        state[self.size - 1] |= u32::from(character == PAYLOAD);
        let mut rest = &mut state[..];
        for runner in &mut self.runners {
            let (own, others) = std::mem::take(&mut rest).split_at_mut(runner.size());
            rest = others;
            work.charge(1);
            let on = match text {
                Some(text) => runner.read(own, 0, text, behind),
                None => {
                    runner.is_alone = character == u32::from(b'%');
                    let on = runner.step(own, 0, character, left);
                    runner.is_alone = false;
                    on
                }
            };
            if !on {
                return;
            }
        }
        for runner in &mut self.runners {
            work.charge(match &mut runner.kind {
                Kind::Counter(_) => 0,
                Kind::Pattern(automaton, _) => std::mem::take(&mut automaton.visited),
                Kind::Captured(captured, _) => captured.visited(),
            });
        }
        let before = u32::try_from(node).expect("2^32 texts, more than memory holds");
        self.take(Node { before, character }, state, work);
    }
}
