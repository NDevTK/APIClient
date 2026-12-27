//! Streams §4 Readable streams: the stream, its reader, and the controller that has a queue of any chunks. What holds of the controller
//! of bytes too stands here, and the rest in `bytes`.

use super::{Cx, Do, does as doing, task};
use crate::given::Given;
use crate::member::{Act, Built, NEW, does, next_type_error, type_error};
use crate::platform;
use crate::streams::{iterate, pipe, strategy, tee, writable};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::machine::{B, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row, tag};

record! {
    /// §4.2.2 Internal slots of a ReadableStream.
    pub struct Readable = 80 {
        gap: u16,
        /// A `State`.
        pub state: u32,
        pub object: Value,
        pub source: Ref<Source>,
        /// None where the stream is not locked.
        pub reader: Ref<Reader>,
        pub error: Value,
        pub is_disturbed: u32,
        gap2: u32,
    }
}

record! {
    /// §4.4.2 and §4.5.2: a reader of either kind.
    pub struct Reader = 81 {
        pub is_byob: u16,
        gap: u32,
        /// None once it was released.
        pub stream: Ref<Readable>,
        pub closed: Value,
        /// Who waits for a chunk: a `Row` each, as `Asker` has them.
        pub asks: List<Value>,
    }
}

record! {
    /// §4.6.2 and §4.7.2: a controller of either kind.
    pub struct Source = 82 {
        /// The bits of `flag`.
        pub flags: u16,
        /// [[autoAllocateChunkSize]], or 0.
        pub chunk: u32,
        pub stream: Ref<Readable>,
        pub object: Value,
        /// A chunk and its size by turns, and of bytes a buffer, where they begin and how many.
        pub queue: List<Value>,
        /// The cells of the queue that were taken.
        pub first: u32,
        gap: u32,
        pub total: f64,
        /// [[strategyHWM]].
        pub most: f64,
        /// The algorithms, and what the functions of a page have as `this`.
        pub size: Value,
        pub of: Value,
        pub pull: Value,
        pub cancel: Value,
        /// The state of a ReadableStreamBYOBRequest, and its object, or holes.
        pub request: Value,
        pub request_object: Value,
        /// §4.7.2 [[pendingPullIntos]].
        pub pendings: List<Value>,
    }
}

pub mod flag {
    pub const STARTED: u16 = 1;
    /// [[closeRequested]].
    pub const CLOSES: u16 = 2;
    pub const PULLS: u16 = 4;
    pub const PULLS_AGAIN: u16 = 8;
    pub const BYTES: u16 = 16;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum State {
    Readable = 0,
    Closed,
    Errored,
}

/// Who asked for a chunk: a "read request", which is a `Row` of one of these and what it needs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i32)]
pub enum Asker {
    /// `read()`, with its promise.
    Read = 0,
    /// An iterator's next, with its promise and the reader.
    Next,
    /// One stream that becomes two, and which branch asked with a view of its own.
    Tee,
    Pipe,
    /// Who wants a body whole.
    Body,
}
const ASKERS: [Asker; 5] = [
    Asker::Read,
    Asker::Next,
    Asker::Tee,
    Asker::Pipe,
    Asker::Body,
];

pub fn asker<const N: usize>(mem: &mut Mem, who: Asker, with: [Value; N]) -> Value {
    let cells = List::default().push(mem, Value::int(who as i32));
    let cells = cells.extend(mem, with);
    Row::value(Row::of(mem, cells))
}

/// Who it is, and the first two of what it needs.
fn who(mem: &Mem, asker: Value) -> (Asker, Value, Value) {
    let cells = *mem.get(Row::at(asker)).cells;
    let cell = |i| cells.get(mem, i).unwrap_or(Value::HOLE);
    (
        ASKERS[cell(0).as_int().expect("who asks") as usize],
        cell(1),
        cell(2),
    )
}

pub fn handle<T: ?Sized>(r: Ref<T>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

macro_rules! at {
    ($name:ident, $of:ty) => {
        pub fn $name(v: Value) -> Ref<$of> {
            v.as_handle::<{ tag::STATE }, _>()
                .expect("a record of streams")
        }
    };
}
at!(stream, Readable);
at!(reader, Reader);
at!(source, Source);

/// The state of an object of one of the interfaces.
pub fn of(mem: &Mem, v: Value) -> Value {
    platform::state(
        mem,
        v.as_object()
            .expect("it is checked before an algorithm runs"),
    )
}

pub fn is(mem: &Mem, r: Ref<Readable>, state: State) -> bool {
    mem.get(r).state == state as u32
}

pub fn is_locked(mem: &Mem, r: Ref<Readable>) -> bool {
    !mem.get(r).reader.is_none()
}

/// The reader, if it is of this kind.
fn reader_of(mem: &Mem, r: Ref<Readable>, is_byob: bool) -> Option<Ref<Reader>> {
    let reader = mem.get(r).reader.some()?;
    ((mem.get(reader).is_byob != 0) == is_byob).then_some(reader)
}

/// How many wait for a chunk with a reader of this kind.
pub fn count(mem: &Mem, r: Ref<Readable>, is_byob: bool) -> u32 {
    reader_of(mem, r, is_byob).map_or(0, |reader| mem.get(reader).asks.len())
}

impl Cx<'_, '_, '_> {
    /// A stream with a controller, which has no algorithms yet. `is_bytes`: §4.7's.
    pub fn new_readable(&mut self, is_bytes: bool, most: f64) -> Ref<Readable> {
        let (interpreter, mem) = (&mut *self.s.interpreter, &mut *self.s.mem);
        let r = mem.make::<Readable>(0).0;
        let object = Value::object(platform::make(
            interpreter,
            mem,
            Home::ReadableStream,
            handle(r),
        ));
        make_source(self, r, is_bytes, most);
        let of = self.s.mem.edit(r);
        (of.object, of.error) = (object, Value::UNDEFINED);
        r
    }

    /// §4.9.1 AcquireReadableStreamDefaultReader and its like, of a stream that is not locked.
    pub fn acquire(&mut self, r: Ref<Readable>, is_byob: bool) -> Ref<Reader> {
        debug_assert!(
            !is_locked(self.s.mem, r),
            "a stream has one reader at a time"
        );
        let closed = match self.s.mem.get(r).state {
            state if state == State::Readable as u32 => self.promise(),
            state if state == State::Closed as u32 => self.resolved(),
            _ => {
                let error = self.s.mem.get(r).error;
                let promise = self.rejected(error);
                self.handled(promise);
                promise
            }
        };
        let (reader, new) = self.s.mem.make::<Reader>(0);
        (new.is_byob, new.stream, new.closed) = (is_byob.into(), r, closed);
        self.s.mem.edit(r).reader = reader;
        reader
    }

    /// §4.9.3 ReadableStreamReaderGenericRelease, and the release of either kind.
    pub fn release(&mut self, reader: Ref<Reader>) {
        debug_assert!(self.is_first());
        let r = self.s.mem.get(reader).stream;
        let why = if self.s.mem.get(reader).is_byob != 0 {
            "Releasing BYOB reader"
        } else {
            "Releasing Default reader"
        };
        let error = self.type_error("This readable stream reader has been released and cannot be used to monitor the stream's state");
        if is(self.s.mem, r, State::Readable) {
            let closed = self.s.mem.get(reader).closed;
            self.reject(closed, error);
        } else {
            let closed = self.rejected(error);
            self.s.mem.edit(reader).closed = closed;
        }
        let closed = self.s.mem.get(reader).closed;
        self.handled(closed);
        let source = self.s.mem.get(r).source;
        self.release_bytes(source);
        self.s.mem.edit(r).reader = Ref::NONE;
        self.s.mem.edit(reader).stream = Ref::NONE;
        let error = self.type_error(why);
        self.all(reader, Do::Error, error);
    }

    /// Tells all who wait for the reader, in their order.
    fn all(&mut self, reader: Ref<Reader>, does: Do, v: Value) {
        let asks = std::mem::take(&mut self.s.mem.edit(reader).asks);
        for i in 0..asks.len() {
            let ask = asks.get(self.s.mem, i).expect("inside the list");
            self.then(does, [ask, v]);
        }
    }

    /// The first who waits for a reader of this kind.
    pub fn next_ask(&mut self, r: Ref<Readable>, is_byob: bool) -> Value {
        let reader = reader_of(self.s.mem, r, is_byob).expect("somebody waits");
        let asks = *self.s.mem.get(reader).asks;
        let first = asks.get(self.s.mem, 0).expect("somebody waits");
        let rest: Vec<Value> = (1..asks.len())
            .filter_map(|i| asks.get(self.s.mem, i))
            .collect();
        let rest = List::default().extend(self.s.mem, rest);
        self.s.mem.edit(reader).asks = rest;
        first
    }

    pub fn add_ask(&mut self, r: Ref<Readable>, ask: Value) {
        let reader = self.s.mem.get(r).reader;
        let asks = std::mem::take(&mut self.s.mem.edit(reader).asks).push(self.s.mem, ask);
        self.s.mem.edit(reader).asks = asks;
    }

    /// §4.9.2 ReadableStreamClose.
    pub fn close_readable(&mut self, r: Ref<Readable>) {
        debug_assert!(self.is_first() && is(self.s.mem, r, State::Readable));
        self.s.mem.edit(r).state = State::Closed as u32;
        let Some(reader) = self.s.mem.get(r).reader.some() else {
            return;
        };
        let closed = self.s.mem.get(reader).closed;
        self.fulfil(closed);
        if self.s.mem.get(reader).is_byob == 0 {
            self.all(reader, Do::Close, Value::HOLE);
        }
    }

    /// §4.9.2 ReadableStreamError.
    fn error_readable(&mut self, r: Ref<Readable>, error: Value) {
        debug_assert!(self.is_first() && is(self.s.mem, r, State::Readable));
        let of = self.s.mem.edit(r);
        (of.state, of.error) = (State::Errored as u32, error);
        let Some(reader) = of.reader.some() else {
            return;
        };
        let closed = self.s.mem.get(reader).closed;
        self.reject(closed, error);
        self.handled(closed);
        self.all(reader, Do::Error, error);
    }

    /// §4.9.4 ReadableStreamDefaultControllerError and §4.9.5 ReadableByteStreamControllerError.
    pub fn error_source(&mut self, source: Ref<Source>, error: Value) {
        let r = self.s.mem.get(source).stream;
        if is(self.s.mem, r, State::Readable) {
            self.clear_pendings(source);
            self.reset(source);
            self.forget(source);
            self.error_readable(r, error);
        }
    }

    pub fn reset(&mut self, source: Ref<Source>) {
        let of = self.s.mem.edit(source);
        (of.queue, of.first, of.total) = (List::default(), 0, 0.0);
    }

    /// §4.9.4 ReadableStreamDefaultControllerClearAlgorithms.
    pub fn forget(&mut self, source: Ref<Source>) {
        let of = self.s.mem.edit(source);
        (of.pull, of.cancel, of.size, of.of) = (Value::HOLE, Value::HOLE, Value::HOLE, Value::HOLE);
    }

    /// The next cells of the queue.
    pub fn taken<const N: usize>(&mut self, source: Ref<Source>) -> [Value; N] {
        let of = self.s.mem.get(source);
        let (queue, first) = (*of.queue, of.first);
        let mut cells = [Value::HOLE; N];
        for (i, cell) in cells.iter_mut().enumerate() {
            *cell = queue
                .get(self.s.mem, first + i as u32)
                .expect("a chunk that is there");
            queue.set(self.s.mem, first + i as u32, Value::HOLE);
        }
        let of = self.s.mem.edit(source);
        of.first += N as u32;
        if of.first == of.queue.len() {
            (of.queue, of.first) = (List::default(), 0);
        }
        cells
    }

    /// §4.9.1 ReadableStreamCancel, which comes to a promise.
    pub fn cancel(&mut self, r: Ref<Readable>, reason: Value) {
        self.s.mem.edit(r).is_disturbed = 1;
        if is(self.s.mem, r, State::Closed) {
            let promise = self.resolved();
            return self.give(promise);
        }
        if is(self.s.mem, r, State::Errored) {
            let error = self.s.mem.get(r).error;
            let promise = self.rejected(error);
            return self.give(promise);
        }
        self.close_readable(r);
        if let Some(reader) = reader_of(self.s.mem, r, true) {
            self.all(reader, Do::Close, Value::UNDEFINED);
        }
        // [[CancelSteps]].
        let source = self.s.mem.get(r).source;
        self.clear_pendings(source);
        self.reset(source);
        let of = self.s.mem.get(source);
        let (cancel, whose) = (of.cancel, of.of);
        self.then(Do::Algorithm, [cancel, whose, reason]);
        self.then(Do::Cancelled, [handle(source)]);
    }

    pub fn cancelled(&mut self, source: Ref<Source>) {
        self.forget(source);
        let (from, to) = (self.promised(), self.promise());
        self.upon(from, Do::Forward, [to]);
        self.then(Do::Give, [to]);
    }

    /// §4.9.4 ReadableStreamDefaultControllerShouldCallPull and §4.9.5 ReadableByteStreamControllerShouldCallPull.
    pub fn should_pull(&self, source: Ref<Source>) -> bool {
        let (mem, of) = (&*self.s.mem, self.s.mem.get(source));
        if !is(mem, of.stream, State::Readable)
            || of.flags & flag::CLOSES != 0
            || of.flags & flag::STARTED == 0
        {
            return false;
        }
        count(mem, of.stream, false) > 0
            || count(mem, of.stream, true) > 0
            || of.most - of.total > 0.0
    }

    /// §4.9.4 ReadableStreamDefaultControllerCallPullIfNeeded and its like.
    pub fn call_pull(&mut self, source: Ref<Source>) {
        if !self.should_pull(source) {
            return;
        }
        let of = self.s.mem.edit(source);
        if of.flags & flag::PULLS != 0 {
            of.flags |= flag::PULLS_AGAIN;
            return;
        }
        of.flags |= flag::PULLS;
        let (pull, whose, object) = (of.pull, of.of, of.object);
        self.then(Do::Algorithm, [pull, whose, object]);
        self.then(Do::Pulled, [handle(source)]);
    }

    pub fn pull_ended(&mut self, source: Ref<Source>) {
        if let (error, true) = self.came {
            return self.error_source(source, error);
        }
        let of = self.s.mem.edit(source);
        of.flags &= !flag::PULLS;
        if of.flags & flag::PULLS_AGAIN != 0 {
            of.flags &= !flag::PULLS_AGAIN;
            self.call_pull(source);
        }
    }

    pub fn start_ended(&mut self, source: Ref<Source>) {
        if let (error, true) = self.came {
            return self.error_source(source, error);
        }
        self.s.mem.edit(source).flags |= flag::STARTED;
        self.call_pull(source);
    }

    /// §4.9.3 ReadableStreamDefaultReaderRead.
    pub fn read(&mut self, reader: Ref<Reader>, ask: Value) -> Result<(), Stop> {
        let r = self.s.mem.get(reader).stream;
        self.s.mem.edit(r).is_disturbed = 1;
        if is(self.s.mem, r, State::Closed) {
            self.close_steps(ask, Value::HOLE);
        } else if is(self.s.mem, r, State::Errored) {
            let error = self.s.mem.get(r).error;
            self.error_steps(ask, error);
        } else {
            let source = self.s.mem.get(r).source;
            return self.pull_steps(source, ask);
        }
        Ok(())
    }

    /// [[PullSteps]] of the controller.
    pub fn pull_steps(&mut self, source: Ref<Source>, ask: Value) -> Result<(), Stop> {
        let of = self.s.mem.get(source);
        let (r, flags) = (of.stream, of.flags);
        if flags & flag::BYTES != 0 {
            return self.pull_bytes(source, ask);
        }
        if of.queue.is_empty() {
            self.add_ask(r, ask);
            self.call_pull(source);
            return Ok(());
        }
        let [chunk, size] = self.taken(source);
        let of = self.s.mem.edit(source);
        of.total = (of.total - size.as_number().expect("a size")).max(0.0);
        if flags & flag::CLOSES != 0 && of.queue.is_empty() {
            self.forget(source);
            self.close_readable(r);
        } else {
            self.call_pull(source);
        }
        self.then(Do::Chunk, [ask, chunk]);
        Ok(())
    }

    /// §4.9.4 ReadableStreamDefaultControllerCanCloseOrEnqueue.
    pub fn can_enqueue(&self, source: Ref<Source>) -> bool {
        let of = self.s.mem.get(source);
        of.flags & flag::CLOSES == 0 && is(self.s.mem, of.stream, State::Readable)
    }

    /// §4.9.4 ReadableStreamDefaultControllerEnqueue.
    pub fn enqueue(&mut self, source: Ref<Source>, chunk: Value) {
        if !self.can_enqueue(source) {
            return;
        }
        let r = self.s.mem.get(source).stream;
        if count(self.s.mem, r, false) > 0 {
            let ask = self.next_ask(r, false);
            self.then(Do::Chunk, [ask, chunk]);
            return self.then(Do::CallPull, [handle(source)]);
        }
        match self.s.mem.get(source).size {
            Value::HOLE => self.sized_as(source, chunk, 1.0),
            size => {
                self.then(Do::Call, [size, Value::UNDEFINED, chunk]);
                self.then(Do::Number, []);
                self.then(Do::Sized, [handle(source), chunk]);
            }
        }
    }

    pub fn sized(&mut self, source: Ref<Source>, chunk: Value) {
        match self.came {
            (error, true) => {
                self.error_source(source, error);

                self.refuse(error);
            }
            (size, false) => self.sized_as(
                source,
                chunk,
                size.as_number().expect("it was made a number"),
            ),
        }
    }

    fn sized_as(&mut self, source: Ref<Source>, chunk: Value, size: f64) {
        if !(size >= 0.0 && size.is_finite()) {
            let who = "Failed to execute 'enqueue' on 'ReadableStreamDefaultController'";
            let error = self.range_error(&format!("{who}: {NO_SIZE}"));
            self.error_source(source, error);
            return self.refuse(error);
        }
        let queue = std::mem::take(&mut self.s.mem.edit(source).queue)
            .extend(self.s.mem, [chunk, Value::number(size)]);
        let of = self.s.mem.edit(source);
        (of.queue, of.total) = (queue, of.total + size);
        self.call_pull(source);
    }

    /// The task ends with the error once the tasks that it pushed are done.
    pub fn refuse(&mut self, error: Value) {
        self.then(Do::Fail, [error]);
    }

    /// §4.9.4 ReadableStreamDefaultControllerClose.
    pub fn close_default(&mut self, source: Ref<Source>) {
        if !self.can_enqueue(source) {
            return;
        }
        let of = self.s.mem.edit(source);
        of.flags |= flag::CLOSES;
        if of.queue.is_empty() {
            let r = of.stream;
            self.forget(source);
            self.close_readable(r);
        }
    }

    /// Who asked gets a chunk.
    pub fn chunk(&mut self, ask: Value, chunk: Value) -> Result<(), Stop> {
        let (who, with, more) = who(self.s.mem, ask);
        match who {
            Asker::Read => {
                let result = self.result(chunk, false);
                self.then(Do::Settle, [with, result]);
            }
            Asker::Next => self.then(Do::Settle, [with, chunk]),
            Asker::Tee => {
                // A microtask later, so that an error of the stream that is known by then goes first.
                let turn = self.resolved();
                self.upon(turn, Do::TeeChunk, [with, chunk, more]);
            }
            Asker::Pipe => self.pipe_chunk(pipe::at(with), chunk),
            Asker::Body => self.body_chunk(with, chunk),
        }
        Ok(())
    }

    /// Who asked hears that the stream is closed. `chunk`: a hole of a default reader's.
    pub fn close_steps(&mut self, ask: Value, chunk: Value) {
        let (who, with, more) = who(self.s.mem, ask);
        match who {
            Asker::Read => {
                let chunk = if chunk == Value::HOLE {
                    Value::UNDEFINED
                } else {
                    chunk
                };
                let result = self.result(chunk, true);
                self.then(Do::Settle, [with, result]);
            }
            Asker::Next => {
                if !self.s.mem.get(reader(more)).stream.is_none() {
                    self.release(reader(more));
                }
                // No chunk is a hole.
                self.s.interpreter.fulfil(self.s.mem, with, Value::HOLE);
            }
            Asker::Tee => self.tee_closed(tee::at(with), chunk, more),
            Asker::Pipe => {}
            Asker::Body => self.body_done(with),
        }
    }

    pub fn error_steps(&mut self, ask: Value, error: Value) {
        let (who, with, more) = who(self.s.mem, ask);
        match who {
            Asker::Read => self.reject(with, error),
            Asker::Next => {
                self.reject(with, error);
                if !self.s.mem.get(reader(more)).stream.is_none() {
                    self.release(reader(more));
                }
            }
            Asker::Tee => tee::reads_no_more(self.s.mem, tee::at(with)),
            Asker::Pipe => {}
            Asker::Body => self.body_failed(with),
        }
    }
}

pub const NO_SIZE: &str = "The return value of a queuing strategy's size function must be a finite, non-NaN, non-negative number";

/// A controller of the stream, which it has from now on.
fn make_source(cx: &mut Cx<'_, '_, '_>, r: Ref<Readable>, is_bytes: bool, most: f64) {
    let (interpreter, mem) = (&mut *cx.s.interpreter, &mut *cx.s.mem);
    let source = mem.make::<Source>(0).0;
    let home = if is_bytes {
        Home::ReadableByteStreamController
    } else {
        Home::ReadableStreamDefaultController
    };
    let object = Value::object(platform::make(interpreter, mem, home, handle(source)));
    let of = mem.edit(source);
    of.flags = if is_bytes { flag::BYTES } else { 0 };
    (of.stream, of.object, of.most) = (r, object, most);
    (of.size, of.of, of.pull, of.cancel) = (Value::HOLE, Value::HOLE, Value::HOLE, Value::HOLE);
    (of.request, of.request_object) = (Value::HOLE, Value::HOLE);
    mem.edit(r).source = source;
}

/// A stream that no page made, whose start has nothing to do: §4.9.1 CreateReadableStream and CreateReadableByteStream. `start`: the
/// promise it waits for, or undefined.
impl Cx<'_, '_, '_> {
    pub fn create_readable(
        &mut self,
        is_bytes: bool,
        most: f64,
        [pull, cancel, of, size]: [Value; 4],
        start: Value,
    ) -> Ref<Readable> {
        let r = self.new_readable(is_bytes, most);
        let source = self.s.mem.get(r).source;
        let new = self.s.mem.edit(source);
        (new.pull, new.cancel, new.of, new.size) = (pull, cancel, of, size);
        let promise = if start == Value::UNDEFINED {
            self.resolved()
        } else {
            start
        };
        self.upon(promise, Do::StartEnded, [handle(source)]);
        r
    }
}

fn this(call: &Call<'_, '_>) -> Value {
    of(call.mem, call.this)
}

/// A context for what a member does itself at once.
pub fn at_once<R>(
    s: &mut Step<'_, '_>,
    run: impl FnOnce(&mut Cx<'_, '_, '_>) -> R,
) -> (R, Vec<super::Task>) {
    let mut cx = Cx {
        s,
        todo: Vec::new(),
        came: (Value::UNDEFINED, false),
        gives: (Value::UNDEFINED, false),
        drops: false,
    };
    let result = run(&mut cx);
    (result, cx.todo)
}

/// The machine does what a member pushed, and the member gives `gives`.
pub fn goes_on(s: &mut Step<'_, '_>, mut tasks: Vec<super::Task>, gives: Value) -> Next {
    if tasks.is_empty() {
        return Next::Return(gives);
    }
    tasks.push(task(Do::Give, [gives]));
    let (machine, given) = super::doing(s.interpreter.store, s.mem, &tasks);
    s.run_last(machine, given)
}

const LOCKED: &str = "ReadableStreamDefaultReader constructor can only accept readable streams that are not yet locked to a reader";
const LOCKED_BYOB: &str = "ReadableStreamBYOBReader constructor can only accept readable streams that are not yet locked to a reader";
const NO_BYTES: &str = "Cannot use a BYOB reader with a non-byte stream";

/// The object of a new reader of the stream.
fn read_by(s: &mut Step<'_, '_>, r: Ref<Readable>, is_byob: bool) -> Result<Ref<Object>, Next> {
    if is_locked(s.mem, r) {
        return Err(next_type_error(
            s,
            if is_byob { LOCKED_BYOB } else { LOCKED },
        ));
    }
    let source = s.mem.get(r).source;
    if is_byob && s.mem.get(source).flags & flag::BYTES == 0 {
        return Err(next_type_error(s, NO_BYTES));
    }
    let reader = at_once(s, |cx| cx.acquire(r, is_byob)).0;
    let home = if is_byob {
        Home::ReadableStreamBYOBReader
    } else {
        Home::ReadableStreamDefaultReader
    };
    Ok(platform::make(s.interpreter, s.mem, home, handle(reader)))
}

/// The constructor of a reader.
pub fn new_reader(s: &mut Step<'_, '_>, is_byob: bool) -> Next {
    let r = stream(of(s.mem, s.given(0)));
    match read_by(s, r, is_byob) {
        Ok(made) => super::made(s, made),
        Err(next) => next,
    }
}

const fn steps(name: &'static str, own: u8, run: fn(&mut Step<'_, '_>) -> Next) -> Built {
    Built {
        name,
        does: Act::Steps(own, run),
        sets: None,
    }
}

pub const READABLE: &[Built] = &[
    steps(NEW, 1, construct),
    does("locked", |call| {
        let r = stream(this(call));
        Ok(Value::boolean(is_locked(call.mem, r)))
    }),
    does("cancel", |call| {
        let (r, reason) = (this(call), super::any(call));
        if is_locked(call.mem, stream(r)) {
            return Err(type_error(call, "Cannot cancel a locked stream"));
        }
        Err(doing(call, &[task(Do::Cancel, [r, reason])]))
    }),
    steps("getReader", 0, |s| {
        let r = stream(of(s.mem, s.at(B)));
        let is_byob = s.mem.get(Row::at(s.given(0))).cells.get(s.mem, 0) != Some(Value::HOLE);
        match read_by(s, r, is_byob) {
            Ok(made) => Next::Return(Value::object(made)),
            Err(next) => next,
        }
    }),
    steps("pipeThrough", 0, |s| {
        let cells = *s.mem.get(Row::at(s.given(0))).cells;
        let pair = [0, 1].map(|i| cells.get(s.mem, i).expect("both are required"));
        let (from, to) = (
            stream(of(s.mem, s.at(B))),
            writable::stream(of(s.mem, pair[1])),
        );
        if is_locked(s.mem, from) {
            return next_type_error(s, "Cannot pipe a locked stream");
        }
        if writable::is_locked(s.mem, to) {
            return next_type_error(s, "parameter 1's 'writable' is locked");
        }
        let options = pipe::Options::of(s.mem, s.given(1));
        let (promise, tasks) = at_once(s, |cx| cx.pipe(from, to, options));
        s.interpreter.handle(s.mem, promise);
        goes_on(s, tasks, pair[0])
    }),
    steps("pipeTo", 0, |s| {
        let (from, to) = (
            stream(of(s.mem, s.at(B))),
            writable::stream(of(s.mem, s.given(0))),
        );
        if is_locked(s.mem, from) {
            return next_type_error(s, "Cannot pipe a locked stream");
        }
        if writable::is_locked(s.mem, to) {
            return next_type_error(s, "Cannot pipe to a locked stream");
        }
        let options = pipe::Options::of(s.mem, s.given(1));
        let (promise, tasks) = at_once(s, |cx| cx.pipe(from, to, options));
        goes_on(s, tasks, promise)
    }),
    steps("tee", 0, |s| {
        let r = stream(of(s.mem, s.at(B)));
        if is_locked(s.mem, r) {
            return next_type_error(s, LOCKED);
        }
        let ([one, two], tasks) = at_once(s, |cx| cx.tee(r));
        let both = [one, two].map(|r| s.mem.get(r).object);
        let list = List::default().extend(s.mem, both);
        let array = s.array(list);
        goes_on(s, tasks, array)
    }),
    steps("values", 0, |s| {
        let r = stream(of(s.mem, s.at(B)));
        let keeps = s.mem.get(Row::at(s.given(0))).cells.get(s.mem, 0) == Some(Value::TRUE);
        if is_locked(s.mem, r) {
            return next_type_error(s, LOCKED);
        }
        let reader = at_once(s, |cx| cx.acquire(r, false)).0;
        Next::Return(iterate::iterator(s.interpreter, s.mem, reader, keeps))
    }),
];

/// `new ReadableStream(underlyingSource, strategy)`.
fn construct(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        return strategy::read(s, strategy::Of::Readable, OWN, 1);
    }
    let settings = *s.mem.get(s.row(OWN)).cells;
    let setting = |mem: &Mem, i| settings.get(mem, i).unwrap_or(Value::HOLE);
    let is_bytes = setting(s.mem, strategy::BYTES) == Value::TRUE;
    let chunk = setting(s.mem, strategy::CHUNK).as_number();
    if chunk == Some(0.0) {
        let why = "Failed to construct 'ReadableStream': autoAllocateChunkSize cannot be 0";
        return s.type_error(why);
    }
    let otherwise = if is_bytes { 0.0 } else { 1.0 };
    let (most, size) = strategy::strategy(s.mem, settings, 0, otherwise);
    let r = at_once(s, |cx| cx.new_readable(is_bytes, most)).0;
    let start = setting(s.mem, strategy::START);
    let [pull, cancel] = [0, 1].map(|i| setting(s.mem, strategy::FIRST + i));
    let (given, source) = (s.given(0), s.mem.get(r).source);
    let of = s.mem.edit(source);
    of.chunk = chunk.map_or(0, |v| v.min(4294967295.0) as u32);
    (of.size, of.of, of.pull, of.cancel) = (size, given, pull, cancel);
    let (controller, object) = (of.object, s.mem.get(r).object);
    let object = object.as_object().expect("a new stream");
    let object = match super::made(s, object) {
        Next::Return(object) => object,
        other => return other,
    };
    let tasks = [
        task(Do::Algorithm, [start, given, controller]),
        task(Do::Started, [handle(source)]),
        task(Do::Give, [object]),
    ];
    let (machine, given) = super::doing(s.interpreter.store, s.mem, &tasks);
    s.run_last(machine, given)
}

const GONE: &str = "This readable stream reader has been released and cannot be used to read from its previous owner stream";

pub fn closed(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let reader = reader(this(call));
    Ok(call.mem.get(reader).closed)
}

pub fn cancel_reader(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (reader, reason) = (reader(this(call)), super::any(call));
    let r = call.mem.get(reader).stream;
    if r.is_none() {
        return Err(type_error(
            call,
            "This readable stream reader has been released and cannot be used to cancel its previous owner stream",
        ));
    }
    Err(doing(call, &[task(Do::Cancel, [handle(r), reason])]))
}

pub fn release_lock(s: &mut Step<'_, '_>) -> Next {
    let reader = reader(of(s.mem, s.at(B)));
    if s.mem.get(reader).stream.is_none() {
        return Next::Return(Value::UNDEFINED);
    }
    let tasks = at_once(s, |cx| cx.release(reader)).1;
    goes_on(s, tasks, Value::UNDEFINED)
}

pub const DEFAULT_READER: &[Built] = &[
    steps(NEW, 0, |s| new_reader(s, false)),
    does("closed", closed),
    does("cancel", cancel_reader),
    steps("releaseLock", 0, release_lock),
    does("read", |call| {
        let me = this(call);
        if call.mem.get(reader(me)).stream.is_none() {
            return Err(type_error(call, GONE));
        }
        let promise = call.interpreter.new_promise(call.mem);
        let ask = asker(call.mem, Asker::Read, [promise]);
        Err(doing(
            call,
            &[task(Do::Read, [me, ask]), task(Do::Give, [promise])],
        ))
    }),
];

/// [[strategyHWM]] less what the queue has, null of a stream with an error and 0 of one that is closed.
pub fn desired(mem: &Mem, source: Ref<Source>) -> Value {
    let of = mem.get(source);
    match mem.get(of.stream).state {
        state if state == State::Errored as u32 => Value::NULL,
        state if state == State::Closed as u32 => Value::int(0),
        _ => Value::number(of.most - of.total),
    }
}

/// Why nothing goes into the queue any more.
pub fn shut(mem: &Mem, source: Ref<Source>) -> &'static str {
    if is(mem, mem.get(source).stream, State::Errored) {
        "Cannot enqueue a chunk into an errored readable stream"
    } else {
        "Cannot enqueue a chunk into a readable stream that is closed or has been requested to be closed"
    }
}

pub const DEFAULT_CONTROLLER: &[Built] = &[
    does("desiredSize", |call| {
        Ok(desired(call.mem, source(this(call))))
    }),
    does("close", |call| {
        let me = this(call);
        if !at(call.mem, source(me)) {
            let why = if is(call.mem, call.mem.get(source(me)).stream, State::Errored) {
                "Cannot close an errored readable stream"
            } else {
                "Cannot close a readable stream that has already been requested to be closed"
            };
            return Err(type_error(call, why));
        }
        Err(doing(
            call,
            &[
                task(Do::CloseDefault, [me]),
                task(Do::Give, [Value::UNDEFINED]),
            ],
        ))
    }),
    does("enqueue", |call| {
        let (me, chunk) = (this(call), super::any(call));
        if !at(call.mem, source(me)) {
            let why = shut(call.mem, source(me));
            return Err(type_error(call, why));
        }
        Err(doing(call, &[task(Do::Enqueue, [me, chunk])]))
    }),
    does("error", error_controller),
];

/// Whether something may go into the queue.
fn at(mem: &Mem, source: Ref<Source>) -> bool {
    let of = mem.get(source);
    of.flags & flag::CLOSES == 0 && is(mem, of.stream, State::Readable)
}

pub fn error_controller(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (me, error) = (this(call), super::any(call));
    Err(doing(
        call,
        &[
            task(Do::ErrorSource, [me, error]),
            task(Do::Give, [Value::UNDEFINED]),
        ],
    ))
}
