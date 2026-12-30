//! HTML §8.1.7.3 Processing model, "update the rendering": the task of a frame, which there is once something asked for it.
//!
//! Residual. Not covered: the event of a visual viewport that a scroll bar makes narrower; and an image whose `srcset` has a better one
//! for the window's new size. The next diffs build: each with what makes it. Absence shows as: a blurred picture in a window that was
//! made larger.

use crate::animation;
use crate::event;
use crate::event_timing;
use crate::frames;
use crate::fullscreen;
use crate::largest_paint;
use crate::layout_shift;
use crate::media;
use crate::member::web;
use crate::pace::{self, Pace};
use crate::paint_timing;
use crate::picture_document;
use crate::platform;
use crate::pointer;
use crate::request::{self, Request};
use crate::scroll_anchor::{self, Anchors};
use crate::shown;
use crate::smil;
use crate::target;
use crate::tasks::{self, FRAME};
use crate::visibility;
use crate::watched;
use crate::window;
use renderer_dom::focus as kept;
use renderer_dom::fragment;
use renderer_dom::node::{self, Changes, Node};
use renderer_dom::pointed;
use renderer_dom::{Kind, Tree};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Machine, Next, OWN, Step};
use renderer_js::map::Map;
use renderer_js::need;
use renderer_js::object::{Class, Object, ObjectValue, Row};
use renderer_js::property::Key;
use renderer_js::realm::Intrinsic;
use renderer_js::store::PLAIN;
use renderer_layout::fragment::Point;

record! {
    /// What waits for the next frame of a window, and who watches what it shows.
    pub struct Frames = 78 {
        /// Whether the task of a frame waits, whether a `style` attribute may have something move, and whether the task of
        /// `intersection` waits.
        pub is_framed: u16,
        pub moves: u32,
        pub is_told: u16,
        /// See `is_laid_with`.
        is_late: u16,
        /// How many changes the document had at the last frame.
        seen: u32,
        /// The same where the targets of the IntersectionObservers were looked at last, and one more. 0 where something else has them
        /// looked at again: a scroll, or an observer that watches another.
        crossed: u32,
        /// How many it had when animations and transitions were last begun by its styles.
        pub settled: u32,
        /// The last changes that animations made by the time alone, one behind the other: how many there were before these, and with them.
        still: u32,
        moved: u32,
        /// Whether a frame was due while the document was render-blocked, which comes once it is not.
        is_held: u16,
        /// How far its paints came: a `paint_timing::Painted`.
        pub painted: u16,
        /// The number of the last callback.
        pub last: u32,
        /// HTML §8.10 "map of animation frame callbacks": numbers and functions by turns.
        pub callbacks: List<Value>,
        /// The scrolls that the next frame tells of, and the ResizeObservers and IntersectionObservers that watch elements.
        scrolls: List<Value>,
        /// What a press scrolled that is over, which the next frame tells of the end.
        rested: Ref<Node>,
        pub sizes: Ref<Map>,
        pub crossings: Ref<Map>,
        /// How many observers of both kinds were made.
        pub observers: f64,
        /// When it comes, and the ones before it.
        pub pace: Ref<Pace>,
        /// The events of animations that the next frame tells of, each a row of `animation::tell`, and the animations whose finish
        /// notification steps wait as a microtask.
        pub events: List<Value>,
        pub finishing: List<Value>,
        /// How many animations began.
        pub begun: f64,
        /// See `animation::clock`.
        pub clock: f64,
        /// One more than that where the progress of each animation was noted last, or 0.
        pub ticked: f64,
        /// The MediaQueryLists that something listens at: see `media::heeds`.
        pub queries: Ref<Map>,
        /// HTML §2.5.7 "lazy load intersection observer": the `Request`s of the images and frames that are asked for where they come near.
        pub lazy: List<Value>,
        /// The dialogs that were closed, whose `close` the next frame fires.
        closes: List<Value>,
        /// How often something was scrolled, which no change of the document says, and how many turns of the person's wheel had their say.
        pub scrolled: u32,
        pub wheels: u32,
        /// Whether something listens for them that may cancel one.
        pub heeds_wheels: u32,
        /// One more than `scrolled` was where the window was last brought to its document's target, which it stays at until the page has
        /// loaded or something else scrolls. 0 for none.
        anchored: u32,
        /// What is scrolled and has something in it stay where it is.
        pub anchors: Ref<Anchors>,
        /// The animations in its drawings, or none.
        pub drawings: Ref<smil::Moving>,
        /// Whether a `style` attribute may name an image, see `shown`, and how many images of styles came.
        pub names: u32,
        pub pictured: u32,
        /// The images that the document asked for: see `image::listed`.
        pub images: Ref<Map>,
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
    pace::ask_at(interpreter, mem, 0.0);
}

/// The document around it was laid out in a frame, by which its own window became another: the one that was asked for by that is the rest of the same
/// frame, and what comes before the layout waits for the one behind it.
pub fn is_laid_with(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let r = of(interpreter, mem);
    mem.edit(r).is_late = 1;
}

/// Whether one was asked for, or waits until the document is no longer render-blocked.
pub fn is_due(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let of = mem.get(of(interpreter, mem));
    of.is_framed != 0 || of.is_held != 0
}

/// Whether the last frame had a document with so many changes.
pub fn has_seen(interpreter: &Interpreter<'_>, mem: &Mem, changes: u32) -> bool {
    mem.get(of(interpreter, mem)).seen == changes
}

/// The frame that was asked for is there.
pub fn has_come(mem: &mut Mem, r: Ref<Frames>) {
    mem.edit(r).is_framed = 0;
}

/// §8.1.7.3 "update the rendering": a document that is render-blocked is none of those that are updated, nor is a hidden one.
fn waits(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    tasks::is_render_blocked(interpreter, mem) || visibility::is_hidden(interpreter, mem)
}

/// Before a task is taken up: a document that has changed since the last frame has one more, where somebody watches its boxes, its styles
/// may have something move or ask for something, or an element has the focus, one where an element asks for it and no sheet is waited for,
/// and the one that was held.
pub fn wake(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    pointer::seeks(interpreter, mem);
    let (all, document) = (
        tasks::of(interpreter, mem),
        window::document(interpreter, mem),
    );
    let r = of(interpreter, mem);
    let of = mem.get(r);
    let next = (tasks::now(interpreter, mem) / FRAME + 1.02).floor() * FRAME;
    if of.is_framed != 0 && mem.get(of.pace).from <= next {
        return;
    }
    let has_news = Changes::count(mem, document) != of.seen;
    let is_watched = has_news
        && (watched::has_any(mem, of.sizes)
            || watched::has_any(mem, of.crossings)
            || !of.lazy.is_empty()
            || frames::has_told(interpreter, mem));
    let of = mem.get(r);
    let is_open = !waits(interpreter, mem);
    if of.is_held != 0 && is_open {
        return ask(interpreter, mem);
    }
    let is_changed = has_news
        && (is_watched
            || is_open
                && (of.anchored != 0
                    || pointer::is_there(interpreter, mem)
                    || paint_timing::waits(interpreter, mem)
                    || layout_shift::waits(interpreter, mem)
                    || animation::may_begin(interpreter, mem)
                    || shown::may_ask(interpreter, mem)))
        // A picture that came is no change of the document.
        || is_open && largest_paint::waits(interpreter, mem);
    let is_asked = mem.get(all).blocking == 0 && kept::has_candidates(mem, document);
    if is_changed || is_asked || smil::waits(interpreter, mem) || kept::is_unseen(mem, document) {
        ask(interpreter, mem);
    }
}

/// The last changes of a document, which had so many before, were made by an animation as the time went on.
pub fn has_moved(interpreter: &Interpreter<'_>, mem: &mut Mem, before: u32) {
    let count = Changes::count(mem, window::document(interpreter, mem));
    let of = mem.edit(of(interpreter, mem));
    if of.moved != before {
        of.still = before;
    }
    of.moved = count;
}

/// How many changes the document had before the last ones, if animations made those.
pub fn changes_of_page(interpreter: &Interpreter<'_>, mem: &Mem) -> u32 {
    let count = Changes::count(mem, window::document(interpreter, mem));
    let of = mem.get(of(interpreter, mem));
    if of.moved == count { of.still } else { count }
}

/// The elements that are others since a document had so many changes, if animations alone made all of these.
pub fn moved_since(interpreter: &Interpreter<'_>, mem: &Mem, seen: u32) -> Option<Vec<Ref<Node>>> {
    let document = window::document(interpreter, mem);
    let count = Changes::count(mem, document);
    if count == seen {
        return Some(Vec::new());
    }
    let of = mem.get(of(interpreter, mem));
    let is_alone = of.moved == count && count.wrapping_sub(seen) <= count.wrapping_sub(of.still);
    is_alone.then(|| Changes::since(mem, document, seen))
}

/// Whether something of the document is to hear that its window has another size or another scheme.
pub fn heeds_size(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> bool {
    let of = mem.get(of(interpreter, mem));
    if !of.queries.is_none()
        || [of.sizes, of.crossings]
            .iter()
            .any(|of| watched::has_any(mem, *of))
    {
        return true;
    }
    let global = interpreter.intrinsic(mem, Intrinsic::Global);
    let resize = interpreter.store.name("resize");
    target::has(interpreter, mem, global, resize)
}

/// Brings the animations of a document to its time for who looks at it. The page has no frame for that, unless something of it watches what
/// moves.
pub fn moves(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let (r, document) = (of(interpreter, mem), window::document(interpreter, mem));
    let is_seen = Changes::count(mem, document) == mem.get(r).seen;
    animation::begins(interpreter, mem);
    animation::tick(interpreter, mem);
    let of = mem.get(r);
    let is_observed = watched::has_any(mem, of.sizes) || watched::has_any(mem, of.crossings);
    let is_watched = is_observed || !of.lazy.is_empty();
    let count = Changes::count(mem, document);
    if is_seen && !is_watched && of.seen != count {
        mem.edit(r).seen = count;
    }
}

/// Has the next frame fire `close` at a dialog.
pub fn closes(interpreter: &Interpreter<'_>, mem: &mut Mem, dialog: Ref<Node>) {
    let r = of(interpreter, mem);
    let all = std::mem::take(&mut mem.edit(r).closes).push(mem, Value::object(dialog));
    mem.edit(r).closes = all;
    ask(interpreter, mem);
}

/// The request is sent once its element is near what the window shows: HTML §2.5.7 "start intersection-observing a lazy loading element".
pub fn waits_near(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let all = of(interpreter, mem);
    let lazy = std::mem::take(&mut mem.edit(all).lazy).push(mem, request::value(r));
    mem.edit(all).lazy = lazy;
    ask(interpreter, mem);
}

/// cssom-view-1 §13.2: the box of an element, or the window for the document, is scrolled to a place. The frame that comes tells of it, and
/// of its end where there is a promise of that.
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
    let scrolls = std::mem::take(&mut mem.edit(r).scrolls).push(mem, new);
    mem.edit(r).scrolls = scrolls;
    ask(interpreter, mem);
}

/// The document has another zoom, by which what it is scrolled by is another number: cssom-view-1 §13.2 has a page that is scrolled hear of it.
pub fn zoomed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, document: Ref<Node>) {
    if crate::boxes::is_scrolled(interpreter, mem, document) {
        let at = crate::boxes::window_at(interpreter, mem);
        scrolled(interpreter, mem, document, at, Value::UNDEFINED);
    }
}

/// A press that scrolled a box is over, or the window for the document.
pub fn scroll_rests(interpreter: &Interpreter<'_>, mem: &mut Mem, target: Ref<Node>) {
    let r = of(interpreter, mem);
    mem.edit(r).rested = target;
    ask(interpreter, mem);
}

/// Has the frames bring the window to its document's target again as the page grows, or no more.
pub fn set_anchored(interpreter: &Interpreter<'_>, mem: &mut Mem, is_on: bool) {
    let r = of(interpreter, mem);
    let of = mem.edit(r);
    of.anchored = if is_on {
        of.scrolled.wrapping_add(1).max(1)
    } else {
        0
    };
}

/// The element that a frame brings the window to.
fn anchor(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Option<Ref<Node>> {
    let r = of(interpreter, mem);
    let of = mem.get(r);
    if of.anchored == 0 {
        return None;
    }
    let found = fragment::of(mem, window::document(interpreter, mem));
    let is_kept = of.anchored == of.scrolled.wrapping_add(1).max(1);
    if found.is_none() || !is_kept {
        mem.edit(r).anchored = 0;
        return None;
    }
    found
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
    let cells = *mem.get(Row::at(row)).cells;
    cells.get(mem, i).expect("a scroll has each of its parts")
}

fn row(mem: &mut Mem, list: List<Value>) -> Value {
    Row::value(Row::of(mem, list))
}

/// Tells an object of the window's new size, and goes on at the stage `then`.
fn resize(s: &mut Step<'_, '_>, target: Ref<Object>, got: usize, then: i32) -> Next {
    let new = event::create(s.interpreter, s.mem, Home::Event, "resize", 0, &[]);
    let outside = Value::int(target::OUTSIDE);
    let given = [Value::object(new), Value::object(target), outside];
    s.run(web(s.interpreter.store).dispatch, given, got, then)
}

/// The task of a frame.
pub fn frame(s: &mut Step<'_, '_>) -> Next {
    /// The scrolls that the frame tells of, and how many had their turn.
    const SCROLLS: usize = OWN;
    const DONE: usize = OWN + 1;
    const GOT: usize = OWN + 2;
    /// The events of animations.
    const TOLD: usize = OWN + 3;
    const SCROLLED: i32 = 1;
    const ENDS: i32 = 2;
    const CALLS: i32 = 3;
    const SIZES: i32 = 4;
    const CROSSES: i32 = 5;
    const SETTLES: i32 = 6;
    const BEGINS: i32 = 7;
    const FOCUSES: i32 = 8;
    const MOVES: i32 = 9;
    const TELLS: i32 = 10;
    const MOVED: i32 = 11;
    const RESTS: i32 = 12;
    const RESIZES: i32 = 13;
    const RESIZES_VIEW: i32 = 14;
    const QUERIES: i32 = 15;
    const COMES_NEAR: i32 = 16;
    const ANCHORS: i32 = 17;
    const ANCHORED: i32 = 18;
    const CLOSES: i32 = 19;
    const PAINTS: i32 = 20;
    const TIMES: i32 = 21;
    const LARGEST: i32 = 22;
    const SHIFTS: i32 = 23;
    const LOOKED: i32 = 24;
    const SCREENS: i32 = 25;
    const ADJUSTS: i32 = 26;
    let all = of(s.interpreter, s.mem);
    let nth = |s: &Step<'_, '_>, i: u32| s.mem.get(s.row(SCROLLS)).cells.get(s.mem, i);
    match s.stage() {
        // "Flush autofocus candidates".
        0 => {
            let is_held = waits(s.interpreter, s.mem);
            let of = s.mem.edit(all);
            (of.is_framed, of.is_held) = (0, is_held.into());
            if is_held {
                return Next::Return(Value::UNDEFINED);
            }
            pace::begins(s.interpreter, s.mem);
            if std::mem::take(&mut s.mem.edit(all).is_late) != 0 {
                ask(s.interpreter, s.mem);
                let none = row(s.mem, List::default());
                s.set(SCROLLS, none);
                s.set_number(DONE, 0.0);
                return s.to(RESTS);
            }
            // What was laid out since, or what a scroll that is over brought, may be under a pointer that stands still.
            let document = window::document(s.interpreter, s.mem);
            let of = s.mem.get(all);
            let mut scrolls = of.scrolls.iter(s.mem);
            let rests = !of.rested.is_none()
                || scrolls.any(|now| cell(s.mem, now, PROMISE) != Value::UNDEFINED);
            drop(scrolls);
            let rests = rests && !pointed::takes_turned(s.mem, document);
            let is_other = rests || pointed::is_other(s.mem, document);
            if is_other && pointed::of(s.mem, document).is_some() {
                pointed::is_looked(s.mem, document);
            }
            match is_other && pointer::is_there(s.interpreter, s.mem) {
                true => pointer::looks_again(s, GOT, LOOKED),
                false => s.to(LOOKED),
            }
        }
        LOOKED => {
            let document = window::document(s.interpreter, s.mem);
            match kept::has_candidates(s.mem, document) {
                true => s.run(web(s.interpreter.store).framed, [Value::TRUE], GOT, RESIZES),
                false => s.to(RESIZES),
            }
        }
        // cssom-view-1 §13.1 "run the resize steps".
        RESIZES => {
            let window = window::window(s.interpreter, s.mem);
            let extent = s.mem.get(window).extent;
            if !s.mem.edit(extent).is_framed() {
                return s.to(ANCHORS);
            }
            picture_document::is_resized(s.interpreter, s.mem);
            let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
            resize(s, global, GOT, RESIZES_VIEW)
        }
        RESIZES_VIEW => {
            let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
            let key = platform::own_name(s.interpreter.store, "visualViewport");
            // One that no script asked for has no listener.
            match s.interpreter.own_name(s.mem, global, key) {
                Some(kept) => {
                    let view = kept.value.as_object().expect("it is kept there");
                    resize(s, view, GOT, ANCHORS)
                }
                None => s.to(ANCHORS),
            }
        }
        // What the window goes to by its address moves as the page grows.
        ANCHORS => match anchor(s.interpreter, s.mem) {
            Some(target) => {
                let given = [Value::object(target), Value::TRUE];
                s.run(web(s.interpreter.store).show, given, GOT, ANCHORED)
            }
            None => s.to(CLOSES),
        },
        ANCHORED => {
            let is_loaded = tasks::is_loaded(s.interpreter, s.mem);
            set_anchored(s.interpreter, s.mem, !is_loaded);
            s.to(CLOSES)
        }
        CLOSES => {
            let closes = *s.mem.get(all).closes;
            let Some(first) = closes.get(s.mem, 0) else {
                return s.to(BEGINS);
            };
            let rest: Vec<Value> = closes.iter(s.mem).skip(1).collect();
            let rest = List::default().extend(s.mem, rest);
            s.mem.edit(all).closes = rest;
            let kind = Value::name(s.interpreter.store.name("close").0);
            s.run(web(s.interpreter.store).fire, [first, kind], GOT, CLOSES)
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
                let was = crate::boxes::scrolled_at(s.interpreter, s.mem)(target);
                crate::boxes::keep(s.interpreter, s.mem, target, to);
                // One that is smooth goes there now.
                if was != to {
                    scroll_anchor::is_scrolled(s, target);
                }
            }
            let scrolls = row(s.mem, scrolls);
            s.set(SCROLLS, scrolls);
            s.set_number(DONE, 0.0);
            s.to(SCROLLED)
        }
        // "Run the scroll steps": each target is told once.
        stage @ (SCROLLED | ENDS) => {
            let done = s.number(DONE) as u32;
            let target = match nth(s, done) {
                Some(now) => cell(s.mem, now, TARGET),
                None => {
                    let rested = std::mem::take(&mut s.mem.edit(all).rested);
                    let Some(rested) = rested.some().filter(|_| stage == ENDS) else {
                        s.mem.edit(all).rested = rested;
                        s.set_number(DONE, 0.0);
                        return s.to(if stage == SCROLLED { ENDS } else { QUERIES });
                    };
                    Value::object(rested)
                }
            };
            s.set_number(DONE, f64::from(done + 1));
            let is_told = (0..done)
                .any(|i| nth(s, i).is_some_and(|other| cell(s.mem, other, TARGET) == target));
            // It ends as its scroll bar is let go of.
            let document = window::document(s.interpreter, s.mem);
            let is_held = stage == ENDS
                && pointed::held(s.mem, document).is_some_and(|of| Value::object(of.of) == target);
            let is_endless = stage == ENDS
                && nth(s, done).is_some_and(|now| cell(s.mem, now, PROMISE) == Value::UNDEFINED);
            if is_told || is_held || is_endless {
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
            let outside = Value::int(target::OUTSIDE);
            let given = [Value::object(new), target, outside];
            s.run(web(s.interpreter.store).dispatch, given, GOT, stage)
        }
        QUERIES => {
            let from = s.number(DONE) as u32;
            let Some((next, event, list)) = media::turned(s.interpreter, s.mem, from) else {
                s.set_number(DONE, 0.0);
                return s.to(MOVES);
            };
            s.set_number(DONE, f64::from(next));
            let outside = Value::int(target::OUTSIDE);
            let given = [Value::object(event), Value::object(list), outside];
            s.run(web(s.interpreter.store).dispatch, given, GOT, QUERIES)
        }
        // Web Animations §4.4 "update animations and send events".
        MOVES => {
            need!(animation::timeline::take_times(s));
            match animation::update_all(s.interpreter, s.mem, s.work) {
                true => s.run(web(s.interpreter.store).checkpoint, [], GOT, TELLS),
                false => s.to(SCREENS),
            }
        }
        TELLS => {
            let events = animation::take_events(s.interpreter, s.mem);
            // The scrolls are kept for `SETTLES`.
            let events = List::default().extend(s.mem, events);
            let events = row(s.mem, events);
            s.set(TOLD, events);
            s.set_number(DONE, 0.0);
            s.to(MOVED)
        }
        MOVED => {
            let done = s.number(DONE) as u32;
            let events = *s.mem.get(s.row(TOLD)).cells;
            let Some(event) = events.get(s.mem, done) else {
                s.set_number(DONE, 0.0);
                return s.to(SCREENS);
            };
            s.set_number(DONE, f64::from(done + 1));
            let outside = Value::int(target::OUTSIDE);
            let [event, target] = [0, 1].map(|i| cell(s.mem, event, i));
            let given = [event, target, outside];
            s.run(web(s.interpreter.store).dispatch, given, GOT, MOVED)
        }
        // "Run the fullscreen steps".
        SCREENS => {
            let Some((kind, target)) = fullscreen::next_event(s.interpreter, s.mem) else {
                return s.to(CALLS);
            };
            let flags = event::flag::BUBBLES | event::flag::COMPOSED;
            let new = event::create(s.interpreter, s.mem, Home::Event, kind, flags, &[]);
            let outside = Value::int(target::OUTSIDE);
            let given = [Value::object(new), Value::object(target), outside];
            s.run(web(s.interpreter.store).dispatch, given, GOT, SCREENS)
        }
        CALLS => s.run(web(s.interpreter.store).callbacks, [], GOT, RESTS),
        // "Recalculate styles", with which animations and transitions begin.
        RESTS => {
            if animation::may_begin(s.interpreter, s.mem) {
                if let Err(next) = crate::boxes::styles_ready(s) {
                    return next;
                }
                animation::playback::all_ready(s.interpreter, s.mem);
                // What the styles and the boxes made another is taken once more.
                need!(animation::timeline::take_times(s));
            }
            if let Err(next) = shown::frame(s) {
                return next;
            }
            s.to(ADJUSTS)
        }
        // css-scroll-anchoring-1 §2.2.1: what is laid out by images that came is no change of the document.
        ADJUSTS => {
            if scroll_anchor::has_any(s.interpreter, s.mem) {
                let styled = need!(crate::boxes::ready(s));
                need!(scroll_anchor::adjusts(s, &styled));
            }
            s.to(SIZES)
        }
        SIZES => match !watched::has_any(s.mem, s.mem.get(all).sizes) {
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
            need!(frames::tells_sizes(s));
            // What the observers see is what the document is now.
            let document = window::document(s.interpreter, s.mem);
            let count = Changes::count(s.mem, document);
            if s.mem.get(all).seen != count {
                s.mem.edit(all).seen = count;
            }
            // The frame shows it so, whether anything in it asked for that.
            pointed::is_laid(s.mem, document);
            match !watched::has_any(s.mem, s.mem.get(all).crossings) {
                true => s.to(COMES_NEAR),
                false => s.run(web(s.interpreter.store).crossed, [], GOT, COMES_NEAR),
            }
        }
        COMES_NEAR => match s.mem.get(all).lazy.is_empty() {
            true => s.to(PAINTS),
            false => s.run(web(s.interpreter.store).comes_near, [], GOT, PAINTS),
        },
        PAINTS => match paint_timing::waits(s.interpreter, s.mem) {
            true => s.run(web(s.interpreter.store).paints, [], GOT, LARGEST),
            false => s.to(LARGEST),
        },
        LARGEST => match largest_paint::waits(s.interpreter, s.mem) {
            true => s.run(web(s.interpreter.store).largest, [], GOT, SHIFTS),
            false => s.to(SHIFTS),
        },
        SHIFTS => match layout_shift::waits(s.interpreter, s.mem) {
            true => s.run(web(s.interpreter.store).shifts, [], GOT, TIMES),
            false => s.to(TIMES),
        },
        TIMES => {
            event_timing::painted(s.interpreter, s.mem);
            s.to(SETTLES)
        }
        _ => {
            let done = s.number(DONE) as u32;
            let Some(now) = nth(s, done) else {
                pace::ends(s.interpreter, s.mem);
                fullscreen::is_laid(s.interpreter, s.mem);
                return Next::Return(Value::UNDEFINED);
            };
            s.set_number(DONE, f64::from(done + 1));
            let promise = cell(s.mem, now, PROMISE);
            if promise == Value::UNDEFINED {
                return Next::More;
            }
            let result = scroll_result(s.interpreter, s.mem);
            let given = [promise, result, Value::FALSE, Value::TRUE];
            s.run(Machine::Settle, given, GOT, SETTLES)
        }
    }
}
