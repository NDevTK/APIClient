//! Layout Instability: how much of the window was moved under the person's eyes from one frame to the next.
//!
//! Residual. Not covered: what an animation moves by another property than `transform`, which counts at the next change of the page; the
//! shadow of a box, for which the box is taken; one whose lines go down, where the way that lines go is not across;
//! what a box, or the page for the person, scrolled itself to keep its place; and a node that was taken out and put in again within one frame,
//! which Chrome has as a new one. The next diffs build: the places with what is painted around a box, from `renderer-paint`, and a mark of
//! what came in. Absence shows as: a card with a shadow that counts as less than in Chrome, and a list put in another order that counts.

use crate::boxes::View;
use crate::geometry;
use crate::intersection::{self, Sides, common, sides};
use crate::member::{Built, does, thread, to_json};
use crate::performance;
use crate::platform;
use crate::rendering;
use crate::timeline;
use crate::view;
use crate::vitals::{self, Kind, OWN};
use crate::window;
use renderer_base::dfail;
use renderer_base::hash::Seeded;
use renderer_css::style::Style;
use renderer_css::transform::Flat;
use renderer_css::value::Item;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind as Node_, Tree};
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Next, OWN as CELL, Step};
use renderer_js::map::Map;
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::store::Store;
use renderer_layout::fragment::Parts;
use renderer_layout::fresh::{self, Carrier, Carries, Fresh, Sees};
use renderer_layout::place::{Advances, Own};
use renderer_layout::style::{Position, word};
use renderer_layout::tree::ShownId;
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

/// One more than how many changes there were, as `largest_paint` counts them, and how often something was scrolled. Never 0.
fn count(interpreter: &Interpreter<'_>, mem: &Mem) -> u32 {
    let scrolls = mem.get(rendering::of(interpreter, mem)).scrolled;
    let count = crate::largest_paint::count(interpreter, mem);
    count.wrapping_add(scrolls).max(1)
}

/// Whether the next frame may have something elsewhere, and someone hears of it.
pub fn waits(interpreter: &mut Interpreter<'_>, mem: &Mem) -> bool {
    let of = mem.get(vitals::of(interpreter, mem));
    of.shifted != count(interpreter, mem)
        && thread(interpreter).faces.is_some()
        && timeline::is_followed(interpreter, mem, "layout-shift")
}

/// Where a box or a text is.
struct Place {
    node: Ref<Node>,
    /// It is painted with the box around it, so that this goes as far as it does.
    joins: bool,
    /// The corner where its line begins, as `Fresh::at` has it, and the whole of it from there.
    rest: [f64; 2],
    area: Sides,
}

/// An element that is another than in the frame before: its box and its texts, and what else has its place in that box.
struct Looked {
    own: Option<Place>,
    texts: Vec<(Ref<Node>, Option<Place>)>,
    placed: Vec<Ref<Node>>,
    /// It is wholly transparent, so it stands nowhere, nor does what is in it.
    is_gone: bool,
}

/// What a frame finds of an element: see `Fresh`.
#[derive(Clone, Copy)]
struct Of {
    r: Ref<Node>,
    around: Option<u32>,
    carrier: Option<Ref<Node>>,
    /// None for one that is in no box that sticks.
    at: Option<[f64; 2]>,
    is_fixed: bool,
    is_alike: bool,
}

impl Of {
    const CELLS: usize = 7;

    fn write(of: &Fresh) -> [Value; Self::CELLS] {
        let at = of.at.map(|side| match of.sticks {
            true => Value::number(side.pixels()),
            false => Value::HOLE,
        });
        [
            Value::object(of.of),
            of.around.map_or(Value::HOLE, |at| Value::number(at.into())),
            of.carrier.map_or(Value::HOLE, Value::object),
            at[0],
            at[1],
            Value::boolean(of.is_fixed),
            Value::boolean(of.is_alike),
        ]
    }

    fn read(mem: &Mem, all: Cells<Value>, at: usize) -> Of {
        let cell = |i: usize| all.get(mem, (at * Self::CELLS + i) as u32);
        let cell = |i: usize| cell(i).expect("each has its cells");
        let at = [cell(3), cell(4)].map(Value::as_number);
        Of {
            r: node::of_value(cell(0)),
            around: cell(1).as_number().map(|at| at as u32),
            carrier: noded(cell(2)),
            at: at[0].zip(at[1]).map(|(across, down)| [across, down]),
            is_fixed: cell(5) == Value::TRUE,
            is_alike: cell(6) == Value::TRUE,
        }
    }
}

fn noded(of: Value) -> Option<Ref<Node>> {
    (of != Value::HOLE).then(|| node::of_value(of))
}

/// The boxes that carry others, by their elements, each a row: what carries it or a hole, whether it sticks, and its `Carries`.
#[derive(Clone, Copy)]
struct Carriers(Ref<Map>);

impl Carriers {
    fn write(mem: &mut Mem, of: &Carrier) -> Value {
        let Carries {
            at,
            stuck,
            gone,
            map,
            port,
        } = of.now;
        let numbers = [at, stuck, gone].concat().into_iter();
        let numbers = numbers.chain(map.0.concat()).chain(port).map(Value::number);
        let around = of.around.map_or(Value::HOLE, Value::object);
        let head = [around, Value::boolean(of.sticks)].into_iter();
        let cells = List::default().extend(mem, head.chain(numbers));
        Row::value(Row::of(mem, cells))
    }

    fn read(mem: &Mem, of: Ref<Node>, row: Value) -> Carrier {
        let cells: Vec<Value> = mem.get(Row::at(row)).cells.iter(mem).collect();
        let number = |i: usize| cells[2 + i].as_number().expect("a number");
        let two = |i: usize| [number(i), number(i + 1)];
        let three = |i: usize| [number(i), number(i + 1), number(i + 2)];
        Carrier {
            of,
            around: noded(cells[0]),
            sticks: cells[1] == Value::TRUE,
            now: Carries {
                at: two(0),
                stuck: two(2),
                gone: two(4),
                map: Flat([three(6), three(9), three(12)]),
                port: [number(15), number(16), number(17), number(18)],
            },
        }
    }

    fn get(self, store: &Store, mem: &Mem, of: Ref<Node>) -> Option<Carrier> {
        let found = Map::get(store, mem, self.0, Value::object(of))?;
        Some(Carriers::read(mem, of, found.value))
    }

    /// All that carries a node, the nearest first, and whether each does so by its own transform alone, since it is that box.
    fn around(
        self,
        (store, mem): (&Store, &Mem),
        node: Ref<Node>,
        carrier: Option<Ref<Node>>,
    ) -> Vec<(Carrier, bool)> {
        let is_box = mem.get(node).is_a(Node_::Element);
        let own = is_box.then(|| self.get(store, mem, node)).flatten();
        let mut all: Vec<_> = own.into_iter().map(|own| (own, true)).collect();
        let mut next = carrier;
        while let Some(of) = next {
            let Some(of) = self.get(store, mem, of) else {
                dfail!("what carries a box is seen before it");
                break;
            };
            all.push((of, false));
            next = of.around;
        }
        all
    }

    /// Keeps those that a frame saw, and has none of the others that it came to.
    fn takes(self, (store, mem): (&Store, &mut Mem), new: Carriers, seen: &[Ref<Node>]) {
        for r in seen {
            let key = Value::object(*r);
            let known = Map::find(store, mem, self.0, key);
            match (Map::get(store, mem, new.0, key), known) {
                (Some(of), Some(at)) => Map::set(mem, self.0, at, of.value, Value::HOLE),
                (Some(of), None) => {
                    _ = Map::add(store, mem, self.0, key, of.value, Value::HOLE);
                }
                (None, Some(at)) => Map::remove(store, mem, self.0, at),
                (None, None) => {}
            }
        }
    }

    /// Those of them that something scrolled since they were kept, as they go now. A frame comes to no box for that. `is_scrolled`: something may
    /// have been; else only one that sticks goes elsewhere.
    fn gone_on(self, view: &View<'_>, is_scrolled: bool) -> Vec<(u32, Carrier)> {
        let (mem, laid) = (view.mem(), view.laid());
        let all = (0..mem.get(self.0).end()).filter_map(|at| {
            let entry = Map::entry(mem, self.0, at)?;
            let (of, cells) = (
                node::of_value(entry.key),
                &mem.get(Row::at(entry.value)).cells,
            );
            let is_same = || {
                let to = (laid.scrolled)(of).map(|side| Some(Value::number(side.pixels())));
                to == [6, 7].map(|at| cells.get(mem, at))
            };
            if cells.get(mem, 1) != Some(Value::TRUE) && (!is_scrolled || is_same()) {
                return None;
            }
            let mut of = Carriers::read(mem, of, entry.value);
            let [stuck, gone] = fresh::goes(laid, of.of)?;
            let is_same = [of.now.stuck, of.now.gone] == [stuck, gone];
            (of.now.stuck, of.now.gone) = (stuck, gone);
            (!is_same).then_some((at, of))
        });
        all.collect()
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

/// Whether nobody who asks where a box and its texts are seen can tell the one style from the other, by which it is laid out the same.
fn is_seen_as(one: &Style, other: &Style) -> bool {
    let facts = |of: &Style| {
        let is_visible = word(of, "visibility") == "visible";
        (is_visible, is_clear(of), is_decorated(of), outlined(of))
    };
    // What maps a box elsewhere is in no layout.
    let maps = ["transform", "translate", "rotate", "scale"];
    facts(one) == facts(other) && maps.iter().all(|name| one.named(name) == other.named(name))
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

    /// Each part in that part. As in Chrome 159 one of which nothing was seen is a point at the corner of the window.
    fn is_within(&self, other: &Moved) -> bool {
        let mut parts = self.parts().into_iter().zip(other.parts());
        parts.all(|(own, whole)| is_in(own, whole))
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
    /// Those elements, each an `Of` behind the one around it, and how many had their turn.
    const FRESH: usize = CELL;
    const AT: usize = CELL + 1;
    /// How far each of them moved, two cells, or holes.
    const BY: usize = CELL + 2;
    /// What moved so far: a node and the sides of both parts by turns, and how far the farthest went.
    const MOVED: usize = CELL + 3;
    const FAR: usize = CELL + 4;
    /// The nodes that have their place no more in the box that they had it in.
    const LEFT: usize = CELL + 5;
    /// The `Carriers` of this frame among them.
    const CARRIERS: usize = CELL + 6;
    /// What of the page was another, which the path pays for all at once: which piece had it goes by how many boxes were looked at, and those go by
    /// what this thread remembers.
    const COST: usize = CELL + 7;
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
                before.fresh(view.laid(), Sees::Places(is_seen_as))
            }));
            let looks = &mut thread(s.interpreter).looks;
            let (found, carriers) = found.unwrap_or_default();
            looks.came_to += found.len();
            let name = looks.keep(before);
            let count = count(s.interpreter, s.mem);
            if s.mem.get(r).places.is_none() {
                let (places, carriers) = (Map::new(s.mem), Map::new(s.mem));
                let own = s.mem.edit(r);
                (own.places, own.carriers) = (places, carriers);
            }
            let now = Map::new(s.mem);
            for of in &carriers {
                let row = Carriers::write(s.mem, of);
                Map::add(store, s.mem, now, Value::object(of.of), row, Value::HOLE);
            }
            s.set(CARRIERS, Value::handle::<{ tag::STATE }, _>(now));
            let own = s.mem.edit(r);
            (own.shifted, own.names[1]) = (count, name);
            let cells = found.iter().flat_map(Of::write);
            let fresh = List::default().extend(s.mem, cells);
            let fresh = Row::value(Row::of(s.mem, fresh));
            s.set(FRESH, fresh);
            for cell in [BY, MOVED, LEFT] {
                let row = Row::value(Row::of(s.mem, List::default()));
                s.set(cell, row);
            }
            s.set_number(AT, 0.0);
            s.set_number(FAR, 0.0);
            s.set_number(COST, 0.0);
            s.to(LOOKS)
        }
        LOOKS => {
            let (fresh, from) = (*s.mem.get(s.row(FRESH)).cells, s.number(AT) as usize);
            let count = fresh.len() as usize / Of::CELLS;
            let end = (from + PIECE).min(count);
            let all = (from..end).map(|at| Of::read(s.mem, fresh, at));
            let all: Vec<Of> = all.collect();
            let found = need!(view::asked_with_faces(s, document, |view, advances| {
                let one = |of: &Of| looked(view, &mut *advances, of);
                let found: Vec<Looked> = all.iter().map(one).collect();
                let at = view.window().at.map(|side| view.pixels(side));
                (found, at, (view.zoom(), sides(intersection::window(view))))
            }));
            let (found, scrolled, (zoom, window)) = found.unwrap_or_default();
            let now = s.at(CARRIERS).as_handle::<{ tag::STATE }, Map>();
            let now = Carriers(now.expect("it was made first"));
            let own = s.mem.get(r);
            let (was, before) = (own.scrolled, Carriers(own.carriers));
            let known = Known {
                places: own.places,
                frames: [(before, was), (now, scrolled)],
                zoom,
                window,
            };
            let mut cost = 0_u64;
            for (of, looked) in all.iter().zip(found) {
                let before = *s.mem.get(s.row(BY)).cells;
                let around = of.around.and_then(|at| {
                    let [across, down] = [0, 1].map(|axis| before.get(s.mem, at * 2 + axis));
                    Some([across?.as_number()?, down?.as_number()?])
                });
                let inner = match now.get(store, s.mem, of.r) {
                    Some(_) => Some(of.r),
                    None => of.carrier,
                };
                let mut moves = |s: &mut Step<'_, '_>, (node, place), around| {
                    let carrier = if node == of.r { of.carrier } else { inner };
                    let place: Option<&Place> = place;
                    let is_fixed = of.is_fixed;
                    let new = place.map(|place| New {
                        place,
                        carrier,
                        is_fixed,
                    });
                    let given = (node, new, of.is_alike);
                    let (moved, is_other) = compared(store, s.mem, &known, given);
                    cost += u64::from(is_other);
                    let (moved, by) = moved?;
                    let place = place.expect("it moved");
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
                let key = Value::object(of.r);
                let left = match looked.is_gone {
                    true if Map::find(store, s.mem, known.places, key).is_none() => Vec::new(),
                    true => vec![key],
                    false => leaves(store, s.mem, (known.places, of.r), &looked.placed),
                };
                debug_assert!(
                    left.is_empty() || !of.is_alike,
                    "what has its place in a box is another, and `Known::stands_as` does not say so"
                );
                let row = s.row(LEFT);
                for of in left {
                    cost += 1;
                    Row::push(s.mem, row, of);
                }
            }
            let cost = s.number(COST) + cost as f64;
            s.set_number(COST, cost);
            s.set_number(AT, end as f64);
            if end < count {
                s.work.rest();
                return Next::More;
            }
            s.work.charge(cost as u64);
            let seen: Vec<Ref<Node>> = (0..count).map(|at| Of::read(s.mem, fresh, at).r).collect();
            before.takes((store, s.mem), now, &seen);
            s.mem.edit(r).scrolled = scrolled;
            s.to(ENDS)
        }
        ENDS => {
            let left: Vec<Value> = s.mem.get(s.row(LEFT)).cells.iter(s.mem).collect();
            let places = s.mem.get(r).places;
            let carriers = Carriers(s.mem.get(r).carriers);
            let all = rendering::of(s.interpreter, s.mem);
            let scrolls = f64::from(s.mem.get(all).scrolled) + 1.0;
            let is_scrolled = s.mem.get(r).scrolls != scrolls;
            let gone = need!(view::asked(s, document, |view| {
                let went = carriers.gone_on(view, is_scrolled);
                (gone(store, view, places, left), went)
            }));
            s.mem.edit(r).scrolls = scrolls;
            let (gone, went) = gone.unwrap_or_default();
            s.work.charge((gone.len() + went.len()) as u64);
            for (at, of) in went {
                let row = Carriers::write(s.mem, &of);
                Map::set(s.mem, carriers.0, at, row, Value::HOLE);
            }
            for r in gone {
                let key = Value::object(r);
                for map in [places, carriers.0] {
                    if let Some(at) = Map::find(store, s.mem, map, key) {
                        Map::remove(store, s.mem, map, at);
                    }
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
fn looked(view: &View<'_>, advances: Advances<'_>, of: &Of) -> Looked {
    let (mem, r) = (view.mem(), of.r);
    let boxes = view.laid().boxes;
    let placed: Vec<Ref<Node>> = boxes.placed(r).collect();
    let texts = placed.iter().copied();
    let texts = texts.filter(|r| mem.get(*r).is_a(Node_::Text));
    let is_gone = is_clear(&view.style(r));
    let Some(own) = view.own(r).filter(|_| !is_gone) else {
        return Looked {
            own: None,
            texts: texts.map(|text| (text, None)).collect(),
            placed,
            is_gone,
        };
    };
    let style = view.style(r);
    let rest = view.resting_rects(r).first().copied().unwrap_or_default();
    // How far it and what is in it stand from there by what sticks.
    let stuck = of
        .at
        .map_or([0.0; 2], |at| [rest[0] - at[0], rest[1] - at[1]]);
    let is_stuck = own.style.position == Position::Sticky;
    // A place by the corner that the line begins at.
    let place = |node, (joins, is_rtl), first: [f64; 4], area: Sides| {
        // What is in one that sticks is from its corner.
        let stuck = match is_stuck && node != r {
            true => [rest[0], rest[1]],
            false => stuck,
        };
        let at = match is_rtl {
            true => [first[0] + first[2], first[1]],
            false => [first[0], first[1]],
        };
        Place {
            node,
            joins,
            rest: [at[0] - stuck[0], at[1] - stuck[1]],
            area: [0, 1, 2, 3].map(|side| area[side] - at[side % 2]),
        }
    };
    let is_rtl = |style: &Style| word(style, "direction") == "rtl";
    let is_apart = own.style.position != Position::Static || fresh::is_apart(&style);
    let has_kids = || !boxes.shown(ShownId { of: r, part: 0 }).kids.is_empty();
    let is_mere = !own.fragment.is_replaced && !has_kids();
    let is_seen = word(&style, "visibility") == "visible" && view.is_shown(r);
    let counts = is_seen && !is_stuck && !(is_mere && !is_decorated(&style));
    let resting = view.resting();
    let out = outlined(&style) * view.zoom();
    let own_area = whole(view, (r, &own), rest, out);
    // Chrome 159 looks at a text alone that stands in lines of a box which it looks at too, and not at one in an anonymous box.
    let has_lines = counts && matches!(own.fragment.parts, Parts::Lines(_));
    let texts = texts.map(|text| {
        if !has_lines {
            return (text, None);
        }
        // Those of an inline box go by its style.
        let mut around = view.around(text).take_while(|of| *of != r);
        let is_seen = |of: Ref<Node>| word(&view.style(of), "visibility") == "visible";
        let above = view.around(text).next().unwrap_or(r);
        if !is_seen(above) || around.any(|of| is_clear(&view.style(of))) {
            return (text, None);
        }
        let all = resting.text_rects(text, [0, u32::MAX], Default::default(), advances);
        let first = all.first().copied();
        // It goes for as much as its lines have from the one side of its box to the other.
        let [_, top, _, bottom] = sides(crate::boxes::around(&all));
        let area = [own_area[0], top, own_area[2], bottom];
        let says = (true, is_rtl(&view.style(above)));
        (text, first.map(|first| place(text, says, first, area)))
    });
    let texts = texts.collect();
    let own = counts.then(|| place(r, (!is_apart, is_rtl(&style)), rest, own_area));
    Looked {
        own,
        texts,
        placed,
        is_gone,
    }
}

fn is_clear(style: &Style) -> bool {
    let opacity = style.named("opacity").number();
    opacity.is_some_and(|of| of.0 == 0.0)
}

/// A box that is at a place, with its outline and with what goes out of it where it lets that.
fn whole(view: &View<'_>, (r, own): (Ref<Node>, &Own<'_>), rest: [f64; 4], out: f64) -> Sides {
    let mut all = sides(rest);
    let reach = fresh::joined(view.laid(), r, own);
    for axis in 0..2 {
        let behind = reach.to[axis] - own.fragment.size[axis];
        all[axis] += reach.from[axis].pixels().min(0.0);
        all[axis + 2] += behind.pixels().max(0.0);
    }
    let [left, top, right, bottom] = all;
    [left - out, top - out, right + out, bottom + out]
}

/// What a frame knows of the one before it.
struct Known {
    /// By its node where each box or text was: its `Place::rest`, its `Place::area`, and what carried it or a hole.
    places: Ref<Map>,
    /// What carried them, and how far the window was scrolled, before and now.
    frames: [(Carriers, [f64; 2]); 2],
    zoom: f64,
    window: Sides,
}

/// Where a node is now, what carries it, and whether the window holds it.
struct New<'a> {
    place: &'a Place,
    carrier: Option<Ref<Node>>,
    is_fixed: bool,
}

/// One that carries a node, as it is and as it was in the frame before, if it did so.
struct Carried {
    now: Option<Carries>,
    was: Option<Carries>,
    /// It is the node itself.
    is_own: bool,
    sticks: bool,
}

/// What is asked for of a place: where it is, where it was by the scrolling of now, or where it was seen.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asks {
    Now,
    Was,
    Seen,
}

impl Carried {
    /// How it carries for that. As in Chrome 159 a place of before goes by the boxes of now, but for how far they were shifted then.
    fn of(&self, asks: Asks) -> Option<Carries> {
        let was = self.was.map(|was| (was.map, was.gone));
        let (map, gone) = was.unwrap_or((Flat::IDENTITY, [0.0; 2]));
        let Some(now) = self.now else {
            let mut was = self.was.filter(|_| asks != Asks::Now)?;
            was.map = if map.is_shift() { map } else { Flat::IDENTITY };
            was.gone = if asks == Asks::Seen { gone } else { [0.0; 2] };
            return Some(was);
        };
        let is_shift = now.map.is_shift() && map.is_shift();
        Some(Carries {
            map: if asks != Asks::Now && is_shift {
                map
            } else {
                now.map
            },
            gone: if asks == Asks::Seen { gone } else { now.gone },
            ..now
        })
    }

    /// Where a point and the sides of a rectangle in it come to in what is around it.
    fn takes(&self, asks: Asks, (point, area): ([f64; 2], Sides)) -> ([f64; 2], Sides) {
        let Some(of) = self.of(asks) else {
            return (point, area);
        };
        let from = |axis: usize| match (self.is_own, self.sticks) {
            (true, _) => -of.at[axis],
            (false, true) => -of.gone[axis],
            (false, false) => -of.gone[axis] - of.at[axis],
        };
        let from = [from(0), from(1)];
        let mut area = [0, 1, 2, 3].map(|side| area[side] + from[side % 2]);
        if !self.is_own {
            area = common(area, of.port);
        }
        let to = [0, 1].map(|axis: usize| of.at[axis] + of.stuck[axis]);
        let map = |x: f64, y: f64| {
            let at = of.map.point([x, y]);
            [at[0] + to[0], at[1] + to[1]]
        };
        let point = map(point[0] + from[0], point[1] + from[1]);
        if is_empty(area) {
            return (point, [0.0; 4]);
        }
        let [left, top, right, bottom] = area;
        let corners = [[left, top], [right, top], [left, bottom], [right, bottom]];
        let corners = corners.map(|[x, y]| map(x, y));
        let end = |axis: usize, of: fn(f64, f64) -> f64| {
            let all = corners.map(|corner| corner[axis]);
            all.into_iter().reduce(of).expect("there are four")
        };
        let area = [
            end(0, f64::min),
            end(1, f64::min),
            end(0, f64::max),
            end(1, f64::max),
        ];
        (point, area)
    }
}

/// §2.2: what moved of a place since the last frame that had it otherwise, and by how much, and whether it is another than that. A node without
/// a place is not known from now on. `is_alike`: the boxes say that it is none.
fn compared(
    store: &Store,
    mem: &mut Mem,
    known: &Known,
    (node, new, is_alike): (Ref<Node>, Option<New<'_>>, bool),
) -> (Option<(Moved, [f64; 2])>, bool) {
    let (key, places) = (Value::object(node), known.places);
    let at = Map::find(store, mem, places, key);
    let entry = at.and_then(|at| Some((at, Map::entry(mem, places, at)?)));
    let was = entry.as_ref().map_or(Value::HOLE, |(_, of)| of.value);
    let old: Option<Vec<Value>> =
        (was != Value::HOLE).then(|| mem.get(Row::at(was)).cells.iter(mem).collect());
    let cells = new.as_ref().map(|New { place, carrier, .. }| {
        let numbers = [place.rest.to_vec(), place.area.to_vec()].concat();
        let carrier = carrier.map_or(Value::HOLE, Value::object);
        let numbers = numbers.into_iter().map(Value::number);
        numbers.chain([carrier]).collect::<Vec<Value>>()
    });
    if old == cells {
        return (None, false);
    }
    debug_assert!(
        !is_alike,
        "`Known::stands_as` has a node stand as it did, which was at {old:?} and is at {cells:?}"
    );
    let kept = match &cells {
        Some(cells) => {
            let cells = List::default().extend(mem, cells.iter().copied());
            Row::value(Row::of(mem, cells))
        }
        None => Value::HOLE,
    };
    match entry {
        Some((at, of)) => Map::set(mem, places, at, kept, of.beside),
        None => _ = Map::add(store, mem, places, key, kept, Value::HOLE),
    }
    let found = old
        .zip(new)
        .and_then(|(old, new)| moved((store, mem), known, new, &old));
    (found, true)
}

fn moved(
    states: (&Store, &Mem),
    known: &Known,
    New {
        place,
        carrier,
        is_fixed,
    }: New<'_>,
    old: &[Value],
) -> Option<(Moved, [f64; 2])> {
    let number = |at: usize| old[at].as_number().expect("a number");
    let rest = [number(0), number(1)];
    let far = |[x, y]: [f64; 2]| x.abs().max(y.abs());
    if far([0, 1].map(|axis: usize| (place.rest[axis] - rest[axis]) / known.zoom)) < LEAST {
        return None;
    }
    let [(before, scrolled), (now, scrolls)] = known.frames;
    let around = now.around(states, place.node, carrier);
    let mut was = before.around(states, place.node, noded(old[6]));
    let around = around.into_iter().map(|(of, is_own)| {
        let at = was
            .iter()
            .position(|(was, own)| (was.of, *own) == (of.of, is_own));
        let was = at.map(|at| was.remove(at).0);
        let was = was.or_else(|| before.get(states.0, states.1, of.of));
        Carried {
            now: Some(of.now),
            was: was.map(|was| was.now),
            is_own,
            sticks: of.sticks,
        }
    });
    let mut around: Vec<Carried> = around.collect();
    around.extend(was.into_iter().map(|(of, is_own)| Carried {
        now: None,
        was: Some(of.now),
        is_own,
        sticks: of.sticks,
    }));
    let stands = |asks: Asks, rest: [f64; 2], area: Sides| {
        let area = [0, 1, 2, 3].map(|side| area[side] + rest[side % 2]);
        let start = (rest, area);
        let (at, area) = around.iter().fold(start, |at, of| of.takes(asks, at));
        // What is fixed in the window does not go by with the page.
        let scrolled = match (is_fixed, asks) {
            (true, _) => [0.0; 2],
            (false, Asks::Seen) => scrolled,
            (false, _) => scrolls,
        };
        let seen = |of: f64, side: usize| of / known.zoom - scrolled[side % 2];
        let area = [0, 1, 2, 3].map(|side| seen(area[side], side));
        let area = Some(common(area, known.window)).filter(|of| !is_empty(*of));
        ([seen(at[0], 0), seen(at[1], 1)], area.unwrap_or_default())
    };
    let area = [2, 3, 4, 5].map(number);
    let (at, now) = stands(Asks::Now, place.rest, place.area);
    let (from, was) = stands(Asks::Was, rest, area);
    let (seen, _) = stands(Asks::Seen, rest, area);
    let by = |was: [f64; 2]| [at[0] - was[0], at[1] - was[1]];
    if far(by(seen)) < LEAST || far(by(from)) < LEAST {
        return None;
    }
    let (by, node) = (by(from), place.node);
    // One that comes into the window or goes out of it along its lines is a slide.
    let is_out = [was, now].map(is_empty);
    let is_slide = is_out != [false; 2] && by[1].abs() < LEAST;
    match is_out == [true; 2] || is_slide {
        true => None,
        false => Some((Moved { node, was, now }, by)),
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

/// Those of these nodes, and of what had its place in them, that have no box now or are in one that is clear, in which a frame looks at nothing.
fn gone(store: &Store, view: &View<'_>, places: Ref<Map>, left: Vec<Value>) -> Vec<Ref<Node>> {
    let (mem, mut open, mut all) = (view.mem(), left, Vec::new());
    while let Some(key) = open.pop() {
        let r = node::of_value(key);
        let own = mem.get(r).is_a(Node_::Element).then_some(r);
        let mut around = own.into_iter().chain(view.around(r));
        if view.is_shown(r) && !around.any(|of| is_clear(&view.style(of))) {
            continue;
        }
        let entry = Map::get(store, mem, places, key);
        let beside = entry.map_or(Value::HOLE, |of| of.beside);
        if beside != Value::HOLE {
            open.extend(mem.get(Row::at(beside)).cells.iter(mem));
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
