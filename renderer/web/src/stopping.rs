//! HTML §7.2.2.1 `window.stop()` and §7.5.11 "Aborting a document load", which the person's own button asks for too. What Chrome 159 does was
//! measured: the document is `complete` at once, and neither `DOMContentLoaded` nor `load` is fired; what was asked for failed, an
//! XMLHttpRequest by `abort`, and an EventSource is closed; a WebSocket stays, as do the timers.
//!
//! Residual. Not covered: a document of another renderer's in a frame of one whose script stops it, which goes on; and a frame that is stopped by
//! itself, whose container hears of a load where another renderer has it. The next diff builds: the word of the zone to those that are around and
//! within. Absence shows as: a slow advertisement in a frame that comes behind `stop()`.

use crate::frames::{self, Frame};
use crate::loading::Reads;
use crate::member::{Built, steps, web};
use crate::request::{self, Request, Use};
use crate::tasks::{self, Ready};
use crate::visit::{Happened, happened};
use crate::{event, exchange, refresh, window};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Machine, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::realm::realm_value;

pub const WINDOW: &[Built] = &[steps("stop", 0, stop)];

/// The `Phase` of a document that nothing more comes of: see `Frame::phase`.
pub const DONE: u32 = 4;

/// The document whose realm runs and those in its frames here are loaded no further.
pub fn stop(s: &mut Step<'_, '_>) -> Next {
    /// The realms of them all.
    const ALL: usize = OWN;
    const GOT: usize = OWN + 1;
    if s.stage() == 0 {
        let own = frames::current(s.interpreter, s.mem);
        let mut all = vec![own];
        let mut at = 0;
        while let Some(frame) = all.get(at).copied() {
            at += 1;
            let realm = frames::realm_here(s.mem, frame);
            let document = realm.map(|realm| window::of_realm(s.mem, realm));
            let document = document.map(|window| s.mem.get(window).document);
            all.extend(
                document
                    .map(|of| frames::below(s.interpreter, s.mem, of))
                    .unwrap_or_default(),
            );
        }
        let realms: Vec<Value> = all
            .into_iter()
            .filter_map(|frame| frames::realm_here(s.mem, frame).map(realm_value))
            .collect();
        let realms = List::default().extend(s.mem, realms);
        let realms = Row::value(Row::of(s.mem, realms));
        s.set(ALL, realms);
    }
    let next = s.mem.get(s.row(ALL)).cells.get(s.mem, s.stage() as u32);
    let Some(realm) = next else {
        return Next::Return(Value::UNDEFINED);
    };
    let ends = Value::int(web(s.interpreter.store).ends_load.number());
    let then = s.stage() + 1;
    s.run(Machine::InRealm, [realm, ends], GOT, then)
}

/// "Abort a document", that of the realm that runs.
pub fn ends_load(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    if s.stage() != 0 {
        return Next::Return(Value::UNDEFINED);
    }
    let frame = frames::current(s.interpreter, s.mem);
    ends_requests(s.interpreter, s.mem);
    refresh::is_canceled(s.interpreter, s.mem);
    let web = web(s.interpreter.store);
    for machine in [web.depart, web.javascript] {
        tasks::drops(s.interpreter, s.mem, machine);
    }
    ends_text(s.mem, frame);
    if frames::is_top(s.interpreter, s.mem) {
        happened(s.interpreter, s.mem, || Happened::Stops);
    } else {
        frames::is_there(s.interpreter, s.mem, frame);
    }
    let all = tasks::of(s.interpreter, s.mem);
    if s.mem.get(all).ready == Ready::Complete as u16 {
        return Next::Return(Value::UNDEFINED);
    }
    s.mem.edit(all).ready = Ready::Complete as u16;
    let document = Value::object(window::document(s.interpreter, s.mem));
    let new = event::create(
        s.interpreter,
        s.mem,
        Home::Event,
        "readystatechange",
        0,
        &[],
    );
    let given = [Value::object(new), document, Value::int(0)];
    s.run(web.dispatch, given, GOT, 1)
}

/// "Abort a parser", with the scripts that wait for the end of the document.
fn ends_text(mem: &mut Mem, frame: Ref<Frame>) {
    Reads::of(mem, frame).stops(mem);
    let of = mem.edit(frame);
    (of.blocks, of.ended, of.phase) = (Ref::NONE, Ref::NONE, DONE);
}

/// What the document asked for and has no answer to: who sends it ends it, and the page has it as a network error. One whose "keepalive" is set
/// goes on: Fetch §2.4 Fetch groups.
fn ends_requests(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let requests = *mem.get(window::site(interpreter, mem)).requests;
    let own = |r: &Ref<Request>| {
        mem.get(*r).realm == interpreter.realm
            && request::is_open(mem, *r)
            && mem.get(*r).keepalive == 0
    };
    let all = requests.iter(mem).map(request::request).filter(own);
    // A promise of `fetch()` hears of it before all events.
    let is_fetch = |r: &Ref<Request>| mem.get(*r).purpose() == Use::Fetch;
    let (first, rest): (Vec<_>, Vec<_>) = all.partition(is_fetch);
    for r in first.into_iter().chain(rest) {
        match mem.get(r).purpose() {
            Use::Socket => {}
            Use::Frame | Use::FrameLoads => request::cancel(interpreter, mem, r),
            Use::Exchange => exchange::is_canceled(interpreter, mem, r),
            _ => request::fails(interpreter, mem, r),
        }
    }
}
