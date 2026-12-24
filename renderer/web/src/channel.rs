//! HTML §9.3 Cross-document messaging of a window to itself, §9.4 Channel messaging, and structuredClone().

use crate::clone;
use crate::event;
use crate::exception;
use crate::given::Given;
use crate::handler;
use crate::member::{Act, Built, NEW, does, steps, web};
use crate::platform;
use crate::target::{self, OUTSIDE};
use crate::tasks;
use crate::window;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::builtins::buffer::buffer_of;
use renderer_js::bytes::Bytes;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Machine, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::realm::Intrinsic;
use renderer_js::text;
use url::Url;

record! {
    /// What a MessagePort keeps.
    pub struct Port = 50 {
        /// "Port message queue": 1 once it is enabled.
        enabled: u16,
        gap: u32,
        /// The port it is entangled with, or a hole.
        other: Value,
        /// Messages that wait for the queue to be enabled: by turns the value and a `Row` of the ports with it.
        waiting: List<Value>,
    }
}

fn of(mem: &Mem, r: Ref<Object>) -> Ref<Port> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, _>();
    state.expect("a port has its state")
}

fn port(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Ref<Object> {
    let (r, new) = mem.make::<Port>(0);
    new.other = Value::HOLE;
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
    steps("postMessage", 4, |s| post(s, Kind::Port)),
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

/// The task that brings a message to a target, whose event has the origin and the source if the target is the window.
fn queue(interpreter: &Interpreter<'_>, mem: &mut Mem, target: Value, data: Value, ports: Value) {
    let deliver = web(interpreter.store).deliver;
    tasks::queue(interpreter, mem, deliver, [target, data, ports]);
}

pub fn deliver(s: &mut Step<'_, '_>) -> Next {
    let (target, data, ports) = (s.at(A), s.at(B), s.at(C));
    let global = Value::object(s.interpreter.intrinsic(s.mem, Intrinsic::Global));
    let mut given = vec![("data", data), ("ports", ports)];
    if target == global {
        given.push(("origin", window::origin(s.interpreter, s.mem)));
        given.push(("source", global));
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

/// Whether the window has a listener of messages.
pub fn hears(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> bool {
    let (global, kind) = (
        interpreter.intrinsic(mem, Intrinsic::Global),
        interpreter.store.name("message"),
    );
    let list = target::heard(interpreter, mem, global, kind);
    let kind = Value::name(kind.0);
    list.is_some_and(|list| target::all(mem, list).any(|r| mem.get(r).kind == kind))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Port,
    Window,
    /// structuredClone().
    Clone,
}

/// postMessage() of a port and of a window, and structuredClone(): the value's copy, with what is transferred.
fn post(s: &mut Step<'_, '_>, kind: Kind) -> Next {
    /// The ports of the message, a `Row`.
    const PORTS: usize = OWN;
    const COPY: usize = OWN + 1;
    /// Whether the message goes nowhere.
    const LOST: usize = OWN + 2;
    /// A `Row` of the buffers that are transferred, each with the new one, which has the bytes once the value is copied.
    const BUFFERS: usize = OWN + 3;
    let this = s.at(B);
    if s.stage() == 0 {
        let mut transfer = s.given(1);
        s.set(LOST, Value::FALSE);
        if kind == Kind::Window {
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
            match goes(s, origin) {
                Ok(goes) => s.set(LOST, Value::boolean(!goes)),
                Err(next) => return next,
            }
        } else if is_dictionary(s, 1) {
            transfer = s.given_field(1, 0);
        }
        let list = match transfer {
            Value::HOLE | Value::UNDEFINED => List::default(),
            list => s.mem.get(Row::at(list)).cells,
        };
        let (mut pairs, mut ports) = (Vec::new(), Vec::new());
        let mut buffers = Vec::new();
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
                } else {
                    let new = s.interpreter.new_buffer(s.mem, 0);
                    pairs.push((r, new));
                    buffers.extend([old, Value::object(new)]);
                    continue;
                };
                return exception::next(s, "DataCloneError", &why);
            }
            if platform::interface_of(store, s.mem, r) != Some(Home::MessagePort) {
                let why = format!("Value at index {i} does not have a transferable type.");
                return exception::next(s, "DataCloneError", &why);
            }
            if pairs.iter().any(|(old, _)| *old == r) {
                let why = format!("Message port at index {i} is a duplicate of an earlier port.");
                return exception::next(s, "DataCloneError", &why);
            }
            if old == this {
                let why = format!("Port at index {i} contains the source port.");
                return exception::next(s, "DataCloneError", &why);
            }
            // The new port takes the place of the old one, with the messages that wait.
            let new = port(s.interpreter, s.mem);
            let (from, to) = (of(s.mem, r), of(s.mem, new));
            let (other, waiting) = (s.mem.get(from).other, s.mem.get(from).waiting);
            s.mem.edit(from).other = Value::HOLE;
            s.mem.edit(from).waiting = List::default();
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
        let buffers = List::default().extend(s.mem, buffers);
        let buffers = Row::value(Row::of(s.mem, buffers));
        s.set(BUFFERS, buffers);
        let seen = clone::standing(s, &pairs);
        let value = s.given(0);
        return clone::run(s, value, seen, COPY, 1);
    }
    let buffers = s.mem.get(s.row(BUFFERS)).cells;
    for i in (0..buffers.len()).step_by(2) {
        let [old, new] = [i, i + 1].map(|i| buffers.get(s.mem, i).and_then(ObjectValue::as_object));
        let (old, new) = (old.expect("a buffer"), new.expect("a buffer"));
        let bytes = Bytes::take(s.mem, Bytes::at(s.mem, old));
        Bytes::put(s.mem, new, bytes);
    }
    let (data, ports) = (s.at(COPY), s.at(PORTS));
    match kind {
        Kind::Clone => return Next::Return(data),
        Kind::Window if s.at(LOST) == Value::TRUE => {}
        Kind::Window => {
            let global = Value::object(s.interpreter.intrinsic(s.mem, Intrinsic::Global));
            queue(s.interpreter, s.mem, global, data, ports);
        }
        Kind::Port => {
            let me = of(s.mem, this.as_object().expect("a port"));
            if let Some(other) = s.mem.get(me).other.as_object() {
                let state = of(s.mem, other);
                if s.mem.get(state).enabled != 0 {
                    queue(s.interpreter, s.mem, Value::object(other), data, ports);
                } else {
                    let waiting = s.mem.get(state).waiting.extend(s.mem, [data, ports]);
                    s.mem.edit(state).waiting = waiting;
                }
            }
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
    steps("postMessage", 4, |s| post(s, Kind::Window)),
    steps("structuredClone", 4, |s| post(s, Kind::Clone)),
];
