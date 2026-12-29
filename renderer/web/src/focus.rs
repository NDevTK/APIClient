//! HTML §6.6 Focus: what can have the focus, what a script moves it with, and the events of that. `renderer_dom::focus` keeps who has it.
//!
//! The order of the events, and what one of their listeners may do to the rest of them, are Chrome 159's: `focusout` comes right behind
//! `blur` and `focusin` behind `focus`, each with the older name behind it, and an element that is about to leave the document loses the
//! focus while it is still there.
//!
//! Residual. Not covered: a radio button of a group that Tab goes past; and a tabindex that is taken away, which Chrome looks at at once
//! and this with the next frame. The next diff builds the first with the arrows of a group. Absence shows as: Tab that stops at each
//! button of a group.

use crate::computed;
use crate::editing::{composition, edits, frame_selection, steps};
use crate::event;
use crate::frames;
use crate::given::Given;
use crate::member::{Built, does, steps, web};
use crate::navigation;
use crate::page_focus;
use crate::reflect::parse_integer;
use crate::select::Answers;
use crate::sheets;
use crate::state::States;
use crate::tasks;
use crate::temporal;
use crate::tree::is_connected;
use crate::typing;
use crate::{boxes, document, window};
use renderer_content::store::Name;
use renderer_css::style::Style;
use renderer_dom::focus as kept;
use renderer_dom::fragment;
use renderer_dom::node::{self, Node};
use renderer_dom::raised;
use renderer_dom::shadow::{self, Fold};
use renderer_dom::{Kind, QName, Space, Tree, attributes};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Early, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::realm::Intrinsic;
use renderer_js::store::Store;
use renderer_js::text;
use renderer_layout::style::word;
use std::sync::Arc;

/// §6.6.6 The mixin HTMLOrSVGOrMathMLElement.
pub const ELEMENT: &[Built] = &[
    steps("focus", 1, focus),
    steps("blur", 1, |s| {
        let this = s.this_node();
        let scope = shadow::root_of(s.mem, this);
        if kept::active(s.mem, scope) != Some(this) {
            return Next::Return(Value::UNDEFINED);
        }
        let web = web(s.interpreter.store);
        if s.stage() == 0 {
            // One that a frame shows may have it for the page.
            let own = frames::value(frames::current(s.interpreter, s.mem));
            return s.run(web.attends, [own, Value::FALSE], OWN, 1);
        }
        s.run_last(web.refocus, [Value::HOLE, Value::int(0)])
    }),
    does("tabIndex", |call| {
        let states = States {
            store: call.interpreter.store,
            mem: call.mem,
        };
        let r = call.this_node();
        let default = if states.is_reached(r) { 0 } else { -1 };
        Ok(Value::int(states.tab_index(r).unwrap_or(default)))
    }),
];

/// The mixin DocumentOrShadowRoot.
pub const SCOPE: &[Built] = &[does("activeElement", |call| {
    let this = call.this_node();
    let found = kept::active(call.mem, this);
    let found = found.or_else(|| page_focus::container(call.interpreter, call.mem, this));
    let found = found.or_else(|| {
        let is_document = call.mem.get(this).is_a(Kind::Document);
        let parts = [document::body, crate::node::document_element];
        let mut parts = parts.iter().map(|part| part(call.mem, this));
        parts.find_map(Ref::some).filter(|_| is_document)
    });
    Ok(found.map_or(Value::NULL, Value::object))
})];

/// blur() does nothing by the standard.
pub const WINDOW: &[Built] = &[
    steps("focus", 0, |s| {
        let own = frames::value(frames::current(s.interpreter, s.mem));
        let caller = s.interpreter.caller;
        let by = frames::within(s.interpreter, s.mem, caller, |interpreter, mem| {
            frames::value(frames::current(interpreter, mem))
        });
        s.run_last(web(s.interpreter.store).views_focus, [own, by])
    }),
    does("blur", |_| Ok(Value::UNDEFINED)),
];

/// What an element has to be beside its own kind to have the focus.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Able {
    No,
    Shown,
    /// It is the area of an image, which this one shows.
    ByImage(Ref<Node>),
    /// §6.6.2 "scrollable regions": it has more than it shows.
    Scrolls,
}

/// Whether an element is rendered.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rendering {
    None,
    /// css-contain-3 §4 "skips its contents": something around it does.
    Skipped,
    Shown,
}

impl States<'_> {
    /// §6.6.3 "tabindex value".
    fn tab_index(self, r: Ref<Node>) -> Option<i32> {
        let value = self.value(r, "tabindex")?;
        let read = parse_integer(&text::units(self.store, self.mem, value))?;
        let fits = (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&read);
        fits.then_some(read as i32)
    }

    fn is_svg_link(self, r: Ref<Node>) -> bool {
        self.mem.get(r).name() == QName::svg(self.store.name("a"))
    }

    /// Whether the element is an `a` or an `area` that leads somewhere.
    pub fn is_link(self, r: Ref<Node>) -> bool {
        let is_linked = || attributes::linked(self.store, self.mem, r).is_some();
        let is_named = || self.has(r, "href");
        self.is_one(r, &["a", "area"]) && is_named()
            || self.is_svg_link(r) && (is_named() || is_linked())
    }

    /// Whether `tabIndex` is 0 without the attribute. Chrome 159 has it so of audio and video too, and of any `a`.
    fn is_reached(self, r: Ref<Node>) -> bool {
        const NAMES: [&str; 12] = [
            "a",
            "area",
            "audio",
            "button",
            "frame",
            "iframe",
            "input",
            "object",
            "select",
            "textarea",
            "video",
            "fencedframe",
        ];
        self.is_one(r, &NAMES) || self.is_svg_link(r) || self.is_summary(r)
    }

    /// §4.11.2 "summary for its parent details", or that which the browser has for one without.
    pub fn is_summary(self, r: Ref<Node>) -> bool {
        self.folds(r).is_some()
    }

    /// The details element that a summary opens and closes.
    pub fn folds(self, r: Ref<Node>) -> Option<Ref<Node>> {
        if shadow::folded_as(self.mem, r) == Some(Fold::Summary) {
            return shadow::tree_of(self.mem, r).map(|root| self.mem.get(root).host());
        }
        let details = self.parent(r).filter(|r| self.is_one(*r, &["details"]))?;
        (shadow::summary_of(self.mem, details) == Some(r)).then_some(details)
    }

    /// Whether the kind of the element, or its tabindex, lets it have the focus: the first column of §6.6.2's table and what §6.6.3
    /// suggests, as Chrome 159 has it.
    fn able(self, r: Ref<Node>) -> Able {
        let has = |name| self.has(r, name);
        let is = |names: &[&str]| self.is_one(r, names);
        if is(&["button", "input", "select", "textarea"]) {
            let is_off = self.is_disabled(r) || self.is_input(r, &["hidden"]);
            return if is_off { Able::No } else { Able::Shown };
        }
        if is(&["area"]) && has("href") {
            return self.image_of(r).map_or(Able::No, Able::ByImage);
        }
        let is_able = self.tab_index(r).is_some()
            || self.is_link(r)
            || is(&["iframe", "dialog"])
            || is(&["object"]) && self.mem.get(r).first().is_none()
            || is(&["embed"]) && (has("src") || has("type"))
            || is(&["audio", "video"]) && has("controls")
            || self.is_summary(r)
            || self.is_host_of_edits(r)
            || self.is_root_of_design(r);
        if is_able { Able::Shown } else { Able::Scrolls }
    }

    /// Whether the element is the root of a document whose `designMode` is on.
    fn is_root_of_design(self, r: Ref<Node>) -> bool {
        let page = self.mem.get(r).owner();
        node::is_designed(self.mem, page) && crate::node::document_element(self.mem, page) == r
    }

    /// Whether Tab stops at the element where it can have the focus: §6.6.3 "sequential focus navigation".
    pub fn is_a_stop(self, r: Ref<Node>) -> bool {
        let index = self.tab_index(r);
        // Chrome 159 lets a dialog have the focus, and Tab goes past it.
        index.map_or(!self.is_one(r, &["dialog"]), |index| index >= 0)
    }

    /// The first image that uses the map that the area is in.
    fn image_of(self, area: Ref<Node>) -> Option<Ref<Node>> {
        let map = self.ancestors(area).find(|r| self.is_one(*r, &["map"]))?;
        let name = self.text(map, "name").filter(|name| !name.is_empty())?;
        let is_one = |r: &Ref<Node>| {
            self.mem.get(*r).is_a(Kind::Element)
                && self.is_one(*r, &["img"])
                && self
                    .text(*r, "usemap")
                    .is_some_and(|of| of.strip_prefix('#') == Some(&name))
        };
        self.tree(self.root(area)).find(is_one)
    }

    /// Whether the element is shown so that it can have the focus, by the styles of itself and of what is around it.
    fn is_shown(self, r: Ref<Node>, style: &dyn Fn(Ref<Node>) -> Arc<Style>) -> bool {
        let own = style(r);
        word(&own, "visibility") == "visible"
            && word(&own, "display") != "contents"
            && !self.ancestors(r).any(|r| self.is_one(r, &["select"]))
            && self.rendering(r, style) == Rendering::Shown
    }

    /// HTML §15.3 "being rendered", where the element may have no box of its own.
    pub fn rendering(self, r: Ref<Node>, style: &dyn Fn(Ref<Node>) -> Arc<Style>) -> Rendering {
        const KEEPS: [&str; 9] = [
            "clipPath",
            "defs",
            "linearGradient",
            "marker",
            "mask",
            "pattern",
            "radialGradient",
            "symbol",
            "filter",
        ];
        // Chrome 159 makes no box for one whatever its style says.
        if self.is_one(r, &["noscript"]) && node::runs_scripts(self.mem, self.mem.get(r).owner()) {
            return Rendering::None;
        }
        let mut at = r;
        let mut found = Rendering::Shown;
        loop {
            if word(&style(at), "display") == "none" {
                return Rendering::None;
            }
            let Some(above) = shadow::flat_parent(self.store, self.mem, at) else {
                return Rendering::None;
            };
            if self.mem.get(above).is_a(Kind::Document) {
                return found;
            }
            if !self.mem.get(above).is_a(Kind::Element) {
                return Rendering::None;
            }
            let name = self.mem.get(above).name();
            let local = self.store.text(name.local()).to_string();
            if name.space() == Space::Svg && KEEPS.contains(&&local[..]) {
                return Rendering::None;
            }
            if word(&style(above), "content-visibility") == "hidden" {
                found = Rendering::Skipped;
            }
            at = above;
        }
    }

    /// §6.3 "inert": by an attribute, or §6.3.1 since a modal dialog blocks the document. What is in that one is not inert by what is around
    /// it.
    pub fn is_inert(self, r: Ref<Node>) -> bool {
        let above = |r: &Ref<Node>| shadow::flat_parent(self.store, self.mem, *r);
        let modal = raised::modal(self.mem, self.mem.get(r).owner());
        for r in std::iter::successors(Some(r), above) {
            if self.mem.get(r).is_a(Kind::Element) && self.has(r, "inert") {
                return true;
            }
            if Some(r) == modal {
                return false;
            }
        }
        modal.is_some()
    }
}

/// Whether an element of the page is a "focusable area" that is not inert: §6.6.2.
pub fn is_focusable(s: &mut Step<'_, '_>, r: Ref<Node>) -> Early<bool> {
    let page = window::document(s.interpreter, s.mem);
    if s.mem.get(r).owner() != page || !is_connected(s.mem, r) {
        return Ok(false);
    }
    let store: &Store = s.interpreter.store;
    let states = States { store, mem: s.mem };
    let able = states.able(r);
    let shown = match able {
        Able::No => return Ok(false),
        Able::ByImage(image) => image,
        Able::Shown | Able::Scrolls => r,
    };
    if states.is_inert(r) {
        return Ok(false);
    }
    let styled = computed::ready(s, shown)?;
    let answers = Answers::new(store, s.mem);
    let style = |r| styled.whole_style(&answers, r, None);
    let mut is_able = States { store, mem: s.mem }.is_shown(shown, &style);
    if able == Able::Scrolls {
        let own = style(r);
        let scrolls = |axis| matches!(word(&own, axis), "scroll" | "auto");
        is_able &= scrolls("overflow-x") || scrolls("overflow-y");
    }
    if let Err(question) = answers.settled() {
        sheets::forget(s.mem);
        return Err(Next::Ask(question));
    }
    if !is_able || able != Able::Scrolls {
        return Ok(is_able);
    }
    let styled = boxes::ready(s)?;
    let found = boxes::view(s.interpreter, s.mem, &styled, |view| {
        let port = view.and_then(|view| view.scroller(r));
        port.is_some_and(|port| port.goes() != [false; 2])
    });
    Ok(found)
}

/// How far the search for a focusable area in a shadow root and in those within it is: for each of them the node that was looked at last,
/// and whether only elements with an `autofocus` count.
struct Search(Ref<Row>);

impl Search {
    fn push(s: &mut Step<'_, '_>, cell: usize, at: Ref<Node>, by_attribute: bool) {
        let row = Row::at(s.at(cell));
        Row::push(s.mem, row, Value::object(at));
        Row::push(s.mem, row, Value::boolean(by_attribute));
    }

    fn last(&self, mem: &Mem) -> Option<(u32, Ref<Node>, bool)> {
        let cells = *mem.get(self.0).cells;
        let place = cells.len().checked_sub(2)?;
        let of = |i| cells.get(mem, place + i).expect("two for each root");
        Some((place, node::of_value(of(0)), of(1) == Value::TRUE))
    }
}

/// What `area` is asked in `B`: for the first in the element, one with an `autofocus` before the others; or for the first with one.
pub const BELOW: i32 = 1;
pub const BELOW_BY_ATTRIBUTE: i32 = 2;

/// §6.6.4 "get the focusable area" for the element in `A`, itself if it is one: the element or null. A shadow host that delegates its focus
/// gives the first in its shadow tree, one with an `autofocus` before the others ("focus delegate"), and Chrome 159 has a label
/// give its control.
pub fn area(s: &mut Step<'_, '_>) -> Next {
    const LOOKED: usize = OWN;
    let r = s.object(A);
    let below = s.at(B).as_int();
    if s.stage() == 0 && below.is_some() {
        let looked = Row::value(Row::of(s.mem, List::default()));
        s.set(LOOKED, looked);
        Search::push(s, LOOKED, r, true);
        return s.to(1);
    }
    if s.stage() == 0 {
        if need!(is_focusable(s, r)) {
            return Next::Return(Value::object(r));
        }
        let states = States {
            store: s.interpreter.store,
            mem: s.mem,
        };
        if states.is_one(r, &["label"]) {
            let Some(control) = states.labeled(r) else {
                return Next::Return(Value::NULL);
            };
            let is_one = need!(is_focusable(s, control));
            return Next::Return(if is_one {
                Value::object(control)
            } else {
                Value::NULL
            });
        }
        let Some(root) = kept::delegates(s.mem, r).filter(|_| !states.is_inert(r)) else {
            return Next::Return(Value::NULL);
        };
        // What has the focus in there keeps it.
        let page = s.mem.get(r).owner();
        if let Some(found) = kept::focused(s.mem, page).filter(|of| shadow::includes(s.mem, r, *of))
        {
            return Next::Return(Value::object(found));
        }
        let looked = Row::value(Row::of(s.mem, List::default()));
        s.set(LOOKED, looked);
        Search::push(s, LOOKED, root, true);
        return s.to(1);
    }
    let looked = Search(s.row(LOOKED));
    let Some((place, at, by_attribute)) = looked.last(s.mem) else {
        return Next::Return(Value::NULL);
    };
    let store: &Store = s.interpreter.store;
    let name = QName::plain(Name::AUTOFOCUS);
    let counts = |mem: &Mem, r: Ref<Node>| {
        let is_one = mem.get(r).is_a(Kind::Element);
        is_one && (!by_attribute || attributes::get(mem, r, name).is_some())
    };
    let root = match below {
        Some(_) if place == 0 => r,
        _ => shadow::root_of(s.mem, at),
    };
    let mut next = Some(at);
    while let Some(from) = next {
        next = node::after(s.mem, root, from).map(|found| found.0);
        s.work.charge(1);
        if next.is_some_and(|r| counts(s.mem, r)) {
            break;
        }
    }
    let cells = *s.mem.get(looked.0).cells;
    let Some(next) = next else {
        if by_attribute && !(place == 0 && below == Some(BELOW_BY_ATTRIBUTE)) {
            cells.set(s.mem, place, Value::object(root));
            cells.set(s.mem, place + 1, Value::FALSE);
        } else {
            let rest = std::mem::take(&mut s.mem.edit(looked.0).cells).cut(s.mem, place);
            s.mem.edit(looked.0).cells = rest;
        }
        return Next::More;
    };
    if need!(is_focusable(s, next)) {
        return Next::Return(Value::object(next));
    }
    cells.set(s.mem, place, Value::object(next));
    let inside = kept::delegates(s.mem, next);
    let states = States { store, mem: s.mem };
    if let Some(inside) = inside.filter(|_| !states.is_inert(next)) {
        Search::push(s, LOOKED, inside, true);
    }
    Next::More
}

/// HTMLElement::MayTriggerVirtualKeyboard: whether it is to be seen that the element has the focus, however it came to that.
pub fn is_always_seen(states: States<'_>, r: Ref<Node>) -> bool {
    takes_text(states, r) || states.is_one(r, &["select"])
}

/// Whether the person types into the element once it has the focus.
pub fn takes_text(states: States<'_>, r: Ref<Node>) -> bool {
    const OTHERS: [&str; 10] = [
        "button", "checkbox", "color", "file", "hidden", "image", "radio", "range", "reset",
        "submit",
    ];
    let is_field = states.is_one(r, &["input"]) && !states.is_input(r, &OTHERS);
    is_field || states.is_one(r, &["textarea"]) || states.is_edited(r)
}

/// §6.6.5 "sequential navigation search algorithm": where Tab goes from what has the focus or had it last, or none behind the last, which is what of the
/// browser is around the page. `from`: an element, null for before the first, or behind the last where it goes back, or a hole. Those with a `tabindex` over 0 come first, by that, and the others in the order of the tree.
pub fn next_stop(s: &mut Step<'_, '_>, is_on: bool, from: Value) -> Early<Option<Ref<Node>>> {
    let page = window::document(s.interpreter, s.mem);
    let store: &Store = s.interpreter.store;
    let own = || kept::focused(s.mem, page).or_else(|| fragment::start(s.mem, page));
    let now = match from {
        Value::HOLE => own(),
        from => from.as_object(),
    };
    let states = States { store, mem: s.mem };
    let mut stops: Vec<(i32, Ref<Node>)> = Vec::new();
    let mut open = vec![page];
    while let Some(r) = open.pop() {
        s.work.charge(1);
        let is_element = s.mem.get(r).is_a(Kind::Element);
        // What is not to have the focus is kept where it is what has it, since the next is found from there.
        let is_one = is_element && states.is_a_stop(r) && states.able(r) != Able::No;
        if is_one || Some(r) == now {
            let index = states.tab_index(r).filter(|index| *index > 0);
            stops.push((index.unwrap_or(i32::MAX), r));
        }
        let mut below: Vec<_> = node::children(s.mem, r).collect();
        let shadow = is_element.then(|| node::shadow(s.mem, r).some()).flatten();
        below.splice(0..0, shadow);
        open.extend(below.into_iter().rev());
    }
    stops.sort_by_key(|(index, _)| *index);
    let at = now.and_then(|now| stops.iter().position(|(_, r)| *r == now));
    let rest: Vec<Ref<Node>> = match (at, is_on) {
        (Some(at), true) => stops[at + 1..].iter().map(|of| of.1).collect(),
        (Some(at), false) => stops[..at].iter().rev().map(|of| of.1).collect(),
        (None, true) => stops.iter().map(|of| of.1).collect(),
        (None, false) => stops.iter().rev().map(|of| of.1).collect(),
    };
    for r in rest {
        if is_focusable(s, r)? {
            return Ok(Some(r));
        }
    }
    Ok(None)
}

/// What `refocus` is asked beside the element, a bit each: that the focus is not to be shown, and that the element is scrolled into view.
pub const UNSEEN: i32 = 1;
pub const SCROLLS: i32 = 2;
/// A script moves the focus: see `kept::is_pointed`.
pub const SCRIPTED: i32 = 4;
/// It came by a press of the pointer, which says itself where the caret is.
pub const PRESSED: i32 = 16;
/// It came by its key, for which the text of an input is chosen as a whole.
pub const TABBED: i32 = 8;

/// What `refocus` is asked once the selection went elsewhere, as Blink's FrameSelection::SetFocusedNodeIfNeeded: a host of edits takes the
/// focus from another when the selection comes into it, also from a control that stands in it.
pub fn follows(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<[Value; 2]> {
    if !page_focus::has(interpreter, mem) {
        return None;
    }
    let host = edits::host(interpreter, mem)?;
    let states = States {
        store: interpreter.store,
        mem,
    };
    let page = window::document(interpreter, mem);
    // The body of a document that is edited as a whole takes none, and then nothing has it, and what is outside of the body has the root do.
    let takes =
        |host: &Ref<Node>| states.is_host_of_edits(*host) || states.is_root_of_design(*host);
    let to = Some(host).filter(takes);
    let is_new = to != kept::focused(mem, page);
    let to = to.map_or(Value::HOLE, Value::object);
    is_new.then_some([to, Value::int(SCRIPTED | PRESSED)])
}

/// §6.6.6 focus ( options ), whose members lie in the order of their names.
fn focus(s: &mut Step<'_, '_>) -> Next {
    const FOUND: usize = OWN;
    match s.stage() {
        0 => {
            let given = [s.at(B)];
            s.run(web(s.interpreter.store).area, given, FOUND, 1)
        }
        _ => {
            let found = s.at(FOUND);
            if found == Value::NULL {
                return Next::Return(Value::UNDEFINED);
            }
            let mut flags = 0;
            flags |= if s.given_field(0, 0) == Value::FALSE {
                UNSEEN
            } else {
                0
            };
            flags |= if s.given_field(0, 0) == Value::TRUE {
                0
            } else {
                SCRIPTED
            };
            flags |= if s.given_field(0, 1) == Value::TRUE {
                0
            } else {
                SCROLLS
            };
            let given = [found, Value::int(flags)];
            s.run_last(web(s.interpreter.store).refocus, given)
        }
    }
}

/// §6.6.4 "focus update steps", with the element in `A`, a focusable area of the page, or with the viewport for a hole. `B` has the bits
/// above, and `C` the node that leaves the document by which the focus is lost, or a hole.
pub fn refocus(s: &mut Step<'_, '_>) -> Next {
    /// The element that had the focus.
    const OLD: usize = OWN;
    const GOT: usize = OWN + 1;
    const LOST: i32 = 1;
    const LOST_OLD: i32 = 2;
    const TAKES: i32 = 3;
    const SHOWS: i32 = 4;
    const HAS: i32 = 5;
    const HAS_OLD: i32 = 6;
    const LAST: i32 = 7;
    const CHANGED: i32 = 8;
    const BEGINS: i32 = 9;
    const ENTERED: i32 = 10;
    let page = window::document(s.interpreter, s.mem);
    let (new, old) = (node::of_value(s.at(A)), node::of_value(s.at(OLD)));
    let flags = s.at(B).as_int().expect("what `refocus` is asked");
    let going = node::of_value(s.at(C)).some();
    let now = kept::focused(s.mem, page);
    let end = |s: &mut Step<'_, '_>| {
        if going.is_some() {
            kept::set_going(s.mem, page, Ref::NONE);
        }
        Next::Return(Value::UNDEFINED)
    };
    // A listener of `blur` that moved the focus has it stay there.
    let related = if now.is_some() { Ref::NONE } else { new };
    match s.stage() {
        0 if !new.is_none() => {
            // By a container that has the focus already what it shows has it.
            let shown = new.some().filter(|_| now == new.some());
            let shown = shown.and_then(|new| frames::of_element(s.interpreter, s.mem, new));
            let to = shown.unwrap_or_else(|| frames::current(s.interpreter, s.mem));
            let given = [frames::value(to), Value::boolean(shown.is_none())];
            s.run(web(s.interpreter.store).attends, given, GOT, BEGINS)
        }
        0 | BEGINS => {
            if now == new.some() || new.some().is_some_and(|new| kept::is_going(s.mem, new)) {
                return Next::Return(Value::UNDEFINED);
            }
            if let Some(going) = going {
                kept::set_going(s.mem, page, going);
            }
            let Some(old) = now else {
                return s.to(TAKES);
            };
            if let Some(event) = composition::leaves(s) {
                let given = [event, Value::object(old), Value::int(0)];
                return s.run(web(s.interpreter.store).dispatch, given, GOT, BEGINS);
            }
            s.set(OLD, Value::object(old));
            // §6.6.4 "focus update steps", step 2: what the person typed is committed, by a date while a field of it has the focus still.
            let store: &Store = s.interpreter.store;
            let is_whole = temporal::leaves(store, s.mem, old);
            kept::set(s.mem, page, Ref::NONE, false);
            let is_changed = typing::is_changed(store, s.mem, page, old);
            kept::note_before(s.mem, page, None);
            if is_whole {
                let given = [Value::object(old), Value::TRUE];
                return s.run(web(store).choice_tells, given, GOT, CHANGED);
            }
            if !is_changed {
                return s.to(CHANGED);
            }
            let flags = event::flag::BUBBLES;
            let new = event::create(s.interpreter, s.mem, Home::Event, "change", flags, &[]);
            let given = [Value::object(new), Value::object(old), Value::int(0)];
            s.run(web(store).dispatch, given, GOT, CHANGED)
        }
        CHANGED => tell(s, old_of(s, OLD), "blur", new, GOT, LOST),
        LOST => tell(s, old_of(s, OLD), "focusout", related, GOT, LOST_OLD),
        LOST_OLD => tell(s, old_of(s, OLD), "DOMFocusOut", related, GOT, TAKES),
        // What a container shows has the focus for the page before the container has it in its document.
        TAKES | ENTERED => {
            let Some(new) = new.some().filter(|_| now.is_none()) else {
                return end(s);
            };
            if !need!(is_focusable(s, new)) {
                return end(s);
            }
            let frame = frames::of_element(s.interpreter, s.mem, new);
            if let Some(frame) = frame.filter(|_| s.stage() == TAKES) {
                let given = [frames::value(frame), Value::FALSE];
                return s.run(web(s.interpreter.store).attends, given, GOT, ENTERED);
            }
            let states = States {
                store: s.interpreter.store,
                mem: s.mem,
            };
            let is_seen = flags & UNSEEN == 0
                && (flags & SCRIPTED == 0
                    || !kept::is_pointed(s.mem, page)
                    || is_always_seen(states, new));
            // Blink's Element::UpdateSelectionOnFocus: a selection that is in it stays.
            let is_given = flags & PRESSED == 0
                && states.is_host_of_edits(new)
                && edits::host(s.interpreter, s.mem) != Some(new);
            let caret = match is_given {
                true => Some(need!(steps::canonical(s, steps::Place::Tree((new, 0))))),
                false => None,
            };
            kept::set(s.mem, page, new, is_seen);
            if let Some(caret) = caret {
                let state = frame_selection::of_page(s.interpreter, s.mem);
                frame_selection::put(s.interpreter, s.mem, state, [caret; 2]);
            }
            navigation::focus_moves(s.interpreter, s.mem);
            kept::see(s.mem, page);
            if flags & SCROLLS == 0 {
                return s.to(SHOWS);
            }
            s.run(
                web(s.interpreter.store).show,
                [Value::object(new)],
                GOT,
                SHOWS,
            )
        }
        _ if now != new.some() => end(s),
        SHOWS => tell(s, new, "focus", old, GOT, HAS),
        HAS => tell(s, new, "focusin", old, GOT, HAS_OLD),
        HAS_OLD => tell(s, new, "DOMFocusIn", old, GOT, LAST),
        _ => {
            let states = States {
                store: s.interpreter.store,
                mem: s.mem,
            };
            let is_line = states.is_one(new, &["input"]);
            if !new.is_none() && flags & PRESSED != 0 {
                if frame_selection::takes(states, new) {
                    frame_selection::leaves(s.interpreter, s.mem, new);
                }
            } else if !new.is_none() && frame_selection::takes(states, new) {
                let length = states.written_in(new).len() as u32;
                frame_selection::enters(s.interpreter, s.mem, new);
                let is_new = flags & TABBED != 0 && is_line && {
                    let all = (0, length);
                    frame_selection::choose(s.interpreter, s.mem, new, all, false)
                };
                if is_new && length > 0 {
                    end(s);
                    return s.run_last(web(s.interpreter.store).selected, [Value::object(new)]);
                }
            }
            end(s)
        }
    }
}

fn old_of(s: &Step<'_, '_>, cell: usize) -> Ref<Node> {
    s.object(cell)
}

/// §6.6.4 "fire a focus event" at an element.
pub fn tell(
    s: &mut Step<'_, '_>,
    at: Ref<Node>,
    kind: &str,
    related: Ref<Node>,
    into: usize,
    then: i32,
) -> Next {
    let bubbles = match kind {
        "focus" | "blur" => 0,
        _ => event::flag::BUBBLES,
    };
    let related = related.some().map_or(Value::NULL, Value::object);
    let view = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
    let given = [("relatedTarget", related), ("view", Value::object(view))];
    let flags = event::flag::COMPOSED | bubbles;
    let new = event::create(s.interpreter, s.mem, Home::FocusEvent, kind, flags, &given);
    let given = [Value::object(new), Value::object(at), Value::int(0)];
    s.run(web(s.interpreter.store).dispatch, given, into, then)
}

/// Has the focus lost by who has it in a node that is about to leave the document, or what the machine is to do before it asks again,
/// which it does at the stage `then`.
pub fn lose(s: &mut Step<'_, '_>, going: Ref<Node>, into: usize, then: i32) -> Early<()> {
    if !kept::leaves_with(s.mem, going) {
        return Ok(());
    }
    let given = [Value::HOLE, Value::int(0), Value::object(going)];
    Err(s.run(web(s.interpreter.store).refocus, given, into, then))
}

/// What a frame does about the focus, given in `A` whether it begins: §6.6.7 "flush autofocus candidates", and else §8.1.7.3 "focus
/// fixup", by which an element that cannot have the focus any more loses it. Chrome 159 fires the events of that.
pub fn framed(s: &mut Step<'_, '_>) -> Next {
    const FOUND: usize = OWN;
    let page = window::document(s.interpreter, s.mem);
    let ends = Next::Return(Value::UNDEFINED);
    if s.at(A) != Value::TRUE {
        let Some(found) = kept::focused(s.mem, page) else {
            // It left without a word, and no later frame has more to say of it.
            kept::see(s.mem, page);
            return ends;
        };
        let is_able = need!(is_focusable(s, found));
        kept::see(s.mem, page);
        if is_able {
            return ends;
        }
        return s.run_last(
            web(s.interpreter.store).refocus,
            [Value::HOLE, Value::int(0)],
        );
    }
    match s.stage() {
        0 => {
            let Some(next) = kept::candidate(s.mem, page) else {
                return ends;
            };
            // §6.6.7 "The autofocus attribute", the insertion steps.
            let is_apart = !frames::has_own_around(s.interpreter, s.mem)
                || !frames::flags(s.interpreter, s.mem).acts_alone();
            let is_taken = page_focus::is_in_page(s.interpreter, s.mem)
                || kept::focused(s.mem, page).is_some();
            if is_apart || is_taken {
                kept::end_candidates(s.mem, page);
                return ends;
            }
            if s.mem.get(next).owner() != page || !is_connected(s.mem, next) {
                kept::pass(s.mem, page);
                return Next::More;
            }
            // A sheet that a script waits for may change who can have it.
            let of = tasks::of(s.interpreter, s.mem);
            if s.mem.get(of).blocking > 0 {
                return ends;
            }
            kept::pass(s.mem, page);
            s.run(
                web(s.interpreter.store).area,
                [Value::object(next)],
                FOUND,
                1,
            )
        }
        _ => {
            let found = s.at(FOUND);
            if found == Value::NULL {
                return s.to(0);
            }
            kept::end_candidates(s.mem, page);
            let given = [found, Value::int(SCROLLS)];
            s.run_last(web(s.interpreter.store).refocus, given)
        }
    }
}
