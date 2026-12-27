//! Web Animations §6 Programming interface: the members of animations, timelines and of what has some.

use super::effects::commit;
use super::playback::{
    Refused, cancel, finish, is_ready_now, make, pause, play, seek, set_effect, update,
};
use super::{
    NOTHING, State, all_of, apply_rate, cell, clock, css, effective_rate, end, is_relevant, number,
    of, rate, relist, resolved, row, set, state, target, time, timeline_time, unheld_time,
};
use crate::given::Given;
use crate::member::{Built, NEW, attribute, does, steps, type_error};
use crate::{boxes, exception, platform, window};
use renderer_dom::Tree;
use renderer_dom::node::Node;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Next, Step};
use renderer_js::need;
use renderer_js::object::ObjectValue;

/// `document.timeline`.
pub(super) fn timeline(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Value {
    let document = window::document(interpreter, mem);
    let key = platform::own_name(interpreter.store, "timeline");
    if let Some(kept) = interpreter.own_name(mem, document, key) {
        return kept.value;
    }
    let state = row(mem, [Value::int(0)]);
    let made = platform::make(interpreter, mem, Home::DocumentTimeline, state);
    platform::keep(interpreter, mem, document, key, Value::object(made));
    Value::object(made)
}

fn refused(call: &mut Call<'_, '_>, done: Result<(), Refused>) -> Result<Value, Stop> {
    match done {
        Ok(()) => Ok(Value::UNDEFINED),
        Err(why) => Err(exception::throw(call, "InvalidStateError", why)),
    }
}

pub(super) fn part<const PART: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    Ok(cell(call.mem, call.this, PART))
}

/// A script has it play or pause.
fn plays(call: &mut Call<'_, '_>) {
    set(call.mem, call.this, of::IS_PLAYED, Value::TRUE);
}

/// css-animations-2 §4.6 and css-transitions-2 §6.2 Requirements on pending style changes: one of a style is as the style is by now.
fn flushes(call: &mut Call<'_, '_>) {
    if cell(call.mem, call.this, of::OWNER) != Value::NULL {
        css::settled(call.interpreter, call.mem);
    }
}

/// §4.5.5 Setting the start time of an animation.
fn set_start(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (this, to) = (call.this, call.given(0).as_number());
    let was_paused = state(call.interpreter, call.mem, this) == State::Paused;
    let now = timeline_time(call.interpreter, call.mem, this);
    if now.is_none() && to.is_some() {
        set(call.mem, this, of::HOLD, Value::NULL);
    }
    let previous = time(call.interpreter, call.mem, this);
    apply_rate(call.mem, this);
    set(call.mem, this, of::START, resolved(to));
    match to {
        Some(_) if rate(call.mem, this) != 0.0 => set(call.mem, this, of::HOLD, Value::NULL),
        Some(_) => {}
        None => set(call.mem, this, of::HOLD, resolved(previous)),
    }
    is_ready_now(call.interpreter, call.mem, this);
    update(call.interpreter, call.mem, this, true, false);
    if was_paused != (state(call.interpreter, call.mem, this) == State::Paused) {
        plays(call);
    }
    Ok(Value::UNDEFINED)
}

fn set_time(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let this = call.this;
    match call.given(0).as_number() {
        Some(to) => seek(call.interpreter, call.mem, this, to),
        None if time(call.interpreter, call.mem, this).is_some() => {
            let why = "currentTime may not be changed from resolved to unresolved";
            return Err(type_error(call, why));
        }
        None => {}
    }
    Ok(Value::UNDEFINED)
}

/// §4.5.2 Setting the timeline of an animation.
fn set_timeline(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (this, to) = (call.this, call.given(0));
    if number(call.mem, this, of::START).is_some() {
        set(call.mem, this, of::HOLD, Value::NULL);
    }
    // Chrome 159 has an event of an animation that loses its timeline say when that was, and one of a transition 0.
    let is_transition = cell(call.mem, this, of::IS_TRANSITION) == Value::TRUE;
    if to == Value::NULL && !is_transition {
        css::canceled(call.interpreter, call.mem, this);
    }
    set(call.mem, this, of::TIMELINE, to);
    if to == Value::NULL && is_transition {
        css::canceled(call.interpreter, call.mem, this);
    }
    update(call.interpreter, call.mem, this, false, false);
    Ok(Value::UNDEFINED)
}

/// §4.5.15.1 Setting the playback rate of an animation.
fn set_rate(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (this, to) = (call.this, call.given(0));
    set(call.mem, this, of::PENDING_RATE, Value::NULL);
    let previous = time(call.interpreter, call.mem, this);
    set(call.mem, this, of::RATE, to);
    match previous {
        Some(time) => seek(call.interpreter, call.mem, this, time),
        None => update(call.interpreter, call.mem, this, true, false),
    }
    Ok(Value::UNDEFINED)
}

/// §4.5.15.2 Seamlessly updating the playback rate of an animation.
fn update_rate(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (this, to) = (call.this, call.given(0));
    let before = state(call.interpreter, call.mem, this);
    set(call.mem, this, of::PENDING_RATE, to);
    if cell(call.mem, this, of::PENDING) != NOTHING {
        return Ok(Value::UNDEFINED);
    }
    let has_time = time(call.interpreter, call.mem, this).is_some();
    match before {
        State::Running if has_time => {
            let done = play(call.interpreter, call.mem, this, false);
            return refused(call, done);
        }
        State::Finished if has_time => {
            let free = unheld_time(call.interpreter, call.mem, this).unwrap_or_default();
            let now = timeline_time(call.interpreter, call.mem, this);
            let to = to.as_number().expect("a number");
            let start = now.map(|now| if to == 0.0 { now } else { now - free / to });
            set(call.mem, this, of::START, resolved(start));
            apply_rate(call.mem, this);
            update(call.interpreter, call.mem, this, false, false);
        }
        _ => apply_rate(call.mem, this),
    }
    Ok(Value::UNDEFINED)
}

/// §4.5.16 Reversing an animation.
fn reverse(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let this = call.this;
    let was_paused = state(call.interpreter, call.mem, this) == State::Paused;
    if cell(call.mem, this, of::TIMELINE) == Value::NULL {
        let why = "Cannot reverse an animation with no active timeline";
        return Err(exception::throw(call, "InvalidStateError", why));
    }
    let before = cell(call.mem, this, of::PENDING_RATE);
    let own = Value::number(0.0 - effective_rate(call.mem, this));
    set(call.mem, this, of::PENDING_RATE, own);
    let done = play(call.interpreter, call.mem, this, true);
    match done {
        Ok(()) if was_paused => plays(call),
        Ok(()) => {}
        Err(_) => set(call.mem, this, of::PENDING_RATE, before),
    }
    refused(call, done)
}

/// web-animations-2 §2.3.11 "overall progress" of an animation.
fn overall_progress(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    if cell(call.mem, call.this, of::EFFECT) == Value::NULL {
        return Ok(Value::NULL);
    }
    let end = end(call.interpreter.store, call.mem, call.this);
    let time = time(call.interpreter, call.mem, call.this);
    Ok(resolved(time.map(|time| match end {
        0.0 if time < 0.0 => 0.0,
        0.0 => 1.0,
        f64::INFINITY => 0.0,
        end => (time / end).clamp(0.0, 1.0),
    })))
}

pub const ANIMATION: &[Built] = &[
    does(NEW, |call| {
        let effect = call.given(0);
        let timeline = match call.given(1) {
            Value::HOLE => timeline(call.interpreter, call.mem),
            timeline => timeline,
        };
        let what = (effect, timeline);
        let made = make(call.interpreter, call.mem, Home::Animation, what, &[]);
        platform::made(call, made.as_object().expect("it was made"))
    }),
    attribute("id", part::<{ of::ID }>, |call| {
        let (this, to) = (call.this, call.given(0));
        set(call.mem, this, of::ID, to);
        Ok(Value::UNDEFINED)
    }),
    attribute("effect", part::<{ of::EFFECT }>, |call| {
        let (this, to) = (call.this, call.given(0));
        set_effect(call.interpreter, call.mem, this, to);
        Ok(Value::UNDEFINED)
    }),
    attribute("timeline", part::<{ of::TIMELINE }>, set_timeline),
    attribute("startTime", part::<{ of::START }>, set_start),
    attribute(
        "currentTime",
        |call| Ok(resolved(time(call.interpreter, call.mem, call.this))),
        set_time,
    ),
    attribute(
        "playbackRate",
        |call| Ok(Value::number(rate(call.mem, call.this))),
        set_rate,
    ),
    does("playState", |call| {
        flushes(call);
        let state = match state(call.interpreter, call.mem, call.this) {
            State::Idle => "idle",
            State::Running => "running",
            State::Paused => "paused",
            State::Finished => "finished",
        };
        Ok(Value::name(call.interpreter.store.name(state).0))
    }),
    does("replaceState", part::<{ of::REPLACE }>),
    does("pending", |call| {
        flushes(call);
        let pending = cell(call.mem, call.this, of::PENDING);
        Ok(Value::boolean(pending != NOTHING))
    }),
    does("ready", |call| {
        flushes(call);
        part::<{ of::READY }>(call)
    }),
    does("finished", part::<{ of::FINISHED }>),
    does("overallProgress", overall_progress),
    does("play", |call| {
        let done = play(call.interpreter, call.mem, call.this, true);
        if done.is_ok() {
            plays(call);
        }
        refused(call, done)
    }),
    does("pause", |call| {
        let done = pause(call.interpreter, call.mem, call.this);
        if done.is_ok() {
            plays(call);
        }
        refused(call, done)
    }),
    does("reverse", reverse),
    does("updatePlaybackRate", update_rate),
    does("finish", |call| {
        let done = finish(call.interpreter, call.mem, call.this);
        refused(call, done)
    }),
    does("cancel", |call| {
        let this = call.this;
        cancel(call.interpreter, call.mem, this);
        Ok(Value::UNDEFINED)
    }),
    does("persist", |call| {
        let state = Value::name(call.interpreter.store.name("persisted").0);
        let this = call.this;
        set(call.mem, this, of::REPLACE, state);
        relist(call.interpreter, call.mem, this, false);
        Ok(Value::UNDEFINED)
    }),
    does("commitStyles", commit),
];

pub const TIMELINE: &[Built] = &[
    does("currentTime", |call| {
        let origin = number(call.mem, call.this, 0).unwrap_or_default();
        Ok(Value::number(clock(call.interpreter, call.mem) - origin))
    }),
    does("duration", |_| Ok(Value::NULL)),
];

pub const DOCUMENT_TIMELINE: &[Built] = &[does(NEW, |call| {
    let origin = call.given_field(0, 0);
    let state = row(call.mem, [origin]);
    let home = Home::DocumentTimeline;
    let r = platform::make(call.interpreter, call.mem, home, state);
    platform::made(call, r)
})];

pub const DOCUMENT: &[Built] = &[does("timeline", |call| {
    Ok(timeline(call.interpreter, call.mem))
})];

/// The relevant animations of the elements that `is_of` is true of. css-transitions-2 §6.2 has them be of the styles as they are now: who
/// asks has these brought up first.
pub(crate) fn listed(s: &mut Step<'_, '_>, is_of: impl Fn(&Mem, Ref<Node>) -> bool) -> Value {
    let document = window::document(s.interpreter, s.mem);
    let mut all = all_of(s.interpreter.store, s.mem, document);
    all.retain(|animation| {
        let target = target(s.mem, *animation);
        is_relevant(s.interpreter, s.mem, *animation)
            && target.is_some_and(|target| is_of(s.mem, target))
    });
    let list = List::default().extend(s.mem, all);
    s.interpreter.array(s.mem, list)
}

/// Whether a node is another or in it.
pub(super) fn is_in(mem: &Mem, r: Ref<Node>, around: Ref<Node>) -> bool {
    std::iter::successors(Some(r), |r| mem.get(*r).parent().some()).any(|r| r == around)
}

/// §6.10 Extensions to the DocumentOrShadowRoot interface mixin.
pub const SCOPE: &[Built] = &[steps("getAnimations", 0, |s| {
    need!(boxes::styles_ready(s));
    let this = s.this_node();
    Next::Return(listed(s, |mem, target| is_in(mem, target, this)))
})];
