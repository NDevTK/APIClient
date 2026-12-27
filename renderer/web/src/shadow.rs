//! DOM §4.8 Interface ShadowRoot, attachShadow() of §4.9 Interface Element, §4.2.9 Mixin Slottable and HTML §4.12.4 The slot element, over
//! `renderer_dom::shadow`.
//!
//! Residual: `activeElement`, `delegatesFocus` and the other members of a root that ask what has the focus: a root says that it
//! delegates it and no more. The diff that builds HTML §6.6 Focus reads it.

use crate::custom_elements;
use crate::exception;
use crate::given::Given;
use crate::member::{Built, does, web};
use crate::tree;
use crate::window;
use renderer_dom::custom;
use renderer_dom::interface::is_custom_name;
use renderer_dom::node::{self, Node};
use renderer_dom::shadow::{self, flag};
use renderer_dom::{Kind, Tree};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::store::Store;

/// DOM §4.9 "valid shadow host name", beside those of custom elements.
const HOSTS: [&str; 18] = [
    "article",
    "aside",
    "blockquote",
    "body",
    "div",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "main",
    "nav",
    "p",
    "section",
    "span",
];

pub const ELEMENT: &[Built] = &[
    does("attachShadow", attach),
    does("shadowRoot", |call| {
        let root = node::shadow(call.mem, call.this_node());
        let is_open = |root: &Ref<Node>| !shadow::has(call.mem, *root, flag::CLOSED);
        Ok(root
            .some()
            .filter(is_open)
            .map_or(Value::NULL, Value::object))
    }),
];

/// DOM §4.2.9 Mixin Slottable: a slot of a closed root is not told.
pub const SLOTTABLE: &[Built] = &[does("assignedSlot", |call| {
    let (this, store) = (call.this_node(), call.interpreter.store);
    let slot = shadow::assigned_slot(store, call.mem, this);
    let is_told = |slot: &Ref<Node>| {
        let root = shadow::root_of(call.mem, *slot);
        !shadow::has(call.mem, root, flag::CLOSED)
    };
    Ok(slot.filter(is_told).map_or(Value::NULL, Value::object))
})];

pub const ROOT: &[Built] = &[
    does("mode", |call| {
        let is_closed = shadow::has(call.mem, call.this_node(), flag::CLOSED);
        Ok(word(call, if is_closed { "closed" } else { "open" }))
    }),
    does("slotAssignment", |call| {
        let is_manual = shadow::has(call.mem, call.this_node(), flag::MANUAL);
        Ok(word(call, if is_manual { "manual" } else { "named" }))
    }),
    does("delegatesFocus", |call| is(call, flag::DELEGATES_FOCUS)),
    does("clonable", |call| is(call, flag::CLONABLE)),
    does("serializable", |call| is(call, flag::SERIALIZABLE)),
    does("host", |call| {
        Ok(Value::object(call.mem.get(call.this_node()).host()))
    }),
];

pub const SLOT: &[Built] = &[
    does("assignedNodes", |call| Ok(shown(call, false))),
    does("assignedElements", |call| Ok(shown(call, true))),
    does("assign", |call| {
        let (this, store) = (call.this_node(), call.interpreter.store);
        // Who has no root yet may give a slot its nodes before it goes into one.
        custom_elements::join(call.interpreter, call.mem, this);
        let given: Vec<Ref<Node>> = (0..call.arguments.len())
            .map(|i| call.given_node(i))
            .collect();
        shadow::assign(store, call.mem, this, &given);
        Ok(Value::UNDEFINED)
    }),
];

fn word(call: &Call<'_, '_>, word: &str) -> Value {
    Value::name(call.interpreter.store.name(word).0)
}

fn is(call: &mut Call<'_, '_>, flag: u16) -> Result<Value, Stop> {
    let is_set = shadow::has(call.mem, call.this_node(), flag);
    Ok(Value::boolean(is_set))
}

/// Why the element cannot be a shadow host whatever it is given, or none.
fn refused(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<&'static str> {
    let name = mem.get(r).name();
    let local = name.local_name(store);
    let is_custom = is_custom_name(store, local);
    let text = store.text(local).to_string();
    if !name.is_in_html(store) || !is_custom && !HOSTS.contains(&text.as_str()) {
        return Some("This element does not support attachShadow");
    }
    let is = custom::is(mem, r);
    if is_custom || is != Value::HOLE {
        let found = custom::definition(store, mem, mem.get(r).owner(), name, is);
        let refuses = |of| mem.get::<custom::Definition>(of).flags & custom::flag::NO_SHADOW != 0;
        if found.is_some_and(refuses) {
            return Some("attachShadow() is disabled by disabledFeatures static field.");
        }
    }
    None
}

/// attachShadow ( init ). The members of the dictionary lie in the order of their names.
fn attach(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (this, store) = (call.this_node(), call.interpreter.store);
    let has = |call: &Call<'_, '_>, i, word: &str| {
        call.given_field(0, i) == Value::name(store.name(word).0)
    };
    let set = |call: &Call<'_, '_>, i| call.given_field(0, i) == Value::TRUE;
    let asked = [
        (set(call, 0), flag::CLONABLE),
        (set(call, 2), flag::DELEGATES_FOCUS),
        (has(call, 3, "closed"), flag::CLOSED),
        (set(call, 4), flag::SERIALIZABLE),
        (has(call, 5, "manual"), flag::MANUAL),
    ];
    let asked = asked.into_iter().filter(|of| of.0);
    let mut flags = asked.fold(0, |all, of| all | of.1);
    if let Some(why) = refused(store, call.mem, this) {
        return Err(exception::throw(call, "NotSupportedError", why));
    }
    if let Some(root) = node::shadow(call.mem, this).some() {
        let is_its = shadow::has(call.mem, root, flag::DECLARATIVE)
            && shadow::has(call.mem, root, flag::CLOSED) == (flags & flag::CLOSED != 0);
        if !is_its {
            let why = "Shadow root cannot be created on a host which already hosts a shadow tree.";
            return Err(exception::throw(call, "NotSupportedError", why));
        }
        // The one that markup made is given to the script that would make one, empty.
        while let Some(first) = call.mem.get(root).first().some() {
            tree::remove(store, call.mem, first);
        }
        shadow::set(call.mem, root, flag::DECLARATIVE, false);
        return Ok(Value::object(root));
    }
    if matches!(
        custom::state(call.mem, this),
        custom::State::Precustomized | custom::State::Custom
    ) {
        flags |= flag::INTERNALS;
    }
    custom_elements::join(call.interpreter, call.mem, this);
    let root = node::shadow_root(call.mem, this, flags);
    Ok(Value::object(root))
}

/// assignedNodes ( options ) and assignedElements ( options ), an array.
fn shown(call: &mut Call<'_, '_>, elements: bool) -> Value {
    let (this, store) = (call.this_node(), call.interpreter.store);
    let mut all = Vec::new();
    if call.given_field(0, 0) == Value::TRUE {
        shadow::flattened(store, call.mem, this, &mut all);
    } else {
        all = shadow::assigned(store, call.mem, this);
    }
    if elements {
        all.retain(|r| call.mem.get(*r).is_a(Kind::Element));
    }
    let all = List::default().extend(call.mem, all.into_iter().map(Value::object));
    call.interpreter.array(call.mem, all)
}

/// The last steps of DOM §4.3.2 "notify mutation observers": an event at each slot that was signaled.
pub fn slots_change(s: &mut Step<'_, '_>) -> Next {
    const ALL: usize = OWN;
    const DONE: usize = OWN + 1;
    const GOT: usize = OWN + 2;
    if s.stage() == 0 {
        let agent = custom::agent(s.mem, window::document(s.interpreter, s.mem));
        let all = shadow::take_signaled(s.mem, agent.expect("the window has one"));
        let all = Row::value(Row::of(s.mem, all));
        s.set(ALL, all);
        s.set_number(DONE, 0.0);
        s.enter(1);
    }
    let done = s.number(DONE);
    let Some(slot) = s.mem.get(s.row(ALL)).cells.get(s.mem, done as u32) else {
        return Next::Return(Value::UNDEFINED);
    };
    s.set_number(DONE, done + 1.0);
    let bubbles = crate::event::flag::BUBBLES;
    let new = crate::event::create(
        s.interpreter,
        s.mem,
        Home::Event,
        "slotchange",
        bubbles,
        &[],
    );
    let given = [Value::object(new), slot, Value::int(0)];
    s.run(web(s.interpreter.store).dispatch, given, GOT, 1)
}

/// Gives a clone of a host the root that its own has, if that is clonable: the two roots.
pub fn cloned(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    from: Ref<Node>,
    to: Ref<Node>,
) -> Option<[Ref<Node>; 2]> {
    let root = node::shadow(mem, from).some()?;
    if !shadow::has(mem, root, flag::CLONABLE) || !node::shadow(mem, to).is_none() {
        return None;
    }
    let kept = [
        flag::CLOSED,
        flag::DELEGATES_FOCUS,
        flag::SERIALIZABLE,
        flag::CLONABLE,
        flag::MANUAL,
        flag::DECLARATIVE,
    ];
    let kept = kept
        .into_iter()
        .filter(|flag| shadow::has(mem, root, *flag));
    let flags = kept.fold(0, |all, flag| all | flag);
    custom_elements::join(interpreter, mem, to);
    Some([root, node::shadow_root(mem, to, flags)])
}

/// Whether HTML §13.3 "serializes" the root of a host for getHTML(): `asked` is what `serializableShadowRoots` was, and the `Row` of
/// the roots given.
pub fn is_serialized(mem: &Mem, root: Ref<Node>, asked: bool, given: Value) -> bool {
    if asked && shadow::has(mem, root, flag::SERIALIZABLE) {
        return true;
    }
    if given == Value::HOLE {
        return false;
    }
    let all = mem.get(Row::at(given)).cells;
    (0..all.len()).any(|i| all.get(mem, i) == Some(Value::object(root)))
}

/// The start tag of the template that stands for a root in markup.
pub fn start_tag(mem: &Mem, root: Ref<Node>) -> String {
    let mode = if shadow::has(mem, root, flag::CLOSED) {
        "closed"
    } else {
        "open"
    };
    let mut tag = format!("<template shadowrootmode=\"{mode}\"");
    // In the order in which Chrome 159 writes them.
    for (flag, name) in [
        (flag::DELEGATES_FOCUS, "shadowrootdelegatesfocus=\"\""),
        (flag::SERIALIZABLE, "shadowrootserializable=\"\""),
        (flag::MANUAL, "shadowrootslotassignment=\"manual\""),
        (flag::CLONABLE, "shadowrootclonable=\"\""),
    ] {
        if shadow::has(mem, root, flag) {
            tag.push(' ');
            tag.push_str(name);
        }
    }
    tag.push('>');
    tag
}
