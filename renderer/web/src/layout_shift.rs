//! Layout Instability: how much of the window was moved under the person's eyes from one frame to the next.
//!
//! Residual. Not covered: what an animation moves by another property than `transform`, which counts at the next change of the page; the
//! shadow of a box, for which the box is taken; one whose lines go down, where the way that lines go is not across; what is in a box that sticks;
//! and what a box, or the page for the person, scrolled itself to keep its place. The next diffs build: the places with what is painted around
//! a box, from `renderer-paint`. Absence shows as: a card with a shadow that counts as less than in Chrome.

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
use renderer_base::hash::Seeded;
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
use renderer_js::object::{ObjectValue, Row};
use renderer_js::store::Store;
use renderer_layout::fresh;
use renderer_layout::place::{Advances, Own};
use renderer_layout::style::{Position, word};
use std::collections::HashSet;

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
    /// It is painted with the box around it, so that this goes as far as it does.
    joins: bool,
    is_fixed: bool,
    /// The corner where its line begins, in the window, and on the page without what scrolls and without transforms.
    at: [f64; 2],
    rest: [f64; 2],
    /// The whole of it, and what the window and the boxes around leave of what is there.
    area: Sides,
    left: Sides,
}

/// An element that is another than in the frame before: its box and its texts, and what else has its place in that box.
struct Looked {
    own: Option<Place>,
    texts: Vec<(Ref<Node>, Option<Place>)>,
    placed: Vec<Ref<Node>>,
}

/// What a frame finds of an element: see `Fresh`.
#[derive(Clone, Copy)]
struct Of {
    r: Ref<Node>,
    around: Option<u32>,
    sticks: bool,
    is_fixed: bool,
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

/// The machine of a frame that compares each place with that of the frame before, of the elements that the frame changed.
pub fn looks(s: &mut Step<'_, '_>) -> Next {
    /// Those elements, four cells each, each behind the one around it, and how many had their turn.
    const FRESH: usize = CELL;
    const AT: usize = CELL + 1;
    /// How far each of them moved, two cells, or holes.
    const BY: usize = CELL + 2;
    /// What moved so far: a node and the sides of both parts by turns, and how far the farthest went.
    const MOVED: usize = CELL + 3;
    const FAR: usize = CELL + 4;
    /// The nodes that have their place no more in the box that they had it in.
    const LEFT: usize = CELL + 5;
    const LOOKS: i32 = 1;
    const ENDS: i32 = 2;
    let document = window::document(s.interpreter, s.mem);
    let r = vitals::of(s.interpreter, s.mem);
    let store = s.interpreter.store;
    match s.stage() {
        0 => {
            need!(view::asked(s, document, |_| ()));
            let name = s.mem.get(r).names[1];
            let mut before = thread(s.interpreter).looks.take(name);
            let found = need!(view::asked(s, document, |view| {
                before.fresh(view.laid(), false)
            }));
            let looks = &mut thread(s.interpreter).looks;
            let found = found.unwrap_or_default();
            looks.came_to += found.len();
            let name = looks.keep(before);
            let count = crate::largest_paint::count(s.interpreter, s.mem);
            if s.mem.get(r).places.is_none() {
                let places = Map::new(s.mem);
                s.mem.edit(r).places = places;
            }
            let own = s.mem.edit(r);
            (own.shifted, own.names[1]) = (count, name);
            let cells = found.into_iter().flat_map(|of| {
                let around = of.around.map_or(Value::HOLE, |at| Value::number(at.into()));
                [
                    Value::object(of.of),
                    around,
                    Value::boolean(of.sticks),
                    Value::boolean(of.is_fixed),
                ]
            });
            let fresh = List::default().extend(s.mem, cells);
            let fresh = Row::value(Row::of(s.mem, fresh));
            s.set(FRESH, fresh);
            for cell in [BY, MOVED, LEFT] {
                let row = Row::value(Row::of(s.mem, List::default()));
                s.set(cell, row);
            }
            s.set_number(AT, 0.0);
            s.set_number(FAR, 0.0);
            s.to(LOOKS)
        }
        LOOKS => {
            let (fresh, from) = (*s.mem.get(s.row(FRESH)).cells, s.number(AT) as usize);
            let cell = |mem: &Mem, i: usize| fresh.get(mem, i as u32).expect("each has its cells");
            let end = (from + PIECE).min(fresh.len() as usize / 4);
            let all = (from..end).map(|at| Of {
                r: node::of_value(cell(s.mem, at * 4)),
                around: cell(s.mem, at * 4 + 1).as_number().map(|at| at as u32),
                sticks: cell(s.mem, at * 4 + 2) == Value::TRUE,
                is_fixed: cell(s.mem, at * 4 + 3) == Value::TRUE,
            });
            let all: Vec<Of> = all.collect();
            let found = need!(view::asked_with_faces(s, document, |view, advances| {
                let mut clips = Clips::default();
                let one = |of: &Of| looked(store, view, (&mut clips, &mut *advances), of);
                let found: Vec<Looked> = all.iter().map(one).collect();
                let at = view.window().at.map(|side| view.pixels(side));
                (found, at)
            }));
            let (found, scrolled) = found.unwrap_or_default();
            let was = s.mem.get(r).scrolled;
            let by = [0, 1].map(|axis: usize| scrolled[axis] - was[axis]);
            let mut cost = 0;
            for (of, looked) in all.iter().zip(found) {
                let before = *s.mem.get(s.row(BY)).cells;
                let around = of.around.and_then(|at| {
                    let [across, down] = [0, 1].map(|axis| before.get(s.mem, at * 2 + axis));
                    Some([across?.as_number()?, down?.as_number()?])
                });
                let places = s.mem.get(r).places;
                let mut moves = |s: &mut Step<'_, '_>, (node, place), around| {
                    let (moved, is_other) = compared(store, s.mem, (places, by), (node, place));
                    cost += u64::from(is_other);
                    let (moved, by) = moved?;
                    let place: &Place = place.expect("it moved");
                    // What is painted with the box around it and moved as that did is in its area.
                    if !(place.joins && around == Some(by)) {
                        let far = by[0].abs().max(by[1].abs()).max(s.number(FAR));
                        s.set_number(FAR, far);
                        let row = s.row(MOVED);
                        let parts = moved.parts().concat().into_iter().map(Value::number);
                        for v in [Value::object(moved.node)].into_iter().chain(parts) {
                            Row::push(s.mem, row, v);
                        }
                    }
                    Some(by)
                };
                let own = moves(s, (of.r, looked.own.as_ref()), around);
                for (text, place) in &looked.texts {
                    moves(s, (*text, place.as_ref()), own);
                }
                let row = s.row(BY);
                for of in own.map_or([Value::HOLE; 2], |by| by.map(Value::number)) {
                    Row::push(s.mem, row, of);
                }
                let left = leaves(store, s.mem, (places, of.r), &looked.placed);
                let row = s.row(LEFT);
                for of in left {
                    cost += 1;
                    Row::push(s.mem, row, of);
                }
            }
            s.work.charge(cost);
            s.set_number(AT, end as f64);
            if end < fresh.len() as usize / 4 {
                return Next::More;
            }
            s.mem.edit(r).scrolled = scrolled;
            s.to(ENDS)
        }
        ENDS => {
            let left: Vec<Value> = s.mem.get(s.row(LEFT)).cells.iter(s.mem).collect();
            let places = s.mem.get(r).places;
            let gone = need!(view::asked(s, document, |view| {
                gone(store, view, places, left)
            }));
            let gone = gone.unwrap_or_default();
            s.work.charge(gone.len() as u64);
            for r in gone {
                let key = Value::object(r);
                if let Some(at) = Map::find(store, s.mem, places, key) {
                    Map::remove(store, s.mem, places, at);
                }
            }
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
/// Where an element that the frame changed is, and its texts.
fn looked(
    store: &Store,
    view: &View<'_>,
    (clips, advances): (&mut Clips, Advances<'_>),
    of: &Of,
) -> Looked {
    let (mem, r) = (view.mem(), of.r);
    let boxes = view.laid().boxes;
    let is_there = |r: &Ref<Node>| !mem.get(*r).is_a(Node_::Element) || !is_clear(&view.style(*r));
    let placed: Vec<Ref<Node>> = boxes.placed(r).filter(is_there).collect();
    let texts = placed.iter().copied();
    let texts = texts.filter(|r| mem.get(*r).is_a(Node_::Text));
    let own = view.own(r).filter(|_| !of.sticks);
    let Some(own) = own else {
        return Looked {
            own: None,
            texts: texts.map(|text| (text, None)).collect(),
            placed,
        };
    };
    let style = view.style(r);
    let less = |rect: [f64; 4]| rect.map(|side| side / view.zoom());
    let rest = view.resting_rects(r).first().copied().unwrap_or_default();
    let (rest, rect) = (less(rest), view.rect(r));
    // The corner that the line begins at.
    let begins = |of: [f64; 4]| match word(&style, "direction") == "rtl" {
        true => [of[0] + of[2], of[1]],
        false => [of[0], of[1]],
    };
    let is_apart = own.style.position != Position::Static || fresh::is_apart(&style);
    let is_mere = !own.fragment.is_replaced && !shadow::flat_children(store, mem, r).any(|_| true);
    let is_seen = word(&style, "visibility") == "visible" && view.is_shown(r);
    let counts = is_seen && !(is_mere && !is_decorated(&style));
    let (corner, resting) = (view.window().at, view.resting());
    let texts = texts.map(|text| {
        // Those of an inline box go by its style.
        let mut around = view.around(text).take_while(|of| *of != r);
        let is_seen = |of: Ref<Node>| word(&view.style(of), "visibility") == "visible";
        let above = view.around(text).next().unwrap_or(r);
        if !is_seen(above) || around.any(|of| is_clear(&view.style(of))) {
            return (text, None);
        }
        let whole = [0, u32::MAX];
        let at = view.laid().text_rects(text, whole, corner, advances);
        let Some(begins) = at.first().copied().map(less) else {
            return (text, None);
        };
        let rest = resting.text_rects(text, whole, Default::default(), advances);
        let rest = rest.first().copied().map_or([0.0; 4], less);
        let around = crate::boxes::around(&at.into_iter().map(less).collect::<Vec<_>>());
        let place = Place {
            node: text,
            joins: true,
            is_fixed: of.is_fixed,
            at: [begins[0], begins[1]],
            rest: [rest[0], rest[1]],
            area: sides(around),
            left: clips.left_in(view, r).unwrap_or_default(),
        };
        (text, Some(place))
    });
    let texts = texts.collect();
    let own = counts.then(|| Place {
        node: r,
        joins: !is_apart,
        is_fixed: of.is_fixed,
        at: begins(rect),
        rest: begins(rest),
        area: whole(view, (r, &own), (rect, rest), outlined(&style)),
        left: clips.left_around(view, r).unwrap_or_default(),
    });
    Looked { own, texts, placed }
}

fn is_clear(style: &Style) -> bool {
    let opacity = style.named("opacity").number();
    opacity.is_some_and(|of| of.0 == 0.0)
}

/// A box that is at a place of the window, with its outline and with what goes out of it where it lets that.
fn whole(
    view: &View<'_>,
    (r, own): (Ref<Node>, &Own<'_>),
    (rect, rest): ([f64; 4], [f64; 4]),
    out: f64,
) -> Sides {
    let mut all = sides(rect);
    let reach = fresh::joined(view.laid(), r, own);
    for axis in 0..2 {
        // As much larger as the box is made.
        let by = if rest[axis + 2] > 0.0 {
            rect[axis + 2] / rest[axis + 2]
        } else {
            1.0
        };
        let far = [reach.from[axis], reach.to[axis] - own.fragment.size[axis]];
        let [before, behind] = far.map(|far| view.pixels(far) * by);
        all[axis] += before.min(0.0);
        all[axis + 2] += behind.max(0.0);
    }
    let [left, top, right, bottom] = all;
    [left - out, top - out, right + out, bottom + out]
}

/// §2.2: what moved of a place since the last frame that had it otherwise, and by how much, and whether it is another than that. `by`: how far
/// the window was scrolled since the last frame. A node without a place is not known from now on.
fn compared(
    store: &Store,
    mem: &mut Mem,
    (places, by): (Ref<Map>, [f64; 2]),
    (node, place): (Ref<Node>, Option<&Place>),
) -> (Option<(Moved, [f64; 2])>, bool) {
    let key = Value::object(node);
    let known = Map::find(store, mem, places, key);
    let entry = known.and_then(|at| Some((at, Map::entry(mem, places, at)?)));
    let was = entry.as_ref().map_or(Value::HOLE, |(_, of)| of.value);
    let old: Option<Vec<f64>> = (was != Value::HOLE).then(|| {
        let cells = mem.get(Row::at(was)).cells.iter(mem);
        cells.map(|v| v.as_number().expect("a number")).collect()
    });
    let numbers = place.map(|place| {
        let from = |side: usize| place.area[side] - place.at[side % 2];
        [place.rest.to_vec(), [0, 1, 2, 3].map(from).to_vec()].concat()
    });
    if old == numbers {
        return (None, false);
    }
    let kept = match &numbers {
        Some(numbers) => {
            let cells = numbers.iter().copied().map(Value::number);
            let cells = List::default().extend(mem, cells);
            Row::value(Row::of(mem, cells))
        }
        None => Value::HOLE,
    };
    match entry {
        Some((at, of)) => Map::set(mem, places, at, kept, of.beside),
        None => _ = Map::add(store, mem, places, key, kept, Value::HOLE),
    }
    let found = old
        .zip(place)
        .and_then(|(old, place)| moved(place, &old, by));
    (found, true)
}

fn moved(place: &Place, old: &[f64], by: [f64; 2]) -> Option<(Moved, [f64; 2])> {
    let own = [0, 1].map(|axis: usize| place.rest[axis] - old[axis]);
    // What is fixed in the window does not go by with the page.
    let by = if place.is_fixed { [0.0; 2] } else { by };
    let seen = [0, 1].map(|axis: usize| own[axis] - by[axis]);
    let far = |[x, y]: [f64; 2]| x.abs().max(y.abs());
    if far(seen) < LEAST || far(own) < LEAST {
        return None;
    }
    // Where it would have been by what scrolled alone, cut as it is now.
    let was = [0, 1, 2, 3].map(|side| place.at[side % 2] - own[side % 2] + old[2 + side]);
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

/// Keeps what has its place in the box of an element. Those that had it there before and have it no more.
fn leaves(
    store: &Store,
    mem: &mut Mem,
    (places, r): (Ref<Map>, Ref<Node>),
    placed: &[Ref<Node>],
) -> Vec<Value> {
    let key = Value::object(r);
    let at = Map::find(store, mem, places, key);
    let entry = at.and_then(|at| Map::entry(mem, places, at));
    let [value, beside] = entry.map_or([Value::HOLE; 2], |of| [of.value, of.beside]);
    let was: Vec<Value> = match beside {
        Value::HOLE => Vec::new(),
        row => mem.get(Row::at(row)).cells.iter(mem).collect(),
    };
    let now: Vec<Value> = placed.iter().copied().map(Value::object).collect();
    if was == now {
        return Vec::new();
    }
    let cells = List::default().extend(mem, now.iter().copied());
    let row = Row::value(Row::of(mem, cells));
    match at {
        Some(at) => Map::set(mem, places, at, value, row),
        None => _ = Map::add(store, mem, places, key, value, row),
    }
    let is_there: HashSet<Ref<Node>, Seeded> = placed.iter().copied().collect();
    let left = was.into_iter();
    left.filter(|of| !is_there.contains(&node::of_value(*of)))
        .collect()
}

/// Those of these nodes, and of what had its place in them, that have no box now.
fn gone(store: &Store, view: &View<'_>, places: Ref<Map>, left: Vec<Value>) -> Vec<Ref<Node>> {
    let (mem, mut open, mut all) = (view.mem(), left, Vec::new());
    while let Some(key) = open.pop() {
        let r = node::of_value(key);
        let is_element = mem.get(r).is_a(Node_::Element);
        if view.is_shown(r) && !(is_element && is_clear(&view.style(r))) {
            continue;
        }
        let at = Map::find(store, mem, places, key);
        let Some(entry) = at.and_then(|at| Map::entry(mem, places, at)) else {
            continue;
        };
        if entry.beside != Value::HOLE {
            open.extend(mem.get(Row::at(entry.beside)).cells.iter(mem));
        }
        all.push(r);
    }
    all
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
