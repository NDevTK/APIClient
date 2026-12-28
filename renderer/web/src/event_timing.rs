//! Event Timing: how long a person waits for what they did, by the events that came of it.

use crate::event;
use crate::given::GivenText;
use crate::member::{Built, does, to_json};
use crate::performance;
use crate::platform;
use crate::rendering;
use crate::vitals::{self, Kind, OWN, Vitals};
use crate::window;
use renderer_dom::Tree;
use renderer_dom::node::Changes;
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Object, ObjectValue};
use renderer_js::store::{Name, Store};

/// §2.4 "should be considered for Event Timing": the types, in the order in which Chrome 159 counts them.
const TYPES: [&str; 36] = [
    "pointerdown",
    "touchend",
    "input",
    "keydown",
    "mouseleave",
    "mouseenter",
    "drop",
    "beforeinput",
    "pointerenter",
    "dragend",
    "pointercancel",
    "compositionupdate",
    "mousedown",
    "dragleave",
    "dragover",
    "mouseup",
    "pointerover",
    "lostpointercapture",
    "mouseover",
    "gotpointercapture",
    "dblclick",
    "keyup",
    "keypress",
    "pointerup",
    "compositionstart",
    "auxclick",
    "dragstart",
    "touchstart",
    "compositionend",
    "pointerout",
    "dragenter",
    "touchcancel",
    "click",
    "contextmenu",
    "mouseout",
    "pointerleave",
];

/// The interfaces whose events are timed: in Chrome 159 the `input` of a box to check is none.
const HOMES: [Home; 5] = [
    Home::MouseEvent,
    Home::KeyboardEvent,
    Home::InputEvent,
    Home::CompositionEvent,
    Home::TouchEvent,
];

/// The cells of an entry of its own: "interactionId", a hole while nobody knows whether the pointer that went down does something, the
/// times of its dispatch, the end a hole while that goes on, whether it could be canceled, its target, when what it changed was seen, a hole
/// until then, and the event while it is dispatched.
const ID: u32 = OWN;
const BEGAN: u32 = OWN + 1;
const ENDED: u32 = OWN + 2;
const CANCELABLE: u32 = OWN + 3;
const TARGET: u32 = OWN + 4;
const SHOWN: u32 = OWN + 5;
const EVENT: u32 = OWN + 6;

const START: u32 = 2;

fn cell(mem: &Mem, entry: Value, i: u32) -> Value {
    vitals::cells(mem, entry)
        .get(mem, i)
        .expect("each part of an entry")
}

fn set(mem: &mut Mem, entry: Value, i: u32, v: Value) {
    vitals::cells(mem, entry).set(mem, i, v);
}

fn number(mem: &Mem, entry: Value, i: u32) -> f64 {
    cell(mem, entry, i).as_number().expect("a number")
}

/// The place of a type among those that are timed.
fn place(store: &Store, mem: &Mem, r: Ref<Object>) -> Option<usize> {
    let home = platform::home(mem, r)?;
    if !HOMES.iter().any(|of| home.is(*of)) {
        return None;
    }
    let kind = Name(mem.get(event::of(mem, r)).kind.as_name()?);
    let kind = store.text(kind).to_string();
    TYPES.iter().position(|of| *of == kind)
}

/// The value beside a key in a list of both by turns.
fn beside(mem: &Mem, list: Cells<Value>, key: Value) -> Option<Value> {
    let all: Vec<Value> = list.iter(mem).collect();
    let pair = all.chunks(2).find(|pair| pair[0] == key)?;
    Some(pair[1])
}

/// The list without the key, and with this value for it where there is one.
fn with(mem: &mut Mem, list: Cells<Value>, key: Value, value: Option<Value>) -> List<Value> {
    let all: Vec<Value> = list.iter(mem).collect();
    let others = all.chunks(2).filter(|pair| pair[0] != key).flatten();
    let own = value.into_iter().flat_map(|value| [key, value]);
    let all: Vec<Value> = others.copied().chain(own).collect();
    List::default().extend(mem, all)
}

/// §4.7 "get the next interactionId", which Chrome 159 counts in sevens.
fn next(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Value {
    let r = vitals::of(interpreter, mem);
    let of = mem.edit(r);
    of.interactions += 1.0;
    let count = of.interactions;
    let origin = crate::tasks::origin(interpreter, mem);
    Value::number(100.0 + (origin * 7.0 % 9900.0).floor() + count * 7.0)
}

/// The task that begins is for something that the person did.
pub fn acts(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let now = performance::now(interpreter, mem);
    mem.edit(vitals::of(interpreter, mem)).acted = now;
}

/// §4.1 "initialize and record event timing processing start" of a trusted event.
pub fn begins(interpreter: &mut Interpreter<'_>, mem: &mut Mem, object: Ref<Object>) {
    let store = interpreter.store;
    let of = event::of(mem, object);
    let kind = mem.get(of).kind;
    let r = vitals::of(interpreter, mem);
    // Largest Contentful Paint §4.1.
    if kind == Value::name(store.name("scroll").0) {
        mem.edit(r).is_over = 1;
        return;
    }
    let Some(place) = place(store, mem, object) else {
        return;
    };
    let of = mem.get(of);
    let (start, is_cancelable) = (of.time, of.flags & event::flag::CANCELABLE != 0);
    let name = TYPES[place];
    let zero = Value::int(0);
    let now = Value::number(performance::now(interpreter, mem));
    let own = [
        zero,
        now,
        Value::HOLE,
        Value::boolean(is_cancelable),
        Value::NULL,
        Value::HOLE,
        Value::object(object),
    ];
    let to = (Home::PerformanceEventTiming, "event");
    let entry = vitals::entry((interpreter, mem), to, (name, start, 0.0), &own);
    let id = interaction(interpreter, mem, (object, name), entry);
    set(mem, entry, ID, id);
    let pending = std::mem::take(&mut mem.edit(r).pending).push(mem, entry);
    let of = mem.edit(r);
    of.pending = pending;
    if id != zero {
        of.is_over = 1;
    }
    if matches!(name, "pointerdown" | "mousedown" | "keydown") {
        of.last_input = start;
    }
    if of.counts.is_empty() {
        let counts = List::default().extend(mem, [zero; TYPES.len()]);
        mem.edit(r).counts = counts;
    }
    let counts = *mem.get(r).counts;
    let count = counts.get(mem, place as u32).and_then(Value::as_number);
    let count = count.expect("a count") + 1.0;
    counts.set(mem, place as u32, Value::number(count));
}

/// §4.7 "compute interactionId". In Chrome 159 that of `input` is always 0.
fn interaction(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    (object, name): (Ref<Object>, &str),
    entry: Value,
) -> Value {
    const NONE: Value = Value::int(0);
    let r = vitals::of(interpreter, mem);
    // The entries of the events whose dispatch this one's is inside of, the last first.
    let around = |mem: &Mem| -> Vec<(String, Value)> {
        let pending = mem.get(r).pending.iter(mem);
        let mut all: Vec<_> = pending
            .filter(|entry| cell(mem, *entry, ENDED) == Value::HOLE)
            .map(|entry| {
                let name = Name(cell(mem, entry, 0).as_name().expect("a type"));
                let name = interpreter.store.text(name).to_string();
                (name, cell(mem, entry, ID))
            })
            .collect();
        all.reverse();
        all
    };
    let has = |id: Value| id != Value::HOLE && id != NONE;
    if name == "click" && around(mem).iter().any(|of| of.0 == "click" && has(of.1)) {
        return NONE;
    }
    let home = platform::home(mem, object).expect("an event of an interface");
    let pointer = match home.is(Home::PointerEvent) {
        true => event::member(mem, object, Home::PointerEvent, "pointerId"),
        false => Value::UNDEFINED,
    };
    // The click that a key makes in its task has a pointer too, which is nobody's.
    let of = mem.get(r);
    let is_keys = matches!(name, "click" | "contextmenu") && of.acted != 0.0 && of.last_key != 0.0;
    let is_pointers = !is_keys && pointer.as_number().is_some_and(|number| number >= 0.0);
    match name {
        "pointerdown" if is_pointers => {
            let downs = *mem.get(r).downs;
            if let Some(before) = beside(mem, downs, pointer) {
                let id = next(interpreter, mem);
                set(mem, before, ID, id);
            }
            let downs = with(mem, downs, pointer, Some(entry));
            let pointers = *mem.get(r).pointers;
            let pointers = with(mem, pointers, pointer, None);
            let of = mem.edit(r);
            (of.downs, of.pointers, of.last_key) = (downs, pointers, 0.0);
            Value::HOLE
        }
        "pointerup" | "contextmenu" | "click" if is_pointers => {
            mem.edit(r).last_key = 0.0;
            let (downs, pointers) = (*mem.get(r).downs, *mem.get(r).pointers);
            let mut id = beside(mem, pointers, pointer);
            let mut stays = name == "pointerup";
            if let Some(down) = beside(mem, downs, pointer) {
                let new = next(interpreter, mem);
                set(mem, down, ID, new);
                let downs = with(mem, downs, pointer, None);
                mem.edit(r).downs = downs;
                (id, stays) = (Some(new), name != "click");
            }
            // A click is the last that comes of it, and a menu before the pointer goes up is not.
            let left = id.filter(|_| stays);
            let pointers = with(mem, pointers, pointer, left);
            mem.edit(r).pointers = pointers;
            match id {
                None if name == "click" => next(interpreter, mem),
                id => id.unwrap_or(NONE),
            }
        }
        "pointercancel" if is_pointers => {
            let (downs, pointers) = (*mem.get(r).downs, *mem.get(r).pointers);
            if let Some(down) = beside(mem, downs, pointer) {
                set(mem, down, ID, NONE);
            }
            let downs = with(mem, downs, pointer, None);
            let pointers = with(mem, pointers, pointer, None);
            let of = mem.edit(r);
            (of.downs, of.pointers) = (downs, pointers);
            NONE
        }
        "click" | "contextmenu" if is_keys => Value::number(mem.get(r).last_key),
        "click" | "contextmenu" => next(interpreter, mem),
        "keydown" | "keypress" | "keyup" => {
            let key = event::member(mem, object, Home::KeyboardEvent, "keyCode");
            let keys = *mem.get(r).keys;
            match name {
                "keydown" => {
                    let id = next(interpreter, mem);
                    let keys = with(mem, keys, key, Some(id));
                    let of = mem.edit(r);
                    of.keys = keys;
                    of.last_key = id.as_number().expect("a number");
                    id
                }
                // The code of what a key writes is another than that of the key.
                "keypress" => {
                    beside(mem, keys, key).unwrap_or_else(|| Value::number(mem.get(r).last_key))
                }
                _ => {
                    let id = beside(mem, keys, key);
                    let keys = with(mem, keys, key, None);
                    mem.edit(r).keys = keys;
                    id.unwrap_or(NONE)
                }
            }
        }
        _ => NONE,
    }
}

/// §4.2 "record event timing processing end".
pub fn ends(interpreter: &mut Interpreter<'_>, mem: &mut Mem, object: Ref<Object>) {
    let r = vitals::of(interpreter, mem);
    let pending: Vec<Value> = mem.get(r).pending.iter(mem).collect();
    let is_own = |entry: &&Value| cell(mem, **entry, EVENT) == Value::object(object);
    let Some(entry) = pending.iter().rev().find(is_own).copied() else {
        return;
    };
    let now = Value::number(performance::now(interpreter, mem));
    let target = mem.get(event::of(mem, object)).target;
    let target = target.as_object().filter(|r| mem.get(*r).is_node());
    set(mem, entry, ENDED, now);
    set(
        mem,
        entry,
        TARGET,
        target.map_or(Value::NULL, Value::object),
    );
    set(mem, entry, EVENT, Value::HOLE);
}

/// §4.4 and §4.5: what came of the events that were dispatched is seen now.
fn seen(interpreter: &mut Interpreter<'_>, mem: &mut Mem, now: f64) {
    let r = vitals::of(interpreter, mem);
    let pending: Vec<Value> = mem.get(r).pending.iter(mem).collect();
    for entry in pending {
        if cell(mem, entry, ENDED) == Value::HOLE {
            break;
        }
        if cell(mem, entry, SHOWN) == Value::HOLE {
            set(mem, entry, SHOWN, Value::number(now));
        }
    }
    flush(interpreter, mem);
}

/// A frame of the window is painted.
pub fn painted(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    if mem.get(vitals::of(interpreter, mem)).pending.is_empty() {
        return;
    }
    let now = performance::seen_now(interpreter, mem);
    seen(interpreter, mem, now);
}

/// §3.2 A task is over: where nothing changed, no frame comes that would show what the events did.
pub fn task_over(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let r = vitals::of(interpreter, mem);
    if mem.get(r).acted != 0.0 {
        mem.edit(r).acted = 0.0;
    }
    if mem.get(r).pending.is_empty() || rendering::is_due(interpreter, mem) {
        return;
    }
    let document = window::document(interpreter, mem);
    if rendering::has_seen(interpreter, mem, Changes::count(mem, document)) {
        let now = performance::now(interpreter, mem);
        seen(interpreter, mem, now);
    } else {
        rendering::ask(interpreter, mem);
    }
}

/// §3.2 The page is hidden, or the window has the system's focus no more: "reset Event Timing interaction state".
pub fn resets(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let r = vitals::of(interpreter, mem);
    if mem.get(r).pending.is_empty() {
        return;
    }
    let downs: Vec<Value> = mem.get(r).downs.iter(mem).collect();
    for down in downs.chunks(2) {
        let id = next(interpreter, mem);
        set(mem, down[1], ID, id);
    }
    let of = mem.edit(r);
    (of.downs, of.pointers) = (List::default(), List::default());
    (of.keys, of.last_key) = (List::default(), 0.0);
    let now = performance::now(interpreter, mem);
    seen(interpreter, mem, now);
}

/// §4.6 "flush Event Timing entries": those are told, in their order, of which all is known.
fn flush(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    /// §5.1: how exact a duration is, and which are told, in milliseconds.
    const GRAIN: f64 = 8.0;
    const LEAST: f64 = 16.0;
    let r: Ref<Vitals> = vitals::of(interpreter, mem);
    let pending: Vec<Value> = mem.get(r).pending.iter(mem).collect();
    let is_known = |entry: &&Value| {
        [SHOWN, ID].map(|part| cell(mem, **entry, part) != Value::HOLE) == [true; 2]
    };
    let count = pending.iter().take_while(is_known).count();
    if count == 0 {
        return;
    }
    let left = List::default().extend(mem, pending[count..].iter().copied());
    mem.edit(r).pending = left;
    for entry in &pending[..count] {
        let took = number(mem, *entry, SHOWN) - number(mem, *entry, START);
        let took = (took / GRAIN).round().max(0.0) * GRAIN;
        set(mem, *entry, vitals::DURATION, Value::number(took));
        if cell(mem, *entry, ID) != Value::int(0) && mem.get(r).is_first_told == 0 {
            mem.edit(r).is_first_told = 1;
            let all: Vec<Value> = vitals::cells(mem, *entry).iter(mem).collect();
            let name = Name(all[0].as_name().expect("a type"));
            let name = interpreter.store.text(name).to_string();
            let (home, kind) = (Home::PerformanceEventTiming, "first-input");
            let times = (&name[..], number(mem, *entry, START), took);
            let own = &all[OWN as usize..];
            let first = vitals::entry((interpreter, mem), (home, kind), times, own);
            performance::tells(interpreter, mem, first);
        }
        if took >= LEAST {
            vitals::tells(interpreter, mem, Kind::Event, *entry);
        }
    }
}

fn part(call: &Call<'_, '_>, i: u32) -> Value {
    cell(call.mem, call.this, i)
}

pub const ENTRY: &[Built] = &[
    does("interactionId", |call| Ok(part(call, ID))),
    does("processingStart", |call| Ok(part(call, BEGAN))),
    does("processingEnd", |call| Ok(part(call, ENDED))),
    does("cancelable", |call| Ok(part(call, CANCELABLE))),
    does("target", |call| {
        Ok(vitals::exposed(call.mem, part(call, TARGET)))
    }),
    does("toJSON", to_json),
];

/// What Performance has of it.
pub const PERFORMANCE: &[Built] = &[
    does("eventCounts", |call| {
        platform::same(call, "eventCounts", Home::EventCounts)
    }),
    does("interactionCount", |call| {
        let of = call.mem.get(vitals::of(call.interpreter, call.mem));
        Ok(Value::number(of.interactions))
    }),
];

fn count(interpreter: &Interpreter<'_>, mem: &Mem, place: usize) -> Value {
    let counts = *mem.get(vitals::of(interpreter, mem)).counts;
    counts.get(mem, place as u32).unwrap_or(Value::int(0))
}

/// "The value pairs to iterate over" of the object: the one with this number.
pub fn pair_at(interpreter: &Interpreter<'_>, mem: &Mem, i: u32) -> Option<[Value; 2]> {
    let name = interpreter.store.name(TYPES.get(i as usize)?);
    Some([Value::name(name.0), count(interpreter, mem, i as usize)])
}

fn named(call: &mut Call<'_, '_>) -> Option<usize> {
    let given = call.text_of(0).expect("a DOMString").to_string();
    TYPES.iter().position(|of| *of == given)
}

/// §2.2 The EventCounts interface.
pub const COUNTS: &[Built] = &[
    does("size", |_| Ok(Value::int(TYPES.len() as i32))),
    does("get", |call| {
        let place = named(call);
        Ok(place.map_or(Value::UNDEFINED, |place| {
            count(call.interpreter, call.mem, place)
        }))
    }),
    does("has", |call| Ok(Value::boolean(named(call).is_some()))),
];
