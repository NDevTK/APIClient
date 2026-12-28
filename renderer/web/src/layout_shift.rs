//! Layout Instability: how much of the window was moved under the person's eyes from one frame to the next.
//!
//! Residual. Not covered: §2.2 "inline clip crosser". The next diff builds: the way that a text goes on beside its place. Absence shows as: a
//! carousel whose slides count as shifts while they come into view.

use crate::geometry;
use crate::intersection::{Clips, Sides, common, sides};
use crate::member::{Built, does, thread, to_json};
use crate::performance;
use crate::platform;
use crate::timeline;
use crate::view;
use crate::vitals::{self, Kind, OWN};
use crate::window;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind as Node_, Tree, shadow};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Next, OWN as CELL, Step};
use renderer_js::map::Map;
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row};
use renderer_layout::style::word;

/// How many elements are looked at in one step.
const PIECE: usize = 32;

/// §2.1 "number of pixels to significance", and §5.1's half a second.
const LEAST: f64 = 3.0;
const RECENT: f64 = 500.0;

/// The cells of an entry of its own.
const VALUE: u32 = OWN;
const RECENTLY: u32 = OWN + 1;
const LAST: u32 = OWN + 2;
const SOURCES: u32 = OWN + 3;

/// Whether the next frame may have something elsewhere, and someone hears of it.
pub fn waits(interpreter: &mut Interpreter<'_>, mem: &Mem) -> bool {
    let of = mem.get(vitals::of(interpreter, mem));
    of.shifted != crate::largest_paint::count(interpreter, mem)
        && thread(interpreter).faces.is_some()
        && timeline::is_followed(interpreter, mem, "layout-shift")
}

/// Where a box or a text is.
struct Place {
    node: Ref<Node>,
    /// Its corner in the window, and on the page without what scrolls and without transforms.
    at: [f64; 2],
    rest: [f64; 2],
    /// The whole of it, and what the window and the boxes around leave of what is there.
    area: Sides,
    left: Sides,
}

fn is_empty(of: Sides) -> bool {
    of[2] <= of[0] || of[3] <= of[1]
}

fn is_in(inner: Sides, outer: Sides) -> bool {
    inner[0] >= outer[0] && inner[1] >= outer[1] && inner[2] <= outer[2] && inner[3] <= outer[3]
}

/// What moved: a node, where it was seen and where it is.
struct Moved {
    node: Ref<Node>,
    was: Sides,
    now: Sides,
}

impl Moved {
    /// §2.3 "node impact region".
    fn parts(&self) -> [Sides; 2] {
        [self.was, self.now]
    }

    /// As Chrome 159 has it: each part in that part, and one of which nothing was seen in none.
    fn is_within(&self, other: &Moved) -> bool {
        let parts = self.parts().into_iter().zip(other.parts());
        { parts }.all(|(own, whole)| match is_empty(own) {
            true => is_empty(whole),
            false => is_in(own, whole),
        })
    }

    fn area(&self) -> f64 {
        union(&self.parts())
    }
}

/// How many pixels these cover together.
fn union(all: &[Sides]) -> f64 {
    let mut edges: Vec<f64> = all.iter().flat_map(|of| [of[0], of[2]]).collect();
    edges.sort_by(f64::total_cmp);
    edges.dedup();
    let columns = edges.windows(2).map(|column| {
        let within = all
            .iter()
            .filter(|of| of[0] <= column[0] && of[2] >= column[1]);
        let mut spans: Vec<[f64; 2]> = within.map(|of| [of[1], of[3]]).collect();
        spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let (mut high, mut end) = (0.0, f64::NEG_INFINITY);
        for [from, to] in spans {
            high += (to - from.max(end)).max(0.0);
            end = end.max(to);
        }
        high * (column[1] - column[0])
    });
    columns.sum()
}

/// The machine of a frame that compares each place with that of the frame before.
pub fn looks(s: &mut Step<'_, '_>) -> Next {
    /// The elements that are still to be looked at, the last one first.
    const WAITS: usize = CELL;
    /// What moved so far: a node and the sides of both parts by turns, and how far the farthest went.
    const MOVED: usize = CELL + 1;
    const FAR: usize = CELL + 2;
    /// The places of this frame, and whether there was one before.
    const PLACES: usize = CELL + 3;
    let document = window::document(s.interpreter, s.mem);
    let r = vitals::of(s.interpreter, s.mem);
    if s.stage() == 0 {
        need!(view::asked(s, document, |_| ()));
        let first = crate::node::document_element(s.mem, document).some();
        let waits = List::default().extend(s.mem, first.map(Value::object));
        let waits = Row::value(Row::of(s.mem, waits));
        s.set(WAITS, waits);
        let none = Row::value(Row::of(s.mem, List::default()));
        s.set(MOVED, none);
        s.set_number(FAR, 0.0);
        let places = Map::new(s.mem);
        s.set(
            PLACES,
            Value::handle::<{ renderer_js::object::tag::STATE }, _>(places),
        );
        let count = crate::largest_paint::count(s.interpreter, s.mem);
        s.mem.edit(r).shifted = count;
        return s.to(1);
    }
    let row = s.row(WAITS);
    let mut waits: Vec<Value> = s.mem.get(row).cells.iter(s.mem).collect();
    let store = s.interpreter.store;
    let mut looked = 0;
    let mut window = [1.0; 2];
    let found = need!(view::asked_with_faces(s, document, |view, advances| {
        let (mem, mut clips) = (view.mem(), Clips::default());
        let (corner, resting) = (view.window().at, view.resting());
        window = view.window().size.map(|side| view.pixels(side));
        let mut all = Vec::new();
        for _ in 0..PIECE {
            let Some(r) = waits.pop().map(node::of_value) else {
                break;
            };
            looked += 1;
            let style = view.style(r);
            let is_clear = style
                .named("opacity")
                .number()
                .is_some_and(|of| of.0 == 0.0);
            if word(&style, "display") == "none" || is_clear {
                continue;
            }
            let children: Vec<Ref<Node>> = shadow::flat_children(store, mem, r).collect();
            let elements = children
                .iter()
                .rev()
                .filter(|r| mem.get(**r).is_a(Node_::Element));
            waits.extend(elements.map(|r| Value::object(*r)));
            if word(&style, "visibility") != "visible" || !view.is_shown(r) {
                continue;
            }
            if view.own(r).is_some() {
                let first = view.resting_rects(r).first().copied().unwrap_or_default();
                let rect = view.rect(r);
                let left = clips.left_around(view, r).unwrap_or_default();
                all.push(Place {
                    node: r,
                    at: [rect[0], rect[1]],
                    rest: [first[0], first[1]].map(|side| side / view.zoom()),
                    area: sides(rect),
                    left,
                });
            }
            for text in children
                .into_iter()
                .filter(|r| mem.get(*r).is_a(Node_::Text))
            {
                let less = |rect: [f64; 4]| rect.map(|side| side / view.zoom());
                let at = view
                    .laid()
                    .text_rects(text, [0, u32::MAX], corner, advances);
                let Some(first) = at.first().copied().map(less) else {
                    continue;
                };
                let zero = Default::default();
                let rest = resting.text_rects(text, [0, u32::MAX], zero, advances);
                let rest = rest.first().copied().map_or([0.0; 4], less);
                let around = crate::boxes::around(&at.into_iter().map(less).collect::<Vec<_>>());
                let left = clips.left_in(view, r).unwrap_or_default();
                all.push(Place {
                    node: text,
                    at: [first[0], first[1]],
                    rest: [rest[0], rest[1]],
                    area: sides(around),
                    left,
                });
            }
        }
        all
    }));
    s.work.charge(looked);
    let places = s
        .at(PLACES)
        .as_handle::<{ renderer_js::object::tag::STATE }, Map>();
    let places = places.expect("it was made first");
    let before = s.mem.get(r).places.some();
    for place in found.unwrap_or_default() {
        let key = Value::object(place.node);
        let was = before.and_then(|before| Map::get(store, s.mem, before, key));
        let cells = [place.at, place.rest]
            .concat()
            .into_iter()
            .chain(place.area);
        let numbers: Vec<f64> = cells.collect();
        let was_numbers: Option<Vec<f64>> = was.map(|was| {
            let cells = s.mem.get(Row::at(was.value)).cells.iter(s.mem);
            cells.map(|v| v.as_number().expect("a number")).collect()
        });
        // One that stays keeps its row.
        let kept = match (&was_numbers, was) {
            (Some(old), Some(was)) if *old == numbers => was.value,
            _ => {
                let cells =
                    List::default().extend(s.mem, numbers.iter().copied().map(Value::number));
                Row::value(Row::of(s.mem, cells))
            }
        };
        Map::add(store, s.mem, places, key, kept, Value::HOLE);
        let Some(old) = was_numbers else {
            continue;
        };
        let far = |from: usize| {
            let by = [0, 1].map(|axis| (numbers[from + axis] - old[from + axis]).abs());
            by[0].max(by[1])
        };
        // Chrome 159 has what was seen cut as it would be now.
        let seen = |of: Sides| common(place.left, of).map(f64::round);
        let now = Moved {
            node: place.node,
            was: seen([old[4], old[5], old[6], old[7]]),
            now: seen(place.area),
        };
        if far(0) < LEAST || far(2) < LEAST || is_empty(now.was) && is_empty(now.now) {
            continue;
        }
        let moved = s.row(MOVED);
        for v in [key]
            .into_iter()
            .chain(now.parts().concat().into_iter().map(Value::number))
        {
            Row::push(s.mem, moved, v);
        }
        let farthest = s.number(FAR).max(far(0));
        s.set_number(FAR, farthest);
    }
    if !waits.is_empty() {
        let waits = List::default().extend(s.mem, waits);
        s.mem.edit(row).cells = waits;
        return Next::More;
    }
    s.mem.edit(r).places = places;
    let moved: Vec<Value> = s.mem.get(s.row(MOVED)).cells.iter(s.mem).collect();
    let moved = moved.chunks(9).map(|cells| {
        let number = |i: usize| cells[i].as_number().expect("a number");
        Moved {
            node: node::of_value(cells[0]),
            was: [1, 2, 3, 4].map(number),
            now: [5, 6, 7, 8].map(number),
        }
    });
    let moved: Vec<Moved> = moved.collect();
    if !moved.is_empty() {
        let far = s.number(FAR);
        tells(s.interpreter, s.mem, (moved, far), window);
    }
    Next::Return(Value::UNDEFINED)
}

/// §5.2 "report the layout shift sources": five at the most, none within another.
fn sources(moved: &[Moved]) -> Vec<&Moved> {
    const MOST: usize = 5;
    let mut all: Vec<&Moved> = Vec::new();
    for new in moved {
        if all.iter().any(|old| new.is_within(old)) {
            continue;
        }
        if let Some(old) = all.iter_mut().find(|old| old.is_within(new)) {
            *old = new;
        } else if all.len() < MOST {
            all.push(new);
        } else {
            let least = all.iter_mut().min_by(|a, b| a.area().total_cmp(&b.area()));
            let least = least.expect("there are five");
            if new.area() > least.area() {
                *least = new;
            }
        }
    }
    all.sort_by(|a, b| b.area().total_cmp(&a.area()));
    all
}

/// §5.1 "report the layout shift", of a frame in which something moved.
fn tells(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (moved, far): (Vec<Moved>, f64),
    window: [f64; 2],
) {
    let parts: Vec<Sides> = moved.iter().flat_map(Moved::parts).collect();
    let parts: Vec<Sides> = parts.into_iter().filter(|of| !is_empty(*of)).collect();
    let impact = union(&parts) / (window[0] * window[1]);
    let value = impact * (far / window[0].max(window[1])).min(1.0);
    if value == 0.0 {
        return;
    }
    let mut rows = Vec::new();
    for source in sources(&moved) {
        let rects = [source.was, source.now].map(|of| {
            let rect = match is_empty(of) {
                true => [0.0; 4],
                false => [of[0], of[1], of[2] - of[0], of[3] - of[1]],
            };
            geometry::make(interpreter, mem, Home::DOMRectReadOnly, rect)
        });
        let cells = [Value::object(source.node), rects[0], rects[1]];
        let cells = List::default().extend(mem, cells);
        let state = Row::value(Row::of(mem, cells));
        let made = platform::make(interpreter, mem, Home::LayoutShiftAttribution, state);
        rows.push(Value::object(made));
    }
    let all = List::default().extend(mem, rows);
    let all = interpreter.array(mem, all);
    interpreter.restrict(mem, all.as_object().expect("an array"), true);
    let last = mem.get(vitals::of(interpreter, mem)).last_input;
    let now = performance::now(interpreter, mem);
    let is_recent = last != 0.0 && now - last < RECENT;
    let own = [
        Value::number(value),
        Value::boolean(is_recent),
        Value::number(last),
        all,
    ];
    let of = (Home::LayoutShift, "layout-shift");
    let entry = vitals::entry((interpreter, mem), of, ("", now, 0.0), &own);
    vitals::tells(interpreter, mem, Kind::Shift, entry);
}

fn part(call: &Call<'_, '_>, i: u32) -> Value {
    let cells = vitals::cells(call.mem, call.this);
    cells.get(call.mem, i).expect("each part of it")
}

pub const ENTRY: &[Built] = &[
    does("value", |call| Ok(part(call, VALUE))),
    does("hadRecentInput", |call| Ok(part(call, RECENTLY))),
    does("lastInputTime", |call| Ok(part(call, LAST))),
    does("sources", |call| Ok(part(call, SOURCES))),
    does("toJSON", to_json),
];

pub const SOURCE: &[Built] = &[
    does("node", |call| Ok(vitals::exposed(call.mem, part(call, 0)))),
    does("previousRect", |call| Ok(part(call, 1))),
    does("currentRect", |call| Ok(part(call, 2))),
];
