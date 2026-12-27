//! HTML §9.3 Cross-document messaging of a window to itself, §9.4 Channel messaging, and structuredClone().

use crate::canvas::{self, Stays};
use crate::clone;
use crate::event;
use crate::exception;
use crate::frames;
use crate::given::Given;
use crate::handler;
use crate::member::{Act, Built, NEW, does, steps, web};
use crate::others;
use crate::platform;
use crate::remote;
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
    let (data, kind) = match data {
        // What came says no value.
        Value::HOLE => (Value::NULL, "messageerror"),
        data => (data, "message"),
    };
    let mut given = vec![("data", data), ("ports", ports)];
    if s.at(D) != Value::HOLE {
        given.extend([("source", s.at(D)), ("origin", s.at(E))]);
    }
    let home = Home::MessageEvent;
    let new = event::create(s.interpreter, s.mem, home, kind, 0, &given);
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
    /// To a window of another renderer.
    Far,
}

/// The cells of the `Row` that says where: a `Kind`; the context of the member; what it was called on; the target; and of a message to a
/// window its source and its origin. One to a window of another renderer has the frames of both, and the origin that alone is to have it.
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
            let aim = match aim(s, origin) {
                Ok(aim) => aim,
                Err(next) => return next,
            };
            let global = Value::object(s.interpreter.intrinsic(s.mem, Intrinsic::Global));
            let from = window::of_realm(s.mem, s.interpreter.caller);
            let object = this.as_object().expect("a window");
            if let Some(to) = remote::frame_of(s.interpreter, s.mem, object) {
                let target = match aim {
                    Aim::Any => "*".to_owned(),
                    Aim::Own => s.show(window::origin_of(s.mem, from)),
                    Aim::Origin(origin) => origin,
                };
                let target = Value::name(s.interpreter.store.name(&target).0);
                let from = s.mem.get(from).frame;
                let to = [frames::value(to), frames::value(from), target];
                return leaves(s, (Kind::Far, home), (transfer, to), (GOT, SENT, THREW));
            }
            let own = window::origin(s.interpreter, s.mem);
            let goes = match aim {
                Aim::Any | Aim::Own => true,
                Aim::Origin(origin) => origin != "null" && s.show(own) == origin,
            };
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
        Kind::Window | Kind::Clone | Kind::Far => {}
    }
    leaves(s, (kind, realm), (transfer, to), (GOT, SENT, THREW))
}

/// `send` of what the member was given, in the realm of who has it.
fn leaves(
    s: &mut Step<'_, '_>,
    (kind, realm): (Kind, Ref<Realm>),
    (transfer, to): (Value, [Value; 3]),
    (got, sent, threw): (usize, i32, i32),
) -> Next {
    let (this, home) = (s.at(B), s.interpreter.realm);
    let web = web(s.interpreter.store);
    let context = web.context_of(s.interpreter.store, s.mem, s.object(A));
    let cells = [Value::int(kind as i32), Value::int(context), this];
    let cells = List::default().extend(s.mem, cells.into_iter().chain(to));
    let cells = Row::value(Row::of(s.mem, cells));
    s.catch_at(threw);
    let given = [s.given(0), transfer, cells];
    if realm == home {
        return s.run(web.send, given, got, sent);
    }
    let [value, transfer, cells] = given;
    let send = Value::int(web.send.number());
    let given = [realm_value(realm), send, value, transfer, cells];
    s.run(Machine::InRealm, given, got, sent)
}

/// The transferable objects.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Moves {
    Buffer,
    Bitmap,
    Offscreen,
    Port,
}

impl Moves {
    fn of(s: &Step<'_, '_>, r: Ref<Object>) -> Option<Moves> {
        if buffer_of(s.mem, Value::object(r)).is_some() {
            return Some(Moves::Buffer);
        }
        match platform::interface_of(s.interpreter.store, s.mem, r)? {
            Home::ImageBitmap => Some(Moves::Bitmap),
            Home::OffscreenCanvas => Some(Moves::Offscreen),
            Home::MessagePort => Some(Moves::Port),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Moves::Buffer => "ArrayBuffer",
            Moves::Bitmap => "ImageBitmap",
            Moves::Offscreen => "OffscreenCanvas",
            Moves::Port => "Port",
        }
    }
}

/// The last steps of "StructuredSerializeWithTransfer", once the value is copied, which may have run getters: what each holds goes to the
/// one that stands for it. Gives the ports. As in Chrome 159 it is one kind after the other, whatever the list's order, so that of a kind that
/// is refused the kinds before it have gone; and a message counts the place among its kind.
fn go(
    s: &mut Step<'_, '_>,
    context: i32,
    moved: &[(Ref<Object>, Ref<Object>)],
    from: Option<Ref<Object>>,
) -> Result<Vec<Value>, Next> {
    let of = |s: &Step<'_, '_>, moves: Moves| {
        let moved = moved.iter().copied();
        Vec::from_iter(moved.filter(|(old, _)| Moves::of(s, *old) == Some(moves)))
    };
    let gone = |s: &mut Step<'_, '_>, moves: Moves, i: usize| {
        let why = format!("{} at index {i} is already detached.", moves.name());
        exception::next_of(s, context, "DataCloneError", &why)
    };
    let buffers = of(s, Moves::Buffer);
    let is_detached = |(old, _): &(Ref<Object>, _)| s.mem.get(Bytes::at(s.mem, *old)).is_detached();
    if let Some(i) = buffers.iter().position(is_detached) {
        return Err(gone(s, Moves::Buffer, i));
    }
    for (i, (old, new)) in buffers.into_iter().enumerate() {
        let bytes = Bytes::at(s.mem, old);
        if s.mem.get(bytes).is_memory() {
            // Chrome throws no DataCloneError here.
            let why =
                format!("ArrayBuffer at index {i} is not detachable and could not be transferred.");
            let why = web(s.interpreter.store).refusal(context, &why);
            return Err(s.type_error(&why));
        }
        let bytes = Bytes::take(s.mem, bytes);
        Bytes::put(s.mem, new, bytes);
    }
    let bitmaps = of(s, Moves::Bitmap);
    let is_closed =
        |(old, _): &(Ref<Object>, _)| canvas::stays(s.interpreter, s.mem, *old).is_some();
    if let Some(i) = bitmaps.iter().position(is_closed) {
        return Err(gone(s, Moves::Bitmap, i));
    }
    for (old, new) in bitmaps {
        canvas::moves(s.mem, old, new);
    }
    for (i, (old, new)) in of(s, Moves::Offscreen).into_iter().enumerate() {
        match canvas::stays(s.interpreter, s.mem, old) {
            None => canvas::moves(s.mem, old, new),
            Some(Stays::Detached) => return Err(gone(s, Moves::Offscreen, i)),
            Some(Stays::HasContext) => {
                let why = format!("OffscreenCanvas at index {i} has an associated context.");
                return Err(exception::next_of(s, context, "InvalidStateError", &why));
            }
        }
    }
    let ports = of(s, Moves::Port);
    for (i, (old, _)) in ports.iter().enumerate() {
        let why = if s.mem.get(self::of(s.mem, *old)).is_detached != 0 {
            "is already neutered"
        } else if Some(*old) == from {
            "contains the source port"
        } else {
            continue;
        };
        let why = format!("Port at index {i} {why}.");
        return Err(exception::next_of(s, context, "DataCloneError", &why));
    }
    for (old, new) in &ports {
        takes_over(s.mem, *old, *new);
    }
    let ports = ports.into_iter().map(|(_, new)| Value::object(new));
    Ok(ports.collect())
}

/// §9.4.3 "transfer steps" and "transfer-receiving steps" of a port: the new one takes the place of the old one, with the messages that wait.
fn takes_over(mem: &mut Mem, old: Ref<Object>, new: Ref<Object>) {
    let (from, to) = (of(mem, old), of(mem, new));
    let (other, waiting) = (mem.get(from).other, mem.get(from).waiting);
    let gone = mem.edit(from);
    (gone.other, gone.waiting, gone.is_detached) = (Value::HOLE, List::default(), 1);
    let into = mem.edit(to);
    (into.other, into.waiting) = (other, waiting);
    if let Some(other) = other.as_object() {
        let other = of(mem, other);
        mem.edit(other).other = Value::object(new);
    }
}

/// The machine behind these members, in the realm of the target: the value, a `Row` of what is transferred or a hole, and where it goes.
pub fn send(s: &mut Step<'_, '_>) -> Next {
    const COPY: usize = OWN;
    /// A `Row` of what is transferred, each with the new one, which has what it holds once the value is copied.
    const MOVED: usize = OWN + 1;
    /// What is said of the copy to another renderer.
    const KEPT: usize = OWN + 2;
    const IS_KEPT: i32 = 2;
    let to = s.mem.get(s.row(C)).cells;
    let to = [KIND, CONTEXT, FROM, TARGET, SOURCE, ORIGIN]
        .map(|i| to.get(s.mem, i).expect("each cell of where it goes"));
    let kind = |of: Kind| to[KIND as usize] == Value::int(of as i32);
    let context = to[CONTEXT as usize].as_int().expect("a context");
    if s.stage() == 0 {
        let list = match s.at(B) {
            Value::HOLE | Value::UNDEFINED => List::default(),
            list => s.mem.get(Row::at(list)).cells,
        };
        let mut pairs: Vec<(Ref<Object>, Ref<Object>)> = Vec::new();
        for i in 0..list.len() {
            let old = list.get(s.mem, i).expect("inside the list");
            let r = old.as_object().expect("it was converted to one");
            let Some(moves) = Moves::of(s, r) else {
                let why = format!("Value at index {i} does not have a transferable type.");
                return exception::next_of(s, context, "DataCloneError", &why);
            };
            if pairs.iter().any(|(old, _)| *old == r) {
                let why = match moves {
                    Moves::Port => {
                        format!("Message port at index {i} is a duplicate of an earlier port.")
                    }
                    _ => {
                        let name = moves.name();
                        format!("{name} at index {i} is a duplicate of an earlier {name}.")
                    }
                };
                return exception::next_of(s, context, "DataCloneError", &why);
            }
            let new = match moves {
                Moves::Buffer => s.interpreter.new_buffer(s.mem, 0),
                Moves::Port => port(s.interpreter, s.mem),
                _ => canvas::stands_for(s.interpreter, s.mem, r),
            };
            pairs.push((r, new));
        }
        let moved = pairs.iter().flat_map(|(old, new)| [*old, *new]);
        let moved = List::default().extend(s.mem, moved.map(Value::object));
        let moved = Row::value(Row::of(s.mem, moved));
        s.set(MOVED, moved);
        let seen = clone::standing(s, &pairs);
        let given = [s.at(A), to[CONTEXT as usize], seen];
        return s.run(web(s.interpreter.store).clone, given, COPY, 1);
    }
    if s.stage() == IS_KEPT {
        let frames = [SOURCE, TARGET].map(|at| frames::at(to[at as usize]));
        let kept = s.row(KEPT);
        others::posts(s.interpreter, s.mem, frames, to[ORIGIN as usize], kept);
        return Next::Return(Value::UNDEFINED);
    }
    let moved = s.mem.get(s.row(MOVED)).cells;
    let moved = Vec::from_iter(moved.iter(s.mem).filter_map(ObjectValue::as_object));
    let moved = Vec::from_iter(moved.as_chunks().0.iter().map(|[old, new]| (*old, *new)));
    let ports = match go(s, context, &moved, to[FROM as usize].as_object()) {
        Ok(ports) => ports,
        Err(next) => return next,
    };
    if kind(Kind::Far) {
        if !ports.is_empty() {
            others::lacks_ports(s.interpreter);
            return Next::Return(Value::UNDEFINED);
        }
        return s.run(web(s.interpreter.store).keep, [s.at(COPY)], KEPT, IS_KEPT);
    }
    let ports = List::default().extend(s.mem, ports);
    let ports = Row::value(Row::of(s.mem, ports));
    let (data, target) = (s.at(COPY), to[TARGET as usize]);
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

/// §9.3.3 "window post message steps", steps 4 to 6: whom a message is for.
enum Aim {
    Any,
    /// Documents of the origin of who sends it.
    Own,
    Origin(String),
}

fn aim(s: &mut Step<'_, '_>, target: Value) -> Result<Aim, Next> {
    let target = s.show(target);
    match &target[..] {
        "*" => return Ok(Aim::Any),
        "/" => return Ok(Aim::Own),
        _ => {}
    }
    let Some(url) = Url::parse(&target, None) else {
        let why = format!("Invalid target origin '{target}' in a call to 'postMessage'.");
        return Err(exception::next(s, "SyntaxError", &why));
    };
    Ok(Aim::Origin(url.origin().to_string()))
}

pub const WINDOW: &[Built] = &[
    steps("postMessage", 1, |s| post(s, Kind::Window)),
    steps("structuredClone", 1, |s| post(s, Kind::Clone)),
];
