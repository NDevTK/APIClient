//! ECMA-262 §22.2.2 Pattern Semantics, run: a backtracking search in the standard's order.
//!
//! A match in progress is a few numbers and one list of words, so a copy of both goes on by itself. The list holds the
//! registers and, above them, what to do when the way taken fails, the last first. Every write to a register while a way back
//! exists leaves its old value there.

use crate::flags::Flags;
use crate::program::{Instruction, Program};
use crate::set::Set;
use renderer_base::{Text, Work};
use renderer_unicode::Case;

/// The list of words a match keeps, which only grows, shrinks and changes at a place.
pub trait Words {
    fn len(&self) -> usize;
    fn get(&self, at: usize) -> u32;
    fn set(&mut self, at: usize, word: u32);
    fn push(&mut self, word: u32);
    /// Drops all from the word numbered `length` on.
    fn cut(&mut self, length: usize);
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Words for Vec<u32> {
    #[inline]
    fn len(&self) -> usize {
        Vec::len(self)
    }

    #[inline]
    fn get(&self, at: usize) -> u32 {
        self[at]
    }

    #[inline]
    fn set(&mut self, at: usize, word: u32) {
        self[at] = word;
    }

    #[inline]
    fn push(&mut self, word: u32) {
        Vec::push(self, word);
    }

    #[inline]
    fn cut(&mut self, length: usize) {
        self.truncate(length);
    }
}

/// What a step came to.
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

/// A match in progress.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Match<W> {
    words: W,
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

/// A text's units, fewer than 2^32 - 1.
pub trait Units: Copy {
    fn length(self) -> u32;
    fn unit(self, at: u32) -> u32;
}

impl Units for &[u8] {
    #[inline(always)]
    fn length(self) -> u32 {
        self.len() as u32
    }

    #[inline(always)]
    fn unit(self, at: u32) -> u32 {
        u32::from(self[at as usize])
    }
}

impl Units for &[u16] {
    #[inline(always)]
    fn length(self) -> u32 {
        self.len() as u32
    }

    #[inline(always)]
    fn unit(self, at: u32) -> u32 {
        u32::from(self[at as usize])
    }
}

/// The text as a pattern reads it: in units, or in code points.
#[derive(Clone, Copy)]
struct Reader<T> {
    text: T,
    code_points: bool,
}

impl<T: Units> Reader<T> {
    /// The character behind `at`, and where it ends.
    #[inline(always)]
    fn forward(self, at: u32) -> Option<(u32, u32)> {
        if at >= self.text.length() {
            return None;
        }
        let unit = self.text.unit(at);
        if self.code_points && unit & 0xFC00 == 0xD800 && at + 1 < self.text.length() {
            let trail = self.text.unit(at + 1);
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
    fn backward(self, at: u32) -> Option<(u32, u32)> {
        let last = at.checked_sub(1)?;
        let unit = self.text.unit(last);
        if self.code_points && unit & 0xFC00 == 0xDC00 && last > 0 {
            let lead = self.text.unit(last - 1);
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
    fn read(self, at: u32, back: bool) -> Option<(u32, u32)> {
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

impl<W: Words> Match<W> {
    /// A match that begins at `at` or, but for a sticky pattern, behind it: §22.2.7.2 RegExpBuiltinExec from its `lastIndex`
    /// on, which is no greater than the text's length. `words` is empty.
    pub fn new(words: W, at: u32) -> Match<W> {
        debug_assert!(
            words.is_empty(),
            "a match begins in a list that holds something"
        );
        Match {
            words,
            start: at,
            at,
            next: 0,
            done: 0,
            kept: 0,
            look: 0,
            stage: Stage::Registers,
        }
    }

    /// The list and the numbers a match rests as: what a record of the world's holds between two steps.
    pub fn into_parts(self) -> (W, [u32; PARTS]) {
        let stage = match self.stage {
            Stage::Registers => 0,
            Stage::Seek => 1,
            Stage::Run => 2,
            Stage::Fail => 3,
            Stage::Ended(Outcome::Found) => 4,
            Stage::Ended(_) => 5,
        };
        let numbers = [
            self.start, self.at, self.next, self.done, self.kept, self.look, stage,
        ];
        (self.words, numbers)
    }

    /// The match that rested as these parts. The numbers are another match's or none's only by a fault of the caller's.
    pub fn from_parts(words: W, numbers: [u32; PARTS]) -> Match<W> {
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
        Match {
            words,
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
    pub fn group(&self, group: u32) -> Option<(u32, u32)> {
        debug_assert_eq!(
            self.stage,
            Stage::Ended(Outcome::Found),
            "a group is asked for before the match is found"
        );
        let (begin, end) = self.capture(group);
        (begin != UNSET).then_some((begin, end))
    }

    /// Goes on until the work is used up or the match is decided. `program` and `text` are the same at every step.
    pub fn step(&mut self, program: &Program, text: &Text, work: &mut Work) -> Outcome {
        assert!(
            text.len() < UNSET as usize,
            "a text of 2^32 units, longer than any String"
        );
        match text {
            Text::Latin1(bytes) => self.step_on(program, &bytes[..], work),
            Text::Units(units) => self.step_on(program, &units[..], work),
        }
    }

    /// As [`Match::step`], on a text that lies elsewhere.
    pub fn step_on(&mut self, program: &Program, text: impl Units, work: &mut Work) -> Outcome {
        let code_points = program.flags.code_points();
        self.run(program, Reader { text, code_points }, work)
    }

    fn capture(&self, group: u32) -> (u32, u32) {
        let register = group as usize * 2;
        (self.words.get(register), self.words.get(register + 1))
    }

    #[inline]
    fn push(&mut self, words: &[u32], way: u32, of: u32) {
        debug_assert!(
            of < 1 << (32 - way::BITS),
            "an instruction or a register past what an entry names"
        );
        words.iter().for_each(|&word| self.words.push(word));
        self.words.push(of << way::BITS | way);
    }

    #[inline]
    fn put(&mut self, register: u32, value: u32) {
        let old = self.words.get(register as usize);
        if old != value {
            self.push(&[old], way::PUT, register);
            self.words.set(register as usize, value);
        }
    }

    fn pop(&mut self) -> u32 {
        let last = self.words.len() - 1;
        let word = self.words.get(last);
        self.words.cut(last);
        word
    }

    fn run<T: Units>(&mut self, program: &Program, text: Reader<T>, work: &mut Work) -> Outcome {
        while !work.is_done() {
            match self.stage {
                Stage::Registers => {
                    if self.words.len() < program.registers as usize {
                        self.words.push(UNSET);
                    } else {
                        self.stage = Stage::Seek;
                        // With `u` or `v` the character that holds `lastIndex` is the first, so from between two units of one
                        // the match begins before them.
                        let joined =
                            |at| text.backward(at).is_some_and(|(_, begins)| begins + 1 < at);
                        if self.start < text.text.length() && joined(self.start + 1) {
                            self.start -= 1;
                        }
                    }
                }
                Stage::Seek => self.seek(program, text),
                Stage::Run => self.instruction(program, text),
                Stage::Fail => self.fail(program, text),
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
    fn seek<T: Units>(&mut self, program: &Program, text: Reader<T>) {
        let character = text.forward(self.start);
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
    fn fail<T: Units>(&mut self, program: &Program, text: Reader<T>) {
        if self.words.len() == program.registers as usize {
            let next = text.forward(self.start).map(|(_, end)| end);
            self.after(program, next);
            return;
        }
        let word = self.pop();
        let of = word >> way::BITS;
        match word & ((1 << way::BITS) - 1) {
            way::PUT => {
                let old = self.pop();
                self.words.set(of as usize, old);
            }
            way::GO => {
                self.at = self.pop();
                self.go(of);
            }
            way::LESS => {
                let Instruction::Run { back, .. } = program.code[of as usize] else {
                    unreachable!("a run's way back names another instruction")
                };
                let (at, low) = (self.pop(), self.pop());
                let (_, less) = text.read(at, !back).expect("a run gives back what it read");
                if less != low {
                    self.push(&[low, less], way::LESS, of);
                }
                self.at = less;
                self.go(of + 1);
            }
            way::MORE => {
                let Instruction::Run { set, back, .. } = program.code[of as usize] else {
                    unreachable!("a run's way back names another instruction")
                };
                let (at, left) = (self.pop(), self.pop());
                let set = &program.sets[set as usize];
                if let Some((_, end)) = text.read(at, back).filter(|(c, _)| set.has(*c)) {
                    let left = if left == u32::MAX { left } else { left - 1 };
                    if left > 0 {
                        self.push(&[left, end], way::MORE, of);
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
                let (outer, at) = (self.pop(), self.pop());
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

    fn instruction<T: Units>(&mut self, program: &Program, text: Reader<T>) {
        let (at, next) = (self.at, self.next);
        match program.code[next as usize] {
            Instruction::Character { character, back } => {
                let read = text.read(at, back).filter(|(c, _)| *c == character);
                self.take(read.map(|(_, end)| end));
            }
            Instruction::Set { set, back } => {
                let set = &program.sets[set as usize];
                let read = text.read(at, back).filter(|(c, _)| set.has(*c));
                self.take(read.map(|(_, end)| end));
            }
            Instruction::Run {
                set,
                min,
                max,
                greedy,
                back,
            } => {
                self.read_run(&program.sets[set as usize], (min, max), greedy, back, text);
            }
            Instruction::Start { lines } => {
                let before = text.backward(at);
                self.pass(before.is_none_or(|(c, _)| lines && ends_line(c)));
            }
            Instruction::End { lines } => {
                let behind = text.forward(at);
                self.pass(behind.is_none_or(|(c, _)| lines && ends_line(c)));
            }
            Instruction::Boundary { set, inverted } => {
                let set = &program.sets[set as usize];
                let before = text.backward(at).is_some_and(|(c, _)| set.has(c));
                let behind = text.forward(at).is_some_and(|(c, _)| set.has(c));
                self.pass((before != behind) != inverted);
            }
            Instruction::Jump { to } => self.next = to,
            Instruction::Split { later } => {
                self.push(&[at], way::GO, later);
                self.next = next + 1;
            }
            Instruction::Mark { register } => {
                self.put(register, at);
                self.next = next + 1;
            }
            Instruction::Zero { register } => {
                self.put(register, 0);
                self.next = next + 1;
            }
            Instruction::Capture { group, from, back } => {
                let from = self.words.get(from as usize);
                let (begin, end) = if back { (at, from) } else { (from, at) };
                debug_assert!(begin <= end, "a group ends before it begins");
                self.put(group * 2, begin);
                self.put(group * 2 + 1, end);
                self.next = next + 1;
            }
            Instruction::Clear { after, to } => {
                // One group at a time: a loop may hold any number.
                let group = after + 1 + self.done;
                self.put(group * 2, UNSET);
                self.put(group * 2 + 1, UNSET);
                self.proceed(group == to);
            }
            Instruction::Loop {
                count,
                min,
                max,
                greedy,
                exit,
            } => {
                let count = self.words.get(count as usize);
                if count < min {
                    self.next = next + 1;
                } else if max != u32::MAX && count >= max {
                    self.next = exit;
                } else {
                    self.either(greedy, exit);
                }
            }
            Instruction::Repeat { greedy, exit } => self.either(greedy, exit),
            Instruction::Next {
                count,
                min,
                most,
                mark,
                head,
            } => {
                let run = count.map_or(0, |register| self.words.get(register as usize));
                if run >= min && self.words.get(mark as usize) == at {
                    self.stage = Stage::Fail;
                    return;
                }
                if let Some(register) = count.filter(|_| run < most) {
                    self.put(register, run + 1);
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
                    let (begin, end) = self.capture(group);
                    self.push(&[begin], way::PUT, group * 2);
                    self.push(&[end], way::PUT, group * 2 + 1);
                    self.done += 1;
                    return;
                }
                self.push(&[at, self.look], way::LOOK, next);
                self.look = u32::try_from(self.words.len()).expect("2^32 words of ways back");
                self.proceed(true);
            }
            Instruction::Held => {
                self.words.cut(self.look as usize);
                let of = self.pop() >> way::BITS;
                let (outer, at) = (self.pop(), self.pop());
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
                self.reference(&program.lists[list as usize], case, back, text);
            }
            Instruction::Match => {
                self.words.set(0, self.start);
                self.words.set(1, at);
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

    fn either(&mut self, greedy: bool, exit: u32) {
        let body = self.next + 1;
        let (now, later) = if greedy { (body, exit) } else { (exit, body) };
        self.push(&[self.at], way::GO, later);
        self.next = now;
    }

    /// One character more of a run. `done` counts them, and `kept` is where it had read its fewest.
    #[inline]
    fn read_run<T: Units>(
        &mut self,
        set: &Set,
        (min, max): (u32, u32),
        greedy: bool,
        back: bool,
        text: Reader<T>,
    ) {
        let of = self.next;
        if self.done == min {
            self.kept = self.at;
            if !greedy {
                if max > min {
                    let left = if max == u32::MAX { max } else { max - min };
                    self.push(&[left, self.at], way::MORE, of);
                }
                self.proceed(true);
                return;
            }
        }
        let read = if self.done == max {
            None
        } else {
            text.read(self.at, back).filter(|(c, _)| set.has(*c))
        };
        match read {
            Some((_, end)) => {
                self.at = end;
                self.done += 1;
            }
            None if self.done < min => self.stop(),
            None => {
                if self.kept != self.at {
                    self.push(&[self.kept, self.at], way::LESS, of);
                }
                self.proceed(true);
            }
        }
    }

    /// §22.2.2.7.2 BackreferenceMatcher: finds the group that matched, a group at a time, then compares, a character at a time.
    /// `done` counts the groups that had not, and `kept` the units compared.
    fn reference<T: Units>(
        &mut self,
        groups: &[u32],
        case: Option<Case>,
        back: bool,
        text: Reader<T>,
    ) {
        let Some(&group) = groups.get(self.done as usize) else {
            self.proceed(true);
            return;
        };
        let (begin, end) = self.capture(group);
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
        let Some(from) = from.filter(|from| text.text.length() - from >= length) else {
            self.stop();
            return;
        };
        if self.kept == length {
            self.at = if back { from } else { from + length };
            self.proceed(true);
            return;
        }
        let same = |a: u32, b: u32| a == b || case.is_some_and(|case| case.map(a) == case.map(b));
        match (
            text.forward(begin + self.kept),
            text.forward(from + self.kept),
        ) {
            // Two characters that are one where case is ignored have one length.
            (Some((a, stop)), Some((b, _))) if same(a, b) => self.kept = stop - begin,
            _ => self.stop(),
        }
    }
}
