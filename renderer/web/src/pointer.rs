//! What the person does with the pointer, as events of the page: Pointer Events 4 §11.3 "Mouse Event Order" and §4.2 "Pointer Event
//! types" and §11 "Compatibility Mapping with Mouse Events". The orders are Chrome 159's.
//!
//! Residual. Not covered: an image in `cursor`. The next diff builds: the picture that the window has the pointer
//! look like. Absence shows as: a page's own image as the cursor that is an arrow.

use crate::capture;
use crate::drag;
use crate::editing::key_bindings;
use crate::editing::selection_controller::{self, Kind as Goes};
use crate::event;
use crate::event_timing;
use crate::focus;
use crate::member::web;
use crate::picker::suggestions;
use crate::select_type::{self, Fires};
use crate::state::{States, is_disabled_control};
use crate::target::{self, OUTSIDE};
use crate::temporal;
use crate::view;
use crate::visit::{Act, Happened, Keys, Pointer, happened};
use crate::{frames, hover, others, pace, picker, rendering, scroll_bar, tasks, window};
use renderer_dom::focus as kept;
use renderer_dom::fragment;
use renderer_dom::node::{self, Node};
use renderer_dom::pointed::{self, Turned};
use renderer_dom::raised;
use renderer_dom::{Kind, Tree, shadow};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Early, Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::realm::{Intrinsic, Realm, realm_value};
use renderer_js::store::Store;

/// Has the page do what an act of the person's leads to, in a task of its own.
pub fn queue(interpreter: &Interpreter<'_>, mem: &mut Mem, what: &Pointer) {
    // It is in pixels of the screen already.
    let given = held(mem, what, 1.0);
    tasks::queue_of_person(interpreter, mem, web(interpreter.store).points, [given]);
    if matches!(what.act, Act::Press(..) | Act::Release(..)) {
        pace::is_awaited(interpreter, mem);
    }
}

/// The `Row` that `act` reads, in pixels of the screen, of an act in the pixels of a window with this zoom.
pub fn held(mem: &mut Mem, what: &Pointer, zoom: f64) -> Value {
    let (act, of) = match what.act {
        Act::Move => (0, [0.0; 2]),
        Act::Leave => (1, [0.0; 2]),
        Act::Press(button, clicks) => (2, [button, clicks].map(f64::from)),
        Act::Release(button, clicks) => (3, [button, clicks].map(f64::from)),
        Act::Wheel(delta, _) => (4, delta.map(|side| side * zoom)),
        Act::Over => (5, [0.0; 2]),
        Act::Drag => (6, [0.0; 2]),
        Act::DragLeave => (7, [0.0; 2]),
        Act::Drop => (8, [0.0; 2]),
    };
    let Keys {
        alt,
        control,
        meta,
        shift,
    } = what.keys;
    let numbers = [f64::from(act), of[0], of[1]].into_iter();
    let at = what.at.map(|side| side * zoom);
    let numbers = numbers.chain([at, what.screen, what.moved].concat());
    let numbers = numbers.chain([f64::from(what.buttons)]).map(Value::number);
    let keys = [alt, control, meta, shift].map(Value::boolean);
    let own = Value::number(what.number.into());
    let scrolls = match what.act {
        Act::Wheel(_, scrolls) => scrolls.map(|side| side * zoom),
        _ => [0.0; 2],
    };
    let own = [own].into_iter().chain(scrolls.map(Value::number));
    let cells: Vec<Value> = numbers.chain(keys).chain(own).collect();
    let cells = List::default().extend(mem, cells);
    Row::value(Row::of(mem, cells))
}

/// The frame of this container and its realm, where what it shows is in this renderer.
pub fn inside(s: &Step<'_, '_>, r: Option<Ref<Node>>) -> Option<Ref<Realm>> {
    let frame = frames::of_element(s.interpreter, s.mem, r?)?;
    frames::realm_here(s.mem, frame)
}

/// The window of this container, where another renderer has what it shows.
pub fn elsewhere(s: &Step<'_, '_>, r: Option<Ref<Node>>) -> Option<u32> {
    frames::far_at(s.interpreter, s.mem, r?)
}

/// Where a point of the window is in the document that the container shows.
pub fn at_in(s: &mut Step<'_, '_>, container: Ref<Node>, at: [f64; 2]) -> Early<[f64; 2]> {
    if let Some(own) = view::in_content(s, container, at)? {
        return Ok(own);
    }
    // In a `foreignObject` its place is known, and not what turns it.
    let corner = view::content_corner(s, container)?.unwrap_or_default();
    Ok([0, 1].map(|axis| at[axis] - corner[axis]))
}

/// The same act, for the document in this realm.
fn goes_in(s: &mut Step<'_, '_>, realm: Ref<Realm>, act: &Pointer, into: usize, then: i32) -> Next {
    let points = Value::int(web(s.interpreter.store).points.number());
    let zoom = window::sizes(s.interpreter, s.mem).zoom;
    let given = [realm_value(realm), points, held(s.mem, act, zoom)];
    s.run(Machine::InRealm, given, into, then)
}

/// The act that a task has, in the pixels of the window that runs.
pub fn act(s: &Step<'_, '_>) -> Pointer {
    // In single floats as Chrome 159 has it: a place that was whole in these pixels is so again.
    let part = 1.0 / window::sizes(s.interpreter, s.mem).zoom as f32;
    let own = |pair: [f64; 2]| pair.map(|side| f64::from(side as f32 * part));
    let cells = *s.mem.get(s.row(A)).cells;
    let cell = |i: u32| cells.get(s.mem, i).expect("`queue` gave it each");
    let number = |i: u32| cell(i).as_number().expect("a number");
    let pair = |i: u32| [number(i), number(i + 1)];
    let of = pair(1).map(|of| of as u32);
    let [alt, control, meta, shift] = [10, 11, 12, 13].map(|i| cell(i) == Value::TRUE);
    Pointer {
        number: number(14) as u32,
        act: match number(0) as u32 {
            0 => Act::Move,
            1 => Act::Leave,
            2 => Act::Press(of[0], of[1]),
            3 => Act::Release(of[0], of[1]),
            5 => Act::Over,
            6 => Act::Drag,
            7 => Act::DragLeave,
            8 => Act::Drop,
            _ => Act::Wheel(own(pair(1)), own(pair(15))),
        },
        at: own(pair(3)),
        screen: pair(5),
        moved: pair(7),
        buttons: number(9) as u32,
        keys: Keys {
            alt,
            control,
            meta,
            shift,
        },
    }
}

/// An event of the act that is no PointerEvent but a MouseEvent.
fn is_of_mouse(kind: &str) -> bool {
    kind.starts_with("mouse") || kind == "dblclick"
}

/// The event of this type at the target, for the act.
pub fn event_of(s: &mut Step<'_, '_>, kind: &str, act: &Pointer, related: Value) -> Value {
    let number = |of: f64| Value::number(of);
    let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
    let mouse = Value::name(s.interpreter.store.name("mouse").0);
    // One that comes of a press or a release says how many there were, but for that of the pointer.
    let is_plain = is_of_mouse(kind) || matches!(kind, "click" | "auxclick");
    let (button, clicks) = match act.act {
        Act::Press(..) | Act::Release(..) if is_passage(kind) => (0, 0),
        Act::Press(button, clicks) | Act::Release(button, clicks) => (button as i32, clicks as i32),
        _ if is_of_mouse(kind) || kind == "wheel" => (0, 0),
        _ => (-1, 0),
    };
    let moved = match kind {
        "pointermove" | "mousemove" => act.moved,
        _ => [0.0; 2],
    };
    let mut given = vec![
        ("view", Value::object(global)),
        ("detail", Value::int(if is_plain { clicks } else { 0 })),
        ("clientX", number(act.at[0])),
        ("clientY", number(act.at[1])),
        ("screenX", number(act.screen[0])),
        ("screenY", number(act.screen[1])),
        ("movementX", number(moved[0])),
        ("movementY", number(moved[1])),
        ("button", Value::int(button)),
        ("buttons", Value::int(act.buttons as i32)),
        ("altKey", Value::boolean(act.keys.alt)),
        ("ctrlKey", Value::boolean(act.keys.control)),
        ("metaKey", Value::boolean(act.keys.meta)),
        ("shiftKey", Value::boolean(act.keys.shift)),
        ("relatedTarget", related),
    ];
    let home = match (kind, act.act) {
        ("wheel", Act::Wheel(delta, _)) => {
            given.extend([("deltaX", number(delta[0])), ("deltaY", number(delta[1]))]);
            Home::WheelEvent
        }
        _ if is_of_mouse(kind) => Home::MouseEvent,
        _ => {
            let is_capture = kind.ends_with("capture");
            let is_down = act.buttons != 0 && kind != "contextmenu" && !is_capture;
            let pressure = if is_down { 0.5 } else { 0.0 };
            given.extend([
                ("pointerId", Value::int(1)),
                ("pointerType", mouse),
                (
                    "isPrimary",
                    Value::boolean(is_capture || kind.starts_with("pointer")),
                ),
                ("pressure", number(pressure)),
            ]);
            Home::PointerEvent
        }
    };
    let flags = event::flag::BUBBLES | event::flag::CANCELABLE | event::flag::COMPOSED;
    let flags = match () {
        () if is_edge(kind) => 0,
        () if kind.ends_with("capture") => event::flag::BUBBLES | event::flag::COMPOSED,
        () => flags,
    };
    Value::object(event::create(
        s.interpreter,
        s.mem,
        home,
        kind,
        flags,
        &given,
    ))
}

/// An event of the mouse by which it comes to something or leaves it.
fn is_passage(kind: &str) -> bool {
    kind.strip_prefix("mouse")
        .is_some_and(|what| matches!(what, "over" | "out" | "enter" | "leave"))
}

/// Whether the event is one that each element hears by itself as the pointer comes into it or leaves it.
fn is_edge(kind: &str) -> bool {
    kind.ends_with("enter") || kind.ends_with("leave")
}

/// The events to come: the type, the target and the `relatedTarget` of each.
struct Plan<'a> {
    store: &'a Store,
    cells: Vec<Value>,
}

impl Plan<'_> {
    fn has(&mut self, kind: &str, at: Ref<Node>, related: Option<Ref<Node>>) {
        let kind = Value::name(self.store.name(kind).0);
        let related = related.map_or(Value::NULL, Value::object);
        self.cells.extend([kind, Value::object(at), related]);
    }

    /// The pointer comes from one to the other: what each of the two and of those around them hears, and between the events of the pointer and those of
    /// the mouse the one that it is sent to from now on.
    fn goes(
        &mut self,
        mem: &Mem,
        [old, new]: [Option<Ref<Node>>; 2],
        gets: Option<Ref<Node>>,
        is_lost: bool,
    ) {
        if old == new && !is_lost {
            if let Some(r) = gets {
                self.has("gotpointercapture", r, None);
            }
            return;
        }
        for of in ["pointer", "mouse"] {
            self.goes_of(mem, of, [old, new], gets, is_lost);
        }
    }

    /// The same of the events of one of the two.
    fn goes_of(
        &mut self,
        mem: &Mem,
        of: &str,
        [old, new]: [Option<Ref<Node>>; 2],
        gets: Option<Ref<Node>>,
        is_lost: bool,
    ) {
        let (left, come) = (
            pointed::around(self.store, mem, old),
            pointed::around(self.store, mem, new),
        );
        if let Some(old) = old.filter(|_| !is_lost) {
            self.has(&format!("{of}out"), old, new);
        }
        for r in left.iter().filter(|r| !come.contains(r)) {
            self.has(&format!("{of}leave"), *r, new);
        }
        if let Some(new) = new {
            self.has(&format!("{of}over"), new, old);
        }
        for r in come.iter().rev().filter(|r| !left.contains(r)) {
            self.has(&format!("{of}enter"), *r, old);
        }
        if let Some(r) = gets.filter(|_| of == "pointer") {
            self.has("gotpointercapture", r, None);
        }
    }
}

/// Whether no mouse event is fired at the element: at an option as at a control that is disabled.
fn is_off(states: States<'_>, r: Ref<Node>) -> bool {
    let is_in_one = || {
        let mut around = states.ancestors(r);
        let select = around.find(|r| states.is_one(*r, &["select"]));
        states.is_disabled(r) || select.is_some_and(|select| states.is_disabled(select))
    };
    is_disabled_control(states.store, states.mem, r)
        || states.is_one(r, &["option", "optgroup"]) && is_in_one()
}

/// Whether a button was down as the act came. The release of one may have gone to the picker that its press opened, of which no document hears.
fn was_held(act: &Pointer) -> bool {
    match act.act {
        Act::Press(..) => act.buttons.count_ones() > 1,
        Act::Release(..) => true,
        _ => act.buttons != 0,
    }
}

/// Whether a press of the document itself is on that moves over what it shows of others: these hear of the release alone.
fn has_drag(
    s: &Step<'_, '_>,
    (document, over): (Ref<Node>, Option<Ref<Node>>),
    act: &Pointer,
) -> bool {
    let is_far = elsewhere(s, over).is_some();
    let of = pointed::of(s.mem, document);
    let is_own = of.is_some_and(|of| match is_far {
        true => of.has_all != 0,
        false => of.keeps.some().is_none(),
    });
    act.act == Act::Move && act.buttons != 0 && is_own
}

/// The nearest that both are in, each itself too: Pointer Events 4 §11.3's target of a click whose press and release were at different ones.
fn common(store: &Store, mem: &Mem, a: Ref<Node>, b: Ref<Node>) -> Option<Ref<Node>> {
    let around = pointed::around(store, mem, Some(b));
    let mut all = pointed::around(store, mem, Some(a)).into_iter();
    all.find(|r| around.contains(r))
}

/// Has the selection go by an act at an element, and then the machine on.
fn selects(
    s: &mut Step<'_, '_>,
    act: &Pointer,
    (kind, at): (Goes, Ref<Node>),
    [into, then]: [usize; 2],
) -> Next {
    let clicks = match act.act {
        Act::Press(_, clicks) | Act::Release(_, clicks) => clicks,
        _ => 0,
    };
    let given = selection_controller::Act {
        kind,
        at,
        point: act.at,
        clicks,
        shift: act.keys.shift,
    };
    let given = selection_controller::given(s.mem, &given);
    s.run(web(s.interpreter.store).selects, [given], into, then as i32)
}

/// The task of an act of the pointer: `A` has it, as `queue` wrote it.
pub fn points(s: &mut Step<'_, '_>) -> Next {
    /// The `Row` of a `Plan`, how many of its events had their turn, and what the last one came to.
    const PLAN: usize = OWN;
    const DONE: usize = OWN + 1;
    const GOT: usize = OWN + 2;
    /// What a press looks at for something that takes the focus.
    const LOOKS: usize = OWN + 3;
    /// Whether the pointer came over the container that it is over with this act.
    const ENTERED: usize = OWN + 4;
    /// What a wheel is turned over, or a hole.
    const TURNED: usize = OWN + 5;
    /// Whether the pointer is on a scroll bar, whose press leaves the focus where it is.
    const ON_BAR: usize = OWN + 6;
    /// What the pointer is on, or null, once the element that has it loses it by this act, or undefined.
    const BENEATH: usize = OWN + 7;
    /// Whether the act is that of an element that has the pointer, of which no frame beneath it hears.
    const IS_HELD: usize = OWN + 8;
    const TELLS: i32 = 1;
    const TOLD: i32 = 2;
    const TAKES: i32 = 3;
    const TAKEN: i32 = 4;
    const SCROLLS: i32 = 5;
    const LEFT: i32 = 6;
    const ENTERS: i32 = 7;
    const BARE: i32 = 8;
    const PRESSES: i32 = 9;
    const DRAGS: i32 = 10;
    const RELEASES: i32 = 11;
    const BEGUN: i32 = 12;
    let store: &Store = s.interpreter.store;
    let document = window::document(s.interpreter, s.mem);
    let act = act(s);
    if matches!(act.act, Act::Drag | Act::DragLeave | Act::Drop) {
        event_timing::acts(s.interpreter, s.mem);
        return s.run_last(web(store).drag_over, [s.at(A)]);
    }
    // What the person did before who runs the page heard that something is dragged.
    if s.stage() == 0 && drag::is_on(s.interpreter, s.mem) {
        return Next::Return(Value::UNDEFINED);
    }
    if s.stage() == 0 && (act.act, act.number) == (Act::Over, 0) {
        pointed::is_looked(s.mem, document);
        // What a script has the pointer sent to hears of that with what the person does next.
        if pointed::of(s.mem, document).is_some_and(|of| of.asks != of.holds) {
            return Next::Return(Value::UNDEFINED);
        }
    } else if s.stage() == 0 && act.act != Act::Over {
        event_timing::acts(s.interpreter, s.mem);
        if frames::is_top(s.interpreter, s.mem) {
            let is_first = pointed::of(s.mem, document).is_none();
            pointed::edit(s.mem, document).last = s.at(A);
            // As the person moves it there it is where it is seen, whatever was laid out before.
            if is_first {
                pointed::is_laid(s.mem, document);
                pointed::is_looked(s.mem, document);
            }
        }
    }
    match s.stage() {
        0 if picker::takes(s, &act.act) => picker::points(s, &act),
        0 | LEFT => {
            if !was_held(&act)
                && pointed::of(s.mem, document).is_some_and(|of| of.keeps.some().is_some())
            {
                pointed::edit(s.mem, document).keeps = Ref::NONE;
            }
            let slide = pointed::held(s.mem, document);
            if let (Some(slide), Act::Move) = (slide, act.act) {
                need!(scroll_bar::moves(s, slide, act.at));
                return Next::Return(Value::UNDEFINED);
            }
            let top = match act.act {
                Act::Leave => None,
                _ => need!(view::on_top(s, act.at)),
            };
            pointed::edit(s.mem, document).is_sought = 0;
            let old = pointed::over(s.mem, document);
            let is_lost = pointed::takes_lost(s.mem, document);
            let cursor = top.as_ref().map(|top| top.cursor);
            let part = top.as_ref().map_or(0, |top| top.part);
            let bar = top.as_ref().and_then(|top| top.bar);
            let beneath = top.map(|top| top.element);
            // What is pressed goes on beyond the edge of the window, where the pointer is on the root.
            let is_pressed = match act.act {
                Act::Move | Act::Over => act.buttons != 0,
                Act::Release(..) => true,
                _ => false,
            };
            let root = crate::node::document_element(s.mem, document).some();
            // Beyond the edge of its window it is on the root, until it is told that it left.
            let free = beneath.or(root);
            let found = beneath.or(root.filter(|_| is_pressed));
            // A bar that is held has the release wherever that is, and a container whose document has a press all of the pointer.
            let keeps = pointed::of(s.mem, document).and_then(|of| of.keeps.some());
            let keeps = keeps.filter(|_| matches!(act.act, Act::Move | Act::Release(..)));
            s.set(ON_BAR, Value::boolean(bar.is_some()));
            let passes = match act.act {
                Act::Move | Act::Over | Act::Press(..) => {
                    capture::passes(s.mem, document, act.buttons != 0)
                }
                Act::Release(..) => capture::passes(s.mem, document, true),
                _ => capture::Passes::default(),
            };
            let found = match passes.has {
                Some(has) => Some(has),
                None if slide.is_some() || keeps.is_some() => keeps.or(old),
                None => found,
            };
            let turned = found.filter(|_| matches!(act.act, Act::Wheel(..)));
            s.set(TURNED, turned.map_or(Value::HOLE, Value::object));
            // Nothing hears of the pointer coming or leaving by a wheel, though the page moved below it.
            let old = if turned.is_some() { found } else { old };
            // The document of a frame hears first that the pointer left it.
            let left = inside(s, old).filter(|_| s.stage() == 0 && old != found);
            if let Some(left) = left {
                let at = need!(at_in(s, old.expect("a container"), act.at));
                let leaves = Pointer {
                    act: Act::Leave,
                    at,
                    ..act
                };
                return goes_in(s, left, &leaves, GOT, LEFT);
            }
            let far = elsewhere(s, old).filter(|_| old != found);
            if let Some(window) = far {
                let at = need!(at_in(s, old.expect("a container"), act.at));
                happened(s.interpreter, s.mem, || Happened::Passes {
                    act: act.number,
                    window,
                    at,
                    enters: false,
                    leaves: true,
                });
            }
            if let (Act::Press(0, _), Some(bar)) = (act.act, bar) {
                need!(scroll_bar::presses(s, bar, act.at));
            }
            if matches!(act.act, Act::Release(..)) && act.buttons == 0 {
                need!(scroll_bar::lets_go(s));
                if keeps.is_some() {
                    pointed::edit(s.mem, document).keeps = Ref::NONE;
                }
            }
            s.set(ENTERED, Value::boolean(old != found || is_lost));
            let goes_in =
                found.filter(|_| passes.has.is_none() && !has_drag(s, (document, found), &act));
            let inner = inside(s, goes_in);
            let is_far = elsewhere(s, goes_in).is_some();
            let is_inside = inner.is_some() || is_far;
            // One whose document is in another renderer has the pointer by the word of that: see `Happened::Captures`.
            if let (Act::Press(..), Some(r), true) = (act.act, found, inner.is_some()) {
                pointed::edit(s.mem, document).keeps = r;
            }
            // Chrome's RenderWidgetHostInputEventRouter: the document around one of another renderer hears of the pointer as that comes into it, and
            // no more.
            let comes = is_far && old != found;
            let own = frames::current(s.interpreter, s.mem);
            let is_root = s.mem.get(own).element.is_none();
            if is_root && (act.act == Act::Move && !is_far || comes) {
                let moved = pointed::moved(s.mem, document, act.screen);
                // As it comes over the container of a frame it moved by nothing, whoever hears of that.
                let is_frame = goes_in.is_none()
                    && old != found
                    && (inside(s, found).is_some() || elsewhere(s, found).is_some());
                let moved = if is_frame { [0.0; 2] } else { moved };
                let zoom = window::sizes(s.interpreter, s.mem).zoom;
                let row = held(s.mem, &Pointer { moved, ..act }, zoom);
                s.set(A, row);
            } else if is_root && !is_far && !matches!(act.act, Act::Leave | Act::Wheel(..)) {
                // It was there as well, though it did not move.
                pointed::moved(s.mem, document, act.screen);
            }
            if act.act == Act::Leave {
                pointed::is_left(s.mem, document);
            }
            if let Some(cursor) = cursor.filter(|_| !is_inside) {
                happened(s.interpreter, s.mem, || Happened::Cursor(cursor));
            }
            if old != found || is_lost {
                hover::goes(s, [old, found.filter(|_| !is_inside)], is_lost);
            }
            s.set(BENEATH, Value::UNDEFINED);
            s.set(IS_HELD, Value::boolean(passes.has.is_some()));
            let mut plan = Plan {
                store,
                cells: Vec::new(),
            };
            if !matches!(act.act, Act::Leave | Act::Wheel(..)) {
                // Blink's PointerEventManager, of which each document has one: a button is down for the document that hears of it.
                let own = if is_inside { 0 } else { act.buttons };
                capture::takes(s.mem, document, passes, own);
                match passes {
                    _ if act.buttons == 0 => pointed::edit(s.mem, document).has_all = 0,
                    of if of.gets.is_some() => capture::all(s, document, true),
                    of if of.loses.is_some() => capture::all(s, document, false),
                    _ => {}
                }
            }
            if let Some(r) = passes.loses {
                plan.has("lostpointercapture", r, None);
            }
            // Behind a drag the mouse alone was on what it began at: see `drag`.
            let is_out = pointed::of(s.mem, document).is_some_and(|of| of.is_out != 0);
            if is_out {
                pointed::edit(s.mem, document).is_out = 0;
                plan.goes_of(s.mem, "pointer", [None, found], None, false);
                if old != found {
                    plan.goes_of(s.mem, "mouse", [old, found], None, is_lost);
                }
            } else {
                plan.goes(s.mem, [old, found], passes.gets, is_lost);
            }
            if old != found {
                pointed::set_over(store, s.mem, document, found);
            }
            pointed::set_over_part(s.mem, document, part);
            let is_off = |s: &Step<'_, '_>, r| is_off(States { store, mem: s.mem }, r);
            match (act.act, found) {
                (Act::Leave | Act::Over | Act::Drag | Act::DragLeave | Act::Drop, _)
                | (_, None) => {}
                (_, Some(r)) if comes => {
                    plan.has("pointermove", r, None);
                    plan.has("mousemove", r, None);
                }
                // All else is what the document in there hears.
                _ if is_inside => {
                    if let Act::Release(..) = act.act {
                        pointed::set_active(store, s.mem, document, None);
                        pointed::edit(s.mem, document).pressed = Ref::NONE;
                    }
                }
                (Act::Move, Some(r)) => {
                    plan.has("pointermove", r, None);
                    plan.has("mousemove", r, None);
                }
                (Act::Wheel(..), Some(r)) => plan.has("wheel", r, None),
                (Act::Press(button, _), Some(r)) => {
                    // Nothing is clicked on a scroll bar.
                    let pressed = if button == 0 && is_off(s, r) || bar.is_some() {
                        Ref::NONE
                    } else {
                        r
                    };
                    let of = pointed::edit(s.mem, document);
                    (of.is_quiet, of.pressed) = (0, pressed);
                    if bar.is_none() {
                        pointed::set_active(store, s.mem, document, Some(r));
                        fragment::set_start(s.mem, document, r);
                    }
                    plan.has("pointerdown", r, None);
                    plan.has("mousedown", r, None);
                    // On Linux and macOS, and of Windows with the release.
                    if key_bindings::asks_menu(button, act.keys) {
                        plan.has("contextmenu", r, None);
                    }
                }
                (Act::Release(button, clicks), Some(r)) => {
                    pointed::set_active(store, s.mem, document, None);
                    plan.has("pointerup", r, None);
                    plan.has("mouseup", r, None);
                    let pressed = std::mem::take(&mut pointed::edit(s.mem, document).pressed);
                    let pressed = pressed.some();
                    // The release of a press that closed a picker, which the page did not hear of.
                    if pressed.is_none() && slide.is_none() && !is_off(s, r) {
                        let none = Act::Release(button, 0);
                        let zoom = window::sizes(s.interpreter, s.mem).zoom;
                        let row = held(s.mem, &Pointer { act: none, ..act }, zoom);
                        s.set(A, row);
                    }
                    let ends = passes.has.filter(|_| act.buttons == 0);
                    if let Some(has) = ends {
                        plan.has("lostpointercapture", has, None);
                        s.set(BENEATH, free.map_or(Value::NULL, Value::object));
                    }
                    // It is clicked wherever the button went down and up.
                    let on = pressed.and_then(|pressed| match passes.has {
                        Some(has) => Some(has),
                        None => common(store, s.mem, pressed, r),
                    });
                    let is_click = button != 0 || !key_bindings::asks_menu(button, act.keys);
                    if let Some(on) = on.filter(|_| is_click && (button != 0 || !is_off(s, r))) {
                        plan.has(if button == 0 { "click" } else { "auxclick" }, on, None);
                        if button == 0 && clicks == 2 {
                            plan.has("dblclick", on, None);
                        }
                    }
                    // The pointer is on what is there again once a scroll bar has it no more.
                    if ends.is_some() {
                        plan.goes(s.mem, [Some(r), free], None, false);
                    }
                    if slide.is_some() {
                        plan.goes(s.mem, [Some(r), beneath], None, false);
                        pointed::set_over(store, s.mem, document, beneath);
                    }
                }
            }
            let cells = List::default().extend(s.mem, plan.cells);
            let plan = Row::value(Row::of(s.mem, cells));
            s.set(PLAN, plan);
            s.set_number(DONE, 0.0);
            s.to(TELLS)
        }
        TELLS => {
            let done = s.number(DONE) as u32;
            let cells = *s.mem.get(s.row(PLAN)).cells;
            let get = |s: &Step<'_, '_>, i| cells.get(s.mem, done * 3 + i);
            let Some(kind) = get(s, 0) else {
                if matches!(act.act, Act::Release(..)) {
                    pointed::edit(s.mem, document).is_quiet = 0;
                    // What was selected is let go of behind the click, but by the button of the menu, which is for that.
                    if matches!(act.act, Act::Release(2, _)) {
                        selection_controller::ends(s.interpreter, s.mem);
                    }
                    if act.buttons & 1 == 0
                        && selection_controller::is_pressed(s.interpreter, s.mem)
                    {
                        let at = pointed::over(s.mem, document).unwrap_or(document);
                        return selects(s, &act, (Goes::Release, at), [GOT, TELLS as usize]);
                    }
                }
                let turned = node::of_value(s.at(TURNED)).some();
                let over = turned.or_else(|| pointed::over(s.mem, document));
                let is_own = s.at(IS_HELD) == Value::TRUE || has_drag(s, (document, over), &act);
                let over = over.filter(|_| !is_own);
                let far = elsewhere(s, over).filter(|_| act.act != Act::Leave);
                let far = match far {
                    Some(window) => {
                        let at = need!(at_in(s, over.expect("a container"), act.at));
                        Some((window, at))
                    }
                    None => None,
                };
                if let Act::Wheel(_, delta) = act.act {
                    let is_its = |r: &Ref<Node>| frames::is_free(s.interpreter, s.mem, *r);
                    let is_turn = far.is_some() && !key_bindings::resizes(act.keys);
                    if let Some(r) = over.filter(|_| is_turn).filter(is_its)
                        && !need!(wheels(s, r, delta, Some(act.screen)))
                    {
                        turns_around(s, delta);
                    }
                    let frames = rendering::of(s.interpreter, s.mem);
                    s.mem.edit(frames).wheels += 1;
                }
                if act.act != Act::Leave
                    && let Some(inner) = inside(s, over)
                {
                    let over = over.expect("a container");
                    let at = need!(at_in(s, over, act.at));
                    let shown = s.mem.get(window::of_realm(s.mem, inner)).document;
                    let is_new = pointed::over(s.mem, shown).is_none();
                    let moved = if is_new { [0.0; 2] } else { act.moved };
                    return goes_in(s, inner, &Pointer { at, moved, ..act }, GOT, ENTERS);
                }
                if let Some((window, at)) = far {
                    let enters = s.at(ENTERED) == Value::TRUE;
                    happened(s.interpreter, s.mem, || Happened::Passes {
                        act: act.number,
                        window,
                        at,
                        enters,
                        leaves: false,
                    });
                }
                return Next::Return(Value::UNDEFINED);
            };
            s.set_number(DONE, f64::from(done + 1));
            let (at, related) = (get(s, 1), get(s, 2));
            let (at, related) = (at.expect("a target"), related.expect("a target or null"));
            let kind = renderer_js::store::Name(kind.as_name().expect("a type"));
            let name = store.text(kind).to_string();
            let is_left = !node::is_connected(s.mem, node::of_value(at));
            // Blink's `PointerEventManager::SendMousePointerEvent`: one that an event before it took away has none of a mouse, and what was around it
            // has them.
            let at = match &name[..] {
                "mousemove" | "mousedown" | "mouseup" if is_left => {
                    let Some(over) = pointed::over(s.mem, document) else {
                        return Next::More;
                    };
                    cells.set(s.mem, done * 3 + 1, Value::object(over));
                    Value::object(over)
                }
                _ => at,
            };
            let r = node::of_value(at);
            let is_quiet = pointed::of(s.mem, document).is_some_and(|of| of.is_quiet != 0);
            let is_mute = match &name[..] {
                "mousedown" | "mouseup" => is_quiet || is_off(States { store, mem: s.mem }, r),
                "mousemove" => is_quiet,
                kind_of if is_edge(kind_of) => !hears(s, r, kind),
                _ => false,
            };
            if is_mute {
                // The focus goes where it would all the same.
                if name == "mousedown" && !is_quiet && s.at(ON_BAR) != Value::TRUE {
                    s.set(LOOKS, at);
                    return s.to(TAKES);
                }
                return Next::More;
            }
            if name == "pointerdown" {
                window::touches(s.interpreter, s.mem);
            }
            if name == "lostpointercapture" && s.at(BENEATH) != Value::UNDEFINED {
                capture::ends(s.mem, document);
                let beneath = node::of_value(s.at(BENEATH)).some();
                pointed::set_over(store, s.mem, document, beneath);
            }
            let event = event_of(s, &name, &act, related);
            let given = [event, at, Value::int(OUTSIDE)];
            s.run(web(store).dispatch, given, GOT, TOLD)
        }
        TOLD => {
            let done = s.number(DONE) as u32 - 1;
            let kind = s.mem.get(s.row(PLAN)).cells.get(s.mem, done * 3);
            let kind = kind.and_then(Value::as_name).expect("it was told");
            let name = store.text(renderer_js::store::Name(kind)).to_string();
            let is_canceled = s.at(GOT) == Value::FALSE;
            if name == "pointerdown" && is_canceled {
                pointed::edit(s.mem, document).is_quiet = 1;
            }
            if name == "mousedown" {
                let on = s.mem.get(s.row(PLAN)).cells.get(s.mem, done * 3 + 1);
                match is_canceled {
                    true => drag::ends(s.interpreter, s.mem),
                    false => {
                        capture::presses(s, document);
                        let on = node::of_value(on.expect("a target"));
                        drag::presses(s.interpreter, s.mem, on, &act);
                    }
                }
            }
            if name == "mouseup" {
                drag::ends(s.interpreter, s.mem);
            }
            if name == "mouseup" && is_canceled {
                selection_controller::ends(s.interpreter, s.mem);
            }
            match &name[..] {
                "pointerdown" | "pointerup" if raised::layers(s.mem, document).is_some() => {
                    let at = s.mem.get(s.row(PLAN)).cells.get(s.mem, done * 3 + 1);
                    let given = [
                        at.expect("a target"),
                        Value::boolean(name == "pointerdown"),
                        Value::number(act.at[0]),
                        Value::number(act.at[1]),
                    ];
                    let machine = web(store).raised.light_dismiss;
                    return s.run(machine, given, GOT, TELLS);
                }
                "mousedown" if s.at(ON_BAR) == Value::TRUE => {}
                "mousedown" if !is_canceled => {
                    let at = s.mem.get(s.row(PLAN)).cells.get(s.mem, done * 3 + 1);
                    s.set(LOOKS, at.expect("a target"));
                    return s.to(TAKES);
                }
                "click" if !is_canceled => {
                    let at = s.mem.get(s.row(PLAN)).cells.get(s.mem, done * 3 + 1);
                    let at = at.expect("a target");
                    let part = pointed::parts(s.mem, node::of_value(at))[0].unwrap_or(0);
                    let states = States { store, mem: s.mem };
                    if temporal::opens_by(states, node::of_value(at), part) {
                        return s.run(web(store).picker_opens, [at], GOT, TELLS);
                    }
                    let field = node::of_value(at);
                    if suggestions::has(states, field) && kept::is(s.mem, field) {
                        return s.run(web(store).picker_offers, [at, Value::FALSE], GOT, TELLS);
                    }
                }
                "contextmenu" if !is_canceled => {
                    let at = s.mem.get(s.row(PLAN)).cells.get(s.mem, done * 3 + 1);
                    let [left, top] = act.at.map(Value::number);
                    let given = [at.expect("a target"), left, top, Value::FALSE];
                    return s.run(web(store).menu_opens, given, GOT, TELLS);
                }
                // The browser makes the page larger or smaller by it.
                "wheel" if !is_canceled && key_bindings::resizes(act.keys) => {
                    happened(s.interpreter, s.mem, || Happened::LeavesWheel(act.number));
                }
                "wheel" if !is_canceled => return s.to(SCROLLS),
                "mousemove" if !is_canceled && act.buttons & 1 != 0 => {
                    if let Some([source, of]) = need!(drag::begins(s, &act)) {
                        let given = [s.at(A), source, of];
                        return s.run(web(store).drag_starts, given, GOT, BEGUN);
                    }
                    return s.to(DRAGS);
                }
                "mouseup" if !is_canceled && matches!(act.act, Act::Release(0, _)) => {
                    return s.to(RELEASES);
                }
                _ => {}
            }
            s.to(TELLS)
        }
        ENTERS => Next::Return(Value::UNDEFINED),
        // Of a drag the pages hear by other acts.
        BEGUN if s.at(GOT) == Value::TRUE => Next::Return(Value::UNDEFINED),
        BEGUN => s.to(DRAGS),
        // §6.6.2 "click focusable": the nearest that takes the focus, or nothing has it from now on.
        TAKES => {
            let states = States { store, mem: s.mem };
            let mut at = node::of_value(s.at(LOOKS)).some();
            while let Some(r) = at.filter(|r| states.is_one(*r, &["label"])) {
                at = shadow::flat_parent(store, s.mem, r);
            }
            let is_element = |r: &Ref<Node>| s.mem.get(*r).is_a(Kind::Element);
            match at.filter(is_element) {
                Some(r) => {
                    s.set(LOOKS, Value::object(r));
                    s.run(web(store).area, [Value::object(r)], GOT, TAKEN)
                }
                None => {
                    let own = frames::value(frames::current(s.interpreter, s.mem));
                    s.run(web(store).attends, [own, Value::TRUE], GOT, BARE)
                }
            }
        }
        BARE => s.run(
            web(store).refocus,
            [Value::HOLE, Value::int(0)],
            GOT,
            PRESSES,
        ),
        TAKEN => {
            let found = s.at(GOT);
            if found == Value::NULL {
                let above = shadow::flat_parent(store, s.mem, s.object(LOOKS));
                s.set(LOOKS, above.map_or(Value::HOLE, Value::object));
                return s.to(TAKES);
            }
            let states = States { store, mem: s.mem };
            let is_seen = focus::is_always_seen(states, node::of_value(found));
            let flags = if is_seen { 0 } else { focus::UNSEEN } | focus::PRESSED;
            kept::set_pointed(s.mem, document, true);
            s.run(web(store).refocus, [found, Value::int(flags)], GOT, PRESSES)
        }
        // What the event of the last one of the plan does to a select, and to what is selected.
        stage @ (PRESSES | DRAGS | RELEASES) => {
            let last = s.number(DONE) as u32 - 1;
            let at = s.mem.get(s.row(PLAN)).cells.get(s.mem, last * 3 + 1);
            let at = node::of_value(at.expect("a target"));
            let goes_on = selection_controller::is_pressed(s.interpreter, s.mem);
            if stage == RELEASES {
                return match need!(select_type::releases(s, at)) {
                    None | Some((_, Fires::Nothing)) => s.to(TELLS),
                    Some((select, fires)) => {
                        let given = [Value::object(select), Value::boolean(fires == Fires::Both)];
                        s.run(web(store).choice_tells, given, GOT, TELLS)
                    }
                };
            }
            // Another button does nothing to a control, and what is selected goes by it all the same.
            if matches!(act.act, Act::Press(button, _) if button != 0) {
                return selects(s, &act, (Goes::Press, at), [GOT, TELLS as usize]);
            }
            if stage == PRESSES && at_date(s, at) {
                let part = pointed::parts(s.mem, at)[0].unwrap_or(0);
                let states = States { store, mem: s.mem };
                if temporal::opens_by(states, at, part) && kept::is(s.mem, at) {
                    // As in Chrome 159 it is not to be seen from there on that the control has the focus.
                    kept::set(s.mem, document, at, false);
                }
                return match temporal::presses(store, s.mem, at, part) {
                    Fires::Nothing => s.to(TELLS),
                    _ => {
                        let given = [Value::object(at), Value::TRUE];
                        s.run(web(store).choice_tells, given, GOT, TELLS)
                    }
                };
            }
            let states = States { store, mem: s.mem };
            if stage == PRESSES && select_type::is_select(states, at) && states.is_menu(at) {
                return s.run(web(store).picker_opens, [Value::object(at)], GOT, TELLS);
            }
            match stage {
                PRESSES => {
                    need!(select_type::presses(s, at, act.keys));
                    selects(s, &act, (Goes::Press, at), [GOT, TELLS as usize])
                }
                _ => {
                    need!(select_type::drags(s, at));
                    match goes_on {
                        true => selects(s, &act, (Goes::Drag, at), [GOT, TELLS as usize]),
                        false => s.to(TELLS),
                    }
                }
            }
        }
        _ => {
            let Act::Wheel(_, delta) = act.act else {
                unreachable!("only a wheel scrolls");
            };
            let at = s
                .mem
                .get(s.row(PLAN))
                .cells
                .get(s.mem, s.number(DONE) as u32 * 3 - 2);
            let at = at.expect("a target");
            let is_taken = need!(wheels(s, node::of_value(at), delta, Some(act.screen)));
            if !is_taken {
                turns_around(s, delta);
            }
            s.to(TELLS)
        }
    }
}

fn at_date(s: &Step<'_, '_>, r: Ref<Node>) -> bool {
    let store = s.interpreter.store;
    States { store, mem: s.mem }.temporal(r).is_some()
}

/// Whether the pointer is over the page, or over one of its frames.
pub fn is_there(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let top = mem.get(frames::top(interpreter, mem)).realm.some();
    top.is_some_and(|top| pointed::has_pointer(mem, mem.get(window::of_realm(mem, top)).document))
}

/// What the pointer was on in the document that runs is there no more: it is looked for in a task, as Chrome 159's
/// `Document::HoveredElementDetached` has it.
pub fn seeks(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let document = window::document(interpreter, mem);
    let Some(of) = pointed::of(mem, document) else {
        return;
    };
    if !pointed::is_lost(mem, document) || of.is_sought != 0 || !is_there(interpreter, mem) {
        return;
    }
    pointed::edit(mem, document).is_sought = 1;
    let top = mem.get(frames::top(interpreter, mem)).realm;
    frames::within(interpreter, mem, top, |interpreter, mem| {
        tasks::queue(interpreter, mem, web(interpreter.store).looks, []);
    });
}

/// These are down as a key does something, which the events of a pointer that stands still have from there on: Chrome 159's
/// `KeyboardEventManager::GetCurrentModifierState`.
pub fn hears_keys(s: &mut Step<'_, '_>, keys: Keys) {
    let top = s.mem.get(frames::top(s.interpreter, s.mem)).realm;
    let document = s.mem.get(window::of_realm(s.mem, top)).document;
    if !pointed::has_pointer(s.mem, document) {
        return;
    }
    let cells = *s.mem.get(last_of(s.mem, document)).cells;
    for (at, is) in (10..).zip([keys.alt, keys.control, keys.meta, keys.shift]) {
        cells.set(s.mem, at, Value::boolean(is));
    }
}

/// The last act of the pointer that is over this document.
fn last_of(mem: &Mem, document: Ref<Node>) -> Ref<Row> {
    let of = pointed::of(mem, document).expect("it is there");
    let last = of.last.as_handle::<{ tag::STATE }, Row>();
    last.expect("`points` keeps it")
}

/// Looks what is under a pointer that stands still, for a machine of any document of the page: Chrome 159's
/// `MouseEventManager::RecomputeMouseHoverStateIfNeeded`.
pub fn looks_again(s: &mut Step<'_, '_>, into: usize, then: i32) -> Next {
    let top = s.mem.get(frames::top(s.interpreter, s.mem)).realm;
    let looks = Value::int(web(s.interpreter.store).looks.number());
    s.run(Machine::InRealm, [realm_value(top), looks], into, then)
}

/// The same in the window of the page: the last act once more, as of a pointer that is there and did nothing.
pub fn looks(s: &mut Step<'_, '_>) -> Next {
    let document = window::document(s.interpreter, s.mem);
    if s.stage() != 0 || !pointed::has_pointer(s.mem, document) {
        return Next::Return(Value::UNDEFINED);
    }
    let row = last_of(s.mem, document);
    let cells: Vec<Value> = s.mem.get(row).cells.iter(s.mem).collect();
    let none = Value::number(0.0);
    let cells = cells.into_iter().enumerate().map(|(at, cell)| match at {
        0 => Value::number(5.0),
        // What it did and how far it moved, and its number, by which nobody is to know it again.
        1 | 2 | 7 | 8 | 14 => none,
        _ => cell,
    });
    let cells = List::default().extend(s.mem, cells.collect::<Vec<_>>());
    let given = Row::value(Row::of(s.mem, cells));
    s.run(web(s.interpreter.store).points, [given], OWN, 1)
}

/// The wheel was turned over this element, with the pointer there on the screen where that is known. Whether the document has a use for it.
fn wheels(
    s: &mut Step<'_, '_>,
    over: Ref<Node>,
    by: [f64; 2],
    place: Option<[f64; 2]>,
) -> Early<bool> {
    let document = window::document(s.interpreter, s.mem);
    let turned = Turned {
        at: tasks::now(s.interpreter, s.mem),
        place,
    };
    let latched = pointed::latched(s.mem, document, turned);
    let took = view::turn(s, (over, latched), by)?;
    if let Some(r) = took {
        pointed::latches(s.mem, document, turned, r);
    }
    Ok(took.is_some())
}

/// What a document has no use for of a turn of the wheel is for the one around it, in a task of that.
pub fn turns_around(s: &mut Step<'_, '_>, delta: [f64; 2]) {
    let own = frames::current(s.interpreter, s.mem);
    let Some(container) = s.mem.get(own).element.some() else {
        return happened(s.interpreter, s.mem, || Happened::Turns(delta));
    };
    let zoom = window::sizes(s.interpreter, s.mem).zoom;
    let delta = delta.map(|side| side * zoom);
    turns_over(s.interpreter, s.mem, container, delta);
}

/// The wheel was turned by so many pixels of the screen over a container.
fn turns_over(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    container: Ref<Node>,
    delta: [f64; 2],
) {
    let around = mem.get(container).owner();
    let realm = node::realm_of(mem, around).expect("a frame is in a window");
    let turns = web(interpreter.store).turns;
    let delta = delta.map(Value::number);
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        tasks::queue_of_person(
            interpreter,
            mem,
            turns,
            [Value::object(container), delta[0], delta[1]],
        );
    });
}

/// The same, of a document of another renderer: the container of this window is what the wheel was turned over. One that has no use for
/// any turn says so of each, and what is around it has had them.
pub fn turned(interpreter: &mut Interpreter<'_>, mem: &mut Mem, window: u32, delta: [f64; 2]) {
    let frame = others::find(interpreter, mem, window);
    let container = frame.and_then(|frame| mem.get(frame).element.some());
    if let Some(container) = container.filter(|r| !frames::is_free(interpreter, mem, *r)) {
        turns_over(interpreter, mem, container, delta);
    }
}

/// The task that has the wheel turned over the container in `A`, by the sides in `B` and `C`, by a document that has no use for it.
pub fn turns(s: &mut Step<'_, '_>) -> Next {
    let zoom = window::sizes(s.interpreter, s.mem).zoom;
    let delta = [s.number(B) / zoom, s.number(C) / zoom];
    let at = s.object(A);
    if !need!(wheels(s, at, delta, None)) {
        turns_around(s, delta);
    }
    Next::Return(Value::UNDEFINED)
}

/// Whether the element or something around it listens for the event: Chrome 159 fires one that does not bubble at no other.
pub fn hears(s: &mut Step<'_, '_>, r: Ref<Node>, kind: renderer_js::store::Name) -> bool {
    let store: &Store = s.interpreter.store;
    let document = window::document(s.interpreter, s.mem);
    let mut all = pointed::around(store, s.mem, Some(r));
    all.push(document);
    all.into_iter()
        .any(|r| target::has(s.interpreter, s.mem, r, kind))
}
