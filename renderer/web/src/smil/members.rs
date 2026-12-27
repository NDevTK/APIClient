//! SVG 2 §19.3 The SVGAnimationElement interface, and what an SVGSVGElement does with its clock.

use super::time::Time;
use super::timing::Origin;
use super::{Page, clock, clock_of, elapsed, is_stale, item, of, of_time, on, set_item, time_of};
use crate::exception;
use crate::given::Given;
use crate::member::{Built, does};
use renderer_dom::node::{self, Node};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::object::ObjectValue;

/// Gives an animation element a time, as seconds from now.
pub(super) fn give(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    is_begin: bool,
    offset: f64,
    origin: Origin,
) {
    let mut page = Page::load(interpreter, mem);
    if let Some(at) = page.place(mem, Value::object(r)) {
        let element = &page.timeline.elements[at];
        // One that is not active has no end that a script says.
        let is_heard =
            is_begin || element.state != super::State::Inactive || origin != Origin::Script;
        if is_heard {
            let now = page.elapsed(mem, element.of);
            let time = now.plus(Time::seconds(offset));
            page.timeline.give(at, is_begin, time, origin);
        }
    }
    page.store(interpreter, mem);
    is_stale(interpreter, mem);
}

fn gives(call: &mut Call<'_, '_>, is_begin: bool) -> Result<Value, Stop> {
    let offset = call.given(0).as_number().unwrap_or(0.0);
    let r = call.this_node();
    give(
        call.interpreter,
        call.mem,
        r,
        is_begin,
        offset,
        Origin::Script,
    );
    Ok(Value::UNDEFINED)
}

fn single(time: Time) -> Value {
    Value::number(f64::from(time.as_seconds() as f32))
}

pub const ANIMATION: &[Built] = &[
    does("targetElement", |call| {
        Page::load(call.interpreter, call.mem).store(call.interpreter, call.mem);
        let own = super::kept(
            call.interpreter.store,
            call.mem,
            call.this_node(),
            super::TIMED,
        );
        let own = own.filter(|own| *own != Value::NULL);
        Ok(own.map_or(Value::NULL, |own| item(call.mem, own, of::TARGET)))
    }),
    does("getStartTime", |call| {
        let mut page = Page::load(call.interpreter, call.mem);
        page.store(call.interpreter, call.mem);
        let begin = page.place(call.mem, call.this).map(|at| {
            let element = &page.timeline.elements[at];
            let now = page.elapsed(call.mem, element.of);
            element.interval_at(now).begin
        });
        match begin.filter(|begin| begin.is_finite()) {
            Some(begin) => Ok(single(begin)),
            None => Err(exception::throw(
                call,
                "InvalidStateError",
                "No current interval.",
            )),
        }
    }),
    does("getCurrentTime", |call| {
        let mut page = Page::load(call.interpreter, call.mem);
        page.store(call.interpreter, call.mem);
        let at = page.place(call.mem, call.this);
        let time = at.map(|at| page.elapsed(call.mem, page.timeline.elements[at].of));
        Ok(single(time.unwrap_or(Time::ZERO)))
    }),
    does("getSimpleDuration", |call| {
        let said = super::said(call.interpreter.store, call.mem, call.this_node());
        match said.duration.is_finite() {
            true => Ok(single(said.duration)),
            false => Err(exception::throw(
                call,
                "NotSupportedError",
                "No simple duration defined.",
            )),
        }
    }),
    does("beginElement", |call| gives(call, true)),
    does("beginElementAt", |call| gives(call, true)),
    does("endElement", |call| gives(call, false)),
    does("endElementAt", |call| gives(call, false)),
];

/// The clock of the `svg` that a member is of, and the page's time.
fn own_clock(call: &mut Call<'_, '_>) -> (Value, f64) {
    let own = clock_of(call.interpreter, call.mem, call.this_node());
    (own, clock(call.interpreter, call.mem))
}

/// Whether an `svg` that no animation is in has its clock run: SVGSVGElement::InsertedInto.
fn starts(call: &mut Call<'_, '_>, own: Value, now: f64) {
    let is_loaded = crate::tasks::is_loaded(call.interpreter, call.mem);
    let is_there = node::is_connected(call.mem, call.this_node());
    if is_loaded && is_there && item(call.mem, own, on::SINCE) == Value::NULL {
        set_item(call.mem, own, on::SINCE, Value::number(now));
    }
}

/// Has the clock go on from a time, or stand still at it.
fn goes_on(call: &mut Call<'_, '_>, own: Value, from: Time, is_paused: bool) {
    let now = clock(call.interpreter, call.mem);
    set_item(call.mem, own, on::FROM, of_time(from));
    set_item(call.mem, own, on::IS_PAUSED, Value::boolean(is_paused));
    if item(call.mem, own, on::SINCE) != Value::NULL {
        set_item(call.mem, own, on::SINCE, Value::number(now));
    }
    is_stale(call.interpreter, call.mem);
}

/// SMILTimeContainer::Pause and Unpause.
fn pauses(call: &mut Call<'_, '_>, is_paused: bool) -> Result<Value, Stop> {
    let (own, now) = own_clock(call);
    if (item(call.mem, own, on::IS_PAUSED) == Value::TRUE) != is_paused {
        let is_started = item(call.mem, own, on::SINCE) != Value::NULL;
        let at = match is_started {
            true => elapsed(call.mem, own, now),
            false => time_of(item(call.mem, own, on::FROM)),
        };
        goes_on(call, own, at, is_paused);
    }
    Ok(Value::UNDEFINED)
}

pub const ROOT: &[Built] = &[
    does("pauseAnimations", |call| pauses(call, true)),
    does("unpauseAnimations", |call| pauses(call, false)),
    does("animationsPaused", |call| {
        let (own, _) = own_clock(call);
        Ok(item(call.mem, own, on::IS_PAUSED))
    }),
    does("getCurrentTime", |call| {
        let (own, now) = own_clock(call);
        starts(call, own, now);
        Ok(single(elapsed(call.mem, own, now)))
    }),
    does("setCurrentTime", |call| {
        let seconds = call.given(0).as_number().unwrap_or(0.0).max(0.0);
        let to = Time::seconds(seconds);
        let (own, _) = own_clock(call);
        let is_paused = item(call.mem, own, on::IS_PAUSED) == Value::TRUE;
        let mut page = Page::load(call.interpreter, call.mem);
        goes_on(call, own, to, is_paused);
        if let Some(at) = page.clocks.iter().position(|of| *of == own)
            && page.timeline.clocks[at].is_started
        {
            page.timeline.seek(at, to);
        }
        page.finish(call.interpreter, call.mem);
        Ok(Value::UNDEFINED)
    }),
];
