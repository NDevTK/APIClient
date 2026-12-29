//! Performance Timeline §4 The PerformanceObserver interface.
//!
//! The types it knows are those that `performance` has entries of: a page asks for the list before it relies on another.

use crate::exception;
use crate::given::Given;
use crate::member::{Built, NEW, does, thread, web};
use crate::performance;
use crate::platform;
use crate::tasks;
use crate::vitals;
use crate::window;
use renderer_heap::{Cells, List, Mem, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Next, OWN, Step};
use renderer_js::object::{Class, ObjectValue, Row};
use renderer_js::property::Key;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{PLAIN, Store};
use renderer_js::text;

const TYPES: [&str; 11] = [
    "event",
    "first-input",
    "largest-contentful-paint",
    "layout-shift",
    "longtask",
    "mark",
    "measure",
    "navigation",
    "paint",
    "resource",
    "visibility-state",
];

/// The cells of an observer's `Row`.
const CALLBACK: u32 = 0;
/// "Observer type", a `Kind`.
const KIND: u32 = 1;
/// "Observer buffer", a `Row` of entries.
const BUFFER: u32 = 2;
/// The types of its "options list", a `Row` of names.
const WANTS: u32 = 3;
/// Whether it is among the registered ones, and "requires dropped entries".
const IS_REGISTERED: u32 = 4;
const TELLS_DROPPED: u32 = 5;
/// How long an event took of those that it wants, in milliseconds: Event Timing §4.8.
const THRESHOLD: u32 = 6;

/// That where nothing says another.
pub const EVENT_THRESHOLD: f64 = 104.0;

/// "Observer type".
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Kind {
    Undefined = 0,
    Single,
    Multiple,
}

fn cells(mem: &Mem, observer: Value) -> Cells<Value> {
    let observer = observer.as_object().expect("an observer is an object");
    *mem.get(Row::at(platform::state(mem, observer))).cells
}

fn cell(mem: &Mem, observer: Value, i: u32) -> Value {
    cells(mem, observer).get(mem, i).expect("each of its cells")
}

fn set(mem: &mut Mem, observer: Value, i: u32, v: Value) {
    cells(mem, observer).set(mem, i, v);
}

fn row(mem: &mut Mem, list: List<Value>) -> Value {
    Row::value(Row::of(mem, list))
}

pub const OBSERVER: &[Built] = &[
    does(NEW, |call| {
        let (buffer, wants) = (
            row(call.mem, List::default()),
            row(call.mem, List::default()),
        );
        let cells = [
            call.given(0),
            Value::int(Kind::Undefined as i32),
            buffer,
            wants,
            Value::FALSE,
            Value::FALSE,
            Value::number(EVENT_THRESHOLD),
        ];
        let cells = List::default().extend(call.mem, cells);
        let state = row(call.mem, cells);
        let r = platform::make(call.interpreter, call.mem, Home::PerformanceObserver, state);
        platform::made(call, r)
    }),
    does("observe", observe),
    does("disconnect", |call| {
        let (window, this) = (window::window(call.interpreter, call.mem), call.this);
        let mut left = all(call.mem, *call.mem.get(window).timeline);
        left.retain(|of| *of != this);
        let left = List::default().extend(call.mem, left);
        call.mem.edit(window).timeline = left;
        for cell in [BUFFER, WANTS] {
            let empty = row(call.mem, List::default());
            set(call.mem, this, cell, empty);
        }
        set(call.mem, this, IS_REGISTERED, Value::FALSE);
        Ok(Value::UNDEFINED)
    }),
    does("takeRecords", |call| {
        let taken = take(call.mem, call.this);
        Ok(call.interpreter.array(call.mem, taken))
    }),
    does("supportedEntryTypes", |call| {
        let global = call.interpreter.intrinsic(call.mem, Intrinsic::Global);
        let key = platform::own_name(call.store(), "supportedEntryTypes");
        if let Some(kept) = call.interpreter.own_name(call.mem, global, key) {
            return Ok(kept.value);
        }
        let names = TYPES.map(|name| Value::name(call.store().name(name).0));
        let names = List::default().extend(call.mem, names);
        let list = call.interpreter.array(call.mem, names);
        call.interpreter
            .restrict(call.mem, list.as_object().expect("an array"), true);
        platform::keep(call.interpreter, call.mem, global, key, list);
        Ok(list)
    }),
];

fn all(mem: &Mem, list: Cells<Value>) -> Vec<Value> {
    (0..list.len()).filter_map(|i| list.get(mem, i)).collect()
}

/// Takes what the observer's buffer has.
fn take(mem: &mut Mem, observer: Value) -> List<Value> {
    let buffer = Row::at(cell(mem, observer, BUFFER));
    std::mem::take(&mut mem.edit(buffer).cells)
}

fn is_known(store: &Store, mem: &Mem, name: Value) -> bool {
    let name = text::whole(store, mem, name).to_string();
    TYPES.contains(&&name[..])
}

/// observe ( options ), whose members lie in the order of their names.
fn observe(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (store, this) = (call.interpreter.store, call.this);
    let [buffered, threshold, many, one] = [0, 1, 2, 3].map(|i| call.given_field(0, i));
    let has = |v: Value| v != Value::HOLE;
    let refuse = |call: &mut Call<'_, '_>, why| {
        let web = web(store);
        let context = web.context_of(store, call.mem, call.callee);
        Err(call.type_error(&web.refusal(context, why)))
    };
    if !has(many) && !has(one) {
        return refuse(
            call,
            "An observe() call must include either entryTypes or type arguments.",
        );
    }
    if has(many) && has(one) {
        return refuse(
            call,
            "An observe() call must not include both entryTypes and type arguments.",
        );
    }
    let wanted = if has(many) {
        Kind::Multiple
    } else {
        Kind::Single
    };
    let known = cell(call.mem, this, KIND);
    if known != Value::int(Kind::Undefined as i32) && known != Value::int(wanted as i32) {
        let why = match wanted {
            Kind::Single => {
                "This observer has performed observe({entryTypes:...}, therefore it cannot perform observe({type:...})"
            }
            _ => {
                "This PerformanceObserver has performed observe({type:...}, therefore it cannot perform observe({entryTypes:...})"
            }
        };
        return Err(exception::throw(call, "InvalidModificationError", why));
    }
    set(call.mem, this, KIND, Value::int(wanted as i32));
    set(call.mem, this, TELLS_DROPPED, Value::TRUE);
    let given = if has(many) {
        let given = *call.mem.get(Row::at(many)).cells;
        all(call.mem, given)
    } else {
        vec![one]
    };
    let mut types: Vec<Value> = Vec::new();
    for name in given {
        if is_known(store, call.mem, name) {
            let name = store.intern(text::whole(store, call.mem, name));
            types.push(Value::name(name.0));
        }
    }
    if types.is_empty() {
        return Ok(Value::UNDEFINED);
    }
    let threshold = threshold.as_number().filter(|_| has(one));
    let threshold = threshold.map_or(EVENT_THRESHOLD, |least| least.max(16.0));
    if types.contains(&Value::name(store.name("event").0)) {
        set(call.mem, this, THRESHOLD, Value::number(threshold));
    }
    let wants = Row::at(cell(call.mem, this, WANTS));
    if has(many) {
        let types = List::default().extend(call.mem, types.iter().copied());
        call.mem.edit(wants).cells = types;
    } else if !all(call.mem, *call.mem.get(wants).cells).contains(&types[0]) {
        Row::push(call.mem, wants, types[0]);
    }
    if cell(call.mem, this, IS_REGISTERED) == Value::FALSE {
        set(call.mem, this, IS_REGISTERED, Value::TRUE);
        let window = window::window(call.interpreter, call.mem);
        let list = std::mem::take(&mut call.mem.edit(window).timeline).push(call.mem, this);
        call.mem.edit(window).timeline = list;
    }
    if has(one) && buffered == Value::TRUE {
        let entries = performance::of_kind(call, types[0]);
        let buffer = Row::at(cell(call.mem, this, BUFFER));
        for entry in entries {
            if is_wanted(store, call.mem, entry, threshold) {
                Row::push(call.mem, buffer, entry);
            }
        }
        queue(call.interpreter, call.mem, 0.0);
    }
    Ok(Value::UNDEFINED)
}

/// Whether nothing observes any.
pub fn is_empty(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    mem.get(window::window(interpreter, mem))
        .timeline
        .is_empty()
}

/// Event Timing §4.8 "should add PerformanceEventTiming".
pub fn is_wanted(store: &Store, mem: &Mem, entry: Value, threshold: f64) -> bool {
    let (kind, took) = performance::took(mem, entry);
    kind != Value::name(store.name("event").0) || took >= threshold
}

/// Whether who comes later may ask for entries of this type: the person's own page is watched from its first frame on, by a script that comes
/// late, and any other from when something observes them, since what it lays out for nobody is work. A document whose scripts do not run has none.
pub fn is_followed(interpreter: &mut Interpreter<'_>, mem: &Mem, name: &str) -> bool {
    if !renderer_dom::node::runs_scripts(mem, window::document(interpreter, mem)) {
        return false;
    }
    if thread(interpreter).has_person {
        return true;
    }
    let name = Value::name(interpreter.store.name(name).0);
    let window = window::window(interpreter, mem);
    let wants = |observer: Value| *mem.get(Row::at(cell(mem, observer, WANTS))).cells;
    let mut all = all(mem, *mem.get(window).timeline).into_iter();
    all.any(|observer| wants(observer).iter(mem).any(|of| of == name))
}

/// "Queue a PerformanceEntry" for those that observe entries of its type.
pub fn tell(interpreter: &Interpreter<'_>, mem: &mut Mem, entry: Value, kind: Value) {
    let window = window::window(interpreter, mem);
    let mut is_heard = false;
    for observer in all(mem, *mem.get(window).timeline) {
        let wants = *mem.get(Row::at(cell(mem, observer, WANTS))).cells;
        let threshold = cell(mem, observer, THRESHOLD).as_number();
        let threshold = threshold.expect("a number");
        let is_wanted = is_wanted(interpreter.store, mem, entry, threshold);
        if is_wanted && all(mem, wants).contains(&kind) {
            let buffer = Row::at(cell(mem, observer, BUFFER));
            Row::push(mem, buffer, entry);
            is_heard = true;
        }
    }
    if is_heard {
        // What was painted is told of once it is seen, so that no entry begins behind the clock of who hears of it. The time of a mark is any.
        let ahead = performance::start(mem, entry) - performance::now(interpreter, mem);
        let is_painted = ahead > 0.0 && ahead < 2.0 * performance::SEEN;
        queue(
            interpreter,
            mem,
            if is_painted { performance::SEEN } else { 0.0 },
        );
    }
}

/// "Queue the PerformanceObserver task", after so many milliseconds.
fn queue(interpreter: &Interpreter<'_>, mem: &mut Mem, delay: f64) {
    let window = window::window(interpreter, mem);
    if mem.get(window).timeline_is_queued == 0 {
        mem.edit(window).timeline_is_queued = 1;
        let machine = web(interpreter.store).observe;
        tasks::queue_later(interpreter, mem, machine, [], delay);
    }
}

/// The PerformanceObserver task: each observer's callback gets what its buffer has.
pub fn notify(s: &mut Step<'_, '_>) -> Next {
    /// The observers whose turn it is, how many had it, and what a callback gave.
    const ALL: usize = OWN;
    const DONE: usize = OWN + 1;
    const GOT: usize = OWN + 2;
    const TURN: i32 = 1;
    const THREW: i32 = 2;
    const RETURNED: i32 = 3;
    match s.stage() {
        0 => {
            let window = window::window(s.interpreter, s.mem);
            s.mem.edit(window).timeline_is_queued = 0;
            let list = all(s.mem, *s.mem.get(window).timeline);
            let list = List::default().extend(s.mem, list);
            let list = row(s.mem, list);
            s.set(ALL, list);
            s.set_number(DONE, 0.0);
            s.to(TURN)
        }
        TURN => {
            let (list, done) = (*s.mem.get(s.row(ALL)).cells, s.number(DONE));
            let Some(observer) = list.get(s.mem, done as u32) else {
                return Next::Return(Value::UNDEFINED);
            };
            s.set_number(DONE, done + 1.0);
            let entries = take(s.mem, observer);
            if entries.is_empty() {
                return Next::More;
            }
            let entries = row(s.mem, entries);
            let home = Home::PerformanceObserverEntryList;
            let entries = Value::object(platform::make(s.interpreter, s.mem, home, entries));
            let options = options(s, observer);
            let callback = cell(s.mem, observer, CALLBACK);
            s.catch_at(THREW);
            s.call(
                callback,
                observer,
                &[entries, observer, options],
                GOT,
                RETURNED,
            )
        }
        THREW => {
            let thrown = s.caught();
            s.run(web(s.interpreter.store).report, [thrown], GOT, RETURNED)
        }
        _ => {
            s.catch_no_more();
            s.run(web(s.interpreter.store).checkpoint, [], GOT, TURN)
        }
    }
}

/// The PerformanceObserverCallbackOptions: the first call since observe() says how many entries the buffers had no room for.
fn options(s: &mut Step<'_, '_>, observer: Value) -> Value {
    let above = s.interpreter.intrinsic(s.mem, Intrinsic::ObjectPrototype);
    let made = s.interpreter.object_of(s.mem, Class::Ordinary, above, &[]);
    if cell(s.mem, observer, TELLS_DROPPED) == Value::TRUE {
        set(s.mem, observer, TELLS_DROPPED, Value::FALSE);
        let name = s.interpreter.store.name("droppedEntriesCount");
        let wants = *s.mem.get(Row::at(cell(s.mem, observer, WANTS))).cells;
        let of = |v: Value| text::whole(s.interpreter.store, s.mem, v).to_string();
        let all = all(s.mem, wants).into_iter().map(of);
        let count = all
            .map(|name| vitals::dropped(s.interpreter, s.mem, &name))
            .sum();
        let (key, count) = (Key::Name(name), Value::number(count));
        s.interpreter.define_own(s.mem, made, key, count, PLAIN);
    }
    Value::object(made)
}
