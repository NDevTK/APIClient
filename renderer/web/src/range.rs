//! DOM §5 Ranges: the interfaces of a range, and what one does to the tree that it lies in. `renderer_dom::ranges` keeps the live ones.

use crate::exception;
use crate::given::Given;
use crate::markup;
use crate::member::{Built, NEW, does, steps, web};
use crate::platform;
use crate::tree::{self, Mode};
use crate::{boxes, character_data, geometry, node as nodes, view, window};
use renderer_content::store::Name;
use renderer_dom::node::{self, Node};
use renderer_dom::ranges::{self, End, Point, index, length, position};
use renderer_dom::{Kind, QName, Tree};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Next, OWN, Step, operands};
use renderer_js::need;
use renderer_js::object::{Class, Object, ObjectValue, Row};
use renderer_js::store::Store;
use renderer_js::text;
use std::cmp::Ordering;

type Range = Ref<Row>;

pub fn state(mem: &Mem, r: Ref<Object>) -> Range {
    Row::at(platform::state(mem, r))
}

fn this(call: &Call<'_, '_>) -> Range {
    state(call.mem, call.this_node())
}

pub fn ends(mem: &Mem, range: Range) -> [Point; 2] {
    [End::Start, End::End].map(|end| ranges::get(mem, range, end))
}

/// A new live range as an object.
pub fn make(interpreter: &mut Interpreter<'_>, mem: &mut Mem, start: Point, end: Point) -> Value {
    let state = Row::value(ranges::live(mem, start, end));
    Value::object(platform::make(interpreter, mem, Home::Range, state))
}

pub const ABSTRACT: &[Built] = &[
    does("startOffset", |call| offset(call, 0)),
    does("endOffset", |call| offset(call, 1)),
    does("collapsed", |call| {
        let [start, end] = ends(call.mem, this(call));
        Ok(Value::boolean(start == end))
    }),
];

fn offset(call: &Call<'_, '_>, end: usize) -> Result<Value, Stop> {
    let offset = ends(call.mem, this(call))[end].1;
    Ok(Value::number(offset.into()))
}

pub const NODES: &[Built] = &[
    does("startContainer", |call| {
        Ok(Value::object(ends(call.mem, this(call))[0].0))
    }),
    does("endContainer", |call| {
        Ok(Value::object(ends(call.mem, this(call))[1].0))
    }),
];

/// §5.5: the members of the dictionary lie in the order of their names.
pub const STATIC: &[Built] = &[does(NEW, |call| {
    let point = |call: &Call<'_, '_>, node: u32, offset: u32| {
        let r = call.given_field(0, node).as_object();
        let offset = call.given_field(0, offset).as_number();
        (r.expect("a node"), offset.expect("a number") as u32)
    };
    let (start, end) = (point(call, 2, 3), point(call, 0, 1));
    for (r, _) in [start, end] {
        if matches!(call.mem.get(r).kind(), Kind::Doctype | Kind::Attribute) {
            let why =
                "Neither startContainer nor endContainer can be a DocumentType or Attribute node.";
            return Err(exception::throw(call, "InvalidNodeTypeError", why));
        }
    }
    let state = Row::value(ranges::fixed(call.mem, start, end));
    let r = platform::make(call.interpreter, call.mem, Home::StaticRange, state);
    platform::made(call, r)
})];

pub fn root(mem: &Mem, r: Ref<Node>) -> Ref<Node> {
    renderer_dom::shadow::root_of(mem, r)
}

fn includes(mem: &Mem, ancestor: Ref<Node>, r: Ref<Node>) -> bool {
    let above = |r: &Ref<Node>| mem.get(*r).parent().some();
    std::iter::successors(Some(r), above).any(|r| r == ancestor)
}

/// "Common ancestor" of a range.
fn common(mem: &Mem, range: Range) -> Ref<Node> {
    let [start, end] = ends(mem, range);
    let mut at = start.0;
    while !includes(mem, at, end.0) {
        at = mem.get(at).parent();
    }
    at
}

/// The point that a method was given, or why it is none.
fn point(call: &mut Call<'_, '_>) -> Result<Point, Stop> {
    let given = (call.given_node(0), call.number(1));
    point_of(call, given)
}

pub fn point_of(call: &mut Call<'_, '_>, (r, offset): (Ref<Node>, f64)) -> Result<Point, Stop> {
    let store = call.interpreter.store;
    if call.mem.get(r).is_a(Kind::Doctype) {
        let why = "The node provided is of type '#doctype'.";
        let name = store.text(call.mem.get(r).name().local()).to_string();
        let why = why.replace("#doctype", &name);
        return Err(exception::throw(call, "InvalidNodeTypeError", &why));
    }
    let count = length(store, call.mem, r);
    if offset > f64::from(count) {
        let why = match call.mem.get(r).kind() {
            Kind::Text | Kind::CDataSection | Kind::Comment | Kind::ProcessingInstruction => {
                format!("The offset {offset} is larger than the node's length ({count}).")
            }
            _ => format!("There is no child at offset {offset}."),
        };
        return Err(exception::throw(call, "IndexSizeError", &why));
    }
    Ok((r, offset as u32))
}

/// The place of a node in its parent.
fn place(call: &mut Call<'_, '_>) -> Result<Point, Stop> {
    let r = call.given_node(0);
    let Some(parent) = call.mem.get(r).parent().some() else {
        let why = "the given Node has no parent.";
        return Err(exception::throw(call, "InvalidNodeTypeError", why));
    };
    Ok((parent, index(call.mem, r)))
}

/// "Set the start or end".
fn set(call: &mut Call<'_, '_>, end: End, to: Point) -> Result<Value, Stop> {
    let range = this(call);
    let [start, last] = ends(call.mem, range);
    let is_alone = root(call.mem, start.0) != root(call.mem, to.0);
    let (start, last) = match end {
        End::Start if is_alone || position(call.mem, to, last).is_gt() => (to, to),
        End::Start => (to, last),
        End::End if is_alone || position(call.mem, to, start).is_lt() => (to, to),
        End::End => (start, to),
    };
    stand(call, start, last)
}

/// Gives the range of a member new ends.
fn stand(call: &mut Call<'_, '_>, start: Point, end: Point) -> Result<Value, Stop> {
    let range = this(call);
    if ends(call.mem, range) != [start, end] {
        ranges::set(call.mem, range, start, end);
        crate::editing::frame_selection::changed_by(call.interpreter, call.mem, call.this);
    }
    Ok(Value::UNDEFINED)
}

fn set_beside(call: &mut Call<'_, '_>, end: End, by: u32) -> Result<Value, Stop> {
    let (parent, at) = place(call)?;
    set(call, end, (parent, at + by))
}

/// The point that isPointInRange() and comparePoint() were given relative to the range, or none in another tree.
fn compare(call: &mut Call<'_, '_>) -> Result<Option<Ordering>, Stop> {
    let [start, end] = ends(call.mem, this(call));
    if root(call.mem, call.given_node(0)) != root(call.mem, start.0) {
        return Ok(None);
    }
    let at = point(call)?;
    Ok(Some(if position(call.mem, at, start).is_lt() {
        Ordering::Less
    } else if position(call.mem, at, end).is_gt() {
        Ordering::Greater
    } else {
        Ordering::Equal
    }))
}

const ANOTHER: &str = "The source range is in a different document than this range.";

pub const RANGE: &[Built] = &[
    does(NEW, |call| {
        let page = window::document(call.interpreter, call.mem);
        let state = Row::value(ranges::live(call.mem, (page, 0), (page, 0)));
        let r = platform::make(call.interpreter, call.mem, Home::Range, state);
        platform::made(call, r)
    }),
    does("commonAncestorContainer", |call| {
        Ok(Value::object(common(call.mem, this(call))))
    }),
    does("setStart", |call| {
        let to = point(call)?;
        set(call, End::Start, to)
    }),
    does("setEnd", |call| {
        let to = point(call)?;
        set(call, End::End, to)
    }),
    does("setStartBefore", |call| set_beside(call, End::Start, 0)),
    does("setStartAfter", |call| set_beside(call, End::Start, 1)),
    does("setEndBefore", |call| set_beside(call, End::End, 0)),
    does("setEndAfter", |call| set_beside(call, End::End, 1)),
    does("collapse", |call| {
        let range = this(call);
        let [start, end] = ends(call.mem, range);
        let to = if call.given(0) == Value::TRUE {
            start
        } else {
            end
        };
        stand(call, to, to)
    }),
    does("selectNode", |call| {
        let (parent, at) = place(call)?;
        stand(call, (parent, at), (parent, at + 1))
    }),
    does("selectNodeContents", |call| {
        let r = call.given_node(0);
        if call.mem.get(r).is_a(Kind::Doctype) {
            let name = call.interpreter.store.text(call.mem.get(r).name().local());
            let why = format!("The node provided is of type '{name}'.");
            return Err(exception::throw(call, "InvalidNodeTypeError", &why));
        }
        let count = length(call.interpreter.store, call.mem, r);
        stand(call, (r, 0), (r, count))
    }),
    does("compareBoundaryPoints", |call| {
        let how = call.number(0);
        let other = state(call.mem, call.given(1).as_object().expect("a range"));
        let ([start, end], [from, to]) = (ends(call.mem, this(call)), ends(call.mem, other));
        let (one, two) = match how {
            0.0 => (start, from),
            1.0 => (end, from),
            2.0 => (end, to),
            3.0 => (start, to),
            _ => {
                let why = "The comparison method provided must be one of 'START_TO_START', 'START_TO_END', 'END_TO_END', or 'END_TO_START'.";
                return Err(exception::throw(call, "NotSupportedError", why));
            }
        };
        if root(call.mem, one.0) != root(call.mem, two.0) {
            return Err(exception::throw(call, "WrongDocumentError", ANOTHER));
        }
        Ok(Value::int(position(call.mem, one, two) as i32))
    }),
    steps("deleteContents", 0, |s| contents(s, How::Deletes)),
    steps("extractContents", 0, |s| contents(s, How::Extracts)),
    steps("cloneContents", 0, |s| contents(s, How::Clones)),
    steps("insertNode", 0, |s| {
        let given = [
            Row::value(state(s.mem, s.object(B))),
            s.given(0),
            context(s),
        ];
        s.run_last(web(s.interpreter.store).range_insert, given)
    }),
    steps("surroundContents", 2, surround),
    does("cloneRange", |call| {
        let [start, end] = ends(call.mem, this(call));
        Ok(make(call.interpreter, call.mem, start, end))
    }),
    does("detach", |_| Ok(Value::UNDEFINED)),
    does("isPointInRange", |call| {
        let found = compare(call)?;
        Ok(Value::boolean(found == Some(Ordering::Equal)))
    }),
    does("comparePoint", |call| match compare(call)? {
        Some(found) => Ok(Value::int(found as i32)),
        None => {
            let why = "The node provided and the Range are not in the same tree.";
            Err(exception::throw(call, "WrongDocumentError", why))
        }
    }),
    does("intersectsNode", |call| {
        let r = call.given_node(0);
        let [start, end] = ends(call.mem, this(call));
        if root(call.mem, r) != root(call.mem, start.0) {
            return Ok(Value::FALSE);
        }
        let Some(parent) = call.mem.get(r).parent().some() else {
            return Ok(Value::TRUE);
        };
        let at = index(call.mem, r);
        let is_one = position(call.mem, (parent, at), end).is_lt()
            && position(call.mem, (parent, at + 1), start).is_gt();
        Ok(Value::boolean(is_one))
    }),
    steps("getClientRects", 0, |s| {
        let ends = ends(s.mem, state(s.mem, s.object(B)));
        let all = need!(view::range_rects(s, ends));
        Next::Return(geometry::list(s.interpreter, s.mem, &all))
    }),
    steps("getBoundingClientRect", 0, |s| {
        let ends = ends(s.mem, state(s.mem, s.object(B)));
        let all = need!(view::range_rects(s, ends));
        let rect = boxes::around(&all);
        Next::Return(geometry::make(s.interpreter, s.mem, Home::DOMRect, rect))
    }),
    does("toString", |call| {
        let range = this(call);
        string(call, range)
    }),
    steps("createContextualFragment", 1, fragment),
];

/// The number of the member whose machine runs, for what an exception says.
fn context(s: &Step<'_, '_>) -> Value {
    let store = s.interpreter.store;
    Value::int(web(store).context_of(store, s.mem, s.object(A)))
}

fn has_data(mem: &Mem, r: Ref<Node>) -> bool {
    node::has_data(mem.get(r))
}

pub fn is_text(mem: &Mem, r: Ref<Node>) -> bool {
    matches!(mem.get(r).kind(), Kind::Text | Kind::CDataSection)
}

/// The child at an offset, or none behind the last.
fn child(mem: &Mem, (r, offset): Point) -> Option<Ref<Node>> {
    node::children(mem, r).nth(offset as usize)
}

/// What stands behind a node and all that is in it, in the tree's order.
fn behind(mem: &Mem, r: Ref<Node>) -> Option<Ref<Node>> {
    let above = |r: &Ref<Node>| mem.get(*r).parent().some();
    std::iter::successors(Some(r), above).find_map(|r| mem.get(r).next().some())
}

/// The first node in the tree's order that begins at a point or behind it.
pub fn from(mem: &Mem, (r, offset): Point) -> Option<Ref<Node>> {
    if has_data(mem, r) {
        return behind(mem, r);
    }
    child(mem, (r, offset)).or_else(|| behind(mem, r))
}

/// §5.6 "stringification behavior" of a range.
pub fn string(call: &mut Call<'_, '_>, range: Range) -> Result<Value, Stop> {
    let store = call.interpreter.store;
    let [start, end] = ends(call.mem, range);
    let part = |mem: &mut Mem, r: Ref<Node>, from: u32, to: u32| {
        let data = mem.get(r).data();
        text::cut(store, mem, data, from, to - from)
    };
    if start.0 == end.0 && is_text(call.mem, start.0) {
        return Ok(part(call.mem, start.0, start.1, end.1));
    }
    let mut all = Value::name(Name::EMPTY.0);
    if is_text(call.mem, start.0) {
        let count = length(store, call.mem, start.0);
        all = part(call.mem, start.0, start.1, count);
    }
    let stop = if has_data(call.mem, end.0) {
        Some(end.0)
    } else {
        from(call.mem, end)
    };
    let mut at = from(call.mem, start);
    while let Some(now) = at.filter(|at| Some(*at) != stop) {
        if is_text(call.mem, now) {
            let data = call.mem.get(now).data();
            all = call.join(all, data)?;
        }
        at = call
            .mem
            .get(now)
            .first()
            .some()
            .or_else(|| behind(call.mem, now));
    }
    if is_text(call.mem, end.0) {
        let last = part(call.mem, end.0, 0, end.1);
        all = call.join(all, last)?;
    }
    Ok(all)
}

/// What an algorithm does with the contents of a range.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum How {
    Deletes,
    Extracts,
    Clones,
}

fn contents(s: &mut Step<'_, '_>, how: How) -> Next {
    let range = Row::value(state(s.mem, s.object(B)));
    let given = [range, Value::int(how as i32), context(s)];
    s.run_last(web(s.interpreter.store).range_contents, given)
}

/// The nodes that a range contains, by what holds them.
struct Parts {
    /// The common ancestor's child that the start is in, and so on down to the start's node; empty where that is the ancestor itself. Each with
    /// its children that are contained.
    first: Vec<(Ref<Node>, Vec<Ref<Node>>)>,
    middle: Vec<Ref<Node>>,
    last: Vec<(Ref<Node>, Vec<Ref<Node>>)>,
}

fn parts(mem: &Mem, range: Range) -> Parts {
    let [start, end] = ends(mem, range);
    let common = common(mem, range);
    let path = |r: Ref<Node>| {
        let above = |r: &Ref<Node>| mem.get(*r).parent().some();
        let mut path: Vec<_> = std::iter::successors(Some(r), above)
            .take_while(|r| *r != common)
            .collect();
        path.reverse();
        path
    };
    let siblings = |from: Option<Ref<Node>>, to: Option<Ref<Node>>| {
        std::iter::successors(from, |r| mem.get(*r).next().some())
            .take_while(|r| Some(*r) != to)
            .collect::<Vec<_>>()
    };
    let (one, two) = (path(start.0), path(end.0));
    let inside = |path: &[Ref<Node>], i: usize, point: Point, is_start: bool| {
        let r = path[i];
        let below = path.get(i + 1).copied();
        if below.is_none() && has_data(mem, r) {
            return (r, Vec::new());
        }
        let all = match (below, is_start) {
            (Some(below), true) => siblings(mem.get(below).next().some(), None),
            (None, true) => siblings(child(mem, point), None),
            (Some(below), false) => siblings(mem.get(r).first().some(), Some(below)),
            (None, false) => siblings(mem.get(r).first().some(), child(mem, point)),
        };
        (r, all)
    };
    let from = match one.first() {
        Some(first) => mem.get(*first).next().some(),
        None if has_data(mem, common) => None,
        None => child(mem, start),
    };
    let to = match two.first() {
        Some(last) => Some(*last),
        None if has_data(mem, common) => None,
        None => child(mem, end),
    };
    Parts {
        first: (0..one.len())
            .map(|i| inside(&one, i, start, true))
            .collect(),
        middle: siblings(from, to),
        last: (0..two.len())
            .map(|i| inside(&two, i, end, false))
            .collect(),
    }
}

/// Takes a part of a node's data away.
fn cut(store: &Store, mem: &mut Mem, r: Ref<Node>, from: u32, to: u32) {
    let (data, count) = (mem.get(r).data(), length(store, mem, r));
    let before = text::cut(store, mem, data, 0, from);
    let after = text::cut(store, mem, data, to, count - to);
    let joined = text::join(store, mem, before, after).expect("no longer than it was");
    character_data::put(store, mem, r, joined);
    ranges::replaced(mem, r, from, to - from, 0);
}

/// deleteContents(), "extract" and "clone the contents of" the range in `A`, as `B` says. `C`: see `context`. Gives the fragment.
pub fn whole(s: &mut Step<'_, '_>) -> Next {
    /// The fragment, and a `Row` of what is still to be done: a node, what it goes into, and whether it is a new one already.
    const FRAGMENT: usize = OWN;
    const TASKS: usize = OWN + 1;
    const DONE: usize = OWN + 2;
    const COPY: usize = OWN + 3;
    /// The end as it was.
    const LAST: usize = OWN + 4;
    const LAST_AT: usize = OWN + 5;
    const EACH: u32 = 3;
    const GOES_ON: i32 = 1;
    const COPIED: i32 = 2;
    let store: &Store = s.interpreter.store;
    let range = Row::at(s.at(A));
    let how =
        [How::Deletes, How::Extracts, How::Clones][s.at(B).as_int().expect("what to do") as usize];
    if s.stage() == 0 {
        let [start, end] = ends(s.mem, range);
        let document = s.mem.get(start.0).owner();
        let fragment = match how {
            How::Deletes => Value::UNDEFINED,
            _ => Value::object(node::fragment(s.mem, document, QName::plain(Name::EMPTY))),
        };
        s.set(FRAGMENT, fragment);
        if start == end {
            return Next::Return(fragment);
        }
        // A new node like `r` with a part of its data.
        let copy = |s: &mut Step<'_, '_>, r: Ref<Node>, from: u32, to: u32| {
            let new = nodes::cloned(s, r, document);
            let data = s.mem.get(r).data();
            let data = text::cut(store, s.mem, data, from, to - from);
            node::set_data(s.mem, new, data);
            new
        };
        let into = fragment.as_object();
        if start.0 == end.0 && has_data(s.mem, start.0) {
            if let Some(into) = into {
                let new = copy(s, start.0, start.1, end.1);
                node::append(s.mem, into, new);
            }
            if how != How::Clones {
                cut(store, s.mem, start.0, start.1, end.1);
            }
            return Next::Return(fragment);
        }
        let all = parts(s.mem, range);
        if how != How::Deletes && all.middle.iter().any(|r| s.mem.get(*r).is_a(Kind::Doctype)) {
            let context = s.at(C).as_int().expect("a number");
            let why = "The Range contains a doctype.";
            return exception::next_of(s, context, "HierarchyRequestError", why);
        }
        if how != How::Clones {
            let to = match all.first.first() {
                None => start,
                Some((first, _)) => (s.mem.get(*first).parent(), index(s.mem, *first) + 1),
            };
            ranges::set(s.mem, range, to, to);
        }
        let mut tasks: Vec<Value> = Vec::new();
        let task = |tasks: &mut Vec<Value>, r: Ref<Node>, into: Option<Ref<Node>>, is_new: bool| {
            let into = into.map_or(Value::HOLE, Value::object);
            tasks.extend([Value::object(r), into, Value::boolean(is_new)]);
        };
        // The copies of what holds the start, each in the one above it.
        let mut above = into;
        let mut held = Vec::new();
        for (r, _) in &all.first {
            if let Some(into) = above {
                let new = if *r == start.0 && has_data(s.mem, *r) {
                    let count = length(store, s.mem, *r);
                    copy(s, *r, start.1, count)
                } else {
                    nodes::cloned(s, *r, document)
                };
                node::append(s.mem, into, new);
                above = Some(new);
            }
            held.push(above);
        }
        if how != How::Clones && has_data(s.mem, start.0) {
            let count = length(store, s.mem, start.0);
            cut(store, s.mem, start.0, start.1, count);
        }
        for ((_, children), into) in all.first.iter().zip(&held).rev() {
            for r in children {
                task(&mut tasks, *r, *into, false);
            }
        }
        for r in &all.middle {
            task(&mut tasks, *r, into, false);
        }
        let mut above = into;
        for (r, children) in &all.last {
            if let Some(into) = above {
                let new = if *r == end.0 && has_data(s.mem, *r) {
                    copy(s, *r, 0, end.1)
                } else {
                    nodes::cloned(s, *r, document)
                };
                task(&mut tasks, new, Some(into), true);
                above = Some(new);
            }
            for r in children {
                task(&mut tasks, *r, above, false);
            }
        }
        s.work.charge(tasks.len() as u64);
        let tasks = List::default().extend(s.mem, tasks);
        let tasks = Row::value(Row::of(s.mem, tasks));
        s.set(TASKS, tasks);
        s.set_number(DONE, 0.0);
        s.set(LAST, Value::object(end.0));
        s.set_number(LAST_AT, end.1.into());
        return s.to(GOES_ON);
    }
    let cells = *s.mem.get(s.row(TASKS)).cells;
    let at = s.number(DONE) as u32 * EACH;
    if s.stage() == COPIED {
        let into = cells
            .get(s.mem, at - EACH + 1)
            .and_then(ObjectValue::as_object);
        let new = s.object(COPY);
        node::append(s.mem, into.expect("a copy goes somewhere"), new);
        return s.to(GOES_ON);
    }
    let Some(r) = cells.get(s.mem, at) else {
        let (last, count) = (s.object(LAST), s.number(LAST_AT) as u32);
        if how != How::Clones && has_data(s.mem, last) {
            cut(store, s.mem, last, 0, count);
        }
        return Next::Return(s.at(FRAGMENT));
    };
    s.set_number(DONE, s.number(DONE) + 1.0);
    let r = node::of_value(r);
    let into = cells.get(s.mem, at + 1).and_then(ObjectValue::as_object);
    let is_new = cells.get(s.mem, at + 2) == Some(Value::TRUE);
    if how == How::Clones && !is_new {
        let deep = List::default().extend(s.mem, [Value::TRUE]);
        let deep = Row::value(Row::of(s.mem, deep));
        let given = [s.at(A), Value::object(r), deep];
        return s.run(web(store).clone_node, given, COPY, COPIED);
    }
    if !is_new && !s.mem.get(r).parent().is_none() {
        tree::remove(store, s.mem, r);
    }
    if let Some(into) = into {
        node::append(s.mem, into, r);
    }
    Next::More
}

/// "Insert" the node in `B` into the range in `A`; `C`: see `context`.
pub fn insert(s: &mut Step<'_, '_>) -> Next {
    const PARENT: usize = OWN;
    const BEFORE: usize = OWN + 1;
    const GOT: usize = OWN + 2;
    /// Whether the range was collapsed, and where the new node ends.
    const EMPTY: usize = OWN + 3;
    const BEHIND: usize = OWN + 4;
    const SPLIT: i32 = 1;
    const LEAVES: i32 = 2;
    const GOES: i32 = 3;
    const IS_IN: i32 = 4;
    let store: &Store = s.interpreter.store;
    let (range, new) = (Row::at(s.at(A)), s.object(B));
    let context = s.at(C).as_int().expect("a number");
    let [start, end] = ends(s.mem, range);
    match s.stage() {
        0 => {
            let kind = s.mem.get(start.0).kind();
            let is_loose = is_text(s.mem, start.0) && s.mem.get(start.0).parent().is_none();
            if matches!(kind, Kind::ProcessingInstruction | Kind::Comment)
                || is_loose
                || start.0 == new
            {
                let why = if start.0 == new {
                    "Unable to insert a node into a Range starting from the node itself.".to_owned()
                } else if is_loose {
                    "This operation would split a text node, but there's no parent into which to insert.".to_owned()
                } else {
                    let name = |r| store.text(nodes::name_of(store, s.mem, r)).to_string();
                    let (inner, outer) = (name(new), name(start.0));
                    format!(
                        "Nodes of type '{inner}' may not be inserted inside nodes of type '{outer}'."
                    )
                };
                return exception::next_of(s, context, "HierarchyRequestError", &why);
            }
            let is_split = is_text(s.mem, start.0);
            let before = if is_split {
                Some(start.0)
            } else {
                child(s.mem, start)
            };
            let parent = if is_split {
                s.mem.get(start.0).parent()
            } else {
                start.0
            };
            let before = before.unwrap_or(Ref::NONE);
            if let Some((name, why)) = tree::refusal(store, s.mem, new, parent, before) {
                return exception::next_of(s, context, name, &why);
            }
            s.set(PARENT, Value::object(parent));
            s.set(BEFORE, node::value(before));
            s.set(EMPTY, Value::boolean(start == end));
            if !is_split {
                return s.to(LEAVES);
            }
            character_data::split(s, start.0, start.1, BEFORE, GOT, SPLIT)
        }
        SPLIT => {
            let behind = s.object(BEFORE);
            ranges::split(s.mem, start.0, behind, start.1);
            s.to(LEAVES)
        }
        LEAVES => {
            if s.at(BEFORE) == Value::object(new) {
                let next = s.mem.get(new).next();
                s.set(BEFORE, node::value(next));
            }
            if s.mem.get(new).parent().is_none() {
                return s.to(GOES);
            }
            let parent = Value::object(s.mem.get(new).parent());
            let given = [Value::object(new), parent, Value::UNDEFINED, s.at(C)];
            s.run(web(store).removes, given, GOT, GOES)
        }
        GOES => {
            let (parent, before) = (s.object(PARENT), node::of_value(s.at(BEFORE)));
            let at = match before.some() {
                Some(before) => index(s.mem, before),
                None => length(store, s.mem, parent),
            };
            let is_many = s.mem.get(new).is_a(Kind::Fragment);
            let count = if is_many {
                length(store, s.mem, new)
            } else {
                1
            };
            s.set_number(BEHIND, f64::from(at + count));
            let given = [
                Value::object(new),
                Value::object(parent),
                node::value(before),
                Value::UNDEFINED,
                Value::int(context << 4 | Mode::Insert as i32),
            ];
            s.run(web(store).insert, given, GOT, IS_IN)
        }
        _ => {
            if s.at(EMPTY) == Value::TRUE {
                let behind = (s.object(PARENT), s.number(BEHIND) as u32);
                ranges::set(s.mem, range, start, behind);
            }
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// surroundContents ( newParent ).
fn surround(s: &mut Step<'_, '_>) -> Next {
    const FRAGMENT: usize = OWN;
    const GOT: usize = OWN + 1;
    let (range, new) = (state(s.mem, s.object(B)), s.given_node(0));
    let store: &Store = s.interpreter.store;
    match s.stage() {
        0 => {
            let all = parts(s.mem, range);
            let mut held = all.first.iter().chain(&all.last);
            if held.any(|(r, _)| !is_text(s.mem, *r)) {
                let why = "The Range has partially selected a non-Text node.";
                return exception::next(s, "InvalidStateError", why);
            }
            if matches!(
                s.mem.get(new).kind(),
                Kind::Document | Kind::Doctype | Kind::Fragment
            ) {
                let name = store.text(nodes::name_of(store, s.mem, new)).to_string();
                let why = format!("The node provided is of type '{name}'.");
                return exception::next(s, "InvalidNodeTypeError", &why);
            }
            let given = [
                Row::value(range),
                Value::int(How::Extracts as i32),
                context(s),
            ];
            s.run(web(store).range_contents, given, FRAGMENT, 1)
        }
        1 => {
            if s.mem.get(new).first().is_none() {
                return s.to(2);
            }
            tree::insert_then(
                s,
                Ref::NONE,
                new,
                Ref::NONE,
                Mode::ReplaceAllUnchecked,
                GOT,
                2,
            )
        }
        2 => {
            let given = [Row::value(range), Value::object(new), context(s)];
            s.run(web(store).range_insert, given, GOT, 3)
        }
        3 => {
            let fragment = s.object(FRAGMENT);
            tree::insert_then(s, fragment, new, Ref::NONE, Mode::Insert, GOT, 4)
        }
        _ => {
            if let Some(parent) = s.mem.get(new).parent().some() {
                let at = index(s.mem, new);
                ranges::set(s.mem, range, (parent, at), (parent, at + 1));
            }
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// HTML §8.5.7 createContextualFragment ( string ), whose scripts run once they are in a document.
fn fragment(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        let (r, _) = ranges::get(s.mem, state(s.mem, s.object(B)), End::Start);
        let of = s.mem.get(r);
        let element = match of.kind() {
            Kind::Element => Some(r),
            Kind::Text | Kind::CDataSection | Kind::Comment => {
                let above = of.parent().some();
                above.filter(|r| s.mem.get(*r).is_a(Kind::Element))
            }
            _ => None,
        };
        return markup::contextual(s, element, r, OWN);
    }
    let made = s.object(OWN);
    let mut at = made;
    while let Some((next, _)) = node::after(s.mem, made, at) {
        at = next;
        s.work.charge(1);
        if s.mem.get(at).is(Class::Element) && crate::script::is_script(s.mem, at) {
            s.mem.edit(at).set_flag(renderer_dom::flag::STARTED, false);
        }
    }
    Next::Return(Value::object(made))
}

/// createRange ( ) of a document.
pub const DOCUMENT: &[Built] = &[does("createRange", |call| {
    let this = call.this_node();
    Ok(make(call.interpreter, call.mem, (this, 0), (this, 0)))
})];

/// The operands of `range_contents` that deletes what a range has.
pub fn deletion(range: Range) -> renderer_js::machine::Operands {
    operands([
        Row::value(range),
        Value::int(How::Deletes as i32),
        Value::int(0),
        Value::HOLE,
    ])
}
