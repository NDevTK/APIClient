//! Selection API: the selection of a page's document, which is one live range and the way it goes.
//!

use crate::editing::frame_selection::{self, State, state};
use crate::editing::steps::{By, Place, Way};
use crate::exception;
use crate::focus;
use crate::given::Given;
use crate::inner_text::For;
use crate::member::{Built, does, steps, web};
use crate::platform;
use crate::range::{self, point_of, root};
use crate::window;
use renderer_dom::ranges::{self, Point, length, position};
use renderer_dom::{Kind, Tree};
use renderer_heap::{List, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::machine::{B, Next, Step, operands};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::text;

/// §4 getSelection() of the page's document. Any other has no browsing context.
fn of_page(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    Ok(frame_selection::object(call.interpreter, call.mem))
}

pub const WINDOW: &[Built] = &[does("getSelection", of_page)];

pub const DOCUMENT: &[Built] = &[does("getSelection", |call| {
    let page = window::document(call.interpreter, call.mem);
    if call.this != Value::object(page) {
        return Ok(Value::NULL);
    }
    of_page(call)
})];

/// The range that is selected, which is of the document.
fn selected(call: &mut Call<'_, '_>) -> Option<Value> {
    let state = state(call.mem, call.this_node());
    frame_selection::given_range(call.interpreter, call.mem, state)
}

/// The anchor and the focus.
fn poles(call: &Call<'_, '_>) -> Option<[Point; 2]> {
    let state = state(call.mem, call.this_node());
    frame_selection::poles(call.interpreter, call.mem, state)
}

fn select(call: &mut Call<'_, '_>, range: Value) -> Result<Value, Stop> {
    let state = state(call.mem, call.this_node());
    let was = frame_selection::places(call.interpreter, call.mem, state);
    frame_selection::set_range(call.interpreter, call.mem, state, range);
    chose(call, was)
}

/// The focus goes after the selection, unless that is where it was.
fn chose(call: &mut Call<'_, '_>, was: Option<[Place; 2]>) -> Result<Value, Stop> {
    let state = state(call.mem, call.this_node());
    let is_other = frame_selection::places(call.interpreter, call.mem, state) != was;
    match focus::follows(call.interpreter, call.mem).filter(|_| is_other) {
        Some(given) => {
            let machine = web(call.interpreter.store).refocus;
            Err(Stop::Run(machine, operands(given)))
        }
        None => Ok(Value::UNDEFINED),
    }
}

/// Selects from the anchor to the focus, which is a new range.
fn select_from(call: &mut Call<'_, '_>, anchor: Point, focus: Point) -> Result<Value, Stop> {
    let state = state(call.mem, call.this_node());
    let was = frame_selection::places(call.interpreter, call.mem, state);
    let poles = [anchor, focus].map(Place::Tree);
    frame_selection::put(call.interpreter, call.mem, state, poles);
    chose(call, was)
}

fn ends_of(mem: &renderer_heap::Mem, range: Value) -> [Point; 2] {
    range::ends(mem, range::state(mem, range.as_object().expect("a range")))
}

fn own(call: &Call<'_, '_>) -> State {
    state(call.mem, call.this_node())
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
        return select(call, Value::NULL);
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
    select(call, Value::NULL)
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
        Ok(Value::int(poles(call).is_some().into()))
    }),
    does("type", |call| {
        let is_range = frame_selection::is_range(call.interpreter, call.mem, own(call));
        match poles(call) {
            None => word(call, "None"),
            Some(_) if is_range => word(call, "Range"),
            Some(_) => word(call, "Caret"),
        }
    }),
    // Chrome 159 has no way for one that is empty.
    does("direction", |call| {
        let is_back = frame_selection::is_back(call.interpreter, call.mem, own(call));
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
        if is_ours(call, start.0) && poles(call).is_none() {
            return select(call, range);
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
        match frame_selection::given_range(s.interpreter, s.mem, of) {
            Some(range) => {
                let range = range::state(s.mem, range.as_object().expect("a range"));
                let machine = web(s.interpreter.store).range_contents;
                frame_selection::schedule(s.interpreter, s.mem, of);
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
    // modify ( alter, direction, granularity ), whose words are of any case.
    steps("modify", 0, |s| {
        let word = |s: &Step<'_, '_>, i: usize| match s.given(i) {
            // It was not given.
            Value::HOLE => String::new(),
            word => {
                let word = text::whole(s.interpreter.store, s.mem, word).to_string();
                word.to_ascii_lowercase()
            }
        };
        let extends = match &word(s, 0)[..] {
            "move" => false,
            "extend" => true,
            _ => return Next::Return(Value::UNDEFINED),
        };
        let way = match &word(s, 1)[..] {
            "forward" => Way::Forward,
            "backward" => Way::Back,
            "left" => Way::Left,
            "right" => Way::Right,
            _ => return Next::Return(Value::UNDEFINED),
        };
        let by = match &word(s, 2)[..] {
            "character" => By::Character,
            "word" => By::Word,
            "sentence" => By::Sentence,
            "line" => By::Line,
            "paragraph" => By::Paragraph,
            "lineboundary" => By::LineEnd,
            "sentenceboundary" => By::SentenceEnd,
            "paragraphboundary" => By::ParagraphEnd,
            "documentboundary" => By::DocumentEnd,
            _ => return Next::Return(Value::UNDEFINED),
        };
        let of = state(s.mem, s.object(B));
        let was = frame_selection::places(s.interpreter, s.mem, of);
        need!(frame_selection::modify(s, of, extends, by, way));
        let is_other = frame_selection::places(s.interpreter, s.mem, of) != was;
        match focus::follows(s.interpreter, s.mem).filter(|_| is_other) {
            Some(given) => s.run_last(web(s.interpreter.store).refocus, given),
            None => Next::Return(Value::UNDEFINED),
        }
    }),
    steps("toString", 0, |s| {
        let of = state(s.mem, s.object(B));
        let units = need!(frame_selection::text(s, of, For::Script));
        Next::Return(text::of_units(s.mem, &units))
    }),
];
