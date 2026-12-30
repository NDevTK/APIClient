//! What iterates: ECMAScript §14.7.5 The for-in, for-of, and for-await-of Statements, and §15.5.5 Runtime Semantics:
//! Evaluation of `yield`.

use super::{Around, AroundKind, Emitter, Exit, Label, Region, Task};
use renderer_content::code::{Op, Reg, cell};
use renderer_content::store::Name;
use renderer_content::tree::{At, List, Node};
use renderer_heap::Value;

impl Emitter<'_> {
    /// The three cells of an iterator: itself, its `next`, and whether it is done.
    pub(super) fn iterator(&mut self) -> Reg {
        let first = self.take();
        self.take();
        self.take();
        first
    }

    /// Makes the iterator of a value: ECMAScript §7.4.4 GetIterator ( obj, kind ).
    pub(super) fn iterate(
        &mut self,
        iterator: Reg,
        from: Reg,
        is_async: bool,
        itself: bool,
    ) -> Vec<Task> {
        let site = self.site(Name::NEXT);
        vec![
            Task::Emit(Op::Iterate {
                to: iterator,
                from,
                is_async,
                itself,
            }),
            Task::Emit(Op::GetProperty {
                to: iterator + 1,
                object: iterator,
                site,
            }),
        ]
    }

    /// Keeps the environment for what goes on behind a throw.
    pub(super) fn save(&self, to: Reg) -> Task {
        Task::Emit(Op::Move {
            to,
            from: cell::ENVIRONMENT,
        })
    }

    /// What was around ends here. What a throw in it goes on with: the iterator is closed, and it goes on being thrown.
    pub(super) fn closes(
        &mut self,
        iterator: Reg,
        is_async: bool,
        [to, at]: [Label; 2],
        saved: Reg,
        value: Reg,
    ) -> Vec<Task> {
        let end = self.label();
        vec![
            Task::EndRegion { to, at, value },
            Task::Jump(Op::Jump { at: end }),
            Task::Place(at),
            Task::Emit(Op::Move {
                to: cell::ENVIRONMENT,
                from: saved,
            }),
            Task::Close {
                iterator,
                is_async,
                throws: true,
            },
            Task::Emit(Op::Throw { a: value }),
            Task::Place(end),
        ]
    }

    pub(super) fn place_here(&mut self, label: Label) {
        self.labels[label as usize] = self.ops.len() as u32;
    }

    /// Closes an iterator that is not done: ECMAScript §7.4.11 IteratorClose and §7.4.13 AsyncIteratorClose (
    /// iteratorRecord, completion ).
    pub(super) fn close(&mut self, iterator: Reg, is_async: bool, throws: bool) {
        if !is_async {
            return self.emit(Op::Close { iterator, throws });
        }
        let free = self.free;
        let (method, this, thrown) = (self.take(), self.take(), self.take());
        let [skip, from, to, at] = [(); 4].map(|()| self.label());
        self.jump(Op::JumpTrue {
            a: iterator + 2,
            at: skip,
        });
        self.emit_constant(iterator + 2, Value::TRUE);
        self.place_here(from);
        let site = self.site(Name::RETURN);
        self.emit(Op::GetProperty {
            to: method,
            object: iterator,
            site,
        });
        self.jump(Op::JumpNullish {
            a: method,
            at: skip,
        });
        self.emit(Op::Move {
            to: this,
            from: iterator,
        });
        self.emit(Op::Call {
            to: method,
            from: method,
            count: 0,
            is_bare: false,
        });
        self.emit(Op::Await {
            to: method,
            a: method,
        });
        if throws {
            // What closing throws is dropped for what is thrown already.
            self.place_here(to);
            self.jump(Op::Jump { at: skip });
            self.place_here(at);
            self.handlers.push(renderer_content::code::Handler {
                from,
                to,
                at,
                value: thrown,
            });
        } else {
            self.emit(Op::IsObject { a: method });
        }
        self.place_here(skip);
        self.free = free;
    }

    /// ECMAScript §14.7.5.7 ForIn/OfBodyEvaluation, step 6.g: new bindings for a turn, without values.
    pub(super) fn renew(&mut self, scope: u32) {
        let cells = self.plan.sizes[scope as usize];
        if cells != 0 {
            self.emit(Op::PopEnvironment);
            self.emit(Op::PushEnvironment { cells });
        }
        let script = self.script;
        for i in &script.scopes[scope as usize].bindings {
            let binding = &script.bindings[*i as usize];
            if let (Some(&to), true) = (self.cells.get(i), binding.early) {
                self.emit_constant(to, Value::HOLE);
            }
        }
    }

    /// The target, the object and the body of a loop over an object.
    fn parts(&self, parts: u32) -> [At; 3] {
        let list = List {
            first: parts,
            count: 3,
        };
        let &[target, object, body] = self.items(list) else {
            unreachable!("a loop over an object has three parts");
        };
        [target, object, body]
    }

    /// Gives a turn's value to the target.
    fn turn(&self, target: At, value: Reg) -> Task {
        match self.node(target) {
            Node::Declare { target, .. } => Task::Initialize {
                target,
                value,
                from: 0,
            },
            Node::Using { target, .. } => Task::Initialize {
                target,
                value,
                from: 0,
            },
            _ => Task::Assign { target, value },
        }
    }

    pub(super) fn for_in(&mut self, scope: u32, parts: u32, jump: u32) {
        let [target, object, body] = self.parts(parts);
        let free = self.free;
        let [next, leave] = [(); 2].map(|()| self.label());
        let (keys, value) = (self.iterator(), self.take());
        let mut tasks = Vec::new();
        if let Node::Declare { value: 1.., .. } = self.node(target) {
            // §B.3.5 Initializers in ForIn Statement Heads.
            tasks.push(Task::Statement(target));
        }
        tasks.extend([
            Task::OpenScope(scope),
            Task::Value(object, value),
            Task::Emit(Op::Enumerate {
                to: keys,
                object: value,
            }),
            Task::Place(next),
            Task::Renew(scope),
            Task::Jump(Op::NextKey {
                to: value,
                keys,
                at: leave,
            }),
            self.turn(target, value),
            Task::Statement(body),
            Task::Jump(Op::Jump { at: next }),
            Task::Place(leave),
            Task::EndLoop,
            Task::CloseScope(scope),
            Task::Free(free),
        ]);
        self.loops(scope, jump, leave, next);
        self.plan(&tasks);
    }

    /// Lets a `break` and a `continue` leave the body of a loop whose scope is not open yet.
    fn loops(&mut self, scope: u32, jump: u32, leave: Label, next: Label) {
        let own = u32::from(self.plan.sizes[scope as usize] != 0);
        let environments = self.environments + own;
        self.around.push(Around {
            environments,
            region: Region::default(),
            kind: AroundKind::Jump { jump, leave, next },
        });
    }

    pub(super) fn for_of(&mut self, scope: u32, parts: u32, jump: u32, is_async: bool) {
        let [target, object, body] = self.parts(parts);
        let free = self.free;
        let [from, to, at, next, leave] = [(); 5].map(|()| self.label());
        let iterator = self.iterator();
        let (value, saved, thrown) = (self.take(), self.take(), self.take());
        let begins = [Task::OpenScope(scope), Task::Value(object, value)];
        let iterates = self.iterate(iterator, value, is_async, true);
        let mut tasks = Vec::from([
            self.save(saved),
            Task::Iterating {
                iterator,
                jump,
                is_async,
                from,
            },
            Task::Place(from),
            Task::Place(next),
            Task::Renew(scope),
        ]);
        if is_async {
            tasks.extend(self.step_async(iterator, value, leave));
        } else {
            tasks.push(Task::Jump(Op::Step {
                to: value,
                iterator,
                at: leave,
            }));
        }
        let mut turn = vec![self.turn(target, value), Task::Statement(body)];
        if let Node::Using { is_await, .. } = self.node(target) {
            let is_async = is_await;
            turn.insert(0, Task::Use { value, is_async });
        }
        tasks.extend(self.disposing(scope, turn));
        tasks.push(Task::Jump(Op::Jump { at: next }));
        tasks.extend(self.closes(iterator, is_async, [to, at], saved, thrown));
        tasks.extend([
            Task::Place(leave),
            Task::EndLoop,
            Task::CloseScope(scope),
            Task::Free(free),
        ]);
        self.loops(scope, jump, leave, next);
        self.plan(&tasks);
        let place = self.place;
        self.place = self.script.places[self.script.bare(object) as usize];
        self.plan(&iterates);
        self.place = place;
        self.plan(&begins);
    }

    /// The next value of an asynchronous iterator. A throw meanwhile finds it done.
    fn step_async(&mut self, iterator: Reg, value: Reg, leave: Label) -> Vec<Task> {
        let (method, this) = (self.take(), self.take());
        let done = iterator + 2;
        let constant = |emitter: &mut Self, to, v| {
            let index = emitter.constant(v);
            Task::Emit(Op::Constant { to, index })
        };
        let site = self.site(Name::VALUE);
        vec![
            constant(self, done, Value::TRUE),
            Task::Emit(Op::Move {
                to: method,
                from: iterator + 1,
            }),
            Task::Emit(Op::Move {
                to: this,
                from: iterator,
            }),
            Task::Emit(Op::Call {
                to: value,
                from: method,
                count: 0,
                is_bare: false,
            }),
            Task::Emit(Op::Await {
                to: value,
                a: value,
            }),
            Task::Emit(Op::IsObject { a: value }),
            Task::Jump(Op::Done {
                a: value,
                at: leave,
            }),
            Task::Emit(Op::GetProperty {
                to: value,
                object: value,
                site,
            }),
            constant(self, done, Value::FALSE),
        ]
    }

    pub(super) fn yields(&mut self, value: At, to: Reg) {
        let free = self.free;
        let is_async = self.function().is_async;
        let sent = self.take();
        let returns = self.take();
        let mut tasks = Vec::new();
        let mut a = self.undefined;
        if value != 0 {
            a = self.take();
            tasks.push(Task::Value(value, a));
        }
        if is_async {
            tasks.push(Task::Emit(Op::Await { to: sent, a }));
            a = sent;
        }
        let on = self.label();
        tasks.extend([
            Task::Emit(Op::Yield { to: sent, a }),
            Task::Jump(Op::JumpFalse { a: returns, at: on }),
        ]);
        if is_async {
            tasks.push(Task::Emit(Op::Await { to: sent, a: sent }));
        }
        tasks.extend([
            Task::Leave(Exit::Return, sent),
            Task::Place(on),
            Task::Emit(Op::Move { to, from: sent }),
            Task::Free(free),
        ]);
        self.plan(&tasks);
    }

    /// `yield*`: the cells behind the iterator's have what was received, how (0 for `next`, 1 for a throw and 2 for a
    /// return), and what the iterator gave for it.
    pub(super) fn yields_all(&mut self, value: At, to: Reg) {
        let free = self.free;
        let is_async = self.function().is_async;
        let iterator = self.iterator();
        let (received, how, _) = (self.take(), self.take(), self.take());
        let mut tasks = vec![Task::Value(value, received)];
        tasks.extend(self.iterate(iterator, received, is_async, false));
        tasks.extend([
            Task::Value(0, received),
            Task::Emit(Op::Int { to: how, value: 0 }),
            Task::Delegated { iterator, to },
            Task::Free(free),
        ]);
        self.plan(&tasks);
    }

    pub(super) fn delegated(&mut self, iterator: Reg, to: Reg) {
        let is_async = self.function().is_async;
        let (received, how, result) = (iterator + 3, iterator + 4, iterator + 5);
        let [top, done, returns, end] = [(); 4].map(|()| self.label());
        let (hole, value) = (self.take(), self.take());
        self.emit_constant(hole, Value::HOLE);
        self.place_here(top);
        self.emit(Op::Delegate {
            to: result,
            iterator,
        });
        // An iterator without a `return` lets the generator return at once.
        self.jump(Op::JumpStrictEqual {
            a: result,
            b: hole,
            at: returns,
        });
        if is_async {
            self.emit(Op::Await {
                to: result,
                a: result,
            });
        }
        self.emit(Op::IsObject { a: result });
        self.jump(Op::Done {
            a: result,
            at: done,
        });
        let site = self.site(Name::VALUE);
        let get = Op::GetProperty {
            to: value,
            object: result,
            site,
        };
        let mut a = result;
        if is_async {
            self.emit(get);
            a = value;
        }
        self.emit(Op::YieldResult { to: received, a });
        self.jump(Op::Jump { at: top });
        self.place_here(done);
        self.emit(get);
        let two = self.take();
        let on = self.label();
        self.emit(Op::Int { to: two, value: 2 });
        self.jump(Op::JumpNotStrictEqual {
            a: how,
            b: two,
            at: on,
        });
        self.leave(Exit::Return, value);
        self.place_here(on);
        self.emit(Op::Move { to, from: value });
        self.jump(Op::Jump { at: end });
        self.place_here(returns);
        if is_async {
            self.emit(Op::Await {
                to: received,
                a: received,
            });
        }
        self.leave(Exit::Return, received);
        self.place_here(end);
    }
}
