//! scroll-animations-1: timelines by how far something is scrolled, for the animations whose style names one. A time of such a timeline is as
//! many milliseconds of `SPAN` as the scrolling is of its range, as Blink has it, so that all else of an animation is as on the clock.
//!
//! What a style names is looked up again at each frame, since any element around it may declare another then; and the times are taken twice
//! there, at its beginning and once more behind the styles (§5.1 HTML Processing Model: Event loop).
//!
//! Residual. Not covered: the interfaces ScrollTimeline and ViewTimeline with the percentages that a script has for times, which need those of
//! css-typed-om-1; keyframes at a named range, as `entry 0%`; and a subject that sticks. The next diffs build: CSSNumericValue and the two
//! interfaces; the ranges of keyframes; and the ranges of a box that sticks. Absence shows as: `animation.currentTime` that is null for an
//! animation that a scroller moves.

use super::playback::{self, is_ready_now, update};
use super::{NOTHING, PAUSES, PLAYS, all_of, apply_rate, cell, members, number, of, resolved, row};
use super::{effective_rate, set, set_item, time};
use crate::boxes::View;
use crate::view::asked;
use crate::{platform, rendering, window};
use renderer_css::motion::{self, Axis, Declared, Edge, Line, Offset, Scroller};
use renderer_dom::node::{self, Node};
use renderer_dom::shadow;
use renderer_dom::{Kind, Tree};
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Early, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_layout::style::{length, word};
use renderer_layout::unit::LayoutUnit;

/// The whole of a range, in milliseconds.
pub const SPAN: f64 = 100_000.0;

/// The cells of such a timeline: null in the place of the origin that one on the clock has, and its current time or null.
const TIME: u32 = 1;

fn is_scrolled(mem: &Mem, timeline: Value) -> bool {
    timeline != Value::NULL && {
        let state = platform::state(mem, timeline.as_object().expect("a timeline"));
        mem.get(Row::at(state)).cells.len() > TIME
    }
}

/// Whether the animation is on a timeline that is no clock.
pub fn is_on_one(mem: &Mem, animation: Value) -> bool {
    is_scrolled(mem, cell(mem, animation, of::TIMELINE))
}

/// The current time of a timeline that is no clock, or none for another.
pub(super) fn time_of(mem: &Mem, timeline: Value) -> Option<Option<f64>> {
    is_scrolled(mem, timeline).then(|| number(mem, timeline, TIME))
}

/// From where to where of its timeline an animation goes.
pub(super) fn span(mem: &Mem, animation: Value) -> f64 {
    let at = |i| number(mem, animation, i).unwrap_or_default();
    at(of::TO) - at(of::FROM)
}

fn make(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Value {
    let state = row(mem, [Value::NULL, Value::NULL]);
    Value::object(platform::make(
        interpreter,
        mem,
        Home::AnimationTimeline,
        state,
    ))
}

/// The timeline that a new animation of a style begins on, and whether its times come with a frame.
pub(super) fn first(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    line: &Line,
) -> (Value, bool) {
    match line {
        Line::Document => (members::timeline(interpreter, mem), false),
        Line::None => (Value::NULL, false),
        _ => (make(interpreter, mem), true),
    }
}

/// The style of the animation's element names this one now.
pub(super) fn changed(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    animation: Value,
    line: &Line,
) {
    let is_linked = !matches!(line, Line::Document | Line::None);
    let was = is_on_one(mem, animation);
    set(mem, animation, of::LINKED, Value::boolean(is_linked));
    if is_linked && was {
        return;
    }
    let old = cell(mem, animation, of::TIMELINE);
    let (new, _) = first(interpreter, mem, line);
    if new != old {
        goes_on(interpreter, mem, animation, new);
    }
}

/// Has it play from its beginning on another timeline.
fn goes_on(interpreter: &mut Interpreter<'_>, mem: &mut Mem, animation: Value, to: Value) {
    let rests = cell(mem, animation, of::PENDING) == PAUSES
        || super::state(interpreter, mem, animation) == super::State::Paused;
    set(mem, animation, of::TIMELINE, to);
    set(mem, animation, of::START, Value::NULL);
    set(mem, animation, of::HOLD, Value::NULL);
    set(mem, animation, of::PREVIOUS, Value::NULL);
    is_ready_now(interpreter, mem, animation);
    if is_scrolled(mem, to) {
        let pending = if rests { PAUSES } else { PLAYS };
        set(mem, animation, of::PENDING, pending);
        rendering::ask(interpreter, mem);
        return update(interpreter, mem, animation, false, false);
    }
    // One without an end that goes backwards rests where it is, which no style can have it do.
    let _ = match rests {
        true => playback::pause(interpreter, mem, animation),
        false => playback::play(interpreter, mem, animation, true),
    };
}

/// What an animation has of its timeline at a moment.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Now {
    /// Nobody declares its name.
    Nowhere,
    /// There is nothing to scroll.
    Inactive,
    /// The time, from where to where the animation goes, and whether it is at an end of that behind which nothing scrolls.
    At(f64, [f64; 2], bool),
}

/// Takes the times of all of them. Whether any is another than before.
pub fn take_times(s: &mut Step<'_, '_>) -> Early<bool> {
    let document = window::document(s.interpreter, s.mem);
    let mut all = all_of(s.interpreter.store, s.mem, document);
    all.retain(|animation| cell(s.mem, *animation, of::LINKED) == Value::TRUE);
    if all.is_empty() {
        return Ok(false);
    }
    let own = |mem: &Mem, animation: &Value| {
        let owner = cell(mem, *animation, of::OWNER).as_object()?;
        let place = number(mem, *animation, of::ORDER)? as usize;
        node::is_connected(mem, owner).then_some((owner, place))
    };
    let owners: Vec<_> = all.iter().map(|animation| own(s.mem, animation)).collect();
    let found = asked(s, document, |view| {
        let now = |own: &Option<(Ref<Node>, usize)>| {
            let (owner, place) = (*own)?;
            let style = view.style(owner);
            let named = motion::animations(view.laid().store, &style);
            let named = named.get(place)?;
            Some(now(view, owner, &named.line, &named.range))
        };
        owners.iter().map(now).collect::<Vec<_>>()
    })?;
    let mut is_other = false;
    for (animation, now) in all.into_iter().zip(found.unwrap_or_default()) {
        if let Some(now) = now {
            is_other |= takes(s.interpreter, s.mem, animation, now);
        }
    }
    Ok(is_other)
}

fn takes(interpreter: &mut Interpreter<'_>, mem: &mut Mem, animation: Value, now: Now) -> bool {
    let was = is_on_one(mem, animation);
    if now == Now::Nowhere {
        if was {
            goes_on(interpreter, mem, animation, Value::NULL);
        }
        return was;
    }
    if !was {
        let new = make(interpreter, mem);
        goes_on(interpreter, mem, animation, new);
    }
    let timeline = cell(mem, animation, of::TIMELINE);
    let (time_now, [from, to], is_at_limit) = match now {
        Now::At(time, range, is_at_limit) => (Some(time), range, is_at_limit),
        _ => (None, [0.0, SPAN], false),
    };
    let new = [
        resolved(time_now),
        Value::number(from),
        Value::number(to),
        Value::boolean(is_at_limit),
    ];
    let own = |i| cell(mem, animation, i);
    let of_line = cell(mem, timeline, TIME);
    let old = [of_line, own(of::FROM), own(of::TO), own(of::AT_LIMIT)];
    let pending = cell(mem, animation, of::PENDING);
    if was && new == old && pending == NOTHING {
        return false;
    }
    let state = platform::state(mem, timeline.as_object().expect("a timeline"));
    set_item(mem, state, TIME, new[0]);
    set(mem, animation, of::FROM, new[1]);
    set(mem, animation, of::TO, new[2]);
    set(mem, animation, of::AT_LIMIT, new[3]);
    let holds = number(mem, animation, of::HOLD).is_some();
    let rests = pending == PAUSES
        || pending == NOTHING && holds && {
            super::state(interpreter, mem, animation) == super::State::Paused
        };
    // web-animations-2 "auto-aligning start time": it begins where its range does, or ends there if it goes backwards.
    let start = if effective_rate(mem, animation) < 0.0 {
        to
    } else {
        from
    };
    apply_rate(mem, animation);
    if !rests || !holds {
        let start = time_now.map(|_| start);
        set(mem, animation, of::START, resolved(start));
        set(mem, animation, of::HOLD, Value::NULL);
    }
    if rests {
        let own = time(interpreter, mem, animation);
        set(mem, animation, of::HOLD, resolved(own));
        set(mem, animation, of::START, Value::NULL);
    }
    if time_now.is_some() {
        is_ready_now(interpreter, mem, animation);
    }
    update(interpreter, mem, animation, false, false);
    true
}

/// The place in a timeline, in the pixels that its scroller goes, at which something is.
type Sides = [f64; 2];

/// What of a scroller a timeline goes by: how far it is, how far it may go, and how much of it is seen, all from the side at which it begins.
struct Along {
    at: f64,
    most: f64,
    seen: f64,
    /// It begins at the right side.
    is_turned: bool,
    axis: usize,
    scroller: Ref<Node>,
}

/// The axis as the place in a pair. Blocks go downwards.
fn axis_of(axis: Axis) -> usize {
    match axis {
        Axis::Inline | Axis::X => 0,
        Axis::Block | Axis::Y => 1,
    }
}

fn along(view: &View<'_>, scroller: Ref<Node>, axis: Axis) -> Option<Along> {
    let mem = view.mem();
    let is_window = mem.get(scroller).is_a(Kind::Document);
    let port = match is_window {
        true => view.window(),
        false => view.scroller(scroller)?,
    };
    let axis = axis_of(axis);
    let of = match is_window {
        true => crate::node::document_element(mem, scroller),
        false => scroller,
    };
    let is_turned = axis == 0 && word(&view.style(of), "direction") == "rtl";
    let [first, last] = port.ends().map(|end| end[axis].pixels());
    let at = port.at[axis].pixels();
    Some(Along {
        at: if is_turned { -at } else { at },
        most: last - first,
        seen: port.size[axis].pixels(),
        is_turned,
        axis,
        scroller,
    })
}

/// The box that scrolls next around an element, or the document for the window.
fn nearest(view: &View<'_>, r: Ref<Node>) -> Ref<Node> {
    let above = |r: &Ref<Node>| view.container(*r);
    let mut all = std::iter::successors(above(&r), above);
    let is_one = |r: &Ref<Node>| view.scroller(*r).is_some();
    all.find(is_one).unwrap_or(view.mem().get(r).owner())
}

/// What an element scrolls itself, where that is the root the window.
fn own_scroller(view: &View<'_>, r: Ref<Node>) -> Ref<Node> {
    let document = view.mem().get(r).owner();
    match crate::node::document_element(view.mem(), document) == r {
        true => document,
        false => r,
    }
}

/// scroll-animations-1 §4.2 "Named Timeline Scoping and Lookup": who declares the name, of what is around an element and the element itself,
/// and of what is in one that brings it out of there.
fn declared(view: &View<'_>, owner: Ref<Node>, name: &str) -> Option<(Ref<Node>, Declared)> {
    let (store, mem) = (view.laid().store, view.mem());
    let own = |r: Ref<Node>| {
        let found = motion::declared(store, &view.style(r), name)?;
        Some((r, found))
    };
    let mut around = std::iter::successors(Some(owner), |r| shadow::flat_parent(store, mem, *r));
    around.find_map(|r| {
        if !mem.get(r).is_a(Kind::Element) {
            return None;
        }
        if let Some(found) = own(r) {
            return Some(found);
        }
        if !motion::scopes(store, &view.style(r), name) {
            return None;
        }
        let mut next = Some(r);
        let inner = std::iter::from_fn(|| {
            next = node::after(mem, r, next?).map(|next| next.0);
            next
        });
        let mut inner = inner
            .filter(|r| mem.get(*r).is_a(Kind::Element))
            .filter_map(own);
        // Of two that have it neither is meant.
        inner.next().filter(|_| inner.next().is_none())
    })
}

fn now(view: &View<'_>, owner: Ref<Node>, line: &Line, range: &[Edge; 2]) -> Now {
    let found = match line {
        Line::Document | Line::None => return Now::Nowhere,
        Line::Named(name) => match declared(view, owner, name) {
            Some((r, Declared::Scroll(axis))) => along(view, own_scroller(view, r), axis),
            Some((r, Declared::View(axis, insets))) => {
                return seen(view, r, (axis, &insets), range);
            }
            None => return Now::Nowhere,
        },
        Line::Scroll(scroller, axis) => {
            let of = match scroller {
                Scroller::Root => view.mem().get(owner).owner(),
                Scroller::Own => own_scroller(view, owner),
                Scroller::Nearest => nearest(view, owner),
            };
            along(view, of, *axis)
        }
        Line::View(axis, insets) => return seen(view, owner, (*axis, insets), range),
    };
    let Some(along) = found.filter(|of| of.most > 0.0) else {
        return Now::Inactive;
    };
    let whole = [0.0, along.most];
    placed(&along, whole, range.each_ref().map(|edge| (edge, whole)))
}

/// Where an offset is in a part of a timeline.
fn offset(of: &Offset, [from, to]: Sides) -> f64 {
    from + of.within(to - from)
}

/// How far it is in the whole, and the edges of an animation's range, each in its part.
fn placed(along: &Along, whole: Sides, edges: [(&Edge, Sides); 2]) -> Now {
    let [from, to] = whole;
    let share = |at: f64| (at - from) / (to - from) * SPAN;
    let [(first, start), (last, end)] = edges;
    let first = (first.at.as_ref()).map_or(start[0], |at| offset(at, start));
    let last = (last.at.as_ref()).map_or(end[1], |at| offset(at, end));
    let at = along.at;
    let is_at_limit = at <= 0.0 && at == first || at >= along.most && at == last;
    Now::At(share(along.at), [share(first), share(last)], is_at_limit)
}

/// A view timeline: scroll-animations-1 §3.1 "View Progress Timeline Ranges" of the subject in the box that scrolls it.
fn seen(
    view: &View<'_>,
    subject: Ref<Node>,
    (axis, insets): (Axis, &[Option<Offset>; 2]),
    range: &[Edge; 2],
) -> Now {
    let Some(along) = along(view, nearest(view, subject), axis) else {
        return Now::Inactive;
    };
    let Some([from, size]) = view.resting_in(subject, along.scroller, along.axis) else {
        return Now::Inactive;
    };
    let from = match along.is_turned {
        true => along.seen - (from + size),
        false => from,
    };
    let of = match view.mem().get(along.scroller).is_a(Kind::Document) {
        true => crate::node::document_element(view.mem(), along.scroller),
        false => along.scroller,
    };
    let sides = match (along.axis, along.is_turned) {
        (1, _) => ["top", "bottom"],
        (_, false) => ["left", "right"],
        (_, true) => ["right", "left"],
    };
    let style = view.style(of);
    // Where nothing is said it is the scroll padding.
    let inset = |at: usize| match &insets[at] {
        Some(inset) => offset(inset, [0.0, along.seen]),
        None => {
            let own = length(style.named(&format!("scroll-padding-{}", sides[at])));
            let whole = LayoutUnit::of(along.seen as f32);
            own.map_or(0.0, |own| own.get(whole).pixels())
        }
    };
    let [first, last] = [inset(0), inset(1)];
    // Where a side of the subject is at a side of what is seen.
    let start_at_end = from - along.seen + last;
    let end_at_start = from + size - first;
    let start_at_start = from - first;
    let end_at_end = from + size - along.seen + last;
    let cover = [start_at_end, end_at_start];
    let contain = [
        start_at_start.min(end_at_end),
        start_at_start.max(end_at_end),
    ];
    if cover[0] >= cover[1] {
        return Now::Inactive;
    }
    let part = |edge: &Edge| match edge.part.as_deref() {
        Some("contain") => contain,
        Some("entry") => [cover[0], contain[0]],
        Some("exit") => [contain[1], cover[1]],
        Some("entry-crossing") => [start_at_end, end_at_end],
        Some("exit-crossing") => [start_at_start, end_at_start],
        Some("scroll") => [0.0, along.most],
        _ => cover,
    };
    placed(
        &along,
        cover,
        range.each_ref().map(|edge| (edge, part(edge))),
    )
}

/// The iteration's duration, the delay and the end delay as they are on a timeline that is no clock, whose animation goes over so much of it:
/// web-animations-2 "normalize specified timing". `duration` is none for `auto`.
pub(super) fn normalized(
    span: f64,
    duration: Option<f64>,
    iterations: f64,
    [delay, end_delay]: [f64; 2],
) -> [f64; 3] {
    let Some(duration) = duration else {
        let own = if iterations > 0.0 {
            span / iterations
        } else {
            0.0
        };
        return [own, 0.0, 0.0];
    };
    let whole = delay + duration * iterations + end_delay;
    if whole.is_infinite() || whole.is_nan() || whole <= 0.0 {
        return [0.0; 3];
    }
    [duration, delay, end_delay].map(|of| of * span / whole)
}

/// Whether the timeline of an animation has it be asked at each frame.
pub fn is_linked(mem: &Mem, animation: Value) -> bool {
    cell(mem, animation, of::LINKED) == Value::TRUE
}

#[cfg(test)]
mod tests {
    use super::normalized;

    #[test]
    fn the_times_of_a_style_are_shares_of_a_range() {
        assert_eq!(normalized(100.0, None, 1.0, [5.0, 5.0]), [100.0, 0.0, 0.0]);
        assert_eq!(normalized(100.0, None, 4.0, [0.0; 2]), [25.0, 0.0, 0.0]);
        let shares = normalized(100.0, Some(2.0), 1.0, [1.0, 1.0]);
        assert_eq!(shares, [50.0, 25.0, 25.0]);
        assert_eq!(normalized(100.0, Some(0.0), 1.0, [0.0; 2]), [0.0; 3]);
        assert_eq!(
            normalized(100.0, Some(1.0), f64::INFINITY, [0.0; 2]),
            [0.0; 3]
        );
    }
}
