//! HTML §7.2.6 The navigation API, and what of every navigation goes by it: §7.2.6.10.4 "Firing the event" before one, and what follows once
//! one is committed.
//!
//! Residual. Not covered: entries of other documents, so that `entries()` begins with this document's; the document that an `activation` came
//! `from`; and a navigation that a script or a link of one window begins in another. The next diffs build: the neighbours of the same origin in
//! the entry that the visit brings; and `goes` in the realm of the window that goes. Absence shows as: `canGoBack` that is false behind a link
//! that was followed.

use crate::abort;
use crate::address::{self, Resolved};
use crate::browser;
use crate::clone;
use crate::event::{self, flag};
use crate::exception;
use crate::focus;
use crate::fragment::Why;
use crate::given::{Given, GivenText};
use crate::history::{self, Stay};
use crate::member::{Built, does, steps, web};
use crate::platform;
use crate::request::{self, Aim};
use crate::target::OUTSIDE;
use crate::tasks;
use crate::visit::How;
use crate::window;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::promise::{self, Reaction};
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Machine, Next, OWN, Step};
use renderer_js::object::{Class, Object, ObjectValue, Row, tag};
use renderer_js::text;
use url::Url;

record! {
    /// What a window has of the navigation API once a script asked for it.
    pub struct Api = 138 {
        /// "Focus changed during ongoing navigation".
        focus_moved: u16,
        gap: u32,
        /// The Navigation.
        object: Value,
        /// Its NavigationActivation, or a hole.
        activation: Value,
        /// Its NavigationTransition, or null.
        transition: Value,
        /// "Ongoing navigate event", or a hole.
        event: Value,
        /// "Ongoing API method tracker", a `Row` by the places of `track`, or a hole.
        tracker: Value,
        /// "Upcoming traverse API method trackers".
        upcoming: List<Value>,
    }
}

record! {
    /// One navigation, from before its event on.
    pub struct Trip = 139 {
        /// "Interception state", of `stage`.
        stage: u16,
        /// Of `Kind` and `By`.
        kind: u32,
        by: u32,
        /// "User involvement": by what the person did to the page, or to what is around it.
        is_persons: u32,
        is_browsers: u32,
        /// "Focus reset behavior" and "scroll behavior" are "manual".
        keeps_focus: u32,
        keeps_place: u32,
        /// How many promises it waits for.
        waits: u32,
        to: Value,
        /// What asks for the other document, or a hole.
        request: Value,
        /// `sourceElement`, `formData` and `downloadRequest`.
        source: Value,
        form: Value,
        download: Value,
        /// The `Stay` that a traversal goes to, and how as `history::how_as` has it.
        entry: Value,
        how: Value,
        /// "Classic history API state", as it is kept and as scripts get it, or holes.
        states: [Value; 2],
        /// The navigation API state of its destination.
        kept: Value,
        event: Value,
        tracker: Value,
        /// "Navigation precommit handler list" and "navigation handler list".
        first: List<Value>,
        handlers: List<Value>,
    }
}

mod stage {
    pub const NONE: u16 = 0;
    pub const INTERCEPTED: u16 = 1;
    pub const COMMITTED: u16 = 2;
    pub const SCROLLED: u16 = 3;
    pub const FINISHED: u16 = 4;
}

/// NavigationType, whose words stand in `KINDS`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Push = 0,
    Replace = 1,
    Reload = 2,
    Traverse = 3,
}

const KINDS: [&str; 4] = ["push", "replace", "reload", "traverse"];

impl Kind {
    pub fn of(replaces: bool) -> Kind {
        if replaces { Kind::Replace } else { Kind::Push }
    }
}

/// What a navigation comes to if nobody intercepts it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// pushState() or replaceState().
    History = 0,
    Fragment = 1,
    Traversal = 2,
    /// Another document, which the request asks for, or the same once more.
    Request = 3,
    Reload = 4,
}

/// A navigation that begins, as `Trip` keeps it.
pub struct Going {
    pub kind: Kind,
    pub to: Value,
    pub by: By,
    pub request: Value,
    pub source: Value,
    pub form: Value,
    pub download: Value,
    pub entry: Value,
    pub how: Value,
    pub states: [Value; 2],
    pub kept: Value,
    pub tracker: Value,
    pub is_persons: bool,
    pub is_browsers: bool,
}

impl Going {
    pub fn new(kind: Kind, to: Value, by: By) -> Going {
        Going {
            kind,
            to,
            by,
            request: Value::HOLE,
            source: Value::NULL,
            form: Value::NULL,
            download: Value::NULL,
            entry: Value::HOLE,
            how: history::how_as(How::of(kind != Kind::Push)),
            states: [Value::HOLE; 2],
            kept: Value::UNDEFINED,
            tracker: Value::HOLE,
            is_persons: false,
            is_browsers: false,
        }
    }

    pub fn kept(self, mem: &mut Mem) -> Value {
        let (r, new) = mem.make::<Trip>(0);
        (new.kind, new.by) = (self.kind as u32, self.by as u32);
        (new.is_persons, new.is_browsers) = (self.is_persons.into(), self.is_browsers.into());
        (new.to, new.request, new.states) = (self.to, self.request, self.states);
        (new.source, new.form, new.download) = (self.source, self.form, self.download);
        (new.entry, new.how, new.kept) = (self.entry, self.how, self.kept);
        (new.event, new.tracker) = (Value::HOLE, self.tracker);
        Value::handle::<{ tag::STATE }, _>(r)
    }
}

/// The places of what a "navigation API method tracker" has.
mod track {
    pub const INFO: u32 = 0;
    pub const COMMITTED: u32 = 1;
    pub const FINISHED: u32 = 2;
    /// "Serialized state", or a hole for none.
    pub const STATE: u32 = 3;
    /// "Committed-to entry", or a hole.
    pub const ENTRY: u32 = 4;
    /// The `Stay` that its key is of, for a traversal.
    pub const STAY: u32 = 5;
}

fn cell(mem: &Mem, row: Value, at: u32) -> Value {
    let cells = *mem.get(Row::at(row)).cells;
    cells.get(mem, at).expect("a row has each of its parts")
}

fn set_cell(mem: &mut Mem, row: Value, at: u32, value: Value) {
    let cells = *mem.get(Row::at(row)).cells;
    cells.set(mem, at, value);
}

fn row(mem: &mut Mem, cells: impl IntoIterator<Item = Value>) -> Value {
    let cells: Vec<Value> = cells.into_iter().collect();
    let cells = List::default().extend(mem, cells);
    Row::value(Row::of(mem, cells))
}

fn trip(v: Value) -> Ref<Trip> {
    let trip = v.as_handle::<{ tag::STATE }, _>();
    trip.expect("a navigation")
}

fn api(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Api> {
    mem.get(history::past(interpreter, mem)).api
}

/// "Has entries and events disabled".
fn is_off(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let store = interpreter.store;
    let is = |v: Value, word: &str| text::whole(store, mem, v).to_string() == word;
    let address = mem.get(history::current(interpreter, mem)).address;
    is(window::origin(interpreter, mem), "null") || is(address, "about:blank")
}

/// The NavigationHistoryEntry of an entry.
fn object_of(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Stay>) -> Value {
    if mem.get(r).object == Value::HOLE {
        let state = Value::handle::<{ tag::STATE }, _>(r);
        let home = Home::NavigationHistoryEntry;
        let object = platform::make(interpreter, mem, home, state);
        mem.edit(r).object = Value::object(object);
    }
    mem.get(r).object
}

/// The element that had the focus has it no more, or another has.
pub fn focus_moves(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    if let Some(api) = api(interpreter, mem).some() {
        mem.edit(api).focus_moved = 1;
    }
}

/// Whether the signal of the navigation is aborted. One without an event has none.
fn is_over(mem: &Mem, r: Ref<Trip>) -> bool {
    let event = mem.get(r).event.as_object();
    event.is_some_and(|event| abort::is_aborted(mem, signal_of(mem, event)))
}

fn signal_of(mem: &Mem, event: Ref<Object>) -> Value {
    event::member(mem, event, Home::NavigateEvent, "signal")
}

/// Settles both promises of a tracker for the navigation that failed.
fn fails(interpreter: &Interpreter<'_>, mem: &mut Mem, tracker: Value, reason: Value) {
    if tracker == Value::HOLE {
        return;
    }
    for at in [track::COMMITTED, track::FINISHED] {
        rejects(interpreter, mem, cell(mem, tracker, at), reason);
    }
}

fn rejects(interpreter: &Interpreter<'_>, mem: &mut Mem, promise: Value, reason: Value) {
    if promise::is_pending(mem, promise) {
        interpreter.reject(mem, promise, reason);
    }
}

fn error(interpreter: &mut Interpreter<'_>, mem: &mut Mem, name: &str, why: &str) -> Value {
    Value::object(exception::object(interpreter, mem, name, why))
}

/// The machine that every navigation of the window goes through. `A`: its `Trip`. `B`: true where no script waits below.
pub fn goes(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const PROMISES: usize = OWN + 1;
    const FIRED: i32 = 1;
    const CALLS: i32 = 2;
    const CALLED: i32 = 3;
    const THREW: i32 = 4;
    let r = trip(s.at(A));
    let api = api(s.interpreter, s.mem).some();
    let api = api.filter(|_| !is_off(s.interpreter, s.mem));
    match s.stage() {
        0 => {
            let Some(api) = api else {
                return proceeds(s, r);
            };
            // "Inform the navigation API about aborting navigation".
            if s.mem.get(api).event != Value::HOLE {
                let aborts = web(s.interpreter.store).aborts;
                return s.run(aborts, [Value::HOLE], GOT, 0);
            }
            let event = event_of(s, r);
            let of = s.mem.edit(r);
            of.event = Value::object(event);
            let (tracker, entry) = (of.tracker, of.entry);
            let tracker = match entry {
                Value::HOLE => tracker,
                entry => takes(s.mem, api, entry),
            };
            s.mem.edit(r).tracker = tracker;
            if tracker != Value::HOLE {
                let info = cell(s.mem, tracker, track::INFO);
                event::set_member(s.mem, event, Home::NavigateEvent, "info", info);
            }
            let how = if s.at(B) == Value::TRUE { OUTSIDE } else { 0 };
            let of = s.mem.edit(api);
            (of.event, of.tracker, of.focus_moved) = (Value::object(event), tracker, 0);
            let given = [Value::object(event), of.object, Value::int(how)];
            s.run(web(s.interpreter.store).dispatch, given, GOT, FIRED)
        }
        FIRED => {
            let api = api.expect("it had the event");
            let of = s.mem.get(r);
            if s.at(GOT) == Value::FALSE {
                if of.kind == Kind::Traverse as u32 {
                    if of.is_browsers != 0 {
                        history::stays(s.interpreter, s.mem);
                    }
                    window::holds(s.interpreter, s.mem);
                }
                if is_over(s.mem, r) {
                    return Next::Return(Value::UNDEFINED);
                }
                let aborts = web(s.interpreter.store).aborts;
                return s.run_last(aborts, [Value::HOLE]);
            }
            if of.stage == stage::NONE {
                return proceeds(s, r);
            }
            transits(s, api, r);
            if s.mem.get(r).first.is_empty() {
                return commit(s);
            }
            let promises = row(s.mem, []);
            s.set(PROMISES, promises);
            s.to(CALLS)
        }
        CALLS => {
            s.catch_no_more();
            let first = *s.mem.get(r).first;
            let done = s.mem.get(s.row(PROMISES)).cells.len();
            let Some(handler) = first.get(s.mem, done) else {
                let given = s.mem.get(s.row(PROMISES)).cells.iter(s.mem).collect();
                waits(s, r, given, true);
                return Next::Return(Value::UNDEFINED);
            };
            let home = Home::NavigationPrecommitController;
            let state = s.at(A);
            let controller = platform::make(s.interpreter, s.mem, home, state);
            s.catch_at(THREW);
            let given = [Value::object(controller)];
            s.call(handler, Value::UNDEFINED, &given, GOT, CALLED)
        }
        stage => called(s, (GOT, PROMISES), stage == THREW, CALLS),
    }
}

/// A handler returned, or threw: its promise goes behind the others.
fn called(s: &mut Step<'_, '_>, (got, into): (usize, usize), threw: bool, then: i32) -> Next {
    let gave = if threw { s.caught() } else { s.at(got) };
    s.catch_no_more();
    let into = s.row(into);
    let is_one = |r: Ref<Object>| s.mem.get(r).is(Class::Promise);
    if !threw && gave.as_object().is_some_and(is_one) {
        Row::push(s.mem, into, gave);
        return s.to(then);
    }
    let promise = s.interpreter.new_promise(s.mem);
    Row::push(s.mem, into, promise);
    let given = [promise, gave, Value::boolean(threw)];
    s.run(Machine::Settle, given, got, then)
}

/// "Wait for all" of the promises, or for one that is there already where there are none.
fn waits(s: &mut Step<'_, '_>, r: Ref<Trip>, mut promises: Vec<Value>, is_first: bool) {
    if promises.is_empty() {
        let promise = s.interpreter.new_promise(s.mem);
        s.interpreter.fulfil(s.mem, promise, Value::UNDEFINED);
        promises.push(promise);
    }
    s.mem.edit(r).waits = promises.len() as u32;
    let trip = Value::handle::<{ tag::STATE }, _>(r);
    let with = row(s.mem, [trip, Value::boolean(is_first)]);
    let kind = Value::int(Reaction::Runs as i32);
    let machine = Value::int(web(s.interpreter.store).arrives.number());
    for promise in promises {
        let reaction = [kind, machine, with, Value::HOLE];
        s.interpreter.react(s.mem, promise, &reaction);
    }
}

/// One of the promises that a navigation waits for is settled, with the value in `B` or, where `C` is true, that reason. `A`: the row of
/// `waits`.
pub fn arrives(s: &mut Step<'_, '_>) -> Next {
    let r = trip(cell(s.mem, s.at(A), 0));
    if is_over(s.mem, r) {
        return Next::Return(Value::UNDEFINED);
    }
    let (store, handle) = (s.interpreter.store, cell(s.mem, s.at(A), 0));
    if s.at(C) == Value::TRUE {
        let given = [handle, Value::FALSE, s.at(B)];
        return s.run_last(web(store).finishes, given);
    }
    s.mem.edit(r).waits -= 1;
    if s.mem.get(r).waits != 0 {
        return Next::Return(Value::UNDEFINED);
    }
    match cell(s.mem, s.at(A), 1) {
        Value::TRUE => s.run_last(web(store).commits, [handle, Value::FALSE]),
        _ => s.run_last(web(store).finishes, [handle, Value::TRUE]),
    }
}

/// Nobody intercepted it.
fn proceeds(s: &mut Step<'_, '_>, r: Ref<Trip>) -> Next {
    let of = s.mem.get(r);
    if of.by == By::Reload as u32 {
        tasks::leave(s.interpreter, s.mem, 0);
    } else if of.by == By::Request as u32 {
        history::send(s, request::request(of.request));
    } else {
        return commit(s);
    }
    Next::Return(Value::UNDEFINED)
}

fn commit(s: &mut Step<'_, '_>) -> Next {
    let given = [s.at(A), s.at(B)];
    s.run_last(web(s.interpreter.store).commits, given)
}

/// "Inner navigate event firing algorithm", up to where the event is there.
fn event_of(s: &mut Step<'_, '_>, r: Ref<Trip>) -> Ref<Object> {
    let store = s.interpreter.store;
    let of = s.mem.get(r);
    let (kind, by, entry) = (of.kind, of.by, of.entry);
    let is_same = by <= By::Traversal as u32;
    let is_traversal = kind == Kind::Traverse as u32;
    let (to, source, form, download) = (of.to, of.source, of.form, of.download);
    let (is_persons, is_browsers) = (of.is_persons != 0, of.is_browsers != 0);
    let is_classic = of.states[0] != Value::HOLE;
    let mut kept = of.kept;
    let mut there = Value::NULL;
    if let Some(stay) = entry.as_handle::<{ tag::STATE }, Stay>() {
        kept = s.mem.get(stay).kept;
        there = object_of(s.interpreter, s.mem, stay);
    }
    let destination = row(s.mem, [to, there, kept, Value::boolean(is_same)]);
    let home = Home::NavigationDestination;
    let destination = platform::make(s.interpreter, s.mem, home, destination);
    let from = history::now(s);
    let address = text::whole(store, s.mem, to).to_string();
    let address = Url::parse(&address, None).expect("it was resolved");
    let can = history::may_become(&from, &address) && (is_same || !is_traversal);
    let is_near = from.without_fragment() == address.without_fragment();
    let is_fragment = !is_classic && is_same && is_near && from.fragment() != address.fragment();
    let is_free = !is_browsers || window::may_hold(s.interpreter, s.mem);
    let is_top = crate::frames::is_top(s.interpreter, s.mem);
    let signal = abort::dependent(s.interpreter, s.mem, &[]);
    let given = [
        (
            "navigationType",
            Value::name(store.name(KINDS[kind as usize]).0),
        ),
        ("destination", Value::object(destination)),
        ("canIntercept", Value::boolean(can)),
        ("userInitiated", Value::boolean(is_persons || is_browsers)),
        ("hashChange", Value::boolean(is_fragment)),
        ("signal", signal),
        ("formData", form),
        ("downloadRequest", download),
        ("sourceElement", source),
    ];
    let flags = match !is_traversal || is_top && is_same && is_free {
        true => flag::CANCELABLE,
        false => 0,
    };
    let home = Home::NavigateEvent;
    let event = event::create(s.interpreter, s.mem, home, "navigate", flags, &given);
    event::put_behind(s.mem, event, home, Value::handle::<{ tag::STATE }, _>(r));
    event
}

/// Takes the tracker of a traversal to the entry out of the upcoming ones.
fn takes(mem: &mut Mem, api: Ref<Api>, entry: Value) -> Value {
    let all: Vec<Value> = mem.get(api).upcoming.iter(mem).collect();
    let is_its = |of: &Value| cell(mem, *of, track::STAY) == entry;
    let found = all.iter().copied().find(is_its);
    let rest = all.into_iter().filter(|of| Some(*of) != found);
    let rest: Vec<Value> = rest.collect();
    let rest = List::default().extend(mem, rest);
    mem.edit(api).upcoming = rest;
    found.unwrap_or(Value::HOLE)
}

/// The entry that a traversal was to go to is gone, or is the active one already.
pub fn refuses(s: &mut Step<'_, '_>, entry: Ref<Stay>) -> Next {
    let api = api(s.interpreter, s.mem);
    let entry = Value::handle::<{ tag::STATE }, _>(entry);
    let tracker = takes(s.mem, api, entry);
    let error = error(s.interpreter, s.mem, "InvalidStateError", "Invalid key");
    fails(s.interpreter, s.mem, tracker, error);
    Next::Return(Value::UNDEFINED)
}

/// The places of what a NavigationTransition has.
mod transit {
    pub const KIND: u32 = 0;
    pub const FROM: u32 = 1;
    pub const TO: u32 = 2;
    pub const COMMITTED: u32 = 3;
    pub const FINISHED: u32 = 4;
}

fn transits(s: &mut Step<'_, '_>, api: Ref<Api>, r: Ref<Trip>) {
    let event = s.mem.get(r).event.as_object().expect("it has one");
    let part = |name| event::member(s.mem, event, Home::NavigateEvent, name);
    let (kind, to) = (part("navigationType"), part("destination"));
    let from = history::current(s.interpreter, s.mem);
    let from = object_of(s.interpreter, s.mem, from);
    let promises = [(); 2].map(|()| s.interpreter.new_promise(s.mem));
    for promise in promises {
        s.interpreter.be_quiet(s.mem, promise);
    }
    let state = row(s.mem, [kind, from, to, promises[0], promises[1]]);
    let home = Home::NavigationTransition;
    let transition = platform::make(s.interpreter, s.mem, home, state);
    s.mem.edit(api).transition = Value::object(transition);
}

/// The promise of the transition that is under way, if one is.
fn transition(mem: &Mem, api: Ref<Api>, at: u32) -> Option<Value> {
    let r = mem.get(api).transition.as_object()?;
    Some(cell(mem, platform::state(mem, r), at))
        .filter(|promise| promise::is_pending(mem, *promise))
}

/// "Commit a navigate event", and for each navigation that stays in the document "update the navigation API entries for a same-document
/// navigation" and "navigate event intercept commit handler steps". `A`: its `Trip`. `B`: true where no script waits below.
pub fn commits(s: &mut Step<'_, '_>) -> Next {
    /// The classic state as scripts get it, the address before, and the entry before.
    const GIVEN: usize = OWN;
    const BEFORE: usize = OWN + 1;
    const FROM: usize = OWN + 2;
    /// The objects of the entries that are gone, and how many were told.
    const GONE: usize = OWN + 3;
    const DONE: usize = OWN + 4;
    const PROMISES: usize = OWN + 5;
    const GOT: usize = OWN + 6;
    const CHANGES: i32 = 1;
    const TELLS: i32 = 2;
    const DISPOSES: i32 = 3;
    const CALLS: i32 = 4;
    const CALLED: i32 = 5;
    const THREW: i32 = 6;
    const ENDS: i32 = 7;
    const LAST: i32 = 8;
    let r = trip(s.at(A));
    let store = s.interpreter.store;
    let api = api(s.interpreter, s.mem).some();
    let api = api.filter(|_| s.mem.get(r).event != Value::HOLE);
    match s.stage() {
        0 => {
            let of = s.mem.get(r);
            if let Some(stay) = of.entry.as_handle::<{ tag::STATE }, Stay>() {
                let given = [history::classic(s.mem, stay), Value::int(0), Value::HOLE];
                return s.run(web(store).clone, given, GIVEN, CHANGES);
            }
            let given = match of.states[1] {
                // Chrome 159 leaves history.state as it is where a fragment takes the place of another.
                Value::HOLE if of.by == By::Fragment as u32 && of.kind == Kind::Replace as u32 => {
                    history::state(s.interpreter, s.mem)
                }
                Value::HOLE => Value::NULL,
                given => given,
            };
            s.give(GIVEN, given, CHANGES)
        }
        CHANGES => {
            let of = s.mem.get(r);
            let (kind, to, entry, how) = (of.kind, of.to, of.entry, of.how);
            let (tracker, kept) = (of.tracker, of.states[0]);
            if of.stage != stage::NONE {
                s.mem.edit(r).stage = stage::COMMITTED;
            }
            let before = window::visited_value(s.interpreter, s.mem, "location.href");
            s.set(BEFORE, before);
            let old = history::current(s.interpreter, s.mem);
            let from = match api {
                Some(_) => object_of(s.interpreter, s.mem, old),
                None => Value::HOLE,
            };
            s.set(FROM, from);
            let given = s.at(GIVEN);
            let gone = match entry.as_handle::<{ tag::STATE }, Stay>() {
                Some(stay) => {
                    history::goes_to(s.interpreter, s.mem, stay, given);
                    Vec::new()
                }
                None if kind == Kind::Reload as u32 => Vec::new(),
                None => {
                    let kept = if kept == Value::HOLE {
                        Value::NULL
                    } else {
                        kept
                    };
                    let replaces = kind == Kind::Replace as u32;
                    history::enter(s.interpreter, s.mem, to, [kept, given], replaces)
                }
            };
            let gone = gone.into_iter().map(|stay| s.mem.get(stay).object);
            let gone: Vec<Value> = gone.filter(|object| *object != Value::HOLE).collect();
            let gone = row(s.mem, gone);
            s.set(GONE, gone);
            s.set_number(DONE, 0.0);
            // "Notify about the committed-to entry".
            if tracker != Value::HOLE {
                let new = history::current(s.interpreter, s.mem);
                let object = object_of(s.interpreter, s.mem, new);
                let state = cell(s.mem, tracker, track::STATE);
                if state != Value::HOLE {
                    s.mem.edit(new).kept = state;
                }
                set_cell(s.mem, tracker, track::ENTRY, object);
                let promise = cell(s.mem, tracker, track::COMMITTED);
                if promise::is_pending(s.mem, promise) {
                    s.interpreter.fulfil(s.mem, promise, object);
                }
            }
            s.run(web(store).entered, [how], GOT, TELLS)
        }
        TELLS => {
            let Some(api) = api else {
                return s.to(ENDS);
            };
            let kind = KINDS[s.mem.get(r).kind as usize];
            changes(
                s,
                api,
                Value::name(store.name(kind).0),
                FROM,
                (GOT, DISPOSES),
            )
        }
        DISPOSES => {
            let done = s.number(DONE);
            let gone = s.mem.get(s.row(GONE)).cells.get(s.mem, done as u32);
            let Some(gone) = gone else {
                let promises = row(s.mem, []);
                s.set(PROMISES, promises);
                // Before the handlers run, as in Chrome 159.
                let api = api.expect("it has an event");
                if let Some(promise) = transition(s.mem, api, transit::COMMITTED) {
                    s.interpreter.fulfil(s.mem, promise, Value::UNDEFINED);
                }
                return s.to(CALLS);
            };
            s.set_number(DONE, done + 1.0);
            let new = event::create(s.interpreter, s.mem, Home::Event, "dispose", 0, &[]);
            let given = [Value::object(new), gone, Value::int(0)];
            s.run(web(store).dispatch, given, GOT, DISPOSES)
        }
        CALLS => {
            s.catch_no_more();
            let handlers = *s.mem.get(r).handlers;
            let done = s.mem.get(s.row(PROMISES)).cells.len();
            if let Some(handler) = handlers.get(s.mem, done) {
                s.catch_at(THREW);
                return s.call(handler, Value::UNDEFINED, &[], GOT, CALLED);
            }
            let given = s.mem.get(s.row(PROMISES)).cells.iter(s.mem).collect();
            waits(s, r, given, false);
            s.to(ENDS)
        }
        stage @ (CALLED | THREW) => called(s, (GOT, PROMISES), stage == THREW, CALLS),
        // No script waits: the jobs of what has just run come first.
        ENDS if s.at(B) == Value::TRUE => s.run(web(store).checkpoint, [], GOT, LAST),
        _ => {
            let of = s.mem.get(r);
            let why = match of.stage {
                stage::NONE if of.by == By::Fragment as u32 => Why::Navigates,
                stage::NONE => Why::Traverses,
                _ => Why::Waits,
            };
            if of.by != By::Fragment as u32 && of.by != By::Traversal as u32 {
                return Next::Return(Value::UNDEFINED);
            }
            let outside = if s.at(B) == Value::TRUE { OUTSIDE } else { 0 };
            let before = s.at(BEFORE);
            let state = match of.by == By::Traversal as u32 {
                true => s.at(GIVEN),
                false => Value::NULL,
            };
            history::tell(s, state, before, outside, why)
        }
    }
}

/// Fires `currententrychange`, from the entry in the cell.
fn changes(
    s: &mut Step<'_, '_>,
    api: Ref<Api>,
    kind: Value,
    from: usize,
    (into, then): (usize, i32),
) -> Next {
    let given = [("navigationType", kind), ("from", s.at(from))];
    let home = Home::NavigationCurrentEntryChangeEvent;
    let name = "currententrychange";
    let new = event::create(s.interpreter, s.mem, home, name, 0, &given);
    let given = [Value::object(new), s.mem.get(api).object, Value::int(0)];
    s.run(web(s.interpreter.store).dispatch, given, into, then)
}

/// All that a navigation waited for came, or with false in `B` something failed for the reason in `C`: "finish" its event, and tell of it.
/// `A`: its `Trip`.
pub fn finishes(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const FOCUSES: i32 = 1;
    const SCROLLS: i32 = 2;
    const TELLS: i32 = 3;
    const LAST: i32 = 4;
    let r = trip(s.at(A));
    let store = s.interpreter.store;
    let api = api(s.interpreter, s.mem);
    let did = s.at(B) != Value::FALSE;
    match s.stage() {
        0 => {
            if did {
                s.mem.edit(api).event = Value::HOLE;
            }
            let of = s.mem.get(r);
            if !matches!(of.stage, stage::COMMITTED | stage::SCROLLED) {
                return s.to(TELLS);
            }
            // "Potentially reset the focus".
            let keeps = of.keeps_focus != 0;
            let has_moved = std::mem::take(&mut s.mem.edit(api).focus_moved) != 0;
            if keeps || has_moved {
                return s.to(SCROLLS);
            }
            let document = Value::object(window::document(s.interpreter, s.mem));
            let given = [document, Value::int(focus::BELOW_BY_ATTRIBUTE)];
            s.run(web(store).area, given, GOT, FOCUSES)
        }
        FOCUSES => {
            let to = match s.at(GOT) {
                Value::NULL => Value::HOLE,
                found => found,
            };
            s.run(web(store).refocus, [to, Value::int(0)], GOT, SCROLLS)
        }
        SCROLLS => {
            let of = s.mem.get(r);
            let scrolls = did && of.stage == stage::COMMITTED && of.keeps_place == 0;
            s.mem.edit(r).stage = stage::FINISHED;
            match scrolls {
                true => s.run(web(store).applied, places(s.mem, r), GOT, TELLS),
                false => s.to(TELLS),
            }
        }
        TELLS => {
            if !did {
                return s.run_last(web(store).aborts, [s.at(C)]);
            }
            let tracker = s.mem.get(r).tracker;
            if tracker != Value::HOLE {
                let entry = cell(s.mem, tracker, track::ENTRY);
                let promise = cell(s.mem, tracker, track::FINISHED);
                if promise::is_pending(s.mem, promise) {
                    s.interpreter.fulfil(s.mem, promise, entry);
                }
                if s.mem.get(api).tracker == tracker {
                    s.mem.edit(api).tracker = Value::HOLE;
                }
            }
            let new = event::create(s.interpreter, s.mem, Home::Event, "navigatesuccess", 0, &[]);
            let given = [Value::object(new), s.mem.get(api).object, Value::int(0)];
            s.run(web(store).dispatch, given, GOT, LAST)
        }
        _ => {
            if let Some(promise) = transition(s.mem, api, transit::FINISHED) {
                s.interpreter.fulfil(s.mem, promise, Value::UNDEFINED);
            }
            s.mem.edit(api).transition = Value::NULL;
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// "Process scroll behavior": what `applied` is asked for it.
fn places(mem: &Mem, r: Ref<Trip>) -> [Value; 3] {
    let is_traversal = mem.get(r).kind == Kind::Traverse as u32;
    let why = if is_traversal {
        Why::Traverses
    } else {
        Why::Arrives
    };
    [Value::HOLE, Value::int(0), Value::int(why as i32)]
}

/// "Abort the ongoing navigation" for the reason in `A`, or for none that somebody gave.
pub fn aborts(s: &mut Step<'_, '_>) -> Next {
    const TRIP: usize = OWN;
    const GOT: usize = OWN + 1;
    const TELLS: i32 = 1;
    let store = s.interpreter.store;
    let api = api(s.interpreter, s.mem);
    match s.stage() {
        0 => {
            let Some(event) = s.mem.get(api).event.as_object() else {
                return Next::Return(Value::UNDEFINED);
            };
            let of = event::behind(s.mem, event, Home::NavigateEvent);
            s.set(TRIP, of);
            if s.at(A) == Value::HOLE {
                let why = "Navigation was aborted";
                let reason = error(s.interpreter, s.mem, "AbortError", why);
                s.set(A, reason);
            }
            let of = s.mem.edit(api);
            (of.event, of.focus_moved) = (Value::HOLE, 0);
            event::stops(s.mem, event);
            let given = [signal_of(s.mem, event), s.at(A)];
            s.run(web(store).abort, given, GOT, TELLS)
        }
        TELLS => {
            let (tracker, reason) = (s.mem.get(trip(s.at(TRIP))).tracker, s.at(A));
            fails(s.interpreter, s.mem, tracker, reason);
            if s.mem.get(api).tracker == tracker {
                s.mem.edit(api).tracker = Value::HOLE;
            }
            let is_exception = |r| platform::implements(store, s.mem, r, Home::DOMException);
            // Chrome 159 leaves out what the message of a DOMException is.
            let known = match reason.as_object().is_some_and(is_exception) {
                true => String::new(),
                false => exception::show(s, reason).unwrap_or("[object]".to_owned()),
            };
            let message = text::of_str(s.mem, &format!("Uncaught {known}"));
            let place = s.interpreter.thrown_place(s.mem, reason);
            let place = place.map_or_else(Default::default, |(place, _)| place);
            let address = text::of_str(s.mem, &place.address.unwrap_or_default());
            let given = [
                ("message", message),
                ("filename", address),
                ("lineno", Value::number(place.line.into())),
                ("colno", Value::number(place.column.into())),
                ("error", reason),
            ];
            let (home, flags) = (Home::ErrorEvent, flag::CANCELABLE);
            let new = event::create(s.interpreter, s.mem, home, "navigateerror", flags, &given);
            let given = [Value::object(new), s.mem.get(api).object, Value::int(0)];
            s.run(web(store).dispatch, given, GOT, TELLS + 1)
        }
        _ => {
            for at in [transit::COMMITTED, transit::FINISHED] {
                if let Some(promise) = transition(s.mem, api, at) {
                    s.interpreter.reject(s.mem, promise, s.frame[A]);
                }
            }
            s.mem.edit(api).transition = Value::NULL;
            Next::Return(Value::UNDEFINED)
        }
    }
}

pub const WINDOW: &[Built] = &[does("navigation", |call| {
    let past = history::past(call.interpreter, call.mem);
    if call.mem.get(past).api.is_none() {
        let (r, new) = call.mem.make::<Api>(0);
        (new.activation, new.transition) = (Value::HOLE, Value::NULL);
        (new.event, new.tracker) = (Value::HOLE, Value::HOLE);
        let state = Value::handle::<{ tag::STATE }, _>(r);
        let object = platform::make(call.interpreter, call.mem, Home::Navigation, state);
        call.mem.edit(r).object = Value::object(object);
        call.mem.edit(past).api = r;
    }
    Ok(call.mem.get(call.mem.get(past).api).object)
})];

fn own(call: &Call<'_, '_>) -> Ref<Api> {
    let state = platform::state(call.mem, call.this_node());
    let api = state.as_handle::<{ tag::STATE }, _>();
    api.expect("a Navigation has its state")
}

/// The entries that scripts see, and which of them is the active one.
fn list(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<(Vec<Ref<Stay>>, usize)> {
    (!is_off(interpreter, mem)).then(|| {
        let all = history::entries(interpreter, mem);
        (all, history::index(interpreter, mem))
    })
}

/// A NavigationResult of a tracker.
fn result(interpreter: &mut Interpreter<'_>, mem: &mut Mem, tracker: Value) -> Value {
    let [committed, finished] =
        [track::COMMITTED, track::FINISHED].map(|at| cell(mem, tracker, at));
    let parts = [("committed", committed), ("finished", finished)];
    browser::object(interpreter, mem, parts)
}

/// "Early error result".
fn refused(interpreter: &mut Interpreter<'_>, mem: &mut Mem, reason: Value) -> Value {
    let tracker = tracker(interpreter, mem, Value::UNDEFINED, Value::HOLE, Value::NULL);
    fails(interpreter, mem, tracker, reason);
    result(interpreter, mem, tracker)
}

fn tracker(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    info: Value,
    state: Value,
    stay: Value,
) -> Value {
    let promises = [(); 2].map(|()| interpreter.new_promise(mem));
    let info = if info == Value::HOLE {
        Value::UNDEFINED
    } else {
        info
    };
    let parts = [info, promises[0], promises[1], state, Value::HOLE, stay];
    row(mem, parts)
}

/// "Perform a navigation API traversal" to the entry at the place.
fn traverses(call: &mut Call<'_, '_>, to: Ref<Stay>, options: usize) -> Result<Value, Stop> {
    let stay = Value::handle::<{ tag::STATE }, _>(to);
    let api = own(call);
    if to == history::current(call.interpreter, call.mem) {
        let object = object_of(call.interpreter, call.mem, to);
        let tracker = tracker(call.interpreter, call.mem, Value::HOLE, Value::HOLE, stay);
        for at in [track::COMMITTED, track::FINISHED] {
            let promise = cell(call.mem, tracker, at);
            call.interpreter.fulfil(call.mem, promise, object);
        }
        return Ok(result(call.interpreter, call.mem, tracker));
    }
    let upcoming = *call.mem.get(api).upcoming;
    let is_its = |of: &Value| cell(call.mem, *of, track::STAY) == stay;
    let known = upcoming.iter(call.mem).find(is_its);
    if let Some(known) = known {
        return Ok(result(call.interpreter, call.mem, known));
    }
    let info = call.given_field(options, 0);
    let tracker = tracker(call.interpreter, call.mem, info, Value::HOLE, stay);
    call.interpreter
        .be_quiet(call.mem, cell(call.mem, tracker, track::FINISHED));
    let upcoming = std::mem::take(&mut call.mem.edit(api).upcoming).push(call.mem, tracker);
    call.mem.edit(api).upcoming = upcoming;
    let machine = web(call.interpreter.store).traverse;
    tasks::queue(call.interpreter, call.mem, machine, [stay, Value::FALSE]);
    Ok(result(call.interpreter, call.mem, tracker))
}

/// back() and forward().
fn beside(call: &mut Call<'_, '_>, is_back: bool) -> Result<Value, Stop> {
    let list = list(call.interpreter, call.mem);
    let found = list.and_then(|(all, at)| match is_back {
        true => at.checked_sub(1).map(|at| all[at]),
        false => all.get(at + 1).copied(),
    });
    match found {
        Some(to) => traverses(call, to, 0),
        None => {
            let why = if is_back {
                "Cannot go back"
            } else {
                "Cannot go forward"
            };
            let reason = error(call.interpreter, call.mem, "InvalidStateError", why);
            Ok(refused(call.interpreter, call.mem, reason))
        }
    }
}

pub const NAVIGATION: &[Built] = &[
    does("entries", |call| {
        let all = list(call.interpreter, call.mem).map_or(Vec::new(), |list| list.0);
        let all = all.into_iter();
        let all: Vec<Value> = all
            .map(|stay| object_of(call.interpreter, call.mem, stay))
            .collect();
        let all = List::default().extend(call.mem, all);
        Ok(call.interpreter.array(call.mem, all))
    }),
    does("currentEntry", |call| {
        if is_off(call.interpreter, call.mem) {
            return Ok(Value::NULL);
        }
        let current = history::current(call.interpreter, call.mem);
        Ok(object_of(call.interpreter, call.mem, current))
    }),
    does("canGoBack", |call| {
        let list = list(call.interpreter, call.mem);
        Ok(Value::boolean(list.is_some_and(|(_, at)| at > 0)))
    }),
    does("canGoForward", |call| {
        let list = list(call.interpreter, call.mem);
        let can = list.is_some_and(|(all, at)| at + 1 < all.len());
        Ok(Value::boolean(can))
    }),
    does("transition", |call| Ok(call.mem.get(own(call)).transition)),
    does("activation", |call| {
        let api = own(call);
        if is_off(call.interpreter, call.mem) {
            return Ok(Value::NULL);
        }
        if call.mem.get(api).activation == Value::HOLE {
            let past = call.mem.get(history::past(call.interpreter, call.mem));
            // The first document of a window takes the place of its `about:blank`.
            let kind = if past.before == 0 { "replace" } else { "push" };
            let kind = Value::name(call.store().name(kind).0);
            let (all, _) = list(call.interpreter, call.mem).expect("asked just now");
            let entry = object_of(call.interpreter, call.mem, all[0]);
            let state = row(call.mem, [Value::NULL, entry, kind]);
            let home = Home::NavigationActivation;
            let object = platform::make(call.interpreter, call.mem, home, state);
            call.mem.edit(api).activation = Value::object(object);
        }
        Ok(call.mem.get(api).activation)
    }),
    steps("updateCurrentEntry", 3, updates),
    steps("navigate", 3, navigate),
    steps("reload", 3, reload),
    does("traverseTo", |call| {
        let key = call.text_of(0).expect("a text").to_string();
        let all = list(call.interpreter, call.mem).map_or(Vec::new(), |list| list.0);
        let store = call.interpreter.store;
        let found = all.into_iter().find(|stay| {
            let own = Stay::name(call.interpreter, call.mem, *stay, false);
            text::whole(store, call.mem, own).to_string() == key
        });
        if let Some(to) = found {
            return traverses(call, to, 1);
        }
        let reason = error(
            call.interpreter,
            call.mem,
            "InvalidStateError",
            "Invalid key",
        );
        Ok(refused(call.interpreter, call.mem, reason))
    }),
    does("back", |call| beside(call, true)),
    does("forward", |call| beside(call, false)),
];

/// updateCurrentEntry ( options ).
fn updates(s: &mut Step<'_, '_>) -> Next {
    const KEPT: usize = OWN;
    const FROM: usize = OWN + 1;
    const GOT: usize = OWN + 2;
    match s.stage() {
        0 => {
            if is_off(s.interpreter, s.mem) {
                let why =
                    "updateCurrentEntry() cannot be called when navigation.currentEntry is null.";
                return exception::next(s, "InvalidStateError", why);
            }
            let state = s.given_field(0, 0);
            clone::run(s, state, Value::HOLE, KEPT, 1)
        }
        1 => {
            let current = history::current(s.interpreter, s.mem);
            s.mem.edit(current).kept = s.frame[KEPT];
            let from = object_of(s.interpreter, s.mem, current);
            s.set(FROM, from);
            let how = history::how_as(How::Replaced);
            s.run(web(s.interpreter.store).entered, [how], GOT, 2)
        }
        2 => {
            let api = api(s.interpreter, s.mem);
            changes(s, api, Value::NULL, FROM, (GOT, 3))
        }
        _ => Next::Return(Value::UNDEFINED),
    }
}

/// The cells of `navigate` and `reload`: the state as it is kept, the tracker, and what `goes` gave.
const KEPT: usize = OWN;
const TRACKER: usize = OWN + 1;
const GOT: usize = OWN + 2;
const COPIED: i32 = 1;
const WENT: i32 = 2;
const THREW: i32 = 3;

/// "StructuredSerializeForStorage" of a state that was given.
fn copies(s: &mut Step<'_, '_>, state: Value) -> Next {
    s.catch_at(THREW);
    clone::run(s, state, Value::HOLE, KEPT, COPIED)
}

/// Goes, and gives the promises of the tracker once the event was fired.
fn sets_out(
    s: &mut Step<'_, '_>,
    info: Value,
    make: impl FnOnce(&mut Step<'_, '_>) -> Going,
) -> Next {
    s.catch_no_more();
    let kept = s.at(KEPT);
    let tracker = tracker(s.interpreter, s.mem, info, kept, Value::NULL);
    s.interpreter
        .be_quiet(s.mem, cell(s.mem, tracker, track::FINISHED));
    s.set(TRACKER, tracker);
    let going = Going {
        kept,
        tracker,
        ..make(s)
    };
    let given = [going.kept(s.mem)];
    s.run(web(s.interpreter.store).goes, given, GOT, WENT)
}

/// What `navigate` and `reload` do behind that.
fn ends(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == WENT {
        let tracker = s.at(TRACKER);
        return Next::Return(result(s.interpreter, s.mem, tracker));
    }
    let reason = s.caught();
    s.catch_no_more();
    Next::Return(refused(s.interpreter, s.mem, reason))
}

/// navigate ( url, options ), whose members are `info`, `history` and `state`.
fn navigate(s: &mut Step<'_, '_>) -> Next {
    let store = s.interpreter.store;
    let document = window::document(s.interpreter, s.mem);
    let given = s.given(0);
    let found = address::resolve_in_utf_8(s.interpreter, s.mem, document, given);
    let refuses = |s: &mut Step<'_, '_>, name: &str, why: &str| {
        let reason = error(s.interpreter, s.mem, name, why);
        Next::Return(refused(s.interpreter, s.mem, reason))
    };
    match s.stage() {
        0 => {
            let Resolved::Is(to) = found else {
                let given = text::whole(store, s.mem, given);
                return refuses(s, "SyntaxError", &format!("Invalid URL '{given}'."));
            };
            let to = text::whole(store, s.mem, to).to_string();
            if to.starts_with("javascript:") {
                let why = "The javascript: protocol is not supported";
                return refuses(s, "NotSupportedError", why);
            }
            match s.given_field(1, 2) {
                Value::HOLE => s.give(KEPT, Value::UNDEFINED, COPIED),
                state => copies(s, state),
            }
        }
        COPIED => {
            let Resolved::Is(to) = found else {
                unreachable!("it was resolved before");
            };
            let word = text::whole(store, s.mem, s.given_field(1, 1)).to_string();
            let info = s.given_field(1, 0);
            sets_out(s, info, |s| {
                let is_early = word == "auto" && !tasks::is_loaded(s.interpreter, s.mem);
                let aim = Aim {
                    replaces: word == "replace" || is_early,
                    ..Aim::default()
                };
                let going = Going::by(s, to, aim, s.interpreter.realm);
                match &word[..] {
                    "push" => going.pushes(s),
                    _ => going,
                }
            })
        }
        _ => ends(s),
    }
}

impl Going {
    /// The same behind the entry that is, whatever its address.
    fn pushes(self, s: &mut Step<'_, '_>) -> Going {
        if let Some(r) = self.request.as_handle::<{ tag::STATE }, _>() {
            Aim::default().give(s.interpreter.store, s.mem, r);
        }
        Going {
            kind: Kind::Push,
            how: history::how_as(How::Pushed),
            ..self
        }
    }
}

/// reload ( options ), whose members are `info` and `state`.
fn reload(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => match s.given_field(0, 1) {
            Value::HOLE => {
                let kept = s.mem.get(history::current(s.interpreter, s.mem)).kept;
                s.give(KEPT, kept, COPIED)
            }
            state => copies(s, state),
        },
        COPIED => {
            let info = s.given_field(0, 0);
            sets_out(s, info, |s| {
                let to = s.mem.get(history::current(s.interpreter, s.mem)).address;
                Going::new(Kind::Reload, to, By::Reload)
            })
        }
        _ => ends(s),
    }
}

/// The entry that a NavigationHistoryEntry stands for.
fn stay_of(mem: &Mem, r: Ref<Object>) -> Ref<Stay> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, _>();
    state.expect("an entry has its state")
}

/// The place of the entry among those that scripts see, or -1.
fn place(call: &Call<'_, '_>, r: Ref<Stay>) -> Value {
    let list = list(call.interpreter, call.mem);
    let at = list.and_then(|(all, _)| all.iter().position(|of| *of == r));
    Value::int(at.map_or(-1, |at| at as i32))
}

pub const ENTRY: &[Built] = &[
    does("url", |call| {
        Ok(call.mem.get(stay_of(call.mem, call.this_node())).address)
    }),
    does("key", |call| {
        let r = stay_of(call.mem, call.this_node());
        Ok(Stay::name(call.interpreter, call.mem, r, false))
    }),
    does("id", |call| {
        let r = stay_of(call.mem, call.this_node());
        Ok(Stay::name(call.interpreter, call.mem, r, true))
    }),
    does("index", |call| {
        Ok(place(call, stay_of(call.mem, call.this_node())))
    }),
    does("sameDocument", |_| Ok(Value::TRUE)),
    steps("getState", 0, |s| {
        let kept = s.mem.get(stay_of(s.mem, s.this_node())).kept;
        gives(s, kept)
    }),
];

/// A copy of a state for the script.
fn gives(s: &mut Step<'_, '_>, kept: Value) -> Next {
    let given = [kept, Value::int(0), Value::HOLE];
    s.run_last(web(s.interpreter.store).clone, given)
}

/// A part of what the object keeps in a row.
fn part<const AT: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let state = platform::state(call.mem, call.this_node());
    Ok(cell(call.mem, state, AT))
}

pub const TRANSITION: &[Built] = &[
    does("navigationType", part::<{ transit::KIND }>),
    does("from", part::<{ transit::FROM }>),
    does("to", part::<{ transit::TO }>),
    does("committed", part::<{ transit::COMMITTED }>),
    does("finished", part::<{ transit::FINISHED }>),
];

pub const ACTIVATION: &[Built] = &[
    does("from", part::<0>),
    does("entry", part::<1>),
    does("navigationType", part::<2>),
];

/// The entry of a NavigationDestination, if it has one.
fn there(call: &Call<'_, '_>) -> Option<Ref<Stay>> {
    let state = platform::state(call.mem, call.this_node());
    let entry = cell(call.mem, state, 1).as_object()?;
    Some(stay_of(call.mem, entry))
}

pub const DESTINATION: &[Built] = &[
    does("url", part::<0>),
    does("key", |call| {
        Ok(match there(call) {
            Some(r) => Stay::name(call.interpreter, call.mem, r, false),
            None => Value::name(call.store().name("").0),
        })
    }),
    does("id", |call| {
        Ok(match there(call) {
            Some(r) => Stay::name(call.interpreter, call.mem, r, true),
            None => Value::name(call.store().name("").0),
        })
    }),
    does("index", |call| {
        Ok(there(call).map_or(Value::int(-1), |r| place(call, r)))
    }),
    does("sameDocument", part::<3>),
    steps("getState", 0, |s| {
        let state = platform::state(s.mem, s.this_node());
        gives(s, cell(s.mem, state, 2))
    }),
];

/// "Perform shared checks" for a member of the event, and its `Trip`.
fn checks(call: &mut Call<'_, '_>, event: Ref<Object>, name: &str) -> Result<Ref<Trip>, Stop> {
    let flags = event::flags(call.mem, event);
    if flags & flag::TRUSTED == 0 {
        let why = format!("{name}() may only be called on a trusted event.");
        return Err(exception::throw(call, "SecurityError", &why));
    }
    if flags & flag::CANCELED != 0 {
        let why = format!("{name}() may not be called if the event has been canceled.");
        return Err(exception::throw(call, "InvalidStateError", &why));
    }
    Ok(trip(event::behind(call.mem, event, Home::NavigateEvent)))
}

/// intercept ( options ), whose members are `focusReset`, `handler`, `precommitHandler` and `scroll`.
fn intercept(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let event = call.this_node();
    let r = checks(call, event, "intercept")?;
    let part = |name| event::member(call.mem, event, Home::NavigateEvent, name);
    if part("canIntercept") != Value::TRUE {
        let store = call.interpreter.store;
        let [to, from] = [
            call.mem.get(r).to,
            window::visited_value(call.interpreter, call.mem, "location.href"),
        ];
        let [to, from] = [to, from].map(|v| text::whole(store, call.mem, v));
        let origin = window::origin(call.interpreter, call.mem);
        let origin = text::whole(store, call.mem, origin);
        let why = format!(
            "A navigation with URL '{to}' cannot be intercepted by in a window with origin '{origin}' and URL '{from}'."
        );
        return Err(exception::throw(call, "SecurityError", &why));
    }
    let flags = event::flags(call.mem, event);
    if flags & flag::DISPATCHED == 0 {
        let why = "intercept() may only be called while the navigate event is being dispatched.";
        return Err(exception::throw(call, "InvalidStateError", why));
    }
    let [focus, handler, first, scroll] = [0, 1, 2, 3].map(|i| call.given_field(0, i));
    if first != Value::HOLE {
        if flags & flag::CANCELABLE == 0 {
            let why = "intercept() may only be called with a precommitHandler when the navigate event is cancelable.";
            return Err(exception::throw(call, "InvalidStateError", why));
        }
        let all = std::mem::take(&mut call.mem.edit(r).first).push(call.mem, first);
        call.mem.edit(r).first = all;
    }
    if handler != Value::HOLE {
        let all = std::mem::take(&mut call.mem.edit(r).handlers).push(call.mem, handler);
        call.mem.edit(r).handlers = all;
    }
    let manual = Value::name(call.store().name("manual").0);
    let of = call.mem.edit(r);
    of.stage = stage::INTERCEPTED;
    if focus != Value::HOLE {
        of.keeps_focus = u32::from(focus == manual);
    }
    if scroll != Value::HOLE {
        of.keeps_place = u32::from(scroll == manual);
    }
    Ok(Value::UNDEFINED)
}

pub const EVENT: &[Built] = &[
    does("intercept", intercept),
    does("scroll", |call| {
        let r = checks(call, call.this_node(), "scroll")?;
        let why = match call.mem.get(r).stage {
            stage::COMMITTED => {
                call.mem.edit(r).stage = stage::SCROLLED;
                let machine = web(call.interpreter.store).applied;
                let given = places(call.mem, r);
                return Err(Stop::Run(machine, renderer_js::machine::operands(given)));
            }
            stage::NONE | stage::INTERCEPTED => "scroll() may not be called before commit.",
            stage::SCROLLED => "scroll() already called",
            _ => "scroll() may not be called after transition completes",
        };
        Err(exception::throw(call, "InvalidStateError", why))
    }),
];

/// The navigation of a NavigationPrecommitController, as long as it is not committed.
fn awaited(call: &mut Call<'_, '_>, name: &str) -> Result<Ref<Trip>, Stop> {
    let r = trip(platform::state(call.mem, call.this_node()));
    let event = call.mem.get(r).event.as_object().expect("it has one");
    checks(call, event, name)?;
    if call.mem.get(r).stage != stage::INTERCEPTED {
        let why = format!("{name}() may only be called before the navigation is committed.");
        return Err(exception::throw(call, "InvalidStateError", &why));
    }
    Ok(r)
}

pub const CONTROLLER: &[Built] = &[
    does("addHandler", |call| {
        let (r, handler) = (awaited(call, "addHandler")?, call.given(0));
        let all = std::mem::take(&mut call.mem.edit(r).handlers).push(call.mem, handler);
        call.mem.edit(r).handlers = all;
        Ok(Value::UNDEFINED)
    }),
    steps("redirect", 1, redirect),
];

/// redirect ( url, options ), whose members are `info`, `history` and `state`.
fn redirect(s: &mut Step<'_, '_>) -> Next {
    let store = s.interpreter.store;
    let (this, callee) = (s.at(B), s.object(A));
    if s.stage() == 0 {
        let mut call = Call {
            interpreter: s.interpreter,
            mem: s.mem,
            this,
            arguments: &[],
            new_target: Value::UNDEFINED,
            callee,
            with: Value::HOLE,
        };
        let r = match awaited(&mut call, "redirect") {
            Ok(r) => r,
            Err(stop) => return crate::member::next(stop),
        };
        if s.mem.get(r).kind >= Kind::Reload as u32 {
            let why = "redirect() may only be called for push or replace navigations.";
            return exception::next(s, "InvalidStateError", why);
        }
        return match s.given_field(1, 2) {
            Value::HOLE => s.give(OWN, Value::HOLE, 1),
            state => clone::run(s, state, Value::HOLE, OWN, 1),
        };
    }
    let r = trip(platform::state(s.mem, s.this_node()));
    let (document, given) = (window::document(s.interpreter, s.mem), s.given(0));
    let Resolved::Is(to) = address::resolve_in_utf_8(s.interpreter, s.mem, document, given) else {
        let given = text::whole(store, s.mem, given);
        return exception::next(s, "SyntaxError", &format!("Invalid URL '{given}'."));
    };
    let from = history::now(s);
    let url = Url::parse(&text::whole(store, s.mem, to).to_string(), None);
    if !url.is_some_and(|url| history::may_become(&from, &url)) {
        let given = text::whole(store, s.mem, to);
        let why = format!("The navigation cannot be redirected to '{given}'.");
        return exception::next(s, "SecurityError", &why);
    }
    let event = s.mem.get(r).event.as_object().expect("it has one");
    let home = Home::NavigateEvent;
    let word = s.given_field(1, 1);
    for kind in [Kind::Push, Kind::Replace] {
        if word == Value::name(store.name(KINDS[kind as usize]).0) {
            let of = s.mem.edit(r);
            of.kind = kind as u32;
            of.how = history::how_as(How::of(kind == Kind::Replace));
            event::set_member(s.mem, event, home, "navigationType", word);
        }
    }
    let destination = event::member(s.mem, event, home, "destination");
    let destination = destination.as_object().expect("it has one");
    let destination = platform::state(s.mem, destination);
    let kept = s.at(OWN);
    if kept != Value::HOLE {
        set_cell(s.mem, destination, 2, kept);
        let tracker = s.mem.get(r).tracker;
        if tracker != Value::HOLE {
            set_cell(s.mem, tracker, track::STATE, kept);
        }
    }
    set_cell(s.mem, destination, 0, to);
    s.mem.edit(r).to = to;
    let info = s.given_field(1, 0);
    if info != Value::HOLE {
        event::set_member(s.mem, event, home, "info", info);
    }
    Next::Return(Value::UNDEFINED)
}
