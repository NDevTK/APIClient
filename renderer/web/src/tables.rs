//! HTML §4.9 Tabular data: the parts of a table, its rows and their cells, and what makes and removes them.

use crate::collection::{self, Filter};
use crate::exception;
use crate::given::Given;
use crate::member::{Built, attribute_of_steps, does, steps, web};
use crate::tree::{self, Mode};
use renderer_content::store::Name;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, QName, Tree};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::builtins::{Call, Stop};
use renderer_js::machine::{B, Next, OWN, Step};
use renderer_js::object::ObjectValue;

const SECTIONS: [Name; 3] = [Name::THEAD, Name::TBODY, Name::TFOOT];
const CELLS: [Name; 2] = [Name::TD, Name::TH];

fn is(mem: &Mem, r: Ref<Node>, names: &[Name]) -> bool {
    let node = mem.get(r);
    let name = node.is_a(Kind::Element).then(|| node.name());
    name.is_some_and(|name| name.is_html() && names.contains(&name.local()))
}

fn first(mem: &Mem, r: Ref<Node>, name: Name) -> Option<Ref<Node>> {
    node::children(mem, r).find(|child| is(mem, *child, &[name]))
}

/// §4.9.1 "rows": in which of its three runs a child of the table has its rows, those of a head first and those of a foot last.
fn run_of(mem: &Mem, child: Ref<Node>) -> Option<u32> {
    if is(mem, child, &[Name::THEAD]) {
        return Some(0);
    }
    if is(mem, child, &[Name::TFOOT]) {
        return Some(2);
    }
    is(mem, child, &[Name::TBODY, Name::TR]).then_some(1)
}

/// The row behind `at` in the order of a table's rows, or the first.
pub fn row_after(mem: &Mem, table: Ref<Node>, at: Ref<Node>) -> Ref<Node> {
    let is_row = |r: &Ref<Node>| is(mem, *r, &[Name::TR]);
    let behind = |r: Ref<Node>| {
        std::iter::successors(mem.get(r).next().some(), |r| mem.get(*r).next().some())
    };
    let (mut run, mut child) = (0, mem.get(table).first());
    if let Some(at) = at.some() {
        let above = mem.get(at).parent();
        let own = if above == table { at } else { above };
        if own != at
            && let Some(next) = behind(at).find(is_row)
        {
            return next;
        }
        run = run_of(mem, own).expect("a row of the table stands in one of its runs");
        child = mem.get(own).next();
    }
    loop {
        while let Some(now) = child.some() {
            child = mem.get(now).next();
            if run_of(mem, now) != Some(run) {
                continue;
            }
            if is_row(&now) {
                return now;
            }
            if let Some(row) = node::children(mem, now).find(is_row) {
                return row;
            }
        }
        if run == 2 {
            return Ref::NONE;
        }
        (run, child) = (run + 1, mem.get(table).first());
    }
}

fn rows(mem: &Mem, table: Ref<Node>) -> impl Iterator<Item = Ref<Node>> {
    let next = move |at| row_after(mem, table, at).some();
    std::iter::successors(next(Ref::NONE), move |at| next(*at))
}

fn made(s: &mut Step<'_, '_>, name: Name) -> Ref<Node> {
    let document = s.mem.get(s.object(B)).owner();
    node::element(
        s.interpreter.store,
        s.mem,
        document,
        QName::html(name),
        Ref::NONE,
        0,
    )
}

/// What a part of a table goes before: a head behind the caption and the columns, a caption at the beginning, and a foot at the end.
fn place(mem: &Mem, table: Ref<Node>, name: Name) -> Ref<Node> {
    if name == Name::TFOOT {
        return Ref::NONE;
    }
    let mut children = node::children(mem, table);
    let is_before = |r: Ref<Node>| {
        let stays = is(mem, r, &[Name::CAPTION, Name::COLGROUP]);
        !mem.get(r).is_a(Kind::Element) || stays
    };
    let found = match name {
        Name::CAPTION => mem.get(table).first().some(),
        _ => children.find(|r| !is_before(*r)),
    };
    found.unwrap_or(Ref::NONE)
}

/// createCaption() and its like: the part that is there, or a new one.
fn create(s: &mut Step<'_, '_>, name: Name) -> Next {
    let this = s.object(B);
    if let Some(found) = first(s.mem, this, name) {
        return Next::Return(Value::object(found));
    }
    let new = made(s, name);
    let before = place(s.mem, this, name);
    tree::insert_last(
        s,
        new,
        this,
        before,
        Value::object(new),
        Mode::InsertUnchecked,
    )
}

/// deleteCaption() and its like.
fn delete(call: &mut Call<'_, '_>, name: Name) -> Result<Value, Stop> {
    match first(call.mem, call.this_node(), name) {
        Some(found) => tree::remove_for(call, found, Value::UNDEFINED),
        None => Ok(Value::UNDEFINED),
    }
}

/// The setter of `caption`, `tHead` and `tFoot`: the part that is there leaves and the new one takes its place in the table.
fn set(s: &mut Step<'_, '_>, name: Name) -> Next {
    let (this, new) = (s.object(B), s.given_node(0));
    if let Some(new) = new.some()
        && !is(s.mem, new, &[name])
    {
        let why = format!("Not a {} element.", s.interpreter.store.text(name));
        return exception::next(s, "HierarchyRequestError", &why);
    }
    let old = first(s.mem, this, name);
    if s.stage() == 0
        && let Some(old) = old.filter(|old| Some(*old) != new.some())
    {
        let given = tree::removal(s, old, Value::UNDEFINED);
        let removes = web(s.interpreter.store).removes;
        return s.run(removes, given, OWN, 1);
    }
    if new.is_none() {
        return Next::Return(Value::UNDEFINED);
    }
    let before = place(s.mem, this, name);
    tree::insert_last(s, new, this, before, Value::UNDEFINED, Mode::Insert)
}

/// The refusal of an index of a table's rows.
fn refused_row(s: &mut Step<'_, '_>, index: i32, count: i32) -> Next {
    let why = if index < -1 {
        format!("The index provided ({index}) is less than the minimum bound (-1).")
    } else {
        format!(
            "The index provided ({index}) is greater than the number of rows in the table ({count})."
        )
    };
    exception::next(s, "IndexSizeError", &why)
}

fn index_of(s: &Step<'_, '_>) -> i32 {
    s.given(0).as_number().expect("a long") as i32
}

/// §4.9.1 insertRow ( index ).
fn insert_row(s: &mut Step<'_, '_>) -> Next {
    const ROW: usize = OWN;
    let this = s.object(B);
    if s.stage() == 1 {
        // The new body that the row is in goes into the table.
        let (row, body) = (s.at(ROW + 1), s.object(ROW + 2));
        let last = node::children(s.mem, this).filter(|r| is(s.mem, *r, &[Name::TBODY]));
        let before = last.last().map_or(Ref::NONE, |r| s.mem.get(r).next());
        return tree::insert_last(s, body, this, before, row, Mode::InsertUnchecked);
    }
    let all: Vec<Ref<Node>> = rows(s.mem, this).collect();
    s.work.charge(all.len() as u64);
    let (index, count) = (index_of(s), all.len() as i32);
    if index < -1 || index > count {
        return refused_row(s, index, count);
    }
    let row = made(s, Name::TR);
    let result = Value::object(row);
    if index == -1 || index == count {
        if let Some(last) = all.last() {
            let above = s.mem.get(*last).parent();
            return tree::insert_last(s, row, above, Ref::NONE, result, Mode::InsertUnchecked);
        }
        let bodies = node::children(s.mem, this).filter(|r| is(s.mem, *r, &[Name::TBODY]));
        if let Some(body) = bodies.last() {
            return tree::insert_last(s, row, body, Ref::NONE, result, Mode::InsertUnchecked);
        }
        let body = made(s, Name::TBODY);
        s.set(ROW + 1, result);
        s.set(ROW + 2, Value::object(body));
        return tree::insert_then(s, row, body, Ref::NONE, Mode::InsertUnchecked, ROW, 1);
    }
    let before = all[index as usize];
    let above = s.mem.get(before).parent();
    tree::insert_last(s, row, above, before, result, Mode::InsertUnchecked)
}

/// §4.9.1 deleteRow ( index ).
fn delete_row(s: &mut Step<'_, '_>) -> Next {
    let this = s.object(B);
    let all: Vec<Ref<Node>> = rows(s.mem, this).collect();
    s.work.charge(all.len() as u64);
    let (index, count) = (index_of(s), all.len() as i32);
    if index < -1 || index >= count {
        return refused_row(s, index, count);
    }
    let gone = if index == -1 {
        all.last().copied()
    } else {
        Some(all[index as usize])
    };
    remove(s, gone)
}

fn remove(s: &mut Step<'_, '_>, gone: Option<Ref<Node>>) -> Next {
    let Some(gone) = gone else {
        return Next::Return(Value::UNDEFINED);
    };
    let given = tree::removal(s, gone, Value::UNDEFINED);
    let removes = web(s.interpreter.store).removes;
    s.run_last(removes, given)
}

pub const TABLE: &[Built] = &[
    attribute_of_steps(
        "caption",
        |s| found(s, Name::CAPTION),
        |s| set(s, Name::CAPTION),
    ),
    attribute_of_steps("tHead", |s| found(s, Name::THEAD), |s| set(s, Name::THEAD)),
    attribute_of_steps("tFoot", |s| found(s, Name::TFOOT), |s| set(s, Name::TFOOT)),
    steps("createCaption", 0, |s| create(s, Name::CAPTION)),
    steps("createTHead", 0, |s| create(s, Name::THEAD)),
    steps("createTFoot", 0, |s| create(s, Name::TFOOT)),
    does("deleteCaption", |call| delete(call, Name::CAPTION)),
    does("deleteTHead", |call| delete(call, Name::THEAD)),
    does("deleteTFoot", |call| delete(call, Name::TFOOT)),
    does("tBodies", |call| {
        children(call, "tBodies", [Name::TBODY; 2])
    }),
    steps("createTBody", 0, |s| {
        let (this, new) = (s.object(B), made(s, Name::TBODY));
        let last = node::children(s.mem, this).filter(|r| is(s.mem, *r, &[Name::TBODY]));
        let before = last.last().map_or(Ref::NONE, |r| s.mem.get(r).next());
        tree::insert_last(
            s,
            new,
            this,
            before,
            Value::object(new),
            Mode::InsertUnchecked,
        )
    }),
    does("rows", |call| collection::kept(call, "rows", Filter::Rows)),
    steps("insertRow", 3, insert_row),
    steps("deleteRow", 0, delete_row),
];

fn found(s: &mut Step<'_, '_>, name: Name) -> Next {
    let found = first(s.mem, s.object(B), name);
    Next::Return(found.map_or(Value::NULL, Value::object))
}

/// The live collection of the children of `this` with either of two names.
fn children(call: &mut Call<'_, '_>, key: &str, names: [Name; 2]) -> Result<Value, Stop> {
    let names = names.map(|name| Value::name(name.0));
    collection::kept_of(call, key, Filter::HtmlChildren, names, &[])
}

/// insertRow() of a section and insertCell() of a row: `words` is what the refusal says of the index.
fn insert_child(s: &mut Step<'_, '_>, new: Name, names: &[Name], words: &str) -> Next {
    let this = s.object(B);
    let all: Vec<Ref<Node>> = of(s.mem, this, names).collect();
    s.work.charge(all.len() as u64);
    let (index, count) = (index_of(s), all.len() as i32);
    if index < -1 || index > count {
        let why = format!("The {words} provided ({index}) is outside the range [-1, {count}].");
        return exception::next(s, "IndexSizeError", &why);
    }
    let before = usize::try_from(index)
        .ok()
        .and_then(|index| all.get(index).copied());
    let new = made(s, new);
    let before = before.unwrap_or(Ref::NONE);
    tree::insert_last(
        s,
        new,
        this,
        before,
        Value::object(new),
        Mode::InsertUnchecked,
    )
}

fn of<'a>(mem: &'a Mem, r: Ref<Node>, names: &'a [Name]) -> impl Iterator<Item = Ref<Node>> + 'a {
    node::children(mem, r).filter(move |child| is(mem, *child, names))
}

pub const SECTION: &[Built] = &[
    does("rows", |call| children(call, "rows", [Name::TR; 2])),
    steps("insertRow", 0, |s| {
        insert_child(s, Name::TR, &[Name::TR], "index")
    }),
    steps("deleteRow", 0, |s| {
        let all: Vec<Ref<Node>> = of(s.mem, s.object(B), &[Name::TR]).collect();
        s.work.charge(all.len() as u64);
        let (index, count) = (index_of(s), all.len() as i32);
        if index < -1 || index >= count {
            let why = format!("The index provided ({index}) is outside the range [-1, {count}].");
            return exception::next(s, "IndexSizeError", &why);
        }
        let gone = if index == -1 {
            all.last().copied()
        } else {
            Some(all[index as usize])
        };
        remove(s, gone)
    }),
];

/// The table that a row is of: its parent, or that of the section it is in.
fn table_of(mem: &Mem, row: Ref<Node>) -> Option<Ref<Node>> {
    let above = mem.get(row).parent().some()?;
    let table = if is(mem, above, &SECTIONS) {
        mem.get(above).parent().some()?
    } else {
        above
    };
    is(mem, table, &[Name::TABLE]).then_some(table)
}

fn place_in(mut all: impl Iterator<Item = Ref<Node>>, r: Ref<Node>) -> Value {
    Value::int(all.position(|of| of == r).map_or(-1, |place| place as i32))
}

pub const ROW: &[Built] = &[
    does("rowIndex", |call| {
        let this = call.this_node();
        let table = table_of(call.mem, this);
        Ok(table.map_or(Value::int(-1), |table| {
            place_in(rows(call.mem, table), this)
        }))
    }),
    does("sectionRowIndex", |call| {
        let this = call.this_node();
        let above = call.mem.get(this).parent().some();
        let Some(above) =
            above.filter(|r| is(call.mem, *r, &SECTIONS) || is(call.mem, *r, &[Name::TABLE]))
        else {
            return Ok(Value::int(-1));
        };
        Ok(place_in(of(call.mem, above, &[Name::TR]), this))
    }),
    does("cells", |call| children(call, "cells", CELLS)),
    steps("insertCell", 0, |s| {
        insert_child(s, Name::TD, &CELLS, "value")
    }),
    steps("deleteCell", 0, |s| {
        let all: Vec<Ref<Node>> = of(s.mem, s.object(B), &CELLS).collect();
        s.work.charge(all.len() as u64);
        let (index, count) = (index_of(s), all.len() as i32);
        if index < -1 || index >= count {
            let why = format!("The value provided ({index}) is outside the range [0, {count}).");
            return exception::next(s, "IndexSizeError", &why);
        }
        let gone = if index == -1 {
            all.last().copied()
        } else {
            Some(all[index as usize])
        };
        remove(s, gone)
    }),
];

pub const CELL: &[Built] = &[does("cellIndex", |call| {
    let this = call.this_node();
    let row = call.mem.get(this).parent().some();
    let row = row.filter(|r| is(call.mem, *r, &[Name::TR]));
    Ok(row.map_or(Value::int(-1), |row| {
        place_in(of(call.mem, row, &CELLS), this)
    }))
})];
