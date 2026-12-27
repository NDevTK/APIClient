//! Streams §6 Transform streams: what is written to one side comes out of the other as a transformer makes it.
//!
//! Chrome 159 has them as they were before `cancel` of a transformer: a stream that is aborted or canceled asks its transformer
//! nothing, and an error of one side is the other's at once.

use super::readable::{self, Readable, handle, of};
use super::writable::{self, Writable};
use super::{Algorithm, Cx, Do, does as doing, strategy, task};
use crate::given::Given;
use crate::member::{Act, Built, NEW, does};
use crate::platform;
use renderer_heap::{Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::machine::{Next, OWN, Step};
use renderer_js::object::{ObjectValue, tag};

record! {
    /// §6.2.2 Internal slots of a TransformStream, and §6.3.2 those of its controller.
    pub struct Transform = 87 {
        gap: u16,
        has_pressure: u32,
        pub object: Value,
        pub controller: Value,
        pub readable: Ref<Readable>,
        pub writable: Ref<Writable>,
        /// [[backpressureChangePromise]].
        change: Value,
        /// The algorithms, and what the functions of a page have as `this`. No function to transform: a chunk stays what it is.
        of: Value,
        transform: Value,
        flush: Value,
    }
}

pub fn at(v: Value) -> Ref<Transform> {
    v.as_handle::<{ tag::STATE }, _>()
        .expect("a transform stream")
}

/// What a transformer does, and whose it is: transform, flush, of.
pub type Transformer = [Value; 3];

/// What an algorithm is that was forgotten, since the stream ended.
const GONE: Value = Value::NULL;

impl Cx<'_, '_, '_> {
    /// §6.4.1 InitializeTransformStream and §6.4.2 SetUpTransformStreamDefaultController. `ends`: the high water mark and the size of
    /// the writable and of the readable side. `start`: what both sides wait for. The object is that of who calls.
    pub fn new_transform(
        &mut self,
        [transform, flush, whose]: Transformer,
        ends: [(f64, Value); 2],
        start: Value,
    ) -> Ref<Transform> {
        let r = self.s.mem.make::<Transform>(0).0;
        let me = handle(r);
        let home = Home::TransformStreamDefaultController;
        let controller = Value::object(platform::make(self.s.interpreter, self.s.mem, home, me));
        let [(written, write_size), (read, read_size)] = ends;
        let algorithms =
            [Algorithm::Write, Algorithm::CloseSink, Algorithm::AbortSink].map(Algorithm::value);
        let [write, close, abort] = algorithms;
        let writable = self.create_writable([write, close, abort, me], write_size, written, start);
        let [pull, stop] = [Algorithm::Pull, Algorithm::CancelSource].map(Algorithm::value);
        let readable = self.create_readable(false, read, [pull, stop, me, read_size], start);
        let change = self.promise();
        let new = self.s.mem.edit(r);
        (new.controller, new.readable, new.writable) = (controller, readable, writable);
        (new.of, new.transform, new.flush) = (whose, transform, flush);
        (new.change, new.has_pressure) = (change, 1);
        r
    }

    /// §6.4.1 TransformStreamSetBackpressure.
    fn set_pressure(&mut self, r: Ref<Transform>, has: bool) {
        let change = self.s.mem.get(r).change;
        self.fulfil(change);
        let change = self.promise();
        let of = self.s.mem.edit(r);
        (of.change, of.has_pressure) = (change, has.into());
    }

    fn unblock(&mut self, r: Ref<Transform>) {
        if self.s.mem.get(r).has_pressure != 0 {
            self.set_pressure(r, false);
        }
    }

    fn forget_transformer(&mut self, r: Ref<Transform>) {
        let of = self.s.mem.edit(r);
        (of.transform, of.flush, of.of) = (GONE, GONE, GONE);
    }

    /// §6.4.1 TransformStreamErrorWritableAndUnblockWrite.
    pub fn error_writable(&mut self, r: Ref<Transform>, error: Value) {
        self.forget_transformer(r);
        let writable = self.s.mem.get(r).writable;
        self.error_sink(writable, error);
        self.unblock(r);
    }

    /// §6.4.1 TransformStreamError.
    pub fn error_transform(&mut self, r: Ref<Transform>, error: Value) {
        let readable = self.s.mem.get(r).readable;
        let source = self.s.mem.get(readable).source;
        self.error_source(source, error);
        // Who waits for a chunk hears of it before the other side is told.
        self.then(Do::ErrorWritable, [handle(r), error]);
    }

    /// §6.4.3 TransformStreamDefaultSinkWriteAlgorithm, which comes to a promise.
    pub fn sink_write(&mut self, r: Ref<Transform>, chunk: Value) {
        let of = self.s.mem.get(r);
        let (has_pressure, change) = (of.has_pressure != 0, of.change);
        let promise = self.promise();
        if has_pressure {
            self.upon(change, Do::TransformWrites, [handle(r), chunk, promise]);
        } else {
            self.perform(r, chunk, promise);
        }
        self.then(Do::Give, [promise]);
    }

    /// Behind the pressure: the promise comes to what the transform comes to.
    pub fn transform_writes(&mut self, r: Ref<Transform>, chunk: Value, promise: Value) {
        let writable = self.s.mem.get(r).writable;
        if writable::is(self.s.mem, writable, writable::State::Erroring) {
            let error = self.s.mem.get(writable).error;
            return self.reject(promise, error);
        }
        self.perform(r, chunk, promise);
    }

    /// §6.4.2 TransformStreamDefaultControllerPerformTransform.
    fn perform(&mut self, r: Ref<Transform>, chunk: Value, promise: Value) {
        let of = self.s.mem.get(r);
        let (transform, whose, controller) = (of.transform, of.of, of.controller);
        match transform {
            Value::HOLE => self.then(Do::TransformEnqueue, [handle(r), chunk]),
            transform => self.then(Do::Algorithm, [transform, whose, chunk, controller]),
        }
        self.then(Do::Transforming, [handle(r), promise]);
    }

    pub fn transforming(&mut self, r: Value, promise: Value) {
        let from = self.promised();
        self.upon(from, Do::Transformed, [r, promise]);
    }

    pub fn transformed(&mut self, r: Ref<Transform>, promise: Value) {
        if let (error, true) = self.came {
            self.error_transform(r, error);
            return self.then(Do::Reject, [promise, error]);
        }
        self.fulfil(promise);
    }

    /// §6.4.2 TransformStreamDefaultControllerEnqueue. It throws where the readable side takes nothing any more.
    pub fn transform_enqueue(&mut self, r: Ref<Transform>, chunk: Value) {
        let readable = self.s.mem.get(r).readable;
        let source = self.s.mem.get(readable).source;
        if !self.can_enqueue(source) {
            let who = "Failed to execute 'enqueue' on 'TransformStreamDefaultController'";
            let why = readable::shut(self.s.mem, source);
            let error = self.type_error(&format!("{who}: {why}"));
            return self.fail(error);
        }
        self.then(Do::Enqueue, [handle(source), chunk]);
        self.then(Do::TransformEnqueued, [handle(r)]);
    }

    pub fn transform_enqueued(&mut self, r: Ref<Transform>) {
        let readable = self.s.mem.get(r).readable;
        if let (error, true) = self.came {
            self.error_writable(r, error);
            let error = self.s.mem.get(readable).error;
            return self.refuse(error);
        }
        let source = self.s.mem.get(readable).source;
        let has = !self.should_pull(source);
        if has != (self.s.mem.get(r).has_pressure != 0) {
            debug_assert!(has, "a chunk takes no pressure away");
            self.set_pressure(r, true);
        }
    }

    /// §6.4.2 TransformStreamDefaultControllerTerminate.
    pub fn terminate(&mut self, r: Ref<Transform>) {
        let readable = self.s.mem.get(r).readable;
        let source = self.s.mem.get(readable).source;
        self.close_default(source);
        let error = self.type_error("The transform stream has been terminated");
        self.then(Do::ErrorWritable, [handle(r), error]);
    }

    /// §6.4.4 TransformStreamDefaultSourcePullAlgorithm.
    pub fn source_pull(&mut self, r: Ref<Transform>) {
        self.set_pressure(r, false);
        let change = self.s.mem.get(r).change;
        self.give(change);
    }

    /// §6.4.3 TransformStreamDefaultSinkCloseAlgorithm, which comes to a promise.
    pub fn sink_close(&mut self, r: Ref<Transform>) {
        let of = self.s.mem.get(r);
        let (flush, whose, controller) = (of.flush, of.of, of.controller);
        let promise = self.promise();
        self.then(Do::Algorithm, [flush, whose, controller]);
        self.then(Do::Flushed, [handle(r), promise]);
        self.then(Do::Give, [promise]);
    }

    pub fn flushed(&mut self, r: Ref<Transform>, promise: Value) {
        self.forget_transformer(r);
        let from = self.promised();
        self.upon(from, Do::FlushEnded, [handle(r), promise]);
    }

    pub fn flush_ended(&mut self, r: Ref<Transform>, promise: Value) {
        let readable = self.s.mem.get(r).readable;
        if let (error, true) = self.came {
            self.error_transform(r, error);
            let error = self.s.mem.get(readable).error;
            return self.then(Do::Reject, [promise, error]);
        }
        if readable::is(self.s.mem, readable, readable::State::Errored) {
            let error = self.s.mem.get(readable).error;
            return self.reject(promise, error);
        }
        let source = self.s.mem.get(readable).source;
        self.close_default(source);
        self.then(Do::Fulfil, [promise]);
    }
}

fn this(call: &Call<'_, '_>) -> Ref<Transform> {
    at(of(call.mem, call.this))
}

pub const TRANSFORM: &[Built] = &[
    Built {
        name: NEW,
        does: Act::Steps(1, construct),
        sets: None,
    },
    does("readable", |call| {
        let readable = call.mem.get(this(call)).readable;
        Ok(call.mem.get(readable).object)
    }),
    does("writable", |call| {
        let writable = call.mem.get(this(call)).writable;
        Ok(call.mem.get(writable).object)
    }),
];

/// `new TransformStream(transformer, writableStrategy, readableStrategy)`.
fn construct(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        return strategy::read(s, strategy::Of::Transform, OWN, 1);
    }
    let settings = *s.mem.get(s.row(OWN)).cells;
    let setting = |i| settings.get(s.mem, i).unwrap_or(Value::HOLE);
    let start = setting(strategy::START);
    let [transform, flush] = [0, 1].map(|i| setting(strategy::FIRST + i));
    let ends = [(0, 1.0), (1, 0.0)];
    let ends = ends.map(|(i, otherwise)| strategy::strategy(s.mem, settings, i, otherwise));
    let whose = s.given(0);
    let ((r, begins), tasks) = readable::at_once(s, |cx| {
        let begins = cx.promise();
        let r = cx.new_transform([transform, flush, whose], ends, begins);
        (r, begins)
    });
    debug_assert!(
        tasks.is_empty(),
        "nothing of the page runs before its start"
    );
    let object = platform::make(s.interpreter, s.mem, Home::TransformStream, handle(r));
    let object = match super::made(s, object) {
        Next::Return(object) => object,
        other => return other,
    };
    s.mem.edit(r).object = object;
    let controller = s.mem.get(r).controller;
    let tasks = [
        task(Do::Algorithm, [start, whose, controller]),
        task(Do::TransformStarted, [begins]),
        task(Do::Give, [object]),
    ];
    let (machine, given) = super::doing(s.interpreter.store, s.mem, &tasks);
    s.run_last(machine, given)
}

pub const TRANSFORM_CONTROLLER: &[Built] = &[
    does("desiredSize", |call| {
        let readable = call.mem.get(this(call)).readable;
        Ok(readable::desired(call.mem, call.mem.get(readable).source))
    }),
    does("enqueue", |call| {
        let (r, chunk) = (this(call), super::any(call));
        Err(doing(
            call,
            &[task(Do::TransformEnqueue, [handle(r), chunk])],
        ))
    }),
    does("error", |call| {
        let (r, error) = (this(call), super::any(call));
        Err(doing(
            call,
            &[
                task(Do::ErrorTransform, [handle(r), error]),
                task(Do::Give, [Value::UNDEFINED]),
            ],
        ))
    }),
    does("terminate", |call| {
        let r = this(call);
        Err(doing(
            call,
            &[
                task(Do::Terminate, [handle(r)]),
                task(Do::Give, [Value::UNDEFINED]),
            ],
        ))
    }),
];

/// The two sides of a stream that the browser made.
pub fn sides(mem: &Mem, r: Ref<Transform>) -> [Value; 2] {
    let of = mem.get(r);
    [mem.get(of.readable).object, mem.get(of.writable).object]
}
