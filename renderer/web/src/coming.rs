//! Fetch §2.2.4 Bodies, of a reply whose bytes come one after another: what `Response::body` is of one until a script made a stream of it.
//! Clones of a response share one, and each reads it from its own place.
//!
//! What is taken is said to who runs the page ([`Happened::Took`]), whose network process goes no further ahead of that than Chrome's data
//! pipe. As in Chrome's `BufferingBytesConsumer`, so much is taken before anybody reads it ([`AHEAD`]), but of a reply that says `no-store`.
//!
//! Residual. Not covered: a response that nobody reads and nothing holds any more keeps its connection waiting where its body is longer than
//! that. The next diff builds: a request that is given up as the last of its responses is reclaimed. Absence shows as: a page that asks for
//! many long files that say `no-store` and reads their heads alone, whose seventh request to that server over HTTP/1.1 has no answer.
//!
//! Residual. Not covered: the bytes stay in the store for as long as the page, when all readers have had them too. The next diff builds: names
//! of the store that are reclaimed with the last world that has them. Absence shows as: a page that reads a stream without an end, whose
//! memory grows by all that came.

use crate::abort;
use crate::request::{Ends, Request};
use crate::streams::{self, Algorithm, Do, Task, task};
use crate::tasks;
use crate::visit::{self, Happened};
use renderer_base::Text;
use renderer_heap::{List, Mem, Record, Ref, Value, record};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::Machine;
use renderer_js::object::{Row, tag};
use renderer_js::store::{Name, Store};
use renderer_js::text;

record! {
    pub struct Coming = 142 {
        /// A `State`.
        state: u16,
        /// How many bytes came, how many of them were taken, and how far the furthest of its readers is.
        pub length: u32,
        taken: u32,
        read: u32,
        /// The bytes before this place are one chunk for a reader, and each piece behind it is one. `u32::MAX` while more may be of it.
        merged: u32,
        /// How many bodies read it: each response that has it, and each stream of one.
        readers: u32,
        request: Ref<Request>,
        /// The moment from which the bytes are taken as they come, or infinite.
        starts: f64,
        /// The reason of the signal that ended it, or a hole.
        reason: Value,
        /// The bytes as texts, each before the place behind its last byte.
        pieces: List<Value>,
        /// Who wants all of it: a `Row` of the number of a machine and its operands, of which the first is a promise where a
        /// signal may end it.
        waits: List<Value>,
        /// The `Row`s of the streams of it: see `streams::body`.
        streams: List<Value>,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
enum State {
    Comes = 0,
    Whole,
    /// The connection was lost.
    Failed,
    /// Its signal was aborted, whatever came.
    Aborted,
}

/// What there is of it for a reader.
pub enum Part {
    /// These bytes.
    Is(Value),
    /// More is to come.
    Later,
    End,
    Failed,
    Aborted(Value),
}

/// What all of a body comes to.
pub enum Whole {
    /// The bytes, or null for no body.
    Is(Value),
    Failed,
    Aborted(Value),
}

/// The most bytes that a reader is given at once: as many as Chrome's data pipe holds, `kDataPipeDefaultAllocationSize`.
const CHUNK: u32 = 512 * 1024;

/// `BufferingBytesConsumer::kMaxBufferSize`, and the milliseconds before it begins, `kDelayMilliseconds`.
const AHEAD: u32 = 55 * 1024 * 1024;
const DELAY: f64 = 50.0;

/// `is_stored`: the reply does not say `no-store`.
pub fn begin(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    request: Ref<Request>,
    is_stored: bool,
) -> Ref<Coming> {
    let now = mem.get(interpreter.path).time;
    let (r, new) = mem.make::<Coming>(0);
    (new.request, new.reason, new.readers) = (request, Value::HOLE, 1);
    new.merged = u32::MAX;
    new.starts = if is_stored {
        now + DELAY
    } else {
        f64::INFINITY
    };
    r
}

pub fn value(r: Ref<Coming>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

/// The body that comes, if the value is one and not the bytes themselves.
pub fn of(mem: &Mem, body: Value) -> Option<Ref<Coming>> {
    let r = body.as_handle::<{ tag::STATE }, Coming>()?;
    (mem.kind_of(r) == Coming::KIND).then_some(r)
}

/// One more body reads it.
pub fn is_shared(mem: &mut Mem, r: Ref<Coming>) {
    mem.edit(r).readers += 1;
}

/// A body reads it no more. Once none does, its signal ends nothing any more. Whether that was the last.
pub fn lets_go(mem: &mut Mem, r: Ref<Coming>) -> bool {
    let of = mem.edit(r);
    of.readers = of.readers.checked_sub(1).expect("each reader ends once");
    let (is_last, request) = (of.readers == 0, of.request);
    if is_last {
        abort::is_answered(mem, request);
    }
    is_last
}

/// Its request is given up, once nobody reads it.
pub fn request(mem: &Mem, r: Ref<Coming>) -> Ref<Request> {
    mem.get(r).request
}

/// A stream of it hears of what comes.
pub fn is_streamed(mem: &mut Mem, r: Ref<Coming>, row: Value) {
    let streams = std::mem::take(&mut mem.edit(r).streams).push(mem, row);
    mem.edit(r).streams = streams;
}

/// The stream does not any more.
pub fn is_streamed_no_more(mem: &mut Mem, r: Ref<Coming>, row: Value) {
    let streams = mem.get(r).streams.iter(mem);
    let left: Vec<Value> = streams.filter(|of| *of != row).collect();
    let left = List::default().extend(mem, left);
    mem.edit(r).streams = left;
}

/// The next bytes came.
pub fn goes_on(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Coming>, bytes: &[u8]) {
    if bytes.is_empty() || mem.get(r).state != State::Comes as u16 {
        return;
    }
    let of = mem.get(r);
    let end = u32::try_from(bytes.len())
        .ok()
        .and_then(|count| of.length.checked_add(count));
    let end = end.filter(|end| *end <= i32::MAX as u32);
    let Some(end) = end else {
        // No text is that long, as no string of Chrome's is.
        return ends(interpreter, mem, r, Ends::Failed);
    };
    let bytes = interpreter.store.intern(Text::Latin1(bytes.into()));
    let pieces = std::mem::take(&mut mem.edit(r).pieces)
        .extend(mem, [Value::name(bytes.0), Value::int(end as i32)]);
    let now = mem.get(interpreter.path).time;
    let of = mem.edit(r);
    if of.merged == u32::MAX && now >= of.starts {
        of.merged = of.length;
    }
    (of.pieces, of.length) = (pieces, end);
    let read = if of.waits.is_empty() { of.read } else { end };
    takes(interpreter, mem, r, read);
    wakes(interpreter, mem, r);
}

/// Nothing comes behind what came.
pub fn ends(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Coming>, how: Ends) {
    if mem.get(r).state != State::Comes as u16 {
        return;
    }
    let state = match how {
        Ends::Whole => State::Whole,
        Ends::Failed | Ends::Refused => State::Failed,
    };
    let of = mem.edit(r);
    of.state = state as u16;
    let waits = std::mem::take(&mut of.waits);
    for wait in Vec::from_iter(waits.iter(mem)) {
        let cells = *mem.get(Row::at(wait)).cells;
        let cell = |i| cells.get(mem, i).expect("a machine and its operands");
        let machine = Machine::of(cell(0).as_int().expect("the number of a machine"));
        let given = [1, 2, 3, 4].map(cell);
        tasks::queue(interpreter, mem, machine, given);
    }
    if state == State::Whole {
        return wakes(interpreter, mem, r);
    }
    // What nobody read is lost with the connection.
    let streams = *mem.get(r).streams;
    for row in Vec::from_iter(streams.iter(mem)) {
        let error = interpreter.type_error(mem, "network error");
        let source = streams::body::source_of(mem, row);
        let errors = task(Do::ErrorSource, [source, error]);
        let (machine, given) = streams::doing(interpreter.store, mem, &[errors]);
        tasks::queue(interpreter, mem, machine, given);
    }
}

/// Has the streams go on that wait for more, and those that have all of it.
fn wakes(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Coming>) {
    let of = mem.get(r);
    let streams = *of.streams;
    let end = (of.state == State::Whole as u16).then_some(of.length);
    for row in Vec::from_iter(streams.iter(mem)) {
        if streams::body::is_woken(mem, row, end) {
            let pull = task(Do::Algorithm, [Algorithm::Comes.value(), row]);
            let (machine, given) = streams::doing(interpreter.store, mem, &[pull]);
            tasks::queue(interpreter, mem, machine, given);
        }
    }
}

/// Its signal was aborted: what the machine of streams does with all who read it. `request::cancel` ends the connection.
pub fn aborts(mem: &mut Mem, r: Ref<Coming>, reason: Value) -> Vec<Task> {
    let of = mem.edit(r);
    (of.state, of.reason, of.pieces) = (State::Aborted as u16, reason, List::default());
    let waits = std::mem::take(&mut of.waits);
    let streams = std::mem::take(&mut of.streams);
    let mut all = Vec::new();
    for row in streams.iter(mem) {
        let source = streams::body::source_of(mem, row);
        all.push(task(Do::ErrorSource, [source, reason]));
    }
    for wait in waits.iter(mem) {
        let promise = mem.get(Row::at(wait)).cells.get(mem, 1);
        let promise = promise.expect("whose promise it is");
        all.push(task(Do::Reject, [promise, reason]));
    }
    all
}

/// Queues the task of the machine, whose first operand is a promise where the request has a signal, once all of the body is there or never will be.
pub fn then(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    body: Value,
    machine: Machine,
    given: [Value; 4],
) {
    let coming = of(mem, body).filter(|r| mem.get(*r).state == State::Comes as u16);
    let Some(r) = coming else {
        tasks::queue(interpreter, mem, machine, given);
        return;
    };
    let cells = List::default().push(mem, Value::int(machine.number()));
    let cells = cells.extend(mem, given);
    let wait = Row::value(Row::of(mem, cells));
    let waits = std::mem::take(&mut mem.edit(r).waits).push(mem, wait);
    let of = mem.edit(r);
    of.waits = waits;
    let length = of.length;
    takes(interpreter, mem, r, length);
}

/// A reader is this far.
pub fn takes(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Coming>, read: u32) {
    let of = mem.get(r);
    let (taken, request) = (of.taken, mem.get(of.request).id);
    let read = of.read.max(read);
    let ahead = if of.starts.is_finite() { AHEAD } else { 0 };
    let to = of.length.min(read.saturating_add(ahead));
    let of = mem.edit(r);
    of.read = read;
    if to > taken {
        of.taken = to;
        let bytes = to - taken;
        visit::happened(interpreter, mem, || Happened::Took { request, bytes });
    }
}

/// What comes behind this place for the reader that stands there.
pub fn part(store: &Store, mem: &mut Mem, r: Ref<Coming>, at: u32) -> Part {
    let of = mem.edit(r);
    let is_there = matches!(of.state, state if state <= State::Whole as u16);
    if of.starts.is_finite() {
        of.merged = of.merged.min(of.length);
    }
    let (length, merged) = (of.length, of.merged);
    if at < length && is_there {
        let to = match at < merged {
            true => merged,
            false => end(mem, r, place(mem, r, at) + 1),
        };
        return Part::Is(cut(store, mem, r, at, to.min(length).min(at + CHUNK)));
    }
    let of = mem.get(r);
    match of.state {
        state if state == State::Comes as u16 => Part::Later,
        state if state == State::Whole as u16 => Part::End,
        state if state == State::Failed as u16 => Part::Failed,
        _ => Part::Aborted(of.reason),
    }
}

/// Whether all of it came or no more of it will.
pub fn is_over(mem: &Mem, r: Ref<Coming>) -> bool {
    mem.get(r).state != State::Comes as u16
}

/// Whether nothing comes behind this place.
pub fn is_end(mem: &Mem, r: Ref<Coming>, at: u32) -> bool {
    let of = mem.get(r);
    of.state == State::Whole as u16 && of.length == at
}

/// The reason of the signal that ended it, if one did.
pub fn reason(mem: &Mem, r: Ref<Coming>) -> Option<Value> {
    let of = mem.get(r);
    (of.state == State::Aborted as u16).then_some(of.reason)
}

/// The place behind so many pieces.
fn end(mem: &Mem, r: Ref<Coming>, count: u32) -> u32 {
    let Some(last) = count.checked_sub(1) else {
        return 0;
    };
    let end = mem.get(r).pieces.get(mem, last * 2 + 1);
    let end = end.and_then(Value::as_int);
    end.expect("each piece has its end") as u32
}

/// How many pieces end before this place or at it.
fn place(mem: &Mem, r: Ref<Coming>, at: u32) -> u32 {
    let (mut first, mut last) = (0, mem.get(r).pieces.len() / 2);
    while first < last {
        let middle = u32::midpoint(first, last);
        match end(mem, r, middle + 1) <= at {
            true => first = middle + 1,
            false => last = middle,
        }
    }
    first
}

/// The bytes between two places, of which all came.
pub fn cut(store: &Store, mem: &mut Mem, r: Ref<Coming>, from: u32, to: u32) -> Value {
    let pieces = *mem.get(r).pieces;
    let mut all = Vec::new();
    let (mut piece, mut at) = (place(mem, r, from), from);
    while at < to {
        let (begin, behind) = (end(mem, r, piece), end(mem, r, piece + 1));
        let bytes = pieces.get(mem, piece * 2).expect("the bytes of a piece");
        let is_all = (at, to) == (begin, behind);
        if is_all && at == from {
            return bytes;
        }
        let units = text::whole(store, mem, bytes);
        let units = units.units().skip((at - begin) as usize);
        let units = units.take((to.min(behind) - at) as usize);
        all.extend(units.map(|unit| u8::try_from(unit).expect("a unit of a body is a byte")));
        (piece, at) = (piece + 1, behind);
    }
    match all.is_empty() {
        true => Value::name(Name::EMPTY.0),
        false => Value::name(store.intern(Text::Latin1(all.into())).0),
    }
}

/// All of a body, whatever it is but a stream, once it came.
pub fn whole(store: &Store, mem: &mut Mem, body: Value) -> Whole {
    let Some(r) = of(mem, body) else {
        return Whole::Is(body);
    };
    let of = mem.get(r);
    match of.state {
        state if state == State::Whole as u16 => {}
        state if state == State::Failed as u16 => return Whole::Failed,
        state if state == State::Aborted as u16 => return Whole::Aborted(of.reason),
        _ => unreachable!("a body is read whole behind its end: `then`"),
    }
    let length = of.length;
    Whole::Is(cut(store, mem, r, 0, length))
}
