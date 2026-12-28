//! Find in page, as Blink's TextFinder has it: where the words of a person stand in the documents of a window, which of the places they are
//! at, and what becomes of that once they are done. Who runs the page has the bar, and goes from one renderer's documents to the next.
//!
//! Residual. Not covered: what is found only once something is shown for it, `hidden=until-found` and a `details` that is shut (HTML §6.9.2
//! "Interaction with details and hidden=until-found"); a frame that is out of sight in the document around it; the focus that a link gets
//! whose words were found last; and places that a script changes the text of, which stay until the next search. The next diffs build:
//! `beforematch` with what it shows; the frame's container brought into view as well. Absence shows as: words in a shut `details` that are
//! not counted.

use crate::editing::frame_selection;
use crate::frames::{self, Frame};
use crate::member::web;
use crate::view::{self, asked};
use crate::visit::{Happened, happened};
use crate::{page_focus, platform, tasks, window};
use renderer_dom::Tree;
use renderer_dom::node::{self, Node};
use renderer_dom::ranges::{Point, index, position};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::property;
use renderer_js::realm::realm_value;
use renderer_js::text;
use renderer_layout::caret_flow::{Place, Walk};
use renderer_layout::find_buffer::Needle;

/// What a document has of a search: a cell each.
#[derive(Clone, Copy)]
enum Cell {
    /// The parts of its places, in the order of the document: `PART` cells for each.
    Parts,
    /// How many places there are, and which the person is at, from 1 on.
    Count,
    Active,
}

/// Of a part: the text or the field that it is in, from which unit there to which, and which place it is of, from 0 on.
const PART: u32 = 4;

/// How many units a step of the search reads at the most, but for the end of the block that it is in.
const STEP: u64 = 1 << 16;

fn key(interpreter: &Interpreter<'_>) -> renderer_js::store::Name {
    platform::own_name(interpreter.store, "found")
}

/// The search of the document whose realm runs.
fn found(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Ref<Row>> {
    let page = window::document(interpreter, mem);
    let kept = property::kept(interpreter.store, mem, page, key(interpreter))?;
    (kept != Value::NULL).then(|| Row::at(kept))
}

fn cell(mem: &Mem, of: Ref<Row>, cell: Cell) -> Value {
    let cells = *mem.get(of).cells;
    cells.get(mem, cell as u32).expect("a search has each")
}

fn number(mem: &Mem, of: Ref<Row>, at: Cell) -> u32 {
    cell(mem, of, at).as_int().expect("a count") as u32
}

fn set(mem: &mut Mem, of: Ref<Row>, at: Cell, value: Value) {
    let cells = *mem.get(of).cells;
    cells.set(mem, at as u32, value);
}

/// A part of a place: see `PART`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Part {
    pub of: Ref<Node>,
    pub units: [u32; 2],
    pub is_active: bool,
}

/// All of them in the document whose realm runs, for its picture.
pub fn parts(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<Part> {
    let Some(of) = found(interpreter, mem) else {
        return Vec::new();
    };
    let active = number(mem, of, Cell::Active);
    let cells = *mem.get(Row::at(cell(mem, of, Cell::Parts))).cells;
    let all: Vec<Value> = cells.iter(mem).collect();
    let part = |part: &[Value; PART as usize]| {
        let at = |i: usize| part[i].as_int().expect("a unit") as u32;
        Part {
            of: node::of_value(part[0]),
            units: [at(1), at(2)],
            is_active: at(3) + 1 == active,
        }
    };
    all.as_chunks().0.iter().map(part).collect()
}

/// The first part of the place that is the `nth` from 0 on, and the last.
fn ends(mem: &Mem, of: Ref<Row>, nth: u32) -> Option<[[Value; 3]; 2]> {
    let cells = *mem.get(Row::at(cell(mem, of, Cell::Parts))).cells;
    let get = |i: u32| cells.get(mem, i).expect("in the list");
    let count = cells.len() / PART;
    let which = |part: u32| get(part * PART + 3).as_int().expect("a place") as u32;
    // The parts of each stand together, and there are as many as places at least.
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = (low + high) / 2;
        if which(middle) < nth {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    let behind = (low..count).find(|part| which(*part) != nth);
    let last = behind.unwrap_or(count).checked_sub(1)?;
    let part = |part: u32| [0, 1, 2].map(|i| get(part * PART + i));
    (low <= last && which(low) == nth).then(|| [part(low), part(last)])
}

fn unit(of: Value) -> u32 {
    of.as_int().expect("a unit") as u32
}

/// A place of the caret as one in the tree: that of a field is before it.
fn in_tree(mem: &Mem, place: Place) -> Point {
    match place {
        Place::Tree(at) => at,
        Place::Field(field, _) => (mem.get(field).parent(), index(mem, field)),
    }
}

fn is_field(mem: &Mem, r: Ref<Node>) -> bool {
    mem.get(r).is_a(renderer_dom::Kind::Element)
}

/// Where the `nth` begins, as a place in the tree.
fn begins(mem: &Mem, of: Ref<Row>, nth: u32) -> Point {
    let [[r, from, _], _] = ends(mem, of, nth).expect("there are so many");
    let r = node::of_value(r);
    match is_field(mem, r) {
        true => in_tree(mem, Place::Field(r, 0)),
        false => (r, unit(from)),
    }
}

/// The documents of the window whose realm runs that are in this renderer, each before those of its frames.
fn documents(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Vec<Ref<Frame>> {
    let mut all = Vec::new();
    let mut next = vec![frames::current(interpreter, mem)];
    while let Some(frame) = next.pop() {
        if frames::realm_here(mem, frame).is_none() {
            continue;
        }
        all.push(frame);
        let below = frames::inside(interpreter, mem, frame, |interpreter, mem| {
            frames::below(interpreter, mem, window::document(interpreter, mem))
        });
        next.extend(below.into_iter().rev());
    }
    all
}

/// They look for this text from now on: the answer has this number.
pub fn queue(interpreter: &mut Interpreter<'_>, mem: &mut Mem, number: u32, text: &str) {
    let text = text::of_str(mem, text);
    let given = [text, Value::int(number as i32)];
    tasks::queue(interpreter, mem, web(interpreter.store).finds, given);
}

/// They go to the next place, or to the one before with `is_on` not true. `is_anew`: from the end of these documents. `wraps`: behind the last
/// one is the first.
pub fn queue_next(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    number: u32,
    [is_on, is_anew, wraps]: [bool; 3],
) {
    let how = i32::from(is_on) | i32::from(is_anew) << 1 | i32::from(wraps) << 2;
    let given = [Value::int(how), Value::int(number as i32)];
    tasks::queue(interpreter, mem, web(interpreter.store).finds_next, given);
}

/// They are done. `selects`: the place that they were at is what is selected then.
pub fn ends_search(interpreter: &mut Interpreter<'_>, mem: &mut Mem, selects: bool) {
    for frame in documents(interpreter, mem) {
        frames::inside(interpreter, mem, frame, |interpreter, mem| {
            let Some(of) = found(interpreter, mem) else {
                return;
            };
            let nth = number(mem, of, Cell::Active).checked_sub(1);
            let ends = nth.filter(|_| selects).and_then(|nth| ends(mem, of, nth));
            forget(interpreter, mem);
            let Some([[first, from, _], [last, _, to]]) = ends else {
                return;
            };
            let place = |mem: &Mem, r: Value, at: Value| {
                let (r, at) = (node::of_value(r), unit(at));
                match is_field(mem, r) {
                    true => Place::Field(r, at),
                    false => Place::Tree((r, at)),
                }
            };
            let poles = [place(mem, first, from), place(mem, last, to)];
            let is_there =
                |r| renderer_dom::shadow::includes(mem, window::document(interpreter, mem), r);
            if poles.iter().all(|at| is_there(at.node())) {
                let state = frame_selection::of_page(interpreter, mem);
                frame_selection::put(interpreter, mem, state, poles);
            }
        });
    }
}

fn forget(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let page = window::document(interpreter, mem);
    let key = key(interpreter);
    platform::keep(interpreter, mem, page, key, Value::NULL);
    window::drew(interpreter, mem);
}

/// The machine of a search in the documents of this window: `A` has the text and `B` the number of the answer.
pub fn finds(s: &mut Step<'_, '_>) -> Next {
    const DOCUMENTS: usize = OWN;
    const DONE: usize = OWN + 1;
    const COUNT: usize = OWN + 2;
    const GOT: usize = OWN + 3;
    if s.stage() == 0 {
        let all = documents(s.interpreter, s.mem);
        let realms = all
            .into_iter()
            .filter_map(|frame| frames::realm_here(s.mem, frame));
        let realms: Vec<Value> = realms.map(realm_value).collect();
        let realms = List::default().extend(s.mem, realms);
        let realms = Row::value(Row::of(s.mem, realms));
        s.set(DOCUMENTS, realms);
        s.set_number(DONE, 0.0);
        s.set_number(COUNT, 0.0);
        s.set(GOT, Value::int(0));
        return s.to(1);
    }
    let had = f64::from(unit(s.at(GOT)));
    s.set_number(COUNT, s.number(COUNT) + had);
    s.set(GOT, Value::int(0));
    let at = s.number(DONE) as u32;
    s.set_number(DONE, f64::from(at + 1));
    let realms = *s.mem.get(s.row(DOCUMENTS)).cells;
    if let Some(realm) = realms.get(s.mem, at) {
        let searches = Value::int(web(s.interpreter.store).searches.number());
        return s.run(Machine::InRealm, [realm, searches, s.at(A)], GOT, 1);
    }
    let (number, count) = (unit(s.at(B)), s.number(COUNT) as u32);
    let told = Happened::Found {
        number,
        count,
        active: 0,
    };
    happened(s.interpreter, s.mem, || told);
    Next::Return(Value::UNDEFINED)
}

/// The machine of a search in one document: `A` has the text. It gives how many places there are.
pub fn searches(s: &mut Step<'_, '_>) -> Next {
    /// Where the walk goes on: the number of a `caret_flow::Cursor` and its node.
    const WAY: usize = OWN;
    const AT: usize = OWN + 1;
    let page = window::document(s.interpreter, s.mem);
    let words = text::whole(s.interpreter.store, s.mem, s.at(A));
    let words: Vec<u16> = words.to_string().encode_utf16().collect();
    if s.stage() == 0 {
        let parts = Row::value(Row::of(s.mem, List::default()));
        let cells = [parts, Value::int(0), Value::int(0)];
        let cells = List::default().extend(s.mem, cells);
        let new = Row::value(Row::of(s.mem, cells));
        let key = key(s.interpreter);
        platform::keep(s.interpreter, s.mem, page, key, new);
        window::drew(s.interpreter, s.mem);
        s.set(WAY, Value::HOLE);
        return s.to(1);
    }
    let of = found(s.interpreter, s.mem).expect("it was just kept");
    let Some(needle) = Needle::new(&words) else {
        return Next::Return(Value::int(0));
    };
    let from = match s.at(WAY) {
        Value::HOLE => None,
        way => Some((unit(way), s.object(AT))),
    };
    let step = need!(asked(s, page, |view| {
        let mut walk = Walk::over_all(view.laid(), page);
        let mut all = Vec::new();
        let mut flow = match from {
            Some(from) => walk.flow_from(from),
            None => walk.end(false),
        };
        while let Some(own) = &flow {
            all.extend(walk.finds(&needle, own));
            if walk.work > STEP {
                break;
            }
            flow = walk.next(own, true);
        }
        let behind = flow.and_then(|flow| flow.behind());
        (all, behind, walk.work)
    }));
    let Some((all, behind, work)) = step else {
        return Next::Return(Value::int(0));
    };
    s.work.charge(work);
    let had = number(s.mem, of, Cell::Count);
    let count = had + all.len() as u32;
    let cells: Vec<Value> = (had..)
        .zip(all)
        .flat_map(|(nth, parts)| {
            parts.into_iter().flat_map(move |(r, [from, to])| {
                let units = [from, to, nth].map(|of| Value::int(of as i32));
                std::iter::once(Value::object(r)).chain(units)
            })
        })
        .collect();
    let parts = Row::at(cell(s.mem, of, Cell::Parts));
    let more = std::mem::take(&mut s.mem.edit(parts).cells).extend(s.mem, cells);
    s.mem.edit(parts).cells = more;
    set(s.mem, of, Cell::Count, Value::int(count as i32));
    match behind {
        Some((way, at)) => {
            s.set(WAY, Value::int(way as i32));
            s.set(AT, Value::object(at));
            Next::More
        }
        None => Next::Return(Value::int(count as i32)),
    }
}

/// Which place of the document whose realm runs is the next, or the one before: behind the one that the person is at or what is selected,
/// or from its first or its last.
fn next_in(interpreter: &Interpreter<'_>, mem: &Mem, is_on: bool, is_anew: bool) -> Option<u32> {
    let of = found(interpreter, mem)?;
    let count = number(mem, of, Cell::Count);
    let end = || if is_on { 0 } else { count.wrapping_sub(1) };
    let nth = if is_anew {
        end()
    } else {
        // What was selected since goes before the place that was the last.
        let state = frame_selection::found(interpreter, mem);
        let places = state.and_then(|state| frame_selection::places(interpreter, mem, state));
        let places = places.map(|places| places.map(|place| in_tree(mem, place)));
        match (places, number(mem, of, Cell::Active).checked_sub(1)) {
            (Some([a, b]), _) => {
                let from = if position(mem, a, b).is_gt() { b } else { a };
                let (mut low, mut high) = (0, count);
                while low < high {
                    let middle = (low + high) / 2;
                    match position(mem, begins(mem, of, middle), from).is_lt() {
                        true => low = middle + 1,
                        false => high = middle,
                    }
                }
                if is_on { low } else { low.wrapping_sub(1) }
            }
            (None, Some(now)) if is_on => now + 1,
            (None, Some(now)) => now.wrapping_sub(1),
            (None, None) => end(),
        }
    };
    (nth < count).then_some(nth)
}

/// The machine that goes to another place: `A` has how, as `queue_next` wrote it, and `B` the number of the answer.
pub fn finds_next(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    if s.stage() != 0 {
        return Next::Return(Value::UNDEFINED);
    }
    let how = unit(s.at(A));
    let [is_on, is_anew, wraps] = [1, 2, 4].map(|bit| how & bit != 0);
    let all = documents(s.interpreter, s.mem);
    let mut active = None;
    for (at, frame) in all.iter().enumerate() {
        frames::inside(s.interpreter, s.mem, *frame, |interpreter, mem| {
            let of = found(interpreter, mem);
            if of.is_some_and(|of| number(mem, of, Cell::Active) != 0) {
                active = Some(at);
            }
        });
    }
    // From the one that the person is in.
    let focused = page_focus::focused(s.interpreter, s.mem);
    let focused = focused.and_then(|focused| all.iter().position(|frame| *frame == focused));
    let last = all.len() - 1;
    let first = match (is_anew, active.or(focused)) {
        (true, _) | (_, None) => {
            if is_on {
                0
            } else {
                last
            }
        }
        (_, Some(at)) => at,
    };
    let order: Vec<usize> = match is_on {
        true => (first..=last).chain(0..=first).collect(),
        false => (0..=first).rev().chain((first..=last).rev()).collect(),
    };
    let own = if is_on { last - first } else { first } + 1;
    let tried = order.len();
    let tried = if wraps { tried } else { own };
    let mut to = None;
    for (step, at) in order[..tried].iter().enumerate() {
        let is_new = is_anew || step > 0;
        let next = |interpreter: &mut Interpreter<'_>, mem: &mut Mem| {
            next_in(interpreter, mem, is_on, is_new)
        };
        if let Some(nth) = frames::inside(s.interpreter, s.mem, all[*at], next) {
            to = Some((*at, nth));
            break;
        }
    }
    let (mut before, mut count) = (0, 0);
    for (at, frame) in all.iter().enumerate() {
        frames::inside(s.interpreter, s.mem, *frame, |interpreter, mem| {
            let Some(of) = found(interpreter, mem) else {
                return;
            };
            let own = number(mem, of, Cell::Count);
            count += own;
            let is_it = to.filter(|(to, _)| *to == at);
            if to.is_some_and(|(to, _)| at < to) {
                before += own;
            }
            let now = is_it.map_or(0, |(_, nth)| nth + 1);
            if number(mem, of, Cell::Active) != now {
                set(mem, of, Cell::Active, Value::int(now as i32));
                window::drew(interpreter, mem);
            }
            // The next goes on from there, and not from what was selected.
            if let Some(state) = is_it.and_then(|_| frame_selection::found(interpreter, mem)) {
                frame_selection::clear(interpreter, mem, state);
            }
        });
    }
    let told = Happened::Found {
        number: unit(s.at(B)),
        count,
        active: to.map_or(0, |(_, nth)| before + nth + 1),
    };
    happened(s.interpreter, s.mem, || told);
    let realm = to.and_then(|(at, _)| frames::realm_here(s.mem, all[at]));
    let Some(realm) = realm else {
        return Next::Return(Value::UNDEFINED);
    };
    let shows = Value::int(web(s.interpreter.store).shows_found.number());
    s.run(Machine::InRealm, [realm_value(realm), shows], GOT, 1)
}

/// Brings the place that the person is at into view, in the document whose realm runs.
pub fn shows_found(s: &mut Step<'_, '_>) -> Next {
    let of = found(s.interpreter, s.mem).expect("it was found there");
    let nth = number(s.mem, of, Cell::Active) - 1;
    let [[r, from, to], _] = ends(s.mem, of, nth).expect("there are so many");
    let r = node::of_value(r);
    let part = (!is_field(s.mem, r)).then(|| [unit(from), unit(to)]);
    view::bring_part(s, (r, part), "instant", ["if-needed"; 2], false)
}
