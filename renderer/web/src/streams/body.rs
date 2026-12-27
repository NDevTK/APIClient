//! Fetch §2.2.4 Bodies as streams: one that brings bytes that are there, and any stream read to its end.
//!
//! Residual: the bytes of a reply are there as a whole once it is answered, so a page that reads a reply without an end hears nothing
//! of it. The message that brings a part of a reply lets the source wait for it.

use super::readable::{self, Asker, asker, handle};
use super::{Algorithm, Cx, Do, task};
use crate::body;
use crate::platform;
use crate::request;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;

use renderer_js::bytes::{Element, Window};
use renderer_js::machine::{Next, Step};
use renderer_js::object::{Class, ObjectValue, Row};
use renderer_js::store::Store;
use renderer_js::text;

/// Bytes of a chunk, as Chrome 159 reads them from the network at most.
const CHUNK: u32 = 64 * 1024;

/// The cells of the `Row` that a source of bytes has: the bytes as a text, how many went out, and its controller.
const BYTES: u32 = 0;
const AT: u32 = 1;
const SOURCE: u32 = 2;

/// Whether the value is a stream, and not the bytes themselves.
pub fn is_stream(store: &Store, mem: &Mem, v: Value) -> bool {
    let r = v.as_object();
    r.is_some_and(|r| platform::interface_of(store, mem, r) == Some(Home::ReadableStream))
}

/// A stream of the bytes. `is_used`: somebody took them.
pub fn of_bytes(s: &mut Step<'_, '_>, bytes: Value, is_used: bool) -> Value {
    let cells = List::default().extend(s.mem, [bytes, Value::int(0), Value::HOLE]);
    let row = Row::value(Row::of(s.mem, cells));
    let r = readable::at_once(s, |cx| {
        let pull = Algorithm::Body.value();
        let r = cx.create_readable(
            true,
            0.0,
            [pull, Value::HOLE, row, Value::HOLE],
            Value::UNDEFINED,
        );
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

/// The bytes that a stream still brings whole, if it is one of `of_bytes` that nobody read of.
pub fn whole(mem: &Mem, stream: Value) -> Option<Value> {
    let r = of(mem, stream);
    let source = mem.get(mem.get(r).source);
    if mem.get(r).is_disturbed != 0 || source.pull != Algorithm::Body.value() {
        return None;
    }
    mem.get(Row::at(source.of)).cells.get(mem, BYTES)
}

/// Takes the bytes: the stream is locked and used from now on.
pub fn take(s: &mut Step<'_, '_>, stream: Value) -> Option<Value> {
    let bytes = whole(s.mem, stream)?;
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
}

/// Reads the stream, and settles the promise as `body::reads` does with the bytes.
pub fn reads(s: &mut Step<'_, '_>, stream: Value, how: i32, kind: Value) -> Next {
    let promise = s.interpreter.new_promise(s.mem);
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

fn read(s: &mut Step<'_, '_>, stream: Value, ctx: [Value; 4], gives: Value) -> Next {
    let r = of(s.mem, stream);
    let reader = readable::at_once(s, |cx| cx.acquire(r, false)).0;
    let empty = Value::name(renderer_js::store::Name::EMPTY.0);
    let cells = List::default().extend(s.mem, [handle(reader), empty]);
    let cells = cells.extend(s.mem, ctx);
    let ctx = Row::value(Row::of(s.mem, cells));
    readable::goes_on(s, vec![task(Do::BodyRead, [ctx])], gives)
}

impl Cx<'_, '_, '_> {
    /// The pull algorithm of `of_bytes`.
    pub fn body_pull(&mut self, row: Value) {
        let store: &Store = self.s.interpreter.store;
        let cells = self.s.mem.get(Row::at(row)).cells;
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
        let is_one = chunk.as_object().is_some_and(|r| {
            self.s.mem.get(r).is(Class::TypedArray)
                && Window::of(self.s.mem, r).element == Element::Uint8
        });
        if !is_one {
            return self.body_failed(ctx);
        }
        let cells = self.s.mem.get(Row::at(ctx)).cells;
        let new = crate::encoding::units_of(self.s.interpreter.store, self.s.mem, chunk);
        let count = text::len(self.s.interpreter.store, self.s.mem, new);
        self.s.work.charge(count.into());
        let before = cells.get(self.s.mem, 1).expect("the bytes so far");
        match text::join(self.s.interpreter.store, self.s.mem, before, new) {
            Ok(all) => {
                cells.set(self.s.mem, 1, all);
                self.then(Do::BodyRead, [ctx]);
            }
            Err(_) => self.body_failed(ctx),
        }
    }

    pub fn body_done(&mut self, ctx: Value) {
        let cells = self.s.mem.get(Row::at(ctx)).cells;
        let cell = |i| cells.get(self.s.mem, i).expect("each of its cells");
        let (bytes, then, promise, with, kind) = (cell(1), cell(2), cell(3), cell(4), cell(5));
        if then == Value::int(Then::Asks as i32) {
            let r = request::request(with);
            if self.s.mem.get(r).answer != Value::HOLE {
                // Its signal was aborted meanwhile.
                return;
            }
            self.s.mem.edit(r).body = bytes;
            return request::ask(self.s.interpreter, self.s.mem, r);
        }
        let how = with.as_int().expect("how the bytes are read");
        body::settles(self.s.interpreter, self.s.mem, promise, bytes, how, kind);
    }

    /// Whatever the error of the stream, Chrome 159 says this of its body.
    pub fn body_failed(&mut self, ctx: Value) {
        let error = self.type_error("Failed to fetch");
        let promise = self.s.mem.get(Row::at(ctx)).cells.get(self.s.mem, 3);
        self.reject(promise.expect("its promise"), error);
    }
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
