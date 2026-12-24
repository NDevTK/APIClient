//! HTML §8.1.7.3 Processing model, "update the rendering": the task of a frame, which there is once something asked for it.
//!
//! Residual. Not covered: the steps of a window that is resized, of media queries that turn, and of animations and transitions. The
//! next diffs build: each with what makes it. Absence shows as: a page that waits for `transitionend` waits for ever.

use crate::event;
use crate::member::web;
use crate::tasks::{self, FRAME};
use crate::window;
use renderer_dom::focus as kept;
use renderer_dom::node::{self, Changes, Node};
use renderer_dom::{Kind, Tree};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Machine, Next, OWN, Step};
use renderer_js::object::{Class, ObjectValue, Row};
use renderer_js::property::Key;
use renderer_js::realm::Intrinsic;
use renderer_js::store::PLAIN;
use renderer_layout::fragment::Point;

record! {
    /// What waits for the next frame of a window, and who watches what it shows.
    pub struct Frames = 78 {
        /// Whether the task of a frame waits, and that of `intersection`.
        is_framed: u16,
        pub is_told: u32,
        /// How many changes the document had at the last frame.
        seen: u32,
        /// The same where the targets of the IntersectionObservers were looked at last, and one more. 0 where something else has them
        /// looked at again: a scroll, or an observer that watches another.
        crossed: u32,
        gap: u32,
        /// The number of the last callback.
        pub last: u32,
        /// HTML §8.10 "map of animation frame callbacks": numbers and functions by turns.
        pub callbacks: List<Value>,
        /// The scrolls that the next frame tells of, and the ResizeObservers and IntersectionObservers that watch elements.
        scrolls: List<Value>,
        pub sizes: List<Value>,
        pub crossings: List<Value>,
    }
}

pub fn of(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Frames> {
    mem.get(tasks::of(interpreter, mem)).frames
}

/// The parts of a scroll that a frame tells of: what was scrolled, a node, where it goes, and the promise of its end.
const TARGET: u32 = 0;
const LEFT: u32 = 1;
const TOP: u32 = 2;
const PROMISE: u32 = 3;

/// Has the targets of the IntersectionObservers looked at at the next frame, though the document may not have changed.
pub fn cross_again(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let r = of(interpreter, mem);
    if mem.get(r).crossed != 0 {
        mem.edit(r).crossed = 0;
    }
}

/// Whether the targets were looked at with the document as it is now.
pub fn is_crossed(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let count = Changes::count(mem, window::document(interpreter, mem));
    mem.get(of(interpreter, mem)).crossed == count.wrapping_add(1).max(1)
}

/// They were.
pub fn has_crossed(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let count = Changes::count(mem, window::document(interpreter, mem));
    let r = of(interpreter, mem);
    mem.edit(r).crossed = count.wrapping_add(1).max(1);
}

/// Has the next frame come.
pub fn ask(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let r = of(interpreter, mem);
    if mem.get(r).is_framed != 0 {
        return;
    }
    mem.edit(r).is_framed = 1;
    let shown = tasks::now(interpreter, mem);
    // One that runs at its time is at a whole number of frames but for what the numbers lose, and the next is a frame later.
    let last = (shown / FRAME + 0.01).floor();
    let delay = (last + 1.0) * FRAME - shown;
    debug_assert!(
        delay > FRAME * 0.005,
        "a frame comes behind what asks for it"
    );
    tasks::queue_later(interpreter, mem, web(interpreter.store).frame, [], delay);
}

/// Before a task is taken up: a document that has changed since the last frame has one more, where somebody watches its boxes or an element
/// has the focus, and one where an element asks for it and no sheet is waited for.
pub fn wake(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let (all, document) = (
        tasks::of(interpreter, mem),
        window::document(interpreter, mem),
    );
    let of = mem.get(of(interpreter, mem));
    if of.is_framed != 0 {
        return;
    }
    let is_watched = !of.sizes.is_empty() || !of.crossings.is_empty();
    let is_changed = is_watched && Changes::count(mem, document) != of.seen;
    let is_asked = kept::has_candidates(mem, document) && mem.get(all).blocking == 0;
    if is_changed || is_asked || kept::is_unseen(mem, document) {
        ask(interpreter, mem);
    }
}

/// cssom-view-1 §13.2: the box of an element, or the window for the document, is scrolled to a place. The frame that comes tells of it.
pub fn scrolled(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    target: Ref<Node>,
    [left, top]: Point,
    promise: Value,
) {
    let [left, top] = [left, top].map(|side| Value::number(side.pixels()));
    let new = List::default().extend(mem, [Value::object(target), left, top, promise]);
    let new = Row::value(Row::of(mem, new));
    let r = of(interpreter, mem);
    let scrolls = mem.get(r).scrolls.push(mem, new);
    mem.edit(r).scrolls = scrolls;
    ask(interpreter, mem);
}

/// "A non-interrupted scroll result".
pub fn scroll_result(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Value {
    let above = interpreter.intrinsic(mem, Intrinsic::ObjectPrototype);
    let made = interpreter.object_of(mem, Class::Ordinary, above, &[]);
    let key = Key::Name(interpreter.store.name("interrupted"));
    interpreter.define_own(mem, made, key, Value::FALSE, PLAIN);
    Value::object(made)
}

fn cell(mem: &Mem, row: Value, i: u32) -> Value {
    let cells = mem.get(Row::at(row)).cells;
    cells.get(mem, i).expect("a scroll has each of its parts")
}

fn row(mem: &mut Mem, list: List<Value>) -> Value {
    Row::value(Row::of(mem, list))
}

/// The task of a frame.
pub fn frame(s: &mut Step<'_, '_>) -> Next {
    /// The scrolls that the frame tells of, and how many had their turn.
    const SCROLLS: usize = OWN;
    const DONE: usize = OWN + 1;
    const GOT: usize = OWN + 2;
    const SCROLLED: i32 = 1;
    const ENDS: i32 = 2;
    const CALLS: i32 = 3;
    const SIZES: i32 = 4;
    const CROSSES: i32 = 5;
    const SETTLES: i32 = 6;
    const BEGINS: i32 = 7;
    const FOCUSES: i32 = 8;
    let all = of(s.interpreter, s.mem);
    let nth = |s: &Step<'_, '_>, i: u32| s.mem.get(s.row(SCROLLS)).cells.get(s.mem, i);
    match s.stage() {
        // "Flush autofocus candidates".
        0 => {
            s.mem.edit(all).is_framed = 0;
            let document = window::document(s.interpreter, s.mem);
            match kept::has_candidates(s.mem, document) {
                true => s.run(web(s.interpreter.store).framed, [Value::TRUE], GOT, BEGINS),
                false => s.to(BEGINS),
            }
        }
        BEGINS => {
            let of = s.mem.edit(all);
            let scrolls = std::mem::take(&mut of.scrolls);
            for i in 0..scrolls.len() {
                let of = scrolls.get(s.mem, i).expect("inside the list");
                let [left, top] = [LEFT, TOP].map(|side| {
                    let side = cell(s.mem, of, side).as_number();
                    side.expect("a number") as f32
                });
                let to = [left, top].map(renderer_layout::unit::LayoutUnit::of);
                let target = node::of_value(cell(s.mem, of, TARGET));
                crate::boxes::keep(s.interpreter, s.mem, target, to);
            }
            let scrolls = row(s.mem, scrolls);
            s.set(SCROLLS, scrolls);
            s.set_number(DONE, 0.0);
            s.to(SCROLLED)
        }
        // "Run the scroll steps": each target is told once.
        stage @ (SCROLLED | ENDS) => {
            let done = s.number(DONE) as u32;
            let Some(now) = nth(s, done) else {
                s.set_number(DONE, 0.0);
                return s.to(if stage == SCROLLED { ENDS } else { CALLS });
            };
            s.set_number(DONE, f64::from(done + 1));
            let target = cell(s.mem, now, TARGET);
            let is_told = (0..done).any(|i| {
                let other = nth(s, i).expect("inside the list");
                cell(s.mem, other, TARGET) == target
            });
            if is_told {
                return Next::More;
            }
            let kind = if stage == SCROLLED {
                "scroll"
            } else {
                "scrollend"
            };
            let is_document = s.mem.get(node::of_value(target)).is_a(Kind::Document);
            let flags = if is_document { event::flag::BUBBLES } else { 0 };
            let new = event::create(s.interpreter, s.mem, Home::Event, kind, flags, &[]);
            let outside = Value::int(crate::target::OUTSIDE);
            let given = [Value::object(new), target, outside];
            s.run(web(s.interpreter.store).dispatch, given, GOT, stage)
        }
        CALLS => s.run(web(s.interpreter.store).callbacks, [], GOT, SIZES),
        SIZES => match s.mem.get(all).sizes.is_empty() {
            true => s.to(FOCUSES),
            false => s.run(web(s.interpreter.store).resized, [], GOT, FOCUSES),
        },
        // "Focus fixup".
        FOCUSES => {
            let document = window::document(s.interpreter, s.mem);
            match kept::is_unseen(s.mem, document) {
                true => s.run(
                    web(s.interpreter.store).framed,
                    [Value::FALSE],
                    GOT,
                    CROSSES,
                ),
                false => s.to(CROSSES),
            }
        }
        CROSSES => {
            // What the observers see is what the document is now.
            let document = window::document(s.interpreter, s.mem);
            let count = Changes::count(s.mem, document);
            if s.mem.get(all).seen != count {
                s.mem.edit(all).seen = count;
            }
            match s.mem.get(all).crossings.is_empty() {
                true => s.to(SETTLES),
                false => s.run(web(s.interpreter.store).crossed, [], GOT, SETTLES),
            }
        }
        _ => {
            let done = s.number(DONE) as u32;
            let Some(now) = nth(s, done) else {
                return Next::Return(Value::UNDEFINED);
            };
            s.set_number(DONE, f64::from(done + 1));
            let promise = cell(s.mem, now, PROMISE);
            let result = scroll_result(s.interpreter, s.mem);
            let given = [promise, result, Value::FALSE, Value::TRUE];
            s.run(Machine::Settle, given, GOT, SETTLES)
        }
    }
}
