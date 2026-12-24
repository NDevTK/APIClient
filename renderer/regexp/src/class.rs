//! ECMA-262 §22.2.2.9 Runtime Semantics: CompileToCharSet, a member at a time.

use crate::flags::Flags;
use crate::set::{Members, Ranges};
use crate::tree::{Kind, Link, Operation, Shorthand, Tree};
use renderer_base::Work;
use renderer_unicode::{Case, Property, property};

/// What the flags and the modifiers at a place say of its characters.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Rules {
    code_points: bool,
    sets: bool,
    /// §22.2.2.7.3 Canonicalize's mapping where case is ignored.
    pub case: Option<Fold>,
}

/// [`Case`], in an order, so that rules are a key.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Fold {
    Upper,
    Fold,
}

impl Fold {
    pub fn case(self) -> Case {
        match self {
            Fold::Upper => Case::Upper,
            Fold::Fold => Case::Fold,
        }
    }
}

impl Rules {
    pub fn new(flags: Flags, modifiers: Flags) -> Rules {
        let code_points = flags.code_points();
        let fold = if code_points { Fold::Fold } else { Fold::Upper };
        Rules {
            code_points,
            sets: flags.has(Flags::UNICODE_SETS),
            case: modifiers.has(Flags::IGNORE_CASE).then_some(fold),
        }
    }

    /// The mapping under which a set's members are taken together, §22.2.2.9.5 MaybeSimpleCaseFolding: only with `v`.
    fn folds(self) -> Option<Case> {
        self.case.filter(|_| self.sets).map(Fold::case)
    }

    /// Adds a range as §22.2.2.9.5 MaybeSimpleCaseFolding has it.
    fn insert(self, set: &mut Ranges, first: u32, last: u32) {
        let Some(case) = self.folds() else {
            set.insert(first, last);
            return;
        };
        let moved = case.moved();
        let begin = moved.partition_point(|pair| pair.0 < first);
        let mut at = first;
        for &(from, to) in moved[begin..].iter().take_while(|pair| pair.0 <= last) {
            if from > at {
                set.insert(at, from - 1);
            }
            set.insert(to, to);
            at = from + 1;
        }
        if at <= last {
            set.insert(at, last);
        }
    }

    fn folded(self, ranges: impl Iterator<Item = (u32, u32)>) -> Ranges {
        let mut set = Ranges::default();
        ranges.for_each(|(first, last)| self.insert(&mut set, first, last));
        set
    }

    /// §22.2.2.9.6 CharacterComplement, in §22.2.2.9.4 AllCharacters.
    fn complement(self, set: &Ranges) -> Ranges {
        let mut rest = set.complement();
        if let Some(case) = self.folds() {
            rest.subtract(&Ranges::of(
                case.moved().iter().map(|pair| (pair.0, pair.0)),
            ));
        }
        rest
    }

    /// The members a set is asked for with §22.2.2.7.1 CharacterSetMatcher: with case ignored, all that are one with them.
    pub fn closed(self, mut set: Ranges) -> Ranges {
        if let Some(fold) = self.case {
            set.close(fold.case());
        }
        set
    }

    /// §12.3 Line Terminators.
    pub fn line_ends() -> Ranges {
        Ranges::of([(0x0A, 0x0A), (0x0D, 0x0D), (0x2028, 0x2029)])
    }

    /// The characters of §22.2.1 CharacterClassEscape's letters, §22.2.2.9.3 WordCharacters among them.
    pub fn shorthand(self, set: Shorthand, inverted: bool) -> Ranges {
        let ranges = match set {
            Shorthand::Digit => Ranges::of([(0x30, 0x39)]),
            Shorthand::Word => {
                let mut word = Ranges::of([(0x30, 0x39), (0x41, 0x5A), (0x5F, 0x5F), (0x61, 0x7A)]);
                if self.case == Some(Fold::Fold) {
                    word = self.closed(word);
                }
                word
            }
            Shorthand::Space => {
                let Some(Property::Set(separators)) = property(None, "Space_Separator") else {
                    unreachable!("Space_Separator is a general category")
                };
                let mut space = Ranges::of([(0x09, 0x09), (0x0B, 0x0C), (0xFEFF, 0xFEFF)]);
                space.unite(Ranges::of(separators.ranges()));
                space.unite(Rules::line_ends());
                space
            }
        };
        let ranges = self.folded(ranges.iter());
        if inverted {
            self.complement(&ranges)
        } else {
            ranges
        }
    }

    /// The characters and strings of a `\p{…}` or `\P{…}`.
    pub fn property(self, property: Property, inverted: bool) -> Members {
        match property {
            Property::Set(set) => {
                let characters = self.folded(set.ranges());
                let characters = if inverted {
                    self.complement(&characters)
                } else {
                    characters
                };
                Members {
                    characters,
                    ..Members::default()
                }
            }
            Property::Strings(strings) => {
                let mut members = Members::default();
                strings
                    .iter()
                    .for_each(|string| self.add(&mut members, string));
                members
            }
        }
    }

    /// Adds one string of a `\q{…}` or of a property, which may be a single character.
    fn add(self, members: &mut Members, mut string: Vec<u32>) {
        if let Some(case) = self.folds() {
            string.iter_mut().for_each(|c| *c = case.map(*c));
        }
        match string[..] {
            [c] => members.characters.insert(c, c),
            _ => {
                members.strings.insert(string.into());
            }
        }
    }
}

/// A class or a `\q{…}` that is being read.
#[derive(Debug)]
struct Level {
    inverted: bool,
    operation: Operation,
    /// The member read next.
    next: Link,
    first: bool,
    members: Members,
}

/// Reads a class's members into one set.
#[derive(Debug)]
pub(crate) struct ClassReader {
    rules: Rules,
    levels: Vec<Level>,
}

impl ClassReader {
    pub fn new(rules: Rules, inverted: bool, operation: Operation, members: Link) -> ClassReader {
        let mut reader = ClassReader {
            rules,
            levels: Vec::new(),
        };
        reader.open(inverted, operation, members);
        reader
    }

    fn open(&mut self, inverted: bool, operation: Operation, next: Link) {
        self.levels.push(Level {
            inverted,
            operation,
            next,
            first: true,
            members: Members::default(),
        });
    }

    /// Reads one member; the whole set once there is no more. Its characters are not yet closed under case.
    pub fn step(&mut self, tree: &Tree, work: &mut Work) -> Option<Members> {
        let rules = self.rules;
        let level = self
            .levels
            .last_mut()
            .expect("a class is read to its end once");
        if level.next == Link::NONE {
            let mut level = self.levels.pop().expect("a level was just seen");
            if level.inverted {
                debug_assert!(
                    level.members.strings.is_empty(),
                    "the parser lets no inverted class hold strings"
                );
                level.members.characters = if rules.sets {
                    rules.complement(&level.members.characters)
                } else {
                    // §22.2.2.7.1 CharacterSetMatcher inverts what it found with case ignored.
                    rules.closed(level.members.characters).complement()
                };
            }
            if self.levels.is_empty() {
                return Some(level.members);
            }
            self.take(level.members, work);
            return None;
        }
        let node = *tree.at(level.next);
        level.next = node.next;
        match node.kind {
            Kind::Character(c) => self.range(c, c, work),
            Kind::Range(first, last) => self.range(first, last, work),
            Kind::Shorthand { set, inverted } => {
                let characters = rules.shorthand(set, inverted);
                self.take(
                    Members {
                        characters,
                        ..Members::default()
                    },
                    work,
                );
            }
            Kind::Property { property, inverted } => {
                self.take(rules.property(property, inverted), work)
            }
            Kind::Class {
                inverted,
                operation,
                members,
            } => self.open(inverted, operation, members),
            Kind::Strings { alternatives } => self.open(false, Operation::Union, alternatives),
            Kind::Alternative { terms } => {
                let mut string = Vec::new();
                let mut at = terms;
                while at != Link::NONE {
                    let Kind::Character(c) = tree.at(at).kind else {
                        unreachable!("a string of a class holds characters only")
                    };
                    string.push(c);
                    at = tree.at(at).next;
                }
                work.charge(string.len() as u64);
                let mut members = Members::default();
                rules.add(&mut members, string);
                self.take(members, work);
            }
            kind => unreachable!("a class holds {kind:?}"),
        }
        None
    }

    /// Takes a range, into the set where that is all there is to do.
    fn range(&mut self, first: u32, last: u32, work: &mut Work) {
        let level = self
            .levels
            .last_mut()
            .expect("a member is read of an open class");
        if level.operation == Operation::Union {
            level.first = false;
            self.rules
                .insert(&mut level.members.characters, first, last);
            return;
        }
        let mut members = Members::default();
        self.rules.insert(&mut members.characters, first, last);
        self.take(members, work);
    }

    fn take(&mut self, members: Members, work: &mut Work) {
        work.charge((members.characters.len() + members.strings.len()) as u64);
        let level = self
            .levels
            .last_mut()
            .expect("a member is read of an open class");
        match level.operation {
            _ if level.first => level.members = members,
            Operation::Union => level.members.unite(members),
            Operation::Intersection => level.members.intersect(members),
            Operation::Subtraction => level.members.subtract(&members),
        }
        level.first = false;
    }
}
