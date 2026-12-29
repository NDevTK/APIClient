//! Streams Standard. An algorithm is a list of tasks that a machine of its own does one after the other, since a page's functions run
//! in the middle of many: what stands behind such a call waits in the list, which a path keeps like any other record.
//!
//! A task does what the standard says up to the first call into the page, and then pushes that call and the rest as tasks. What the
//! last one came to, a value or a throw, is `Cx::came` for the next.
//!
//! Residual: the transfer of a stream to another window, §8.2. A page's `postMessage` with a stream in its list throws until the
//! structured clone of ports carries what a stream sends over them.

pub mod body;
pub mod bytes;
pub mod iterate;
pub mod pipe;
pub mod readable;
pub mod strategy;
pub mod tee;
pub mod text;
pub mod transform;
pub mod writable;

use crate::member::{self, Act, Built, next, web};
use crate::platform;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::builtins::promise::{self, Reaction};
use renderer_js::builtins::{Call, Stop};
use renderer_js::convert::Unary;
use renderer_js::machine::{A, B, C, D, Machine, Next, OWN, Step, operands};
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::store::Store;

pub use bytes::{BYOB_READER, BYOB_REQUEST, BYTE_CONTROLLER};
pub use iterate::members as iterator;
pub use readable::{DEFAULT_CONTROLLER, DEFAULT_READER, READABLE};
pub use strategy::{BYTE_LENGTH, COUNT, sizes};
pub use text::{DECODER, ENCODER};
pub use transform::{TRANSFORM, TRANSFORM_CONTROLLER};
pub use writable::{SINK_CONTROLLER, WRITABLE, WRITER};

macro_rules! tasks {
    ($($(#[$note:meta])* $name:ident,)*) => {
        /// What a task does, with up to four values: see `Cx::does`.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u16)]
        pub enum Do { $($(#[$note])* $name,)* }
        const ALL: &[Do] = &[$(Do::$name,)*];
    };
}
tasks! {
    /// Calls a function: it, `this`, and up to two arguments, a hole for none.
    Call,
    /// Makes a number of what came.
    Number,
    /// Makes a text of a value.
    Text,
    /// The task behind this one is done once the promise is settled.
    Upon,
    /// Settle a promise with undefined, or reject it.
    Fulfil,
    Reject,
    /// Resolves a promise with a value, whose `then` may be the page's.
    Settle,
    /// "Signal abort" on a signal with a reason.
    Signal,
        /// Comes to this value, or throws it.
    Give,
    Fail,
    /// Does an algorithm: what it is, what it belongs to, and up to two arguments.
    Algorithm,
    // The steps of who asked for a chunk.
    Chunk,
    Close,
    Error,
    // Readable streams, with either controller.
    Cancel,
    /// The same, unless the stream ended meanwhile.
    CancelReadable,
    Cancelled,
    Forward,
    /// Resolves a promise with what came.
    ResolveCame,
    CallPull,
    Pulled,
    PullEnded,
    Started,
    StartEnded,
    Enqueue,
    Sized,
        CloseDefault,
    ErrorSource,
    Read,
    // With the controller of bytes.
    EnqueueBytes,
    Commit,
    ReadInto,
    Respond,
    RespondNewView,
    CloseBytes,
    // Two streams of one.
    TeeChunk,
    TeeAgain,
    TeeClosed,
        TeeRejected,
    // Writable streams.
    SinkStarted,
    SinkStartEnded,
    Abort,
    AbortSignalled,
    AbortStepped,
    AbortEnded,
    ErrorSink,
    CloseWritable,
    Write,
    WriteSized,
    Written,
    WriteEnded,
    Closed,
    CloseEnded,
    Advance,
    WriterClose,
    // From one to the other.
    PipeNext,
    PipeReady,
    PipeWrites,
    PipeWrote,
    PipeSource,
    PipeDest,
    PipeEnds,
    PipeWaited,
    PipeActs,
    PipeActed,
    PipeOne,
    PipeBothEnd,
    PipeAborts,
    PipeFinal,
    // Transform streams.
    TransformStarted,
    TransformWrites,
    Transforming,
    Transformed,
    ErrorTransform,
    ErrorWritable,
    Terminate,
    Encoded,
    TransformEnqueue,
    TransformEnqueued,
    Flushed,
    FlushEnded,
    // Bodies, and iteration.
    BodyRead,
    BodySends,
    BodyClosed,
    IterNext,
    IterCame,
    IterReturn,
    IterReleased,
    IterReturned,
}

#[derive(Clone, Copy, Debug)]
pub struct Task {
    pub does: Do,
    pub given: [Value; 4],
}

/// Cells of a task in a list.
const WIDE: u32 = 5;

pub fn task<const N: usize>(does: Do, given: [Value; N]) -> Task {
    let mut all = [Value::HOLE; 4];
    all[..N].copy_from_slice(&given);
    Task { does, given: all }
}

/// The tasks as a list whose last is done first.
fn row_of(mem: &mut Mem, tasks: &[Task]) -> Value {
    let list = pushed(mem, List::default(), tasks);
    Row::value(Row::of(mem, list))
}

fn pushed(mem: &mut Mem, list: List<Value>, tasks: &[Task]) -> List<Value> {
    let cells = tasks.iter().rev().flat_map(|task| {
        let [a, b, c, d] = task.given;
        [Value::int(task.does as i32), a, b, c, d]
    });
    list.extend(mem, cells.collect::<Vec<_>>())
}

/// The machine that does the tasks, and what it is given.
pub fn doing(store: &Store, mem: &mut Mem, tasks: &[Task]) -> (Machine, [Value; 3]) {
    let given = [row_of(mem, tasks), Value::UNDEFINED, Value::FALSE];
    (web(store).streams, given)
}

/// A member does these tasks, and gives what the last comes to.
pub fn does(call: &mut Call<'_, '_>, tasks: &[Task]) -> Stop {
    let (machine, given) = doing(call.interpreter.store, call.mem, tasks);
    Stop::Run(machine, operands(given))
}

pub struct Cx<'c, 'a, 's> {
    pub s: &'c mut Step<'a, 's>,
    todo: Vec<Task>,
    /// What the task before came to, and whether it threw that.
    pub came: (Value, bool),
    /// The same of this task.
    gives: (Value, bool),
    /// Nothing of the list behind this task is done.
    drops: bool,
}

/// Tasks done in one step of the machine.
const PIECE: u32 = 32;

/// Does the tasks of the `Row` in `A`. `B` and `C` are `Cx::came` for the first.
pub fn run(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const CAME: i32 = 1;
    const THREW: i32 = 2;
    match s.stage() {
        CAME => {
            s.catch_no_more();
            let came = s.at(GOT);
            (s.frame[B], s.frame[C]) = (came, Value::FALSE);
        }
        THREW => {
            let thrown = s.caught();
            s.catch_no_more();
            (s.frame[B], s.frame[C]) = (thrown, Value::TRUE);
        }
        _ => {}
    }
    for _ in 0..PIECE {
        let came = (s.frame[B], s.at(C) == Value::TRUE);
        let row = s.row(A);
        let list = *s.mem.get(row).cells;
        let Some(first) = list.len().checked_sub(WIDE) else {
            return if came.1 {
                Next::Throw(came.0)
            } else {
                Next::Return(came.0)
            };
        };
        let cell = |i| {
            list.get(s.mem, first + i)
                .expect("a task has all its cells")
        };
        let does = ALL[cell(0).as_int().expect("a task's number") as usize];
        let given = [cell(1), cell(2), cell(3), cell(4)];
        let rest = std::mem::take(&mut s.mem.edit(row).cells).cut(s.mem, first);
        s.mem.edit(row).cells = rest;
        s.work.charge(1);
        let [a, b, c, d] = given;
        match does {
            Do::Call => {
                let arguments = [c, d];
                let count = arguments.iter().take_while(|v| **v != Value::HOLE).count();
                s.catch_at(THREW);
                return s.call(a, b, &arguments[..count], GOT, CAME);
            }
            Do::Number if came.1 || came.0.as_number().is_some() => continue,
            Do::Number => {
                s.set(GOT, came.0);
                s.catch_at(THREW);
                return s.convert(Unary::Number, GOT, CAME);
            }
            Do::Text => {
                s.set(GOT, a);
                s.catch_at(THREW);
                return s.convert(Unary::Text, GOT, CAME);
            }
            Do::Settle => {
                s.catch_at(THREW);
                return s.run(
                    Machine::Settle,
                    [a, b, Value::FALSE, Value::TRUE],
                    GOT,
                    CAME,
                );
            }
            Do::Signal => {
                let abort = web(s.interpreter.store).abort;
                s.catch_at(THREW);
                return s.run(abort, [a, b], GOT, CAME);
            }
            _ => {}
        }
        let mut cx = Cx {
            s,
            todo: Vec::new(),
            came,
            gives: (Value::UNDEFINED, false),
            drops: false,
        };
        if let Err(stop) = cx.does(does, given) {
            return next(stop);
        }
        let Cx {
            todo, gives, drops, ..
        } = cx;
        let rest = if drops {
            List::default()
        } else {
            std::mem::take(&mut s.mem.edit(row).cells)
        };
        let list = pushed(s.mem, rest, &todo);
        s.mem.edit(row).cells = list;
        (s.frame[B], s.frame[C]) = (gives.0, Value::boolean(gives.1));
    }
    s.to(0)
}

impl Cx<'_, '_, '_> {
    /// Tasks for behind this one, in their order.
    pub fn then<const N: usize>(&mut self, does: Do, given: [Value; N]) {
        self.todo.push(task(does, given));
    }

    /// This task comes to the value.
    pub fn give(&mut self, v: Value) {
        self.gives = (v, false);
    }

    /// It throws the value, which the next task finds.
    pub fn fail(&mut self, v: Value) {
        self.gives = (v, true);
    }

    /// It throws the value to who called the machine.
    pub fn throw(&mut self, v: Value) {
        self.fail(v);
        self.drops = true;
        self.todo.clear();
    }

    /// What this task changes itself comes before what the page does next.
    fn is_first(&self) -> bool {
        self.todo.is_empty()
    }

    pub fn type_error(&mut self, text: &str) -> Value {
        self.s.interpreter.type_error(self.s.mem, text)
    }

    pub fn range_error(&mut self, text: &str) -> Value {
        self.s.interpreter.range_error(self.s.mem, text)
    }

    pub fn promise(&mut self) -> Value {
        self.s.interpreter.new_promise(self.s.mem)
    }

    /// "A promise resolved with" undefined.
    pub fn resolved(&mut self) -> Value {
        let promise = self.promise();
        self.fulfil(promise);
        promise
    }

    pub fn rejected(&mut self, v: Value) -> Value {
        let promise = self.promise();
        self.reject(promise, v);
        promise
    }

    pub fn is_pending(&self, promise: Value) -> bool {
        promise::is_pending(self.s.mem, promise)
    }

    /// Resolves a promise with undefined, unless it is settled.
    pub fn fulfil(&mut self, promise: Value) {
        if self.is_pending(promise) {
            self.s
                .interpreter
                .fulfil(self.s.mem, promise, Value::UNDEFINED);
        }
    }

    pub fn reject(&mut self, promise: Value, v: Value) {
        if self.is_pending(promise) {
            self.s.interpreter.reject(self.s.mem, promise, v);
        }
    }

    /// Sets [[PromiseIsHandled]].
    pub fn handled(&mut self, promise: Value) {
        self.s.interpreter.handle(self.s.mem, promise);
    }

    /// "Upon fulfillment" and "upon rejection": the task is done once the promise is settled, and finds in `came` with what.
    pub fn upon<const N: usize>(&mut self, promise: Value, does: Do, given: [Value; N]) {
        let row = row_of(self.s.mem, &[task(does, given)]);
        self.upon_row(promise, row);
    }

    fn upon_row(&mut self, promise: Value, row: Value) {
        let machine = web(self.s.interpreter.store).streams;
        let kind = Value::int(Reaction::Runs as i32);
        let reaction = [kind, Value::int(machine.number()), row, Value::HOLE];
        self.s.interpreter.react(self.s.mem, promise, &reaction);
    }

    /// What came as a promise, as Web IDL §3.2.22 makes one of what a callback returned. Chrome 159 takes a promise as it is.
    pub fn promised(&mut self) -> Value {
        match self.came {
            (v, true) => self.rejected(v),
            (v, false) if promise::is_promise(self.s.mem, v) => v,
            (v, false) => {
                let promise = self.promise();
                if v.as_object().is_some() {
                    self.then(Do::Settle, [promise, v]);
                } else {
                    self.s.interpreter.fulfil(self.s.mem, promise, v);
                }
                promise
            }
        }
    }

    /// The `{ value, done }` of a read.
    pub fn result(&mut self, value: Value, done: bool) -> Value {
        self.s.interpreter.iterator_result(self.s.mem, value, done)
    }

    fn does(&mut self, does: Do, given: [Value; 4]) -> Result<(), Stop> {
        let [a, b, c, d] = given;
        match does {
            Do::Call | Do::Number | Do::Text | Do::Settle | Do::Signal => {
                unreachable!("the machine does these itself")
            }
            Do::Upon => {
                let row = self.s.row(A);
                let list = *self.s.mem.get(row).cells;
                let first = list.len().checked_sub(WIDE).expect("a task behind it");
                let cells: Vec<Value> = (first..list.len())
                    .filter_map(|i| list.get(self.s.mem, i))
                    .collect();
                let rest = std::mem::take(&mut self.s.mem.edit(row).cells).cut(self.s.mem, first);
                self.s.mem.edit(row).cells = rest;
                let next = List::default().extend(self.s.mem, cells);
                let next = Row::value(Row::of(self.s.mem, next));
                self.upon_row(a, next);
            }
            Do::Fulfil => self.fulfil(a),
            Do::Reject => self.reject(a, b),
            Do::Give => self.give(a),
            Do::Fail => self.fail(a),
            Do::ErrorSource => self.error_source(readable::source(a), b),
            Do::Algorithm => self.algorithm(a, b, c, d),
            Do::Chunk => self.chunk(a, b)?,
            Do::Close => self.close_steps(a, b),
            Do::Error => self.error_steps(a, b),
            Do::Cancel => self.cancel(readable::stream(a), b),
            Do::CancelReadable => self.cancel(readable::stream(a), b),
            Do::ResolveCame => match self.came {
                (error, true) => self.reject(a, error),
                (v, false) => self.then(Do::Settle, [a, v]),
            },
            Do::Cancelled => self.cancelled(readable::source(a)),
            Do::Forward => self.forward(a),
            Do::CallPull => self.call_pull(readable::source(a)),
            Do::Pulled => {
                let promise = self.promised();
                self.upon(promise, Do::PullEnded, [a]);
            }
            Do::PullEnded => self.pull_ended(readable::source(a)),
            Do::Started => {
                if self.came.1 {
                    self.throw(self.came.0);
                } else {
                    let promise = self.promised();
                    self.upon(promise, Do::StartEnded, [a]);
                }
            }
            Do::StartEnded => self.start_ended(readable::source(a)),
            Do::Enqueue => self.enqueue(readable::source(a), b),
            Do::Sized => self.sized(readable::source(a), b),
            Do::CloseDefault => self.close_default(readable::source(a)),

            Do::Read => self.read(readable::reader(a), b)?,
            Do::EnqueueBytes => self.enqueue_bytes(readable::source(a), b)?,
            Do::Commit => self.commit(readable::source(a), bytes::into(b)),
            Do::ReadInto => self.read_into(readable::reader(a), b, c, d)?,
            Do::Respond => self.respond(readable::source(a), b)?,
            Do::RespondNewView => self.respond_new_view(readable::source(a), b)?,
            Do::CloseBytes => self.close_bytes(readable::source(a)),
            Do::TeeChunk => self.tee_chunk(tee::at(a), b, c),
            Do::TeeAgain => self.tee_again(tee::at(a)),
            Do::TeeClosed => self.tee_ended(tee::at(a)),
            Do::TeeRejected => self.tee_rejected(tee::at(a), b),

            Do::SinkStarted => {
                if self.came.1 {
                    self.throw(self.came.0);
                } else {
                    let promise = self.promised();
                    self.upon(promise, Do::SinkStartEnded, [a]);
                }
            }
            Do::SinkStartEnded => self.sink_start_ended(writable::stream(a)),
            Do::Abort => self.abort(writable::stream(a), b),
            Do::AbortSignalled => self.abort_signalled(writable::stream(a), b),
            Do::AbortStepped => self.abort_stepped(writable::stream(a), b),
            Do::ErrorSink => self.error_sink(writable::stream(a), b),
            Do::CloseWritable => {
                let promise = self.close_writable(writable::stream(a));
                self.then(Do::Give, [promise]);
            }
            Do::AbortEnded => self.abort_ended(writable::stream(a), b),
            Do::Write => self.write(writable::writer(a), b),
            Do::WriteSized => self.write_sized(writable::writer(a), writable::stream(b), c),
            Do::Written => {
                let promise = self.promised();
                self.upon(promise, Do::WriteEnded, [a]);
            }
            Do::WriteEnded => self.write_ended(writable::stream(a)),
            Do::Closed => {
                let promise = self.promised();
                self.forget_sink(writable::stream(a));
                self.upon(promise, Do::CloseEnded, [a]);
            }
            Do::CloseEnded => self.close_ended(writable::stream(a)),
            Do::Advance => self.advance(writable::stream(a)),
            Do::WriterClose => {
                let promise = self.writer_close(writable::stream(a));
                self.then(Do::Give, [promise]);
            }
            Do::PipeNext => self.pipe_next(pipe::at(a)),
            Do::PipeReady => self.pipe_ready(pipe::at(a)),
            Do::PipeWrites => self.pipe_writes(pipe::at(a), b, c),
            Do::PipeWrote => self.pipe_wrote(pipe::at(a), b),
            Do::PipeSource => self.pipe_source(pipe::at(a)),
            Do::PipeDest => self.pipe_dest(pipe::at(a)),
            Do::PipeEnds => self.pipe_ends(pipe::at(a), b, c),
            Do::PipeWaited => self.pipe_waited(pipe::at(a), b),
            Do::PipeActs => self.pipe_acts(pipe::at(a)),
            Do::PipeActed => self.pipe_acted(pipe::at(a)),
            Do::PipeOne => self.pipe_one(pipe::at(a)),
            Do::PipeBothEnd => self.pipe_both_end(pipe::at(a)),
            Do::PipeAborts => self.pipe_aborts(pipe::at(a)),
            Do::PipeFinal => self.pipe_final(pipe::at(a)),
            Do::TransformStarted => match self.came {
                (error, true) => self.throw(error),
                (v, false) => self.then(Do::Settle, [a, v]),
            },
            Do::Transforming => self.transforming(a, b),
            Do::ErrorTransform => self.error_transform(transform::at(a), b),
            Do::ErrorWritable => self.error_writable(transform::at(a), b),
            Do::Terminate => self.terminate(transform::at(a)),
            Do::Encoded => self.encoded(a),
            Do::TransformWrites => self.transform_writes(transform::at(a), b, c),
            Do::Transformed => self.transformed(transform::at(a), b),
            Do::TransformEnqueue => self.transform_enqueue(transform::at(a), b),
            Do::TransformEnqueued => self.transform_enqueued(transform::at(a)),
            Do::Flushed => self.flushed(transform::at(a), b),
            Do::FlushEnded => self.flush_ended(transform::at(a), b),
            Do::BodyRead => self.body_read(a),
            Do::BodySends => self.body_sends(a),
            Do::BodyClosed => self.body_closed(a),
            Do::IterNext => self.iter_next(iterate::at(a), b),
            Do::IterCame => self.iter_came(iterate::at(a), b),
            Do::IterReturn => self.iter_return(iterate::at(a), b, c),
            Do::IterReleased => self.iter_released(a, b, c),
            Do::IterReturned => self.iter_returned(a, b),
        }
        Ok(())
    }

    /// A promise that follows another comes to undefined where that is fulfilled, and else to the same.
    fn forward(&mut self, promise: Value) {
        match self.came {
            (v, true) => self.reject(promise, v),
            _ => self.fulfil(promise),
        }
    }

    /// Does an algorithm that a stream was made with: a function of the page, whose `this` is `of`, or an `Algorithm`.
    fn algorithm(&mut self, what: Value, of: Value, a: Value, b: Value) {
        let Some(number) = what.as_int() else {
            return match what {
                Value::HOLE | Value::NULL => {}
                function => self.then(Do::Call, [function, of, a, b]),
            };
        };
        match ALGORITHMS[number as usize] {
            Algorithm::Start => self.give(of),
            Algorithm::Body => self.body_pull(of),
            Algorithm::Comes => self.comes(of),
            Algorithm::LetsGo => self.is_let_go(of),
            Algorithm::TeePull1 => self.tee_pull(tee::at(of), 0),
            Algorithm::TeePull2 => self.tee_pull(tee::at(of), 1),
            Algorithm::TeeCancel1 => self.tee_cancel(tee::at(of), 0, a),
            Algorithm::TeeCancel2 => self.tee_cancel(tee::at(of), 1, a),
            Algorithm::Write => self.sink_write(transform::at(of), a),
            Algorithm::AbortSink => self.error_transform(transform::at(of), a),
            Algorithm::CloseSink => self.sink_close(transform::at(of)),
            Algorithm::CancelSource => self.error_writable(transform::at(of), a),
            Algorithm::Pull => self.source_pull(transform::at(of)),
            Algorithm::Decode => self.decode(of, a),
            Algorithm::DecodeEnd => self.decode(of, Value::HOLE),
            Algorithm::Encode => self.encode(of, a),
            Algorithm::EncodeEnd => self.encode_end(of),
        }
    }
}

macro_rules! algorithms {
    ($($(#[$note:meta])* $name:ident,)*) => {
        /// The algorithms of streams that no page made. `of`: whose they are.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(i32)]
        pub enum Algorithm { $($(#[$note])* $name,)* }
        const ALGORITHMS: &[Algorithm] = &[$(Algorithm::$name,)*];
    };
}
algorithms! {
    /// Comes to `of`, the promise that the halves of a transform stream start with.
    Start,
    Body,
    /// Of a body that comes.
    Comes,
    LetsGo,
    TeePull1,
    TeePull2,
    TeeCancel1,
    TeeCancel2,
    Write,
    AbortSink,
    CloseSink,
    CancelSource,
    Pull,
    Decode,
    DecodeEnd,
    Encode,
    EncodeEnd,
}

impl Algorithm {
    pub fn value(self) -> Value {
        Value::int(self as i32)
    }
}

const fn steps(name: &'static str, own: u8, run: fn(&mut Step<'_, '_>) -> Next) -> Built {
    Built {
        name,
        does: Act::Steps(own, run),
        sets: None,
    }
}

/// Does what a member of one step does.
fn with_call<R>(s: &mut Step<'_, '_>, run: impl FnOnce(&mut Call<'_, '_>) -> R) -> R {
    let given = *s.mem.get(s.row(C)).cells;
    let given: Vec<Value> = (0..given.len())
        .filter_map(|i| given.get(s.mem, i))
        .collect();
    let (this, new_target, callee) = (s.frame[B], s.frame[D], s.object(A));
    let mut call = Call {
        interpreter: s.interpreter,
        mem: s.mem,
        this,
        arguments: &given,
        new_target,
        callee,
        with: Value::HOLE,
    };
    run(&mut call)
}

/// A new object is what its constructor gives, with the prototype that new.target says.
fn made(s: &mut Step<'_, '_>, r: Ref<Object>) -> Next {
    match with_call(s, |call| platform::made(call, r)) {
        Ok(v) => Next::Return(v),
        Err(stop) => member::next(stop),
    }
}

/// The first argument of a member that takes any value, undefined where it was not given.
fn any(call: &Call<'_, '_>) -> Value {
    match call.argument(0) {
        Value::HOLE => Value::UNDEFINED,
        v => v,
    }
}
