//! What the person does with the keys: UI Events §3.5.5 "Keyboard Event Order" with Input Events 2 §4.1 for what a key writes, and then what a
//! browser does with a key that no listener took: writes in a field (`typing`), goes on to the next stop, clicks, or scrolls. The orders
//! are Chrome 159's.
//!
//! Residual. Not covered: the arrows on a radio button. The next diff builds: the group's next button. Absence shows as: a group of which the
//! arrows choose nothing.

use crate::editing::composition;
use crate::editing::edits;
use crate::editing::frame_selection::{self, Moves};
use crate::editing::key_bindings;
use crate::event_timing;
use crate::member::web;
use crate::person;
use crate::picker::suggestions;
use crate::select_type::{self, Does, Fires};
use crate::state::States;
use crate::target::OUTSIDE;
use crate::temporal::{self, Goes};
use crate::typing;
use crate::visit::{Happened, Key, Keys, happened};
use crate::{
    control, document, event, frames, pace, page_focus, picker, pointer, tasks, view, window,
};
use renderer_dom::Node;
use renderer_dom::focus as kept;
use renderer_dom::shadow;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::realm::{Intrinsic, Realm, realm_value};
use renderer_js::store::Store;
use renderer_js::text;

/// Has the page do what a key of the person's leads to, in a task of its own.
pub fn queue(interpreter: &mut Interpreter<'_>, mem: &mut Mem, what: &Key<'_>) {
    let given = written(interpreter.store, mem, what);
    // They go to the picker that is open, or to the document that has the focus. Who runs the page knows which of its renderers has that.
    let focused = picker::has_keys(interpreter, mem);
    let focused = focused.or_else(|| page_focus::hears_keys(interpreter, mem));
    let realm = focused.and_then(|frame| frames::realm_here(mem, frame));
    let given = [given, realm_value(interpreter.realm)];
    let realm = realm.unwrap_or(interpreter.realm);
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        tasks::queue_of_person(interpreter, mem, web(interpreter.store).hears_key, given);
        pace::is_awaited(interpreter, mem);
    });
}

/// The key as `types` takes it.
fn written(store: &Store, mem: &mut Mem, what: &Key<'_>) -> Value {
    let Keys {
        alt,
        control,
        meta,
        shift,
    } = what.keys;
    let texts = [what.key, what.code, what.text];
    let texts = texts.map(|of| Value::name(store.name(of).0));
    let numbers = [what.number, what.location].map(|of| Value::int(of as i32));
    let act = Value::number(what.act.into());
    let is = [what.is_down, what.repeats, alt, control, meta, shift].map(Value::boolean);
    let cells: Vec<Value> = texts
        .into_iter()
        .chain(numbers)
        .chain(is)
        .chain([act, Value::int(Part::All as i32)])
        .collect();
    let cells = List::default().extend(mem, cells);
    Row::value(Row::of(mem, cells))
}

/// What of a key `types` does. One that a dead key before it made no letter with has more than one character, each of which is typed by itself
/// (kRawKeyDown and kChar of WebInputEvent).
#[derive(Clone, Copy, PartialEq)]
enum Part {
    All,
    /// What its press does before any of its characters.
    Press,
    /// One of its characters.
    Character,
}

/// The same key with this alone of it.
fn part(s: &mut Step<'_, '_>, part: Part, text: &str) -> Value {
    let cells = *s.mem.get(s.row(A)).cells;
    let mut cells: Vec<Value> = cells.iter(s.mem).collect();
    let store: &Store = s.interpreter.store;
    let key = match text {
        "\r" => "Enter",
        of => of,
    };
    if part == Part::Character {
        cells[0] = Value::name(store.name(key).0);
    }
    cells[2] = Value::name(store.name(text).0);
    cells[12] = Value::int(part as i32);
    let cells = List::default().extend(s.mem, cells);
    Row::value(Row::of(s.mem, cells))
}

/// The key Enter, for `types`.
pub fn enter(store: &Store, mem: &mut Mem, is_down: bool) -> Value {
    let what = Key {
        act: 0,
        is_down,
        key: "Enter",
        code: "Enter",
        number: 13,
        location: 0,
        repeats: false,
        text: "\r",
        keys: Keys::default(),
    };
    written(store, mem, &what)
}

/// The key that a task has.
struct Given {
    key: String,
    code: String,
    text: String,
    number: i32,
    location: i32,
    is_down: bool,
    repeats: bool,
    keys: Keys,
    act: u32,
    part: Part,
}

fn given(s: &Step<'_, '_>) -> Given {
    let cells = *s.mem.get(s.row(A)).cells;
    let cell = |i: u32| cells.get(s.mem, i).expect("`queue` gave it each");
    let text = |i| text::whole(s.interpreter.store, s.mem, cell(i)).to_string();
    let number = |i| cell(i).as_int().expect("a number");
    let is = |i| cell(i) == Value::TRUE;
    Given {
        key: text(0),
        code: text(1),
        text: text(2),
        number: number(3),
        location: number(4),
        is_down: is(5),
        repeats: is(6),
        keys: Keys {
            alt: is(7),
            control: is(8),
            meta: is(9),
            shift: is(10),
        },
        act: cell(11).as_number().expect("a number") as u32,
        part: match number(12) {
            0 => Part::All,
            1 => Part::Press,
            _ => Part::Character,
        },
    }
}

impl Given {
    /// Whether it types what it stands for, and is no shortcut.
    fn types(&self) -> bool {
        !self.text.is_empty() && key_bindings::writes(self.keys)
    }

    fn event(&self, s: &mut Step<'_, '_>, kind: &str) -> Value {
        let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
        let store: &Store = s.interpreter.store;
        let name = |of: &str| Value::name(store.name(of).0);
        let character = self.text.chars().next().map_or(0, |c| c as i32);
        let (number, character) = match kind {
            "keypress" => (character, character),
            _ => (self.number, 0),
        };
        // That of a character has the character's own name.
        let key = match (kind, &self.text[..]) {
            ("keypress", "\r") => "Enter",
            ("keypress", "\t") => "Tab",
            ("keypress", of) => of,
            _ => &self.key,
        };
        let is_composing = composition::found(s.interpreter, s.mem).is_some();
        let given = [
            ("view", Value::object(global)),
            ("key", name(key)),
            ("code", name(&self.code)),
            ("location", Value::int(self.location)),
            ("repeat", Value::boolean(self.repeats)),
            ("keyCode", Value::int(number)),
            ("charCode", Value::int(character)),
            ("altKey", Value::boolean(self.keys.alt)),
            ("ctrlKey", Value::boolean(self.keys.control)),
            ("metaKey", Value::boolean(self.keys.meta)),
            ("shiftKey", Value::boolean(self.keys.shift)),
            ("isComposing", Value::boolean(is_composing)),
        ];
        let flags = event::flag::BUBBLES | event::flag::CANCELABLE | event::flag::COMPOSED;
        let home = Home::KeyboardEvent;
        Value::object(event::create(
            s.interpreter,
            s.mem,
            home,
            kind,
            flags,
            &given,
        ))
    }

    /// Neither the page nor what it is shown by has a use for the key.
    fn is_left(&self, s: &mut Step<'_, '_>) -> Next {
        if self.is_down {
            happened(s.interpreter, s.mem, || Happened::LeavesKey(self.act));
        }
        Next::Return(Value::UNDEFINED)
    }

    /// WebFrameWidgetImpl::HandleKeyEvent: whether it asks for the menu of the browser.
    fn is_of_menu(&self) -> bool {
        let Keys {
            alt,
            control,
            meta,
            shift,
        } = self.keys;
        let is_one = match &self.key[..] {
            "ContextMenu" => !shift,
            "F10" => shift,
            _ => false,
        };
        self.is_down && is_one && !(alt || control || meta)
    }

    /// How far the key scrolls, in pixels of a window of this height.
    fn scrolls(&self, height: f64) -> Option<[f64; 2]> {
        const LINE: f64 = 40.0;
        // Further than any page goes.
        const ALL: f64 = 1e9;
        let page = (height * 0.875).max(1.0);
        Some(match &self.key[..] {
            "ArrowDown" => [0.0, LINE],
            "ArrowUp" => [0.0, -LINE],
            "ArrowRight" => [LINE, 0.0],
            "ArrowLeft" => [-LINE, 0.0],
            "PageDown" => [0.0, page],
            "PageUp" => [0.0, -page],
            " " if self.keys.shift => [0.0, -page],
            " " => [0.0, page],
            "End" => [0.0, ALL],
            "Home" => [0.0, -ALL],
            _ => return None,
        })
    }
}

/// The element that the keys go to: what has the focus, or else the body or the root.
pub fn target(s: &Step<'_, '_>) -> Ref<Node> {
    let of = window::document(s.interpreter, s.mem);
    let body = || document::body(s.mem, of).some();
    let root = || crate::node::document_element(s.mem, of).some();
    let found = kept::focused(s.mem, of).or_else(body).or_else(root);
    found.unwrap_or(of)
}

/// The click that a key makes of an element.
pub fn clicks(s: &mut Step<'_, '_>, r: Ref<Node>, into: usize, then: i32) -> Next {
    let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
    let given = [
        ("view", Value::object(global)),
        ("pointerId", Value::int(-1)),
    ];
    let flags = event::flag::BUBBLES | event::flag::CANCELABLE | event::flag::COMPOSED;
    let home = Home::PointerEvent;
    let click = event::create(s.interpreter, s.mem, home, "click", flags, &given);
    let given = [Value::object(click), Value::object(r), Value::int(OUTSIDE)];
    s.run(web(s.interpreter.store).dispatch, given, into, then)
}

/// The task of a key: `A` has it, as `written` has it, and `B` the realm that it was given to, which who gives the page its keys hears of when the
/// page is through with one. The picker that had it may be gone by then.
///
/// Where it has more than one character, the first is lost if the press itself did something or a listener took it, as `suppress_next_keypress_event_`
/// of Chromium's WebFrameWidgetImpl has it. Each of the others is typed, wherever the focus is by then.
pub fn hears_key(s: &mut Step<'_, '_>) -> Next {
    let of = given(s);
    let characters: Vec<char> = of.text.chars().collect();
    let types = web(s.interpreter.store).types;
    let at = s.stage() as usize;
    if characters.len() < 2 && at == 0 {
        return s.run(types, [s.at(A)], OWN, 1);
    }
    if characters.len() > 1 {
        // Tab and Backspace do what they do as they are pressed.
        let is_own = characters
            .last()
            .is_some_and(|of| of.is_control() && *of != '\r');
        if at == 0 {
            let what = if is_own { Part::All } else { Part::Press };
            let given = [part(s, what, "")];
            return s.run(types, given, OWN, 1);
        }
        let is_lost = at == 1 && (is_own || s.at(OWN) == Value::FALSE);
        let at = at - 1 + usize::from(is_lost);
        // Those of Backspace and Escape are no characters (`WebKeyboardEvent::IsCharacterKey`).
        let is_one = |of: &&char| !matches!(of, '\u{8}' | '\u{1b}');
        if let Some(character) = characters.get(at).filter(is_one) {
            let given = [part(s, Part::Character, &character.to_string())];
            return s.run(types, given, OWN, at as i32 + 2);
        }
    }
    if of.is_down {
        let realm = s.at(B).as_handle::<{ tag::STATE }, Realm>();
        let realm = realm.expect("`queue` gave it");
        frames::within(s.interpreter, s.mem, realm, |interpreter, mem| {
            happened(interpreter, mem, || Happened::HadKey(of.act));
        });
    }
    Next::Return(Value::UNDEFINED)
}

/// The task of a `Changed::Pings`: `A` has its number.
pub fn had_ping(s: &mut Step<'_, '_>) -> Next {
    let number = s.at(A).as_number().expect("`changed` gave it") as u32;
    happened(s.interpreter, s.mem, || Happened::HadPing(number));
    Next::Return(Value::UNDEFINED)
}

/// What a key does: `A` has it.
pub fn types(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const DOWN: i32 = 1;
    const PRESSED: i32 = 2;
    const DOES: i32 = 3;
    const WRITES: i32 = 4;
    const SUBMITS: i32 = 5;
    const CHANGED: i32 = 6;
    const UP: i32 = 7;
    const DONE: i32 = 8;
    const CHOOSES: i32 = 9;
    const LOOKS: i32 = 10;
    const ESCAPED: i32 = 11;
    let store: &Store = s.interpreter.store;
    let dispatch = web(store).dispatch;
    if s.stage() == 0 {
        event_timing::acts(s.interpreter, s.mem);
        let keys = given(s).keys;
        pointer::hears_keys(s, keys);
    }
    let of = given(s);
    let at = target(s);
    let states = States { store, mem: s.mem };
    let by = person::key_of(states, at);
    let is_date = states.temporal(at).is_some();
    let is_choice = is_date || select_type::is_select(states, at) && !states.is_disabled(at);
    match s.stage() {
        0 if picker::is_own(s.interpreter, s.mem) && !picker::passes(s) => match of.is_down {
            true if of.part == Part::Press => Next::Return(Value::UNDEFINED),
            true => picker::types(s, (&of.key, &of.text), of.keys),
            false => Next::Return(Value::UNDEFINED),
        },
        0 if of.part == Part::Character => {
            let event = of.event(s, "keypress");
            let given = [event, Value::object(at), Value::int(OUTSIDE)];
            s.run(dispatch, given, GOT, PRESSED)
        }
        0 => {
            match picker::hears(s, &of.key, of.keys, of.is_down) {
                (_, Some(given)) => return s.run(web(store).picker_suggests, given, GOT, 0),
                (true, _) => return Next::Return(Value::UNDEFINED),
                (false, None) => {}
            }
            // §6.4.2 "activation triggering input event".
            if of.is_down && of.key != "Escape" {
                window::touches(s.interpreter, s.mem);
            }
            // Who has the focus is to be seen from the first key on.
            let page = window::document(s.interpreter, s.mem);
            let is_plain = !matches!(&of.key[..], "Shift" | "Control" | "Alt" | "Meta");
            if of.is_down && is_plain {
                kept::set_pointed(s.mem, page, false);
            }
            if let Some(focused) = kept::focused(s.mem, page).filter(|_| of.is_down && is_plain)
                && !kept::is_visible(s.mem, page)
            {
                kept::set(s.mem, page, focused, true);
            }
            let (kind, then) = if of.is_down {
                ("keydown", DOWN)
            } else {
                ("keyup", UP)
            };
            let event = of.event(s, kind);
            s.run(
                dispatch,
                [event, Value::object(at), Value::int(OUTSIDE)],
                GOT,
                then,
            )
        }
        DOWN | PRESSED if s.at(GOT) == Value::FALSE => Next::Return(Value::FALSE),
        DOWN if of.part == Part::Press => Next::Return(Value::UNDEFINED),
        // A tab is written as a letter is, and no other control character is.
        PRESSED if of.part == Part::Character && of.text == "\t" => s.to(WRITES),
        PRESSED if of.part == Part::Character && of.text != "\r" && *of.text < *" " => {
            Next::Return(Value::UNDEFINED)
        }
        DOWN if of.is_of_menu() => s.run_last(web(store).menu_by_key, []),
        // §6.10.1 "close request".
        DOWN if of.key == "Escape" => {
            let machine = web(store).raised.escapes;
            s.run(machine, [], GOT, ESCAPED)
        }
        ESCAPED if s.at(GOT) == Value::FALSE => of.is_left(s),
        DOWN if by == Some(person::Presses::Link) && of.key == "Enter" => clicks(s, at, GOT, DONE),
        DOWN if is_choice => s.to(CHOOSES),
        CHOOSES | LOOKS => {
            let found = match s.stage() {
                CHOOSES if is_date => temporal::keydown(s, at, &of.key, of.keys),
                _ if is_date => temporal::keypress(s, at, &of.text),
                CHOOSES => need!(select_type::keydown(s, at, &of.key, of.keys)),
                _ => need!(select_type::keypress(s, at, &of.text, of.keys)),
            };
            match found {
                Some(Does::Submits) => s.to(CHANGED),
                Some(Does::Opens) => s.run_last(web(store).picker_opens, [Value::object(at)]),
                Some(Does::Fires(fires)) => {
                    if fires == Fires::Nothing {
                        return Next::Return(Value::UNDEFINED);
                    }
                    let given = [Value::object(at), Value::boolean(fires == Fires::Both)];
                    s.run_last(web(store).choice_tells, given)
                }
                None if s.stage() == CHOOSES && of.types() => {
                    let event = of.event(s, "keypress");
                    let given = [event, Value::object(at), Value::int(OUTSIDE)];
                    s.run(dispatch, given, GOT, PRESSED)
                }
                None => s.to(DOES),
            }
        }
        PRESSED if is_choice => s.to(LOOKS),
        DOWN if of.types() => {
            let event = of.event(s, "keypress");
            s.run(
                dispatch,
                [event, Value::object(at), Value::int(OUTSIDE)],
                GOT,
                PRESSED,
            )
        }
        DOWN | PRESSED => s.to(DOES),
        DOES => {
            let (key, keys) = key_bindings::bound(&of.key, of.keys);
            let is_open =
                typing::is_open(states, at) || edits::host(s.interpreter, s.mem).is_some();
            if let Some(is_again) = edits::turns_of_key(key, keys).filter(|_| is_open) {
                let given = [Value::boolean(is_again), Value::FALSE];
                return s.run_last(web(store).turns_back, given);
            }
            if let Some((kind, text)) = edits::of_key(key, &of.text, keys)
                && let Some(host) = edits::host(s.interpreter, s.mem)
                && shadow::includes(s.mem, host, at)
            {
                let data = match text.is_empty() {
                    true => Value::HOLE,
                    false => text::of_str(s.mem, &text),
                };
                let given = [Value::int(kind as i32), data, Value::FALSE];
                return s.run_last(web(store).does_edit, given);
            }
            if let Some(write) = typing::write_of(states, at, key, &of.text, keys) {
                let event = write.event(s, "beforeinput", event::flag::CANCELABLE);
                return s.run(
                    dispatch,
                    [event, Value::object(at), Value::int(OUTSIDE)],
                    GOT,
                    WRITES,
                );
            }
            if let Some(is_cut) = key_bindings::copies(key, keys) {
                return s.run_last(web(store).copies, [Value::boolean(is_cut), Value::FALSE]);
            }
            if keys.control && !keys.alt && !keys.meta && key.eq_ignore_ascii_case("a") {
                return s.run_last(web(store).selects_all, [Value::object(at)]);
            }
            let moves = need!(frame_selection::key(s, at, key, keys));
            let is_arrow = matches!(&of.key[..], "ArrowDown" | "ArrowUp");
            let states = States { store, mem: s.mem };
            if is_arrow && of.keys == Keys::default() && suggestions::has(states, at) {
                let given = [Value::object(at), Value::TRUE];
                tasks::queue(s.interpreter, s.mem, web(store).picker_offers, given);
            }
            match moves {
                Moves::No => {}
                Moves::Moved => return Next::Return(Value::UNDEFINED),
                Moves::Selects => return s.run_last(web(store).selected, [Value::object(at)]),
            }
            let is_free = !(of.keys.control || of.keys.meta || of.keys.alt);
            match (&of.key[..], by) {
                ("Tab", _) if is_free => {
                    if let Some(fires) = temporal::goes(store, s.mem, at, Goes::Tab(!of.keys.shift))
                    {
                        return match fires {
                            Fires::Nothing => Next::Return(Value::UNDEFINED),
                            _ => s.run_last(
                                web(store).choice_tells,
                                [Value::object(at), Value::TRUE],
                            ),
                        };
                    }
                    let is_on = Value::boolean(!of.keys.shift);
                    s.run_last(web(store).tabs, [is_on, Value::HOLE])
                }
                ("Enter", Some(person::Presses::Button)) => clicks(s, at, GOT, DONE),
                // It clicks as the key goes up.
                (" ", Some(person::Presses::Button | person::Presses::Box)) => {
                    Next::Return(Value::UNDEFINED)
                }
                _ if is_free || of.key == "Home" || of.key == "End" => {
                    let height = window::sizes(s.interpreter, s.mem).viewport()[1];
                    let Some(by) = of.scrolls(height) else {
                        return of.is_left(s);
                    };
                    if need!(view::turn(s, (at, None), by)).is_none() {
                        pointer::turns_around(s, by);
                    }
                    Next::Return(Value::UNDEFINED)
                }
                _ => of.is_left(s),
            }
        }
        WRITES if of.text != "\t" && s.at(GOT) == Value::FALSE => Next::Return(Value::UNDEFINED),
        WRITES => {
            // The listener may have changed the field, or taken the focus from it.
            let (key, keys) = key_bindings::bound(&of.key, of.keys);
            let Some(write) = typing::write_of(states, at, key, &of.text, keys) else {
                return Next::Return(Value::UNDEFINED);
            };
            if write.is_line() && !states.is_one(at, &["textarea"]) {
                // Input Events 2 §4.1.2: in a field of one line it submits, behind the event for what was written.
                return s.to(SUBMITS);
            }
            if write.is_text() {
                let given = text::of_str(s.mem, &of.text);
                return s.run_last(web(store).writes_text, [Value::object(at), given]);
            }
            if !write.goes_into(s.interpreter, s.mem, at) {
                return Next::Return(Value::UNDEFINED);
            }
            if suggestions::has(States { store, mem: s.mem }, at) {
                let given = [Value::object(at), Value::FALSE];
                tasks::queue(s.interpreter, s.mem, web(store).picker_offers, given);
            }
            let event = write.event(s, "input", 0);
            s.run(
                dispatch,
                [event, Value::object(at), Value::int(OUTSIDE)],
                GOT,
                DONE,
            )
        }
        SUBMITS => {
            let page = window::document(s.interpreter, s.mem);
            let is_changed = typing::is_changed(store, s.mem, page, at);
            kept::note_before(s.mem, page, None);
            if !is_changed {
                return s.to(CHANGED);
            }
            let flags = event::flag::BUBBLES;
            let event = event::create(s.interpreter, s.mem, Home::Event, "change", flags, &[]);
            let given = [Value::object(event), Value::object(at), Value::int(OUTSIDE)];
            s.run(dispatch, given, GOT, CHANGED)
        }
        // HTML §4.10.22.2 "Implicit submission".
        CHANGED => {
            let Some(form) = states.form(at) else {
                return Next::Return(Value::UNDEFINED);
            };
            let controls = states.controls(form, |states, r| {
                states.submits(r) || control::blocks_submission(states, r)
            });
            let button = controls.iter().copied().find(|r| states.submits(*r));
            match button {
                Some(button) if states.is_disabled(button) => Next::Return(Value::UNDEFINED),
                Some(button) => clicks(s, button, GOT, DONE),
                None if controls.len() > 1 => Next::Return(Value::UNDEFINED),
                None => {
                    let given = [Value::object(form), Value::NULL, Value::TRUE];
                    s.run_last(web(store).submit, given)
                }
            }
        }
        UP if of.key == " " && s.at(GOT) != Value::FALSE => match by {
            Some(person::Presses::Button | person::Presses::Box) => clicks(s, at, GOT, DONE),
            _ => Next::Return(Value::UNDEFINED),
        },
        _ => Next::Return(Value::UNDEFINED),
    }
}
