//! DOM §4.9.1 Interface NamedNodeMap and §4.9.2 Interface Attr. An element keeps names and values; a node for one is made when a script
//! asks for it, says what the element has as long as it is the element's, and keeps the value when it leaves.

use crate::element::{self, asked, by_name, by_parts, extract, lowered, text_or_null, uri};
use crate::exception;
use crate::given::{Given, GivenText};
use crate::member::{Built, attribute, does};
use crate::platform;
use renderer_content::store::Name;
use renderer_dom::node::{self, Node};
use renderer_dom::{Attributes, Kind, QName, Tree, attributes};
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Object, ObjectValue};
use renderer_js::property::{Got, Key, Place, Property};
use renderer_js::store::{CONFIGURABLE, ENUMERABLE, Store};
use renderer_js::text;

pub const ATTR: &[Built] = &[
    does("namespaceURI", |call| {
        let uri = call.mem.get(call.this_node()).name().uri(call.store());
        Ok(text_or_null(call.store(), uri))
    }),
    does("prefix", |call| {
        let prefix = call.mem.get(call.this_node()).name().prefix(call.store());
        Ok(text_or_null(call.store(), prefix))
    }),
    does("localName", |call| {
        let name = call.mem.get(call.this_node()).name();
        Ok(Value::name(name.local_name(call.store()).0))
    }),
    does("name", |call| {
        let name = call.mem.get(call.this_node()).name();
        Ok(Value::name(name.qualified(call.store()).0))
    }),
    attribute(
        "value",
        |call| Ok(attributes::value_of(call.mem, call.this_node())),
        |call| {
            let (this, value) = (call.this_node(), call.given(0));
            set_value(call.interpreter, call.mem, this, value);
            Ok(Value::UNDEFINED)
        },
    ),
    does("ownerElement", |call| {
        let element = node::attribute_element(call.mem, call.this_node());
        Ok(element.some().map_or(Value::NULL, Value::object))
    }),
    does("specified", |_| Ok(Value::TRUE)),
];

/// "Set an existing attribute value": that of its element, if it has one.
pub fn set_value(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, value: Value) {
    match node::attribute_element(mem, r).some() {
        Some(element) => {
            let name = mem.get(r).name();
            element::change_of(interpreter, mem, element, name, Some(value));
        }
        None => node::set_attribute_value(mem, r, value),
    }
}

/// Of an element.
pub const ELEMENT: &[Built] = &[
    does("attributes", |call| {
        let this = call.this_node();
        let home = Home::NamedNodeMap;
        let made = platform::same_of(call.interpreter, call.mem, this, "attributes", home);
        let map = made.as_object().expect("an object");
        platform::set(call.mem, map, home, Value::object(this));
        Ok(made)
    }),
    does("getAttributeNode", |call| {
        let (this, name) = (call.this_node(), asked(call, 0));
        let found = by_name(call.store(), call.mem, this, name);
        Ok(node_or_null(call.mem, this, found))
    }),
    does("getAttributeNodeNS", |call| {
        let (this, uri, local) = (call.this_node(), uri(call, 0), call.name_of(1));
        let found = by_parts(call.store(), call.mem, this, uri.as_ref(), local);
        Ok(node_or_null(call.mem, this, found))
    }),
    does("setAttributeNode", |call| set(call, call.this_node())),
    does("setAttributeNodeNS", |call| set(call, call.this_node())),
    does("removeAttributeNode", |call| {
        let (this, given) = (call.this_node(), call.given_node(0));
        if node::attribute_element(call.mem, given) != this {
            let why = "The node provided is owned by another element.";
            return Err(exception::throw(call, "NotFoundError", why));
        }
        let name = call.mem.get(given).name();
        element::change(call, this, name, None);
        Ok(Value::object(given))
    }),
];

fn node_or_null(mem: &mut Mem, element: Ref<Node>, found: Option<(QName, Value)>) -> Value {
    found.map_or(Value::NULL, |(name, _)| {
        Value::object(attributes::node(mem, element, name))
    })
}

/// DOM §4.9 "set an attribute" of an element: the one that it takes the place of, or null.
fn set(call: &mut Call<'_, '_>, element: Ref<Node>) -> Result<Value, Stop> {
    let new = call.given_node(0);
    let owner = node::attribute_element(call.mem, new);
    if !owner.is_none() && owner != element {
        let why = "The node provided is an attribute node that is already an attribute of another Element; attribute nodes must be explicitly cloned.";
        return Err(exception::throw(call, "InUseAttributeError", why));
    }
    if owner == element {
        return Ok(Value::object(new));
    }
    let store: &Store = call.interpreter.store;
    let (name, value) = (
        call.mem.get(new).name(),
        attributes::value_of(call.mem, new),
    );
    let (uri, local) = (name.uri(store), name.local_name(store));
    let old = by_parts(store, call.mem, element, uri.as_ref(), local);
    let replaced = node_or_null(call.mem, element, old);
    if let Some(old) = replaced.as_object() {
        attributes::detach(call.mem, element, old);
    }
    if let Some((before, _)) = old.filter(|old| old.0 != name) {
        element::change(call, element, before, None);
    }
    element::change(call, element, name, Some(value));
    attributes::attach(call.mem, element, new);
    Ok(replaced)
}

/// Of a document.
pub const DOCUMENT: &[Built] = &[
    does("createAttribute", |call| {
        let units = text::units(call.store(), call.mem, call.given(0));
        if !element::is_attribute_name(&units) {
            let name = String::from_utf16_lossy(&units);
            let why = format!("The localName provided ('{name}') contains an invalid character.");
            return Err(exception::throw(call, "InvalidCharacterError", &why));
        }
        let (this, name) = (call.this_node(), call.name_of(0));
        let name = if node::is_html_document(call.mem, this) {
            lowered(call.store(), name)
        } else {
            name
        };
        Ok(new(call, QName::plain(name)))
    }),
    does("createAttributeNS", |call| {
        let (uri, prefix, local) = extract(call, 0, 1, true)?;
        let store = call.interpreter.store;
        let name = QName::written(store, uri.as_ref(), prefix.as_ref(), &local);
        Ok(new(call, name))
    }),
];

fn new(call: &mut Call<'_, '_>, name: QName) -> Value {
    let (this, empty) = (call.this_node(), Value::name(Name::EMPTY.0));
    Value::object(node::attribute(call.mem, this, name, empty))
}

fn element_of(mem: &Mem, map: Ref<Object>) -> Ref<Node> {
    let element = platform::state(mem, map).as_object();
    element.expect("a map is an element's")
}

pub const MAP: &[Built] = &[
    does("length", |call| {
        Ok(Value::int(count(call.mem, call.this_node()) as i32))
    }),
    does("item", |call| {
        let index = call.given(0).as_number().expect("a number") as u32;
        let this = call.this_node();
        Ok(at(call.mem, this, index).unwrap_or(Value::NULL))
    }),
    does("getNamedItem", |call| {
        let (map, name) = (call.this_node(), call.name_of(0));
        Ok(named(call.interpreter.store, call.mem, map, name).unwrap_or(Value::NULL))
    }),
    does("getNamedItemNS", |call| {
        let element = element_of(call.mem, call.this_node());
        let (uri, local) = (uri(call, 0), call.name_of(1));
        let found = by_parts(call.store(), call.mem, element, uri.as_ref(), local);
        Ok(node_or_null(call.mem, element, found))
    }),
    does("setNamedItem", |call| {
        let element = element_of(call.mem, call.this_node());
        set(call, element)
    }),
    does("setNamedItemNS", |call| {
        let element = element_of(call.mem, call.this_node());
        set(call, element)
    }),
    does("removeNamedItem", |call| {
        let (map, name) = (call.this_node(), call.name_of(0));
        let found = named(call.interpreter.store, call.mem, map, name);
        let shown = call.store().text(name).to_string();
        remove(call, found, &shown)
    }),
    does("removeNamedItemNS", |call| {
        let element = element_of(call.mem, call.this_node());
        let (uri, local) = (uri(call, 0), call.name_of(1));
        let found = by_parts(call.store(), call.mem, element, uri.as_ref(), local);
        let found = found.map(|(name, _)| Value::object(attributes::node(call.mem, element, name)));
        let shown = call.store().text(local).to_string();
        let shown = match uri {
            Some(uri) => format!("{uri}::{shown}"),
            None => shown,
        };
        remove(call, found, &shown)
    }),
];

fn remove(call: &mut Call<'_, '_>, found: Option<Value>, shown: &str) -> Result<Value, Stop> {
    let Some(found) = found else {
        let why = format!("No item with name '{shown}' was found.");
        return Err(exception::throw(call, "NotFoundError", &why));
    };
    let element = element_of(call.mem, call.this_node());
    let name = call.mem.get(node::of_value(found)).name();
    element::change(call, element, name, None);
    Ok(found)
}

pub fn count(mem: &Mem, map: Ref<Object>) -> u32 {
    Attributes::len(mem, node::attributes(mem, element_of(mem, map)))
}

fn at(mem: &mut Mem, map: Ref<Object>, index: u32) -> Option<Value> {
    let element = element_of(mem, map);
    let (name, _) = Attributes::get(mem, node::attributes(mem, element), index)?;
    Some(Value::object(attributes::node(mem, element, name)))
}

fn named(store: &Store, mem: &mut Mem, map: Ref<Object>, name: Name) -> Option<Value> {
    let element = element_of(mem, map);
    let of = mem.get(element);
    let is_html = of.name().is_in_html(store) && node::is_html_document(mem, of.owner());
    let name = if is_html { lowered(store, name) } else { name };
    let (name, _) = by_name(store, mem, element, name)?;
    Some(Value::object(attributes::node(mem, element, name)))
}

/// What a map has beside its properties: its nodes by their places, and by the names that its prototype leaves.
pub fn own(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    map: Ref<Object>,
    key: Key,
) -> Option<Property> {
    let (value, attributes) = match key {
        Key::Index(index) => (at(mem, map, index)?, ENUMERABLE | CONFIGURABLE),
        Key::Open(_) => return None,
        Key::Name(name) if name.is_symbol() => return None,
        Key::Name(name) => {
            let above = mem.get(map).prototype;
            if !above.is_none() && !matches!(interpreter.get(mem, above, key), Got::Absent) {
                return None;
            }
            (named(interpreter.store, mem, map, name)?, CONFIGURABLE)
        }
    };
    Some(Property {
        value,
        attributes,
        place: Place::Computed,
    })
}

/// The "supported property names" of a map.
pub fn names(store: &Store, mem: &Mem, map: Ref<Object>) -> Vec<Name> {
    let element = element_of(mem, map);
    let of = mem.get(element);
    let is_html = of.name().is_in_html(store) && node::is_html_document(mem, of.owner());
    let mut all: Vec<Name> = Vec::new();
    for (name, _) in Attributes::all(mem, node::attributes(mem, element)) {
        let name = name.qualified(store);
        if !all.contains(&name) && !(is_html && lowered(store, name) != name) {
            all.push(name);
        }
    }
    all
}

/// Whether an attribute stands before another in their element's list.
pub fn precedes(mem: &Mem, a: Ref<Node>, b: Ref<Node>) -> bool {
    debug_assert!(
        mem.get(a).is_a(Kind::Attribute) && mem.get(b).is_a(Kind::Attribute),
        "two attributes are asked for their order"
    );
    let element = node::attribute_element(mem, a);
    let list = node::attributes(mem, element);
    let place = |r: Ref<Node>| Attributes::place(mem, list, mem.get(r).name());
    place(a) < place(b)
}
