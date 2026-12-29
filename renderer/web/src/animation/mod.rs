//! Web Animations §4 Timing model and §6 Programming interface: the animations of a document, on the clock of its page.
//!
//! What an animation makes of a style is asked at the time of a frame, and a frame comes for what is told: a delay or an animation that
//! ends, and an iteration where somebody hears of it. Between those the style at a time is found when it is asked, so an endless
//! animation costs nothing while nobody looks.
//!
//! Residual. Not covered: animations of pseudo-elements; and observers of a box that an animation moves, which look where one begins or
//! ends. The next diffs build: the style of a pseudo-element with its effects; and frames while an observer watches what moves. Absence
//! shows as: `::before` that stands still.

pub mod argument;
pub mod css;
pub mod effects;
pub mod keyframes;
pub mod members;
pub mod moving;
pub mod playback;
pub mod timeline;
pub mod timing;

use crate::member::thread;
use crate::performance;
use crate::tasks::{self, FRAME};
use crate::tree::is_connected;
use crate::{platform, rendering, sheets, smil, window};
use members::timeline;
use playback::{bring, plan, tell_playback};
use renderer_base::Work;
use renderer_css::effects::Layer;
use renderer_dom::node::{Changes, Node};
use renderer_dom::{Tree, shadow};
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::store::{Name, Store};
use renderer_js::{property, text};
use std::cmp::Ordering;
use std::collections::HashSet;
use timing::{At, Phase, Timing};

/// The cells of an animation's `Row`. A time is a number, or null where it is unresolved.
pub mod of {
    /// Its effect and its timeline, or null.
    pub const EFFECT: u32 = 0;
    pub const TIMELINE: u32 = 1;
    pub const START: u32 = 2;
    pub const HOLD: u32 = 3;
    /// "Previous current time".
    pub const PREVIOUS: u32 = 4;
    pub const RATE: u32 = 5;
    /// "Pending playback rate", or null.
    pub const PENDING_RATE: u32 = 6;
    /// `NOTHING`, `PLAYS` or `PAUSES`: "pending play task" and "pending pause task".
    pub const PENDING: u32 = 7;
    pub const READY: u32 = 8;
    pub const FINISHED: u32 = 9;
    pub const ID: u32 = 10;
    /// Its "replace state", whose name it is.
    pub const REPLACE: u32 = 11;
    /// The property of a transition or the name of a CSS animation, and the element whose style began it. Null for one of a script.
    pub const NAME: u32 = 12;
    pub const OWNER: u32 = 13;
    /// Its place among all by when they began, that of a CSS animation in `animation-name`, and of a transition its "transition generation".
    pub const ORDER: u32 = 14;
    /// The number of the `Phase` and the iteration that the events of its element told last.
    pub const PHASE: u32 = 15;
    pub const ITERATION: u32 = 16;
    /// The progress that its target's style was asked with last, or null.
    pub const SHOWN: u32 = 17;
    /// It is a transition.
    pub const IS_TRANSITION: u32 = 18;
    /// A script played or paused it, so that `animation-play-state` no longer does.
    pub const IS_PLAYED: u32 = 19;
    /// When its last event was due, or null.
    pub const TOLD: u32 = 20;
    /// Its style names a timeline that is no clock, and from where to where of that it goes: see `timeline`.
    pub const LINKED: u32 = 21;
    pub const FROM: u32 = 22;
    pub const TO: u32 = 23;
    /// It is at an end of that, and what scrolls goes no further.
    pub const AT_LIMIT: u32 = 24;
    pub const COUNT: usize = 25;
}

const NOTHING: Value = Value::int(0);

const PLAYS: Value = Value::int(1);

const PAUSES: Value = Value::int(2);

/// Those of an effect.
pub mod effect {
    pub const TARGET: u32 = 0;
    pub const PSEUDO: u32 = 1;
    pub const COMPOSITE: u32 = 2;
    /// A `Row` of rows: see `keyframes::frame`.
    pub const KEYFRAMES: u32 = 3;
    pub const DELAY: u32 = 4;
    pub const DIRECTION: u32 = 5;
    /// A number, or a text for `auto`.
    pub const DURATION: u32 = 6;
    pub const EASING: u32 = 7;
    pub const END_DELAY: u32 = 8;
    pub const FILL: u32 = 9;
    pub const ITERATION_START: u32 = 10;
    pub const ITERATIONS: u32 = 11;
    /// "Associated animation", or null.
    pub const ANIMATION: u32 = 12;
    /// Of an effect that a style made and still has: what a script gave it, as `keyframes::ruled` says. Null for others.
    pub const RULED: u32 = 13;
    pub const COUNT: usize = 14;
}

pub(crate) fn cell(mem: &Mem, r: Value, i: u32) -> Value {
    let state = platform::state(mem, r.as_object().expect("an object of the web"));
    item(mem, state, i)
}

pub(crate) fn item(mem: &Mem, row: Value, i: u32) -> Value {
    let cells = *mem.get(Row::at(row)).cells;
    cells.get(mem, i).expect("each of its cells")
}

pub(crate) fn set(mem: &mut Mem, r: Value, i: u32, v: Value) {
    let state = platform::state(mem, r.as_object().expect("an object of the web"));
    mem.get(Row::at(state)).cells.set(mem, i, v);
}

pub(crate) fn set_item(mem: &mut Mem, row: Value, i: u32, v: Value) {
    mem.get(Row::at(row)).cells.set(mem, i, v);
}

pub(crate) fn row(mem: &mut Mem, cells: impl IntoIterator<Item = Value>) -> Value {
    let cells: Vec<Value> = cells.into_iter().collect();
    let cells = List::default().extend(mem, cells);
    Row::value(Row::of(mem, cells))
}

pub(crate) fn items(mem: &Mem, row: Value) -> Vec<Value> {
    all(mem, *mem.get(Row::at(row)).cells)
}

fn all(mem: &Mem, list: Cells<Value>) -> Vec<Value> {
    (0..list.len()).filter_map(|i| list.get(mem, i)).collect()
}

fn number(mem: &Mem, r: Value, i: u32) -> Option<f64> {
    cell(mem, r, i).as_number()
}

fn resolved(time: Option<f64>) -> Value {
    time.map_or(Value::NULL, Value::number)
}

pub(crate) fn word(store: &Store, mem: &Mem, v: Value) -> String {
    text::whole(store, mem, v).to_string()
}

/// §4.3.1 Document timelines: milliseconds since the page's time began, at the last frame that there was or would have been when the task began.
pub fn clock(interpreter: &Interpreter<'_>, mem: &Mem) -> f64 {
    mem.get(rendering::of(interpreter, mem)).clock
}

/// The same as a page is told it: of the timeline and as the time of a frame.
pub fn told(interpreter: &Interpreter<'_>, mem: &Mem) -> f64 {
    performance::coarse(interpreter, mem, clock(interpreter, mem))
}

/// Before a task or a script of the parser runs. The time stays the same until it ends.
pub fn begins(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let now = tasks::now(interpreter, mem);
    let now = (now / FRAME + 0.01).floor() * FRAME;
    let frames = rendering::of(interpreter, mem);
    if mem.get(frames).clock != now {
        mem.edit(frames).clock = now;
    }
}

/// The timeline's current time.
fn timeline_time(interpreter: &Interpreter<'_>, mem: &Mem, animation: Value) -> Option<f64> {
    let timeline = cell(mem, animation, of::TIMELINE);
    if let Some(time) = timeline::time_of(mem, timeline) {
        return time;
    }
    (timeline != Value::NULL)
        .then(|| clock(interpreter, mem) - number(mem, timeline, 0).unwrap_or_default())
}

pub(crate) fn timing(store: &Store, mem: &Mem, effect: Value) -> Timing {
    let number = |i: u32| number(mem, effect, i);
    let word = |i: u32| word(store, mem, cell(mem, effect, i));
    let (fill, direction) = (word(effect::FILL), word(effect::DIRECTION));
    let fill = timing::FILLS.iter().find(|of| of.0 == fill);
    let direction = timing::DIRECTIONS.iter().find(|of| of.0 == direction);
    let delays = [effect::DELAY, effect::END_DELAY].map(|i| number(i).unwrap_or_default());
    let (duration, iterations) = (
        number(effect::DURATION),
        number(effect::ITERATIONS).unwrap_or(1.0),
    );
    let animation = cell(mem, effect, effect::ANIMATION);
    let is_on_one = animation != Value::NULL && timeline::is_on_one(mem, animation);
    let [duration, delay, end_delay] = match is_on_one {
        true => timeline::normalized(timeline::span(mem, animation), duration, iterations, delays),
        false => [duration.unwrap_or_default(), delays[0], delays[1]],
    };
    Timing {
        delay,
        end_delay,
        fill: fill.expect("a word of its type").1,
        iteration_start: number(effect::ITERATION_START).unwrap_or_default(),
        iterations,
        duration,
        direction: direction.expect("a word of its type").1,
        is_at_limit: is_on_one && cell(mem, animation, of::AT_LIMIT) == Value::TRUE,
    }
}

/// The progress of an effect that is so far, by its easing function, whose text is read once.
fn progress(interpreter: &mut Interpreter<'_>, mem: &Mem, effect: Value, at: &At) -> Option<f64> {
    let (store, easing) = (interpreter.store, cell(mem, effect, effect::EASING));
    at.progress(|| {
        let curves = &mut thread(interpreter).curves;
        let text = text::whole(store, mem, easing);
        let curve = curves.entry(text);
        curve
            .or_insert_with(|| keyframes::curve(store, mem, easing))
            .clone()
    })
}

/// "Associated effect end".
fn end(store: &Store, mem: &Mem, animation: Value) -> f64 {
    let effect = cell(mem, animation, of::EFFECT);
    if effect == Value::NULL {
        return 0.0;
    }
    timing(store, mem, effect).end()
}

fn rate(mem: &Mem, animation: Value) -> f64 {
    number(mem, animation, of::RATE).expect("a number")
}

/// "Effective playback rate".
fn effective_rate(mem: &Mem, animation: Value) -> f64 {
    number(mem, animation, of::PENDING_RATE).unwrap_or_else(|| rate(mem, animation))
}

fn apply_rate(mem: &mut Mem, animation: Value) {
    if let Some(rate) = number(mem, animation, of::PENDING_RATE) {
        set(mem, animation, of::RATE, Value::number(rate));
        set(mem, animation, of::PENDING_RATE, Value::NULL);
    }
}

/// §4.5.1, without the hold time.
fn unheld_time(interpreter: &Interpreter<'_>, mem: &Mem, animation: Value) -> Option<f64> {
    let now = timeline_time(interpreter, mem, animation)?;
    let start = number(mem, animation, of::START)?;
    Some((now - start) * rate(mem, animation))
}

/// §4.5.1 Calculating the current time of an animation.
pub fn time(interpreter: &Interpreter<'_>, mem: &Mem, animation: Value) -> Option<f64> {
    let time =
        number(mem, animation, of::HOLD).or_else(|| unheld_time(interpreter, mem, animation));
    // Nothing is said to be less than nothing.
    time.map(|time| time + 0.0)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Idle,
    Running,
    Paused,
    Finished,
}

/// §4.5.17 Play states.
pub fn state(interpreter: &Interpreter<'_>, mem: &Mem, animation: Value) -> State {
    let (time, pending) = (
        time(interpreter, mem, animation),
        cell(mem, animation, of::PENDING),
    );
    let has_start = number(mem, animation, of::START).is_some();
    if time.is_none() && !has_start && pending == NOTHING {
        return State::Idle;
    }
    if pending == PAUSES || !has_start && pending != PLAYS {
        return State::Paused;
    }
    let rate = effective_rate(mem, animation);
    let is_over = time.is_some_and(|time| {
        rate > 0.0 && time >= end(interpreter.store, mem, animation) || rate < 0.0 && time <= 0.0
    });
    if is_over {
        State::Finished
    } else {
        State::Running
    }
}

/// How far the effect of an animation is now.
pub(crate) fn at(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    animation: Value,
    timing: &Timing,
) -> At {
    let is_backwards = effective_rate(mem, animation) < 0.0;
    timing.at(time(interpreter, mem, animation), is_backwards)
}

/// The element that an effect is of.
pub(crate) fn target(mem: &Mem, animation: Value) -> Option<Ref<Node>> {
    let effect = cell(mem, animation, of::EFFECT);
    let target = (effect != Value::NULL).then(|| cell(mem, effect, effect::TARGET))?;
    target.as_object()
}

/// §4.6.7 Relevant animations: "current" or "in effect".
fn is_relevant(interpreter: &Interpreter<'_>, mem: &Mem, animation: Value) -> bool {
    let effect = cell(mem, animation, of::EFFECT);
    // What scrolls may bring it back.
    if effect != Value::NULL && timeline::is_linked(mem, animation) {
        return true;
    }
    if effect == Value::NULL || state(interpreter, mem, animation) == State::Idle {
        return false;
    }
    let timing = timing(interpreter.store, mem, effect);
    let at = at(interpreter, mem, animation, &timing);
    let rate = effective_rate(mem, animation);
    at.directed.is_some()
        || match at.phase {
            Phase::Active => true,
            Phase::Before => rate > 0.0,
            Phase::After => rate < 0.0,
            Phase::Idle => false,
        }
}

/// The own name under which an element has a `Row` with the relevant animations of it, and a document with all of its own.
const KEPT: Name = Name::ANIMATIONS;

pub(crate) fn kept(store: &Store, mem: &Mem, r: Ref<Node>, key: Name) -> Option<Value> {
    property::kept(store, mem, r, key)
}

/// Has a node keep a `Row` with these under an own name.
fn keep(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    key: Name,
    list: List<Value>,
) {
    match kept(interpreter.store, mem, r, key) {
        Some(row) => mem.edit(Row::at(row)).cells = list,
        None => {
            let row = Row::value(Row::of(mem, list));
            platform::keep(interpreter, mem, r, key, row);
        }
    }
}

/// Those of an element or of the document that are relevant, in their "composite order".
pub(crate) fn all_of(store: &Store, mem: &Mem, r: Ref<Node>) -> Vec<Value> {
    kept(store, mem, r, KEPT).map_or(Vec::new(), |row| items(mem, row))
}

/// §5.4.1 "animation class": transitions, CSS animations, and those of a script.
fn class(mem: &Mem, animation: Value) -> u8 {
    match cell(mem, animation, of::OWNER) == Value::NULL {
        true => 2,
        false if cell(mem, animation, of::IS_TRANSITION) == Value::TRUE => 0,
        false => 1,
    }
}

/// §5.4.2 The effect stack, which css-transitions-2 §4.1 and css-animations-2 §2.2 have the order of: transitions, then CSS animations, each
/// by their elements and by what began them, then the others by when they did.
fn compare(store: &Store, mem: &Mem, a: Value, b: Value) -> Ordering {
    let owner = |of: Value| cell(mem, of, of::OWNER).as_object();
    // An element that was taken out has no place among the others, so its own are behind theirs.
    let is_out = |of: Value| owner(of).is_some_and(|owner| !is_connected(mem, owner));
    let group = |of: Value| (class(mem, of), is_out(of));
    let by_group = group(a).cmp(&group(b));
    if by_group.is_ne() {
        return by_group;
    }
    if let (Some(first), Some(second)) = (owner(a), owner(b))
        && first != second
        && !is_out(a)
    {
        let precedes = shadow::precedes(mem, first, second);
        debug_assert_ne!(
            precedes,
            shadow::precedes(mem, second, first),
            "the elements that one list has animations of are in one document"
        );
        return match precedes {
            true => Ordering::Less,
            false => Ordering::Greater,
        };
    }
    let order = |of: Value| number(mem, of, of::ORDER).expect("a number");
    let name = |of: Value| match class(mem, of) {
        0 => word(store, mem, cell(mem, of, of::NAME)),
        _ => String::new(),
    };
    let by_order = order(a).total_cmp(&order(b));
    by_order.then_with(|| name(a).cmp(&name(b)))
}

/// Has the lists of its element and of the document hold it as long as it is relevant, and the element's style be made again. `is_there`: it
/// is known to be in the document's.
fn relist(interpreter: &mut Interpreter<'_>, mem: &mut Mem, animation: Value, is_there: bool) {
    let is_kept = !is_removed(interpreter.store, mem, animation);
    let is_relevant = is_kept && is_relevant(interpreter, mem, animation);
    // One that nothing is seen of any longer ends all the same.
    let waits = cell(mem, animation, of::PENDING) != NOTHING
        || state(interpreter, mem, animation) == State::Running
        || css::is_untold(mem, animation);
    let document = window::document(interpreter, mem);
    let own = target(mem, animation).map(|r| (r, is_relevant));
    let of_document = (document, is_relevant || waits);
    for (r, belongs) in own.into_iter().chain([of_document]) {
        if r == document && belongs && is_there {
            continue;
        }
        let mut list = all_of(interpreter.store, mem, r);
        let has = list.iter().position(|of| *of == animation);
        match (has, belongs) {
            (None, true) => list.push(animation),
            (Some(at), false) => drop(list.remove(at)),
            _ => continue,
        }
        if r != document {
            moves(mem, r);
        }
        list.sort_by(|a, b| compare(interpreter.store, mem, *a, *b));
        let list = List::default().extend(mem, list);
        keep(interpreter, mem, r, KEPT, list);
    }
    note(interpreter, mem, animation);
}

fn is_removed(store: &Store, mem: &Mem, animation: Value) -> bool {
    text::whole(store, mem, cell(mem, animation, of::REPLACE)).is("removed")
}

/// §5.5.2 Removing replaced animations: those that are over and are seen of nothing any longer, since others lie over them.
fn remove_replaced(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let document = window::document(interpreter, mem);
    let store = interpreter.store;
    let mut covered: HashSet<(usize, String)> = HashSet::new();
    let mut elements: Vec<Ref<Node>> = Vec::new();
    let mut removed = Vec::new();
    for animation in all_of(store, mem, document).into_iter().rev() {
        let effect = cell(mem, animation, of::EFFECT);
        let target = target(mem, animation);
        let Some(target) = target.filter(|_| cell(mem, animation, of::OWNER) == Value::NULL) else {
            continue;
        };
        if state(interpreter, mem, animation) != State::Finished
            || !is_relevant(interpreter, mem, animation)
        {
            continue;
        }
        let place = elements.iter().position(|r| *r == target);
        let place = place.unwrap_or_else(|| {
            elements.push(target);
            elements.len() - 1
        });
        let names = keyframes::names(store, mem, effect);
        let mut keys = names.into_iter().map(|name| (place, name));
        let is_active = text::whole(store, mem, cell(mem, animation, of::REPLACE)).is("active");
        if is_active && keys.clone().all(|key| covered.contains(&key)) {
            set(
                mem,
                animation,
                of::REPLACE,
                Value::name(store.name("removed").0),
            );
            removed.push(animation);
        } else {
            covered.extend(&mut keys);
        }
    }
    for animation in removed.into_iter().rev() {
        let time = time(interpreter, mem, animation);
        let now = Some(clock(interpreter, mem));
        tell_playback(interpreter, mem, animation, "remove", (time, now));
        relist(interpreter, mem, animation, false);
    }
}

/// What animations make of the element is another.
fn moves(mem: &mut Mem, element: Ref<Node>) {
    Changes::note(mem, element);
    Changes::is_of_style(mem, element);
}

/// Puts the animations of an element, and all of the document, in the order that they have by now.
fn order_again(interpreter: &mut Interpreter<'_>, mem: &mut Mem, element: Ref<Node>) {
    let document = window::document(interpreter, mem);
    for r in [element, document] {
        let mut list = all_of(interpreter.store, mem, r);
        list.sort_by(|a, b| compare(interpreter.store, mem, *a, *b));
        let list = List::default().extend(mem, list);
        keep(interpreter, mem, r, KEPT, list);
    }
    moves(mem, element);
}

/// Has the style of its element be made again if the animation makes another of it than when it was asked last.
fn note(interpreter: &mut Interpreter<'_>, mem: &mut Mem, animation: Value) {
    let effect = cell(mem, animation, of::EFFECT);
    let progress = (effect != Value::NULL).then(|| {
        let timing = timing(interpreter.store, mem, effect);
        let at = at(interpreter, mem, animation, &timing);
        progress(interpreter, mem, effect, &at)
    });
    let progress = resolved(progress.flatten());
    if cell(mem, animation, of::SHOWN) == progress {
        return;
    }
    set(mem, animation, of::SHOWN, progress);
    let Some(target) = target(mem, animation) else {
        return;
    };
    let document = window::document(interpreter, mem);
    let before = Changes::count(mem, document);
    moves(mem, target);
    if mem.get(target).owner() == document {
        rendering::has_moved(interpreter, mem, before);
    }
}

/// Before a style is asked: what animations change with the time is of now. What else changes one has it noted then.
pub fn tick(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let frames = rendering::of(interpreter, mem);
    let now = clock(interpreter, mem) + 1.0;
    if mem.get(frames).ticked == now {
        return;
    }
    mem.edit(frames).ticked = now;
    smil::update(interpreter, mem);
    let document = window::document(interpreter, mem);
    for animation in all_of(interpreter.store, mem, document) {
        note(interpreter, mem, animation);
    }
}

/// What animations make of an element's style: see `Elements::effects`.
pub fn effects(store: &Store, mem: &Mem, r: Ref<Node>) -> Vec<Layer> {
    let mut layers = smil::layers(store, mem, r);
    for animation in all_of(store, mem, r) {
        let Some(progress) = number(mem, animation, of::SHOWN) else {
            continue;
        };
        let effect = cell(mem, animation, of::EFFECT);
        let is_transition = cell(mem, animation, of::IS_TRANSITION) == Value::TRUE;
        keyframes::layers(store, mem, effect, progress, is_transition, &mut layers);
    }
    layers
}

/// Whether an animation or a transition may be there or begin: by what the sheets and the `style` attributes say.
pub fn may_begin(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> bool {
    let document = window::document(interpreter, mem);
    mem.get(rendering::of(interpreter, mem)).moves != 0
        || !all_of(interpreter.store, mem, document).is_empty()
        || sheets::styled(interpreter, mem).moves()
}

/// An element has a `style` attribute with this text.
pub fn said(interpreter: &Interpreter<'_>, mem: &mut Mem, text: Value) {
    let frames = rendering::of(interpreter, mem);
    if mem.get(frames).moves == 0 {
        let text = word(interpreter.store, mem, text).to_ascii_lowercase();
        if text.contains("transition") || text.contains("animation") {
            mem.edit(frames).moves = 1;
        }
    }
}

/// What it costs to bring one animation to another time, with its place in the lists.
const MOVE: u64 = 32;

/// §4.4 Animation Frames, "update animations and send events": brings each to the time of the frame. Whether there is any, or an event.
pub fn update_all(interpreter: &mut Interpreter<'_>, mem: &mut Mem, work: &mut Work) -> bool {
    let document = window::document(interpreter, mem);
    let all = all_of(interpreter.store, mem, document);
    work.charge(MOVE * all.len() as u64 + smil::cost(interpreter, mem));
    smil::update(interpreter, mem);
    for animation in &all {
        bring(interpreter, mem, *animation, false, false);
        plan(interpreter, mem, *animation);
        css::tell(interpreter, mem, *animation);
        relist(interpreter, mem, *animation, true);
    }
    remove_replaced(interpreter, mem);
    let frames = rendering::of(interpreter, mem);
    !all.is_empty() || !mem.get(frames).events.is_empty()
}

/// §4.5.18.1 Sorting animation events: those that wait, by when they were due and what they are of.
pub fn take_events(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Vec<Value> {
    let frames = rendering::of(interpreter, mem);
    let events = std::mem::take(&mut mem.edit(frames).events);
    let mut events = all(mem, *events);
    // Those of one time stay as they were told, but for transitions before others.
    let due = |event: &Value| {
        let due = item(mem, *event, 2).as_number();
        // What a sum of times loses puts none before another.
        due.map_or(f64::NEG_INFINITY, |due| (due * 1000.0).round())
    };
    let class = |event: &Value| class(mem, item(mem, *event, 3));
    events.sort_by(|a, b| due(a).total_cmp(&due(b)).then(class(a).cmp(&class(b))));
    events
}
