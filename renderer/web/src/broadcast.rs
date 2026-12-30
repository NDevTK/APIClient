//! HTML §9.5 Broadcasting to other browsing contexts: a message goes to the channels of its name in the page, each in a copy of its own realm, and
//! through who runs the page to the other renderers that have a document of its storage key.

use crate::channel;
use crate::clone;
use crate::exception;
use crate::given::Given;
use crate::member::{Built, NEW, does, steps, web};
use crate::request::Client;
use crate::{event, frames, others, platform, root, tasks, window, worker};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Machine, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::realm::{Realm, realm_value};
use renderer_js::text;

/// The cells of a channel: its name, its "closed flag", and its realm.
const NAME: u32 = 0;
const CLOSED: u32 = 1;
const REALM: u32 = 2;

fn cell(mem: &Mem, r: Ref<Object>, i: u32) -> Value {
    let cells = *mem.get(Row::at(platform::state(mem, r))).cells;
    cells.get(mem, i).expect("a channel's own")
}

pub const CHANNEL: &[Built] = &[
    does(NEW, |call| {
        let realm = realm_value(call.interpreter.realm);
        let cells = List::default().extend(call.mem, [call.given(0), Value::FALSE, realm]);
        let state = Row::value(Row::of(call.mem, cells));
        let r = platform::make(call.interpreter, call.mem, Home::BroadcastChannel, state);
        let of = root::partition(call.interpreter, call.mem);
        let all = std::mem::take(&mut call.mem.edit(of).channels).push(call.mem, Value::object(r));
        call.mem.edit(of).channels = all;
        platform::made(call, r)
    }),
    does("name", |call| Ok(cell(call.mem, call.this_node(), NAME))),
    steps("postMessage", 3, post),
    does("close", |call| {
        let this = call.this_node();
        let cells = *call.mem.get(Row::at(platform::state(call.mem, this))).cells;
        cells.set(call.mem, CLOSED, Value::TRUE);
        let of = root::partition(call.interpreter, call.mem);
        let all = *call.mem.get(of).channels;
        let rest: Vec<Value> = all.iter(call.mem).collect();
        let rest = rest.into_iter().filter(|v| *v != Value::object(this));
        let rest: Vec<Value> = rest.collect();
        let all = std::mem::take(&mut call.mem.edit(of).channels)
            .cut(call.mem, 0)
            .extend(call.mem, rest);
        call.mem.edit(of).channels = all;
        Ok(Value::UNDEFINED)
    }),
];

/// The worker of a `data:` address whose origin this realm has, which is no one else's. None: it has that of the partition's documents.
fn alone(interpreter: &Interpreter<'_>, mem: &Mem, mut realm: Ref<Realm>) -> Option<Ref<Realm>> {
    while let Some(worker) = worker::of_realm(mem, realm)
        && worker::client(interpreter.store, mem, worker) == Client::Data
    {
        let window = window::of_realm(mem, realm);
        let protocol = window::held_by(mem, window, "location.protocol");
        if text::whole(interpreter.store, mem, protocol).to_string() == "data:" {
            return Some(realm);
        }
        realm = worker::owner(mem, worker);
    }
    None
}

/// The channels of this name in the partition of the realm that runs.
fn named(interpreter: &Interpreter<'_>, mem: &mut Mem, name: &str) -> Vec<Value> {
    let store = interpreter.store;
    let of = root::partition(interpreter, mem);
    let all = mem.get(of).channels.iter(mem);
    let its = |v: &Value| {
        let own = cell(mem, v.as_object().expect("a channel"), NAME);
        text::whole(store, mem, own).to_string() == name
    };
    Vec::from_iter(all.filter(its))
}

fn realm_of(mem: &Mem, channel: Value) -> Ref<Realm> {
    let realm = cell(mem, channel.as_object().expect("a channel"), REALM);
    let realm = realm.as_handle::<{ tag::STATE }, Realm>();
    realm.expect("a channel's realm")
}

fn post(s: &mut Step<'_, '_>) -> Next {
    /// The value as it was posted, and a `Row` of those that it is for still.
    const DATA: usize = OWN;
    const REST: usize = OWN + 1;
    const COPY: usize = OWN + 2;
    let this = s.this_node();
    match s.stage() {
        0 => {
            if cell(s.mem, this, CLOSED) == Value::TRUE {
                return exception::next(s, "InvalidStateError", "Channel is closed");
            }
            let seen = clone::standing(s, &[]);
            return clone::run(s, s.given(0), seen, DATA, 1);
        }
        1 => {
            let name = cell(s.mem, this, NAME);
            let own = text::whole(s.interpreter.store, s.mem, name).to_string();
            let mut others = named(s.interpreter, s.mem, &own);
            let of = |mem: &Mem, channel| alone(s.interpreter, mem, realm_of(mem, channel));
            let own = of(s.mem, Value::object(this));
            others.retain(|other| *other != Value::object(this) && of(s.mem, *other) == own);
            let others = List::default().extend(s.mem, others);
            let others = Row::value(Row::of(s.mem, others));
            s.set(REST, others);
            // Nobody has an origin that is one worker's but who is in it.
            if own.is_none() {
                let from = others::own_number(s.interpreter, s.mem);
                let to = channel::to_channels(s.mem, from, name);
                let ports = Row::value(Row::of(s.mem, List::default()));
                let message = List::default().extend(s.mem, [to, s.at(DATA), ports]);
                let message = Row::value(Row::of(s.mem, message));
                return s.run(web(s.interpreter.store).leaves_page, [message], COPY, 2);
            }
        }
        2 => {}
        _ => {
            let row = s.row(REST);
            let all = Vec::from_iter(s.mem.get(row).cells.iter(s.mem));
            brings_to(s.interpreter, s.mem, all[0], s.at(COPY));
            let rest = List::default().extend(s.mem, all.into_iter().skip(1));
            s.mem.edit(row).cells = rest;
        }
    }
    let Some(to) = s.mem.get(s.row(REST)).cells.get(s.mem, 0) else {
        return Next::Return(Value::UNDEFINED);
    };
    let seen = clone::standing(s, &[]);
    let realm = realm_value(realm_of(s.mem, to));
    let web = web(s.interpreter.store);
    let context = Value::int(web.context_of(s.interpreter.store, s.mem, s.object(A)));
    let machine = Value::int(web.clone.number());
    let given = [realm, machine, s.at(DATA), context, seen];
    s.run(Machine::InRealm, given, COPY, 3)
}

/// The value, which is of the realm of this channel, comes to it by a task.
fn brings_to(interpreter: &mut Interpreter<'_>, mem: &mut Mem, to: Value, data: Value) {
    let realm = realm_of(mem, to);
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        let brings = web(interpreter.store).broadcast;
        tasks::queue(interpreter, mem, brings, [to, data]);
    });
}

/// Another renderer posted this to the channels of the name in the partition of the realm that runs.
pub fn has_message(interpreter: &mut Interpreter<'_>, mem: &mut Mem, name: &str, value: &[u8]) {
    for to in named(interpreter, mem, name) {
        let realm = realm_of(mem, to);
        if alone(interpreter, mem, realm).is_some() {
            continue;
        }
        let read = |interpreter: &mut Interpreter<'_>, mem: &mut Mem| {
            channel::read(interpreter, mem, value, &[]).0
        };
        let data = frames::within(interpreter, mem, realm, read);
        brings_to(interpreter, mem, to, data);
    }
}

/// Whether the partition of the realm that runs has a channel.
pub fn is_there(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    !mem.get(root::partition(interpreter, mem))
        .channels
        .is_empty()
}

/// The realm is of nobody any more: nothing comes to its channels.
pub fn is_left(interpreter: &mut Interpreter<'_>, mem: &mut Mem, realm: Ref<Realm>) {
    let of = frames::within(interpreter, mem, realm, |interpreter, mem| {
        root::partition(interpreter, mem)
    });
    let all = mem.get(of).channels.iter(mem);
    let rest = Vec::from_iter(all.filter(|v| realm_of(mem, *v) != realm));
    let rest = List::default().extend(mem, rest);
    mem.edit(of).channels = rest;
}

/// The task that brings the value in `B` to the channel in `A`.
pub fn brings(s: &mut Step<'_, '_>) -> Next {
    let (to, data) = (s.at(A), s.at(B));
    if cell(s.mem, s.object(A), CLOSED) == Value::TRUE {
        return Next::Return(Value::UNDEFINED);
    }
    let (data, kind) = channel::data_of(data);
    let origin = window::origin(s.interpreter, s.mem);
    let given = [("data", data), ("origin", origin)];
    let home = Home::MessageEvent;
    let new = event::create(s.interpreter, s.mem, home, kind, 0, &given);
    let given = [Value::object(new), to, Value::int(0)];
    s.run_last(web(s.interpreter.store).dispatch, given)
}
