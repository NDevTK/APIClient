//! ECMA-262 §22.2.1 Patterns and B.1.2 Regular Expressions Patterns: from a pattern's units to its tree or its early error.
//!
//! The parser reads a piece at a time and rests between any two. What is open around the place it reads at stands in lists, so
//! nothing here recurses, and one piece costs the same wherever it stands. A run of digits, which has no longest, is the one
//! thing inside a piece that may rest: the piece is then read again from its beginning and finds the digits already read.

use crate::error::{Reason, SyntaxError};
use crate::flags::Flags;
use crate::tree::{Captures, Kind, Link, List, Operation, Shorthand, Tree};
use renderer_base::{Text, Work};
use renderer_unicode::{Property, is_id_continue, is_id_start, property};
use std::collections::BTreeMap;

/// What is read of a pattern.
#[derive(Debug)]
pub(crate) struct Syntax {
    pub flags: Flags,
    pub groups: u32,
    pub names: Vec<(Text, u32)>,
    pub tree: Tree,
    /// The pattern's own disjunction.
    pub alternatives: Link,
    /// The groups of each name a reference has, and for each reference the place of its own among them.
    pub lists: Vec<Box<[u32]>>,
    pub references: Vec<u32>,
}

/// What a step came to.
pub(crate) enum Read {
    /// The work given is used up.
    More,
    Done(Syntax),
    Wrong(SyntaxError),
}

/// Reads a pattern and its flags.
#[derive(Debug)]
pub(crate) struct Parser {
    pattern: Text,
    spelled: Text,
    flags: Flags,
    stage: Stage,
    /// The unit the next piece begins at.
    at: usize,
    /// `i`, `m` and `s` as they stand here.
    modifiers: Flags,
    /// Every capturing group of the pattern, and whether one has a name: Annex B's grammar asks before they are read.
    groups: u32,
    named: bool,
    /// The capturing groups opened so far.
    opened: u32,
    /// What is open here, the pattern itself first.
    frames: Vec<Frame>,
    /// The classes open here, more than one only with `v`.
    classes: Vec<Class>,
    names: Vec<(Text, u32)>,
    named_groups: BTreeMap<Box<[u16]>, Named>,
    lists: Vec<Box<[u32]>>,
    found: Vec<u32>,
    /// The name of each `\k<…>`, and where it stands.
    references: Vec<(Box<[u16]>, usize)>,
    tree: Tree,
    /// The runs of digits of the piece being read.
    runs: Vec<Run>,
}

#[derive(Debug)]
enum Stage {
    Flags,
    /// Counts the groups. `classes`: how many are open here.
    Count {
        classes: usize,
    },
    Term,
    /// Behind an atom, or behind a look that takes no quantifier. `after`: the groups opened before it.
    Quantifier {
        refused: bool,
        after: u32,
    },
    Name {
        reference: bool,
        units: Vec<u16>,
    },
    /// §22.2.1 NonemptyClassRanges, without `v`.
    Ranges,
    /// §22.2.1 ClassSetExpression, with it.
    Members,
    /// §22.2.1 ClassStringDisjunctionContents. `length` is the string's so far, 2 for any longer one; `several`: some string
    /// before it is not one character long.
    Strings {
        alternatives: List,
        terms: List,
        length: u8,
        several: bool,
    },
    /// Finds the group of the reference numbered so.
    References(usize),
    Done,
}

#[derive(Clone, Copy, Debug)]
enum Opened {
    Pattern,
    Group(Option<u32>),
    Look { behind: bool, inverted: bool },
}

#[derive(Debug)]
struct Frame {
    opened: Opened,
    alternatives: List,
    terms: List,
    /// The modifiers outside of it.
    outside: Flags,
    /// The groups opened before it, before its first term, and before its current alternative.
    after: u32,
    begin: u32,
    alternative: u32,
    /// The last group before it that has its name.
    namesake: Option<u32>,
}

#[derive(Debug)]
struct Class {
    inverted: bool,
    members: List,
    /// `None` until the first member's follower tells it.
    operation: Option<Operation>,
    expects: Expects,
    /// §22.2.1.8 MayContainStrings of the members so far.
    strings: bool,
}

/// What a class with `v` reads next.
#[derive(Clone, Copy, Debug)]
enum Expects {
    /// Its first member, or its end.
    First,
    /// A member behind an operator.
    Member,
    /// The end of the range that begins with the code point.
    RangeEnd(u32),
    /// What follows the member read last: a character that is no member yet, since it may begin a range, or none.
    Follower(Option<u32>),
}

/// The groups of one name so far. Once a reference has the name they are in `lists`, at `list`.
#[derive(Default, Debug)]
struct Named {
    groups: Vec<u32>,
    list: Option<u32>,
}

#[derive(Clone, Copy, Debug)]
struct Run {
    begin: usize,
    at: usize,
    value: u32,
    ended: bool,
}

/// Why a piece is not read.
enum Stop {
    Rest,
    Wrong(SyntaxError),
}

type Piece<T> = Result<T, Stop>;

fn wrong<T>(at: usize, reason: Reason) -> Piece<T> {
    Err(Stop::Wrong(SyntaxError::new(at, reason)))
}

/// Chrome's end of a count, which the numbers of a quantifier are held to before they are compared: 159.0.8154.112 takes
/// `a{99999999999,9999999999}`, which §22.2.1.1 Early Errors refuses. No text is as long.
const COUNT_END: u32 = i32::MAX as u32;
/// Longer than every name `renderer_unicode::property` finds.
const PROPERTY_LENGTH: usize = 64;

fn is_lead(unit: u32) -> bool {
    (0xD800..0xDC00).contains(&unit)
}

fn is_trail(unit: u32) -> bool {
    (0xDC00..0xE000).contains(&unit)
}

fn pair(lead: u32, trail: u32) -> u32 {
    0x1_0000 + ((lead - 0xD800) << 10) + (trail - 0xDC00)
}

fn is_one_of(c: u32, characters: &[u8]) -> bool {
    characters.iter().any(|&b| u32::from(b) == c)
}

/// §22.2.1 SyntaxCharacter.
const SYNTAX: &[u8] = b"^$\\.*+?()[]{}|";
/// §22.2.1 ClassSetSyntaxCharacter.
const SET_SYNTAX: &[u8] = b"()[]{}/-\\|";
/// §22.2.1 ClassSetReservedPunctuator.
const SET_PUNCTUATOR: &[u8] = b"&-!#%,:;<=>@`~";
/// §22.2.1 ClassSetReservedDoublePunctuator, one of each two.
const SET_DOUBLE: &[u8] = b"&!#$%*+,.:;<=>?@^`~";

impl Parser {
    pub fn new(pattern: Text, flags: Text) -> Parser {
        Parser {
            pattern,
            spelled: flags,
            flags: Flags::default(),
            stage: Stage::Flags,
            at: 0,
            modifiers: Flags::default(),
            groups: 0,
            named: false,
            opened: 0,
            frames: Vec::new(),
            classes: Vec::new(),
            names: Vec::new(),
            named_groups: BTreeMap::new(),
            lists: Vec::new(),
            found: Vec::new(),
            references: Vec::new(),
            tree: Tree::default(),
            runs: Vec::new(),
        }
    }

    /// Reads on until the work is used up or the pattern is.
    pub fn step(&mut self, work: &mut Work) -> Read {
        while !matches!(self.stage, Stage::Done) {
            if work.is_done() {
                return Read::More;
            }
            match self.piece(work) {
                Ok(()) => {
                    work.charge(1);
                    self.runs.clear();
                }
                Err(Stop::Rest) => return Read::More,
                Err(Stop::Wrong(error)) => return Read::Wrong(error),
            }
        }
        Read::Done(Syntax {
            flags: self.flags,
            groups: self.groups,
            names: std::mem::take(&mut self.names),
            tree: std::mem::take(&mut self.tree),
            alternatives: self.frame().alternatives.first,
            lists: std::mem::take(&mut self.lists),
            references: std::mem::take(&mut self.found),
        })
    }

    /// Reads one piece. Where it is not read, nothing but `runs` has changed.
    fn piece(&mut self, work: &mut Work) -> Piece<()> {
        match self.stage {
            Stage::Flags => {
                self.flags = Flags::read(&self.spelled).map_err(Stop::Wrong)?;
                self.stage = Stage::Count { classes: 0 };
                Ok(())
            }
            Stage::Count { classes } => {
                self.count(classes);
                Ok(())
            }
            Stage::Term => self.term(work),
            Stage::Quantifier { refused, after } => self.quantifier(refused, after, work),
            Stage::Name { reference, .. } => self.name(reference, work),
            Stage::Ranges => self.ranges(work),
            Stage::Members => self.members(work),
            Stage::Strings { .. } => self.strings(work),
            Stage::References(at) => self.reference(at),
            Stage::Done => unreachable!("step answers a pattern that is read"),
        }
    }

    // ---- the pattern's units ----

    fn unit(&self, at: usize) -> Option<u32> {
        self.pattern.unit(at).map(u32::from)
    }

    fn has(&self, at: usize, byte: u8) -> bool {
        self.unit(at) == Some(u32::from(byte))
    }

    /// The code point at `at` and where the next begins, a lead and a trail unit read as one.
    fn joined(&self, at: usize) -> Option<(u32, usize)> {
        let unit = self.unit(at)?;
        match self.unit(at + 1).filter(|t| is_lead(unit) && is_trail(*t)) {
            Some(trail) => Some((pair(unit, trail), at + 2)),
            None => Some((unit, at + 1)),
        }
    }

    /// The SourceCharacter at `at`: a code point with `u` or `v`, else a unit.
    fn character(&self, at: usize) -> Option<(u32, usize)> {
        if self.flags.code_points() {
            self.joined(at)
        } else {
            self.unit(at).map(|unit| (unit, at + 1))
        }
    }

    fn is_digit(&self, at: usize) -> bool {
        self.unit(at).is_some_and(|c| is_one_of(c, b"0123456789"))
    }

    /// The digits from `begin` on, as many as there are: their value, held to `most`, and where they end.
    fn digits(
        &mut self,
        begin: usize,
        radix: u32,
        most: u32,
        work: &mut Work,
    ) -> Piece<(u32, usize)> {
        let index = self.runs.iter().position(|run| run.begin == begin);
        let index = index.unwrap_or_else(|| {
            self.runs.push(Run {
                begin,
                at: begin,
                value: 0,
                ended: false,
            });
            self.runs.len() - 1
        });
        let mut run = self.runs[index];
        while !run.ended {
            if work.is_done() {
                self.runs[index] = run;
                return Err(Stop::Rest);
            }
            let digit = self
                .unit(run.at)
                .and_then(char::from_u32)
                .and_then(|c| c.to_digit(radix));
            match digit {
                Some(digit) => {
                    run.value = run
                        .value
                        .saturating_mul(radix)
                        .saturating_add(digit)
                        .min(most);
                    run.at += 1;
                    work.charge(1);
                }
                None => run.ended = true,
            }
        }
        self.runs[index] = run;
        Ok((run.value, run.at))
    }

    // ---- the groups, counted ahead ----

    /// B.1.2.2 CountLeftCapturingParensWithin, a unit or an escape at a time.
    fn count(&mut self, mut classes: usize) {
        let Some(unit) = self.unit(self.at) else {
            self.at = 0;
            self.modifiers = self.flags;
            self.frames.push(Frame {
                opened: Opened::Pattern,
                alternatives: List::EMPTY,
                terms: List::EMPTY,
                outside: self.flags,
                after: 0,
                begin: 0,
                alternative: 0,
                namesake: None,
            });
            self.stage = Stage::Term;
            return;
        };
        let mut width = 1;
        match u8::try_from(unit) {
            Ok(b'\\') => width = 2,
            Ok(b'[') if classes == 0 || self.flags.has(Flags::UNICODE_SETS) => classes += 1,
            Ok(b']') => classes = classes.saturating_sub(1),
            Ok(b'(') if classes == 0 => {
                let named = self.has(self.at + 1, b'?')
                    && self.has(self.at + 2, b'<')
                    && !self.has(self.at + 3, b'=')
                    && !self.has(self.at + 3, b'!');
                if named || !self.has(self.at + 1, b'?') {
                    let groups = self.groups.checked_add(1);
                    self.groups = groups.expect("2^32 groups, more than any text holds");
                }
                self.named |= named;
            }
            _ => {}
        }
        self.at += width;
        self.stage = Stage::Count { classes };
    }

    // ---- terms ----

    fn frame(&mut self) -> &mut Frame {
        self.frames
            .last_mut()
            .expect("the pattern's own frame is open until its end")
    }

    fn push(&mut self, kind: Kind) {
        let frame = self
            .frames
            .last_mut()
            .expect("the pattern's own frame is open until its end");
        self.tree.push(&mut frame.terms, kind, self.modifiers);
    }

    /// Takes a term that ends at `end` and that a quantifier may follow.
    fn atom(&mut self, kind: Kind, end: usize) {
        self.push(kind);
        self.at = end;
        self.stage = Stage::Quantifier {
            refused: false,
            after: self.opened,
        };
    }

    /// Takes an assertion without a disjunction, which no quantifier may follow.
    fn assertion(&mut self, kind: Kind, end: usize) {
        self.push(kind);
        self.at = end;
        self.stage = Stage::Term;
    }

    /// §22.2.1 Term.
    fn term(&mut self, work: &mut Work) -> Piece<()> {
        let at = self.at;
        let Some((character, end)) = self.character(at) else {
            if self.frames.len() > 1 {
                return wrong(at, Reason::UnterminatedGroup);
            }
            self.end_alternative();
            self.stage = Stage::References(0);
            return Ok(());
        };
        match u8::try_from(character).unwrap_or(0) {
            b'|' => {
                self.end_alternative();
                self.at = end;
            }
            b'(' => return self.open(),
            b')' if self.frames.len() == 1 => return wrong(at, Reason::UnmatchedParenthesis),
            b')' => return self.close(),
            b'^' => self.assertion(Kind::LineStart, end),
            b'$' => self.assertion(Kind::LineEnd, end),
            b'.' => self.atom(Kind::Any, end),
            b'*' | b'+' | b'?' => return wrong(at, Reason::NothingToRepeat),
            b'[' => {
                let inverted = self.has(end, b'^');
                self.open_class(inverted, end + usize::from(inverted));
            }
            b'\\' => return self.atom_escape(work),
            b'{' if self.interval(at, work)?.is_some() => {
                return wrong(at, Reason::NothingToRepeat);
            }
            b'{' | b'}' | b']' if self.flags.code_points() => {
                return wrong(at, Reason::LoneBracket);
            }
            _ => self.atom(Kind::Character(character), end),
        }
        Ok(())
    }

    fn end_alternative(&mut self) {
        let frame = self
            .frames
            .last_mut()
            .expect("the pattern's own frame is open until its end");
        let kind = Kind::Alternative {
            terms: frame.terms.first,
        };
        self.tree
            .push(&mut frame.alternatives, kind, self.modifiers);
        frame.terms = List::EMPTY;
        frame.alternative = self.opened;
    }

    /// Opens a group whose first term begins at `at`. `after`: the groups opened before it, its own not among them.
    fn enter(&mut self, opened: Opened, after: u32, modifiers: Flags, at: usize) {
        self.frames.push(Frame {
            opened,
            alternatives: List::EMPTY,
            terms: List::EMPTY,
            outside: self.modifiers,
            after,
            begin: self.opened,
            alternative: self.opened,
            namesake: None,
        });
        self.modifiers = modifiers;
        self.at = at;
        self.stage = Stage::Term;
    }

    /// The number of the capturing group that opens here.
    fn number(&mut self) -> u32 {
        self.opened += 1;
        debug_assert!(
            self.opened <= self.groups,
            "a group opens that the count ahead did not see"
        );
        self.opened
    }

    /// At a `(`.
    fn open(&mut self) -> Piece<()> {
        let (at, after, modifiers) = (self.at, self.opened, self.modifiers);
        if !self.has(at + 1, b'?') {
            let number = self.number();
            self.enter(Opened::Group(Some(number)), after, modifiers, at + 1);
            return Ok(());
        }
        let look = |behind, inverted| Opened::Look { behind, inverted };
        match self.unit(at + 2).and_then(|c| u8::try_from(c).ok()) {
            Some(b':') => self.enter(Opened::Group(None), after, modifiers, at + 3),
            Some(b'=') => self.enter(look(false, false), after, modifiers, at + 3),
            Some(b'!') => self.enter(look(false, true), after, modifiers, at + 3),
            Some(b'<') if self.has(at + 3, b'=') => {
                self.enter(look(true, false), after, modifiers, at + 4)
            }
            Some(b'<') if self.has(at + 3, b'!') => {
                self.enter(look(true, true), after, modifiers, at + 4)
            }
            Some(b'<') => {
                self.at = at + 3;
                self.stage = Stage::Name {
                    reference: false,
                    units: Vec::new(),
                };
            }
            Some(b'i' | b'm' | b's' | b'-') => {
                let (modifiers, at) = self.modifiers(at + 2)?;
                self.enter(Opened::Group(None), after, modifiers, at);
            }
            _ => return wrong(at, Reason::Group),
        }
        Ok(())
    }

    /// §22.2.1 RegularExpressionModifiers, from `at` to behind the `:`. No letter stands twice, so they are at most five units.
    fn modifiers(&self, at: usize) -> Piece<(Flags, usize)> {
        let (mut on, mut off, mut dash, mut at) = (Flags::default(), Flags::default(), false, at);
        loop {
            match self.unit(at).and_then(|c| u8::try_from(c).ok()) {
                Some(b'-') if dash => return wrong(at, Reason::ModifierDashes),
                Some(b'-') => dash = true,
                Some(letter @ (b'i' | b'm' | b's')) => {
                    let flag = Flags::of_letter(letter.into()).expect("i, m and s are flags");
                    if on.with(off).has(flag) {
                        return wrong(at, Reason::RepeatedModifier);
                    }
                    let into = if dash { &mut off } else { &mut on };
                    *into = into.with(flag);
                }
                Some(b':') if dash && on.is_empty() && off.is_empty() => {
                    return wrong(at, Reason::EmptyModifiers);
                }
                Some(b':') => return Ok((self.modifiers.with(on).without(off), at + 1)),
                _ => return wrong(at, Reason::Group),
            }
            at += 1;
        }
    }

    /// At the `)` of an open group.
    fn close(&mut self) -> Piece<()> {
        self.end_alternative();
        let frame = self.frames.pop().expect("term saw a group open");
        if let Some(namesake) = frame.namesake {
            self.part(namesake)?;
        }
        self.modifiers = frame.outside;
        let alternatives = frame.alternatives.first;
        let (kind, refused) = match frame.opened {
            Opened::Group(number) => (
                Kind::Group {
                    number,
                    alternatives,
                },
                false,
            ),
            // B.1.2 QuantifiableAssertion: without `u` and `v`, a look ahead.
            Opened::Look { behind, inverted } => {
                let captures = Captures {
                    after: frame.begin,
                    to: self.opened,
                };
                let kind = Kind::Look {
                    behind,
                    inverted,
                    alternatives,
                    captures,
                };
                (kind, behind || self.flags.code_points())
            }
            Opened::Pattern => unreachable!("the pattern's own frame has no parenthesis"),
        };
        self.push(kind);
        self.at += 1;
        self.stage = Stage::Quantifier {
            refused,
            after: frame.after,
        };
        Ok(())
    }

    /// §22.2.1 Quantifier, or none.
    fn quantifier(&mut self, refused: bool, after: u32, work: &mut Work) -> Piece<()> {
        let at = self.at;
        let (min, max, end) = match self.unit(at).and_then(|c| u8::try_from(c).ok()) {
            Some(b'*') => (0, u32::MAX, at + 1),
            Some(b'+') => (1, u32::MAX, at + 1),
            Some(b'?') => (0, 1, at + 1),
            Some(b'{') => match self.interval(at, work)? {
                Some((min, max, _)) if min > max => return wrong(at, Reason::QuantifierOrder),
                Some(interval) => interval,
                None if self.flags.code_points() => return wrong(at, Reason::IncompleteQuantifier),
                None => {
                    self.atom(Kind::Character(u32::from(b'{')), at + 1);
                    return Ok(());
                }
            },
            _ => {
                self.stage = Stage::Term;
                return Ok(());
            }
        };
        if refused {
            return wrong(at, Reason::Quantifier);
        }
        let lazy = self.has(end, b'?');
        let captures = Captures {
            after,
            to: self.opened,
        };
        let last = self.frame().terms.last;
        debug_assert!(last != Link::NONE, "a quantifier follows no term");
        self.tree.wrap(last, |of| Kind::Repeat {
            of,
            min,
            max,
            greedy: !lazy,
            captures,
        });
        self.at = end + usize::from(lazy);
        self.stage = Stage::Term;
        Ok(())
    }

    /// The `{n}`, `{n,}` or `{n,m}` at `at`: its two counts and its end. `None` where the `{` begins none.
    fn interval(&mut self, at: usize, work: &mut Work) -> Piece<Option<(u32, u32, usize)>> {
        let (min, end) = self.digits(at + 1, 10, COUNT_END, work)?;
        if end == at + 1 {
            return Ok(None);
        }
        if self.has(end, b'}') {
            return Ok(Some((min, min, end + 1)));
        }
        if !self.has(end, b',') {
            return Ok(None);
        }
        let begin = end + 1;
        if self.has(begin, b'}') {
            return Ok(Some((min, u32::MAX, begin + 1)));
        }
        let (max, end) = self.digits(begin, 10, COUNT_END, work)?;
        Ok((end > begin && self.has(end, b'}')).then_some((min, max, end + 1)))
    }

    // ---- escapes ----

    /// §22.2.1 AtomEscape and the two assertions that are spelled as one, at the `\`.
    fn atom_escape(&mut self, work: &mut Work) -> Piece<()> {
        let at = self.at;
        let end = at + 2;
        let letter = self
            .unit(at + 1)
            .and_then(|c| u8::try_from(c).ok())
            .unwrap_or(0);
        match letter {
            b'b' | b'B' => self.assertion(
                Kind::WordBoundary {
                    inverted: letter == b'B',
                },
                end,
            ),
            b'1'..=b'9' => {
                if let Some((number, end)) = self.group_number(at + 1) {
                    self.atom(Kind::BackReference(number), end);
                } else if self.flags.code_points() {
                    return wrong(at, Reason::Escape);
                } else {
                    let (character, end) = self.character_escape(at, false, work)?;
                    self.atom(Kind::Character(character), end);
                }
            }
            b'k' if self.flags.code_points() || self.named => {
                if !self.has(end, b'<') {
                    return wrong(at, Reason::NamedReference);
                }
                self.at = end + 1;
                self.stage = Stage::Name {
                    reference: true,
                    units: Vec::new(),
                };
            }
            _ => match self.class_escape(at, Reason::Property)? {
                Some((kind, end)) => self.atom(kind, end),
                None => {
                    let (character, end) = self.character_escape(at, false, work)?;
                    self.atom(Kind::Character(character), end);
                }
            },
        }
        Ok(())
    }

    /// The DecimalEscape at `at` where it is the number of a group. Reading ends at the first digit that makes it none, so
    /// after ten at most.
    fn group_number(&self, at: usize) -> Option<(u32, usize)> {
        let (mut number, mut at) = (0_u64, at);
        while let Some(unit) = self.unit(at).filter(|_| self.is_digit(at)) {
            number = number * 10 + u64::from(unit - u32::from(b'0'));
            if number > u64::from(self.groups) {
                return None;
            }
            at += 1;
        }
        u32::try_from(number).ok().map(|number| (number, at))
    }

    /// §22.2.1 CharacterClassEscape at the `\` at `at`: the set and its end. A property that is none is `refused`.
    fn class_escape(&self, at: usize, refused: Reason) -> Piece<Option<(Kind, usize)>> {
        let letter = self
            .unit(at + 1)
            .and_then(|c| u8::try_from(c).ok())
            .unwrap_or(0);
        let inverted = letter.is_ascii_uppercase();
        let set = match letter {
            b'd' | b'D' => Shorthand::Digit,
            b's' | b'S' => Shorthand::Space,
            b'w' | b'W' => Shorthand::Word,
            b'p' | b'P' if self.flags.code_points() => {
                let Some((property, end)) = self.property(at + 2) else {
                    return wrong(at, refused);
                };
                let strings = matches!(property, Property::Strings(_));
                if strings && (inverted || !self.flags.has(Flags::UNICODE_SETS)) {
                    return wrong(at, refused);
                }
                return Ok(Some((Kind::Property { property, inverted }, end)));
            }
            _ => return Ok(None),
        };
        Ok(Some((Kind::Shorthand { set, inverted }, at + 2)))
    }

    /// The `{UnicodePropertyValueExpression}` at `at`, and its end.
    fn property(&self, at: usize) -> Option<(Property, usize)> {
        let word = |begin: usize| {
            let units = (begin..begin + PROPERTY_LENGTH).map_while(|at| self.unit(at));
            let letters = units.map_while(|c| u8::try_from(c).ok().map(char::from));
            letters
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect::<String>()
        };
        if !self.has(at, b'{') {
            return None;
        }
        let first = word(at + 1);
        let end = at + 1 + first.len();
        if self.has(end, b'=') {
            let value = word(end + 1);
            let end = end + 1 + value.len();
            let found = property(Some(&first), &value).filter(|_| self.has(end, b'}'));
            return found.map(|found| (found, end + 1));
        }
        let found = property(None, &first).filter(|_| self.has(end, b'}'));
        found.map(|found| (found, end + 1))
    }

    /// §22.2.1 CharacterEscape and Annex B's additions, at the `\` at `at`: §22.2.1.7 CharacterValue and the end.
    fn character_escape(&mut self, at: usize, class: bool, work: &mut Work) -> Piece<(u32, usize)> {
        let strict = self.flags.code_points();
        let Some((character, end)) = self.character(at + 1) else {
            return wrong(at, Reason::EscapeAtEnd);
        };
        let control = |c: u32| {
            char::from_u32(c)
                .filter(char::is_ascii_alphabetic)
                .map(|_| c % 32)
        };
        match u8::try_from(character).unwrap_or(0) {
            b'f' => Ok((0x0C, end)),
            b'n' => Ok((0x0A, end)),
            b'r' => Ok((0x0D, end)),
            b't' => Ok((0x09, end)),
            b'v' => Ok((0x0B, end)),
            b'c' => {
                let next = self.unit(end);
                // B.1.2 ClassControlLetter.
                let loose = next
                    .filter(|_| class && !strict && (self.is_digit(end) || self.has(end, b'_')));
                match next.and_then(control).or(loose.map(|c| c % 32)) {
                    Some(value) => Ok((value, end + 1)),
                    None if strict => wrong(at, Reason::UnicodeEscape),
                    None => Ok((u32::from(b'\\'), at + 1)),
                }
            }
            b'0' if !self.is_digit(end) => Ok((0, end)),
            b'0'..=b'7' if strict => wrong(at, Reason::DecimalEscape),
            b'0'..=b'7' => Ok(self.octal(at + 1)),
            b'x' => match self.hex(end, 2) {
                Some(value) => Ok((value, end + 2)),
                None if strict => wrong(at, Reason::Escape),
                None => Ok((character, end)),
            },
            b'u' => match self.unicode_escape(end, strict, work)? {
                Some(found) => Ok(found),
                None if strict => wrong(at, Reason::UnicodeEscape),
                None => Ok((character, end)),
            },
            b'/' => Ok((character, end)),
            _ if strict && !is_one_of(character, SYNTAX) => wrong(at, Reason::Escape),
            // B.1.2 SourceCharacterIdentityEscape.
            b'k' if self.named => wrong(at, Reason::Escape),
            _ => Ok((character, end)),
        }
    }

    /// B.1.2 LegacyOctalEscapeSequence, whose first digit is at `at`.
    fn octal(&self, at: usize) -> (u32, usize) {
        let digit = |at| {
            self.unit(at)
                .filter(|c| is_one_of(*c, b"01234567"))
                .map(|c| c - u32::from(b'0'))
        };
        let mut value = digit(at).expect("an octal escape begins with an octal digit");
        for at in at + 1..at + 3 {
            match digit(at).filter(|_| value < 32) {
                Some(next) => value = value * 8 + next,
                None => return (value, at),
            }
        }
        (value, at + 3)
    }

    fn hex(&self, at: usize, length: usize) -> Option<u32> {
        (at..at + length).try_fold(0, |value, at| {
            let digit = self.unit(at).and_then(char::from_u32)?.to_digit(16)?;
            Some(value * 16 + digit)
        })
    }

    /// §22.2.1 RegExpUnicodeEscapeSequence behind its `u`, in code points or in units: the value and the end.
    fn unicode_escape(
        &mut self,
        at: usize,
        code_points: bool,
        work: &mut Work,
    ) -> Piece<Option<(u32, usize)>> {
        if code_points && self.has(at, b'{') {
            let (value, end) = self.digits(at + 1, 16, renderer_unicode::END, work)?;
            let ends = end > at + 1 && self.has(end, b'}');
            return Ok((ends && value < renderer_unicode::END).then_some((value, end + 1)));
        }
        let Some(value) = self.hex(at, 4) else {
            return Ok(None);
        };
        let end = at + 4;
        let paired =
            code_points && is_lead(value) && self.has(end, b'\\') && self.has(end + 1, b'u');
        let trail = self
            .hex(end + 2, 4)
            .filter(|trail| paired && is_trail(*trail));
        if let Some(trail) = trail {
            return Ok(Some((pair(value, trail), end + 6)));
        }
        Ok(Some((value, end)))
    }

    // ---- group names ----

    /// §22.2.1 GroupName, a code point at a time, from behind its `<`.
    fn name(&mut self, reference: bool, work: &mut Work) -> Piece<()> {
        let at = self.at;
        let first = matches!(&self.stage, Stage::Name { units, .. } if units.is_empty());
        let Some((mut character, mut end)) = self.joined(at) else {
            return wrong(at, Reason::GroupName);
        };
        if character == u32::from(b'>') && !first {
            let Stage::Name { units, .. } = std::mem::replace(&mut self.stage, Stage::Term) else {
                unreachable!("a name ends that was not read")
            };
            work.charge(units.len() as u64 / 8);
            self.at = end;
            if reference {
                self.refer(units.into());
            } else {
                self.declare(units.into());
            }
            return Ok(());
        }
        if character == u32::from(b'\\') {
            if !self.has(end, b'u') {
                return wrong(at, Reason::GroupName);
            }
            let Some(escaped) = self.unicode_escape(end + 1, true, work)? else {
                return wrong(at, Reason::UnicodeEscape);
            };
            (character, end) = escaped;
        }
        let fits = character == u32::from(b'$')
            || if first {
                character == u32::from(b'_') || is_id_start(character)
            } else {
                is_id_continue(character)
            };
        if !fits {
            return wrong(at, Reason::GroupName);
        }
        let mut buffer = [0; 2];
        let character = char::from_u32(character).expect("a surrogate is no part of a name");
        if let Stage::Name { units, .. } = &mut self.stage {
            units.extend_from_slice(character.encode_utf16(&mut buffer));
        }
        self.at = end;
        Ok(())
    }

    /// Opens the group named `name`.
    fn declare(&mut self, name: Box<[u16]>) {
        let after = self.opened;
        let number = self.number();
        self.names.push((Text::from_units(&name), number));
        let groups = &mut self.named_groups.entry(name).or_default().groups;
        let namesake = groups.last().copied();
        groups.push(number);
        self.enter(Opened::Group(Some(number)), after, self.modifiers, self.at);
        self.frame().namesake = namesake;
    }

    /// §22.2.1.4 MightBothParticipate of a group that closes and the last before it that has its name. The others need no
    /// asking: one that may stand beside this group may stand beside that last one too, which was refused then.
    fn part(&self, namesake: u32) -> Piece<()> {
        // The innermost frame that holds both: the two are apart where the other stood in an earlier alternative.
        let holds = self.frames.partition_point(|frame| frame.begin < namesake);
        if namesake > self.frames[holds - 1].alternative {
            return wrong(self.at, Reason::DuplicateGroupName);
        }
        Ok(())
    }

    fn refer(&mut self, name: Box<[u16]>) {
        let index = u32::try_from(self.references.len())
            .expect("2^32 references, more than any text holds");
        self.references.push((name, self.at));
        self.atom(Kind::NamedReference(index), self.at);
    }

    fn reference(&mut self, index: usize) -> Piece<()> {
        let Some((name, at)) = self.references.get(index) else {
            debug_assert_eq!(
                self.opened, self.groups,
                "the count ahead saw other groups than were read"
            );
            self.stage = Stage::Done;
            return Ok(());
        };
        let Some(Named { groups, list }) = self.named_groups.get_mut(name) else {
            return wrong(*at, Reason::UnknownGroupName);
        };
        let lists = &mut self.lists;
        self.found.push(*list.get_or_insert_with(|| {
            lists.push(std::mem::take(groups).into());
            u32::try_from(lists.len() - 1).expect("fewer names than units of the text")
        }));
        self.stage = Stage::References(index + 1);
        Ok(())
    }

    // ---- classes ----

    fn open_class(&mut self, inverted: bool, at: usize) {
        self.classes.push(Class {
            inverted,
            members: List::EMPTY,
            operation: None,
            expects: Expects::First,
            strings: false,
        });
        self.at = at;
        self.stage = if self.flags.has(Flags::UNICODE_SETS) {
            Stage::Members
        } else {
            Stage::Ranges
        };
    }

    fn class(&mut self) -> &mut Class {
        self.classes
            .last_mut()
            .expect("a member is read of an open class")
    }

    fn member(&mut self, kind: Kind) {
        let class = self
            .classes
            .last_mut()
            .expect("a member is read of an open class");
        self.tree.push(&mut class.members, kind, self.modifiers);
    }

    /// §22.2.1 NonemptyClassRanges, one ClassAtom or one range at a time.
    fn ranges(&mut self, work: &mut Work) -> Piece<()> {
        let at = self.at;
        if self.has(at, b']') {
            let class = self
                .classes
                .pop()
                .expect("a member is read of an open class");
            let (inverted, members) = (class.inverted, class.members.first);
            self.atom(
                Kind::Class {
                    inverted,
                    operation: Operation::Union,
                    members,
                },
                at + 1,
            );
            return Ok(());
        }
        let (first, end) = self.class_atom(at, work)?;
        if !self.has(end, b'-') {
            self.member(first);
            self.at = end;
            return Ok(());
        }
        let dash = Kind::Character(u32::from(b'-'));
        if self.has(end + 1, b']') {
            self.member(first);
            self.member(dash);
            self.at = end + 1;
            return Ok(());
        }
        let (last, end) = self.class_atom(end + 1, work)?;
        match (first, last) {
            (Kind::Character(a), Kind::Character(b)) if a > b => {
                return wrong(at, Reason::ClassOrder);
            }
            (Kind::Character(a), Kind::Character(b)) => self.member(Kind::Range(a, b)),
            _ if self.flags.code_points() => return wrong(at, Reason::ClassRange),
            // B.1.2.1 Early Errors: without `u` a set beside the dash makes it a member.
            _ => [first, dash, last]
                .into_iter()
                .for_each(|kind| self.member(kind)),
        }
        self.at = end;
        Ok(())
    }

    /// §22.2.1 ClassAtom, a character or a set.
    fn class_atom(&mut self, at: usize, work: &mut Work) -> Piece<(Kind, usize)> {
        let Some((character, end)) = self.character(at) else {
            return wrong(at, Reason::UnterminatedClass);
        };
        if character != u32::from(b'\\') {
            return Ok((Kind::Character(character), end));
        }
        if self.has(end, b'b') {
            return Ok((Kind::Character(8), end + 1));
        }
        if self.has(end, b'-') {
            return Ok((Kind::Character(u32::from(b'-')), end + 1));
        }
        if let Some(set) = self.class_escape(at, Reason::ClassProperty)? {
            return Ok(set);
        }
        let (character, end) = self.character_escape(at, true, work)?;
        Ok((Kind::Character(character), end))
    }

    /// §22.2.1 ClassSetExpression, one member or operator at a time.
    fn members(&mut self, work: &mut Work) -> Piece<()> {
        let at = self.at;
        let class = self
            .classes
            .last()
            .expect("a member is read of an open class");
        let (operation, expects) = (class.operation, class.expects);
        let last = match expects {
            Expects::First if self.has(at, b']') => return self.close_members(),
            Expects::First | Expects::Member | Expects::RangeEnd(_) => return self.operand(work),
            Expects::Follower(last) => last,
        };
        if self.has(at, b']') {
            self.settle(last);
            return self.close_members();
        }
        if self.unit(at).is_none() {
            return wrong(at, Reason::UnterminatedClass);
        }
        let doubled = |byte| self.has(at, byte) && self.has(at + 1, byte);
        let operator = match () {
            () if doubled(b'&') => Some(Operation::Intersection),
            () if doubled(b'-') => Some(Operation::Subtraction),
            () => None,
        };
        match (operation, operator) {
            (Some(Operation::Union), Some(_)) => return wrong(at, Reason::ClassOperation),
            (None, Some(operator)) => {
                // Its first member alone decides what a subtraction holds.
                if operator == Operation::Subtraction && class.inverted && class.strings {
                    return wrong(at, Reason::NegatedStrings);
                }
                self.settle(last);
                self.class().operation = Some(operator);
            }
            (Some(own), found) if own != Operation::Union && found != Some(own) => {
                return wrong(at, Reason::ClassOperation);
            }
            (Some(_), Some(_)) => {}
            (_, None) => {
                self.class().operation = Some(Operation::Union);
                if !self.has(at, b'-') {
                    self.settle(last);
                    return self.operand(work);
                }
                let Some(from) = last else {
                    let ends = self.unit(at + 1).is_none();
                    let reason = if ends {
                        Reason::UnterminatedClass
                    } else {
                        Reason::ClassRange
                    };
                    return wrong(at, reason);
                };
                self.class().expects = Expects::RangeEnd(from);
                self.at = at + 1;
                return Ok(());
            }
        }
        if operator == Some(Operation::Intersection) && self.has(at + 2, b'&') {
            return wrong(at, Reason::ClassCharacter);
        }
        self.class().expects = Expects::Member;
        self.at = at + 2;
        Ok(())
    }

    /// Makes a member of the character that turned out to begin no range.
    fn settle(&mut self, last: Option<u32>) {
        if let Some(character) = last {
            self.member(Kind::Character(character));
            self.class().expects = Expects::Follower(None);
        }
    }

    /// §22.2.1 ClassSetOperand.
    fn operand(&mut self, work: &mut Work) -> Piece<()> {
        let at = self.at;
        if self.has(at, b'[') {
            let inverted = self.has(at + 1, b'^');
            self.open_class(inverted, at + 1 + usize::from(inverted));
            return Ok(());
        }
        if self.has(at, b'\\') {
            if let Some((kind, end)) = self.class_escape(at, Reason::ClassProperty)? {
                let strings = matches!(
                    kind,
                    Kind::Property {
                        property: Property::Strings(_),
                        ..
                    }
                );
                self.take(kind, strings, end)?;
                return Ok(());
            }
            if self.has(at + 1, b'q') {
                if !self.has(at + 2, b'{') {
                    return wrong(at, Reason::Escape);
                }
                self.at = at + 3;
                self.stage = Stage::Strings {
                    alternatives: List::EMPTY,
                    terms: List::EMPTY,
                    length: 0,
                    several: false,
                };
                return Ok(());
            }
        }
        let (character, end) = self.set_character(at, work)?;
        self.take(Kind::Character(character), false, end)
    }

    /// Gives the innermost class its next member, which ends at `end`.
    fn take(&mut self, kind: Kind, strings: bool, end: usize) -> Piece<()> {
        let at = self.at;
        let class = self.class();
        let follower = match (class.expects, kind) {
            (Expects::RangeEnd(from), Kind::Character(to)) if from > to => {
                return wrong(at, Reason::ClassOrder);
            }
            (Expects::RangeEnd(from), Kind::Character(to)) => {
                self.member(Kind::Range(from, to));
                None
            }
            (Expects::RangeEnd(_), _) => return wrong(at, Reason::ClassRange),
            (Expects::First | Expects::Follower(_), Kind::Character(character)) => Some(character),
            (Expects::Follower(Some(_)), _) => {
                unreachable!("a member is read before the last is settled")
            }
            (expects, _) => {
                class.strings = match class.operation {
                    None | Some(Operation::Union) => class.strings || strings,
                    Some(Operation::Intersection) => class.strings && strings,
                    Some(Operation::Subtraction) => class.strings,
                };
                debug_assert!(
                    !matches!(expects, Expects::First) || class.members.first == Link::NONE
                );
                self.member(kind);
                None
            }
        };
        self.class().expects = Expects::Follower(follower);
        self.at = end;
        self.stage = Stage::Members;
        Ok(())
    }

    /// At the `]` of a class with `v`.
    fn close_members(&mut self) -> Piece<()> {
        let end = self.at + 1;
        let class = self.class();
        let (inverted, strings) = (class.inverted, class.strings);
        if inverted && strings {
            return wrong(self.at, Reason::NegatedStrings);
        }
        let operation = class.operation.unwrap_or(Operation::Union);
        let kind = Kind::Class {
            inverted,
            operation,
            members: class.members.first,
        };
        self.classes.pop();
        if self.classes.is_empty() {
            self.atom(kind, end);
            return Ok(());
        }
        self.take(kind, strings, end)
    }

    /// §22.2.1 ClassSetCharacter.
    fn set_character(&mut self, at: usize, work: &mut Work) -> Piece<(u32, usize)> {
        let Some((character, end)) = self.character(at) else {
            return wrong(at, Reason::UnterminatedClass);
        };
        if character == u32::from(b'\\') {
            return match self.unit(end) {
                Some(c) if is_one_of(c, SET_PUNCTUATOR) => Ok((c, end + 1)),
                Some(c) if c == u32::from(b'b') => Ok((8, end + 1)),
                _ => self.character_escape(at, true, work),
            };
        }
        if is_one_of(character, SET_DOUBLE) && self.unit(end) == Some(character) {
            return wrong(at, Reason::ClassOperation);
        }
        if is_one_of(character, SET_SYNTAX) {
            return wrong(at, Reason::ClassCharacter);
        }
        Ok((character, end))
    }

    /// §22.2.1 ClassStringDisjunctionContents, a character at a time.
    fn strings(&mut self, work: &mut Work) -> Piece<()> {
        let at = self.at;
        let ends = self.has(at, b'}');
        let read = if ends || self.has(at, b'|') {
            None
        } else {
            Some(self.set_character(at, work)?)
        };
        let Stage::Strings {
            alternatives,
            terms,
            length,
            several,
        } = &mut self.stage
        else {
            unreachable!("the strings of a class are read in their own stage")
        };
        if let Some((character, end)) = read {
            self.tree
                .push(terms, Kind::Character(character), self.modifiers);
            *length = 2.min(*length + 1);
            self.at = end;
            return Ok(());
        }
        self.tree.push(
            alternatives,
            Kind::Alternative { terms: terms.first },
            self.modifiers,
        );
        *several |= *length != 1;
        (*terms, *length) = (List::EMPTY, 0);
        let (alternatives, several) = (alternatives.first, *several);
        self.at = at + 1;
        if ends {
            // `take` reports where the member began, and only a range's end is refused there.
            return self.take(Kind::Strings { alternatives }, several, at + 1);
        }
        Ok(())
    }
}
