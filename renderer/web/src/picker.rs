//! HTML §4.10.5.4 "show the picker, if applicable": the list of a drop-down box, as Blink's InternalPopupMenu has it with its list_picker.js,
//! a document of its own in a window that no script knows. Who runs the page shows its picture above all documents.
//!
//! The document has a list box with the options, and what a person does to that is what `select_type` does. What is another here: the pointer
//! selects as it goes, a release chooses, and the keys go to it while it is open, wherever the focus is.
//!
//! Residual. Not covered: the fonts that the page brings, which its own document alone has; an option that a script adds, changes or takes
//! away while the list is open; a select of several that drops down; and the pickers of dates, colours, files and suggestions. The next diffs
//! build: the faces of the field's document for the picker's; its document made again behind a change in the select; and the documents of
//! the others. Absence shows as: a list in another font than its field, and a click on a date that opens nothing.

use crate::frames::{self, Frame};
use crate::member::web;
use crate::select_type::{self, Does, Fires};
use crate::state::States;
use crate::target::OUTSIDE;
use crate::tree::is_connected;
use crate::visit::{Act, Happened, Keys, Pointer, Window, happened};
use crate::{boxes, computed, control, event, loading, page_focus, tasks, view, window};
use renderer_css::block::Of;
use renderer_css::properties::Property;
use renderer_dom::control::flag;
use renderer_dom::node::{self, Changes, Node};
use renderer_dom::{Kind, QName, Tree, attributes, focus, pointed};
use renderer_heap::{Mem, Ref, Value, record};
use renderer_idl::{Home, global};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Early, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::ObjectValue;
use renderer_js::realm::Intrinsic;
use renderer_js::text;
use renderer_layout::fields;

record! {
    /// The one that is open.
    pub struct Picker = 160 {
        /// 1 where its field had the focus as it was opened: it is gone once that has it no more.
        is_focused: u16,
        /// Who runs the page knows it by this.
        number: u32,
        /// The navigable of its document.
        frame: Ref<Frame>,
        /// The field that it is of.
        of: Ref<Node>,
        /// The place in the select's list of the option that a key went to last, or a hole. It is the select's where the person leaves then.
        goes_to: Value,
        /// 1 once it stands in its window as it is to be seen.
        is_ready: u32,
        gap: u32,
    }
}

/// The numbers of the windows of pickers begin here, behind those of all others: see `others`.
pub const WINDOWS: u32 = 3 << 30;

/// How a picker ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    /// An option was chosen by the pointer, or by a key.
    Pointer = 0,
    Key = 1,
    /// The person left.
    Left = 2,
}

/// LISTBOX_SELECT_BORDER, and what a scroll bar takes.
const BORDER: f64 = 1.0;
const BAR: f64 = 15.0;
/// How high one without any option is.
const EMPTY: f64 = 8.0;

fn open(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Ref<Picker>> {
    mem.get(window::site(interpreter, mem)).picker.some()
}

/// Whether the window whose realm runs is that of the picker.
pub fn is_own(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let own = frames::current(interpreter, mem);
    open(interpreter, mem).is_some_and(|picker| mem.get(picker).frame == own)
}

/// The navigable that has the keys while a picker is open.
pub fn has_keys(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Ref<Frame>> {
    open(interpreter, mem).map(|picker| mem.get(picker).frame)
}

/// That of the picker in the window of this number, or none where it is gone.
pub fn find(interpreter: &Interpreter<'_>, mem: &Mem, window: u32) -> Option<Ref<Frame>> {
    has_keys(interpreter, mem).filter(|frame| mem.get(*frame).number == window)
}

/// Whether the document whose realm runs is one of a picker that nobody is to see yet.
pub fn waits(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    is_own(interpreter, mem)
        && open(interpreter, mem).is_some_and(|picker| mem.get(picker).is_ready == 0)
}

/// The options of the select with its groups and lines, in their order: HTMLSelectElement::GetListItems.
fn items(states: States<'_>, select: Ref<Node>) -> Vec<Ref<Node>> {
    let is_one = |r: &Ref<Node>| {
        states.mem.get(*r).is_a(Kind::Element) && states.is_one(*r, &["option", "optgroup", "hr"])
    };
    states.tree(select).skip(1).filter(is_one).collect()
}

/// What of the field is seen, in the outermost of the documents around it that this renderer has, with the root of that.
fn place(s: &mut Step<'_, '_>, field: Ref<Node>) -> Early<Option<([f64; 4], Ref<Node>)>> {
    let mut at = field;
    let mut area: Option<[f64; 4]> = None;
    loop {
        let document = s.mem.get(at).owner();
        let seen = frames::step_in(s, document, |s| view::part_seen(s, at, area))?;
        let Some(seen) = seen else {
            return Ok(None);
        };
        area = Some(seen);
        let frame = window::showing(s.mem, document).map(|window| s.mem.get(window).frame);
        let Some(frame) = frame else {
            return Ok(None);
        };
        match s.mem.get(frame).element.some() {
            Some(container) => at = container,
            None => return Ok(Some((seen, document))),
        }
    }
}

/// Whether a person can choose in a list of its own of what this select has.
fn drops_down(states: States<'_>, select: Ref<Node>) -> bool {
    states.is_one(select, &["select"])
        && states.is_menu(select)
        && !states.is_disabled(select)
        && !states.has(select, "multiple")
}

/// The machine that opens the list of the select in `A`.
pub fn opens(s: &mut Step<'_, '_>) -> Next {
    let select = s.object(A);
    let is_one = drops_down(states_of(s.interpreter, s.mem), select);
    if !is_one || open(s.interpreter, s.mem).is_some() {
        return Next::Return(Value::UNDEFINED);
    }
    let Some((area, _)) = need!(place(s, select)) else {
        return Next::Return(Value::UNDEFINED);
    };
    let is_dark = need!(view::asked(s, select, |view| view.style(select).is_dark));
    let markup = Written::of(s, select).whole(is_dark.unwrap_or(false));
    s.work.charge(markup.len() as u64 / 16);
    let frame = shows(s.interpreter, s.mem, &markup);
    let document = s.mem.get(select).owner();
    let is_focused =
        focus::focused(s.mem, document) == Some(select) && page_focus::has(s.interpreter, s.mem);
    let site = window::site(s.interpreter, s.mem);
    let of = s.mem.edit(site);
    of.picked += 1;
    let number = of.picked;
    let (picker, new) = s.mem.make::<Picker>(0);
    (new.frame, new.of, new.goes_to) = (frame, select, Value::HOLE);
    (new.number, new.is_focused) = (number, is_focused.into());
    s.mem.edit(site).picker = picker;
    node::control_mut(s.mem, select).set(flag::OPEN, true);
    Changes::note(s.mem, select);
    let width = Value::number(area[2] - area[0]);
    frames::inside(s.interpreter, s.mem, frame, |interpreter, mem| {
        tasks::queue(
            interpreter,
            mem,
            web(interpreter.store).picker_fits,
            [width],
        );
    });
    Next::Return(Value::UNDEFINED)
}

/// Has a window of its own show a document with this text.
fn shows(interpreter: &mut Interpreter<'_>, mem: &mut Mem, markup: &str) -> Ref<Frame> {
    let above = window::window(interpreter, mem);
    let frame = frames::apart(mem);
    let realm = interpreter.another_realm(mem, global::WINDOW);
    let markup = text::of_str(mem, markup);
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        let store = interpreter.store;
        let [name, address] = ["", "about:blank"].map(|of| Value::name(store.name(of).0));
        window::begin(
            interpreter,
            mem,
            above,
            frame,
            (name, address),
            loading::HTML,
        );
        window::is_own_document(interpreter, mem);
        frames::has_realm(interpreter, mem, frame);
        loading::begin(interpreter, mem, frame);
        loading::takes(interpreter, mem, frame, markup);
    });
    frame
}

/// What the list is written of.
struct Written<'a, 's, 'm> {
    s: &'a mut Step<'s, 'm>,
    select: Ref<Node>,
    items: Vec<Ref<Node>>,
    out: String,
    /// How far right of the list's edge an option's text begins.
    start: f64,
}

/// What an item says of its own where it is not as the list or the group that it is in.
const STYLES: [&str; 9] = [
    "color",
    "background-color",
    "font-size",
    "font-family",
    "font-style",
    "text-transform",
    "text-align",
    "direction",
    "visibility",
];

fn escaped(text: &str) -> String {
    let text = text.replace('&', "&amp;").replace('<', "&lt;");
    text.replace('"', "&quot;")
}

impl<'a, 's, 'm> Written<'a, 's, 'm> {
    fn of(s: &'a mut Step<'s, 'm>, select: Ref<Node>) -> Self {
        let items = items(states_of(s.interpreter, s.mem), select);
        Written {
            s,
            select,
            items,
            out: String::new(),
            start: 0.0,
        }
    }

    fn states(&self) -> States<'_> {
        states_of(self.s.interpreter, self.s.mem)
    }

    fn style(&mut self, r: Ref<Node>, name: &str) -> String {
        let property = Property::of(name).expect("a property has this name");
        let of = computed::Subject::of(r);
        let value = computed::text(self.s.interpreter, self.s.mem, of, Of::Property(property));
        text::whole(self.s.interpreter.store, self.s.mem, value).to_string()
    }

    fn styles(&mut self, r: Ref<Node>) -> [String; 9] {
        STYLES.map(|name| match name {
            // Font::ComputedPixelSize.
            "font-size" => {
                let size = self.style(r, name);
                let size = size.trim_end_matches("px").parse::<f64>().unwrap_or(0.0);
                format!("{}px", (size + 0.5).floor())
            }
            _ => self.style(r, name),
        })
    }

    /// InternalPopupMenu::AddElementStyle.
    fn differs(&mut self, r: Ref<Node>, base: &[String; 9]) -> String {
        if self.style(r, "display") == "none" {
            return "display: none;".to_owned();
        }
        let own = self.styles(r);
        let mut out = String::new();
        for (i, name) in STYLES.iter().enumerate() {
            let is_clear = *name == "background-color" && own[i] == "rgba(0, 0, 0, 0)";
            if own[i] != base[i] && !is_clear {
                out += &format!("{name}: {};", own[i]);
            }
        }
        let weight = self.style(r, "font-weight");
        if weight != "400" {
            out += &format!("font-weight: {weight};");
        }
        out
    }

    fn label(&self, r: Ref<Node>) -> String {
        let states = self.states();
        match states.is_one(r, &["optgroup"]) {
            true => states.text(r, "label").unwrap_or_default(),
            false => String::from_utf16_lossy(&fields::label(states.store, states.mem, r)),
        }
    }

    /// InternalPopupMenu::WriteDocument with ListPicker's `updateChildren_`.
    fn whole(mut self, is_dark: bool) -> String {
        let select = self.select;
        let base = self.styles(select);
        let side = match &base[7][..] {
            "rtl" => "padding-right",
            _ => "padding-left",
        };
        let own = self.style(select, side);
        self.start = own.trim_end_matches("px").parse().unwrap_or(0.0);
        if self.style(select, "appearance") != "none" {
            self.start += 4.0;
        }
        let states = self.states();
        let options = states.options(select);
        let chosen = states.selected(select, &options);
        let chosen = chosen.iter().position(|is| *is).map(|at| options[at]);
        let scheme = if is_dark { "dark" } else { "light" };
        let mut styles = String::new();
        for (name, value) in STYLES.iter().zip(&base) {
            styles += &format!("{name}: {value};");
        }
        self.out = format!(
            "<!doctype html><meta name=\"color-scheme\" content=\"only {scheme}\"><style>{SHEET}</style><select size=\"20\" style=\"{}\">",
            escaped(&styles)
        );
        let items = std::mem::take(&mut self.items);
        let mut group: Option<(Ref<Node>, [String; 9])> = None;
        for (at, r) in items.iter().enumerate() {
            let states = self.states();
            let around = states
                .parent(*r)
                .filter(|r| states.is_one(*r, &["optgroup"]));
            let is_group = states.is_one(*r, &["optgroup"]);
            let is_off = if states.is_disabled(*r) {
                " disabled"
            } else {
                ""
            };
            let is_line = states.is_one(*r, &["hr"]);
            if group.as_ref().is_some_and(|(own, _)| around != Some(*own)) {
                self.out += "</optgroup>";
                group = None;
            }
            let own = self.differs(*r, group.as_ref().map_or(&base, |group| &group.1));
            let (label, start) = (self.label(*r), self.start);
            self.out += &match (is_group, is_line) {
                (true, _) => format!(
                    "<optgroup label=\"{}\"{is_off} style=\"padding-inline-start: {start}px; {}\">",
                    escaped(&label),
                    escaped(&own),
                ),
                (_, true) => format!("<hr style=\"{}\">", escaped(&own)),
                _ => {
                    let start = match group.is_some() {
                        true => format!(
                            "padding-inline-start: {}px; margin-inline: -{start}px -2px",
                            start + 20.0
                        ),
                        false => format!("padding-inline-start: {start}px"),
                    };
                    let is_chosen = if chosen == Some(*r) { " selected" } else { "" };
                    format!(
                        "<option value=\"{at}\"{is_off}{is_chosen} style=\"{start}; {}\">{}</option>",
                        escaped(&own),
                        escaped(&label),
                    )
                }
            };
            if is_group {
                group = Some((*r, self.styles(*r)));
            }
        }
        self.out + "</select>"
    }
}

/// picker_common.css and list_picker.css, with what WriteDocument puts behind them.
const SHEET: &str = "body { margin: 0; overflow: hidden; background-color: Canvas; } \
select { display: block; overflow-y: auto; border-radius: 0; outline: none; } \
select hr { border-style: none; border-bottom: 1px solid black; margin: 0 0.5em; } \
option, optgroup { padding-inline-end: 2px; padding-top: 4px; } \
option { padding-bottom: 4px; display: block; align-content: center; min-inline-size: 24px; min-block-size: 24px; box-sizing: border-box; }";

/// The list box of the picker whose realm runs.
fn list(s: &Step<'_, '_>) -> Option<Ref<Node>> {
    let states = states_of(s.interpreter, s.mem);
    let document = window::document(s.interpreter, s.mem);
    let mut all = states.tree(document);
    all.find(|r| s.mem.get(*r).is_a(Kind::Element) && states.is_one(*r, &["select"]))
}

/// `fixWindowSize_`: the picker says how large it wants to be, once its document is parsed. `A`: how wide its field is.
pub fn fits(s: &mut Step<'_, '_>) -> Next {
    let picker = open(s.interpreter, s.mem).filter(|_| is_own(s.interpreter, s.mem));
    let (Some(picker), Some(list)) = (picker, list(s)) else {
        return Next::Return(Value::UNDEFINED);
    };
    let store = s.interpreter.store;
    let found = need!(view::asked_with(s, list, |view, faces| {
        let mut around = |r| view::rects_of(view, r, faces).map(|all| boxes::around(&all));
        let own = around(list)?;
        let kids = node::children(view.mem(), list);
        let kids = kids.filter(|r| view.mem().get(*r).is_a(Kind::Element));
        let mut ends = [f64::INFINITY, f64::NEG_INFINITY];
        for kid in kids {
            if let Some([_, top, width, height]) = around(kid).filter(|of| of[2..] != [0.0; 2]) {
                debug_assert!(width >= 0.0, "a box has no width below nothing");
                ends = [ends[0].min(top), ends[1].max(top + height)];
            }
        }
        let scrolls = view.scroller(list).is_some_and(|port| port.goes()[1]);
        Some((own, (ends[1] - ends[0]).max(0.0), scrolls))
    }));
    let Picker {
        of: field, number, ..
    } = *s.mem.get(picker);
    let Some(Some(([_, _, width, most], content, scrolls))) = found else {
        ends(s.interpreter, s.mem, None, End::Left);
        return Next::Return(Value::UNDEFINED);
    };
    let Some((area, root)) = need!(place(s, field)) else {
        ends(s.interpreter, s.mem, None, End::Left);
        return Next::Return(Value::UNDEFINED);
    };
    let is_empty = States { store, mem: s.mem }.options(list).is_empty();
    let whole = if is_empty {
        EMPTY
    } else {
        content + 2.0 * BORDER
    };
    let mut width = if scrolls { width - BAR } else { width };
    let (mut height, mut bar) = (whole, BAR);
    if height > most {
        (height, width, bar) = (most, width + BAR, 0.0);
    }
    let width = width.max(s.number(A));
    let is_rtl = need!(view::asked(s, list, |view| {
        renderer_layout::style::word(&view.style(list), "direction") == "rtl"
    }));
    frames::within_that_of(s.interpreter, s.mem, root, |interpreter, mem| {
        let whole = |side: f64| side.ceil().max(1.0) as u32;
        happened(interpreter, mem, || Happened::Picks {
            number,
            field: area.map(|side| side.round().max(0.0) as u32),
            size: [whole(width), whole(height)],
            bar: bar as u32,
            is_rtl: is_rtl.unwrap_or(false),
        });
    });
    Next::Return(Value::UNDEFINED)
}

/// Who runs the page shows the picker of this number in a window of this size, which has a number too, as a document of that number from now on.
pub fn is_shown(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    number: u32,
    (window, document): (u32, u32),
    size: [u32; 2],
) {
    let picker = open(interpreter, mem).filter(|picker| mem.get(*picker).number == number);
    let Some(picker) = picker else {
        return;
    };
    debug_assert!(
        window >= WINDOWS,
        "the window of a picker is no other one's"
    );
    let frame = mem.get(picker).frame;
    let of = mem.edit(frame);
    (of.number, of.shown) = (window, document);
    frames::inside(interpreter, mem, frame, |interpreter, mem| {
        let sizes = window::sizes(interpreter, mem);
        window::begin_with(
            interpreter,
            mem,
            Window {
                view: size,
                ..sizes
            },
        );
        window::is_resized(interpreter, mem);
        tasks::queue(interpreter, mem, web(interpreter.store).picker_shows, []);
    });
}

/// Nobody shows it, or the person left it.
pub fn is_left(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    is_it: impl Fn(&Picker, &Frame) -> bool,
) {
    let found = open(interpreter, mem).map(|picker| mem.get(picker));
    if found.is_some_and(|picker| is_it(picker, mem.get(picker.frame))) {
        ends(interpreter, mem, None, End::Left);
    }
}

/// See [`is_left`]: the one of this number.
pub fn is_refused(interpreter: &mut Interpreter<'_>, mem: &mut Mem, number: u32) {
    is_left(interpreter, mem, |picker, _| picker.number == number);
}

/// The same of the one in the window of this number.
pub fn retires(interpreter: &mut Interpreter<'_>, mem: &mut Mem, window: u32) {
    is_left(interpreter, mem, |_, frame| frame.number == window);
}

/// It goes with its field, and with the focus of that. Who runs the page calls it before it looks what is next.
pub fn sweep(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let Some(picker) = open(interpreter, mem) else {
        return;
    };
    let Picker { of, is_focused, .. } = *mem.get(picker);
    let document = mem.get(of).owner();
    let is_there = is_connected(mem, of)
        && window::showing(mem, document).is_some_and(|window| {
            let frame = mem.get(window).frame;
            frames::is_alive(mem, frame)
                && frames::realm_here(mem, frame) == node::realm_of(mem, document)
        })
        && drops_down(states_of(interpreter, mem), of);
    let has_focus = || {
        focus::focused(mem, document) == Some(of)
            && page_focus::focused(interpreter, mem).is_some_and(|frame| {
                window::showing(mem, document).is_some_and(|window| mem.get(window).frame == frame)
            })
    };
    if !is_there || is_focused != 0 && !has_focus() {
        ends(interpreter, mem, None, End::Left);
    }
}

/// The list box fills the window, has the focus and shows the option that is selected.
pub fn shows_chosen(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const READY: i32 = 2;
    let Some(list) = list(s).filter(|_| is_own(s.interpreter, s.mem)) else {
        return Next::Return(Value::UNDEFINED);
    };
    let store = s.interpreter.store;
    match s.stage() {
        0 => {
            let [width, height] = window::sizes(s.interpreter, s.mem).view;
            let name = QName::plain(store.name("style"));
            let was = attributes::get(s.mem, list, name);
            let was = was.map_or(String::new(), |was| {
                text::whole(store, s.mem, was).to_string()
            });
            let new = format!("{was} width: {width}px; height: {height}px;");
            let new = text::of_str(s.mem, &new);
            crate::element::change_of(s.interpreter, s.mem, list, name, Some(new));
            let document = window::document(s.interpreter, s.mem);
            focus::set(s.mem, document, list, false);
            s.run(web(store).picker_chosen, [Value::object(list)], GOT, READY)
        }
        _ => {
            let picker = open(s.interpreter, s.mem).expect("its window is there");
            s.mem.edit(picker).is_ready = 1;
            let document = window::document(s.interpreter, s.mem);
            Changes::note(s.mem, document);
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// `scrollIntoView(false)` of the option that is selected in the list `A`.
pub fn brings_chosen(s: &mut Step<'_, '_>) -> Next {
    let list = s.object(A);
    let states = states_of(s.interpreter, s.mem);
    let options = states.options(list);
    let chosen = states.selected(list, &options).iter().position(|is| *is);
    match chosen {
        Some(at) => view::bring(s, options[at], "instant", ["nearest", "end"], true),
        None => Next::Return(Value::UNDEFINED),
    }
}

/// An act of the pointer in the picker whose realm runs, but for a turn of the wheel: the option that it is over is selected, and a release
/// chooses it. The page hears of neither.
pub fn points(s: &mut Step<'_, '_>, act: &Pointer) -> Next {
    let over = match act.act {
        Act::Move | Act::Release(0, _) => need!(view::on_top(s, act.at)),
        _ => None,
    };
    if let Some(over) = over.filter(|top| top.bar.is_none()).map(|top| top.element) {
        match act.act {
            Act::Move => hovers(s.interpreter, s.mem, over),
            _ => releases(s.interpreter, s.mem, over),
        }
    }
    Next::Return(Value::UNDEFINED)
}

/// A key in the picker whose realm runs, which types this. The page hears of none.
pub fn types(s: &mut Step<'_, '_>, (key, text): (&str, &str), keys: Keys) -> Next {
    if let Some(list) = list(s).filter(|_| !ends_by(s, key, keys.alt)) {
        let mut does = need!(select_type::keydown(s, list, key, keys));
        if does.is_none() && !text.is_empty() {
            does = need!(select_type::keypress(s, list, text, keys));
        }
        if matches!(does, Some(Does::Fires(fires)) if fires != Fires::Nothing) {
            goes_to(s, list);
        }
    }
    Next::Return(Value::UNDEFINED)
}

/// The option that a pointer over this element of the picker is on, if it may be chosen.
fn option(states: States<'_>, over: Ref<Node>) -> Option<Ref<Node>> {
    let around = std::iter::successors(Some(over), |r| states.parent(*r));
    let found = { around }
        .find(|r| states.mem.get(*r).is_a(Kind::Element) && states.is_one(*r, &["option"]));
    found.filter(|r| !states.is_disabled(*r))
}

/// `highlightOption_`: the pointer goes over this element of the picker.
fn hovers(interpreter: &Interpreter<'_>, mem: &mut Mem, over: Ref<Node>) {
    let store = interpreter.store;
    let states = States { store, mem };
    let found = option(states, over).filter(|r| !states.is_selected(*r));
    if let Some((option, list)) = found.and_then(|r| Some((r, states.select_of(r)?))) {
        control::select(store, mem, list, &[option]);
    }
}

/// `handleMouseUp_`: the button went up over it.
fn releases(interpreter: &mut Interpreter<'_>, mem: &mut Mem, over: Ref<Node>) {
    let states = States {
        store: interpreter.store,
        mem,
    };
    let found = option(states, over).and_then(|r| states.select_of(r));
    if let Some(list) = found {
        let at = chosen(states_of(interpreter, mem), list);
        ends(interpreter, mem, at, End::Pointer);
    }
}

fn states_of<'a>(interpreter: &Interpreter<'a>, mem: &'a Mem) -> States<'a> {
    States {
        store: interpreter.store,
        mem,
    }
}

/// Which item of the field's list the one is that is selected in the picker's.
fn chosen(states: States<'_>, list: Ref<Node>) -> Option<u32> {
    let options = states.options(list);
    let at = states.selected(list, &options).iter().position(|is| *is)?;
    states.option_value(options[at]).parse().ok()
}

/// `handleKeyDown_`: a key that ends the picker whose realm runs. Whether it did.
fn ends_by(s: &mut Step<'_, '_>, key: &str, is_alt: bool) -> bool {
    let end = match key {
        "Escape" => End::Left,
        "Tab" | "Enter" => End::Key,
        "ArrowDown" | "ArrowUp" if is_alt => End::Left,
        _ => return false,
    };
    let at = list(s).and_then(|list| chosen(states_of(s.interpreter, s.mem), list));
    ends(s.interpreter, s.mem, at.filter(|_| end == End::Key), end);
    true
}

/// `handleChange_`: a key went to another option of the picker's list.
fn goes_to(s: &mut Step<'_, '_>, list: Ref<Node>) {
    let at = chosen(states_of(s.interpreter, s.mem), list);
    if let Some((picker, at)) = open(s.interpreter, s.mem).zip(at) {
        let store = s.interpreter.store;
        let of = s.mem.get(picker).of;
        s.mem.edit(picker).goes_to = Value::number(at.into());
        // MenuListSelectType::DidSetSuggestedOption.
        let states = States { store, mem: s.mem };
        let item = items(states, of).get(at as usize).copied();
        let place = states.options(of).iter().position(|r| Some(*r) == item);
        node::control_mut(s.mem, of).start = place.map_or(0, |at| at as u32 + 1);
        Changes::note(s.mem, of);
    }
}

/// The picker is gone, by the choice of this item of the select's list or without one.
fn ends(interpreter: &mut Interpreter<'_>, mem: &mut Mem, at: Option<u32>, end: End) {
    let Some(picker) = open(interpreter, mem) else {
        return;
    };
    let Picker {
        frame,
        of,
        goes_to,
        number,
        ..
    } = *mem.get(picker);
    let site = window::site(interpreter, mem);
    mem.edit(site).picker = Ref::NONE;
    frames::goes_for_good(interpreter, mem, frame);

    let held = node::control_mut(mem, of);
    held.set(flag::OPEN, false);
    held.start = 0;
    Changes::note(mem, of);
    let at = match end {
        End::Left => goes_to,
        _ => at.map_or(Value::HOLE, |at| Value::number(at.into())),
    };
    let document = mem.get(of).owner();
    frames::within_that_of(interpreter, mem, document, |interpreter, mem| {
        let given = [Value::object(of), at, Value::int(end as i32)];
        happened(interpreter, mem, || Happened::PickerGone(number));
        pointed::set_active(interpreter.store, mem, document, None);
        tasks::queue(interpreter, mem, web(interpreter.store).picker_chose, given);
    });
}

/// SelectOptionByPopup with SetValueAndClosePopup: the select in `A` has the item `B` of its list be selected, by the `End` in `C`, and the page
/// hears of it, and then of a click, as Chrome 159 has it.
pub fn chose(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    /// The first of the stages behind the choice, one for each event.
    const CLICKS: i32 = 1;
    let select = s.object(A);
    let store = s.interpreter.store;
    let end = s.at(C).as_int().expect("a number");
    if s.stage() == 0 {
        let states = States { store, mem: s.mem };
        let at = s.at(B).as_number().map(|at| at as usize);
        let option = at.and_then(|at| items(states, select).get(at).copied());
        let option = option.filter(|r| states.select_of(*r) == Some(select));
        let Some(option) = option.filter(|r| !states.is_selected(*r)) else {
            return s.to(CLICKS);
        };
        control::select(store, s.mem, select, &[option]);
        let given = [Value::object(select), Value::TRUE];
        return s.run(web(store).choice_tells, given, GOT, CLICKS);
    }
    let stage = s.stage();
    let kinds: &[(&str, Home)] = match end {
        _ if end == End::Left as i32 => &[],
        _ if end == End::Pointer as i32 => &[
            ("pointerup", Home::PointerEvent),
            ("mouseup", Home::MouseEvent),
            ("click", Home::PointerEvent),
        ],
        _ => &[("click", Home::PointerEvent)],
    };
    let Some((kind, home)) = kinds.get((stage - CLICKS) as usize) else {
        return Next::Return(Value::UNDEFINED);
    };
    let corner = need!(view::rect_of(s, select)).unwrap_or_default();
    let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
    // The pointer of the first is the mouse, and that of the click is none.
    let is_up = *kind == "pointerup";
    let place = [corner[0], corner[1]].map(|at| Value::number(if is_up { at } else { at.floor() }));
    let mut given = vec![
        ("view", Value::object(global)),
        ("clientX", place[0]),
        ("clientY", place[1]),
    ];
    if *home == Home::PointerEvent {
        given.push(("button", Value::int(-1)));
    }
    if is_up {
        given.push(("pointerId", Value::int(1)));
        given.push(("pointerType", Value::name(store.name("mouse").0)));
        given.push(("isPrimary", Value::TRUE));
    }
    let flags = event::flag::BUBBLES | event::flag::CANCELABLE | event::flag::COMPOSED;
    let event = event::create(s.interpreter, s.mem, *home, kind, flags, &given);
    let given = [
        Value::object(event),
        Value::object(select),
        Value::int(OUTSIDE),
    ];
    s.run(web(store).dispatch, given, GOT, stage + 1)
}
