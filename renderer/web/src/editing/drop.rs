//! What the browser does with a text that is dropped into something that is written in, where no listener took the drop: Blink's
//! DragController::ConcludeEditDrag. One that comes from what is written in goes from there first, and what was put in is selected.
//!
//! Residual. Not covered: the spaces around a word that is dropped into a text (`smart replace`), and that what was dropped into a host of edits is
//! selected there. The next diff builds: both at `does_edit`, which knows what it put in. Absence shows as: "atextb" where Chrome has "a text b".

use crate::drag;
use crate::editing::edits::{self, Kind};
use crate::editing::frame_selection;
use crate::editing::selection_controller;
use crate::editing::steps::Place;
use crate::event;
use crate::member::web;
use crate::pointer;
use crate::state::States;
use crate::target::OUTSIDE;
use crate::typing::{self, Write};
use renderer_dom::node::{self, Node};
use renderer_dom::ranges::{self, End};
use renderer_heap::{List, Ref, Value};
use renderer_js::machine::{B, C, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::store::Store;
use renderer_js::text;

fn states<'s>(s: &'s Step<'_, '_>) -> States<'s> {
    States {
        store: s.interpreter.store,
        mem: s.mem,
    }
}

/// `A` has the act, `B` the element that it was dropped on and `C` the effect.
pub fn writes(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    /// Where it goes: the field and a place in it, or a hole and a range of a document that is none.
    const FIELD: usize = OWN + 1;
    const PLACE: usize = OWN + 2;
    const CUTS: i32 = 1;
    const CUT: i32 = 2;
    const GOES: i32 = 3;
    const HEARS: i32 = 4;
    const TAKES: i32 = 5;
    const CLEANED: i32 = 6;
    const SELECTS: i32 = 7;
    const DONE: i32 = 8;
    let store: &Store = s.interpreter.store;
    let dispatch = web(store).dispatch;
    let done = Next::Return(Value::UNDEFINED);
    let state = frame_selection::of_page(s.interpreter, s.mem);
    // The field that what is dragged is selected in, if it is one.
    let source = |s: &Step<'_, '_>| {
        let field = frame_selection::field(s.interpreter, s.mem, state);
        field.filter(|field| typing::is_open(states(s), *field))
    };
    match s.stage() {
        0 => {
            let act = pointer::act(s);
            let at = s.object(B);
            let Some(place) = need!(selection_controller::place_at(s, at, act.at)) else {
                return done;
            };
            match place {
                Place::Field(field, unit) => {
                    s.set(FIELD, Value::object(field));
                    s.set(PLACE, Value::int(unit as i32));
                }
                Place::Tree(point) => {
                    s.set(FIELD, Value::HOLE);
                    let range = ranges::live(s.mem, point, point);
                    s.set(PLACE, Row::value(range));
                }
            }
            match s.at(C) == Value::int(drag::MOVES as i32) {
                true => s.to(CUTS),
                false => s.to(GOES),
            }
        }
        CUTS => match source(s) {
            Some(field) => {
                let write = Write::dragged(states(s), field);
                let event = write.event(s, "beforeinput", event::flag::CANCELABLE);
                let given = [event, Value::object(field), Value::int(OUTSIDE)];
                s.run(dispatch, given, GOT, CUT)
            }
            None => {
                let given = [Value::int(Kind::DragOut as i32), Value::HOLE, Value::FALSE];
                s.run(web(store).does_edit, given, GOT, GOES)
            }
        },
        CUT if s.at(GOT) == Value::FALSE => s.to(GOES),
        CUT => {
            let Some(field) = source(s) else {
                return s.to(GOES);
            };
            let mut write = Write::dragged(states(s), field);
            // What stands behind it in the field is as much nearer.
            if s.at(FIELD) == Value::object(field) {
                let unit = s.number(PLACE) as u32;
                let [from, to] = write.takes();
                let unit = unit - unit.clamp(from, to) + from;
                s.set(PLACE, Value::int(unit as i32));
            }
            write.goes_into(s.interpreter, s.mem, field);
            write.says_written();
            let event = write.event(s, "input", 0);
            let given = [event, Value::object(field), Value::int(OUTSIDE)];
            s.run(dispatch, given, GOT, GOES)
        }
        GOES => {
            let to = match s.at(FIELD) {
                Value::HOLE => {
                    let (at, _) = ranges::get(s.mem, Row::at(s.at(PLACE)), End::Start);
                    edits::host_of(states(s), Place::Tree((at, 0)))
                }
                field => Some(node::of_value(field)).filter(|of| typing::is_open(states(s), *of)),
            };
            let Some(to) = to.filter(|to| node::is_connected(s.mem, *to)) else {
                return done;
            };
            let given = [Value::object(to), Value::int(0)];
            s.run(web(store).refocus, given, GOT, TAKES)
        }
        TAKES => {
            let place = match s.at(FIELD) {
                Value::HOLE => Place::Tree(ranges::get(s.mem, Row::at(s.at(PLACE)), End::Start)),
                field => Place::Field(node::of_value(field), s.number(PLACE) as u32),
            };
            frame_selection::put(s.interpreter, s.mem, state, [place; 2]);
            let Place::Field(field, _) = place else {
                // A host of texts alone has the text.
                let is_plain = edits::host(s.interpreter, s.mem)
                    .is_none_or(|host| edits::is_plain(states(s), host));
                let [_, html] = drag::forms(s.interpreter, s.mem);
                if html == Value::NULL || is_plain {
                    s.set(GOT, Value::NULL);
                    return s.to(CLEANED);
                }
                let given = [html, Value::HOLE, Value::HOLE];
                return s.run(web(store).sanitizes, given, GOT, CLEANED);
            };
            let write = dropped(s, field);
            let event = write.event(s, "beforeinput", event::flag::CANCELABLE);
            let given = [event, Value::object(field), Value::int(OUTSIDE)];
            s.run(dispatch, given, GOT, HEARS)
        }
        HEARS if s.at(GOT) == Value::FALSE => done,
        HEARS => {
            let field = node::of_value(s.at(FIELD));
            if !typing::is_open(states(s), field) {
                return done;
            }
            let mut write = dropped(s, field);
            write.goes_into(s.interpreter, s.mem, field);
            let [from, to] = write.ends();
            write.says_written();
            let event = write.event(s, "input", 0);
            s.set(PLACE, Value::int(from as i32));
            s.set(C, Value::int(to as i32));
            let given = [event, Value::object(field), Value::int(OUTSIDE)];
            s.run(dispatch, given, GOT, SELECTS)
        }
        SELECTS => {
            let field = node::of_value(s.at(FIELD));
            let length = states(s).written_in(field).len() as u32;
            let ends = [s.number(PLACE), s.number(C)].map(|at| (at as u32).min(length));
            let ends = ends.map(|at| Place::Field(field, at));
            frame_selection::put(s.interpreter, s.mem, state, ends);
            done
        }
        CLEANED => {
            let [plain, html] = drag::forms(s.interpreter, s.mem);
            let given = [plain, html, s.at(GOT), Value::NULL, Value::NULL];
            let given = List::default().extend(s.mem, given);
            let given = Row::value(Row::of(s.mem, given));
            let given = [Value::int(Kind::Drop as i32), given, Value::FALSE];
            s.run(web(store).does_edit, given, GOT, DONE)
        }
        // DONE.
        _ => done,
    }
}

fn dropped(s: &mut Step<'_, '_>, field: Ref<Node>) -> Write {
    let store: &Store = s.interpreter.store;
    let [plain, _] = drag::forms(s.interpreter, s.mem);
    let said = match plain {
        Value::NULL => String::new(),
        plain => text::whole(store, s.mem, plain).to_string(),
    };
    Write::dropped(States { store, mem: s.mem }, field, &said)
}
