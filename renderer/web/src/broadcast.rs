//! HTML §9.5 Broadcasting to other browsing contexts.
//!
//! Residual. Not covered: the other documents of the storage key. The next diff builds: the message that brings one to the zone and to
//! those documents. Absence shows as: two pages of a site that do not hear each other.

use crate::clone;
use crate::exception;
use crate::given::Given;
use crate::member::{Built, NEW, does, steps, web};
use crate::{event, platform, root, tasks, window};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::machine::{A, B, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::text;

/// The cells of a channel: its name, and its "closed flag".
const NAME: u32 = 0;
const CLOSED: u32 = 1;

fn cell(mem: &Mem, r: Ref<Object>, i: u32) -> Value {
    let cells = *mem.get(Row::at(platform::state(mem, r))).cells;
    cells.get(mem, i).expect("a channel's own")
}

pub const CHANNEL: &[Built] = &[
    does(NEW, |call| {
        let cells = List::default().extend(call.mem, [call.given(0), Value::FALSE]);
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

fn post(s: &mut Step<'_, '_>) -> Next {
    /// The value as it was posted, and a `Row` of those that it is for still.
    const DATA: usize = OWN;
    const REST: usize = OWN + 1;
    const COPY: usize = OWN + 2;
    let this = s.this_node();
    let first = |s: &Step<'_, '_>| s.mem.get(s.row(REST)).cells.get(s.mem, 0);
    match s.stage() {
        0 => {
            if cell(s.mem, this, CLOSED) == Value::TRUE {
                return exception::next(s, "InvalidStateError", "Channel is closed");
            }
            let seen = clone::standing(s, &[]);
            return clone::run(s, s.given(0), seen, DATA, 1);
        }
        1 => {
            let store = s.interpreter.store;
            let name = |mem: &Mem, r| text::whole(store, mem, cell(mem, r, NAME));
            let own = name(s.mem, this);
            let of = root::partition(s.interpreter, s.mem);
            let all: Vec<Value> = s.mem.get(of).channels.iter(s.mem).collect();
            let others = all.into_iter().filter(|other| {
                let other = other.as_object().expect("a channel");
                other != this && name(s.mem, other) == own
            });
            let others: Vec<Value> = others.collect();
            let others = List::default().extend(s.mem, others);
            let others = Row::value(Row::of(s.mem, others));
            s.set(REST, others);
        }
        _ => {
            let to = first(s).expect("whom the copy is for");
            let brings = web(s.interpreter.store).broadcast;
            tasks::queue(s.interpreter, s.mem, brings, [to, s.at(COPY)]);
            let row = s.row(REST);
            let rest: Vec<Value> = s.mem.get(row).cells.iter(s.mem).skip(1).collect();
            let rest = List::default().extend(s.mem, rest);
            s.mem.edit(row).cells = rest;
        }
    }
    if first(s).is_none() {
        return Next::Return(Value::UNDEFINED);
    }
    let seen = clone::standing(s, &[]);
    clone::run(s, s.at(DATA), seen, COPY, 2)
}

/// The task that brings the value in `B` to the channel in `A`.
pub fn brings(s: &mut Step<'_, '_>) -> Next {
    let (to, data) = (s.at(A), s.at(B));
    if cell(s.mem, s.object(A), CLOSED) == Value::TRUE {
        return Next::Return(Value::UNDEFINED);
    }
    let origin = window::origin(s.interpreter, s.mem);
    let given = [("data", data), ("origin", origin)];
    let home = Home::MessageEvent;
    let new = event::create(s.interpreter, s.mem, home, "message", 0, &given);
    let given = [Value::object(new), to, Value::int(0)];
    s.run_last(web(s.interpreter.store).dispatch, given)
}
