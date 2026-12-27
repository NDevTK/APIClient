//! §1.1 The BaseAudioContext Interface, §1.2 The AudioContext Interface and §1.3 The OfflineAudioContext Interface, as blink's
//! audio_context.cc and offline_audio_context.cc have them.
//!
//! Residual. Not covered: `audioWorklet`; the sources and the destination that are of a media element or a stream; and `sinkId`,
//! `setSinkId` and `playbackStats`, which are of the device. The next diffs build: the AudioWorkletGlobalScope as a realm that a path has
//! beside the page's; and the MediaElementAudioSourceNode over the sound of a `player`. Absence shows as: a page that asks for one of
//! them throws.

use super::buffer::{self, CHANNELS, RATES};
use super::node::{self, FRAMES};
use super::{Context, of_value, outside, render, state, under};
use crate::exception;
use crate::given::Given;
use crate::member::{Built, NEW, does, steps, web};
use crate::platform;
use crate::{tasks, window};
use renderer_heap::{List, Mem, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::bytes::Bytes;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{B, Machine, Next, Step};
use renderer_js::object::{ObjectValue, Row, tag};

/// What the device of the followed Chrome has on a machine without one: a rate, how many channels, and how long a sound is under way in it.
const RATE: f64 = 44100.0;
const COUNT: u32 = 2;
const LATENCY: f64 = 0.01;

fn new(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (home, is_offline): (Home, bool),
    (count, rate): (u32, f64),
) -> Value {
    let (r, new) = mem.make::<Context>(0);
    (new.is_offline, new.rate) = (is_offline.into(), rate);
    for hole in [&mut new.target, &mut new.promise, &mut new.task] {
        *hole = Value::HOLE;
    }
    let state = Value::handle::<{ tag::STATE }, _>(r);
    let context = Value::object(platform::make(interpreter, mem, home, state));
    let ends = node::ends(interpreter, mem, context, count).map(Value::object);
    let of = mem.edit(r);
    [of.destination, of.listener] = ends;
    context
}

fn context<'a>(call: &'a Call<'_, '_>) -> &'a Context {
    call.mem.get(of_value::<Context>(call.mem, call.this))
}

pub const BASE: &[Built] = &[
    does("destination", |call| Ok(context(call).destination)),
    does("listener", |call| Ok(context(call).listener)),
    does("sampleRate", |call| Ok(Value::number(context(call).rate))),
    does("currentTime", |call| {
        let time = render::time(call.interpreter, call.mem, call.this);
        Ok(Value::number(time))
    }),
    does("renderQuantumSize", |_| Ok(Value::number(FRAMES))),
    does("state", |call| {
        let name = state::NAMES[usize::from(context(call).state)];
        Ok(Value::name(call.store().name(name).0))
    }),
    does("createBuffer", |call| {
        let given = [0, 1, 2].map(|i| call.number(i));
        buffer::new(call, given).map(Value::object)
    }),
    does("createPeriodicWave", |call| {
        let [real, imag] = [0, 1].map(|i| call.given(i));
        let is_kept = call.given_field(2, 0);
        wave(call, [real, imag], is_kept)
    }),
    does("decodeAudioData", decodes),
];

/// §1.28 The PeriodicWave Interface.
pub const WAVE: &[Built] = &[does(NEW, |call| {
    // `disableNormalization`, `imag` and `real`.
    let [is_kept, imag, real] = [0, 1, 2].map(|i| call.given_field(1, i));
    let made = |call: &mut Call<'_, '_>, count: u32| {
        let all = List::default().extend(call.mem, (0..count).map(|_| Value::int(0)));
        Row::value(Row::of(call.mem, all))
    };
    let count = |call: &Call<'_, '_>, v: Value| call.mem.get(Row::at(v)).cells.len();
    let (real, imag) = match (real, imag) {
        // Without either it is a sine.
        (Value::HOLE, Value::HOLE) => {
            let imag = List::default().extend(call.mem, [Value::int(0), Value::int(1)]);
            let imag = Row::value(Row::of(call.mem, imag));
            (made(call, 2), imag)
        }
        (Value::HOLE, imag) => {
            let count = count(call, imag);
            (made(call, count), imag)
        }
        (real, Value::HOLE) => {
            let count = count(call, real);
            (real, made(call, count))
        }
        both => both,
    };
    let v = wave(call, [real, imag], is_kept)?;
    platform::made(call, v.as_object().expect("just made"))
})];

fn wave(call: &mut Call<'_, '_>, parts: [Value; 2], is_kept: Value) -> Result<Value, Stop> {
    let [real, imag] = parts.map(|part| call.mem.get(Row::at(part)).cells.len());
    let why = if real != imag {
        format!("length of real array ({real}) and length of imaginary array ({imag}) must match.")
    } else if real < 2 {
        under("length of the real array", real.into(), 2.0)
    } else {
        let is_kept = Value::boolean(is_kept == Value::TRUE);
        let all = List::default().extend(call.mem, [parts[0], parts[1], is_kept]);
        let state = Row::value(Row::of(call.mem, all));
        let r = platform::make(call.interpreter, call.mem, Home::PeriodicWave, state);
        return Ok(Value::object(r));
    };
    Err(exception::throw(call, "IndexSizeError", &why))
}

/// decodeAudioData ( audioData, successCallback, errorCallback ).
///
/// Residual. Not covered: every format, so that each file is one that cannot be decoded. The next diff builds: the sandboxed decoder of
/// a `player`, asked for the samples of a whole file. Absence shows as: a game whose sounds are all missing.
fn decodes(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let given = call.given(0).as_object().expect("a buffer");
    let bytes = Bytes::at(call.mem, given);
    let promise = call.interpreter.new_promise(call.mem);
    let (name, why) = match call.mem.get(bytes).is_detached() {
        true => ("DataCloneError", "Cannot decode detached ArrayBuffer"),
        false => ("EncodingError", "Unable to decode audio data"),
    };
    let of = call.mem.get(bytes);
    if !of.is_detached() && !of.is_memory() {
        Bytes::take(call.mem, bytes);
    }
    let error = exception::object(call.interpreter, call.mem, name, why);
    let error = Value::object(error);
    let fails = call.given(2);
    if fails != Value::HOLE && fails != Value::NULL {
        let machine = web(call.interpreter.store).calls_back;
        let given = List::default().extend(call.mem, [error]);
        let given = Row::value(Row::of(call.mem, given));
        tasks::queue(call.interpreter, call.mem, machine, [fails, given]);
    }
    call.interpreter.reject(call.mem, promise, error);
    Ok(promise)
}

pub const CONTEXT: &[Built] = &[
    does(NEW, |call| {
        // `sampleRate` behind `latencyHint` and `renderSizeHint`.
        let rate = call.given_field(0, SAMPLE_RATE).as_number();
        if let Some(rate) = rate.filter(|rate| !(RATES[0]..=RATES[1]).contains(rate)) {
            let why = outside("hardware sample rate", rate, RATES, [true; 2]);
            return Err(exception::throw(call, "NotSupportedError", &why));
        }
        let of = (Home::AudioContext, false);
        let shape = (COUNT, rate.unwrap_or(RATE));
        let context = new(call.interpreter, call.mem, of, shape);
        if window::is_touched(call.interpreter, call.mem) {
            runs(call.interpreter, call.mem, context, Value::HOLE);
        }
        platform::made(call, context.as_object().expect("just made"))
    }),
    does("baseLatency", |_| Ok(Value::number(LATENCY))),
    does("outputLatency", |_| Ok(Value::number(0.0))),
    does("getOutputTimestamp", |call| {
        let time = render::time(call.interpreter, call.mem, call.this);
        let now = match context(call).state {
            state::RUNNING => tasks::now(call.interpreter, call.mem),
            _ => 0.0,
        };
        let given = [Value::number(time), Value::number(now)];
        let names = ["contextTime", "performanceTime"];
        let above = renderer_js::realm::Intrinsic::ObjectPrototype;
        let above = call.interpreter.intrinsic(call.mem, above);
        let class = renderer_js::object::Class::Ordinary;
        let r = call.interpreter.object_of(call.mem, class, above, &[]);
        for (name, v) in names.into_iter().zip(given) {
            let name = call.interpreter.store.name(name);
            let plain = renderer_js::store::PLAIN;
            call.interpreter.add_name(call.mem, r, name, v, plain);
        }
        Ok(Value::object(r))
    }),
    does("resume", |call| {
        let promise = call.interpreter.new_promise(call.mem);
        if context(call).state == state::CLOSED {
            return Ok(rejected(
                call,
                promise,
                "Cannot resume a closed AudioContext.",
            ));
        }
        let of = of_value::<Context>(call.mem, call.this);
        call.mem.edit(of).is_held = 0;
        if window::is_touched(call.interpreter, call.mem) {
            runs(call.interpreter, call.mem, call.this, promise);
        } else {
            let waits = std::mem::take(&mut call.mem.edit(of).waits).push(call.mem, promise);
            call.mem.edit(of).waits = waits;
        }
        Ok(promise)
    }),
    steps("suspend", 0, |s| ends(s, state::SUSPENDED)),
    steps("close", 0, |s| ends(s, state::CLOSED)),
];

/// The place of `sampleRate` in AudioContextOptions and in OfflineAudioContextOptions, by name.
const SAMPLE_RATE: u32 = 2;

/// The promise of a member that a context in this state refuses.
fn rejected(call: &mut Call<'_, '_>, promise: Value, why: &str) -> Value {
    let error = exception::object(call.interpreter, call.mem, "InvalidStateError", why);
    call.interpreter
        .reject(call.mem, promise, Value::object(error));
    promise
}

/// Has a context run in a task, which then settles the promise, if there is one.
pub fn runs(interpreter: &mut Interpreter<'_>, mem: &mut Mem, context: Value, promise: Value) {
    let machine = web(interpreter.store).turn_audio;
    let to = Value::int(state::RUNNING.into());
    tasks::queue(interpreter, mem, machine, [context, to, promise]);
}

/// suspend ( ) and close ( ).
fn ends(s: &mut Step<'_, '_>, to: u16) -> Next {
    let this = s.at(B);
    if let Some(next) = render::lags(s, this) {
        return next;
    }
    let promise = s.interpreter.new_promise(s.mem);
    let of = of_value::<Context>(s.mem, this);
    if s.mem.get(of).state == state::CLOSED {
        let why = match to {
            state::SUSPENDED => "Cannot suspend a closed AudioContext.",
            _ => "Cannot close a closed AudioContext.",
        };
        let error = exception::object(s.interpreter, s.mem, "InvalidStateError", why);
        s.interpreter.reject(s.mem, promise, Value::object(error));
        return Next::Return(promise);
    }
    s.mem.edit(of).is_held = 1;
    let machine = web(s.interpreter.store).turn_audio;
    let given = [this, Value::int(to.into()), promise];
    tasks::queue(s.interpreter, s.mem, machine, given);
    Next::Return(promise)
}

/// The task by which the context in `A` gets into the state in `B`, for the promise in `C` or a hole.
pub fn turns(s: &mut Step<'_, '_>) -> Next {
    let (context, promise) = (s.at(renderer_js::machine::A), s.at(renderer_js::machine::C));
    let to = s.at(B).as_int().expect("a state") as u16;
    if let Some(next) = render::lags(s, context) {
        return next;
    }
    let r = of_value::<Context>(s.mem, context);
    let is_closed = s.mem.get(r).state == state::CLOSED;
    if s.mem.get(r).state != to && !is_closed {
        let now = tasks::now(s.interpreter, s.mem);
        let of = s.mem.edit(r);
        of.begun = now - of.frame * 1000.0 / of.rate;
        render::turns(s.interpreter, s.mem, context, to);
        render::wakes(s.interpreter, s.mem, context);
    }
    let mut all = Vec::new();
    if to == state::RUNNING {
        let waits = std::mem::take(&mut s.mem.edit(r).waits);
        all.extend(waits.iter(s.mem));
    }
    all.extend(Some(promise).filter(|promise| *promise != Value::HOLE));
    for promise in all {
        s.interpreter.fulfil(s.mem, promise, Value::UNDEFINED);
    }
    Next::Return(Value::UNDEFINED)
}

pub const OFFLINE: &[Built] = &[
    does(NEW, |call| {
        let [count, length, rate] = match call.given(1).as_number() {
            Some(length) => [call.number(0), length, call.number(2)],
            // `length`, `numberOfChannels`, `renderSizeHint` and `sampleRate`.
            None => {
                let [length, count, rate] = [0, 1, SAMPLE_RATE + 1].map(|i| {
                    let given = call.given_field(0, i);
                    given.as_number().expect("a number")
                });
                [count, length, rate]
            }
        };
        let why = if length == 0.0 {
            under("number of frames", length, 1.0)
        } else if !(1.0..=CHANNELS).contains(&count) {
            outside("number of channels", count, [1.0, CHANNELS], [true; 2])
        } else if !(RATES[0]..=RATES[1]).contains(&rate) {
            outside("sampleRate", rate, RATES, [true; 2])
        } else {
            String::new()
        };
        if !why.is_empty() {
            return Err(exception::throw(call, "NotSupportedError", &why));
        }
        let of = (Home::OfflineAudioContext, true);
        let context = new(call.interpreter, call.mem, of, (count as u32, rate));
        let r = of_value::<Context>(call.mem, context);
        call.mem.edit(r).length = length;
        platform::made(call, context.as_object().expect("just made"))
    }),
    does("length", |call| Ok(Value::number(context(call).length))),
    does("startRendering", |call| {
        let of = context(call);
        let name = state::NAMES[usize::from(of.state)];
        let why = match of.state {
            state::CLOSED => {
                "cannot call startRendering on an OfflineAudioContext in a stopped state."
                    .to_owned()
            }
            state::RUNNING => {
                format!("cannot startRendering when an OfflineAudioContext is {name}")
            }
            _ if of.promise != Value::HOLE => {
                "cannot call startRendering more than once".to_owned()
            }
            _ => String::new(),
        };
        if !why.is_empty() {
            return Err(exception::throw(call, "InvalidStateError", &why));
        }
        let (rate, length) = (of.rate, of.length);
        let count = node::unit(call.mem, of.destination.as_object().expect("a node")).count;
        let target = buffer::make(call.interpreter, call.mem, count, length as u32, rate);
        let promise = call.interpreter.new_promise(call.mem);
        let r = of_value::<Context>(call.mem, call.this);
        let of = call.mem.edit(r);
        (of.target, of.promise) = (Value::object(target), promise);
        goes(call);
        Ok(promise)
    }),
    does("suspend", |call| {
        let (when, of) = (call.number(0), context(call));
        let (rate, length) = (of.rate, of.length);
        let whole = length / rate;
        let frame = ((when * rate).floor() / FRAMES).ceil() * FRAMES;
        let halts: Vec<Value> = of.halts.iter(call.mem).collect();
        let at = |halt: &[Value; 2]| halt[0].as_number().expect("a frame");
        let pairs = halts.as_chunks::<2>().0;
        let g = super::shown;
        let why = if of.state == state::CLOSED {
            "the rendering is already finished".to_owned()
        } else if when < 0.0 {
            format!("negative suspend time ({}) is not allowed", g(when))
        } else if whole <= when {
            format!(
                "cannot schedule a suspend at {when} seconds because it is greater than or equal to the total render duration of {length} frames ({whole} seconds)"
            )
        } else if frame < of.frame {
            let now = of.frame.min(length);
            format!(
                "suspend({}) failed to suspend at frame {frame} because it is earlier than the current frame of {now} ({} seconds)",
                g(when),
                g(now / rate)
            )
        } else if pairs.iter().any(|halt| at(halt) == frame) {
            format!(
                "cannot schedule more than one suspend at frame {frame} ({} seconds)",
                g(when)
            )
        } else {
            let promise = call.interpreter.new_promise(call.mem);
            let place = pairs.partition_point(|halt| at(halt) < frame) * 2;
            let mut halts = halts;
            halts.splice(place..place, [Value::number(frame), promise]);
            let halts = List::default().extend(call.mem, halts);
            let r = of_value::<Context>(call.mem, call.this);
            call.mem.edit(r).halts = halts;
            return Ok(promise);
        };
        Err(exception::throw(call, "InvalidStateError", &why))
    }),
    does("resume", |call| {
        let of = context(call);
        let why = if of.state == state::CLOSED || of.promise == Value::HOLE {
            "cannot resume an offline context that has not started"
        } else {
            if of.state == state::SUSPENDED {
                goes(call);
            }
            let promise = call.interpreter.new_promise(call.mem);
            let done = Value::UNDEFINED;
            call.interpreter.fulfil(call.mem, promise, done);
            return Ok(promise);
        };
        Err(exception::throw(call, "InvalidStateError", why))
    }),
    does("close", |call| {
        if context(call).state == state::CLOSED {
            let why = "cannot close a closed offline context";
            return Err(exception::throw(call, "InvalidStateError", why));
        }
        render::turns(call.interpreter, call.mem, call.this, state::CLOSED);
        let promise = call.interpreter.new_promise(call.mem);
        let done = Value::UNDEFINED;
        call.interpreter.fulfil(call.mem, promise, done);
        Ok(promise)
    }),
];

/// An offline context renders, in a task.
fn goes(call: &mut Call<'_, '_>) {
    render::turns(call.interpreter, call.mem, call.this, state::RUNNING);
    let machine: Machine = web(call.interpreter.store).render_audio;
    tasks::queue(call.interpreter, call.mem, machine, [call.this]);
}
