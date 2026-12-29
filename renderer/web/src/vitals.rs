//! What a window keeps for those that watch how it serves a person: the entries of the types that an observer alone is given (Timing Entry
//! Names Registry §2, "availableFromTimeline" false), and where `event_timing`, `largest_paint` and `layout_shift` stand.

use crate::platform;
use crate::tasks;
use crate::timeline;
use renderer_dom::node::is_connected;
use renderer_dom::{Tree, shadow};
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::map::Map;
use renderer_js::object::{Class, ObjectValue, Row};
use renderer_layout::fresh::Before;
use std::collections::VecDeque;
use std::hash::{BuildHasher, RandomState};

record! {
    pub struct Vitals = 172 {
        /// "Has queued first-input", and whether "has dispatched scroll event" or "has dispatched input event".
        pub is_first_told: u16,
        pub is_over: u32,
        /// The entries of each `Kind`, a `Row`, or a hole for none.
        kept: List<Value>,
        /// How many of each had no room: "dropped entries count".
        dropped: List<Value>,
        /// Event Timing §3.2: "event counts", in the order of `event_timing::TYPES`, or none for no event.
        pub counts: List<Value>,
        /// "Pending Event Timing entries", those that are dispatched now among them, in the order in which they began.
        pub pending: List<Value>,
        /// "Pending pointerdown map": numbers of pointers and entries by turns. "Active pointer interaction map" and "active key interaction
        /// map": numbers of pointers or keys and those of interactions.
        pub downs: List<Value>,
        pub pointers: List<Value>,
        pub keys: List<Value>,
        /// "Last keydown interactionId", and "interaction count".
        pub last_key: f64,
        pub interactions: f64,
        /// When something came last that a person does knowingly: Layout Instability §2.4 "excluding input". 0 for never.
        pub last_input: f64,
        /// When the person did what the task that runs is for: UI Events §3.1's `timeStamp` of every event that comes of it. 0 in any other.
        pub acted: f64,
        /// Largest Contentful Paint §2: the size of the candidate.
        pub size: f64,
        /// How often something was scrolled as `layout_shift` looked at how far each of `carriers` was, and one more.
        pub scrolls: f64,
        /// The pictures and texts that were painted once: elements, with the address of the picture or true for a text.
        pub painted: Ref<Map>,
        /// One more than how many changes the document and its pictures had as `largest_paint` looked last, or 0.
        pub looked: u32,
        /// The same of `layout_shift`, with how often something was scrolled.
        pub shifted: u32,
        /// Where each box was in the last frame, as `layout_shift` has it, or none before the first.
        pub places: Ref<Map>,
        /// The boxes that carried others elsewhere then, as `layout_shift` has them.
        pub carriers: Ref<Map>,
        /// How far the window was scrolled then.
        pub scrolled: [f64; 2],
        /// By what `Looks` knows the last look of `largest_paint`, that of `layout_shift` and that of `intersection`, which a scroll has begin
        /// anew: another number is none of theirs.
        pub names: [f64; 3],
        /// The elements with a picture on its way as `largest_paint` came to them.
        pub awaits: List<Value>,
    }
}

/// A type whose entries `performance.getEntries()` does not give.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Kind {
    Event = 0,
    LargestPaint,
    Shift,
    LongTask,
}

/// Their names, with "maxBufferSize".
const KINDS: [(&str, usize); 4] = [
    ("event", 150),
    ("largest-contentful-paint", 150),
    ("layout-shift", 150),
    ("longtask", 200),
];

/// The cells of an entry that each type has: `performance` reads them. Those of its own stand behind them.
pub const DURATION: u32 = 3;
pub const OWN: u32 = 5;

pub fn of(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Vitals> {
    mem.get(tasks::of(interpreter, mem)).vitals
}

/// What the last looks of the windows of a thread know of the boxes that they saw: see `fresh`. No record names it, so the path that has no
/// look here goes over all of its boxes, and what it finds is the same.
#[derive(Default)]
pub struct Looks {
    all: VecDeque<(f64, Before)>,
    last: u64,
    /// How many elements they came to, for a test of what a frame costs, and how many targets of IntersectionObservers.
    pub came_to: usize,
    pub targets: usize,
}

impl Looks {
    /// So many windows of a page change at once, for three looks each.
    const MOST: usize = 24;

    pub fn take(&mut self, name: f64) -> Before {
        let at = self.all.iter().position(|(of, _)| *of == name);
        let found = at.and_then(|at| self.all.remove(at));
        found.map(|(_, before)| before).unwrap_or_default()
    }

    /// The name of this one from now on, which no other process gave to one.
    pub fn keep(&mut self, before: Before) -> f64 {
        if self.last == 0 {
            self.last = RandomState::new().hash_one(0) >> 12;
        }
        self.last += 1;
        self.all.truncate(Self::MOST - 1);
        let name = self.last as f64;
        self.all.push_front((name, before));
        name
    }
}

pub fn cells(mem: &Mem, entry: Value) -> Cells<Value> {
    let entry = entry.as_object().expect("an entry is an object");
    *mem.get(Row::at(platform::state(mem, entry))).cells
}

/// A new entry with what it has beside its name, its start and its duration.
pub fn entry(
    (interpreter, mem): (&mut Interpreter<'_>, &mut Mem),
    (home, kind): (Home, &str),
    (name, start, duration): (&str, f64, f64),
    own: &[Value],
) -> Value {
    let text = |of: &str| Value::name(interpreter.store.name(of).0);
    let times = [start, duration].map(Value::number);
    let head = [text(name), text(kind), times[0], times[1], Value::HOLE];
    let state = List::default().extend(mem, head.into_iter().chain(own.iter().copied()));
    let state = Row::value(Row::of(mem, state));
    Value::object(platform::make(interpreter, mem, home, state))
}

fn at(mem: &Mem, list: Cells<Value>, kind: usize) -> Option<Value> {
    list.get(mem, kind as u32).filter(|of| *of != Value::HOLE)
}

/// Performance Timeline §5.1 "queue a PerformanceEntry": it is told to those that observe its type, and kept while there is room.
pub fn tells(interpreter: &Interpreter<'_>, mem: &mut Mem, kind: Kind, entry: Value) {
    let (name, most) = KINDS[kind as usize];
    let name = Value::name(interpreter.store.name(name).0);
    timeline::tell(interpreter, mem, entry, name);
    if !timeline::is_wanted(interpreter.store, mem, entry, timeline::EVENT_THRESHOLD) {
        return;
    }
    let r = of(interpreter, mem);
    if mem.get(r).kept.is_empty() {
        let none = List::default().extend(mem, [Value::HOLE; KINDS.len()]);
        mem.edit(r).kept = none;
        let zeros = List::default().extend(mem, [Value::int(0); KINDS.len()]);
        mem.edit(r).dropped = zeros;
    }
    let kept = *mem.get(r).kept;
    let own = match at(mem, kept, kind as usize) {
        Some(own) => Row::at(own),
        None => {
            let own = Row::of(mem, List::default());
            kept.set(mem, kind as u32, Row::value(own));
            own
        }
    };
    if (mem.get(own).cells.len() as usize) < most {
        return Row::push(mem, own, entry);
    }
    let dropped = *mem.get(r).dropped;
    let count = at(mem, dropped, kind as usize).and_then(Value::as_number);
    let count = Value::number(count.expect("a count") + 1.0);
    dropped.set(mem, kind as u32, count);
}

fn number(name: &str) -> Option<usize> {
    KINDS.iter().position(|of| of.0 == name)
}

/// The entries of the type of this name, or none where it is one that `performance` has.
pub fn kept(interpreter: &Interpreter<'_>, mem: &Mem, name: &str) -> Option<Vec<Value>> {
    let kind = number(name)?;
    let own = at(mem, *mem.get(of(interpreter, mem)).kept, kind);
    Some(own.map_or_else(Vec::new, |own| {
        mem.get(Row::at(own)).cells.iter(mem).collect()
    }))
}

/// How many entries of that type were let go of.
pub fn dropped(interpreter: &Interpreter<'_>, mem: &Mem, name: &str) -> f64 {
    let own = number(name).and_then(|kind| at(mem, *mem.get(of(interpreter, mem)).dropped, kind));
    own.and_then(Value::as_number).unwrap_or(0.0)
}

/// Whether the entry names a node to scripts: Paint Timing §2.3 "exposed for paint timing".
pub fn exposed(mem: &Mem, node: Value) -> Value {
    let found = node.as_object().filter(|r| {
        let is_there = mem.get(*r).is_node() && is_connected(mem, *r);
        is_there && !mem.get(shadow::root_of(mem, *r)).is(Class::ShadowRoot)
    });
    found.map_or(Value::NULL, Value::object)
}
