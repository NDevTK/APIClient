//! css-style-attr-1 and cssom-1 §6.6 CSS Declaration Blocks: `style` of an element, whose declarations are the attribute's text. The
//! object of a computed style has the same members, which ask `computed`.
//! They are read from it again at each use, and each change writes it, so a path has no other state of them. Their order is
//! that of the text: where Chrome 159 puts a longhand of a shorthand, or one made important, in the place of another one's, an
//! index finds it where the text has it.
//!
//! Residual. Not covered: a rest within one attribute's text; and what an unknown gave of a value, which is known text once the block
//! is written. The next diffs build: the block's reader as a record of the path, which it is made for already; and the text of a
//! block as a join of the values' own cuts. Absence shows as: a step far longer than its work where a page sets a style of a million
//! units; and a source that goes unnamed where a page reads its `style` attribute back.

use crate::animation;
use crate::computed::{self, Subject};
use crate::convert;
use crate::element;
use crate::given::{Given, GivenText};
use crate::member::{Built, attribute, does, steps, thread, web};
use crate::{exception, named, platform, stylesheet};
use renderer_base::hash::Seeded;
use renderer_base::{Text, Work};
use renderer_css::block::{self, Block, Of, ValueReader};
use renderer_css::parser;
use renderer_css::properties::{Property, attribute_names, is_descriptor};
use renderer_css::token::Source;
use renderer_css::tokenizer::Tokens;
use renderer_dom::node::Node;
use renderer_dom::{QName, Tree, attributes, flag};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Names, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Next, Step};
use renderer_js::map::Map;
use renderer_js::need;
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::property::{self, Key, Place};
use renderer_js::store::{CONFIGURABLE, ENUMERABLE, Name, PLAIN, Store};
use renderer_js::text;
use std::collections::HashMap;
use std::sync::Arc;
use std::task::Poll;

/// The members of ElementCSSInlineStyle.
pub const INLINE: &[Built] = &[does("style", |call| {
    let element = call.this_node();
    Ok(Value::object(of_element(
        call.interpreter,
        call.mem,
        element,
    )))
})];

fn of_element(interpreter: &mut Interpreter<'_>, mem: &mut Mem, element: Ref<Node>) -> Ref<Object> {
    let key = platform::own_name(interpreter.store, "style");
    if let Some(kept) = interpreter.own_name(mem, element, key) {
        return kept.value.as_object().expect("the style of an element");
    }
    let names = names_of_realm(interpreter, mem);
    let state = List::default().extend(mem, [Value::object(element), names]);
    let state = Row::value(Row::of(mem, state));
    let r = platform::make(interpreter, mem, Home::CSSStyleDeclaration, state);
    platform::keep(interpreter, mem, element, key, Value::object(r));
    r
}

/// Sets a declaration in the `style` attribute of an element.
pub fn put(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    element: Ref<Node>,
    of: Of,
    value: Value,
) -> Result<(), Stop> {
    let style = of_element(interpreter, mem, element);
    set(interpreter, mem, style, of, value, false)
}

pub const MEMBERS: &[Built] = &[
    attribute(
        "cssText",
        |call| {
            if subject(call).is_some() {
                return Ok(Value::name(Name::EMPTY.0));
            }
            let (block, store) = (this_block(call), call.interpreter.store);
            Ok(text::of_units(call.mem, &block.css_text(store)))
        },
        |call| {
            writable(call, None)?;
            let text = text::whole(call.store(), call.mem, call.text_or_empty(0));
            let this = call.this_node();
            let owner = owner(call.interpreter.store, call.mem, this);
            let block = block::read(call.interpreter.store, &text, owner.is_quirky(call.mem));
            write(call.interpreter, call.mem, this, &block)?;
            Ok(Value::UNDEFINED)
        },
    ),
    does("length", |call| {
        let this = call.this_node();
        Ok(Value::int(count(call.interpreter, call.mem, this) as i32))
    }),
    does("parentRule", |call| {
        let this = call.this_node();
        Ok(match owner(call.interpreter.store, call.mem, this) {
            Owner::Rule(rule) if subject(call).is_none() => Value::object(rule),
            _ => Value::NULL,
        })
    }),
    attribute(
        "cssFloat",
        |call| {
            let float = Property::of("float").expect("it is in the table");
            Ok(value(call, Of::Property(float)))
        },
        |call| {
            let float = Property::of("float").expect("it is in the table");
            writable(call, Some(Of::Property(float)))?;
            let (this, value) = (call.this_node(), call.text_or_empty(0));
            set(
                call.interpreter,
                call.mem,
                this,
                Of::Property(float),
                value,
                false,
            )?;
            Ok(Value::UNDEFINED)
        },
    ),
    does("item", |call| {
        let (this, index) = (call.this_node(), call.number(0) as u32);
        let name = item(call.interpreter, call.mem, this, index);
        Ok(name.unwrap_or(Value::name(Name::EMPTY.0)))
    }),
    steps("getPropertyValue", 0, |s| {
        let store = s.interpreter.store;
        let named = text::units(store, s.mem, s.given(0));
        let this = s.this_node();
        Next::Return(match Of::named(store, &named) {
            Some(of) => match computed::subject(store, s.mem, this) {
                Some(subject) => need!(computed::text_ready(s, subject, of)),
                None => {
                    let block = block(s.interpreter, s.mem, this);
                    text::of_units(s.mem, &block.text(store, of))
                }
            },
            None => Value::name(Name::EMPTY.0),
        })
    }),
    does("getPropertyPriority", |call| {
        let is_computed = subject(call).is_some();
        let is = !is_computed && given(call).is_some_and(|of| this_block(call).is_important(of));
        let text = if is { "important" } else { "" };
        Ok(Value::name(call.store().name(text).0))
    }),
    does("setProperty", |call| {
        refuses(call)?;
        let priority = call.text_of(2).unwrap_or(Text::from("")).to_string();
        let important = priority.eq_ignore_ascii_case("important");
        if let Some(of) = given(call)
            && (important || priority.is_empty())
        {
            let (this, value) = (call.this_node(), call.text_or_empty(1));
            set(call.interpreter, call.mem, this, of, value, important)?;
        }
        Ok(Value::UNDEFINED)
    }),
    does("removeProperty", |call| {
        refuses(call)?;
        let Some(of) = given(call) else {
            return Ok(Value::name(Name::EMPTY.0));
        };
        let old = value(call, of);
        let this = call.this_node();
        remove(call.interpreter, call.mem, this, of)?;
        Ok(old)
    }),
];

/// The texts of style attributes that a thread read, by what they say and whether their document is in quirks mode.
pub type Blocks = HashMap<(Text, bool), Arc<Block>, Seeded>;

/// Texts kept. A page that makes more has them read again.
const KEPT: usize = 1 << 12;

/// The property that the first argument names.
fn given(call: &Call<'_, '_>) -> Option<Of> {
    Of::named(
        call.store(),
        &text::units(call.store(), call.mem, call.given(0)),
    )
}

/// Whose computed style `this` is, if it is one.
fn subject(call: &Call<'_, '_>) -> Option<Subject> {
    let this = call.this.as_object().expect("checked by who calls");
    computed::subject(call.interpreter.store, call.mem, this)
}

/// The error of a member that writes, where the style is a computed one.
fn writable(call: &mut Call<'_, '_>, of: Option<Of>) -> Result<(), Stop> {
    if subject(call).is_none() {
        return Ok(());
    }
    let why = computed::refusal(call.interpreter.store, of);
    Err(exception::throw(call, READ_ONLY, &why))
}

/// The same of one that is given a name, which the message says as it is.
fn refuses(call: &mut Call<'_, '_>) -> Result<(), Stop> {
    if subject(call).is_none() {
        return Ok(());
    }
    let name = text::units(call.store(), call.mem, call.given(0));
    let name = call.store().intern(Text::from_units(&name));
    writable(call, Some(Of::Custom(name)))
}

const READ_ONLY: &str = "NoModificationAllowedError";

/// Whose declarations an object has.
#[derive(Clone, Copy)]
enum Owner {
    Element(Ref<Node>),
    /// §6.4.3 `style` of a rule.
    Rule(Ref<Object>),
}

impl Owner {
    fn is_quirky(self, mem: &Mem) -> bool {
        match self {
            Owner::Element(element) => mem.get(mem.get(element).owner()).has(flag::QUIRKS),
            Owner::Rule(rule) => stylesheet::is_quirky(mem, rule),
        }
    }
}

fn owner(store: &Store, mem: &Mem, r: Ref<Object>) -> Owner {
    let state = *mem.get(Row::at(platform::state(mem, r))).cells;
    let owner = state.get(mem, 0).and_then(|v| v.as_object());
    let owner = owner.expect("a style is an element's or a rule's");
    match platform::implements(store, mem, owner, Home::CSSRule) {
        true => Owner::Rule(owner),
        false => Owner::Element(owner),
    }
}

/// `style` of a rule.
pub fn of_rule(interpreter: &mut Interpreter<'_>, mem: &mut Mem, rule: Ref<Object>) -> Value {
    let names = names_of_realm(interpreter, mem);
    let state = List::default().extend(mem, [Value::object(rule), names]);
    let state = Row::value(Row::of(mem, state));
    let made = platform::make(interpreter, mem, Home::CSSStyleDeclaration, state);
    Value::object(made)
}

/// The cells of an element's `style`, behind its owner, the names of the realm and the hole where a computed style says of what it is: the last text of the attribute that a script's
/// declarations gave it, and the same with all their digits.
const WRITTEN: u32 = 3;
const EXACT: u32 = 4;

/// The declarations that a script gave an element with all their digits, where they are still those of its attribute.
pub fn exactly(store: &Store, mem: &Mem, element: Ref<Node>) -> Option<Text> {
    let style = animation::kept(store, mem, element, "style")?.as_object()?;
    let cells = *mem.get(Row::at(platform::state(mem, style))).cells;
    let written = cells.get(mem, WRITTEN)?;
    let is_now = attributes::get(mem, element, name(store)) == Some(written);
    is_now.then(|| text::whole(store, mem, cells.get(mem, EXACT).expect("beside it")))
}

fn name(store: &Store) -> QName {
    QName::plain(store.name("style"))
}

/// The declarations of the object's element or rule.
fn block(interpreter: &mut Interpreter<'_>, mem: &Mem, r: Ref<Object>) -> Arc<Block> {
    let (store, owner) = (interpreter.store, owner(interpreter.store, mem, r));
    let element = match owner {
        Owner::Element(element) => element,
        Owner::Rule(rule) => return Arc::new(stylesheet::block(interpreter, mem, rule)),
    };
    let Some(value) = attributes::style(store, mem, element) else {
        return Arc::default();
    };
    let text = exactly(store, mem, element).unwrap_or_else(|| text::whole(store, mem, value));
    let key = (text, owner.is_quirky(mem));
    let blocks = &mut thread(interpreter).styles;
    if blocks.len() >= KEPT {
        blocks.clear();
    }
    let block = blocks.entry(key);
    block
        .or_insert_with_key(|(text, quirks)| Arc::new(block::read(store, text, *quirks)))
        .clone()
}

fn this_block(call: &mut Call<'_, '_>) -> Arc<Block> {
    let this = call.this_node();
    block(call.interpreter, call.mem, this)
}

fn value(call: &mut Call<'_, '_>, of: Of) -> Value {
    if let Some(subject) = subject(call) {
        return computed::text(call.interpreter, call.mem, subject, of);
    }
    let (block, store) = (this_block(call), call.interpreter.store);
    text::of_units(call.mem, &block.text(store, of))
}

/// The name of the declaration at `index`.
fn item(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    index: u32,
) -> Option<Value> {
    if let Some(subject) = computed::subject(interpreter.store, mem, r) {
        return computed::item(interpreter, mem, subject, index);
    }
    let block = block(interpreter, mem, r);
    let name = match block.declarations.get(index as usize)?.of {
        Of::Property(property) => interpreter.store.name(property.name()),
        Of::Custom(name) => name,
    };
    Some(Value::name(name.0))
}

/// §6.6 "update style attribute for", or the declarations of the rule.
fn write(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    block: &Block,
) -> Result<(), Stop> {
    let element = match owner(interpreter.store, mem, r) {
        Owner::Element(element) => element,
        Owner::Rule(rule) => return stylesheet::declare(interpreter, mem, rule, block),
    };
    let store = interpreter.store;
    let text = text::of_units(mem, &block.css_text(store));
    let state = Row::at(platform::state(mem, r));
    let mut cells = std::mem::take(&mut mem.edit(state).cells).cut(mem, WRITTEN - 1);
    if block.says_more(store) {
        let exact = text::of_units(mem, &block.exact_text(store));
        cells = cells.extend(mem, [Value::HOLE, text, exact]);
    }
    mem.edit(state).cells = cells;
    element::declares(interpreter, mem, element, text);
    Ok(())
}

fn remove(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    of: Of,
) -> Result<(), Stop> {
    let mut block = Block::clone(&block(interpreter, mem, r));
    match block.remove(of) {
        true => write(interpreter, mem, r, &block),
        false => Ok(()),
    }
}

/// §6.6.1 setProperty(), behind the checks of its name and its priority: a value that is none of the property's changes nothing.
fn set(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    of: Of,
    value: Value,
    important: bool,
) -> Result<(), Stop> {
    let store = interpreter.store;
    let text = text::whole(store, mem, value);
    if text.is_empty() {
        return remove(interpreter, mem, r, of);
    }
    let owner = owner(store, mem, r);
    let quirks = owner.is_quirky(mem);
    let mut block = Block::clone(&block(interpreter, mem, r));
    let sets = tokenized(&text, |text| {
        let mut reader = ValueReader::new(of, text.trimmed(0..text.end()));
        let mut work = Work::new(u32::MAX);
        match reader.step(text, store, quirks, &mut block.values, &mut work) {
            Poll::Ready(sets) => sets,
            Poll::Pending => panic!("a text of 2^32 units"),
        }
    });
    match sets {
        Some(sets) => {
            if block.set(store, of, &sets, important) {
                write(interpreter, mem, r, &block)?;
            }
        }
        None => {
            if let Some(gap) = renderer_css::declaration::unbuilt(of, &text) {
                return Err(Stop::Gap(gap));
            }
        }
    }
    Ok(())
}

/// Reads a text by its tokens, in one piece.
pub fn tokenized<R>(text: &Text, read: impl FnOnce(parser::Text<'_, u16>) -> R) -> R {
    let units: Vec<u16> = text.units().collect();
    let mut tokens = Tokens::default();
    let done = tokens.step(&units[..], &mut Work::new(u32::MAX));
    assert!(done, "a text of 2^32 units");
    read(parser::Text {
        source: Source { units: &units[..] },
        tokens: &tokens.list,
    })
}

/// What a property of the object is by its name: §6.6.1's camel-cased, webkit-cased and dashed attributes. A descriptor's is there
/// and never has a value.
enum Named {
    Property(Of),
    Descriptor,
}

fn known(store: &Store, key: Key) -> Option<Named> {
    let Key::Name(name) = key else { return None };
    if name.is_symbol() {
        return None;
    }
    let name = store.text(name).to_string();
    if is_descriptor(&name) {
        return Some(Named::Descriptor);
    }
    Property::of_attribute(&name).map(|property| Named::Property(Of::Property(property)))
}

/// [[GetOwnProperty]] of a style.
pub fn own(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    key: Key,
) -> Option<property::Property> {
    if let Key::Index(index) = key {
        return item(interpreter, mem, r, index).map(|value| property::Property {
            value,
            attributes: ENUMERABLE | CONFIGURABLE,
            place: Place::Computed,
        });
    }
    let value = match known(interpreter.store, key)? {
        Named::Descriptor => Value::name(Name::EMPTY.0),
        Named::Property(of) if computed::subject(interpreter.store, mem, r).is_some() => {
            let subject = computed::subject(interpreter.store, mem, r).expect("asked just now");
            computed::text(interpreter, mem, subject, of)
        }
        Named::Property(of) => {
            let block = block(interpreter, mem, r);
            text::of_units(mem, &block.text(interpreter.store, of))
        }
    };
    Some(property::Property {
        value,
        attributes: PLAIN,
        place: Place::Computed,
    })
}

pub fn count(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>) -> u32 {
    if let Some(subject) = computed::subject(interpreter.store, mem, r) {
        return computed::count(interpreter, mem, subject);
    }
    block(interpreter, mem, r).declarations.len() as u32
}

/// The names of the attributes, which each style of a realm has: the map stands with the prototype.
pub fn names_of_realm(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Value {
    let above = renderer_dom::node::prototype_home(Home::CSSStyleDeclaration);
    let above = renderer_js::realm::Realm::home(mem, interpreter.realm, above);
    let key = platform::own_name(interpreter.store, "attributes");
    if let Some(kept) = interpreter.own_name(mem, above, key) {
        return kept.value;
    }
    let (store, map) = (interpreter.store, Map::new(mem));
    for name in attribute_names() {
        let name = Value::name(store.name(&name).0);
        Map::add(store, mem, map, name, Value::HOLE, Value::HOLE);
    }
    let map = Value::handle::<{ renderer_js::object::tag::STATE }, _>(map);
    platform::keep(interpreter, mem, above, key, map);
    map
}

pub fn names(mem: &Mem, r: Ref<Object>) -> Names {
    let state = *mem.get(Row::at(platform::state(mem, r))).cells;
    let names = state.get(mem, 1).expect("a style has its names");
    let names = names.as_handle::<{ renderer_js::object::tag::STATE }, _>();
    Names::Of(names.expect("a map of them"))
}

/// Web IDL §3.9.7: a script takes none of them away.
pub fn deletes(store: &Store, key: Key) -> bool {
    known(store, key).is_some()
}

/// The function that reads a property of a computed style which waits: see `computed::waits`.
pub fn reads(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    key: Key,
) -> Option<Value> {
    let subject = computed::subject(interpreter.store, mem, r)?;
    let (Some(Named::Property(of)), Key::Name(name)) = (known(interpreter.store, key), key) else {
        return None;
    };
    if !computed::waits(interpreter, mem, subject, of) {
        return None;
    }
    let reads = web(interpreter.store).reads_named;
    Some(named::function(interpreter, mem, r, name, reads))
}

/// The machine of `reads`.
pub fn reads_name(s: &mut Step<'_, '_>) -> Next {
    let (store, r) = (s.interpreter.store, s.object(A));
    let name = Name(s.at(B).as_name().expect("a name"));
    let subject = computed::subject(store, s.mem, r).expect("a computed style");
    let Some(Named::Property(of)) = known(store, Key::Name(name)) else {
        unreachable!("it was read by the name of a property");
    };
    Next::Return(need!(computed::text_ready(s, subject, of)))
}

pub fn writes(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    key: Key,
) -> Option<Value> {
    known(interpreter.store, key)?;
    let Key::Name(name) = key else { return None };
    let number = web(interpreter.store).writes_named;
    Some(named::function(interpreter, mem, r, name, number))
}

/// The machine of `write_named` for a style: its object, the attribute's name and the value given.
pub fn writes_name(s: &mut Step<'_, '_>) -> Next {
    let name = Name(s.at(B).as_name().expect("a name"));
    let store = s.interpreter.store;
    if s.at(C) == Value::NULL {
        s.set(C, Value::name(Name::EMPTY.0));
    }
    if s.stage() == 0 {
        if s.at(C).as_symbol().is_some() {
            let name = store.text(name);
            let why = "Cannot convert a Symbol value to a string";
            return s.type_error(&format!(
                "Failed to set a named property '{name}' on 'CSSStyleDeclaration': {why}"
            ));
        }
        return convert::text_in(s, C, 1);
    }
    let (r, value) = (s.object(A), s.at(C));
    let of = match known(store, Key::Name(name)) {
        Some(Named::Property(of)) => of,
        _ => return Next::Return(Value::UNDEFINED),
    };
    if computed::subject(store, s.mem, r).is_some() {
        let why = computed::refusal(store, Some(of));
        let name = store.text(name);
        let why =
            format!("Failed to set a named property '{name}' on 'CSSStyleDeclaration': {why}");
        let error = exception::object(s.interpreter, s.mem, READ_ONLY, &why);
        return Next::Throw(Value::object(error));
    }
    match set(s.interpreter, s.mem, r, of, value, false) {
        Ok(()) => Next::Return(Value::UNDEFINED),
        Err(stop) => crate::member::next(stop),
    }
}
