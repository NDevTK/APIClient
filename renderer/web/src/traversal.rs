//! DOM §6 Traversal: NodeIterator, TreeWalker and NodeFilter. A filter is the page's code, so a walk is a machine that rests at each
//! node it asks about.

use crate::exception;
use crate::given::Given;
use crate::member::{Built, attribute, does, steps};
use crate::platform;
use renderer_dom::node::{self, Node};
use renderer_dom::{Tree, iterators};
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::convert::Unary;
use renderer_js::machine::{B, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::operate;

/// The cells of either's `Row`: what it was made with, and whether its filter runs.
const ROOT: u32 = iterators::ROOT;
const SHOWS: u32 = 1;
const FILTER: u32 = 2;
const IS_ACTIVE: u32 = 3;
/// A walker's "current", or an iterator's "reference", and whether the pointer is before that.
const AT: u32 = iterators::REFERENCE;
const IS_BEFORE: u32 = iterators::IS_BEFORE;

fn cells(mem: &Mem, r: Ref<Object>) -> Cells<Value> {
    *mem.get(Row::at(platform::state(mem, r))).cells
}

fn cell(mem: &Mem, r: Ref<Object>, i: u32) -> Value {
    cells(mem, r).get(mem, i).expect("each of its cells")
}

fn get(call: &mut Call<'_, '_>, i: u32) -> Result<Value, Stop> {
    Ok(cell(call.mem, call.this_node(), i))
}

fn make(call: &mut Call<'_, '_>, home: Home) -> Result<Value, Stop> {
    let [root, shows, filter] = [0, 1, 2].map(|i| call.given(i));
    let of = [root, shows, filter, Value::FALSE, root, Value::TRUE];
    let of = List::default().extend(call.mem, of);
    let of = Row::value(Row::of(call.mem, of));
    let made = Value::object(platform::make(call.interpreter, call.mem, home, of));
    if home == Home::NodeIterator {
        iterators::add(call.mem, Row::at(of));
    }
    Ok(made)
}

/// The members of a document.
pub const DOCUMENT: &[Built] = &[
    does("createNodeIterator", |call| make(call, Home::NodeIterator)),
    does("createTreeWalker", |call| make(call, Home::TreeWalker)),
];

pub const ITERATOR: &[Built] = &[
    does("root", |call| get(call, ROOT)),
    does("referenceNode", |call| get(call, AT)),
    does("pointerBeforeReferenceNode", |call| get(call, IS_BEFORE)),
    does("whatToShow", |call| get(call, SHOWS)),
    does("filter", |call| get(call, FILTER)),
    steps("nextNode", 4, |s| walk(s, How::Iterates(true))),
    steps("previousNode", 4, |s| walk(s, How::Iterates(false))),
    does("detach", |_| Ok(Value::UNDEFINED)),
];

pub const WALKER: &[Built] = &[
    does("root", |call| get(call, ROOT)),
    does("whatToShow", |call| get(call, SHOWS)),
    does("filter", |call| get(call, FILTER)),
    attribute(
        "currentNode",
        |call| get(call, AT),
        |call| {
            let (of, node) = (cells(call.mem, call.this_node()), call.given(0));
            of.set(call.mem, AT, node);
            Ok(Value::UNDEFINED)
        },
    ),
    steps("parentNode", 4, |s| walk(s, How::Parent)),
    steps("firstChild", 4, |s| walk(s, How::Child(true))),
    steps("lastChild", 4, |s| walk(s, How::Child(false))),
    steps("nextSibling", 4, |s| walk(s, How::Sibling(true))),
    steps("previousSibling", 4, |s| walk(s, How::Sibling(false))),
    steps("nextNode", 4, |s| walk(s, How::Next)),
    steps("previousNode", 4, |s| walk(s, How::Previous)),
];

/// Which way a walk goes; `true` is towards the end.
#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    Iterates(bool),
    Parent,
    Child(bool),
    Sibling(bool),
    Next,
    Previous,
}

/// What a filter says of a node.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Said {
    Accept,
    Reject,
    Skip,
}

/// How a walk goes on: it asks about a node, in a state that `advance` gets back with the answer, or it ended.
enum Go {
    Ask(Ref<Node>, i32),
    Found(Ref<Node>),
    Nothing,
}

/// The states of a walk. In `Up` it asked about an ancestor, in `Down` about any other node.
const DOWN: i32 = 1;
const UP: i32 = 2;

struct Walk<'a> {
    mem: &'a Mem,
    root: Ref<Node>,
    from: Ref<Node>,
    how: How,
}

impl Walk<'_> {
    fn child(&self, at: Ref<Node>, first: bool) -> Option<Ref<Node>> {
        let node = self.mem.get(at);
        if first { node.first() } else { node.last() }.some()
    }

    fn beside(&self, at: Ref<Node>, next: bool) -> Option<Ref<Node>> {
        let node = self.mem.get(at);
        if next { node.next() } else { node.previous() }.some()
    }

    /// The first step of a walk.
    fn begin(&self) -> Go {
        match self.how {
            How::Iterates(_) => unreachable!("an iterator goes its own way"),
            How::Parent => self.up(self.from),
            How::Child(first) => match self.child(self.from, first) {
                Some(child) => Go::Ask(child, DOWN),
                None => Go::Nothing,
            },
            How::Sibling(_) if self.from == self.root => Go::Nothing,
            How::Sibling(next) => self.sibling(self.from, next),
            How::Next => self.next(self.from, Said::Skip),
            How::Previous => self.previous(self.from),
        }
    }

    /// The step behind what the filter said of `at`, which is an `Accept` only on the way to the node before and in the state `UP` of a
    /// sibling.
    fn advance(&self, at: Ref<Node>, state: i32, said: Said) -> Go {
        match self.how {
            How::Iterates(_) => unreachable!("an iterator goes its own way"),
            How::Parent => self.up(at),
            How::Child(first) => {
                if said == Said::Skip
                    && let Some(child) = self.child(at, first)
                {
                    return Go::Ask(child, DOWN);
                }
                let mut at = at;
                loop {
                    if let Some(sibling) = self.beside(at, first) {
                        return Go::Ask(sibling, DOWN);
                    }
                    match self.mem.get(at).parent().some() {
                        Some(parent) if parent != self.root && parent != self.from => at = parent,
                        _ => return Go::Nothing,
                    }
                }
            }
            How::Sibling(_) if state == UP && said == Said::Accept => Go::Nothing,
            How::Sibling(next) => {
                if state == DOWN
                    && said == Said::Skip
                    && let Some(child) = self.child(at, next)
                {
                    return Go::Ask(child, DOWN);
                }
                self.sibling(at, next)
            }
            How::Next => self.next(at, said),
            How::Previous => {
                // What is before a node is the last thing in its sibling, whatever that itself is.
                if state == DOWN
                    && said != Said::Reject
                    && let Some(child) = self.child(at, false)
                {
                    return Go::Ask(child, DOWN);
                }
                if said == Said::Accept {
                    return Go::Found(at);
                }
                self.previous(at)
            }
        }
    }

    fn up(&self, at: Ref<Node>) -> Go {
        match self.mem.get(at).parent().some() {
            Some(parent) if at != self.root => Go::Ask(parent, UP),
            _ => Go::Nothing,
        }
    }

    fn sibling(&self, at: Ref<Node>, next: bool) -> Go {
        if let Some(sibling) = self.beside(at, next) {
            return Go::Ask(sibling, DOWN);
        }
        match self.mem.get(at).parent().some() {
            Some(parent) if parent != self.root => Go::Ask(parent, UP),
            _ => Go::Nothing,
        }
    }

    fn next(&self, at: Ref<Node>, said: Said) -> Go {
        if said != Said::Reject
            && let Some(child) = self.child(at, true)
        {
            return Go::Ask(child, DOWN);
        }
        let mut at = Some(at);
        while let Some(above) = at.filter(|at| *at != self.root) {
            if let Some(sibling) = self.beside(above, true) {
                return Go::Ask(sibling, DOWN);
            }
            at = self.mem.get(above).parent().some();
        }
        Go::Nothing
    }

    fn previous(&self, at: Ref<Node>) -> Go {
        if at == self.root {
            return Go::Nothing;
        }
        match self.beside(at, false) {
            Some(sibling) => Go::Ask(sibling, DOWN),
            None => self.up(at),
        }
    }
}

/// Nodes a step looks at.
const PIECE: usize = 256;

/// "Traverse" and its like, with "filter" at each node.
fn walk(s: &mut Step<'_, '_>, how: How) -> Next {
    /// The node that is asked about, the state of the walk, and what the filter gave.
    const NODE: usize = OWN;
    const STATE: usize = OWN + 1;
    const SAID: usize = OWN + 2;
    const ACCEPTS: usize = OWN + 3;
    const ASKS: i32 = 1;
    const READ: i32 = 2;
    const CALLED: i32 = 3;
    const KNOWN: i32 = 4;
    const THREW: i32 = 5;
    let this = s.object(B);
    let of = |s: &Step<'_, '_>, i| cell(s.mem, this, i);
    let mut said = None;
    match s.stage() {
        0 => {}
        ASKS => said = Some(Said::Skip),
        READ => {
            let accepts = s.at(ACCEPTS);
            if !operate::is_callable(s.mem, accepts) {
                s.catch_no_more();
                cells(s.mem, this).set(s.mem, IS_ACTIVE, Value::FALSE);
                let store = s.interpreter.store;
                let web = crate::member::web(store);
                let context = web.context_of(store, s.mem, s.object(renderer_js::machine::A));
                let why = "Failed to execute 'acceptNode' on 'NodeFilter': The provided callback is not callable.";
                return s.type_error(&web.refusal(context, why));
            }
            let (filter, node) = (of(s, FILTER), s.at(NODE));
            return s.call(accepts, filter, &[node], SAID, CALLED);
        }
        CALLED => return s.convert(Unary::Number, SAID, KNOWN),
        KNOWN => {
            s.catch_no_more();
            cells(s.mem, this).set(s.mem, IS_ACTIVE, Value::FALSE);
            let number = s.at(SAID).as_number().expect("converted to a number");
            // Web IDL §3.2.4.4 unsigned short.
            let number = if number.is_finite() {
                number.trunc().rem_euclid(65536.0)
            } else {
                0.0
            };
            said = Some(match number as u32 {
                1 => Said::Accept,
                2 => Said::Reject,
                _ => Said::Skip,
            });
        }
        _ => {
            let thrown = s.caught();
            cells(s.mem, this).set(s.mem, IS_ACTIVE, Value::FALSE);
            return Next::Throw(thrown);
        }
    }
    let (root, from) = (node::of_value(of(s, ROOT)), node::of_value(of(s, AT)));
    let (shows, filter) = (
        of(s, SHOWS).as_number().expect("a number") as u32,
        of(s, FILTER),
    );
    let mut at = node::of_value(s.at(NODE));
    let mut state = s.at(STATE).as_int().unwrap_or(0);
    for _ in 0..PIECE {
        let go = match (how, said) {
            (How::Iterates(ahead), said) => {
                // The state is whether the pointer is before the node.
                let (node, before) = match said {
                    None => (from, of(s, IS_BEFORE) == Value::TRUE),
                    Some(_) => (at, state == 1),
                };
                if said == Some(Said::Accept) {
                    let cells = cells(s.mem, this);
                    cells.set(s.mem, IS_BEFORE, Value::boolean(before));
                    Go::Found(node)
                } else if before == ahead {
                    Go::Ask(node, i32::from(!ahead))
                } else {
                    let next = if ahead {
                        node::after(s.mem, root, node).map(|found| found.0)
                    } else {
                        node::before(s.mem, root, node)
                    };
                    next.map_or(Go::Nothing, |next| Go::Ask(next, i32::from(!ahead)))
                }
            }
            (_, None) => Walk {
                mem: s.mem,
                root,
                from,
                how,
            }
            .begin(),
            (How::Sibling(_), Some(said)) if state == UP => Walk {
                mem: s.mem,
                root,
                from,
                how,
            }
            .advance(at, state, said),
            (How::Previous, Some(said)) => Walk {
                mem: s.mem,
                root,
                from,
                how,
            }
            .advance(at, state, said),
            (_, Some(Said::Accept)) => Go::Found(at),
            (_, Some(said)) => Walk {
                mem: s.mem,
                root,
                from,
                how,
            }
            .advance(at, state, said),
        };
        match go {
            Go::Nothing => return Next::Return(Value::NULL),
            Go::Found(found) => {
                cells(s.mem, this).set(s.mem, AT, Value::object(found));
                return Next::Return(Value::object(found));
            }
            Go::Ask(next, then) => (at, state) = (next, then),
        }
        // "Filter": the kinds that are shown, by the bit before their number.
        if of(s, IS_ACTIVE) == Value::TRUE {
            let why = "Filter function can't be recursive";
            return exception::next(s, "InvalidStateError", why);
        }
        if shows >> (s.mem.get(at).kind() as u32 - 1) & 1 == 0 {
            said = Some(Said::Skip);
            continue;
        }
        if filter == Value::NULL {
            said = Some(Said::Accept);
            continue;
        }
        s.set(NODE, Value::object(at));
        s.set(STATE, Value::int(state));
        cells(s.mem, this).set(s.mem, IS_ACTIVE, Value::TRUE);
        s.catch_at(THREW);
        if operate::is_callable(s.mem, filter) {
            return s.call(filter, Value::UNDEFINED, &[Value::object(at)], SAID, CALLED);
        }
        let name = s.interpreter.store.name("acceptNode");
        return s.get_name(filter, name, ACCEPTS, READ);
    }
    s.work.charge(PIECE as u64);
    debug_assert!(
        said == Some(Said::Skip),
        "a walk rests behind a node that is not shown"
    );
    s.set(NODE, Value::object(at));
    s.give(STATE, Value::int(state), ASKS)
}
