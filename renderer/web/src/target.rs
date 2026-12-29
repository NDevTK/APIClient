//! DOM §2.7 Interface EventTarget and §2.9 Dispatching events. What listens to an object is a list that the object keeps under a
//! name no script can spell; an object without one has no listener.

use crate::abort;
use crate::activation;
use crate::event::{self, ITEM, Occurrence, flag as event_flag};
use crate::event_timing;
use crate::exception;
use crate::frames;
use crate::given::{Given, GivenText};
use crate::handler;
use crate::indexed_db;
use crate::media;
use crate::member::{Built, NEW, does, steps, thread, web};
use crate::module;
use crate::platform;
use crate::rendering;
use crate::sensors;
use crate::tasks;
use crate::tree::PIECE;
use crate::window;
use crate::worker;
use renderer_dom::node::{self, Node};
use renderer_dom::shadow;
use renderer_dom::{Kind, Tree};
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, promise};
use renderer_js::convert::Unary;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Machine, Next, OWN, Step};
use renderer_js::object::{Class, Object, ObjectValue, Row, tag};
use renderer_js::operate;
use renderer_js::realm::{Intrinsic, Realm};
use renderer_js::store::{HIDDEN, Name, Store};
use renderer_js::text;

record! {
    /// DOM §2.7 "event listener list".
    pub struct Listeners = 44 {
        gap: u16,
        gap2: u32,
        /// Handles of `Listener`s, in the order they were added.
        all: List<Value>,
    }
}

record! {
    /// DOM §2.7 "event listener".
    pub struct Listener = 45 {
        pub flags: u16,
        gap: u32,
        /// The type, a name of the store.
        pub kind: Value,
        /// An object; the value of an event handler is a text until it is first asked for (HTML §8.1.8.1 "internal raw uncompiled
        /// handler").
        pub callback: Value,
    }
}

/// What a listener is, a bit each.
pub mod flag {
    pub const CAPTURE: u16 = 1;
    pub const PASSIVE: u16 = 1 << 1;
    pub const ONCE: u16 = 1 << 2;
    pub const REMOVED: u16 = 1 << 3;
    /// HTML §8.1.8.1 Event handlers: it is that of the target's event handler for its type.
    pub const HANDLER: u16 = 1 << 4;
}

/// The members of AddEventListenerOptions, by `convert::fields`' order.
const CAPTURE: u32 = 0;
const ONCE: u32 = 1;
const PASSIVE: u32 = 2;
const SIGNAL: u32 = 3;

pub const MEMBERS: &[Built] = &[
    does(NEW, |call| {
        let r = platform::make(call.interpreter, call.mem, Home::EventTarget, Value::HOLE);
        platform::made(call, r)
    }),
    does("addEventListener", |call| {
        let target = this(call);
        let (callback, options) = (call.given(1), call.given(2));
        let mut flags = 0;
        let (mut passive, mut signal) = (Value::HOLE, Value::HOLE);
        if let Some(captures) = options.as_boolean() {
            flags |= if captures { flag::CAPTURE } else { 0 };
        } else {
            for (field, flag) in [(CAPTURE, flag::CAPTURE), (ONCE, flag::ONCE)] {
                let is_set = call.given_field(2, field) == Value::TRUE;
                flags |= if is_set { flag } else { 0 };
            }
            passive = call.given_field(2, PASSIVE);
            signal = call.given_field(2, SIGNAL);
        }
        if callback == Value::NULL || abort::is_aborted(call.mem, signal) {
            return Ok(Value::UNDEFINED);
        }
        let kind = call.name_of(0);
        let is_passive = match passive.as_boolean() {
            Some(is_passive) => is_passive,
            None => is_passive(call.interpreter, call.mem, kind, target),
        };
        if target == call.interpreter.intrinsic(call.mem, Intrinsic::Global) {
            handler::take_of_body(call.interpreter, call.mem);
        }
        flags |= if is_passive { flag::PASSIVE } else { 0 };
        let list = listeners(call.interpreter, call.mem, target);
        if find(call.mem, list, kind, callback, flags & flag::CAPTURE).is_none() {
            noted(call.interpreter, call.mem, target, kind, is_passive);
            let new = add(call.mem, list, kind, callback, flags);
            abort::removes(call.mem, signal, list, new);
        }
        Ok(Value::UNDEFINED)
    }),
    does("removeEventListener", |call| {
        let target = this(call);
        let options = call.given(2);
        let captures = match options.as_boolean() {
            Some(captures) => captures,
            None => call.given_field(2, CAPTURE) == Value::TRUE,
        };
        let (kind, callback) = (call.name_of(0), call.given(1));
        if let Some(list) = own(call.interpreter, call.mem, target) {
            let capture = if captures { flag::CAPTURE } else { 0 };
            if let Some(found) = find(call.mem, list, kind, callback, capture) {
                remove(call.mem, list, found);
            }
        }
        Ok(Value::UNDEFINED)
    }),
    steps("dispatchEvent", 0, |s| {
        let given = s.given(0).as_object().expect("it was converted");
        let of = event::of(s.mem, given);
        if s.mem.get(of).flags & event_flag::DISPATCHED != 0 {
            let why = "The event is already being dispatched.";
            return exception::next(s, "InvalidStateError", why);
        }
        if s.mem.get(of).flags & event_flag::BARE != 0 {
            let why = "The event provided is uninitialized.";
            return exception::next(s, "InvalidStateError", why);
        }
        s.mem.edit(of).flags &= !event_flag::TRUSTED;
        let (target, dispatch) = (s.at(B), web(s.interpreter.store).dispatch);
        s.run_last(dispatch, [Value::object(given), target, Value::int(0)])
    }),
];

fn this(call: &Call<'_, '_>) -> Ref<Object> {
    let this = call.this.as_object();
    this.expect("`this` is checked before an algorithm runs")
}

/// The list of the object, if it has one.
pub fn own(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
) -> Option<Ref<Listeners>> {
    let name = thread(interpreter).listeners;
    let kept = interpreter.own_name(mem, r, name)?;
    kept.value.as_handle::<{ tag::STATE }, _>()
}

/// HTML §8.1.8.1 "erase all event listeners and handlers".
pub fn erase(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>) {
    if let Some(list) = own(interpreter, mem, r) {
        let old: Vec<Ref<Listener>> = all(mem, list).collect();
        for listener in old {
            remove(mem, list, listener);
        }
    }
}

/// Whether the object has a listener of any event.
pub fn hears(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>) -> bool {
    let list = own(interpreter, mem, r);
    list.is_some_and(|list| all(mem, list).next().is_some())
}

/// Whether the object has a listener of events of the type.
pub fn has(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>, kind: Name) -> bool {
    let list = heard(interpreter, mem, r, kind);
    let kind = Value::name(kind.0);
    list.is_some_and(|list| all(mem, list).any(|r| mem.get(r).kind == kind))
}

/// Whether it has one of events of the type.
pub fn hears_of(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    kind: Name,
) -> bool {
    let list = heard(interpreter, mem, r, kind);
    list.is_some_and(|list| all(mem, list).any(|r| mem.get(r).kind == Value::name(kind.0)))
}

/// The list of an object that hears events of the type, as far as one that has none would not hear them.
pub fn heard(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    kind: Name,
) -> Option<Ref<Listeners>> {
    if r == interpreter.intrinsic(mem, Intrinsic::Global) {
        handler::take_of_body(interpreter, mem);
    }
    let own = own(interpreter, mem, r);
    if own.is_none() && handler::is_in_attribute(interpreter, mem, r, kind) {
        return Some(listeners(interpreter, mem, r));
    }
    own
}

/// The list of the object, which it has from now on.
pub fn listeners(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
) -> Ref<Listeners> {
    if let Some(list) = own(interpreter, mem, r) {
        return list;
    }
    let name = thread(interpreter).listeners;
    let list = mem.make::<Listeners>(0).0;
    let value = Value::handle::<{ tag::STATE }, _>(list);
    interpreter.add_name(mem, r, name, value, HIDDEN);
    handler::take(interpreter, mem, r, list);
    list
}

fn at(v: Value) -> Ref<Listener> {
    v.as_handle::<{ tag::STATE }, _>()
        .expect("a list of listeners")
}

pub fn all(mem: &Mem, list: Ref<Listeners>) -> impl Iterator<Item = Ref<Listener>> + '_ {
    let all = *mem.get(list).all;
    (0..all.len()).filter_map(move |i| all.get(mem, i).map(at))
}

fn find(
    mem: &Mem,
    list: Ref<Listeners>,
    kind: Name,
    callback: Value,
    capture: u16,
) -> Option<Ref<Listener>> {
    all(mem, list).find(|r| {
        let listener = mem.get(*r);
        listener.flags & (flag::CAPTURE | flag::HANDLER) == capture
            && listener.kind == Value::name(kind.0)
            && listener.callback == callback
    })
}

/// Notes for who runs the page that it listens for this. A `message` is one of another page only at the window.
pub fn noted(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    target: Ref<Object>,
    kind: Name,
    is_passive: bool,
) {
    media::heeds(interpreter, mem, target, kind);
    let is_wheel = || {
        ["wheel", "mousewheel"]
            .map(|of| interpreter.store.name(of))
            .contains(&kind)
    };
    if !is_passive && is_wheel() {
        let frames = rendering::of(interpreter, mem);
        mem.edit(frames).heeds_wheels = 1;
    }
    let is_window = target == interpreter.intrinsic(mem, Intrinsic::Global);
    if is_window {
        sensors::heeds(interpreter, mem, target, kind);
    }
    if is_window || kind != interpreter.store.name("message") {
        thread(interpreter).listens.push(kind);
    }
    // There are frames for the iterations of animations where somebody hears of them.
    if kind == interpreter.store.name("animationiteration") {
        rendering::ask(interpreter, mem);
    }
}

pub fn add(
    mem: &mut Mem,
    list: Ref<Listeners>,
    kind: Name,
    callback: Value,
    flags: u16,
) -> Ref<Listener> {
    let (r, new) = mem.make::<Listener>(0);
    (new.flags, new.kind, new.callback) = (flags, Value::name(kind.0), callback);
    let all =
        std::mem::take(&mut mem.edit(list).all).push(mem, Value::handle::<{ tag::STATE }, _>(r));
    mem.edit(list).all = all;
    r
}

/// DOM §2.7 "remove an event listener".
pub fn remove(mem: &mut Mem, list: Ref<Listeners>, r: Ref<Listener>) {
    mem.edit(r).flags |= flag::REMOVED;
    let rest: Vec<Value> = all(mem, list)
        .filter(|of| *of != r)
        .map(Value::handle::<{ tag::STATE }, _>)
        .collect();
    let rest = List::default().extend(mem, rest);
    mem.edit(list).all = rest;
}

/// DOM §2.7 "add an event listener" without options, for cssom-view-1's addListener().
pub fn listen(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    target: Ref<Object>,
    kind: Name,
    callback: Value,
) {
    let list = listeners(interpreter, mem, target);
    if callback != Value::NULL && find(mem, list, kind, callback, 0).is_none() {
        add(mem, list, kind, callback, 0);
    }
}

/// "remove an event listener", for its removeListener().
pub fn unlisten(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    target: Ref<Object>,
    kind: Name,
    callback: Value,
) {
    let Some(list) = own(interpreter, mem, target) else {
        return;
    };
    if let Some(found) = find(mem, list, kind, callback, 0) {
        remove(mem, list, found);
    }
}

/// DOM §2.7 "default passive value".
pub fn is_passive(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    kind: Name,
    target: Ref<Object>,
) -> bool {
    let kind = interpreter.store.text(kind).to_string();
    if !["touchstart", "touchmove", "wheel", "mousewheel"].contains(&kind.as_str()) {
        return false;
    }
    let of = mem.get(target);
    if !of.is_node() {
        return target == interpreter.intrinsic(mem, Intrinsic::Global);
    }
    let document = of.owner();
    let root = node::children(mem, document).find(|r| mem.get(*r).is_a(Kind::Element));
    target == document || Some(target) == root || crate::document::body(mem, document) == target
}

/// The path of the event has these items behind those that it has.
fn lengthens(mem: &mut Mem, event: Ref<Occurrence>, items: Vec<Value>) {
    let path = std::mem::take(&mut mem.edit(event).path).extend(mem, items);
    mem.edit(event).path = path;
}

/// The object an event goes to behind `at`: DOM §2.7 "get the parent", as nodes, documents and shadow roots have it.
fn parent(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    event: Ref<Occurrence>,
    at: Ref<Object>,
) -> Ref<Object> {
    let (of, event) = (mem.get(at), mem.get(event));
    if !of.is_node() {
        let home = platform::interface_of(interpreter.store, mem, at);
        return home.map_or(Ref::NONE, |home| indexed_db::parent(mem, at, home));
    }
    if of.is_a(Kind::Document) {
        let goes = event.kind != Value::name(interpreter.store.name("load").0)
            && at == window::document(interpreter, mem);
        return if goes {
            interpreter.intrinsic(mem, Intrinsic::Global)
        } else {
            Ref::NONE
        };
    }
    if of.is(Class::ShadowRoot) {
        // Who did not begin in this tree goes on: a light child's event leaves the tree of the slot that shows it.
        let first = event.path.get(mem, 0).and_then(ObjectValue::as_object);
        let begins_here = first
            .is_some_and(|first| mem.get(first).is_node() && shadow::root_of(mem, first) == at);
        return if event.flags & event_flag::COMPOSED != 0 || !begins_here {
            of.host()
        } else {
            Ref::NONE
        };
    }
    if !of.is_a(Kind::Attribute)
        && let Some(slot) = shadow::assigned_slot(interpreter.store, mem, at)
    {
        return slot;
    }
    of.parent()
}

/// The root of a node's tree if that is a shadow root, and whether it is closed. Any other object is in none.
fn shade_of(mem: &Mem, r: Ref<Object>) -> Option<(Ref<Node>, bool)> {
    let root = Some(r).filter(|r| mem.get(*r).is_node());
    let root = root.and_then(|r| shadow::tree_of(mem, r))?;
    Some((root, shadow::has(mem, root, shadow::flag::CLOSED)))
}

/// What `dispatch` is asked beside the event and its target, a bit each: that the target a listener sees is the window's document
/// ("legacy target override flag"), and that no script waits below, so that the jobs run behind each callback.
pub const OVERRIDES: i32 = 1;
pub const OUTSIDE: i32 = 2;

/// `dispatches`, which Event Timing §3.1 has timed for an event of the person's.
pub fn dispatch(s: &mut Step<'_, '_>) -> Next {
    let object = s.object(A);
    let is_trusted = s.mem.get(event::of(s.mem, object)).flags & event_flag::TRUSTED != 0;
    if is_trusted && s.stage() == 0 {
        event_timing::begins(s.interpreter, s.mem, object);
    }
    let next = dispatches(s);
    if is_trusted && matches!(next, Next::Return(_)) {
        event_timing::ends(s.interpreter, s.mem, object);
    }
    next
}

/// DOM §2.9 "dispatch" the event in `A` to the target in `B`; `C` has the bits above. Returns whether it was not canceled.
fn dispatches(s: &mut Step<'_, '_>) -> Next {
    const AT: usize = OWN;
    /// How many items of the path had their turn, the way down and the way up in a row.
    const TURN: usize = OWN + 1;
    /// The listeners of an item as they were when its turn came, and how many of them had theirs.
    const LISTENERS: usize = OWN + 2;
    const NEXT: usize = OWN + 3;
    /// HTML §7.2.2 "current event" of the window before the callback that runs.
    const BEFORE: usize = OWN + 4;
    /// What a callback came to.
    const GOT: usize = OWN + 5;
    /// The "activation target", or a hole, and what its "legacy-pre-activation behavior" found.
    const ACTIVE: usize = OWN + 6;
    const FOUND_THERE: usize = OWN + 7;
    /// The target that is seen from where the walk is, and "clearTargets".
    const SEEN: usize = OWN + 8;
    const CLEARS: usize = OWN + 9;

    const WALK: i32 = 1;
    const ITEMS: i32 = 2;
    const CALLBACKS: i32 = 3;
    const COMPILED: i32 = 4;
    const FOUND: i32 = 5;
    const RETURNED: i32 = 6;
    const THREW: i32 = 7;
    const REPORTED: i32 = 8;
    const RESTED: i32 = 9;
    const ACTIVATED: i32 = 10;

    let object = s.object(A);
    let event = event::of(s.mem, object);
    let store: &Store = s.interpreter.store;
    let flags = s.at(C).as_int().expect("what `dispatch` is asked");
    match s.stage() {
        0 => {
            let target = s.at(B);
            let seen = if flags & OVERRIDES != 0 {
                Value::object(window::document(s.interpreter, s.mem))
            } else {
                target
            };
            let of = s.object(B);
            let related = event::related(s.mem, object).map(|(_, _, related)| related);
            let adjusted = related.map(|related| retargeted(s.mem, related, of));
            // From where the target lies nothing went anywhere.
            if adjusted == Some(of) && related != Some(of) {
                s.mem.edit(event).target = seen;
                return s.return_boolean(s.mem.get(event).flags & event_flag::CANCELED == 0);
            }
            let bits = bits_of(s.mem, of, false);
            let path = [
                target,
                seen,
                node::value(adjusted.unwrap_or(Ref::NONE)),
                bits,
            ];
            let path = List::default().extend(s.mem, path);
            let of = s.mem.edit(event);
            of.flags |= event_flag::DISPATCHED;
            of.path = path;
            s.set(SEEN, target);
            let of = s.object(B);
            let is_active = activation::is_active(s.interpreter, s.mem, object, (of, of));
            s.set(ACTIVE, if is_active { target } else { Value::HOLE });
            s.give(AT, target, WALK)
        }
        WALK => {
            let mut at = s.object(AT);
            // They come onto the path behind the piece: `parent` reads where it begins.
            let mut path = Vec::new();
            for _ in 0..PIECE {
                let next = parent(s.interpreter, s.mem, event, at).some();
                let related = event::related(s.mem, object).map(|(_, _, related)| related);
                let related =
                    next.and_then(|next| related.map(|related| retargeted(s.mem, related, next)));
                // Behind the root of the target's tree the host stands for what lies in it, unless what the event is about lies
                // there too.
                let is_root = s.mem.get(at).is(Class::ShadowRoot)
                    && s.at(SEEN).as_object().is_some_and(|seen| {
                        s.mem.get(seen).is_node() && shadow::root_of(s.mem, seen) == at
                    });
                let next = next.filter(|next| !is_root || related != Some(*next));
                let Some(next) = next else {
                    lengthens(s.mem, event, path);
                    let clears = clears(s.mem, *s.mem.get(event).path);
                    s.set(CLEARS, Value::boolean(clears));
                    if let Some(active) = s.at(ACTIVE).as_object() {
                        let found = activation::before(s.interpreter, s.mem, active);
                        s.set(FOUND_THERE, found);
                    }
                    s.set_number(TURN, 0.0);
                    s.set(LISTENERS, Value::HOLE);
                    return s.to(ITEMS);
                };
                let seen = if is_root {
                    s.set(SEEN, Value::object(next));
                    Value::object(next)
                } else {
                    Value::NULL
                };
                let hears = is_root || s.mem.get(event).flags & event_flag::BUBBLES != 0;
                if hears
                    && s.at(ACTIVE) == Value::HOLE
                    && activation::is_active(s.interpreter, s.mem, object, (next, s.object(B)))
                {
                    s.set(ACTIVE, Value::object(next));
                }
                let is_shown = s.mem.get(next).is_node()
                    && s.mem.get(at).is_node()
                    && s.mem.get(at).parent() != next
                    && !s.mem.get(at).is(Class::ShadowRoot);
                let bits = bits_of(s.mem, next, is_shown);
                let related = node::value(related.unwrap_or(Ref::NONE));
                path.extend([Value::object(next), seen, related, bits]);
                at = next;
            }
            lengthens(s.mem, event, path);
            s.work.charge(PIECE as u64);
            s.give(AT, Value::object(at), WALK)
        }
        // "Invoke" with the items whose turn it is, until one has listeners.
        ITEMS => {
            let path = *s.mem.get(event).path;
            let count = path.len() / ITEM;
            let mut turn = s.number(TURN) as u32;
            for _ in 0..PIECE {
                if turn == 2 * count {
                    let clears = s.at(CLEARS) == Value::TRUE;
                    finish(s.mem, object, clears);
                    let is_canceled = s.mem.get(event).flags & event_flag::CANCELED != 0;
                    let active = s.at(ACTIVE);
                    let Some(element) = active.as_object() else {
                        return s.return_boolean(!is_canceled);
                    };
                    let found = s.at(FOUND_THERE);
                    if is_canceled {
                        activation::undo(s.interpreter, s.mem, element, found);
                        return s.return_boolean(false);
                    }
                    let given = [active, Value::object(object), found, s.at(B)];
                    return s.run(web(store).activate, given, GOT, ACTIVATED);
                }
                let is_down = turn < count;
                let item = if is_down {
                    count - 1 - turn
                } else {
                    turn - count
                };
                turn += 1;
                let get = |i| path.get(s.mem, i).expect("an item of the path");
                let (target, mut seen) = (get(item * ITEM), get(item * ITEM + 1));
                let phase = match seen {
                    Value::NULL if is_down => 1,
                    Value::NULL => 3,
                    _ => 2,
                };
                let of = s.mem.get(event);
                if phase == 3 && of.flags & event_flag::BUBBLES == 0 {
                    continue;
                }
                let mut before = item;
                while seen == Value::NULL {
                    before -= 1;
                    seen = get(before * ITEM + 1);
                }
                let is_stopped = of.flags & event_flag::STOPPED != 0;
                let related = get(item * ITEM + 2);
                if related != Value::HOLE
                    && let Some((row, place, _)) = event::related(s.mem, object)
                {
                    let cells = *s.mem.get(row).cells;
                    cells.set(s.mem, place, related);
                }
                let of = s.mem.edit(event);
                (of.phase, of.target) = (phase, seen);
                if is_stopped {
                    continue;
                }
                of.current = target;
                let target = target.as_object().expect("a target is an object");
                let kind = Name(s.mem.get(event).kind.as_name().expect("a type is a name"));
                if let Some(list) = heard(s.interpreter, s.mem, target, kind) {
                    let now: Vec<Value> = all(s.mem, list)
                        .map(Value::handle::<{ tag::STATE }, _>)
                        .collect();
                    if !now.is_empty() {
                        let now = List::default().extend(s.mem, now);
                        let row = Row::of(s.mem, now);
                        s.set(LISTENERS, Row::value(row));
                        s.set_number(NEXT, 0.0);
                        s.set_number(TURN, f64::from(turn));
                        return s.to(CALLBACKS);
                    }
                }
            }
            s.work.charge(PIECE as u64);
            s.set_number(TURN, f64::from(turn));
            Next::More
        }
        // "Inner invoke", up to the next listener that hears the event.
        CALLBACKS => {
            let listeners = *s.mem.get(s.row(LISTENERS)).cells;
            let turn = s.number(TURN) as u32;
            let is_down = turn <= s.mem.get(event).path.len() / ITEM;
            let kind = s.mem.get(event).kind;
            let mut next = s.number(NEXT) as u32;
            for _ in 0..PIECE {
                let Some(v) = listeners.get(s.mem, next) else {
                    return s.to(ITEMS);
                };
                next += 1;
                let r = at(v);
                let listener = s.mem.get(r);
                let (flags, value) = (listener.flags, listener.callback);
                if flags & flag::REMOVED != 0
                    || listener.kind != kind
                    || is_down != (flags & flag::CAPTURE != 0)
                {
                    continue;
                }
                s.set_number(NEXT, f64::from(next));
                if flags & flag::HANDLER != 0 && value.as_object().is_none() {
                    let compile = web(store).compile;
                    let target = s.mem.get(event).current;
                    return s.run(compile, [v, target], GOT, COMPILED);
                }
                return begin(s, event, r, BEFORE, GOT, [FOUND, RETURNED, THREW]);
            }
            s.work.charge(PIECE as u64);
            s.set_number(NEXT, f64::from(next));
            Next::More
        }
        COMPILED => {
            let listeners = *s.mem.get(s.row(LISTENERS)).cells;
            let last = listeners.get(s.mem, s.number(NEXT) as u32 - 1);
            let r = at(last.expect("the listener whose turn it is"));
            if s.mem.get(r).callback.as_object().is_none() {
                return s.to(CALLBACKS);
            }
            begin(s, event, r, BEFORE, GOT, [FOUND, RETURNED, THREW])
        }
        // Web IDL §3.12 Callback interfaces: `handleEvent` was read. One that is no function is a TypeError to report; Chrome 159
        // says nothing of it to the window.
        FOUND => {
            let callee = s.at(GOT);
            if !operate::is_callable(s.mem, callee) {
                // Web IDL §3.12 "call a user object's operation" throws. Chrome 159 keeps that in mind and reports nothing.
                s.catch_no_more();
                s.mem.edit(event).flags |= event_flag::THREW;
                return s.to(if flags & OUTSIDE != 0 {
                    REPORTED
                } else {
                    RESTED
                });
            }
            let listeners = *s.mem.get(s.row(LISTENERS)).cells;
            let last = listeners.get(s.mem, s.number(NEXT) as u32 - 1);
            let this = s
                .mem
                .get(at(last.expect("the listener whose turn it is")))
                .callback;
            s.call(callee, this, &[Value::object(object)], GOT, RETURNED)
        }
        RETURNED => {
            s.catch_no_more();
            let listeners = *s.mem.get(s.row(LISTENERS)).cells;
            let last = listeners.get(s.mem, s.number(NEXT) as u32 - 1);
            let r = at(last.expect("the listener whose turn it is"));
            if s.mem.get(r).flags & flag::HANDLER != 0 {
                handler::returned(s, object, GOT);
            }
            s.to(if flags & OUTSIDE != 0 {
                REPORTED
            } else {
                RESTED
            })
        }
        THREW => {
            let thrown = s.caught();
            s.mem.edit(event).flags |= event_flag::THREW;
            s.run(web(store).report, [thrown], GOT, REPORTED)
        }
        ACTIVATED => s.return_boolean(true),
        REPORTED if flags & OUTSIDE != 0 => s.run(web(store).checkpoint, [], GOT, RESTED),
        _ => {
            let window = window::window(s.interpreter, s.mem);
            s.mem.edit(window).event = s.at(BEFORE);
            let of = s.mem.edit(event);
            of.flags &= !event_flag::PASSIVE;
            let is_stopped = of.flags & event_flag::STOPPED_NOW != 0;
            s.to(if is_stopped { ITEMS } else { CALLBACKS })
        }
    }
}

/// Calls the listener: the stages are those for `handleEvent`, for what is returned and for what is thrown.
fn begin(
    s: &mut Step<'_, '_>,
    event: Ref<Occurrence>,
    r: Ref<Listener>,
    before: usize,
    got: usize,
    [found, returned, threw]: [i32; 3],
) -> Next {
    let target = s.mem.get(event).current;
    let flags = s.mem.get(r).flags;
    if flags & flag::ONCE != 0 {
        let of = target.as_object().expect("a target is an object");
        let list = listeners(s.interpreter, s.mem, of);
        remove(s.mem, list, r);
    }
    let window = window::window(s.interpreter, s.mem);
    let current = s.mem.get(window).event;
    s.set(before, current);
    let of = target.as_object().expect("a target is an object");
    if shade_of(s.mem, of).is_none() {
        s.mem.edit(window).event = s.at(A);
    }
    if flags & flag::PASSIVE != 0 {
        s.mem.edit(event).flags |= event_flag::PASSIVE;
    }
    s.catch_at(threw);
    let callback = s.mem.get(r).callback;
    if flags & flag::HANDLER != 0 {
        // Web IDL §3.12: an object that is no function does nothing, as [LegacyTreatNonObjectAsNull] has it.
        if !operate::is_callable(s.mem, callback) {
            return s.give(got, Value::UNDEFINED, returned);
        }
        let given = handler::arguments(s, s.object(A));
        return s.call(callback, target, &given, got, returned);
    }
    if operate::is_callable(s.mem, callback) {
        let given = s.at(A);
        return s.call(callback, target, &[given], got, returned);
    }
    let name = store_name(s, "handleEvent");
    s.get_name(callback, name, got, found)
}

fn store_name(s: &Step<'_, '_>, name: &str) -> Name {
    s.interpreter.store.name(name)
}

/// DOM §4.8 "retarget", of an object that may be no node against one that may be none.
fn retargeted(mem: &Mem, a: Ref<Object>, b: Ref<Object>) -> Ref<Object> {
    if !mem.get(a).is_node() {
        return a;
    }
    shadow::retarget(mem, a, Some(b).filter(|b| mem.get(*b).is_node()))
}

/// The bits of `event::closed` for an item: `is_shown` says that the item before it is assigned to this slot.
fn bits_of(mem: &Mem, r: Ref<Object>, is_shown: bool) -> Value {
    use crate::event::closed;
    let of = mem.get(r);
    let is_closed = |r: Ref<Object>| shadow::has(mem, r, shadow::flag::CLOSED);
    let is_root = of.is(Class::ShadowRoot) && is_closed(r);
    let is_slot = is_shown && shade_of(mem, r).is_some_and(|(_, closed)| closed);
    let bits = [(is_root, closed::ROOT), (is_slot, closed::SLOT)];
    let bits = bits.into_iter().filter(|of| of.0);
    Value::int(bits.fold(0, |all, of| all | of.1))
}

/// "clearTargets": the last target that is seen, or the related one beside it, lies in a shadow tree.
fn clears(mem: &Mem, path: Cells<Value>) -> bool {
    let get = |i| path.get(mem, i).expect("an item of the path");
    let mut at = path.len() - ITEM;
    while get(at + 1) == Value::NULL {
        at -= ITEM;
    }
    let mut both = [get(at + 1), get(at + 2)].into_iter();
    both.any(|v| v.as_object().is_some_and(|r| shade_of(mem, r).is_some()))
}

/// What "dispatch" does behind the last callback.
fn finish(mem: &mut Mem, object: Ref<Object>, clears: bool) {
    let event = event::of(mem, object);
    if clears && let Some((row, place, _)) = event::related(mem, object) {
        let cells = *mem.get(row).cells;
        cells.set(mem, place, Value::NULL);
    }
    let of = mem.edit(event);
    (of.phase, of.current, of.path) = (0, Value::NULL, List::default());
    let done = event_flag::DISPATCHED | event_flag::STOPPED | event_flag::STOPPED_NOW;
    of.flags &= !done;
    if clears {
        of.target = Value::NULL;
    }
}

/// HTML §8.1.4.6 "report an exception", the one in `A`: `reported` with what is said of it, which is little where the script is of another origin.
///
/// Residual. Not covered: `reportError()` that a script calls whose "muted errors" are true. The next diff builds: the page's own call as an
/// operand of it (`Next::Caller`). Absence shows as: an error of such a script with its message and its place.
pub fn report(s: &mut Step<'_, '_>) -> Next {
    /// What the message says of the value.
    const TEXT: usize = OWN;
    const SAID: i32 = 1;
    const THREW: i32 = 2;
    let error = s.at(A);
    match s.stage() {
        0 => {
            if let Some(known) = exception::show(s, error) {
                let known = text::of_str(s.mem, &known);
                return s.give(TEXT, known, SAID);
            }
            // The message of any other object is its own text.
            s.set(TEXT, error);
            s.catch_at(THREW);
            s.convert(Unary::Text, TEXT, SAID)
        }
        THREW => {
            s.caught();
            let known = text::of_str(s.mem, "[object]");
            s.give(TEXT, known, SAID)
        }
        _ => {
            s.catch_no_more();
            let known = s.at(TEXT);
            let place = s.interpreter.thrown_place(s.mem, error);
            let is_muted = place
                .as_ref()
                .is_some_and(|(_, host)| module::is_muted(s.mem, *host));
            let place = place.filter(|_| !is_muted).map(|(place, _)| place);
            // A text without an address is the document's to Chrome 159, with its own lines.
            let address = match &place {
                None => String::new(),
                Some(place) => match place.address.as_deref() {
                    None | Some("") => {
                        let shown = window::shown(s.interpreter, s.mem);
                        text::whole(s.interpreter.store, s.mem, shown).to_string()
                    }
                    Some(address) => address.to_owned(),
                },
            };
            let place = place.unwrap_or_default();
            let message = match is_muted {
                true => "Script error.".to_owned(),
                false => format!("Uncaught {}", s.show(known)),
            };
            let parts = [
                text::of_str(s.mem, &message),
                text::of_str(s.mem, &address),
                Value::number(place.line.into()),
                Value::number(place.column.into()),
                if is_muted { Value::NULL } else { error },
            ];
            let parts = List::default().extend(s.mem, parts);
            let parts = Row::value(Row::of(s.mem, parts));
            s.run_last(web(s.interpreter.store).reported, [parts, known])
        }
    }
}

/// The same, step 6 on, for an exception of which a `Row` in `A` has the members of its event and `B` the text for who runs the page: an
/// event at the global object, and what no listener of it cancels goes to who made a worker, or is counted.
pub fn reported(s: &mut Step<'_, '_>) -> Next {
    /// What the dispatch gave, and whether a listener of such an event threw this.
    const GOT: usize = OWN;
    const IS_IN_ONE: usize = OWN + 1;
    const TOLD: i32 = 1;
    let window = window::window(s.interpreter, s.mem);
    if s.stage() == 0 {
        let is_in_one = s.mem.get(window).reports != 0;
        s.set(IS_IN_ONE, Value::boolean(is_in_one));
        if is_in_one {
            return s.give(GOT, Value::TRUE, TOLD);
        }
        s.mem.edit(window).reports = 1;
        let of = error_event(s);
        let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
        let given = [of, Value::object(global), Value::int(0)];
        return s.run(web(s.interpreter.store).dispatch, given, GOT, TOLD);
    }
    let is_in_one = s.at(IS_IN_ONE) == Value::TRUE;
    if !is_in_one {
        s.mem.edit(window).reports = 0;
    }
    let is_open = s.at(GOT) == Value::TRUE;
    if let Some(me) = worker::who_tells(s.interpreter, s.mem) {
        let own = is_open.then(|| [s.at(A), s.at(B)]);
        let beside = std::mem::take(&mut s.mem.edit(me).thrown_beside);
        // Chrome 159 tells of what a listener threw behind what it heard of.
        if is_in_one {
            let beside = beside.extend(s.mem, own.into_iter().flatten());
            s.mem.edit(me).thrown_beside = beside;
            return Next::Return(Value::UNDEFINED);
        }
        let all = own.into_iter().flatten().chain(beside.iter(s.mem));
        for [parts, known] in Vec::from_iter(all).as_chunks::<2>().0 {
            worker::fails(s.interpreter, s.mem, Row::at(*parts), *known);
        }
        s.mem.edit(me).throws = 0;
        return Next::Return(Value::UNDEFINED);
    }
    if !is_open {
        return Next::Return(Value::UNDEFINED);
    }
    s.mem.edit(window).thrown += 1;
    let known = s.show(s.at(B));
    print(s, &known);
    Next::Return(Value::UNDEFINED)
}

/// The ErrorEvent with the members that the `Row` in `A` has.
pub fn error_event(s: &mut Step<'_, '_>) -> Value {
    let cells = *s.mem.get(s.row(A)).cells;
    let part = |i| cells.get(s.mem, i).expect("each member");
    let given = [
        ("message", part(0)),
        ("filename", part(1)),
        ("lineno", part(2)),
        ("colno", part(3)),
        ("error", part(4)),
    ];
    let (home, flags) = (Home::ErrorEvent, event_flag::CANCELABLE);
    let made = event::create(s.interpreter, s.mem, home, "error", flags, &given);
    Value::object(made)
}

/// Tells who runs the page what was thrown, and prints it for who asks for that.
pub(crate) fn print(s: &mut Step<'_, '_>, known: &str) {
    thread(s.interpreter).threw.push(known.to_owned());
    if thread(s.interpreter).prints_errors {
        let line = format!("Uncaught {known}");
        s.interpreter.printed.push(line);
    }
}

/// HTML §8.1.7.3 "perform a microtask checkpoint".
pub fn checkpoint(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const THREW: i32 = 1;
    if s.stage() == THREW {
        let thrown = s.caught();
        return s.run(web(s.interpreter.store).report, [thrown], GOT, 0);
    }
    s.catch_at(THREW);
    match s.interpreter.next_job(s.mem) {
        Some(job) => {
            s.expect(GOT, 0);
            Next::Call(Machine::Job, job)
        }
        None => match module::next_import(s.interpreter, s.mem) {
            Some(Some(ends)) => s.run(Machine::EndImport, ends, GOT, 0),
            Some(None) => s.to(0),
            None => {
                let [rejected, handled] = s.interpreter.take_rejected(s.mem);
                for (all, is_late) in [(handled, true), (rejected, false)] {
                    queue_rejections(s, all, is_late);
                }
                indexed_db::cleanup(s.interpreter, s.mem);
                Next::Return(Value::UNDEFINED)
            }
        },
    }
}

/// HTML §8.1.4.7 "notify about rejected promises": a task for each global object, in whose list the promises are.
fn queue_rejections(s: &mut Step<'_, '_>, mut all: Vec<(Ref<Realm>, Value)>, is_late: bool) {
    while let Some((realm, _)) = all.first().copied() {
        let (own, others): (Vec<_>, Vec<_>) = all.into_iter().partition(|of| of.0 == realm);
        all = others;
        let list = List::default().extend(s.mem, own.into_iter().map(|of| of.1));
        let row = Row::of(s.mem, list);
        let given = [Row::value(row), Value::boolean(is_late)];
        frames::within(s.interpreter, s.mem, realm, |interpreter, mem| {
            let rejections = web(interpreter.store).rejections;
            tasks::queue(interpreter, mem, rejections, given);
        });
    }
}

/// HTML §8.1.4.7 "notify about rejected promises", its task: `unhandledrejection` for each promise of the `Row` in `A` that nobody
/// handles by now. `B`: true for `rejectionhandled`, which §8.1.6.4 has for those that somebody handled since.
///
/// Residual: the task of `rejectionhandled` is queued with the checkpoint and not where the handler came, so one task that a script
/// queued in between goes first. Each promise queues its own once the engine has a hook there.
pub fn rejections(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const AT: usize = OWN + 1;
    const TOLD: i32 = 1;
    let (list, is_late) = (*s.mem.get(s.row(A)).cells, s.at(B) == Value::TRUE);
    let at = s.at(AT).as_int().unwrap_or(0) as u32;
    let Some(promise) = list.get(s.mem, at) else {
        return Next::Return(Value::UNDEFINED);
    };
    let r = promise.as_object().expect("a promise");
    if s.stage() == TOLD {
        if s.at(GOT) == Value::TRUE && !is_late {
            let known = exception::show(s, promise::result(s.mem, r));
            let known = known.unwrap_or("[object]".to_owned());
            print(s, &format!("(in promise) {known}"));
            let window = window::window(s.interpreter, s.mem);
            s.mem.edit(window).thrown += 1;
        }
        if promise::is_unhandled(s.mem, r) {
            promise::tell_rejected(s.mem, r);
        }
        return s.give(AT, Value::int(at as i32 + 1), 0);
    }
    // Those of a script whose "muted errors" are true are told to nobody.
    let made_by = s.interpreter.made_by(s.mem, promise::result(s.mem, r));
    let is_muted = made_by.is_some_and(|by| module::is_muted(s.mem, by));
    if is_muted || !is_late && !promise::is_unhandled(s.mem, r) {
        return s.give(AT, Value::int(at as i32 + 1), 0);
    }
    let (kind, flags) = match is_late {
        true => ("rejectionhandled", 0),
        false => ("unhandledrejection", event_flag::CANCELABLE),
    };
    let given = [("promise", promise), ("reason", promise::result(s.mem, r))];
    let home = Home::PromiseRejectionEvent;
    let of = event::create(s.interpreter, s.mem, home, kind, flags, &given);
    let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
    let given = [
        Value::object(of),
        Value::object(global),
        Value::int(OUTSIDE),
    ];
    s.run(web(s.interpreter.store).dispatch, given, GOT, TOLD)
}
