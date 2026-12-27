//! DOM §4.10 Interface CharacterData, and the interfaces that inherit from it.

use crate::exception;
use crate::given::Given;
use crate::member::{Built, NEW, attribute, does, steps, web};
use crate::platform;
use crate::tree::Mode;
use crate::{stylesheet, window};
use renderer_content::store::Name;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, Tree, ranges};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::builtins::{Call, Stop};
use renderer_js::machine::{B, Next, OWN, Step};
use renderer_js::object::ObjectValue;
use renderer_js::store::Store;
use renderer_js::text;

pub const MEMBERS: &[Built] = &[
    attribute(
        "data",
        |call| Ok(call.mem.get(call.this_node()).data()),
        |call| {
            let (this, data) = (call.this_node(), call.given(0));
            set_whole(call.interpreter.store, call.mem, this, data);
            Ok(Value::UNDEFINED)
        },
    ),
    does("length", |call| {
        let data = call.mem.get(call.this_node()).data();
        Ok(Value::number(f64::from(text::len(
            call.store(),
            call.mem,
            data,
        ))))
    }),
    does("substringData", |call| {
        let (offset, count) = (call.number(0), call.number(1));
        let (offset, count) = range(call, offset, count)?;
        let data = call.mem.get(call.this_node()).data();
        let store = call.interpreter.store;
        Ok(text::cut(store, call.mem, data, offset, count))
    }),
    does("appendData", |call| {
        let data = call.mem.get(call.this_node()).data();
        let end = text::len(call.store(), call.mem, data);
        replace(call, f64::from(end), 0.0, call.given(0))
    }),
    does("insertData", |call| {
        replace(call, call.number(0), 0.0, call.given(1))
    }),
    does("deleteData", |call| {
        replace(
            call,
            call.number(0),
            call.number(1),
            Value::name(Name::EMPTY.0),
        )
    }),
    does("replaceData", |call| {
        replace(call, call.number(0), call.number(1), call.given(2))
    }),
];

pub const TEXT: &[Built] = &[
    does(NEW, |call| {
        let (data, document) = (call.given(0), window::document(call.interpreter, call.mem));
        let r = node::text(call.mem, document, data);
        platform::made(call, r)
    }),
    steps("splitText", 2, |s| {
        let this = s.object(B);
        if s.stage() == 1 {
            let (new, offset) = (s.object(OWN), s.given(0).as_number());
            ranges::split(s.mem, this, new, offset.expect("a number") as u32);
            return Next::Return(Value::object(new));
        }
        let offset = s.given(0).as_number().expect("converted to a number");
        let store = s.interpreter.store;
        let data = s.mem.get(this).data();
        let length = text::len(store, s.mem, data);
        if offset > f64::from(length) {
            return exception::next(s, "IndexSizeError", &beyond(offset, length));
        }
        split(s, this, offset as u32, OWN, OWN + 1, 1)
    }),
    does("wholeText", |call| {
        let is_text = |mem: &Mem, r: Ref<Node>| {
            let node = mem.get(r);
            node.is_a(Kind::Text) || node.is_a(Kind::CDataSection)
        };
        let mut at = call.this_node();
        while let Some(before) = call
            .mem
            .get(at)
            .previous()
            .some()
            .filter(|r| is_text(call.mem, *r))
        {
            at = before;
        }
        let mut whole = call.mem.get(at).data();
        while let Some(next) = call
            .mem
            .get(at)
            .next()
            .some()
            .filter(|r| is_text(call.mem, *r))
        {
            let data = call.mem.get(next).data();
            whole = call.join(whole, data)?;
            at = next;
        }
        Ok(whole)
    }),
];

pub const COMMENT: &[Built] = &[does(NEW, |call| {
    let (data, document) = (call.given(0), window::document(call.interpreter, call.mem));
    let r = node::comment(call.mem, document, data);
    platform::made(call, r)
})];

pub const INSTRUCTION: &[Built] = &[does("target", |call| {
    Ok(Value::name(call.mem.get(call.this_node()).name().local().0))
})];

pub const DOCTYPE: &[Built] = &[
    does("name", |call| {
        Ok(Value::name(call.mem.get(call.this_node()).name().local().0))
    }),
    does("publicId", |call| {
        Ok(call.mem.get(call.this_node()).identifiers().0)
    }),
    does("systemId", |call| {
        Ok(call.mem.get(call.this_node()).identifiers().1)
    }),
];

pub const FRAGMENT: &[Built] = &[does(NEW, |call| {
    let document = window::document(call.interpreter, call.mem);
    let name = renderer_dom::QName::plain(Name::EMPTY);
    let r = node::fragment(call.mem, document, name);
    platform::made(call, r)
})];

fn beyond(offset: f64, length: u32) -> String {
    format!("The offset {offset} is greater than the node's length ({length}).")
}

/// The offset and the count of a part of the data, no more than there is.
fn range(call: &mut Call<'_, '_>, offset: f64, count: f64) -> Result<(u32, u32), Stop> {
    let data = call.mem.get(call.this_node()).data();
    let length = text::len(call.store(), call.mem, data);
    if offset > f64::from(length) {
        return Err(exception::throw(
            call,
            "IndexSizeError",
            &beyond(offset, length),
        ));
    }
    let offset = offset as u32;
    Ok((offset, count.min(f64::from(length - offset)) as u32))
}

/// The part of §4.11 "split" a Text node before `ranges::split`: a new one with what is behind the offset, which the machine finds in the cell
/// `new`, goes behind the node if that has a parent.
pub fn split(
    s: &mut Step<'_, '_>,
    r: Ref<Node>,
    offset: u32,
    new: usize,
    got: usize,
    then: i32,
) -> Next {
    let store = s.interpreter.store;
    let node = s.mem.get(r);
    let (data, owner, parent, next) = (node.data(), node.owner(), node.parent(), node.next());
    let length = text::len(store, s.mem, data);
    let rest = text::cut(store, s.mem, data, offset, length - offset);
    let kept = text::cut(store, s.mem, data, 0, offset);
    let rest = node::text(s.mem, owner, rest);
    put(store, s.mem, r, kept);
    s.set(new, Value::object(rest));
    if parent.is_none() {
        return s.to(then);
    }
    let given = [
        Value::object(rest),
        Value::object(parent),
        node::value(next),
        Value::UNDEFINED,
        Value::int(Mode::InsertUnchecked as i32),
    ];
    s.run(web(store).insert, given, got, then)
}

/// Gives a node of a tree other data.
pub fn put(store: &Store, mem: &mut Mem, r: Ref<Node>, data: Value) {
    node::set_data(mem, r, data);
    stylesheet::child_changes(store, mem, r);
}

/// "Replace data" of the whole of a node's.
pub fn set_whole(store: &Store, mem: &mut Mem, r: Ref<Node>, data: Value) {
    let count = text::len(store, mem, mem.get(r).data());
    put(store, mem, r, data);
    ranges::replaced(mem, r, 0, count, text::len(store, mem, data));
}

/// "Replace data".
fn replace(call: &mut Call<'_, '_>, offset: f64, count: f64, by: Value) -> Result<Value, Stop> {
    let (offset, count) = range(call, offset, count)?;
    let this = call.this_node();
    let store: &Store = call.interpreter.store;
    let data = call.mem.get(this).data();
    let length = text::len(store, call.mem, data);
    let end = offset + count;
    let before = text::cut(store, call.mem, data, 0, offset);
    let after = text::cut(store, call.mem, data, end, length - end);
    let new = call.join(before, by)?;
    let new = call.join(new, after)?;
    put(store, call.mem, this, new);
    let added = text::len(store, call.mem, by);
    ranges::replaced(call.mem, this, offset, count, added);
    Ok(Value::UNDEFINED)
}
