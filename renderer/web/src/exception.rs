//! Web IDL §2.8.1 DOMException.

use crate::member::{Built, NEW, does, web};
use crate::platform;
use renderer_dom::node::prototype_home;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Next, Step};
use renderer_js::object::{Class, Object, ObjectValue, Row};
use renderer_js::realm::Realm;
use renderer_js::store::Store;
use renderer_js::text;

pub const MEMBERS: &[Built] = &[
    does(NEW, |call| {
        let (message, name) = (call.argument(0), call.argument(1));
        make(call, name, message)
    }),
    does("name", |call| Ok(part(call, 0))),
    does("message", |call| Ok(part(call, 1))),
    does("code", |call| {
        let name = part(call, 0);
        let name = text::whole(call.store(), call.mem, name).to_string();
        let code = CODES.iter().find(|of| of.0 == name).map_or(0, |of| of.1);
        Ok(Value::int(code))
    }),
];

fn part(call: &Call<'_, '_>, index: u32) -> Value {
    let this = call.this.as_object().expect("checked by who calls");
    let row = Row::at(platform::state(call.mem, this));
    let part = call.mem.get(row).cells.get(call.mem, index);
    part.expect("a name and a message")
}

fn make(call: &mut Call<'_, '_>, name: Value, message: Value) -> Result<Value, Stop> {
    let state = List::default().extend(call.mem, [name, message]);
    let state = Row::value(Row::of(call.mem, state));
    let r = platform::make(call.interpreter, call.mem, Home::DOMException, state);
    Ok(Value::object(r))
}

/// A new DOMException of this name.
pub fn object(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    name: &str,
    message: &str,
) -> Ref<Object> {
    let name = Value::name(interpreter.store.name(name).0);
    let message = text::of_str(mem, message);
    let state = List::default().extend(mem, [name, message]);
    let state = Row::value(Row::of(mem, state));
    let r = platform::make(interpreter, mem, Home::DOMException, state);
    // One that a page makes has no `stack`: Chrome 159.
    interpreter.give_trace(mem, r, Value::HOLE);
    r
}

/// What a machine threw that ran in the realm of who gets a message: a DOMException of the clone's is one of the realm that sends it.
pub fn brought(s: &mut Step<'_, '_>, thrown: Value) -> Value {
    let store = s.interpreter.store;
    let Some(r) = thrown.as_object() else {
        return thrown;
    };
    if platform::interface_of(store, s.mem, r) != Some(Home::DOMException) {
        return thrown;
    }
    let above = Realm::home(
        s.mem,
        s.interpreter.realm,
        prototype_home(Home::DOMException),
    );
    let state = platform::state(s.mem, r);
    if s.mem.get(r).prototype == above {
        return thrown;
    }
    let r = platform::make(s.interpreter, s.mem, Home::DOMException, state);
    s.interpreter.give_trace(s.mem, r, Value::HOLE);
    Value::object(r)
}

/// The throw of a new DOMException of this name, by the member that runs.
pub fn throw(call: &mut Call<'_, '_>, name: &str, message: &str) -> Stop {
    let store: &Store = call.interpreter.store;
    let context = web(store).context_of(store, call.mem, call.callee);
    let name = Value::name(store.name(name).0);
    let message = text::of_str(call.mem, &web(store).refusal(context, message));
    match make(call, name, message) {
        Ok(v) => {
            let r = v.as_object().expect("just made");
            call.interpreter.give_trace(call.mem, r, Value::HOLE);
            Stop::Throw(v)
        }
        Err(stop) => stop,
    }
}

/// Web IDL §2.8.1 "DOMException names table": the names that have a legacy code.
const CODES: &[(&str, i32)] = &[
    ("IndexSizeError", 1),
    ("HierarchyRequestError", 3),
    ("WrongDocumentError", 4),
    ("InvalidCharacterError", 5),
    ("NoModificationAllowedError", 7),
    ("NotFoundError", 8),
    ("NotSupportedError", 9),
    ("InUseAttributeError", 10),
    ("InvalidStateError", 11),
    ("SyntaxError", 12),
    ("InvalidModificationError", 13),
    ("NamespaceError", 14),
    ("InvalidAccessError", 15),
    ("TypeMismatchError", 17),
    ("SecurityError", 18),
    ("NetworkError", 19),
    ("AbortError", 20),
    ("URLMismatchError", 21),
    ("QuotaExceededError", 22),
    ("TimeoutError", 23),
    ("InvalidNodeTypeError", 24),
    ("DataCloneError", 25),
];

/// `throw` as what the machine of a member does next.
pub fn next(s: &mut Step<'_, '_>, name: &str, message: &str) -> Next {
    let store = s.interpreter.store;
    let context = web(store).context_of(store, s.mem, s.object(A));
    next_of(s, context, name, message)
}

/// The same with the whole of what it says.
pub fn next_whole(s: &mut Step<'_, '_>, name: &str, message: &str) -> Next {
    Next::Throw(Value::object(object(s.interpreter, s.mem, name, message)))
}

/// `next` of a machine that a member has work for it.
pub fn next_of(s: &mut Step<'_, '_>, context: i32, name: &str, message: &str) -> Next {
    let store = s.interpreter.store;
    let message = web(store).refusal(context, message);
    Next::Throw(Value::object(object(s.interpreter, s.mem, name, &message)))
}

/// What a message says of a thrown value, if its text is known without the page's code.
pub fn show(s: &Step<'_, '_>, v: Value) -> Option<String> {
    let Some(r) = v.as_object() else {
        return Some(s.show(v));
    };
    if s.mem.get(r).is(Class::Error) {
        return Some(s.show(v));
    }
    let home = platform::interface_of(s.interpreter.store, s.mem, r);
    if home != Some(Home::DOMException) {
        return None;
    }
    let parts = *s.mem.get(Row::at(platform::state(s.mem, r))).cells;
    let part = |i| s.show(parts.get(s.mem, i).expect("a name and a message"));
    Some(format!("{}: {}", part(0), part(1)))
}
