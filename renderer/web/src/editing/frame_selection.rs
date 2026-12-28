//! The one selection of a page, as Blink's FrameSelection: in the document it is a live range and the way it goes, and in a field what that
//! says of itself (HTML §4.10.20 APIs for the text control selections). Pointer, keys and scripts set it here.
//!
//! Residual. Not covered: a selection that begins in one tree and ends in another, whose end stays where the other begins, as Blink's has;
//! and the text of what a shadow tree shows. The next diff builds: the text of a selection by the boxes. Absence shows as: what was copied
//! from a component that comes without the text in it.

use crate::control;
use crate::editing::edits;
use crate::editing::steps::{self, By, Place, Way};
use crate::editing::undo;
use crate::inner_text::For;
use crate::member::web;
use crate::platform;
use crate::range::{self, ends};
use crate::state::States;
use crate::target::OUTSIDE;
use crate::{boxes, document, event, focus, inner_text, page_focus, tasks, window};
use renderer_dom::Tree;
use renderer_dom::control::flag;
use renderer_dom::focus as kept;
use renderer_dom::node::{self, Changes, Node};
use renderer_dom::ranges::{self, Point, index, length, position};
use renderer_dom::shadow;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Early, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::property;
use renderer_js::store::Store;
use std::cmp::Ordering;

/// Its state: a cell each.
#[derive(Clone, Copy)]
enum Cell {
    /// The range as an object, or null.
    Range,
    /// Whether it goes backwards.
    Back,
    /// Whether its event waits.
    Waits,
    /// How far right the next step by lines goes on from, or a hole.
    Across,
    /// The field that it is in, or null.
    Field,
    /// Whether a script has the range, which is its own from then on.
    Given,
    /// What a press chose it by, a number of `BY`.
    By,
    /// And the first that it chose: a live range or a hole, and in a field the units from the one to before the other.
    First,
    From,
    To,
    /// What a press of the pointer that goes on does to it, the box that a drag scrolls, where the pointer is, and whether the next turn of
    /// that scrolling is on its way: `selection_controller`.
    Press,
    Scrolls,
    PointX,
    PointY,
    Turns,
}

const BY: [By; 3] = [By::Character, By::Word, By::Paragraph];

pub type State = Ref<Row>;

/// The object that scripts have of it, made for the first who asks.
pub fn object(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Value {
    let page = window::document(interpreter, mem);
    let key = platform::own_name(interpreter.store, "selection");
    if let Some(kept) = interpreter.own_name(mem, page, key) {
        return kept.value;
    }
    let mut cells = [Value::HOLE; Cell::Turns as usize + 1];
    for cell in [Cell::Range, Cell::Field] {
        cells[cell as usize] = Value::NULL;
    }
    for cell in [Cell::Back, Cell::Waits, Cell::Given, Cell::Turns] {
        cells[cell as usize] = Value::FALSE;
    }
    for cell in [Cell::By, Cell::From, Cell::To, Cell::Press] {
        cells[cell as usize] = Value::int(0);
    }
    let state = List::default().extend(mem, cells);
    let state = Row::value(Row::of(mem, state));
    let r = platform::make(interpreter, mem, Home::Selection, state);
    platform::keep(interpreter, mem, page, key, Value::object(r));
    Value::object(r)
}

/// The state behind an object of a selection.
pub fn state(mem: &Mem, r: Ref<Object>) -> State {
    Row::at(platform::state(mem, r))
}

/// That of the page.
pub fn of_page(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> State {
    let object = object(interpreter, mem);
    state(mem, object.as_object().expect("a selection"))
}

/// The same, or none for a page of which nothing was ever selected.
pub fn found(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<State> {
    let page = window::document(interpreter, mem);
    let key = platform::own_name(interpreter.store, "selection");
    let kept = property::kept(interpreter.store, mem, page, key)?;
    Some(state(mem, kept.as_object().expect("a selection")))
}

fn cell(mem: &Mem, state: State, cell: Cell) -> Value {
    let cells = *mem.get(state).cells;
    cells.get(mem, cell as u32).expect("a selection has each")
}

fn set_cell(mem: &mut Mem, state: State, cell: Cell, value: Value) {
    let cells = *mem.get(state).cells;
    cells.set(mem, cell as u32, value);
}

/// The range that is selected, as long as it lies in the page.
fn range(interpreter: &Interpreter<'_>, mem: &Mem, state: State) -> Option<Value> {
    let range = cell(mem, state, Cell::Range);
    let r = range.as_object()?;
    let [start, _] = ends(mem, range::state(mem, r));
    is_in_page(interpreter, mem, start.0).then_some(range)
}

fn is_in_page(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> bool {
    shadow::includes(mem, window::document(interpreter, mem), r)
}

/// The field that the selection is in.
pub fn field(interpreter: &Interpreter<'_>, mem: &Mem, state: State) -> Option<Ref<Node>> {
    let field = node::of_value(match cell(mem, state, Cell::Field) {
        Value::NULL => return None,
        field => field,
    });
    let states = States {
        store: interpreter.store,
        mem,
    };
    let is_one = is_in_page(interpreter, mem, field) && takes(states, field);
    is_one.then_some(field)
}

/// Whether an element is a field whose text a person selects.
pub fn takes(states: States<'_>, r: Ref<Node>) -> bool {
    const DATES: [&str; 5] = ["date", "datetime-local", "month", "time", "week"];
    let is_one = states.is_one(r, &["textarea"])
        || states.is_one(r, &["input"]) && !states.is_input(r, &DATES);
    is_one && focus::takes_text(states, r)
}

/// Where the selection of a field is, and whether it goes backwards.
pub fn in_field(store: &Store, mem: &Mem, field: Ref<Node>) -> ([u32; 2], bool) {
    let states = States { store, mem };
    let (from, to) = states.chosen(field, states.written_in(field).len() as u32);
    let held = node::control(mem, field);
    (
        [from, to],
        held.is_some_and(|held| held.has(flag::BACKWARD)),
    )
}

/// Where the page draws a caret: FrameCaret::ShouldShowCaret, in the field that has the focus, or in a host that it is in or on.
pub fn caret(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Place> {
    let (store, page) = (interpreter.store, window::document(interpreter, mem));
    if !page_focus::has(interpreter, mem) {
        return None;
    }
    if let Some((field, at)) = boxes::caret(store, mem, page) {
        return Some(Place::Field(field, at));
    }
    let [anchor, focus] = places(interpreter, mem, found(interpreter, mem)?)?;
    let states = States { store, mem };
    let host = edits::host_of(states, anchor).filter(|_| anchor == focus)?;
    let focused = kept::focused(mem, page)?;
    let mut path = std::iter::successors(Some(anchor.node()), |r| states.parent(*r));
    let inside = path.by_ref().take_while(|r| *r != host);
    let mut all = inside.chain([host]);
    all.any(|r| r == focused).then_some(anchor)
}

/// From where to where the selection goes: its anchor and its focus.
pub fn places(interpreter: &Interpreter<'_>, mem: &Mem, state: State) -> Option<[Place; 2]> {
    let (mut all, is_back) = match field(interpreter, mem, state) {
        Some(field) => {
            let (ends, is_back) = in_field(interpreter.store, mem, field);
            (ends.map(|at| Place::Field(field, at)), is_back)
        }
        None => {
            let range = range(interpreter, mem, state)?;
            let ends = ends(mem, range::state(mem, range.as_object()?));
            let is_back = cell(mem, state, Cell::Back) == Value::TRUE;
            (ends.map(Place::Tree), is_back)
        }
    };
    if is_back {
        all.reverse();
    }
    Some(all)
}

/// The anchor and the focus as scripts of the page see them: of what is in a field or in a shadow tree the place of that.
pub fn poles(interpreter: &Interpreter<'_>, mem: &Mem, state: State) -> Option<[Point; 2]> {
    let places = places(interpreter, mem, state)?;
    let page = window::document(interpreter, mem);
    Some(places.map(|place| {
        let mut at = match place {
            Place::Tree(at) => at,
            Place::Field(field, _) => around(mem, field),
        };
        while shadow::root_of(mem, at.0) != page {
            let root = shadow::root_of(mem, at.0);
            at = around(mem, mem.get(root).host());
        }
        at
    }))
}

/// The place before a node.
fn around(mem: &Mem, r: Ref<Node>) -> Point {
    (mem.get(r).parent(), index(mem, r))
}

/// Whether anything is selected, and no caret alone.
pub fn is_range(interpreter: &Interpreter<'_>, mem: &Mem, state: State) -> bool {
    places(interpreter, mem, state).is_some_and(|[anchor, focus]| anchor != focus)
}

/// Whether the focus is before the anchor.
pub fn is_back(interpreter: &Interpreter<'_>, mem: &Mem, state: State) -> bool {
    let places = places(interpreter, mem, state);
    places.is_some_and(|[anchor, focus]| order(mem, anchor, focus).is_gt())
}

/// Its range as a script has it, which is live from then on.
pub fn given_range(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    state: State,
) -> Option<Value> {
    let own = range(interpreter, mem, state).filter(|_| field(interpreter, mem, state).is_none());
    let [one, other] = poles(interpreter, mem, state)?;
    if let Some(range) = own {
        let start = ends(mem, range::state(mem, range.as_object()?))[0];
        if one == start || other == start {
            set_cell(mem, state, Cell::Given, Value::TRUE);
            return Some(range);
        }
    }
    Some(range::make(interpreter, mem, one, one))
}

/// Has a script's range be what is selected, or nothing for null.
pub fn set_range(interpreter: &Interpreter<'_>, mem: &mut Mem, state: State, range: Value) {
    let old = places(interpreter, mem, state);
    set_cell(mem, state, Cell::Range, range);
    set_cell(mem, state, Cell::Given, Value::TRUE);
    set_cell(mem, state, Cell::Back, Value::FALSE);
    changes(interpreter, mem, state, old, None);
}

/// The selection was made another: it is no more in the field that it was in, unless it is in this one, and its event waits.
fn changes(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    state: State,
    old: Option<[Place; 2]>,
    field: Option<Ref<Node>>,
) {
    set_cell(
        mem,
        state,
        Cell::Field,
        field.map_or(Value::NULL, Value::object),
    );
    set_cell(mem, state, Cell::By, Value::int(0));
    if places(interpreter, mem, state) != old {
        set_cell(mem, state, Cell::Across, Value::HOLE);
        window::drew(interpreter, mem);
        match field {
            Some(field) => tells_of(interpreter, mem, field),
            None => schedule(interpreter, mem, state),
        }
    }
}

/// Nothing is selected in the document. A field keeps what is chosen in it.
pub fn clear(interpreter: &Interpreter<'_>, mem: &mut Mem, state: State) {
    let old = places(interpreter, mem, state);
    set_cell(mem, state, Cell::Range, Value::NULL);
    changes(interpreter, mem, state, old, None);
}

/// Has the selection go from a place to another, in the document or in one field.
pub fn put(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    state: State,
    [anchor, focus]: [Place; 2],
) {
    let old = places(interpreter, mem, state);
    match (anchor, focus) {
        (Place::Field(field, from), Place::Field(_, to)) => {
            let own = (from.min(to), from.max(to));
            place(mem, field, own, from > to);
            Changes::note(mem, field);
            changes(interpreter, mem, state, old, Some(field));
        }
        (Place::Tree(anchor), Place::Tree(focus)) => {
            let is_back = position(mem, anchor, focus).is_gt();
            let [start, end] = if is_back {
                [focus, anchor]
            } else {
                [anchor, focus]
            };
            // Of a range that no script has nobody sees that it is the same.
            let is_given = cell(mem, state, Cell::Given) == Value::TRUE;
            match range(interpreter, mem, state).filter(|_| !is_given) {
                Some(range) => {
                    let range = range::state(mem, range.as_object().expect("a range"));
                    ranges::set(mem, range, start, end);
                }
                None => {
                    let range = range::make(interpreter, mem, start, end);
                    set_cell(mem, state, Cell::Range, range);
                    set_cell(mem, state, Cell::Given, Value::FALSE);
                }
            }
            set_cell(mem, state, Cell::Back, Value::boolean(is_back));
            changes(interpreter, mem, state, old, None);
        }
        _ => unreachable!("both ends are in one field or in none"),
    }
}

fn place(mem: &mut Mem, field: Ref<Node>, at: (u32, u32), is_back: bool) {
    control::place(mem, field, Some(at));
    let way = if is_back {
        flag::BACKWARD
    } else {
        flag::FORWARD
    };
    node::control_mut(mem, field).set(way, true);
}

/// Has the selection of a field be there, for a script or for what was written in it.
pub fn choose(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    field: Ref<Node>,
    at: (u32, u32),
    is_back: bool,
) -> bool {
    let old = in_field(interpreter.store, mem, field);
    place(mem, field, at, is_back);
    is_other(interpreter, mem, field, old)
}

/// Has it be nowhere until something makes one, since the field has another value by a script. `was`: where it was before that.
pub fn forget(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    field: Ref<Node>,
    was: ([u32; 2], bool),
) {
    control::place(mem, field, None);
    is_other(interpreter, mem, field, was);
}

/// Tells of the selection of a field if it was another.
fn is_other(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    field: Ref<Node>,
    old: ([u32; 2], bool),
) -> bool {
    let is_new = in_field(interpreter.store, mem, field) != old;
    if is_new {
        Changes::note(mem, field);
        if let Some(state) = found(interpreter, mem) {
            set_cell(mem, state, Cell::Across, Value::HOLE);
        }
        tells_of(interpreter, mem, field);
    }
    is_new
}

/// The field has the focus, and the selection of the page is the one in it.
pub fn enters(interpreter: &mut Interpreter<'_>, mem: &mut Mem, field: Ref<Node>) {
    let state = of_page(interpreter, mem);
    let old = places(interpreter, mem, state);
    changes(interpreter, mem, state, old, Some(field));
}

/// This field has the focus by a press, by which another lets go of the selection of the page.
pub fn leaves(interpreter: &Interpreter<'_>, mem: &mut Mem, new: Ref<Node>) {
    if let Some(state) = found(interpreter, mem)
        && field(interpreter, mem, state).is_some_and(|field| field != new)
    {
        set_cell(mem, state, Cell::Range, Value::NULL);
        set_cell(mem, state, Cell::Field, Value::NULL);
    }
}

/// How far right the last step by lines left it, until the selection is another.
fn across(mem: &Mem, state: State) -> Option<f64> {
    cell(mem, state, Cell::Across).as_number()
}

/// By what a press chose the selection, and the first that it chose.
pub fn first(interpreter: &Interpreter<'_>, mem: &Mem, state: State) -> Option<([Place; 2], By)> {
    let by = cell(mem, state, Cell::By).as_int().expect("a number");
    let by = BY[by as usize];
    if let Some(field) = field(interpreter, mem, state) {
        let unit = |of| cell(mem, state, of).as_int().expect("a number") as u32;
        let ends = [Cell::From, Cell::To].map(|of| Place::Field(field, unit(of)));
        return Some((ends, by));
    }
    let first = match cell(mem, state, Cell::First) {
        Value::HOLE => return None,
        first => Row::at(first),
    };
    let ends = ends(mem, first);
    let is_there = is_in_page(interpreter, mem, ends[0].0);
    is_there.then(|| (ends.map(Place::Tree), by))
}

/// Notes them, once the selection is there.
pub fn set_first(mem: &mut Mem, state: State, first: [Place; 2], by: By) {
    let by = BY.iter().position(|of| *of == by).expect("one of these");
    set_cell(mem, state, Cell::By, Value::int(by as i32));
    match first {
        [Place::Tree(start), Place::Tree(end)] => match cell(mem, state, Cell::First) {
            Value::HOLE => {
                let new = Row::value(ranges::live(mem, start, end));
                set_cell(mem, state, Cell::First, new);
            }
            own => ranges::set(mem, Row::at(own), start, end),
        },
        [Place::Field(_, from), Place::Field(_, to)] => {
            set_cell(mem, state, Cell::From, Value::int(from as i32));
            set_cell(mem, state, Cell::To, Value::int(to as i32));
        }
        _ => unreachable!("both ends are in one field or in none"),
    }
}

/// What a press that goes on does: `selection_controller`.
pub fn press(mem: &Mem, state: State) -> i32 {
    cell(mem, state, Cell::Press).as_int().expect("a number")
}

pub fn set_press(mem: &mut Mem, state: State, press: i32) {
    set_cell(mem, state, Cell::Press, Value::int(press));
}

/// What a drag scrolls, and where the pointer is.
pub fn dragged(mem: &Mem, state: State) -> Option<(Ref<Node>, [f64; 2])> {
    let of = match cell(mem, state, Cell::Scrolls) {
        Value::HOLE => return None,
        of => node::of_value(of),
    };
    let side = |of| cell(mem, state, of).as_number().expect("a number");
    Some((of, [side(Cell::PointX), side(Cell::PointY)]))
}

pub fn set_dragged(mem: &mut Mem, state: State, of: Ref<Node>, at: [f64; 2]) {
    set_cell(mem, state, Cell::Scrolls, Value::object(of));
    set_cell(mem, state, Cell::PointX, Value::number(at[0]));
    set_cell(mem, state, Cell::PointY, Value::number(at[1]));
}

/// Whether the next turn of its scrolling is on its way, and has it be so or not.
pub fn turns(mem: &mut Mem, state: State, to: bool) -> bool {
    let was = cell(mem, state, Cell::Turns) == Value::TRUE;
    set_cell(mem, state, Cell::Turns, Value::boolean(to));
    was
}

/// Selection API §4.6 "schedule a selectionchange event" on the document.
pub fn schedule(interpreter: &Interpreter<'_>, mem: &mut Mem, state: State) {
    if cell(mem, state, Cell::Waits) == Value::TRUE {
        return;
    }
    set_cell(mem, state, Cell::Waits, Value::TRUE);
    let machine = web(interpreter.store).selection_changed;
    tasks::queue(interpreter, mem, machine, [Row::value(state)]);
}

/// The same on a field.
fn tells_of(interpreter: &Interpreter<'_>, mem: &mut Mem, field: Ref<Node>) {
    let held = node::control_mut(mem, field);
    if held.has(flag::TELLS) {
        return;
    }
    held.set(flag::TELLS, true);
    let machine = web(interpreter.store).field_selection_changed;
    tasks::queue(interpreter, mem, machine, [Value::object(field)]);
}

/// The task: `selectionchange` at the document, for the selection of the state in `A`.
pub fn tell(s: &mut Step<'_, '_>) -> Next {
    let state = s.row(A);
    set_cell(s.mem, state, Cell::Waits, Value::FALSE);
    let page = window::document(s.interpreter, s.mem);
    let kind = Value::name(s.interpreter.store.name("selectionchange").0);
    s.run_last(web(s.interpreter.store).fire, [Value::object(page), kind])
}

/// The same at the field in `A`.
pub fn tell_field(s: &mut Step<'_, '_>) -> Next {
    let field = s.object(A);
    node::control_mut(s.mem, field).set(flag::TELLS, false);
    let flags = event::flag::BUBBLES | event::flag::COMPOSED;
    let given = bubbling(s, field, "selectionchange", flags);
    s.run_last(web(s.interpreter.store).dispatch, given)
}

/// HTML §4.10.20: `select` at the field in `A`.
pub fn tell_select(s: &mut Step<'_, '_>) -> Next {
    let given = bubbling(s, s.object(A), "select", event::flag::BUBBLES);
    s.run_last(web(s.interpreter.store).dispatch, given)
}

/// What `dispatch` is given for an event of this type at a node.
pub fn bubbling(s: &mut Step<'_, '_>, at: Ref<Node>, kind: &str, flags: u16) -> [Value; 3] {
    let new = event::create(s.interpreter, s.mem, Home::Event, kind, flags, &[]);
    [Value::object(new), Value::object(at), Value::int(OUTSIDE)]
}

/// A script gave the range other ends, by which the selection may be another.
pub fn changed_by(interpreter: &mut Interpreter<'_>, mem: &mut Mem, range: Value) {
    let Some(state) = found(interpreter, mem) else {
        return;
    };
    if cell(mem, state, Cell::Range) == range && field(interpreter, mem, state).is_none() {
        window::drew(interpreter, mem);
        schedule(interpreter, mem, state);
    }
}

/// How two places stand to each other, both in one field or in one tree.
pub fn order(mem: &Mem, a: Place, b: Place) -> Ordering {
    match (a, b) {
        (Place::Tree(a), Place::Tree(b)) => position(mem, a, b),
        (Place::Field(_, a), Place::Field(_, b)) => a.cmp(&b),
        _ => unreachable!("both ends are in one field or in none"),
    }
}

/// The place in the tree of an anchor that is the nearest to a focus in another, as Blink's SelectionAdjuster has it: what is around the
/// tree of the focus, or the end of the anchor's own.
pub fn joined(store: &Store, mem: &Mem, anchor: Point, focus: Point) -> Point {
    let root = |at: Point| shadow::root_of(mem, at.0);
    let out = |at: Point| {
        mem.get(root(at))
            .host()
            .some()
            .map(|host| around(mem, host))
    };
    let own = root(anchor);
    let mut at = focus;
    while root(at) != own {
        let Some(next) = out(at) else {
            // The anchor's tree is within the one that the focus is in, or in another in that.
            let above = std::iter::successors(Some(anchor), |at| out(*at));
            let above = above.last().expect("the anchor is one");
            return match position(mem, focus, above).is_le() {
                true => (own, 0),
                false => (own, length(store, mem, own)),
            };
        };
        at = next;
    }
    if at != focus && position(mem, anchor, at).is_le() {
        at.1 += 1;
    }
    at
}

/// The two ends of what is selected, in the tree's order.
pub fn in_order(interpreter: &Interpreter<'_>, mem: &Mem, state: State) -> Option<[Place; 2]> {
    let [anchor, focus] = places(interpreter, mem, state)?;
    Some(match order(mem, anchor, focus).is_gt() {
        true => [focus, anchor],
        false => [anchor, focus],
    })
}

/// What is selected as text: Selection API §3 "stringifier", or that for the clipboard.
pub fn text(s: &mut Step<'_, '_>, state: State, reads: For) -> Early<Vec<u16>> {
    let Some([start, end]) = in_order(s.interpreter, s.mem, state) else {
        return Ok(Vec::new());
    };
    match (start, end) {
        (Place::Field(field, from), Place::Field(_, to)) => {
            let states = States {
                store: s.interpreter.store,
                mem: s.mem,
            };
            let is_secret = states.is_input(field, &["password"]);
            let mut units = states.written_in(field)[from as usize..to as usize].to_vec();
            if is_secret {
                units.fill(0x2022);
            }
            Ok(units)
        }
        (Place::Tree(start), Place::Tree(end)) => inner_text::of_range(s, [start, end], reads),
        _ => unreachable!("both ends are in one field or in none"),
    }
}

/// Selection API §3 `modify()`: moves the caret by a step, or the focus alone.
pub fn modify(s: &mut Step<'_, '_>, state: State, extends: bool, by: By, way: Way) -> Early<()> {
    let Some([anchor, focus]) = places(s.interpreter, s.mem, state) else {
        return Ok(());
    };
    if !extends && by == By::Character && anchor != focus {
        // What is selected ends in the caret at its side.
        let is_on = matches!(way, Way::Forward | Way::Right);
        let end = if is_on == is_back(s.interpreter, s.mem, state) {
            anchor
        } else {
            focus
        };
        put(s.interpreter, s.mem, state, [end, end]);
        return Ok(());
    }
    let across = across(s.mem, state);
    let Some((to, across)) = steps::next(s, focus, by, way, across)? else {
        return Ok(());
    };
    let poles = match extends {
        true => adjusted(s, [anchor, to])?,
        false => [to, to],
    };
    put(s.interpreter, s.mem, state, poles);
    if let Some(across) = across {
        set_cell(s.mem, state, Cell::Across, Value::number(across));
    }
    Ok(())
}

/// The poles of a selection that a person or a step made, whose ends are where Chrome 159 puts them.
pub fn adjusted(s: &mut Step<'_, '_>, [anchor, focus]: [Place; 2]) -> Early<[Place; 2]> {
    if anchor == focus || matches!(anchor, Place::Field(..)) {
        return Ok([anchor, focus]);
    }
    let is_back = order(s.mem, anchor, focus).is_gt();
    let turned = |[one, other]: [Place; 2]| if is_back { [other, one] } else { [one, other] };
    let found = steps::ends(s, turned([anchor, focus]))?;
    // Where nothing lies between them the two would come by each other.
    match order(s.mem, found[0], found[1]).is_le() {
        true => Ok(turned(found)),
        false => Ok([anchor, focus]),
    }
}

/// Selects all of a field, or of the host that this element is in, or of the document. What is selected in a host elsewhere is hidden.
fn select_all(
    s: &mut Step<'_, '_>,
    state: State,
    at: Ref<Node>,
    field: Option<Ref<Node>>,
) -> Early<()> {
    let all = match field {
        Some(field) => {
            let states = States {
                store: s.interpreter.store,
                mem: s.mem,
            };
            let length = states.written_in(field).len() as u32;
            Some([Place::Field(field, 0), Place::Field(field, length)])
        }
        None => {
            let states = States {
                store: s.interpreter.store,
                mem: s.mem,
            };
            let own = Place::Tree((at, 0));
            let at = match edits::host_of(states, own) {
                Some(_) => Some(own),
                None if edits::host(s.interpreter, s.mem).is_some() => None,
                None => places(s.interpreter, s.mem, state).map(|places| places[0]),
            };
            steps::all(s, at)?
        }
    };
    if let Some(all) = all {
        put(s.interpreter, s.mem, state, all);
    }
    Ok(())
}

/// Ctrl and A, with the element that has the keys in `A`: `selectstart`, and then all is selected.
pub fn selects_all(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    let at = s.object(A);
    let states = States {
        store: s.interpreter.store,
        mem: s.mem,
    };
    let field = Some(at).filter(|at| takes(states, *at));
    let page = window::document(s.interpreter, s.mem);
    let host = || edits::host_of(states, Place::Tree((at, 0)));
    let body = || document::body(s.mem, page).some();
    let at = field.or_else(host).or_else(body).unwrap_or(at);
    let state = of_page(s.interpreter, s.mem);
    match s.stage() {
        0 => {
            let flags = event::flag::BUBBLES | event::flag::CANCELABLE;
            let given = bubbling(s, at, "selectstart", flags);
            s.run(web(s.interpreter.store).dispatch, given, GOT, 1)
        }
        _ if s.at(GOT) == Value::FALSE => Next::Return(Value::UNDEFINED),
        _ => {
            renderer_js::need!(select_all(s, state, at, field));
            match field {
                Some(field) => {
                    let machine = web(s.interpreter.store).selected;
                    s.run_last(machine, [Value::object(field)])
                }
                None => match focus::follows(s.interpreter, s.mem) {
                    Some(given) => s.run_last(web(s.interpreter.store).refocus, given),
                    None => Next::Return(Value::UNDEFINED),
                },
            }
        }
    }
}

/// What a key does to the selection.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Moves {
    /// It is none that moves it here.
    No,
    Moved,
    /// Something is selected in the field now, which is said at that.
    Selects,
}

/// Has a key move the caret of the field that the keys go to, or the end of a selection with Shift: the commands of Blink's EditingBehavior
/// for a system other than macOS.
pub fn key(
    s: &mut Step<'_, '_>,
    at: Ref<Node>,
    key: &str,
    keys: crate::visit::Keys,
) -> Early<Moves> {
    if keys.alt || keys.meta {
        return Ok(Moves::No);
    }
    let states = States {
        store: s.interpreter.store,
        mem: s.mem,
    };
    let is_field = takes(states, at);
    let is_far = keys.control;
    let (by, way) = match key {
        "ArrowLeft" | "ArrowRight" => {
            let by = if is_far { By::Word } else { By::Character };
            (
                by,
                if key == "ArrowLeft" {
                    Way::Left
                } else {
                    Way::Right
                },
            )
        }
        "ArrowUp" | "ArrowDown" => {
            let by = if is_far { By::Paragraph } else { By::Line };
            (
                by,
                if key == "ArrowUp" {
                    Way::Back
                } else {
                    Way::Forward
                },
            )
        }
        "Home" | "End" => {
            let by = if is_far { By::DocumentEnd } else { By::LineEnd };
            (
                by,
                if key == "Home" {
                    Way::Back
                } else {
                    Way::Forward
                },
            )
        }
        _ => return Ok(Moves::No),
    };
    let state = of_page(s.interpreter, s.mem);
    // What nobody writes in has no caret to be seen, so the keys move the end of what is selected alone.
    let is_open = is_field || edits::host(s.interpreter, s.mem).is_some();
    let has_place = is_open || keys.shift && is_range(s.interpreter, s.mem, state);
    if !has_place {
        return Ok(Moves::No);
    }
    let old = places(s.interpreter, s.mem, state);
    modify(s, state, keys.shift, by, way)?;
    let is_new = places(s.interpreter, s.mem, state) != old;
    undo::closes(s.interpreter, s.mem);
    Ok(
        match is_field && is_new && is_range(s.interpreter, s.mem, state) {
            true => Moves::Selects,
            false => Moves::Moved,
        },
    )
}
