//! Web IDL §3.10 Observable array exotic objects, for the one attribute of the platform that is one: `adoptedStyleSheets` (cssom-1 §6.2.3)
//! of a document or a shadow root, whose algorithms these steps perform where the standard names those of a handler.
//!
//! The inner array holds the backing list itself. So what a script reads of a proxy without a trap is what the traps `get`, `has`,
//! `getOwnPropertyDescriptor` and `ownKeys` answer by the standard, and the handler has none of them. Every write goes by a trap here, and
//! is noted as a change of the scope.

use crate::member::web;
use crate::{exception, platform, stylesheet};
use renderer_dom::node::{Changes, Node};
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_js::builtins::{Native, Role, Run, Tables};
use renderer_js::convert::{Unary, descriptor_of};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::native::{A, B, C, D, OWN, THIS};
use renderer_js::machine::{Machine, Next, Step};
use renderer_js::object::{Class, Object, ObjectValue};
use renderer_js::property::{self, Key};
use renderer_js::store::{Name, PLAIN};

type Trap = fn(&mut Step<'_, '_>) -> Next;

/// The traps of the handler, and how many arguments each names.
const TRAPS: [(&str, u8, Trap); 4] = [
    ("defineProperty", 3, define),
    ("deleteProperty", 2, delete),
    ("preventExtensions", 0, |_| Next::Return(Value::FALSE)),
    ("set", 4, set),
];

/// The numbers of the traps' functions.
pub type Traps = [u32; TRAPS.len()];

pub fn traps(tables: &mut Tables) -> Traps {
    TRAPS.map(|(_, length, run)| {
        let number = tables.natives.len() as u32;
        let native = Native::of(0, "", length, Run::Steps(2, run)).role(Role::Later);
        tables.natives.push(native);
        number
    })
}

/// "create an observable array exotic object" for the scope that has it.
pub fn create(interpreter: &mut Interpreter<'_>, mem: &mut Mem, scope: Ref<Node>) -> Value {
    let inner = interpreter.array(mem, List::default());
    let handler = interpreter.new_object(mem, Ref::NONE);
    let key = platform::own_name(interpreter.store, "scope");
    platform::keep(interpreter, mem, handler, key, Value::object(scope));
    let numbers = web(interpreter.store).observable_array;
    for ((name, ..), number) in TRAPS.iter().zip(numbers) {
        let trap = Value::object(interpreter.native(mem, number, Value::HOLE));
        let key = Key::Name(interpreter.store.name(name));
        interpreter.define_own(mem, handler, key, trap, PLAIN);
    }
    // §10.5.14 ProxyCreate: it is no function and no constructor.
    let cells = [inner, Value::object(handler), Value::int(0)];
    Value::object(interpreter.object_of(mem, Class::Proxy, Ref::NONE, &cells))
}

/// The array that holds the backing list of one.
fn inner(mem: &Mem, array: Value) -> Ref<Object> {
    let inner = mem.get(array.as_object().expect("a proxy")).own_cell(0);
    inner.as_object().expect("nobody can revoke it")
}

/// The items of the backing list.
pub fn items(mem: &Mem, array: Value) -> impl Iterator<Item = Value> + '_ {
    let list = of(mem, inner(mem, array));
    (0..list.len()).map(move |at| list.get(mem, at).expect("it has no holes"))
}

fn of(mem: &Mem, inner: Ref<Object>) -> Cells {
    *mem.get(property::array_elements(mem.get(inner))).list
}

/// Has the scope have these items for all that it had.
pub fn put(mem: &mut Mem, scope: Ref<Node>, array: Value, items: &[Value]) {
    let inner = inner(mem, array);
    write(mem, scope, inner, |mem, list| {
        list.cut(mem, 0).extend(mem, items.iter().copied())
    });
}

fn write(
    mem: &mut Mem,
    scope: Ref<Node>,
    inner: Ref<Object>,
    does: impl FnOnce(&mut Mem, List) -> List,
) {
    let elements = property::array_elements(mem.get(inner));
    let list = std::mem::take(&mut mem.edit(elements).list);
    let list = does(mem, list);
    let of = mem.edit(elements);
    (of.length, of.list) = (list.len(), list);
    Changes::note(mem, scope);
}

/// The scope that a trap's handler, which is its `this`, is for.
fn scope(s: &Step<'_, '_>) -> Ref<Node> {
    let key = platform::own_name(s.interpreter.store, "scope");
    let kept = property::kept(s.interpreter.store, s.mem, s.object(THIS), key);
    let scope = kept.and_then(Value::as_object);
    scope.expect("the handler was made with it")
}

/// §3.10.8 set.
fn set(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => s.convert(Unary::Key, B, 1),
        1 => match s.key(B) {
            Key::Name(Name::LENGTH) => begin_length(s, s.at(C)),
            Key::Index(at) => set_index(s, at, s.at(C)),
            key => {
                let given = [s.at(A), key.kept(), s.at(C), Value::FALSE, s.at(D)];
                s.run_last(Machine::PutValue, given)
            }
        },
        _ => set_length(s),
    }
}

/// §3.10.1 defineProperty. Chrome 159 takes a descriptor without a value as one with undefined, and what `set` would refuse as done.
fn define(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => s.convert(Unary::Key, B, 1),
        1 => s.run(Machine::ToDescriptor, [s.at(C)], OWN, 2),
        2 => {
            let (key, to) = (s.key(B), descriptor_of(s.mem, s.at(OWN)));
            let is_length = key == Key::Name(Name::LENGTH);
            if !is_length && !matches!(key, Key::Index(_)) {
                let given = [s.at(A), key.kept(), s.at(OWN), Value::TRUE];
                return s.run_last(Machine::Define, given);
            }
            let differs = |is: Option<bool>, stays: bool| is.is_some_and(|is| is != stays);
            if to.get.is_some()
                || to.set.is_some()
                || differs(to.configurable, !is_length)
                || differs(to.enumerable, !is_length)
                || differs(to.writable, true)
            {
                return Next::Return(Value::FALSE);
            }
            let value = to.value.unwrap_or(Value::UNDEFINED);
            match key {
                Key::Index(at) => done(set_index(s, at, value)),
                _ => begin_length(s, value),
            }
        }
        _ => done(set_length(s)),
    }
}

/// What a definition answers behind a write, whether that was refused or not.
fn done(next: Next) -> Next {
    match next {
        Next::Return(_) => Next::Return(Value::TRUE),
        next => next,
    }
}

/// §3.10.2 deleteProperty.
fn delete(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        return s.convert(Unary::Key, B, 1);
    }
    let (inner, key) = (s.object(A), s.key(B));
    match key {
        Key::Name(Name::LENGTH) => Next::Return(Value::FALSE),
        Key::Index(at) => {
            let is_last = of(s.mem, inner).len().checked_sub(1) == Some(at);
            if is_last {
                let scope = scope(s);
                write(s.mem, scope, inner, |mem, list| list.cut(mem, at));
            }
            Next::Return(Value::boolean(is_last))
        }
        key => s.run_last(Machine::Delete, [s.at(A), key.kept(), Value::FALSE]),
    }
}

/// Where a trap goes on, at the stage behind its own, to set the length: once `ToUint32` has the number, and once `ToNumber` has it.
const LENGTH: i32 = 3;

/// §3.10.9 "set the length", up to the conversions of what is given, which come one behind the other.
fn begin_length(s: &mut Step<'_, '_>, to: Value) -> Next {
    s.set(OWN, to);
    s.set(OWN + 1, to);
    s.convert(Unary::Number, OWN, LENGTH)
}

fn set_length(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == LENGTH {
        return s.convert(Unary::Number, OWN + 1, LENGTH + 1);
    }
    let (first, second) = (s.number(OWN), s.number(OWN + 1));
    let to = first as u32;
    if f64::from(to) != second {
        return s.range_error("The provided length is invalid.");
    }
    let inner = s.object(A);
    let len = of(s.mem, inner).len();
    if to > len {
        return Next::Return(Value::FALSE);
    }
    if to < len {
        let scope = scope(s);
        write(s.mem, scope, inner, |mem, list| list.cut(mem, to));
    }
    Next::Return(Value::TRUE)
}

/// §3.10.9 "set the indexed value".
fn set_index(s: &mut Step<'_, '_>, at: u32, to: Value) -> Next {
    let (inner, scope) = (s.object(A), scope(s));
    let len = of(s.mem, inner).len();
    if at > len {
        return Next::Return(Value::FALSE);
    }
    let store = s.interpreter.store;
    let sheet = to.as_object();
    let sheet = sheet.filter(|r| stylesheet::is_sheet(store, s.mem, *r));
    let Some(sheet) = sheet else {
        return s.type_error("Failed to convert value to 'CSSStyleSheet'.");
    };
    if let Some(why) = stylesheet::refusal(s.mem, scope, sheet) {
        return exception::next_whole(s, "NotAllowedError", why);
    }
    write(s.mem, scope, inner, |mem, list| {
        if at == len {
            return list.push(mem, to);
        }
        list.set(mem, at, to);
        list
    });
    Next::Return(Value::TRUE)
}
