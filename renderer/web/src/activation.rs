//! What a click does: HTML §6.5 Activation behavior of elements, and the activation behavior of a link: HTML §4.6.2 and §4.6.5.

use crate::address::{self, Resolved};
use crate::event;
use crate::history;
use crate::member::{Built, steps, web};
use crate::mouse;
use crate::request::Aim;
use crate::state;
use crate::window;
use renderer_dom::node::{Node, flag};
use renderer_dom::{Kind, QName, Space, Tree, attributes};
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::machine::{A, B, Next, OWN, Step};
use renderer_js::object::ObjectValue;
use renderer_js::store::Store;
use renderer_js::text;

pub const ELEMENT: &[Built] = &[steps("click", 1, click)];

/// HTML §6.5 "element.click()".
fn click(s: &mut Step<'_, '_>) -> Next {
    let this = s.object(B);
    if s.stage() != 0 {
        s.mem.edit(this).set_flag(flag::CLICKED, false);
        return Next::Return(Value::UNDEFINED);
    }
    let is_off = state::is_disabled_control(s.interpreter.store, s.mem, this);
    if is_off || s.mem.get(this).has(flag::CLICKED) {
        return Next::Return(Value::UNDEFINED);
    }
    s.mem.edit(this).set_flag(flag::CLICKED, true);
    let event = mouse::click(s.interpreter, s.mem);
    let dispatch = web(s.interpreter.store).dispatch;
    let given = [Value::object(event), Value::object(this), Value::int(0)];
    s.run(dispatch, given, OWN, 1)
}

/// Where a link leads: the `href` of an HTML or SVG `a`, or of an `area`.
fn link(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<Value> {
    let of = mem.get(r);
    if !of.is_node() || !of.is_a(Kind::Element) {
        return None;
    }
    let (name, href) = (of.name(), store.name("href"));
    let is = |space, local: &str| name.space() == space && name.local() == store.name(local);
    let own = || attributes::get(mem, r, QName::plain(href));
    if is(Space::Svg, "a") {
        return own().or_else(|| attributes::get(mem, r, QName::new(Space::XLink, href)));
    }
    own().filter(|_| is(Space::Html, "a") || is(Space::Html, "area"))
}

/// Whether the target of an event has an activation behavior. The standard gives one to a link without `href` too, which then does
/// nothing; Chrome 159 looks for the next one above.
///
/// Residual: a button, an input, a label and a summary. They come with what their acts change: the values of controls, the
/// submission of forms and the toggling of details; until then a click on one only tells its listeners.
pub fn is_active(store: &Store, mem: &Mem, r: Ref<Node>) -> bool {
    link(store, mem, r).is_some()
}

/// Whether the event asks for the activation behavior of its target: DOM §2.9 "dispatch", its "isActivationEvent".
pub fn is_click(store: &Store, mem: &Mem, r: Ref<renderer_js::object::Object>) -> bool {
    mem.get(event::of(mem, r)).kind == Value::name(store.name("click").0)
        && crate::platform::implements(store, mem, r, Home::MouseEvent)
}

/// The activation behavior of the element in `A`, given the event in `B`.
///
/// Residual: `ping`, whose addresses are told of the click, and an address that is none, for which Chrome 159 leaves the page.
pub fn activate(s: &mut Step<'_, '_>) -> Next {
    let store: &Store = s.interpreter.store;
    let (this, event) = (s.object(A), s.object(B));
    let member = |name| event::member(s.mem, event, Home::MouseEvent, name);
    let is_main = member("button") == Value::int(0);
    let is_elsewhere = ["ctrlKey", "metaKey", "shiftKey"]
        .map(member)
        .contains(&Value::TRUE);
    let Some(href) = link(store, s.mem, this).filter(|_| is_main) else {
        return Next::Return(Value::UNDEFINED);
    };
    // §4.6.5 "cannot navigate".
    let (document, name) = (
        window::document(s.interpreter, s.mem),
        s.mem.get(this).name(),
    );
    let is_free = name == QName::html(store.name("a")) || crate::tree::is_connected(s.mem, this);
    if s.mem.get(this).owner() != document || !is_free {
        return Next::Return(Value::UNDEFINED);
    }

    if s.stage() == 0 && text::has_parts(store, s.mem, href) {
        return history::tell_host(s, "href", href, OWN, 1);
    }
    let Resolved::Is(to) = address::resolve(s.interpreter, s.mem, document, href) else {
        return Next::Return(Value::UNDEFINED);
    };
    let mut aim = aim_of(s, this);
    if is_elsewhere {
        (aim.window, aim.is_alone) = ("_blank".to_owned(), true);
    }
    history::follow(s, to, aim)
}

/// What a link, an area or a form says of its navigation: §4.2.3 "get an element's target", §7.3.1.7 "choose a navigable",
/// §4.6.5 "get an element's noopener", §4.6.7.13 and §4.6.7.14, the link types `noopener` and `noreferrer`.
///
/// Residual: `_parent` and `_top` are the window itself, since a document is the only one of its window until iframes have theirs.
pub fn aim_of(s: &Step<'_, '_>, r: Ref<Node>) -> Aim {
    let store: &Store = s.interpreter.store;
    let get = |r, name| {
        let v = attributes::get(s.mem, r, QName::plain(store.name(name)))?;
        Some(text::whole(store, s.mem, v).to_string())
    };
    let base = || address::target_of(store, s.mem, s.mem.get(r).owner());
    let base = || base().map(|v| text::whole(store, s.mem, v).to_string());
    let mut window = get(r, "target").or_else(base).unwrap_or_default();
    // A name that a line break and `<` stand in is one that ran out of its quotes.
    let is_dangling = window.contains(['\n', '\t']) && window.contains('<');
    let lowered = window.to_ascii_lowercase();
    if is_dangling || lowered == "_blank" {
        "_blank".clone_into(&mut window);
    } else if ["_self", "_parent", "_top"].contains(&&lowered[..])
        || window == window::target_name(s.interpreter, s.mem)
    {
        window.clear();
    }
    let rel = get(r, "rel").unwrap_or_default().to_ascii_lowercase();
    let has = |word: &str| rel.split_ascii_whitespace().any(|of| of == word);
    let policy = match has("noreferrer") {
        true => "no-referrer".to_owned(),
        false => get(r, "referrerpolicy").unwrap_or_default(),
    };
    Aim {
        replaces: false,
        is_alone: has("noopener") || has("noreferrer") || window == "_blank" && !has("opener"),
        window,
        policy,
        download: get(r, "download"),
    }
}
