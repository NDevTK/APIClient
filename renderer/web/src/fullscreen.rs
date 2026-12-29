//! The Fullscreen API: §3 API, and of §2 Model what a frame tells of. Who runs the page gives an element the screen, once a person's act has a
//! script ask for it, and has the page give it back; a page that nobody runs has it at once. Names and texts are as in Chrome 159.

use crate::given::Given;
use crate::member::{Built, does, thread, web};
use crate::permissions_policy;
use crate::tree::is_connected;
use crate::visit::{Happened, happened};
use crate::{frames, rendering, tasks, window};
use csp::permissions::{Feature, To};
use renderer_dom::node::{self, Node};
use renderer_dom::raised::{self, flag};
use renderer_dom::{QName, Space, Tree, shadow};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, OWN, Step};
use renderer_js::object::ObjectValue;

/// The numbers of `Layers::screen_events`: `fullscreenchange` and `fullscreenerror`, each with one more for its name with `webkit`.
const CHANGED: i32 = 0;
const FAILED: i32 = 2;
const KINDS: [&str; 4] = [
    "fullscreenchange",
    "webkitfullscreenchange",
    "fullscreenerror",
    "webkitfullscreenerror",
];

/// The cells of a row of `Layers::screen_asks`: what it is, the element or the document, the promise or undefined, and whether it goes by a name
/// with `webkit`, its number among all that the documents under one root asked for, and what came of it: a hole while nobody said so.
const WHAT: u32 = 0;
const OF: u32 = 1;
const PROMISE: u32 = 2;
const IS_PREFIXED: u32 = 3;
const NUMBER: u32 = 4;
const CAME: u32 = 5;
const CELLS: u32 = 6;

/// What an ask is: for the screen, to give it back, to go back to the element that had it before, which nobody else is asked for, and one for the
/// screen that no act of a person is behind.
const ENTERS: i32 = 0;
const LEAVES: i32 = 1;
const GOES_BACK: i32 = 2;
const REFUSED: i32 = 3;

type Row = [Value; CELLS as usize];

const NOT_ACTIVE: &str = "Document not active";
const NOT_ALLOWED: &str = "Permissions check failed";

pub const DOCUMENT: &[Built] = &[
    does("fullscreenEnabled", is_enabled),
    does("webkitFullscreenEnabled", is_enabled),
    does("fullscreen", has_screen),
    does("webkitIsFullScreen", has_screen),
    does("webkitFullscreenElement", element),
    does("webkitCurrentFullScreenElement", element),
    does("exitFullscreen", |call| Ok(exits(call, false))),
    does("webkitExitFullscreen", |call| Ok(exits(call, true))),
    does("webkitCancelFullScreen", |call| Ok(exits(call, true))),
];

pub const ELEMENT: &[Built] = &[
    does("requestFullscreen", |call| Ok(requests(call, false))),
    does("webkitRequestFullscreen", |call| Ok(requests(call, true))),
    does("webkitRequestFullScreen", |call| Ok(requests(call, true))),
];

/// The mixin DocumentOrShadowRoot.
pub const SCOPE: &[Built] = &[does("fullscreenElement", element)];

fn may(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let feature = Feature::named("fullscreen").expect("Chrome has it");
    permissions_policy::own(interpreter, mem).allows(feature, To::Own)
}

fn is_enabled(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let is_there = !frames::is_gone(call.mem, frames::current(call.interpreter, call.mem));
    let may = is_there && may(call.interpreter, call.mem);
    Ok(Value::boolean(may))
}

fn has_screen(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let all = raised::full(call.mem, call.this_node());
    Ok(Value::boolean(!all.is_empty()))
}

fn element(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (mem, this) = (&*call.mem, call.this_node());
    let found = raised::full(mem, mem.get(this).owner());
    let found = found
        .last()
        .map(|found| shadow::retarget(mem, *found, Some(this)));
    let found = found.filter(|found| shadow::root_of(mem, *found) == shadow::root_of(mem, this));
    Ok(found.map_or(Value::NULL, Value::object))
}

/// The container of the frame that shows a document, where it is in this renderer.
fn container(mem: &Mem, document: Ref<Node>) -> Option<Ref<Node>> {
    let window = window::showing(mem, document)?;
    mem.get(mem.get(window).frame).element.some()
}

/// §3 "fullscreen element ready check", and what requestFullscreen() asks of the element.
fn why_not(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> Option<&'static str> {
    let name = mem.get(r).name();
    let is_drawing = name.space() == Space::Svg && name.local() == interpreter.store.name("svg");
    let is_shown = window::showing(mem, mem.get(r).owner()).is_some();
    Some(if !is_connected(mem, r) {
        "Element is not connected"
    } else if name == QName::html(interpreter.store.name("dialog")) {
        "Dialog elements are invalid"
    } else if !name.is_html() && !is_drawing {
        "Element is not an HTML or SVG element"
    } else if !is_shown {
        NOT_ACTIVE
    } else if !may(interpreter, mem) {
        "Disallowed by permissions policy"
    } else if raised::has(mem, r, flag::SHOWS) {
        "The element is already open as a Popover, and therefore cannot be opened via the fullscreen API."
    } else {
        return None;
    })
}

/// The document around this one and all others that this renderer has.
fn root(mem: &Mem, document: Ref<Node>) -> Ref<Node> {
    let around = |of: &Ref<Node>| container(mem, *of).map(|around| mem.get(around).owner());
    let all = std::iter::successors(Some(document), around);
    all.last().expect("the document itself")
}

/// The number of another asking.
fn number(mem: &mut Mem, document: Ref<Node>) -> u32 {
    let root = root(mem, document);
    let count = &mut raised::edit_layers(mem, root).screen_count;
    *count += 1;
    *count
}

/// Has it wait, and says its number.
fn put(mem: &mut Mem, document: Ref<Node>, [what, of, promise, is_prefixed]: [Value; 4]) -> u32 {
    let number = number(mem, document);
    let row: Row = [
        what,
        of,
        promise,
        is_prefixed,
        Value::number(number.into()),
        Value::HOLE,
    ];
    let asks = std::mem::take(&mut raised::edit_layers(mem, document).screen_asks);
    let asks = asks.extend(mem, row);
    raised::edit_layers(mem, document).screen_asks = asks;
    number
}

fn first(mem: &Mem, document: Ref<Node>) -> Option<Row> {
    let asks = *raised::layers(mem, document)?.screen_asks;
    let row = [WHAT, OF, PROMISE, IS_PREFIXED, NUMBER, CAME].map(|at| asks.get(mem, at));
    row[0].map(|_| row.map(|cell| cell.expect("a row is whole")))
}

fn new_promise(call: &mut Call<'_, '_>, is_prefixed: bool) -> Value {
    match is_prefixed {
        true => Value::UNDEFINED,
        false => call.interpreter.new_promise(call.mem),
    }
}

/// §3 requestFullscreen().
fn requests(call: &mut Call<'_, '_>, is_prefixed: bool) -> Value {
    let promise = new_promise(call, is_prefixed);
    let (r, interpreter, mem) = (call.this_node(), &mut *call.interpreter, &mut *call.mem);
    let document = window::document(interpreter, mem);
    if let Some(why) = why_not(interpreter, mem, r) {
        refuses(interpreter, mem, document, (r, promise, is_prefixed), why);
        return promise;
    }
    let is_active = window::is_active(interpreter, mem);
    let what = if is_active { ENTERS } else { REFUSED };
    let row = [
        Value::int(what),
        node::value(r),
        promise,
        Value::boolean(is_prefixed),
    ];
    let number = put(mem, document, row);
    if is_active {
        window::spends(interpreter, mem);
        asks(interpreter, mem, true, number);
    } else {
        goes_on(interpreter, mem, Value::HOLE);
    }
    promise
}

fn refuses(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
    (r, promise, is_prefixed): (Ref<Node>, Value, bool),
    why: &str,
) {
    let kind = FAILED + i32::from(is_prefixed);
    notes(interpreter, mem, document, (kind, r));
    if promise != Value::UNDEFINED {
        let error = interpreter.type_error(mem, why);
        interpreter.reject(mem, promise, error);
    }
}

/// §3 exitFullscreen().
fn exits(call: &mut Call<'_, '_>, is_prefixed: bool) -> Value {
    let promise = new_promise(call, is_prefixed);
    let (document, interpreter, mem) = (call.this_node(), &mut *call.interpreter, &mut *call.mem);
    if !raised::full(mem, document).is_empty() {
        leaves(interpreter, mem, document, promise);
    } else if !is_prefixed {
        let why = format!("Failed to execute 'exitFullscreen' on 'Document': {NOT_ACTIVE}");
        let error = interpreter.type_error(mem, &why);
        interpreter.reject(mem, promise, error);
    }
    promise
}

/// Who runs the page is asked for the screen, or given it back.
fn asks(interpreter: &mut Interpreter<'_>, mem: &mut Mem, is_on: bool, number: u32) {
    match thread(interpreter).notes {
        true => happened(interpreter, mem, || Happened::Fills(is_on, number)),
        false => {
            let document = window::document(interpreter, mem);
            comes(interpreter, mem, document, (is_on, number));
        }
    }
}

/// The screen is given back by the browser itself, for which nothing waits in the document.
fn asks_apart(interpreter: &mut Interpreter<'_>, mem: &mut Mem, document: Ref<Node>) {
    let number = number(mem, document);
    asks(interpreter, mem, false, number);
}

/// This is the answer to that number, for which nothing waits in the document whose realm runs where it asked by itself.
fn comes(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
    (is_on, number): (bool, u32),
) {
    let asks = raised::layers(mem, document).map(|of| *of.screen_asks);
    let asks = asks.unwrap_or_default();
    let mut rows = 0..asks.len() / CELLS;
    let is_it = |row: &u32| {
        let own = asks.get(mem, row * CELLS + NUMBER);
        own.and_then(Value::as_number) == Some(number.into())
    };
    match rows.find(is_it) {
        Some(row) => {
            asks.set(mem, row * CELLS + CAME, Value::boolean(is_on));
            goes_on(interpreter, mem, Value::HOLE);
        }
        None => goes_on(interpreter, mem, Value::boolean(is_on)),
    }
}

/// `answers` comes with this for the document whose realm runs.
fn goes_on(interpreter: &Interpreter<'_>, mem: &mut Mem, answer: Value) {
    tasks::queue(
        interpreter,
        mem,
        web(interpreter.store).screen_answers,
        [answer],
    );
}

/// §3 "collect documents to unfullscreen", and whether the last of them is the one around all, whose window is not to have the screen any more.
fn around(mem: &Mem, document: Ref<Node>) -> (Vec<Ref<Node>>, bool) {
    let mut all = vec![document];
    loop {
        let last = *all.last().expect("the first of them");
        if raised::full(mem, last).len() != 1 {
            return (all, false);
        }
        let Some(container) = container(mem, last) else {
            return (all, true);
        };
        if raised::has(mem, container, flag::FRAME_FULL) {
            return (all, false);
        }
        all.push(mem.get(container).owner());
    }
}

/// §3 "exit fullscreen" of a document that has a fullscreen element, but for what goes with the answer. The realm of the document runs.
fn leaves(interpreter: &mut Interpreter<'_>, mem: &mut Mem, document: Ref<Node>, promise: Value) {
    let (_, is_whole) = around(mem, document);
    let what = if is_whole { LEAVES } else { GOES_BACK };
    let is_prefixed = Value::boolean(promise == Value::UNDEFINED);
    let row = [
        Value::int(what),
        node::value(document),
        promise,
        is_prefixed,
    ];
    let number = put(mem, document, row);
    match is_whole {
        true => asks(interpreter, mem, false, number),
        false => goes_on(interpreter, mem, Value::HOLE),
    }
}

fn notes(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
    (kind, r): (i32, Ref<Node>),
) {
    raised::notes_screen(mem, document, kind, r);
    frames::within_that_of(interpreter, mem, document, |interpreter, mem| {
        rendering::ask(interpreter, mem);
    });
}

/// §3 requestFullscreen(), "for each element in fullscreenElements": the element, and the containers around it. `is_own`: it was asked for itself.
fn enters(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    (is_own, is_prefixed): (bool, bool),
) {
    let outer = |r: &Ref<Node>| container(mem, mem.get(*r).owner());
    let all: Vec<_> = std::iter::successors(Some(r), outer).collect();
    for at in all.into_iter().rev() {
        let document = mem.get(at).owner();
        let is_asked = is_own && at == r;
        if raised::full(mem, document).last() != Some(&at) {
            raised::fills(mem, at, is_prefixed);
            notes(
                interpreter,
                mem,
                document,
                (CHANGED + i32::from(is_prefixed), at),
            );
        }
        match is_asked {
            true if frames::is_container(mem, at) => raised::set(mem, at, flag::FRAME_FULL, true),
            true => {}
            false => raised::set(mem, at, flag::AROUND, true),
        }
    }
}

/// The documents below one that have a fullscreen element, each behind the one around it.
fn below(interpreter: &Interpreter<'_>, mem: &Mem, document: Ref<Node>) -> Vec<Ref<Node>> {
    below_where(interpreter, mem, document, |of| {
        !raised::full(mem, of).is_empty()
    })
}

/// Those below one that are so and stand in one that is.
fn below_where(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    document: Ref<Node>,
    is_so: impl Fn(Ref<Node>) -> bool,
) -> Vec<Ref<Node>> {
    let mut found = Vec::new();
    let mut open = vec![document];
    while let Some(next) = open.pop() {
        let frames = frames::below(interpreter, mem, next).into_iter();
        let realms = frames.filter_map(|frame| frames::realm_here(mem, frame));
        let inner: Vec<_> = realms
            .map(|realm| mem.get(window::of_realm(mem, realm)).document)
            .filter(|of| is_so(*of))
            .collect();
        open.extend(inner.iter().rev());
        found.extend(inner);
    }
    found
}

/// The first element, or all, of a document give the screen back.
fn gives(interpreter: &mut Interpreter<'_>, mem: &mut Mem, document: Ref<Node>, is_whole: bool) {
    let all = raised::full(mem, document);
    let Some(last) = all.last().copied() else {
        return;
    };
    let kind = CHANGED + i32::from(raised::has(mem, last, flag::PREFIXED));
    notes(interpreter, mem, document, (kind, last));
    let count = if is_whole { all.len() } else { 1 };
    for r in all.into_iter().rev().take(count) {
        raised::fills_no_more(mem, r);
    }
    let shown = container(mem, document).filter(|_| raised::full(mem, document).is_empty());
    if let Some(shown) = shown {
        raised::set(mem, shown, flag::AROUND, false);
    }
}

/// §3 "exit fullscreen", steps 9 to 14.
fn left(interpreter: &mut Interpreter<'_>, mem: &mut Mem, document: Ref<Node>) {
    let (all, is_whole) = around(mem, document);
    let inner = below(interpreter, mem, document);
    for of in all {
        gives(interpreter, mem, of, is_whole);
    }
    for of in inner {
        gives(interpreter, mem, of, true);
    }
}

/// The task that goes on with what waits in the document whose realm runs, as far as nobody else is asked. `A` is false where the screen is taken
/// from the document, which what waits is none of, and a hole otherwise.
pub fn answers(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const HIDDEN: i32 = 1;
    let document = window::document(s.interpreter, s.mem);
    if s.at(A) == Value::FALSE {
        // "Fully exit fullscreen": the person's own act, or that of a document around this one.
        let inner = below(s.interpreter, s.mem, document);
        for of in [document].into_iter().chain(inner) {
            gives(s.interpreter, s.mem, of, true);
        }
        s.set(A, Value::HOLE);
    }
    let Some(row) = first(s.mem, document) else {
        return Next::Return(Value::UNDEFINED);
    };
    let what = row[WHAT as usize].as_int().expect("what it is");
    let answer = row[CAME as usize];
    if matches!(what, ENTERS | LEAVES) && answer == Value::HOLE {
        return Next::Return(Value::UNDEFINED);
    }
    let r = node::of_value(row[OF as usize]);
    let is_prefixed = row[IS_PREFIXED as usize] == Value::TRUE;
    let mut why = None;
    match what {
        REFUSED => why = Some(NOT_ALLOWED),
        ENTERS if answer == Value::FALSE => why = Some(NOT_ALLOWED),
        ENTERS => {
            why = why_not(s.interpreter, s.mem, r);
            if why.is_none() && s.stage() != HIDDEN {
                let machine = web(s.interpreter.store).raised.hide_until;
                let given = [Value::HOLE, Value::int(0), Value::object(document)];
                return s.run(machine, given, GOT, HIDDEN);
            }
        }
        _ => {}
    }
    let all = std::mem::take(&mut raised::edit_layers(s.mem, document).screen_asks);
    let rest = all.without_first(s.mem, CELLS);
    raised::edit_layers(s.mem, document).screen_asks = rest;
    let promise = row[PROMISE as usize];
    match (why, what) {
        (Some(why), _) => {
            let of = (r, promise, is_prefixed);
            refuses(s.interpreter, s.mem, document, of, why);
            // Nobody has the screen that was given for it.
            let root = root(s.mem, document);
            if answer == Value::TRUE && what == ENTERS && raised::full(s.mem, root).is_empty() {
                asks_apart(s.interpreter, s.mem, document);
            }
            return s.to(0);
        }
        (None, ENTERS) => enters(s.interpreter, s.mem, r, (true, is_prefixed)),
        (None, _) => left(s.interpreter, s.mem, document),
    }
    if promise != Value::UNDEFINED {
        s.interpreter.fulfil(s.mem, promise, Value::UNDEFINED);
    }
    s.to(0)
}

/// The next event of the document whose realm runs, and what it is fired at: §2 "run the fullscreen steps".
pub fn next_event(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
) -> Option<(&'static str, Ref<Node>)> {
    let document = window::document(interpreter, mem);
    let layers = raised::layers(mem, document)?;
    if layers.is_screen_left != 0 {
        raised::edit_layers(mem, document).is_screen_left = 0;
        let is_there = !raised::full(mem, document).is_empty();
        match container(mem, document) {
            // The one that had it before does not have it again.
            _ if is_there => {
                let (_, is_whole) = around(mem, document);
                left(interpreter, mem, document);
                if is_whole {
                    asks_apart(interpreter, mem, document);
                }
            }
            Some(shown) => frame_leaves(interpreter, mem, shown),
            None => asks_apart(interpreter, mem, document),
        }
    }
    let events = std::mem::take(&mut raised::edit_layers(mem, document).screen_events);
    let kind = events.get(mem, 0).and_then(Value::as_int);
    let r = events.get(mem, 1).map(node::of_value);
    let rest = if events.is_empty() {
        events
    } else {
        events.without_first(mem, 2)
    };
    raised::edit_layers(mem, document).screen_events = rest;
    let (kind, r) = kind.zip(r)?;
    let is_here = is_connected(mem, r) && mem.get(r).owner() == document;
    Some((KINDS[kind as usize], if is_here { r } else { document }))
}

/// The document of this container has the screen no more.
fn frame_leaves(interpreter: &mut Interpreter<'_>, mem: &mut Mem, shown: Ref<Node>) {
    raised::set(mem, shown, flag::AROUND, false);
    let document = mem.get(shown).owner();
    let is_own = raised::has(mem, shown, flag::FRAME_FULL);
    if is_own || raised::full(mem, document).last() != Some(&shown) {
        return;
    }
    frames::within_that_of(interpreter, mem, document, |interpreter, mem| {
        leaves(interpreter, mem, document, Value::UNDEFINED);
    });
}

/// What another renderer shows in the frame of this window has the screen, or gave it back.
pub fn frame_fills(interpreter: &mut Interpreter<'_>, mem: &mut Mem, window: u32, is_on: bool) {
    let all = frames::all(interpreter, mem).into_iter();
    let mut all = all.filter(|frame| frames::is_alive(mem, *frame));
    let found = all.find(|frame| mem.get(*frame).number == window);
    let Some(shown) = found.and_then(|frame| mem.get(frame).element.some()) else {
        return;
    };
    match is_on {
        true => enters(interpreter, mem, shown, (false, false)),
        false => frame_leaves(interpreter, mem, shown),
    }
}

/// Who runs the page wants to know when the document with the container of this window has the layout that it has by all that was done to the
/// page before. That goes from the outermost document here to that one, since each has its size from the one around it.
pub fn frame_settles(interpreter: &mut Interpreter<'_>, mem: &mut Mem, window: u32, number: u32) {
    let all = frames::all(interpreter, mem).into_iter();
    let mut all = all.filter(|frame| frames::is_alive(mem, *frame));
    let found = all.find(|frame| mem.get(*frame).number == window);
    let Some(shown) = found.and_then(|frame| mem.get(frame).element.some()) else {
        happened(interpreter, mem, || Happened::FrameSettled(number));
        return;
    };
    let root = root(mem, mem.get(shown).owner());
    // Behind the tasks of `goes_on`.
    frames::within_that_of(interpreter, mem, root, |interpreter, mem| {
        let given = [Value::number(number.into()), Value::object(shown)];
        tasks::queue(
            interpreter,
            mem,
            web(interpreter.store).screen_settles,
            given,
        );
    });
}

/// The task of that in the outermost document: `A` has the number, and `B` the container.
pub fn settles(s: &mut Step<'_, '_>) -> Next {
    let document = window::document(s.interpreter, s.mem);
    let row = [s.at(A), s.at(B)];
    waits_laid(s.interpreter, s.mem, document, row);
    Next::Return(Value::UNDEFINED)
}

fn waits_laid(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
    row: [Value; 2],
) {
    let waits = std::mem::take(&mut raised::edit_layers(mem, document).screen_waits);
    let waits = waits.extend(mem, row);
    raised::edit_layers(mem, document).screen_waits = waits;
    frames::within_that_of(interpreter, mem, document, |interpreter, mem| {
        rendering::ask(interpreter, mem);
    });
}

/// The frame of the document whose realm runs is over, and said how large what is in it is.
pub fn is_laid(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let document = window::document(interpreter, mem);
    if raised::layers(mem, document).is_none_or(|of| of.screen_waits.is_empty()) {
        return;
    }
    let waits = std::mem::take(&mut raised::edit_layers(mem, document).screen_waits);
    let waits: Vec<Value> = waits.iter(mem).collect();
    for &[number, shown] in waits.as_chunks().0 {
        let own = mem.get(node::of_value(shown)).owner();
        let around = |of: &Ref<Node>| container(mem, *of).map(|around| mem.get(around).owner());
        // The document in this one on the way to that of the container, which may be gone by now.
        let mut way = std::iter::successors(Some(own), around);
        let next = way.find(|of| around(of) == Some(document));
        match next.filter(|_| own != document) {
            Some(next) => waits_laid(interpreter, mem, next, [number, shown]),
            None => {
                let number = number.as_number().expect("`frame_settles` gave it") as u32;
                happened(interpreter, mem, || Happened::FrameSettled(number));
            }
        }
    }
}

/// Who runs the page gave the document whose realm runs the screen, or takes it: the answer to the asking of this number by one of the documents
/// here, or by 0 to none.
pub fn is_answered(interpreter: &mut Interpreter<'_>, mem: &mut Mem, is_on: bool, number: u32) {
    let document = window::document(interpreter, mem);
    let inner = below_where(interpreter, mem, document, |_| true);
    let has_it = |of: &Ref<Node>| {
        let asks = raised::layers(mem, *of).map(|of| *of.screen_asks);
        let asks = asks.unwrap_or_default();
        let mut own = (0..asks.len() / CELLS).map(|row| asks.get(mem, row * CELLS + NUMBER));
        own.any(|own| own.and_then(Value::as_number) == Some(number.into()))
    };
    let mut all = [document].into_iter().chain(inner);
    let of = all.find(has_it).unwrap_or(document);
    frames::within_that_of(interpreter, mem, of, |interpreter, mem| {
        comes(interpreter, mem, of, (is_on, number));
    });
}
