//! Storage §7 The StorageManager interface: estimate(), and what `webkitTemporaryStorage` says of the same. Who runs the page has what its storage key keeps.

use crate::browser::{calls_with, object};
use crate::request::{self, Request, Use};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::Machine;
use renderer_js::object::Row;

/// How many bytes the caches, the databases and the service workers of a storage key take.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Weighs {
    pub caches: u64,
    pub databases: u64,
    pub workers: u64,
    /// What the quota is beyond that, which Chrome 159 has say nothing of a disk of 10 GiB and more.
    pub room: u64,
}

impl Weighs {
    /// That of a path that nobody keeps anything for.
    pub const NOTHING: Weighs = Weighs {
        caches: 0,
        databases: 0,
        workers: 0,
        room: 10 << 30,
    };
}

/// Whoever waits for it: a promise, or a callback that is called with the usage and the quota.
pub enum To {
    Promise(Value),
    Callback(Value),
}

pub fn asks(interpreter: &Interpreter<'_>, mem: &mut Mem, to: To) {
    let cells = match to {
        To::Promise(of) => [Value::TRUE, of],
        To::Callback(of) => [Value::FALSE, of],
    };
    request::asks_own(interpreter, mem, Use::Weighs, "about:storage", cells);
}

/// This came of what the request asked.
pub fn did(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, of: Weighs) {
    let cells = std::mem::replace(&mut mem.edit(r).module, Value::HOLE);
    let cells = *mem.get(Row::at(cells)).cells;
    let [is_promise, to] = [0, 1].map(|i| cells.get(mem, i).expect("whoever waits for it"));
    let number = |of: u64| Value::number(of as f64);
    let usage = of.caches + of.databases + of.workers;
    let quota = number(of.room + usage);
    if is_promise != Value::TRUE {
        return calls_with(interpreter, mem, to, &[number(usage), quota]);
    }
    // One that is nothing is left out.
    let details = [
        ("caches", of.caches),
        ("indexedDB", of.databases),
        ("serviceWorkerRegistrations", of.workers),
    ];
    let details = details.into_iter().filter(|(_, of)| *of != 0);
    let details = object(
        interpreter,
        mem,
        details.map(|(name, of)| (name, number(of))),
    );
    let all = [
        ("quota", quota),
        ("usage", number(usage)),
        ("usageDetails", details),
    ];
    let all = object(interpreter, mem, all);
    crate::tasks::queue(interpreter, mem, Machine::Settle, [to, all, Value::FALSE]);
}
