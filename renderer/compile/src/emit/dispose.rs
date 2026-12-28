//! Scopes with `using` and `await using`: Explicit Resource Management §14.2.2 Runtime Semantics: Evaluation of a block, whose resources are
//! disposed of on every way out of it. It is built like a `try` with a `finally`.

use super::{Around, AroundKind, Emitter, FIRST_EXIT, Label, NORMAL, Region, THROWN, Task};
use renderer_content::code::{Op, Reg, cell};
use renderer_content::tree::Declared;

/// A scope whose resources are disposed of where it ends.
#[derive(Clone, Copy, Debug)]
pub(super) struct Disposal {
    /// The capability, and what is waited for.
    of: Reg,
    got: Reg,
    saved: Reg,
    how: Reg,
    what: Reg,
    from: Label,
    enter: Label,
    is_async: bool,
}

impl Emitter<'_> {
    /// Whether a scope declares resources, and whether any of them is waited for.
    pub(super) fn disposes(&self, scope: u32) -> Option<bool> {
        let bindings = &self.script.scopes[scope as usize].bindings;
        let declares = |declared| {
            let mut all = bindings
                .iter()
                .map(|at| &self.script.bindings[*at as usize]);
            all.any(|binding| binding.declared == declared)
        };
        let is_async = declares(Declared::AwaitUsing);
        (is_async || declares(Declared::Using)).then_some(is_async)
    }

    /// The tasks of what runs in a scope that is open, and behind them the disposal of what it declares.
    pub(super) fn disposing(&self, scope: u32, tasks: Vec<Task>) -> Vec<Task> {
        let Some(is_async) = self.disposes(scope) else {
            return tasks;
        };
        let opens = std::iter::once(Task::OpenDisposal { is_async });
        opens.chain(tasks).chain([Task::CloseDisposal]).collect()
    }

    pub(super) fn open_disposal(&mut self, is_async: bool) {
        let [from, enter] = [(); 2].map(|()| self.label());
        let [of, got, saved, how, what] = [(); 5].map(|()| self.take());
        self.disposals.push(Disposal {
            of,
            got,
            saved,
            how,
            what,
            from,
            enter,
            is_async,
        });
        let environments = self.environments;
        self.around.push(Around {
            environments,
            region: Region::default(),
            kind: AroundKind::Finally {
                enter,
                how,
                what,
                exits: Vec::new(),
                known: Default::default(),
            },
        });
        self.plan(&[
            Task::Emit(Op::OpenDisposal { to: of }),
            Task::Emit(Op::Move {
                to: saved,
                from: cell::ENVIRONMENT,
            }),
            Task::Place(from),
        ]);
    }

    /// Gives a target the value, which is a resource of the innermost scope that has any.
    pub(super) fn uses(&mut self, value: Reg, is_async: bool) {
        let of = self.disposals.last().expect("its scope disposes of it").of;
        self.emit(Op::Use {
            of,
            a: value,
            is_async,
        });
    }

    pub(super) fn close_disposal(&mut self) {
        let of = self.disposals.pop().expect("one was opened");
        let [to, at] = [(); 2].map(|()| self.label());
        let Disposal {
            saved, how, what, ..
        } = of;
        self.plan(&[
            Task::Place(to),
            Task::Handle {
                from: of.from,
                to,
                at,
                value: what,
            },
            Task::Emit(Op::Int {
                to: how,
                value: NORMAL,
            }),
            Task::Jump(Op::Jump { at: of.enter }),
            Task::Place(at),
            Task::Emit(Op::Move {
                to: cell::ENVIRONMENT,
                from: saved,
            }),
            Task::Emit(Op::Int {
                to: how,
                value: THROWN,
            }),
            Task::Emit(Op::DisposeThrew { of: of.of, a: what }),
            Task::Dispose(of),
        ]);
    }

    pub(super) fn dispose(&mut self, disposal: Disposal) {
        let around = self.around.pop().map(|around| around.kind);
        let Some(AroundKind::Finally { exits, .. }) = around else {
            unreachable!("the innermost thing around is the scope itself");
        };
        let Disposal { of, got, how, .. } = disposal;
        let done = self.label();
        let step = Task::Jump(Op::Dispose {
            to: got,
            of,
            at: done,
        });
        let mut tasks = vec![Task::Place(disposal.enter), step];
        if disposal.is_async {
            let [from, to, at] = [(); 3].map(|()| self.label());
            let again = Task::Jump(Op::Jump { at: disposal.enter });
            tasks.extend([
                Task::Place(from),
                Task::Emit(Op::Await { to: got, a: got }),
                Task::Place(to),
                Task::Handle {
                    from,
                    to,
                    at,
                    value: got,
                },
                again,
                Task::Place(at),
                Task::Emit(Op::DisposeThrew { of, a: got }),
                again,
            ]);
        }
        tasks.push(Task::Place(done));
        // What was thrown goes on being thrown by the disposal itself.
        for (value, exit) in (FIRST_EXIT..).zip(exits) {
            let next = self.label();
            tasks.extend([
                Task::Emit(Op::Int { to: got, value }),
                Task::Jump(Op::JumpNotStrictEqual {
                    a: how,
                    b: got,
                    at: next,
                }),
                Task::Leave(exit, disposal.what),
                Task::Place(next),
            ]);
        }
        self.plan(&tasks);
    }
}
