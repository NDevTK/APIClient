//! HTML §6.11 Drag and drop, of what the person does with the pointer, as Blink's MouseEventManager and EventHandler have it: a press on something that
//! can be dragged and a way from there begin it, and who runs the page moves it from then on, as acts of their own (`Act::Drag`). The orders are Chrome
//! 159's: another element hears `dragenter` before the one before it hears `dragleave`, and `dragover` with the next act; the source hears `drag` before
//! each but where it had one for that already.
//!
//! Residual. Not covered: the file of an image that is dragged, which has its address and its markup here. The next diff builds: its bytes from the image
//! that is there. Absence shows as: a page that takes files has none of an image that is dragged onto it.
//!
//! Residual. Not covered: `setDragImage()`, and a caret that shows where a text goes. The next diffs build: the picture of that element by the painter,
//! and the caret by `editing`. Absence shows as: a page's own picture under the pointer that is the source as it stands.

use crate::data_transfer::{self, Mode, effect};
use crate::editing::edits;
use crate::editing::frame_selection;
use crate::editing::selection_controller::{self, FRAME};
use crate::editing::steps::Place;
use crate::event;
use crate::inner_text::For;
use crate::member::web;
use crate::pointer::{self, act, at_in, held, inside};
use crate::state::States;
use crate::target::OUTSIDE;
use crate::view::{self, asked};
use crate::visit::{Act, Carried, Happened, Pointer, happened};
use crate::{activation, blob, capture, context_menu, file_chooser, frames, tasks, typing, window};
use renderer_dom::node::{self, Node};
use renderer_dom::pointed;
use renderer_dom::{Kind, Tree, shadow};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Early, Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::realm::{Intrinsic, realm_value};
use renderer_js::store::Store;
use renderer_js::text;
use renderer_layout::style::word;

/// How far the pointer goes along an axis with its button down before that is a drag: Blink's `kDragThresholdX`, in pixels of the document.
const THRESHOLD: f64 = 3.0;

/// What a press may come to: nothing, or a drag once it goes far enough, or one that is under way from here.
const NOTHING: u32 = 0;
const MAY: u32 = 1;
const GOES: u32 = 2;

pub use effect::MOVE as MOVES;

record! {
    /// What the windows of a page have of a drag together.
    pub struct Drag = 185 {
        /// Whether what the last act over the page came to is that the browser opens its link.
        opens: u16,
        press: u32,
        /// What the source allows, of a drag that comes over the page.
        allowed: u32,
        /// What scrolls on as the pointer is near its edge, and where that is there. `turn` counts them, so that the task of one that ended is known.
        turn: u32,
        scrolls: Ref<Node>,
        point: [f64; 2],
        /// Where the press went down, in its document and on the screen, and on what.
        at: [f64; 2],
        screen: [f64; 2],
        on: Ref<Node>,
        /// "Source node", and its DataTransfer.
        source: Ref<Node>,
        transfer: Value,
        /// One of `Of`.
        of: u32,
        /// What the drag did by its last act over the page.
        does: u32,
        /// Of a drag that comes over the page, a `Row` of each type with its text, and of each file as `DataTransfer` has it.
        texts: Value,
        files: Value,
        /// Markup of a link that came without one.
        link: Value,
    }
}

/// What something is dragged as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Of {
    Element,
    Link,
    Image,
    Text,
}

fn of_page(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Drag> {
    let site = window::site(interpreter, mem);
    if let Some(of) = mem.get(site).drag.some() {
        return of;
    }
    let of = mem.make::<Drag>(0).0;
    let own = mem.edit(of);
    (own.transfer, own.texts, own.files) = (Value::NULL, Value::NULL, Value::NULL);
    own.link = Value::NULL;
    mem.edit(site).drag = of;
    of
}

fn found<'m>(interpreter: &Interpreter<'_>, mem: &'m Mem) -> Option<&'m Drag> {
    let of = mem.get(window::site(interpreter, mem)).drag.some()?;
    Some(mem.get(of))
}

/// A press of the first button went down on this, and the page left it to the browser, or did not.
pub fn presses(interpreter: &Interpreter<'_>, mem: &mut Mem, on: Ref<Node>, act: &Pointer) {
    let is_one = matches!(act.act, Act::Press(0, 1)) && !act.keys.shift;
    let of = of_page(interpreter, mem);
    let of = mem.edit(of);
    of.press = if is_one { MAY } else { NOTHING };
    (of.on, of.at, of.screen) = (on, act.at, act.screen);
}

/// Whether something is dragged from the page.
pub fn is_on(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    found(interpreter, mem).is_some_and(|of| of.press == GOES)
}

/// The press comes to nothing, or is over.
pub fn ends(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    if found(interpreter, mem).is_some_and(|of| of.press == MAY) {
        let of = of_page(interpreter, mem);
        mem.edit(of).press = NOTHING;
    }
}

/// DragController::DraggableNode: what the press takes along, of what it went down on.
fn draggable(s: &mut Step<'_, '_>, on: Ref<Node>) -> Early<Option<(Ref<Node>, Of)>> {
    let document = window::document(s.interpreter, s.mem);
    let has_text = selection_controller::may_drag(s.interpreter, s.mem);
    let found = asked(s, document, |view| {
        let (store, mem) = (view.laid().store, view.mem());
        let around = std::iter::successors(Some(on), |r| shadow::flat_parent(store, mem, *r));
        let mut near = None;
        for r in around.filter(|r| mem.get(*r).is_a(Kind::Element)) {
            match word(&view.style(r), "-webkit-user-drag") {
                "element" => return Some((r, Of::Element)),
                "none" => continue,
                _ if near.is_some() => {}
                _ if (States { store, mem }).is_one(r, &["img"]) => near = Some((r, Of::Image)),
                _ if activation::link(store, mem, r).is_some() => near = Some((r, Of::Link)),
                _ => {}
            }
        }
        near
    })?;
    Ok(match found.flatten() {
        Some((r, Of::Element)) => Some((r, Of::Element)),
        _ if has_text => {
            let point = crate::drag::found(s.interpreter, s.mem).map(|of| of.at);
            let point = point.expect("a press is on");
            let on = selection_controller::text_at(s, on, point)?;
            Some((on.unwrap_or(document), Of::Text))
        }
        near => near,
    })
}

/// The pointer goes with the button down. What it takes along by that, once.
pub fn begins(s: &mut Step<'_, '_>, act: &Pointer) -> Early<Option<[Value; 2]>> {
    let Some(of) = found(s.interpreter, s.mem).filter(|of| of.press == MAY) else {
        return Ok(None);
    };
    let is_far = (0..2).any(|axis| (act.at[axis] - of.at[axis]).abs() > THRESHOLD);
    let on = of.on;
    let is_here = node::is_connected(s.mem, on)
        && s.mem.get(on).owner() == window::document(s.interpreter, s.mem);
    if !is_far {
        return Ok(None);
    }
    let found = match is_here {
        true => draggable(s, on)?,
        false => None,
    };
    ends(s.interpreter, s.mem);
    Ok(found.map(|(r, of)| [Value::object(r), Value::int(of as i32)]))
}

/// A DragEvent of the act.
fn event_of(
    s: &mut Step<'_, '_>,
    kind: &str,
    act: &Pointer,
    [transfer, related]: [Value; 2],
) -> Value {
    let number = Value::number;
    let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
    let given = [
        ("view", Value::object(global)),
        ("clientX", number(act.at[0])),
        ("clientY", number(act.at[1])),
        ("screenX", number(act.screen[0])),
        ("screenY", number(act.screen[1])),
        ("buttons", Value::int(act.buttons as i32)),
        ("altKey", Value::boolean(act.keys.alt)),
        ("ctrlKey", Value::boolean(act.keys.control)),
        ("metaKey", Value::boolean(act.keys.meta)),
        ("shiftKey", Value::boolean(act.keys.shift)),
        ("relatedTarget", related),
        ("dataTransfer", transfer),
    ];
    let mut flags = event::flag::BUBBLES | event::flag::COMPOSED;
    if !matches!(kind, "dragleave" | "dragend") {
        flags |= event::flag::CANCELABLE;
    }
    let home = Home::DragEvent;
    Value::object(event::create(
        s.interpreter,
        s.mem,
        home,
        kind,
        flags,
        &given,
    ))
}

fn tells(
    s: &mut Step<'_, '_>,
    (kind, at): (&str, Ref<Node>),
    act: &Pointer,
    given: [Value; 2],
    [into, then]: [usize; 2],
) -> Next {
    let event = event_of(s, kind, act, given);
    let given = [event, Value::object(at), Value::int(OUTSIDE)];
    let dispatch = web(s.interpreter.store).dispatch;
    // The source may be in another document than the one that the pointer is over.
    let own = node::realm_of(s.mem, s.mem.get(at).owner());
    match own.filter(|own| *own != s.interpreter.realm) {
        Some(realm) => {
            let machine = Value::int(web(s.interpreter.store).drag_tells.number());
            let given = [realm_value(realm), machine, event, Value::object(at)];
            s.run(Machine::InRealm, given, into, then as i32)
        }
        None => s.run(dispatch, given, into, then as i32),
    }
}

/// Dispatches the event in `A` at what is in `B`, whose realm runs.
pub fn tells_in(s: &mut Step<'_, '_>) -> Next {
    let given = [s.at(A), s.at(B), Value::int(OUTSIDE)];
    s.run_last(web(s.interpreter.store).dispatch, given)
}

/// What a link or an image is dragged with: Blink's DataTransfer::WriteURL and DeclareAndWriteDragImage.
fn of_element(s: &mut Step<'_, '_>, r: Ref<Node>, of: Of) -> Vec<(&'static str, String)> {
    let store: &Store = s.interpreter.store;
    let whole = |mem: &Mem, of: Value| text::whole(store, mem, of).to_string();
    match of {
        Of::Link => {
            let href = activation::link(store, s.mem, r).expect("it is a link");
            let href = context_menu::resolved(s, href).unwrap_or(href);
            let href = whole(s.mem, href);
            let title = text_of(store, s.mem, r);
            let title = if title.is_empty() { &href } else { &title };
            let [to, said] = [&href, title].map(|of| context_menu::quoted(of));
            let markup = format!("<a href=\"{to}\">{said}</a>");
            vec![
                ("text/uri-list", href.clone()),
                ("text/plain", href),
                ("text/html", markup),
            ]
        }
        Of::Image => match context_menu::image_of(s, r) {
            Some(address) => {
                let markup = context_menu::markup_of(s, r, address);
                vec![
                    ("text/uri-list", whole(s.mem, address)),
                    ("text/html", markup),
                ]
            }
            None => Vec::new(),
        },
        Of::Element | Of::Text => Vec::new(),
    }
}

/// The most letters of a link's text that go with it: no program shows more of one.
const TITLE: usize = 4096;

/// The text of a link, with each run of white space as one space.
fn text_of(store: &Store, mem: &Mem, r: Ref<Node>) -> String {
    let mut all = String::new();
    let mut at = r;
    while let Some((next, _)) = node::after(mem, r, at).filter(|_| all.len() < TITLE) {
        at = next;
        if mem.get(at).is_a(Kind::Text) {
            all += &text::whole(store, mem, mem.get(at).data()).to_string();
        }
    }
    all.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Begins a drag of what is in `B`, as the number in `C` says, by the act in `A`. Whether it goes on: the page may hold it back.
pub fn starts(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const DATA: usize = OWN + 1;
    const DONE: usize = OWN + 2;
    const MARKED: i32 = 1;
    const TELLS: i32 = 2;
    const TOLD: i32 = 3;
    const OUT: i32 = 4;
    let store: &Store = s.interpreter.store;
    let source = s.object(B);
    let of = match s.number(C) as i32 {
        0 => Of::Element,
        1 => Of::Link,
        2 => Of::Image,
        _ => Of::Text,
    };
    let document = window::document(s.interpreter, s.mem);
    let pressed = |s: &Step<'_, '_>| {
        let own = found(s.interpreter, s.mem).expect("a press led here");
        let act = act(s);
        Pointer {
            at: own.at,
            screen: own.screen,
            ..act
        }
    };
    match s.stage() {
        0 if of == Of::Text => {
            let state = frame_selection::of_page(s.interpreter, s.mem);
            let ends = frame_selection::in_order(s.interpreter, s.mem, state);
            match ends {
                Some([Place::Tree((start, from)), Place::Tree((end, to))]) => {
                    let given = [
                        Value::object(start),
                        Value::int(from as i32),
                        Value::object(end),
                        Value::int(to as i32),
                    ];
                    s.run(web(store).styled_markup, given, GOT, MARKED)
                }
                _ => {
                    s.set(GOT, Value::NULL);
                    s.to(MARKED)
                }
            }
        }
        0 => {
            s.set(GOT, Value::NULL);
            s.to(MARKED)
        }
        MARKED => {
            let name = |of: &str| Value::name(store.name(of).0);
            let mut texts = Vec::new();
            if s.at(GOT) != Value::NULL {
                texts.push([name("text/html"), s.at(GOT)]);
            }
            if of == Of::Text {
                let state = frame_selection::of_page(s.interpreter, s.mem);
                let units = need!(frame_selection::text(s, state, For::Copy));
                let text = String::from_utf16_lossy(&units).replace('\u{A0}', " ");
                texts.push([name("text/plain"), text::of_str(s.mem, &text)]);
            }
            for (kind, own) in of_element(s, source, of) {
                texts.push([name(kind), text::of_str(s.mem, &own)]);
            }
            let mode = Mode::Writes;
            let made = data_transfer::of_drag(s.interpreter, s.mem, mode, &texts, None);
            s.set(DATA, Value::object(made));
            s.to(TELLS)
        }
        TELLS => {
            let act = pressed(s);
            let given = [s.at(DATA), Value::NULL];
            tells(s, ("dragstart", source), &act, given, [GOT, TOLD as usize])
        }
        TOLD => {
            let transfer = s.object(DATA);
            let is_gone = !node::is_connected(s.mem, source);
            if s.at(GOT) == Value::FALSE || is_gone {
                data_transfer::closes(s.mem, transfer);
                return Next::Return(Value::FALSE);
            }
            data_transfer::turns(s.mem, transfer, Mode::Types, effect::NONE);
            selection_controller::ends(s.interpreter, s.mem);
            let own = of_page(s.interpreter, s.mem);
            let own = s.mem.edit(own);
            (own.press, own.source, own.transfer) = (GOES, source, Value::object(transfer));
            own.of = of as u32;
            // "Fire a pointer event named pointercancel", and the pointer is on nothing until the drag is over.
            pointed::set_active(store, s.mem, document, None);
            let of = pointed::edit(s.mem, document);
            (of.pressed, of.has_all, of.keeps) = (Ref::NONE, 0, Ref::NONE);
            capture::ends(s.mem, document);
            s.set_number(DONE, 0.0);
            s.to(OUT)
        }
        // OUT: what the pointer was on hears of it.
        _ => {
            let done = s.number(DONE) as usize;
            let on = pointed::over(s.mem, document);
            let around = pointed::around(store, s.mem, on);
            let at = match done {
                0 | 1 => on,
                done => around.get(done - 2).copied(),
            };
            let Some(at) = at else {
                return goes(s, source, of);
            };
            s.set_number(DONE, done as f64 + 1.0);
            let kind = ["pointercancel", "pointerout"];
            let kind = kind.get(done).copied().unwrap_or("pointerleave");
            if kind == "pointerleave" && !pointer::hears(s, at, store.name(kind)) {
                return Next::More;
            }
            let none = Pointer {
                act: Act::Move,
                at: [0.0; 2],
                screen: [0.0; 2],
                buttons: 0,
                ..act(s)
            };
            let event = pointer::event_of(s, kind, &none, Value::NULL);
            let given = [event, Value::object(at), Value::int(OUTSIDE)];
            s.run(web(store).dispatch, given, GOT, OUT)
        }
    }
}

/// The drag is that of who runs the page from here on.
fn goes(s: &mut Step<'_, '_>, source: Ref<Node>, of: Of) -> Next {
    let document = window::document(s.interpreter, s.mem);
    if pointed::of(s.mem, document).is_some() {
        pointed::edit(s.mem, document).is_out = 1;
    }
    let store: &Store = s.interpreter.store;
    let own = found(s.interpreter, s.mem).expect("it began");
    let transfer = own.transfer.as_object().expect("it has one");
    let allowed = data_transfer::allowed_of(s.mem, transfer);
    let (texts, files) = data_transfer::texts(s.mem, transfer);
    let files = files
        .iter()
        .map(|kind| text::whole(store, s.mem, *kind).to_string());
    let files = files.collect();
    let texts = texts
        .iter()
        .map(|pair| pair.map(|of| text::whole(store, s.mem, of).to_string()));
    let texts = texts.collect();
    // What is dragged is seen under the pointer. Who runs the page knows nothing of where a frame within this renderer is.
    let is_root = s
        .mem
        .get(frames::current(s.interpreter, s.mem))
        .element
        .is_none();
    let area = match of {
        _ if !is_root => None,
        Of::Text => None,
        _ => need!(view::rect_of(s, source)),
    };
    let at = act(s).at;
    happened(s.interpreter, s.mem, || Happened::Drags {
        texts,
        files,
        allowed,
        area,
        at,
    });
    Next::Return(Value::TRUE)
}

/// Before its first act over the page, the types alone, and before the drop all.
pub fn comes(interpreter: &mut Interpreter<'_>, mem: &mut Mem, own: &Carried<'_>) {
    // The order of Blink's DataObject::Create, whatever the source wrote first.
    let first = ["text/plain", "text/uri-list", "text/html"];
    let place = |of: &&[String; 2]| {
        let place = first.iter().position(|kind| *kind == of[0]);
        place.unwrap_or(first.len())
    };
    let mut texts: Vec<_> = own.texts.iter().collect();
    texts.sort_by_key(place);
    let mut cells = Vec::new();
    for [kind, own] in texts {
        cells.push(Value::name(interpreter.store.name(kind).0));
        cells.push(text::of_str(mem, own));
    }
    let cells = List::default().extend(mem, cells);
    let texts = Row::value(Row::of(mem, cells));
    let mut cells = Vec::new();
    match own.given {
        Some(given) => {
            for of in given {
                cells.push(Value::name(interpreter.store.name(&of.kind).0));
                cells.push(file_chooser::file(interpreter, mem, of));
            }
        }
        None => {
            for kind in own.files {
                cells.push(Value::name(interpreter.store.name(kind).0));
                cells.push(data_transfer::UNREAD);
            }
        }
    }
    let cells = List::default().extend(mem, cells);
    let files = Row::value(Row::of(mem, cells));
    let link = of_link(own.texts).map_or(Value::NULL, |link| text::of_str(mem, &link));
    let of = of_page(interpreter, mem);
    let of = mem.edit(of);
    of.link = link;
    (of.texts, of.files, of.allowed) = (texts, files, own.allowed);
}

/// Blink's CreateFragmentFromDragData: a link without markup is written by its address, and says the text that came with it.
fn of_link(texts: &[[String; 2]]) -> Option<String> {
    let of = |kind: &str| texts.iter().find(|of| of[0] == kind && !of[1].is_empty());
    let address = of("text/uri-list").filter(|_| of("text/html").is_none())?;
    let address = data_transfer::address(&address[1]);
    let said = of("text/plain").map_or(address, |of| &of[1][..]);
    let [to, said] = [address, said].map(context_menu::quoted);
    (!address.is_empty()).then(|| format!("<a href=\"{to}\">{said}</a>"))
}

/// The pairs that a `Row` of the drag has.
fn pairs(mem: &Mem, row: Value) -> Vec<[Value; 2]> {
    let cells: Vec<Value> = match row {
        Value::NULL => Vec::new(),
        row => mem.get(Row::at(row)).cells.iter(mem).collect(),
    };
    cells.as_chunks().0.to_vec()
}

/// The text and the markup of what is dropped, each null where there is none.
pub fn forms(interpreter: &Interpreter<'_>, mem: &Mem) -> [Value; 2] {
    let (texts, link) =
        found(interpreter, mem).map_or((Value::NULL, Value::NULL), |of| (of.texts, of.link));
    let texts = pairs(mem, texts);
    let of = |kind: &str| {
        let kind = Value::name(interpreter.store.name(kind).0);
        let found = texts.iter().find(|[own, _]| *own == kind);
        found.map_or(Value::NULL, |[_, own]| *own)
    };
    let [text, html] = ["text/plain", "text/html"].map(of);
    [text, if html == Value::NULL { link } else { html }]
}

/// The DataTransfer of an event at what the drag is over.
fn transfer(s: &mut Step<'_, '_>, mode: Mode) -> Value {
    let own = found(s.interpreter, s.mem);
    let (texts, files, allowed) = own.map_or((Value::NULL, Value::NULL, 0), |of| {
        (of.texts, of.files, of.allowed)
    });
    let mut given = pairs(s.mem, texts);
    given.extend(pairs(s.mem, files));
    let made = data_transfer::of_drag(s.interpreter, s.mem, mode, &given, Some(allowed));
    Value::object(made)
}

/// An act of a drag that is over the page, which `A` has: who hears of it, in this document and in the frames of it. The effect that it has there, as
/// one of `effect`, and what the browser does by itself with what is dropped.
pub fn over(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const DATA: usize = OWN + 1;
    /// What it is over now, and what it was over, or null.
    const NEW: usize = OWN + 2;
    const OLD: usize = OWN + 3;
    /// The effect.
    const EFFECT: usize = OWN + 4;
    const ENTERS: i32 = 1;
    const ENTERED: i32 = 2;
    const LEAVES: i32 = 3;
    const LEFT: i32 = 4;
    const SOURCE_TOLD: i32 = 5;
    const OVER: i32 = 6;
    const DROPPED: i32 = 7;
    const DONE: i32 = 8;
    const ENDS: i32 = 9;
    const INNER: i32 = 10;
    const INNER_LEFT: i32 = 11;
    let act = act(s);
    let document = window::document(s.interpreter, s.mem);
    let source = found(s.interpreter, s.mem)
        .filter(|of| of.press == GOES)
        .and_then(|of| Some((of.source.some()?, of.transfer)));
    let own = |s: &Step<'_, '_>, cell| node::of_value(s.at(cell)).some();
    let value = |of: Option<Ref<Node>>| of.map_or(Value::NULL, Value::object);
    let done = |s: &mut Step<'_, '_>| {
        let effect = s.at(EFFECT);
        let frame = frames::current(s.interpreter, s.mem);
        if s.mem.get(frame).element.is_none() && act.act != Act::DragLeave {
            let effect = effect.as_number().unwrap_or(0.0) as u32;
            let act = act.number;
            let of = of_page(s.interpreter, s.mem);
            s.mem.edit(of).does = effect;
            happened(s.interpreter, s.mem, || Happened::DragIs { act, effect });
        }
        Next::Return(effect)
    };
    match s.stage() {
        0 => {
            s.set(EFFECT, Value::int(effect::NONE as i32));
            let old = pointed::of(s.mem, document).and_then(|of| of.dragged_over.some());
            let old = old.filter(|old| node::is_connected(s.mem, *old));
            let new = match act.act {
                Act::DragLeave => None,
                Act::Drop => old,
                _ => need!(view::on_top(s, act.at)).map(|top| top.element),
            };
            need!(scrolls(s, new.filter(|_| act.act == Act::Drag), act.at));
            // Another renderer has what is there.
            if let Some(window) = new.and_then(|new| pointer::elsewhere(s, Some(new))) {
                let at = need!(at_in(s, new.expect("a container"), act.at));
                happened(s.interpreter, s.mem, || Happened::Passes {
                    act: act.number,
                    window,
                    at,
                    enters: false,
                    leaves: false,
                });
                return Next::Return(Value::NULL);
            }
            s.set(NEW, value(new));
            s.set(OLD, value(old));
            if act.act == Act::Drop {
                pointed::edit(s.mem, document).dragged_over = Ref::NONE;
            } else {
                pointed::edit(s.mem, document).dragged_over = new.unwrap_or(Ref::NONE);
            }
            match (old, new) {
                (None, None) => done(s),
                (_, Some(_)) if act.act == Act::Drop && opens(s) => {
                    // No document hears of the drop, as in Chrome 159.
                    happened(s.interpreter, s.mem, || Happened::DropOpens(act.number));
                    done(s)
                }
                (_, Some(new)) if act.act == Act::Drop => match inside(s, Some(new)) {
                    Some(realm) => {
                        let at = need!(at_in(s, new, act.at));
                        goes_in(s, realm, &Pointer { at, ..act }, [GOT, INNER as usize])
                    }
                    None => {
                        let data = transfer(s, Mode::Reads);
                        s.set(DATA, data);
                        let does = found(s.interpreter, s.mem).map_or(0, |of| of.does);
                        let own = data.as_object().expect("made");
                        data_transfer::turns(s.mem, own, Mode::Reads, does);
                        let given = [data, Value::NULL];
                        tells(s, ("drop", new), &act, given, [GOT, DROPPED as usize])
                    }
                },
                _ if old == new => {
                    let new = new.expect("just seen");
                    if let Some(realm) = inside(s, Some(new)) {
                        let at = need!(at_in(s, new, act.at));
                        let act = Pointer { at, ..act };
                        return goes_in(s, realm, &act, [GOT, INNER as usize]);
                    }
                    let is_only =
                        pointed::of(s.mem, document).is_some_and(|of| of.is_only_over != 0);
                    match source.filter(|_| !is_only) {
                        Some((source, data)) => {
                            let given = [data, Value::NULL];
                            tells(s, ("drag", source), &act, given, [GOT, OVER as usize])
                        }
                        None => s.to(OVER),
                    }
                }
                (_, Some(new)) => {
                    if let Some(realm) = inside(s, Some(new)) {
                        let at = need!(at_in(s, new, act.at));
                        let act = Pointer { at, ..act };
                        return goes_in(s, realm, &act, [EFFECT, LEAVES as usize]);
                    }
                    match source {
                        Some((source, data)) => {
                            let given = [data, Value::NULL];
                            tells(s, ("drag", source), &act, given, [GOT, ENTERS as usize])
                        }
                        None => s.to(ENTERS),
                    }
                }
                // It goes out of the document, of which the source hears where that is what happened to all of the page.
                (Some(old), None) => {
                    if inside(s, Some(old)).is_some() {
                        return s.to(LEAVES);
                    }
                    let is_all = act.act == Act::DragLeave;
                    match source.filter(|_| is_all && act.number != 0) {
                        Some((source, data)) => {
                            let given = [data, Value::NULL];
                            tells(s, ("drag", source), &act, given, [GOT, LEAVES as usize])
                        }
                        None => s.to(LEAVES),
                    }
                }
            }
        }
        ENTERS => {
            let new = own(s, NEW).expect("it comes to something");
            let data = transfer(s, Mode::Types);
            s.set(DATA, data);
            let given = [data, s.at(OLD)];
            tells(s, ("dragenter", new), &act, given, [GOT, ENTERED as usize])
        }
        ENTERED => {
            takes(s, [GOT, DATA, EFFECT]);
            pointed::edit(s.mem, document).is_only_over = 1;
            s.to(LEAVES)
        }
        LEAVES => {
            let Some(old) = own(s, OLD) else {
                return done(s);
            };
            if let Some(realm) = inside(s, Some(old)) {
                let at = need!(at_in(s, old, act.at));
                // What is in there says nothing of the source, which heard of this.
                let leaves = Pointer {
                    act: Act::DragLeave,
                    number: 0,
                    at,
                    ..act
                };
                return goes_in(s, realm, &leaves, [GOT, INNER_LEFT as usize]);
            }
            let data = transfer(s, Mode::Types);
            data_transfer::turns(s.mem, data.as_object().expect("made"), Mode::Types, 0);
            s.set(DATA, data);
            let given = [data, s.at(NEW)];
            tells(s, ("dragleave", old), &act, given, [GOT, LEFT as usize])
        }
        LEFT => {
            data_transfer::closes(s.mem, s.object(DATA));
            done(s)
        }
        SOURCE_TOLD | OVER => {
            let new = own(s, NEW).expect("it is over something");
            pointed::edit(s.mem, document).is_only_over = 0;
            let data = transfer(s, Mode::Types);
            s.set(DATA, data);
            let given = [data, Value::NULL];
            tells(s, ("dragover", new), &act, given, [GOT, DONE as usize])
        }
        DONE => {
            let page = of_page(s.interpreter, s.mem);
            s.mem.edit(page).opens = 0;
            if !takes(s, [GOT, DATA, EFFECT]) {
                let new = own(s, NEW).expect("it is over something");
                let by_itself = need!(by_itself(s, new, &act));
                s.set(EFFECT, Value::int(by_itself as i32));
            }
            done(s)
        }
        DROPPED => {
            let new = own(s, NEW).expect("it was dropped on something");
            let is_taken = s.at(GOT) == Value::FALSE;
            data_transfer::closes(s.mem, s.object(DATA));
            let effect = match is_taken {
                true => effect::NONE,
                false => need!(by_itself(s, new, &act)),
            };
            if effect == effect::NONE {
                return done(s);
            }
            let states = States {
                store: s.interpreter.store,
                mem: s.mem,
            };
            let files = found(s.interpreter, s.mem).map_or(Value::NULL, |of| of.files);
            let files: Vec<Value> = pairs(s.mem, files).iter().map(|of| of[1]).collect();
            if !files.is_empty() && file_chooser::has(states, new) {
                let files = blob::list(s.interpreter, s.mem, &files);
                let given = [Value::object(new), files];
                return s.run(web(s.interpreter.store).files_chosen, given, GOT, ENDS);
            }
            let [text, html] = forms(s.interpreter, s.mem);
            let is_field = typing::is_open(states, new);
            let is_none = text == Value::NULL && (is_field || html == Value::NULL);
            // A page that took the drag and leaves what falls to the browser, or a field that has no use for a link.
            if written(s, new).is_none() || is_none && has_link(s.interpreter, s.mem) {
                happened(s.interpreter, s.mem, || Happened::DropOpens(act.number));
                return done(s);
            }
            if forms(s.interpreter, s.mem) == [Value::NULL; 2] {
                return done(s);
            }
            let given = [s.at(A), Value::object(new), Value::int(effect as i32)];
            s.run(web(s.interpreter.store).drop_writes, given, GOT, ENDS)
        }
        ENDS => done(s),
        INNER => {
            let effect = s.at(GOT);
            s.set(EFFECT, effect);
            done(s)
        }
        _ => done(s),
    }
}

/// The page took what is over it, by canceling the event: the effect is what that says.
fn takes(s: &mut Step<'_, '_>, [got, data, effect]: [usize; 3]) -> bool {
    let transfer = s.object(data);
    let is_taken = s.at(got) == Value::FALSE;
    if is_taken {
        let is = data_transfer::effect_of(s.mem, transfer);
        s.set(effect, Value::int(is as i32));
    }
    data_transfer::closes(s.mem, transfer);
    is_taken
}

fn goes_in(
    s: &mut Step<'_, '_>,
    realm: Ref<renderer_js::realm::Realm>,
    act: &Pointer,
    [into, then]: [usize; 2],
) -> Next {
    let over = Value::int(web(s.interpreter.store).drag_over.number());
    let zoom = window::sizes(s.interpreter, s.mem).zoom;
    let given = [realm_value(realm), over, held(s.mem, act, zoom)];
    s.run(Machine::InRealm, given, into, then as i32)
}

/// What is written in that a text can be dropped into at this element: the field, or the host.
fn written(s: &Step<'_, '_>, at: Ref<Node>) -> Option<Ref<Node>> {
    let states = States {
        store: s.interpreter.store,
        mem: s.mem,
    };
    match typing::is_open(states, at) {
        true => Some(at),
        false => edits::host_of(states, Place::Tree((at, 0))),
    }
}

/// Whether the browser opens it where it falls now, which the last act over the page came to.
fn opens(s: &Step<'_, '_>) -> bool {
    found(s.interpreter, s.mem).is_some_and(|of| of.opens != 0)
}

/// Whether what is dragged has an address.
fn has_link(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let kind = Value::name(interpreter.store.name("text/uri-list").0);
    let texts = found(interpreter, mem).map_or(Value::NULL, |of| of.texts);
    pairs(mem, texts).iter().any(|[own, _]| *own == kind)
}

/// DragController::TryDocumentDrag and `OperationForLoad`: what the browser does with a drag that no listener took. A link that another page or program
/// had opens in a tab of its own, wherever nothing is written in. Files go to a field for them, where it takes so many. A
/// text goes into what is written in, and one that is dragged from what is written in the same document goes from there, but where Control is down; on
/// the text itself it does nothing. Files are taken there too, and nothing comes of them.
///
/// Residual. Not covered: files that are dropped on anything else, which Chrome opens in a tab. The next diff builds: the zone's answer to a `file:`
/// address of the person's own. Absence shows as: nothing happens as an image is dropped on a page that does not take it.
fn by_itself(s: &mut Step<'_, '_>, at: Ref<Node>, act: &Pointer) -> Early<u32> {
    let Some(own) = found(s.interpreter, s.mem) else {
        return Ok(effect::NONE);
    };
    let (is_own, allowed) = (own.press == GOES, own.allowed);
    let count = |of| pairs(s.mem, of).len();
    let (texts, files) = (count(own.texts), count(own.files));
    let states = States {
        store: s.interpreter.store,
        mem: s.mem,
    };
    if files > 0 && states.is_input(at, &["file"]) {
        let is_taken = file_chooser::has(states, at) && (files == 1 || states.has(at, "multiple"));
        return Ok(if is_taken {
            effect::COPY & allowed
        } else {
            effect::NONE
        });
    }
    if texts + files == 0 {
        return Ok(effect::NONE);
    }
    if written(s, at).is_none() {
        let is_link = !is_own && has_link(s.interpreter, s.mem);
        let own = of_page(s.interpreter, s.mem);
        s.mem.edit(own).opens = is_link.into();
        return Ok(if is_link {
            effect::COPY & allowed
        } else {
            effect::NONE
        });
    }
    let source = own.source.some().filter(|_| is_own);
    let is_text = source.is_some() && own.of == Of::Text as u32;
    if is_text && selection_controller::is_on_selected(s, at, act.at)? {
        return Ok(effect::NONE);
    }
    let from =
        source
            .filter(|_| is_text)
            .and_then(|source| match s.mem.get(source).is_a(Kind::Element) {
                true => written(s, source),
                false => written(s, s.mem.get(source).parent().some()?),
            });
    let is_move = from.is_some() && !act.keys.control;
    let one = if is_move { effect::MOVE } else { effect::COPY };
    Ok(one & allowed)
}

/// How long the pointer is near an edge until that scrolls, in milliseconds: Blink's kAutoscrollDelay.
const DELAY: f64 = 200.0;

/// AutoscrollController::UpdateDragAndDrop: what is over `on` has the box around that scroll on where it is near to an edge of it, and anything else
/// ends that. What a document around this one scrolls goes before what is in it.
fn scrolls(s: &mut Step<'_, '_>, on: Option<Ref<Node>>, point: [f64; 2]) -> Early<()> {
    let document = window::document(s.interpreter, s.mem);
    let before = found(s.interpreter, s.mem).and_then(|of| of.scrolls.some());
    if before.is_some_and(|of| of != document && s.mem.get(of).owner() != document) {
        return Ok(());
    }
    let near = match on {
        Some(on) => {
            let of = selection_controller::scrolls(s, on)?;
            let is_near = selection_controller::beyond(s, of, point)? != [0.0; 2];
            is_near.then_some(of)
        }
        None => None,
    };
    if near.is_none() && before.is_none() {
        return Ok(());
    }
    let own = of_page(s.interpreter, s.mem);
    let own = s.mem.edit(own);
    (own.scrolls, own.point) = (near.unwrap_or(Ref::NONE), point);
    if near.is_some() && near != before {
        own.turn = own.turn.wrapping_add(1);
        let turn = Value::number(own.turn.into());
        let machine = web(s.interpreter.store).drag_scrolls;
        tasks::queue_later(s.interpreter, s.mem, machine, [turn], DELAY);
    }
    Ok(())
}

/// The task of each frame while the pointer stays near an edge, for the turn in `A`.
pub fn scrolls_on(s: &mut Step<'_, '_>) -> Next {
    let turn = s.number(A);
    let own = found(s.interpreter, s.mem).filter(|of| f64::from(of.turn) == turn);
    let at = own.and_then(|of| Some((of.scrolls.some()?, of.point)));
    if let Some((of, point)) = at {
        if need!(selection_controller::scrolls_beyond(s, of, point)) {
            let (machine, turn) = (web(s.interpreter.store).drag_scrolls, s.at(A));
            tasks::queue_later(s.interpreter, s.mem, machine, [turn], FRAME);
        } else {
            let own = of_page(s.interpreter, s.mem);
            s.mem.edit(own).scrolls = Ref::NONE;
        }
    }
    Next::Return(Value::UNDEFINED)
}

/// The drag that began in this page is over, with this effect. `A` has the act.
pub fn ended(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    let Some(own) = s.mem.get(window::site(s.interpreter, s.mem)).drag.some() else {
        return Next::Return(Value::UNDEFINED);
    };
    let Drag {
        press,
        source,
        transfer,
        ..
    } = *s.mem.get(own);
    if s.stage() == 0 && press == GOES {
        let effect = s.number(B) as u32;
        let transfer = transfer.as_object().expect("it has one");
        data_transfer::turns(s.mem, transfer, Mode::Types, effect);
        if node::is_connected(s.mem, source) {
            let mut act = act(s);
            // It is told where the pointer is in the window of the source.
            // Of one in a frame Chrome 159 says where it is in the window of the page too.
            act.buttons = 0;
            let given = [Value::object(transfer), Value::NULL];
            return tells(s, ("dragend", source), &act, given, [GOT, 1]);
        }
    }
    if let Some(transfer) = transfer.as_object() {
        data_transfer::closes(s.mem, transfer);
    }
    let own = s.mem.edit(own);
    own.press = NOTHING;
    (own.source, own.scrolls) = (Ref::NONE, Ref::NONE);
    (own.transfer, own.texts, own.files) = (Value::NULL, Value::NULL, Value::NULL);
    own.link = Value::NULL;
    Next::Return(Value::UNDEFINED)
}

/// Has the page hear that it is over, in a task of its own.
pub fn queue_end(interpreter: &Interpreter<'_>, mem: &mut Mem, act: &Pointer, effect: u32) {
    let given = [held(mem, act, 1.0), Value::int(effect as i32)];
    tasks::queue_of_person(interpreter, mem, web(interpreter.store).drag_ended, given);
}
