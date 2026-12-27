//! §1.6 The AudioParam Interface, as blink's audio_param.cc and audio_param_handler.cc have it.

use super::{Context, Dial, keeps, kept, of, of_value, shown, under};
use crate::audio::render;
use crate::exception;
use crate::given::Given;
use crate::member::{Built, attribute, attribute_of_steps, does, steps, web};
use crate::platform;
use audio::param::{Clock, Event, Kind, Param};
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Next, Step};
use renderer_js::object::{Object, ObjectValue, tag};

pub const PARAM: &[Built] = &[
    attribute_of_steps("value", value, |s| {
        let (this, given) = (this(s), s.given(0).as_number().expect("a number"));
        if let Some(next) = render::lags(s, context_of(s.mem, this)) {
            return next;
        }
        let mut param = read(s.mem, this);
        param.set(given as f32);
        let (value, clock) = (param.value, clock_of(s.mem, this));
        write(s.mem, this, &mut param);
        inserts(s, this, Event::new(Kind::Set, value, clock.time()))
    }),
    attribute(
        "automationRate",
        |call| {
            let word = match read(call.mem, this_of(call)).is_audio_rate {
                true => "a-rate",
                false => "k-rate",
            };
            Ok(Value::name(call.store().name(word).0))
        },
        |call| {
            let this = this_of(call);
            let is_audio_rate = call.given(0) == Value::name(call.store().name("a-rate").0);
            let of = call.mem.get(of::<Dial>(call.mem, this));
            if of.is_fixed != 0 {
                let name = of.name.as_name().expect("a name");
                let name = call.store().text(renderer_js::store::Name(name));
                let word = if is_audio_rate { "a-rate" } else { "k-rate" };
                let why =
                    format!("{name}.automationRate is fixed and cannot be changed to \"{word}\"");
                return Err(exception::throw(call, "InvalidStateError", &why));
            }
            let mut param = read(call.mem, this);
            param.is_audio_rate = is_audio_rate;
            write(call.mem, this, &mut param);
            Ok(Value::UNDEFINED)
        },
    ),
    does("defaultValue", |call| number(call, |param| param.default)),
    does("minValue", |call| number(call, |param| param.least)),
    does("maxValue", |call| number(call, |param| param.most)),
    steps("setValueAtTime", 1, |s| {
        scheduled(s, |_, value, _| (Kind::Set, value))
    }),
    steps("linearRampToValueAtTime", 1, |s| {
        scheduled(s, |now, value, called| {
            (Kind::Linear { from: now, called }, value)
        })
    }),
    steps("exponentialRampToValueAtTime", 1, |s| {
        if s.given(0).as_number() == Some(0.0) {
            const LEAST: f64 = 1.401_298_464_324_817e-45;
            let [value, least] = [0.0, LEAST].map(shown);
            let why = format!(
                "The float target value provided ({value}) should not be in the range (-{least}, {least})."
            );
            return refuse(s, &why);
        }
        scheduled(s, |now, value, called| {
            (Kind::Exponential { from: now, called }, value)
        })
    }),
    steps("setTargetAtTime", 1, |s| {
        let constant = s.given(2).as_number().expect("a number");
        if s.given(1).as_number().is_some_and(|time| time >= 0.0) && constant < 0.0 {
            return is_before(s, "Time constant", constant);
        }
        scheduled(s, |_, value, _| match constant == 0.0 {
            true => (Kind::Set, value),
            false => (Kind::Target { constant }, value),
        })
    }),
    steps("setValueCurveAtTime", 1, curve),
    steps("cancelScheduledValues", 1, |s| {
        cancels(s, |param, time, _| param.cancel(time))
    }),
    steps("cancelAndHoldAtTime", 1, |s| {
        cancels(s, |param, time, clock| param.hold(time, clock))
    }),
];

fn this(s: &Step<'_, '_>) -> Ref<Object> {
    s.object(renderer_js::machine::B)
}

fn this_of(call: &Call<'_, '_>) -> Ref<Object> {
    call.this.as_object().expect("checked by who calls")
}

fn number(call: &mut Call<'_, '_>, of: fn(&Param) -> f32) -> Result<Value, Stop> {
    let param = read(call.mem, this_of(call));
    Ok(Value::number(of(&param).into()))
}

fn context_of(mem: &Mem, r: Ref<Object>) -> Value {
    mem.get(of::<Dial>(mem, r)).context
}

pub fn clock_of(mem: &Mem, r: Ref<Object>) -> Clock {
    render::clock(mem.get(of_value::<Context>(mem, context_of(mem, r))))
}

/// The timeline of an AudioParam.
pub fn read(mem: &Mem, r: Ref<Object>) -> Param {
    let mut param = Param::new(0.0, [0.0; 2], false);
    let bytes = mem.get(of::<Dial>(mem, r)).kept;
    kept(mem, bytes, |state| param.state(state));
    param
}

pub fn write(mem: &mut Mem, r: Ref<Object>, param: &mut Param) {
    let bytes = keeps(mem, |state| param.state(state));
    let dial = of::<Dial>(mem, r);
    mem.edit(dial).kept = bytes;
}

/// A new AudioParam.
pub fn make(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    context: Value,
    name: &str,
    (mut param, is_fixed): (Param, bool),
) -> Ref<Object> {
    let bytes = keeps(mem, |state| param.state(state));
    let name = Value::name(interpreter.store.name(name).0);
    let (r, new) = mem.make::<Dial>(0);
    (new.is_fixed, new.context, new.name) = (is_fixed.into(), context, name);
    new.kept = bytes;
    let state = Value::handle::<{ tag::STATE }, _>(r);
    platform::make(interpreter, mem, Home::AudioParam, state)
}

fn value(s: &mut Step<'_, '_>) -> Next {
    let this = this(s);
    if let Some(next) = render::lags(s, context_of(s.mem, this)) {
        return next;
    }
    let mut param = read(s.mem, this);
    let context = s
        .mem
        .get(of_value::<Context>(s.mem, context_of(s.mem, this)));
    // What an offline one had in its last quantum was written by that.
    if !context.is_unheard() {
        return Next::Return(Value::number(param.value.into()));
    }
    let value = param.steady(render::clock(context));
    write(s.mem, this, &mut param);
    Next::Return(Value::number(value.into()))
}

/// A RangeError of the member.
fn refuse(s: &mut Step<'_, '_>, why: &str) -> Next {
    let store = s.interpreter.store;
    let context = web(store).context_of(store, s.mem, s.object(A));
    s.range_error(&web(store).refusal(context, why))
}

fn is_before(s: &mut Step<'_, '_>, what: &str, time: f64) -> Next {
    let why = format!(
        "{what} must be a finite non-negative number: {}",
        shown(time)
    );
    refuse(s, &why)
}

/// A member whose arguments are a value and a time. `kind`: from what the parameter is now, the value and the time of the call.
fn scheduled(s: &mut Step<'_, '_>, kind: impl Fn(f32, f32, f64) -> (Kind, f32)) -> Next {
    let this = this(s);
    let [value, time] = [0, 1].map(|i| s.given(i).as_number().expect("a number"));
    if time < 0.0 {
        return is_before(s, "Time", time);
    }
    if let Some(next) = render::lags(s, context_of(s.mem, this)) {
        return next;
    }
    let now = clock_of(s.mem, this).time();
    let (kind, value) = kind(read(s.mem, this).value, value as f32, now);
    inserts(s, this, Event::new(kind, value, time.max(now)))
}

/// Puts the event in, or says which one it would be in the middle of. The member gives the parameter, and a setter nothing.
fn inserts(s: &mut Step<'_, '_>, this: Ref<Object>, event: Event) -> Next {
    let (mut param, clock) = (read(s.mem, this), clock_of(s.mem, this));
    let end = match &event.kind {
        Kind::Curve { duration, end, .. } => {
            Some(Event::new(Kind::CurveEnd, *end, event.time + duration))
        }
        _ => None,
    };
    let told = event.clone();
    if let Err(old) = param.insert(event, clock) {
        let why = format!("{} overlaps {}", written(&told), written(&old));
        return exception::next(s, "NotSupportedError", &why);
    }
    if let Some(end) = end {
        let is_in = param.insert(end, clock);
        debug_assert!(is_in.is_ok(), "the end of a curve is in no other");
    }
    write(s.mem, this, &mut param);
    let context = context_of(s.mem, this);
    render::wakes(s.interpreter, s.mem, context);
    Next::Return(Value::object(this))
}

fn curve(s: &mut Step<'_, '_>) -> Next {
    let this = this(s);
    let [time, duration] = [1, 2].map(|i| s.given(i).as_number().expect("a number"));
    if time < 0.0 {
        return is_before(s, "Time", time);
    }
    if duration <= 0.0 {
        let duration = shown(duration);
        let why = format!("Duration must be a finite positive number: {duration}");
        return refuse(s, &why);
    }
    let row = renderer_js::object::Row::at(s.given(0));
    let points = *s.mem.get(row).cells;
    if points.len() < 2 {
        let why = under("curve length", points.len().into(), 2.0);
        return exception::next(s, "InvalidStateError", &why);
    }
    if let Some(next) = render::lags(s, context_of(s.mem, this)) {
        return next;
    }
    s.work.charge(points.len().into());
    let points = points.iter(s.mem);
    let points = points.map(|v| v.as_number().expect("a number") as f32);
    let points: Vec<f32> = points.collect();
    let time = time.max(clock_of(s.mem, this).time());
    inserts(s, this, Event::curve(points, time, duration))
}

fn cancels(s: &mut Step<'_, '_>, how: impl Fn(&mut Param, f64, Clock)) -> Next {
    let (this, time) = (this(s), s.given(0).as_number().expect("a number"));
    if time < 0.0 {
        return is_before(s, "Time", time);
    }
    if let Some(next) = render::lags(s, context_of(s.mem, this)) {
        return next;
    }
    let (mut param, clock) = (read(s.mem, this), clock_of(s.mem, this));
    how(&mut param, time.max(clock.time()), clock);
    write(s.mem, this, &mut param);
    let context = context_of(s.mem, this);
    render::wakes(s.interpreter, s.mem, context);
    Next::Return(Value::object(this))
}

/// `EventToString`.
fn written(event: &Event) -> String {
    let (value, time) = (shown(f64::from(event.value)), event.time);
    match &event.kind {
        Kind::Set => format!("setValueAtTime({value}, {time})"),
        Kind::Linear { .. } => format!("linearRampToValueAtTime({value}, {time})"),
        Kind::Exponential { .. } => format!("exponentialRampToValue({value}, {time})"),
        Kind::Target { constant } => format!("setTargetAtTime({value}, {time}, {constant})"),
        Kind::Curve { duration, .. } => {
            format!("setValueCurveAtTime(..., {time}, {duration})")
        }
        Kind::CurveEnd | Kind::Hold { .. } => {
            unreachable!("another may stand in the middle of these")
        }
    }
}
