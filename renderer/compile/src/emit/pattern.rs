//! ECMAScript §8.6.2 Runtime Semantics: BindingInitialization and §13.15.5 Destructuring Assignment.

use super::{Emitter, NO_JUMP, Task};
use renderer_content::code::{Op, Reg, SPREADS};
use renderer_content::store::Name;
use renderer_content::tree::{At, List, Node};
use renderer_heap::Value;

/// A pattern that is taken apart, one part a task.
#[derive(Clone, Copy, Debug)]
pub(super) struct Apart {
    pub list: List,
    /// The part that is next.
    pub at: u32,
    /// The cell of the value, or the first of its iterator.
    pub from: Reg,
    /// Where the keys met so far are that a rest leaves out.
    pub keys: Keys,
    /// Whether the targets get their first value.
    pub declares: bool,
}

/// The keys that an object pattern met before its rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Keys {
    /// Nobody asks for them.
    None,
    /// In the cells from this one on.
    Cells(Reg),
    /// In the array in the cell.
    Array(Reg),
}

/// Keys that lie in cells.
const KEYS: u32 = 16;

impl Emitter<'_> {
    /// Gives the targets of a pattern what the value has for them.
    pub(super) fn take_apart(&mut self, pattern: At, value: Reg, declares: bool) {
        let free = self.free;
        match self.node(pattern) {
            Node::ObjectPattern(list) => {
                let place = self.place;
                self.place = self.script.apart_place(self.script.bare(pattern));
                self.emit(Op::TakesApart { a: value });
                self.place = place;
                let last = list
                    .count
                    .checked_sub(1)
                    .map(|i| self.items(list)[i as usize]);
                let rest = last.is_some_and(|at| matches!(self.node(at), Node::Rest(_)));
                let keys = match list.count - u32::from(rest) {
                    _ if !rest => Keys::None,
                    0 => Keys::Cells(0),
                    count @ ..=KEYS => {
                        let first = self.take();
                        (1..count).for_each(|_| {
                            self.take();
                        });
                        Keys::Cells(first)
                    }
                    _ => {
                        let to = self.take();
                        let (from, count) = (to, 0);
                        self.emit(Op::Array { to, from, count });
                        Keys::Array(to)
                    }
                };
                let apart = Apart {
                    list,
                    at: 0,
                    from: value,
                    keys,
                    declares,
                };
                self.plan(&[Task::Property(apart), Task::Free(free)]);
            }
            Node::ArrayPattern(list) => {
                let [from, to, at] = [(); 3].map(|()| self.label());
                let iterator = self.iterator();
                let (saved, thrown) = (self.take(), self.take());
                let apart = Apart {
                    list,
                    at: 0,
                    from: iterator,
                    keys: Keys::None,
                    declares,
                };
                let is_async = false;
                let mut tasks = self.iterate(iterator, value, is_async, true);
                tasks.extend([
                    self.save(saved),
                    Task::Iterating {
                        iterator,
                        jump: NO_JUMP,
                        is_async,
                        from,
                    },
                    Task::Place(from),
                    Task::Item(apart),
                ]);
                tasks.extend(self.closes(iterator, is_async, [to, at], saved, thrown));
                tasks.extend([
                    Task::Close {
                        iterator,
                        is_async,
                        throws: false,
                    },
                    Task::Free(free),
                ]);
                self.plan(&tasks);
            }
            node => unreachable!("{node:?} is no pattern"),
        }
    }

    /// One property of an object pattern, and then those behind it.
    pub(super) fn property(&mut self, apart: Apart) {
        let Some(&part) = self.items(apart.list).get(apart.at as usize) else {
            return;
        };
        let free = self.free;
        let mut tasks = Vec::new();
        let object = apart.from;
        match self.node(part) {
            Node::Rest(target) => {
                let place = self.target(target, apart.declares, &mut tasks);
                let to = self.take();
                let (keys, count) = match apart.keys {
                    Keys::Cells(first) => (first, apart.at as u8),
                    Keys::Array(array) => (array, SPREADS),
                    Keys::None => unreachable!("the rest is the last part"),
                };
                tasks.push(Task::Emit(Op::CopyRest {
                    to,
                    from: object,
                    keys,
                    count,
                }));
                self.give(target, place, to, apart.declares, &mut tasks);
            }
            Node::Property { key, value, .. } => {
                // The key is converted before the target is looked at.
                let name = match self.node(key) {
                    Node::Text(name) if self.store.index(name).is_none() => Some(name),
                    _ => None,
                };
                let key_cell = match (apart.keys, name) {
                    (Keys::Cells(first), _) => first + apart.at as Reg,
                    (Keys::None, Some(_)) => 0,
                    _ => self.take(),
                };
                if apart.keys != Keys::None || name.is_none() {
                    self.key(key, key_cell, &mut tasks);
                }
                if let Keys::Array(array) = apart.keys {
                    let value = key_cell;
                    tasks.push(Task::Emit(Op::Push { array, value }));
                }
                let (target, default) = self.with_default(value);
                let place = self.target(target, apart.declares, &mut tasks);
                let to = self.take();
                tasks.push(match name {
                    Some(name) => {
                        let site = self.site(name);
                        Task::Emit(Op::GetProperty { to, object, site })
                    }
                    None => Task::Emit(Op::GetItem {
                        to,
                        object,
                        key: key_cell,
                    }),
                });
                self.or_default(to, default, &mut tasks);
                self.give(target, place, to, apart.declares, &mut tasks);
            }
            node => unreachable!("{node:?} is no property of a pattern"),
        }
        tasks.extend([
            Task::Free(free),
            Task::Property(Apart {
                at: apart.at + 1,
                ..apart
            }),
        ]);
        self.plan(&tasks);
    }

    /// One element of an array pattern, and then those behind it.
    pub(super) fn item(&mut self, apart: Apart) {
        let Some(&part) = self.items(apart.list).get(apart.at as usize) else {
            return;
        };
        let free = self.free;
        let iterator = apart.from;
        let mut tasks = Vec::new();
        if part == 0 {
            let to = self.take();
            tasks.push(Task::Emit(Op::StepOr { to, iterator }));
        } else if let Node::Rest(target) = self.node(part) {
            let place = self.target(target, apart.declares, &mut tasks);
            let (to, value) = (self.take(), self.take());
            let (top, end) = (self.label(), self.label());
            tasks.extend([
                Task::Emit(Op::Array {
                    to,
                    from: value,
                    count: 0,
                }),
                Task::Place(top),
                Task::Emit(Op::StepOr {
                    to: value,
                    iterator,
                }),
                Task::Jump(Op::JumpTrue {
                    a: iterator + 2,
                    at: end,
                }),
                Task::Emit(Op::Push { array: to, value }),
                Task::Jump(Op::Jump { at: top }),
                Task::Place(end),
            ]);
            self.give(target, place, to, apart.declares, &mut tasks);
        } else {
            let (target, default) = self.with_default(part);
            let place = self.target(target, apart.declares, &mut tasks);
            let to = self.take();
            tasks.push(Task::Emit(Op::StepOr { to, iterator }));
            self.or_default(to, default, &mut tasks);
            self.give(target, place, to, apart.declares, &mut tasks);
        }
        tasks.extend([
            Task::Free(free),
            Task::Item(Apart {
                at: apart.at + 1,
                ..apart
            }),
        ]);
        self.plan(&tasks);
    }

    fn with_default(&self, at: At) -> (At, Option<At>) {
        match self.node(at) {
            Node::Default { target, value } => (target, Some(value)),
            _ => (at, None),
        }
    }

    /// The object and the key of a target that is assigned to, which are evaluated before its value is.
    fn target(&mut self, target: At, declares: bool, tasks: &mut Vec<Task>) -> (Reg, Reg) {
        match declares {
            true => (0, 0),
            false => self.place(target, &[target], tasks),
        }
    }

    fn or_default(&mut self, to: Reg, default: Option<At>, tasks: &mut Vec<Task>) {
        if let Some(other) = default {
            let given = self.label();
            tasks.extend([
                Task::Jump(Op::JumpNotStrictEqual {
                    a: to,
                    b: self.undefined,
                    at: given,
                }),
                Task::Value(other, to),
                Task::Place(given),
            ]);
        }
    }

    fn give(
        &mut self,
        target: At,
        (object, key): (Reg, Reg),
        value: Reg,
        declares: bool,
        tasks: &mut Vec<Task>,
    ) {
        tasks.push(if declares && object == 0 {
            Task::Initialize {
                target,
                value,
                from: 0,
            }
        } else {
            Task::Store {
                target,
                object,
                key,
                value,
            }
        });
    }

    /// The key of a property or a member, converted.
    pub(super) fn key(&mut self, key: At, to: Reg, tasks: &mut Vec<Task>) {
        match self.node(key) {
            Node::Computed(value) => {
                tasks.extend([Task::Value(value, to), Task::Emit(Op::ToKey { to, a: to })]);
            }
            Node::Text(name) => {
                let index = self.constant(Value::name(name.0));
                tasks.push(Task::Emit(Op::Constant { to, index }));
            }
            // A number is written as its text.
            Node::BigInt(name) => {
                let name = self.bigint_key(name);
                let index = self.constant(Value::name(name.0));
                tasks.push(Task::Emit(Op::Constant { to, index }));
            }
            _ => tasks.extend([Task::Value(key, to), Task::Emit(Op::ToKey { to, a: to })]),
        }
    }

    /// The number that a BigInt is, as its digits by ten.
    fn bigint_key(&mut self, name: Name) -> Name {
        let text = self.store.text(name).to_string();
        let radix = match text.get(..2) {
            Some("0x") => 16,
            Some("0o") => 8,
            Some("0b") => 2,
            _ => return name,
        };
        match u128::from_str_radix(&text[2..], radix) {
            Ok(value) => self.store.name(&value.to_string()),
            Err(_) => {
                self.fail("a key that is a BigInt of more than 128 bits in another radix than ten is not compiled yet");
                name
            }
        }
    }
}
