//! resize-observer-1 §2 Resize Observer API and §3 Processing Model.
//!
//! Residual. Not covered: the bounding boxes of what is drawn in an svg element, which has no box here and so no size. The next diff
//! builds: the geometry of SVG. Absence shows as: a chart that watches its own `g` never draws.

use crate::boxes::{self, Rect, View, client_size};
use crate::given::Given;
use crate::member::{Built, NEW, does, thread, web};
use crate::rendering;
use crate::watched::{self, Watched};
use crate::{event, geometry, platform};
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, Tree};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::realm::Intrinsic;
use renderer_js::{need, text};
use renderer_layout::unit::LayoutUnit;

/// The cells of an observer's `Row`: its callback, and its observations, which are `Watched`, and its number: see `watched::number`.
const CALLBACK: u32 = 0;
const TARGETS: u32 = 1;
const NUMBER: u32 = 2;

/// Those of an observation's: the element, which of `BOXES`, the size that was told last, and whether it is among the active ones.
const TARGET: u32 = 0;
const BOX: u32 = 1;
const INLINE: u32 = 2;
const BLOCK: u32 = 3;
const IS_ACTIVE: u32 = 4;

const BOXES: [&str; 3] = ["border-box", "content-box", "device-pixel-content-box"];

fn cell(mem: &Mem, row: Value, i: u32) -> Value {
    let cells = *mem.get(Row::at(row)).cells;
    cells.get(mem, i).expect("each of its cells")
}

fn set(mem: &mut Mem, row: Value, i: u32, v: Value) {
    mem.get(Row::at(row)).cells.set(mem, i, v);
}

fn row<const N: usize>(mem: &mut Mem, cells: [Value; N]) -> Value {
    let cells = List::default().extend(mem, cells);
    Row::value(Row::of(mem, cells))
}

/// The observations of an observer.
fn targets(mem: &Mem, observer: Value) -> Watched {
    let state = platform::state(mem, observer.as_object().expect("an observer"));
    Watched::at(cell(mem, state, TARGETS))
}

/// Notes that the observations of an observer are others. One without any is watched for no longer.
fn watch(interpreter: &mut Interpreter<'_>, mem: &mut Mem, observer: Value) {
    thread(interpreter).sized.clear();
    let (r, targets) = (rendering::of(interpreter, mem), targets(mem, observer));
    let watches = !targets.is_empty(mem);
    let state = platform::state(mem, observer.as_object().expect("an observer"));
    let number = cell(mem, state, NUMBER);
    let all_of = watched::note(mem, mem.get(r).sizes, (observer, number), watches);
    mem.edit(r).sizes = all_of;
}

pub const OBSERVER: &[Built] = &[
    does(NEW, |call| {
        let (callback, none) = (call.given(0), Watched::new(call.mem).value());
        let number = watched::number(call.interpreter, call.mem);
        let state = row(call.mem, [callback, none, number]);
        let r = platform::make(call.interpreter, call.mem, Home::ResizeObserver, state);
        platform::made(call, r)
    }),
    does("observe", observe),
    does("unobserve", |call| {
        let (observer, target) = (call.this, call.given(0));
        if targets(call.mem, observer).remove(call.mem, target) {
            watch(call.interpreter, call.mem, observer);
        }
        Ok(Value::UNDEFINED)
    }),
    does("disconnect", |call| {
        targets(call.mem, call.this).clear(call.mem);
        watch(call.interpreter, call.mem, call.this);
        Ok(Value::UNDEFINED)
    }),
];

/// §2.1 observe(). In Chrome 159 one that is observed by the same box stays as it is, and is not told of again.
fn observe(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let name = text::whole(call.interpreter.store, call.mem, call.given_field(1, 0)).to_string();
    let of = BOXES.iter().position(|of| *of == name);
    let of = Value::int(of.expect("a value of the enumeration") as i32);
    let (target, targets) = (call.given(0), targets(call.mem, call.this));
    if let Some(held) = targets.get(call.mem, target) {
        if cell(call.mem, held, BOX) == of {
            return Ok(Value::UNDEFINED);
        }
        targets.remove(call.mem, target);
    }
    let never = Value::int(-1);
    let new = row(call.mem, [target, of, never, never, Value::FALSE]);
    targets.add(call.mem, target, new);
    watch(call.interpreter, call.mem, call.this);
    rendering::ask(call.interpreter, call.mem);
    Ok(Value::UNDEFINED)
}

/// §3.4.8 "calculate box size" for each of `BOXES`, and §3.3.1 "content rect".
#[derive(Clone, Copy, Default)]
struct Sizes {
    of: [[f64; 2]; 3],
    rect: Rect,
}

fn sizes(view: &View<'_>, r: Ref<Node>) -> Sizes {
    // What lies in lines has none of these.
    let Some(own) = view.own(r) else {
        return Sizes::default();
    };
    let (inner, [top, right, bottom, left]) = (client_size(&own), own.fragment.padding);
    let content = [inner[0] - left - right, inner[1] - top - bottom].map(|side| side.or_zero());
    let is_down = renderer_layout::style::word(&view.style(r), "writing-mode") != "horizontal-tb";
    // ResizeObserverUtilities: in the 64 parts of a pixel that a layout has.
    let pixels = |side| LayoutUnit::of(view.own_pixels(r, side) as f32).pixels();
    // `device-pixel-content-box` is what a content box in the corner of the element would fill on the screen.
    let corner = view.resting_rects(r).first().copied().unwrap_or_default();
    let on_screen = [0, 1].map(|axis: usize| {
        let from = LayoutUnit::of(corner[axis] as f32);
        ((from + content[axis]).round() - from.round()).pixels()
    });
    let of = [own.area[1].map(pixels), content.map(pixels), on_screen];
    Sizes {
        of: of.map(|[width, height]| match is_down {
            true => [height, width],
            false => [width, height],
        }),
        rect: [left, top, content[0], content[1]].map(pixels),
    }
}

/// §3.4.7 "calculate depth for node".
fn depth(mem: &Mem, r: Ref<Node>) -> u32 {
    let above = |r: &Ref<Node>| mem.get(*r).parent().some();
    let around = std::iter::successors(Some(r), above);
    around.filter(|r| mem.get(*r).is_a(Kind::Element)).count() as u32
}

/// What a frame does for observers: §3.4.1 "gather" and §3.4.5 "broadcast", for ever deeper elements, until none is left.
pub fn resized(s: &mut Step<'_, '_>) -> Next {
    /// How deep the elements are that were told of last, the observers and how many had their turn, and what a call gave.
    const DEPTH: usize = OWN;
    const ALL: usize = OWN + 1;
    const DONE: usize = OWN + 2;
    const GOT: usize = OWN + 3;
    const GATHERS: i32 = 1;
    const TURN: i32 = 2;
    const THREW: i32 = 3;
    const RETURNED: i32 = 4;
    match s.stage() {
        0 => {
            s.set_number(DEPTH, 0.0);
            s.to(GATHERS)
        }
        GATHERS => {
            let styled = need!(boxes::ready(s));
            let this = styled.boxes.this();
            let of = thread(s.interpreter);
            // The one path of a visit goes on by the same boxes, and all were told of what they are in these.
            if of.has_person && of.sized.iter().any(|known| known.ptr_eq(&this)) {
                return Next::Return(Value::UNDEFINED);
            }
            let all_of = s.mem.get(rendering::of(s.interpreter, s.mem)).sizes;
            let observers = watched::observers(s.mem, all_of);
            let (zc, mut zn) = (renderer_base::zz::cpu(), 0);
            let observations: Vec<Value> = observers
                .iter()
                .flat_map(|of| targets(s.mem, *of).all(s.mem))
                .collect();
            let now: Vec<Sizes> = boxes::view(s.interpreter, s.mem, &styled, |view| {
                let size = |of: &Value| {
                    let r = node::of_value(cell(s.mem, *of, TARGET));
                    view.as_ref()
                        .map_or_else(Sizes::default, |view| sizes(view, r))
                };
                observations.iter().map(size).collect()
            });
            let least = s.number(DEPTH) as u32;
            let (mut shallowest, mut is_skipped) = (u32::MAX, false);
            for (of, now) in observations.into_iter().zip(now) {
                let number = |i| cell(s.mem, of, i).as_number().expect("a number");
                let now = now.of[number(BOX) as usize];
                let is_changed = now != [number(INLINE), number(BLOCK)];
                let depth = depth(s.mem, node::of_value(cell(s.mem, of, TARGET)));
                let is_active = is_changed && depth > least;
                is_skipped |= is_changed && !is_active;
                if is_active {
                    shallowest = shallowest.min(depth);
                }
                zn += 1;
                set(s.mem, of, IS_ACTIVE, Value::boolean(is_active));
            }
            renderer_base::zz::say(&format!(
                "Q at {:.0} ms {:.2} observations {}",
                renderer_base::zz::now(),
                renderer_base::zz::cpu() - zc,
                zn
            ));
            if shallowest == u32::MAX {
                return match is_skipped {
                    true => undelivered(s),
                    false => {
                        let sized = &mut thread(s.interpreter).sized;
                        sized.retain(|of| of.strong_count() > 0);
                        sized.push(this);
                        Next::Return(Value::UNDEFINED)
                    }
                };
            }
            s.set_number(DEPTH, f64::from(shallowest));
            let observers = List::default().extend(s.mem, observers);
            let observers = Row::value(Row::of(s.mem, observers));
            s.set(ALL, observers);
            s.set_number(DONE, 0.0);
            s.to(TURN)
        }
        TURN => {
            s.catch_no_more();
            let (list, done) = (*s.mem.get(s.row(ALL)).cells, s.number(DONE));
            let Some(observer) = list.get(s.mem, done as u32) else {
                return s.to(GATHERS);
            };
            let is_active = |of: &Value| cell(s.mem, *of, IS_ACTIVE) == Value::TRUE;
            let active: Vec<Value> = { targets(s.mem, observer).all(s.mem).into_iter() }
                .filter(is_active)
                .collect();
            if active.is_empty() {
                s.set_number(DONE, done + 1.0);
                return Next::More;
            }
            // A callback before this one may have changed the document.
            let styled = need!(boxes::ready(s));
            s.set_number(DONE, done + 1.0);
            let mut entries = Vec::new();
            for of in active {
                set(s.mem, of, IS_ACTIVE, Value::FALSE);
                let r = node::of_value(cell(s.mem, of, TARGET));
                let now = boxes::view(s.interpreter, s.mem, &styled, |view| {
                    view.map_or_else(Sizes::default, |view| sizes(&view, r))
                });
                let told = cell(s.mem, of, BOX).as_int().expect("a number") as usize;
                set(s.mem, of, INLINE, Value::number(now.of[told][0]));
                set(s.mem, of, BLOCK, Value::number(now.of[told][1]));
                entries.push(entry(s.interpreter, s.mem, r, now));
            }
            let entries = List::default().extend(s.mem, entries);
            let entries = s.interpreter.array(s.mem, entries);
            let state = platform::state(s.mem, observer.as_object().expect("an observer"));
            let callback = cell(s.mem, state, CALLBACK);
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

/// §3.4.6 "deliver resize loop error notification". The next frame tells of what is left.
fn undelivered(s: &mut Step<'_, '_>) -> Next {
    rendering::ask(s.interpreter, s.mem);
    let message = "ResizeObserver loop completed with undelivered notifications.";
    let given = [
        ("message", text::of_str(s.mem, message)),
        ("error", Value::NULL),
    ];
    let flags = event::flag::CANCELABLE;
    let new = event::create(
        s.interpreter,
        s.mem,
        Home::ErrorEvent,
        "error",
        flags,
        &given,
    );
    let global = Value::object(s.interpreter.intrinsic(s.mem, Intrinsic::Global));
    let outside = Value::int(crate::target::OUTSIDE);
    s.run_last(
        web(s.interpreter.store).dispatch,
        [Value::object(new), global, outside],
    )
}

/// §3.4.4 "create and populate a ResizeObserverEntry", whose members lie as `ENTRY` has them.
fn entry(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, now: Sizes) -> Value {
    let rect = geometry::make(interpreter, mem, Home::DOMRectReadOnly, now.rect);
    let [border, content, device] = now.of.map(|size| {
        let size = row(mem, size.map(Value::number));
        let size = platform::make(interpreter, mem, Home::ResizeObserverSize, size);
        let list = List::default().push(mem, Value::object(size));
        let list = interpreter.array(mem, list);
        interpreter.restrict(mem, list.as_object().expect("an array"), true);
        list
    });
    let state = row(mem, [Value::object(r), rect, border, content, device]);
    Value::object(platform::make(
        interpreter,
        mem,
        Home::ResizeObserverEntry,
        state,
    ))
}

fn part<const PART: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let state = platform::state(call.mem, call.this_node());
    Ok(cell(call.mem, state, PART))
}

pub const ENTRY: &[Built] = &[
    does("target", part::<0>),
    does("contentRect", part::<1>),
    does("borderBoxSize", part::<2>),
    does("contentBoxSize", part::<3>),
    does("devicePixelContentBoxSize", part::<4>),
];

pub const SIZE: &[Built] = &[does("inlineSize", part::<0>), does("blockSize", part::<1>)];
