//! Referrer Policy §3 and the ways that §4 has a page state one: for its document (HTML §4.2.5.1 `referrer`), by an element's attribute, and
//! for one request. What a header states is the zone's to read, and so is which referrer comes of a policy.

use crate::request::{Aim, Request, Use};
use crate::script;
use crate::window::{self, Window};
use renderer_dom::node::Node;
use renderer_dom::{QName, attributes};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::store::{Name, Store};
use renderer_js::text;

/// "Referrer policy", but for the empty one.
const POLICIES: [&str; 8] = [
    "no-referrer",
    "no-referrer-when-downgrade",
    "same-origin",
    "origin",
    "strict-origin",
    "origin-when-cross-origin",
    "strict-origin-when-cross-origin",
    "unsafe-url",
];

/// The words of HTML §4.2.5.1 that stand for others there.
const OLD: [(&str, &str); 4] = [
    ("never", "no-referrer"),
    ("default", "strict-origin-when-cross-origin"),
    ("always", "unsafe-url"),
    ("origin-when-crossorigin", "origin-when-cross-origin"),
];

/// The policy of this name from 1 on, or 0 for none.
fn place(given: &str) -> u32 {
    let is_one = |policy: &&str| policy.eq_ignore_ascii_case(given);
    let place = POLICIES.iter().position(is_one);
    place.map_or(0, |place| place as u32 + 1)
}

fn name(place: u32) -> &'static str {
    let place = place.checked_sub(1);
    place.map_or("", |place| POLICIES[place as usize])
}

/// A meta element in the page's document may state that of the document. One that states none leaves it as it is.
pub fn meta(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let place = stated(interpreter, mem, r);
    if place != 0 {
        let window = window::window(interpreter, mem);
        mem.edit(window).policy = place;
    }
}

/// The policy of a request that is asked for ahead of an element, as `Request::policy` has it: the element's own, or what a meta element
/// before it stated.
pub fn ahead(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>, meta: u16) -> Value {
    let own = script::policy_attribute(interpreter, mem, r);
    let own = place(&text::whole(interpreter.store, mem, own).to_string());
    match if own == 0 { u32::from(meta) } else { own } {
        0 => Value::HOLE,
        place => Value::name(interpreter.store.name(name(place)).0),
    }
}

/// The place of the policy that a meta element states, or 0 for none.
pub fn stated(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> u32 {
    let store = interpreter.store;
    let get = |name| {
        let v = attributes::get(mem, r, QName::plain(store.name(name)))?;
        Some(text::whole(store, mem, v).to_string())
    };
    if !get("name").is_some_and(|word| word.eq_ignore_ascii_case("referrer")) {
        return 0;
    }
    let given = get("content").unwrap_or_default();
    // Chrome 159 takes no space around it, where the standard strips that.
    let old = OLD.iter().find(|(old, _)| old.eq_ignore_ascii_case(&given));
    place(old.map_or(&given, |(_, now)| now))
}

/// What a script of the document, or of the one that it is made by, stated for it, or nothing.
fn of_window(mem: &Mem, window: Ref<Window>) -> &'static str {
    let mut all = std::iter::successors(Some(window), |window| window::creator_of(mem, *window));
    let stated = all.find_map(|window| Some(mem.get(window).policy).filter(|place| *place != 0));
    name(stated.unwrap_or(0))
}

/// "Determine request's referrer policy" as far as the page states one: for the request itself, by its element, or for the document.
pub fn of(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Request>) -> &'static str {
    let of = mem.get(r);
    let given = match of.policy {
        // Who navigates the frame states it, which may be a link.
        Value::HOLE if of.purpose() == Use::Frame => {
            return name(place(&Aim::of(interpreter.store, mem, r).policy));
        }
        Value::HOLE => script::policy_attribute(interpreter, mem, of.element),
        given => given,
    };
    let own = place(&text::whole(interpreter.store, mem, given).to_string());
    // What a style sheet names has the sheet's, and no document's.
    let is_sheets = matches!(of.purpose(), Use::Font | Use::Image | Use::Backdrop);
    match own {
        0 if is_sheets && !of.by.is_none() => "",
        0 => of_window(mem, window::of_realm(mem, of.realm)),
        own => name(own),
    }
}

/// The same of a navigation, whose element or caller states what the aim has.
pub fn of_aim(mem: &Mem, r: Ref<Request>, aim: Aim) -> Aim {
    let policy = match place(&aim.policy) {
        0 => of_window(mem, window::of_realm(mem, mem.get(r).realm)),
        place => name(place),
    };
    let policy = policy.to_owned();
    Aim { policy, ..aim }
}

/// The policy of a RequestInit, as `Request::policy` has it: the empty one leaves it to the document.
pub fn given(store: &Store, mem: &Mem, given: Value) -> Value {
    let word = name(place(&text::whole(store, mem, given).to_string()));
    match word {
        "" => Value::HOLE,
        word => Value::name(store.name(word).0),
    }
}

/// What `Request.referrerPolicy` shows of that.
pub fn shown(mem: &Mem, r: Ref<Request>) -> Value {
    match mem.get(r).policy {
        Value::HOLE => Value::name(Name::EMPTY.0),
        given => given,
    }
}
