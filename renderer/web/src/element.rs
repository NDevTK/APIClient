//! DOM §4.9 Interface Element, its attributes.

use crate::animation;
use crate::collection::{self, Filter};
use crate::control;
use crate::details;
use crate::dialog;
use crate::exception;
use crate::frames::{self, Frame};
use crate::given::{Given, GivenText};
use crate::handler;
use crate::image;
use crate::imports;
use crate::links;
use crate::member::{Built, attribute, does, steps};
use crate::node::tag_name;
use crate::player;
use crate::popover;
use crate::reflect::{is_space, lower};
use crate::refresh;
use crate::script;
use crate::security_policy;
use crate::sheets;
use crate::shown;
use crate::smil;
use crate::svg_files;
use crate::tokens;
use crate::tree::{self, Mode};
use crate::window;
use renderer_base::Text;
use renderer_content::store::Name;
use renderer_dom::custom;
use renderer_dom::node::{self, Changes, Node};
use renderer_dom::shadow;
use renderer_dom::{Attributes, Kind, QName, Tree, attributes};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{B, Next, Step};
use renderer_js::object::ObjectValue;
use renderer_js::store::Store;
use renderer_js::text;

pub const MEMBERS: &[Built] = &[
    does("namespaceURI", |call| {
        let uri = call.mem.get(call.this_node()).name().uri(call.store());
        Ok(text_or_null(call.store(), uri))
    }),
    does("prefix", |call| {
        let prefix = node::written(call.store(), call.mem, call.this_node()).prefix(call.store());
        Ok(text_or_null(call.store(), prefix))
    }),
    does("localName", |call| {
        let name = call.mem.get(call.this_node()).name();
        Ok(Value::name(name.local_name(call.store()).0))
    }),
    does("tagName", |call| {
        let this = call.this_node();
        Ok(Value::name(tag_name(call.store(), call.mem, this).0))
    }),
    attribute("id", |call| read(call, "id"), |call| write(call, "id")),
    attribute(
        "className",
        |call| read(call, "class"),
        |call| write(call, "class"),
    ),
    attribute(
        "slot",
        |call| read(call, "slot"),
        |call| write(call, "slot"),
    ),
    does("hasAttributes", |call| {
        let of = node::attributes(call.mem, call.this_node());
        Ok(Value::boolean(Attributes::len(call.mem, of) != 0))
    }),
    does("getAttributeNames", |call| {
        let of = node::attributes(call.mem, call.this_node());
        let names: Vec<Value> = Attributes::all(call.mem, of)
            .map(|(name, _)| Value::name(name.qualified(call.store()).0))
            .collect();
        let list = List::default().extend(call.mem, names);
        Ok(call.interpreter.array(call.mem, list))
    }),
    does("getAttribute", |call| {
        let (this, name) = (call.this_node(), asked(call, 0));
        let found = by_name(call.store(), call.mem, this, name);
        Ok(found.map_or(Value::NULL, |found| found.1))
    }),
    does("getAttributeNS", |call| {
        let (this, uri, local) = (call.this_node(), uri(call, 0), call.name_of(1));
        let found = by_parts(call.store(), call.mem, this, uri.as_ref(), local);
        Ok(found.map_or(Value::NULL, |found| found.1))
    }),
    does("setAttribute", |call| {
        let (this, value) = (call.this_node(), call.given(1));
        check_name(call, 0)?;
        let name = asked(call, 0);
        let found = by_name(call.store(), call.mem, this, name);
        let name = found.map_or(QName::plain(name), |found| found.0);
        change(call, this, name, Some(value));
        Ok(Value::UNDEFINED)
    }),
    does("setAttributeNS", |call| {
        let this = call.this_node();
        let (uri, prefix, local) = extract(call, 0, 1, true)?;
        let store = call.interpreter.store;
        let name = store.intern(local.clone());
        let found = by_parts(store, call.mem, this, uri.as_ref(), name);
        let name = found.map_or_else(
            || QName::written(store, uri.as_ref(), prefix.as_ref(), &local),
            |found| found.0,
        );
        let value = call.given(2);
        change(call, this, name, Some(value));
        Ok(Value::UNDEFINED)
    }),
    does("removeAttribute", |call| {
        let (this, name) = (call.this_node(), asked(call, 0));
        if let Some((name, _)) = by_name(call.store(), call.mem, this, name) {
            change(call, this, name, None);
        }
        Ok(Value::UNDEFINED)
    }),
    does("removeAttributeNS", |call| {
        let (this, uri, local) = (call.this_node(), uri(call, 0), call.name_of(1));
        if let Some((name, _)) = by_parts(call.store(), call.mem, this, uri.as_ref(), local) {
            change(call, this, name, None);
        }
        Ok(Value::UNDEFINED)
    }),
    does("toggleAttribute", |call| {
        let (this, force) = (call.this_node(), call.given(1));
        check_name(call, 0)?;
        let name = asked(call, 0);
        let found = by_name(call.store(), call.mem, this, name);
        Ok(Value::boolean(match found {
            None if force == Value::FALSE => false,
            None => {
                let empty = Value::name(Name::EMPTY.0);
                change(call, this, QName::plain(name), Some(empty));
                true
            }
            Some(_) if force == Value::TRUE => true,
            Some((name, _)) => {
                change(call, this, name, None);
                false
            }
        }))
    }),
    does("hasAttribute", |call| {
        let (this, name) = (call.this_node(), asked(call, 0));
        let found = by_name(call.store(), call.mem, this, name);
        Ok(Value::boolean(found.is_some()))
    }),
    does("hasAttributeNS", |call| {
        let (this, uri, local) = (call.this_node(), uri(call, 0), call.name_of(1));
        let found = by_parts(call.store(), call.mem, this, uri.as_ref(), local);
        Ok(Value::boolean(found.is_some()))
    }),
    does("classList", |call| tokens::of_attribute(call, "class")),
    does("part", |call| tokens::of_attribute(call, "part")),
    does("getElementsByTagName", by_tag_name),
    does("getElementsByTagNameNS", by_tag_name_ns),
    does("getElementsByClassName", by_class_name),
    steps("insertAdjacentElement", 0, |s| {
        let new = s.given_node(1);
        insert_adjacent(s, |_| new, Value::object(new))
    }),
    steps("insertAdjacentText", 0, |s| {
        let (this, data) = (s.this_node(), s.given(1));
        let make = |mem: &mut Mem| node::text(mem, mem.get(this).owner(), data);
        insert_adjacent(s, make, Value::UNDEFINED)
    }),
];

pub fn text_or_null(store: &Store, text: Option<Text>) -> Value {
    text.map_or(Value::NULL, |text| Value::name(store.intern(text).0))
}

fn read(call: &mut Call<'_, '_>, name: &str) -> Result<Value, Stop> {
    let name = QName::plain(call.store().name(name));
    let value = attributes::get(call.mem, call.this_node(), name);
    Ok(value.unwrap_or(Value::name(Name::EMPTY.0)))
}

fn write(call: &mut Call<'_, '_>, name: &str) -> Result<Value, Stop> {
    let (this, name) = (call.this_node(), QName::plain(call.store().name(name)));
    let value = call.given(0);
    change(call, this, name, Some(value));
    Ok(Value::UNDEFINED)
}

/// DOM §4.9 "set an attribute value" and "remove an attribute", with the attribute change steps of HTML. Every member that writes
/// an attribute does it here.
pub fn change(call: &mut Call<'_, '_>, element: Ref<Node>, name: QName, value: Option<Value>) {
    change_of(call.interpreter, call.mem, element, name, value);
}

pub fn change_of(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    element: Ref<Node>,
    name: QName,
    value: Option<Value>,
) {
    changes(interpreter, mem, element, (name, value), true);
}

/// The same of the attribute `style` as its declarations are written, on which no policy has a word.
pub fn declares(interpreter: &mut Interpreter<'_>, mem: &mut Mem, element: Ref<Node>, text: Value) {
    let name = QName::plain(interpreter.store.name("style"));
    changes(interpreter, mem, element, (name, Some(text)), false);
}

fn changes(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    element: Ref<Node>,
    (name, value): (QName, Option<Value>),
    is_judged: bool,
) {
    if value.is_none() && attributes::get(mem, element, name).is_none() {
        return;
    }
    let before = control::before(interpreter.store, mem, element, name);
    let was_open =
        details::is_open(interpreter, mem, element) || dialog::is_open(interpreter, mem, element);
    let was_popover = popover::before(interpreter, mem, element, name);
    let is_named = matches!(name, name if name == QName::plain(Name::SLOT) || name == QName::plain(Name::NAME));
    let old = is_named.then(|| attributes::get(mem, element, name));
    let reacts = custom::of(mem, element)
        .filter(|_| custom::state(mem, element) == custom::State::Custom)
        .map(|registry| (registry, attributes::get(mem, element, name)));
    match value {
        Some(value) => attributes::set(interpreter.store, mem, element, name, value),
        None => {
            attributes::remove(mem, element, name);
        }
    }
    if let Some(old) = old {
        shadow::renamed(interpreter.store, mem, element, name, [old, value]);
    }
    if let Some((registry, old)) = reacts {
        let both = [old, value].map(|v| v.unwrap_or(Value::NULL));
        custom::attribute_changed(interpreter.store, mem, registry, element, name, both);
    }
    if let Some(before) = before {
        control::changed(interpreter, mem, element, name, before);
    }
    script::changed(interpreter, mem, element, name, value.is_some());
    details::changed(interpreter, mem, element, name, was_open);
    dialog::changed(interpreter, mem, element, name, was_open);
    popover::changed(interpreter, mem, element, name, was_popover);
    smil::changed(interpreter, mem, element, name);
    node::set_named(mem, element, name.local(), Ref::NONE);
    if refresh::is_meta(mem, element) {
        refresh::meta(interpreter, mem, element);
    }
    if let Some(value) = value.filter(|_| name == QName::plain(interpreter.store.name("style"))) {
        animation::said(interpreter, mem, value);
        shown::said(interpreter, mem, value);
    }
    if value.is_some() && is_judged {
        security_policy::attributes(interpreter, mem, element, Some(name));
    } else {
        node::refuse(mem, element, name.local(), None);
    }
    if name == QName::plain(interpreter.store.name("href")) {
        security_policy::base(interpreter, mem, element);
    }
    let value = value.unwrap_or(Value::NULL);
    handler::changed(interpreter, mem, element, name, value);
}

/// What an element that a parser made does for the attributes that it came with, or a processing instruction for its data.
pub fn made(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Option<Ref<Frame>> {
    security_policy::attributes(interpreter, mem, r, None);
    if tree::is_connected(mem, r) && mem.get(r).owner() == window::document(interpreter, mem) {
        security_policy::enters(interpreter, mem, r);
    }
    begins(interpreter, mem, r)
}

/// The same of one that is a clone, whose attributes no policy is asked about again.
pub fn begins(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
) -> Option<Ref<Frame>> {
    if sheets::is_owner(mem, r) {
        // As where a script puts one in.
        Changes::note(mem, r);
    }
    if sheets::is_instruction(mem, r) {
        sheets::load(interpreter, mem, r, true);
        return None;
    }
    if mem.get(r).is_a(Kind::Element) {
        let style = QName::plain(interpreter.store.name("style"));
        if let Some(text) = attributes::get(mem, r, style) {
            animation::said(interpreter, mem, text);
            shown::said(interpreter, mem, text);
        }
    }
    if player::is_one(mem, r) {
        player::made(interpreter, mem, r);
    }
    smil::entered(interpreter, mem, r);
    match mem.get(r).name() {
        _ if image::may_show(mem, r) => image::update(interpreter, mem, r),
        _ if svg_files::is_one(interpreter.store, mem, r) => {
            svg_files::update(interpreter, mem, r);
        }
        _ if frames::is_container(mem, r) => {
            if tree::is_connected(mem, r)
                && mem.get(r).owner() == window::document(interpreter, mem)
            {
                return frames::made(interpreter, mem, r);
            }
        }
        name if name == QName::html(Name::DETAILS) => details::made(interpreter, mem, r),
        name if name == QName::html(Name::DIALOG) => dialog::entered(interpreter, mem, r),
        name if name == QName::html(Name::SOURCE) => {
            player::inserted(interpreter, mem, mem.get(r).parent(), r);
        }
        name if name == QName::html(Name::META) => refresh::meta(interpreter, mem, r),
        name if name == QName::html(Name::BODY) => frames::has_body(interpreter, mem, r),
        _ if sheets::is_style(mem, r) => imports::update(interpreter, mem, r, true),
        // One that a script took away meanwhile loads where it goes in again.
        _ if links::may_load(mem, r) && tree::is_connected(mem, r) => {
            links::load(interpreter, mem, r, true);
        }
        _ => {}
    }
    None
}

/// Infra §4.6 "ASCII lowercase" of a name.
pub fn lowered(store: &Store, name: Name) -> Name {
    let text = store.text(name);
    if !text.units().any(|unit| lower(unit) != unit) {
        return name;
    }
    let units: Vec<u16> = text.units().map(lower).collect();
    store.intern(Text::from_units(&units))
}

/// The qualified name an argument is, as an element of HTML in an HTML document asks for it: in lower case.
pub fn asked(call: &Call<'_, '_>, i: usize) -> Name {
    let (store, node) = (call.store(), call.mem.get(call.this_node()));
    let name = call.name_of(i);
    if node.name().is_html() && node::is_html_document(call.mem, node.owner()) {
        lowered(store, name)
    } else {
        name
    }
}

/// "Get an attribute by name": the first with this qualified name.
pub fn by_name(store: &Store, mem: &Mem, element: Ref<Node>, name: Name) -> Option<(QName, Value)> {
    let mut all = Attributes::all(mem, node::attributes(mem, element));
    all.find(|(of, _)| {
        *of == QName::plain(name) || of.space() as u32 != 0 && of.qualified(store) == name
    })
}

/// "Get an attribute by namespace and local name".
pub fn by_parts(
    store: &Store,
    mem: &Mem,
    element: Ref<Node>,
    uri: Option<&Text>,
    local: Name,
) -> Option<(QName, Value)> {
    let mut all = Attributes::all(mem, node::attributes(mem, element));
    all.find(|(of, _)| of.local_name(store) == local && of.uri(store).as_ref() == uri)
}

/// A namespace argument: the empty one is none.
pub fn uri(call: &Call<'_, '_>, i: usize) -> Option<Text> {
    call.text_of(i).filter(|uri| !uri.is_empty())
}

/// DOM §1.4 "valid attribute local name", of argument `i`.
pub fn check_name(call: &mut Call<'_, '_>, i: usize) -> Result<(), Stop> {
    let units = text::units(call.store(), call.mem, call.given(i));
    if is_attribute_name(&units) {
        return Ok(());
    }
    let name = String::from_utf16_lossy(&units);
    let why = format!("'{name}' is not a valid attribute name.");
    Err(exception::throw(call, "InvalidCharacterError", &why))
}

pub fn is_attribute_name(units: &[u16]) -> bool {
    !units.is_empty()
        && !units
            .iter()
            .any(|unit| is_space(*unit) || matches!(unit, 0 | 0x2F | 0x3D | 0x3E))
}

/// DOM §1.4 "valid namespace prefix".
fn is_prefix(units: &[u16]) -> bool {
    !units.is_empty()
        && !units
            .iter()
            .any(|unit| is_space(*unit) || matches!(unit, 0 | 0x2F | 0x3E))
}

/// DOM §1.4 "valid element local name".
pub fn is_element_name(units: &[u16]) -> bool {
    let is_letter = |unit: u16| (0x41..=0x5A).contains(&unit) || (0x61..=0x7A).contains(&unit);
    match units.first() {
        None => false,
        Some(first) if is_letter(*first) => is_prefix(units),
        Some(0x3A | 0x5F | 0x80..) => units[1..].iter().all(|unit| {
            is_letter(*unit) || matches!(unit, 0x30..=0x39 | 0x2D | 0x2E | 0x3A | 0x5F | 0x80..)
        }),
        Some(_) => false,
    }
}

/// Names the first unit of a name that cannot be where it stands, as Chrome does.
fn has_wrong_unit(units: &[u16]) -> String {
    let ends = |end: &usize| !is_element_name(&units[..*end]);
    let at = (1..=units.len()).find(ends).unwrap_or(units.len());
    let unit = String::from_utf16_lossy(&units[at - 1..at]);
    format!("contains the invalid character '{unit}'.")
}

type Parts = (Option<Text>, Option<Text>, Text);

/// DOM §1.4 "validate and extract" the namespace and the qualified name that the arguments `uri` and `name` are.
pub fn extract(
    call: &mut Call<'_, '_>,
    uri: usize,
    name: usize,
    is_attribute: bool,
) -> Result<Parts, Stop> {
    let uri = self::uri(call, uri);
    let units = text::units(call.store(), call.mem, call.given(name));
    let colon = units.iter().position(|unit| *unit == u16::from(b':'));
    let (prefix, local) = match colon {
        Some(at) => (Some(&units[..at]), &units[at + 1..]),
        None => (None, &units[..]),
    };
    let written = String::from_utf16_lossy(&units);
    let is_name = if is_attribute {
        is_attribute_name
    } else {
        is_element_name
    };
    let wrong = match prefix {
        Some([]) => Some("has an empty namespace prefix.".to_owned()),
        Some(prefix) if !is_prefix(prefix) => Some(has_wrong_unit(prefix)),
        _ if local.is_empty() => Some("has an empty local name.".to_owned()),
        _ => (!is_name(local)).then(|| has_wrong_unit(local)),
    };
    if let Some(why) = wrong {
        let why = format!("The qualified name provided ('{written}') {why}");
        return Err(exception::throw(call, "InvalidCharacterError", &why));
    }
    let is = |units: Option<&[u16]>, text: &str| {
        units.is_some_and(|units| units.iter().copied().eq(text.encode_utf16()))
    };
    let of = uri.as_ref().map(Text::to_string);
    let xmlns = of.as_deref() == Some("http://www.w3.org/2000/xmlns/");
    let says_xmlns = is(prefix, "xmlns") || prefix.is_none() && is(Some(local), "xmlns");
    if prefix.is_some() && uri.is_none()
        || is(prefix, "xml") && of.as_deref() != Some("http://www.w3.org/XML/1998/namespace")
        || says_xmlns != xmlns
    {
        let of = of.unwrap_or_default();
        let why = format!(
            "The namespace URI provided ('{of}') is not valid for the qualified name provided ('{written}')."
        );
        return Err(exception::throw(call, "NamespaceError", &why));
    }
    Ok((uri, prefix.map(Text::from_units), Text::from_units(local)))
}

/// "List of elements with qualified name".
pub fn by_tag_name(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let name = call.name_of(0);
    if call.store().text(name).units().eq([0x2A]) {
        return collection::live(call, Filter::All, [Value::HOLE; 2], &[]);
    }
    let lower = lowered(call.store(), name);
    let names = [Value::name(name.0), Value::name(lower.0)];
    collection::live(call, Filter::Qualified, names, &[])
}

/// "List of elements with namespace and local name".
pub fn by_tag_name_ns(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let any = |call: &Call<'_, '_>, i: usize| match call.given(i) {
        Value::NULL => Value::name(Name::EMPTY.0),
        _ => {
            let name = call.name_of(i);
            if call.store().text(name).units().eq([0x2A]) {
                Value::HOLE
            } else {
                Value::name(name.0)
            }
        }
    };
    let names = [any(call, 0), any(call, 1)];
    collection::live(call, Filter::Named, names, &[])
}

/// "List of elements with class names".
pub fn by_class_name(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let units = text::units(call.store(), call.mem, call.given(0));
    let intern = |token: &[u16]| Value::name(call.store().intern(Text::from_units(token)).0);
    let classes: Vec<Value> = collection::tokens(&units).map(intern).collect();
    let filter = match classes.is_empty() {
        true => Filter::Static,
        false => Filter::Classes,
    };
    collection::live(call, filter, [Value::HOLE; 2], &classes)
}

/// "Insert adjacent" what `make` gives once the place is known.
fn insert_adjacent(
    s: &mut Step<'_, '_>,
    make: impl FnOnce(&mut Mem) -> Ref<Node>,
    result: Value,
) -> Next {
    let this = s.object(B);
    let place = text::units(s.interpreter.store, s.mem, s.given(0));
    let is = |text: &str| {
        place
            .iter()
            .map(|unit| lower(*unit))
            .eq(text.encode_utf16())
    };
    let (parent, first, next) = {
        let node = s.mem.get(this);
        (node.parent(), node.first(), node.next())
    };
    let (parent, before) = if is("beforebegin") {
        (parent, this)
    } else if is("afterbegin") {
        (this, first)
    } else if is("beforeend") {
        (this, Ref::NONE)
    } else if is("afterend") {
        (parent, next)
    } else {
        let why = format!(
            "The value provided ('{}') is not one of 'beforeBegin', 'afterBegin', 'beforeEnd', or 'afterEnd'.",
            String::from_utf16_lossy(&place)
        );
        return exception::next(s, "SyntaxError", &why);
    };
    if parent.is_none() {
        return Next::Return(if result == Value::UNDEFINED {
            result
        } else {
            Value::NULL
        });
    }
    let new = make(s.mem);
    tree::insert_last(s, new, parent, before, result, Mode::Insert)
}

/// HTML §4.12.3 The template element.
pub const TEMPLATE: &[Built] = &[does("content", |call| {
    let contents = node::contents(call.mem, call.this_node());
    Ok(Value::object(contents))
})];
