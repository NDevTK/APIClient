//! Service Workers §3 Client Context: `navigator.serviceWorker`, and the registrations and the workers as a document has them. Who runs the page has them for
//! all documents of the storage key: a realm asks once which there are, as it first needs that, and is told what becomes of them (`changed`), each
//! as a task. So what an object says is what the events before it said. What a script does to them is `acts`, and what a worker itself has `scope`.
//!
//! Residual. Not covered: the managers of a registration for pushes, syncs, notifications, payments and background fetches. The next diff builds: the
//! PushManager. Absence shows as: a page that finds no `pushManager` at its registration, and offers no word of news.

pub mod acts;
pub mod client;
pub mod does;
pub mod fetch_event;
pub mod made;
pub mod routes;
pub mod scope;

pub use does::{Change, Does, Done, Event, Registration, Runs, Says};

use crate::address;
use crate::browser;
use crate::channel;
use crate::event;
use crate::exception;
use crate::frames;
use crate::given::Given;
use crate::handler;
use crate::load_timing;
use crate::member::{self, Built, does, steps, web};
use crate::notification;
use crate::others;
use crate::platform;
use crate::root;
use crate::target;
use crate::tasks;
use crate::window;
use acts::Act;
use does::{STATES, State, VIA_CACHE, Worker};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Next, OWN, Step};
use renderer_js::object::{ObjectValue, tag};
use renderer_js::realm::Realm;
use renderer_js::text;

record! {
    /// What a realm knows of the service workers of its storage key.
    pub struct Container = 181 {
        /// A `Known`.
        known: u16,
        /// 1 where it was told of a change before it knew which there are.
        news: u16,
        /// `flag`s.
        flags: u16,
        pub realm: Ref<Realm>,
        /// The registration that serves its document, or none, and the worker that is `controller`.
        serves: Ref<Registered>,
        controller: Ref<Stood>,
        /// The promise `ready`, or a hole.
        ready: Value,
        /// Each a `Registered`, in the order they were made, and the `Stood` of all of them that are not redundant.
        all: List<Value>,
        workers: List<Value>,
        /// The `Row`s of the acts that wait until it is known which there are.
        waits: List<Value>,
        /// Those that came to a registration of which the realm was not told, and the number of that by turns.
        owed: List<Value>,
        /// The `Row`s of the changes that it was told of and did not come to yet.
        held: List<Value>,
        /// §3.4 "client message queue", until that is enabled: the source, the data and the ports of each by turns.
        messages: List<Value>,
    }
}

mod flag {
    /// What `ready` has is settled, or is about to be.
    pub const READY: u16 = 1;
    /// The queue is enabled.
    pub const HEARS: u16 = 1 << 1;
}

#[repr(u16)]
enum Known {
    Nothing = 0,
    /// It is asked.
    Asks,
    Is,
    /// Nobody has any for the path: all are in its own world.
    Apart,
}

record! {
    /// §2.3 "service worker registration".
    pub struct Registered = 177 {
        /// The place in `VIA_CACHE`.
        via_cache: u16,
        pub number: u32,
        /// 1 for one that is found no more, and for one with navigation preload.
        is_gone: u32,
        preloads: u32,
        scope: Value,
        preload: Value,
        /// Its installing, its waiting and its active worker, or none.
        workers: [Ref<Stood>; 3],
        /// The object, once a script had it, or a hole.
        object: Value,
        /// Its push subscription, a row of `push`, null for none, or a hole where the path did not ask.
        pub push: Value,
        /// Its "list of notifications", each a row of `notification`.
        pub notifications: List<Value>,
    }
}

record! {
    /// §2.1 "service worker", as an object of it shows it.
    pub struct Stood = 178 {
        /// The place in `STATES`.
        state: u16,
        number: u32,
        address: Value,
        object: Value,
    }
}

const ACTIVE: usize = 2;

fn value<T: renderer_heap::Record>(r: Ref<T>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

fn container_at(v: Value) -> Ref<Container> {
    let r = v.as_handle::<{ tag::STATE }, Container>();
    r.expect("what a realm knows")
}

pub fn registered_at(v: Value) -> Ref<Registered> {
    let r = v.as_handle::<{ tag::STATE }, Registered>();
    r.expect("a registration")
}

/// Whether the registration has an active worker.
pub fn has_active(mem: &Mem, r: Ref<Registered>) -> bool {
    !mem.get(r).workers[ACTIVE].is_none()
}

/// The registrations with a push subscription that the realm knows.
pub fn subscribed(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Vec<Ref<Registered>> {
    let r = container_of(interpreter, mem);
    let all = mem.get(r).all.iter(mem).map(registered_at);
    let has = |v| v != Value::HOLE && v != Value::NULL;
    all.filter(|of| has(mem.get(*of).push)).collect()
}

fn stood_at(v: Value) -> Ref<Stood> {
    let r = v.as_handle::<{ tag::STATE }, Stood>();
    r.expect("a worker")
}

/// What the document of this window knows of service workers, once it asked or was served by one.
fn known_of(mem: &Mem, window: Ref<window::Window>) -> Option<Ref<Container>> {
    let root = mem.get(window).root.some()?;
    let containers = &mem.get(mem.get(root).partition).containers;
    let mut all = containers.iter(mem).map(container_at);
    all.find(|r| window::of_realm(mem, mem.get(*r).realm) == window)
}

/// That of the realm that runs. The document of an `srcdoc` is served by who serves the one that it is of, and one at `about:blank` by nobody: Chrome 159.
fn container_of(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Container> {
    let own = window::window(interpreter, mem);
    if let Some(known) = known_of(mem, own) {
        return known;
    }
    let (r, new) = mem.make::<Container>(0);
    (new.realm, new.ready) = (interpreter.realm, Value::HOLE);
    (new.serves, new.controller) = (Ref::NONE, Ref::NONE);
    let of = root::partition(interpreter, mem);
    let all = std::mem::take(&mut mem.edit(of).containers).push(mem, value(r));
    mem.edit(of).containers = all;
    let next = |of: &Ref<window::Window>| {
        let address = text::whole(
            interpreter.store,
            mem,
            window::held_by(mem, *of, "location.href"),
        );
        let is_srcdoc = address.to_string().starts_with("about:srcdoc");
        window::creator_of(mem, *of).filter(|_| is_srcdoc)
    };
    let mut above = std::iter::successors(next(&own), next);
    // One between them that no script asked of its workers has no record, and is served by the same.
    let serves = above.find_map(|above| known_of(mem, above));
    let serves = serves.map(|above| mem.get(above).serves);
    if let Some(serves) = serves.and_then(Ref::some) {
        let told = told(interpreter, mem, serves);
        serves_by(interpreter, mem, r, &told);
    }
    r
}

/// A registration as who runs the page would tell it.
fn told(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Registered>) -> Registration {
    let text = |v| text::whole(interpreter.store, mem, v).to_string();
    let of = mem.get(r);
    let worker = |r: Ref<Stood>| {
        let of = mem.get(r.some()?);
        Some(Worker {
            number: of.number,
            address: text(of.address),
            state: state_of(of.state.into()),
        })
    };
    Registration {
        number: of.number,
        scope: text(of.scope),
        via_cache: of.via_cache as u8,
        workers: of.workers.map(worker),
        preloads: of.preloads != 0,
        preload: text(of.preload),
    }
}

fn state_of(number: i32) -> State {
    let all = [
        State::Installing,
        State::Installed,
        State::Activating,
        State::Activated,
        State::Redundant,
        State::Parsed,
    ];
    all[number as usize]
}

/// The document whose realm runs begins as one that this registration serves.
pub fn is_served(interpreter: &Interpreter<'_>, mem: &mut Mem, by: &Registration) {
    let r = container_of(interpreter, mem);
    serves_by(interpreter, mem, r, by);
}

fn serves_by(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Container>, by: &Registration) {
    let of = is(mem, r, by);
    let _ = interpreter;
    let active = mem.get(of).workers[ACTIVE];
    let new = mem.edit(r);
    (new.serves, new.controller) = (of, active);
}

fn registered(mem: &Mem, r: Ref<Container>, number: u32) -> Option<Ref<Registered>> {
    let mut all = mem.get(r).all.iter(mem).map(registered_at);
    all.find(|of| mem.get(*of).number == number)
}

fn stood(mem: &Mem, r: Ref<Container>, number: u32) -> Option<Ref<Stood>> {
    let mut all = mem.get(r).workers.iter(mem).map(stood_at);
    all.find(|of| mem.get(*of).number == number)
}

/// The registration is so from now on. A worker that the realm knows keeps its state until it is told of another.
fn is(mem: &mut Mem, r: Ref<Container>, of: &Registration) -> Ref<Registered> {
    let known = registered(mem, r, of.number);
    let known = known.unwrap_or_else(|| {
        let (new, made) = mem.make::<Registered>(0);
        (made.number, made.object, made.push) = (of.number, Value::HOLE, Value::HOLE);
        let all = std::mem::take(&mut mem.edit(r).all).push(mem, value(new));
        mem.edit(r).all = all;
        new
    });
    let workers = of.workers.each_ref().map(|worker| {
        let Some(worker) = worker else {
            return Ref::NONE;
        };
        stands(mem, r, worker)
    });
    let [scope, preload] = [&of.scope, &of.preload].map(|of| text::of_str(mem, of));
    let new = mem.edit(known);
    (new.via_cache, new.workers) = (of.via_cache.into(), workers);
    (new.scope, new.preload) = (scope, preload);
    (new.preloads, new.is_gone) = (of.preloads.into(), 0);
    known
}

/// What the realm has of this worker. One that it knows keeps its state until the realm is told of another.
fn stands(mem: &mut Mem, r: Ref<Container>, worker: &Worker) -> Ref<Stood> {
    if let Some(known) = stood(mem, r, worker.number) {
        return known;
    }
    let address = text::of_str(mem, &worker.address);
    let (new, made) = mem.make::<Stood>(0);
    (made.number, made.state) = (worker.number, worker.state as u16);
    (made.address, made.object) = (address, Value::HOLE);
    let all = std::mem::take(&mut mem.edit(r).workers).push(mem, value(new));
    mem.edit(r).workers = all;
    new
}

/// Appendix A "Match Service Worker Registration": the one of the longest scope that the address begins with.
fn matching(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    r: Ref<Container>,
    address: &str,
) -> Option<Ref<Registered>> {
    let text = |v| text::whole(interpreter.store, mem, v).to_string();
    let address = address.split('#').next().expect("a first part");
    let all = mem.get(r).all.iter(mem).map(registered_at);
    let all = all.filter(|of| {
        let of = mem.get(*of);
        of.is_gone == 0 && address.starts_with(&text(of.scope))
    });
    all.max_by_key(|of| text::len(interpreter.store, mem, mem.get(*of).scope))
}

/// The address of the document whose realm runs, or of the one that it is of.
fn own_address(interpreter: &Interpreter<'_>, mem: &Mem) -> String {
    let own = window::principal(mem, window::window(interpreter, mem));
    let address = window::held_by(mem, own, "location.href");
    text::whole(interpreter.store, mem, address).to_string()
}

/// This became of a registration of the storage key of the document whose realm runs: each realm that knows of any is told so by a task.
pub fn changed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, change: &Change) {
    if let Change::Claims(_, to) = change {
        let to = others::find(interpreter, mem, *to);
        if let Some(realm) = to.and_then(|to| frames::realm_here(mem, to)) {
            frames::within(interpreter, mem, realm, |interpreter, mem| {
                let r = container_of(interpreter, mem);
                hears_of(interpreter, mem, r, change);
            });
        }
        return;
    }
    let of = root::partition(interpreter, mem);
    for r in Vec::from_iter(mem.get(of).containers.iter(mem).map(container_at)) {
        if mem.get(r).known < Known::Is as u16 {
            mem.edit(r).news = 1;
        }
        frames::within(interpreter, mem, mem.get(r).realm, |interpreter, mem| {
            hears_of(interpreter, mem, r, change);
        });
    }
}

fn hears_of(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Container>, change: &Change) {
    let row = acts::row_of_change(mem, change);
    let held = std::mem::take(&mut mem.edit(r).held).push(mem, row);
    mem.edit(r).held = held;
    let machine = web(interpreter.store).service_changed;
    tasks::queue(interpreter, mem, machine, [value(r)]);
}

/// The next of the changes that the realm waits to come to, or none where that is behind an answer which it has not.
fn next_change(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Container>) -> Option<Change> {
    let held = Vec::from_iter(mem.get(r).held.iter(mem));
    let change = acts::change_of_row(interpreter, mem, *held.first()?);
    let of = root::partition(interpreter, mem);
    if matches!(change, Change::Answered(answer) if answer > mem.get(of).answered) {
        return None;
    }
    let rest = held.into_iter().skip(1);
    let rest = List::default().extend(mem, rest);
    mem.edit(r).held = rest;
    Some(change)
}

/// An answer of this number came to a realm of the storage key, for which those that they were told of behind it wait.
fn has_answer(interpreter: &mut Interpreter<'_>, mem: &mut Mem, answer: u32) {
    let of = root::partition(interpreter, mem);
    let known = &mut mem.edit(of).answered;
    *known = answer.max(*known);
    let machine = web(interpreter.store).service_changed;
    for r in Vec::from_iter(mem.get(of).containers.iter(mem).map(container_at)) {
        frames::within(interpreter, mem, mem.get(r).realm, |interpreter, mem| {
            for _ in 0..mem.get(r).held.len() {
                tasks::queue(interpreter, mem, machine, [value(r)]);
            }
        });
    }
}

/// Whether no frame shows the document whose realm runs any more.
fn is_detached(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let own = mem.get(window::window(interpreter, mem));
    own.left != 0 || frames::is_gone(mem, own.frame)
}

/// The object of a worker that somebody else speaks of.
pub fn of_worker(interpreter: &mut Interpreter<'_>, mem: &mut Mem, of: &Worker) -> Value {
    let r = container_of(interpreter, mem);
    let r = stands(mem, r, of);
    worker_object(interpreter, mem, r)
}

/// §4.2.6 postMessage() of a Client, step 4: a worker posts this to the document whose realm runs.
pub fn has_message(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    by: &Worker,
    (value, ports): (&[u8], &[u32]),
) {
    let source = of_worker(interpreter, mem, by);
    let (data, ports) = channel::read(interpreter, mem, value, ports);
    let r = container_of(interpreter, mem);
    let messages = std::mem::take(&mut mem.edit(r).messages);
    mem.edit(r).messages = messages.extend(mem, [source, data, ports]);
    if mem.get(r).flags & flag::HEARS != 0
        || load_timing::time(interpreter, mem, load_timing::Part::LOADED[1]).is_some()
    {
        hears(interpreter, mem, r);
    }
}

/// Whether it is by now: a script of the document listens for what a worker posts.
pub fn listens(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> bool {
    let r = container_of(interpreter, mem);
    mem.get(r).flags & flag::HEARS != 0
}

/// The queue of the realm that runs is enabled: what waits there comes to it.
fn hears(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Container>) {
    mem.edit(r).flags |= flag::HEARS;
    let messages = std::mem::take(&mut mem.edit(r).messages);
    let messages = Vec::from_iter(messages.iter(mem));
    if messages.is_empty() {
        return;
    }
    let object = container_object(interpreter, mem);
    let origin = window::origin(interpreter, mem);
    let deliver = web(interpreter.store).deliver;
    for [source, data, ports] in messages.as_chunks().0 {
        let given = [object, *data, *ports, *source, origin];
        tasks::queue(interpreter, mem, deliver, given);
    }
}

/// HTML §13.2.7 "The end", step 6: DOMContentLoaded was fired at the document whose realm runs.
pub fn is_loaded(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let own = window::window(interpreter, mem);
    if let Some(r) = known_of(mem, own) {
        hears(interpreter, mem, r);
    }
}

fn container_object(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Value {
    let global = interpreter.intrinsic(mem, renderer_js::realm::Intrinsic::Global);
    let home = Home::ServiceWorkerContainer;
    platform::same_of(interpreter, mem, global, CONTAINER_NAME, home)
}

/// The number of the worker behind its object.
pub fn number_of(mem: &Mem, state: Value) -> Value {
    Value::number(mem.get(stood_at(state)).number.into())
}

/// The document or the worker of this realm is no more.
pub fn is_left(interpreter: &mut Interpreter<'_>, mem: &mut Mem, realm: Ref<Realm>) {
    let Some(r) = known_of(mem, window::of_realm(mem, realm)) else {
        return;
    };
    let of = frames::within(interpreter, mem, realm, |interpreter, mem| {
        root::partition(interpreter, mem)
    });
    let rest = mem.get(of).containers.iter(mem);
    let rest = Vec::from_iter(rest.filter(|v| *v != value(r)));
    let rest = List::default().extend(mem, rest);
    mem.edit(of).containers = rest;
}

/// That task: the next change to what the realm has in `A`, and the event that tells of it.
pub fn is_changed(s: &mut Step<'_, '_>) -> Next {
    /// Whether the listeners went on.
    const DONE: usize = OWN;
    let r = container_at(s.at(A));
    if s.stage() == 1 {
        let ready = comes_ready(s.interpreter, s.mem, r);
        return acts::settles_now(s, ready);
    }
    let Some(change) = next_change(s.interpreter, s.mem, r) else {
        return Next::Return(Value::UNDEFINED);
    };
    let (kind, home, target) = match change {
        Change::Is(of) => {
            is(s.mem, r, &of);
            let ready = comes_ready(s.interpreter, s.mem, r);
            let all = acts::pays(s.interpreter, s.mem, r, of.number);
            return acts::settles_now(s, ready.into_iter().chain(all));
        }
        Change::Goes(number) => {
            if let Some(of) = registered(s.mem, r, number) {
                s.mem.edit(of).is_gone = 1;
            }
            return Next::Return(Value::UNDEFINED);
        }
        Change::Answered(_) => return Next::Return(Value::UNDEFINED),
        Change::Finds(number) => {
            let of = registered(s.mem, r, number);
            let object = of.map(|of| s.mem.get(of).object);
            ("updatefound", Home::Event, object)
        }
        Change::State(number, state) => {
            let of = stood(s.mem, r, number);
            if let Some(of) = of {
                s.mem.edit(of).state = state as u16;
            }
            if state == State::Redundant {
                let rest = s.mem.get(r).workers.iter(s.mem);
                let rest = rest.filter(|v| s.mem.get(stood_at(*v)).number != number);
                let rest = Vec::from_iter(rest);
                let rest = List::default().extend(s.mem, rest);
                s.mem.edit(r).workers = rest;
            }
            let object = of.map(|of| s.mem.get(of).object);
            ("statechange", Home::Event, object)
        }
        Change::Serves(number) => {
            let serves = s.mem.get(r).serves.some();
            let is_it = serves.is_some_and(|of| s.mem.get(of).number == number);
            (
                "controllerchange",
                Home::Event,
                is_controlled(s, r, serves.filter(|_| is_it)),
            )
        }
        Change::Claims(of, _) => {
            let by = is(s.mem, r, &of);
            (
                "controllerchange",
                Home::Event,
                is_controlled(s, r, Some(by)),
            )
        }
    };
    let Some(target) = target.filter(|v| *v != Value::HOLE) else {
        let ready = comes_ready(s.interpreter, s.mem, r);
        return acts::settles_now(s, ready);
    };
    let new = event::create(s.interpreter, s.mem, home, kind, 0, &[]);
    let given = [Value::object(new), target, Value::int(target::OUTSIDE)];
    s.run(web(s.interpreter.store).dispatch, given, DONE, 1)
}

/// The active worker of this registration is the controller of the document. The object that hears so, where it was another one.
fn is_controlled(
    s: &mut Step<'_, '_>,
    r: Ref<Container>,
    by: Option<Ref<Registered>>,
) -> Option<Value> {
    let by = by?;
    if window::window(s.interpreter, s.mem)
        .some()
        .is_none_or(|own| !s.mem.get(own).worker.is_none())
    {
        return None;
    }
    let active = s.mem.get(by).workers[ACTIVE];
    let was = s.mem.get(r).controller;
    let of = s.mem.edit(r);
    (of.serves, of.controller) = (by, active);
    if was == active {
        return None;
    }
    let navigator = s
        .interpreter
        .intrinsic(s.mem, renderer_js::realm::Intrinsic::Global);
    let name = platform::own_name(s.interpreter.store, CONTAINER_NAME);
    s.interpreter
        .own_name(s.mem, navigator, name)
        .map(|kept| kept.value)
}

/// Under which the global object keeps the ServiceWorkerContainer.
const CONTAINER_NAME: &str = "serviceWorker";

/// §3.4.2 ready: the promise has the registration that suits the document once that has an active worker, of which `statechange` told first, as in
/// Chrome 159. What it is settled with, which the caller does, if that is now.
fn comes_ready(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Container>,
) -> Option<acts::Settled> {
    let promise = mem.get(r).ready;
    if promise == Value::HOLE || mem.get(r).flags & flag::READY != 0 {
        return None;
    }
    let address = own_address(interpreter, mem);
    let found = matching(interpreter, mem, r, &address);
    let of = found.filter(|of| {
        let active = mem.get(*of).workers[ACTIVE].some();
        active.is_some_and(|of| {
            let is = [State::Activating, State::Activated].map(|of| of as u16);
            is.contains(&mem.get(of).state)
        })
    })?;
    let object = object_of(interpreter, mem, of);
    mem.edit(r).flags |= flag::READY;
    Some([promise, object, Value::FALSE])
}

fn object_of(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Registered>) -> Value {
    let known = mem.get(r).object;
    if known != Value::HOLE {
        return known;
    }
    let home = Home::ServiceWorkerRegistration;
    let object = Value::object(platform::make(interpreter, mem, home, value(r)));
    mem.edit(r).object = object;
    object
}

fn worker_object(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Stood>) -> Value {
    let known = mem.get(r).object;
    if known != Value::HOLE {
        return known;
    }
    let object = platform::make(interpreter, mem, Home::ServiceWorker, value(r));
    let object = Value::object(object);
    mem.edit(r).object = object;
    object
}

pub const NAVIGATOR: &[Built] = &[does("serviceWorker", |call| {
    if !root::has_origin(call.interpreter, call.mem) {
        let why = match root::refuses(call.interpreter, call.mem, "") {
            Some(why) if why.contains("sandboxed") => {
                "Service worker is disabled because the context is sandboxed and lacks the 'allow-same-origin' flag."
            }
            _ => "Access to service workers is denied in this document origin.",
        };
        return Err(exception::throw(call, "SecurityError", why));
    }
    Ok(container_object(call.interpreter, call.mem))
})];

pub const CONTAINER: &[Built] = &[
    does("controller", |call| {
        let r = container_of(call.interpreter, call.mem);
        let controller = call.mem.get(r).controller;
        let is_left = is_detached(call.interpreter, call.mem);
        Ok(worker_or_null(
            call,
            if is_left { Ref::NONE } else { controller },
        ))
    }),
    does("ready", |call| {
        let r = container_of(call.interpreter, call.mem);
        let known = call.mem.get(r).ready;
        if known != Value::HOLE {
            return Ok(known);
        }
        let promise = call.interpreter.new_promise(call.mem);
        call.mem.edit(r).ready = promise;
        acts::knows(call.interpreter, call.mem, r);
        if let Some([promise, object, _]) = comes_ready(call.interpreter, call.mem, r) {
            acts::settles(call.interpreter, call.mem, promise, object, false);
        }
        Ok(promise)
    }),
    does("startMessages", |call| {
        let r = container_of(call.interpreter, call.mem);
        hears(call.interpreter, call.mem, r);
        Ok(Value::UNDEFINED)
    }),
    Built {
        name: "onmessage",
        does: member::Act::Now(|call| handler::read(call, "onmessage")),
        sets: Some(member::Act::Now(|call| {
            handler::write(call, "onmessage")?;
            let r = container_of(call.interpreter, call.mem);
            hears(call.interpreter, call.mem, r);
            Ok(Value::UNDEFINED)
        })),
    },
    does("register", register),
    does("getRegistration", |call| {
        if let Some(none) = is_nobodys(call, "get a ServiceWorkerRegistration") {
            return Ok(none);
        }
        let Some(address) = resolved(call, call.given(0)) else {
            // Chrome has the address of nothing for one that is none.
            return Ok(rejected(
                call,
                "SecurityError",
                &not_of_origin(
                    "get a ServiceWorkerRegistration",
                    "documentURL",
                    "null",
                    &own_origin(call),
                ),
            ));
        };
        let own = own_origin(call);
        let origin = origin_of(&address);
        if origin != own {
            let why = not_of_origin(
                "get a ServiceWorkerRegistration",
                "documentURL",
                &origin,
                &own,
            );
            return Ok(rejected(call, "SecurityError", &why));
        }
        let address = text::of_str(call.mem, &address);
        Ok(acts::does(
            call.interpreter,
            call.mem,
            Act::Finds,
            &[address],
        ))
    }),
    does("getRegistrations", |call| {
        if let Some(none) = is_nobodys(call, "get ServiceWorkerRegistration objects") {
            return Ok(none);
        }
        Ok(acts::does(call.interpreter, call.mem, Act::All, &[]))
    }),
];

fn worker_or_null(call: &mut Call<'_, '_>, r: Ref<Stood>) -> Value {
    match r.some() {
        Some(r) => worker_object(call.interpreter, call.mem, r),
        None => Value::NULL,
    }
}

fn own_origin(call: &Call<'_, '_>) -> String {
    let own = window::origin(call.interpreter, call.mem);
    text::whole(call.interpreter.store, call.mem, own).to_string()
}

fn origin_of(address: &str) -> String {
    let url = url::Url::parse(address, None);
    url.map_or("null".to_owned(), |url| url.origin().to_string())
}

/// What was given as an address, without its fragment, or none where it is none.
fn resolved(call: &mut Call<'_, '_>, given: Value) -> Option<String> {
    let document = window::document(call.interpreter, call.mem);
    let found = address::resolve_in_utf_8(call.interpreter, call.mem, document, given);
    let address::Resolved::Is(address) = found else {
        return None;
    };
    let whole = text::whole(call.interpreter.store, call.mem, address).to_string();
    Some(without_fragment(&whole))
}

fn without_fragment(address: &str) -> String {
    let bare = address.split('#').next().expect("a first part");
    bare.to_owned()
}

fn not_of_origin(what: &str, which: &str, origin: &str, own: &str) -> String {
    let which = match which {
        "scope" => format!("The origin of the provided scope ('{origin}')"),
        which => format!("The origin of the provided {which} ('{origin}')"),
    };
    format!("Failed to {what}: {which} does not match the current origin ('{own}').")
}

/// A promise that is rejected with this, which has no words of the member. `name`: that of a DOMException, or nothing for a TypeError.
fn rejected(call: &mut Call<'_, '_>, name: &str, why: &str) -> Value {
    let (interpreter, mem) = (&mut *call.interpreter, &mut *call.mem);
    let promise = interpreter.new_promise(mem);
    let error = match name {
        "" => interpreter.type_error(mem, why),
        name => Value::object(exception::object(interpreter, mem, name, why)),
    };
    acts::settles(interpreter, mem, promise, error, true);
    promise
}

const INVALID: &str = "The document is in an invalid state.";

/// A document at `about:blank` has no registrations: Chrome 159 has none that could serve it. The promise that says so.
fn is_nobodys(call: &mut Call<'_, '_>, what: &str) -> Option<Value> {
    let address = window::visited(call.interpreter, call.mem, "location.href");
    let is_blank = address.split(['#', '?']).next() == Some("about:blank");
    let why = format!("Failed to {what}: {INVALID}");
    is_blank.then(|| rejected(call, "InvalidStateError", &why))
}

/// §3.4.3 register(), as far as the page's own renderer judges it, in the order and the words of Chrome (service_worker_container.cc, 159.0.8154.112).
fn register(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    const WHAT: &str = "register a ServiceWorker";
    if is_detached(call.interpreter, call.mem) {
        return Err(exception::throw(call, "InvalidStateError", INVALID));
    }
    if let Some(none) = is_nobodys(call, WHAT) {
        return Ok(none);
    }
    let (own, given) = (own_origin(call), call.given(0));
    let script = resolved(call, given).unwrap_or_default();
    let is_web = |address: &str| address.starts_with("http:") || address.starts_with("https:");
    let scheme = |which: &str, address: &str| {
        format!("Failed to {WHAT}: The URL protocol of the {which} ('{address}') is not supported.")
    };
    if !is_web(&script) {
        return Ok(rejected(call, "", &scheme("script", &script)));
    }
    if origin_of(&script) != own {
        let why = not_of_origin(WHAT, "scriptURL", &origin_of(&script), &own);
        return Ok(rejected(call, "SecurityError", &why));
    }
    let [scope, kind, via_cache] = [0, 1, 2].map(|i| call.given_field(1, i));
    let scope = match scope {
        Value::HOLE => {
            let url = url::Url::parse(&script, None).expect("an address that was resolved");
            let below = url::Url::parse("./", Some(&url)).expect("a path below it");
            below.to_string()
        }
        scope => resolved(call, scope).unwrap_or_default(),
    };
    if !is_web(&scope) {
        return Ok(rejected(call, "", &scheme("scope", &scope)));
    }
    if origin_of(&scope) != own {
        let why = not_of_origin(WHAT, "scope", &origin_of(&scope), &own);
        return Ok(rejected(call, "SecurityError", &why));
    }
    let escapes = |address: &str| {
        let url = url::Url::parse(address, None).expect("an address that was resolved");
        let path = url.path().to_ascii_lowercase();
        path.contains("%2f") || path.contains("%5c")
    };
    if escapes(&scope) || escapes(&script) {
        let why = format!(
            "Failed to {WHAT}: The provided scope ('{scope}') or scriptURL ('{script}') includes a disallowed escape character."
        );
        return Ok(rejected(call, "", &why));
    }
    if acts::is_forbidden(call.interpreter, call.mem, &script) {
        let why = format!(
            "Failed to {WHAT}: The provided scriptURL ('{script}') violates the Content Security Policy."
        );
        return Ok(rejected(call, "SecurityError", &why));
    }
    let word = |mem: &Mem, v| text::whole(call.interpreter.store, mem, v).to_string();
    let (kind, via_cache) = (word(call.mem, kind), word(call.mem, via_cache));
    let via_cache = VIA_CACHE.iter().position(|of| *of == via_cache);
    let via_cache = via_cache.expect("a word of the enumeration") as i32;
    let [script, scope] = [&script, &scope].map(|of| text::of_str(call.mem, of));
    let given = [
        script,
        scope,
        Value::boolean(kind == "module"),
        Value::int(via_cache),
    ];
    Ok(acts::does(
        call.interpreter,
        call.mem,
        Act::Registers,
        &given,
    ))
}

fn this_registration(call: &Call<'_, '_>) -> Ref<Registered> {
    registered_at(platform::state(call.mem, call.this_node()))
}

fn worker_of(call: &mut Call<'_, '_>, place: usize) -> Result<Value, Stop> {
    let r = call.mem.get(this_registration(call)).workers[place];
    Ok(worker_or_null(call, r))
}

/// Does this with the registration that is `this`, or that of a NavigationPreloadManager.
fn does_with(call: &mut Call<'_, '_>, act: Act, given: Value) -> Result<Value, Stop> {
    let of = platform::state(call.mem, call.this_node());
    Ok(acts::does(call.interpreter, call.mem, act, &[of, given]))
}

pub const REGISTRATION: &[Built] = &[
    does("installing", |call| worker_of(call, 0)),
    does("waiting", |call| worker_of(call, 1)),
    does("active", |call| worker_of(call, ACTIVE)),
    does("scope", |call| {
        Ok(call.mem.get(this_registration(call)).scope)
    }),
    does("updateViaCache", |call| {
        let of = call.mem.get(this_registration(call)).via_cache;
        let word = VIA_CACHE[usize::from(of)];
        Ok(Value::name(call.interpreter.store.name(word).0))
    }),
    does("navigationPreload", |call| {
        let (this, home) = (call.this_node(), Home::NavigationPreloadManager);
        let object = platform::same(call, "navigationPreload", home)?;
        let state = platform::state(call.mem, this);
        let r = object.as_object().expect("just made");
        platform::set(call.mem, r, home, state);
        Ok(object)
    }),
    does("pushManager", |call| {
        let (this, home) = (call.this_node(), Home::PushManager);
        let object = platform::same(call, "pushManager", home)?;
        let state = platform::state(call.mem, this);
        let r = object.as_object().expect("just made");
        platform::set(call.mem, r, home, state);
        Ok(object)
    }),
    steps("showNotification", 1, notification::shows),
    steps("getNotifications", 3, notification::gets),
    does("update", |call| does_with(call, Act::Updates, Value::HOLE)),
    does("unregister", |call| {
        does_with(call, Act::Unregisters, Value::HOLE)
    }),
];

pub const WORKER: &[Built] = &[
    does("scriptURL", |call| {
        let of = stood_at(platform::state(call.mem, call.this_node()));
        Ok(call.mem.get(of).address)
    }),
    does("state", |call| {
        let of = stood_at(platform::state(call.mem, call.this_node()));
        let word = STATES[usize::from(call.mem.get(of).state)];
        Ok(Value::name(call.interpreter.store.name(word).0))
    }),
    steps("postMessage", 1, |s| {
        if s.stage() == 0 && is_detached(s.interpreter, s.mem) {
            let why = "Failed to post a message: No associated provider is available.";
            return exception::next(s, "InvalidStateError", why);
        }
        channel::post(s, channel::Kind::Served)
    }),
];

/// §3.6 NavigationPreloadManager.
pub const PRELOAD: &[Built] = &[
    does("enable", |call| does_with(call, Act::Preloads, Value::TRUE)),
    does("disable", |call| {
        does_with(call, Act::Preloads, Value::FALSE)
    }),
    does("setHeaderValue", |call| {
        let given = call.given(0);
        let text = text::whole(call.interpreter.store, call.mem, given).to_string();
        if text.contains(['\r', '\n', '\0']) {
            let why = format!(
                "The string provided to setHeaderValue ('{text}') is not a valid HTTP header field value."
            );
            return Err(member::type_error(call, &why));
        }
        does_with(call, Act::SetsPreload, given)
    }),
    does("getState", |call| {
        let of = call.mem.get(this_registration(call));
        let parts = [
            ("enabled", Value::boolean(of.preloads != 0)),
            ("headerValue", of.preload),
        ];
        let state = browser::object(call.interpreter, call.mem, parts);
        let promise = call.interpreter.new_promise(call.mem);
        acts::settles(call.interpreter, call.mem, promise, state, false);
        Ok(promise)
    }),
];
