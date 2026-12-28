//! High Resolution Time §8 The Performance interface, User Timing, and the times of a page's load as Navigation Timing has them.
//!
//! Residual: entries for what a page loads and paints (`navigation`, `resource`, `paint` and the like), which Chrome lists beside marks
//! and measures. The times of a request come with the driver's answer; until then a page finds no entry of those types.

use crate::clone;
use crate::exception;
use crate::given::{Given, GivenText};
use crate::member::{Built, NEW, does, steps, to_json};
use crate::platform;
use crate::tasks::{self, Times};
use crate::timeline;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{B, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::realm::Intrinsic;
use renderer_js::store::Name;
use renderer_js::text;

/// "Current high resolution time" in milliseconds: High Resolution Time §8.1 has it in tenths of these where the page is not isolated.
pub fn now(interpreter: &Interpreter<'_>, mem: &mut Mem) -> f64 {
    coarse(interpreter.clock(mem) - tasks::origin(interpreter, mem))
}

/// "Coarsen time", of milliseconds.
pub fn coarse(time: f64) -> f64 {
    // What the numbers lose takes no step away.
    (time * 10.0 + 1e-4).floor() / 10.0
}

pub const PERFORMANCE: &[Built] = &[
    does("now", |call| {
        Ok(Value::number(now(call.interpreter, call.mem)))
    }),
    does("timeOrigin", |call| {
        Ok(Value::number(tasks::origin(call.interpreter, call.mem)))
    }),
    does("timing", |call| {
        platform::same(call, "timing", Home::PerformanceTiming)
    }),
    steps("mark", 1, |s| mark(s, false)),
    steps("measure", 3, measure),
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
    does("toJSON", to_json),
];

pub const MARK: &[Built] = &[
    steps(NEW, 1, |s| mark(s, true)),
    does("detail", |call| part(call, DETAIL)),
];

pub const MEASURE: &[Built] = &[does("detail", |call| part(call, DETAIL))];

/// The page's Performance object's list of entries, in the order they were made.
fn buffer(mem: &mut Mem, performance: Ref<Object>) -> Ref<Row> {
    let state = platform::state(mem, performance);
    if state != Value::HOLE {
        return Row::at(state);
    }
    let row = Row::of(mem, List::default());
    platform::set(mem, performance, Home::Performance, Row::value(row));
    row
}

fn all(mem: &mut Mem, performance: Ref<Object>) -> Vec<Value> {
    let buffer = buffer(mem, performance);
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
    let mut found = all(call.mem, this);
    found.retain(|v| fits(call.mem, &of_value(call.mem, *v)));
    sort(call.mem, &mut found);
    let found = List::default().extend(call.mem, found);
    Ok(call.interpreter.array(call.mem, found))
}

fn clear(call: &mut Call<'_, '_>, kind: &str) -> Result<Value, Stop> {
    let this = call.this.as_object().expect("checked by who calls");
    let kind = Value::name(call.store().name(kind).0);
    let name = (call.given(0) != Value::HOLE).then(|| Value::name(call.name_of(0).0));
    let mut left = all(call.mem, this);
    left.retain(|v| {
        let entry = of_value(call.mem, *v);
        entry[KIND] != kind || name.is_some_and(|name| entry[NAME] != name)
    });
    let left = List::default().extend(call.mem, left);
    let buffer = buffer(call.mem, this);
    call.mem.edit(buffer).cells = left;
    Ok(Value::UNDEFINED)
}

fn name(s: &Step<'_, '_>, v: Value) -> Name {
    let store = s.interpreter.store;
    store.intern(text::whole(store, s.mem, v))
}

fn make(s: &mut Step<'_, '_>, home: Home, parts: [Value; 5]) -> Value {
    let state = List::default().extend(s.mem, parts);
    let state = Row::value(Row::of(s.mem, state));
    Value::object(platform::make(s.interpreter, s.mem, home, state))
}

fn add(s: &mut Step<'_, '_>, made: Value) {
    let performance = s.object(B);
    let buffer = buffer(s.mem, performance);
    Row::push(s.mem, buffer, made);
    let kind = of_value(s.mem, made)[KIND];
    timeline::tell(s.interpreter, s.mem, made, kind);
}

/// The page's entries of a type, by their start.
pub fn of_kind(call: &mut Call<'_, '_>, kind: Value) -> Vec<Value> {
    let global = call.interpreter.intrinsic(call.mem, Intrinsic::Global);
    let home = Home::Performance;
    let performance = platform::same_of(call.interpreter, call.mem, global, "performance", home);
    let mut all = all(call.mem, performance.as_object().expect("made as one"));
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
        if Times::of(&given).is_some() {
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
    let made = make(s, Home::PerformanceMark, parts);
    if !is_new {
        add(s, made);
    }
    Next::Return(made)
}

fn refuse(s: &mut Step<'_, '_>, why: &str) -> Next {
    let store = s.interpreter.store;
    let web = crate::member::web(store);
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
    if let Some(place) = Times::of(&known) {
        let time = tasks::times(s.interpreter, s.mem).at(place);
        return match time {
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
    for v in all(s.mem, performance).into_iter().rev() {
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
    let made = make(s, Home::PerformanceMeasure, parts);
    add(s, made);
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

/// Milliseconds since 1970, or 0 for what has not come.
fn time(call: &mut Call<'_, '_>, name: &str) -> Result<Value, Stop> {
    let place = Times::of(name).expect("a name of the interface");
    let time = tasks::times(call.interpreter, call.mem).at(place);
    let time = time.map_or(0.0, |time| {
        (time + tasks::origin(call.interpreter, call.mem)).floor()
    });
    Ok(Value::number(time))
}
