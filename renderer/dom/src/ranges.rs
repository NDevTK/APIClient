//! DOM §5 Ranges: the boundary points of live ranges, and what a change of a tree or of a text makes of them. A document keeps its ranges by
//! the nodes that they begin and end in, so a change looks at those of the nodes it is about, and one of a document without a range costs a
//! look.
//!
//! Residual: a range is kept as long as the document is, as an iterator is (`iterators`). The diff that lets the trace of a world follow keys
//! held weakly frees it; until then a page that makes ranges without end grows by them.

use crate::node::{self, Kind, Node, Tree};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::map::Map;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::store::Store;
use renderer_js::text;
use std::cmp::Ordering;

/// A boundary point: a node and an offset in it.
pub type Point = (Ref<Node>, u32);

/// Which of the two of a range.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    Start,
    End,
}

/// The cells of a range: the node and the offset of its start, and those of its end.
const EACH: u32 = 2;

pub fn get(mem: &Mem, range: Ref<Row>, end: End) -> Point {
    let cells = *mem.get(range).cells;
    let at = end as u32 * EACH;
    let node = node::of_value(cells.get(mem, at).expect("a range has two ends"));
    let offset = cells.get(mem, at + 1).and_then(Value::as_number);
    (node, offset.expect("an offset is a number") as u32)
}

fn put(mem: &mut Mem, range: Ref<Row>, end: End, (node, offset): Point) {
    let cells = *mem.get(range).cells;
    let at = end as u32 * EACH;
    cells.set(mem, at, Value::object(node));
    cells.set(mem, at + 1, Value::number(offset.into()));
}

/// A range that is not live: the state of a StaticRange, or what an algorithm works on.
pub fn fixed(mem: &mut Mem, start: Point, end: Point) -> Ref<Row> {
    let cells =
        [start, end].map(|(node, offset)| [Value::object(node), Value::number(offset.into())]);
    let cells = List::default().extend(mem, cells.concat());
    Row::of(mem, cells)
}

pub fn live(mem: &mut Mem, start: Point, end: Point) -> Ref<Row> {
    let new = fixed(mem, start, end);
    enter(mem, new, start.0);
    if end.0 != start.0 {
        enter(mem, new, end.0);
    }
    new
}

/// "Set the start and end" of a live range.
pub fn set(mem: &mut Mem, range: Ref<Row>, start: Point, end: Point) {
    let old = [End::Start, End::End].map(|end| get(mem, range, end).0);
    let new = [start.0, end.0];
    for (i, was) in old.into_iter().enumerate() {
        if !new.contains(&was) && !(i == 1 && old[0] == was) {
            leave(mem, range, was);
        }
    }
    put(mem, range, End::Start, start);
    put(mem, range, End::End, end);
    for (i, is) in new.into_iter().enumerate() {
        if !old.contains(&is) && !(i == 1 && new[0] == is) {
            enter(mem, range, is);
        }
    }
}

fn set_one(mem: &mut Mem, range: Ref<Row>, end: End, to: Point) {
    let (start, last) = (get(mem, range, End::Start), get(mem, range, End::End));
    match end {
        End::Start => set(mem, range, to, last),
        End::End => set(mem, range, start, to),
    }
}

/// The ranges that begin or end in a node.
fn of(mem: &Mem, all: Ref<Map>, r: Ref<Node>) -> Option<Ref<Row>> {
    let entry = Map::get(None, mem, all, Value::object(r))?;
    Some(Row::at(entry.value))
}

fn enter(mem: &mut Mem, range: Ref<Row>, r: Ref<Node>) {
    let all = node::ranges_mut(mem, mem.get(r).owner());
    let list = of(mem, all, r).unwrap_or_else(|| {
        let list = Row::of(mem, List::default());
        Map::add(
            None,
            mem,
            all,
            Value::object(r),
            Row::value(list),
            Value::HOLE,
        );
        list
    });
    Row::push(mem, list, Row::value(range));
}

fn leave(mem: &mut Mem, range: Ref<Row>, r: Ref<Node>) {
    let all = node::ranges_mut(mem, mem.get(r).owner());
    let list = of(mem, all, r).expect("a live range stands with its nodes");
    let cells = *mem.get(list).cells;
    let last = cells.len() - 1;
    let is_it = |i: &u32| cells.get(mem, *i) == Some(Row::value(range));
    let place = (0..=last).rev().find(is_it);
    let place = place.expect("a live range stands with its nodes");
    if last == 0 {
        let place = Map::find(None, mem, all, Value::object(r)).expect("it was just found");
        return Map::remove(None, mem, all, place);
    }
    let moved = cells.get(mem, last).expect("the last one");
    cells.set(mem, place, moved);
    mem.edit(list).cells = std::mem::take(&mut mem.edit(list).cells).cut(mem, last);
}

/// The ranges of a node as they are now.
fn at(mem: &Mem, r: Ref<Node>) -> Vec<Ref<Row>> {
    let all = node::ranges(mem, mem.get(r).owner()).some();
    let Some(list) = all.and_then(|all| of(mem, all, r)) else {
        return Vec::new();
    };
    let cells = *mem.get(list).cells;
    let one = |i| Row::at(cells.get(mem, i).expect("inside the list"));
    (0..cells.len()).map(one).collect()
}

/// Has `change` say for each end in the node where it stands then, if elsewhere.
fn adjust(mem: &mut Mem, r: Ref<Node>, change: impl Fn(u32) -> Option<Point>) {
    for range in at(mem, r) {
        for end in [End::Start, End::End] {
            let (node, offset) = get(mem, range, end);
            if node == r
                && let Some(to) = change(offset)
            {
                set_one(mem, range, end, to);
            }
        }
    }
}

/// Those of the node go with it into another document.
pub fn moves(mem: &mut Mem, r: Ref<Node>, from: Ref<Map>, document: Ref<Node>) {
    let Some(place) = Map::find(None, mem, from, Value::object(r)) else {
        return;
    };
    let entry = Map::entry(mem, from, place).expect("it was just found");
    Map::remove(None, mem, from, place);
    let to = node::ranges_mut(mem, document);
    Map::add(None, mem, to, entry.key, entry.value, Value::HOLE);
}

/// A node's index.
pub fn index(mem: &Mem, r: Ref<Node>) -> u32 {
    let before = |r: &Ref<Node>| mem.get(*r).previous().some();
    std::iter::successors(before(&r), before).count() as u32
}

/// DOM §4.2 "length" of a node.
pub fn length(store: &Store, mem: &Mem, r: Ref<Node>) -> u32 {
    match mem.get(r).kind() {
        Kind::Doctype | Kind::Attribute => 0,
        Kind::Text | Kind::CDataSection | Kind::Comment | Kind::ProcessingInstruction => {
            text::len(store, mem, mem.get(r).data())
        }
        _ => node::children(mem, r).count() as u32,
    }
}

/// §4.2.3 "insert", the step about live ranges, behind the insertion of a node before `before`.
pub fn inserted(mem: &mut Mem, parent: Ref<Node>, new: Ref<Node>, before: Ref<Node>) {
    if before.is_none() || at(mem, parent).is_empty() {
        return;
    }
    let place = index(mem, new);
    adjust(mem, parent, |offset| {
        (offset > place).then_some((parent, offset + 1))
    });
}

/// §5.6 "live range pre-remove steps".
pub fn leaves(mem: &mut Mem, r: Ref<Node>, all: Ref<Map>) {
    let parent = mem.get(r).parent();
    let is_inside = |of: &Ref<Node>| {
        let above = |r: &Ref<Node>| mem.get(*r).parent().some();
        std::iter::successors(Some(*of), above).any(|of| of == r)
    };
    let keys = Map::keys(mem, all);
    let nodes: Vec<Ref<Node>> = keys
        .into_iter()
        .map(node::of_value)
        .filter(is_inside)
        .collect();
    let has_own = !at(mem, parent).is_empty();
    if nodes.is_empty() && !has_own {
        return;
    }
    let place = index(mem, r);
    for of in nodes {
        adjust(mem, of, |_| Some((parent, place)));
    }
    adjust(mem, parent, |offset| {
        (offset > place).then(|| (parent, offset - 1))
    });
}

/// The same for all children of a node, which leave one behind the other.
pub fn children_leave(mem: &mut Mem, parent: Ref<Node>, all: Ref<Map>) {
    let is_inside = |of: &Ref<Node>| {
        let above = |r: &Ref<Node>| mem.get(*r).parent().some();
        std::iter::successors(Some(*of), above).any(|of| of == parent)
    };
    let keys = Map::keys(mem, all);
    let nodes: Vec<Ref<Node>> = keys
        .into_iter()
        .map(node::of_value)
        .filter(is_inside)
        .collect();
    for of in nodes {
        adjust(mem, of, |_| Some((parent, 0)));
    }
}

/// §4.10 "replace data", its steps about live ranges: `count` units from `offset` on became `added`.
pub fn replaced(mem: &mut Mem, r: Ref<Node>, offset: u32, count: u32, added: u32) {
    adjust(mem, r, |at| match at {
        at if at <= offset => None,
        at if at <= offset + count => Some((r, offset)),
        at => Some((r, at - count + added)),
    });
}

/// §4.11 "split" a Text node: what is behind the offset is in the new one, which stands behind it if it has a parent. The ranges of one
/// without a parent stay in it.
pub fn split(mem: &mut Mem, r: Ref<Node>, new: Ref<Node>, offset: u32) {
    let Some(parent) = mem.get(r).parent().some() else {
        return adjust(mem, r, |at| (at > offset).then_some((r, offset)));
    };
    adjust(mem, r, |at| (at > offset).then(|| (new, at - offset)));
    if !at(mem, parent).is_empty() {
        let place = index(mem, r);
        adjust(mem, parent, |at| {
            (at == place + 1).then_some((parent, at + 1))
        });
    }
}

/// §4.4 "normalize", its steps about live ranges: the text of a node goes behind the one before it, which had that length.
pub fn joined(mem: &mut Mem, r: Ref<Node>, before: Ref<Node>, length: u32) {
    adjust(mem, r, |at| Some((before, length + at)));
    let parent = mem.get(r).parent();
    if !at(mem, parent).is_empty() {
        let place = index(mem, r);
        adjust(mem, parent, |at| (at == place).then_some((before, length)));
    }
}

/// §5.2 "position" of a boundary point relative to another of the same tree.
pub fn position(mem: &Mem, a: Point, b: Point) -> Ordering {
    if a.0 == b.0 {
        return a.1.cmp(&b.1);
    }
    let path = |r: Ref<Node>| {
        let above = |r: &Ref<Node>| mem.get(*r).parent().some();
        let mut path: Vec<Ref<Node>> = std::iter::successors(Some(r), above).collect();
        path.reverse();
        path
    };
    let (one, two) = (path(a.0), path(b.0));
    debug_assert!(one[0] == two[0], "two points of one tree");
    let same = one.iter().zip(&two).take_while(|(a, b)| a == b).count();
    match (one.get(same), two.get(same)) {
        // One node is around the other: its offset is before or behind the child that the other is in.
        (None, Some(child)) => match index(mem, *child) < a.1 {
            true => Ordering::Greater,
            false => Ordering::Less,
        },
        (Some(child), None) => match index(mem, *child) < b.1 {
            true => Ordering::Less,
            false => Ordering::Greater,
        },
        (Some(one), Some(two)) => {
            let next = |r: &Ref<Node>| mem.get(*r).next().some();
            let is_before = std::iter::successors(next(one), next).any(|r| r == *two);
            if is_before {
                Ordering::Less
            } else {
                Ordering::Greater
            }
        }
        (None, None) => unreachable!("two nodes"),
    }
}
