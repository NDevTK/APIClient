//! What the person does to a page: which of its elements take a click, and the click itself, with the pointer as UI Events §3.4.5 "Mouse
//! Event Order" and Pointer Events §4.2 have it, or with the keys where no pointer hits the element.
//!
//! Residual: the pointer does not move onto the element first, and the element does not take the focus from it. The diff that has the person
//! type and move brings both; it shows as a menu that opens on `mouseover` or on `focus` and stays closed.
//! Residual: Tab goes to the element at once, without the stops between, and a radio button is not come to by the arrows. The diff that has
//! the order of the stops brings both; it shows as a listener of `focus` on an earlier link that did not run.

use crate::activation;
use crate::document;
use crate::event;
use crate::focus;
use crate::member::web;
use crate::state::{self, States, is_disabled_control};
use crate::target::{self, OUTSIDE};
use crate::view::{self, Struck};
use crate::window;
use renderer_dom::focus::focused;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, Tree};
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Early, Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::ObjectValue;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{Name, Store};
use renderer_js::text;

/// The events of a click in their order, and the interface of each.
const CLICK: [(&str, Home); 5] = [
    ("pointerdown", Home::PointerEvent),
    ("mousedown", Home::MouseEvent),
    ("pointerup", Home::PointerEvent),
    ("mouseup", Home::MouseEvent),
    ("click", Home::PointerEvent),
];

/// How the person clicks an element.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum By {
    Pointer = 1,
    /// They go to it with Tab and press the key.
    Enter,
    Space,
}

impl By {
    /// What the name of the host's call and its value say: see `tell`.
    pub fn told(store: &Store, call: Name, value: Value) -> Option<Option<By>> {
        (call == store.name(ACT)).then(|| match value.as_int().expect("a number") {
            1 => Some(By::Pointer),
            2 => Some(By::Enter),
            3 => Some(By::Space),
            _ => None,
        })
    }
}

/// The host's call that says how an element is clicked, or that nobody can.
const ACT: &str = "act";

fn tell(s: &mut Step<'_, '_>, by: Option<By>, into: usize, then: i32) -> Next {
    let call = Value::name(s.interpreter.store.name(ACT).0);
    if by.is_some() {
        window::touches(s.interpreter, s.mem);
    }
    let by = by.map_or(0, |by| by as i32);
    s.run(Machine::Host, [call, Value::int(by)], into, then)
}

/// An event of the keys: which, the key, and whether the click is off where it is canceled.
type Pressed = (&'static str, By, bool);

/// What pressing its key does to an element that has the focus, `None` for the click: measured in Chrome 159. Enter clicks a link as it goes
/// down and a button as it types, and Space clicks a box as it goes up.
const LINK: &[Option<Pressed>] = &[
    Some(("keydown", By::Enter, true)),
    None,
    Some(("keyup", By::Enter, false)),
];
const BUTTON: &[Option<Pressed>] = &[
    Some(("keydown", By::Enter, true)),
    Some(("keypress", By::Enter, true)),
    None,
    Some(("keyup", By::Enter, false)),
];
const BOX: &[Option<Pressed>] = &[
    Some(("keydown", By::Space, true)),
    Some(("keypress", By::Space, false)),
    Some(("keyup", By::Space, true)),
    None,
];

fn pressed(states: States<'_>, r: Ref<Node>) -> Option<&'static [Option<Pressed>]> {
    const BUTTONS: [&str; 7] = [
        "submit", "button", "reset", "image", "file", "color", "summary",
    ];
    if states.is_input(r, &["checkbox", "radio"]) {
        return Some(BOX);
    }
    if states.is_input(r, &BUTTONS) || states.is_one(r, &["button", "summary"]) {
        return Some(BUTTON);
    }
    let is_link = states.is_one(r, &["a", "area"]) && states.has(r, "href");
    is_link.then_some(LINK)
}

/// How the keys click an element, where they do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Presses {
    Link,
    Button,
    Box,
}

pub fn key_of(states: States<'_>, r: Ref<Node>) -> Option<Presses> {
    let plan = pressed(states, r).filter(|_| !is_disabled_control(states.store, states.mem, r))?;
    Some(match plan {
        LINK => Presses::Link,
        BUTTON => Presses::Button,
        _ => Presses::Box,
    })
}

/// The key that clicks the element where Tab comes to it.
fn key(s: &mut Step<'_, '_>, r: Ref<Node>) -> Early<Option<By>> {
    let states = States {
        store: s.interpreter.store,
        mem: s.mem,
    };
    let key = match pressed(states, r) {
        _ if !states.is_a_stop(r) => return Ok(None),
        None => return Ok(None),
        Some(plan) if plan == BOX => By::Space,
        Some(_) => By::Enter,
    };
    Ok(focus::is_focusable(s, r)?.then_some(key))
}

fn event_of(s: &mut Step<'_, '_>, home: Home, kind: &str, more: &[(&str, Value)]) -> Value {
    let flags = event::flag::BUBBLES | event::flag::CANCELABLE | event::flag::COMPOSED;
    let view = Value::object(s.interpreter.intrinsic(s.mem, Intrinsic::Global));
    let mut given = vec![("view", view)];
    given.extend(more);
    let event = event::create(s.interpreter, s.mem, home, kind, flags, &given);
    Value::object(event)
}

/// UI Events §3.6.1 KeyboardEvent, for a key that Chrome 159 types with a character or, as Tab, without.
fn typed(s: &mut Step<'_, '_>, kind: &str, key: Option<By>) -> Value {
    let (key, code, number) = match key {
        Some(By::Enter) => ("Enter", "Enter", 13),
        Some(_) => (" ", "Space", 32),
        None => ("Tab", "Tab", 9),
    };
    let store: &Store = s.interpreter.store;
    let [key, code] = [key, code].map(|of| Value::name(store.name(of).0));
    let character = if kind == "keypress" { number } else { 0 };
    let given = [
        ("key", key),
        ("code", code),
        ("keyCode", Value::int(number)),
        ("charCode", Value::int(character)),
    ];
    event_of(s, Home::KeyboardEvent, kind, &given)
}

/// The person clicks the element in `A`: what of it stands where a pointer comes, or by its key. The host hears first how, or that nobody can,
/// where the element is clicked all the same for what the page does then.
pub fn click(s: &mut Step<'_, '_>) -> Next {
    /// What the pointer is on.
    const AT: usize = OWN;
    const GOT: usize = OWN + 1;
    /// Whether the click is off.
    const IS_OFF: usize = OWN + 2;
    /// Where the pointer is in the window.
    const POINT: usize = OWN + 3;
    const SHOWN: i32 = 1;
    const KEYS: i32 = 2;
    const TAB: i32 = 3;
    const MOVES: i32 = 4;
    const MOVED: i32 = 5;
    /// Of so many stages each has one event.
    const MANY: i32 = 16;
    const POINTER: i32 = MANY;
    const PRESSES: i32 = 2 * MANY;
    let r = s.object(A);
    let store: &Store = s.interpreter.store;
    let dispatch = web(store).dispatch;
    let nobody = |s: &mut Step<'_, '_>, r| {
        s.set(AT, Value::object(r));
        s.set(POINT, Value::int(0));
        s.set(POINT + 1, Value::int(0));
        tell(s, None, GOT, POINTER)
    };
    match s.stage() {
        0 => match need!(view::struck(s, r)) {
            Struck::On(at, _) | Struck::Off(at) => {
                s.run(web(store).show, [Value::object(at)], GOT, SHOWN)
            }
            Struck::Nowhere => s.to(KEYS),
        },
        SHOWN => match need!(view::struck(s, r)) {
            Struck::On(at, point) => {
                s.set(AT, Value::object(at));
                s.set(POINT, Value::number(point[0]));
                s.set(POINT + 1, Value::number(point[1]));
                tell(s, Some(By::Pointer), GOT, POINTER)
            }
            Struck::Off(_) | Struck::Nowhere => s.to(KEYS),
        },
        KEYS => match need!(key(s, r)) {
            Some(by) => tell(s, Some(by), GOT, TAB),
            None => nobody(s, r),
        },
        TAB => {
            let document = window::document(s.interpreter, s.mem);
            let body = || document::body(s.mem, document).some();
            let from = focused(s.mem, document).or_else(body).unwrap_or(document);
            let event = typed(s, "keydown", None);
            let given = [event, Value::object(from), Value::int(OUTSIDE)];
            s.run(dispatch, given, GOT, MOVES)
        }
        MOVES if s.at(GOT) == Value::FALSE => nobody(s, r),
        MOVES => {
            let given = [Value::object(r), Value::int(focus::SCROLLS)];
            s.run(web(store).refocus, given, GOT, MOVED)
        }
        MOVED => {
            let document = window::document(s.interpreter, s.mem);
            if focused(s.mem, document) != Some(r) {
                return nobody(s, r);
            }
            s.set(IS_OFF, Value::FALSE);
            s.set(GOT, Value::TRUE);
            let event = typed(s, "keyup", None);
            s.run(
                dispatch,
                [event, Value::object(r), Value::int(OUTSIDE)],
                AT,
                PRESSES,
            )
        }
        stage if stage < PRESSES => {
            let Some((kind, home)) = CLICK.get((stage - POINTER) as usize) else {
                return Next::Return(Value::UNDEFINED);
            };
            let mouse = Value::name(store.name("mouse").0);
            let of_pointer = [
                ("pointerId", Value::int(1)),
                ("pointerType", mouse),
                ("isPrimary", Value::TRUE),
            ];
            let mut given = vec![
                ("detail", Value::int(1)),
                ("clientX", s.at(POINT)),
                ("clientY", s.at(POINT + 1)),
            ];
            if *home == Home::PointerEvent {
                given.extend(of_pointer);
            }
            let event = event_of(s, *home, kind, &given);
            s.run(
                dispatch,
                [event, s.at(AT), Value::int(OUTSIDE)],
                GOT,
                stage + 1,
            )
        }
        stage => {
            let states = States { store, mem: s.mem };
            let plan = pressed(states, r).unwrap_or_default();
            let at = (stage - PRESSES) as usize;
            let before = at.checked_sub(1).and_then(|at| plan.get(at).copied());
            if let Some(Some((_, _, true))) = before
                && s.at(GOT) == Value::FALSE
            {
                s.set(IS_OFF, Value::TRUE);
            }
            let is_off = s.at(IS_OFF) == Value::TRUE;
            let event = match plan.get(at).copied() {
                None => return Next::Return(Value::UNDEFINED),
                // Nothing is typed by a key whose press was canceled.
                Some(Some(("keypress", ..)) | None) if is_off => {
                    s.set(GOT, Value::TRUE);
                    return s.to(stage + 1);
                }
                Some(Some((kind, by, _))) => typed(s, kind, Some(by)),
                Some(None) => {
                    let given = [("pointerId", Value::int(-1))];
                    event_of(s, Home::PointerEvent, "click", &given)
                }
            };
            s.run(
                dispatch,
                [event, Value::object(r), Value::int(OUTSIDE)],
                GOT,
                stage + 1,
            )
        }
    }
}

fn listens(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> bool {
    CLICK.iter().any(|(kind, _)| {
        let kind = interpreter.store.name(kind);
        target::has(interpreter, mem, r, kind)
    })
}

/// The elements of the document that something happens at when the person clicks them, in the order of the tree: one that has a listener
/// for it, one that can be used below another that has one, and a link or a button that sends what is from outside or a form.
pub fn takes_clicks(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Vec<Ref<Node>> {
    let store: &Store = interpreter.store;
    let document = window::document(interpreter, mem);
    let global = interpreter.intrinsic(mem, Intrinsic::Global);
    let everywhere = listens(interpreter, mem, global) || listens(interpreter, mem, document);
    let mut all = Vec::new();
    // The element and whether one above it listens, for each that the walk stands in.
    let mut above: Vec<(Ref<Node>, bool)> = Vec::new();
    let mut at = document;
    while let Some((next, _)) = node::after(mem, document, at) {
        at = next;
        if !mem.get(at).is_a(Kind::Element) {
            continue;
        }
        let parent = mem.get(at).parent();
        while above
            .last()
            .is_some_and(|(of, _)| Some(*of) != parent.some())
        {
            above.pop();
        }
        let is_heard = above.last().map_or(everywhere, |of| of.1);
        let own = listens(interpreter, mem, at);
        above.push((at, is_heard || own));
        let does = activation::use_of(interpreter, mem, at);
        let is_one = own || does.sends || does.is_used && is_heard;
        if is_one && !state::is_disabled_control(store, mem, at) {
            all.push(at);
        }
    }
    all
}

/// What an element is by its name and its classes: those of a kind are made by the same code of the page and do the same.
pub fn kind(store: &Store, mem: &Mem, r: Ref<Node>) -> Name {
    let states = States { store, mem };
    let class = states.value(r, "class");
    let class = class.map(|class| text::whole(store, mem, class).to_string());
    let local = store.text(mem.get(r).name().local()).to_string();
    store.name(&format!("{local} {}", class.unwrap_or_default()))
}

/// Where a node stands below the document: its number among the children of each that it stands in.
pub fn place(mem: &Mem, r: Ref<Node>) -> Vec<u32> {
    let mut place = Vec::new();
    let mut at = r;
    while let Some(parent) = mem.get(at).parent().some() {
        let before = node::children(mem, parent).take_while(|child| *child != at);
        place.push(before.count() as u32);
        at = parent;
    }
    place.reverse();
    place
}

/// The element there, if one is.
pub fn at_place(mem: &Mem, document: Ref<Node>, place: &[u32]) -> Option<Ref<Node>> {
    let found = place.iter().try_fold(document, |at, number| {
        node::children(mem, at).nth(*number as usize)
    });
    found.filter(|r| mem.get(*r).is_a(Kind::Element))
}

/// A selector that the element alone matches: by the `id` of the nearest one above it that has one of its own, and from there by the
/// numbers among their kind.
pub fn selector(store: &Store, mem: &Mem, r: Ref<Node>) -> String {
    let states = States { store, mem };
    let mut parts = Vec::new();
    let mut at = Some(r);
    while let Some(of) = at {
        let id = states
            .value(of, "id")
            .map(|id| text::whole(store, mem, id).to_string());
        let is_plain = |id: &String| {
            let mut units = id.chars();
            units.next().is_some_and(|c| c.is_ascii_alphabetic())
                && units.all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
        };
        if let Some(id) = id.filter(is_plain) {
            parts.push(format!("#{id}"));
            break;
        }
        let name = mem.get(of).name();
        let local: Name = name.local();
        let parent = mem.get(of).parent().some();
        let same = parent.map_or(1, |parent| {
            let before = node::children(mem, parent).take_while(|child| *child != of);
            let same = before.filter(|child| {
                mem.get(*child).is_a(Kind::Element) && mem.get(*child).name() == name
            });
            same.count() + 1
        });
        let local = store.text(local).to_string();
        parts.push(match &local[..] {
            "html" | "body" => local,
            _ => format!("{local}:nth-of-type({same})"),
        });
        at = states.parent(of);
    }
    parts.reverse();
    parts.join(" > ")
}
