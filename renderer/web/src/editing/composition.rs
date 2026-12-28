//! What an input method has the person write, as Blink's InputMethodController: a text that is under way in what they edit, which it replaces
//! until it is written, with the events of UI Events §3.8 "Composition Events" and of Input Events Level 2 around it, in the order of Chrome 159.
//!
//! Residual. Not covered: that a script moves the text to be composed itself, `EditContext`; and a word that was written and is composed again
//! by the text around the caret, which IMM32 of Windows does not ask for and TSF does. The next diffs build: EditContext, and
//! ITextStoreACP on Windows. Absence shows as: a Japanese word that the key of conversion does not turn back into its signs.

use crate::editing::edits::{self, Kind};
use crate::editing::frame_selection;
use crate::editing::steps::Place;
use crate::editing::text_finder::Part;
use crate::editing::undo;
use crate::keys;
use crate::member::web;
use crate::picker::suggestions;
use crate::state::States;
use crate::target::OUTSIDE;
use crate::typing::{self, Write};
use crate::{event, pace, page_focus, platform, tasks, window};
use renderer_dom::node::{self, Node};
use renderer_dom::ranges::{self, End};
use renderer_dom::{Kind as Of, Tree};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::property;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{Name, Store};
use renderer_js::text;

/// What the input method does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Composes<'a> {
    /// The text under way is this now, or none where it is empty. Of its units these are selected, and the input method is at those: a part that it
    /// turns into other signs, or nothing.
    Text(&'a str, [u32; 2], [u32; 2]),
    /// It is written, as this.
    Writes(&'a str),
    /// It stays as it is, and is one that the person wrote.
    Ends,
}

const TEXT: i32 = 0;
const WRITES: i32 = 1;
const ENDS: i32 = 2;

fn key(store: &Store) -> Name {
    platform::own_name(store, "composition")
}

/// Where the text under way stands in the document whose realm runs: from its first place to the last, in the tree or in a field, as it was put
/// there. What a script wrote in its place is none.
pub fn found(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<[Place; 2]> {
    let store = interpreter.store;
    let page = window::document(interpreter, mem);
    let kept = property::kept(store, mem, page, key(store))?;
    if kept == Value::NULL {
        return None;
    }
    let cells = *mem.get(Row::at(kept)).cells;
    let at = |i: u32| cells.get(mem, i).expect("a composition has each");
    if at(0) == Value::NULL {
        let range = Row::at(at(1));
        let [start, end] = [End::Start, End::End].map(|end| ranges::get(mem, range, end));
        let is_there = start != end && node::is_connected(mem, start.0);
        return is_there.then(|| [start, end].map(Place::Tree));
    }
    let field = node::of_value(at(0));
    let states = States { store, mem };
    let is_own = text::units(store, mem, at(1)) == states.written_in(field);
    let ends = [2, 3].map(|i| at(i).as_int().expect("a unit") as u32);
    let is_there = is_own && ends[0] != ends[1] && node::is_connected(mem, field);
    is_there.then(|| ends.map(|at| Place::Field(field, at)))
}

/// Has it stand there from now on, with these of its units as those that the input method is at, or nowhere.
pub fn put(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    ends: Option<[Place; 2]>,
    now: [u32; 2],
) {
    let now = now.map(|unit| Value::int(unit as i32));
    let store = interpreter.store;
    let page = window::document(interpreter, mem);
    let row = match ends {
        None if property::kept(store, mem, page, key(store)).is_none() => return,
        None => Value::NULL,
        Some([Place::Field(field, from), Place::Field(_, to)]) => {
            let units = States { store, mem }.written_in(field);
            let cells = [
                Value::object(field),
                text::of_units(mem, &units),
                Value::int(from as i32),
                Value::int(to as i32),
                now[0],
                now[1],
            ];
            let cells = List::default().extend(mem, cells);
            Row::value(Row::of(mem, cells))
        }
        Some(ends) => {
            let [start, end] = ends.map(|end| match end {
                Place::Tree(at) => at,
                Place::Field(..) => unreachable!("both ends are in one field or in none"),
            });
            let range = Row::value(ranges::live(mem, start, end));
            let cells = List::default().extend(mem, [Value::NULL, range, now[0], now[1]]);
            Row::value(Row::of(mem, cells))
        }
    };
    platform::keep(interpreter, mem, page, key(store), row);
    window::drew(interpreter, mem);
}

/// That in this field, and which of its units are those that the input method is at, for `follows`.
pub fn in_field(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    field: Ref<Node>,
) -> Option<[[u32; 2]; 2]> {
    match found(interpreter, mem)? {
        [Place::Field(of, from), Place::Field(_, to)] if of == field => {
            Some([[from, to], at_now(interpreter, mem)])
        }
        _ => None,
    }
}

/// Which units of it the input method is at, which are none where it says none.
fn at_now(interpreter: &Interpreter<'_>, mem: &Mem) -> [u32; 2] {
    let page = window::document(interpreter, mem);
    let kept = property::kept(interpreter.store, mem, page, key(interpreter.store));
    let cells = *mem.get(Row::at(kept.expect("it is there"))).cells;
    let from = cells.len() - 2;
    [from, from + 1].map(|i| cells.get(mem, i).and_then(Value::as_int).expect("a unit") as u32)
}

/// The parts of it, for the picture of the document whose realm runs.
pub fn parts(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<Part> {
    let Some(ends) = found(interpreter, mem) else {
        return Vec::new();
    };
    let [from, to] = at_now(interpreter, mem);
    let mut all = Vec::new();
    // How many units of it are before a text.
    let mut before = 0;
    for (of, [start, end]) in texts(interpreter.store, mem, ends) {
        let length = end - start;
        let at = |unit: u32| start + unit.clamp(before, before + length) - before;
        let marks = [start, at(from), at(to.max(from)), end];
        for (i, units) in marks.array_windows().enumerate() {
            if units[0] < units[1] {
                all.push(Part {
                    of,
                    units: *units,
                    is_active: i == 1,
                });
            }
        }
        before += length;
    }
    all
}

/// Where the next text goes that the person writes, if they may in what has the focus, and whether it is a password.
pub fn place(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<(Place, bool)> {
    let page = window::document(interpreter, mem);
    if !page_focus::has(interpreter, mem) {
        return None;
    }
    let states = States {
        store: interpreter.store,
        mem,
    };
    let focused = renderer_dom::focus::focused(mem, page)?;
    let state = frame_selection::found(interpreter, mem);
    let chosen = state.and_then(|state| frame_selection::in_order(interpreter, mem, state));
    if typing::is_open(states, focused) {
        let is_secret = states.is_input(focused, &["password"]);
        let ([from, _], _) = frame_selection::in_field(interpreter.store, mem, focused);
        return Some((Place::Field(focused, from), is_secret));
    }
    let host = edits::host(interpreter, mem)?;
    let is_there = renderer_dom::shadow::includes(mem, host, focused)
        || renderer_dom::shadow::includes(mem, focused, host);
    Some((chosen.filter(|_| is_there)?[0], false))
}

/// The person changed the field that it stood in, by so many units that others took the place of from one on: DOM §4.10 "replace data", its
/// steps about live ranges.
pub fn follows(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (field, was, now): (Ref<Node>, [u32; 2], [u32; 2]),
    (at, old, new): (u32, u32, u32),
) {
    let ends = was.map(|end| match end {
        end if end <= at => end,
        end if end <= at + old => at,
        end => end - old + new,
    });
    let ends = ends.map(|at| Place::Field(field, at));
    put(interpreter, mem, Some(ends), now);
}

/// The texts between two places, or the field that both are in, with the units of each.
fn texts(store: &Store, mem: &Mem, ends: [Place; 2]) -> Vec<(Ref<Node>, [u32; 2])> {
    let (start, end) = match ends {
        [Place::Field(field, from), Place::Field(_, to)] => return vec![(field, [from, to])],
        [Place::Tree(start), Place::Tree(end)] => (start, end),
        _ => unreachable!("both ends are in one field or in none"),
    };
    let page = mem.get(start.0).owner();
    let mut all = Vec::new();
    let mut at = Some(start.0);
    while let Some(r) = at {
        if mem.get(r).is_a(Of::Text) {
            let from = if r == start.0 { start.1 } else { 0 };
            let to = match r == end.0 {
                true => end.1,
                false => ranges::length(store, mem, r),
            };
            all.push((r, [from.min(to), to]));
        }
        at = node::after(mem, page, r).map(|next| next.0);
        at = at.filter(|_| r != end.0);
    }
    all
}

/// What stands between them.
fn said(store: &Store, mem: &Mem, ends: [Place; 2]) -> Vec<u16> {
    let mut all = Vec::new();
    for (r, [from, to]) in texts(store, mem, ends) {
        let units = match ends[0] {
            Place::Field(..) => States { store, mem }.written_in(r),
            Place::Tree(..) => text::units(store, mem, mem.get(r).data()),
        };
        all.extend_from_slice(&units[from as usize..to as usize]);
    }
    all
}

/// Has the document that has the focus take what the input method does, in a task of the person's.
pub fn queue(interpreter: &mut Interpreter<'_>, mem: &mut Mem, what: Composes<'_>) {
    let (kind, said, chosen, now) = match what {
        Composes::Text(said, chosen, now) => (TEXT, said, chosen, now),
        Composes::Writes(said) => (WRITES, said, [0; 2], [0; 2]),
        Composes::Ends => (ENDS, "", [0; 2], [0; 2]),
    };
    let said = text::of_str(mem, said);
    let units = [chosen, now].concat().into_iter();
    let units = units.map(|of| Value::int(of as i32));
    let units = List::default().extend(mem, units);
    let given = [Value::int(kind), said, Row::value(Row::of(mem, units))];
    page_focus::in_focused(interpreter, mem, |interpreter, mem| {
        tasks::queue_of_person(interpreter, mem, web(interpreter.store).composes, given);
        pace::is_awaited(interpreter, mem);
    });
}

/// The units that `queue` made a list of: from and to which the text is selected, and those that the input method is at.
pub fn units(mem: &Mem, list: Value) -> [[u32; 2]; 2] {
    let cells = *mem.get(Row::at(list)).cells;
    let unit = |i| {
        let of = cells.get(mem, i).and_then(Value::as_int);
        of.expect("a unit") as u32
    };
    [[unit(0), unit(1)], [unit(2), unit(3)]]
}

fn event(s: &mut Step<'_, '_>, kind: &str, data: Value) -> Value {
    let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
    let given = [("view", Value::object(global)), ("data", data)];
    let flags = event::flag::BUBBLES | event::flag::CANCELABLE | event::flag::COMPOSED;
    let home = Home::CompositionEvent;
    Value::object(event::create(
        s.interpreter,
        s.mem,
        home,
        kind,
        flags,
        &given,
    ))
}

/// FinishComposingText, of the document whose realm runs: the event that it is over, for the node that it was of, or none where nothing is under
/// way.
pub fn over(s: &mut Step<'_, '_>) -> Option<Value> {
    let ends = found(s.interpreter, s.mem)?;
    let said = said(s.interpreter.store, s.mem, ends);
    put(s.interpreter, s.mem, None, [0; 2]);
    let data = text::of_units(s.mem, &said);
    Some(event(s, "compositionend", data))
}

/// The same where the page does that, and not the input method, who is to hear of it.
pub fn leaves(s: &mut Step<'_, '_>) -> Option<Value> {
    let event = over(s)?;
    let site = window::site(s.interpreter, s.mem);
    s.mem.edit(site).composed += 1;
    Some(event)
}

/// What the input method does, of which `A` has the kind, `B` the text, and `C` what `units` reads.
pub fn does(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    /// Whom the events are for.
    const AT: usize = OWN + 1;
    const STARTED: i32 = 1;
    const UPDATED: i32 = 2;
    const GOES: i32 = 3;
    const HEARD: i32 = 4;
    const WROTE: i32 = 5;
    const OVER: i32 = 6;
    const TYPED: i32 = 7;
    const TYPES: i32 = 8;
    const CLOSES: i32 = 10;
    const DONE: i32 = 9;
    let store: &Store = s.interpreter.store;
    let dispatch = web(store).dispatch;
    let done = Next::Return(Value::UNDEFINED);
    let kind = s.at(A).as_int().expect("what it does");
    let given = s.at(B);
    let is_empty = text::len(store, s.mem, given) == 0;
    // Nothing of it is under way behind this.
    let is_last = kind == WRITES || is_empty;
    let at = match s.stage() {
        0 => {
            let at = keys::target(s);
            s.set(AT, Value::object(at));
            at
        }
        _ => s.object(AT),
    };
    let tells = |s: &mut Step<'_, '_>, event: Value, then: i32| {
        let given = [event, s.at(AT), Value::int(OUTSIDE)];
        s.run(dispatch, given, GOT, then)
    };
    // A listener may have made the field one that is not written in, or moved the focus.
    let field = |s: &Step<'_, '_>| {
        let states = States { store, mem: s.mem };
        typing::is_open(states, at).then_some(at)
    };
    let write = |s: &Step<'_, '_>| {
        let states = States { store, mem: s.mem };
        field(s).map(|field| {
            let said = text::whole(store, s.mem, given).to_string();
            Write::composed(states, field, &said, is_last)
        })
    };
    match s.stage() {
        0 if kind == ENDS => match over(s) {
            Some(event) => tells(s, event, DONE),
            None => done,
        },
        0 => {
            window::touches(s.interpreter, s.mem);
            let is_open = field(s).is_some() || edits::host(s.interpreter, s.mem).is_some();
            let under_way = found(s.interpreter, s.mem);
            if !is_open || is_empty && under_way.is_none() {
                return done;
            }
            let Some(ends) = under_way else {
                if kind == WRITES {
                    return s.to(TYPES);
                }
                let state = frame_selection::of_page(s.interpreter, s.mem);
                let chosen = match frame_selection::in_order(s.interpreter, s.mem, state) {
                    Some(ends) if ends[0] != ends[1] => said(store, s.mem, ends),
                    _ => Vec::new(),
                };
                let chosen = text::of_units(s.mem, &chosen);
                let event = event(s, "compositionstart", chosen);
                return tells(s, event, STARTED);
            };
            put(s.interpreter, s.mem, None, [0; 2]);
            let state = frame_selection::of_page(s.interpreter, s.mem);
            frame_selection::put(s.interpreter, s.mem, state, ends);
            s.to(STARTED)
        }
        STARTED => {
            let event = event(s, "compositionupdate", given);
            tells(s, event, UPDATED)
        }
        UPDATED => match write(s) {
            Some(write) => {
                let event = write.event(s, "beforeinput", 0);
                tells(s, event, GOES)
            }
            None => {
                let units = if is_last { Value::HOLE } else { s.at(C) };
                let given = [Value::int(Kind::Compose as i32), given, units];
                s.run(web(store).does_edit, given, GOT, OVER)
            }
        },
        GOES => {
            let Some(write) = write(s) else {
                return s.to(OVER);
            };
            // InsertTextDuringCompositionWithEvents: what is there goes before the event for a text of nothing.
            if is_empty {
                write.goes_into(s.interpreter, s.mem, at);
            }
            if !is_last {
                s.set(GOT, Value::TRUE);
                return s.to(HEARD);
            }
            let event = write.text_event(s);
            tells(s, event, HEARD)
        }
        HEARD => {
            let Some(mut write) = write(s) else {
                return s.to(OVER);
            };
            if s.at(GOT) == Value::FALSE {
                // MoveCaret, as if it had been written.
                let state = frame_selection::of_page(s.interpreter, s.mem);
                if let Some([_, end]) = frame_selection::in_order(s.interpreter, s.mem, state) {
                    frame_selection::put(s.interpreter, s.mem, state, [end; 2]);
                }
                return s.to(OVER);
            }
            if is_empty {
                write.says_written();
            } else {
                write.goes_into(s.interpreter, s.mem, at);
                write.says_all_written();
            }
            if !is_last {
                let [chosen, now] = units(s.mem, s.at(C));
                let ends = write.ends();
                let places = ends.map(|to| Place::Field(at, to));
                put(s.interpreter, s.mem, Some(places), now);
                let from = ends[0];
                let chosen = chosen.map(|of| (from + of).min(ends[1]));
                let chosen = (chosen[0], chosen[1]);
                frame_selection::choose(s.interpreter, s.mem, at, chosen, false);
            }
            if suggestions::has(States { store, mem: s.mem }, at) {
                let given = [Value::object(at), Value::FALSE];
                tasks::queue(s.interpreter, s.mem, web(store).picker_offers, given);
            }
            let event = write.event(s, "input", 0);
            tells(s, event, OVER)
        }
        OVER if is_last => {
            undo::closes(s.interpreter, s.mem);
            let event = event(s, "compositionend", given);
            tells(s, event, DONE)
        }
        // InsertTextAndMoveCaret: a text that comes at once is as one that is typed.
        TYPES => {
            let typed = |s: &mut Step<'_, '_>| {
                let given = [Value::int(Kind::InsertText as i32), given, Value::FALSE];
                s.run(web(store).does_edit, given, GOT, CLOSES)
            };
            if field(s).is_none() {
                return typed(s);
            }
            let said = text::whole(store, s.mem, given).to_string();
            let states = States { store, mem: s.mem };
            let Some(write) = typing::write_of(states, at, "", &said, Default::default()) else {
                return done;
            };
            let event = write.event(s, "beforeinput", event::flag::CANCELABLE);
            tells(s, event, TYPED)
        }
        TYPED if s.at(GOT) == Value::FALSE => done,
        TYPED => s.run(web(store).writes_text, [s.at(AT), given], GOT, CLOSES),
        CLOSES => {
            undo::closes(s.interpreter, s.mem);
            done
        }
        _ => {
            debug_assert!(
                [WROTE, OVER, DONE].contains(&s.stage()),
                "a composition is at a stage that it has not"
            );
            done
        }
    }
}
