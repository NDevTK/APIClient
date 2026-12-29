//! What a script does to the service workers of its storage key. Who runs the page does it (`Use::Serves`), and what it finds is answered from what the
//! realm was told.
//!
//! Residual. Not covered: the worker of a path that is no visit, whose registration is in its own world and comes to an active worker whose script never
//! runs. The next diff builds: that worker as one of the path's agents, as a SharedWorker is. Absence shows as: an endpoint that only a service worker
//! asks for, which no record has.

use super::client;
use super::does::{Change, Client, Does, Done, Registration, State, VIA_CACHE, Worker};
use super::routes;
use super::{Container, Known, container_of, is, matching, object_of, registered, registered_at};
use super::{changed, comes_ready, state_of};
use crate::exception;
use crate::member::web;
use crate::request::{self, How, Request, Use};
use crate::security_policy;
use crate::tasks;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Machine, Next, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::store::Store;
use renderer_js::text;

/// Each with the cells that it is given.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i32)]
pub enum Act {
    /// getRegistration(), with an address, and getRegistrations().
    Finds = 0,
    All,
    /// With the address of the script, the scope, whether it is a module, and the place in `VIA_CACHE`.
    Registers,
    /// Each of these with a `Registered`, and enable() and setHeaderValue() with what is set.
    Updates,
    Unregisters,
    Preloads,
    SetsPreload,
    SkipsWaiting,
    Claims,
    /// Clients.get(), with the name, and matchAll(), with the place in `KINDS` or -1 and whether it is of all.
    Names,
    Matches,
    /// WindowClient.navigate(), with the name and the address.
    Navigates,
    /// InstallEvent.addRoutes(), with what `routes::read` reads.
    Routes,
}

const ACTS: [Act; 13] = [
    Act::Finds,
    Act::All,
    Act::Registers,
    Act::Updates,
    Act::Unregisters,
    Act::Preloads,
    Act::SetsPreload,
    Act::SkipsWaiting,
    Act::Claims,
    Act::Names,
    Act::Matches,
    Act::Navigates,
    Act::Routes,
];

/// The cells of an act: which it is, its promise, and from the last on what it is given.
const ACT: u32 = 0;
const PROMISE: u32 = 1;
const GIVEN: u32 = 2;

fn cell(mem: &Mem, row: Value, i: u32) -> Value {
    let cells = &mem.get(Row::at(row)).cells;
    cells.get(mem, i).expect("each part of an act")
}

fn act_of(mem: &Mem, row: Value) -> Act {
    let act = cell(mem, row, ACT).as_int().expect("which act it is");
    ACTS[act as usize]
}

pub fn settles(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    promise: Value,
    with: Value,
    fails: bool,
) {
    let given = [promise, with, Value::boolean(fails)];
    tasks::queue(interpreter, mem, Machine::Settle, given);
}

/// Does this in the realm that runs. The promise of what comes of it.
pub fn does(interpreter: &mut Interpreter<'_>, mem: &mut Mem, act: Act, given: &[Value]) -> Value {
    let promise = interpreter.new_promise(mem);
    let cells = List::default().extend(mem, [Value::int(act as i32), promise]);
    let cells = cells.extend(mem, given.iter().copied());
    let row = Row::value(Row::of(mem, cells));
    let r = container_of(interpreter, mem);
    let finds = matches!(act, Act::Finds | Act::All | Act::Registers);
    if finds && mem.get(r).known < Known::Is as u16 {
        let waits = std::mem::take(&mut mem.edit(r).waits).push(mem, row);
        mem.edit(r).waits = waits;
        knows(interpreter, mem, r);
    } else {
        begins(interpreter, mem, r, row);
    }
    promise
}

/// Asks which registrations there are, where the realm was not told.
pub fn knows(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Container>) {
    if mem.get(r).known == Known::Nothing as u16 {
        let of = mem.edit(r);
        (of.known, of.news) = (Known::Asks as u16, 0);
        asks(interpreter, mem, Value::HOLE);
    }
}

fn asks(interpreter: &mut Interpreter<'_>, mem: &mut Mem, row: Value) {
    let address = Value::name(interpreter.store.name("about:serviceworkers").0);
    let how = How {
        mode: How::SAME_ORIGIN,
        ..How::FETCH
    };
    let r = Request::new(interpreter, mem, address, how);
    let new = mem.edit(r);
    new.set_purpose(Use::Serves);
    new.module = row;
    request::send(interpreter, mem, r, false);
}

/// Whether a policy of the document has no worker of this address.
pub fn is_forbidden(interpreter: &mut Interpreter<'_>, mem: &mut Mem, address: &str) -> bool {
    let address = text::of_str(mem, address);
    let how = How {
        mode: How::SAME_ORIGIN,
        ..How::FETCH
    };
    let r = Request::new(interpreter, mem, address, how);
    mem.edit(r).set_purpose(Use::Worker);
    security_policy::blocks(interpreter, mem, r)
}

fn begins(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Container>, row: Value) {
    let promise = cell(mem, row, PROMISE);
    let found = match act_of(mem, row) {
        Act::Finds => {
            let address = text::whole(interpreter.store, mem, cell(mem, row, GIVEN));
            let found = matching(interpreter, mem, r, &address.to_string());
            found.map_or(Value::UNDEFINED, |of| object_of(interpreter, mem, of))
        }
        Act::All => {
            let all = mem.get(r).all.iter(mem).map(registered_at);
            let all = Vec::from_iter(all.filter(|of| mem.get(*of).is_gone == 0));
            let all = all.into_iter().map(|of| object_of(interpreter, mem, of));
            let all = Vec::from_iter(all);
            let all = List::default().extend(mem, all);
            // Chrome 159 freezes none.
            interpreter.array(mem, all)
        }
        _ if mem.get(r).known == Known::Apart as u16 => {
            return came(interpreter, mem, row, &Done::Apart);
        }
        _ => return asks(interpreter, mem, row),
    };
    settles(interpreter, mem, promise, found, false);
}

/// What this request asks for.
pub fn of_request(store: &Store, mem: &Mem, r: Ref<Request>) -> Option<Does> {
    let of = mem.get(r);
    if of.purpose() != Use::Serves {
        return None;
    }
    let row = of.module;
    if row == Value::HOLE {
        return Some(Does::Finds);
    }
    let given = |i| cell(mem, row, GIVEN + i);
    let text = |i| text::whole(store, mem, given(i)).to_string();
    let number = || mem.get(registered_at(given(0))).number;
    Some(match act_of(mem, row) {
        Act::Registers => Does::Registers {
            address: text(0),
            scope: text(1),
            is_module: given(2) == Value::TRUE,
            via_cache: given(3).as_int().expect("a place") as u8,
        },
        Act::Updates => Does::Updates(number()),
        Act::Unregisters => Does::Unregisters(number()),
        Act::Preloads => Does::Preloads(number(), given(1) == Value::TRUE),
        Act::SetsPreload => Does::SetsPreload(number(), text(1)),
        Act::SkipsWaiting => Does::SkipsWaiting,
        Act::Claims => Does::Claims,
        Act::Names => Does::Names(text(0)),
        Act::Navigates => Does::Navigates(text(0), text(1)),
        Act::Routes => Does::Routes(routes::read(store, mem, given(0))),
        Act::Matches => {
            let kind = given(0).as_int().expect("a place or none");
            Does::Matches(u8::try_from(kind).ok(), given(1) == Value::TRUE)
        }
        act => unreachable!("{act:?} is answered here"),
    })
}

/// This came of the request `r` of the realm that runs: a task behind what it was told before.
pub fn did(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, done: &Done) {
    let row = mem.get(r).module;
    let done = row_of_done(mem, done);
    let machine = web(interpreter.store).service_did;
    tasks::queue(interpreter, mem, machine, [row, done]);
}

/// That task, with the act in `A`, or a hole for the question which there are.
pub fn is_done(s: &mut Step<'_, '_>) -> Next {
    let row = s.at(A);
    let done = done_of_row(s.interpreter, s.mem, s.at(B));
    if let Done::Has(_, answer) = done {
        super::has_answer(s.interpreter, s.mem, answer);
    }
    if row != Value::HOLE {
        let settled = outcome(s.interpreter, s.mem, row, &done);
        return settles_now(s, settled);
    }
    let r = container_of(s.interpreter, s.mem);
    let known = match done {
        Done::Found(_) if s.mem.get(r).news != 0 => {
            // It may be of before a change that it was told.
            s.mem.edit(r).known = Known::Nothing as u16;
            knows(s.interpreter, s.mem, r);
            return Next::Return(Value::UNDEFINED);
        }
        Done::Found(all) => {
            for of in &all {
                is(s.mem, r, of);
            }
            Known::Is
        }
        _ => Known::Apart,
    };
    s.mem.edit(r).known = known as u16;
    for row in Vec::from_iter(std::mem::take(&mut s.mem.edit(r).waits).iter(s.mem)) {
        begins(s.interpreter, s.mem, r, row);
    }
    let ready = comes_ready(s.interpreter, s.mem, r);
    settles_now(s, ready)
}

/// What a promise is settled with: `Machine::Settle` has it.
pub type Settled = [Value; 3];

/// What the acts come to that waited for the realm to know the registration of this number.
pub fn pays(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Container>,
    number: u32,
) -> Vec<Settled> {
    let owed = Vec::from_iter(mem.get(r).owed.iter(mem));
    let pairs = owed.as_chunks::<2>().0.iter();
    let (due, rest): (Vec<&[Value; 2]>, Vec<&[Value; 2]>) =
        pairs.partition(|[_, of]| *of == self::number(number));
    let rest = List::default().extend(mem, rest.into_iter().flatten().copied());
    mem.edit(r).owed = rest;
    let done = Done::Has(number, 0);
    let all = due
        .into_iter()
        .filter_map(|[row, _]| outcome(interpreter, mem, *row, &done));
    all.collect()
}

/// Settles these before any other task runs, but for all behind the first.
pub fn settles_now(s: &mut Step<'_, '_>, all: impl IntoIterator<Item = Settled>) -> Next {
    let mut all = all.into_iter();
    let first = all.next();
    for given in all {
        tasks::queue(s.interpreter, s.mem, Machine::Settle, given);
    }
    match first {
        Some(given) => s.run_last(Machine::Settle, given),
        None => Next::Return(Value::UNDEFINED),
    }
}

/// This came of an act.
fn came(interpreter: &mut Interpreter<'_>, mem: &mut Mem, row: Value, done: &Done) {
    if let Some(given) = outcome(interpreter, mem, row, done) {
        tasks::queue(interpreter, mem, Machine::Settle, given);
    }
}

/// What that has its promise settled with, or none where that comes later.
fn outcome(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    row: Value,
    done: &Done,
) -> Option<Settled> {
    let (promise, act) = (cell(mem, row, PROMISE), act_of(mem, row));
    let r = container_of(interpreter, mem);
    if let Done::Has(number, _) = done
        && registered(mem, r, *number).is_none()
    {
        let owed = [row, self::number(*number)];
        let owed = std::mem::take(&mut mem.edit(r).owed).extend(mem, owed);
        mem.edit(r).owed = owed;
        return None;
    }
    let (with, fails) = match done {
        Done::Fails(error, why) => {
            let error = match error.name() {
                None => interpreter.type_error(mem, why),
                Some(name) => Value::object(exception::object(interpreter, mem, name, why)),
            };
            (error, true)
        }
        Done::Has(number, _) => {
            let of = registered(mem, r, *number);
            let of = of.expect("it was looked for");
            (object_of(interpreter, mem, of), false)
        }
        Done::Are(all) => (clients(interpreter, mem, act, all), false),
        Done::Did(is) if act == Act::Unregisters => (Value::boolean(*is), false),
        Done::Did(_) => (Value::UNDEFINED, false),
        Done::Found(_) | Done::Apart if act == Act::Registers => {
            registers(interpreter, mem, r, row);
            return None;
        }
        Done::Found(_) | Done::Apart => (apart(interpreter, mem, row), false),
    };
    Some([promise, with, Value::boolean(fails)])
}

/// register() in the path's own world, where a worker comes to be active at once.
fn registers(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Container>, row: Value) {
    let promise = cell(mem, row, PROMISE);
    let text = |mem: &Mem, i| {
        let given = cell(mem, row, GIVEN + i);
        text::whole(interpreter.store, mem, given).to_string()
    };
    let (address, scope) = (text(mem, 0), text(mem, 1));
    let via_cache = cell(mem, row, GIVEN + 3).as_int().expect("a place") as u8;
    let known = matching(interpreter, mem, r, &scope);
    let known = known.filter(|of| {
        let own = mem.get(*of).scope;
        text::whole(interpreter.store, mem, own).to_string() == scope
    });
    if let Some(known) = known {
        let object = object_of(interpreter, mem, known);
        return settles(interpreter, mem, promise, object, false);
    }
    // No number of who runs the page is so great.
    let number = (1 << 31) | (mem.get(r).all.len() * 2);
    let of = |place: usize, state| {
        let worker = Worker {
            number: number + 1,
            address: address.clone(),
            state,
        };
        let mut workers = [None, None, None];
        workers[place] = Some(worker);
        Registration {
            number,
            scope: scope.clone(),
            via_cache,
            workers,
            preloads: false,
            preload: "true".to_owned(),
        }
    };
    let new = is(mem, r, &of(0, State::Installing));
    let object = object_of(interpreter, mem, new);
    settles(interpreter, mem, promise, object, false);
    let all = [
        Change::Is(of(0, State::Installing)),
        Change::Finds(number),
        Change::Is(of(1, State::Installed)),
        Change::State(number + 1, State::Installed),
        Change::Is(of(2, State::Activating)),
        Change::State(number + 1, State::Activating),
        Change::State(number + 1, State::Activated),
    ];
    for change in &all {
        changed(interpreter, mem, change);
    }
}

/// Does it in the path's own world.
fn apart(interpreter: &mut Interpreter<'_>, mem: &mut Mem, row: Value) -> Value {
    let act = act_of(mem, row);
    let of = |mem: &Mem| registered_at(cell(mem, row, GIVEN));
    match act {
        Act::Unregisters => {
            let of = mem.edit(of(mem));
            let was = std::mem::replace(&mut of.is_gone, 1);
            Value::boolean(was == 0)
        }
        Act::Updates => {
            let of = of(mem);
            object_of(interpreter, mem, of)
        }
        Act::Preloads => {
            let is_enabled = cell(mem, row, GIVEN + 1) == Value::TRUE;
            mem.edit(of(mem)).preloads = is_enabled.into();
            Value::UNDEFINED
        }
        Act::SetsPreload => {
            let given = cell(mem, row, GIVEN + 1);
            mem.edit(of(mem)).preload = given;
            Value::UNDEFINED
        }
        Act::Matches | Act::Navigates => clients(interpreter, mem, act, &[]),
        _ => Value::UNDEFINED,
    }
}

/// What get(), matchAll() and navigate() give for these.
fn clients(interpreter: &mut Interpreter<'_>, mem: &mut Mem, act: Act, all: &[Client]) -> Value {
    let all = all.iter();
    let all = Vec::from_iter(all.map(|of| client::of(interpreter, mem, of)));
    let none = match act {
        Act::Names => Some(Value::UNDEFINED),
        Act::Navigates => Some(Value::NULL),
        _ => None,
    };
    if let Some(none) = none {
        return all.first().copied().unwrap_or(none);
    }
    let all = List::default().extend(mem, all);
    interpreter.array(mem, all)
}

fn row(mem: &mut Mem, cells: impl IntoIterator<Item = Value>) -> Value {
    let cells = Vec::from_iter(cells);
    let cells = List::default().extend(mem, cells);
    Row::value(Row::of(mem, cells))
}

fn number(v: u32) -> Value {
    Value::number(v.into())
}

/// The `Row` that `is_served_by` reads.
pub fn row_of(mem: &mut Mem, of: &Registration) -> Value {
    let workers = of.workers.each_ref().map(|worker| match worker {
        None => Value::HOLE,
        Some(worker) => {
            let address = text::of_str(mem, &worker.address);
            let cells = [
                number(worker.number),
                address,
                Value::int(worker.state as i32),
            ];
            row(mem, cells)
        }
    });
    let [scope, preload] = [&of.scope, &of.preload].map(|of| text::of_str(mem, of));
    let cells = [
        number(of.number),
        scope,
        Value::int(of.via_cache.into()),
        Value::boolean(of.preloads),
        preload,
    ];
    row(mem, cells.into_iter().chain(workers))
}

/// Reads what those make.
struct Reads<'a> {
    store: &'a Store,
    mem: &'a Mem,
}

impl Reads<'_> {
    fn number(&self, row: Value, i: u32) -> u32 {
        let v = cell(self.mem, row, i).as_number();
        v.expect("a number") as u32
    }

    fn text(&self, row: Value, i: u32) -> String {
        text::whole(self.store, self.mem, cell(self.mem, row, i)).to_string()
    }

    fn state(&self, row: Value, i: u32) -> State {
        state_of(self.number(row, i) as i32)
    }

    fn registration(&self, row: Value) -> Registration {
        let via_cache = self.number(row, 2) as u8;
        debug_assert!(
            usize::from(via_cache) < VIA_CACHE.len(),
            "a place among them"
        );
        Registration {
            number: self.number(row, 0),
            scope: self.text(row, 1),
            via_cache,
            preloads: cell(self.mem, row, 3) == Value::TRUE,
            preload: self.text(row, 4),
            workers: [5, 6, 7].map(|i| match cell(self.mem, row, i) {
                Value::HOLE => None,
                of => Some(Worker {
                    number: self.number(of, 0),
                    address: self.text(of, 1),
                    state: self.state(of, 2),
                }),
            }),
        }
    }
}

/// The document whose realm runs begins as one that this registration serves.
pub fn is_served_by(interpreter: &Interpreter<'_>, mem: &mut Mem, row: Value) {
    let reads = Reads {
        store: interpreter.store,
        mem,
    };
    let of = reads.registration(row);
    super::is_served(interpreter, mem, &of);
}

pub fn row_of_change(mem: &mut Mem, change: &Change) -> Value {
    let (kind, of, state) = match change {
        Change::Is(of) => (0, row_of(mem, of), Value::HOLE),
        Change::Finds(of) => (1, number(*of), Value::HOLE),
        Change::State(of, state) => (2, number(*of), Value::int(*state as i32)),
        Change::Goes(of) => (3, number(*of), Value::HOLE),
        Change::Serves(of) => (4, number(*of), Value::HOLE),
        Change::Answered(answer) => (6, number(*answer), Value::HOLE),
        Change::Claims(of, to) => (5, row_of(mem, of), number(*to)),
    };
    row(mem, [Value::int(kind), of, state])
}

pub fn change_of_row(interpreter: &Interpreter<'_>, mem: &Mem, row: Value) -> Change {
    let reads = Reads {
        store: interpreter.store,
        mem,
    };
    let number = || reads.number(row, 1);
    match reads.number(row, 0) {
        0 => Change::Is(reads.registration(cell(mem, row, 1))),
        1 => Change::Finds(number()),
        2 => Change::State(number(), reads.state(row, 2)),
        3 => Change::Goes(number()),
        4 => Change::Serves(number()),
        5 => Change::Claims(reads.registration(cell(mem, row, 1)), reads.number(row, 2)),
        6 => Change::Answered(number()),
        kind => unreachable!("no change is {kind}"),
    }
}

fn row_of_done(mem: &mut Mem, done: &Done) -> Value {
    let cells = match done {
        Done::Found(all) => {
            let all = Vec::from_iter(all.iter().map(|of| row_of(mem, of)));
            std::iter::once(Value::int(0)).chain(all).collect()
        }
        Done::Has(of, answer) => vec![Value::int(1), number(*of), number(*answer)],
        Done::Did(is) => vec![Value::int(2), Value::boolean(*is)],
        Done::Fails(error, why) => {
            let why = text::of_str(mem, why);
            vec![Value::int(3), Value::int(*error as i32), why]
        }
        Done::Apart => vec![Value::int(4)],
        Done::Are(all) => {
            let all = Vec::from_iter(all.iter().map(|of| client::row_of(mem, of)));
            std::iter::once(Value::int(5)).chain(all).collect()
        }
    };
    row(mem, cells)
}

fn done_of_row(interpreter: &Interpreter<'_>, mem: &Mem, row: Value) -> Done {
    use super::does::Error;
    let reads = Reads {
        store: interpreter.store,
        mem,
    };
    match reads.number(row, 0) {
        0 => {
            let all = mem.get(Row::at(row)).cells.iter(mem).skip(1);
            Done::Found(all.map(|of| reads.registration(of)).collect())
        }
        1 => Done::Has(reads.number(row, 1), reads.number(row, 2)),
        2 => Done::Did(cell(mem, row, 1) == Value::TRUE),
        3 => {
            let all = [
                Error::Type,
                Error::Security,
                Error::Abort,
                Error::InvalidState,
                Error::NotFound,
            ];
            Done::Fails(all[reads.number(row, 1) as usize], reads.text(row, 2))
        }
        4 => Done::Apart,
        5 => {
            let all = mem.get(Row::at(row)).cells.iter(mem).skip(1);
            let all = all.map(|of| client::of_row(interpreter.store, mem, of));
            Done::Are(all.collect())
        }
        kind => unreachable!("nothing comes to {kind}"),
    }
}
