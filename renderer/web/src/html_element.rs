//! HTML §3.2.2 Elements in the DOM, §3.2.6 Global attributes, §6.8 Editing and §3.2.3's `nonce`: the members of every element of HTML whose
//! value is not the attribute's text.

use crate::element::change;
use crate::exception;
use crate::given::{Given, GivenText};
use crate::member::{Built, attribute, does};
use crate::platform;
use crate::state::States;
use renderer_content::store::Name;
use renderer_dom::node::Node;
use renderer_dom::{QName, attributes};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::object::Row;
use renderer_js::text;

fn states<'a>(call: &'a Call<'_, '_>) -> States<'a> {
    States {
        store: call.interpreter.store,
        mem: call.mem,
    }
}

/// The nearest of the element and those around it for which `of` says something.
fn nearest<T>(states: States<'_>, r: Ref<Node>, of: impl Fn(Ref<Node>) -> Option<T>) -> Option<T> {
    let mut path = [r].into_iter().chain(states.ancestors(r));
    path.find_map(of)
}

/// Whether the attribute has one of these words, and none for another value or no attribute.
fn says(states: States<'_>, r: Ref<Node>, name: &str, on: &[&str], off: &[&str]) -> Option<bool> {
    if !states.has(r, name) {
        return None;
    }
    let word = states.keyword(r, name);
    match (on.contains(&&word[..]), off.contains(&&word[..])) {
        (true, _) => Some(true),
        (_, true) => Some(false),
        _ => None,
    }
}

fn name(call: &Call<'_, '_>, text: &str) -> Value {
    Value::name(call.interpreter.store.name(text).0)
}

fn write(call: &mut Call<'_, '_>, attribute: &str, value: Option<Value>) -> Result<Value, Stop> {
    let (this, of) = (call.this_node(), QName::plain(call.store().name(attribute)));
    change(call, this, of, value);
    Ok(Value::UNDEFINED)
}

/// A setter of a boolean whose attribute has a word for each.
fn write_word(call: &mut Call<'_, '_>, attribute: &str, words: [&str; 2]) -> Result<Value, Stop> {
    let word = words[usize::from(call.given(0) == Value::TRUE)];
    let word = name(call, word);
    write(call, attribute, Some(word))
}

/// §6.1 `hidden`: a boolean, or the text "until-found".
fn write_hidden(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let given = call.given(0);
    let is_set = if let Some(is_set) = given.as_boolean() {
        is_set
    } else if let Some(number) = given.as_number() {
        number != 0.0 && !number.is_nan()
    } else if given == Value::NULL {
        false
    } else {
        let given = text::whole(call.interpreter.store, call.mem, given).to_string();
        if given.eq_ignore_ascii_case("until-found") {
            let word = name(call, "until-found");
            return write(call, "hidden", Some(word));
        }
        !given.is_empty()
    };
    write(call, "hidden", is_set.then_some(Value::name(Name::EMPTY.0)))
}

/// §3.2.6.6 "own autocapitalization hint" with that of the form that a control is of.
fn capitalization(states: States<'_>, r: Ref<Node>) -> &'static str {
    let own = |r: Ref<Node>| {
        let word = states.keyword(r, "autocapitalize");
        states.has(r, "autocapitalize").then(|| match &word[..] {
            "" => "",
            "off" | "none" => "none",
            "words" => "words",
            "characters" => "characters",
            _ => "sentences",
        })
    };
    let own_word = own(r).unwrap_or("");
    if !own_word.is_empty() || !inherits(states, r) {
        return own_word;
    }
    states.form(r).and_then(own).unwrap_or("")
}

/// §4.10.2 "autocapitalize-and-autocorrect inheriting elements".
fn inherits(states: States<'_>, r: Ref<Node>) -> bool {
    const NAMES: [&str; 6] = [
        "button", "fieldset", "input", "output", "select", "textarea",
    ];
    states.is_one(r, &NAMES)
}

/// §3.2.6.7 "used autocorrection state".
fn is_corrected(states: States<'_>, r: Ref<Node>) -> bool {
    if states.is_input(r, &["url", "email", "password"]) {
        return false;
    }
    let own = |r| {
        states
            .has(r, "autocorrect")
            .then(|| states.keyword(r, "autocorrect") != "off")
    };
    let of_form = || states.form(r).filter(|_| inherits(states, r)).and_then(own);
    own(r).or_else(of_form).unwrap_or(true)
}

/// §6.8.5 Spelling and grammar checking. Chrome 159 checks a text field alone of the inputs where nothing says so.
fn is_checked(states: States<'_>, r: Ref<Node>) -> bool {
    let own = |r| says(states, r, "spellcheck", &["", "true"], &["false"]);
    let found = own(r).or_else(|| {
        let is_other = states.is_one(r, &["input"]) && !states.is_input(r, &["text"]);
        is_other.then_some(false)
    });
    found.or_else(|| nearest(states, r, own)).unwrap_or(true)
}

/// §6.8.6 Writing suggestions.
fn suggests(states: States<'_>, r: Ref<Node>) -> bool {
    nearest(states, r, |r| {
        let word = states.keyword(r, "writingsuggestions");
        states
            .has(r, "writingsuggestions")
            .then_some(word != "false")
    })
    .unwrap_or(true)
}

pub const HTML: &[Built] = &[
    attribute(
        "hidden",
        |call| {
            let (states, this) = (states(call), call.this_node());
            if states.keyword(this, "hidden") == "until-found" {
                return Ok(name(call, "until-found"));
            }
            Ok(Value::boolean(states.has(this, "hidden")))
        },
        write_hidden,
    ),
    attribute(
        "translate",
        |call| {
            let states = states(call);
            let own = |r| says(states, r, "translate", &["", "yes"], &["no"]);
            let found = nearest(states, call.this_node(), own);
            Ok(Value::boolean(found.unwrap_or(true)))
        },
        |call| write_word(call, "translate", ["no", "yes"]),
    ),
    attribute(
        "draggable",
        |call| {
            let (states, this) = (states(call), call.this_node());
            let is_free = states.is_one(this, &["img"])
                || states.is_one(this, &["a"]) && states.has(this, "href");
            let own = says(states, this, "draggable", &["true"], &["false"]);
            Ok(Value::boolean(own.unwrap_or(is_free)))
        },
        |call| write_word(call, "draggable", ["false", "true"]),
    ),
    attribute(
        "spellcheck",
        |call| Ok(Value::boolean(is_checked(states(call), call.this_node()))),
        |call| write_word(call, "spellcheck", ["false", "true"]),
    ),
    does("writingSuggestions", |call| {
        let is_on = suggests(states(call), call.this_node());
        Ok(name(call, if is_on { "true" } else { "false" }))
    }),
    does("autocapitalize", |call| {
        let word = capitalization(states(call), call.this_node());
        Ok(name(call, word))
    }),
    attribute(
        "autocorrect",
        |call| Ok(Value::boolean(is_corrected(states(call), call.this_node()))),
        |call| write_word(call, "autocorrect", ["off", "on"]),
    ),
    attribute(
        "contentEditable",
        |call| {
            let (states, this) = (states(call), call.this_node());
            let word = match (
                states.says_edited(this),
                &states.keyword(this, "contenteditable")[..],
            ) {
                (Some(true), "plaintext-only") => "plaintext-only",
                (Some(true), _) => "true",
                (Some(false), _) => "false",
                (None, _) => "inherit",
            };
            Ok(name(call, word))
        },
        |call| {
            let given = call.text_of(0).expect("a DOMString").to_string();
            match &given.to_ascii_lowercase()[..] {
                "inherit" => write(call, "contenteditable", None),
                word @ ("true" | "false" | "plaintext-only") => {
                    let word = name(call, word);
                    write(call, "contenteditable", Some(word))
                }
                _ => {
                    let why = format!(
                        "The value provided ('{given}') is not one of 'true', 'false', 'plaintext-only', or 'inherit'."
                    );
                    Err(exception::throw(call, "SyntaxError", &why))
                }
            }
        },
    ),
    does("isContentEditable", |call| {
        let is_edited = states(call).is_edited(call.this_node());
        Ok(Value::boolean(is_edited))
    }),
];

/// §3.2.3's "[[CryptographicNonce]]": what a script gave the element for one, as long as its attribute stays what it was then.
pub const NONCE: &[Built] = &[attribute(
    "nonce",
    |call| {
        let nonce = nonce(call.interpreter, call.mem, call.this_node());
        Ok(nonce.unwrap_or(Value::name(Name::EMPTY.0)))
    },
    |call| {
        let (this, given) = (call.this_node(), call.given(0));
        set_nonce(call.interpreter, call.mem, this, given);
        Ok(Value::UNDEFINED)
    },
)];

/// The nonce of an element, or none for one that never had any.
pub fn nonce(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Option<Value> {
    let given = given_nonce(interpreter, mem, r);
    let store = interpreter.store;
    given.or_else(|| States { store, mem }.value(r, "nonce"))
}

/// The element came into a document with a policy in its headers: its attribute is emptied, and what it was stays its nonce.
pub fn hide_nonce(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let store = interpreter.store;
    let own = States { store, mem }.value(r, "nonce");
    if own.is_none_or(|own| text::len(store, mem, own) == 0) {
        return;
    }
    let nonce = nonce(interpreter, mem, r).expect("its attribute says one");
    let empty = Value::name(Name::EMPTY.0);
    attributes::set(store, mem, r, QName::plain(store.name("nonce")), empty);
    set_nonce(interpreter, mem, r, nonce);
}

fn given_nonce(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Option<Value> {
    let store = interpreter.store;
    let kept = interpreter.own_name(mem, r, platform::own_name(store, "nonce"))?;
    let cells = *mem.get(Row::at(kept.value)).cells;
    let (value, was) = (cells.get(mem, 0)?, cells.get(mem, 1)?);
    let own = States { store, mem }
        .value(r, "nonce")
        .unwrap_or(Value::HOLE);
    let is_same = own == was
        || own != Value::HOLE
            && was != Value::HOLE
            && renderer_js::operate::strictly_equal(store, mem, own, was);
    is_same.then_some(value)
}

fn set_nonce(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, value: Value) {
    let store = interpreter.store;
    let own = States { store, mem }
        .value(r, "nonce")
        .unwrap_or(Value::HOLE);
    let key = platform::own_name(store, "nonce");
    if let Some(kept) = interpreter.own_name(mem, r, key) {
        let cells = *mem.get(Row::at(kept.value)).cells;
        cells.set(mem, 0, value);
        cells.set(mem, 1, own);
        return;
    }
    let row = List::default().extend(mem, [value, own]);
    let row = Row::value(Row::of(mem, row));
    platform::keep(interpreter, mem, r, key, row);
}

/// The "cloning steps" of the nonce.
pub fn clone_nonce(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    of: Ref<Node>,
    copy: Ref<Node>,
) {
    if let Some(value) = given_nonce(interpreter, mem, of) {
        set_nonce(interpreter, mem, copy, value);
    }
}

/// §3.1.5 `dir` and §6.8.2 `designMode` of a document, and what of §16.3.3 stands for an attribute of its body.
pub const DOCUMENT: &[Built] = &[
    attribute("dir", read_direction, |call| {
        let root = crate::node::document_element(call.mem, call.this_node());
        if let Some(root) = root.some() {
            let (value, of) = (call.given(0), QName::plain(call.store().name("dir")));
            change(call, root, of, Some(value));
        }
        Ok(Value::UNDEFINED)
    }),
    BG_COLOR,
    FG_COLOR,
    LINK_COLOR,
    VLINK_COLOR,
    ALINK_COLOR,
];

fn read_direction(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let root = crate::node::document_element(call.mem, call.this_node()).some();
    let word = root.map_or(String::new(), |root| states(call).keyword(root, "dir"));
    let is_one = ["ltr", "rtl", "auto"].contains(&&word[..]);
    Ok(name(call, if is_one { &word } else { "" }))
}

macro_rules! colors {
    ($($constant:ident $name:literal $attribute:literal,)*) => {
        $(const $constant: Built = attribute(
            $name,
            |call| {
                let body = crate::document::body(call.mem, call.this_node()).some();
                let value = body.and_then(|body| states(call).value(body, $attribute));
                Ok(value.unwrap_or(Value::name(Name::EMPTY.0)))
            },
            |call| {
                if let Some(body) = crate::document::body(call.mem, call.this_node()).some() {
                    let (value, of) = (call.given(0), QName::plain(call.store().name($attribute)));
                    change(call, body, of, Some(value));
                }
                Ok(Value::UNDEFINED)
            },
        );)*
    };
}

colors! {
    BG_COLOR "bgColor" "bgcolor",
    FG_COLOR "fgColor" "text",
    LINK_COLOR "linkColor" "link",
    VLINK_COLOR "vlinkColor" "vlink",
    ALINK_COLOR "alinkColor" "alink",
}
