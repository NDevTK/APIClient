//! HTML §4.13 Custom elements: which are defined, what each element is of them, and the reactions that wait. A change to a tree notes
//! here the subtree that went or came (`Walk`), and who runs the page's callbacks, `custom_elements` of the web's, walks it in pieces
//! before any other code runs. A document of whose window no script defined an element costs a change one look. The agent of the window has more that waits for the end of what changes a tree, and
//! keeps it in the same record: the slots that were signaled (`shadow`).
//!
//! Residual: §4.13.1.7 Scoped custom element registries: every element is of the window's registry or of none. The diff that builds
//! `new CustomElementRegistry()` gives an element and a shadow root a registry of their own; until then that constructor throws.
//!
//! Residual: §4.13.8 Element internals. A definition says that its elements are associated with forms, and their form callbacks are
//! read; the diff that builds `attachInternals()` calls them. Until then such an element's value is not in what its form submits.

use crate::attributes::Attributes;
use crate::name::QName;
use crate::node::{self, Node, Tree};
use crate::shadow;
use renderer_content::store::Name;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_js::map::Map;
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::store::Store;

/// The keys of a definition's "lifecycle callbacks", in the order in which `define` reads them.
pub const CALLBACKS: [&str; 9] = [
    "connectedCallback",
    "disconnectedCallback",
    "connectedMoveCallback",
    "adoptedCallback",
    "attributeChangedCallback",
    "formAssociatedCallback",
    "formResetCallback",
    "formDisabledCallback",
    "formStateRestoreCallback",
];

/// The places of those that this file calls.
pub const CONNECTED: usize = 0;
pub const DISCONNECTED: usize = 1;
pub const MOVED: usize = 2;
pub const ADOPTED: usize = 3;
pub const ATTRIBUTE_CHANGED: usize = 4;

record! {
    /// §4.13.4 The CustomElementRegistry interface, the window's.
    pub struct Registry = 91 {
        /// "element definition is running".
        pub is_running: u16,
        /// "throw-on-dynamic-markup-insertion counter" of the window's document.
        pub refuses_markup: u32,
        /// "custom element definition set", by the constructors and by the names.
        constructors: Ref<Map>,
        names: Ref<Map>,
        /// "when-defined promise map".
        pub promises: Ref<Map>,
        /// The agent of the window.
        pub agent: Ref<Agent>,
    }
}

record! {
    /// What waits in a similar-origin window agent for the end of what changes a tree: §4.13.7 "custom element reactions stack", and DOM
    /// §4.2.2.5 "signal slots". An element reacts there wherever it is and whichever window's script changed it.
    pub struct Agent = 99 {
        gap: u16,
        /// How many members with [CEReactions] run: the reactions stack has as many queues.
        depth: u32,
        /// The queues of the stack, one behind the other: each member that runs knows where its own begins.
        queues: List<Value>,
        /// "backup element queue", and whether its microtask is queued: "processing the backup element queue".
        backup: List<Value>,
        is_queued: u32,
        /// How many of `walks` are done.
        walked: u32,
        /// A `Row` for each `Walk`: the root, which it is, two values of its own, and where it stands.
        walks: List<Value>,
        /// The path's queue of microtasks, and the job in it that sees to the backup queue.
        jobs: Ref<Row>,
        job: Value,
        /// How many elements the windows defined.
        count: u32,
        /// Whether something may react: a script asked for a registry, or an element has a shadow root.
        is_on: u32,
        /// The slots that were signaled, and the job that sees to them where nobody observes a node.
        signals: List<Value>,
        signals_job: Value,
        /// DOM §4.2.2.2 "manual slot assignment" of each node that has one.
        manual: Ref<Map>,
    }
}

record! {
    /// §4.13.3 "custom element definition".
    pub struct Definition = 92 {
        pub flags: u16,
        name: u32,
        local: u32,
        gap: u32,
        pub constructor: Value,
        /// "lifecycle callbacks" by their places in `CALLBACKS`, a hole for null.
        pub callbacks: [Value; CALLBACKS.len()],
        /// "observed attributes", as names.
        pub observed: List<Value>,
        /// "construction stack": elements, and holes for the already constructed marker.
        pub building: List<Value>,
    }
}

/// The booleans of a definition.
pub mod flag {
    pub const FORM_ASSOCIATED: u16 = 1;
    pub const NO_INTERNALS: u16 = 2;
    pub const NO_SHADOW: u16 = 4;
}

record! {
    /// What an element is as a custom one: DOM §4.9 "custom element state", "custom element definition" and "is value", and its
    /// "custom element reaction queue". An element that has none is undefined if its name is a custom element's, and else
    /// uncustomized.
    pub struct Custom = 93 {
        state: u16,
        /// How many of `reactions` ran.
        done: u32,
        /// A hole where it has none.
        is: Value,
        definition: Ref<Definition>,
                /// A `Row` for each: of the `Definition` for an upgrade, and for a callback of the function and its arguments.
        reactions: List<Value>,
    }
}

/// DOM §4.9 "custom element state".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
pub enum State {
    /// "undefined", or "uncustomized" where neither its name nor an is value could make it a custom element.
    Plain = 0,
    Failed,
    Precustomized,
    Custom,
}

/// What a walk over a subtree gives its elements to react to.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Walk {
    /// It left a document's tree.
    Left = 0,
    /// It went from the first document to the second.
    Adopted,
    /// It came into a document's tree.
    Entered,
    /// It went to another place of its document's tree without leaving it.
    Moved,
    /// The first value was defined: "upgrade particular elements within a document".
    Defined,
    /// `upgrade()`.
    Upgraded,
    /// It came into the tree of the shadow root that the first value is, or left it: `shadow::slot_moves`.
    SlotsEntered,
    SlotsLeft,
}

/// A reaction taken from an element's queue.
pub enum Reaction {
    Upgrade(Ref<Definition>),
    /// The function, and a `Row` that begins with it and has its arguments behind.
    Callback(Ref<Row>),
}

pub fn value<T: ?Sized>(r: Ref<T>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

pub fn definition_at(v: Value) -> Ref<Definition> {
    let r = v.as_handle::<{ tag::STATE }, Definition>();
    r.expect("a definition")
}

/// The agent that a node is of, if an element was defined there.
pub fn of(mem: &Mem, r: Ref<Node>) -> Option<Ref<Agent>> {
    let agent = agent(mem, mem.get(r).owner())?;
    (mem.get(agent).count != 0).then_some(agent)
}

/// The agent of the window that the document's nodes are of, or none for a document of no window that no such node came to.
pub fn agent(mem: &Mem, document: Ref<Node>) -> Option<Ref<Agent>> {
    let registry = node::customs(mem, document).some()?;
    Some(mem.get(registry).agent)
}

/// §4.13.3 "look up a custom element definition" for an element of a document.
pub fn definition(
    store: &Store,
    mem: &Mem,
    document: Ref<Node>,
    name: QName,
    is: Value,
) -> Option<Ref<Definition>> {
    let name = name.apart(store).0;
    let registry = node::customs(mem, document).some()?;
    if mem.get(mem.get(registry).agent).count == 0
        || !node::has_registry(mem, document)
        || !name.is_html()
    {
        return None;
    }
    let local = name.local_name(store);
    let own = Registry::by_name(store, mem, registry, local);
    let own = own.filter(|of| mem.get(*of).local() == local);
    own.or_else(|| {
        let of = Registry::by_name(store, mem, registry, Name(is.as_name()?))?;
        (mem.get(of).local() == local).then_some(of)
    })
}

impl Definition {
    pub fn new(mem: &mut Mem, name: Name, local: Name, constructor: Value) -> Ref<Definition> {
        let (r, new) = mem.make::<Definition>(0);
        (new.name, new.local, new.constructor) = (name.0, local.0, constructor);
        r
    }

    pub fn name(&self) -> Name {
        Name(self.name)
    }

    /// The name of the elements that it is for: another than its own is that of a customized built-in element.
    pub fn local(&self) -> Name {
        Name(self.local)
    }

    /// The is value that its elements have.
    pub fn is(&self) -> Value {
        if self.name == self.local {
            Value::HOLE
        } else {
            Value::name(self.name)
        }
    }

    fn observes(&self, mem: &Mem, name: Name) -> bool {
        let name = Value::name(name.0);
        (0..self.observed.len()).any(|i| self.observed.get(mem, i) == Some(name))
    }
}

impl Registry {
    pub fn new(mem: &mut Mem, agent: Ref<Agent>) -> Ref<Registry> {
        let maps = [(); 3].map(|()| Map::new(mem));
        let (r, new) = mem.make::<Registry>(0);
        [new.constructors, new.names, new.promises] = maps;
        new.agent = agent;
        r
    }

    pub fn by_name(
        store: &Store,
        mem: &Mem,
        r: Ref<Registry>,
        name: Name,
    ) -> Option<Ref<Definition>> {
        let found = Map::get(store, mem, mem.get(r).names, Value::name(name.0));
        found.map(|entry| definition_at(entry.value))
    }

    pub fn by_constructor(mem: &Mem, r: Ref<Registry>, of: Value) -> Option<Ref<Definition>> {
        let found = Map::get(None, mem, mem.get(r).constructors, of);
        found.map(|entry| definition_at(entry.value))
    }

    pub fn add(store: &Store, mem: &mut Mem, r: Ref<Registry>, new: Ref<Definition>) {
        let (names, constructors) = (mem.get(r).names, mem.get(r).constructors);
        let (name, constructor) = (mem.get(new).name, mem.get(new).constructor);
        let of = value(new);
        Map::add(store, mem, names, Value::name(name), of, Value::HOLE);
        Map::add(None, mem, constructors, constructor, of, Value::HOLE);
        let agent = mem.get(r).agent;
        mem.edit(agent).count += 1;
    }
}

impl Agent {
    /// The two are what sees to the backup queue and to the slots that were signaled, as jobs of the queue.
    pub fn new(mem: &mut Mem, jobs: Ref<Row>, [job, signals_job]: [Value; 2]) -> Ref<Agent> {
        let (r, new) = mem.make::<Agent>(0);
        (new.jobs, new.job, new.signals_job) = (jobs, job, signals_job);
        r
    }

    /// From here on something may react.
    pub fn begins(mem: &mut Mem, r: Ref<Agent>) {
        if mem.get(r).is_on == 0 {
            mem.edit(r).is_on = 1;
        }
    }

    pub fn is_on(&self) -> bool {
        self.is_on != 0
    }

    pub(crate) fn signal(mem: &mut Mem, r: Ref<Agent>, slot: Ref<Node>) {
        let signals = std::mem::take(&mut mem.edit(r).signals).push(mem, Value::object(slot));
        mem.edit(r).signals = signals;
    }

    /// The microtask for the first slot that was signaled.
    pub(crate) fn asks_microtask(mem: &mut Mem, r: Ref<Agent>) {
        let of = mem.get(r);
        let (jobs, job) = (of.jobs, of.signals_job);
        if of.signals.len() == 1 {
            Row::push(mem, jobs, job);
        }
    }

    pub(crate) fn take_signals(mem: &mut Mem, r: Ref<Agent>) -> List<Value> {
        std::mem::take(&mut mem.edit(r).signals)
    }

    /// The slot that `assign()` gave a node to, or none.
    pub(crate) fn manual(mem: &Mem, r: Ref<Agent>, node: Ref<Node>) -> Option<Ref<Node>> {
        let map = mem.get(r).manual.some()?;
        let found = Map::get(None, mem, map, Value::object(node));
        found.map(|entry| node::of_value(entry.value))
    }

    pub(crate) fn set_manual(
        mem: &mut Mem,
        r: Ref<Agent>,
        node: Ref<Node>,
        slot: Option<Ref<Node>>,
    ) {
        let map = mem.get(r).manual.some().unwrap_or_else(|| {
            let new = Map::new(mem);
            mem.edit(r).manual = new;
            new
        });
        let key = Value::object(node);
        if let Some(place) = Map::find(None, mem, map, key) {
            Map::remove(None, mem, map, place);
        }
        if let Some(slot) = slot {
            Map::add(None, mem, map, key, Value::object(slot), Value::HOLE);
        }
    }

    /// "Push a new element queue onto the reactions stack": where it begins, which `take` asks for.
    pub fn push(mem: &mut Mem, r: Ref<Agent>) -> u32 {
        let of = mem.edit(r);
        of.depth += 1;
        of.queues.len()
    }

    /// Whether the queue that begins there has nothing, and nothing is to be walked.
    pub fn is_idle(&self, from: u32) -> bool {
        self.queues.len() == from && self.walks.is_empty()
    }

    pub fn has_walks(&self) -> bool {
        !self.walks.is_empty()
    }

    /// "Pop the element queue from the reactions stack".
    pub fn pop(mem: &mut Mem, r: Ref<Agent>, from: u32) -> List<Value> {
        let all = *mem.get(r).queues;
        debug_assert!(
            mem.get(r).depth > 0 && from <= all.len(),
            "a queue of the stack begins at {from} of {}",
            all.len()
        );
        let own = (from..all.len()).filter_map(|i| all.get(mem, i));
        let own: Vec<Value> = own.collect();
        let left = std::mem::take(&mut mem.edit(r).queues).cut(mem, from);
        let of = mem.edit(r);
        of.depth -= 1;
        of.queues = left;
        List::default().extend(mem, own)
    }

    /// Empties the reactions stack, whose members were ended where they stood. What their elements would react to is lost with them.
    pub fn abandon(mem: &mut Mem, r: Ref<Agent>) {
        let of = mem.edit(r);
        (of.depth, of.queues, of.walks, of.walked) = (0, List::default(), List::default(), 0);
    }

    /// The backup queue, for its microtask. Whoever comes meanwhile queues no other.
    pub fn take_backup(mem: &mut Mem, r: Ref<Agent>) -> List<Value> {
        std::mem::take(&mut mem.edit(r).backup)
    }

    pub fn backup_is_done(mem: &mut Mem, r: Ref<Agent>) {
        mem.edit(r).is_queued = 0;
    }

    /// The microtask of the backup queue, unless one is to come.
    fn queue(mem: &mut Mem, r: Ref<Agent>) {
        let of = mem.get(r);
        let (is_queued, jobs, job) = (of.is_queued, of.jobs, of.job);
        if is_queued == 0 {
            mem.edit(r).is_queued = 1;
            Row::push(mem, jobs, job);
        }
    }

    /// "Enqueue an element on the appropriate element queue".
    fn enqueue(mem: &mut Mem, r: Ref<Agent>, element: Ref<Node>) {
        let of = Value::object(element);
        if mem.get(r).depth == 0 {
            let backup = std::mem::take(&mut mem.edit(r).backup).push(mem, of);
            mem.edit(r).backup = backup;
            Agent::queue(mem, r);
        } else {
            let queues = std::mem::take(&mut mem.edit(r).queues).push(mem, of);
            mem.edit(r).queues = queues;
        }
    }

    /// Notes a subtree to be walked before other code runs.
    pub fn walk(mem: &mut Mem, r: Ref<Agent>, root: Ref<Node>, walk: Walk, with: [Value; 2]) {
        let root = Value::object(root);
        let cells = [root, Value::int(walk as i32), with[0], with[1], root];
        let cells = List::default().extend(mem, cells);
        let row = Row::value(Row::of(mem, cells));
        let walks = std::mem::take(&mut mem.edit(r).walks).push(mem, row);
        mem.edit(r).walks = walks;
        if mem.get(r).depth == 0 {
            Agent::queue(mem, r);
        }
    }

    /// A piece of the walks that are to be done, over so many nodes. Whether all are.
    pub fn go_on(store: &Store, mem: &mut Mem, r: Ref<Agent>, nodes: usize) -> bool {
        const AT: u32 = 4;
        let (walks, mut place) = (*mem.get(r).walks, mem.get(r).walked);
        let Some(mut now) = walks.get(mem, place) else {
            return true;
        };
        for _ in 0..nodes {
            let cells = *mem.get(Row::at(now)).cells;
            let [root, walk, one, two, at] =
                [0, 1, 2, 3, AT].map(|i| cells.get(mem, i).expect("five values"));
            let (root, at) = (node::of_value(root), node::of_value(at));
            let is = |of: Walk| walk == Value::int(of as i32);
            if is(Walk::SlotsEntered) || is(Walk::SlotsLeft) {
                if shadow::is_slot(mem.get(at)) {
                    let root = node::of_value(one);
                    shadow::slot_moves(store, mem, at, root, is(Walk::SlotsEntered));
                }
            } else if mem.get(at).is_a(node::Kind::Element) {
                let state = state(mem, at);
                if is(Walk::Defined) {
                    let new = definition_at(one);
                    if state == State::Plain && is_candidate(store, mem, at, new) {
                        upgrades(mem, r, at, new);
                    }
                } else if state != State::Custom {
                    if is(Walk::Entered) || is(Walk::Upgraded) {
                        try_upgrade(store, mem, r, at);
                    }
                } else if is(Walk::Left) {
                    calls(mem, r, at, DISCONNECTED, &[]);
                } else if is(Walk::Entered) {
                    calls(mem, r, at, CONNECTED, &[]);
                } else if is(Walk::Moved) {
                    if has(mem, at, MOVED) {
                        calls(mem, r, at, MOVED, &[]);
                    } else {
                        calls(mem, r, at, DISCONNECTED, &[]);
                        calls(mem, r, at, CONNECTED, &[]);
                    }
                } else if is(Walk::Adopted) {
                    calls(mem, r, at, ADOPTED, &[one, two]);
                }
            }
            let next = if is(Walk::Adopted) {
                node::inclusive_after(mem, root, at)
            } else if is(Walk::SlotsEntered) || is(Walk::SlotsLeft) {
                node::after(mem, root, at).map(|found| found.0)
            } else {
                node::composed_after(mem, root, at)
            };
            if let Some(next) = next {
                cells.set(mem, AT, Value::object(next));
                continue;
            }
            place += 1;
            mem.edit(r).walked = place;
            match walks.get(mem, place) {
                Some(next) => now = next,
                None => {
                    let of = mem.edit(r);
                    (of.walks, of.walked) = (List::default(), 0);
                    return true;
                }
            }
        }
        false
    }
}

/// Whether an element is one that a new definition is for.
fn is_candidate(store: &Store, mem: &Mem, r: Ref<Node>, new: Ref<Definition>) -> bool {
    let (name, of) = (mem.get(r).name(), mem.get(new));
    let is_named = name.is_html() && name.local_name(store) == of.local();
    is_named && (of.name == of.local || is(mem, r) == of.is())
}

/// §4.13.5 "try to upgrade" an element.
fn try_upgrade(store: &Store, mem: &mut Mem, r: Ref<Agent>, element: Ref<Node>) {
    let (name, document) = (mem.get(element).name(), mem.get(element).owner());
    if let Some(found) = definition(store, mem, document, name, is(mem, element)) {
        upgrades(mem, r, element, found);
    }
}

/// "Enqueue a custom element upgrade reaction".
pub fn upgrades(mem: &mut Mem, r: Ref<Agent>, element: Ref<Node>, of: Ref<Definition>) {
    let row = List::default().extend(mem, [value(of)]);
    let row = Row::value(Row::of(mem, row));
    push(mem, r, element, row);
}

/// Whether the element's definition has the callback.
fn has(mem: &Mem, element: Ref<Node>, which: usize) -> bool {
    let of = node::custom(mem, element).and_then(|custom| custom.definition.some());
    of.is_some_and(|of| mem.get(of).callbacks[which] != Value::HOLE)
}

/// "Enqueue a custom element callback reaction", of the callback at a place of `CALLBACKS`.
pub fn calls(mem: &mut Mem, r: Ref<Agent>, element: Ref<Node>, which: usize, given: &[Value]) {
    let of = node::custom(mem, element).and_then(|custom| custom.definition.some());
    let callback = mem.get(of.expect("a custom element has its definition"));
    let callback = callback.callbacks[which];
    if callback == Value::HOLE {
        return;
    }
    let cells = std::iter::once(callback).chain(given.iter().copied());
    let cells = List::default().extend(mem, cells);
    let row = Row::value(Row::of(mem, cells));
    push(mem, r, element, row);
}

fn push(mem: &mut Mem, r: Ref<Agent>, element: Ref<Node>, reaction: Value) {
    let reactions = std::mem::take(&mut node::custom_mut(mem, element).reactions);
    let reactions = reactions.push(mem, reaction);
    node::custom_mut(mem, element).reactions = reactions;
    Agent::enqueue(mem, r, element);
}

/// The first reaction of an element's queue, which it leaves.
pub fn take_reaction(mem: &mut Mem, element: Ref<Node>) -> Option<Reaction> {
    let of = node::custom(mem, element)?;
    let (reactions, done) = (*of.reactions, of.done);
    let next = reactions.get(mem, done)?;
    reactions.set(mem, done, Value::HOLE);
    let is_last = done + 1 == reactions.len();
    let of = node::custom_mut(mem, element);
    if is_last {
        (of.reactions, of.done) = (List::default(), 0);
    } else {
        of.done = done + 1;
    }
    let row = Row::at(next);
    let first = mem.get(row).cells.get(mem, 0);
    let first = first.expect("a function or a definition");
    Some(if first.as_object().is_some() {
        Reaction::Callback(row)
    } else {
        Reaction::Upgrade(definition_at(first))
    })
}

pub fn state(mem: &Mem, r: Ref<Node>) -> State {
    let all = [
        State::Plain,
        State::Failed,
        State::Precustomized,
        State::Custom,
    ];
    all[node::custom(mem, r).map_or(0, |of| of.state) as usize]
}

/// The element's state, and with it its definition, or none.
pub fn set_state(mem: &mut Mem, r: Ref<Node>, state: State, definition: Ref<Definition>) {
    let of = node::custom_mut(mem, r);
    (of.state, of.definition) = (state as u16, definition);
    node::Changes::note(mem, r);
}

/// "Empty element's custom element reaction queue".
pub fn forget_reactions(mem: &mut Mem, r: Ref<Node>) {
    let of = node::custom_mut(mem, r);
    (of.reactions, of.done) = (List::default(), 0);
}

/// DOM §4.9 "is value", a hole for null.
pub fn is(mem: &Mem, r: Ref<Node>) -> Value {
    node::custom(mem, r).map_or(Value::HOLE, |of| of.is)
}

pub fn set_is(mem: &mut Mem, r: Ref<Node>, is: Value) {
    node::custom_mut(mem, r).is = is;
}

/// DOM §4.9 "handle attribute changes" of a custom element: a value that is not there is null.
pub fn attribute_changed(
    store: &Store,
    mem: &mut Mem,
    r: Ref<Agent>,
    element: Ref<Node>,
    name: QName,
    [old, new]: [Value; 2],
) {
    let of = node::custom(mem, element).and_then(|custom| custom.definition.some());
    let of = of.expect("a custom element has its definition");
    let local = name.local_name(store);
    if !mem.get(of).observes(mem, local) {
        return;
    }
    let uri = name.uri(store).map(|uri| store.intern(uri));
    let uri = uri.map_or(Value::NULL, |uri| Value::name(uri.0));
    let given = [Value::name(local.0), old, new, uri];
    calls(mem, r, element, ATTRIBUTE_CHANGED, &given);
}

/// "Enqueue a custom element callback reaction" for each attribute that an element has.
pub fn attributes_stand(store: &Store, mem: &mut Mem, r: Ref<Agent>, element: Ref<Node>) {
    let all = node::attributes(mem, element);
    for i in 0..Attributes::len(mem, all) {
        let (name, value) = Attributes::get(mem, all, i).expect("inside the list");
        attribute_changed(store, mem, r, element, name, [Value::NULL, value]);
    }
}
