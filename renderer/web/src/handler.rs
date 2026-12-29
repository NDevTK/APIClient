//! HTML §8.1.8.1 Event handlers: the attributes `onload` and the like, of objects and of markup. A handler is the listener that it
//! activates, so a target has one of a type at most, and one whose value is null has none.
//!
//! An element's handlers by its content attributes are its listeners once somebody asks for them, before any other. Those of the
//! body element that are the window's go to the window when somebody next asks for the window's.

use crate::document;
use crate::event;
use crate::given::Given;
use crate::member::{thread, web};
use crate::platform;
use crate::security_policy;
use crate::state::States;
use crate::target::{self, Listener, Listeners, flag, listeners};
use crate::window;
use renderer_base::hash::Numbered;
use renderer_dom::node::{self, Node};
use renderer_dom::{Attributes, Kind, QName, Space, Tree};
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::{Home, Member, Set, TYPES, Type, What};
use renderer_js::builtins::{Call, Stop};
use renderer_js::convert::{Unary, at_once};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, OWN, Step, operands};
use renderer_js::object::{Object, ObjectValue, tag};
use renderer_js::realm::Intrinsic;
use renderer_js::store::{Name, Store};
use renderer_js::text;

/// The members of GlobalEventHandlers that a body element has for its window, beside all of WindowEventHandlers.
const FORWARDED: [&str; 6] = [
    "onblur", "onerror", "onfocus", "onload", "onresize", "onscroll",
];

/// The types whose name is not that of the attribute behind the `on`.
const TYPES_OF: [(&str, &str); 4] = [
    ("onwebkitanimationend", "webkitAnimationEnd"),
    ("onwebkitanimationiteration", "webkitAnimationIteration"),
    ("onwebkitanimationstart", "webkitAnimationStart"),
    ("onwebkittransitionend", "webkitTransitionEnd"),
];

/// SMIL Animation 3 §3.8: those of an animation in a drawing.
const OF_ANIMATIONS: [(&str, &str); 3] = [
    ("onbegin", "beginEvent"),
    ("onend", "endEvent"),
    ("onrepeat", "repeatEvent"),
];

/// Whether the member is an event handler IDL attribute.
pub fn is_one(member: &Member) -> bool {
    let What::Attribute([(of, _)], Set::Yes, None) = &member.what else {
        return false;
    };
    match TYPES[*of as usize] {
        Type::Handler => true,
        Type::Nullable(inner) => matches!(TYPES[inner as usize], Type::Handler),
        _ => false,
    }
}

/// The type of the events that a handler of this name hears.
pub fn kind(name: &str) -> &str {
    let odd = TYPES_OF.iter().find(|of| of.0 == name);
    odd.map_or(&name[2..], |of| of.1)
}

/// The same for a member of this object.
fn kind_in<'a>(call: &Call<'_, '_>, name: &'a str) -> &'a str {
    let of = OF_ANIMATIONS.iter().find(|of| of.0 == name);
    match of.filter(|_| call.this.as_object().is_some_and(|r| is_svg(call.mem, r))) {
        Some((_, kind)) => kind,
        None => kind(name),
    }
}

/// The names of the content attributes.
pub struct Names {
    /// Beside each its type, and whether a body element has it for its window.
    attributes: Numbered<Name, (Name, bool)>,
    /// The attribute of each type.
    of_kind: Numbered<Name, Name>,
}

impl Names {
    pub fn new(store: &Store) -> Names {
        let mut names = Names {
            attributes: Numbered::default(),
            of_kind: Numbered::default(),
        };
        for home in [Home::HTMLElement, Home::HTMLBodyElement] {
            for member in home.interface().members.iter().filter(|of| is_one(of)) {
                let (name, kind) = (store.name(member.name), store.name(kind(member.name)));
                let is_windows = home == Home::HTMLBodyElement || FORWARDED.contains(&member.name);
                names.attributes.insert(name, (kind, is_windows));
                names.of_kind.insert(kind, name);
            }
        }
        for (name, kind) in OF_ANIMATIONS {
            let (name, kind) = (store.name(name), store.name(kind));
            names.attributes.insert(name, (kind, false));
            names.of_kind.insert(kind, name);
        }
        names
    }
}

fn is_body(mem: &Mem, r: Ref<Node>) -> bool {
    let name = mem.get(r).name();
    name == QName::html(Name::BODY) || name == QName::html(Name::FRAMESET)
}

/// The handlers in the attributes of an element that are its own, or with `windows` those of a body element for its window: the
/// types and the texts.
fn in_attributes(
    interpreter: &mut Interpreter<'_>,
    mem: &Mem,
    r: Ref<Node>,
    windows: bool,
) -> Vec<(Name, Value)> {
    let (names, is_body) = (&thread(interpreter).handlers.attributes, is_body(mem, r));
    let of = |(name, value): (QName, Value)| {
        if name.space() != Space::None {
            return None;
        }
        let (kind, is_windows) = names.get(&name.local())?;
        if node::is_refused(mem, r, name.local(), value) {
            return None;
        }
        (windows == (is_body && *is_windows)).then_some((*kind, value))
    };
    Attributes::all(mem, node::attributes(mem, r))
        .filter_map(of)
        .collect()
}

/// Whether an attribute of this name is a handler's.
pub fn is_name(interpreter: &mut Interpreter<'_>, name: QName) -> bool {
    let names = &thread(interpreter).handlers.attributes;
    name.space() == Space::None && names.contains_key(&name.local())
}

/// Whether an attribute of the target is its handler for events of the type.
pub fn is_in_attribute(
    interpreter: &mut Interpreter<'_>,
    mem: &Mem,
    r: Ref<Object>,
    kind: Name,
) -> bool {
    let object = mem.get(r);
    if !object.is_node() || !object.is_a(Kind::Element) {
        return false;
    }
    let attributes = node::attributes(mem, r);
    if attributes.is_none() {
        return false;
    }
    let name = thread(interpreter).handlers.of_kind.get(&kind);
    name.is_some_and(|name| {
        let value = Attributes::find(mem, attributes, QName::plain(*name));
        value.is_some_and(|value| !node::is_refused(mem, r, *name, value))
    })
}

/// Puts the handlers of the target's attributes in its new list.
pub fn take(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    list: Ref<Listeners>,
) {
    let object = mem.get(r);
    if object.is_node() && object.is_a(Kind::Element) {
        for (kind, value) in in_attributes(interpreter, mem, r, false) {
            let is_passive = target::is_passive(interpreter, mem, kind, r);
            target::noted(interpreter, mem, r, kind, is_passive);
            target::add(mem, list, kind, value, flag::HANDLER);
        }
    }
}

/// Puts the handlers that the body element has for the window in the window's list, once for each body element.
pub fn take_of_body(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let window = window::window(interpreter, mem);
    let of = mem.get(window);
    let (document, taken) = (of.document, of.body);
    let body = document::body(mem, document);
    if body == taken || body.is_none() {
        return;
    }
    mem.edit(window).body = body;
    let handlers = in_attributes(interpreter, mem, body, true);
    if handlers.is_empty() {
        return;
    }
    let global = interpreter.intrinsic(mem, Intrinsic::Global);
    let list = listeners(interpreter, mem, global);
    for (kind, value) in handlers {
        let is_passive = target::is_passive(interpreter, mem, kind, global);
        target::noted(interpreter, mem, global, kind, is_passive);
        set(mem, list, kind, value);
    }
}

/// An attribute of an element was set to a value, or taken away.
pub fn changed(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    name: QName,
    value: Value,
) {
    if name.space() != Space::None {
        return;
    }
    let is_refused = node::is_refused(mem, r, name.local(), value);
    let value = if is_refused { Value::NULL } else { value };
    let handlers = &thread(interpreter).handlers.attributes;
    let Some((kind, is_windows)) = handlers.get(&name.local()).copied() else {
        return;
    };
    let mut target = r;
    if is_windows && is_body(mem, r) {
        if mem.get(window::window(interpreter, mem)).body != r {
            return;
        }
        target = interpreter.intrinsic(mem, Intrinsic::Global);
    } else if target::own(interpreter, mem, r).is_none() {
        return;
    }
    let list = listeners(interpreter, mem, target);
    let is_passive = target::is_passive(interpreter, mem, kind, target);
    target::noted(interpreter, mem, target, kind, is_passive);
    set(mem, list, kind, value);
}

fn find(mem: &Mem, list: Ref<Listeners>, kind: Name) -> Option<Ref<Listener>> {
    target::all(mem, list).find(|r| {
        let listener = mem.get(*r);
        listener.flags & flag::HANDLER != 0 && listener.kind == Value::name(kind.0)
    })
}

/// Sets the handler for the type: an object, a text, or null for none.
fn set(mem: &mut Mem, list: Ref<Listeners>, kind: Name, value: Value) {
    match (find(mem, list, kind), value) {
        (Some(old), Value::NULL) => target::remove(mem, list, old),
        (None, Value::NULL) => {}
        (Some(old), value) => mem.edit(old).callback = value,
        (None, value) => {
            target::add(mem, list, kind, value, flag::HANDLER);
        }
    }
}

/// The object whose handler the attribute of `this` is, if it has one: HTML §8.1.8.1 "determine the target of an event handler".
fn target_of(call: &mut Call<'_, '_>, kind: Name) -> Option<Ref<Object>> {
    let this = call.this.as_object();
    let this = this.expect("`this` is checked before an algorithm runs");
    let of = call.mem.get(this);
    if !of.is_node() || !of.is_a(Kind::Element) || !is_body(call.mem, this) {
        return Some(this);
    }
    let names = &thread(call.interpreter).handlers;
    let is_windows = names
        .of_kind
        .get(&kind)
        .and_then(|name| names.attributes.get(name));
    if !is_windows.is_some_and(|of| of.1) {
        return Some(this);
    }
    let is_ours = of.owner() == window::document(call.interpreter, call.mem);
    is_ours.then(|| call.interpreter.intrinsic(call.mem, Intrinsic::Global))
}

/// The getter of an event handler IDL attribute.
pub fn read(call: &mut Call<'_, '_>, name: &str) -> Result<Value, Stop> {
    let kind = call.store().name(kind_in(call, name));
    let Some(target) = target_of(call, kind) else {
        return Ok(Value::NULL);
    };
    let Some(list) = target::heard(call.interpreter, call.mem, target, kind) else {
        return Ok(Value::NULL);
    };
    let Some(found) = find(call.mem, list, kind) else {
        return Ok(Value::NULL);
    };
    match call.mem.get(found).callback {
        value if text::is_text(value) => {
            let found = Value::handle::<{ tag::STATE }, _>(found);
            let given = operands([found, Value::object(target)]);
            Err(Stop::Run(web(call.interpreter.store).compile, given))
        }
        value => Ok(value),
    }
}

pub fn write(call: &mut Call<'_, '_>, name: &str) -> Result<Value, Stop> {
    let (kind, value) = (call.store().name(kind_in(call, name)), call.given(0));
    if let Some(target) = target_of(call, kind) {
        let list = listeners(call.interpreter, call.mem, target);
        let is_passive = target::is_passive(call.interpreter, call.mem, kind, target);
        target::noted(call.interpreter, call.mem, target, kind, is_passive);
        set(call.mem, list, kind, value);
    }
    Ok(Value::UNDEFINED)
}

/// HTML §8.1.8.1 "getting the current value of the event handler", of the listener in `A` whose target is in `B`: its text becomes
/// a function. Returns that, or null for a text that is none, which is reported.
pub fn compile(s: &mut Step<'_, '_>) -> Next {
    const CODE: usize = OWN;
    const SCOPES: usize = OWN + 1;
    let r = s.at(A).as_handle::<{ tag::STATE }, Listener>();
    let r = r.expect("a listener");
    match s.stage() {
        0 => {
            let body = s.mem.get(r).callback;
            if !text::is_text(body) {
                return Next::Return(body);
            }
            if !node::runs_scripts(s.mem, window::document(s.interpreter, s.mem)) {
                return Next::Return(Value::NULL);
            }
            let kind = Name(s.mem.get(r).kind.as_name().expect("a type is a name"));
            let name = thread(s.interpreter).handlers.of_kind[&kind];
            if security_policy::blocks_late(s.interpreter, s.mem, s.object(B), name, body) {
                s.mem.edit(r).callback = Value::NULL;
                return Next::Return(Value::NULL);
            }
            match around(s, s.object(B)).len() {
                0 => s.to(1),
                count => s.read_scopes(count, SCOPES, 1),
            }
        }
        1 => {
            let (kind, body) = (s.mem.get(r).kind, s.mem.get(r).callback);
            let kind = Name(kind.as_name().expect("a type is a name"));
            let name = thread(s.interpreter).handlers.of_kind[&kind];
            let store: &Store = s.interpreter.store;
            let name = store.text(name).to_string();
            let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
            let parameters = if name == "onerror" && s.object(B) == global {
                "event, source, lineno, colno, error"
            } else if is_svg(s.mem, s.object(B)) {
                "evt"
            } else {
                "event"
            };
            let scopes = s.at(SCOPES).as_int().map(|code| code as u32);
            s.read_function(&name, parameters, body, scopes, CODE, 2)
        }
        2 => {
            let (objects, shown) = (around(s, s.object(B)), window::shown(s.interpreter, s.mem));
            match s.read_code(CODE, &objects, shown) {
                Ok(function) => {
                    let function = Value::object(function);
                    s.mem.edit(r).callback = function;
                    Next::Return(function)
                }
                Err(error) => {
                    s.mem.edit(r).callback = Value::NULL;
                    s.run(web(s.interpreter.store).report, [error], CODE, 3)
                }
            }
        }
        _ => Next::Return(Value::NULL),
    }
}

/// SVG §15.8 "Event attributes": whether the handler's event is named as SVG has it.
fn is_svg(mem: &Mem, target: Ref<Object>) -> bool {
    let of = mem.get(target);
    of.is_node() && of.is_a(Kind::Element) && of.name().space() == Space::Svg
}

/// The objects that stand in the scope of an element's handler, the outermost first: its document, its form owner and itself.
fn around(s: &Step<'_, '_>, target: Ref<Object>) -> Vec<Value> {
    let of = s.mem.get(target);
    if !of.is_node() || !of.is_a(Kind::Element) {
        return Vec::new();
    }
    let states = States {
        store: s.interpreter.store,
        mem: s.mem,
    };
    let form = states.form_owner(target).map(node::value);
    let document = node::value(of.owner());
    [Some(document), form, Some(node::value(target))]
        .into_iter()
        .flatten()
        .collect()
}

/// Whether the event is an error that the window hears: HTML §8.1.8.1 "special error event handling".
fn is_special(s: &Step<'_, '_>, object: Ref<Object>) -> bool {
    let of = s.mem.get(event::of(s.mem, object));
    let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
    of.kind == Value::name(s.interpreter.store.name("error").0)
        && of.current == Value::object(global)
        && crate::platform::interface_of(s.interpreter.store, s.mem, object)
            == Some(Home::ErrorEvent)
}

/// What a handler is called with.
pub fn arguments(s: &Step<'_, '_>, object: Ref<Object>) -> Vec<Value> {
    if !is_special(s, object) {
        return vec![Value::object(object)];
    }
    let names = ["message", "filename", "lineno", "colno", "error"];
    let get = |name: &str| event::member(s.mem, object, Home::ErrorEvent, name);
    names.map(get).to_vec()
}

/// HTML §8.1.8.1 "the event handler processing algorithm" behind the call, whose result is in the cell.
pub fn returned(s: &mut Step<'_, '_>, object: Ref<Object>, got: usize) {
    let store = s.interpreter.store;
    if platform::interface_of(store, s.mem, object) == Some(Home::BeforeUnloadEvent) {
        let given = s.at(got);
        if given == Value::UNDEFINED || given == Value::NULL {
            return;
        }
        let of = event::of(s.mem, object);
        event::cancel(s.mem, of);
        let said = event::return_value(s.mem, object);
        if text::len(store, s.mem, said) == 0 {
            // Whoever asks the person does not show the text, so that an object is one is enough.
            let given = at_once(store, s.mem, Unary::Text, given);
            let given = given.unwrap_or(Value::name(store.name("[object Object]").0));
            event::set_return_value(s.mem, object, given);
        }
        return;
    }
    let cancels = if is_special(s, object) {
        Value::TRUE
    } else {
        Value::FALSE
    };
    if s.at(got) == cancels {
        let of = event::of(s.mem, object);
        event::cancel(s.mem, of);
    }
}
