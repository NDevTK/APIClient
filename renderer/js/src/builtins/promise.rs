//! ECMAScript §27.2 Promise Objects, and the jobs they make.

use crate::builtins::{Call, Constant, ConstantOf, Native, Role, Stop, now, steps, tag, tail};
use crate::call::{Args, is_constructor};
use crate::generator::{self, NEXT, RETURN, THROW};
use crate::interpret::Interpreter;
use crate::machine::native::{A, B, CALLEE, NEW_TARGET, OWN, THIS};
use crate::machine::{self, Machine, Next, Step};
use crate::need;
use crate::object::{self, Class, Object, ObjectValue, Row};
use crate::operate;
use crate::property::Key;
use crate::realm::Intrinsic::{self, *};
use crate::realm::{Realm, realm_value};
use crate::store::{CONFIGURABLE, Name, PLAIN};
use renderer_heap::{Cells, List, Mem, Ref, Value};

pub const NATIVES: &[Native] = &[
    steps(Global, "Promise", 1, 4, construct).constructor(PromiseConstructor, PromisePrototype),
    steps(PromiseConstructor, "all", 1, 8, |s| combine(s, ALL)),
    steps(PromiseConstructor, "allSettled", 1, 8, |s| {
        combine(s, ALL_SETTLED)
    }),
    steps(PromiseConstructor, "any", 1, 8, |s| combine(s, ANY)),
    steps(PromiseConstructor, "race", 1, 8, |s| combine(s, RACE)),
    steps(PromiseConstructor, "reject", 1, 2, |s| settled(s, true)),
    steps(PromiseConstructor, "resolve", 1, 2, |s| settled(s, false)).is(PromiseResolve),
    steps(PromiseConstructor, "try", 1, 2, try_),
    steps(PromiseConstructor, "withResolvers", 0, 1, with_resolvers),
    now(PromiseConstructor, "@@species", 0, |call| Ok(call.this)).getter(),
    steps(PromisePrototype, "catch", 1, 1, |s| match s.stage() {
        0 => s.get_name(s.at(THIS), Name::THEN, OWN, 1),
        _ => {
            let method = need!(s.callable(s.frame[OWN]));
            let given = Args::of_slice(s.mem, &[Value::UNDEFINED, s.frame[A]]);
            tail(method, s.at(THIS), given)
        }
    }),
    steps(PromisePrototype, "finally", 1, 3, finally),
    steps(PromisePrototype, "then", 2, 2, then).is(PromiseThen),
    now(Global, "resolve", 1, |call| settle_once(call, false)).role(Role::Loose),
    now(Global, "reject", 1, |call| settle_once(call, true)).role(Role::Loose),
    // §27.2.1.5.1: the executor of a capability keeps what it is given.
    now(Global, "executor", 2, |call| {
        let row = Row::at(call.with);
        let cells = *call.mem.get(row).cells;
        for i in [1, 2] {
            if cells.get(call.mem, i) != Some(Value::UNDEFINED) {
                return Err(call.type_error(
                    "Promise executor has already been invoked with non-undefined arguments",
                ));
            }
        }
        for i in [1, 2] {
            let v = call.argument(i as usize - 1);
            cells.set(call.mem, i, v);
        }
        Ok(Value::UNDEFINED)
    })
    .role(Role::Loose),
    steps(Global, "element", 1, 1, element).role(Role::Loose),
    steps(Global, "then finally", 1, 2, |s| after_finally(s, false)).role(Role::Loose),
    steps(Global, "catch finally", 1, 2, |s| after_finally(s, true)).role(Role::Loose),
    now(Global, "value", 0, |call| Ok(call.with)).role(Role::Loose),
    now(Global, "thrower", 0, |call| Err(Stop::Throw(call.with))).role(Role::Loose),
    steps(GeneratorPrototype, "next", 1, 0, |s| {
        generator::send(s, NEXT)
    })
    .is(GeneratorNext),
    steps(GeneratorPrototype, "return", 1, 0, |s| {
        generator::send(s, RETURN)
    }),
    steps(GeneratorPrototype, "throw", 1, 0, |s| {
        generator::send(s, THROW)
    }),
    steps(AsyncGeneratorPrototype, "next", 1, 1, |s| {
        generator::request(s, NEXT)
    }),
    steps(AsyncGeneratorPrototype, "return", 1, 1, |s| {
        generator::request(s, RETURN)
    }),
    steps(AsyncGeneratorPrototype, "throw", 1, 1, |s| {
        generator::request(s, THROW)
    }),
    steps(AsyncFromSyncPrototype, "next", 1, 5, |s| from_sync(s, NEXT)),
    steps(AsyncFromSyncPrototype, "return", 1, 5, |s| {
        from_sync(s, RETURN)
    }),
    steps(AsyncFromSyncPrototype, "throw", 1, 5, |s| {
        from_sync(s, THROW)
    }),
    // §27.1.6.4.1 step 12: what a synchronous iterator gave, once its value is there.
    now(Global, "unwrap", 1, |call| {
        let (value, done) = (call.argument(0), call.with == Value::TRUE);
        Ok(call.interpreter.iterator_result(call.mem, value, done))
    })
    .role(Role::Loose),
    steps(Global, "module fulfilled", 0, 0, |s| {
        let module = s.mem.get(s.object(CALLEE)).own_cell(1);
        s.run_last(Machine::FinishModule, [module])
    })
    .role(Role::Loose),
    steps(Global, "module rejected", 1, 0, |s| {
        let module = s.mem.get(s.object(CALLEE)).own_cell(1);
        s.run_last(Machine::FailModule, [module, s.at(A)])
    })
    .role(Role::Loose),
    steps(Global, "import fulfilled", 0, 0, |s| {
        let of = s.mem.get(s.object(CALLEE)).own_cell(1);
        s.run_last(Machine::SettleImport, [of])
    })
    .role(Role::Loose),
    steps(Global, "import rejected", 1, 0, |s| {
        let of = s.mem.get(s.object(CALLEE)).own_cell(1);
        s.run_last(Machine::SettleImport, [of, s.at(A)])
    })
    .role(Role::Loose),
    // The getter of a namespace's property whose binding has no value yet.
    steps(Global, "early", 0, 0, |s| {
        let name = s.mem.get(s.object(CALLEE)).own_cell(1);
        // Chrome 159's words, whose namespaces are read through the binding layer's getters.
        let name = s.interpreter.show(s.mem, name);
        let text = format!(
            "Failed to read the '{name}' property from 'Module': Cannot access '{name}' before initialization"
        );
        let of = Intrinsic::ReferenceErrorPrototype;
        let error = s.interpreter.error(s.mem, of, &text);
        Next::Throw(error)
    })
    .role(Role::Loose),
    steps(Global, "close iterator", 1, 1, |s| match s.stage() {
        0 => {
            let with = s.mem.get(s.object(CALLEE)).own_cell(1);
            s.run(Machine::CloseIterator, [with, Value::TRUE], OWN, 1)
        }
        _ => Next::Throw(s.at(A)),
    })
    .role(Role::Loose),
];

pub const CONSTANTS: &[ConstantOf] = &[
    tag(PromisePrototype, "Promise"),
    // §27.3.3.1 and §27.5.1.1, and those of §27.4.3.1 and §27.6.1.1: each pair has the other.
    (
        GeneratorPrototype,
        "constructor",
        Constant::Object(GeneratorFunctionPrototype),
        CONFIGURABLE,
    ),
    (
        AsyncGeneratorPrototype,
        "constructor",
        Constant::Object(AsyncGeneratorFunctionPrototype),
        CONFIGURABLE,
    ),
    (
        GeneratorFunctionPrototype,
        "prototype",
        Constant::Object(GeneratorPrototype),
        CONFIGURABLE,
    ),
    (
        AsyncGeneratorFunctionPrototype,
        "prototype",
        Constant::Object(AsyncGeneratorPrototype),
        CONFIGURABLE,
    ),
    tag(GeneratorPrototype, "Generator"),
    tag(GeneratorFunctionPrototype, "GeneratorFunction"),
    tag(AsyncFunctionPrototype, "AsyncFunction"),
    tag(AsyncGeneratorPrototype, "AsyncGenerator"),
    tag(AsyncGeneratorFunctionPrototype, "AsyncGeneratorFunction"),
];

/// The cells of a promise.
const STATE: u32 = 0;
const RESULT: u32 = 1;
const REACTIONS: u32 = 2;
/// False, true, or null for one that the host was told of.
const HANDLED: u32 = 3;
/// Its states.
const PENDING: i32 = 0;
const FULFILLED: i32 = 1;
const REJECTED: i32 = 2;

/// What waits for a promise. A reaction is four values: which of these it is and what it needs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reaction {
    /// ECMAScript §27.2.1.2 PromiseReaction Records: the capability or undefined, and the two handlers.
    Then,
    /// The frame of an asynchronous function.
    Resumes,
    /// An asynchronous generator that has ended, for the value of its `return`.
    Ended,
    /// A machine of the host: its number, and what it is given in front of the value and of whether that was thrown. The realm that ran
    /// when it began to wait, which `react` puts behind them, runs it.
    Runs,
}

/// The kinds of a job, which its `Row` begins with, or with a realm for a microtask that is a machine.
const REACTS: i32 = 0;
const RESOLVES: i32 = 1;
/// It calls a function: HTML §8.1.7.2 "queue a microtask" by script.
const CALLS: i32 = 2;

pub fn is_promise(mem: &Mem, v: Value) -> bool {
    v.as_object().is_some_and(|r| mem.get(r).is(Class::Promise))
}

/// §27.2.6 [[PromiseIsHandled]]: nobody is told that the promise is rejected.
pub fn handle(mem: &mut Mem, promise: Value) {
    let r = promise.as_object().expect("a promise");
    mem.edit(r).set_own_cell(HANDLED, Value::TRUE);
}

pub fn is_pending(mem: &Mem, promise: Value) -> bool {
    let r = promise.as_object().expect("a promise");
    mem.get(r).own_cell(STATE) == Value::int(PENDING)
}

/// Whether nobody handles the promise, and what it was settled with.
pub fn is_unhandled(mem: &Mem, r: Ref<Object>) -> bool {
    mem.get(r).own_cell(HANDLED) != Value::TRUE
}

pub fn result(mem: &Mem, r: Ref<Object>) -> Value {
    mem.get(r).own_cell(RESULT)
}

/// The host said that nobody handles the promise: who does from now on is noted.
pub fn tell_rejected(mem: &mut Mem, r: Ref<Object>) {
    mem.edit(r).set_own_cell(HANDLED, Value::NULL);
}

fn job_of(mem: &mut Mem, job: &[Value]) -> Value {
    let list = List::default().extend(mem, job.iter().copied());
    Row::value(Row::of(mem, list))
}

impl Interpreter<'_> {
    /// HTML §8.1.7.2 "queue a microtask", for who has no interpreter at hand: the path's queue, and a job that runs the machine, to
    /// be pushed to it as often as it shall run. It does in the realm that runs now.
    pub fn microtask(&self, mem: &mut Mem, machine: Machine) -> (Ref<Row>, Value) {
        let job = job_of(
            mem,
            &[realm_value(self.realm), Value::int(machine.number())],
        );
        (mem.get(self.path).jobs, job)
    }

    /// The same, once, with these operands.
    pub fn queue_machine<const N: usize>(
        &self,
        mem: &mut Mem,
        machine: Machine,
        given: [Value; N],
    ) {
        let job = [realm_value(self.realm), Value::int(machine.number())];
        self.enqueue(mem, &[&job[..], &given].concat());
    }

    /// A new promise of the realm's own class, pending.
    pub fn new_promise(&self, mem: &mut Mem) -> Value {
        let above = self.intrinsic(mem, PromisePrototype);
        self.promise_under(mem, above)
    }

    fn promise_under(&self, mem: &mut Mem, above: Ref<Object>) -> Value {
        let own = [
            Value::int(PENDING),
            Value::UNDEFINED,
            Value::HOLE,
            Value::FALSE,
        ];
        Value::object(self.object_of(mem, Class::Promise, above, &own))
    }

    /// ECMAScript §9.5.5 HostEnqueuePromiseJob ( job, realm ).
    fn enqueue(&self, mem: &mut Mem, job: &[Value]) {
        let job = job_of(mem, job);
        let jobs = mem.get(self.path).jobs;
        Row::push(mem, jobs, job);
    }

    /// HTML §8.1.7.2 "queue a microtask" that calls the function.
    pub fn queue_microtask(&self, mem: &mut Mem, callback: Value) {
        self.enqueue(mem, &[Value::int(CALLS), callback]);
    }

    /// ECMAScript §27.2.1.4 FulfillPromise ( promise, value ) and §27.2.1.7 RejectPromise ( promise, reason ).
    fn conclude(&self, mem: &mut Mem, promise: Value, state: i32, value: Value) {
        let r = promise.as_object().expect("a promise");
        let reactions = mem.get(r).own_cell(REACTIONS);
        debug_assert!(
            mem.get(r).own_cell(STATE) == Value::int(PENDING),
            "a promise is settled once"
        );
        let object = mem.edit(r);
        object.set_own_cell(STATE, Value::int(state));
        object.set_own_cell(RESULT, value);
        object.set_own_cell(REACTIONS, Value::HOLE);
        if state == REJECTED && object.own_cell(HANDLED) == Value::FALSE {
            let row = mem.get(self.path).rejected;
            mem.edit(self.path).rejected = self.noted(mem, row, promise);
        }
        if reactions == Value::HOLE {
            return;
        }
        let list = *mem.get(Row::at(reactions)).cells;
        for i in 0..list.len() {
            let reaction = list.get(mem, i).expect("a reaction");
            self.enqueue(
                mem,
                &[Value::int(REACTS), reaction, Value::int(state), value],
            );
        }
    }

    /// Settles a pending promise with a value that is no object, or one that the host knows to have no `then`.
    pub fn fulfil(&self, mem: &mut Mem, promise: Value, value: Value) {
        self.conclude(mem, promise, FULFILLED, value);
    }

    pub fn reject(&self, mem: &mut Mem, promise: Value, reason: Value) {
        self.conclude(mem, promise, REJECTED, reason);
    }

    /// Web IDL §3.2.24.1 "mark as handled".
    pub fn be_quiet(&self, mem: &mut Mem, promise: Value) {
        let r = promise.as_object().expect("a promise");
        mem.edit(r).set_own_cell(HANDLED, Value::TRUE);
    }

    /// ECMAScript §27.2.5.4.1 PerformPromiseThen ( promise, onFulfilled, onRejected [ , resultCapability ] ).
    pub fn react(&self, mem: &mut Mem, promise: Value, reaction: &[Value; 4]) {
        let mut reaction = *reaction;
        if reaction[0] == Value::int(Reaction::Runs as i32) {
            reaction[3] = realm_value(self.realm);
        }
        let list = List::default().extend(mem, reaction);
        let reaction = Row::value(Row::of(mem, list));
        let r = promise.as_object().expect("a promise");
        let object = mem.get(r);
        let state = object.own_cell(STATE).as_int().expect("a promise's state");
        let (result, waiting) = (object.own_cell(RESULT), object.own_cell(REACTIONS));
        if state != PENDING {
            self.enqueue(
                mem,
                &[Value::int(REACTS), reaction, Value::int(state), result],
            );
        } else if waiting == Value::HOLE {
            let list = List::default().extend(mem, [reaction]);
            let row = Row::value(Row::of(mem, list));
            mem.edit(r).set_own_cell(REACTIONS, row);
        } else {
            Row::push(mem, Row::at(waiting), reaction);
        }
        self.handle(mem, promise);
    }

    /// Sets [[PromiseIsHandled]].
    pub fn handle(&self, mem: &mut Mem, promise: Value) {
        let r = promise.as_object().expect("a promise");
        if mem.get(r).own_cell(HANDLED) == Value::NULL {
            let row = mem.get(self.path).handled_late;
            mem.edit(self.path).handled_late = self.noted(mem, row, promise);
        }
        mem.edit(r).set_own_cell(HANDLED, Value::TRUE);
    }

    fn noted(&self, mem: &mut Mem, row: Ref<Row>, promise: Value) -> Ref<Row> {
        let row = match row.some() {
            Some(row) => row,
            None => Row::of(mem, List::default()),
        };
        for v in [realm_value(self.realm), promise] {
            Row::push(mem, row, v);
        }
        row
    }

    /// ECMAScript §27.2.1.9 HostPromiseRejectionTracker ( promise, operation ), as lists of what happened since this was asked last: the
    /// promises that were rejected without a handler, of which some may have one by now, and those whose handler came after
    /// [`tell_rejected`]. Each beside the realm that ran as it happened.
    pub fn take_rejected(&self, mem: &mut Mem) -> [Vec<(Ref<Realm>, Value)>; 2] {
        let path = mem.edit(self.path);
        let rows = [&mut path.rejected, &mut path.handled_late];
        let rows = rows.map(|row| std::mem::replace(row, Ref::NONE));
        rows.map(|row| {
            let cells = row
                .some()
                .map_or(Cells::default(), |row| *mem.get(row).cells);
            let part = |i| cells.get(mem, i).expect("a realm and a promise");
            let pairs = (0..cells.len()).step_by(2);
            let realm = |v: Value| v.as_handle::<{ object::tag::STATE }, Realm>();
            pairs
                .map(|i| (realm(part(i)).expect("the realm"), part(i + 1)))
                .collect()
        })
    }

    /// ECMAScript §27.2.1.3 CreateResolvingFunctions ( promise ): the two share whether one of them was called.
    fn resolving(&self, mem: &mut Mem, promise: Value) -> [Value; 2] {
        let list = List::default().extend(mem, [promise, Value::FALSE]);
        let with = Row::value(Row::of(mem, list));
        [
            self.loose(mem, "resolve", with),
            self.loose(mem, "reject", with),
        ]
    }
}

/// §27.2.1.3.1 Promise Reject Functions and §27.2.1.3.2 Promise Resolve Functions.
fn settle_once(call: &mut Call<'_, '_>, throws: bool) -> Result<Value, Stop> {
    let cells = *call.mem.get(Row::at(call.with)).cells;
    if cells.get(call.mem, 1) == Some(Value::TRUE) {
        return Ok(Value::UNDEFINED);
    }
    cells.set(call.mem, 1, Value::TRUE);
    let promise = cells.get(call.mem, 0).expect("the promise");
    let given = [
        promise,
        call.argument(0),
        Value::boolean(throws),
        Value::TRUE,
    ];
    Err(Stop::Run(Machine::Settle, machine::operands(given)))
}

/// Settles a promise with what it is resolved with or, where the third cell is true, rejected: §27.2.1.3.2, steps 5 to 15.
/// The result is the promise, or undefined where the fourth is true.
pub fn settle(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B, C, D, OWN};
    let (promise, value) = (s.at(A), s.at(B));
    let conclude = |s: &mut Step<'_, '_>, state: i32, value: Value| {
        s.interpreter.conclude(s.mem, promise, state, value);
        let quiet = s.at(D) == Value::TRUE;
        Next::Return(if quiet { Value::UNDEFINED } else { promise })
    };
    match s.stage() {
        0 => {
            if s.at(C) == Value::TRUE {
                return conclude(s, REJECTED, value);
            }
            if value == promise {
                let text = "Chaining cycle detected for promise #<Promise>";
                let error = s.interpreter.type_error(s.mem, text);
                return conclude(s, REJECTED, error);
            }
            if value.as_object().is_none() {
                return conclude(s, FULFILLED, value);
            }
            s.catch_at(2);
            s.get_name(value, Name::THEN, OWN, 1)
        }
        1 => {
            let then = s.at(OWN);
            if !operate::is_callable(s.mem, then) {
                return conclude(s, FULFILLED, value);
            }
            let job = [Value::int(RESOLVES), promise, value, then];
            s.interpreter.enqueue(s.mem, &job);
            let quiet = s.at(D) == Value::TRUE;
            Next::Return(if quiet { Value::UNDEFINED } else { promise })
        }
        _ => {
            let thrown = s.caught();
            conclude(s, REJECTED, thrown)
        }
    }
}

/// The machine of this number runs next, in the realm.
fn run_in(s: &mut Step<'_, '_>, realm: Value, machine: Value, given: [Value; 3]) -> Next {
    let number = machine.as_int().expect("a machine's number");
    if realm == realm_value(s.interpreter.realm) {
        return s.run_last(Machine::of(number), given);
    }
    let [a, b, c] = given;
    s.run_last(Machine::InRealm, [realm, machine, a, b, c])
}

/// Runs a job: §27.2.2.1 NewPromiseReactionJob ( reaction, argument ) and §27.2.2.2 NewPromiseResolveThenableJob (
/// promiseToResolve, thenable, then ).
pub fn job(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B, C, D, OWN};
    const NOW: usize = OWN;
    const REJECT: usize = OWN + 1;
    let resolves = s.at(A) == Value::int(RESOLVES);
    match s.stage() {
        0 if s.at(A) == Value::int(CALLS) => tail(s.at(B), Value::UNDEFINED, Args::NONE),
        0 if s.at(A).as_int().is_none() => {
            run_in(s, s.at(A), s.at(B), [2, 3, 4].map(|i| s.at(A + i)))
        }
        0 if resolves => {
            let promise = s.at(B);
            let [resolve, reject] = s.interpreter.resolving(s.mem, promise);
            s.set(REJECT, reject);
            s.catch_at(1);
            s.call(s.at(D), s.at(C), &[resolve, reject], NOW, 9)
        }
        1 if resolves => {
            let thrown = s.caught();
            s.call(s.at(REJECT), Value::UNDEFINED, &[thrown], NOW, 9)
        }
        0 => {
            let cells = *s.mem.get(s.row(B)).cells;
            let part = |i| cells.get(s.mem, i).unwrap_or(Value::HOLE);
            let (kind, first) = (part(0), part(1));
            let rejected = s.at(C) == Value::int(REJECTED);
            let value = s.at(D);
            if kind == Value::int(Reaction::Resumes as i32) {
                let how = if rejected { THROW } else { NEXT };
                return Next::Resume {
                    frame: first,
                    value,
                    how,
                };
            }
            if kind == Value::int(Reaction::Ended as i32) {
                let r = first.as_object().expect("a generator");
                s.mem
                    .edit(r)
                    .set_own_cell(generator::STATE, Value::int(generator::ENDED));
                let how = Value::int(if rejected { THROW } else { NEXT });
                return s.run_last(Machine::Drain, [first, value, Value::TRUE, how]);
            }
            if kind == Value::int(Reaction::Runs as i32) {
                let given = [part(2), value, Value::boolean(rejected)];
                return run_in(s, part(3), first, given);
            }
            let handler = part(if rejected { 3 } else { 2 });
            s.set(REJECT, Value::boolean(rejected));
            if handler == Value::HOLE {
                return s.give(NOW, value, 3);
            }
            s.catch_at(2);
            s.set(REJECT, Value::FALSE);
            s.call(handler, Value::UNDEFINED, &[value], NOW, 3)
        }
        2 => {
            let thrown = s.caught();
            s.set(REJECT, Value::TRUE);
            s.give(NOW, thrown, 3)
        }
        3 => {
            s.catch_no_more();
            let capability = s.mem.get(s.row(B)).cells.get(s.mem, 1);
            match capability.expect("a reaction's capability") {
                Value::UNDEFINED => Next::Return(Value::UNDEFINED),
                capability => {
                    let given = [capability, s.at(NOW), s.at(REJECT)];
                    s.run_last(Machine::SettleCapability, given)
                }
            }
        }
        _ => Next::Return(Value::UNDEFINED),
    }
}

/// Resolves or rejects the promise of a capability: a `Row` of the promise and the two functions, holes where the promise is
/// the realm's own and nobody has them.
pub fn settle_capability(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B, C, D};
    if s.stage() == 1 {
        return Next::Return(Value::UNDEFINED);
    }
    let cells = *s.mem.get(s.row(A)).cells;
    let part = |i| cells.get(s.mem, i).expect("a capability has three parts");
    let rejects = s.at(C) == Value::TRUE;
    let function = part(if rejects { 2 } else { 1 });
    if function == Value::HOLE {
        let given = [part(0), s.at(B), s.at(C), Value::TRUE];
        return s.run_last(Machine::Settle, given);
    }
    s.call(function, Value::UNDEFINED, &[s.frame[B]], D, 1)
}

/// ECMAScript §27.2.1.5 NewPromiseCapability ( C ).
pub fn capability(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B, C};
    let constructor = s.at(A);
    match s.stage() {
        0 => {
            if constructor == Value::object(s.interpreter.intrinsic(s.mem, PromiseConstructor)) {
                let promise = s.interpreter.new_promise(s.mem);
                let list = List::default().extend(s.mem, [promise, Value::HOLE, Value::HOLE]);
                return Next::Return(Row::value(Row::of(s.mem, list)));
            }
            if !is_constructor(s.interpreter, s.mem, constructor) {
                let v = s.show(constructor);
                return s.type_error(&format!("{v} is not a constructor"));
            }
            let undefined = Value::UNDEFINED;
            let list = List::default().extend(s.mem, [undefined, undefined, undefined]);
            let row = Row::value(Row::of(s.mem, list));
            s.set(B, row);
            let executor = s.interpreter.loose(s.mem, "executor", row);
            s.construct(constructor, &[executor], C, 1)
        }
        _ => {
            let (cells, promise) = (*s.mem.get(s.row(B)).cells, s.at(C));
            for i in [1, 2] {
                let v = cells.get(s.mem, i).expect("three parts");
                if !operate::is_callable(s.mem, v) {
                    return s.type_error("Promise resolve or reject function is not callable");
                }
            }
            cells.set(s.mem, 0, promise);
            Next::Return(s.at(B))
        }
    }
}

/// The promise of a capability.
fn promise_of(s: &Step<'_, '_>, cell: usize) -> Value {
    let cells = *s.mem.get(s.row(cell)).cells;
    cells.get(s.mem, 0).expect("a capability has a promise")
}

/// The functions of a capability, made where nobody asked for them before.
fn functions_of(s: &mut Step<'_, '_>, cell: usize) -> [Value; 2] {
    let cells = *s.mem.get(s.row(cell)).cells;
    let part = |mem: &Mem, i| cells.get(mem, i).expect("a capability has three parts");
    if part(s.mem, 1) == Value::HOLE {
        let promise = part(s.mem, 0);
        let made = s.interpreter.resolving(s.mem, promise);
        cells.set(s.mem, 1, made[0]);
        cells.set(s.mem, 2, made[1]);
    }
    [part(s.mem, 1), part(s.mem, 2)]
}

/// §27.2.3.1 Promise ( executor ).
fn construct(s: &mut Step<'_, '_>) -> Next {
    const PROMISE: usize = OWN;
    const NOW: usize = OWN + 1;
    const REJECT: usize = OWN + 2;
    match s.stage() {
        0 => {
            if s.at(NEW_TARGET) == Value::UNDEFINED {
                return s.type_error("Promise constructor cannot be invoked without 'new'");
            }
            if !operate::is_callable(s.mem, s.frame[A]) {
                let v = s.show(s.at(A));
                return s.type_error(&format!("Promise resolver {v} is not a function"));
            }
            s.get_name(s.at(NEW_TARGET), Name::PROTOTYPE, NOW, 1)
        }
        1 => {
            let above = s.class_above(NOW);
            let promise = s.interpreter.promise_under(s.mem, above);
            s.set(PROMISE, promise);
            let [resolve, reject] = s.interpreter.resolving(s.mem, promise);
            s.set(REJECT, reject);
            s.catch_at(2);
            s.call(s.at(A), Value::UNDEFINED, &[resolve, reject], NOW, 3)
        }
        2 => {
            let thrown = s.caught();
            s.call(s.at(REJECT), Value::UNDEFINED, &[thrown], NOW, 3)
        }
        _ => Next::Return(s.at(PROMISE)),
    }
}

/// §27.2.4.6 Promise.reject ( r ) and §27.2.4.7 Promise.resolve ( x ).
fn settled(s: &mut Step<'_, '_>, rejects: bool) -> Next {
    const CAPABILITY: usize = OWN;
    const NOW: usize = OWN + 1;
    let (constructor, value) = (s.at(THIS), s.at(A));
    match s.stage() {
        0 => {
            if constructor.as_object().is_none() {
                return s.type_error("PromiseResolve called on non-object");
            }
            if !rejects && is_promise(s.mem, value) {
                return s.get_name(value, Name::CONSTRUCTOR, NOW, 1);
            }
            s.to(2)
        }
        1 if s.at(NOW) == constructor => Next::Return(value),
        1 => s.to(2),
        2 => s.run(Machine::Capability, [constructor], CAPABILITY, 3),
        3 => {
            let given = [s.at(CAPABILITY), value, Value::boolean(rejects)];
            s.run(Machine::SettleCapability, given, NOW, 4)
        }
        _ => Next::Return(promise_of(s, CAPABILITY)),
    }
}

/// Promise.try ( callback, ...args ).
fn try_(s: &mut Step<'_, '_>) -> Next {
    const CAPABILITY: usize = OWN;
    const NOW: usize = OWN + 1;
    match s.stage() {
        0 => {
            if s.at(THIS).as_object().is_none() {
                return s.type_error("Promise.try called on non-object");
            }
            s.run(Machine::Capability, [s.at(THIS)], CAPABILITY, 1)
        }
        1 => {
            s.catch_at(3);
            let given = s.arguments_from(1);
            s.call_with(s.at(A), Value::UNDEFINED, given, NOW, 2)
        }
        stage @ (2 | 3) => {
            if stage == 3 {
                let thrown = s.caught();
                s.set(NOW, thrown);
            }
            s.catch_no_more();
            let given = [s.at(CAPABILITY), s.at(NOW), Value::boolean(stage == 3)];
            s.run(Machine::SettleCapability, given, NOW, 4)
        }
        _ => Next::Return(promise_of(s, CAPABILITY)),
    }
}

/// §27.2.4.9 Promise.withResolvers ( ).
fn with_resolvers(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        return s.run(Machine::Capability, [s.at(THIS)], OWN, 1);
    }
    let [resolve, reject] = functions_of(s, OWN);
    let promise = promise_of(s, OWN);
    let above = s.mem.get(s.interpreter.realm).object_prototype;
    let r = s.interpreter.new_object(s.mem, above);
    for (name, v) in [
        (Name::PROMISE, promise),
        (Name::RESOLVE, resolve),
        (Name::REJECT, reject),
    ] {
        s.interpreter
            .define_own(s.mem, r, Key::Name(name), v, PLAIN);
    }
    Next::Return(Value::object(r))
}

/// §27.2.5.4 Promise.prototype.then ( onFulfilled, onRejected ).
fn then(s: &mut Step<'_, '_>) -> Next {
    const NOW: usize = OWN;
    match s.stage() {
        0 => {
            if !is_promise(s.mem, s.frame[THIS]) {
                let v = s.show(s.at(THIS));
                return s.type_error(&format!(
                    "Method Promise.prototype.then called on incompatible receiver {v}"
                ));
            }
            let default = Value::object(s.interpreter.intrinsic(s.mem, PromiseConstructor));
            s.run(Machine::Species, [s.at(THIS), default], NOW, 1)
        }
        1 => s.run(Machine::Capability, [s.at(NOW)], NOW, 2),
        _ => {
            let handler = |s: &Step<'_, '_>, v| {
                if operate::is_callable(s.mem, v) {
                    v
                } else {
                    Value::HOLE
                }
            };
            let (fulfilled, rejected) = (handler(s, s.at(A)), handler(s, s.at(B)));
            let reaction = [
                Value::int(Reaction::Then as i32),
                s.at(NOW),
                fulfilled,
                rejected,
            ];
            let promise = s.at(THIS);
            s.interpreter.react(s.mem, promise, &reaction);
            Next::Return(promise_of(s, NOW))
        }
    }
}

/// §27.2.5.3 Promise.prototype.finally ( onFinally ).
fn finally(s: &mut Step<'_, '_>) -> Next {
    const CONSTRUCTOR: usize = OWN;
    const NOW: usize = OWN + 1;
    let this = s.at(THIS);
    match s.stage() {
        0 => {
            if this.as_object().is_none() {
                return s.type_error("Promise.prototype.finally called on a non-object");
            }
            let default = Value::object(s.interpreter.intrinsic(s.mem, PromiseConstructor));
            s.run(Machine::Species, [this, default], CONSTRUCTOR, 1)
        }
        1 => s.get_name(this, Name::THEN, NOW, 2),
        _ => {
            let method = need!(s.callable(s.frame[NOW]));
            let callback = s.at(A);
            let mut given = [callback; 2];
            if operate::is_callable(s.mem, callback) {
                let constructor = s.at(CONSTRUCTOR);
                let list = List::default().extend(s.mem, [callback, constructor]);
                let with = Row::value(Row::of(s.mem, list));
                given = ["then finally", "catch finally"]
                    .map(|name| s.interpreter.loose(s.mem, name, with));
            }
            tail(method, this, Args::of_slice(s.mem, &given))
        }
    }
}

/// §27.2.5.3.1 Then Finally Functions and §27.2.5.3.2 Catch Finally Functions.
fn after_finally(s: &mut Step<'_, '_>, throws: bool) -> Next {
    const NOW: usize = OWN;
    const METHOD: usize = OWN + 1;
    let with = s.mem.get(s.object(CALLEE)).own_cell(1);
    let cells = *s.mem.get(Row::at(with)).cells;
    let part = |i| {
        cells
            .get(s.mem, i)
            .expect("the function and the constructor")
    };
    match s.stage() {
        0 => s.call(part(0), Value::UNDEFINED, &[], NOW, 1),
        1 => {
            let resolve = Value::object(s.interpreter.intrinsic(s.mem, PromiseResolve));
            s.call(resolve, part(1), &[s.frame[NOW]], NOW, 2)
        }
        2 => s.get_name(s.at(NOW), Name::THEN, METHOD, 3),
        _ => {
            let method = need!(s.callable(s.frame[METHOD]));
            let name = if throws { "thrower" } else { "value" };
            let next = s.interpreter.loose(s.mem, name, s.frame[A]);
            let given = Args::of_slice(s.mem, &[next]);
            tail(method, s.at(NOW), given)
        }
    }
}

/// The combinators: §27.2.4.1 Promise.all ( iterable ), §27.2.4.2 allSettled, §27.2.4.3 any and §27.2.4.5 race.
const ALL: i32 = 0;
const ALL_SETTLED: i32 = 1;
const ANY: i32 = 2;
const RACE: i32 = 3;

/// The cells of what the elements' functions of one call share: the values, how many are still awaited, and the capability.
const VALUES: u32 = 0;
const LEFT: u32 = 1;
const SHARED: u32 = 2;

fn combine(s: &mut Step<'_, '_>, how: i32) -> Next {
    const CAPABILITY: usize = OWN;
    const RESOLVE: usize = OWN + 1;
    const ITERATOR: usize = OWN + 2;
    const NEXT: usize = OWN + 3;
    const NOW: usize = OWN + 4;
    const COMMON: usize = OWN + 5;
    const INDEX: usize = OWN + 6;
    const THEN: usize = OWN + 7;
    let constructor = s.at(THIS);
    match s.stage() {
        0 => s.run(Machine::Capability, [constructor], CAPABILITY, 1),
        1 => {
            functions_of(s, CAPABILITY);
            s.catch_at(20);
            s.get_name(constructor, Name::RESOLVE, RESOLVE, 2)
        }
        2 => {
            let resolve = s.at(RESOLVE);
            if !operate::is_callable(s.mem, resolve) {
                return s.type_error("Promise resolve or reject function is not callable");
            }
            let values = s.array(List::default());
            let list = List::default().extend(s.mem, [values, Value::int(1), s.frame[CAPABILITY]]);
            let common = Row::value(Row::of(s.mem, list));
            s.set(COMMON, common);
            s.set(INDEX, Value::int(0));
            s.run(Machine::GetIterator, [s.at(A), Value::FALSE], ITERATOR, 3)
        }
        3 => s.get_name(s.at(ITERATOR), Name::NEXT, NEXT, 4),
        4 => {
            s.catch_at(20);
            s.run(Machine::StepIterator, [s.at(ITERATOR), s.at(NEXT)], NOW, 5)
        }
        5 => {
            if s.at(NOW) == Value::HOLE {
                if how == RACE {
                    return Next::Return(promise_of(s, CAPABILITY));
                }
                return s.run(Machine::CountDown, [s.at(COMMON), Value::int(how)], NOW, 9);
            }
            // What is thrown from here on closes the iterator.
            s.catch_at(21);
            if how != RACE {
                let values = part_of(s, COMMON, VALUES).as_object().expect("the values");
                s.interpreter.push(s.mem, values, Value::UNDEFINED);
            }
            s.call(s.at(RESOLVE), constructor, &[s.at(NOW)], NOW, 6)
        }
        6 => s.get_name(s.at(NOW), Name::THEN, THEN, 7),
        7 => {
            let method = need!(s.callable(s.frame[THEN]));
            let [resolve, reject] = functions_of(s, CAPABILITY);
            let index = s.at(INDEX);
            let given = if how == RACE {
                [resolve, reject]
            } else {
                let left = part_of(s, COMMON, LEFT).as_int().expect("a count");
                let common = *s.mem.get(s.row(COMMON)).cells;
                common.set(s.mem, LEFT, Value::int(left + 1));
                // Those of one element share whether one was called.
                let called = List::default().extend(s.mem, [Value::FALSE]);
                let called = Row::value(Row::of(s.mem, called));
                let element = |s: &mut Step<'_, '_>, kind: i32| {
                    let with = [s.at(COMMON), index, called, Value::int(kind)];
                    let list = List::default().extend(s.mem, with);
                    let with = Row::value(Row::of(s.mem, list));
                    s.interpreter.loose(s.mem, "element", with)
                };
                match how {
                    ALL => [element(s, PLAIN_VALUE), reject],
                    ANY => [resolve, element(s, ERROR)],
                    _ => [element(s, STATUS_VALUE), element(s, STATUS_REASON)],
                }
            };
            let next = s.number(INDEX) + 1.0;
            s.set_number(INDEX, next);
            s.call(method, s.at(NOW), &given, NOW, 4)
        }
        9 => Next::Return(promise_of(s, CAPABILITY)),
        // §27.2.1.1.1 IfAbruptRejectPromise ( value, capability ).
        20 => {
            let thrown = s.caught();
            s.give(NOW, thrown, 22)
        }
        21 => {
            let thrown = s.caught();
            s.set(NOW, thrown);
            s.run(
                Machine::CloseIterator,
                [s.at(ITERATOR), Value::TRUE],
                THEN,
                22,
            )
        }
        _ => {
            let given = [s.at(CAPABILITY), s.at(NOW), Value::TRUE];
            s.run(Machine::SettleCapability, given, NOW, 9)
        }
    }
}

fn part_of(s: &Step<'_, '_>, cell: usize, i: u32) -> Value {
    let cells = *s.mem.get(s.row(cell)).cells;
    cells.get(s.mem, i).expect("what the elements share")
}

/// What the function of an element puts among the values.
const PLAIN_VALUE: i32 = 0;
const STATUS_VALUE: i32 = 1;
const STATUS_REASON: i32 = 2;
const ERROR: i32 = 3;

/// §27.2.4.1.3 Promise.all Resolve Element Functions and those of the other combinators.
fn element(s: &mut Step<'_, '_>) -> Next {
    const NOW: usize = OWN;
    if s.stage() == 1 {
        return Next::Return(s.at(NOW));
    }
    let with = s.mem.get(s.object(CALLEE)).own_cell(1);
    let cells = *s.mem.get(Row::at(with)).cells;
    let part = |i| cells.get(s.mem, i).expect("four parts");
    let (common, index, called, kind) = (part(0), part(1), part(2), part(3));
    let called = *s.mem.get(Row::at(called)).cells;
    if called.get(s.mem, 0) == Some(Value::TRUE) {
        return Next::Return(Value::UNDEFINED);
    }
    called.set(s.mem, 0, Value::TRUE);
    let kind = kind.as_int().expect("what it puts");
    let mut v = s.at(A);
    if matches!(kind, STATUS_VALUE | STATUS_REASON) {
        let fulfilled = kind == STATUS_VALUE;
        let above = s.mem.get(s.interpreter.realm).object_prototype;
        let r = s.interpreter.new_object(s.mem, above);
        let status = if fulfilled { "fulfilled" } else { "rejected" };
        let status = Value::name(s.interpreter.store.name(status).0);
        let name = if fulfilled { Name::VALUE } else { Name::REASON };
        for (name, v) in [(Name::STATUS, status), (name, v)] {
            s.interpreter
                .define_own(s.mem, r, Key::Name(name), v, PLAIN);
        }
        v = Value::object(r);
    }
    s.set(NOW, common);
    let values = part_of(s, NOW, VALUES).as_object().expect("the values");
    let key = s.interpreter.key(s.mem, index);
    s.interpreter.define_own(s.mem, values, key, v, PLAIN);
    let how = if kind == ERROR { ANY } else { ALL };
    s.run(Machine::CountDown, [common, Value::int(how)], NOW, 1)
}

/// One element less is awaited: once none is, the capability gets the values, or an AggregateError of them.
pub fn count_down(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B};
    let left = part_of(s, A, LEFT).as_int().expect("a count") - 1;
    let common = *s.mem.get(s.row(A)).cells;
    common.set(s.mem, LEFT, Value::int(left));
    if left > 0 {
        return Next::Return(Value::UNDEFINED);
    }
    let (mut value, capability) = (part_of(s, A, VALUES), part_of(s, A, SHARED));
    let any = s.at(B) == Value::int(ANY);
    if any {
        let of = Intrinsic::AggregateErrorPrototype;
        let error = s.interpreter.error(s.mem, of, "All promises were rejected");
        let r = error.as_object().expect("an error");
        let key = Key::Name(Name::ERRORS);
        s.interpreter
            .define_own(s.mem, r, key, value, crate::store::HIDDEN);
        value = error;
    }
    s.run_last(
        Machine::SettleCapability,
        [capability, value, Value::boolean(any)],
    )
}

/// §27.1.6.2.1 %AsyncFromSyncIteratorPrototype%.next ( [ value ] ), return and throw, with §27.1.6.4
/// AsyncFromSyncIteratorContinuation ( result, promiseCapability, syncIteratorRecord, closeIterator ).
fn from_sync(s: &mut Step<'_, '_>, how: i32) -> Next {
    const PROMISE: usize = OWN;
    const RESULT: usize = OWN + 1;
    const DONE: usize = OWN + 2;
    const NOW: usize = OWN + 3;
    let of = s.object(THIS);
    let (iterator, next) = (s.mem.get(of).own_cell(0), s.mem.get(of).own_cell(1));
    let given = [s.at(A)];
    let given = &given[..s.count().min(1)];
    match s.stage() {
        0 => {
            let promise = s.interpreter.new_promise(s.mem);
            s.set(PROMISE, promise);
            s.catch_at(20);
            match how {
                NEXT => s.call(next, iterator, given, RESULT, 3),
                THROW => s.get_name(iterator, Name::THROW, NOW, 1),
                _ => s.get_name(iterator, Name::RETURN, NOW, 1),
            }
        }
        1 => match need!(s.method(NOW)) {
            Some(method) => s.call(method, iterator, given, RESULT, 3),
            None if how == RETURN => {
                let done = s.interpreter.iterator_result(s.mem, s.frame[A], true);
                s.run(Machine::Settle, [s.at(PROMISE), done, Value::FALSE], NOW, 9)
            }
            None => s.run(Machine::CloseIterator, [iterator, Value::FALSE], NOW, 2),
        },
        2 => s.type_error("The iterator does not provide a 'throw' method"),
        3 => {
            if s.at(RESULT).as_object().is_none() {
                let v = s.show(s.at(RESULT));
                return s.type_error(&format!("Iterator result {v} is not an object"));
            }
            s.get_name(s.at(RESULT), Name::DONE, DONE, 4)
        }
        4 => {
            let done = need!(s.truth(s.frame[DONE]));
            s.set(DONE, Value::boolean(done));
            s.get_name(s.at(RESULT), Name::VALUE, RESULT, 5)
        }
        // The value as a promise, whose constructor may throw: the iterator is closed then.
        5 => {
            if s.at(DONE) == Value::FALSE && how != RETURN {
                s.catch_at(21);
            }
            let resolve = Value::object(s.interpreter.intrinsic(s.mem, PromiseResolve));
            let constructor = Value::object(s.interpreter.intrinsic(s.mem, PromiseConstructor));
            s.call(resolve, constructor, &[s.at(RESULT)], NOW, 6)
        }
        6 => {
            s.catch_no_more();
            let done = s.at(DONE);
            let unwrap = s.interpreter.loose(s.mem, "unwrap", done);
            let closes = done == Value::FALSE && how != RETURN;
            let close = if closes {
                s.interpreter.loose(s.mem, "close iterator", iterator)
            } else {
                Value::HOLE
            };
            let list = List::default().extend(s.mem, [s.frame[PROMISE], Value::HOLE, Value::HOLE]);
            let capability = Row::value(Row::of(s.mem, list));
            let reaction = [Value::int(Reaction::Then as i32), capability, unwrap, close];
            let value = s.at(NOW);
            s.interpreter.react(s.mem, value, &reaction);
            Next::Return(s.at(PROMISE))
        }
        20 => {
            let thrown = s.caught();
            s.run(
                Machine::Settle,
                [s.at(PROMISE), thrown, Value::TRUE],
                NOW,
                9,
            )
        }
        21 => {
            let thrown = s.caught();
            s.set(RESULT, thrown);
            s.run(Machine::CloseIterator, [iterator, Value::TRUE], NOW, 22)
        }
        22 => {
            let given = [s.at(PROMISE), s.at(RESULT), Value::TRUE];
            s.run(Machine::Settle, given, NOW, 9)
        }
        _ => Next::Return(s.at(PROMISE)),
    }
}
