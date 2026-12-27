//! DOM §4.3 Mutation observers: who hears of a change to a tree, and what it was. The functions that change a tree tell it here, so
//! a script, a parser and a machine of the engine are heard alike. A document whose nodes nobody observes has no `Watch`, and
//! costs a change one look.

use crate::name::QName;
use crate::node::{self, Changes, Node, Tree};
use renderer_content::store::Name;
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
use renderer_js::map::Map;
use renderer_js::object::{ObjectValue, Row, tag};

record! {
    /// What DOM §4.3 gives an agent, of which there is one a window.
    pub struct Watch = 60 {
        /// "Mutation observer microtask queued".
        is_queued: u16,
        /// "Mutation observer counter".
        count: u32,
        /// The path's queue of microtasks, and the job in it that notifies the observers.
        jobs: Ref<Row>,
        job: Value,
        /// Each node's "registered observer list", a `Row` of `Registered`. Residual: it holds a node that nothing else does until
        /// its observer is disconnected. The diff that lets the trace of a world follow keys held weakly frees such a node; until
        /// then a page that observes nodes and drops them grows by them.
        nodes: Ref<Map>,
        /// "Pending mutation observers".
        pending: List<Value>,
    }
}

record! {
    /// DOM §4.3.1 Interface MutationObserver.
    pub struct Observer = 61 {
        /// Whether it is pending.
        is_pending: u16,
        /// "Creation index".
        index: u32,
        pub object: Value,
        pub callback: Value,
        /// "Node list" and "transient node set".
        nodes: List<Value>,
        transient: List<Value>,
        /// "Record queue": a `Row` for each, with `PARTS` parts.
        records: List<Value>,
    }
}

record! {
    /// A "registered observer".
    pub struct Registered = 62 {
        options: u16,
        gap: u32,
        observer: Ref<Observer>,
        /// Of a transient one its "source", else none.
        source: Ref<Registered>,
        /// "attributeFilter", names without a namespace, if the options have it. A transient one has its source's.
        filter: List<Value>,
    }
}

/// The options of a registered observer.
pub mod option {
    pub const CHILDREN: u16 = 1;
    pub const ATTRIBUTES: u16 = 2;
    pub const DATA: u16 = 4;
    pub const SUBTREE: u16 = 8;
    pub const OLD_ATTRIBUTE: u16 = 16;
    pub const OLD_DATA: u16 = 32;
    pub const FILTER: u16 = 64;
}

/// The parts of a mutation record: what is null is a hole, and the nodes are a `Row`.
pub mod part {
    /// The option that asks for its type.
    pub const KIND: u32 = 0;
    pub const TARGET: u32 = 1;
    /// The `QName`.
    pub const NAME: u32 = 2;
    pub const OLD: u32 = 3;
    pub const ADDED: u32 = 4;
    pub const REMOVED: u32 = 5;
    pub const PREVIOUS: u32 = 6;
    pub const NEXT: u32 = 7;
}
pub const PARTS: usize = 8;

fn value<T: ?Sized>(r: Ref<T>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

fn at<T: ?Sized>(v: Value) -> Ref<T> {
    v.as_handle::<{ tag::STATE }, _>()
        .expect("a list of one kind of record")
}

fn cells<T: ?Sized>(mem: &Mem, list: Cells<Value>) -> Vec<Ref<T>> {
    let cells = (0..list.len()).filter_map(|i| list.get(mem, i));
    cells.map(at).collect()
}

/// The observers of the nodes of the document that `r` is in, or none.
pub fn watch(mem: &Mem, r: Ref<Node>) -> Ref<Watch> {
    Changes::watch(mem, mem.get(r).owner())
}

/// "Queue a mutation observer microtask" for a slot that was signaled, if somebody observes: whether it is.
pub fn asks_microtask(mem: &mut Mem, slot: Ref<Node>) -> bool {
    let watch = watch(mem, slot);
    if !watch.is_none() {
        Watch::queue(mem, watch);
    }
    !watch.is_none()
}

/// Whether a change to `r` may have to be told.
pub fn is_on(mem: &Mem, r: Ref<Node>) -> bool {
    !watch(mem, r).is_none()
}

impl Watch {
    /// `job` is what notifies the observers, as a job of the queue.
    pub fn new(mem: &mut Mem, jobs: Ref<Row>, job: Value) -> Ref<Watch> {
        let nodes = Map::new(mem);
        let (r, new) = mem.make::<Watch>(0);
        (new.jobs, new.job, new.nodes) = (jobs, job, nodes);
        r
    }

    /// The "registered observer list" of a node.
    fn of(mem: &Mem, r: Ref<Watch>, node: Ref<Node>) -> Option<Ref<Row>> {
        Map::get(None, mem, mem.get(r).nodes, Value::object(node)).map(|entry| Row::at(entry.value))
    }

    fn list(mem: &Mem, r: Ref<Watch>, node: Ref<Node>) -> Vec<Ref<Registered>> {
        let list = Watch::of(mem, r, node);
        list.map_or(Vec::new(), |list| cells(mem, *mem.get(list).cells))
    }

    fn add(mem: &mut Mem, r: Ref<Watch>, node: Ref<Node>, new: Ref<Registered>) {
        let list = Watch::of(mem, r, node).unwrap_or_else(|| {
            let (list, nodes) = (Row::of(mem, List::default()), mem.get(r).nodes);
            Map::add(
                None,
                mem,
                nodes,
                Value::object(node),
                Row::value(list),
                Value::HOLE,
            );
            list
        });
        Row::push(mem, list, value(new));
    }

    /// Takes from a node's list those that `goes` says.
    fn drop(mem: &mut Mem, r: Ref<Watch>, node: Ref<Node>, goes: impl Fn(&Registered) -> bool) {
        let Some(list) = Watch::of(mem, r, node) else {
            return;
        };
        let mut left = cells::<Registered>(mem, *mem.get(list).cells);
        left.retain(|of| !goes(mem.get(*of)));
        if left.is_empty() {
            let nodes = mem.get(r).nodes;
            let place = Map::find(None, mem, nodes, Value::object(node));
            Map::remove(None, mem, nodes, place.expect("it has a list"));
            return;
        }
        let left = List::default().extend(mem, left.into_iter().map(value));
        mem.edit(list).cells = left;
    }

    /// "Queue a mutation observer microtask".
    fn queue(mem: &mut Mem, r: Ref<Watch>) {
        let (is_queued, jobs, job) = {
            let of = mem.get(r);
            (of.is_queued, of.jobs, of.job)
        };
        if is_queued == 0 {
            mem.edit(r).is_queued = 1;
            Row::push(mem, jobs, job);
        }
    }

    fn pends(mem: &mut Mem, r: Ref<Watch>, observer: Ref<Observer>) {
        if mem.get(observer).is_pending == 0 {
            mem.edit(observer).is_pending = 1;
            let pending = std::mem::take(&mut mem.edit(r).pending).push(mem, value(observer));
            mem.edit(r).pending = pending;
        }
    }

    /// The first steps of "notify mutation observers": the pending ones in the order they were created.
    pub fn take(mem: &mut Mem, r: Ref<Watch>) -> List<Value> {
        let mut list = cells::<Observer>(mem, *mem.get(r).pending);
        list.sort_by_key(|of| mem.get(*of).index);
        let of = mem.edit(r);
        (of.is_queued, of.pending) = (0, List::default());
        for of in &list {
            mem.edit(*of).is_pending = 0;
        }
        List::default().extend(mem, list.into_iter().map(value))
    }
}

impl Observer {
    pub fn new(mem: &mut Mem, watch: Ref<Watch>, callback: Value) -> Ref<Observer> {
        let of = mem.edit(watch);
        of.count += 1;
        let index = of.count;
        let (r, new) = mem.make::<Observer>(0);
        (new.index, new.callback) = (index, callback);
        r
    }

    pub fn at(v: Value) -> Ref<Observer> {
        at(v)
    }

    /// observe(), of options that are checked.
    pub fn observe(
        mem: &mut Mem,
        watch: Ref<Watch>,
        r: Ref<Observer>,
        node: Ref<Node>,
        (options, filter): (u16, List<Value>),
    ) {
        Changes::set_watch(mem, mem.get(node).owner(), watch);
        let mut list = Watch::list(mem, watch, node).into_iter();
        let old = list.find(|of| {
            let of = mem.get(*of);
            of.observer == r && of.source.is_none()
        });
        if let Some(old) = old {
            for node in cells::<Node>(mem, *mem.get(r).transient) {
                Watch::drop(mem, watch, node, |of| of.source == old);
            }
            let of = mem.edit(old);
            (of.options, of.filter) = (options, filter);
            return;
        }
        let (new, of) = mem.make::<Registered>(0);
        (of.options, of.observer, of.filter) = (options, r, filter);
        Watch::add(mem, watch, node, new);
        let nodes = std::mem::take(&mut mem.edit(r).nodes).push(mem, value(node));
        mem.edit(r).nodes = nodes;
    }

    /// "Remove transient registered observers".
    pub fn end_transient(mem: &mut Mem, watch: Ref<Watch>, r: Ref<Observer>) {
        let nodes = cells::<Node>(mem, *mem.get(r).transient);
        mem.edit(r).transient = List::default();
        for node in nodes {
            Watch::drop(mem, watch, node, |of| {
                of.observer == r && !of.source.is_none()
            });
        }
    }

    pub fn disconnect(mem: &mut Mem, watch: Ref<Watch>, r: Ref<Observer>) {
        for node in cells::<Node>(mem, *mem.get(r).nodes) {
            Watch::drop(mem, watch, node, |of| of.observer == r);
        }
        Observer::end_transient(mem, watch, r);
        let of = mem.edit(r);
        (of.nodes, of.records) = (List::default(), List::default());
    }

    /// Takes the record queue, a list of `Row`s.
    pub fn take(mem: &mut Mem, r: Ref<Observer>) -> List<Value> {
        std::mem::take(&mut mem.edit(r).records)
    }
}

/// §4.3.2 "queue a mutation record".
fn queue(mem: &mut Mem, watch: Ref<Watch>, target: Ref<Node>, record: [Value; PARTS]) {
    let kind = record[part::KIND as usize].as_int().expect("an option") as u16;
    let name = record[part::NAME as usize];
    let mut interested: Vec<(Ref<Observer>, bool)> = Vec::new();
    let mut at = target;
    loop {
        for registered in Watch::list(mem, watch, at) {
            let of = mem.get(registered);
            let asks = |option| of.options & option != 0;
            let filter = &of.source.some().map_or(of, |source| mem.get(source)).filter;
            let is_left_out = at != target && !asks(option::SUBTREE)
                || !asks(kind)
                || kind == option::ATTRIBUTES
                    && asks(option::FILTER)
                    && !filter.iter(mem).any(|of| of == name);
            if is_left_out {
                continue;
            }
            let wants_old = match kind {
                option::ATTRIBUTES => asks(option::OLD_ATTRIBUTE),
                option::DATA => asks(option::OLD_DATA),
                _ => false,
            };
            match interested.iter_mut().find(|known| known.0 == of.observer) {
                Some(known) => known.1 |= wants_old,
                None => interested.push((of.observer, wants_old)),
            }
        }
        match mem.get(at).parent().some() {
            Some(parent) => at = parent,
            None => break,
        }
    }
    for (observer, wants_old) in &interested {
        let mut record = record;
        if !wants_old {
            record[part::OLD as usize] = Value::HOLE;
        }
        let record = List::default().extend(mem, record);
        let record = Row::value(Row::of(mem, record));
        let records = std::mem::take(&mut mem.edit(*observer).records).push(mem, record);
        mem.edit(*observer).records = records;
        Watch::pends(mem, watch, *observer);
    }
    if !interested.is_empty() {
        Watch::queue(mem, watch);
    }
}

/// "Queue a tree mutation record": the nodes are `Row`s, or none. Nothing where both are empty.
pub fn tree(
    mem: &mut Mem,
    parent: Ref<Node>,
    [added, removed]: [Ref<Row>; 2],
    [previous, next]: [Ref<Node>; 2],
) {
    let has = |mem: &Mem, r: Ref<Row>| r.some().is_some_and(|r| !mem.get(r).cells.is_empty());
    let watch = watch(mem, parent);
    if watch.is_none() || !has(mem, added) && !has(mem, removed) {
        return;
    }
    let row = |r: Ref<Row>| r.some().map_or(Value::HOLE, Row::value);
    let record = [
        Value::int(i32::from(option::CHILDREN)),
        Value::object(parent),
        Value::HOLE,
        Value::HOLE,
        row(added),
        row(removed),
        node::value(previous),
        node::value(next),
    ];
    queue(mem, watch, parent, record);
}

/// The record of one node that was added to a parent, where it now is.
pub fn added(mem: &mut Mem, parent: Ref<Node>, node: Ref<Node>) {
    if is_on(mem, parent) {
        let of = mem.get(node);
        let around = [of.previous(), of.next()];
        let added = List::default().extend(mem, [Value::object(node)]);
        let added = Row::of(mem, added);
        tree(mem, parent, [added, Ref::NONE], around);
    }
}

/// The record of an attribute or of a data that will change, and what it was, or a hole.
pub fn changes(mem: &mut Mem, r: Ref<Node>, name: Option<QName>, old: Value) {
    let watch = watch(mem, r);
    if watch.is_none() {
        return;
    }
    let mut record = [Value::HOLE; PARTS];
    let kind = name.map_or(option::DATA, |_| option::ATTRIBUTES);
    record[part::KIND as usize] = Value::int(i32::from(kind));
    record[part::TARGET as usize] = Value::object(r);
    record[part::NAME as usize] = name.map_or(Value::HOLE, QName::value);
    record[part::OLD as usize] = old;
    queue(mem, watch, r, record);
}

/// §4.2.3 "remove", the steps for "transient registered observers" of a node that leaves `parent`.
pub fn leaves(mem: &mut Mem, r: Ref<Node>, parent: Ref<Node>) {
    let watch = watch(mem, parent);
    if watch.is_none() {
        return;
    }
    let mut at = Some(parent);
    while let Some(above) = at {
        for registered in Watch::list(mem, watch, above) {
            let of = mem.get(registered);
            let (options, observer) = (of.options, of.observer);
            let source = of.source.some().unwrap_or(registered);
            let is_known = |of: &Ref<Registered>| mem.get(*of).source == source;
            if options & option::SUBTREE == 0 || Watch::list(mem, watch, r).iter().any(is_known) {
                continue;
            }
            let (new, of) = mem.make::<Registered>(0);
            (of.options, of.observer, of.source) = (options, observer, source);
            Watch::add(mem, watch, r, new);
            let nodes = std::mem::take(&mut mem.edit(observer).transient).push(mem, value(r));
            mem.edit(observer).transient = nodes;
            Watch::pends(mem, watch, observer);
            Watch::queue(mem, watch);
        }
        at = mem.get(above).parent().some();
    }
}

/// The name that a filter of attributes has for a local name.
pub fn filter(name: Name) -> Value {
    QName::plain(name).value()
}
