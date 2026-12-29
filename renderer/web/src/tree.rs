//! DOM §4.2.3 Mutation algorithms, as machines: how far one is lies in its frame, and a piece of a walk is one step.

use crate::animation;
use crate::control;
use crate::details;
use crate::dialog;
use crate::exception;
use crate::focus;
use crate::frames;
use crate::image;
use crate::imports;
use crate::links;
use crate::member::web;
use crate::node::name_of;
use crate::player;
use crate::refresh;
use crate::script::{self, Prepared, Prepares};
use crate::security_policy;
use crate::sheets;
use crate::smil;
use crate::stylesheet;
use crate::svg_files;
use crate::window;
use renderer_dom::custom::{self, Agent, Walk};
use renderer_dom::focus as kept;
pub use renderer_dom::node::is_connected;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, Tree, observe, pointed, raised, shadow};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::machine::{A, B, C, D, Next, OWN, Step, operands};
use renderer_js::need;
use renderer_js::object::{Class, ObjectValue, Row};
use renderer_js::store::Store;

/// Nodes a step looks at.
pub const PIECE: usize = 256;

/// What the machine `insert` does, its fifth operand.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Mode {
    /// "pre-insert" the first node into the second before the third, or behind its last child where that is no node.
    Insert,
    /// "replace" the third with the first within the second.
    Replace,
    /// "ensure pre-insert validity" as replaceChildren() asks for it, and then "replace all".
    ReplaceAll,
    /// "move" the first within its tree: nothing that it is leaves the document or comes into it.
    Move,
    /// "insert" and "replace all", which check nothing.
    InsertUnchecked,
    ReplaceAllUnchecked,
}

/// The name of the DOMException and why.
pub type Refusal = (&'static str, String);

const HIERARCHY: &str = "HierarchyRequestError";

fn refused(why: &str) -> Result<(), Refusal> {
    Err((HIERARCHY, why.to_owned()))
}

/// The node whose tree a node's own tree hangs in: its parent, the host of a shadow root, and of the contents of a template with
/// `through_templates` the template, as DOM §4.7 "host-including inclusive ancestor" goes.
fn above(mem: &Mem, r: Ref<Node>, through_templates: bool) -> Ref<Node> {
    let node = mem.get(r);
    if let Some(parent) = node.parent().some() {
        return parent;
    }
    if node.is(Class::ShadowRoot) || through_templates && node.is(Class::DocumentFragment) {
        return node.host();
    }
    Ref::NONE
}

/// DOM §4.8 "shadow-including root".
fn root(mem: &Mem, r: Ref<Node>) -> Ref<Node> {
    let up = |r: &Ref<Node>| above(mem, *r, false).some();
    std::iter::successors(Some(r), up).last().expect("the node")
}

/// "Ensure pre-insert validity" but for its walk over the ancestors. `without`: the children that go away, one or all.
fn check(
    store: &Store,
    mem: &Mem,
    node: Ref<Node>,
    parent: Ref<Node>,
    child: Ref<Node>,
    replaced: Option<Ref<Node>>,
    without: impl Fn(Ref<Node>) -> bool,
) -> Result<(), Refusal> {
    const TWO_ELEMENTS: &str = "Only one element on document allowed.";
    let misplaced = |r: Ref<Node>| {
        let name = |r| store.text(name_of(store, mem, r)).to_string();
        let (inner, outer) = (name(r), name(parent));
        refused(&format!(
            "Nodes of type '{inner}' may not be inserted inside nodes of type '{outer}'."
        ))
    };
    if let Some(child) = child.some()
        && mem.get(child).parent() != parent
    {
        let why = match replaced {
            Some(_) => "The node to be replaced is not a child of this node.",
            None => {
                "The node before which the new node is to be inserted is not a child of this node."
            }
        };
        return Err(("NotFoundError", why.to_owned()));
    }
    let kind = mem.get(node).kind();
    if matches!(kind, Kind::Document | Kind::Attribute) {
        return misplaced(node);
    }
    if !mem.get(parent).is_a(Kind::Document) {
        return match kind {
            Kind::Doctype => misplaced(node),
            _ => Ok(()),
        };
    }
    let has = |kind: Kind, from: Ref<Node>| {
        let mut children = node::children(mem, from);
        children.any(|child| mem.get(child).is_a(kind) && !without(child))
    };
    let type_follows = || {
        let mut at = child;
        while let Some(child) = at.some() {
            if mem.get(child).is_a(Kind::Doctype) && !without(child) {
                return true;
            }
            at = mem.get(child).next();
        }
        false
    };
    match kind {
        Kind::Text | Kind::CDataSection => misplaced(node),
        Kind::Comment | Kind::ProcessingInstruction => Ok(()),
        Kind::Fragment | Kind::Element => {
            if kind == Kind::Fragment {
                let mut children = node::children(mem, node);
                if let Some(text) = children.find(|r| mem.get(*r).is_a(Kind::Text)) {
                    return misplaced(text);
                }
                let elements = node::children(mem, node);
                match elements.filter(|r| mem.get(*r).is_a(Kind::Element)).count() {
                    0 => return Ok(()),
                    1 => {}
                    _ => return refused(TWO_ELEMENTS),
                }
            }
            if has(Kind::Element, parent) {
                return refused(TWO_ELEMENTS);
            }
            if type_follows() {
                return refused("Can't insert an element before a doctype.");
            }
            Ok(())
        }
        _ => {
            if has(Kind::Doctype, parent) {
                return refused("Only one doctype on document allowed.");
            }
            let last = mem.get(parent).last();
            let mut before = child.some().map_or(last, |r| mem.get(r).previous());
            while let Some(at) = before.some() {
                if mem.get(at).is_a(Kind::Element) && !(child.is_none() && without(at)) {
                    return refused("Can't insert a doctype after the root element.");
                }
                before = mem.get(at).previous();
            }
            Ok(())
        }
    }
}

/// The node that `insert` is about to take from its place with the element that has the focus in it.
fn loses(
    mem: &Mem,
    new: Ref<Node>,
    parent: Ref<Node>,
    child: Ref<Node>,
    mode: i32,
) -> Option<Ref<Node>> {
    let found = kept::focused(mem, mem.get(parent).owner())?;
    let is = |of: Mode| mode == of as i32;
    if is(Mode::Move) {
        return None;
    }
    if is(Mode::ReplaceAll) || is(Mode::ReplaceAllUnchecked) {
        let above = |r: &Ref<Node>| above(mem, *r, false).some();
        let mut path = std::iter::successors(Some(found), above);
        return path.find(|r| mem.get(*r).parent() == parent);
    }
    let replaced = child.some().filter(|_| is(Mode::Replace));
    let mut going = [new.some(), replaced].into_iter().flatten();
    going.find(|r| kept::leaves_with(mem, *r))
}

/// Removes the node in `A` from the parent in `B`, which gives `C`, for the member whose `context` is in `D`: first it loses the focus, and
/// a listener of that may take it away itself.
pub fn removes(s: &mut Step<'_, '_>) -> Next {
    let (r, parent) = (s.object(A), s.object(B));
    if s.stage() == 0 {
        need!(focus::lose(s, r, OWN, 1));
    }
    if s.mem.get(r).parent() != parent {
        let context = s.at(D).as_int().expect("a number");
        let why = "The node to be removed is no longer a child of this node. Perhaps it was moved in a 'blur' event handler?";
        return exception::next_of(s, context, "NotFoundError", why);
    }
    remove(s.interpreter.store, s.mem, r);
    image::moved(s.interpreter, s.mem, parent, r);
    Next::Return(s.at(C))
}

/// The operands of `removes` for a node that has a parent and what its removal gives, for the member whose machine runs.
pub fn removal(s: &Step<'_, '_>, r: Ref<Node>, result: Value) -> [Value; 4] {
    let store = s.interpreter.store;
    let context = web(store).context_of(store, s.mem, s.object(A));
    let parent = Value::object(s.mem.get(r).parent());
    [Value::object(r), parent, result, Value::int(context)]
}

/// remove() and removeChild() of a node that has a parent, which give `result`.
pub fn remove_for(call: &mut Call<'_, '_>, r: Ref<Node>, result: Value) -> Result<Value, Stop> {
    let store = call.interpreter.store;
    if kept::leaves_with(call.mem, r) {
        let context = web(store).context_of(store, call.mem, call.callee);
        let parent = Value::object(call.mem.get(r).parent());
        let given = operands([Value::object(r), parent, result, Value::int(context)]);
        return Err(Stop::Run(web(store).removes, given));
    }
    let parent = call.mem.get(r).parent();
    remove(store, call.mem, r);
    image::moved(call.interpreter, call.mem, parent, r);
    Ok(result)
}

/// "Ensure pre-insert validity" of a node before a child of a parent, in one step.
pub fn refusal(
    store: &Store,
    mem: &Mem,
    new: Ref<Node>,
    parent: Ref<Node>,
    before: Ref<Node>,
) -> Option<Refusal> {
    let of = mem.get(parent);
    if !of.has_children() {
        let why = "This node type does not support this method.";
        return Some((HIERARCHY, why.to_owned()));
    }
    let up = |r: &Ref<Node>| above(mem, *r, true).some();
    if std::iter::successors(Some(parent), up).any(|r| r == new) {
        let why = "The new child element contains the parent.";
        return Some((HIERARCHY, why.to_owned()));
    }
    check(store, mem, new, parent, before, None, |_| false).err()
}

/// The value of a node, or null.
pub fn or_null(r: Ref<Node>) -> Value {
    r.some().map_or(Value::NULL, Value::object)
}

/// Inserts the first operand into the second, as the lowest bits of the fifth say, for the member whose `context` stands above them, before the third if that is a node. Returns the fourth.
pub fn insert(s: &mut Step<'_, '_>) -> Next {
    const MODE: usize = D + 1;
    /// Where a walk is, and the nodes inserted so far.
    const AT: usize = OWN;
    const ADDED: usize = OWN + 1;
    /// Whether the parent is connected: DOM §4.8 "connected".
    const CONNECTED: usize = OWN + 2;
    /// The scripts to prepare, and how many of the nodes inserted, or of the scripts, are done.
    const SCRIPTS: usize = OWN + 3;
    const PLACE: usize = OWN + 4;
    /// Until then a `Row` of the children of the parent that went, if anyone may ask for them.
    const REMOVED: usize = SCRIPTS;
    let (new, parent) = (node::of_value(s.at(A)), s.object(B));
    let given = s.at(MODE).as_int().expect("what to do");
    let (mode, context) = (given & 0xF, given >> 4);
    let is = |of: Mode| mode == of as i32;
    let child = node::of_value(s.at(C));
    match s.stage() {
        0 => {
            if !s.mem.get(parent).has_children() && mode < Mode::InsertUnchecked as i32 {
                let why = "This node type does not support this method.";
                return exception::next_of(s, context, HIERARCHY, why);
            }
            if is(Mode::Move) {
                let is_one = |mem: &Mem| {
                    let node = mem.get(new);
                    node.is_a(Kind::Element) || node::has_data(node)
                };
                if !is_one(s.mem) || root(s.mem, new) != root(s.mem, parent) {
                    let why = "State-preserving atomic move cannot be performed on nodes participating in an invalid hierarchy.";
                    return exception::next_of(s, context, HIERARCHY, why);
                }
            }
            let added = Row::value(Row::of(s.mem, List::default()));
            s.set(ADDED, added);
            let removed = Row::value(Row::of(s.mem, List::default()));
            s.set(REMOVED, removed);
            s.set(AT, Value::object(parent));
            s.to(1)
        }
        // "host-including inclusive ancestor", and whether the root is a document.
        1 => {
            let mut at = s.object(AT);
            for _ in 0..PIECE {
                if at == new && mode < Mode::InsertUnchecked as i32 {
                    let why = "The new child element contains the parent.";
                    return exception::next_of(s, context, HIERARCHY, why);
                }
                match above(s.mem, at, true).some() {
                    Some(above) => at = above,
                    None => {
                        s.set(
                            CONNECTED,
                            Value::boolean(s.mem.get(at).is_a(Kind::Document)),
                        );
                        return s.to(2);
                    }
                }
            }
            s.work.charge(PIECE as u64);
            s.give(AT, Value::object(at), 1)
        }
        2 => {
            let without = |r: Ref<Node>| {
                is(Mode::ReplaceAll)
                    || is(Mode::Replace) && r == child
                    || is(Mode::Move) && r == new
            };
            let store = s.interpreter.store;
            let replaced = is(Mode::Replace).then_some(child);
            if mode < Mode::InsertUnchecked as i32
                && let Err((name, why)) = check(store, s.mem, new, parent, child, replaced, without)
            {
                return exception::next_of(s, context, name, &why);
            }
            if let Some(going) = loses(s.mem, new, parent, child, mode) {
                // A listener may change the tree, so all is looked at again.
                need!(focus::lose(s, going, AT, 0));
            }
            if is(Mode::ReplaceAll) || is(Mode::ReplaceAllUnchecked) {
                node::children_leave(s.mem, parent);
                return s.to(3);
            }
            // The reference child: what the new node goes before is not the node itself, nor what it replaces.
            let mut before = child;
            if is(Mode::Replace) {
                before = s.mem.get(child).next();
            }
            if before == new && !new.is_none() {
                before = s.mem.get(new).next();
            }
            s.set(C, node::value(before));
            // As Chrome 159 has it, a new node leaves its place before the old one does: replacing a child with itself or with
            // its sibling is two changes.
            if is(Mode::Replace) && !s.mem.get(new).parent().is_none() {
                remove(s.interpreter.store, s.mem, new);
            }
            if is(Mode::Replace) && child != new {
                note(s.mem, child, s.row(REMOVED));
                leaves(s.interpreter.store, s.mem, child);
                node::unlink(s.mem, child);
            }
            s.to(4)
        }
        // "Replace all": the children go first.
        3 => {
            for _ in 0..PIECE {
                match s.mem.get(parent).first().some() {
                    Some(first) => {
                        note(s.mem, first, s.row(REMOVED));
                        leaves(s.interpreter.store, s.mem, first);
                        node::unlink_told(s.mem, first);
                    }
                    None => {
                        s.set(C, Value::HOLE);
                        return s.to(4);
                    }
                }
            }
            s.work.charge(PIECE as u64);
            Next::More
        }
        // The next node to go in: the children of a fragment one by one, or the node itself.
        4 => {
            let next = if new.is_none() {
                Ref::NONE
            } else if s.mem.get(new).is_a(Kind::Fragment) {
                s.mem.get(new).first()
            } else if s.mem.get(s.row(ADDED)).cells.is_empty() {
                new
            } else {
                Ref::NONE
            };
            let Some(next) = next.some() else {
                return s.to(6);
            };
            if s.mem.get(next).parent() == new && !new.is_none() {
                if s.mem.get(new).is(Class::ShadowRoot) {
                    leaves(s.interpreter.store, s.mem, next);
                }
                node::unlink(s.mem, next);
            } else if is(Mode::Move) {
                let store = s.interpreter.store;
                shadow::child_changes(store, s.mem, next);
                stylesheet::child_changes(store, s.mem, next);
                shadow::leaves(store, s.mem, next);
                node::remove(s.mem, next);
            } else if !s.mem.get(next).parent().is_none() {
                remove(s.interpreter.store, s.mem, next);
            }
            let added = s.row(ADDED);
            Row::push(s.mem, added, Value::object(next));
            s.set(AT, Value::object(next));
            s.to(if s.mem.get(next).owner() == s.mem.get(parent).owner() {
                5
            } else {
                7
            })
        }
        5 => {
            let list = *s.mem.get(s.row(ADDED)).cells;
            let next = node::of_value(list.get(s.mem, list.len() - 1).expect("pushed just now"));
            node::link(s.mem, parent, next, child);
            shadow::child_changes(s.interpreter.store, s.mem, next);
            stylesheet::child_changes(s.interpreter.store, s.mem, next);
            shadow::enters(s.interpreter.store, s.mem, next);
            if s.at(CONNECTED) == Value::TRUE
                && let Some(agent) = custom::of(s.mem, next)
            {
                let walk = if is(Mode::Move) {
                    Walk::Moved
                } else {
                    Walk::Entered
                };
                Agent::walk(s.mem, agent, next, walk, [Value::HOLE; 2]);
            }
            control::inserted(s.interpreter.store, s.mem, next);
            details::inserted(s.interpreter, s.mem, next);
            image::moved(s.interpreter, s.mem, parent, next);
            player::inserted(s.interpreter, s.mem, parent, next);
            s.work.charge(1);
            s.to(4)
        }
        // What the custom elements that went and came react to is noted before a script moves them again.
        6 if has_walks(s.mem, parent) => s.run(web(s.interpreter.store).walks, [], AT, 6),
        6 => {
            tell(s.mem, new, (parent, child), s.row(ADDED), s.row(REMOVED));
            node::Changes::note_children(s.mem, parent);
            let is_ours = s.mem.get(parent).owner() == window::document(s.interpreter, s.mem);
            let is_anothers =
                !is_ours && window::showing(s.mem, s.mem.get(parent).owner()).is_some();
            if s.at(CONNECTED) != Value::TRUE || is_anothers {
                return Next::Return(s.at(D));
            }
            let scripts = Row::value(Row::of(s.mem, List::default()));
            s.set(SCRIPTS, scripts);
            s.set_number(PLACE, 0.0);
            s.set(AT, Value::HOLE);
            if !is_ours {
                if script::may_start(s.mem, parent) && !is(Mode::Move) {
                    script::passes(s.interpreter.store, s.mem, parent);
                }
                return s.to(8);
            }
            // The style sheets that this loads, and the scripts that it may start: HTML §4.12.1.1 "children changed steps" and "post-connection steps".
            let scripts = Row::at(scripts);
            if script::may_start(s.mem, parent) && !is(Mode::Move) {
                Row::push(s.mem, scripts, Value::object(parent));
            }
            if sheets::is_style(s.mem, parent) {
                imports::update(s.interpreter, s.mem, parent, false);
            }
            s.to(8)
        }
        8 => {
            let (added, scripts) = (*s.mem.get(s.row(ADDED)).cells, s.row(SCRIPTS));
            let is_ours = s.mem.get(parent).owner() == window::document(s.interpreter, s.mem);
            for _ in 0..PIECE {
                let place = s.number(PLACE) as u32;
                let Some(root) = added.get(s.mem, place) else {
                    s.set_number(PLACE, 0.0);
                    return s.to(9);
                };
                let root = node::of_value(root);
                let next = match node::of_value(s.at(AT)).some() {
                    None => Some(root),
                    Some(at) => node::after(s.mem, root, at).map(|found| found.0),
                };
                match next {
                    // Of a document that is not shown a script is prepared alone, for which it runs nowhere else.
                    Some(next) if !is_ours => {
                        if script::may_start(s.mem, next) && !is(Mode::Move) {
                            script::passes(s.interpreter.store, s.mem, next);
                        }
                        s.set(AT, Value::object(next));
                    }
                    Some(next) => {
                        control::moved(s.interpreter.store, s.mem, root, next);
                        if is(Mode::Move) {
                            s.set(AT, Value::object(next));
                            continue;
                        }
                        kept::register(s.mem, next);
                        dialog::entered(s.interpreter, s.mem, next);
                        smil::entered(s.interpreter, s.mem, next);
                        if refresh::is_meta(s.mem, next) {
                            refresh::meta(s.interpreter, s.mem, next);
                        }
                        frames::has_body(s.interpreter, s.mem, next);
                        security_policy::enters(s.interpreter, s.mem, next);
                        if sheets::is_owner(s.mem, next) {
                            stylesheet::forget(s.interpreter.store, s.mem, next);
                            // What one gave that stood at its place in memory is not what it gives: see `sheets::Given`.
                            node::Changes::note(s.mem, next);
                        }
                        if sheets::is_style(s.mem, next) {
                            imports::update(s.interpreter, s.mem, next, false);
                        }
                        if script::may_start(s.mem, next) || frames::is_container(s.mem, next) {
                            Row::push(s.mem, scripts, Value::object(next));
                        } else if links::may_load(s.mem, next) {
                            links::load(s.interpreter, s.mem, next, false);
                        }
                        s.set(AT, Value::object(next));
                    }
                    None => {
                        s.set_number(PLACE, f64::from(place + 1));
                        s.set(AT, Value::HOLE);
                    }
                }
            }
            s.work.charge(PIECE as u64);
            Next::More
        }
        9 => {
            let place = s.number(PLACE);
            let scripts = *s.mem.get(s.row(SCRIPTS)).cells;
            let Some(next) = scripts.get(s.mem, place as u32) else {
                return Next::Return(s.at(D));
            };
            s.set_number(PLACE, place + 1.0);
            let next = node::of_value(next);
            if !is_connected(s.mem, next) {
                return Next::More;
            }
            if frames::is_container(s.mem, next) {
                if !frames::enters(s.interpreter, s.mem, next, false) {
                    return Next::More;
                }
                let kind = Value::name(s.interpreter.store.name("load").0);
                let fire = web(s.interpreter.store).fire;
                return s.run(fire, [Value::object(next), kind], AT, 9);
            }
            match script::prepare(s.interpreter, s.mem, next, Prepares::Page) {
                Prepared::Nothing => Next::More,
                Prepared::Runs(source, of) => {
                    let execute = web(s.interpreter.store).execute;
                    s.run(execute, [Value::object(next), source, of], AT, 9)
                }
                Prepared::Blocks(_) => unreachable!("only a parser waits for a script"),
            }
        }
        // §4.5 "adopt": the node and what is in it get the parent's document.
        _ => {
            let list = *s.mem.get(s.row(ADDED)).cells;
            let root = node::of_value(list.get(s.mem, list.len() - 1).expect("pushed just now"));
            let (document, at) = (s.mem.get(parent).owner(), s.object(AT));
            let Some(at) = adopt(s, root, at, document) else {
                return s.to(5);
            };
            s.give(AT, Value::object(at), 7)
        }
    }
}

/// A piece of DOM §4.5 "adopt", behind the removal: `root` and all that belongs to it get the document, from `at` on. Where the
/// next piece begins, or none at the end.
pub fn adopt(
    s: &mut Step<'_, '_>,
    root: Ref<Node>,
    mut at: Ref<Node>,
    document: Ref<Node>,
) -> Option<Ref<Node>> {
    if at == root
        && let Some(agent) = custom::of(s.mem, root)
    {
        let documents = [s.mem.get(root).owner(), document].map(Value::object);
        Agent::walk(s.mem, agent, root, Walk::Adopted, documents);
    }
    for _ in 0..PIECE {
        let node = s.mem.get(at);
        let owner = match node.parent().some() {
            _ if at == root => document,
            Some(above) => s.mem.get(above).owner(),
            None => {
                let owner = s.mem.get(node.host()).owner();
                if node.is(Class::ShadowRoot) {
                    owner
                } else {
                    // HTML §4.12.3 The template element, its adopting steps.
                    node::inert_document(s.mem, owner)
                }
            }
        };
        node::set_owner(s.interpreter.store, s.mem, at, owner);
        if image::may_show(s.mem, at) {
            image::update(s.interpreter, s.mem, at);
        }
        if svg_files::is_one(s.interpreter.store, s.mem, at) {
            svg_files::update(s.interpreter, s.mem, at);
        }
        at = node::inclusive_after(s.mem, root, at)?;
    }
    s.work.charge(PIECE as u64);
    Some(at)
}

/// Puts a child that leaves its parent in the row for who tells it, if anyone may ask.
fn note(mem: &mut Mem, r: Ref<Node>, removed: Ref<Row>) {
    if observe::is_on(mem, mem.get(r).parent()) {
        Row::push(mem, removed, Value::object(r));
    }
}

/// The tree mutation records of a node, or of what a fragment had, that went into a parent before a child for what was removed.
fn tell(
    mem: &mut Mem,
    new: Ref<Node>,
    (parent, before): (Ref<Node>, Ref<Node>),
    added: Ref<Row>,
    removed: Ref<Row>,
) {
    if new
        .some()
        .is_some_and(|new| mem.get(new).is_a(Kind::Fragment))
    {
        observe::tree(mem, new, [Ref::NONE, added], [Ref::NONE; 2]);
    }
    if !observe::is_on(mem, parent) {
        return;
    }
    let all = *mem.get(added).cells;
    let first = match all.get(mem, 0) {
        Some(first) => node::of_value(first),
        None => before,
    };
    let previous = match first.some() {
        Some(first) => mem.get(first).previous(),
        None => mem.get(parent).last(),
    };
    observe::tree(mem, parent, [added, removed], [previous, before]);
}

/// "Remove" a node that has a parent.
pub fn remove(store: &Store, mem: &mut Mem, r: Ref<Node>) {
    leaves(store, mem, r);
    node::remove(mem, r);
}

/// Whether something of a subtree that went or came is still to be looked at.
fn has_walks(mem: &Mem, r: Ref<Node>) -> bool {
    let agent = custom::agent(mem, mem.get(r).owner());
    agent.is_some_and(|of| mem.get(of).has_walks())
}

/// Notes that a node is to leave its parent, for the custom elements and the slots in it, and for the slot that shows it.
pub fn leaves(store: &Store, mem: &mut Mem, r: Ref<Node>) {
    animation::css::left(store, mem, r);
    raised::leaves(mem, r);
    pointed::leaves(store, mem, r);
    shadow::child_changes(store, mem, r);
    stylesheet::child_changes(store, mem, r);
    shadow::leaves(store, mem, r);
    if let Some(agent) = custom::of(mem, r)
        && is_connected(mem, r)
    {
        Agent::walk(mem, agent, r, Walk::Left, [Value::HOLE; 2]);
    }
}

/// The fifth operand of `insert` for the member whose machine runs.
pub fn does(s: &Step<'_, '_>, mode: Mode) -> Value {
    let store = s.interpreter.store;
    Value::int(web(store).context_of(store, s.mem, s.object(A)) << 4 | mode as i32)
}

/// Runs `insert` in the machine's place.
pub fn insert_last(
    s: &mut Step<'_, '_>,
    new: Ref<Node>,
    parent: Ref<Node>,
    before: Ref<Node>,
    result: Value,
    mode: Mode,
) -> Next {
    let given = [
        Value::object(new),
        Value::object(parent),
        node::value(before),
        result,
        does(s, mode),
    ];
    let insert = web(s.interpreter.store).insert;
    s.run_last(insert, given)
}

/// Runs `insert` and goes on at the stage `then`.
pub fn insert_then(
    s: &mut Step<'_, '_>,
    new: Ref<Node>,
    parent: Ref<Node>,
    child: Ref<Node>,
    mode: Mode,
    into: usize,
    then: i32,
) -> Next {
    let given = [
        Value::object(new),
        Value::object(parent),
        node::value(child),
        Value::UNDEFINED,
        does(s, mode),
    ];
    let insert = web(s.interpreter.store).insert;
    s.run(insert, given, into, then)
}

/// The same for a machine that is no member's: what stood in the parent goes, and the stage `then` is next.
pub fn fill(
    s: &mut Step<'_, '_>,
    new: Ref<Node>,
    parent: Ref<Node>,
    into: usize,
    then: i32,
) -> Next {
    let web = web(s.interpreter.store);
    let of = web.context_by_name(Home::Element, "innerHTML");
    let given = [
        Value::object(new),
        Value::object(parent),
        Value::HOLE,
        Value::UNDEFINED,
        Value::int(of << 4 | Mode::ReplaceAllUnchecked as i32),
    ];
    s.run(web.insert, given, into, then)
}

/// "Replace all" with a node, or with none, as the last thing a machine does.
pub fn replace_all(s: &mut Step<'_, '_>, new: Ref<Node>, parent: Ref<Node>) -> Next {
    let given = [
        node::value(new),
        Value::object(parent),
        Value::HOLE,
        Value::UNDEFINED,
        does(s, Mode::ReplaceAllUnchecked),
    ];
    let insert = web(s.interpreter.store).insert;
    s.run_last(insert, given)
}

/// What the nodes given to append() and its like become: §4.2.6 "convert nodes into a node" for the operand `C`, a `Row` of nodes
/// and texts, in the document of the node in `B`. A machine calls it as its own first stages, 0 to 2, and goes on at 3 with the
/// node in the cell `into`; `into + 1` and `into + 2` are its own.
pub fn gather(s: &mut Step<'_, '_>, into: usize) -> Next {
    let (at, now) = (into + 1, into + 2);
    let given = *s.mem.get(s.row(C)).cells;
    let document = s.mem.get(s.object(B)).owner();
    let made = |s: &mut Step<'_, '_>, v: Value| match v.as_object() {
        Some(_) => v,
        None => Value::object(node::text(s.mem, document, v)),
    };
    match s.stage() {
        0 if given.len() == 1 => {
            let v = given.get(s.mem, 0).expect("the only one");
            let v = made(s, v);
            s.give(into, v, 3)
        }
        0 => {
            let name = renderer_dom::QName::plain(renderer_content::store::Name::EMPTY);
            let fragment = node::fragment(s.mem, document, name);
            s.set(into, Value::object(fragment));
            s.set_number(at, 0.0);
            s.to(1)
        }
        1 => {
            let index = s.number(at) as u32;
            let Some(v) = given.get(s.mem, index) else {
                return s.to(3);
            };
            let v = made(s, v);
            s.set(now, v);
            s.set_number(at, f64::from(index + 1));
            let given = [v, s.at(into), Value::HOLE, v, does(s, Mode::Insert)];
            let insert = web(s.interpreter.store).insert;
            s.run(insert, given, now, 1)
        }
        _ => unreachable!("three is its caller's"),
    }
}
