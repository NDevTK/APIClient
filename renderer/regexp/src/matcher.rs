//! ECMA-262 §22.2.2 Pattern Semantics, run: a backtracking search in the standard's order.
//!
//! A match in progress is a few numbers and one list of words, so a copy of both goes on by itself. The list holds the
//! registers and, above them, what to do when the way taken fails, the last first. Every write to a register while a way back
//! exists leaves its old value there.

use crate::flags::Flags;
use crate::program::{Instruction, Program};
use crate::set::Set;
use renderer_base::{Text, Work};
use unicode::Case;

/// What a match goes over, and the list of words it keeps: it reads the one while it changes the other, and both may lie in
/// one memory.
pub trait Space {
    /// The text's units, fewer than 2^32 - 1.
    fn length(&self) -> u32;
    fn unit(&self, at: u32) -> u32;
    /// How many words there are.
    fn words(&self) -> usize;
    fn word(&self, at: usize) -> u32;
    fn set(&mut self, at: usize, word: u32);
    fn push(&mut self, word: u32);
    /// Drops all from the word numbered `length` on.
    fn cut(&mut self, length: usize);
}

/// The space of a match outside of a world.
struct Own<'a, U> {
    text: &'a [U],
    words: &'a mut Vec<u32>,
}

impl<U: Copy + Into<u32>> Space for Own<'_, U> {
    #[inline(always)]
    fn length(&self) -> u32 {
        self.text.len() as u32
    }

    #[inline(always)]
    fn unit(&self, at: u32) -> u32 {
        self.text[at as usize].into()
    }

    #[inline(always)]
    fn words(&self) -> usize {
        self.words.len()
    }

    #[inline(always)]
    fn word(&self, at: usize) -> u32 {
        self.words[at]
    }

    #[inline(always)]
    fn set(&mut self, at: usize, word: u32) {
        self.words[at] = word;
    }

    #[inline(always)]
    fn push(&mut self, word: u32) {
        self.words.push(word);
    }

    #[inline(always)]
    fn cut(&mut self, length: usize) {
        self.words.truncate(length);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// The work given is used up; step again.
    More,
    /// The pattern matches; [`Match::group`] says what.
    Found,
    None,
}

/// The numbers of a match beside its list.
pub const PARTS: usize = 7;

/// How many characters that only a set is asked of are looked at for one unit of work: together they take no longer than another
/// instruction.
const SPAN: u32 = 8;

/// A register that was never written.
const UNSET: u32 = u32::MAX;

/// What a way back is, in the last word of its entry, whose other bits are an instruction or a register.
mod way {
    /// `[at]`: goes on at the instruction from there.
    pub const GO: u32 = 0;
    /// `[value]`: gives the register its old value, and fails on.
    pub const PUT: u32 = 1;
    /// `[low, at]`: the run numbered so gives back a character, down to `low`.
    pub const LESS: u32 = 2;
    /// `[left, at]`: the run numbered so reads a character more, `left` at most.
    pub const MORE: u32 = 3;
    /// `[at, outer]`: the look numbered so has not matched. `outer` is where the look around it stands, 0 for none.
    pub const LOOK: u32 = 4;
    pub const BITS: u32 = 3;
}

/// A match in progress, beside the words it keeps in its space.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Matcher {
    /// Where in the text this attempt began.
    start: u32,
    at: u32,
    /// The next instruction.
    next: u32,
    /// How far the instruction is that rests in its middle, and a place it keeps.
    done: u32,
    kept: u32,
    /// Where the entry of the innermost look ends, 0 for none.
    look: u32,
    stage: Stage,
}

/// A match in progress with its words.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Match {
    matcher: Matcher,
    words: Vec<u32>,
}

impl Match {
    /// See [`Matcher::new`].
    pub fn new(at: u32) -> Match {
        Match {
            matcher: Matcher::new(at),
            words: Vec::new(),
        }
    }

    /// Goes on until the work is used up or the match is decided. `program` and `text` are the same at every step.
    pub fn step(&mut self, program: &Program, text: &Text, work: &mut Work) -> Outcome {
        assert!(
            text.len() < UNSET as usize,
            "a text of 2^32 units, longer than any String"
        );
        let words = &mut self.words;
        match text {
            Text::Latin1(text) => self.matcher.step(program, &mut Own { text, words }, work),
            Text::Units(text) => self.matcher.step(program, &mut Own { text, words }, work),
        }
    }

    /// See [`Matcher::group`].
    pub fn group(&self, group: u32) -> Option<(u32, u32)> {
        let word = |at: u32| self.words[at as usize];
        self.matcher.bounds((word(group * 2), word(group * 2 + 1)))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    /// Makes the registers.
    Registers,
    /// Looks for the next place where an attempt may begin.
    Seek,
    Run,
    /// The way taken fails.
    Fail,
    Ended(Outcome),
}

/// The text as a pattern reads it: in units, or in code points.
struct Reader<'a, S> {
    space: &'a mut S,
    code_points: bool,
}

impl<S: Space> Reader<'_, S> {
    /// The character behind `at`, and where it ends.
    #[inline(always)]
    fn forward(&self, at: u32) -> Option<(u32, u32)> {
        if at >= self.space.length() {
            return None;
        }
        let unit = self.space.unit(at);
        if self.code_points && unit & 0xFC00 == 0xD800 && at + 1 < self.space.length() {
            let trail = self.space.unit(at + 1);
            if trail & 0xFC00 == 0xDC00 {
                return Some((
                    0x1_0000 + ((unit - 0xD800) << 10) + (trail - 0xDC00),
                    at + 2,
                ));
            }
        }
        Some((unit, at + 1))
    }

    /// The character before `at`, and where it begins.
    #[inline(always)]
    fn backward(&self, at: u32) -> Option<(u32, u32)> {
        let last = at.checked_sub(1)?;
        let unit = self.space.unit(last);
        if self.code_points && unit & 0xFC00 == 0xDC00 && last > 0 {
            let lead = self.space.unit(last - 1);
            if lead & 0xFC00 == 0xD800 {
                return Some((
                    0x1_0000 + ((lead - 0xD800) << 10) + (unit - 0xDC00),
                    last - 1,
                ));
            }
        }
        Some((unit, last))
    }

    #[inline(always)]
    fn read(&self, at: u32, back: bool) -> Option<(u32, u32)> {
        if back {
            self.backward(at)
        } else {
            self.forward(at)
        }
    }
}

/// §12.3 LineTerminator.
fn ends_line(unit: u32) -> bool {
    matches!(unit, 0x0A | 0x0D | 0x2028 | 0x2029)
}

fn capture(space: &impl Space, group: u32) -> (u32, u32) {
    let register = group as usize * 2;
    (space.word(register), space.word(register + 1))
}

impl Matcher {
    /// A match that begins at `at` or, but for a sticky pattern, behind it: §22.2.7.2 RegExpBuiltinExec from its `lastIndex`
    /// on, which is no greater than the text's length. Its space has no words yet.
    pub fn new(at: u32) -> Matcher {
        Matcher {
            start: at,
            at,
            next: 0,
            done: 0,
            kept: 0,
            look: 0,
            stage: Stage::Registers,
        }
    }

    /// The numbers a match rests as beside its words.
    pub fn numbers(self) -> [u32; PARTS] {
        let stage = match self.stage {
            Stage::Registers => 0,
            Stage::Seek => 1,
            Stage::Run => 2,
            Stage::Fail => 3,
            Stage::Ended(Outcome::Found) => 4,
            Stage::Ended(_) => 5,
        };
        [
            self.start, self.at, self.next, self.done, self.kept, self.look, stage,
        ]
    }

    /// The match that rested as these numbers. They are another match's or none's only by a fault of the caller's.
    pub fn of(numbers: [u32; PARTS]) -> Matcher {
        let [start, at, next, done, kept, look, stage] = numbers;
        let stage = match stage {
            0 => Stage::Registers,
            1 => Stage::Seek,
            2 => Stage::Run,
            3 => Stage::Fail,
            4 => Stage::Ended(Outcome::Found),
            5 => Stage::Ended(Outcome::None),
            _ => panic!("a match rests in stage {stage}, which there is none of"),
        };
        Matcher {
            start,
            at,
            next,
            done,
            kept,
            look,
            stage,
        }
    }

    /// Where the group begins and ends once the pattern is found, 0 being the whole match; `None` where it matched nothing.
    pub fn group(&self, space: &impl Space, group: u32) -> Option<(u32, u32)> {
        self.bounds(capture(space, group))
    }

    /// The same from the group's two words, which stand at twice its number in the space.
    pub fn bounds(&self, (begin, end): (u32, u32)) -> Option<(u32, u32)> {
        debug_assert_eq!(
            self.stage,
            Stage::Ended(Outcome::Found),
            "a group is asked for before the match is found"
        );
        (begin != UNSET).then_some((begin, end))
    }

    /// Goes on until the work is used up or the match is decided. `program` and the space's text are the same at every step,
    /// and its words are as the last step left them.
    pub fn step(&mut self, program: &Program, space: &mut impl Space, work: &mut Work) -> Outcome {
        let code_points = program.flags.code_points();
        self.run(program, &mut Reader { space, code_points }, work)
    }

    #[inline]
    fn push<S: Space>(&mut self, on: &mut Reader<'_, S>, words: &[u32], way: u32, of: u32) {
        debug_assert!(
            of < 1 << (32 - way::BITS),
            "an instruction or a register past what an entry names"
        );
        words.iter().for_each(|&word| on.space.push(word));
        on.space.push(of << way::BITS | way);
    }

    #[inline]
    fn put<S: Space>(&mut self, on: &mut Reader<'_, S>, register: u32, value: u32) {
        let old = on.space.word(register as usize);
        if old != value {
            self.push(on, &[old], way::PUT, register);
            on.space.set(register as usize, value);
        }
    }

    fn pop<S: Space>(&mut self, on: &mut Reader<'_, S>) -> u32 {
        let last = on.space.words() - 1;
        let word = on.space.word(last);
        on.space.cut(last);
        word
    }

    fn run<S: Space>(
        &mut self,
        program: &Program,
        on: &mut Reader<'_, S>,
        work: &mut Work,
    ) -> Outcome {
        while !work.is_done() {
            match self.stage {
                Stage::Registers => {
                    if on.space.words() < program.registers as usize {
                        on.space.push(UNSET);
                    } else {
                        self.stage = Stage::Seek;
                        // With `u` or `v` the character that holds `lastIndex` is the first, so from between two units of one
                        // the match begins before them.
                        let joined =
                            |at| on.backward(at).is_some_and(|(_, begins)| begins + 1 < at);
                        if self.start < on.space.length() && joined(self.start + 1) {
                            self.start -= 1;
                        }
                    }
                }
                Stage::Seek => {
                    for _ in 0..SPAN {
                        self.seek(program, on);
                        if self.stage != Stage::Seek {
                            break;
                        }
                    }
                }
                Stage::Run => self.instruction(program, on),
                Stage::Fail => self.fail(program, on),
                Stage::Ended(outcome) => return outcome,
            }
            work.charge(1);
        }
        match self.stage {
            Stage::Ended(outcome) => outcome,
            _ => Outcome::More,
        }
    }

    /// Begins an attempt at `start`, or goes to the next place if none can begin here.
    #[inline]
    fn seek<S: Space>(&mut self, program: &Program, on: &mut Reader<'_, S>) {
        let character = on.forward(self.start);
        let begins = match program.first {
            Some(first) => character.is_some_and(|(c, _)| program.sets[first as usize].has(c)),
            None => !program.anchored || self.start == 0,
        };
        if begins {
            (self.at, self.next, self.done, self.look) = (self.start, 0, 0, 0);
            self.stage = Stage::Run;
        } else {
            self.after(program, character.map(|(_, end)| end));
        }
    }

    /// Goes to the next place an attempt may begin at.
    fn after(&mut self, program: &Program, next: Option<u32>) {
        match next {
            Some(next) if !program.flags.has(Flags::STICKY) && !program.anchored => {
                self.start = next;
                self.stage = Stage::Seek;
            }
            _ => self.stage = Stage::Ended(Outcome::None),
        }
    }

    /// Takes the way back that was left last.
    fn fail<S: Space>(&mut self, program: &Program, on: &mut Reader<'_, S>) {
        if on.space.words() == program.registers as usize {
            let next = on.forward(self.start).map(|(_, end)| end);
            self.after(program, next);
            return;
        }
        let word = self.pop(on);
        let of = word >> way::BITS;
        match word & ((1 << way::BITS) - 1) {
            way::PUT => {
                let old = self.pop(on);
                on.space.set(of as usize, old);
            }
            way::GO => {
                self.at = self.pop(on);
                self.go(of);
            }
            way::LESS => {
                let Instruction::Run { back, .. } = program.code[of as usize] else {
                    unreachable!("a run's way back names another instruction")
                };
                let (at, low) = (self.pop(on), self.pop(on));
                let (_, less) = on.read(at, !back).expect("a run gives back what it read");
                if less != low {
                    self.push(on, &[low, less], way::LESS, of);
                }
                self.at = less;
                self.go(of + 1);
            }
            way::MORE => {
                let Instruction::Run { set, back, .. } = program.code[of as usize] else {
                    unreachable!("a run's way back names another instruction")
                };
                let (at, left) = (self.pop(on), self.pop(on));
                let set = &program.sets[set as usize];
                if let Some((_, end)) = on.read(at, back).filter(|(c, _)| set.has(*c)) {
                    let left = if left == u32::MAX { left } else { left - 1 };
                    if left > 0 {
                        self.push(on, &[left, end], way::MORE, of);
                    }
                    self.at = end;
                    self.go(of + 1);
                }
            }
            way::LOOK => {
                let Instruction::Look {
                    inverted, after, ..
                } = program.code[of as usize]
                else {
                    unreachable!("a look's way back names another instruction")
                };
                let (outer, at) = (self.pop(on), self.pop(on));
                self.look = outer;
                if inverted {
                    self.at = at;
                    self.go(after);
                }
            }
            _ => unreachable!("a way back of no kind"),
        }
    }

    #[inline(always)]
    fn go(&mut self, next: u32) {
        self.next = next;
        self.stage = Stage::Run;
    }

    /// Goes on behind the character that was read, or fails.
    #[inline(always)]
    fn take(&mut self, end: Option<u32>) {
        match end {
            Some(end) => {
                self.at = end;
                self.next += 1;
            }
            None => self.stage = Stage::Fail,
        }
    }

    #[inline]
    fn pass(&mut self, holds: bool) {
        if holds {
            self.next += 1;
        } else {
            self.stage = Stage::Fail;
        }
    }

    fn instruction<S: Space>(&mut self, program: &Program, on: &mut Reader<'_, S>) {
        let (at, next) = (self.at, self.next);
        match program.code[next as usize] {
            Instruction::Character { character, back } => {
                let read = on.read(at, back).filter(|(c, _)| *c == character);
                self.take(read.map(|(_, end)| end));
            }
            Instruction::Set { set, back } => {
                let set = &program.sets[set as usize];
                let read = on.read(at, back).filter(|(c, _)| set.has(*c));
                self.take(read.map(|(_, end)| end));
            }
            Instruction::Run {
                set,
                min,
                max,
                greedy,
                back,
            } => {
                for _ in 0..SPAN {
                    self.read_run(&program.sets[set as usize], (min, max), greedy, back, on);
                    if self.stage != Stage::Run || self.next != next {
                        break;
                    }
                }
            }
            Instruction::Start { lines } => {
                let before = on.backward(at);
                self.pass(before.is_none_or(|(c, _)| lines && ends_line(c)));
            }
            Instruction::End { lines } => {
                let behind = on.forward(at);
                self.pass(behind.is_none_or(|(c, _)| lines && ends_line(c)));
            }
            Instruction::Boundary { set, inverted } => {
                let set = &program.sets[set as usize];
                let before = on.backward(at).is_some_and(|(c, _)| set.has(c));
                let behind = on.forward(at).is_some_and(|(c, _)| set.has(c));
                self.pass((before != behind) != inverted);
            }
            Instruction::Jump { to } => self.next = to,
            Instruction::Split { later } => {
                self.push(on, &[at], way::GO, later);
                self.next = next + 1;
            }
            Instruction::Mark { register } => {
                self.put(on, register, at);
                self.next = next + 1;
            }
            Instruction::Zero { register } => {
                self.put(on, register, 0);
                self.next = next + 1;
            }
            Instruction::Capture { group, from, back } => {
                let from = on.space.word(from as usize);
                let (begin, end) = if back { (at, from) } else { (from, at) };
                debug_assert!(begin <= end, "a group ends before it begins");
                self.put(on, group * 2, begin);
                self.put(on, group * 2 + 1, end);
                self.next = next + 1;
            }
            Instruction::Clear { after, to } => {
                // One group at a time: a loop may hold any number.
                let group = after + 1 + self.done;
                self.put(on, group * 2, UNSET);
                self.put(on, group * 2 + 1, UNSET);
                self.proceed(group == to);
            }
            Instruction::Loop {
                count,
                min,
                max,
                greedy,
                exit,
            } => {
                let count = on.space.word(count as usize);
                if count < min {
                    self.next = next + 1;
                } else if max != u32::MAX && count >= max {
                    self.next = exit;
                } else {
                    self.either(on, greedy, exit);
                }
            }
            Instruction::Repeat { greedy, exit } => self.either(on, greedy, exit),
            Instruction::Next {
                count,
                min,
                most,
                mark,
                head,
            } => {
                let run = count.map_or(0, |register| on.space.word(register as usize));
                if run >= min && on.space.word(mark as usize) == at {
                    self.stage = Stage::Fail;
                    return;
                }
                if let Some(register) = count.filter(|_| run < most) {
                    self.put(on, register, run + 1);
                }
                self.next = head;
            }
            Instruction::Look {
                groups_after,
                groups_to,
                ..
            } => {
                // The look's own ways back go when it matches, so what it writes over is kept before it begins.
                let group = groups_after + 1 + self.done;
                if group <= groups_to {
                    let (begin, end) = capture(on.space, group);
                    self.push(on, &[begin], way::PUT, group * 2);
                    self.push(on, &[end], way::PUT, group * 2 + 1);
                    self.done += 1;
                    return;
                }
                self.push(on, &[at, self.look], way::LOOK, next);
                self.look = u32::try_from(on.space.words()).expect("2^32 words of ways back");
                self.proceed(true);
            }
            Instruction::Held => {
                on.space.cut(self.look as usize);
                let of = self.pop(on) >> way::BITS;
                let (outer, at) = (self.pop(on), self.pop(on));
                let Instruction::Look {
                    inverted, after, ..
                } = program.code[of as usize]
                else {
                    unreachable!("a look's way back names another instruction")
                };
                self.look = outer;
                if inverted {
                    self.stage = Stage::Fail;
                } else {
                    self.at = at;
                    self.next = after;
                }
            }
            Instruction::Reference { list, case, back } => {
                self.reference(&program.lists[list as usize], case, back, on);
            }
            Instruction::Match => {
                on.space.set(0, self.start);
                on.space.set(1, at);
                self.stage = Stage::Ended(Outcome::Found);
            }
        }
    }

    /// Goes on inside an instruction that takes several units of work, or behind it at its end.
    #[inline]
    fn proceed(&mut self, ended: bool) {
        if ended {
            (self.done, self.kept) = (0, 0);
            self.next += 1;
        } else {
            self.done += 1;
        }
    }

    /// Fails in the middle of such an instruction.
    fn stop(&mut self) {
        (self.done, self.kept) = (0, 0);
        self.stage = Stage::Fail;
    }

    fn either<S: Space>(&mut self, on: &mut Reader<'_, S>, greedy: bool, exit: u32) {
        let body = self.next + 1;
        let (now, later) = if greedy { (body, exit) } else { (exit, body) };
        self.push(on, &[self.at], way::GO, later);
        self.next = now;
    }

    /// One character more of a run. `done` counts them, and `kept` is where it had read its fewest.
    #[inline]
    fn read_run<S: Space>(
        &mut self,
        set: &Set,
        (min, max): (u32, u32),
        greedy: bool,
        back: bool,
        on: &mut Reader<'_, S>,
    ) {
        let of = self.next;
        if self.done == min {
            self.kept = self.at;
            if !greedy {
                if max > min {
                    let left = if max == u32::MAX { max } else { max - min };
                    self.push(on, &[left, self.at], way::MORE, of);
                }
                self.proceed(true);
                return;
            }
        }
        let read = if self.done == max {
            None
        } else {
            on.read(self.at, back).filter(|(c, _)| set.has(*c))
        };
        match read {
            Some((_, end)) => {
                self.at = end;
                self.done += 1;
            }
            None if self.done < min => self.stop(),
            None => {
                if self.kept != self.at {
                    self.push(on, &[self.kept, self.at], way::LESS, of);
                }
                self.proceed(true);
            }
        }
    }

    /// §22.2.2.7.2 BackreferenceMatcher: finds the group that matched, a group at a time, then compares, a character at a time.
    /// `done` counts the groups that had not, and `kept` the units compared.
    fn reference<S: Space>(
        &mut self,
        groups: &[u32],
        case: Option<Case>,
        back: bool,
        on: &mut Reader<'_, S>,
    ) {
        let Some(&group) = groups.get(self.done as usize) else {
            self.proceed(true);
            return;
        };
        let (begin, end) = capture(on.space, group);
        if begin == UNSET {
            self.done += 1;
            return;
        }
        let length = end - begin;
        let from = if back {
            self.at.checked_sub(length)
        } else {
            Some(self.at)
        };
        let Some(from) = from.filter(|from| on.space.length() - from >= length) else {
            self.stop();
            return;
        };
        if self.kept == length {
            self.at = if back { from } else { from + length };
            self.proceed(true);
            return;
        }
        let same = |a: u32, b: u32| a == b || case.is_some_and(|case| case.map(a) == case.map(b));
        match (on.forward(begin + self.kept), on.forward(from + self.kept)) {
            // Two characters that are one where case is ignored have one length.
            (Some((a, stop)), Some((b, _))) if same(a, b) => self.kept = stop - begin,
            _ => self.stop(),
        }
    }
}
