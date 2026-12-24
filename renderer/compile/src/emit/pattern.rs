//! ECMAScript §8.6.2 Runtime Semantics: BindingInitialization and §13.15.5 Destructuring Assignment.

use super::{Emitter, NO_JUMP, Task};
use renderer_content::code::{Op, Reg};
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
    /// The first cell of the keys met so far, where a rest leaves them out.
    pub keys: Option<Reg>,
    /// Whether the targets get their first value.
    pub declares: bool,
}

impl Emitter<'_> {
    /// Gives the targets of a pattern what the value has for them.
    pub(super) fn take_apart(&mut self, pattern: At, value: Reg, declares: bool) {
        let free = self.free;
        match self.node(pattern) {
            Node::ObjectPattern(list) => {
                self.emit(Op::TakesApart { a: value });
                let last = list
                    .count
                    .checked_sub(1)
                    .map(|i| self.items(list)[i as usize]);
                let rest = last.is_some_and(|at| matches!(self.node(at), Node::Rest(_)));
                let keys = rest.then(|| {
                    let first = self.free;
                    (1..list.count).for_each(|_| {
                        self.take();
                    });
                    first as Reg
                });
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
                    keys: None,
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
                    },
                    Task::Place(from),
                    Task::Item(apart),
                    Task::Place(to),
                    Task::EndLoop,
                ]);
                tasks.extend(self.closes(iterator, is_async, [from, to, at], saved, thrown));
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
                tasks.push(Task::Emit(Op::CopyRest {
                    to,
                    from: object,
                    keys: apart.keys.unwrap_or(0),
                    count: apart.at as u8,
                }));
                self.give(target, place, to, apart.declares, &mut tasks);
            }
            Node::Property { key, value, .. } => {
                // The key is converted before the target is looked at.
                let kept = apart.keys.map(|keys| keys + apart.at as Reg);
                let name = match self.node(key) {
                    Node::Text(name) if self.store.index(name).is_none() => Some(name),
                    _ => None,
                };
                let key_cell = match (kept, name) {
                    (Some(kept), _) => kept,
                    (None, Some(_)) => 0,
                    (None, None) => self.take(),
                };
                if kept.is_some() || name.is_none() {
                    self.key(key, key_cell, &mut tasks);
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
            Task::Initialize { target, value }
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

    fn bigint_key(&mut self, name: Name) -> Name {
        let text = self.store.text(name).to_string();
        if text.starts_with("0x") || text.starts_with("0o") || text.starts_with("0b") {
            self.fail("a key that is a BigInt in another radix than ten is not compiled yet");
        }
        name
    }
}
