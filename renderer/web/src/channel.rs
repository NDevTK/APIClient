//! HTML §9.3 Cross-document messaging of a window to itself, §9.4 Channel messaging, and structuredClone().

use crate::canvas;
use crate::clone;
use crate::event;
use crate::exception;
use crate::given::Given;
use crate::handler;
use crate::member::{Act, Built, NEW, does, steps, web};
use crate::platform;
use crate::target::OUTSIDE;
use crate::tasks;
use crate::window;
use crate::worker;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::builtins::buffer::buffer_of;
use renderer_js::bytes::Bytes;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, E, Machine, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::realm::{Intrinsic, Realm, realm_value};
use renderer_js::text;
use url::Url;

record! {
    /// What a MessagePort keeps.
    pub struct Port = 50 {
        /// "Port message queue": 1 once it is enabled.
        enabled: u16,
        /// "[[Detached]]": 1 once another took its place.
        is_detached: u32,
        /// The port it is entangled with, or a hole.
        other: Value,
        /// Messages that wait for the queue to be enabled: by turns the value and a `Row` of the ports with it.
        waiting: List<Value>,
        /// That of its object, in which what comes to it is made.
        realm: Ref<Realm>,
    }
}

fn of(mem: &Mem, r: Ref<Object>) -> Ref<Port> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, _>();
    state.expect("a port has its state")
}

fn port(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Ref<Object> {
    let (r, new) = mem.make::<Port>(0);
    (new.other, new.realm) = (Value::HOLE, interpreter.realm);
    let state = Value::handle::<{ tag::STATE }, _>(r);
    platform::make(interpreter, mem, Home::MessagePort, state)
}

fn entangle(mem: &mut Mem, one: Ref<Object>, two: Ref<Object>) {
    for (r, other) in [(one, two), (two, one)] {
        let r = of(mem, r);
        mem.edit(r).other = Value::object(other);
    }
}

pub const CHANNEL: &[Built] = &[
    does(NEW, |call| {
        let ports = [(); 2].map(|()| port(call.interpreter, call.mem));
        entangle(call.mem, ports[0], ports[1]);
        let ports = List::default().extend(call.mem, ports.map(Value::object));
        let ports = Row::value(Row::of(call.mem, ports));
        let r = platform::make(call.interpreter, call.mem, Home::MessageChannel, ports);
        platform::made(call, r)
    }),
    does("port1", |call| Ok(port_of(call, 0))),
    does("port2", |call| Ok(port_of(call, 1))),
];

fn port_of(call: &Call<'_, '_>, i: u32) -> Value {
    let this = call.this.as_object().expect("checked by who calls");
    let ports = call.mem.get(Row::at(platform::state(call.mem, this))).cells;
    ports.get(call.mem, i).expect("two ports")
}

pub const PORT: &[Built] = &[
    steps("postMessage", 1, |s| post(s, Kind::Port)),
    does("start", |call| {
        let this = call.this.as_object().expect("checked by who calls");
        start(call.interpreter, call.mem, this);
        Ok(Value::UNDEFINED)
    }),
    does("close", |call| {
        let this = call.this.as_object().expect("checked by who calls");
        let r = of(call.mem, this);
        if let Some(other) = call.mem.get(r).other.as_object() {
            let other = of(call.mem, other);
            call.mem.edit(other).other = Value::HOLE;
        }
        call.mem.edit(r).other = Value::HOLE;
        Ok(Value::UNDEFINED)
    }),
    Built {
        name: "onmessage",
        does: Act::Now(|call| handler::read(call, "onmessage")),
        sets: Some(Act::Now(|call| {
            handler::write(call, "onmessage")?;
            let this = call.this.as_object().expect("checked by who calls");
            start(call.interpreter, call.mem, this);
            Ok(Value::UNDEFINED)
        })),
    },
];

/// "Enable" the port's message queue.
fn start(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>) {
    let port = of(mem, r);
    let waiting = std::mem::take(&mut mem.edit(port).waiting);
    mem.edit(port).enabled = 1;
    for i in (0..waiting.len()).step_by(2) {
        let of = |i| waiting.get(mem, i).expect("a message and its ports");
        let (data, ports) = (of(i), of(i + 1));
        queue(interpreter, mem, Value::object(r), data, ports);
    }
}

/// The task that brings a message to a port.
fn queue(interpreter: &Interpreter<'_>, mem: &mut Mem, target: Value, data: Value, ports: Value) {
    let deliver = web(interpreter.store).deliver;
    tasks::queue(interpreter, mem, deliver, [target, data, ports]);
}

/// The task that brings a message to the target in `A`: its data, its ports and of one to a window its source and its origin.
pub fn deliver(s: &mut Step<'_, '_>) -> Next {
    let (target, data, ports) = (s.at(A), s.at(B), s.at(C));
    let mut given = vec![("data", data), ("ports", ports)];
    if s.at(D) != Value::HOLE {
        given.extend([("source", s.at(D)), ("origin", s.at(E))]);
    }
    let home = Home::MessageEvent;
    let new = event::create(s.interpreter, s.mem, home, "message", 0, &given);
    let given = [Value::object(new), target, Value::int(OUTSIDE)];
    s.run_last(web(s.interpreter.store).dispatch, given)
}

/// A message of a page of another origin comes to the window. `A` and `B`: the names of the sources that the message and the origin of who
/// sent it are, and `C`: an origin that may be. What a page posts is held as the JSON text that spells it.
///
/// Residual: `source` is null, where it is the window of who sent it. The diff that has windows of other agents gives it. It shows as a
/// handler that throws where it answers with `event.source.postMessage()`. What no JSON spells, as undefined or a Map, is not sent.
pub fn from_outside(s: &mut Step<'_, '_>) -> Next {
    const DATA: usize = OWN;
    const ORIGIN: usize = OWN + 1;
    match s.stage() {
        0 => {
            let empty = Value::name(s.interpreter.store.name("\"\"").0);
            s.run(Machine::ReadSource, [s.at(A), empty], DATA, 1)
        }
        1 => s.run(Machine::ReadJson, [s.at(DATA)], DATA, 2),
        2 => s.run(Machine::ReadSource, [s.at(B), s.at(C)], ORIGIN, 3),
        _ => {
            let ports = Row::value(Row::of(s.mem, List::default()));
            let given = [
                ("data", s.at(DATA)),
                ("ports", ports),
                ("origin", s.at(ORIGIN)),
            ];
            let home = Home::MessageEvent;
            let new = event::create(s.interpreter, s.mem, home, "message", 0, &given);
            let global = Value::object(s.interpreter.intrinsic(s.mem, Intrinsic::Global));
            let given = [Value::object(new), global, Value::int(OUTSIDE)];
            s.run_last(web(s.interpreter.store).dispatch, given)
        }
    }
}

/// Where a message goes.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Kind {
    Port = 0,
    Window,
    /// Nowhere: the copy is what structuredClone() gives.
    Clone,
    /// From who made a worker to the worker's global object, and back.
    Worker,
    Global,
}

/// The cells of the `Row` that says where: a `Kind`; the context of the member; what it was called on; the target; and of a message to a
/// window its source and its origin.
const KIND: u32 = 0;
const CONTEXT: u32 = 1;
const FROM: u32 = 2;
const TARGET: u32 = 3;
const SOURCE: u32 = 4;
const ORIGIN: u32 = 5;

/// postMessage() of a port, a window, a worker and its global object, and structuredClone(): the value's copy goes to the target, with what
/// is transferred. It is made in the realm of who has it.
pub fn post(s: &mut Step<'_, '_>, kind: Kind) -> Next {
    const GOT: usize = OWN;
    const SENT: i32 = 1;
    const THREW: i32 = 2;
    match s.stage() {
        0 => {}
        SENT => return Next::Return(s.at(GOT)),
        _ => {
            let thrown = s.caught();
            return Next::Throw(exception::brought(s, thrown));
        }
    }
    let (this, home) = (s.at(B), s.interpreter.realm);
    let mut transfer = s.given(1);
    let mut to = [Value::HOLE; 3];
    let mut realm = home;
    match kind {
        Kind::Window => {
            let origin = if text::is_text(transfer) {
                let origin = transfer;
                transfer = s.given(2);
                origin
            } else {
                // The members of WindowPostMessageOptions: `transfer` of what it inherits from, then `targetOrigin`.
                let origin = s.given_field(1, 1);
                transfer = s.given_field(1, 0);
                origin
            };
            let goes = match goes(s, origin) {
                Ok(goes) => goes,
                Err(next) => return next,
            };
            let global = Value::object(s.interpreter.intrinsic(s.mem, Intrinsic::Global));
            let from = window::of_realm(s.mem, s.interpreter.caller);
            let source = Value::object(s.mem.get(s.interpreter.caller).global);
            let origin = window::origin_of(s.mem, from);
            to = [if goes { global } else { Value::HOLE }, source, origin];
        }
        _ if is_dictionary(s, 1) => transfer = s.given_field(1, 0),
        _ => {}
    }
    let object = this.as_object();
    match kind {
        Kind::Port => {
            let me = of(s.mem, object.expect("a port"));
            let other = s.mem.get(me).other;
            if let Some(other) = other.as_object() {
                to[0] = Value::object(other);
                realm = s.mem.get(of(s.mem, other)).realm;
            }
        }
        Kind::Worker | Kind::Global => {
            let worker = match kind {
                Kind::Worker => worker::of(s.mem, object.expect("a worker")),
                _ => s.mem.get(window::window(s.interpreter, s.mem)).worker,
            };
            (realm, to[0]) = worker::other_side(s.mem, worker, kind == Kind::Worker);
        }
        Kind::Window | Kind::Clone => {}
    }
    let web = web(s.interpreter.store);
    let context = web.context_of(s.interpreter.store, s.mem, s.object(A));
    let cells = [Value::int(kind as i32), Value::int(context), this];
    let cells = List::default().extend(s.mem, cells.into_iter().chain(to));
    let cells = Row::value(Row::of(s.mem, cells));
    s.catch_at(THREW);
    let given = [s.given(0), transfer, cells];
    if realm == home {
        return s.run(web.send, given, GOT, SENT);
    }
    let [value, transfer, cells] = given;
    let send = Value::int(web.send.number());
    let given = [realm_value(realm), send, value, transfer, cells];
    s.run(Machine::InRealm, given, GOT, SENT)
}

/// The machine behind these members, in the realm of the target: the value, a `Row` of what is transferred or a hole, and where it goes.
pub fn send(s: &mut Step<'_, '_>) -> Next {
    /// The ports of the message, a `Row`.
    const PORTS: usize = OWN;
    const COPY: usize = OWN + 1;
    /// A `Row` of the buffers and the canvases that are transferred, each with the new one, which has what it holds once the value is copied.
    const MOVED: usize = OWN + 2;
    let to = s.mem.get(s.row(C)).cells;
    let to = [KIND, CONTEXT, FROM, TARGET, SOURCE, ORIGIN]
        .map(|i| to.get(s.mem, i).expect("each cell of where it goes"));
    let kind = |of: Kind| to[KIND as usize] == Value::int(of as i32);
    if s.stage() == 0 {
        let context = to[CONTEXT as usize].as_int().expect("a context");
        let fails =
            |s: &mut Step<'_, '_>, why: &str| exception::next_of(s, context, "DataCloneError", why);
        let list = match s.at(B) {
            Value::HOLE | Value::UNDEFINED => List::default(),
            list => s.mem.get(Row::at(list)).cells,
        };
        let (mut pairs, mut ports) = (Vec::new(), Vec::new());
        let mut moved = Vec::new();
        for i in 0..list.len() {
            let old = list.get(s.mem, i).expect("inside the list");
            let r = old.as_object().expect("it was converted to one");
            let store = s.interpreter.store;
            if buffer_of(s.mem, old).is_some() {
                let what = format!("ArrayBuffer at index {i}");
                let why = if pairs.iter().any(|(old, _)| *old == r) {
                    format!("{what} is a duplicate of an earlier ArrayBuffer.")
                } else if s.mem.get(Bytes::at(s.mem, r)).is_detached() {
                    format!("{what} is already detached.")
                } else if s.mem.get(Bytes::at(s.mem, r)).is_memory() {
                    // Chrome throws no DataCloneError here.
                    let why = format!("{what} is not detachable and could not be transferred.");
                    let why = web(store).refusal(context, &why);
                    return s.type_error(&why);
                } else {
                    let new = s.interpreter.new_buffer(s.mem, 0);
                    pairs.push((r, new));
                    moved.extend([old, Value::object(new)]);
                    continue;
                };
                return fails(s, &why);
            }
            let home = platform::interface_of(store, s.mem, r);
            if let Some(home @ (Home::ImageBitmap | Home::OffscreenCanvas)) = home {
                let name = home.interface().name;
                if pairs.iter().any(|(old, _)| *old == r) {
                    let why = format!("{name} at index {i} is a duplicate of an earlier {name}.");
                    return fails(s, &why);
                }
                if let Some((error, why)) = canvas::stays(s.interpreter, s.mem, r) {
                    return exception::next_of(s, context, error, why);
                }
                let new = canvas::stands_for(s.interpreter, s.mem, r);
                pairs.push((r, new));
                moved.extend([old, Value::object(new)]);
                continue;
            }
            if home != Some(Home::MessagePort) {
                let why = format!("Value at index {i} does not have a transferable type.");
                return fails(s, &why);
            }
            if pairs.iter().any(|(old, _)| *old == r) {
                let why = format!("Message port at index {i} is a duplicate of an earlier port.");
                return fails(s, &why);
            }
            if s.mem.get(of(s.mem, r)).is_detached != 0 {
                let why = format!("Port at index {i} is already neutered.");
                return fails(s, &why);
            }
            if old == to[FROM as usize] {
                let why = format!("Port at index {i} contains the source port.");
                return fails(s, &why);
            }
            // The new port takes the place of the old one, with the messages that wait.
            let new = port(s.interpreter, s.mem);
            let (from, to) = (of(s.mem, r), of(s.mem, new));
            let (other, waiting) = (s.mem.get(from).other, s.mem.get(from).waiting);
            s.mem.edit(from).other = Value::HOLE;
            let gone = s.mem.edit(from);
            (gone.waiting, gone.is_detached) = (List::default(), 1);
            let into = s.mem.edit(to);
            (into.other, into.waiting) = (other, waiting);
            if let Some(other) = other.as_object() {
                let other = of(s.mem, other);
                s.mem.edit(other).other = Value::object(new);
            }
            pairs.push((r, new));
            ports.push(Value::object(new));
        }
        let ports = List::default().extend(s.mem, ports);
        let ports = Row::value(Row::of(s.mem, ports));
        s.set(PORTS, ports);
        let moved = List::default().extend(s.mem, moved);
        let moved = Row::value(Row::of(s.mem, moved));
        s.set(MOVED, moved);
        let seen = clone::standing(s, &pairs);
        let given = [s.at(A), to[CONTEXT as usize], seen];
        return s.run(web(s.interpreter.store).clone, given, COPY, 1);
    }
    let moved = s.mem.get(s.row(MOVED)).cells;
    for i in (0..moved.len()).step_by(2) {
        let [old, new] = [i, i + 1].map(|i| moved.get(s.mem, i).and_then(ObjectValue::as_object));
        let (old, new) = (old.expect("what goes"), new.expect("what it becomes"));
        if buffer_of(s.mem, Value::object(old)).is_none() {
            canvas::moves(s.mem, old, new);
            continue;
        }
        let bytes = Bytes::take(s.mem, Bytes::at(s.mem, old));
        Bytes::put(s.mem, new, bytes);
    }
    let (data, ports, target) = (s.at(COPY), s.at(PORTS), to[TARGET as usize]);
    if kind(Kind::Clone) {
        return Next::Return(data);
    }
    let Some(object) = target.as_object() else {
        return Next::Return(Value::UNDEFINED);
    };
    if kind(Kind::Port) {
        let state = of(s.mem, object);
        if s.mem.get(state).enabled == 0 {
            let waiting = s.mem.get(state).waiting.extend(s.mem, [data, ports]);
            s.mem.edit(state).waiting = waiting;
            return Next::Return(Value::UNDEFINED);
        }
    }
    let web = web(s.interpreter.store);
    let machine = match kind(Kind::Global) {
        true => web.worker_says,
        false => web.deliver,
    };
    let given = [
        target,
        data,
        ports,
        to[SOURCE as usize],
        to[ORIGIN as usize],
    ];
    match kind(Kind::Worker) {
        true => worker::hears(s.interpreter, s.mem, machine, given),
        false => {
            tasks::queue(s.interpreter, s.mem, machine, given);
        }
    }
    Next::Return(Value::UNDEFINED)
}

/// Whether the converted argument is a dictionary, and not the sequence of another overload: the first cell of one is a list or a
/// hole, and that of the other an object.
fn is_dictionary(s: &Step<'_, '_>, i: usize) -> bool {
    let given = s.given(i);
    if given == Value::HOLE {
        return false;
    }
    let first = s.mem.get(Row::at(given)).cells.get(s.mem, 0);
    first.is_some_and(|first| first.as_object().is_none())
}

/// Whether a message for this target origin goes to the window: HTML §9.3.3, the "window post message steps".
fn goes(s: &mut Step<'_, '_>, target: Value) -> Result<bool, Next> {
    let target = s.show(target);
    if target == "*" || target == "/" {
        return Ok(true);
    }
    let Some(url) = Url::parse(&target, None) else {
        let why = format!("Invalid target origin '{target}' in a call to 'postMessage'.");
        return Err(exception::next(s, "SyntaxError", &why));
    };
    let (own, origin) = (
        window::origin(s.interpreter, s.mem),
        url.origin().to_string(),
    );
    Ok(origin != "null" && s.show(own) == origin)
}

pub const WINDOW: &[Built] = &[
    steps("postMessage", 1, |s| post(s, Kind::Window)),
    steps("structuredClone", 1, |s| post(s, Kind::Clone)),
];
