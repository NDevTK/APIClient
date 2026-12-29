//! What the pointer selects, as Blink's SelectionController: a press puts the caret or chooses a word or a paragraph, a drag goes on from
//! there by the same, and a release behind a press on what is selected lets go of that. The orders are Chrome 159's.
//!
//! A drag scrolls what it began in while the pointer is near its edge or beyond.
//!
//! What is selected is dragged by a press on it that goes on: see `drag`.

use crate::activation;
use crate::boxes::Port;
use crate::editing::frame_selection::{self, State, adjusted, order};
use crate::editing::steps::{self, By, Place};
use crate::editing::{edits, undo};
use crate::event;
use crate::focus;
use crate::member::web;
use crate::state::States;
use crate::tasks;
use crate::view::{self, asked, asked_with};
use crate::window;
use renderer_dom::Tree;
use renderer_dom::node::{self, Node};
use renderer_dom::ranges::index;
use renderer_dom::shadow;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Early, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row};
use renderer_layout::caret::Caret;
use renderer_layout::style::{Outer, word};

/// What a press that goes on does: nothing, or it waits for a release where something is selected, or selects, which a listener may have
/// refused until now.
const NOTHING: i32 = 0;
const WAITS: i32 = 1;
const MAY: i32 = 2;
const SELECTS: i32 = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Press,
    Drag,
    Release,
}

/// An act of the pointer at an element of the page.
#[derive(Clone, Copy)]
pub struct Act {
    pub kind: Kind,
    pub at: Ref<Node>,
    pub point: [f64; 2],
    /// Which press of several at one place.
    pub clicks: u32,
    pub shift: bool,
}

/// Whether a press goes on by which a drag selects, or by whose release something is let go of.
pub fn is_pressed(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let state = frame_selection::found(interpreter, mem);
    state.is_some_and(|state| frame_selection::press(mem, state) != NOTHING)
}

/// The press ends without any of that.
pub fn ends(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    if let Some(state) = frame_selection::found(interpreter, mem) {
        frame_selection::set_press(mem, state, NOTHING);
    }
}

/// What the machine is given for an act, in its first cell.
pub fn given(mem: &mut Mem, act: &Act) -> Value {
    let cells = [
        Value::int(act.kind as i32),
        Value::object(act.at),
        Value::number(act.point[0]),
        Value::number(act.point[1]),
        Value::int(act.clicks as i32),
        Value::boolean(act.shift),
    ];
    let cells = List::default().extend(mem, cells);
    Row::value(Row::of(mem, cells))
}

fn act(s: &Step<'_, '_>) -> Act {
    let cells = *s.mem.get(s.row(A)).cells;
    let cell = |i: u32| cells.get(s.mem, i).expect("`given` gave it each");
    let number = |i: u32| cell(i).as_number().expect("a number");
    Act {
        kind: match number(0) as i32 {
            0 => Kind::Press,
            1 => Kind::Drag,
            _ => Kind::Release,
        },
        at: node::of_value(cell(1)),
        point: [number(2), number(3)],
        clicks: number(4) as u32,
        shift: cell(5) == Value::TRUE,
    }
}

/// Where the pointer is for the selection.
struct Hit {
    place: Place,
    /// It is beside a host that the pointer is not on, and the caret goes to a place in none.
    is_beside: bool,
    /// What cannot be selected in parts and is around it, from its beginning to its end.
    whole: Option<[Place; 2]>,
    /// What hears of `selectstart`: the text that it is on, or the element.
    on: Ref<Node>,
}

/// The place that the pointer is next to, in the field that the selection is in, or in the document. None on what cannot be selected.
fn hit(s: &mut Step<'_, '_>, act: &Act, base: Option<Place>) -> Early<Option<Hit>> {
    let document = window::document(s.interpreter, s.mem);
    let mut looked = renderer_base::Work::new(u32::MAX);
    let found = asked_with(s, document, |view, faces| {
        let (laid, mem) = (view.laid(), view.mem());
        let states = States {
            store: laid.store,
            mem,
        };
        let own = Some(act.at).filter(|at| frame_selection::takes(states, *at));
        let of_base = match base {
            Some(Place::Field(field, _)) => Some(field),
            _ => None,
        };
        let hits = view.hits(&mut looked);
        let first = view.at_point(&hits, act.point, faces, &mut looked).next();
        let is_text = first.is_some_and(|at| at.element == act.at && view::is_text(&at));
        let mut advances = |style: &_, text: &[u16], units| {
            let mut to = Vec::new();
            faces.advances(style, text, units, &mut to);
            to
        };
        // A press goes into the field that it is on, and a drag stays in the one that it began in.
        let field = if base.is_some() { of_base } else { own };
        if let Some(field) = field {
            let lined = laid.field_lines(field)?;
            let point = view.on_page(act.point);
            let unit = renderer_layout::caret::in_field(lined, point, &mut advances);
            return Some(Hit {
                place: Place::Field(field, unit),
                is_beside: false,
                whole: None,
                on: field,
            });
        }
        let word = |r: Ref<Node>| self::word(&view.style(r), "user-select").to_owned();
        // One in a host is written in.
        let is_control = states.is_one(act.at, &["select", "input", "option"])
            || states.is_one(act.at, &["button"])
                && edits::host_of(states, Place::Tree((act.at, 0))).is_none();
        // Nothing begins on what cannot be selected, and a drag goes by it in a block that can be.
        let is_block = |r: &Ref<Node>| {
            laid.own(*r)
                .is_some_and(|own| own.style.outer != Outer::Inline)
        };
        let mut around =
            std::iter::successors(Some(act.at), |r| shadow::flat_parent(laid.store, mem, *r));
        let block = around.find(is_block).filter(|_| act.kind == Kind::Drag);
        if word(block.unwrap_or(act.at)) == "none" || is_control && own.is_none() {
            return None;
        }
        if let Some(own) = own {
            // As a whole, and not in it: going back the end is behind it.
            let at = index(mem, own);
            let sides = [at + 1, at].map(|at| Place::Tree((mem.get(own).parent(), at)));
            return Some(Hit {
                place: sides[0],
                is_beside: false,
                whole: Some(sides),
                on: own,
            });
        }
        let place = view.caret(act.point, &mut advances, &mut looked)?;
        let is_far = |r| {
            let ([left, top, width, height], [x, y]) = (view.rect(r), act.point);
            y >= top + height || y >= top && x >= left + width / 2.0
        };
        let is_lined = |r| {
            let own = laid.own(r);
            own.is_none_or(|own| own.style.outer == Outer::Inline)
        };
        let is_right = |r| {
            let [left, _, width, _] = view.rect(r);
            act.point[0] >= left + width / 2.0
        };
        let (beside, is_beside) = in_host(states, act.at, place, (is_far, is_right), is_lined);
        // A drag goes on into the host.
        let is_beside = is_beside && act.kind != Kind::Drag;
        let place = match act.kind {
            Kind::Drag if edits::host_of(states, Place::Tree((act.at, 0))).is_none() => place,
            _ => beside,
        };
        let around =
            std::iter::successors(Some(act.at), |r| shadow::flat_parent(laid.store, mem, *r));
        let whole = around
            .take_while(|r| mem.get(*r).is_a(renderer_dom::Kind::Element) && word(*r) == "all");
        let whole = whole.last().map(|r| {
            let count = renderer_dom::ranges::length(laid.store, mem, r);
            [0, count].map(|at| Place::Tree((r, at)))
        });
        let is_in = mem.get(place.0).is_a(renderer_dom::Kind::Text)
            && shadow::flat_parent(laid.store, mem, place.0) == Some(act.at);
        Some(Hit {
            place: Place::Tree(place),
            is_beside,
            whole,
            on: if is_text && is_in { place.0 } else { act.at },
        })
    })?;
    s.work.charge(looked.charged());
    let mut found = found.flatten();
    if let Some(hit) = found.as_mut().filter(|hit| hit.is_beside) {
        // Blink's HandleMousePressEventSingleClick: where that is no place, the first in what was hit.
        let first = Place::Tree((act.at, 0));
        let mut to = steps::canonical_outside(s, hit.place)?;
        if to.is_none() {
            to = steps::canonical_outside(s, first)?;
        }
        hit.place = to.unwrap_or(first);
    }
    Ok(found)
}

/// The place next to the pointer in a host of edits: it stays in that where the pointer is on what is edited, and is beside what is not
/// edited there, as Blink's PositionForPointRespectingEditingBoundaries has it. On what is not edited, its two ends are places beside it:
/// AdjustForEditingBoundary. Beside a host that is a block it is in what is around that, which the second of the result says. The two that say
/// where the pointer is: below a box or in its second half, and in its second half alone. `is_lined`: whether a box is in a line.
fn in_host(
    states: States<'_>,
    at: Ref<Node>,
    place: Caret,
    (is_far, is_right): (impl Fn(Ref<Node>) -> bool, impl Fn(Ref<Node>) -> bool),
    is_lined: impl Fn(Ref<Node>) -> bool,
) -> (Caret, bool) {
    let mem = states.mem;
    let host = |r| edits::host_of(states, Place::Tree((r, 0)));
    let own = host(at);
    let mut path = std::iter::successors(Some(place.0), |r| states.parent(*r));
    let shut = match host(place.0) {
        None => path.find_map(|r| states.parent(r).and_then(host).map(|host| (r, host))),
        of if own.is_some() && own == of => return (place, false),
        Some(of) if own.is_none() => {
            let around = states.parent(of).filter(|_| !is_lined(of));
            let beside = |around| (around, index(mem, of) + u32::from(is_right(of)));
            return around.map_or((place, false), |around| (beside(around), true));
        }
        Some(_) => None,
    };
    let (shut, is_behind) = match (shut, own) {
        (Some((shut, of)), Some(own)) if of == own => (shut, is_far(shut)),
        // It is in none of the host.
        (_, Some(own)) => return ((own, 0), false),
        (None, None) => return (place, false),
        (Some((shut, _)), None) => {
            let ends = |is_last: bool| {
                let (r, offset) = place;
                let count = renderer_dom::ranges::length(states.store, mem, r);
                let mut path = std::iter::successors(Some(r), |r| states.parent(*r));
                let is_at = |r: Ref<Node>| match is_last {
                    true => mem.get(r).next().some().is_none(),
                    false => mem.get(r).previous().some().is_none(),
                };
                offset == if is_last { count } else { 0 }
                    && path.by_ref().take_while(|r| *r != shut).all(is_at)
            };
            match () {
                () if !is_lined(shut) => return (place, false),
                () if ends(true) => (shut, true),
                () if ends(false) => (shut, false),
                () => return (place, false),
            }
        }
    };
    let around = states.parent(shut).expect("it is in the host");
    ((around, index(mem, shut) + u32::from(is_behind)), false)
}

/// The selection that goes from the first that was chosen to another beside it, both as wholes.
fn extended(mem: &Mem, first: [Place; 2], to: [Place; 2]) -> [Place; 2] {
    if order(mem, to[0], first[0]).is_ge() {
        let is_further = order(mem, to[1], first[1]).is_gt();
        [first[0], if is_further { to[1] } else { first[1] }]
    } else {
        [first[1], to[0]]
    }
}

/// What the act has the selection be, by what, and the first that a drag goes on from.
struct Chosen {
    poles: [Place; 2],
    by: By,
    first: [Place; 2],
}

fn chosen(s: &mut Step<'_, '_>, state: State, act: &Act, hit: &Hit) -> Early<Chosen> {
    let is_drag = act.kind == Kind::Drag;
    let (interpreter, mem) = (&*s.interpreter, &*s.mem);
    let kept = frame_selection::first(interpreter, mem, state);
    let own = frame_selection::places(interpreter, mem, state);
    let is_there =
        |place: Place| matches!(place, Place::Field(..)) == matches!(hit.place, Place::Field(..));
    let own = own.filter(|[anchor, _]| is_there(*anchor));
    let kept = kept.filter(|([first, _], _)| is_there(*first));
    let goes_on = is_drag || act.shift && act.clicks == 1;
    let (first, by) = match (kept, own) {
        (Some((first, by)), _) if goes_on && (is_drag || by != By::Character) => (Some(first), by),
        (_, Some([anchor, _])) if goes_on => (Some([anchor; 2]), By::Character),
        _ => {
            let by = match act.clicks {
                _ if is_drag => By::Character,
                0 | 1 => By::Character,
                2 => By::Word,
                _ => By::Paragraph,
            };
            (None, by)
        }
    };
    // The nearest place in the tree that the selection began in.
    let place =
        match (first, hit.place) {
            (Some([Place::Tree(anchor), _]), Place::Tree(at)) => Place::Tree(
                frame_selection::joined(s.interpreter.store, s.mem, anchor, at),
            ),
            (_, place) => place,
        };
    let unit = match (hit.whole, by) {
        (Some(whole), _) if place == hit.place => whole,
        (_, By::Character) => [steps::canonical(s, place)?; 2],
        _ => steps::unit(s, place, by)?.unwrap_or([place; 2]),
    };
    let poles = match first {
        Some(first) => extended(s.mem, first, unit),
        None => unit,
    };
    Ok(Chosen {
        poles: adjusted(s, poles)?,
        by,
        first: first.unwrap_or(unit),
    })
}

/// Whether the place is in what is selected.
fn is_selected(s: &Step<'_, '_>, state: State, place: Place) -> bool {
    let Some([anchor, focus]) = frame_selection::places(s.interpreter, s.mem, state) else {
        return false;
    };
    let is_one = match (anchor, place) {
        (Place::Field(a, _), Place::Field(b, _)) => a == b,
        (Place::Tree(a), Place::Tree(b)) => {
            shadow::root_of(s.mem, a.0) == shadow::root_of(s.mem, b.0)
        }
        _ => false,
    };
    anchor != focus && is_one && {
        let sides = [anchor, focus].map(|end| order(s.mem, end, place));
        sides[0] != sides[1] || sides[0].is_eq()
    }
}

/// Whether the press that is on went down on what is selected.
pub fn may_drag(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let state = frame_selection::found(interpreter, mem);
    state.is_some_and(|state| frame_selection::press(mem, state) == WAITS)
}

/// What the pointer is on where that is over an element, and the place in it.
fn found_at(s: &mut Step<'_, '_>, at: Ref<Node>, point: [f64; 2]) -> Early<Option<Hit>> {
    let act = Act {
        kind: Kind::Press,
        at,
        point,
        clicks: 1,
        shift: false,
    };
    hit(s, &act, None)
}

/// The text that it is on there, or the field.
pub fn text_at(s: &mut Step<'_, '_>, at: Ref<Node>, point: [f64; 2]) -> Early<Option<Ref<Node>>> {
    let found = found_at(s, at, point)?;
    Ok(found.map(|of| match of.place {
        Place::Field(field, _) => field,
        Place::Tree(_) => of.on,
    }))
}

pub fn place_at(s: &mut Step<'_, '_>, at: Ref<Node>, point: [f64; 2]) -> Early<Option<Place>> {
    Ok(found_at(s, at, point)?.map(|of| of.place))
}

/// Whether a point over an element is on what is selected.
pub fn is_on_selected(s: &mut Step<'_, '_>, at: Ref<Node>, point: [f64; 2]) -> Early<bool> {
    let state = frame_selection::of_page(s.interpreter, s.mem);
    let found = found_at(s, at, point)?;
    Ok(found.is_some_and(|hit| is_selected(s, state, hit.place)))
}

/// Node::CanStartSelection: a press on what a drag takes with it, a link or an image, leaves what is selected as it is.
fn begins(s: &Step<'_, '_>, at: Ref<Node>) -> bool {
    let store = s.interpreter.store;
    let states = States { store, mem: s.mem };
    let mut around = std::iter::successors(Some(at), |r| shadow::flat_parent(store, s.mem, *r));
    let is_element = |r: Ref<Node>| s.mem.get(r).is_a(renderer_dom::Kind::Element);
    !around.any(|r| {
        is_element(r) && (states.is_one(r, &["img"]) || activation::link(store, s.mem, r).is_some())
    })
}

/// The machine: `A` has the act, as `given` wrote it.
pub fn selects(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const STARTS: i32 = 1;
    const PUTS: i32 = 2;
    let act = act(s);
    let state = frame_selection::of_page(s.interpreter, s.mem);
    let press = frame_selection::press(s.mem, state);
    let done = Next::Return(Value::UNDEFINED);
    match (s.stage(), act.kind) {
        (0, Kind::Press) => {
            undo::closes(s.interpreter, s.mem);
            frame_selection::set_press(s.mem, state, NOTHING);
            if !begins(s, act.at) {
                return done;
            }
            let Some(hit) = need!(hit(s, &act, None)) else {
                return done;
            };
            // Beside the text of a button that is written in, what is selected stays.
            let states = States {
                store: s.interpreter.store,
                mem: s.mem,
            };
            if states.is_one(act.at, &["button"])
                && frame_selection::places(s.interpreter, s.mem, state).is_some()
                && hit.on == act.at
            {
                return done;
            }
            if act.clicks == 1 && !act.shift && is_selected(s, state, hit.place) {
                frame_selection::set_press(s.mem, state, WAITS);
                return done;
            }
            // What the first press of two chose stays as it is.
            if act.clicks == 2 && frame_selection::is_range(s.interpreter, s.mem, state) {
                frame_selection::set_press(s.mem, state, SELECTS);
                return done;
            }
            frame_selection::set_press(s.mem, state, MAY);
            starts(s, &hit, GOT, STARTS, PUTS)
        }
        (0, Kind::Drag) => {
            let base = frame_selection::places(s.interpreter, s.mem, state).map(|places| places[0]);
            match press {
                MAY => {
                    let Some(hit) = need!(hit(s, &act, None)) else {
                        return done;
                    };
                    starts(s, &hit, GOT, STARTS, PUTS)
                }
                SELECTS if base.is_some() => s.to(PUTS),
                _ => done,
            }
        }
        (0, Kind::Release) => {
            if press == WAITS && act.clicks == 1 {
                let found = need!(hit(s, &act, None)).map(|hit| hit.place);
                let states = States {
                    store: s.interpreter.store,
                    mem: s.mem,
                };
                let is_open = |place: &Place| {
                    matches!(place, Place::Field(..)) || edits::host_of(states, *place).is_some()
                };
                let caret = found.filter(is_open);
                match caret {
                    Some(caret) => frame_selection::put(s.interpreter, s.mem, state, [caret; 2]),
                    // What nobody writes in has no caret there.
                    None => frame_selection::set_range(s.interpreter, s.mem, state, Value::NULL),
                }
            }
            frame_selection::set_press(s.mem, state, NOTHING);
            let field = frame_selection::field(s.interpreter, s.mem, state);
            match field.filter(|_| frame_selection::is_range(s.interpreter, s.mem, state)) {
                Some(field) => {
                    let machine = web(s.interpreter.store).selected;
                    s.run_last(machine, [Value::object(field)])
                }
                None => done,
            }
        }
        (STARTS, _) if s.at(GOT) == Value::FALSE => done,
        (STARTS, _) => s.to(PUTS),
        _ => {
            let base = frame_selection::places(s.interpreter, s.mem, state).map(|places| places[0]);
            let base = base.filter(|_| act.kind == Kind::Drag && press == SELECTS);
            let Some(hit) = need!(hit(s, &act, base)) else {
                return done;
            };
            let chosen = need!(chosen(s, state, &act, &hit));
            let of = match frame_selection::dragged(s.mem, state) {
                Some((of, _)) if act.kind == Kind::Drag => of,
                _ => need!(scrolls(s, act.at)),
            };
            let was = frame_selection::places(s.interpreter, s.mem, state);
            let states = States {
                store: s.interpreter.store,
                mem: s.mem,
            };
            let host = |place: Place| edits::host_of(states, place);
            // CanonicalPosition: what is not edited has no place in a host, and where that is all there is nothing is selected.
            let is_away = act.kind == Kind::Press
                && matches!(hit.place, Place::Tree(_))
                && host(hit.place).is_none()
                && chosen.poles[0] == chosen.poles[1]
                && host(chosen.poles[0]).is_some();
            if is_away {
                frame_selection::clear(s.interpreter, s.mem, state);
                return done;
            }
            frame_selection::put(s.interpreter, s.mem, state, chosen.poles);
            frame_selection::set_first(s.mem, state, chosen.first, chosen.by);
            frame_selection::set_press(s.mem, state, SELECTS);
            frame_selection::set_dragged(s.mem, state, of, act.point);
            if act.kind == Kind::Drag && !frame_selection::turns(s.mem, state, true) {
                turns_later(s);
            }
            let is_other = frame_selection::places(s.interpreter, s.mem, state) != was;
            match focus::follows(s.interpreter, s.mem).filter(|_| is_other) {
                Some(given) => s.run_last(web(s.interpreter.store).refocus, given),
                None => done,
            }
        }
    }
}

/// The time of a frame in milliseconds, and how far within the edge of what it scrolls a drag begins to: Blink's AutoscrollController.
pub const FRAME: f64 = 1000.0 / 60.0;
const BELT: f64 = 20.0;

fn turns_later(s: &mut Step<'_, '_>) {
    let machine = web(s.interpreter.store).selection_scrolls;
    tasks::queue_later(s.interpreter, s.mem, machine, [], FRAME);
}

/// The nearest box around an element that a person can scroll, or the document for the window.
pub fn scrolls(s: &mut Step<'_, '_>, from: Ref<Node>) -> Early<Ref<Node>> {
    let document = window::document(s.interpreter, s.mem);
    let found = asked(s, document, |view| {
        let (store, mem) = (view.laid().store, view.mem());
        let mut around = std::iter::successors(Some(from), |r| shadow::flat_parent(store, mem, *r));
        around.find(|r| {
            let is_element = mem.get(*r).is_a(renderer_dom::Kind::Element);
            let port = is_element.then(|| view.scroller(*r)).flatten();
            let goes = port.map(|port| port.goes());
            goes.is_some_and(|goes| {
                let style = view.style(*r);
                let is_open = |axis| !matches!(word(&style, axis), "hidden" | "clip");
                goes[0] && is_open("overflow-x") || goes[1] && is_open("overflow-y")
            })
        })
    })?;
    Ok(found.flatten().unwrap_or(document))
}

/// How far a point is behind the edge of what this scrolls, or within the belt before it.
pub fn beyond(s: &mut Step<'_, '_>, of: Ref<Node>, point: [f64; 2]) -> Early<[f64; 2]> {
    let document = window::document(s.interpreter, s.mem);
    let by = asked(s, document, |view| {
        let [at, size] = match of == document {
            true => {
                let port = view.window();
                [port.start, port.size].map(|of| of.map(|side| view.pixels(side)))
            }
            false => {
                let (_, [left, top, width, height]) = view.port_of(of)?;
                [[left, top], [width, height]]
            }
        };
        Some([0, 1].map(|axis: usize| {
            let (first, last) = (at[axis] + BELT, at[axis] + size[axis] - BELT);
            match point[axis] {
                at if at < first => at - first,
                at if at >= last => at - last + 1.0,
                _ => 0.0,
            }
        }))
    })?;
    Ok(by.flatten().unwrap_or_default())
}

/// Scrolls it by as far, and whether it went.
pub fn scrolls_beyond(s: &mut Step<'_, '_>, of: Ref<Node>, point: [f64; 2]) -> Early<bool> {
    let by = beyond(s, of, point)?;
    let goal =
        |port: &Port| [0, 1].map(|axis: usize| Some(port.at[axis].pixels() + by[axis] * port.zoom));
    Ok(by != [0.0; 2] && view::scroll_on(s, of, goal)?)
}

/// The task of each frame while a drag selects: it scrolls by as far as the pointer is behind the edge or near to it, and selects on.
pub fn autoscrolls(s: &mut Step<'_, '_>) -> Next {
    let state = frame_selection::of_page(s.interpreter, s.mem);
    let done = Next::Return(Value::UNDEFINED);
    let goes_on = frame_selection::press(s.mem, state) == SELECTS;
    let dragged = frame_selection::dragged(s.mem, state).filter(|_| goes_on);
    let Some((of, point)) = dragged else {
        frame_selection::turns(s.mem, state, false);
        return done;
    };
    let document = window::document(s.interpreter, s.mem);
    let goes = need!(scrolls_beyond(s, of, point));
    let root = crate::node::document_element(s.mem, document).some();
    let Some(root) = root.filter(|_| goes) else {
        frame_selection::turns(s.mem, state, false);
        return done;
    };
    turns_later(s);
    let top = need!(view::on_top(s, point)).map(|top| top.element);
    let act = Act {
        kind: Kind::Drag,
        at: top.unwrap_or(if of == document { root } else { of }),
        point,
        clicks: 0,
        shift: false,
    };
    let given = given(s.mem, &act);
    s.run_last(web(s.interpreter.store).selects, [given])
}

/// `selectstart`, which the page hears of but in a field.
fn starts(s: &mut Step<'_, '_>, hit: &Hit, into: usize, then: i32, silent: i32) -> Next {
    if matches!(hit.place, Place::Field(..)) {
        return s.to(silent);
    }
    let flags = event::flag::BUBBLES | event::flag::CANCELABLE;
    let given = frame_selection::bubbling(s, hit.on, "selectstart", flags);
    s.run(web(s.interpreter.store).dispatch, given, into, then)
}
