//! Service Workers §4 Execution Context: the global object of a service worker, and its life: its script runs, and what it is told is an ExtendableEvent
//! there, which lasts until all that it was given to wait for is settled. FetchEvent is in `fetch_event`.
//!
//! Residual. Not covered: that every listener of `fetch` is an empty function, of which who runs the page would ask the worker nothing (§2.1 "all fetch
//! listeners are empty flag"). The next diff builds: the question of a function's code. Absence shows as: a worker that starts for a page whose
//! `fetch` listener does nothing.

use super::client;
use super::does::{Client, Event, Handles, Runs, Says};
use super::fetch_event;
use super::{acts, container_of, object_of, registered, value, worker_object};
use crate::channel;
use crate::event;
use crate::exception;
use crate::frames;
use crate::given::Given;
use crate::member::{Built, does, web};
use crate::platform;
use crate::request::{self, Request};
use crate::target::{self, OUTSIDE};
use crate::tasks;
use crate::visit::{self, Happened};
use crate::window;
use crate::worker::{self, Given4, Worker};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::{Home, global};
use renderer_js::builtins::Call;
use renderer_js::builtins::promise::Reaction;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Machine, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, tag};
use renderer_js::realm::Intrinsic;
use renderer_js::store::Name;

record! {
    /// What a service worker has beside any other.
    pub struct Service = 179 {
        /// 1 once its script ran.
        ran: u16,
        /// Its number, and that of its registration.
        pub number: u32,
        pub registration: u32,
        /// 1 where the script ended by an exception.
        threw: u32,
        /// §2.1 "window interaction allowed", for one act: a click on a notification gave it.
        interacts: u32,
        gap: u32,
        /// What it is told before that.
        held: List<Value>,
        /// The `Extended` of the events that did not end.
        pub events: List<Value>,
    }
}

record! {
    /// §4.4 "extend lifetime promises", of an event that who runs the page waits for.
    pub struct Extended = 180 {
        /// `flag`s.
        pub flags: u16,
        /// That of the event by who runs the page.
        pub number: u32,
        /// "Pending promises count".
        pending: u32,
        /// How many bytes of the answer are on their way: see `fetch_event`.
        pub ahead: u32,
        /// The request that a FetchEvent is of, or none.
        pub request: Ref<Request>,
        /// `FetchEvent.handled`, or a hole.
        pub handled: Value,
        /// The reader of the answer's body, while that waits for those to be taken: see `streams::body`.
        pub waits: Value,
        /// The same as long as it reads, whatever it waits for.
        pub reads: Value,
    }
}

pub mod flag {
    /// Its listeners run.
    pub const DISPATCHES: u16 = 1;
    /// §4.6 "wait to respond flag" was set.
    pub const RESPONDS: u16 = 1 << 1;
    /// A promise was rejected.
    pub const REJECTED: u16 = 1 << 2;
    /// Nobody waits any more for what it is answered with.
    pub const DROPPED: u16 = 1 << 3;
    /// Its request is sent beside it, and nobody asked for the reply yet.
    pub const RACES: u16 = 1 << 4;
}

pub const GLOBAL: &[Built] = &[
    does("registration", |call| {
        let container = container_of(call.interpreter, call.mem);
        let of = call.mem.get(own(call)).registration;
        let of = registered(call.mem, container, of).expect("the worker began with it");
        Ok(object_of(call.interpreter, call.mem, of))
    }),
    does("serviceWorker", |call| {
        let container = container_of(call.interpreter, call.mem);
        let of = call.mem.get(own(call)).number;
        let of = super::stood(call.mem, container, of).expect("the worker began with it");
        Ok(worker_object(call.interpreter, call.mem, of))
    }),
    does("clients", |call| {
        platform::same(call, "clients", Home::Clients)
    }),
    does("skipWaiting", |call| {
        let (interpreter, mem) = (&mut *call.interpreter, &mut *call.mem);
        Ok(acts::does(interpreter, mem, acts::Act::SkipsWaiting, &[]))
    }),
];

/// That of the worker whose realm runs.
fn own(call: &Call<'_, '_>) -> Ref<Service> {
    here(call.interpreter, call.mem).expect("its global object is that of a service worker")
}

/// The service worker whose realm runs, if it is one's.
pub fn here(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Ref<Service>> {
    let r = worker::of_realm(mem, interpreter.realm)?;
    mem.get(r).service.some()
}

/// The document that opens is there for this worker alone.
pub fn stands(interpreter: &mut Interpreter<'_>, mem: &mut Mem, of: &Runs) {
    let store = interpreter.store;
    let address = Value::name(store.name(&of.worker.address).0);
    let given = Given4 {
        written: address,
        address,
        name: Value::name(Name::EMPTY.0),
        is_module: of.is_module,
        credentials: request::How::SAME_ORIGIN,
    };
    let r = worker::begins(interpreter, mem, global::SERVICE_WORKER, &given);
    let (service, new) = mem.make::<Service>(0);
    (new.number, new.registration) = (of.worker.number, of.registration.number);
    mem.edit(r).service = service;
    let realm = mem.get(r).realm;
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        let container = container_of(interpreter, mem);
        super::is(mem, container, &of.registration);
        // It is none of that as long as its script did not run.
        super::stands(mem, container, &of.worker);
    });
    let request = mem.get(r).request();
    request::send(interpreter, mem, request, false);
}

/// The worker that the page is there for.
pub fn the_one(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Ref<Worker>> {
    let mut all = worker::all(interpreter, mem).into_iter();
    all.find(|r| !mem.get(*r).service.is_none() && !mem.get(*r).is_closing())
}

/// Who runs the page tells the worker that it is there for of this.
pub fn hears(interpreter: &mut Interpreter<'_>, mem: &mut Mem, of: &Event) {
    let Some(r) = the_one(interpreter, mem) else {
        return;
    };
    let (realm, service) = (mem.get(r).realm, mem.get(r).service);
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        let (kind, home, number) = match of {
            Event::Installs(number) => ("install", Home::InstallEvent, *number),
            Event::Activates(number) => ("activate", Home::ExtendableEvent, *number),
            Event::Fetches { .. } => {
                let (event, extended) = fetch_event::comes(interpreter, mem, of);
                return begins(interpreter, mem, service, (event, extended));
            }
            Event::Takes(number, bytes) => {
                return fetch_event::is_taken(interpreter, mem, service, *number, *bytes);
            }
            Event::Drops(number) => {
                return fetch_event::is_dropped(interpreter, mem, service, *number);
            }
        };
        let event = event::create(interpreter, mem, home, kind, 0, &[]);
        let extended = extends(mem, event, home, number);
        begins(interpreter, mem, service, (event, extended));
    });
}

/// Who posted a message to the worker.
pub enum Source<'a> {
    Client(&'a Client),
    Worker(&'a super::does::Worker),
}

/// §3.1.5 postMessage(), step 9: the ExtendableMessageEvent of this number comes to the worker that the page is there for.
pub fn has_message(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (number, source): (u32, Source<'_>),
    (value, ports): (&[u8], &[u32]),
) {
    let Some(r) = the_one(interpreter, mem) else {
        return;
    };
    let (realm, service) = (mem.get(r).realm, mem.get(r).service);
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        let source = match source {
            Source::Client(of) => client::of(interpreter, mem, of),
            Source::Worker(of) => super::of_worker(interpreter, mem, of),
        };
        let (data, ports) = channel::read(interpreter, mem, value, ports);
        let (data, kind) = channel::data_of(data);
        let given = [
            ("data", data),
            ("origin", window::origin(interpreter, mem)),
            ("ports", ports),
            ("source", source),
        ];
        let home = Home::ExtendableMessageEvent;
        let event = event::create(interpreter, mem, home, kind, 0, &given);
        let extended = extends(mem, event, home, number);
        begins(interpreter, mem, service, (event, extended));
    });
}

/// The event has its listeners in a task, behind the script of the worker.
fn begins(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    service: Ref<Service>,
    (event, extended): (Ref<Object>, Ref<Extended>),
) {
    is_open(mem, service, extended);
    let machine = web(interpreter.store).service_event;
    let held = tasks::hold(interpreter, mem, machine, [Value::object(event)]);
    if mem.get(service).ran != 0 {
        return tasks::release(interpreter, mem, held);
    }
    let all = std::mem::take(&mut mem.edit(service).held).push(mem, held);
    mem.edit(service).held = all;
}

/// The worker has this event until it is over.
pub fn is_open(mem: &mut Mem, service: Ref<Service>, extended: Ref<Extended>) {
    let events = std::mem::take(&mut mem.edit(service).events).push(mem, value(extended));
    mem.edit(service).events = events;
}

/// That event is one that who runs the page waits for.
pub fn extends(mem: &mut Mem, event: Ref<Object>, home: Home, number: u32) -> Ref<Extended> {
    let (r, new) = mem.make::<Extended>(0);
    (new.number, new.request) = (number, Ref::NONE);
    (new.handled, new.waits, new.reads) = (Value::HOLE, Value::HOLE, Value::HOLE);
    event::put_behind(mem, event, home, value(r));
    r
}

pub fn extended_at(v: Value) -> Ref<Extended> {
    let r = v.as_handle::<{ tag::STATE }, Extended>();
    r.expect("what an event waits for")
}

/// That of an event, or none for one that a script made.
pub fn extended(mem: &Mem, event: Ref<Object>) -> Option<Ref<Extended>> {
    let home = platform::home(mem, event).expect("an event");
    event::behind_if(mem, event, home).map(extended_at)
}

/// That of the event of this number, where it did not end.
pub fn event_of(mem: &Mem, service: Ref<Service>, number: u32) -> Option<Ref<Extended>> {
    let mut all = mem.get(service).events.iter(mem).map(extended_at);
    all.find(|r| mem.get(*r).number == number)
}

/// The worker may open a window, or give one the focus.
pub fn is_clicked(mem: &mut Mem, service: Ref<Service>) {
    mem.edit(service).interacts = 1;
}

/// Whether it may, which this act of it takes.
pub fn interacts(interpreter: &Interpreter<'_>, mem: &mut Mem) -> bool {
    here(interpreter, mem).is_some_and(|service| {
        let of = mem.edit(service);
        std::mem::take(&mut of.interacts) != 0
    })
}

/// The script of the worker whose realm runs was run: what it hears from now on. `worker::runs` calls it as the script ends.
pub fn is_run(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    if here(interpreter, mem).is_some() {
        // A module that throws says so behind this.
        tasks::queue(interpreter, mem, web(interpreter.store).service_ran, []);
    }
}

/// The script ended by an exception.
pub fn is_thrown(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    if let Some(service) = here(interpreter, mem) {
        mem.edit(service).threw = 1;
    }
}

/// That task.
pub fn ran(s: &mut Step<'_, '_>) -> Next {
    let service = here(s.interpreter, s.mem).expect("it is a service worker's");
    let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
    let mut has = |name: &str| {
        let name = s.interpreter.store.name(name);
        target::has(s.interpreter, s.mem, global, name)
    };
    let handles = Handles {
        install: has("install"),
        activate: has("activate"),
        fetch: has("fetch"),
        message: has("message"),
    };
    let is_good = s.mem.get(service).threw == 0;
    says(s.interpreter, s.mem, Says::Runs(is_good, handles));
    let of = s.mem.edit(service);
    of.ran = 1;
    for held in Vec::from_iter(std::mem::take(&mut of.held).iter(s.mem)) {
        tasks::release(s.interpreter, s.mem, held);
    }
    Next::Return(Value::UNDEFINED)
}

/// The script did not come, or is none.
pub fn fails(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Worker>) {
    let realm = mem.get(r).realm;
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        says(interpreter, mem, Says::Fails);
    });
}

/// Tells who runs the page, of the worker whose realm runs.
pub fn says(interpreter: &mut Interpreter<'_>, mem: &mut Mem, what: Says) {
    let r = worker::of_realm(mem, interpreter.realm).expect("a worker says it");
    let owner = worker::owner(mem, r);
    frames::within(interpreter, mem, owner, |interpreter, mem| {
        visit::happened(interpreter, mem, || Happened::Service(what));
    });
}

/// The task that has the event in `A` heard: §4.4 "dispatch an extendable event", and of a FetchEvent the steps of "handle fetch" behind it.
pub fn dispatches(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    let extended = extended(s.mem, s.object(A)).expect("one that is waited for");
    if s.stage() == 0 {
        // One whose server was first is heard all the same.
        if s.mem.get(extended).flags & (flag::DROPPED | flag::RACES) == flag::DROPPED {
            return ends(s, extended);
        }
        s.mem.edit(extended).flags |= flag::DISPATCHES;
        let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
        let given = [s.at(A), Value::object(global), Value::int(OUTSIDE)];
        return s.run(web(s.interpreter.store).dispatch, given, GOT, 1);
    }
    s.mem.edit(extended).flags &= !flag::DISPATCHES;
    let of = s.mem.get(extended);
    if !of.request.is_none() && of.flags & flag::RESPONDS == 0 {
        let is_prevented = s.at(GOT) == Value::FALSE;
        fetch_event::passes(s.interpreter, s.mem, extended, is_prevented);
    }
    ends(s, extended)
}

/// Says that the event is over once nothing is waited for, and gives back nothing.
fn ends(s: &mut Step<'_, '_>, r: Ref<Extended>) -> Next {
    is_over(s.interpreter, s.mem, r);
    Next::Return(Value::UNDEFINED)
}

fn is_over(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Extended>) {
    let of = mem.get(r);
    if of.pending != 0 || of.flags & flag::DISPATCHES != 0 {
        return;
    }
    let (number, is_good) = (of.number, of.flags & flag::REJECTED == 0);
    let service = here(interpreter, mem).expect("an event of a service worker");
    let rest = mem.get(service).events.iter(mem);
    let rest = Vec::from_iter(rest.filter(|v| *v != value(r)));
    let rest = List::default().extend(mem, rest);
    mem.edit(service).events = rest;
    says(interpreter, mem, Says::Ends(number, is_good));
}

/// "Is active".
pub fn is_active(mem: &Mem, r: Ref<Extended>) -> bool {
    let of = mem.get(r);
    of.pending != 0 || of.flags & flag::DISPATCHES != 0
}

/// The event lasts until `is_done`.
pub fn waits(mem: &mut Mem, r: Ref<Extended>) {
    mem.edit(r).pending += 1;
}

pub fn is_done(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Extended>) {
    mem.edit(r).pending -= 1;
    is_over(interpreter, mem, r);
}

/// Once the promise is settled this machine runs, with the `Extended` in `A`, what it came to in `B`, and in `C` whether it was rejected.
pub fn upon(s: &mut Step<'_, '_>, promise: Value, machine: Machine, r: Ref<Extended>) {
    let kind = Value::int(Reaction::Runs as i32);
    let reaction = [kind, Value::int(machine.number()), value(r), Value::HOLE];
    s.interpreter.react(s.mem, promise, &reaction);
}

/// §4.4.1 waitUntil().
fn waits_until(s: &mut Step<'_, '_>) -> Next {
    let Some(r) = extended(s.mem, s.this_node()) else {
        let why = "Can not call waitUntil on a script constructed ExtendableEvent.";
        return exception::next(s, "InvalidStateError", why);
    };
    if !is_active(s.mem, r) {
        let why = "The event handler is already finished and no extend lifetime promises are outstanding.";
        return exception::next(s, "InvalidStateError", why);
    }
    waits(s.mem, r);
    let promise = s.given(0);
    upon(s, promise, web(s.interpreter.store).service_waited, r);
    Next::Return(Value::UNDEFINED)
}

pub const EXTENDABLE: &[Built] = &[crate::member::steps("waitUntil", 0, waits_until)];

/// What such a promise came to: "upon fulfillment or rejection of f, queue a microtask".
pub fn waited(s: &mut Step<'_, '_>) -> Next {
    const NEXT: usize = OWN;
    const GOT: usize = OWN + 1;
    let r = extended_at(s.at(A));
    if s.stage() == 0 {
        if s.at(C) == Value::TRUE {
            s.mem.edit(r).flags |= flag::REJECTED;
        }
        let next = s.interpreter.new_promise(s.mem);
        s.set(NEXT, next);
        let given = [next, Value::UNDEFINED, Value::FALSE];
        return s.run(Machine::Settle, given, GOT, 1);
    }
    let next = s.at(NEXT);
    upon(s, next, web(s.interpreter.store).service_done, r);
    Next::Return(Value::UNDEFINED)
}

pub fn done(s: &mut Step<'_, '_>) -> Next {
    let r = extended_at(s.at(A));
    is_done(s.interpreter, s.mem, r);
    Next::Return(Value::UNDEFINED)
}

/// What `respondWith()` was given came to `B`.
pub fn answers(s: &mut Step<'_, '_>) -> Next {
    let (r, given) = (extended_at(s.at(A)), s.at(B));
    let is_rejected = s.at(C) == Value::TRUE;
    fetch_event::answers(s, r, given, is_rejected)
}
