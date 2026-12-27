//! Web IDL §2.12 Objects implementing interfaces: which interface an object of the web is of, and the ones that are no nodes.

use crate::member::web;
use renderer_content::store::{Symbol, SymbolSort};
use renderer_dom::node::{self, prototype_home};
use renderer_dom::{Kind, Tree, element_interface};
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, D, Next, Step};
use renderer_js::object::{Class, Object, ObjectValue};
use renderer_js::property::{Got, Key};
use renderer_js::realm::Realm;
use renderer_js::store::{CONFIGURABLE, HIDDEN, Name, Store};

/// The own cells of `Class::Platform`.
const HOME: u32 = 0;
const STATE: u32 = 1;

/// The interface that an object of the web was made as, or none for any other object.
pub fn interface_of(store: &Store, mem: &Mem, r: Ref<Object>) -> Option<Home> {
    let object = mem.get(r);
    Some(match object.class() {
        Class::Element | Class::NamedElement => element_interface(store, object.name()),
        Class::TextNode => Home::Text,
        Class::CDataSection => Home::CDATASection,
        Class::Comment => Home::Comment,
        Class::ProcessingInstruction => Home::ProcessingInstruction,
        Class::DocumentType => Home::DocumentType,
        Class::Document => node::document_interface(mem, r),
        Class::DocumentFragment => Home::DocumentFragment,
        Class::ShadowRoot => Home::ShadowRoot,
        Class::Attr => Home::Attr,
        Class::Platform => {
            // The global object has none until `open` makes it a Window.
            Home::number(object.own_cell(HOME).as_int()? as usize)
        }
        _ => return None,
    })
}

/// Web IDL §2.12 "implements" the interface.
#[inline]
pub fn implements(store: &Store, mem: &Mem, r: Ref<Object>, home: Home) -> bool {
    let object = mem.get(r);
    match home {
        // Most of what is asked is asked of these.
        Home::Node => object.is_node(),
        Home::Element => object.is_node() && object.is_a(Kind::Element),
        _ => interface_of(store, mem, r).is_some_and(|of| of.is(home)),
    }
}

/// A new object of the interface in the interpreter's realm.
pub fn make(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    home: Home,
    state: Value,
) -> Ref<Object> {
    let above = Realm::home(mem, interpreter.realm, prototype_home(home));
    let cells = [Value::int(home as i32), state];
    let r = interpreter.object_of(mem, Class::Platform, above, &cells);
    unforgeable(interpreter, mem, r, home);
    r
}

/// Web IDL §3.7.6 Attributes: gives an object of the interface the members that are [LegacyUnforgeable].
///
/// Residual: of the documents the page's own has them. One that a script makes finds no `location`, where it is to be null.
pub fn unforgeable(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>, home: Home) {
    let store: &Store = interpreter.store;
    for (of, object, names) in &web(store).unforgeable {
        if !home.is(*of) {
            continue;
        }
        let object = Realm::home(mem, interpreter.realm, *object);
        for name in names {
            let key = Key::Name(store.name(name));
            let member = interpreter.own(mem, object, key);
            let member = member.expect("the realm was made with it");
            let attributes = member.attributes & !CONFIGURABLE;
            interpreter.add(mem, r, key, member.value, attributes);
        }
    }
}

/// [SameObject]: the object of an interface that `this` has under a name, made when it is first asked for.
pub fn same(call: &mut Call<'_, '_>, name: &str, home: Home) -> Result<Value, Stop> {
    let this = call.this.as_object().expect("checked by who calls");
    Ok(same_of(call.interpreter, call.mem, this, name, home))
}

/// `same` of another object than `this`.
pub fn same_of(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    name: &str,
    home: Home,
) -> Value {
    let key = own_name(interpreter.store, name);
    if let Some(kept) = interpreter.own_name(mem, r, key) {
        return kept.value;
    }
    let made = Value::object(make(interpreter, mem, home, Value::HOLE));
    keep(interpreter, mem, r, key, made);
    made
}

/// HTML §7.2.2.3 and Web IDL §3.7.4 Named properties object: that of the window of a document, which stands behind the window's
/// prototype.
pub fn names_of_window(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Object>,
) -> Ref<Object> {
    let above = Realm::home(mem, interpreter.realm, prototype_home(Home::EventTarget));
    let cells = [Value::HOLE, Value::object(document)];
    let r = interpreter.object_of(mem, Class::Platform, above, &cells);
    let store: &Store = interpreter.store;
    let (tag, name) = (Name::TO_STRING_TAG, store.name("WindowProperties"));
    interpreter.add_name(mem, r, tag, Value::name(name.0), CONFIGURABLE);
    r
}

/// The document whose window this object has the names of, if it is one such.
pub fn is_names_of(mem: &Mem, r: Ref<Object>) -> Option<Ref<Object>> {
    let object = mem.get(r);
    let is_one = object.is(Class::Platform) && object.own_cell(HOME) == Value::HOLE;
    is_one.then(|| object.own_cell(STATE).as_object()).flatten()
}

/// The interface of an object of the web that is no node.
pub fn home(mem: &Mem, r: Ref<Object>) -> Option<Home> {
    let object = mem.get(r);
    debug_assert!(object.is(Class::Platform), "asked of an object of the web");
    Some(Home::number(object.own_cell(HOME).as_int()? as usize))
}

/// Whether any object is one of this interface, which is none of the nodes'.
pub fn is_made_as(mem: &Mem, r: Ref<Object>, of: Home) -> bool {
    mem.get(r).is(Class::Platform) && home(mem, r) == Some(of)
}

/// What an object that is no node keeps for its interface.
pub fn state(mem: &Mem, r: Ref<Object>) -> Value {
    let object = mem.get(r);
    debug_assert!(object.is(Class::Platform), "asked of an object of the web");
    object.own_cell(STATE)
}

/// Makes an object that a table made one of the web's.
pub fn set(mem: &mut Mem, r: Ref<Object>, home: Home, state: Value) {
    let object = mem.edit(r);
    object.set_own_cell(HOME, Value::int(home as i32));
    object.set_own_cell(STATE, state);
}

/// A key that no script can spell, for what an object of the web keeps as a property.
pub fn own_name(store: &Store, name: &str) -> Name {
    let description = Some(store.name(name));
    let sort = SymbolSort::Private(None);
    store.symbol_of(Symbol { description, sort })
}

/// Has an object keep a value under such a key, which it does not have, whether or not a script made it take no more.
pub fn keep(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    name: Name,
    value: Value,
) {
    interpreter.add_name(mem, r, name, value, HIDDEN);
}

/// Web IDL §3.7.1 "internally create a new object implementing the interface" for a constructor: `r` gets the prototype that its
/// new.target says.
pub fn made(call: &mut Call<'_, '_>, r: Ref<Object>) -> Result<Value, Stop> {
    if call.new_target != Value::object(call.callee)
        && let Some(target) = call.new_target.as_object()
    {
        match call
            .interpreter
            .get(call.mem, target, Key::Name(Name::PROTOTYPE))
        {
            Got::Value(v) => {
                let prototype = v.as_object().unwrap_or_else(|| {
                    let interpreter = &call.interpreter;
                    interpreter.class_above(call.mem, call.callee, call.new_target)
                });
                call.mem.edit(r).prototype = prototype;
            }
            Got::Absent => {}
            _ => return Err(Stop::Gap("a new.target whose `prototype` runs code")),
        }
    }
    Ok(Value::object(r))
}

/// `made` of a constructor of several steps.
pub fn made_by(s: &mut Step<'_, '_>, r: Ref<Object>) -> Next {
    let mut call = Call {
        interpreter: s.interpreter,
        mem: s.mem,
        this: s.frame[B],
        arguments: &[],
        new_target: s.frame[D],
        callee: s.frame[A].as_object().expect("the member"),
        with: Value::HOLE,
    };
    match made(&mut call, r) {
        Ok(v) => Next::Return(v),
        Err(stop) => crate::member::next(stop),
    }
}
