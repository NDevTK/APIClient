//! ECMA-262 §22.2.2 Pattern Semantics as instructions: from a pattern's tree to its program.
//!
//! What is still to be written stands in a list of tasks, the next last, so a pattern's nesting takes no stack.

use crate::class::{ClassReader, Fold, Rules};
use crate::flags::Flags;
use crate::groups::Groups;
use crate::program::{Instruction, Program};
use crate::set::{Members, Ranges, Set};
use crate::syntax::Syntax;
use crate::tree::{Captures, Kind, Link, Shorthand};
use renderer_base::Work;
use std::collections::{BTreeMap, BTreeSet};

/// A place in the code that is known once it is reached.
type Label = u32;

/// A quantifier.
#[derive(Clone, Copy, Debug)]
struct Times {
    min: u32,
    max: u32,
    greedy: bool,
    captures: Captures,
}

#[derive(Debug)]
enum Task {
    /// The terms from `at` to the end of their list.
    Terms {
        at: Link,
        back: bool,
    },
    Term {
        at: Link,
        back: bool,
    },
    /// The alternatives from `at` to the last, each but that one going on at `end`.
    Alternatives {
        at: Link,
        end: Label,
        back: bool,
    },
    Class {
        reader: ClassReader,
        rules: Rules,
        times: Option<Times>,
        back: bool,
    },
    /// The strings from `at` on, then the set, then the empty string if it is one of them.
    Strings {
        strings: Box<[Box<[u32]>]>,
        at: usize,
        set: u32,
        rules: Rules,
        end: Label,
        back: bool,
    },
    Write(Instruction),
    Bind(Label),
}

/// A set that a pattern may name often.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Name {
    Character(u32),
    Shorthand(Shorthand, bool),
    Any { lines: bool },
}

#[derive(Debug)]
pub(crate) struct Emitter {
    syntax: Syntax,
    tasks: Vec<Task>,
    code: Vec<Instruction>,
    labels: Vec<u32>,
    sets: Vec<Set>,
    named: BTreeMap<(Name, Rules), u32>,
    /// The lists of groups, those of the pattern's references first.
    lists: Vec<Box<[u32]>>,
    numbered: BTreeMap<u32, u32>,
    /// The looks behind by their nodes, each with its place in the list, and whether that list is being written.
    behinds: Vec<(Link, Label)>,
    behind: BTreeMap<Link, u32>,
    /// How many of them are written, `None` while the pattern itself is, and the registers that one has.
    forwards: Option<usize>,
    own: u32,
    registers: u32,
    stage: Stage,
    optional: Vec<u32>,
    /// The nodes around the group that every match is to have.
    around: BTreeSet<Link>,
}

#[derive(Debug)]
enum Stage {
    Tasks,
    /// Puts places for labels, from the instruction numbered so on.
    Labels(usize),
    First(First),
}

/// What a match can begin with, found by following the code to every first character.
#[derive(Debug)]
struct First {
    /// Where to go on, and where that has been.
    open: Vec<u32>,
    seen: Vec<bool>,
    characters: Ranges,
    /// Some way begins with the text's beginning; some way reads nothing, or what is not known before.
    start: bool,
    free: bool,
}

impl Emitter {
    pub fn new(mut syntax: Syntax, group: Option<u32>) -> Emitter {
        let Groups { optional, around } = Groups::of(&syntax, group);
        let registers = syntax.groups.checked_add(1).and_then(|n| n.checked_mul(2));
        let lists = std::mem::take(&mut syntax.lists);
        let mut emitter = Emitter {
            tasks: Vec::new(),
            code: Vec::new(),
            labels: Vec::new(),
            sets: Vec::new(),
            named: BTreeMap::new(),
            lists,
            numbered: BTreeMap::new(),
            behinds: Vec::new(),
            behind: BTreeMap::new(),
            forwards: None,
            own: 0,
            registers: registers.expect("2^31 groups, more than any text holds"),
            stage: Stage::Tasks,
            optional,
            around,
            syntax,
        };
        emitter.tasks.push(Task::Write(Instruction::Match));
        emitter.body(emitter.syntax.alternatives, false);
        emitter
    }

    /// Writes one piece; the program once it is whole.
    pub fn step(&mut self, work: &mut Work) -> Option<Program> {
        work.charge(1);
        match &mut self.stage {
            Stage::Tasks => {
                match self.tasks.pop() {
                    Some(task) => self.task(task, work),
                    None => self.next_behind(),
                }
                None
            }
            Stage::Labels(at) => {
                let at = *at;
                if at == self.code.len() {
                    self.stage = Stage::First(First {
                        open: vec![0],
                        seen: vec![false; self.code.len()],
                        characters: Ranges::default(),
                        start: false,
                        free: false,
                    });
                    return None;
                }
                let labels = &self.labels;
                let place = |label: &mut u32| *label = labels[*label as usize];
                match &mut self.code[at] {
                    Instruction::Jump { to } => place(to),
                    Instruction::Split { later } => place(later),
                    Instruction::Loop { exit, .. } | Instruction::Repeat { exit, .. } => {
                        place(exit)
                    }
                    Instruction::Next { head, .. } => place(head),
                    Instruction::Look { after, .. } => place(after),
                    _ => {}
                }
                self.stage = Stage::Labels(at + 1);
                None
            }
            Stage::First(first) => {
                if first.step(&self.code, &self.sets, work) {
                    return None;
                }
                let anchored = first.start && !first.free && first.characters.len() == 0;
                let known = !first.start && !first.free;
                let set = known.then(|| Set::new(&first.characters));
                Some(self.finish(set, anchored))
            }
        }
    }

    fn finish(&mut self, first: Option<Set>, anchored: bool) -> Program {
        let first = first.map(|set| self.set(set));
        Program {
            flags: self.syntax.flags,
            groups: self.syntax.groups,
            optional: std::mem::take(&mut self.optional).into(),
            names: std::mem::take(&mut self.syntax.names).into(),
            code: std::mem::take(&mut self.code).into(),
            sets: std::mem::take(&mut self.sets).into(),
            lists: std::mem::take(&mut self.lists).into(),
            registers: self.own,
            behinds: self
                .behinds
                .iter()
                .map(|&(_, label)| self.labels[label as usize])
                .collect(),
            first,
            anchored,
        }
    }

    /// Goes on to the next look behind that is to stand forwards, or behind the last to the labels.
    fn next_behind(&mut self) {
        if self.forwards.is_none() {
            self.own = self.registers;
        }
        let written = self.forwards.map_or(0, |written| written + 1);
        self.forwards = Some(written);
        let Some(&(alternatives, begin)) = self.behinds.get(written) else {
            self.stage = Stage::Labels(0);
            return;
        };
        self.labels[begin as usize] = index(self.code.len());
        self.tasks.push(Task::Write(Instruction::Held));
        self.body(alternatives, false);
    }

    fn label(&mut self) -> Label {
        self.labels.push(u32::MAX);
        index(self.labels.len() - 1)
    }

    fn register(&mut self) -> u32 {
        let register = self.registers;
        self.registers = register
            .checked_add(1)
            .expect("2^32 registers, more than any text asks for");
        register
    }

    fn set(&mut self, set: Set) -> u32 {
        self.sets.push(set);
        index(self.sets.len() - 1)
    }

    fn named(&mut self, name: Name, rules: Rules) -> u32 {
        if let Some(&set) = self.named.get(&(name, rules)) {
            return set;
        }
        let ranges = match name {
            Name::Character(c) => rules.closed(Ranges::of([(c, c)])),
            Name::Shorthand(set, inverted) => rules.closed(rules.shorthand(set, inverted)),
            Name::Any { lines: true } => Rules::line_ends().complement(),
            Name::Any { lines: false } => Ranges::default().complement(),
        };
        let set = self.set(Set::new(&ranges));
        self.named.insert((name, rules), set);
        set
    }

    /// Puts off the tasks, the first of them on top.
    fn tasks<const N: usize>(&mut self, tasks: [Task; N]) {
        self.tasks.extend(tasks.into_iter().rev());
    }

    /// The alternative with the group that every match is to have, or all of them.
    fn alternatives(&self, first: Link) -> (Link, bool) {
        let tree = &self.syntax.tree;
        let mut at = first;
        while at != Link::NONE {
            if self.around.contains(&at) {
                return (at, true);
            }
            at = tree.at(at).next;
        }
        (first, tree.at(first).next == Link::NONE)
    }

    /// Puts off a disjunction.
    fn body(&mut self, alternatives: Link, back: bool) {
        let (alternatives, alone) = self.alternatives(alternatives);
        let Kind::Alternative { terms } = self.syntax.tree.at(alternatives).kind else {
            unreachable!("a disjunction is a list of alternatives")
        };
        if alone {
            self.tasks([Task::Terms { at: terms, back }]);
            return;
        }
        let end = self.label();
        self.tasks([
            Task::Alternatives {
                at: alternatives,
                end,
                back,
            },
            Task::Bind(end),
        ]);
    }

    fn task(&mut self, task: Task, work: &mut Work) {
        match task {
            Task::Write(instruction) => self.code.push(instruction),
            Task::Bind(label) => self.labels[label as usize] = index(self.code.len()),
            Task::Terms { at: Link::NONE, .. } => {}
            Task::Terms { at, back } => {
                let rest = Task::Terms {
                    at: self.syntax.tree.at(at).next,
                    back,
                };
                // §22.2.2.3.4 MatchSequence: read backwards, the last term is the first.
                if back {
                    self.tasks([rest, Task::Term { at, back }]);
                } else {
                    self.tasks([Task::Term { at, back }, rest]);
                }
            }
            Task::Alternatives { at, end, back } => {
                let node = self.syntax.tree.at(at);
                let (kind, next) = (node.kind, node.next);
                let Kind::Alternative { terms } = kind else {
                    unreachable!("a disjunction is a list of alternatives")
                };
                if next == Link::NONE {
                    self.tasks([Task::Terms { at: terms, back }]);
                    return;
                }
                let later = self.label();
                self.code.push(Instruction::Split { later });
                self.tasks([
                    Task::Terms { at: terms, back },
                    Task::Write(Instruction::Jump { to: end }),
                    Task::Bind(later),
                    Task::Alternatives {
                        at: next,
                        end,
                        back,
                    },
                ]);
            }
            Task::Term { at, back } => {
                let node = *self.syntax.tree.at(at);
                match node.kind {
                    Kind::Repeat {
                        of,
                        min,
                        max,
                        greedy,
                        captures,
                    } => {
                        let least = u32::from(self.around.contains(&at));
                        self.repeated(
                            of,
                            Times {
                                min: min.max(least),
                                max,
                                greedy,
                                captures,
                            },
                            back,
                            work,
                        );
                    }
                    kind => self.term(kind, node.modifiers, None, back, work),
                }
            }
            Task::Class {
                mut reader,
                rules,
                times,
                back,
            } => match reader.step(&self.syntax.tree, work) {
                None => self.tasks.push(Task::Class {
                    reader,
                    rules,
                    times,
                    back,
                }),
                Some(members) => self.members(members, rules, times, back, work),
            },
            Task::Strings {
                strings,
                at,
                set,
                rules,
                end,
                back,
            } => self.strings(strings, at, set, rules, end, back),
        }
    }

    /// §22.2.2.3 CompileSubpattern of a term with its quantifier.
    fn repeated(&mut self, of: Link, times: Times, back: bool, work: &mut Work) {
        let node = *self.syntax.tree.at(of);
        match node.kind {
            // §22.2.2.3.1 RepeatMatcher step 1.
            _ if times.max == 0 => {}
            Kind::Character(_)
            | Kind::Any
            | Kind::Shorthand { .. }
            | Kind::Property { .. }
            | Kind::Class { .. } => {
                self.term(node.kind, node.modifiers, Some(times), back, work);
            }
            _ => self.repeat(times, Task::Term { at: of, back }),
        }
    }

    /// §22.2.2.3 CompileSubpattern of a term that is no quantifier's. `times` is one around it, where it reads one character
    /// or is a class.
    fn term(
        &mut self,
        kind: Kind,
        modifiers: Flags,
        times: Option<Times>,
        back: bool,
        work: &mut Work,
    ) {
        let rules = Rules::new(self.syntax.flags, modifiers);
        let lines = modifiers.has(Flags::MULTILINE);
        match kind {
            Kind::Character(character) => {
                self.character(character, rules, times, back);
            }
            Kind::Any => {
                let set = self.named(
                    Name::Any {
                        lines: !modifiers.has(Flags::DOT_ALL),
                    },
                    rules,
                );
                self.read(set, times, back);
            }
            Kind::Shorthand { set, inverted } => {
                let set = self.named(Name::Shorthand(set, inverted), rules);
                self.read(set, times, back);
            }
            Kind::Property { property, inverted } => {
                self.members(rules.property(property, inverted), rules, times, back, work);
            }
            Kind::Class {
                inverted,
                operation,
                members,
            } => {
                let reader = ClassReader::new(rules, inverted, operation, members);
                self.tasks.push(Task::Class {
                    reader,
                    rules,
                    times,
                    back,
                });
            }
            Kind::LineStart => self.code.push(Instruction::Start { lines }),
            Kind::LineEnd => self.code.push(Instruction::End { lines }),
            Kind::WordBoundary { inverted } => {
                let set = self.named(Name::Shorthand(Shorthand::Word, false), rules);
                self.code.push(Instruction::Boundary { set, inverted });
            }
            Kind::Group {
                number: None,
                alternatives,
            } => self.body(alternatives, back),
            Kind::Group {
                number: Some(group),
                alternatives,
            } => {
                let from = self.register();
                self.code.push(Instruction::Mark { register: from });
                self.tasks
                    .push(Task::Write(Instruction::Capture { group, from, back }));
                self.body(alternatives, back);
            }
            Kind::Look {
                behind,
                inverted,
                alternatives,
                captures,
            } => {
                let after = self.label();
                let Captures {
                    after: groups_after,
                    to: groups_to,
                } = captures;
                let place = behind.then(|| self.behind(alternatives));
                self.code.push(Instruction::Look {
                    inverted,
                    after,
                    groups_after,
                    groups_to,
                    behind: place,
                });
                if behind && self.forwards.is_some() {
                    self.tasks.push(Task::Bind(after));
                    return;
                }
                self.tasks([Task::Write(Instruction::Held), Task::Bind(after)]);
                self.body(alternatives, behind);
            }
            Kind::BackReference(group) => {
                let next = index(self.lists.len());
                let list = *self.numbered.entry(group).or_insert(next);
                if list == next {
                    self.lists.push([group].into());
                }
                self.refer(list, rules, back);
            }
            Kind::NamedReference(at) => {
                self.refer(self.syntax.references[at as usize], rules, back)
            }
            kind => unreachable!("a term is {kind:?}"),
        }
    }

    fn character(&mut self, character: u32, rules: Rules, times: Option<Times>, back: bool) {
        let one = rules
            .case
            .is_none_or(|fold| fold.case().is_alone(character));
        if one && times.is_none() {
            self.code.push(Instruction::Character { character, back });
        } else {
            let set = self.named(Name::Character(character), rules);
            self.read(set, times, back);
        }
    }

    /// The place of the look behind among the others. The first time it is met its pattern is written forwards, behind all else.
    fn behind(&mut self, alternatives: Link) -> u32 {
        if let Some(&place) = self.behind.get(&alternatives) {
            return place;
        }
        let (place, begin) = (index(self.behinds.len()), self.label());
        self.behinds.push((alternatives, begin));
        self.behind.insert(alternatives, place);
        place
    }

    fn refer(&mut self, list: u32, rules: Rules, back: bool) {
        let case = rules.case.map(Fold::case);
        self.code.push(Instruction::Reference { list, case, back });
    }

    /// Reads a character of the set, once or as often as said.
    fn read(&mut self, set: u32, times: Option<Times>, back: bool) {
        self.code.push(match times {
            None => Instruction::Set { set, back },
            Some(Times {
                min, max, greedy, ..
            }) => Instruction::Run {
                set,
                min,
                max,
                greedy,
                back,
            },
        });
    }

    /// A class that is read. §22.2.2.7 CompileAtom's CharacterClass: its longer strings go first.
    fn members(
        &mut self,
        members: Members,
        rules: Rules,
        times: Option<Times>,
        back: bool,
        work: &mut Work,
    ) {
        work.charge((members.characters.len() + members.strings.len()) as u64);
        let set = self.set(Set::new(&rules.closed(members.characters)));
        if members.strings.is_empty() {
            self.read(set, times, back);
            return;
        }
        let characters: usize = members.strings.iter().map(|string| string.len()).sum();
        work.charge(characters as u64);
        let mut strings: Vec<_> = members.strings.into_iter().collect();
        strings.sort_by_key(|string| std::cmp::Reverse(string.len()));
        let end = self.label();
        let task = Task::Strings {
            strings: strings.into(),
            at: 0,
            set,
            rules,
            end,
            back,
        };
        match times {
            Some(times) => self.repeat(times, task),
            None => self.tasks.push(task),
        }
    }

    fn strings(
        &mut self,
        strings: Box<[Box<[u32]>]>,
        at: usize,
        set: u32,
        rules: Rules,
        end: Label,
        back: bool,
    ) {
        let empty = strings.last().is_some_and(|string| string.is_empty());
        if at < strings.len() - usize::from(empty) {
            let later = self.label();
            self.code.push(Instruction::Split { later });
            let length = strings[at].len();
            for i in 0..length {
                let character = strings[at][if back { length - 1 - i } else { i }];
                self.character(character, rules, None, back);
            }
            self.code.push(Instruction::Jump { to: end });
            self.tasks([
                Task::Bind(later),
                Task::Strings {
                    strings,
                    at: at + 1,
                    set,
                    rules,
                    end,
                    back,
                },
            ]);
            return;
        }
        if empty {
            self.code.push(Instruction::Split { later: end });
        }
        self.code.push(Instruction::Set { set, back });
        self.tasks.push(Task::Bind(end));
    }

    /// §22.2.2.3.1 RepeatMatcher around what `body` writes.
    fn repeat(&mut self, times: Times, body: Task) {
        let Times {
            min,
            max,
            greedy,
            captures,
        } = times;
        let (mark, exit) = (self.register(), self.label());
        let Captures { after, to } = captures;
        let clear = (to > after).then_some(Instruction::Clear { after, to });
        let endless = max == u32::MAX;
        let (count, head) = if (min, max) == (0, 1) {
            // It is run once at most, so its end is the loop's.
            if greedy {
                self.code.push(Instruction::Split { later: exit });
            } else {
                let begin = self.label();
                self.code.push(Instruction::Split { later: begin });
                self.code.push(Instruction::Jump { to: exit });
                self.labels[begin as usize] = index(self.code.len());
            }
            (None, exit)
        } else {
            let head = self.label();
            let count = (min > 0 || !endless).then(|| self.register());
            if let Some(register) = count {
                self.code.push(Instruction::Zero { register });
            }
            self.labels[head as usize] = index(self.code.len());
            self.code.push(match count {
                Some(count) => Instruction::Loop {
                    count,
                    min,
                    max,
                    greedy,
                    exit,
                },
                None => Instruction::Repeat { greedy, exit },
            });
            (count, head)
        };
        self.code.push(Instruction::Mark { register: mark });
        self.code.extend(clear);
        let most = if endless { min } else { max };
        let next = Instruction::Next {
            count,
            min,
            most,
            mark,
            head,
        };
        self.tasks([body, Task::Write(next), Task::Bind(exit)]);
    }
}

fn index(length: usize) -> u32 {
    u32::try_from(length).expect("2^32 of a program's parts, more than any text asks for")
}

impl First {
    /// Follows one instruction; whether any is left.
    fn step(&mut self, code: &[Instruction], sets: &[Set], work: &mut Work) -> bool {
        let Some(at) = self.open.pop() else {
            return false;
        };
        if self.free || std::mem::replace(&mut self.seen[at as usize], true) {
            return true;
        }
        match code[at as usize] {
            Instruction::Character { character, .. } => {
                self.characters.insert(character, character)
            }
            Instruction::Set { set, .. } => self.read(&sets[set as usize], work),
            Instruction::Run { set, min, .. } => {
                self.read(&sets[set as usize], work);
                if min == 0 {
                    self.open.push(at + 1);
                }
            }
            Instruction::Start { lines: false } => self.start = true,
            Instruction::Match | Instruction::Reference { .. } => self.free = true,
            Instruction::Jump { to } => self.open.push(to),
            Instruction::Split { later } => self.open.extend([later, at + 1]),
            Instruction::Zero { .. } => match code[at as usize + 1] {
                // The body is run at least once before the loop can end.
                Instruction::Loop { min: 1.., .. } => self.open.push(at + 2),
                _ => self.open.push(at + 1),
            },
            Instruction::Loop { exit, .. } | Instruction::Repeat { exit, .. } => {
                self.open.extend([exit, at + 1])
            }
            Instruction::Next { head, .. } => self.open.push(head),
            Instruction::Look { after, .. } => self.open.push(after),
            Instruction::Held => unreachable!("a look is stepped over"),
            Instruction::Start { lines: true }
            | Instruction::End { .. }
            | Instruction::Boundary { .. }
            | Instruction::Mark { .. }
            | Instruction::Capture { .. }
            | Instruction::Clear { .. } => self.open.push(at + 1),
        }
        true
    }

    fn read(&mut self, set: &Set, work: &mut Work) {
        for (first, last) in set.ranges() {
            self.characters.insert(first, last);
            work.charge(1);
        }
    }
}
