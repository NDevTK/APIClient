//! Fetch §2.2.4 Bodies as streams: one that brings bytes that are there, one that brings what comes of a reply (`coming`), and any stream
//! read to its end.

use super::readable::{self, Asker, asker, handle};
use super::{Algorithm, Cx, Do, task};
use crate::body;
use crate::coming::{self, Part};
use crate::platform;
use crate::request;
use crate::service_workers::{fetch_event, scope};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;

use renderer_js::bytes::{Element, Window};
use renderer_js::machine::{A, Next, Step};
use renderer_js::object::{Class, ObjectValue, Row};
use renderer_js::store::Store;
use renderer_js::text;

/// Bytes of a chunk of what is there, as Chrome 159 has them at most.
const CHUNK: u32 = 64 * 1024;

/// The cells of the `Row` that a source of bytes has: the bytes as a text, or the body that comes, and a hole once nobody reads that by this
/// stream any more; how many went out; its controller; and whether it waits for more to come.
const BYTES: u32 = 0;
const AT: u32 = 1;
const SOURCE: u32 = 2;
const WAITS: u32 = 3;

/// Whether the value is a stream, and not the bytes themselves.
pub fn is_stream(store: &Store, mem: &Mem, v: Value) -> bool {
    let r = v.as_object();
    r.is_some_and(|r| platform::interface_of(store, mem, r) == Some(Home::ReadableStream))
}

/// A stream of the bytes, or of a body that comes. `is_used`: somebody took them.
pub fn of_bytes(s: &mut Step<'_, '_>, bytes: Value, is_used: bool) -> Value {
    let cells = [bytes, Value::int(0), Value::HOLE, Value::FALSE];
    let list = List::default().extend(s.mem, cells);
    let cells = *list;
    let row = Row::value(Row::of(s.mem, list));
    let coming = coming::of(s.mem, bytes);
    let (pull, cancel) = match coming {
        Some(_) => (Algorithm::Comes.value(), Algorithm::LetsGo.value()),
        None => (Algorithm::Body.value(), Value::HOLE),
    };
    if let Some(coming) = coming.filter(|_| !is_used) {
        coming::is_streamed(s.mem, coming, row);
    }
    let r = readable::at_once(s, |cx| {
        let with = [pull, cancel, row, Value::HOLE];
        let r = cx.create_readable(true, 0.0, with, Value::UNDEFINED);
        if is_used {
            cx.close_readable(r);
        }
        r
    });
    let r = r.0;
    s.mem.edit(r).is_disturbed = is_used.into();
    if is_used {
        // Who used it has it locked.
        readable::at_once(s, |cx| cx.acquire(r, false));
    }
    let of = s.mem.get(r);
    let (object, source) = (of.object, handle(of.source));
    cells.set(s.mem, SOURCE, source);
    object
}

fn of(mem: &Mem, stream: Value) -> Ref<readable::Readable> {
    readable::stream(readable::of(mem, stream))
}

pub fn is_disturbed(mem: &Mem, stream: Value) -> bool {
    mem.get(of(mem, stream)).is_disturbed != 0
}

pub fn is_locked(mem: &Mem, stream: Value) -> bool {
    readable::is_locked(mem, of(mem, stream))
}

/// The `Row` of a stream of `of_bytes` that nobody read of.
fn unread(mem: &Mem, stream: Value) -> Option<Value> {
    let r = of(mem, stream);
    let source = mem.get(mem.get(r).source);
    let is_one = [Algorithm::Body, Algorithm::Comes].map(Algorithm::value);
    let is_unread = mem.get(r).is_disturbed == 0 && is_one.contains(&source.pull);
    is_unread.then_some(source.of)
}

/// The bytes that a stream still brings whole, if it is one of `of_bytes` that nobody read of, or the body that comes.
pub fn whole(mem: &Mem, stream: Value) -> Option<Value> {
    let row = unread(mem, stream)?;
    mem.get(Row::at(row)).cells.get(mem, BYTES)
}

/// Takes the bytes where all are there.
pub fn take_whole(s: &mut Step<'_, '_>, stream: Value) -> Option<Value> {
    let body = whole(s.mem, stream)?;
    let Some(r) = coming::of(s.mem, body) else {
        return take(s, stream);
    };
    let length = s.mem.get(r).length;
    if !coming::is_end(s.mem, r, length) {
        return None;
    }
    take(s, stream);
    coming::takes(s.interpreter, s.mem, r, length);
    coming::lets_go(s.mem, r);
    Some(coming::cut(s.interpreter.store, s.mem, r, 0, length))
}

/// Takes the bytes, or the body that comes: the stream is locked and used from now on.
pub fn take(s: &mut Step<'_, '_>, stream: Value) -> Option<Value> {
    let row = unread(s.mem, stream)?;
    let cells = *s.mem.get(Row::at(row)).cells;
    let bytes = cells.get(s.mem, BYTES).expect("each of its cells");
    if let Some(coming) = coming::of(s.mem, bytes) {
        coming::is_streamed_no_more(s.mem, coming, row);
    }
    let r = of(s.mem, stream);
    readable::at_once(s, |cx| {
        cx.acquire(r, false);
        cx.close_readable(r);
    });
    s.mem.edit(r).is_disturbed = 1;
    Some(bytes)
}

/// What becomes of a stream that is read to its end: its first cells are the reader, and the bytes so far.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
enum Then {
    /// A promise is settled with them: the kind, how they are read, and their type.
    Settles = 0,
    /// A request is sent with them.
    Asks,
    /// They answer a request of a document as they come: see `service_workers`. The bytes so far are those that wait for others to be taken.
    Sends,
}

/// Reads the stream, and settles the promise as `body::reads` does with the bytes.
pub fn reads(s: &mut Step<'_, '_>, stream: Value, how: i32, kind: Value, promise: Value) -> Next {
    let ctx = [
        Value::int(Then::Settles as i32),
        promise,
        Value::int(how),
        kind,
    ];
    read(s, stream, ctx, promise)
}

/// Sends the request of `fetch()` with what its stream brings.
pub fn asks(s: &mut Step<'_, '_>, stream: Value, r: Ref<request::Request>, promise: Value) -> Next {
    let ctx = [
        Value::int(Then::Asks as i32),
        promise,
        request::value(r),
        Value::HOLE,
    ];
    read(s, stream, ctx, promise)
}

/// Has what the stream brings answer the event of this `Extended`.
pub fn sends(s: &mut Step<'_, '_>, stream: Value, to: Value) -> Next {
    let ctx = [Value::int(Then::Sends as i32), Value::HOLE, to, Value::HOLE];
    read(s, stream, ctx, Value::UNDEFINED)
}

/// The task that goes on with that, whose `Row` is in `A`, once bytes were taken.
pub fn sends_on(s: &mut Step<'_, '_>) -> Next {
    let ctx = s.at(A);
    readable::goes_on(s, vec![task(Do::BodySends, [ctx])], Value::UNDEFINED)
}

fn read(s: &mut Step<'_, '_>, stream: Value, ctx: [Value; 4], gives: Value) -> Next {
    let r = of(s.mem, stream);
    let reader = readable::at_once(s, |cx| cx.acquire(r, false)).0;
    let empty = Value::name(renderer_js::store::Name::EMPTY.0);
    let cells = List::default().extend(s.mem, [handle(reader), empty]);
    let cells = cells.extend(s.mem, ctx);
    let to = cells
        .get(s.mem, 4)
        .filter(|_| ctx[0] == Value::int(Then::Sends as i32));
    let ctx = Row::value(Row::of(s.mem, cells));
    if let Some(to) = to {
        s.mem.edit(scope::extended_at(to)).reads = ctx;
    }
    readable::goes_on(s, vec![task(Do::BodyRead, [ctx])], gives)
}

/// The controller of the stream that has this `Row`.
pub fn source_of(mem: &Mem, row: Value) -> Value {
    let source = mem.get(Row::at(row)).cells.get(mem, SOURCE);
    source.expect("each of its cells")
}

/// Whether the stream of this `Row` waited for more to come, which it does no longer, or stands at the end.
pub fn is_woken(mem: &mut Mem, row: Value, end: Option<u32>) -> bool {
    let cells = *mem.get(Row::at(row)).cells;
    let waited = cells.get(mem, WAITS) == Some(Value::TRUE);
    cells.set(mem, WAITS, Value::FALSE);
    let at = cells.get(mem, AT).and_then(Value::as_int);
    waited || end.is_some_and(|end| at == Some(end as i32))
}

impl Cx<'_, '_, '_> {
    /// The pull algorithm of a body that comes: Fetch §4.7 HTTP-network fetch, "pullAlgorithm". It gives what is there, and else goes on by
    /// itself once there is more.
    pub fn comes(&mut self, row: Value) {
        let store: &Store = self.s.interpreter.store;
        let cells = *self.s.mem.get(Row::at(row)).cells;
        let cell = |mem: &Mem, i| cells.get(mem, i).expect("each of its cells");
        let (body, source) = (cell(self.s.mem, BYTES), cell(self.s.mem, SOURCE));
        let Some(r) = coming::of(self.s.mem, body) else {
            return;
        };
        let at = cell(self.s.mem, AT).as_int().expect("a place") as u32;
        match coming::part(store, self.s.mem, r, at) {
            Part::Later => cells.set(self.s.mem, WAITS, Value::TRUE),
            Part::Is(bytes) => {
                let count = text::len(store, self.s.mem, bytes);
                self.s.work.charge(count.into());
                let array = crate::encoding::array_of_text(self.s.interpreter, self.s.mem, bytes);
                let at = at + count;
                cells.set(self.s.mem, AT, Value::int(at as i32));
                coming::takes(self.s.interpreter, self.s.mem, r, at);
                self.then(Do::EnqueueBytes, [source, Value::object(array)]);
                if coming::is_end(self.s.mem, r, at) {
                    self.is_at_end(row, source);
                }
            }
            Part::End => self.is_at_end(row, source),
            Part::Failed => {
                let error = self.type_error("network error");
                self.lets_go(row);
                self.then(Do::ErrorSource, [source, error]);
            }
            Part::Aborted(reason) => self.then(Do::ErrorSource, [source, reason]),
        }
    }

    fn is_at_end(&mut self, row: Value, source: Value) {
        self.lets_go(row);
        self.then(Do::CloseBytes, [source]);
        self.then(Do::BodyClosed, [source]);
    }

    /// The stream of this `Row` reads its body no more, which it gives where that was the last of its readers.
    fn lets_go(&mut self, row: Value) -> Option<Ref<coming::Coming>> {
        let cells = *self.s.mem.get(Row::at(row)).cells;
        let body = cells.get(self.s.mem, BYTES).expect("each of its cells");
        let r = coming::of(self.s.mem, body)?;
        cells.set(self.s.mem, BYTES, Value::HOLE);
        coming::is_streamed_no_more(self.s.mem, r, row);
        coming::lets_go(self.s.mem, r).then_some(r)
    }

    /// The cancel algorithm of a body that comes. With its last reader the request is given up.
    pub fn is_let_go(&mut self, row: Value) {
        if let Some(r) = self.lets_go(row) {
            let request = coming::request(self.s.mem, r);
            request::cancel(self.s.interpreter, self.s.mem, request);
        }
    }

    /// The pull algorithm of `of_bytes`.
    pub fn body_pull(&mut self, row: Value) {
        let store: &Store = self.s.interpreter.store;
        let cells = *self.s.mem.get(Row::at(row)).cells;
        let cell = |mem: &Mem, i| cells.get(mem, i).expect("each of its cells");
        let (bytes, at, source) = (
            cell(self.s.mem, BYTES),
            cell(self.s.mem, AT),
            cell(self.s.mem, SOURCE),
        );
        let (at, all) = (
            at.as_int().expect("a place") as u32,
            text::len(store, self.s.mem, bytes),
        );
        let count = CHUNK.min(all - at);
        if count > 0 {
            let part = text::cut(store, self.s.mem, bytes, at, count);
            self.s.work.charge(u64::from(count));
            let array = crate::encoding::array_of_text(self.s.interpreter, self.s.mem, part);
            cells.set(self.s.mem, AT, Value::int((at + count) as i32));
            self.then(Do::EnqueueBytes, [source, Value::object(array)]);
        }
        if at + count == all {
            self.then(Do::CloseBytes, [source]);
            self.then(Do::BodyClosed, [source]);
        }
    }

    /// Who waits with a view of its own hears of the end.
    pub fn body_closed(&mut self, source: Value) {
        if self.has_pendings(readable::source(source)) {
            self.then(Do::Respond, [source, Value::int(0)]);
        }
    }

    pub fn body_read(&mut self, ctx: Value) {
        let reader = self.s.mem.get(Row::at(ctx)).cells.get(self.s.mem, 0);
        let ask = asker(self.s.mem, Asker::Body, [ctx]);
        self.then(Do::Read, [reader.expect("its reader"), ask]);
    }

    pub fn body_chunk(&mut self, ctx: Value, chunk: Value) {
        if is_over(self.s.mem, ctx) {
            return;
        }
        let is_one = chunk.as_object().is_some_and(|r| {
            self.s.mem.get(r).is(Class::TypedArray)
                && Window::of(self.s.mem, r).element == Element::Uint8
        });
        if !is_one {
            return self.body_failed(ctx);
        }
        let cells = *self.s.mem.get(Row::at(ctx)).cells;
        let new = crate::encoding::units_of(self.s.interpreter.store, self.s.mem, chunk);
        let count = text::len(self.s.interpreter.store, self.s.mem, new);
        self.s.work.charge(count.into());
        if cells.get(self.s.mem, 2) == Some(Value::int(Then::Sends as i32)) {
            cells.set(self.s.mem, 1, new);
            return self.body_sends(ctx);
        }
        let before = cells.get(self.s.mem, 1).expect("the bytes so far");
        match text::join(self.s.interpreter.store, self.s.mem, before, new) {
            Ok(all) => {
                cells.set(self.s.mem, 1, all);
                self.then(Do::BodyRead, [ctx]);
            }
            Err(_) => self.body_failed(ctx),
        }
    }

    /// Says the bytes that wait, as far as they may go, and asks for the next once none does.
    pub fn body_sends(&mut self, ctx: Value) {
        let store: &Store = self.s.interpreter.store;
        let cells = *self.s.mem.get(Row::at(ctx)).cells;
        let cell = |mem: &Mem, i| cells.get(mem, i).expect("each of its cells");
        let (bytes, to) = (cell(self.s.mem, 1), cell(self.s.mem, 4));
        if is_over(self.s.mem, ctx) {
            return;
        }
        let to = scope::extended_at(to);
        if fetch_event::is_unwanted(self.s.mem, to) {
            // What comes of the read that waits says nothing more.
            cells.set(self.s.mem, 2, Value::HOLE);
            let reader = readable::reader(cell(self.s.mem, 0));
            let stream = handle(self.s.mem.get(reader).stream);
            fetch_event::is_whole(self.s.interpreter, self.s.mem, to, false);
            return self.then(Do::Cancel, [stream, Value::UNDEFINED]);
        }
        let count = text::len(store, self.s.mem, bytes);
        let went = fetch_event::sends(self.s.interpreter, self.s.mem, to, bytes);
        let rest = text::cut(store, self.s.mem, bytes, went, count - went);
        cells.set(self.s.mem, 1, rest);
        match went == count {
            true => self.then(Do::BodyRead, [ctx]),
            false => self.s.mem.edit(to).waits = ctx,
        }
    }

    pub fn body_done(&mut self, ctx: Value) {
        let cells = *self.s.mem.get(Row::at(ctx)).cells;
        let cell = |i| cells.get(self.s.mem, i).expect("each of its cells");
        let (bytes, then, promise, with, kind) = (cell(1), cell(2), cell(3), cell(4), cell(5));
        if then == Value::HOLE {
            return;
        }
        if then == Value::int(Then::Asks as i32) {
            let r = request::request(with);
            if self.s.mem.get(r).answer != Value::HOLE {
                // Its signal was aborted meanwhile.
                return;
            }
            self.s.mem.edit(r).body = bytes;
            return request::ask(self.s.interpreter, self.s.mem, r);
        }
        if then == Value::int(Then::Sends as i32) {
            let to = scope::extended_at(with);
            return fetch_event::is_whole(self.s.interpreter, self.s.mem, to, true);
        }
        let how = with.as_int().expect("how the bytes are read");
        body::settles(self.s.interpreter, self.s.mem, promise, bytes, how, kind);
    }

    /// Whatever the error of the stream, Chrome 159 says this of its body.
    pub fn body_failed(&mut self, ctx: Value) {
        if is_over(self.s.mem, ctx) {
            return;
        }
        let cells = *self.s.mem.get(Row::at(ctx)).cells;
        if cells.get(self.s.mem, 2) == Some(Value::int(Then::Sends as i32)) {
            let to = scope::extended_at(cells.get(self.s.mem, 4).expect("what it answers"));
            return fetch_event::is_whole(self.s.interpreter, self.s.mem, to, false);
        }
        let error = self.type_error("Failed to fetch");
        let promise = self.s.mem.get(Row::at(ctx)).cells.get(self.s.mem, 3);
        self.reject(promise.expect("its promise"), error);
    }
}

/// Whether nobody has a use for what that reads any more.
fn is_over(mem: &Mem, ctx: Value) -> bool {
    mem.get(Row::at(ctx)).cells.get(mem, 2) == Some(Value::HOLE)
}

/// The two branches of a stream that is not locked.
pub fn tee(s: &mut Step<'_, '_>, stream: Value) -> [Value; 2] {
    let r = of(s.mem, stream);
    let (branches, tasks) = readable::at_once(s, |cx| cx.tee(r));
    debug_assert!(tasks.is_empty(), "nothing is read before somebody asks");
    branches.map(|r| s.mem.get(r).object)
}

/// Whether a script may make a body of the stream.
pub fn is_free(mem: &Mem, stream: Value) -> bool {
    !is_disturbed(mem, stream) && !is_locked(mem, stream)
}
