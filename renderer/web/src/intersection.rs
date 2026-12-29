//! IntersectionObserver §2 Intersection Observer and §3 Processing Model.
//!
//! Residual. Not covered: what `trackVisibility` asks, for which every element is said to be covered by another, as §3.2.8 allows;
//! `clip-path`; and targets in the documents of frames. The next diffs build: the painting order, which says what covers what; and each
//! of the others with what makes it. Absence shows as: an advertisement that counts itself as never seen.

use crate::boxes::{self, Rect, View};
use crate::given::Given;
use crate::member::{Built, NEW, does, thread, web};
use crate::request::{self, Use};
use crate::style::tokenized;
use crate::watched::{self, Watched};
use crate::{exception, frames, geometry, platform, player, rendering, tasks, view, vitals};
use renderer_base::hash::Seeded;
use renderer_css::numeric::Unit;
use renderer_css::token::Kind as Token;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, Tree};
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::text;
use renderer_layout::fresh::Sees;
use renderer_layout::lines::Faces;
use renderer_layout::shape;
use renderer_layout::style::{Overflow, word};
use std::collections::{HashMap, HashSet};

/// The cells of an observer's `Row`: its callback, `root`, the margins of the root and of what scrolls, each a `Row` of its numbers and
/// one of which of them are shares, the texts of both, a `Row` of the thresholds, `delay`, `trackVisibility`, its registrations, which are
/// `Watched`, and a `Row` of its queued entries.
const CALLBACK: u32 = 0;
const ROOT: u32 = 1;
const ROOT_MARGIN: u32 = 2;
const SCROLL_MARGIN: u32 = 3;
const ROOT_TEXT: u32 = 4;
const SCROLL_TEXT: u32 = 5;
const THRESHOLDS: u32 = 6;
const DELAY: u32 = 7;
const TRACKS: u32 = 8;
const TARGETS: u32 = 9;
const QUEUE: u32 = 10;
/// See `watched::number`.
const NUMBER: u32 = 11;

/// Those of an "IntersectionObserverRegistration": the element, "previousThresholdIndex" and "lastUpdateTime".
const TARGET: u32 = 0;
const INDEX: u32 = 1;
const UPDATED: u32 = 2;
/// The place of an entry's `target`.
const ENTRY_TARGET: u32 = 7;

fn cell(mem: &Mem, row: Value, i: u32) -> Value {
    let cells = *mem.get(Row::at(row)).cells;
    cells.get(mem, i).expect("each of its cells")
}

fn number(mem: &Mem, row: Value, i: u32) -> f64 {
    cell(mem, row, i).as_number().expect("a number")
}

fn set(mem: &mut Mem, row: Value, i: u32, v: Value) {
    mem.get(Row::at(row)).cells.set(mem, i, v);
}

fn row(mem: &mut Mem, cells: impl IntoIterator<Item = Value>) -> Value {
    let cells: Vec<Value> = cells.into_iter().collect();
    let cells = List::default().extend(mem, cells);
    Row::value(Row::of(mem, cells))
}

fn all(mem: &Mem, list: Cells<Value>) -> Vec<Value> {
    (0..list.len()).filter_map(|i| list.get(mem, i)).collect()
}

fn state(mem: &Mem, observer: Value) -> Value {
    platform::state(mem, observer.as_object().expect("an observer"))
}

fn rows(mem: &Mem, observer: Value, cell_of: u32) -> Vec<Value> {
    let kept = cell(mem, state(mem, observer), cell_of);
    all(mem, *mem.get(Row::at(kept)).cells)
}

/// The four sides of a margin from the top on, each pixels or a share.
type Margin = [(f64, bool); 4];

/// §2.2 "parse a margin". Chrome 159 has whole pixels alone. Or why it refuses the text.
fn margin(units: &renderer_base::Text, name: &str) -> Result<Margin, String> {
    let sides = tokenized(units, |text| {
        let mut sides = Vec::new();
        for token in text.tokens {
            let side = match token.kind {
                Token::Whitespace => continue,
                _ if sides.len() == 4 => {
                    return Err(format!("Extra text found at the end of {name}."));
                }
                Token::Percentage => Some((text.source.number(*token), true)),
                Token::Dimension => {
                    let unit = &text.source.units[token.name()];
                    let unit = Unit::of(&String::from_utf16_lossy(unit).to_ascii_lowercase());
                    let whole = unit.and_then(Unit::canonical).filter(|of| of.0 == Unit::Px);
                    whole.map(|(_, whole)| ((text.source.number(*token) * whole).floor(), false))
                }
                _ => None,
            };
            let refused = "must be specified in absolute length units or percent.";
            sides.push(side.ok_or_else(|| format!("{name} {refused}"))?);
        }
        Ok(sides)
    })?;
    Ok(match sides[..] {
        [] => [(0.0, false); 4],
        [all] => [all; 4],
        [down, across] => [down, across, down, across],
        [top, across, bottom] => [top, across, bottom, across],
        [top, right, bottom, left, ..] => [top, right, bottom, left],
    })
}

fn margin_text(margin: &Margin) -> String {
    let side = |(side, is_share): &(f64, bool)| {
        let unit = if *is_share { "%" } else { "px" };
        format!("{side}{unit}")
    };
    margin.each_ref().map(side).join(" ")
}

fn keep_margin(mem: &mut Mem, margin: &Margin) -> Value {
    let cells = margin
        .iter()
        .flat_map(|(side, is_share)| [Value::number(*side), Value::boolean(*is_share)]);
    row(mem, cells.collect::<Vec<_>>())
}

fn margin_of(mem: &Mem, kept: Value) -> Margin {
    [0, 1, 2, 3].map(|i| {
        let is_share = cell(mem, kept, 2 * i + 1) == Value::TRUE;
        (number(mem, kept, 2 * i), is_share)
    })
}

/// §3.2.1 "initialize a new IntersectionObserver". The options lie in the order of their names.
fn new(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let options: Vec<Value> = (0..6).map(|i| call.given_field(1, i)).collect();
    let [delay, root, root_margin, scroll_margin, threshold, tracks] = options[..] else {
        unreachable!("six options");
    };
    let mut margins = Vec::new();
    for (given, name) in [(root_margin, "rootMargin"), (scroll_margin, "scrollMargin")] {
        let given = text::whole(call.interpreter.store, call.mem, given);
        match margin(&given, name) {
            Ok(margin) => margins.push(margin),
            Err(why) => return Err(exception::throw(call, "SyntaxError", &why)),
        }
    }
    let mut thresholds: Vec<f64> = match threshold.as_number() {
        Some(one) => vec![one],
        None => {
            let given = all(call.mem, *call.mem.get(Row::at(threshold)).cells);
            given.into_iter().filter_map(Value::as_number).collect()
        }
    };
    let refusal = |call: &Call<'_, '_>, why| {
        let web = web(call.interpreter.store);
        web.refusal(
            web.context_of(call.interpreter.store, call.mem, call.callee),
            why,
        )
    };
    if thresholds.iter().any(|of| !(0.0..=1.0).contains(of)) {
        let why = refusal(call, "Threshold values must be numbers between 0 and 1");
        return Err(call.range_error(&why));
    }
    let delay = delay.as_number().expect("a number");
    if tracks == Value::TRUE && delay < 100.0 {
        let why = "To enable the 'trackVisibility' option, you must also use a 'delay' option with a value of at least 100. Visibility is more expensive to compute than the basic intersection; enabling this option may negatively affect your page's performance. Please make sure you *really* need visibility tracking before enabling the 'trackVisibility' option.";
        return Err(exception::throw(call, "NotSupportedError", why));
    }
    if thresholds.is_empty() {
        thresholds.push(0.0);
    }
    let mut thresholds: Vec<f64> = thresholds.iter().map(|of| f64::from(*of as f32)).collect();
    thresholds.sort_by(f64::total_cmp);
    let kept = row(call.mem, thresholds.into_iter().map(Value::number));
    let texts = [0, 1].map(|i: usize| text::of_str(call.mem, &margin_text(&margins[i])));
    let margins = [0, 1].map(|i: usize| keep_margin(call.mem, &margins[i]));
    let (targets, queue) = (Watched::new(call.mem).value(), row(call.mem, []));
    let number = watched::number(call.interpreter, call.mem);
    let cells = [
        call.given(0),
        root,
        margins[0],
        margins[1],
        texts[0],
        texts[1],
        kept,
        Value::number(delay),
        tracks,
        targets,
        queue,
        number,
    ];
    let state = row(call.mem, cells);
    let home = Home::IntersectionObserver;
    let r = platform::make(call.interpreter, call.mem, home, state);
    platform::made(call, r)
}

/// Takes a target out, or with none all of them. An observer without any is watched for no longer. Chrome 159 drops what waits for the
/// callback of a target that is no longer observed.
fn unwatch(interpreter: &Interpreter<'_>, mem: &mut Mem, observer: Value, target: Option<Value>) {
    let kept = state(mem, observer);
    let targets = Watched::at(cell(mem, kept, TARGETS));
    let is_gone = match target {
        Some(target) => targets.remove(mem, target),
        None => !targets.is_empty(mem),
    };
    if !is_gone {
        return;
    }
    let queue = Row::at(cell(mem, kept, QUEUE));
    let mut waiting = all(mem, *mem.get(queue).cells);
    let count = waiting.len();
    waiting.retain(|of| {
        let of_entry = cell(mem, state(mem, *of), ENTRY_TARGET);
        target.is_some_and(|target| of_entry != target)
    });
    if waiting.len() < count {
        let waiting = List::default().extend(mem, waiting);
        mem.edit(queue).cells = waiting;
    }
    if target.is_none() {
        targets.clear(mem);
    }
    if targets.is_empty(mem) {
        let (r, number) = (rendering::of(interpreter, mem), cell(mem, kept, NUMBER));
        let all_of = watched::note(mem, mem.get(r).crossings, (observer, number), false);
        mem.edit(r).crossings = all_of;
    }
}

fn part<const PART: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    Ok(cell(call.mem, state(call.mem, call.this), PART))
}

/// Takes the entries that wait for an observer's callback.
fn take(interpreter: &mut Interpreter<'_>, mem: &mut Mem, observer: Value) -> Option<Value> {
    let queue = Row::at(cell(mem, state(mem, observer), QUEUE));
    let entries = std::mem::take(&mut mem.edit(queue).cells);
    (!entries.is_empty()).then(|| interpreter.array(mem, entries))
}

pub const OBSERVER: &[Built] = &[
    does(NEW, new),
    does("root", part::<ROOT>),
    does("rootMargin", part::<ROOT_TEXT>),
    does("scrollMargin", part::<SCROLL_TEXT>),
    // In Chrome 159 each read gives another array.
    does("thresholds", |call| {
        let of = rows(call.mem, call.this, THRESHOLDS);
        let of = List::default().extend(call.mem, of);
        let shown = call.interpreter.array(call.mem, of);
        let r = shown.as_object().expect("an array");
        call.interpreter.restrict(call.mem, r, true);
        Ok(shown)
    }),
    does("delay", part::<DELAY>),
    does("trackVisibility", part::<TRACKS>),
    does("observe", |call| {
        let (target, observer) = (call.given(0), call.this);
        let kept = state(call.mem, observer);
        let targets = Watched::at(cell(call.mem, kept, TARGETS));
        if targets.has(call.mem, target) {
            return Ok(Value::UNDEFINED);
        }
        let new = [target, Value::int(-1), Value::number(f64::NEG_INFINITY)];
        let new = row(call.mem, new);
        targets.add(call.mem, target, new);
        let r = rendering::of(call.interpreter, call.mem);
        let (all_of, number) = (call.mem.get(r).crossings, cell(call.mem, kept, NUMBER));
        let all_of = watched::note(call.mem, all_of, (observer, number), true);
        call.mem.edit(r).crossings = all_of;
        rendering::cross_again(call.interpreter, call.mem);
        rendering::ask(call.interpreter, call.mem);
        Ok(Value::UNDEFINED)
    }),
    does("unobserve", |call| {
        let target = Some(call.given(0));
        unwatch(call.interpreter, call.mem, call.this, target);
        Ok(Value::UNDEFINED)
    }),
    does("disconnect", |call| {
        unwatch(call.interpreter, call.mem, call.this, None);
        Ok(Value::UNDEFINED)
    }),
    does("takeRecords", |call| {
        let taken = take(call.interpreter, call.mem, call.this);
        Ok(taken.unwrap_or_else(|| call.interpreter.array(call.mem, List::default())))
    }),
];

/// The sides of an area from the left on: where it begins along both axes, and where it ends.
pub type Sides = [f64; 4];

const ALL: Sides = [
    f64::NEG_INFINITY,
    f64::NEG_INFINITY,
    f64::INFINITY,
    f64::INFINITY,
];

pub fn sides([left, top, width, height]: Rect) -> Sides {
    [left, top, left + width, top + height]
}

/// What two areas have in common, which ends before it begins where that is nothing.
pub fn common(a: Sides, b: Sides) -> Sides {
    let [left, top] = [0, 1].map(|axis: usize| a[axis].max(b[axis]));
    let [right, bottom] = [2, 3].map(|axis: usize| a[axis].min(b[axis]));
    [left, top, right, bottom]
}

/// §2.2 "root intersection rectangle" and "apply scroll margin to a scrollport". A share is one of the side that it moves along, as
/// Chrome 159 has it.
fn grown(rect: Rect, margin: &Margin) -> Rect {
    let of = |side: usize| match margin[side] {
        (share, true) => (share / 100.0 * rect[[3, 2, 3, 2][side]]).trunc(),
        (pixels, false) => pixels,
    };
    let [top, right, bottom, left] = [0, 1, 2, 3].map(of);
    let size = [rect[2] + left + right, rect[3] + top + bottom].map(|side| side.max(0.0));
    [rect[0] - left, rect[1] - top, size[0], size[1]]
}

/// The padding box of an element that cuts off what is in it, along both axes or as far as nothing is cut.
fn port(view: &View<'_>, r: Ref<Node>, margin: Option<&Margin>) -> Option<Rect> {
    let (own, rect) = view.port_of(r)?;
    let cuts = own.style.overflow.map(|of| of != Overflow::Visible);
    let rect = match margin {
        Some(margin) if own.style.scrolls() => grown(rect, margin),
        _ => rect,
    };
    const FAR: f64 = 1e9;
    Some(match cuts {
        [true, true] => rect,
        [true, false] => [rect[0], -FAR, rect[2], 2.0 * FAR],
        _ => [-FAR, rect[1], 2.0 * FAR, rect[3]],
    })
}

/// css-masking-1 §6.2: what the `clip` of an element leaves of it and of what is in it.
fn cut(view: &View<'_>, r: Ref<Node>) -> Option<Sides> {
    let known = view.laid().style_inside(r);
    let is_in_flow = known.is_some_and(|style| !style.is_out_of_flow());
    if is_in_flow || word(&view.style(r), "clip") == "auto" {
        return None;
    }
    let own = view.own(r)?;
    if !own.style.is_out_of_flow() {
        return None;
    }
    let [left, top, right, bottom] = shape::clipped(&view.style(r), own.area[1])?;
    let [x, y, ..] = view.rect(r);
    Some([
        x + view.pixels(left),
        y + view.pixels(top),
        x + view.pixels(right),
        y + view.pixels(bottom),
    ])
}

/// What the boxes around targets leave of what is in them, each found once while nothing moves, by the root and how much what scrolls is
/// grown. None for a box that is not in the root.
type Left = HashMap<
    (Option<Ref<Node>>, [(u64, bool); 4]),
    HashMap<Ref<Node>, Option<Sides>, Seeded>,
    Seeded,
>;

/// What of one that `r` holds is left by it and all boxes around it up to the root.
fn left_by(view: &View<'_>, asks: &Asks, r: Option<Ref<Node>>, known: &mut Left) -> Option<Sides> {
    let margin = asks
        .scroll_margin
        .map(|(side, is_share)| (side.to_bits(), is_share));
    let known = known.entry((asks.root, margin)).or_default();
    let (mut way, mut next) = (Vec::new(), r);
    let mut left = loop {
        match next {
            None => break asks.root.is_none().then_some(ALL),
            Some(r) if asks.root == Some(r) => break Some(ALL),
            Some(r) => match known.get(&r) {
                Some(left) => break *left,
                None => way.push(r),
            },
        }
        next = next.and_then(|r| view.container(r));
    };
    for r in way.into_iter().rev() {
        left = left.map(|left| match port(view, r, Some(&asks.scroll_margin)) {
            Some(port) => common(left, sides(port)),
            None => left,
        });
        left = left.map(|left| cut(view, r).map_or(left, |cut| common(left, cut)));
        known.insert(r, left);
    }
    left
}

/// What the window and all boxes around an element leave of it, or none where they leave nothing.
pub fn left_around(view: &View<'_>, r: Ref<Node>) -> Option<Sides> {
    Clips::default().left_around(view, r)
}

/// What the window and the boxes around leave of what is asked for, one box after the other while nothing moves.
pub struct Clips {
    asks: Asks,
    known: Left,
}

impl Default for Clips {
    fn default() -> Clips {
        let nothing = [(0.0, false); 4];
        let asks = Asks {
            root: None,
            root_margin: nothing,
            scroll_margin: nothing,
            thresholds: Vec::new(),
        };
        Clips {
            asks,
            known: Left::default(),
        }
    }
}

impl Clips {
    fn left(&mut self, view: &View<'_>, r: Option<Ref<Node>>) -> Option<Sides> {
        let left = left_by(view, &self.asks, r, &mut self.known)?;
        Some(common(left, sides(window(view))))
    }

    /// Of an element, or none where nothing is left.
    pub fn left_around(&mut self, view: &View<'_>, r: Ref<Node>) -> Option<Sides> {
        self.left(view, view.container(r))
    }

    /// Of what lies in an element.
    pub fn left_in(&mut self, view: &View<'_>, r: Ref<Node>) -> Option<Sides> {
        self.left(view, Some(r))
    }
}

/// What a frame finds of a target.
#[derive(Default)]
struct Seen {
    root: Rect,
    target: Rect,
    common: Rect,
    ratio: f64,
    index: usize,
}

struct Asks {
    root: Option<Ref<Node>>,
    root_margin: Margin,
    scroll_margin: Margin,
    thresholds: Vec<f64>,
}

/// §3.2.7 "compute the intersection", and of §3.2.10 what follows from it.
fn seen(
    (view, faces): (&View<'_>, &mut dyn Faces),
    asks: &Asks,
    target: Ref<Node>,
    known: &mut Left,
) -> Seen {
    let Some(rects) = view::rects_of(view, target, faces) else {
        return Seen::default();
    };
    let Some(left) = left_by(view, asks, view.container(target), known) else {
        return Seen::default();
    };
    let rect = boxes::around(&rects);
    let of_root = match asks.root {
        Some(root) => port(view, root, None).unwrap_or_else(|| view.rect(root)),
        None => window(view),
    };
    let of_root = grown(of_root, &asks.root_margin);
    let left = cut(view, target).map_or(left, |cut| common(left, cut));
    let [left, top, right, bottom] = common(common(sides(rect), left), sides(of_root));
    let is_met = left <= right && top <= bottom;
    let found = is_met.then_some([left, top, right - left, bottom - top]);
    let area = |rect: Rect| rect[2] * rect[3];
    let ratio = match found {
        None => 0.0,
        Some(_) if area(rect) == 0.0 => 1.0,
        Some(found) => f64::from((area(found) / area(rect)) as f32),
    };
    let first = asks.thresholds.iter().position(|of| *of > ratio);
    Seen {
        root: of_root,
        target: rect,
        common: found.unwrap_or_default(),
        ratio,
        index: found.map_or(0, |_| first.unwrap_or(asks.thresholds.len())),
    }
}

pub fn window(view: &View<'_>) -> Rect {
    let window = view.window();
    let [[left, top], [width, height]] =
        [window.start, window.size].map(|of| of.map(|side| view.pixels(side)));
    [left, top, width, height]
}

/// How far from what the window shows a lazy image and a lazy frame are asked for, as Chrome 159 has it on a fast connection.
const NEAR_IMAGE: [f64; 2] = [1250.0, 625.0];
const NEAR_FRAME: [f64; 2] = [2500.0; 2];

/// HTML §2.5.7 "lazy load intersection observer": sends the requests of `Frames::lazy` whose elements came near. Where nothing measures a
/// text there are no boxes, and all are sent.
pub fn comes_near(s: &mut Step<'_, '_>) -> Next {
    let _zs = renderer_base::zz::scope(6);
    let all_of = rendering::of(s.interpreter, s.mem);
    let mut waits = all(s.mem, *s.mem.get(all_of).lazy);
    waits.retain(|r| request::is_waited_for(s.mem, request::request(*r)));
    let near: Vec<bool> = match thread(s.interpreter).faces.is_none() {
        true => vec![true; waits.len()],
        false => {
            let styled = need!(boxes::ready(s));
            s.work.charge(waits.len() as u64);
            let mut known = Left::default();
            let mut faces = thread(s.interpreter).faces.take();
            let near = boxes::view(s.interpreter, s.mem, &styled, |view| {
                let of = view.as_ref().zip(faces.as_deref_mut());
                let Some((view, faces)) = of else {
                    return vec![false; waits.len()];
                };
                let is_near = |r: &Value| {
                    let of = s.mem.get(request::request(*r));
                    let [across, along] = match of.purpose() {
                        Use::LazyImage => NEAR_IMAGE,
                        Use::Shown => [0.0; 2],
                        _ => NEAR_FRAME,
                    };
                    let margin = [across, along, across, along].map(|side| (side, false));
                    let asks = Asks {
                        root: None,
                        root_margin: margin,
                        scroll_margin: margin,
                        thresholds: vec![0.0],
                    };
                    seen((view, &mut *faces), &asks, of.element, &mut known).index != 0
                };
                waits.iter().map(is_near).collect()
            });
            thread(s.interpreter).faces = faces;
            near
        }
    };
    let far = waits.iter().zip(&near).filter(|(_, near)| !**near);
    let far: Vec<Value> = far.map(|(r, _)| *r).collect();
    let far = List::default().extend(s.mem, far);
    s.mem.edit(all_of).lazy = far;
    for (r, _) in waits.into_iter().zip(near).filter(|(_, near)| *near) {
        let r = request::request(r);
        match s.mem.get(r).purpose() {
            Use::LazyImage => request::ask(s.interpreter, s.mem, r),
            Use::Shown => player::comes_near(s.interpreter, s.mem, r),
            _ => frames::comes_near(s.interpreter, s.mem, r),
        }
    }
    Next::Return(Value::UNDEFINED)
}

/// A box or the window was scrolled, which `fresh` does not find: the next look is at all targets.
pub fn is_scrolled(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    rendering::cross_again(interpreter, mem);
    let own = vitals::of(interpreter, mem);
    if mem.get(own).names[2] != 0.0 {
        mem.edit(own).names[2] = 0.0;
    }
}

/// §3.2.10 "run the update intersection observations steps", of a frame.
pub fn crossed(s: &mut Step<'_, '_>) -> Next {
    let _zs = renderer_base::zz::scope(6);
    if rendering::is_crossed(s.interpreter, s.mem) {
        return Next::Return(Value::UNDEFINED);
    }
    let styled = need!(boxes::ready(s));
    rendering::has_crossed(s.interpreter, s.mem);
    let all_of = rendering::of(s.interpreter, s.mem);
    let now = tasks::now(s.interpreter, s.mem);
    let (mut is_told, mut known) = (false, Left::default());
    // A target is found as it was as long as nothing of it, of what is around it and of the root is another.
    let own = vitals::of(s.interpreter, s.mem);
    let name = s.mem.get(own).names[2];
    let mut before = thread(s.interpreter).looks.take(name);
    let fresh = boxes::view(s.interpreter, s.mem, &styled, |view| {
        let found = view.map(|view| before.fresh(view.laid(), Sees::All).0);
        let found = found.unwrap_or_default().into_iter();
        found
            .map(|of| of.of)
            .collect::<HashSet<Ref<Node>, Seeded>>()
    });
    let name = thread(s.interpreter).looks.keep(before);
    s.mem.edit(own).names[2] = name;
    for observer in watched::observers(s.mem, s.mem.get(all_of).crossings) {
        let kept = state(s.mem, observer);
        let root = node::of_value(cell(s.mem, kept, ROOT));
        let root = root.some().filter(|r| !s.mem.get(*r).is_a(Kind::Document));
        let thresholds = all(
            s.mem,
            *s.mem.get(Row::at(cell(s.mem, kept, THRESHOLDS))).cells,
        );
        let asks = Asks {
            root,
            root_margin: margin_of(s.mem, cell(s.mem, kept, ROOT_MARGIN)),
            scroll_margin: margin_of(s.mem, cell(s.mem, kept, SCROLL_MARGIN)),
            thresholds: thresholds
                .into_iter()
                .filter_map(Value::as_number)
                .collect(),
        };
        let delay = number(s.mem, kept, DELAY);
        let mut targets = Watched::at(cell(s.mem, kept, TARGETS)).all(s.mem);
        let count = targets.len();
        targets.retain(|of| now - number(s.mem, *of, UPDATED) >= delay);
        if targets.len() < count {
            rendering::cross_again(s.interpreter, s.mem);
            rendering::ask(s.interpreter, s.mem);
        }
        s.work.charge(targets.len() as u64);
        // One that was passed over for its delay may have missed a change.
        if delay == 0.0 {
            boxes::view(s.interpreter, s.mem, &styled, |view| {
                let Some(view) = view else {
                    return;
                };
                // What has no box of its own is not among those that are found.
                let is_same = |r: Ref<Node>| !fresh.contains(&r) && view.own(r).is_some();
                let has_root = root.is_none_or(is_same);
                targets.retain(|of| {
                    let r = node::of_value(cell(s.mem, *of, TARGET));
                    let is_new = cell(s.mem, *of, INDEX) == Value::int(-1);
                    is_new || !(has_root && is_same(r))
                });
            });
        }
        thread(s.interpreter).looks.targets += targets.len();
        renderer_base::zz::say(&format!(
            "X at {:.0} cpu {:.2} targets {} of {count} known {} fresh {}",
            renderer_base::zz::now(),
            renderer_base::zz::cpu(),
            targets.len(),
            known.values().map(|of| of.len()).sum::<usize>(),
            fresh.len()
        ));
        let mut faces = thread(s.interpreter).faces.take();
        let found: Vec<Seen> = boxes::view(s.interpreter, s.mem, &styled, |view| {
            let of = |of: &Value| {
                let r = node::of_value(cell(s.mem, *of, TARGET));
                match view.as_ref().zip(faces.as_deref_mut()) {
                    Some((view, faces)) => seen((view, faces), &asks, r, &mut known),
                    None => Seen::default(),
                }
            };
            targets.iter().map(of).collect()
        });
        thread(s.interpreter).faces = faces;
        for (of, found) in targets.into_iter().zip(found) {
            set(s.mem, of, UPDATED, Value::number(now));
            let index = Value::int(found.index as i32);
            if cell(s.mem, of, INDEX) == index {
                continue;
            }
            set(s.mem, of, INDEX, index);
            let target = cell(s.mem, of, TARGET);
            let entry = entry(s.interpreter, s.mem, target, &found, now);
            let queue = Row::at(cell(s.mem, kept, QUEUE));
            Row::push(s.mem, queue, entry);
            is_told = true;
        }
    }
    renderer_base::zz::say(&format!(
        "Y at {:.0} cpu {:.2}",
        renderer_base::zz::now(),
        renderer_base::zz::cpu()
    ));
    if is_told && s.mem.get(all_of).is_told == 0 {
        s.mem.edit(all_of).is_told = 1;
        tasks::queue(s.interpreter, s.mem, web(s.interpreter.store).tells, []);
    }
    Next::Return(Value::UNDEFINED)
}

/// §3.2.6 "queue an IntersectionObserverEntry": one whose members lie as `ENTRY` has them.
fn entry(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    target: Value,
    of: &Seen,
    now: f64,
) -> Value {
    let [root, own, common] = [of.root, of.target, of.common]
        .map(|rect| geometry::make(interpreter, mem, Home::DOMRectReadOnly, rect));
    let cells = [
        Value::number(now),
        root,
        own,
        common,
        Value::boolean(of.index > 0),
        Value::FALSE,
        Value::number(of.ratio),
        target,
    ];
    let state = row(mem, cells);
    let home = Home::IntersectionObserverEntry;
    Value::object(platform::make(interpreter, mem, home, state))
}

pub const ENTRY: &[Built] = &[
    does("time", part::<0>),
    does("rootBounds", part::<1>),
    does("boundingClientRect", part::<2>),
    does("intersectionRect", part::<3>),
    does("isIntersecting", part::<4>),
    does("isVisible", part::<5>),
    does("intersectionRatio", part::<6>),
    does("target", part::<ENTRY_TARGET>),
];

/// §3.2.5 "notify intersection observers", a task.
pub fn tells(s: &mut Step<'_, '_>) -> Next {
    let _zs = renderer_base::zz::scope(6);
    /// The observers, how many had their turn, and what a callback gave.
    const ALL: usize = OWN;
    const DONE: usize = OWN + 1;
    const GOT: usize = OWN + 2;
    const TURN: i32 = 1;
    const THREW: i32 = 2;
    const RETURNED: i32 = 3;
    match s.stage() {
        0 => {
            let r = rendering::of(s.interpreter, s.mem);
            s.mem.edit(r).is_told = 0;
            let observers = watched::observers(s.mem, s.mem.get(r).crossings);
            let observers = row(s.mem, observers);
            s.set(ALL, observers);
            s.set_number(DONE, 0.0);
            s.to(TURN)
        }
        TURN => {
            s.catch_no_more();
            let (list, done) = (*s.mem.get(s.row(ALL)).cells, s.number(DONE));
            let Some(observer) = list.get(s.mem, done as u32) else {
                return Next::Return(Value::UNDEFINED);
            };
            s.set_number(DONE, done + 1.0);
            let Some(entries) = take(s.interpreter, s.mem, observer) else {
                return Next::More;
            };
            let callback = cell(s.mem, state(s.mem, observer), CALLBACK);
            s.catch_at(THREW);
            s.call(callback, observer, &[entries, observer], GOT, RETURNED)
        }
        THREW => {
            let thrown = s.caught();
            s.run(web(s.interpreter.store).report, [thrown], GOT, RETURNED)
        }
        _ => {
            s.catch_no_more();
            s.run(web(s.interpreter.store).checkpoint, [], GOT, TURN)
        }
    }
}
