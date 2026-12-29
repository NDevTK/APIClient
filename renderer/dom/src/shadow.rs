//! DOM §4.8 Interface ShadowRoot and §4.2.2.1 to §4.2.2.5: shadow roots, their slots, and which nodes of the host each slot shows.
//!
//! No node keeps the slot it is assigned to: a root knows the first slot of each name, so a look at the node's parent and one into
//! that map say it. What changes an assignment is told here by who changes the tree or an attribute, which signals the slot and
//! notes the change (`Changes`) for who keeps something derived of it.

use crate::attributes;
use crate::custom::{self, Agent, Walk};
use crate::name::QName;
use crate::node::{self, Changes, Kind, Node, Tree};
use crate::observe;
use renderer_content::store::Name;
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
use renderer_js::map::Map;
use renderer_js::object::{Class, ObjectValue};
use renderer_js::store::Store;
use renderer_js::text;

record! {
    /// What a shadow root has beside its tree.
    pub struct Root = 94 {
        pub flags: u16,
        gap: u32,
        /// The first slot of each name in tree order, with how many slots of its tree have that name beside it.
        slots: Ref<Map>,
    }
}

record! {
    /// What a slot has beside its attributes, once something of it is asked for.
    pub struct Slot = 95 {
            /// Whether it is one of the agent's "signal slots".
        is_signaled: u16,
        gap: u32,
        /// HTML §4.12.4 "manually assigned nodes".
        manual: List<Value>,
    }
}

/// What a shadow root is, a bit each.
pub mod flag {
    /// Its mode is "closed".
    pub const CLOSED: u16 = 1;
    pub const DELEGATES_FOCUS: u16 = 2;
    pub const SERIALIZABLE: u16 = 4;
    pub const CLONABLE: u16 = 8;
    /// Its slot assignment is "manual".
    pub const MANUAL: u16 = 16;
    pub const DECLARATIVE: u16 = 32;
    /// "available to element internals".
    pub const INTERNALS: u16 = 64;
    /// The browser made it for an element of its own, and no script sees it.
    pub const BROWSER: u16 = 128;
}

/// What an element is in the tree that the browser makes for a details element.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fold {
    /// The summary that stands where the page has none.
    Summary,
    /// The slot that shows all but the summary.
    Content,
}

impl Root {
    pub(crate) fn make(mem: &mut Mem, flags: u16) -> Ref<Root> {
        let slots = Map::new(mem);
        let (r, new) = mem.make::<Root>(0);
        (new.flags, new.slots) = (flags, slots);
        r
    }
}

pub fn has(mem: &Mem, root: Ref<Node>, flag: u16) -> bool {
    mem.get(node::root_state(mem, root)).flags & flag != 0
}

pub fn set(mem: &mut Mem, root: Ref<Node>, flag: u16, on: bool) {
    let of = node::root_state(mem, root);
    let of = mem.edit(of);
    of.flags = if on {
        of.flags | flag
    } else {
        of.flags & !flag
    };
}

/// DOM §4.4 "root".
pub fn root_of(mem: &Mem, r: Ref<Node>) -> Ref<Node> {
    let mut at = r;
    while let Some(parent) = mem.get(at).parent().some() {
        at = parent;
    }
    at
}

/// The shadow root whose tree the node is in, if it is in one.
pub fn tree_of(mem: &Mem, r: Ref<Node>) -> Option<Ref<Node>> {
    if !node::has_shadows(mem, mem.get(r).owner()) {
        return None;
    }
    let root = root_of(mem, r);
    mem.get(root).is(Class::ShadowRoot).then_some(root)
}

/// The nearest "shadow-including ancestor".
pub fn above(mem: &Mem, r: Ref<Node>) -> Option<Ref<Node>> {
    let of = mem.get(r);
    let host = || of.is(Class::ShadowRoot).then(|| of.host());
    of.parent().some().or_else(host)
}

/// Whether a node is a "shadow-including inclusive ancestor" of another.
pub fn includes(mem: &Mem, ancestor: Ref<Node>, r: Ref<Node>) -> bool {
    std::iter::successors(Some(r), |r| above(mem, *r)).any(|r| r == ancestor)
}

/// DOM §4.8 "retarget" a node against another, or against an object that is no node.
pub fn retarget(mem: &Mem, mut a: Ref<Node>, b: Option<Ref<Node>>) -> Ref<Node> {
    while let Some(root) = tree_of(mem, a) {
        if b.is_some_and(|b| includes(mem, root, b)) {
            break;
        }
        a = mem.get(root).host();
    }
    a
}

pub fn is_slot(node: &Node) -> bool {
    node.is_a(Kind::Element) && node.name() == QName::html(Name::SLOT)
}

fn is_slottable(node: &Node) -> bool {
    node.is_a(Kind::Element) || matches!(node.kind(), Kind::Text | Kind::CDataSection)
}

/// The name of a slot, and the name of the slot that a node asks for: that of an attribute, empty where there is none.
fn named(store: &Store, mem: &Mem, r: Ref<Node>, attribute: Name) -> Name {
    if !mem.get(r).is_a(Kind::Element) {
        return Name::EMPTY;
    }
    let value = attributes::get(mem, r, QName::plain(attribute));
    value.map_or(Name::EMPTY, |value| name_of(store, mem, value))
}

fn name_of(store: &Store, mem: &Mem, value: Value) -> Name {
    match value.as_name() {
        Some(name) => Name(name),
        None => text::name(store, mem, value),
    }
}

/// HTML §15.5.4 The details and summary elements: the shadow tree of a details element. Its first slot shows the summary, or a summary of
/// its own where there is none, and the second one the rest. A child is assigned by where it stands and not by a name.
///
/// Residual. Not covered: the words of the browser's language, which is English alone. The next diff builds: a table of the browser's own
/// words by the language. Absence shows as: "Details" in a browser whose `navigator.language` is another.
pub fn fold(store: &Store, mem: &mut Mem, details: Ref<Node>) {
    let document = mem.get(details).owner();
    let root = node::shadow_root(mem, details, flag::CLOSED | flag::BROWSER);
    let slot = |mem: &mut Mem| {
        let slot = node::browser_element(store, mem, document, Name::SLOT);
        node::link(mem, root, slot, Ref::NONE);
        slot
    };
    let first = slot(mem);
    slot(mem);
    let summary = node::browser_element(store, mem, document, Name::SUMMARY);
    let label = node::text(mem, document, Value::name(store.name("Details").0));
    node::link(mem, summary, label, Ref::NONE);
    node::link(mem, first, summary, Ref::NONE);
}

/// What an element of the tree that `fold` made is, or none for any other.
pub fn folded_as(mem: &Mem, r: Ref<Node>) -> Option<Fold> {
    let root = tree_of(mem, r).filter(|root| has(mem, *root, flag::BROWSER))?;
    let first = mem.get(root).first();
    if mem.get(r).parent() == first {
        return Some(Fold::Summary);
    }
    (mem.get(r).parent() == root && r != first).then_some(Fold::Content)
}

/// The slot that shows what a details element folds, or none for any other element.
pub fn folded_content(mem: &Mem, details: Ref<Node>) -> Option<Ref<Node>> {
    let root = node::shadow(mem, details).some();
    let root = root.filter(|root| has(mem, *root, flag::BROWSER))?;
    mem.get(mem.get(root).first()).next().some()
}

/// HTML §4.11.2 "summary for its parent details": the first summary among its children.
pub fn summary_of(mem: &Mem, details: Ref<Node>) -> Option<Ref<Node>> {
    node::children(mem, details).find(|r| is_summary(mem.get(*r)))
}

fn is_summary(node: &Node) -> bool {
    node.is_a(Kind::Element) && node.name() == QName::html(Name::SUMMARY)
}

/// The slot of the browser's tree that shows a child of its host.
fn folded_slot(mem: &Mem, root: Ref<Node>, r: Ref<Node>) -> Ref<Node> {
    let first = mem.get(root).first();
    let is_summary = is_summary(mem.get(r)) && summary_of(mem, mem.get(root).host()) == Some(r);
    match is_summary {
        true => first,
        false => mem.get(first).next(),
    }
}

/// Whether the slots of a root show the nodes that ask for their names.
fn goes_by_name(mem: &Mem, root: Ref<Node>) -> bool {
    !has(mem, root, flag::MANUAL | flag::BROWSER)
}

/// §4.2.2.3 "find a slot" for a node, or none.
pub fn assigned_slot(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<Ref<Node>> {
    let of = mem.get(r);
    let parent = of.parent().some()?;
    let root = node::shadow(mem, parent).some()?;
    if !is_slottable(of) {
        return None;
    }
    if has(mem, root, flag::BROWSER) {
        return Some(folded_slot(mem, root, r));
    }
    if has(mem, root, flag::MANUAL) {
        let slot = Agent::manual(mem, custom::agent(mem, of.owner())?, r)?;
        return (root_of(mem, slot) == root).then_some(slot);
    }
    first_slot(store, mem, root, named(store, mem, r, Name::SLOT)).map(|found| found.0)
}

/// The first slot of the name in the root's tree, and how many there are.
fn first_slot(store: &Store, mem: &Mem, root: Ref<Node>, name: Name) -> Option<(Ref<Node>, i32)> {
    let slots = mem.get(node::root_state(mem, root)).slots;
    let entry = Map::get(store, mem, slots, Value::name(name.0))?;
    let count = entry.beside.as_int().expect("a count");
    Some((node::of_value(entry.value), count))
}

/// §4.2.2.3 "find slottables" for a slot, in order.
pub fn assigned(store: &Store, mem: &Mem, slot: Ref<Node>) -> Vec<Ref<Node>> {
    let Some(root) = tree_of(mem, slot) else {
        return Vec::new();
    };
    let host = mem.get(root).host();
    if has(mem, root, flag::BROWSER) {
        let summary = summary_of(mem, host);
        if mem.get(root).first() == slot {
            return summary.into_iter().collect();
        }
        let all = node::children(mem, host);
        return all
            .filter(|r| is_slottable(mem.get(*r)) && Some(*r) != summary)
            .collect();
    }
    if has(mem, root, flag::MANUAL) {
        let manual = node::slot(mem, slot).map_or(Cells::default(), |of| *of.manual);
        let all = (0..manual.len()).filter_map(|i| manual.get(mem, i));
        let all = all.map(node::of_value);
        return all.filter(|r| mem.get(*r).parent() == host).collect();
    }
    let name = named(store, mem, slot, Name::NAME);
    if first_slot(store, mem, root, name).is_none_or(|first| first.0 != slot) {
        return Vec::new();
    }
    let all = node::children(mem, host);
    all.filter(|r| is_slottable(mem.get(*r)) && named(store, mem, *r, Name::SLOT) == name)
        .collect()
}

/// §4.2.2.3 "find flattened slottables" for a slot.
pub fn flattened(store: &Store, mem: &Mem, slot: Ref<Node>, into: &mut Vec<Ref<Node>>) {
    // The slots whose turn is still to come, and what stands behind them.
    let mut waits = vec![slot];
    while let Some(at) = waits.pop() {
        if !is_slot(mem.get(at)) || tree_of(mem, at).is_none() {
            if at != slot {
                into.push(at);
            }
            continue;
        }
        let shown = shown(store, mem, at);
        waits.extend(shown.into_iter().rev());
    }
}

/// What a slot of a shadow tree shows: the nodes assigned to it, or its own children that could be, where none is.
fn shown(store: &Store, mem: &Mem, slot: Ref<Node>) -> Vec<Ref<Node>> {
    let assigned = assigned(store, mem, slot);
    if !assigned.is_empty() {
        return assigned;
    }
    let own = node::children(mem, slot);
    own.filter(|r| is_slottable(mem.get(*r))).collect()
}

/// css-scoping-1 §3 Shadow Trees, "flat tree": the parent of a node in it, or none for one that is not in it, as a child of a host that no
/// slot shows, or the child of a slot that shows others.
pub fn flat_parent(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<Ref<Node>> {
    let parent = mem.get(r).parent().some()?;
    if mem.get(parent).is(Class::ShadowRoot) {
        return Some(mem.get(parent).host());
    }
    if !node::has_shadows(mem, mem.get(r).owner()) || !mem.get(parent).is_a(Kind::Element) {
        return Some(parent);
    }
    if !node::shadow(mem, parent).is_none() {
        return assigned_slot(store, mem, r);
    }
    let shows_others = is_slot(mem.get(parent)) && !assigned(store, mem, parent).is_empty();
    (!shows_others).then_some(parent)
}

/// Whether a connected element is in the flat tree, and not in what a host has beside its slots.
pub fn is_flat(store: &Store, mem: &Mem, r: Ref<Node>) -> bool {
    let is_all = !node::has_shadows(mem, mem.get(r).owner());
    let above = |r: &Ref<Node>| flat_parent(store, mem, *r);
    let last = || std::iter::successors(Some(r), above).last();
    is_all || last().is_some_and(|last| mem.get(last).is_a(Kind::Document))
}

/// The element around a node in the flat tree, from which it inherits and in which its box is. A child of a host that no slot shows has
/// its host.
pub fn around(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<Ref<Node>> {
    let parent = mem.get(r).parent().some()?;
    let flat = match node::has_shadows(mem, mem.get(r).owner()) {
        true => flat_parent(store, mem, r).unwrap_or(parent),
        false => parent,
    };
    Some(flat).filter(|r| mem.get(*r).is_a(Kind::Element))
}

/// The children of an element or a document in the flat tree, in order.
pub fn flat_children<'a>(
    store: &Store,
    mem: &'a Mem,
    r: Ref<Node>,
) -> impl Iterator<Item = Ref<Node>> + 'a {
    let has_shadows = node::has_shadows(mem, mem.get(r).owner());
    let mut assigned = Vec::new();
    let mut from = r;
    if has_shadows && mem.get(r).is_a(Kind::Element) {
        if let Some(root) = node::shadow(mem, r).some() {
            from = root;
        } else if is_slot(mem.get(r)) {
            assigned = self::assigned(store, mem, r);
        }
    }
    let own = assigned.is_empty().then(|| node::children(mem, from));
    assigned.into_iter().chain(own.into_iter().flatten())
}

/// §4.2.2.5 "signal a slot change", which its boxes and styles hear of too.
fn signal(mem: &mut Mem, slot: Ref<Node>) {
    Changes::note(mem, slot);
    let Some(agent) = custom::agent(mem, mem.get(slot).owner()) else {
        return;
    };
    let of = node::slot_mut(mem, slot);
    if of.is_signaled == 0 {
        of.is_signaled = 1;
        Agent::signal(mem, agent, slot);
        if !observe::asks_microtask(mem, slot) {
            Agent::asks_microtask(mem, agent);
        }
    }
}

/// The slots that were signaled, in the order they were, which are no longer.
pub fn take_signaled(mem: &mut Mem, agent: Ref<Agent>) -> List<Value> {
    let all = Agent::take_signals(mem, agent);
    for i in 0..all.len() {
        let slot = node::of_value(all.get(mem, i).expect("inside the list"));
        node::slot_mut(mem, slot).is_signaled = 0;
    }
    all
}

/// A child came to its parent or is about to leave it: the slot that shows it shows others then, and a slot that shows its own
/// children too.
pub fn child_changes(store: &Store, mem: &mut Mem, child: Ref<Node>) {
    let of = mem.get(child);
    if !node::has_shadows(mem, of.owner()) {
        return;
    }
    let Some(parent) = of.parent().some() else {
        return;
    };
    if !mem.get(parent).is_a(Kind::Element) || !is_slottable(of) {
        return;
    }
    let root = node::shadow(mem, parent).some();
    if let Some(root) = root.filter(|root| has(mem, *root, flag::BROWSER)) {
        return refolds(mem, root, child);
    }
    if let Some(slot) = assigned_slot(store, mem, child) {
        signal(mem, slot);
    } else if is_slot(mem.get(parent))
        && tree_of(mem, parent).is_some()
        && assigned(store, mem, parent).is_empty()
    {
        signal(mem, parent);
    }
}

/// The same in the browser's tree for a details element, whose slots tell no script. Another summary may be the first now.
fn refolds(mem: &mut Mem, root: Ref<Node>, child: Ref<Node>) {
    let first = mem.get(root).first();
    Changes::note(mem, mem.get(first).next());
    if !is_summary(mem.get(child)) {
        return;
    }
    let host = mem.get(root).host();
    let summaries = node::children(mem, host).filter(|r| is_summary(mem.get(*r)));
    let own = node::children(mem, first);
    let all: Vec<Ref<Node>> = own.chain(summaries).chain([first]).collect();
    all.into_iter().for_each(|r| Changes::note(mem, r));
}

/// A subtree came into its parent's tree: the slots in it are the shadow root's, if the tree is one's.
pub fn enters(store: &Store, mem: &mut Mem, r: Ref<Node>) {
    let document = mem.get(r).owner();
    if !node::has_slots(mem, document) {
        return;
    }
    let Some(root) = tree_of(mem, r) else {
        return;
    };
    walk(store, mem, r, root, Walk::SlotsEntered);
}

/// A subtree is about to leave its parent's tree.
pub fn leaves(store: &Store, mem: &mut Mem, r: Ref<Node>) {
    let document = mem.get(r).owner();
    if !node::has_slots(mem, document) {
        return;
    }
    if let Some(root) = tree_of(mem, r) {
        walk(store, mem, r, root, Walk::SlotsLeft);
    }
}

fn walk(store: &Store, mem: &mut Mem, r: Ref<Node>, root: Ref<Node>, walk: Walk) {
    let node = mem.get(r);
    if node.has_children() && !node.first().is_none() {
        let agent = custom::agent(mem, node.owner());
        let agent = agent.expect("a document with shadow roots is of an agent");
        Agent::walk(mem, agent, r, walk, [Value::object(root), Value::HOLE]);
    } else if is_slot(node) {
        slot_moves(store, mem, r, root, walk == Walk::SlotsEntered);
    }
}

/// A slot came into the tree of a shadow root, or left it.
pub fn slot_moves(store: &Store, mem: &mut Mem, slot: Ref<Node>, root: Ref<Node>, enters: bool) {
    let name = named(store, mem, slot, Name::NAME);
    if enters {
        slot_added(store, mem, slot, root, name);
    } else {
        slot_removed(store, mem, slot, root, name);
    }
}

fn slot_added(store: &Store, mem: &mut Mem, slot: Ref<Node>, root: Ref<Node>, name: Name) {
    let slots = mem.get(node::root_state(mem, root)).slots;
    let key = Value::name(name.0);
    let Some(place) = Map::find(store, mem, slots, key) else {
        Map::add(store, mem, slots, key, Value::object(slot), Value::int(1));
        return shows(store, mem, root, name, &[slot]);
    };
    let entry = Map::entry(mem, slots, place).expect("found just now");
    let (first, count) = (node::of_value(entry.value), entry.beside);
    let count = Value::int(count.as_int().expect("a count") + 1);
    let is_first = precedes(mem, slot, first);
    let now = if is_first { slot } else { first };
    Map::set(mem, slots, place, Value::object(now), count);
    if is_first {
        shows(store, mem, root, name, &[slot, first]);
    }
}

fn slot_removed(store: &Store, mem: &mut Mem, slot: Ref<Node>, root: Ref<Node>, name: Name) {
    let slots = mem.get(node::root_state(mem, root)).slots;
    let Some(place) = Map::find(store, mem, slots, Value::name(name.0)) else {
        return;
    };
    let entry = Map::entry(mem, slots, place).expect("found just now");
    let (first, count) = (node::of_value(entry.value), entry.beside);
    let count = count.as_int().expect("a count") - 1;
    if count == 0 {
        Map::remove(store, mem, slots, place);
        return shows(store, mem, root, name, &[slot]);
    }
    if first != slot {
        return Map::set(mem, slots, place, entry.value, Value::int(count));
    }
    // Another of the name takes its place.
    let mut at = node::after(mem, root, root).map(|found| found.0);
    while let Some(r) = at {
        if r != slot && is_slot(mem.get(r)) && named(store, mem, r, Name::NAME) == name {
            break;
        }
        at = node::after(mem, root, r).map(|found| found.0);
    }
    let Some(next) = at else {
        // The others of the name left with it, and their turn comes.
        return Map::set(mem, slots, place, entry.value, Value::int(count));
    };
    Map::set(mem, slots, place, Value::object(next), Value::int(count));
    shows(store, mem, root, name, &[slot, next]);
}

/// Signals the slots if the host has a child for the name, and says of each such child that another shows it.
fn shows(store: &Store, mem: &mut Mem, root: Ref<Node>, name: Name, slots: &[Ref<Node>]) {
    let host = mem.get(root).host();
    if !goes_by_name(mem, root) {
        return;
    }
    let is_for =
        |r: &Ref<Node>| is_slottable(mem.get(*r)) && named(store, mem, *r, Name::SLOT) == name;
    let asked: Vec<Ref<Node>> = node::children(mem, host).filter(is_for).collect();
    if !asked.is_empty() {
        for slot in slots {
            signal(mem, *slot);
        }
    }
    for child in asked {
        Changes::note(mem, child);
    }
}

/// Whether `a` stands before `b` by §4.8 "shadow-including tree order", in which a shadow tree is before the children of its host. Of two
/// under roots of their own neither does.
pub fn precedes(mem: &Mem, a: Ref<Node>, b: Ref<Node>) -> bool {
    let is_root = |r: Ref<Node>| mem.get(r).is(Class::ShadowRoot);
    let above = |r: Ref<Node>| {
        let up = |r: &Ref<Node>| match mem.get(*r).parent().some() {
            None if is_root(*r) => Some(mem.get(*r).host()),
            parent => parent,
        };
        let mut all: Vec<_> = std::iter::successors(Some(r), up).collect();
        all.reverse();
        all
    };
    let (a, b) = (above(a), above(b));
    let same = a.iter().zip(&b).take_while(|(a, b)| a == b).count();
    let (Some(a), Some(b)) = (a.get(same), b.get(same)) else {
        return a.len() < b.len();
    };
    if is_root(*a) || is_root(*b) {
        return is_root(*a);
    }
    let next = |r: &Ref<Node>| mem.get(*r).next().some();
    std::iter::successors(Some(*a), next).any(|r| r == *b)
}

/// §4.2.2.1 and §4.2.2.2, the attribute change steps of a slot's and of a slottable's name.
pub fn renamed(
    store: &Store,
    mem: &mut Mem,
    r: Ref<Node>,
    name: QName,
    [old, new]: [Option<Value>; 2],
) {
    let is_its_name = name == QName::plain(Name::NAME) && is_slot(mem.get(r));
    if !is_its_name && name != QName::plain(Name::SLOT)
        || !node::has_shadows(mem, mem.get(r).owner())
    {
        return;
    }
    let read = |v: Option<Value>| v.map_or(Name::EMPTY, |v| name_of(store, mem, v));
    let (old, new) = (read(old), read(new));
    if old == new {
        return;
    }
    if is_its_name {
        if let Some(root) = tree_of(mem, r) {
            slot_removed(store, mem, r, root, old);
            slot_added(store, mem, r, root, new);
        }
        return;
    }
    let root = mem.get(r).parent().some();
    let root = root.filter(|parent| mem.get(*parent).is_a(Kind::Element));
    let Some(root) = root.and_then(|parent| node::shadow(mem, parent).some()) else {
        return;
    };
    if goes_by_name(mem, root) {
        let slots = [old, new].map(|name| first_slot(store, mem, root, name));
        for (slot, _) in slots.into_iter().flatten() {
            signal(mem, slot);
        }
    }
}

/// HTML §4.12.4 assign ( ...nodes ).
pub fn assign(store: &Store, mem: &mut Mem, slot: Ref<Node>, given: &[Ref<Node>]) {
    let Some(agent) = custom::agent(mem, mem.get(slot).owner()) else {
        return;
    };
    let before = assigned(store, mem, slot);
    let old = std::mem::take(&mut node::slot_mut(mem, slot).manual);
    for i in 0..old.len() {
        let r = node::of_value(old.get(mem, i).expect("inside the list"));
        Agent::set_manual(mem, agent, r, None);
    }
    let mut changed = Vec::new();
    let mut manual: Vec<Value> = Vec::new();
    for r in given {
        if manual.contains(&Value::object(*r)) {
            continue;
        }
        if let Some(other) = Agent::manual(mem, agent, *r) {
            if assigned_slot(store, mem, *r) == Some(other) && !changed.contains(&other) {
                changed.push(other);
            }
            let held = *node::slot_mut(mem, other).manual;
            let left = (0..held.len()).filter_map(|i| held.get(mem, i));
            let left: Vec<Value> = left.filter(|v| *v != Value::object(*r)).collect();
            let left = List::default().extend(mem, left);
            node::slot_mut(mem, other).manual = left;
        }
        Agent::set_manual(mem, agent, *r, Some(slot));
        manual.push(Value::object(*r));
    }
    let manual = List::default().extend(mem, manual);
    node::slot_mut(mem, slot).manual = manual;
    if assigned(store, mem, slot) != before {
        changed.push(slot);
    }
    for slot in changed {
        if tree_of(mem, slot).is_some_and(|root| has(mem, root, flag::MANUAL)) {
            signal(mem, slot);
        }
    }
}
