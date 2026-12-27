//! DOM §4.3.1 Interface MutationObserver and §4.3.3 Interface MutationRecord, over what `renderer_dom::observe` heard.

use crate::collection;
use crate::given::Given;
use crate::member::{Built, NEW, does, steps, web};
use crate::platform;
use crate::window;
use renderer_dom::QName;
use renderer_dom::node;
use renderer_dom::observe::{Observer, Watch, filter, option, part};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::machine::{B, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::text;

fn of(mem: &Mem, r: Ref<Object>) -> Ref<Observer> {
    Observer::at(platform::state(mem, r))
}

/// The window's `Watch`, which its first observer makes.
fn watch(call: &mut Call<'_, '_>) -> Ref<Watch> {
    let window = window::window(call.interpreter, call.mem);
    if let Some(watch) = call.mem.get(window).watch.some() {
        return watch;
    }
    let notify = web(call.interpreter.store).notify;
    let (jobs, job) = call.interpreter.microtask(call.mem, notify);
    let watch = Watch::new(call.mem, jobs, job);
    call.mem.edit(window).watch = watch;
    watch
}

pub const MEMBERS: &[Built] = &[
    does(NEW, |call| {
        let watch = watch(call);
        let new = Observer::new(call.mem, watch, call.given(0));
        let state = Value::handle::<{ tag::STATE }, _>(new);
        let r = platform::make(call.interpreter, call.mem, Home::MutationObserver, state);
        call.mem.edit(new).object = Value::object(r);
        platform::made(call, r)
    }),
    does("observe", observe),
    does("disconnect", |call| {
        let (watch, this) = (watch(call), call.this_node());
        let this = of(call.mem, this);
        Observer::disconnect(call.mem, watch, this);
        Ok(Value::UNDEFINED)
    }),
    steps("takeRecords", 2, |s| {
        if s.stage() == 0 {
            let this = of(s.mem, s.object(B));
            let records = Observer::take(s.mem, this);
            begin(s, OWN, records);
            return s.to(1);
        }
        match records(s, OWN) {
            Some(array) => Next::Return(array),
            None => Next::More,
        }
    }),
];

/// observe ( target, options ). The options lie in the order of their names.
fn observe(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let field = |i| call.given_field(1, i);
    let [
        names,
        old_attribute,
        attributes,
        data,
        old_data,
        children,
        subtree,
    ] = [0, 1, 2, 3, 4, 5, 6].map(field);
    let has = |v: Value| v != Value::HOLE;
    let is = |v: Value| v == Value::TRUE;
    let attributes = is(attributes) || !has(attributes) && (has(old_attribute) || has(names));
    let data = is(data) || !has(data) && has(old_data);
    let wrong = if !(is(children) || attributes || data) {
        "The options object must set at least one of 'attributes', 'characterData', or 'childList' to true."
    } else if is(old_attribute) && !attributes {
        "The options object may only set 'attributeOldValue' to true when 'attributes' is true or not present."
    } else if has(names) && !attributes {
        "The options object may only set 'attributeFilter' when 'attributes' is true or not present."
    } else if is(old_data) && !data {
        "The options object may only set 'characterDataOldValue' to true when 'characterData' is true or not present."
    } else {
        ""
    };
    if !wrong.is_empty() {
        let web = web(call.interpreter.store);
        let context = web.context_of(call.interpreter.store, call.mem, call.callee);
        return Err(call.type_error(&web.refusal(context, wrong)));
    }
    let asks = [
        (is(children), option::CHILDREN),
        (attributes, option::ATTRIBUTES),
        (data, option::DATA),
        (is(subtree), option::SUBTREE),
        (is(old_attribute), option::OLD_ATTRIBUTE),
        (is(old_data), option::OLD_DATA),
        (has(names), option::FILTER),
    ];
    let asks = asks.into_iter().filter(|of| of.0);
    let options = asks.fold(0, |all, of| all | of.1);
    let mut wanted = List::default();
    if has(names) {
        let store = call.interpreter.store;
        let given = *call.mem.get(Row::at(names)).cells;
        for i in 0..given.len() {
            let name = given.get(call.mem, i).expect("inside the list");
            let name = store.intern(text::whole(store, call.mem, name));
            wanted = wanted.push(call.mem, filter(name));
        }
    }
    let (watch, this) = (watch(call), call.this_node());
    let (this, target) = (of(call.mem, this), call.given_node(0));
    Observer::observe(call.mem, watch, this, target, (options, wanted));
    Ok(Value::UNDEFINED)
}

/// Records made into objects in one step.
const PIECE: usize = 256;

/// Begins `records` in two cells of a machine: the records, and the objects made of them.
fn begin(s: &mut Step<'_, '_>, cell: usize, records: List<Value>) {
    for (cell, list) in [(cell, records), (cell + 1, List::default())] {
        let row = Row::value(Row::of(s.mem, list));
        s.set(cell, row);
    }
}

/// Makes a MutationRecord of each record, a piece a step: the array of them at the end.
fn records(s: &mut Step<'_, '_>, cell: usize) -> Option<Value> {
    let (from, into) = (*s.mem.get(s.row(cell)).cells, s.row(cell + 1));
    for _ in 0..PIECE {
        let Some(record) = from.get(s.mem, s.mem.get(into).cells.len()) else {
            let all = std::mem::take(&mut s.mem.edit(into).cells);
            return Some(s.interpreter.array(s.mem, all));
        };
        let new = platform::make(s.interpreter, s.mem, Home::MutationRecord, record);
        Row::push(s.mem, into, Value::object(new));
    }
    s.work.charge(PIECE as u64);
    None
}

/// "Notify mutation observers", a microtask.
pub fn notify(s: &mut Step<'_, '_>) -> Next {
    /// The observers whose turn it is, and how many had it.
    const ALL: usize = OWN;
    const DONE: usize = OWN + 1;
    /// `records`, and what the callback gave.
    const RECORDS: usize = OWN + 2;
    const GOT: usize = OWN + 4;
    const TURN: i32 = 1;
    const MAKES: i32 = 2;
    const THREW: i32 = 3;
    let window = window::window(s.interpreter, s.mem);
    let watch = s.mem.get(window).watch;
    let now = |s: &Step<'_, '_>| {
        let all = *s.mem.get(s.row(ALL)).cells;
        all.get(s.mem, s.number(DONE) as u32).map(Observer::at)
    };
    match s.stage() {
        0 => {
            let all = Watch::take(s.mem, watch);
            let all = Row::value(Row::of(s.mem, all));
            s.set(ALL, all);
            s.set_number(DONE, 0.0);
            s.to(TURN)
        }
        TURN => {
            s.catch_no_more();
            let Some(now) = now(s) else {
                return s.run_last(web(s.interpreter.store).slots_change, []);
            };
            let records = Observer::take(s.mem, now);
            Observer::end_transient(s.mem, watch, now);
            if records.is_empty() {
                s.set_number(DONE, s.number(DONE) + 1.0);
                return Next::More;
            }
            begin(s, RECORDS, records);
            s.to(MAKES)
        }
        MAKES => {
            let Some(array) = records(s, RECORDS) else {
                return Next::More;
            };
            let now = s.mem.get(now(s).expect("the one whose turn it is"));
            let (object, callback) = (now.object, now.callback);
            s.set_number(DONE, s.number(DONE) + 1.0);
            s.catch_at(THREW);
            s.call(callback, object, &[array, object], GOT, TURN)
        }
        _ => {
            let thrown = s.caught();
            s.run(web(s.interpreter.store).report, [thrown], GOT, TURN)
        }
    }
}

fn cell(call: &mut Call<'_, '_>, i: u32) -> Value {
    let row = Row::at(platform::state(call.mem, call.this_node()));
    let value = call.mem.get(row).cells.get(call.mem, i);
    value.expect("a record has each of its parts")
}

fn or_null(v: Value) -> Result<Value, Stop> {
    Ok(if v == Value::HOLE { Value::NULL } else { v })
}

/// The NodeList of the nodes, made when it is first asked for: [SameObject].
fn nodes(call: &mut Call<'_, '_>, i: u32) -> Result<Value, Stop> {
    let held = cell(call, i);
    if held.as_object().is_some() {
        return Ok(held);
    }
    let list = match held {
        Value::HOLE => List::default(),
        // The records of other observers have the same.
        held => call.mem.get(Row::at(held)).cells.copied(call.mem),
    };
    let target = node::of_value(cell(call, part::TARGET));
    let made = collection::of_nodes(call.interpreter, call.mem, target, list);
    let row = Row::at(platform::state(call.mem, call.this_node()));
    let cells = *call.mem.get(row).cells;
    cells.set(call.mem, i, made);
    Ok(made)
}

fn name(call: &mut Call<'_, '_>) -> Option<QName> {
    QName::of_value(cell(call, part::NAME))
}

pub const RECORD: &[Built] = &[
    does("type", |call| {
        let kind = match cell(call, part::KIND).as_int().expect("an option") as u16 {
            option::ATTRIBUTES => "attributes",
            option::DATA => "characterData",
            _ => "childList",
        };
        Ok(Value::name(call.store().name(kind).0))
    }),
    does("target", |call| Ok(cell(call, part::TARGET))),
    does("addedNodes", |call| nodes(call, part::ADDED)),
    does("removedNodes", |call| nodes(call, part::REMOVED)),
    does("previousSibling", |call| {
        or_null(cell(call, part::PREVIOUS))
    }),
    does("nextSibling", |call| or_null(cell(call, part::NEXT))),
    does("attributeName", |call| {
        let name = name(call).map(|name| Value::name(name.local_name(call.store()).0));
        Ok(name.unwrap_or(Value::NULL))
    }),
    does("attributeNamespace", |call| {
        let uri = name(call).and_then(|name| name.uri(call.store()));
        Ok(uri.map_or(Value::NULL, |uri| Value::name(call.store().intern(uri).0)))
    }),
    does("oldValue", |call| or_null(cell(call, part::OLD))),
];
