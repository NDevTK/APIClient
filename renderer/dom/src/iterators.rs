//! DOM §6.1 Interface NodeIterator, "pre-remove steps": an iterator whose reference is taken out of the tree stands beside it then.
//! A document keeps its iterators by their roots, so a removal looks only at those whose tree it changes.

use crate::node::{self, Node, Tree};
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_js::map::Map;
use renderer_js::object::{ObjectValue, Row};

/// The cells of an iterator's `Row` that a removal reads and writes.
pub const ROOT: u32 = 0;
pub const REFERENCE: u32 = 4;
/// "Pointer before reference".
pub const IS_BEFORE: u32 = 5;

fn iterators(mem: &Mem, all: Ref<Map>, root: Ref<Node>) -> Option<Ref<Row>> {
    let entry = Map::get(None, mem, all, Value::object(root))?;
    Some(Row::at(entry.value))
}

/// Has an iterator hear of what leaves the tree of its root. Residual: it is kept as long as that is. The diff that lets the trace of
/// a world follow keys held weakly frees it; until then a page that makes iterators over one root without end grows by them.
pub fn add(mem: &mut Mem, iterator: Ref<Row>) {
    let root = mem.get(iterator).cells.get(mem, ROOT);
    let root = node::of_value(root.expect("an iterator has its root"));
    let all = node::iterators_mut(mem, mem.get(root).owner());
    let list = iterators(mem, all, root).unwrap_or_else(|| {
        let list = Row::of(mem, List::default());
        Map::add(
            None,
            mem,
            all,
            Value::object(root),
            Row::value(list),
            Value::HOLE,
        );
        list
    });
    Row::push(mem, list, Row::value(iterator));
}

/// Those over the node go with it into another document.
pub fn moves(mem: &mut Mem, r: Ref<Node>, from: Ref<Map>, document: Ref<Node>) {
    let Some(place) = Map::find(None, mem, from, Value::object(r)) else {
        return;
    };
    let entry = Map::entry(mem, from, place).expect("it was just found");
    Map::remove(None, mem, from, place);
    let to = node::iterators_mut(mem, document);
    Map::add(None, mem, to, entry.key, entry.value, Value::HOLE);
}

/// Before `r` is taken from its parent.
pub fn leaves(mem: &mut Mem, r: Ref<Node>, all: Ref<Map>) {
    let mut root = mem.get(r).parent().some();
    while let Some(at) = root {
        if let Some(list) = iterators(mem, all, at) {
            let list = *mem.get(list).cells;
            for i in 0..list.len() {
                let of = list.get(mem, i).expect("inside the list");
                adjust(mem, r, at, *mem.get(Row::at(of)).cells);
            }
        }
        root = mem.get(at).parent().some();
    }
}

fn adjust(mem: &mut Mem, gone: Ref<Node>, root: Ref<Node>, cells: Cells<Value>) {
    let reference = cells.get(mem, REFERENCE).map(node::of_value);
    let mut at = reference.and_then(|at| at.some());
    while let Some(above) = at.filter(|at| *at != gone) {
        at = mem.get(above).parent().some();
    }
    if at.is_none() {
        return;
    }
    if cells.get(mem, IS_BEFORE) == Some(Value::TRUE) {
        let mut at = gone;
        while at != root {
            if let Some(next) = mem.get(at).next().some() {
                cells.set(mem, REFERENCE, Value::object(next));
                return;
            }
            at = mem.get(at).parent();
        }
        cells.set(mem, IS_BEFORE, Value::FALSE);
    }
    let before = node::before(mem, root, gone).expect("what is removed is not the root");
    cells.set(mem, REFERENCE, Value::object(before));
}
