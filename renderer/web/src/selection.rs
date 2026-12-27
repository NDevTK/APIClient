//! Selection API: the selection of a page's document, which is one live range and the way it goes.
//!
//! Residual. Not covered: what a person selects, with `selectstart`; modify(), whose steps go by lines and words; and the selection in a text
//! control, which its own members have. The next diffs build: the first with the messages of a person's pointer, the second with the lines
//! of layout. Absence shows as: a page that finds no `modify`.

use crate::exception;
use crate::given::Given;
use crate::inner_text;
use crate::member::{Built, does, steps, web};
use crate::platform;
use crate::range::{self, ends, point_of, root};
use crate::tasks;
use crate::window;
use renderer_dom::ranges::{self, Point, length, position};
use renderer_dom::{Kind, Tree};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::text;

/// The cells of a selection's state: its range as an object or null, whether it goes backwards, and whether its event waits.
const RANGE: u32 = 0;
const BACK: u32 = 1;
const WAITS: u32 = 2;

/// §4 getSelection() of the page's document. Any other has no browsing context.
fn of_page(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let page = window::document(call.interpreter, call.mem);
    let key = platform::own_name(call.store(), "selection");
    if let Some(kept) = call.interpreter.own_name(call.mem, page, key) {
        return Ok(kept.value);
    }
    let state = List::default().extend(call.mem, [Value::NULL, Value::FALSE, Value::FALSE]);
    let state = Row::value(Row::of(call.mem, state));
    let r = platform::make(call.interpreter, call.mem, Home::Selection, state);
    platform::keep(call.interpreter, call.mem, page, key, Value::object(r));
    Ok(Value::object(r))
}

pub const WINDOW: &[Built] = &[does("getSelection", of_page)];

pub const DOCUMENT: &[Built] = &[does("getSelection", |call| {
    let page = window::document(call.interpreter, call.mem);
    if call.this != Value::object(page) {
        return Ok(Value::NULL);
    }
    of_page(call)
})];

fn state(mem: &Mem, r: Ref<renderer_js::object::Object>) -> Ref<Row> {
    Row::at(platform::state(mem, r))
}

fn cell(mem: &Mem, state: Ref<Row>, i: u32) -> Value {
    let cells = *mem.get(state).cells;
    cells.get(mem, i).expect("a selection has each")
}

/// The range that is selected, as long as it lies in the document.
fn selected(call: &Call<'_, '_>) -> Option<Value> {
    selected_of(
        call.interpreter,
        call.mem,
        state(call.mem, call.this_node()),
    )
}

fn selected_of(interpreter: &Interpreter<'_>, mem: &Mem, state: Ref<Row>) -> Option<Value> {
    let range = cell(mem, state, RANGE);
    let r = range.as_object()?;
    let [start, _] = ends(mem, range::state(mem, r));
    (root(mem, start.0) == window::document(interpreter, mem)).then_some(range)
}

fn ends_of(mem: &Mem, range: Value) -> [Point; 2] {
    ends(mem, range::state(mem, range.as_object().expect("a range")))
}

/// The anchor and the focus.
fn poles(call: &Call<'_, '_>) -> Option<[Point; 2]> {
    let [start, end] = ends_of(call.mem, selected(call)?);
    let is_back = cell(call.mem, state(call.mem, call.this_node()), BACK) == Value::TRUE;
    Some(if is_back { [end, start] } else { [start, end] })
}

/// Has the selection be another range, or none, and tells of it if that is a change: "schedule a selectionchange event".
fn select(call: &mut Call<'_, '_>, range: Value, is_back: bool) {
    let of = state(call.mem, call.this_node());
    let old = selected(call).map(|old| (ends_of(call.mem, old), cell(call.mem, of, BACK)));
    let cells = *call.mem.get(of).cells;
    cells.set(call.mem, RANGE, range);
    cells.set(call.mem, BACK, Value::boolean(is_back));
    let new = selected(call).map(|new| (ends_of(call.mem, new), Value::boolean(is_back)));
    if old != new {
        schedule(call.interpreter, call.mem, of);
    }
}

fn schedule(interpreter: &Interpreter<'_>, mem: &mut Mem, state: Ref<Row>) {
    if cell(mem, state, WAITS) == Value::TRUE {
        return;
    }
    let cells = *mem.get(state).cells;
    cells.set(mem, WAITS, Value::TRUE);
    let machine = web(interpreter.store).selection_changed;
    tasks::queue(interpreter, mem, machine, [Row::value(state)]);
}

/// The task: `selectionchange` at the document, for the selection of the state in `A`.
pub fn tell(s: &mut Step<'_, '_>) -> Next {
    let cells = *s.mem.get(s.row(A)).cells;
    cells.set(s.mem, WAITS, Value::FALSE);
    let page = window::document(s.interpreter, s.mem);
    let kind = Value::name(s.interpreter.store.name("selectionchange").0);
    s.run_last(web(s.interpreter.store).fire, [Value::object(page), kind])
}

/// A script gave the range other ends, by which the selection may be another.
pub fn changed_by(interpreter: &mut Interpreter<'_>, mem: &mut Mem, range: Value) {
    let page = window::document(interpreter, mem);
    let key = platform::own_name(interpreter.store, "selection");
    let Some(kept) = interpreter.own_name(mem, page, key) else {
        return;
    };
    let of = state(mem, kept.value.as_object().expect("a selection"));
    if cell(mem, of, RANGE) == range {
        schedule(interpreter, mem, of);
    }
}

/// Selects from the anchor to the focus, which is a new range.
fn select_from(call: &mut Call<'_, '_>, anchor: Point, focus: Point) -> Result<Value, Stop> {
    let is_back = position(call.mem, anchor, focus).is_gt();
    let (start, end) = if is_back {
        (focus, anchor)
    } else {
        (anchor, focus)
    };
    let range = range::make(call.interpreter, call.mem, start, end);
    select(call, range, is_back);
    Ok(Value::UNDEFINED)
}

/// Whether a node is of the document whose selection it is.
fn is_ours(call: &Call<'_, '_>, r: Ref<renderer_dom::Node>) -> bool {
    root(call.mem, r) == window::document(call.interpreter, call.mem)
}

fn none(call: &mut Call<'_, '_>, why: &str) -> Stop {
    exception::throw(call, "InvalidStateError", why)
}

/// collapse ( node, offset ).
fn collapse(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let r = call.given_node(0);
    if r.is_none() {
        select(call, Value::NULL, false);
        return Ok(Value::UNDEFINED);
    }
    let at = point_of(call, (r, call.number(1)))?;
    if !is_ours(call, r) {
        return Ok(Value::UNDEFINED);
    }
    select_from(call, at, at)
}

fn collapse_to(call: &mut Call<'_, '_>, end: usize) -> Result<Value, Stop> {
    let Some(range) = selected(call) else {
        return Err(none(call, "there is no selection."));
    };
    let at = ends_of(call.mem, range)[end];
    select_from(call, at, at)
}

fn clear(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    select(call, Value::NULL, false);
    Ok(Value::UNDEFINED)
}

fn pole_node(call: &Call<'_, '_>, i: usize) -> Result<Value, Stop> {
    Ok(poles(call).map_or(Value::NULL, |poles| Value::object(poles[i].0)))
}

fn pole_offset(call: &Call<'_, '_>, i: usize) -> Result<Value, Stop> {
    let offset = poles(call).map_or(0, |poles| poles[i].1);
    Ok(Value::number(offset.into()))
}

fn word(call: &Call<'_, '_>, word: &str) -> Result<Value, Stop> {
    Ok(Value::name(call.interpreter.store.name(word).0))
}

pub const MEMBERS: &[Built] = &[
    does("anchorNode", |call| pole_node(call, 0)),
    does("anchorOffset", |call| pole_offset(call, 0)),
    does("focusNode", |call| pole_node(call, 1)),
    does("focusOffset", |call| pole_offset(call, 1)),
    does("baseNode", |call| pole_node(call, 0)),
    does("baseOffset", |call| pole_offset(call, 0)),
    does("extentNode", |call| pole_node(call, 1)),
    does("extentOffset", |call| pole_offset(call, 1)),
    does("isCollapsed", |call| {
        let is_empty = poles(call).is_none_or(|[anchor, focus]| anchor == focus);
        Ok(Value::boolean(is_empty))
    }),
    does("rangeCount", |call| {
        Ok(Value::int(selected(call).is_some().into()))
    }),
    does("type", |call| match poles(call) {
        None => word(call, "None"),
        Some([anchor, focus]) if anchor == focus => word(call, "Caret"),
        Some(_) => word(call, "Range"),
    }),
    // Chrome 159 has no way for one that is empty.
    does("direction", |call| {
        let of = state(call.mem, call.this_node());
        let is_back = cell(call.mem, of, BACK) == Value::TRUE;
        match poles(call) {
            Some([anchor, focus]) if anchor != focus => {
                word(call, if is_back { "backward" } else { "forward" })
            }
            _ => word(call, "none"),
        }
    }),
    does("getRangeAt", |call| {
        let index = call.number(0);
        match selected(call).filter(|_| index == 0.0) {
            Some(range) => Ok(range),
            None => {
                let why = format!("{index} is not a valid index.");
                Err(exception::throw(call, "IndexSizeError", &why))
            }
        }
    }),
    does("addRange", |call| {
        let range = call.given(0);
        let [start, _] = ends_of(call.mem, range);
        if is_ours(call, start.0) && selected(call).is_none() {
            select(call, range, false);
        }
        Ok(Value::UNDEFINED)
    }),
    does("removeRange", |call| {
        if selected(call) != Some(call.given(0)) {
            return Err(exception::throw(call, "NotFoundError", "Range not found."));
        }
        clear(call)
    }),
    does("removeAllRanges", clear),
    does("empty", clear),
    does("getComposedRanges", |call| {
        let mut all = List::default();
        if let Some(range) = selected(call) {
            let [start, end] = ends_of(call.mem, range);
            let state = Row::value(ranges::fixed(call.mem, start, end));
            let r = platform::make(call.interpreter, call.mem, Home::StaticRange, state);
            all = all.push(call.mem, Value::object(r));
        }
        Ok(call.interpreter.array(call.mem, all))
    }),
    does("collapse", collapse),
    does("setPosition", collapse),
    does("collapseToStart", |call| collapse_to(call, 0)),
    does("collapseToEnd", |call| collapse_to(call, 1)),
    does("extend", |call| {
        let r = call.given_node(0);
        if !is_ours(call, r) {
            return Ok(Value::UNDEFINED);
        }
        let Some([anchor, _]) = poles(call) else {
            return Err(none(call, "This Selection object doesn't have any Ranges."));
        };
        let focus = point_of(call, (r, call.number(1)))?;
        select_from(call, anchor, focus)
    }),
    does("setBaseAndExtent", |call| {
        let anchor = point_of(call, (call.given_node(0), call.number(1)))?;
        let focus = point_of(call, (call.given_node(2), call.number(3)))?;
        if !is_ours(call, anchor.0) || !is_ours(call, focus.0) {
            return Ok(Value::UNDEFINED);
        }
        select_from(call, anchor, focus)
    }),
    does("selectAllChildren", |call| {
        let r = call.given_node(0);
        if call.mem.get(r).is_a(Kind::Doctype) {
            point_of(call, (r, 0.0))?;
        }
        if !is_ours(call, r) {
            return Ok(Value::UNDEFINED);
        }
        // A text has none.
        let count = match renderer_dom::node::has_data(call.mem.get(r)) {
            true => 0,
            false => length(call.interpreter.store, call.mem, r),
        };
        select_from(call, (r, 0), (r, count))
    }),
    steps("deleteFromDocument", 0, |s| {
        let of = state(s.mem, s.object(B));
        match selected_of(s.interpreter, s.mem, of) {
            Some(range) => {
                let range = range::state(s.mem, range.as_object().expect("a range"));
                let machine = web(s.interpreter.store).range_contents;
                schedule(s.interpreter, s.mem, of);
                Next::Become(machine, range::deletion(range))
            }
            None => Next::Return(Value::UNDEFINED),
        }
    }),
    does("containsNode", |call| {
        let r = call.given_node(0);
        let Some(range) = selected(call).filter(|_| is_ours(call, r)) else {
            return Ok(Value::FALSE);
        };
        let [start, end] = ends_of(call.mem, range);
        let Some(parent) = call.mem.get(r).parent().some() else {
            return Ok(Value::FALSE);
        };
        let at = ranges::index(call.mem, r);
        let (first, last) = ((parent, at), (parent, at + 1));
        let is_before = |a, b| position(call.mem, a, b).is_le();
        let is_whole = is_before(start, first) && is_before(last, end);
        // A text that the range only touches counts as well in Chrome 159.
        let is_touched = is_before(start, last) && is_before(first, end);
        let is_partial = call.given(1) == Value::TRUE || crate::range::is_text(call.mem, r);
        Ok(Value::boolean(is_whole || is_partial && is_touched))
    }),
    steps("toString", 0, |s| {
        let of = state(s.mem, s.object(B));
        let Some(range) = selected_of(s.interpreter, s.mem, of) else {
            return Next::Return(text::of_str(s.mem, ""));
        };
        let units = need!(inner_text::of_range(s, ends_of(s.mem, range)));
        Next::Return(text::of_units(s.mem, &units))
    }),
];
