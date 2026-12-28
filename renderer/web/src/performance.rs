//! High Resolution Time §8 The Performance interface, User Timing, and the times of a page's load as Navigation Timing has them.
//!
//! Residual. Not covered: the entries of the largest thing that was painted, of what moved, of events and of long tasks, which
//! `supportedEntryTypes` does not name. The next diffs build: each with what makes it. Absence shows as: a page that tells its server of its
//! first paint and of no largest one.

use crate::clone;
use crate::event_timing;
use crate::exception;
use crate::given::{Given, GivenText};
use crate::load_timing::{self, Part};
use crate::member::{Built, NEW, does, steps, to_json, web};
use crate::platform;
use crate::tasks;
use crate::timeline;
use crate::visibility;
use crate::vitals;
use crate::window;
use crate::worker;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::realm::Intrinsic;
use renderer_js::store::Name;
use renderer_js::text;

/// "Current high resolution time" in milliseconds.
pub fn now(interpreter: &Interpreter<'_>, mem: &mut Mem) -> f64 {
    let time = interpreter.clock(mem) - tasks::origin(interpreter, mem);
    coarse(interpreter, mem, time)
}

/// High Resolution Time §8.1 "coarsen time", of milliseconds: five microseconds where the page is isolated, and a hundred where it is not.
pub fn coarse(interpreter: &Interpreter<'_>, mem: &Mem, time: f64) -> f64 {
    let steps = match window::is_isolated(interpreter, mem) {
        true => 200.0,
        false => 10.0,
    };
    // What the numbers lose takes no step away.
    (time * steps + 1e-4).floor() / steps
}

pub const PERFORMANCE: &[Built] = &[
    does("now", |call| {
        Ok(Value::number(now(call.interpreter, call.mem)))
    }),
    does("timeOrigin", |call| {
        let origin = tasks::origin(call.interpreter, call.mem);
        Ok(Value::number(origin + call.interpreter.skew))
    }),
    does("timing", |call| {
        platform::same(call, "timing", Home::PerformanceTiming)
    }),
    steps("mark", 1, |s| mark(s, false)),
    steps("measure", 3, measure),
    does("clearResourceTimings", |call| {
        let this = call.this.as_object().expect("checked by who calls");
        let kind = Value::name(call.store().name("resource").0);
        let mut left = all(call.interpreter, call.mem, this);
        left.retain(|v| of_value(call.mem, *v)[KIND] != kind);
        let left = List::default().extend(call.mem, left);
        let buffer = buffer(call.interpreter, call.mem, this);
        call.mem.edit(buffer).cells = left;
        Ok(Value::UNDEFINED)
    }),
    does("setResourceTimingBufferSize", |call| {
        let this = call.this.as_object().expect("checked by who calls");
        let (key, most) = (platform::own_name(call.store(), MOST), call.given(0));
        platform::keep(call.interpreter, call.mem, this, key, most);
        Ok(Value::UNDEFINED)
    }),
    does("clearMarks", |call| clear(call, "mark")),
    does("clearMeasures", |call| clear(call, "measure")),
    ENTRIES[0],
    ENTRIES[1],
    ENTRIES[2],
];

/// What Performance has in common with PerformanceObserverEntryList: each has its entries as a `Row` for its state.
pub const ENTRIES: &[Built] = &[
    does("getEntries", |call| entries(call, |_, _| true)),
    does("getEntriesByType", |call| {
        let kind = call.name_of(0);
        entries(call, |_, entry| entry[KIND] == Value::name(kind.0))
    }),
    does("getEntriesByName", |call| {
        let (name, kind) = (call.name_of(0), call.given(1));
        let kind = (kind != Value::HOLE).then(|| Value::name(call.name_of(1).0));
        entries(call, |_, entry| {
            entry[NAME] == Value::name(name.0) && kind.is_none_or(|kind| entry[KIND] == kind)
        })
    }),
];

/// The cells of an entry's `Row`.
const NAME: usize = 0;
const KIND: usize = 1;
const START: usize = 2;
const DURATION: usize = 3;
const DETAIL: usize = 4;

fn entry(mem: &Mem, r: Ref<Object>) -> [Value; 5] {
    let cells = *mem.get(Row::at(platform::state(mem, r))).cells;
    std::array::from_fn(|i| cells.get(mem, i as u32).expect("each part of an entry"))
}

fn part(call: &mut Call<'_, '_>, i: usize) -> Result<Value, Stop> {
    let this = call.this.as_object().expect("checked by who calls");
    Ok(entry(call.mem, this)[i])
}

pub const ENTRY: &[Built] = &[
    does("name", |call| part(call, NAME)),
    does("entryType", |call| part(call, KIND)),
    does("startTime", |call| part(call, START)),
    does("duration", |call| part(call, DURATION)),
    // The number of the navigation that the entry came behind, of which each document here has one.
    does("navigationId", |call| {
        let origin = tasks::origin(call.interpreter, call.mem);
        Ok(Value::number(100.0 + (origin % 9900.0).floor()))
    }),
    does("toJSON", to_json),
];

pub const MARK: &[Built] = &[
    steps(NEW, 1, |s| mark(s, true)),
    does("detail", |call| part(call, DETAIL)),
];

pub const MEASURE: &[Built] = &[does("detail", |call| part(call, DETAIL))];

/// The page's Performance object's list of entries, in the order they were made: first those that a window has from the beginning on.
fn buffer(interpreter: &mut Interpreter<'_>, mem: &mut Mem, performance: Ref<Object>) -> Ref<Row> {
    let state = platform::state(mem, performance);
    if state != Value::HOLE {
        return Row::at(state);
    }
    let mut first = Vec::new();
    if worker::of_realm(mem, interpreter.realm).is_none() {
        first.push(load_timing::entry(interpreter, mem));
        first.push(seen(interpreter, mem, 0.0));
    }
    let first = List::default().extend(mem, first);
    let row = Row::of(mem, first);
    platform::set(mem, performance, Home::Performance, Row::value(row));
    row
}

/// That of the realm that runs.
fn own(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Ref<Object> {
    let global = interpreter.intrinsic(mem, Intrinsic::Global);
    let home = Home::Performance;
    let own = platform::same_of(interpreter, mem, global, "performance", home);
    own.as_object().expect("made as one")
}

/// Page Visibility Level 2 §4.6.1 The VisibilityStateEntry interface, of the state now.
fn seen(interpreter: &mut Interpreter<'_>, mem: &mut Mem, start: f64) -> Value {
    let name = match visibility::is_hidden(interpreter, mem) {
        true => "hidden",
        false => "visible",
    };
    let parts = [name, "visibility-state"].map(|of| Value::name(interpreter.store.name(of).0));
    let parts = [
        parts[0],
        parts[1],
        Value::number(start),
        Value::int(0),
        Value::HOLE,
    ];
    make(interpreter, mem, Home::VisibilityStateEntry, parts)
}

/// The document is another's to see from now on, or nobody's: `shifts` says so to the window.
pub fn shifts(interpreter: &mut Interpreter<'_>, mem: &mut Mem, shifts: impl FnOnce(&mut Mem)) {
    // The entry of the state before is the first that the buffer has.
    let performance = own(interpreter, mem);
    buffer(interpreter, mem, performance);
    shifts(mem);
    if visibility::is_hidden(interpreter, mem) {
        event_timing::resets(interpreter, mem);
    }
    let now = now(interpreter, mem);
    let entry = seen(interpreter, mem, now);
    add(interpreter, mem, performance, entry);
}

/// The keys under which a Performance object has its "resource timing buffer size limit" where a script set one, and, while the event of a full
/// buffer is to come, its "resource timing secondary buffer" as a `Row`.
const MOST: &str = "resource limit";
const SECOND: &str = "resource overflow";

/// Whether it has as many entries of what the page loaded as it may.
fn is_full(interpreter: &mut Interpreter<'_>, mem: &mut Mem, performance: Ref<Object>) -> bool {
    let key = platform::own_name(interpreter.store, MOST);
    let most = interpreter.own_name(mem, performance, key);
    let most = most.map_or(250.0, |of| of.value.as_number().expect("a number"));
    let kind = Value::name(interpreter.store.name("resource").0);
    let all = all(interpreter, mem, performance);
    let count = all
        .iter()
        .filter(|v| of_value(mem, **v)[KIND] == kind)
        .count();
    count as f64 >= most
}

fn second(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    performance: Ref<Object>,
) -> Option<Ref<Row>> {
    let key = platform::own_name(interpreter.store, SECOND);
    let kept = interpreter.own_name(mem, performance, key)?.value;
    (kept != Value::NULL).then(|| Row::at(kept))
}

/// Resource Timing §4.4 "add a PerformanceResourceTiming entry", which who observes them hears of at once.
pub fn loads(interpreter: &mut Interpreter<'_>, mem: &mut Mem, entry: Value) {
    let performance = own(interpreter, mem);
    let kind = of_value(mem, entry)[KIND];
    timeline::tell(interpreter, mem, entry, kind);
    if let Some(second) = second(interpreter, mem, performance) {
        return Row::push(mem, second, entry);
    }
    if !is_full(interpreter, mem, performance) {
        let buffer = buffer(interpreter, mem, performance);
        return Row::push(mem, buffer, entry);
    }
    let second = List::default().extend(mem, [entry]);
    let second = Row::value(Row::of(mem, second));
    let key = platform::own_name(interpreter.store, SECOND);
    platform::keep(interpreter, mem, performance, key, second);
    let machine = web(interpreter.store).buffer_full;
    tasks::queue(interpreter, mem, machine, [Value::object(performance)]);
}

/// The task that fires `resourcetimingbufferfull` at the Performance object in `A` while a script makes room for what waits: Resource Timing
/// §4.4 "fire a buffer full event". What finds none then is dropped.
pub fn full(s: &mut Step<'_, '_>) -> Next {
    /// How many waited before the event, and what that gave.
    const BEFORE: usize = OWN;
    const GOT: usize = OWN + 1;
    let performance = s.object(A);
    let waiting = second(s.interpreter, s.mem, performance).expect("the task has it");
    let mut waits: Vec<Value> = s.mem.get(waiting).cells.iter(s.mem).collect();
    if s.stage() == 0 {
        s.set_number(BEFORE, waits.len() as f64);
        if is_full(s.interpreter, s.mem, performance) {
            let kind = Value::name(s.interpreter.store.name("resourcetimingbufferfull").0);
            let given = [Value::object(performance), kind];
            return s.run(web(s.interpreter.store).fire, given, GOT, 1);
        }
    }
    waits.reverse();
    while !waits.is_empty() && !is_full(s.interpreter, s.mem, performance) {
        let next = waits.pop().expect("just seen");
        let buffer = buffer(s.interpreter, s.mem, performance);
        Row::push(s.mem, buffer, next);
    }
    if waits.is_empty() || waits.len() as f64 >= s.number(BEFORE) {
        let key = platform::own_name(s.interpreter.store, SECOND);
        platform::keep(s.interpreter, s.mem, performance, key, Value::NULL);
        return Next::Return(Value::UNDEFINED);
    }
    waits.reverse();
    let waits = List::default().extend(s.mem, waits);
    s.mem.edit(waiting).cells = waits;
    s.to(0)
}

/// How much later than it is painted a picture is seen, in milliseconds.
pub const SEEN: f64 = 0.1;

/// Paint Timing §4.1 "report paint timing".
pub fn paints(interpreter: &mut Interpreter<'_>, mem: &mut Mem, name: &str) {
    let [name, kind] = [name, "paint"].map(|of| Value::name(interpreter.store.name(of).0));
    let seen = Value::number(seen_now(interpreter, mem));
    let parts = [name, kind, seen, Value::int(0), Value::HOLE];
    let entry = make(interpreter, mem, Home::PerformancePaintTiming, parts);
    let performance = own(interpreter, mem);
    add(interpreter, mem, performance, entry);
}

/// The load of the document is over, which who observes navigations hears.
pub fn is_loaded(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    if timeline::is_empty(interpreter, mem) {
        return;
    }
    let performance = own(interpreter, mem);
    let entry = all(interpreter, mem, performance)[0];
    let kind = of_value(mem, entry)[KIND];
    timeline::tell(interpreter, mem, entry, kind);
}

fn all(interpreter: &mut Interpreter<'_>, mem: &mut Mem, performance: Ref<Object>) -> Vec<Value> {
    let buffer = buffer(interpreter, mem, performance);
    let cells = *mem.get(buffer).cells;
    (0..cells.len()).filter_map(|i| cells.get(mem, i)).collect()
}

fn of_value(mem: &Mem, v: Value) -> [Value; 5] {
    entry(mem, v.as_object().expect("an entry is an object"))
}

fn sort(mem: &Mem, entries: &mut [Value]) {
    let start = |v: &Value| of_value(mem, *v)[START].as_number().expect("a time");
    entries.sort_by(|a, b| start(a).total_cmp(&start(b)));
}

/// Performance Timeline "filter buffer map by name and type": those that fit, by their start.
fn entries(
    call: &mut Call<'_, '_>,
    fits: impl Fn(&Mem, &[Value; 5]) -> bool,
) -> Result<Value, Stop> {
    let this = call.this.as_object().expect("checked by who calls");
    let mut found = all(call.interpreter, call.mem, this);
    found.retain(|v| fits(call.mem, &of_value(call.mem, *v)));
    sort(call.mem, &mut found);
    let found = List::default().extend(call.mem, found);
    Ok(call.interpreter.array(call.mem, found))
}

fn clear(call: &mut Call<'_, '_>, kind: &str) -> Result<Value, Stop> {
    let this = call.this.as_object().expect("checked by who calls");
    let kind = Value::name(call.store().name(kind).0);
    let name = (call.given(0) != Value::HOLE).then(|| Value::name(call.name_of(0).0));
    let mut left = all(call.interpreter, call.mem, this);
    left.retain(|v| {
        let entry = of_value(call.mem, *v);
        entry[KIND] != kind || name.is_some_and(|name| entry[NAME] != name)
    });
    let left = List::default().extend(call.mem, left);
    let buffer = buffer(call.interpreter, call.mem, this);
    call.mem.edit(buffer).cells = left;
    Ok(Value::UNDEFINED)
}

fn name(s: &Step<'_, '_>, v: Value) -> Name {
    let store = s.interpreter.store;
    store.intern(text::whole(store, s.mem, v))
}

fn make(interpreter: &mut Interpreter<'_>, mem: &mut Mem, home: Home, parts: [Value; 5]) -> Value {
    let state = List::default().extend(mem, parts);
    let state = Row::value(Row::of(mem, state));
    Value::object(platform::make(interpreter, mem, home, state))
}

fn add(interpreter: &mut Interpreter<'_>, mem: &mut Mem, performance: Ref<Object>, made: Value) {
    let buffer = buffer(interpreter, mem, performance);
    Row::push(mem, buffer, made);
    let kind = of_value(mem, made)[KIND];
    timeline::tell(interpreter, mem, made, kind);
}

/// Adds an entry that was made elsewhere.
pub fn tells(interpreter: &mut Interpreter<'_>, mem: &mut Mem, entry: Value) {
    let performance = own(interpreter, mem);
    add(interpreter, mem, performance, entry);
}

/// The type of an entry, and how long what it is of took.
pub fn took(mem: &Mem, v: Value) -> (Value, f64) {
    let [_, kind, _, took, _] = of_value(mem, v);
    (kind, took.as_number().expect("a length of time"))
}

pub fn start(mem: &Mem, v: Value) -> f64 {
    of_value(mem, v)[START].as_number().expect("a time")
}

/// When what is painted now is seen.
pub fn seen_now(interpreter: &Interpreter<'_>, mem: &mut Mem) -> f64 {
    let seen = now(interpreter, mem) + SEEN;
    coarse(interpreter, mem, seen)
}

/// The page's entries of a type, by their start.
pub fn of_kind(call: &mut Call<'_, '_>, kind: Value) -> Vec<Value> {
    let name = text::whole(call.store(), call.mem, kind).to_string();
    if let Some(kept) = vitals::kept(call.interpreter, call.mem, &name) {
        return kept;
    }
    let performance = own(call.interpreter, call.mem);
    let mut all = all(call.interpreter, call.mem, performance);
    all.retain(|v| of_value(call.mem, *v)[KIND] == kind);
    sort(call.mem, &mut all);
    all
}

/// The copy of the detail in the cell, or null for none.
fn copied(s: &mut Step<'_, '_>, detail: Value, into: usize, then: i32) -> Next {
    match detail {
        Value::HOLE | Value::UNDEFINED | Value::NULL => s.give(into, Value::NULL, then),
        detail => {
            let seen = clone::standing(s, &[]);
            clone::run(s, detail, seen, into, then)
        }
    }
}

/// The PerformanceMark constructor, and mark(), which adds the entry to the page's.
fn mark(s: &mut Step<'_, '_>, is_new: bool) -> Next {
    const COPY: usize = OWN;
    let start = s.given_field(1, 1);
    if s.stage() == 0 {
        let given = name(s, s.given(0));
        let given = s.interpreter.store.text(given).to_string();
        if is_milestone(&given) {
            let why = format!(
                "'{given}' is part of the PerformanceTiming interface, and cannot be used as a mark name."
            );
            return exception::next(s, "SyntaxError", &why);
        }
        if start.as_number().is_some_and(|start| start < 0.0) {
            let why = format!("'{given}' cannot have a negative start time.");
            return refuse(s, &why);
        }
        let detail = s.given_field(1, 0);
        return copied(s, detail, COPY, 1);
    }
    let start = start
        .as_number()
        .unwrap_or_else(|| now(s.interpreter, s.mem));
    let (name, kind) = (name(s, s.given(0)), s.interpreter.store.name("mark"));
    let parts = [
        Value::name(name.0),
        Value::name(kind.0),
        Value::number(start),
        Value::int(0),
        s.at(COPY),
    ];
    let made = make(s.interpreter, s.mem, Home::PerformanceMark, parts);
    if !is_new {
        let performance = s.object(B);
        add(s.interpreter, s.mem, performance, made);
    }
    Next::Return(made)
}

fn refuse(s: &mut Step<'_, '_>, why: &str) -> Next {
    let store = s.interpreter.store;
    let web = web(store);
    let context = web.context_of(store, s.mem, s.object(renderer_js::machine::A));
    let text = web.refusal(context, why);
    s.type_error(&text)
}

/// "Convert a mark to a timestamp".
fn time_of(s: &mut Step<'_, '_>, mark: Value) -> Result<f64, Next> {
    if let Some(time) = mark.as_number() {
        if time < 0.0 {
            let of = name(s, s.given(0));
            let of = s.interpreter.store.text(of);
            let why = format!("'{of}' cannot have a negative time stamp.");
            return Err(refuse(s, &why));
        }
        return Ok(time);
    }
    let name = name(s, mark);
    let known = s.interpreter.store.text(name).to_string();
    if is_milestone(&known) {
        return match milestone(s.interpreter, s.mem, &known) {
            Some(time) => Ok(time),
            None => {
                let why = format!(
                    "'{known}' is empty: either the event hasn't happened yet, or it would provide cross-origin timing information."
                );
                Err(exception::next(s, "InvalidAccessError", &why))
            }
        };
    }
    let performance = s.object(B);
    let kind = Value::name(s.interpreter.store.name("mark").0);
    for v in all(s.interpreter, s.mem, performance).into_iter().rev() {
        let entry = of_value(s.mem, v);
        if entry[KIND] == kind && entry[NAME] == Value::name(name.0) {
            return Ok(entry[START].as_number().expect("a time"));
        }
    }
    let why = format!("The mark '{known}' does not exist.");
    Err(exception::next(s, "SyntaxError", &why))
}

/// measure().
fn measure(s: &mut Step<'_, '_>) -> Next {
    const COPY: usize = OWN;
    const FROM: usize = OWN + 1;
    const TO: usize = OWN + 2;
    let (options, end_mark) = (s.given(1), s.given(2));
    if s.stage() == 0 {
        // The members of PerformanceMeasureOptions, by their names.
        let field = |s: &Step<'_, '_>, i| match options {
            v if text::is_text(v) => Value::HOLE,
            _ => s.given_field(1, i),
        };
        let [detail, duration, end, start] = [0, 1, 2, 3].map(|i| field(s, i));
        let has = |v: Value| v != Value::HOLE;
        if [detail, duration, end, start].into_iter().any(has) {
            if has(end_mark) {
                return refuse(
                    s,
                    "If a non-empty PerformanceMeasureOptions object was passed, |end_mark| must not be passed.",
                );
            }
            if !has(start) && !has(end) {
                return refuse(
                    s,
                    "If a non-empty PerformanceMeasureOptions object was passed, at least one of its 'start' or 'end' properties must be present.",
                );
            }
            if has(start) && has(end) && has(duration) {
                return refuse(
                    s,
                    "If a non-empty PerformanceMeasureOptions object was passed, it must not have all of its 'start', 'duration', and 'end' properties defined",
                );
            }
        }
        macro_rules! time {
            ($mark:expr) => {
                match time_of(s, $mark) {
                    Ok(time) => time,
                    Err(next) => return next,
                }
            };
        }
        let to = if has(end_mark) {
            time!(end_mark)
        } else if has(end) {
            time!(end)
        } else if has(start) && has(duration) {
            time!(start) + time!(duration)
        } else {
            now(s.interpreter, s.mem)
        };
        let from = if has(start) {
            time!(start)
        } else if has(duration) && has(end) {
            time!(end) - time!(duration)
        } else if text::is_text(options) {
            time!(options)
        } else {
            0.0
        };
        s.set_number(FROM, from);
        s.set_number(TO, to);
        return copied(s, detail, COPY, 1);
    }
    let (from, to) = (s.number(FROM), s.number(TO));
    let (name, kind) = (name(s, s.given(0)), s.interpreter.store.name("measure"));
    let parts = [
        Value::name(name.0),
        Value::name(kind.0),
        Value::number(from),
        Value::number(to - from),
        s.at(COPY),
    ];
    let made = make(s.interpreter, s.mem, Home::PerformanceMeasure, parts);
    let performance = s.object(B);
    add(s.interpreter, s.mem, performance, made);
    Next::Return(made)
}

macro_rules! times {
    ($($name:literal,)*) => { &[$(does($name, |call| time(call, $name)),)*] };
}

pub const TIMING_JSON: &[Built] = &[does("toJSON", to_json)];

/// Navigation Timing §4 Obsolete, The PerformanceTiming interface.
pub const TIMING: &[Built] = times![
    "navigationStart",
    "unloadEventStart",
    "unloadEventEnd",
    "redirectStart",
    "redirectEnd",
    "fetchStart",
    "domainLookupStart",
    "domainLookupEnd",
    "connectStart",
    "connectEnd",
    "secureConnectionStart",
    "requestStart",
    "responseStart",
    "responseEnd",
    "domLoading",
    "domInteractive",
    "domContentLoadedEventStart",
    "domContentLoadedEventEnd",
    "domComplete",
    "loadEventStart",
    "loadEventEnd",
];

/// Whether it is one of these names.
fn is_milestone(name: &str) -> bool {
    TIMING.iter().any(|of| of.name == name)
}

/// When that was, in milliseconds since the window's time began, if it came.
fn milestone(interpreter: &Interpreter<'_>, mem: &Mem, name: &str) -> Option<f64> {
    if name == "navigationStart" {
        return Some(0.0);
    }
    let part = Part::named(name).expect("a name of the interface");
    load_timing::time(interpreter, mem, part)
}

/// Milliseconds since 1970, or 0 for what has not come.
fn time(call: &mut Call<'_, '_>, name: &str) -> Result<Value, Stop> {
    let time = milestone(call.interpreter, call.mem, name);
    let time = time.map_or(0.0, |time| {
        (time + tasks::origin(call.interpreter, call.mem)).floor()
    });
    Ok(Value::number(time))
}

/// Paint Timing §3.2 The PerformancePaintTiming interface. Nobody says when a picture is seen: that is as little later as the page can tell.
pub const PAINT: &[Built] = &[
    does("paintTime", |call| {
        let seen = part(call, START)?.as_number().expect("a time");
        let painted = coarse(call.interpreter, call.mem, seen - SEEN);
        Ok(Value::number(painted))
    }),
    does("presentationTime", |call| part(call, START)),
    does("toJSON", to_json),
];
