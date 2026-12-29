//! When the next frame comes: HTML §8.1.7.3 "update the rendering" leaves that to the browser. It comes with the beat of a screen, and on the
//! person's visit, whose clock is theirs, by the rules of Chrome 159.0.8154.112 (main_thread_scheduler_impl.cc):
//! - what a person does goes before all other tasks, as the input queue has the highest priority;
//! - the first frame that begins behind a press, a release or a key (`IsWebInteractionEvent`) is its answer, whatever it changes, and goes before
//!   all but an input that was there first: `kWaitingForInputResponse`, which that frame ends;
//! - a frame that comes to no turn for `STARVED` goes before all but inputs.
//!
//! One rule is our own: behind a frame the other tasks have as long as it took before the next one. Chrome leaves them the rest of a beat, which
//! is most of the time where a frame takes a few milliseconds and next to none where it takes a hundred.
//!
//! Residual. Not covered: `kDeferRendererTasksAfterInput`, by which other tasks wait from an input on until its frame. The next diff builds: the
//! priorities of task queues. Absence shows as: a timer between a press and the frame that shows it.

use crate::member::{thread, web};
use crate::own_page;
use crate::rendering;
use crate::tasks::{self, FRAME};
use crate::worker;
use renderer_heap::{Mem, Ref, Value, record};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::Machine;

record! {
    /// The next frame of a window and the last one, in milliseconds of the window's time.
    pub struct Pace = 173 {
        /// Whether the person pressed something since the last one, and whether the next one is ahead of all other tasks.
        is_awaited: u16,
        is_ahead: u32,
        /// The task of the next one, when it is due, and when it may come at the soonest, by the beat of the screen.
        waits: Value,
        due: f64,
        pub from: f64,
        /// When the last one began, and when it was over.
        began: f64,
        ended: f64,
    }
}

fn of(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Pace> {
    mem.get(rendering::of(interpreter, mem)).pace
}

pub fn is_framed(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    mem.get(rendering::of(interpreter, mem)).is_framed != 0
}

/// The first beat behind a time.
fn beat(now: f64) -> f64 {
    // What is at its time is at a whole number of beats but for what the numbers lose.
    ((now / FRAME + 0.01).floor() + 1.0) * FRAME
}

/// After so many milliseconds without a frame it goes before the other tasks: `kDefaultRenderingStarvationThreshold` of Chrome 159's
/// main_thread_scheduler_impl.h.
const STARVED: f64 = 100.0;

/// Until when the other tasks go before the next frame: they have as long as the last one took, but no longer than Chrome has them, so that a
/// page whose frames are slow comes to its own work. A person who waits for a frame has it at the next beat.
fn paced(of: &Pace) -> f64 {
    match of.is_awaited {
        0 => of.ended + (of.ended - of.began).min(STARVED),
        _ => 0.0,
    }
}

/// The beat of the first frame that is no sooner than a time of the page, unless one that is no later is to come.
fn beat_for(interpreter: &Interpreter<'_>, mem: &Mem, time: f64) -> Option<f64> {
    let now = tasks::now(interpreter, mem);
    let last = mem.get(of(interpreter, mem));
    // Who fills a page of the browser's own waits for its picture, and fills it once in each: that frame waits for no beat.
    let is_filled = last.is_awaited != 0 && own_page::is_one(interpreter, mem);
    let from = match is_filled {
        true => now.max(time) + FRAME * 0.01,
        false => beat(now).max((time / FRAME - 0.01).ceil() * FRAME),
    };
    let has_one = is_framed(interpreter, mem) && last.from <= from;
    (!has_one).then_some(from)
}

/// Whether a frame is to come that is no later than one which is asked for now.
pub fn has_next(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    beat_for(interpreter, mem, 0.0).is_none()
}

/// Has the first frame come that is no sooner than a time of the page.
pub fn ask_at(interpreter: &Interpreter<'_>, mem: &mut Mem, time: f64) {
    if let Some(from) = beat_for(interpreter, mem, time) {
        let due = from.max(paced(mem.get(of(interpreter, mem))));
        comes_at(interpreter, mem, from, due);
    }
}

/// Has the task of the next frame wait until then, in place of the one that waits.
fn comes_at(interpreter: &Interpreter<'_>, mem: &mut Mem, from: f64, due: f64) {
    let r = of(interpreter, mem);
    let now = tasks::now(interpreter, mem);
    if is_framed(interpreter, mem) {
        let waits = mem.get(r).waits;
        tasks::cancel(mem, waits, 0);
    }
    let delay = due - now;
    debug_assert!(
        delay > FRAME * 0.005,
        "a frame comes behind what asks for it"
    );
    let machine = machine(interpreter, mem);
    let waits = tasks::queue_later(interpreter, mem, machine, [], delay);
    let of = mem.edit(r);
    (of.waits, of.is_ahead) = (waits, 0);
    (of.from, of.due) = (from, due);
    let frames = rendering::of(interpreter, mem);
    mem.edit(frames).is_framed = 1;
}

/// A worker draws nothing of its own.
fn machine(interpreter: &Interpreter<'_>, mem: &Mem) -> Machine {
    match worker::of_realm(mem, interpreter.realm) {
        Some(_) => web(interpreter.store).callbacks,
        None => web(interpreter.store).frame,
    }
}

/// The person did something that the next frame is to show.
pub fn is_awaited(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let r = of(interpreter, mem);
    mem.edit(r).is_awaited = 1;
}

/// Whether one is to come that shows what the person did.
pub fn is_to_come(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    is_framed(interpreter, mem) && mem.get(of(interpreter, mem)).is_awaited != 0
}

/// Before a task is chosen on the person's visit, whose clock goes on by itself: whether the next frame has another place among them. One that
/// is awaited, or that was due and has starved, goes before all, and where nothing else is due (`is_idle`) nobody waits for more than the beat.
pub fn has_turn(interpreter: &Interpreter<'_>, mem: &mut Mem, is_idle: bool) -> bool {
    let r = of(interpreter, mem);
    let of = mem.get(r);
    if !is_framed(interpreter, mem) || of.is_ahead != 0 {
        return false;
    }
    let now = tasks::now(interpreter, mem);
    let is_starved = now >= of.due && now - of.ended >= STARVED;
    if now >= of.from && (of.is_awaited != 0 || is_starved || is_idle) {
        let waits = of.waits;
        tasks::cancel(mem, waits, 0);
        let machine = machine(interpreter, mem);
        let waits = tasks::queue_of_person(interpreter, mem, machine, []);
        let of = mem.edit(r);
        (of.waits, of.is_ahead) = (waits, 1);
        return true;
    }
    if is_idle && of.from < of.due {
        let from = of.from;
        comes_at(interpreter, mem, from, from);
        return true;
    }
    false
}

/// The next frame begins.
pub fn begins(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let now = tasks::now(interpreter, mem);
    let r = of(interpreter, mem);
    let of = mem.edit(r);
    (of.began, of.is_awaited) = (now, 0);
}

/// What the page does in it is over, and its picture is made next.
pub fn ends(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    thread(interpreter).has_frame = true;
    is_over(interpreter, mem);
}

/// It is over, or its picture is, which belongs to it. The next one, which something in it may have asked for, is one behind that.
pub fn is_over(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    tasks::catches_up(interpreter, mem);
    let now = tasks::now(interpreter, mem);
    let r = of(interpreter, mem);
    mem.edit(r).ended = now;
    if is_framed(interpreter, mem) {
        let last = mem.get(r);
        let from = last.from.max(beat(now));
        let due = from.max(paced(last));
        comes_at(interpreter, mem, from, due);
    }
}
