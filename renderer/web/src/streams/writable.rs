//! Streams §5 Writable streams: the stream, its writer and its controller.

use super::readable::{NO_SIZE, handle, of};
use super::{Cx, Do, does as doing, readable, strategy, task};
use crate::abort;
use crate::given::Given;
use crate::member::{Act, Built, NEW, does, next_type_error, type_error};
use crate::platform;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::machine::{B, Next, OWN, Step};
use renderer_js::object::{ObjectValue, tag};

record! {
    /// §5.2.2 Internal slots of a WritableStream, and §5.4.2 those of its controller, which it has for as long as it is there.
    pub struct Writable = 85 {
        gap: u16,
        /// A `State`.
        state: u32,
        pub object: Value,
        pub error: Value,
        /// None where the stream is not locked.
        pub writer: Ref<Writer>,
        /// The promises of the writes that did not begin.
        requests: List<Value>,
        /// The promise of the write that is under way, of a close that waits, and of one that is under way, or holes.
        writes: Value,
        close: Value,
        closes: Value,
        /// [[pendingAbortRequest]]: its promise or a hole, and its reason.
        aborts: Value,
        reason: Value,
        was_erroring: u32,
        has_pressure: u32,
        is_started: u32,
        gap2: u32,
        pub controller: Value,
        /// An AbortSignal.
        signal: Value,
        /// A chunk and its size by turns; a hole for the end.
        queue: List<Value>,
        total: f64,
        most: f64,
        /// The algorithms, and what the functions of a page have as `this`.
        size: Value,
        of: Value,
        write: Value,
        end: Value,
        abort: Value,
    }
}

record! {
    /// §5.3.2 Internal slots of a WritableStreamDefaultWriter.
    pub struct Writer = 86 {
        gap: u16,
        gap2: u32,
        /// None once it was released.
        pub stream: Ref<Writable>,
        pub closed: Value,
        pub ready: Value,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum State {
    Writable = 0,
    Erroring,
    Closed,
    Errored,
}

pub fn stream(v: Value) -> Ref<Writable> {
    v.as_handle::<{ tag::STATE }, _>()
        .expect("a writable stream")
}

pub fn writer(v: Value) -> Ref<Writer> {
    v.as_handle::<{ tag::STATE }, _>().expect("a writer")
}

pub fn is(mem: &Mem, r: Ref<Writable>, state: State) -> bool {
    mem.get(r).state == state as u32
}

pub fn is_locked(mem: &Mem, r: Ref<Writable>) -> bool {
    !mem.get(r).writer.is_none()
}

/// §5.5.2 WritableStreamCloseQueuedOrInFlight.
pub fn is_closing(mem: &Mem, r: Ref<Writable>) -> bool {
    let of = mem.get(r);
    of.close != Value::HOLE || of.closes != Value::HOLE
}

/// §5.5.3 WritableStreamDefaultWriterGetDesiredSize.
pub fn desired(mem: &Mem, r: Ref<Writable>) -> Value {
    let of = mem.get(r);
    match of.state {
        state if state == State::Writable as u32 => Value::number(of.most - of.total),
        state if state == State::Closed as u32 => Value::int(0),
        _ => Value::NULL,
    }
}

/// The algorithms of a sink: write, close, abort, and what they belong to.
pub type Algorithms = [Value; 4];

impl Cx<'_, '_, '_> {
    /// A stream with its controller. Its start is to follow: `Do::SinkStarted`.
    pub fn new_writable(
        &mut self,
        [write, end, abort, whose]: Algorithms,
        size: Value,
        most: f64,
    ) -> Ref<Writable> {
        let (interpreter, mem) = (&mut *self.s.interpreter, &mut *self.s.mem);
        let r = mem.make::<Writable>(0).0;
        let object = Value::object(platform::make(
            interpreter,
            mem,
            Home::WritableStream,
            handle(r),
        ));
        let home = Home::WritableStreamDefaultController;
        let controller = Value::object(platform::make(interpreter, mem, home, handle(r)));
        let signal = Value::object(abort::make(interpreter, mem, Value::HOLE));
        let of = mem.edit(r);
        (of.object, of.controller, of.signal, of.error) =
            (object, controller, signal, Value::UNDEFINED);
        (of.writes, of.close, of.closes, of.aborts) =
            (Value::HOLE, Value::HOLE, Value::HOLE, Value::HOLE);
        (of.write, of.end, of.abort, of.of, of.size) = (write, end, abort, whose, size);
        of.most = most;
        of.has_pressure = u32::from(most <= 0.0);
        r
    }

    /// §5.5.1 CreateWritableStream, with a start that comes to the promise.
    pub fn create_writable(
        &mut self,
        algorithms: Algorithms,
        size: Value,
        most: f64,
        start: Value,
    ) -> Ref<Writable> {
        let r = self.new_writable(algorithms, size, most);
        self.upon(start, Do::SinkStartEnded, [handle(r)]);
        r
    }

    pub fn sink_start_ended(&mut self, r: Ref<Writable>) {
        self.s.mem.edit(r).is_started = 1;
        match self.came {
            (error, true) => self.deal(r, error),
            _ => self.advance(r),
        }
    }

    /// §5.5.1 SetUpWritableStreamDefaultWriter, of a stream that is not locked.
    pub fn acquire_writer(&mut self, r: Ref<Writable>) -> Ref<Writer> {
        debug_assert!(
            !is_locked(self.s.mem, r),
            "a stream has one writer at a time"
        );
        let of = self.s.mem.get(r);
        let (state, error) = (of.state, of.error);
        let waits = of.has_pressure != 0 && !is_closing(self.s.mem, r);
        let (ready, closed) = if state == State::Writable as u32 {
            let ready = if waits {
                self.promise()
            } else {
                self.resolved()
            };
            (ready, self.promise())
        } else if state == State::Closed as u32 {
            (self.resolved(), self.resolved())
        } else {
            let ready = self.rejected(error);
            self.handled(ready);
            if state == State::Erroring as u32 {
                (ready, self.promise())
            } else {
                let closed = self.rejected(error);
                self.handled(closed);
                (ready, closed)
            }
        };
        let (writer, new) = self.s.mem.make::<Writer>(0);
        (new.stream, new.closed, new.ready) = (r, closed, ready);
        self.s.mem.edit(r).writer = writer;
        writer
    }

    /// §5.5.3 WritableStreamDefaultWriterEnsureReadyPromiseRejected.
    fn ready_rejected(&mut self, writer: Ref<Writer>, error: Value) {
        let ready = self.s.mem.get(writer).ready;
        if self.is_pending(ready) {
            self.reject(ready, error);
        } else {
            let ready = self.rejected(error);
            self.s.mem.edit(writer).ready = ready;
        }
        let ready = self.s.mem.get(writer).ready;
        self.handled(ready);
    }

    /// §5.5.3 WritableStreamDefaultWriterRelease.
    pub fn release_writer(&mut self, writer: Ref<Writer>) {
        let r = self.s.mem.get(writer).stream;
        let error = self.type_error("This writable stream writer has been released and cannot be used to monitor the stream's state");
        self.ready_rejected(writer, error);
        let closed = self.s.mem.get(writer).closed;
        if self.is_pending(closed) {
            self.reject(closed, error);
        } else {
            let closed = self.rejected(error);
            self.s.mem.edit(writer).closed = closed;
        }
        let closed = self.s.mem.get(writer).closed;
        self.handled(closed);
        self.s.mem.edit(r).writer = Ref::NONE;
        self.s.mem.edit(writer).stream = Ref::NONE;
    }

    /// §5.5.1 WritableStreamAbort, which comes to a promise.
    pub fn abort(&mut self, r: Ref<Writable>, reason: Value) {
        if is(self.s.mem, r, State::Closed) || is(self.s.mem, r, State::Errored) {
            let promise = self.resolved();
            return self.give(promise);
        }
        let signal = self.s.mem.get(r).signal;
        self.then(Do::Signal, [signal, reason]);
        self.then(Do::AbortSignalled, [handle(r), reason]);
    }

    /// The rest, behind the page's listeners of the signal.
    pub fn abort_signalled(&mut self, r: Ref<Writable>, reason: Value) {
        if is(self.s.mem, r, State::Closed) || is(self.s.mem, r, State::Errored) {
            let promise = self.resolved();
            return self.give(promise);
        }
        let aborts = self.s.mem.get(r).aborts;
        if aborts != Value::HOLE {
            return self.give(aborts);
        }
        let was_erroring = is(self.s.mem, r, State::Erroring);
        let promise = self.promise();
        let of = self.s.mem.edit(r);
        (of.aborts, of.was_erroring) = (promise, was_erroring.into());
        of.reason = if was_erroring {
            Value::UNDEFINED
        } else {
            reason
        };
        if !was_erroring {
            self.start_erroring(r, reason);
        }
        self.then(Do::Give, [promise]);
    }

    /// §5.5.1 WritableStreamClose, of a stream that no close waits for.
    pub fn close_writable(&mut self, r: Ref<Writable>) -> Value {
        let promise = self.promise();
        let of = self.s.mem.edit(r);
        of.close = promise;
        let (writer, waits) = (
            of.writer,
            of.has_pressure != 0 && of.state == State::Writable as u32,
        );
        if let Some(writer) = writer.some().filter(|_| waits) {
            let ready = self.s.mem.get(writer).ready;
            self.fulfil(ready);
        }
        let queue = self
            .s
            .mem
            .get(r)
            .queue
            .extend(self.s.mem, [Value::HOLE, Value::int(0)]);
        self.s.mem.edit(r).queue = queue;
        self.advance(r);
        promise
    }

    /// §5.5.3 WritableStreamDefaultWriterCloseWithErrorPropagation.
    pub fn writer_close(&mut self, r: Ref<Writable>) -> Value {
        if is_closing(self.s.mem, r) || is(self.s.mem, r, State::Closed) {
            return self.resolved();
        }
        if is(self.s.mem, r, State::Errored) {
            let error = self.s.mem.get(r).error;
            return self.rejected(error);
        }
        self.close_writable(r)
    }

    /// §5.5.2 WritableStreamDealWithRejection.
    fn deal(&mut self, r: Ref<Writable>, error: Value) {
        if is(self.s.mem, r, State::Writable) {
            self.start_erroring(r, error);
        } else {
            debug_assert!(is(self.s.mem, r, State::Erroring));
            self.finish_erroring(r);
        }
    }

    /// §5.5.2 WritableStreamStartErroring.
    pub fn start_erroring(&mut self, r: Ref<Writable>, reason: Value) {
        let of = self.s.mem.edit(r);
        (of.state, of.error) = (State::Erroring as u32, reason);
        let is_busy = of.writes != Value::HOLE || of.closes != Value::HOLE;
        let (writer, is_started) = (of.writer, of.is_started != 0);
        if let Some(writer) = writer.some() {
            self.ready_rejected(writer, reason);
        }
        if !is_busy && is_started {
            self.finish_erroring(r);
        }
    }

    /// §5.5.2 WritableStreamFinishErroring.
    fn finish_erroring(&mut self, r: Ref<Writable>) {
        let of = self.s.mem.edit(r);
        of.state = State::Errored as u32;
        (of.queue, of.total) = (List::default(), 0.0);
        let (requests, error) = (std::mem::take(&mut of.requests), of.error);
        for i in 0..requests.len() {
            let promise = requests.get(self.s.mem, i).expect("inside the list");
            self.reject(promise, error);
        }
        let of = self.s.mem.edit(r);
        let aborts = std::mem::replace(&mut of.aborts, Value::HOLE);
        let (was_erroring, reason) = (of.was_erroring != 0, of.reason);
        if aborts == Value::HOLE {
            return self.reject_closed(r);
        }
        if was_erroring {
            self.reject(aborts, error);
            return self.reject_closed(r);
        }
        let (abort, whose) = (self.s.mem.get(r).abort, self.s.mem.get(r).of);
        self.then(Do::Algorithm, [abort, whose, reason]);
        self.then(Do::AbortStepped, [handle(r), aborts]);
    }

    /// Behind [[AbortSteps]].
    pub fn abort_stepped(&mut self, r: Ref<Writable>, aborts: Value) {
        self.forget_sink(r);
        let promise = self.promised();
        self.upon(promise, Do::AbortEnded, [handle(r), aborts]);
    }

    pub fn abort_ended(&mut self, r: Ref<Writable>, aborts: Value) {
        self.forward(aborts);
        self.reject_closed(r);
    }

    /// §5.5.2 WritableStreamRejectCloseAndClosedPromiseIfNeeded.
    fn reject_closed(&mut self, r: Ref<Writable>) {
        let of = self.s.mem.edit(r);
        let close = std::mem::replace(&mut of.close, Value::HOLE);
        let (error, writer) = (of.error, of.writer);
        if close != Value::HOLE {
            self.reject(close, error);
        }
        if let Some(writer) = writer.some() {
            let closed = self.s.mem.get(writer).closed;
            self.reject(closed, error);
            self.handled(closed);
        }
    }

    /// §5.5.4 WritableStreamDefaultControllerClearAlgorithms.
    pub fn forget_sink(&mut self, r: Ref<Writable>) {
        let of = self.s.mem.edit(r);
        (of.write, of.end, of.abort) = (Value::HOLE, Value::HOLE, Value::HOLE);
        (of.size, of.of) = (Value::HOLE, Value::HOLE);
    }

    /// §5.5.4 WritableStreamDefaultControllerErrorIfNeeded.
    pub fn error_sink(&mut self, r: Ref<Writable>, error: Value) {
        if is(self.s.mem, r, State::Writable) {
            self.forget_sink(r);
            self.start_erroring(r, error);
        }
    }

    /// §5.5.2 WritableStreamUpdateBackpressure, with §5.5.4 WritableStreamDefaultControllerGetBackpressure.
    fn update_pressure(&mut self, r: Ref<Writable>) {
        let of = self.s.mem.get(r);
        if is_closing(self.s.mem, r) || of.state != State::Writable as u32 {
            return;
        }
        let has = of.most - of.total <= 0.0;
        let (had, writer) = (of.has_pressure != 0, of.writer);
        if let Some(writer) = writer.some().filter(|_| has != had) {
            if has {
                let ready = self.promise();
                self.s.mem.edit(writer).ready = ready;
            } else {
                let ready = self.s.mem.get(writer).ready;
                self.fulfil(ready);
            }
        }
        self.s.mem.edit(r).has_pressure = has.into();
    }

    /// §5.5.3 WritableStreamDefaultWriterWrite, which comes to a promise.
    pub fn write(&mut self, writer: Ref<Writer>, chunk: Value) {
        let r = self.s.mem.get(writer).stream;
        match self.s.mem.get(r).size {
            Value::HOLE => {
                self.came = (Value::int(1), false);
                self.write_sized(writer, r, chunk);
            }
            size => {
                self.then(Do::Call, [size, Value::UNDEFINED, chunk]);
                self.then(Do::Number, []);
                self.then(Do::WriteSized, [handle(writer), handle(r), chunk]);
            }
        }
    }

    pub fn write_sized(&mut self, writer: Ref<Writer>, r: Ref<Writable>, chunk: Value) {
        let size = match self.came {
            (error, true) => {
                self.error_sink(r, error);
                1.0
            }
            (size, false) => size.as_number().expect("it was made a number"),
        };
        let refused = if self.s.mem.get(writer).stream != r {
            Some(self.type_error(
                "This writable stream writer has been released and cannot be used to write",
            ))
        } else if is(self.s.mem, r, State::Errored) {
            Some(self.s.mem.get(r).error)
        } else if is_closing(self.s.mem, r) || is(self.s.mem, r, State::Closed) {
            let what = if is(self.s.mem, r, State::Closed) {
                "CLOSED"
            } else {
                "closing"
            };
            Some(self.type_error(&format!("Cannot write to a {what} writable stream")))
        } else if is(self.s.mem, r, State::Erroring) {
            Some(self.s.mem.get(r).error)
        } else {
            None
        };
        if let Some(error) = refused {
            let promise = self.rejected(error);
            return self.then(Do::Give, [promise]);
        }
        let promise = self.promise();
        let requests = self.s.mem.get(r).requests.push(self.s.mem, promise);
        self.s.mem.edit(r).requests = requests;
        // §5.5.4 WritableStreamDefaultControllerWrite.
        if !(size >= 0.0 && size.is_finite()) {
            let who = "Failed to execute 'write' on 'WritableStreamDefaultWriter'";
            let error = self.range_error(&format!("{who}: {NO_SIZE}"));
            self.error_sink(r, error);
        } else {
            let queue = self
                .s
                .mem
                .get(r)
                .queue
                .extend(self.s.mem, [chunk, Value::number(size)]);
            let of = self.s.mem.edit(r);
            (of.queue, of.total) = (queue, of.total + size);
            self.update_pressure(r);
            self.advance(r);
        }
        self.then(Do::Give, [promise]);
    }

    /// §5.5.4 WritableStreamDefaultControllerAdvanceQueueIfNeeded.
    pub fn advance(&mut self, r: Ref<Writable>) {
        let of = self.s.mem.get(r);
        if of.is_started == 0 || of.writes != Value::HOLE {
            return;
        }
        if of.state == State::Erroring as u32 {
            return self.finish_erroring(r);
        }
        let Some(chunk) = of.queue.get(self.s.mem, 0) else {
            return;
        };
        let (write, end, whose, controller, requests) =
            (of.write, of.end, of.of, of.controller, of.requests);
        if chunk == Value::HOLE {
            // §5.5.4 WritableStreamDefaultControllerProcessClose.
            let of = self.s.mem.edit(r);
            of.closes = std::mem::replace(&mut of.close, Value::HOLE);
            self.dequeue(r);
            self.then(Do::Algorithm, [end, whose]);
            return self.then(Do::Closed, [handle(r)]);
        }
        // §5.5.4 WritableStreamDefaultControllerProcessWrite.
        let first = requests
            .get(self.s.mem, 0)
            .expect("each chunk has its request");
        let rest: Vec<Value> = (1..requests.len())
            .filter_map(|i| requests.get(self.s.mem, i))
            .collect();
        let rest = List::default().extend(self.s.mem, rest);
        let of = self.s.mem.edit(r);
        (of.requests, of.writes) = (rest, first);
        self.then(Do::Algorithm, [write, whose, chunk, controller]);
        self.then(Do::Written, [handle(r)]);
    }

    fn dequeue(&mut self, r: Ref<Writable>) {
        let queue = self.s.mem.get(r).queue;
        if queue.is_empty() {
            // An error emptied it.
            return;
        }
        let size = queue
            .get(self.s.mem, 1)
            .and_then(|v| v.as_number())
            .expect("a size");
        let rest: Vec<Value> = (2..queue.len())
            .filter_map(|i| queue.get(self.s.mem, i))
            .collect();
        let rest = List::default().extend(self.s.mem, rest);
        let of = self.s.mem.edit(r);
        (of.queue, of.total) = (rest, (of.total - size).max(0.0));
    }

    pub fn write_ended(&mut self, r: Ref<Writable>) {
        let writes = std::mem::replace(&mut self.s.mem.edit(r).writes, Value::HOLE);
        if let (error, true) = self.came {
            if is(self.s.mem, r, State::Writable) {
                self.forget_sink(r);
            }
            self.reject(writes, error);
            return self.deal(r, error);
        }
        self.fulfil(writes);
        self.dequeue(r);
        self.update_pressure(r);
        self.advance(r);
    }

    pub fn close_ended(&mut self, r: Ref<Writable>) {
        let of = self.s.mem.edit(r);
        let closes = std::mem::replace(&mut of.closes, Value::HOLE);
        let aborts = std::mem::replace(&mut of.aborts, Value::HOLE);
        if let (error, true) = self.came {
            // §5.5.2 WritableStreamFinishInFlightCloseWithError.
            self.reject(closes, error);
            if aborts != Value::HOLE {
                self.reject(aborts, error);
            }
            return self.deal(r, error);
        }
        // §5.5.2 WritableStreamFinishInFlightClose.
        self.fulfil(closes);
        if aborts != Value::HOLE {
            self.fulfil(aborts);
        }
        let of = self.s.mem.edit(r);
        if of.state == State::Erroring as u32 {
            of.error = Value::UNDEFINED;
        }
        of.state = State::Closed as u32;
        if let Some(writer) = of.writer.some() {
            let closed = self.s.mem.get(writer).closed;
            self.fulfil(closed);
        }
    }
}

const LOCKED: &str = "Cannot create writer when WritableStream is locked";

const fn steps(name: &'static str, own: u8, run: fn(&mut Step<'_, '_>) -> Next) -> Built {
    Built {
        name,
        does: Act::Steps(own, run),
        sets: None,
    }
}

fn this(call: &Call<'_, '_>) -> Value {
    of(call.mem, call.this)
}

/// A new writer of the stream.
fn write_by(
    s: &mut Step<'_, '_>,
    r: Ref<Writable>,
) -> Result<Ref<renderer_js::object::Object>, Next> {
    if is_locked(s.mem, r) {
        return Err(next_type_error(s, LOCKED));
    }
    let writer = readable::at_once(s, |cx| cx.acquire_writer(r)).0;
    let home = Home::WritableStreamDefaultWriter;
    Ok(platform::make(s.interpreter, s.mem, home, handle(writer)))
}

pub const WRITABLE: &[Built] = &[
    steps(NEW, 1, construct),
    does("locked", |call| {
        let r = stream(this(call));
        Ok(Value::boolean(is_locked(call.mem, r)))
    }),
    does("abort", |call| {
        let (me, reason) = (this(call), super::any(call));
        if is_locked(call.mem, stream(me)) {
            return Err(type_error(call, "Cannot abort a locked stream"));
        }
        Err(doing(call, &[task(Do::Abort, [me, reason])]))
    }),
    does("close", |call| {
        let me = this(call);
        if is_locked(call.mem, stream(me)) {
            return Err(type_error(call, "Cannot close a locked stream"));
        }
        if let Some(stop) = cannot_close(call, stream(me)) {
            return Err(stop);
        }
        Err(doing(call, &[task(Do::CloseWritable, [me])]))
    }),
    steps("getWriter", 0, |s| {
        let r = stream(of(s.mem, s.at(B)));
        match write_by(s, r) {
            Ok(made) => Next::Return(Value::object(made)),
            Err(next) => next,
        }
    }),
];

/// Why the stream cannot be closed, as Chrome 159 says it.
fn cannot_close(call: &mut Call<'_, '_>, r: Ref<Writable>) -> Option<Stop> {
    let state = [(State::Closed, "a CLOSED"), (State::Errored, "a ERRORED")];
    if let Some((_, state)) = state.iter().find(|(state, _)| is(call.mem, r, *state)) {
        let why = format!("Cannot close {state} writable stream");
        return Some(call.type_error(&why));
    }
    let why = "Cannot close a writable stream that has already been requested to be closed";
    is_closing(call.mem, r).then(|| type_error(call, why))
}

/// `new WritableStream(underlyingSink, strategy)`.
fn construct(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        return strategy::read(s, strategy::Of::Writable, OWN, 1);
    }
    let settings = s.mem.get(s.row(OWN)).cells;
    let setting = |i| settings.get(s.mem, i).unwrap_or(Value::HOLE);
    let start = setting(strategy::START);
    let [write, close, abort] = [0, 1, 2].map(|i| setting(strategy::FIRST + i));
    let (most, size) = strategy::strategy(s.mem, settings, 0, 1.0);
    let whose = s.given(0);
    let algorithms = [write, close, abort, whose];
    let r = readable::at_once(s, |cx| cx.new_writable(algorithms, size, most)).0;
    let of = s.mem.get(r);
    let (object, controller) = (of.object, of.controller);
    let object = match super::made(s, object.as_object().expect("a new stream")) {
        Next::Return(object) => object,
        other => return other,
    };
    let tasks = [
        task(Do::Algorithm, [start, whose, controller]),
        task(Do::SinkStarted, [handle(r)]),
        task(Do::Give, [object]),
    ];
    let (machine, given) = super::doing(s.interpreter.store, s.mem, &tasks);
    s.run_last(machine, given)
}

const GONE: &str = "This writable stream writer has been released and cannot be";

pub const WRITER: &[Built] = &[
    steps(NEW, 0, |s| {
        let r = stream(of(s.mem, s.given(0)));
        match write_by(s, r) {
            Ok(made) => super::made(s, made),
            Err(next) => next,
        }
    }),
    does("closed", |call| Ok(call.mem.get(writer(this(call))).closed)),
    does("ready", |call| Ok(call.mem.get(writer(this(call))).ready)),
    does("desiredSize", |call| {
        let r = call.mem.get(writer(this(call))).stream;
        if r.is_none() {
            return Err(type_error(
                call,
                &format!("{GONE} used to get the desiredSize"),
            ));
        }
        Ok(desired(call.mem, r))
    }),
    does("abort", |call| {
        let (r, reason) = (call.mem.get(writer(this(call))).stream, super::any(call));
        if r.is_none() {
            return Err(type_error(call, &format!("{GONE} aborted")));
        }
        Err(doing(call, &[task(Do::Abort, [handle(r), reason])]))
    }),
    does("close", |call| {
        let r = call.mem.get(writer(this(call))).stream;
        if r.is_none() {
            return Err(type_error(call, &format!("{GONE} closed")));
        }
        if let Some(stop) = cannot_close(call, r) {
            return Err(stop);
        }
        Err(doing(call, &[task(Do::CloseWritable, [handle(r)])]))
    }),
    steps("releaseLock", 0, |s| {
        let writer = writer(of(s.mem, s.at(B)));
        if !s.mem.get(writer).stream.is_none() {
            readable::at_once(s, |cx| cx.release_writer(writer));
        }
        Next::Return(Value::UNDEFINED)
    }),
    does("write", |call| {
        let (me, chunk) = (this(call), super::any(call));
        if call.mem.get(writer(me)).stream.is_none() {
            return Err(type_error(call, &format!("{GONE} written to")));
        }
        Err(doing(call, &[task(Do::Write, [me, chunk])]))
    }),
];

pub const SINK_CONTROLLER: &[Built] = &[
    does("signal", |call| Ok(call.mem.get(stream(this(call))).signal)),
    does("error", |call| {
        let (me, error) = (this(call), super::any(call));
        Err(doing(
            call,
            &[
                task(Do::ErrorSink, [me, error]),
                task(Do::Give, [Value::UNDEFINED]),
            ],
        ))
    }),
];
