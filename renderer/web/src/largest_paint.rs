//! Largest Contentful Paint: the picture or the text that takes the most of the window, of those that a page painted before the person did
//! something.
//!
//! Residual. Not covered: the first picture of a video, pictures in a drawing, `background-position`, and an element that is turned. The next
//! diffs build: the first frame that a video shows as its picture, and the corners of a picture through the element's matrix. Absence shows
//! as: a page whose largest thing is a video, for which a text is named.

use crate::boxes::View;
use crate::image::{self, Images, Painted};
use crate::intersection::{Clips, Sides, common, sides};
use crate::member::{Built, does, thread, to_json_of};
use crate::performance;
use crate::rendering;
use crate::timeline;
use crate::view;
use crate::vitals::{self, Kind, OWN};
use crate::window;
use renderer_base::hash::Seeded;
use renderer_css::style::Style;
use renderer_css::value::Item;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind as Node_, QName, Tree, attributes};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Next, OWN as CELL, Step};
use renderer_js::map::Map;
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_layout::fragment::Point;
use renderer_layout::fresh::Sees;
use renderer_layout::pictures;
use renderer_layout::place::Advances;
use renderer_layout::style::word;
use renderer_layout::unit::LayoutUnit;
use std::collections::HashSet;

/// How many elements are looked at in one step.
const PIECE: u32 = 32;

/// The cells of an entry of its own.
const SIZE: u32 = OWN;
const LOADED: u32 = OWN + 1;
const ID: u32 = OWN + 2;
const URL: u32 = OWN + 3;
const ELEMENT: u32 = OWN + 4;
const PAINTED: u32 = OWN + 5;

/// One more than how many changes the document and its pictures had, and never 0. What an animation made as the time went on is none, so that
/// a page whose animations are all that happens has no frame for this.
pub fn count(interpreter: &Interpreter<'_>, mem: &Mem) -> u32 {
    let pictures = image::pictures(mem, mem.get(window::window(interpreter, mem)));
    let count = rendering::changes_of_page(interpreter, mem).wrapping_add(pictures);
    count.wrapping_add(1).max(1)
}

/// Whether the next frame may show something larger than what was seen, and someone hears of it.
pub fn waits(interpreter: &mut Interpreter<'_>, mem: &Mem) -> bool {
    let of = mem.get(vitals::of(interpreter, mem));
    of.is_over == 0
        && of.looked != count(interpreter, mem)
        && thread(interpreter).faces.is_some()
        && timeline::is_followed(interpreter, mem, "largest-contentful-paint")
}

/// Something that was painted for the first time.
struct Found {
    element: Ref<Node>,
    /// The address of a picture, and when it was there.
    picture: Option<Painted>,
    size: f64,
}

/// Where a picture is in the border box of its element, as shares of that: all of it, and what of it is in its box.
fn place(view: &View<'_>, r: Ref<Node>, picture: &Painted) -> Option<[Sides; 2]> {
    let own = view.own(r)?;
    let style = view.style(r).computed().laid();
    let [top, right, bottom, left] = own.style.border;
    let mut at = [left, top];
    let mut size = [
        own.fragment.size[0] - left - right,
        own.fragment.size[1] - top - bottom,
    ];
    let natural = picture.size.map(|side| (side * style.zoom) as f32);
    let picture = match picture.layer {
        Some(layer) => {
            let value = style.named("background-size");
            let room = size.map(LayoutUnit::float);
            let size = pictures::layer_size(value, layer, room, Some(natural));
            [at, size.map(LayoutUnit::of)]
        }
        None => {
            let [top, right, bottom, left] = own.fragment.padding;
            at = [at[0] + left, at[1] + top];
            size = [size[0] - left - right, size[1] - top - bottom];
            pictures::fitted(&style, natural.map(LayoutUnit::of), [at, size])
        }
    };
    let border = own.fragment.size.map(LayoutUnit::pixels);
    let shares = |[at, size]: [Point; 2]| {
        let [from, to] = [at, [at[0] + size[0], at[1] + size[1]]];
        let share = |of: Point, axis: usize| of[axis].pixels() / border[axis];
        [share(from, 0), share(from, 1), share(to, 0), share(to, 1)]
    };
    let whole = shares(picture);
    Some([whole, common(whole, shares([at, size]))])
}

/// §4.3 "effective visual size", of what is in this place, and as large of a picture that is not cut off.
fn effective(
    seen: [f64; 4],
    window: [f64; 2],
    picture: Option<(&Painted, [f64; 2])>,
) -> Option<f64> {
    let whole = [0, 1].map(|axis: usize| (seen[axis + 2] - seen[axis]).max(0.0).ceil());
    let mut size = whole[0] * whole[1];
    if size == 0.0 || whole == window.map(f64::ceil) {
        return None;
    }
    if let Some((picture, [width, height])) = picture {
        let own = picture.size[0] * picture.size[1];
        if !picture.is_drawing {
            size /= (width * height / own).max(1.0);
        }
        // The text asks for 0.004 bytes for each pixel of the whole picture. Chrome 159 asks for a twentieth of a bit for each that counts.
        if own == 0.0 || picture.bytes * 8.0 < size * 0.05 {
            return None;
        }
    }
    Some(size.round())
}

/// Whether the color of a text can be seen.
fn has_ink(style: &Style) -> bool {
    let is_clear = |name: &str| match style.named(name).items() {
        [Item::Color(color)] => color[3] == 0,
        _ => false,
    };
    let has_shadow = word(style, "text-shadow") != "none";
    let stroke = style.named("-webkit-text-stroke-width").number();
    let has_stroke = stroke.is_some_and(|(wide, _)| wide > 0.0);
    !is_clear("color") || has_shadow || has_stroke && !is_clear("-webkit-text-stroke-color")
}

/// The machine of a frame that looks for them, of the elements that the frame changed. Paint Timing §4.1 "mark paint timing" has the texts of a
/// box as one.
pub fn looks(s: &mut Step<'_, '_>) -> Next {
    /// Those elements, and how many had their turn.
    const FRESH: usize = CELL;
    const AT: usize = CELL + 1;
    /// The largest so far: the element or a hole, the address, the time that it was there and its size.
    const BEST: usize = CELL + 2;
    let document = window::document(s.interpreter, s.mem);
    let r = vitals::of(s.interpreter, s.mem);
    if s.stage() == 0 {
        need!(view::asked(s, document, |_| ()));
        let name = s.mem.get(r).names[0];
        let mut before = thread(s.interpreter).looks.take(name);
        let found = need!(view::asked(s, document, |view| {
            before.fresh(view.laid(), Sees::Painted).0
        }));
        let looks = &mut thread(s.interpreter).looks;
        let found = found.unwrap_or_default();
        looks.came_to += found.len();
        let name = looks.keep(before);
        let count = count(s.interpreter, s.mem);
        let found = found.into_iter();
        let mut fresh: Vec<Value> = found.map(|of| Value::object(of.of)).collect();
        // The picture of an element is no change of its box.
        fresh.extend(s.mem.get(r).awaits.iter(s.mem));
        let own = s.mem.edit(r);
        (own.looked, own.awaits, own.names[0]) = (count, List::default(), name);
        let fresh = List::default().extend(s.mem, fresh);
        let fresh = Row::value(Row::of(s.mem, fresh));
        s.set(FRESH, fresh);
        s.set_number(AT, 0.0);
        s.set(BEST, Value::HOLE);
        return s.to(1);
    }
    let (fresh, from) = (*s.mem.get(s.row(FRESH)).cells, s.number(AT) as u32);
    let end = (from + PIECE).min(fresh.len());
    let of = |at| node::of_value(fresh.get(s.mem, at).expect("one of them"));
    let store = s.interpreter.store;
    let painted = s.mem.get(r).painted;
    // The texts of one count where they are painted for the first time.
    let has_text = |of: Ref<Node>| {
        let own = (!painted.is_none()).then(|| Map::get(store, s.mem, painted, Value::object(of)));
        own.flatten().is_some_and(|own| own.value == Value::TRUE)
    };
    let all: Vec<_> = (from..end).map(of).map(|of| (of, has_text(of))).collect();
    let images = Images::of(s.interpreter, s.mem);
    let key = thread(s.interpreter).image;
    let found = need!(view::asked_with_faces(s, document, |view, advances| {
        let mut looking = Looking {
            view,
            clips: Clips::default(),
            window: view.window().size.map(|side| view.pixels(side)),
            all: Vec::new(),
            awaits: Vec::new(),
        };
        for (r, has_text) in all {
            // One that waited for its picture may have no box any more.
            if view.is_shown(r) {
                looking.pictures(store, r, (key, images));
                if !has_text {
                    looking.texts(r, advances);
                }
            }
        }
        (looking.all, looking.awaits)
    }));
    let (found, awaits) = found.unwrap_or_default();
    if !awaits.is_empty() {
        let mut all: Vec<Value> = s.mem.get(r).awaits.iter(s.mem).collect();
        let known: HashSet<Ref<Node>, Seeded> = all.iter().map(|of| node::of_value(*of)).collect();
        let new = awaits.into_iter().filter(|r| !known.contains(r));
        all.extend(new.map(Value::object));
        let all = List::default().extend(s.mem, all);
        s.mem.edit(r).awaits = all;
    }
    // How many were looked at goes by what this thread remembers, so it is no work of the path.
    for of in found {
        if is_new(s.interpreter, s.mem, &of) && best(s, BEST).is_none_or(|size| of.size > size) {
            let picture = of.picture.as_ref();
            let address = picture.map_or(Value::HOLE, |of| of.address);
            let loaded = picture.map_or(0.0, |of| of.loaded);
            let numbers = [loaded, of.size].map(Value::number);
            let cells = [Value::object(of.element), address]
                .into_iter()
                .chain(numbers);
            let cells = List::default().extend(s.mem, cells);
            let cells = Row::value(Row::of(s.mem, cells));
            s.set(BEST, cells);
        }
    }
    s.set_number(AT, end.into());
    if end < fresh.len() {
        s.work.rest();
        return Next::More;
    }
    if s.at(BEST) != Value::HOLE {
        let best = s.row(BEST);
        tells(s.interpreter, s.mem, best);
    }
    Next::Return(Value::UNDEFINED)
}

/// A step of `looks`.
struct Looking<'a> {
    view: &'a View<'a>,
    clips: Clips,
    window: [f64; 2],
    all: Vec<Found>,
    awaits: Vec<Ref<Node>>,
}

impl Looking<'_> {
    /// Those of an element that has a box.
    fn pictures(&mut self, store: &Store, r: Ref<Node>, (key, images): (Name, Images)) {
        let (view, window, mem) = (self.view, self.window, self.view.mem());
        let style = view.style(r);
        if word(&style, "visibility") == "visible" && view.own(r).is_some() {
            let painted = image::painted(store, mem, (r, key), images, &style);
            if image::awaits(store, mem, (r, key), images, &style) {
                self.awaits.push(r);
            }
            for picture in painted {
                let Some(place) = place(view, r, &picture) else {
                    continue;
                };
                let rect = view.rect(r);
                let [whole, shown] = place.map(|of| {
                    [0, 1, 2, 3].map(|side| rect[side % 2] + of[side] * rect[side % 2 + 2])
                });
                let left = self.clips.left_around(view, r);
                let seen = left.map(|left| common(left, shown));
                let measure = Some((&picture, [whole[2] - whole[0], whole[3] - whole[1]]));
                if let Some(size) = seen.and_then(|seen| effective(seen, window, measure)) {
                    self.all.push(Found {
                        element: r,
                        picture: Some(picture),
                        size,
                    });
                }
            }
        }
    }

    /// The texts that lie in lines of its own.
    fn texts(&mut self, r: Ref<Node>, advances: Advances<'_>) {
        let (view, window, mem) = (self.view, self.window, self.view.mem());
        let mut around = None::<[f64; 4]>;
        for text in view.laid().boxes.placed(r) {
            if mem.get(text).is_a(Node_::Element) {
                continue;
            }
            let above = view.around(text).next().unwrap_or(r);
            let style = view.style(above);
            if word(&style, "visibility") != "visible" || !has_ink(&style) {
                continue;
            }
            let corner = view.window().at;
            for rect in view
                .laid()
                .text_rects(text, [0, u32::MAX], corner, advances)
            {
                let own = sides(rect.map(|side| side / view.zoom()));
                around = Some(around.map_or(own, |all| {
                    let [left, top] = [0, 1].map(|axis: usize| all[axis].min(own[axis]));
                    let [right, bottom] = [2, 3].map(|axis: usize| all[axis].max(own[axis]));
                    [left, top, right, bottom]
                }));
            }
        }
        let seen = around.and_then(|around| {
            let left = self.clips.left_in(view, r)?;
            Some(common(left, around))
        });
        if let Some(size) = seen.and_then(|seen| effective(seen, window, None)) {
            self.all.push(Found {
                element: r,
                picture: None,
                size,
            });
        }
    }
}

/// The size of the largest so far.
fn best(s: &Step<'_, '_>, cell: usize) -> Option<f64> {
    let row = (s.at(cell) != Value::HOLE).then(|| s.row(cell))?;
    s.mem.get(row).cells.get(s.mem, 3)?.as_number()
}

/// Whether it is painted for the first time, which counts alone. A picture is another with another address.
fn is_new(interpreter: &Interpreter<'_>, mem: &mut Mem, of: &Found) -> bool {
    let r = vitals::of(interpreter, mem);
    let store = interpreter.store;
    if mem.get(r).painted.is_none() {
        let new = Map::new(mem);
        mem.edit(r).painted = new;
    }
    let (all, key) = (mem.get(r).painted, Value::object(of.element));
    let known = Map::find(store, mem, all, key);
    let known_as = known.and_then(|at| Map::entry(mem, all, at));
    let [mut text, mut address] = known_as.map_or([Value::HOLE; 2], |of| [of.value, of.beside]);
    let cell = match &of.picture {
        Some(picture) => (&mut address, picture.address),
        None => (&mut text, Value::TRUE),
    };
    if *cell.0 == cell.1 {
        return false;
    }
    *cell.0 = cell.1;
    match known {
        Some(at) => Map::set(mem, all, at, text, address),
        None => _ = Map::add(store, mem, all, key, text, address),
    }
    true
}

/// §4.2 "compute a new largest contentful paint candidate" and what follows, of the largest that the frame painted.
fn tells(interpreter: &mut Interpreter<'_>, mem: &mut Mem, best: Ref<Row>) {
    let r = vitals::of(interpreter, mem);
    let cells: Vec<Value> = mem.get(best).cells.iter(mem).collect();
    let number = |i: usize| cells[i].as_number().expect("a number");
    let size = number(3);
    let of = mem.get(r);
    // The text passes over one whose sides are at most 3 pixels longer, and Chrome 159 over none that is larger.
    if size <= of.size {
        return;
    }
    mem.edit(r).size = size;
    let empty = Value::name(interpreter.store.name("").0);
    let element = node::of_value(cells[0]);
    let id = attributes::get(mem, element, QName::plain(Name::ID)).unwrap_or(empty);
    let url = match cells[1] {
        Value::HOLE => empty,
        address => {
            // Chrome 159 has the first hundred letters of a `data:` URL.
            let whole = text::whole(interpreter.store, mem, address).to_string();
            let is_long = whole.starts_with("data:") && whole.len() > 100;
            let whole: String = whole
                .chars()
                .take(if is_long { 100 } else { usize::MAX })
                .collect();
            text::of_str(mem, &whole)
        }
    };
    let painted = Value::number(performance::now(interpreter, mem));
    let loaded = match number(2) {
        0.0 => Value::int(0),
        time => {
            let time = time - crate::tasks::origin(interpreter, mem);
            Value::number(performance::coarse(interpreter, mem, time.max(0.0)))
        }
    };
    let start = performance::seen_now(interpreter, mem);
    let own = [Value::number(size), loaded, id, url, cells[0], painted];
    let of = (Home::LargestContentfulPaint, "largest-contentful-paint");
    let entry = vitals::entry((interpreter, mem), of, ("", start, 0.0), &own);
    vitals::tells(interpreter, mem, Kind::LargestPaint, entry);
}

fn part(call: &Call<'_, '_>, i: u32) -> Value {
    let cells = vitals::cells(call.mem, call.this);
    cells.get(call.mem, i).expect("each part of an entry")
}

const START: u32 = 2;

pub const ENTRY: &[Built] = &[
    does("paintTime", |call| Ok(part(call, PAINTED))),
    does("presentationTime", |call| Ok(part(call, START))),
    does("size", |call| Ok(part(call, SIZE))),
    does("renderTime", |call| Ok(part(call, START))),
    does("loadTime", |call| Ok(part(call, LOADED))),
    does("id", |call| Ok(part(call, ID))),
    does("url", |call| Ok(part(call, URL))),
    does("element", |call| {
        Ok(vitals::exposed(call.mem, part(call, ELEMENT)))
    }),
    // Chrome 159 says nothing of the element.
    does("toJSON", |call| to_json_of(call, |name| name != "element")),
];
