//! Web Animations §4.5 Animations: what has one play, rest, be sought, end and be canceled, its promises, and what is told of it.

use super::{
    KEPT, NOTHING, PAUSES, PLAYS, State, all, all_of, apply_rate, cell, css, effect,
    effective_rate, end, keep, number, of, rate, relist, resolved, row, set, state, target, time,
    timeline, timeline_time, timing, unheld_time,
};
use crate::member::web;
use crate::{event, exception, pace, platform, rendering, window};
use renderer_heap::{List, Mem, Value};
use renderer_idl::Home;
use renderer_js::builtins::promise;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Next, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::store::Name;
use timing::Phase;

/// A promise that is resolved, or not, with the animation.
fn new_promise(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    animation: Value,
    is_resolved: bool,
) -> Value {
    let promise = interpreter.new_promise(mem);
    if is_resolved {
        interpreter.fulfil(mem, promise, animation);
    }
    promise
}

/// Resolves the promise in a cell with the animation.
fn resolve(interpreter: &Interpreter<'_>, mem: &mut Mem, animation: Value, i: u32) {
    let promise = cell(mem, animation, i);
    if promise::is_pending(mem, promise) {
        interpreter.fulfil(mem, promise, animation);
    }
}

fn renew(interpreter: &Interpreter<'_>, mem: &mut Mem, animation: Value, i: u32) {
    let new = new_promise(interpreter, mem, animation, false);
    set(mem, animation, i, new);
}

fn abort(interpreter: &mut Interpreter<'_>, mem: &mut Mem, animation: Value, i: u32) {
    let promise = cell(mem, animation, i);
    if promise::is_pending(mem, promise) {
        promise::handle(mem, promise);
        let why = "The user aborted a request.";
        let error = exception::object(interpreter, mem, "AbortError", why);
        interpreter.reject(mem, promise, Value::object(error));
    }
}

/// Has a frame come for an event, at which the "pending animation event queue" is emptied: `at` is where it is dispatched.
pub(super) fn tell(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    animation: Value,
    (event, at): (Value, Value),
    due: Option<f64>,
) {
    let frames = rendering::of(interpreter, mem);
    // None goes before one that the animation told of earlier.
    let told = number(mem, animation, of::TOLD);
    let due = told.into_iter().chain(due).reduce(f64::max);
    set(mem, animation, of::TOLD, resolved(due));
    let told = row(mem, [event, at, resolved(due), animation]);
    let events = std::mem::take(&mut mem.edit(frames).events).push(mem, told);
    mem.edit(frames).events = events;
    rendering::ask(interpreter, mem);
}

pub(super) fn tell_playback(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    animation: Value,
    kind: &str,
    (time, due): (Option<f64>, Option<f64>),
) {
    let timeline = resolved(timeline_time(interpreter, mem, animation));
    let given = [("currentTime", resolved(time)), ("timelineTime", timeline)];
    let home = Home::AnimationPlaybackEvent;
    let event = event::create(interpreter, mem, home, kind, 0, &given);
    let what = (Value::object(event), animation);
    tell(interpreter, mem, animation, what, due);
}

/// "Finish notification steps".
fn finishes(interpreter: &mut Interpreter<'_>, mem: &mut Mem, animation: Value) {
    if state(interpreter, mem, animation) != State::Finished {
        return;
    }
    resolve(interpreter, mem, animation, of::FINISHED);
    let time = time(interpreter, mem, animation);
    let end = end(interpreter.store, mem, animation);
    let due = origin_time(mem, animation, end);
    tell_playback(interpreter, mem, animation, "finish", (time, due));
}

/// The time of the page at which an animation comes to a time of its own.
pub(crate) fn origin_time(mem: &Mem, animation: Value, time: f64) -> Option<f64> {
    let timeline = cell(mem, animation, of::TIMELINE);
    let origin = (timeline != Value::NULL).then(|| number(mem, timeline, 0))??;
    let (start, rate) = (number(mem, animation, of::START)?, rate(mem, animation));
    let at = if rate == 0.0 { 0.0 } else { time / rate };
    Some(start + at + origin)
}

/// The microtask of the "finish notification steps" of all that wait for theirs.
pub fn finish_all(s: &mut Step<'_, '_>) -> Next {
    let frames = rendering::of(s.interpreter, s.mem);
    let waiting = std::mem::take(&mut s.mem.edit(frames).finishing);
    for animation in all(s.mem, *waiting) {
        finishes(s.interpreter, s.mem, animation);
    }
    Next::Return(Value::UNDEFINED)
}

/// §4.5.12 Updating the finished state.
pub(super) fn update(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    animation: Value,
    did_seek: bool,
    is_at_once: bool,
) {
    bring(interpreter, mem, animation, did_seek, is_at_once);
    relist(interpreter, mem, animation, false);
    plan(interpreter, mem, animation);
}

/// The same but for its places in the lists and what is planned for it.
pub(super) fn bring(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    animation: Value,
    did_seek: bool,
    is_at_once: bool,
) {
    let free = match did_seek {
        true => time(interpreter, mem, animation),
        false => unheld_time(interpreter, mem, animation),
    };
    let is_pending = cell(mem, animation, of::PENDING) != NOTHING;
    let start = number(mem, animation, of::START);
    if let Some(free) = free.filter(|_| start.is_some() && !is_pending) {
        let (rate, end) = (rate(mem, animation), end(interpreter.store, mem, animation));
        let previous = number(mem, animation, of::PREVIOUS);
        if rate > 0.0 && free >= end {
            let hold = match did_seek {
                true => free,
                false => previous.map_or(end, |previous| previous.max(end)),
            };
            set(mem, animation, of::HOLD, Value::number(hold));
        } else if rate < 0.0 && free <= 0.0 {
            let hold = match did_seek {
                true => free,
                false => previous.map_or(0.0, |previous| previous.min(0.0)),
            };
            set(mem, animation, of::HOLD, Value::number(hold));
        } else if rate != 0.0 {
            let hold = number(mem, animation, of::HOLD);
            let now = timeline_time(interpreter, mem, animation);
            if let Some((hold, now)) = hold.zip(now).filter(|_| did_seek) {
                set(mem, animation, of::START, Value::number(now - hold / rate));
            }
            set(mem, animation, of::HOLD, Value::NULL);
        }
    }
    let time = resolved(time(interpreter, mem, animation));
    set(mem, animation, of::PREVIOUS, time);
    let is_finished = state(interpreter, mem, animation) == State::Finished;
    let promise = cell(mem, animation, of::FINISHED);
    let is_told = !promise::is_pending(mem, promise);
    if is_finished && !is_told {
        notify(interpreter, mem, animation, is_at_once);
    }
    if !is_finished && is_told {
        renew(interpreter, mem, animation, of::FINISHED);
    }
}

/// Has the finish notification steps run, now or as a microtask that is queued once.
fn notify(interpreter: &mut Interpreter<'_>, mem: &mut Mem, animation: Value, is_at_once: bool) {
    let frames = rendering::of(interpreter, mem);
    let mut waiting = all(mem, *mem.get(frames).finishing);
    let is_empty = waiting.is_empty();
    let own = waiting.iter().position(|of| *of == animation);
    match (own, is_at_once) {
        (Some(_), false) | (None, true) => {}
        (Some(own), true) => drop(waiting.remove(own)),
        (None, false) => waiting.push(animation),
    }
    let list = List::default().extend(mem, waiting);
    mem.edit(frames).finishing = list;
    if is_at_once {
        finishes(interpreter, mem, animation);
    } else if is_empty {
        let machine = web(interpreter.store).finish_all;
        let (jobs, job) = interpreter.microtask(mem, machine);
        Row::push(mem, jobs, job);
    }
}

/// Has a frame come when the next thing of an animation is told.
pub(super) fn plan(interpreter: &mut Interpreter<'_>, mem: &mut Mem, animation: Value) {
    if timeline::is_on_one(mem, animation) {
        return;
    }
    let effect = cell(mem, animation, of::EFFECT);
    let is_running = state(interpreter, mem, animation) == State::Running
        && cell(mem, animation, of::PENDING) == NOTHING;
    let now = timeline_time(interpreter, mem, animation);
    let Some((time, now)) = time(interpreter, mem, animation).zip(now) else {
        return;
    };
    let rate = rate(mem, animation);
    if !is_running || rate == 0.0 || effect == Value::NULL {
        return;
    }
    let timing = timing(interpreter.store, mem, effect);
    let next = match rate > 0.0 {
        true => timing.next(time, css::hears_iterations(interpreter, mem, animation)),
        false => {
            let active = timing.delay + timing.active();
            let ends = [timing.end(), active, timing.delay, 0.0];
            ends.into_iter().find(|at| *at < time && at.is_finite())
        }
    };
    if let Some(next) = next {
        let timeline = cell(mem, animation, of::TIMELINE);
        let origin = number(mem, timeline, 0).unwrap_or_default();
        pace::ask_at(interpreter, mem, now + (next - time) / rate + origin);
    }
}

/// The animations that wait to begin or to rest do so at the end of a frame: they are ready.
pub fn all_ready(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let document = window::document(interpreter, mem);
    for animation in all_of(interpreter.store, mem, document) {
        if timeline::is_on_one(mem, animation) {
            continue;
        }
        let Some(now) = timeline_time(interpreter, mem, animation) else {
            continue;
        };
        match cell(mem, animation, of::PENDING) {
            NOTHING => continue,
            PLAYS => begin(mem, animation, now),
            _ => {
                let time = unheld_time(interpreter, mem, animation);
                if number(mem, animation, of::HOLD).is_none() {
                    set(mem, animation, of::HOLD, resolved(time));
                }
                apply_rate(mem, animation);
                set(mem, animation, of::START, Value::NULL);
            }
        }
        set(mem, animation, of::PENDING, NOTHING);
        resolve(interpreter, mem, animation, of::READY);
        update(interpreter, mem, animation, false, false);
    }
}

/// What the "pending play task" does.
fn begin(mem: &mut Mem, animation: Value, now: f64) {
    let from = |time: f64, rate: f64| if rate == 0.0 { now } else { now - time / rate };
    if let Some(hold) = number(mem, animation, of::HOLD) {
        apply_rate(mem, animation);
        let rate = rate(mem, animation);
        let start = Value::number(from(hold, rate));
        set(mem, animation, of::START, start);
        if rate != 0.0 {
            set(mem, animation, of::HOLD, Value::NULL);
        }
    } else if let Some(start) = number(mem, animation, of::START)
        && cell(mem, animation, of::PENDING_RATE) != Value::NULL
    {
        let time = (now - start) * rate(mem, animation);
        apply_rate(mem, animation);
        let rate = rate(mem, animation);
        if rate == 0.0 {
            set(mem, animation, of::HOLD, Value::number(time));
        }
        set(mem, animation, of::START, Value::number(from(time, rate)));
    }
}

/// Why an animation cannot do what it is asked: an InvalidStateError.
pub(super) type Refused = &'static str;

const ENDLESS: Refused = "Cannot play reversed Animation with infinite target effect end.";

/// §4.5.8 Playing an animation.
pub(super) fn play(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    animation: Value,
    rewinds: bool,
) -> Result<(), Refused> {
    let pending = cell(mem, animation, of::PENDING);
    let (now, rate) = (
        time(interpreter, mem, animation),
        effective_rate(mem, animation),
    );
    let mut seek = None;
    if rewinds {
        let end = end(interpreter.store, mem, animation);
        if rate >= 0.0 && now.is_none_or(|now| now < 0.0 || now >= end) {
            seek = Some(0.0);
        } else if rate < 0.0 && now.is_none_or(|now| now <= 0.0 || now > end) {
            if end == f64::INFINITY {
                return Err(ENDLESS);
            }
            seek = Some(end);
        }
    }
    if seek.is_none() && now.is_none() && number(mem, animation, of::START).is_none() {
        seek = Some(0.0);
    }
    if let Some(seek) = seek {
        set(mem, animation, of::HOLD, Value::number(seek));
    }
    let hold = number(mem, animation, of::HOLD);
    if hold.is_some() {
        set(mem, animation, of::START, Value::NULL);
    }
    let has_rate = cell(mem, animation, of::PENDING_RATE) != Value::NULL;
    if hold.is_none() && seek.is_none() && pending != PAUSES && !has_rate {
        set(mem, animation, of::PENDING, NOTHING);
        return Ok(());
    }
    if pending == NOTHING {
        renew(interpreter, mem, animation, of::READY);
    }
    set(mem, animation, of::PENDING, PLAYS);
    rendering::ask(interpreter, mem);
    update(interpreter, mem, animation, false, false);
    Ok(())
}

/// §4.5.9 Pausing an animation.
pub(super) fn pause(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    animation: Value,
) -> Result<(), Refused> {
    let pending = cell(mem, animation, of::PENDING);
    if pending == PAUSES || state(interpreter, mem, animation) == State::Paused {
        return Ok(());
    }
    if time(interpreter, mem, animation).is_none() {
        let seek = match rate(mem, animation) >= 0.0 {
            true => 0.0,
            false => end(interpreter.store, mem, animation),
        };
        if seek == f64::INFINITY {
            return Err(ENDLESS);
        }
        set(mem, animation, of::HOLD, Value::number(seek));
    }
    if pending == NOTHING {
        renew(interpreter, mem, animation, of::READY);
    }
    set(mem, animation, of::PENDING, PAUSES);
    rendering::ask(interpreter, mem);
    update(interpreter, mem, animation, false, false);
    Ok(())
}

/// The task that waits is not needed any more, and the promise is kept.
pub(super) fn is_ready_now(interpreter: &Interpreter<'_>, mem: &mut Mem, animation: Value) {
    if cell(mem, animation, of::PENDING) != NOTHING {
        set(mem, animation, of::PENDING, NOTHING);
        resolve(interpreter, mem, animation, of::READY);
    }
}

/// §4.5.4, "silently set the current time".
fn seek_silently(interpreter: &Interpreter<'_>, mem: &mut Mem, animation: Value, to: f64) {
    let now = timeline_time(interpreter, mem, animation);
    let rate = rate(mem, animation);
    let holds = number(mem, animation, of::HOLD).is_some()
        || number(mem, animation, of::START).is_none()
        || rate == 0.0;
    match now.filter(|_| !holds) {
        Some(now) => set(mem, animation, of::START, Value::number(now - to / rate)),
        None => set(mem, animation, of::HOLD, Value::number(to)),
    }
    if now.is_none() {
        set(mem, animation, of::START, Value::NULL);
    }
    set(mem, animation, of::PREVIOUS, Value::NULL);
}

/// §4.5.4 Setting the current time of an animation.
pub(super) fn seek(interpreter: &mut Interpreter<'_>, mem: &mut Mem, animation: Value, to: f64) {
    seek_silently(interpreter, mem, animation, to);
    if cell(mem, animation, of::PENDING) == PAUSES {
        set(mem, animation, of::HOLD, Value::number(to));
        apply_rate(mem, animation);
        set(mem, animation, of::START, Value::NULL);
        is_ready_now(interpreter, mem, animation);
    }
    update(interpreter, mem, animation, true, false);
}

/// §4.5.13 Finishing an animation.
pub(super) fn finish(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    animation: Value,
) -> Result<(), Refused> {
    let (own, end) = (
        effective_rate(mem, animation),
        end(interpreter.store, mem, animation),
    );
    if own == 0.0 {
        return Err("Cannot finish Animation with a playbackRate of 0.");
    }
    if own > 0.0 && end == f64::INFINITY {
        return Err("Cannot finish Animation with an infinite target effect end.");
    }
    apply_rate(mem, animation);
    let limit = if own > 0.0 { end } else { 0.0 };
    seek_silently(interpreter, mem, animation, limit);
    let now = timeline_time(interpreter, mem, animation);
    if number(mem, animation, of::START).is_none()
        && let Some(now) = now
    {
        set(mem, animation, of::START, Value::number(now - limit / own));
    }
    if number(mem, animation, of::START).is_some() {
        if cell(mem, animation, of::PENDING) == PAUSES {
            set(mem, animation, of::HOLD, Value::NULL);
        }
        is_ready_now(interpreter, mem, animation);
    }
    update(interpreter, mem, animation, true, true);
    Ok(())
}

/// §4.5.14 Canceling an animation.
pub(super) fn cancel(interpreter: &mut Interpreter<'_>, mem: &mut Mem, animation: Value) {
    if state(interpreter, mem, animation) != State::Idle {
        if cell(mem, animation, of::PENDING) != NOTHING {
            set(mem, animation, of::PENDING, NOTHING);
            apply_rate(mem, animation);
            abort(interpreter, mem, animation, of::READY);
            let ready = new_promise(interpreter, mem, animation, true);
            set(mem, animation, of::READY, ready);
        }
        abort(interpreter, mem, animation, of::FINISHED);
        renew(interpreter, mem, animation, of::FINISHED);
        let now = timeline_time(interpreter, mem, animation);
        tell_playback(interpreter, mem, animation, "cancel", (None, now));
    }
    css::canceled(interpreter, mem, animation);
    set(mem, animation, of::LINKED, Value::FALSE);
    set(mem, animation, of::HOLD, Value::NULL);
    set(mem, animation, of::START, Value::NULL);
    relist(interpreter, mem, animation, false);
}

/// A new animation of an effect, or none, on a timeline.
pub(super) fn make(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    home: Home,
    (effect, timeline): (Value, Value),
    with: &[(u32, Value)],
) -> Value {
    let frames = rendering::of(interpreter, mem);
    let order = mem.get(frames).begun + 1.0;
    mem.edit(frames).begun = order;
    let mut cells = [Value::NULL; of::COUNT];
    let given = [
        (of::EFFECT, effect),
        (of::TIMELINE, timeline),
        (of::RATE, Value::int(1)),
        (of::PENDING, NOTHING),
        (of::ID, Value::name(Name::EMPTY.0)),
        (of::REPLACE, Value::name(interpreter.store.name("active").0)),
        (of::ORDER, Value::number(order)),
        (of::PHASE, Value::int(Phase::Idle as i32)),
        (of::ITERATION, Value::int(0)),
        (of::IS_TRANSITION, Value::FALSE),
        (of::IS_PLAYED, Value::FALSE),
        (of::LINKED, Value::FALSE),
        (of::FROM, Value::int(0)),
        (of::TO, Value::number(timeline::SPAN)),
        (of::AT_LIMIT, Value::FALSE),
    ];
    for (at, v) in given.iter().chain(with) {
        cells[*at as usize] = *v;
    }
    let state = row(mem, cells);
    let r = platform::make(interpreter, mem, home, state);
    let animation = Value::object(r);
    let ready = new_promise(interpreter, mem, animation, true);
    set(mem, animation, of::READY, ready);
    renew(interpreter, mem, animation, of::FINISHED);
    if effect != Value::NULL {
        associate(interpreter, mem, animation, effect);
    }
    animation
}

/// An effect is of one animation alone.
fn associate(interpreter: &mut Interpreter<'_>, mem: &mut Mem, animation: Value, effect: Value) {
    let before = cell(mem, effect, effect::ANIMATION);
    if before != Value::NULL && before != animation {
        set_effect(interpreter, mem, before, Value::NULL);
    }
    set(mem, effect, effect::ANIMATION, animation);
}

/// An element whose animation goes to another one, or loses its effect.
fn leave(interpreter: &mut Interpreter<'_>, mem: &mut Mem, animation: Value) {
    if let Some(r) = target(mem, animation) {
        let mut list = all_of(interpreter.store, mem, r);
        list.retain(|of| *of != animation);
        let list = List::default().extend(mem, list);
        keep(interpreter, mem, r, KEPT, list);
        super::moves(mem, r);
    }
}

/// §4.5.3 Setting the associated effect of an animation.
pub(super) fn set_effect(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    animation: Value,
    to: Value,
) {
    let old = cell(mem, animation, of::EFFECT);
    if old == to {
        return;
    }
    if old != Value::NULL {
        leave(interpreter, mem, animation);
        set(mem, old, effect::ANIMATION, Value::NULL);
        set(mem, old, effect::RULED, Value::NULL);
    }
    set(mem, animation, of::EFFECT, to);
    if to != Value::NULL {
        associate(interpreter, mem, animation, to);
    }
    changed(interpreter, mem, animation, false);
}

/// The effect, its timing or its keyframes are others.
fn changed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, animation: Value, did_seek: bool) {
    if let Some(r) = target(mem, animation) {
        super::moves(mem, r);
    }
    update(interpreter, mem, animation, did_seek, false);
}

pub(super) fn effect_changed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, effect: Value) {
    let animation = cell(mem, effect, effect::ANIMATION);
    if animation != Value::NULL {
        changed(interpreter, mem, animation, true);
    }
}

/// Gives an effect another element.
pub(super) fn set_target(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    effect: Value,
    to: Value,
) {
    let animation = cell(mem, effect, effect::ANIMATION);
    if animation != Value::NULL {
        leave(interpreter, mem, animation);
    }
    set(mem, effect, effect::TARGET, to);
    effect_changed(interpreter, mem, effect);
}
