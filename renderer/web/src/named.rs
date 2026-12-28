//! Web IDL §3.9 Legacy platform objects whose names a page writes: what js asks of such an object (`Exotic`), with an arm for each
//! interface that has a named setter, and HTML §3.2.6.6 Interface DOMStringMap.

use crate::attr;
use crate::collection;
use crate::convert::{self, Now};
use crate::custom_elements;
use crate::element;
use crate::exception;
use crate::member::{Built, web};
use crate::platform;
use crate::plugins;
use crate::storage;
use crate::style;
use crate::svg;
use renderer_dom::node::{self, Node};
use renderer_dom::{Attributes, QName};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::{Home, TEXT};
use renderer_js::builtins::{Call, Names, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Next, Step, operands};
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::property::{Key, Place, Property};
use renderer_js::store::{HIDDEN, Name, PLAIN, Store};

/// `dataset` of an HTML, SVG or MathML element.
pub fn dataset(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let element = call.this.as_object().expect("checked by who calls");
    let key = platform::own_name(call.store(), "dataset");
    if let Some(kept) = call.interpreter.own_name(call.mem, element, key) {
        return Ok(kept.value);
    }
    let of = Value::object(element);
    let r = platform::make(call.interpreter, call.mem, Home::DOMStringMap, of);
    // No site may remember how a map takes a key: see `Exotic`.
    call.interpreter.to_dictionary(call.mem, r);
    let made = Value::object(r);
    platform::keep(call.interpreter, call.mem, element, key, made);
    Ok(made)
}

pub const DATASET: &[Built] = &[crate::member::does("dataset", dataset)];

fn element_of(mem: &Mem, r: Ref<Object>) -> Ref<Node> {
    let element = platform::state(mem, r).as_object();
    element.expect("a map is of an element")
}

/// The units of a key that is a text, or none for a symbol.
fn units(store: &Store, key: Key) -> Option<Vec<u16>> {
    match key {
        Key::Index(index) => Some(index.to_string().encode_utf16().collect()),
        Key::Open(_) => None,
        Key::Name(name) if name.is_symbol() => None,
        Key::Name(name) => Some(store.text(name).units().collect()),
    }
}

const HYPHEN: u16 = 0x2D;

fn is_lower(unit: u16) -> bool {
    (0x61..=0x7A).contains(&unit)
}

/// The name of the attribute that a property of a map is, or none for a name with a hyphen before a small letter.
fn attribute_of(name: &[u16]) -> Option<Vec<u16>> {
    let is_odd = |pair: &[u16]| pair[0] == HYPHEN && is_lower(pair[1]);
    if name.windows(2).any(is_odd) {
        return None;
    }
    let mut all: Vec<u16> = "data-".encode_utf16().collect();
    for unit in name {
        if (0x41..=0x5A).contains(unit) {
            all.extend([HYPHEN, unit + 0x20]);
        } else {
            all.push(*unit);
        }
    }
    Some(all)
}

/// The name of the property that an attribute is, if it is one.
fn property_of(attribute: &[u16]) -> Option<Vec<u16>> {
    let prefix: Vec<u16> = "data-".encode_utf16().collect();
    let name = attribute.strip_prefix(&prefix[..])?;
    if name.iter().any(|unit| (0x41..=0x5A).contains(unit)) {
        return None;
    }
    let mut all = Vec::with_capacity(name.len());
    let mut at = 0;
    while let Some(unit) = name.get(at) {
        match name.get(at + 1) {
            Some(next) if *unit == HYPHEN && is_lower(*next) => {
                all.push(next - 0x20);
                at += 2;
            }
            _ => {
                all.push(*unit);
                at += 1;
            }
        }
    }
    Some(all)
}

fn name_of(store: &Store, units: &[u16]) -> Name {
    store.intern(renderer_base::Text::from_units(units))
}

/// The interfaces with a named setter.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Of {
    Map,
    Storage,
    Style,
    /// A select or its options, whose indices script writes.
    Options,
    /// A list of SVG, of which it writes the items that are there.
    Items,
}

fn of(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Object>) -> Option<Of> {
    match platform::interface_of(interpreter.store, mem, r)? {
        Home::DOMStringMap => Some(Of::Map),
        Home::Storage => Some(Of::Storage),
        Home::CSSStyleDeclaration => Some(Of::Style),
        Home::HTMLSelectElement | Home::HTMLOptionsCollection => Some(Of::Options),
        home if svg::is_list(home) => Some(Of::Items),
        _ => None,
    }
}

/// [[GetOwnProperty]].
pub fn own(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    key: Key,
) -> Option<Property> {
    if let Some(document) = platform::is_names_of(mem, r) {
        let name = match key {
            Key::Index(index) => interpreter.store.name(&index.to_string()),
            Key::Open(_) => return None,
            Key::Name(name) if name.is_symbol() => return None,
            Key::Name(name) => name,
        };
        let value = collection::of_window(interpreter, mem, document, name)?;
        return Some(Property {
            value,
            attributes: HIDDEN,
            place: Place::Computed,
        });
    }
    match of(interpreter, mem, r)? {
        Of::Storage => storage::own(interpreter, mem, r, key),
        Of::Style => style::own(interpreter, mem, r, key),
        Of::Map => own_of_map(interpreter.store, mem, r, key),
        Of::Options | Of::Items => None,
    }
}

fn own_of_map(store: &Store, mem: &mut Mem, r: Ref<Object>, key: Key) -> Option<Property> {
    let wanted = units(store, key)?;
    let all = node::attributes(mem, element_of(mem, r));
    // The standard asks for the attribute's name as it is written; Chrome 159 for the local one, whatever the namespace.
    let is = |name: QName| {
        let units: Vec<u16> = store.text(name.local_name(store)).units().collect();
        property_of(&units).as_ref() == Some(&wanted)
    };
    let found = Attributes::all(mem, all).find(|(name, _)| is(*name));
    let (_, value) = found?;
    Some(Property {
        value: convert::given_back(store, mem, value),
        attributes: PLAIN,
        place: Place::Computed,
    })
}

pub fn names(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Object>) -> Option<Names> {
    if platform::interface_of(interpreter.store, mem, r) == Some(Home::NamedNodeMap) {
        return Some(Names::Hidden(attr::names(interpreter.store, mem, r)));
    }
    let home = platform::interface_of(interpreter.store, mem, r);
    if matches!(home, Some(Home::HTMLCollection | Home::HTMLAllCollection)) {
        return Some(Names::Hidden(collection::names(interpreter.store, mem, r)));
    }
    if let Some(home) = home.filter(|home| plugins::is_list(*home)) {
        return Some(Names::Hidden(plugins::names(interpreter.store, home)));
    }
    match of(interpreter, mem, r)? {
        Of::Storage => return Some(storage::names(mem, r)),
        Of::Style => return Some(style::names(mem, r)),
        Of::Options | Of::Items => return None,
        Of::Map => {}
    }
    let store: &Store = interpreter.store;
    let all = node::attributes(mem, element_of(mem, r));
    let of = |(name, _): (QName, Value)| {
        let units: Vec<u16> = store.text(name.local_name(store)).units().collect();
        Some(name_of(store, &property_of(&units)?))
    };
    Some(Names::Are(
        Attributes::all(mem, all).filter_map(of).collect(),
    ))
}

/// The function that reads a property whose value the path does not know yet, or that waits for something.
pub fn reads(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    key: Key,
) -> Option<Value> {
    match of(interpreter, mem, r)? {
        Of::Storage => storage::reads(interpreter, mem, r, key),
        Of::Style => style::reads(interpreter, mem, r, key),
        Of::Map | Of::Options | Of::Items => None,
    }
}

/// The function that writes a property, which a setter of an ordinary one does not come before.
pub fn writes(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    key: Key,
) -> Option<Value> {
    match of(interpreter, mem, r)? {
        Of::Storage => return storage::writes(interpreter, mem, r, key),
        Of::Style => return style::writes(interpreter, mem, r, key),
        Of::Options | Of::Items if matches!(key, Key::Name(_)) => return None,
        Of::Map | Of::Options | Of::Items => {}
    }
    let name = match key {
        Key::Index(index) => interpreter.store.name(&index.to_string()),
        Key::Open(_) => return None,
        Key::Name(name) if name.is_symbol() => return None,
        Key::Name(name) => name,
    };
    let writes = web(interpreter.store).writes_named;
    Some(function(interpreter, mem, r, name, writes))
}

/// Whether the object alone says what is under the key: Web IDL §3.9.3 [[DefineOwnProperty]] of an interface without a setter for it,
/// and §3.7.4.2 of the named properties object.
pub fn keeps(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>, key: Key) -> bool {
    match key {
        Key::Open(_) => false,
        Key::Name(name) if name.is_symbol() => false,
        _ if platform::is_names_of(mem, r).is_some() => true,
        Key::Index(_) => {
            let home = platform::interface_of(interpreter.store, mem, r);
            home.is_some_and(collection::has_indices)
        }
        Key::Name(_) => (interpreter.store.tables.exotic.own)(interpreter, mem, r, key).is_some(),
    }
}

/// Whether the property is gone.
///
/// Residual: the attributeChangedCallback of an element that loses an attribute so runs at the next microtask. The diff that lets
/// `delete` of an object of the web run a machine calls it before the operator gives its value.
pub fn deletes(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>, key: Key) -> bool {
    match of(interpreter, mem, r) {
        Some(Of::Storage) => return storage::deletes(interpreter, mem, r, key),
        Some(Of::Style) => return style::deletes(interpreter.store, key),
        Some(Of::Options | Of::Items) => return false,
        Some(Of::Map) => {}
        None => return false,
    }
    let store = interpreter.store;
    let name = units(store, key).and_then(|property| attribute_of(&property));
    let name = name.expect("only what the map has is deleted");
    let name = QName::plain(name_of(store, &name));
    element::change_of(interpreter, mem, element_of(mem, r), name, None);
    true
}

/// A function that is made with the object and the name: the native of this number.
pub fn function(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    name: Name,
    number: u32,
) -> Value {
    let with = List::default().extend(mem, [Value::object(r), Value::name(name.0)]);
    let with = Row::value(Row::of(mem, with));
    Value::object(interpreter.native(mem, number, with))
}

/// The functions of `reads` and `writes`: each hands its object, its name and the value it was given to a machine.
pub fn read_named(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let [r, name] = made_with(call);
    let machine = web(call.interpreter.store).read_named;
    Err(Stop::Run(machine, operands([r, name])))
}

pub fn write_named(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let [r, name] = made_with(call);
    let machine = web(call.interpreter.store).write_named;
    let given = operands([r, name, call.argument(0)]);
    if custom_elements::active(call.interpreter, call.mem).is_none() {
        return Err(Stop::Run(machine, given));
    }
    Err(custom_elements::within(call, machine, given))
}

fn made_with(call: &Call<'_, '_>) -> [Value; 2] {
    let cells = *call.mem.get(Row::at(call.with)).cells;
    [0, 1].map(|i| cells.get(call.mem, i).expect("made with both"))
}

/// The machine of `reads`: the object in `A` and the name in `B`.
pub fn reads_name(s: &mut Step<'_, '_>) -> Next {
    let r = s.object(A);
    match of(s.interpreter, s.mem, r) {
        Some(Of::Style) => style::reads_name(s),
        _ => storage::reads_name(s),
    }
}

/// Web IDL §3.9.10 "invoke the named property setter" of the object in `A`: the name in `B` gets the value in `C`.
pub fn writes_name(s: &mut Step<'_, '_>) -> Next {
    let (r, name) = (s.object(A), Name(s.at(B).as_name().expect("a name")));
    let store = s.interpreter.store;
    let of = of(s.interpreter, s.mem, r).expect("an object with a named setter");
    let interface = match of {
        Of::Style => return style::writes_name(s),
        Of::Options => {
            let index = store.text(name).to_string().parse().expect("an index");
            let value = s.at(C);
            return crate::forms::write_index(s, r, index, value);
        }
        Of::Items => {
            let index = store.text(name).to_string().parse().expect("an index");
            return svg::put(s, r, index);
        }
        Of::Map => "DOMStringMap",
        Of::Storage => "Storage",
    };
    let says = |why: &str| {
        let name = store.text(name);
        format!("Failed to set a named property '{name}' on '{interface}': {why}")
    };
    if s.stage() == 0 {
        if s.at(C).as_symbol().is_some() {
            return s.type_error(&says("Cannot convert a Symbol value to a string"));
        }
        return convert::text_in(s, C, 1);
    }
    let value = s.at(C);
    let done = match of {
        Of::Storage => storage::set(s.interpreter, s.mem, r, name, value),
        Of::Map => set(s.interpreter, s.mem, r, name, value),
        Of::Style | Of::Options | Of::Items => unreachable!("it has a machine of its own"),
    };
    match done {
        Ok(()) => Next::Return(Value::UNDEFINED),
        Err((kind, why)) => {
            let error = exception::object(s.interpreter, s.mem, kind, &says(&why));
            Next::Throw(Value::object(error))
        }
    }
}

/// The setter of a map.
fn set(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    name: Name,
    value: Value,
) -> Result<(), (&'static str, String)> {
    let store = interpreter.store;
    let property: Vec<u16> = store.text(name).units().collect();
    let refuse = |kind, what: &[u16], why: &str| {
        let what = String::from_utf16_lossy(what);
        Err((kind, format!("'{what}' is not a valid {why} name.")))
    };
    let Some(name) = attribute_of(&property) else {
        return refuse("SyntaxError", &property, "property");
    };
    if !element::is_attribute_name(&name) {
        return refuse("InvalidCharacterError", &name, "attribute");
    }
    let Now::Is(value) = convert::now(interpreter, mem, TEXT, value) else {
        unreachable!("the value is a text, or an unknown one");
    };
    let name = QName::plain(name_of(store, &name));
    element::change_of(interpreter, mem, element_of(mem, r), name, Some(value));
    Ok(())
}
