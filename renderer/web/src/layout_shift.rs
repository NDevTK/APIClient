//! Layout Instability: how much of the window was moved under the person's eyes from one frame to the next.
//!
//! Residual. Not covered: what an animation moves by another property than `transform`, which counts at the next change of the page; the
//! shadow of a box, for which the box is taken; one whose lines go down, where the way that lines go is not across; and what the page
//! scrolled itself to keep its place beside what the person scrolled. The next diffs build: the places with what is painted around a box,
//! from `renderer-paint`. Absence shows as: a card with a shadow that counts as less than in Chrome.

use crate::boxes::View;
use crate::geometry;
use crate::intersection::{Clips, Sides, common, sides};
use crate::member::{Built, does, thread, to_json};
use crate::performance;
use crate::platform;
use crate::timeline;
use crate::view;
use crate::vitals::{self, Kind, OWN};
use crate::window;
use renderer_css::style::Style;
use renderer_css::value::Item;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind as Node_, Tree, shadow};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Next, OWN as CELL, Step};
use renderer_js::map::Map;
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::store::Store;
use renderer_layout::place::Advances;
use renderer_layout::style::{Overflow, Position, word};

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
    if std::hint::black_box(true) {
        return false;
    }
    let of = mem.get(vitals::of(interpreter, mem));
    of.shifted != crate::largest_paint::count(interpreter, mem)
        && thread(interpreter).faces.is_some()
        && timeline::is_followed(interpreter, mem, "layout-shift")
}

/// Where a box or a text is, as numbers that stand in a row behind its node.
struct Place {
    node: Ref<Node>,
    /// The place of the box around it among all of a frame, or -1.
    around: f64,
    /// It is painted with that, so that the box around goes as far as it does; and along which axes it lets what is in it reach out.
    joins: bool,
    lets: [bool; 2],
    /// Whether it counts where it moves.
    counts: bool,
    /// The corner where its line begins, in the window, and on the page without what scrolls and without transforms.
    at: [f64; 2],
    rest: [f64; 2],
    /// The whole of it, and what the window and the boxes around leave of what is there.
    area: Sides,
    left: Sides,
}

/// How many cells one has, and where some of them are.
const CELLS: usize = 18;
const COUNTS: usize = 5;
const REST: usize = 8;
const AREA: usize = 10;

/// What a place has for `counts` once it was found to have moved.
const MOVES: f64 = 2.0;

impl Place {
    fn write(&self) -> [Value; CELLS] {
        let mut cells = [Value::object(self.node); CELLS];
        let is = |of: bool| f64::from(u8::from(of));
        let flags = [
            self.around,
            is(self.joins),
            is(self.lets[0]),
            is(self.lets[1]),
            is(self.counts),
        ];
        let numbers = flags.iter().chain(&self.at).chain(&self.rest);
        let numbers = numbers.chain(&self.area).chain(&self.left);
        for (cell, number) in cells[1..].iter_mut().zip(numbers) {
            *cell = Value::number(*number);
        }
        cells
    }

    fn read(mem: &Mem, all: Ref<Row>, place: usize) -> Place {
        let cells = *mem.get(all).cells;
        let cell = |i: usize| {
            let cell = cells.get(mem, (place * CELLS + i) as u32);
            cell.expect("each has all of its cells")
        };
        let number = |i: usize| cell(i).as_number().expect("a number");
        let sides = |i: usize| [i, i + 1, i + 2, i + 3].map(number);
        Place {
            node: node::of_value(cell(0)),
            around: number(1),
            joins: number(2) != 0.0,
            lets: [number(3) != 0.0, number(4) != 0.0],
            counts: number(COUNTS) != 0.0,
            at: [number(6), number(7)],
            rest: [number(REST), number(REST + 1)],
            area: sides(AREA),
            left: sides(AREA + 4),
        }
    }
}

/// Whether something of a box itself can be seen: Chrome 159 counts no other that has nothing in it.
fn is_decorated(style: &Style) -> bool {
    let is_clear = |name: &str| match style.named(name).items() {
        [Item::Color(color)] => color[3] == 0,
        _ => false,
    };
    let has_line = |name: &str| {
        let wide = style.named(name).number();
        wide.is_some_and(|(wide, _)| wide > 0.0)
    };
    let sides = [
        "border-top-width",
        "border-right-width",
        "border-bottom-width",
        "border-left-width",
    ];
    !is_clear("background-color")
        || ["background-image", "box-shadow"].map(|name| word(style, name)) != ["none"; 2]
        || sides.into_iter().any(has_line)
        || outlined(style) > 0.0
}

/// How far its outline goes around it.
fn outlined(style: &Style) -> f64 {
    let [wide, off] = ["outline-width", "outline-offset"].map(|name| {
        let of = style.named(name).number();
        of.map_or(0.0, |(of, _)| of)
    });
    match word(style, "outline-style") {
        "none" => 0.0,
        _ => (wide + off).max(0.0),
    }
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

/// The machine of a frame that compares each place with that of the frame before: it finds all places, then how far each box goes with what
/// is painted with it, from the last one on, and then what moved.
pub fn looks(s: &mut Step<'_, '_>) -> Next {
    /// The elements that are still to be looked at, the last one first, each with the place of the box around it.
    const WAITS: usize = CELL;
    /// What moved so far: a node and the sides of both parts by turns, and how far the farthest went.
    const MOVED: usize = CELL + 1;
    const FAR: usize = CELL + 2;
    /// The places of this frame by their nodes, those that the frame before had for the next one.
    const PLACES: usize = CELL + 3;
    /// Those of the first stage, a `Place` each, and up to where a stage is through with them.
    const ALL: usize = CELL + 4;
    const AT: usize = CELL + 5;
    const LOOKS: i32 = 1;
    const JOINS: i32 = 2;
    const COMPARES: i32 = 3;
    let document = window::document(s.interpreter, s.mem);
    let r = vitals::of(s.interpreter, s.mem);
    let store = s.interpreter.store;
    match s.stage() {
        0 => {
            need!(view::asked(s, document, |_| ()));
            let first = crate::node::document_element(s.mem, document).some();
            let first = first.map(|first| [Value::object(first), Value::int(-1)]);
            let waits = List::default().extend(s.mem, first.into_iter().flatten());
            for (cell, list) in [
                (WAITS, waits),
                (MOVED, List::default()),
                (ALL, List::default()),
            ] {
                let row = Row::value(Row::of(s.mem, list));
                s.set(cell, row);
            }
            s.set_number(FAR, 0.0);
            let places = Map::new(s.mem);
            s.set(PLACES, Value::handle::<{ tag::STATE }, _>(places));
            let count = crate::largest_paint::count(s.interpreter, s.mem);
            s.mem.edit(r).shifted = count;
            s.to(LOOKS)
        }
        LOOKS => {
            let (row, all) = (s.row(WAITS), s.row(ALL));
            let mut waits: Vec<Value> = s.mem.get(row).cells.iter(s.mem).collect();
            let first = s.mem.get(all).cells.len() as usize / CELLS;
            let mut looked = 0u64;
            let found = need!(view::asked_with_faces(s, document, |view, advances| {
                finds(store, view, advances, (&mut waits, first, &mut looked))
            }));
            s.work.charge(looked);
            let found = found.unwrap_or_default();
            for cell in found.iter().flat_map(Place::write) {
                Row::push(s.mem, all, cell);
            }
            let is_done = waits.is_empty();
            let waits = List::default().extend(s.mem, waits);
            s.mem.edit(row).cells = waits;
            if !is_done {
                return Next::More;
            }
            let count = s.mem.get(all).cells.len() as usize / CELLS;
            s.set_number(AT, count as f64);
            s.to(JOINS)
        }
        JOINS => {
            let (all, end) = (s.row(ALL), s.number(AT) as usize);
            let from = end.saturating_sub(PIECE);
            for at in (from..end).rev() {
                let own = Place::read(s.mem, all, at);
                if !own.joins || own.around < 0.0 {
                    continue;
                }
                let around = own.around as usize;
                let place = Place::read(s.mem, all, around);
                let mut area = place.area;
                for axis in (0..2).filter(|axis| place.lets[*axis]) {
                    area[axis] = area[axis].min(own.area[axis]);
                    area[axis + 2] = area[axis + 2].max(own.area[axis + 2]);
                }
                let cells = *s.mem.get(all).cells;
                for (side, v) in area.into_iter().enumerate() {
                    let at = (around * CELLS + AREA + side) as u32;
                    cells.set(s.mem, at, Value::number(v));
                }
            }
            s.work.charge((end - from) as u64);
            s.set_number(AT, from as f64);
            if from > 0 {
                return Next::More;
            }
            s.to(COMPARES)
        }
        COMPARES => {
            let (all, from) = (s.row(ALL), s.number(AT) as usize);
            let count = s.mem.get(all).cells.len() as usize / CELLS;
            let end = (from + PIECE).min(count);
            let places = s.at(PLACES).as_handle::<{ tag::STATE }, Map>();
            let places = places.expect("it was made first");
            let before = s.mem.get(r).places.some();
            for at in from..end {
                let place = Place::read(s.mem, all, at);
                if !place.counts {
                    continue;
                }
                let Some((now, by)) = compared(store, s.mem, (before, places), &place) else {
                    continue;
                };
                // From now on its cells say how it moved, and what is painted with it and moved as it did is in its area.
                let cells = *s.mem.get(all).cells;
                for (cell, v) in [(COUNTS, MOVES), (REST, by[0]), (REST + 1, by[1])] {
                    let cell = (at * CELLS + cell) as u32;
                    cells.set(s.mem, cell, Value::number(v));
                }
                if place.joins && place.around >= 0.0 {
                    let around = place.around as usize * CELLS;
                    let of = [COUNTS, REST, REST + 1].map(|cell| {
                        let v = cells.get(s.mem, (around + cell) as u32);
                        v.and_then(Value::as_number).expect("a number")
                    });
                    if of == [MOVES, by[0], by[1]] {
                        continue;
                    }
                }
                let far = by[0].abs().max(by[1].abs());
                let moved = s.row(MOVED);
                let parts = now.parts().concat().into_iter().map(Value::number);
                for v in [Value::object(now.node)].into_iter().chain(parts) {
                    Row::push(s.mem, moved, v);
                }
                let farthest = s.number(FAR).max(far);
                s.set_number(FAR, farthest);
            }
            s.work.charge((end - from) as u64);
            s.set_number(AT, end as f64);
            if end < count {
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
                let window = need!(view::asked(s, document, |view| {
                    view.window().size.map(|side| view.pixels(side))
                }));
                let window = window.expect("the document has a view");
                tells(s.interpreter, s.mem, (moved, far), window);
            }
            Next::Return(Value::UNDEFINED)
        }
        _ => unreachable!("the frame has three stages"),
    }
}

/// The places of the next elements that wait, of which the first has the number `first`.
fn finds(
    store: &Store,
    view: &View<'_>,
    advances: Advances<'_>,
    (waits, first, looked): (&mut Vec<Value>, usize, &mut u64),
) -> Vec<Place> {
    let (mem, mut clips) = (view.mem(), Clips::default());
    let (corner, resting) = (view.window().at, view.resting());
    let mut all: Vec<Place> = Vec::new();
    for _ in 0..PIECE {
        let (Some(around), Some(r)) = (waits.pop(), waits.pop().map(node::of_value)) else {
            break;
        };
        let around = around.as_number().expect("a place");
        *looked += 1;
        let style = view.style(r);
        let is_clear = style
            .named("opacity")
            .number()
            .is_some_and(|of| of.0 == 0.0);
        if word(&style, "display") == "none" || is_clear {
            continue;
        }
        let children: Vec<Ref<Node>> = shadow::flat_children(store, mem, r).collect();
        let is_seen = word(&style, "visibility") == "visible" && view.is_shown(r);
        let own = view.own(r);
        let mut place = around;
        if let Some(own) = &own {
            place = (first + all.len()) as f64;
            let rest = view.resting_rects(r).first().copied().unwrap_or_default();
            let rest = rest.map(|side| side / view.zoom());
            let rect = view.rect(r);
            // The corner that the line begins at.
            let begins = |of: [f64; 4]| match word(&style, "direction") == "rtl" {
                true => [of[0] + of[2], of[1]],
                false => [of[0], of[1]],
            };
            let is_apart = own.style.position != Position::Static
                || word(&style, "transform") != "none"
                || style.named("opacity").number().is_some_and(|of| of.0 < 1.0);
            let is_mere = children.is_empty() && !own.fragment.is_replaced;
            let out = outlined(&style);
            let [left, top, right, bottom] = sides(rect);
            all.push(Place {
                node: r,
                around,
                joins: !is_apart,
                lets: own.style.overflow.map(|of| of == Overflow::Visible),
                counts: is_seen
                    && own.style.position != Position::Sticky
                    && !(is_mere && !is_decorated(&style)),
                at: begins(rect),
                rest: begins(rest),
                area: [left - out, top - out, right + out, bottom + out],
                left: clips.left_around(view, r).unwrap_or_default(),
            });
        }
        let elements = children
            .iter()
            .rev()
            .filter(|r| mem.get(**r).is_a(Node_::Element));
        waits.extend(elements.flat_map(|r| [Value::object(*r), Value::number(place)]));
        for text in children
            .into_iter()
            .filter(|r| is_seen && mem.get(*r).is_a(Node_::Text))
        {
            let less = |rect: [f64; 4]| rect.map(|side| side / view.zoom());
            let whole = [0, u32::MAX];
            let at = view.laid().text_rects(text, whole, corner, advances);
            let Some(begins) = at.first().copied().map(less) else {
                continue;
            };
            let rest = resting.text_rects(text, whole, Default::default(), advances);
            let rest = rest.first().copied().map_or([0.0; 4], less);
            let around = crate::boxes::around(&at.into_iter().map(less).collect::<Vec<_>>());
            all.push(Place {
                node: text,
                around: place,
                joins: true,
                lets: [true; 2],
                counts: true,
                at: [begins[0], begins[1]],
                rest: [rest[0], rest[1]],
                area: sides(around),
                left: clips.left_in(view, r).unwrap_or_default(),
            });
        }
    }
    all
}

/// §2.2: what moved of a place since the frame before, whose places are `before`, and by how much. It is kept in `places` for the next one.
fn compared(
    store: &Store,
    mem: &mut Mem,
    (before, places): (Option<Ref<Map>>, Ref<Map>),
    place: &Place,
) -> Option<(Moved, [f64; 2])> {
    let key = Value::object(place.node);
    let was = before.and_then(|before| Map::get(store, mem, before, key));
    let cells = [place.at, place.rest].concat().into_iter();
    let numbers: Vec<f64> = cells.chain(place.area).collect();
    let old: Option<Vec<f64>> = was.map(|was| {
        let cells = mem.get(Row::at(was.value)).cells.iter(mem);
        cells.map(|v| v.as_number().expect("a number")).collect()
    });
    // One that stays keeps its row.
    let kept = match (&old, was) {
        (Some(old), Some(was)) if *old == numbers => was.value,
        _ => {
            let cells = numbers.iter().copied().map(Value::number);
            let cells = List::default().extend(mem, cells);
            Row::value(Row::of(mem, cells))
        }
    };
    Map::add(store, mem, places, key, kept, Value::HOLE);
    let old = old?;
    let by = |from: usize| [0, 1].map(|axis| numbers[from + axis] - old[from + axis]);
    let far = |[x, y]: [f64; 2]| x.abs().max(y.abs());
    let (seen, own) = (by(0), by(2));
    if far(seen) < LEAST || far(own) < LEAST {
        return None;
    }
    // Where it would have been by what scrolled alone, cut as it is now.
    let scrolled = [seen[0] - own[0], seen[1] - own[1]];
    let was = [0, 1, 2, 3].map(|side| old[4 + side] + scrolled[side % 2]);
    let cut = |of: Sides| common(place.left, of);
    let now = Moved {
        node: place.node,
        was: cut(was),
        now: cut(place.area),
    };
    // One that comes into the window or goes out of it along its lines is a slide.
    let is_out = [now.was, now.now].map(is_empty);
    let is_slide = is_out != [false; 2] && own[1].abs() < LEAST;
    match is_out == [true; 2] || is_slide {
        true => None,
        false => Some((now, own)),
    }
}

/// §5.2 "report the layout shift sources": five at the most, none within another.
fn sources(moved: &[Moved]) -> Vec<&Moved> {
    const MOST: usize = 5;
    let mut all: Vec<&Moved> = Vec::new();
    for new in moved {
        if let Some(old) = all.iter_mut().find(|old| old.is_within(new)) {
            *old = new;
        } else if all.iter().any(|old| new.is_within(old)) {
            continue;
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
    // In whole pixels, as Chrome 159 counts them.
    let parts = moved
        .iter()
        .flat_map(Moved::parts)
        .filter(|of| !is_empty(*of));
    let parts: Vec<Sides> = parts.map(|of| of.map(f64::round)).collect();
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
