//! DOM §7.1 Interface DOMTokenList: the tokens of an attribute as a set.
//!
//! Residual: a set that is written holds the tokens' units alone, so what an unknown gave of an attribute is known text behind a
//! change of the set. The diff that finds a page where that hides a source writes the set from cuts of the old text.

use crate::collection;
use crate::element::change;
use crate::exception;
use crate::given::{Given, GivenText};
use crate::member::{Built, attribute, does};
use crate::platform;
use crate::reflect::is_space;
use renderer_dom::node::Node;
use renderer_dom::{QName, Tree, attributes};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::store::{Name, Store};
use renderer_js::text;

/// The list for the attribute of `this` element, always the same one.
pub fn of_attribute(call: &mut Call<'_, '_>, content: &str) -> Result<Value, Stop> {
    let element = call.this_node();
    let key = platform::own_name(call.store(), &format!("tokens of {content}"));
    if let Some(kept) = call.interpreter.own_name(call.mem, element, key) {
        return Ok(kept.value);
    }
    let name = Value::name(call.store().name(content).0);
    let state = List::default().extend(call.mem, [Value::object(element), name]);
    let state = Row::value(Row::of(call.mem, state));
    let r = platform::make(call.interpreter, call.mem, Home::DOMTokenList, state);
    let r = Value::object(r);
    platform::keep(call.interpreter, call.mem, element, key, r);
    Ok(r)
}

/// The element and the attribute's name.
fn state(mem: &Mem, r: Ref<Object>) -> (Ref<Node>, QName) {
    let cells = *mem.get(Row::at(platform::state(mem, r))).cells;
    let cell = |i| cells.get(mem, i).expect("an element and a name");
    let name = cell(1).as_name().expect("an attribute's name");
    (
        cell(0).as_object().expect("an element"),
        QName::plain(Name(name)),
    )
}

type Token = Vec<u16>;

/// "Ordered set parser" of the attribute's value.
fn tokens(store: &Store, mem: &Mem, r: Ref<Object>) -> Vec<Token> {
    let (element, name) = state(mem, r);
    let Some(value) = attributes::get(mem, element, name) else {
        return Vec::new();
    };
    let units = text::units(store, mem, value);
    let mut all: Vec<Token> = Vec::new();
    for token in collection::tokens(&units) {
        if !all.iter().any(|old| old == token) {
            all.push(token.to_vec());
        }
    }
    all
}

/// How many tokens there are, and one of them, for the list's indices.
pub fn count(store: &Store, mem: &Mem, r: Ref<Object>) -> u32 {
    tokens(store, mem, r).len() as u32
}

pub fn at(store: &Store, mem: &mut Mem, r: Ref<Object>, index: u32) -> Option<Value> {
    let tokens = tokens(store, mem, r);
    let token = tokens.get(index as usize)?;
    Some(text::of_units(mem, token))
}

fn this(call: &Call<'_, '_>) -> Ref<Object> {
    let this = call.this.as_object();
    this.expect("`this` is checked before an algorithm runs")
}

fn read(call: &Call<'_, '_>) -> Vec<Token> {
    tokens(call.interpreter.store, call.mem, this(call))
}

/// The "update steps".
fn update(call: &mut Call<'_, '_>, tokens: &[Token]) {
    let (element, name) = state(call.mem, this(call));
    if tokens.is_empty() && attributes::get(call.mem, element, name).is_none() {
        return;
    }
    write(call, tokens);
}

fn write(call: &mut Call<'_, '_>, tokens: &[Token]) {
    let (element, name) = state(call.mem, this(call));
    let value = text::of_units(call.mem, &tokens.join(&0x20));
    change(call, element, name, Some(value));
}

/// The arguments from `from` on that are tokens.
fn given(call: &mut Call<'_, '_>, from: usize, to: usize) -> Result<Vec<Token>, Stop> {
    let mut all = Vec::new();
    for i in from..to {
        all.push(text::units(call.store(), call.mem, call.given(i)));
    }
    if all.iter().any(Vec::is_empty) {
        let why = "The token provided must not be empty.";
        return Err(exception::throw(call, "SyntaxError", why));
    }
    let odd = all
        .iter()
        .find(|token| token.iter().any(|unit| is_space(*unit)));
    if let Some(odd) = odd {
        let odd = String::from_utf16_lossy(odd);
        let why = format!(
            "The token provided ('{odd}') contains HTML space characters, which are not valid in tokens."
        );
        return Err(exception::throw(call, "InvalidCharacterError", &why));
    }
    Ok(all)
}

pub const MEMBERS: &[Built] = &[
    does("length", |call| Ok(Value::int(read(call).len() as i32))),
    does("item", |call| {
        let (store, this, index) = (call.interpreter.store, this(call), call.number(0) as u32);
        Ok(at(store, call.mem, this, index).unwrap_or(Value::NULL))
    }),
    does("contains", |call| {
        let token = text::units(call.store(), call.mem, call.given(0));
        Ok(Value::boolean(read(call).contains(&token)))
    }),
    does("add", |call| {
        let (given, mut all) = (given(call, 0, call.arguments.len())?, read(call));
        for token in given {
            if !all.contains(&token) {
                all.push(token);
            }
        }
        // In Chrome 159 the attribute is there behind it even if there was neither a token nor an attribute.
        write(call, &all);
        Ok(Value::UNDEFINED)
    }),
    does("remove", |call| {
        let (given, mut all) = (given(call, 0, call.arguments.len())?, read(call));
        all.retain(|token| !given.contains(token));
        update(call, &all);
        Ok(Value::UNDEFINED)
    }),
    does("toggle", |call| {
        let (given, mut all) = (given(call, 0, 1)?, read(call));
        let (token, force) = (&given[0], call.given(1));
        if all.contains(token) {
            if force == Value::TRUE {
                return Ok(Value::TRUE);
            }
            all.retain(|old| old != token);
            update(call, &all);
            return Ok(Value::FALSE);
        }
        if force == Value::FALSE {
            return Ok(Value::FALSE);
        }
        all.push(token.clone());
        update(call, &all);
        Ok(Value::TRUE)
    }),
    does("replace", |call| {
        let (given, all) = (given(call, 0, 2)?, read(call));
        let Some(place) = all.iter().position(|token| *token == given[0]) else {
            return Ok(Value::FALSE);
        };
        // Infra §5.1.3 "replace" within an ordered set: the first of the two is the new one, and the other goes.
        let mut new: Vec<Token> = Vec::new();
        for (i, token) in all.into_iter().enumerate() {
            let token = if i == place { given[1].clone() } else { token };
            if !new.contains(&token) {
                new.push(token);
            }
        }
        update(call, &new);
        Ok(Value::TRUE)
    }),
    does("supports", |call| {
        let (element, name) = state(call.mem, this(call));
        let Some(known) = supported(call, element, name) else {
            return Err(call.type_error(
                "Failed to execute 'supports' on 'DOMTokenList': DOMTokenList has no supported tokens.",
            ));
        };
        let token = call.text_of(0).map(|token| token.to_string());
        let token = token.unwrap_or_default().to_ascii_lowercase();
        Ok(Value::boolean(known.contains(&token.as_str())))
    }),
    attribute(
        "value",
        |call| {
            let (element, name) = state(call.mem, this(call));
            let value = attributes::get(call.mem, element, name);
            Ok(value.unwrap_or(Value::name(Name::EMPTY.0)))
        },
        |call| {
            let (element, name) = state(call.mem, this(call));
            let value = call.given(0);
            change(call, element, name, Some(value));
            Ok(Value::UNDEFINED)
        },
    ),
];

/// "Supported tokens" of the attributes that have some, as Chrome 159 says of each when asked for all that HTML names.
fn supported(call: &Call<'_, '_>, r: Ref<Node>, name: QName) -> Option<&'static [&'static str]> {
    let element = call
        .store()
        .text(call.mem.get(r).name().local())
        .to_string();
    let content = call.store().text(name.local()).to_string();
    let of = |known: &&(&str, &str, &[&str])| {
        known.0.split(' ').any(|of| of == element) && known.1 == content
    };
    SUPPORTED.iter().find(of).map(|known| known.2)
}

const SUPPORTED: &[(&str, &str, &[&str])] = &[
    ("a area form", "rel", &["noopener", "noreferrer", "opener"]),
    (
        "link",
        "rel",
        &[
            "alternate",
            "apple-touch-icon",
            "apple-touch-icon-precomposed",
            "canonical",
            "compression-dictionary",
            "dns-prefetch",
            "icon",
            "manifest",
            "modulepreload",
            "next",
            "preconnect",
            "prefetch",
            "preload",
            "prerender",
            "stylesheet",
        ],
    ),
    (
        "iframe",
        "sandbox",
        &[
            "allow-downloads",
            "allow-forms",
            "allow-modals",
            "allow-orientation-lock",
            "allow-pointer-lock",
            "allow-popups",
            "allow-popups-to-escape-sandbox",
            "allow-presentation",
            "allow-same-origin",
            "allow-scripts",
            "allow-storage-access-by-user-activation",
            "allow-top-navigation",
            "allow-top-navigation-by-user-activation",
        ],
    ),
    ("link script style", "blocking", &["render"]),
];
