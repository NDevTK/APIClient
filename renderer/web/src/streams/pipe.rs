//! Streams §4.9.1 ReadableStreamPipeTo: a readable stream read into a writable one.

use super::readable::{self, Asker, Readable, Reader, asker, handle};
use super::writable::{self, Writable, Writer};
use super::{Cx, Do, task};
use crate::abort;
use renderer_heap::{Mem, Ref, Value, record};
use renderer_js::object::{ObjectValue, Row, tag};

record! {
    pub struct Pipe = 89 {
        /// "shuttingDown".
        ends: u16,
        /// The bits of `Options`.
        prevents: u32,
        source: Ref<Readable>,
        dest: Ref<Writable>,
        reader: Ref<Reader>,
        writer: Ref<Writer>,
        /// What the pipe comes to.
        promise: Value,
        /// An AbortSignal, or a hole, and what it does for the pipe.
        signal: Value,
        listens: Value,
        /// The promise of the last write, or a hole.
        write: Value,
        /// What is done at the end, one of `ACTIONS`, and with which error, or a hole.
        action: Value,
        error: Value,
        /// Of an abort: the promise for all that it does, and how much of that is under way.
        both: Value,
        waits: u32,
        gap: u32,
    }
}

pub fn at(v: Value) -> Ref<Pipe> {
    v.as_handle::<{ tag::STATE }, _>().expect("a pipe")
}

/// §4.2.1 StreamPipeOptions.
#[derive(Clone, Copy)]
pub struct Options {
    prevents: u32,
    signal: Value,
}

const ABORT: u32 = 1;
const CANCEL: u32 = 2;
const CLOSE: u32 = 4;

impl Options {
    pub fn of(mem: &Mem, given: Value) -> Options {
        let cells = *mem.get(Row::at(given)).cells;
        let bit = |i: u32| u32::from(cells.get(mem, i) == Some(Value::TRUE)) << i;
        Options {
            prevents: bit(0) | bit(1) | bit(2),
            signal: cells.get(mem, 3).unwrap_or(Value::HOLE),
        }
    }

    pub const NONE: Options = Options {
        prevents: 0,
        signal: Value::HOLE,
    };
}

/// What the end of a pipe does first.
const NOTHING: Value = Value::int(0);
const ABORTS: Value = Value::int(1);
const CANCELS: Value = Value::int(2);
const CLOSES: Value = Value::int(3);
const ABORTS_BOTH: Value = Value::int(4);

impl Cx<'_, '_, '_> {
    /// Begins the pipe of two streams that are not locked, and gives its promise.
    pub fn pipe(&mut self, source: Ref<Readable>, dest: Ref<Writable>, options: Options) -> Value {
        let (reader, writer) = (self.acquire(source, false), self.acquire_writer(dest));
        self.s.mem.edit(source).is_disturbed = 1;
        let promise = self.promise();
        let (r, new) = self.s.mem.make::<Pipe>(0);
        (new.prevents, new.signal) = (options.prevents, options.signal);
        (new.source, new.dest, new.reader, new.writer) = (source, dest, reader, writer);
        (new.promise, new.write, new.listens) = (promise, Value::HOLE, Value::HOLE);
        (new.error, new.both, new.action) = (Value::HOLE, Value::HOLE, NOTHING);
        let me = handle(r);
        if let Some(signal) = options.signal.as_object() {
            if abort::is_aborted(self.s.mem, options.signal) {
                self.then(Do::PipeAborts, [me]);
                return promise;
            }
            let row = super::row_of(self.s.mem, &[task(Do::PipeAborts, [me])]);
            self.s.mem.edit(r).listens = row;
            abort::does_then(self.s.mem, signal, row);
        }
        // An error or an end that is there already comes first, in the order of the standard.
        let (is_source, is_dest) = (
            |cx: &Self, state| readable::is(cx.s.mem, source, state),
            |cx: &Self, state| writable::is(cx.s.mem, dest, state),
        );
        let (closed, written) = (self.s.mem.get(reader).closed, self.s.mem.get(writer).closed);
        if is_source(self, readable::State::Errored) {
            let error = self.s.mem.get(source).error;
            self.came = (error, true);
            self.pipe_source(r);
        } else if is_dest(self, writable::State::Errored) {
            let error = self.s.mem.get(dest).error;
            self.came = (error, true);
            self.pipe_dest(r);
        } else if is_source(self, readable::State::Closed) {
            self.came = (Value::UNDEFINED, false);
            self.pipe_source(r);
        } else if writable::is_closing(self.s.mem, dest) || is_dest(self, writable::State::Closed) {
            let error = self.type_error("Destination stream closed");
            let action = if options.prevents & CANCEL != 0 {
                NOTHING
            } else {
                CANCELS
            };
            self.then(Do::PipeEnds, [me, action, error]);
        } else {
            self.upon(closed, Do::PipeSource, [me]);
            self.upon(written, Do::PipeDest, [me]);
            self.pipe_next(r);
        }
        promise
    }

    fn ends(&self, r: Ref<Pipe>) -> bool {
        self.s.mem.get(r).ends != 0
    }

    /// Waits until the destination takes a chunk.
    pub fn pipe_next(&mut self, r: Ref<Pipe>) {
        if !self.ends(r) {
            let writer = self.s.mem.get(r).writer;
            let ready = self.s.mem.get(writer).ready;
            self.upon(ready, Do::PipeReady, [handle(r)]);
        }
    }

    pub fn pipe_ready(&mut self, r: Ref<Pipe>) {
        if self.ends(r) || self.came.1 {
            return;
        }
        let of = self.s.mem.get(r);
        let (reader, dest) = (of.reader, of.dest);
        // A write or a close from the controller may have come in between.
        if writable::desired(self.s.mem, dest)
            .as_number()
            .is_none_or(|room| room <= 0.0)
        {
            return self.pipe_next(r);
        }
        let ask = asker(self.s.mem, Asker::Pipe, [handle(r)]);
        self.then(Do::Read, [handle(reader), ask]);
    }

    /// The chunk of a read is written a microtask later, also where the pipe ends meanwhile: no `enqueue()` runs what a sink does.
    pub fn pipe_chunk(&mut self, r: Ref<Pipe>, chunk: Value) {
        let write = self.promise();
        // Its error comes with the destination's.
        self.handled(write);
        self.s.mem.edit(r).write = write;
        let turn = self.resolved();
        self.upon(turn, Do::PipeWrites, [handle(r), chunk, write]);
    }

    pub fn pipe_writes(&mut self, r: Ref<Pipe>, chunk: Value, write: Value) {
        let writer = self.s.mem.get(r).writer;
        // The destination had an error, and the pipe let go of it in between: the chunk is nobody's.
        if self.s.mem.get(writer).stream.is_none() {
            return self.fulfil(write);
        }
        self.then(Do::Write, [handle(writer), chunk]);
        self.then(Do::PipeWrote, [handle(r), write]);
    }

    pub fn pipe_wrote(&mut self, r: Ref<Pipe>, write: Value) {
        let from = self.promised();
        self.upon(from, Do::Forward, [write]);
        self.pipe_next(r);
    }

    /// "Errors must be propagated forward" and "closing must be propagated forward".
    pub fn pipe_source(&mut self, r: Ref<Pipe>) {
        let prevents = self.s.mem.get(r).prevents;
        let does = |what, bit| if prevents & bit != 0 { NOTHING } else { what };
        match self.came {
            (error, true) => self.then(Do::PipeEnds, [handle(r), does(ABORTS, ABORT), error]),
            _ => self.then(Do::PipeEnds, [handle(r), does(CLOSES, CLOSE), Value::HOLE]),
        }
    }

    /// "Errors must be propagated backward" and "closing must be propagated backward".
    pub fn pipe_dest(&mut self, r: Ref<Pipe>) {
        let action = if self.s.mem.get(r).prevents & CANCEL != 0 {
            NOTHING
        } else {
            CANCELS
        };
        let error = match self.came {
            (error, true) => error,
            _ => self.type_error("Destination stream closed"),
        };
        self.then(Do::PipeEnds, [handle(r), action, error]);
    }

    pub fn pipe_aborts(&mut self, r: Ref<Pipe>) {
        let signal = self.s.mem.get(r).signal;
        let error = abort::reason_of(self.s.mem, signal).expect("the signal is aborted");
        self.then(Do::PipeEnds, [handle(r), ABORTS_BOTH, error]);
    }

    /// "Shutdown with an action", or without one.
    pub fn pipe_ends(&mut self, r: Ref<Pipe>, action: Value, error: Value) {
        if self.ends(r) {
            return;
        }
        let of = self.s.mem.edit(r);
        (of.ends, of.action, of.error) = (1, action, error);
        let (dest, write) = (of.dest, of.write);
        let waits = writable::is(self.s.mem, dest, writable::State::Writable)
            && !writable::is_closing(self.s.mem, dest);
        if waits {
            // Also where nothing was written a microtask passes, in which a stream that just began starts.
            let last = if write == Value::HOLE {
                self.resolved()
            } else {
                write
            };
            self.upon(last, Do::PipeWaited, [handle(r), write]);
        } else {
            self.pipe_acts(r);
        }
    }

    /// "Wait until every chunk that has been read has been written".
    pub fn pipe_waited(&mut self, r: Ref<Pipe>, before: Value) {
        let write = self.s.mem.get(r).write;
        if write != before {
            return self.upon(write, Do::PipeWaited, [handle(r), write]);
        }
        self.pipe_acts(r);
    }

    pub fn pipe_acts(&mut self, r: Ref<Pipe>) {
        let of = self.s.mem.get(r);
        let (me, action, error, source, dest) =
            (handle(r), of.action, of.error, of.source, of.dest);
        match action {
            NOTHING => return self.then(Do::PipeFinal, [me]),
            ABORTS => self.then(Do::Abort, [handle(dest), error]),
            CANCELS => self.then(Do::Cancel, [handle(source), error]),
            CLOSES => self.then(Do::WriterClose, [handle(dest)]),
            _ => {
                let prevents = of.prevents;
                let both = self.promise();
                let mut waits = 0;
                self.s.mem.edit(r).both = both;
                if prevents & ABORT == 0
                    && writable::is(self.s.mem, dest, writable::State::Writable)
                {
                    self.then(Do::Abort, [handle(dest), error]);
                    self.then(Do::PipeOne, [me]);
                    waits += 1;
                }
                if prevents & CANCEL == 0
                    && readable::is(self.s.mem, source, readable::State::Readable)
                {
                    self.then(Do::CancelReadable, [handle(source), error]);
                    self.then(Do::PipeOne, [me]);
                    waits += 1;
                }
                self.s.mem.edit(r).waits = waits;
                if waits == 0 {
                    self.fulfil(both);
                }
                self.then(Do::Give, [both]);
            }
        }
        self.then(Do::PipeActed, [me]);
    }

    /// One of the two that an abort does is under way.
    pub fn pipe_one(&mut self, r: Ref<Pipe>) {
        let promise = self.promised();
        self.upon(promise, Do::PipeBothEnd, [handle(r)]);
    }

    pub fn pipe_both_end(&mut self, r: Ref<Pipe>) {
        let of = self.s.mem.edit(r);
        of.waits -= 1;
        let (both, waits) = (of.both, of.waits);
        match self.came {
            (error, true) => self.reject(both, error),
            _ if waits == 0 => self.fulfil(both),
            _ => {}
        }
    }

    pub fn pipe_acted(&mut self, r: Ref<Pipe>) {
        let promise = self.promised();
        self.upon(promise, Do::PipeFinal, [handle(r)]);
    }

    /// "Finalize", with the error of the action or the first one.
    pub fn pipe_final(&mut self, r: Ref<Pipe>) {
        let of = self.s.mem.get(r);
        let (reader, writer, promise, signal, listens) =
            (of.reader, of.writer, of.promise, of.signal, of.listens);
        let error = if self.came.1 { self.came.0 } else { of.error };
        self.release_writer(writer);
        self.release(reader);
        if let Some(signal) = signal.as_object() {
            abort::does_not(self.s.mem, signal, listens);
        }
        match error {
            Value::HOLE => self.fulfil(promise),
            error => self.reject(promise, error),
        }
    }
}
