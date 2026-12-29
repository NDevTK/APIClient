//! HTML §4.10.5.4 "show the picker, if applicable": the list of a drop-down box, as Blink's InternalPopupMenu has it with its list_picker.js,
//! a document of its own in a window that no script knows. Who runs the page shows its picture above all documents.
//!
//! The document has a list box with the options, and what a person does to that is what `select_type` does. What is another here: the pointer
//! selects as it goes, a release chooses, and the keys go to it while it is open, wherever the focus is.
//!
//! Residual. Not covered: a select of several that drops down, whose list is a part of the page in Chrome 159, as `appearance: base-select` has it. The
//! next diff builds: `::picker(select)`, which both have. Absence shows as: such a select without a list.

mod choices;
mod colours;
mod dates;
mod slides;
pub mod suggestions;
pub use self::choices::Choices;
pub use self::colours::Colours;
pub use self::dates::Dates;
pub use self::slides::Slides;
pub use self::suggestions::Suggested;

use self::colours::Has;
use self::dates::Given;
use self::suggestions::Takes;
use crate::editing::frame_selection;
use crate::frames::{self, Frame};
use crate::member::web;
use crate::select_type::{self, Does, Fires};
use crate::state::States;
use crate::target::OUTSIDE;
use crate::tree::is_connected;
use crate::visit::{Act, Happened, Keys, Pointer, Window, happened};
use crate::{
    boxes, computed, control, document, event, fonts, loading, page_focus, rendering, scroll_bar,
    tasks, tree, typing, view, window,
};
use renderer_css::block::Of;
use renderer_css::properties::Property;
use renderer_dom::control::flag;
use renderer_dom::node::{self, Changes, Node};
use renderer_dom::{Kind, QName, Tree, focus, pointed};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::{Home, global};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Early, Machine, Next, OWN, Step};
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
        /// A list goes by the change of its select's document of this number: see `renews`.
        seen: u32,
        /// How the list and the options in it are written, and where its select stood by then.
        styles: Value,
        items: Value,
        /// Which item was selected as it opened, or a hole.
        first: Value,
        area: [f64; 4],
        /// 1 where the window is to be fitted once more, at the same size too.
        moves: u32,
        /// How many faces of the page's own were there.
        faces: u32,
        /// How that of a date or of a colour stands, or neither for a list. With it the value that its field had, and where the pointer was in it
        /// last.
        dates: Ref<Dates>,
        colours: Ref<Colours>,
        suggested: Ref<Suggested>,
        choices: Ref<Choices>,
        /// How large the window was asked to be.
        size: [u32; 2],
        before: Value,
        at: [f64; 2],
    }
}

/// What came of an act in a picker that is no list.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Then {
    Nothing,
    /// It looks another way.
    Draws,
    /// The control has this value, and the picker goes on, or ends with it.
    Sets(String),
    Takes(String),
    Closes,
    /// The same picker shows something else, of another size.
    Resizes,
    /// The picker that the control has without its suggestions takes their place.
    Others,
    /// It is an act in a field, which does with it what one in a page does.
    Passes,
}

/// A picker that is no list, in its record.
#[derive(Clone, Copy)]
enum Panel {
    Dates(Ref<Dates>),
    Colours(Ref<Colours>),
    Suggested(Ref<Suggested>),
    Choices(Ref<Choices>),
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

/// LISTBOX_SELECT_BORDER.
const BORDER: f64 = 1.0;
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

/// The document whose fonts that of the window has whose realm runs, where that is a list.
pub fn lender(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Ref<Node>> {
    let picker = open(interpreter, mem).filter(|_| is_own(interpreter, mem))?;
    let Picker { styles, of, .. } = *mem.get(picker);
    (styles != Value::HOLE).then(|| mem.get(of).owner())
}

/// The navigable of the one that is open.
pub fn frame(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Ref<Frame>> {
    open(interpreter, mem).map(|picker| mem.get(picker).frame)
}

/// The navigable that has the keys while a picker is open, but for suggestions, whose field has them.
pub fn has_keys(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Ref<Frame>> {
    let picker = open(interpreter, mem).map(|picker| mem.get(picker))?;
    picker.suggested.is_none().then_some(picker.frame)
}

/// That of the picker in the window of this number, or none where it is gone.
pub fn find(interpreter: &Interpreter<'_>, mem: &Mem, window: u32) -> Option<Ref<Frame>> {
    frame(interpreter, mem).filter(|frame| mem.get(*frame).number == window)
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

/// What of the field is seen, in pixels of the screen and in the window of the outermost of the documents around it that this renderer has,
/// with the root of that.
fn place(s: &mut Step<'_, '_>, field: Ref<Node>) -> Early<Option<([f64; 4], Ref<Node>)>> {
    let mut at = field;
    let mut area: Option<[f64; 4]> = None;
    loop {
        let document = s.mem.get(at).owner();
        let seen = frames::step_in(s, document, |s| {
            let zoom = window::sizes(s.interpreter, s.mem).zoom;
            let own = area.map(|area| area.map(|side| side / zoom));
            let seen = view::part_seen(s, at, own)?;
            Ok(seen.map(|seen| seen.map(|side| side * zoom)))
        })?;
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

fn is_colour(states: States<'_>, field: Ref<Node>) -> bool {
    states.is_input(field, &["color"])
}

/// Whether the field may have a picker now.
fn may_have(states: States<'_>, field: Ref<Node>) -> bool {
    let is_one = states.temporal(field).is_some() && states.is_written(field);
    is_one
        || drops_down(states, field)
        || suggestions::has(states, field)
        || is_colour(states, field) && !states.is_disabled(field)
}

/// The machine that opens the picker of the field in `A`. `B`: whether the first of its suggestions is selected.
pub fn opens(s: &mut Step<'_, '_>) -> Next {
    let select = s.object(A);
    let is_one = may_have(states_of(s.interpreter, s.mem), select);
    if !is_one || open(s.interpreter, s.mem).is_some() {
        return Next::Return(Value::UNDEFINED);
    }
    let Some((area, _)) = need!(place(s, select)) else {
        return Next::Return(Value::UNDEFINED);
    };
    let is_dark = need!(view::asked(s, select, |view| view.style(select).is_dark));
    let is_dark = is_dark.unwrap_or(false);
    let states = states_of(s.interpreter, s.mem);
    let (is_date, is_colour) = (states.temporal(select).is_some(), is_colour(states, select));
    let (mut dates, mut colours, mut suggested) = (Ref::NONE, Ref::NONE, Ref::NONE);
    let mut choices = Ref::NONE;
    let mut list = [Value::HOLE; 2];
    let mut first = Value::HOLE;
    let kind = states.temporal(select);
    let choosable = kind.map_or(Vec::new(), |kind| choices::of(states, select, kind));
    let markup = if !choosable.is_empty() {
        let all = choices::cells(s.mem, &choosable);
        choices = s.mem.make::<Choices>(0).0;
        let wide = (area[2] - area[0]).round() as u32;
        s.mem.edit(choices).begins(all, wide);
        let markup = s.mem.get(choices).markup(s.interpreter.store, s.mem);
        framed(is_dark, &format!("{}{}", dates::SHEET, choices::SHEET)) + &markup
    } else if is_date {
        dates = dated(s, select);
        framed(is_dark, dates::SHEET)
    } else if is_colour {
        colours = coloured(s, select);
        framed(false, colours::SHEET)
    } else if suggestions::has(states, select) {
        let all = suggestions::of(states, select);
        if all.is_empty() {
            return Next::Return(Value::UNDEFINED);
        }
        let all = suggestions::cells(s.mem, all);
        let is_first = s.at(B) == Value::TRUE;
        suggested = s.mem.make::<Suggested>(0).0;
        s.mem.edit(suggested).shows(all, is_first);
        s.mem.edit(suggested).wide = (area[2] - area[0]).ceil() as u32;
        let markup = s.mem.get(suggested).markup(s.interpreter.store, s.mem);
        framed(false, suggestions::SHEET) + &markup
    } else {
        let written = Written::of(s, select).done();
        list = [&written.styles, &written.items].map(|of| text::of_str(s.mem, of));
        first = written
            .first
            .map_or(Value::HOLE, |at| Value::number(at as f64));
        written.whole(is_dark)
    };
    let before = control::value(s.interpreter.store, s.mem, select);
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
    (new.dates, new.colours, new.suggested) = (dates, colours, suggested);
    new.choices = choices;
    (new.before, new.at) = (before, [-1.0; 2]);
    ([new.styles, new.items], new.first, new.area) = (list, first, area);
    s.mem.edit(site).picker = picker;
    // In Chrome 159 `:open` is not about suggestions.
    if suggested.is_none() {
        node::control_mut(s.mem, select).set(flag::OPEN, true);
        Changes::note(s.mem, select);
    }
    let (seen, faces) = (
        Changes::count(s.mem, document),
        fonts::faces_there(s.mem, document),
    );
    let new = s.mem.edit(picker);
    (new.seen, new.faces) = (seen, faces);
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

/// The document of a picker that is no list but for what is in the body: see `draws`.
fn framed(is_dark: bool, sheet: &str) -> String {
    let scheme = if is_dark { "dark" } else { "light" };
    format!(
        "<!doctype html><html class={scheme}><meta name=\"color-scheme\" content=\"only {scheme}\"><style>{sheet}</style><body>"
    )
}

/// The picker of a colour as it begins.
fn coloured(s: &mut Step<'_, '_>, field: Ref<Node>) -> Ref<Colours> {
    let states = states_of(s.interpreter, s.mem);
    let number = |of: &str| i32::from_str_radix(of.strip_prefix('#')?, 16).ok();
    let value = states.input_value(field);
    let value = number(&value).expect("the value of a field of a colour is one");
    let swatches = states.has(field, "list").then(|| suggested(states, field));
    let swatches = swatches.map(|all| match all.is_empty() {
        true => colours::PALETTE.to_vec(),
        false => all,
    });
    let colours = s.mem.make::<Colours>(0).0;
    s.mem.edit(colours).begins(value, s.work);
    if let Some(all) = swatches {
        let all = all.into_iter().map(Value::int);
        let all = List::default().extend(s.mem, all);
        s.mem.edit(colours).lists(all);
    }
    colours
}

/// ColorInputType::Suggestions: the options of its `datalist` that are written as its value is.
fn suggested(states: States<'_>, field: Ref<Node>) -> Vec<i32> {
    const MOST: usize = 1000;
    let Some(list) = states.suggestions(field) else {
        return Vec::new();
    };
    let options = states
        .tree(list)
        .skip(1)
        .filter(|r| states.mem.get(*r).is_a(Kind::Element) && states.is_one(*r, &["option"]));
    let options = options.filter(|r| !states.is_disabled(*r));
    let colours = options.filter_map(|r| {
        let value = states.option_value(r);
        let digits = value.strip_prefix('#').filter(|of| of.len() == 6)?;
        let is_one = digits.bytes().all(|b| b.is_ascii_hexdigit());
        is_one
            .then(|| i32::from_str_radix(digits, 16).ok())
            .flatten()
    });
    colours.take(MOST).collect()
}

/// The picker of a date as it begins.
fn dated(s: &mut Step<'_, '_>, field: Ref<Node>) -> Ref<Dates> {
    let now = tasks::local(s.interpreter, s.mem);
    let states = states_of(s.interpreter, s.mem);
    let kind = states.temporal(field).expect("a control for a date");
    let value = states.input_value(field);
    let [has_seconds, has_millis] = states.has_parts_of_minute(field);
    let given = Given {
        kind,
        value: &value,
        ends: ["min", "max"].map(|name| states.text(field, name)),
        step: states.step(field),
        has_seconds,
        has_millis,
        field: states.field_with_focus(field),
        now,
    };
    let (dates, slides) = (s.mem.make::<Dates>(0).0, s.mem.make::<Slides>(0).0);
    let new = s.mem.edit(dates);
    new.slides = slides;
    new.begins(&given);
    dates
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

/// That done: how the list box looks, the markup of what is in it, and which item is selected, with where its markup says so.
struct Done {
    styles: String,
    items: String,
    first: Option<usize>,
    selected: Option<usize>,
}

impl Done {
    fn whole(&self, is_dark: bool) -> String {
        let scheme = if is_dark { "dark" } else { "light" };
        let (before, after) = self.items.split_at(self.selected.unwrap_or(0));
        let selected = self.selected.map_or("", |_| " selected");
        let styles = escaped(&self.styles);
        format!(
            "<!doctype html><meta name=\"color-scheme\" content=\"only {scheme}\"><style>{SHEET}</style><select size=\"20\" style=\"{styles}\">{before}{selected}{after}</select>"
        )
    }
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
    fn done(mut self) -> Done {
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
        let mut styles = String::new();
        for (name, value) in STYLES.iter().zip(&base) {
            styles += &format!("{name}: {value};");
        }
        let (mut first, mut selected) = (None, None);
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
                    let head = format!("<option value=\"{at}\"{is_off}");
                    if chosen == Some(*r) {
                        (first, selected) = (Some(at), Some(self.out.len() + head.len()));
                    }
                    format!(
                        "{head} style=\"{start}; {}\">{}</option>",
                        escaped(&own),
                        escaped(&label),
                    )
                }
            };
            if is_group {
                group = Some((*r, self.styles(*r)));
            }
        }
        Done {
            styles,
            items: self.out,
            first,
            selected,
        }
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

/// What a scroll bar takes, in pixels of the screen.
fn bar(s: &Step<'_, '_>) -> f64 {
    let scale = window::sizes(s.interpreter, s.mem).scale;
    renderer_layout::style::bar_width(renderer_layout::style::BAR, scale).pixels()
}

/// `fixWindowSize_`: the picker says how large it wants to be, once its document is parsed. `A`: how wide its field is on the screen.
pub fn fits(s: &mut Step<'_, '_>) -> Next {
    let picker = open(s.interpreter, s.mem).filter(|_| is_own(s.interpreter, s.mem));
    if let (Some(picker), Some(panel)) = (picker, panel(s)) {
        let is_loose = matches!(panel, Panel::Suggested(_));
        let size = need!(fitting(s, panel));
        let bar = if is_loose { bar(s) as u32 } else { 0 };
        need!(wants(s, picker, size, (bar, false, is_loose)));
        return Next::Return(Value::UNDEFINED);
    }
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
    let Some(Some(([_, _, width, most], content, scrolls))) = found else {
        ends(s.interpreter, s.mem, None, End::Left);
        return Next::Return(Value::UNDEFINED);
    };
    let is_empty = States { store, mem: s.mem }.options(list).is_empty();
    let whole = if is_empty {
        EMPTY
    } else {
        content + 2.0 * BORDER
    };
    let zoom = window::sizes(s.interpreter, s.mem).zoom;
    let bar = bar(s);
    let mut width = if scrolls { width - bar / zoom } else { width };
    let (mut height, mut beside) = (whole, bar);
    if height > most {
        (height, width, beside) = (most, width + bar / zoom, 0.0);
    }
    let width = width.max(s.number(A) / zoom);
    let is_rtl = need!(view::asked(s, list, |view| {
        renderer_layout::style::word(&view.style(list), "direction") == "rtl"
    }));
    let whole = |side: f64| (side * zoom).ceil().max(1.0) as u32;
    let (size, bar) = ([whole(width), whole(height)], beside as u32);
    let of = s.mem.edit(picker);
    if std::mem::take(&mut of.moves) == 0 && of.size == size {
        // The window stands as it did.
        fills(s, picker, list);
        return Next::Return(Value::UNDEFINED);
    }
    need!(wants(
        s,
        picker,
        size,
        (bar, is_rtl.unwrap_or(false), false)
    ));
    Next::Return(Value::UNDEFINED)
}

/// How large the window of a picker that is no list is to be on the screen: for suggestions as the element that all of them are in with the border around it,
/// and no narrower than their field.
fn fitting(s: &mut Step<'_, '_>, panel: Panel) -> Early<[u32; 2]> {
    let zoom = window::sizes(s.interpreter, s.mem).zoom;
    let of = |size: [u32; 2]| size.map(|side| (f64::from(side) * zoom).ceil() as u32);
    match panel {
        Panel::Dates(r) => return Ok(of(s.mem.get(r).size())),
        Panel::Colours(r) => return Ok(of(s.mem.get(r).size())),
        Panel::Suggested(_) | Panel::Choices(_) => {}
    }
    let document = window::document(s.interpreter, s.mem);
    let all = by_id(states_of(s.interpreter, s.mem), document, "all");
    let all = all.expect("the markup has it");
    let [_, _, width, height] = view::rect_of(s, all)?.unwrap_or_default();
    // The border of the first is around the list, and that of the others is the list's.
    let (border, least) = match panel {
        Panel::Suggested(r) => (2.0 * BORDER, s.mem.get(r).wide),
        Panel::Choices(r) => (0.0, s.mem.get(r).wide),
        Panel::Dates(_) | Panel::Colours(_) => unreachable!("they are done"),
    };
    // A list that scrolls has its bar beside what is as wide as the field.
    let bar = match panel {
        Panel::Choices(r) if s.mem.get(r).is_long() => bar(s) as u32,
        _ => 0,
    };
    let [width, height] = [width, height].map(|side| ((side + border) * zoom).ceil() as u32);
    Ok([width.max(least + bar), height])
}

/// Asks who runs the page for a window of this size by the field. `bar`: how much narrower the list is where it is not cut.
fn wants(
    s: &mut Step<'_, '_>,
    picker: Ref<Picker>,
    size: [u32; 2],
    (bar, is_rtl, is_loose): (u32, bool, bool),
) -> Early<()> {
    let field = s.mem.get(picker).of;
    let Some((area, root)) = place(s, field)? else {
        ends(s.interpreter, s.mem, None, End::Left);
        return Ok(());
    };
    // Who runs the page takes a window of another size for another picker's, and the one before is none of this one's any more.
    if s.mem.get(picker).size != [0; 2] {
        let site = window::site(s.interpreter, s.mem);
        let site = s.mem.edit(site);
        site.picked += 1;
        let number = site.picked;
        s.mem.edit(picker).number = number;
        let frame = s.mem.get(picker).frame;
        s.mem.edit(frame).number = 0;
    }
    s.mem.edit(picker).size = size;
    let number = s.mem.get(picker).number;
    frames::within_that_of(s.interpreter, s.mem, root, |interpreter, mem| {
        happened(interpreter, mem, || Happened::Picks {
            number,
            field: area.map(|side| side.round().max(0.0) as u32),
            size,
            bar,
            is_rtl,
            is_loose,
        });
    });
    Ok(())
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
    let Picker {
        of,
        is_focused,
        styles,
        seen,
        ..
    } = *mem.get(picker);
    let document = mem.get(of).owner();
    let is_there = is_connected(mem, of)
        && window::showing(mem, document).is_some_and(|window| {
            let frame = mem.get(window).frame;
            frames::is_alive(mem, frame)
                && frames::realm_here(mem, frame) == node::realm_of(mem, document)
        })
        // As in Chrome 159 the one of a colour stays where its field is disabled by then.
        && (may_have(states_of(interpreter, mem), of) || is_colour(states_of(interpreter, mem), of));
    let has_focus = || {
        focus::focused(mem, document) == Some(of)
            && page_focus::focused(interpreter, mem).is_some_and(|frame| {
                window::showing(mem, document).is_some_and(|window| mem.get(window).frame == frame)
            })
    };
    if !is_there || is_focused != 0 && !has_focus() {
        return ends(interpreter, mem, None, End::Left);
    }
    let count = Changes::count(mem, document);
    if styles == Value::HOLE || seen == count {
        return;
    }
    frames::within_that_of(interpreter, mem, document, |interpreter, mem| {
        // Its styles are as the last frame had them, so that nothing is asked of them before the page is through.
        if rendering::has_seen(interpreter, mem, count) {
            mem.edit(picker).seen = count;
            tasks::queue(interpreter, mem, web(interpreter.store).picker_renews, []);
        }
    });
}

/// The list box is as large as the window.
fn fills(s: &mut Step<'_, '_>, picker: Ref<Picker>, list: Ref<Node>) {
    let [width, height] = window::sizes(s.interpreter, s.mem).viewport();
    let sides = format!("width: {width}px; height: {height}px;");
    dresses_list(s, picker, list, &sides);
}

/// It looks as the select has it, and has these sides.
fn dresses_list(s: &mut Step<'_, '_>, picker: Ref<Picker>, list: Ref<Node>, sides: &str) {
    let store = s.interpreter.store;
    let own = text::whole(store, s.mem, s.mem.get(picker).styles);
    let new = text::of_str(s.mem, &format!("{own} {sides}"));
    let name = QName::plain(store.name("style"));
    crate::element::change_of(s.interpreter, s.mem, list, name, Some(new));
}

/// InternalPopupMenu::Update: the select or what is in it changed while its list is open, which is written again where that is seen in it.
pub fn renews(s: &mut Step<'_, '_>) -> Next {
    let Some(picker) = open(s.interpreter, s.mem) else {
        return Next::Return(Value::UNDEFINED);
    };
    let Picker {
        of: select, frame, ..
    } = *s.mem.get(picker);
    if !drops_down(states_of(s.interpreter, s.mem), select) {
        return Next::Return(Value::UNDEFINED);
    }
    let Some((area, _)) = need!(place(s, select)) else {
        ends(s.interpreter, s.mem, None, End::Left);
        return Next::Return(Value::UNDEFINED);
    };
    let new = Written::of(s, select).done();
    s.work.charge(new.items.len() as u64 / 16);
    let store = s.interpreter.store;
    let faces = fonts::faces_there(s.mem, s.mem.get(select).owner());
    if std::mem::replace(&mut s.mem.edit(picker).faces, faces) != faces {
        frames::inside(s.interpreter, s.mem, frame, |interpreter, mem| {
            let document = window::document(interpreter, mem);
            Changes::note(mem, document);
        });
    }
    let was = s.mem.get(picker);
    let is_same = |was, new: &str| text::whole(store, s.mem, was).to_string() == new;
    let is_moved = was.area != area;
    if !is_moved && is_same(was.styles, &new.styles) && is_same(was.items, &new.items) {
        return Next::Return(Value::UNDEFINED);
    }
    let [styles, items] = [&new.styles, &new.items].map(|of| text::of_str(s.mem, of));
    let of = s.mem.edit(picker);
    (of.styles, of.items, of.area) = (styles, items, area);
    of.moves |= u32::from(is_moved);
    let width = Value::number(area[2] - area[0]);
    frames::inside(s.interpreter, s.mem, frame, |interpreter, mem| {
        tasks::queue(
            interpreter,
            mem,
            web(interpreter.store).picker_renewed,
            [width],
        );
    });
    Next::Return(Value::UNDEFINED)
}

/// `update_` of list_picker.js: the list of the picker whose realm runs has the options that the picker says, stays where it is scrolled to, and has the
/// option selected that is under the pointer where that chose the last, or the one of the same place. `A`: how wide the field is.
pub fn renewed(s: &mut Step<'_, '_>) -> Next {
    const WAS: usize = OWN;
    const COUNT: usize = OWN + 1;
    const SCROLLED: usize = OWN + 2;
    const GOT: usize = OWN + 3;
    const FILLED: i32 = 1;
    const CHOSEN: i32 = 2;
    const PARSED: i32 = 3;
    let picker = open(s.interpreter, s.mem).filter(|_| is_own(s.interpreter, s.mem));
    let Some((picker, list)) = picker.zip(list(s)) else {
        return Next::Return(Value::UNDEFINED);
    };
    let store = s.interpreter.store;
    let count = |mem: &Mem| {
        let kids = node::children(mem, list);
        kids.filter(|r| mem.get(*r).is_a(Kind::Element)).count() as f64
    };
    if s.stage() == 0 {
        let port = need!(view::asked(s, list, |view| view.scroller(list)));
        let at = port.flatten().map_or(0.0, |port| port.at[1].pixels());
        let was = chosen(states_of(s.interpreter, s.mem), list);
        s.set(WAS, was.map_or(Value::HOLE, |at| Value::number(at.into())));
        let count = count(s.mem);
        s.set(COUNT, Value::number(count));
        s.set(SCROLLED, Value::number(at));
        match s.mem.get(picker).is_ready {
            0 => dresses_list(s, picker, list, ""),
            _ => fills(s, picker, list),
        }
        let items = text::whole(store, s.mem, s.mem.get(picker).items).to_string();
        s.work.charge(items.len() as u64 / 16);
        return written(s, list, &items, (GOT, PARSED));
    }
    if s.stage() == PARSED {
        let new = s.object(GOT);
        return tree::fill(s, new, list, GOT, FILLED);
    }
    if s.stage() == CHOSEN {
        let to = s.at(SCROLLED).as_number();
        need!(view::scroll_on(s, list, |_| [None, to]));
        let is_longer = s.at(COUNT).as_number() != Some(count(s.mem));
        let Picker {
            moves, is_ready, ..
        } = *s.mem.get(picker);
        if moves != 0 || is_longer {
            // `fixWindowSize_` leaves it as wide as it was.
            let [width, _] = window::sizes(s.interpreter, s.mem).viewport();
            let sides = match is_ready {
                0 => String::new(),
                _ => format!("width: {width}px;"),
            };
            dresses_list(s, picker, list, &sides);
            let width = s.at(A);
            return s.run_last(web(store).picker_fits, [width]);
        }
        let document = window::document(s.interpreter, s.mem);
        Changes::note(s.mem, document);
        return Next::Return(Value::UNDEFINED);
    }
    let at = s.mem.get(picker).at;
    let over = match at == [-1.0; 2] {
        true => None,
        false => need!(view::on_top(s, at)).map(|top| top.element),
    };
    let states = states_of(s.interpreter, s.mem);
    let of = |at: Value| {
        let at = at.as_number()?.to_string();
        let mut all = states.options(list).into_iter();
        all.find(|r| states.option_value(*r) == at)
    };
    let first = of(s.mem.get(picker).first);
    let new = over.and_then(|over| option(states, over));
    let new = new.or_else(|| of(s.at(WAS)));
    // The keys go on from the first where no other is there.
    for chosen in [first, new] {
        control::select(store, s.mem, list, chosen.as_slice());
        if let Some(chosen) = chosen {
            select_type::is_chosen(s.interpreter, s.mem, chosen, true);
        }
    }
    s.to(CHOSEN)
}

/// The list box fills the window, has the focus and shows the option that is selected.
pub fn shows_chosen(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const READY: i32 = 2;
    if panel(s).is_some() {
        return s.run_last(web(s.interpreter.store).picker_draws, []);
    }
    let Some(list) = list(s).filter(|_| is_own(s.interpreter, s.mem)) else {
        return Next::Return(Value::UNDEFINED);
    };
    let store = s.interpreter.store;
    let picker = open(s.interpreter, s.mem).expect("its window is there");
    match s.stage() {
        0 => {
            fills(s, picker, list);
            let sizes = window::sizes(s.interpreter, s.mem);
            let Picker { is_ready, size, .. } = *s.mem.get(picker);
            // One that was seen before stays where the person has it, but where the screen cuts it: `handleWindowResize_`.
            if is_ready != 0 && sizes.view[1] >= size[1] {
                return s.to(READY);
            }
            let document = window::document(s.interpreter, s.mem);
            focus::set(s.mem, document, list, false);
            s.run(web(store).picker_chosen, [Value::object(list)], GOT, READY)
        }
        _ => {
            s.mem.edit(picker).is_ready = 1;
            let document = window::document(s.interpreter, s.mem);
            Changes::note(s.mem, document);
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// `scrollIntoView(false)` of the option that is selected in the list `A`, or of `A` itself where that is a suggestion.
pub fn brings_chosen(s: &mut Step<'_, '_>) -> Next {
    let list = s.object(A);
    if panel(s).is_some() {
        return view::bring(s, list, "instant", ["nearest"; 2], true);
    }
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
    if need!(on_bar(s, act)) {
        return Next::Return(Value::UNDEFINED);
    }
    if let Some(panel) = panel(s) {
        return points_at(s, panel, act);
    }
    let over = match act.act {
        Act::Move | Act::Release(0, _) => need!(view::on_top(s, act.at)),
        _ => None,
    };
    if act.act == Act::Move {
        let picker = open(s.interpreter, s.mem).expect("its window is there");
        s.mem.edit(picker).at = act.at;
    }
    if let Some(over) = over.filter(|top| top.bar.is_none()).map(|top| top.element) {
        match act.act {
            Act::Move => hovers(s.interpreter, s.mem, over),
            _ => releases(s.interpreter, s.mem, over),
        }
    }
    Next::Return(Value::UNDEFINED)
}

/// Whether an act is on a scroll bar of the picker, which has the pointer from a press on it until the release.
fn on_bar(s: &mut Step<'_, '_>, act: &Pointer) -> Early<bool> {
    let document = window::document(s.interpreter, s.mem);
    if let Some(slide) = pointed::held(s.mem, document) {
        match act.act {
            Act::Move => scroll_bar::moves(s, slide, act.at)?,
            Act::Release(..) => scroll_bar::lets_go(s)?,
            _ => {}
        }
        return Ok(true);
    }
    if !matches!(act.act, Act::Press(0, _)) {
        return Ok(false);
    }
    let Some(bar) = view::on_top(s, act.at)?.and_then(|top| top.bar) else {
        return Ok(false);
    };
    scroll_bar::presses(s, bar, act.at)?;
    Ok(true)
}

/// A key in the picker whose realm runs, which types this. The page hears of none.
pub fn types(s: &mut Step<'_, '_>, (key, text): (&str, &str), keys: Keys) -> Next {
    if let Some(panel) = panel(s) {
        let document = window::document(s.interpreter, s.mem);
        focus::set_pointed(s.mem, document, false);
        let does = match panel {
            Panel::Dates(r) => slides_by(s, r, |s| s.mem.edit(r).key(key, keys)),
            Panel::Colours(r) => s.mem.edit(r).key(key, keys, s.work),
            Panel::Suggested(_) => Then::Nothing,
            Panel::Choices(r) => {
                if matches!(key, "PageUp" | "PageDown") {
                    return turns(s, r, key == "PageDown");
                }
                match key {
                    "Enter" => s.mem.get(r).takes(s.mem, s.interpreter.store),
                    _ => s.mem.edit(r).key(key, keys),
                }
            }
        };
        return happens(s, does, web(s.interpreter.store).types);
    }
    if let Some(list) = list(s).filter(|_| !ends_by(s, key, keys.alt)) {
        let picker = open(s.interpreter, s.mem).expect("its window is there");
        s.mem.edit(picker).at = [-1.0; 2];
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
fn hovers(interpreter: &mut Interpreter<'_>, mem: &mut Mem, over: Ref<Node>) {
    let store = interpreter.store;
    let states = States { store, mem };
    let found = option(states, over).filter(|r| !states.is_selected(*r));
    if let Some((option, list)) = found.and_then(|r| Some((r, states.select_of(r)?))) {
        control::select(store, mem, list, &[option]);
        select_type::is_chosen(interpreter, mem, option, true);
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

/// Whether an act of the pointer is the picker's whose realm runs, as all are but a turn of the wheel over a list, which scrolls that.
pub fn takes(s: &Step<'_, '_>, act: &Act) -> bool {
    // A list scrolls, and so do the swatches.
    let is_scroll = matches!(act, Act::Wheel(..)) && !matches!(panel(s), Some(Panel::Dates(_)));
    is_own(s.interpreter, s.mem) && !is_scroll && !passes(s)
}

/// Whether the act that the machine of keys or of the pointer has in hand goes on to a field of the picker whose realm runs: `Then::Passes`.
pub fn passes(s: &Step<'_, '_>) -> bool {
    matches!(panel(s), Some(Panel::Colours(r)) if s.mem.get(r).passes != 0)
}

/// How the picker whose realm runs stands, where it is no list.
fn panel(s: &Step<'_, '_>) -> Option<Panel> {
    let picker = open(s.interpreter, s.mem).filter(|_| is_own(s.interpreter, s.mem))?;
    let picker = s.mem.get(picker);
    let dates = picker.dates.some().map(Panel::Dates);
    let colours = picker.colours.some().map(Panel::Colours);
    let suggested = picker.suggested.some().map(Panel::Suggested);
    let choices = picker.choices.some().map(Panel::Choices);
    dates.or(colours).or(suggested).or(choices)
}

/// What of a picker an element is in, by the attribute that its markup gives it.
fn named(s: &Step<'_, '_>, at: Ref<Node>) -> String {
    let states = states_of(s.interpreter, s.mem);
    let mut around = std::iter::successors(Some(at), |r| states.parent(*r));
    let found = around.find_map(|r| {
        let is_element = s.mem.get(r).is_a(Kind::Element);
        is_element.then(|| states.text(r, "data-on")).flatten()
    });
    found.unwrap_or_default()
}

fn points_at(s: &mut Step<'_, '_>, panel: Panel, act: &Pointer) -> Next {
    let document = window::document(s.interpreter, s.mem);
    let store = s.interpreter.store;
    let over = match act.act {
        Act::Leave => None,
        _ => need!(view::on_top(s, act.at)).map(|top| top.element),
    };
    let picker = open(s.interpreter, s.mem).expect("its window is there");
    s.mem.edit(picker).at = act.at;
    pointed::set_over(store, s.mem, document, over);
    let name = over.map_or(String::new(), |over| named(s, over));
    let at = act.at.map(|side| side.floor() as i32);
    if let Act::Press(0, _) = act.act {
        pointed::edit(s.mem, document).pressed = over.unwrap_or(Ref::NONE);
        focus::set_pointed(s.mem, document, true);
    }
    // What was pressed may have been drawn again since: it is the one of the same name.
    let mut clicked = None;
    if let Act::Release(0, _) = act.act {
        let pressed = std::mem::replace(&mut pointed::edit(s.mem, document).pressed, Ref::NONE);
        let is_same = pressed.some().is_some_and(|r| named(s, r) == name);
        clicked = is_same.then_some(&name[..]);
    }
    let does = match (panel, act.act) {
        (Panel::Dates(r), _) => slides_by(s, r, |s| on_dates(s, r, act, (&name, clicked), at)),
        (Panel::Colours(r), Act::Press(0, _)) => s.mem.edit(r).goes_down(&name, at),
        (Panel::Colours(r), Act::Move) => s.mem.edit(r).moves(&name, at),
        (Panel::Colours(r), Act::Release(0, _)) => {
            let swatch = s.mem.get(r).swatch(clicked, s.mem);
            s.mem.edit(r).goes_up(clicked, swatch)
        }
        (Panel::Choices(r), Act::Move | Act::Leave) => {
            let over = u32::try_from(dates::parted(&name).1).ok();
            s.mem.edit(r).moves(over.filter(|over| *over != 0))
        }
        (Panel::Choices(r), Act::Release(0, _)) => {
            let at = dates::parted(clicked.unwrap_or_default()).1;
            match at > 0 {
                true => {
                    s.mem.edit(r).focus = at as u32;
                    s.mem.get(r).takes(s.mem, store)
                }
                false => Then::Nothing,
            }
        }
        (Panel::Suggested(r), Act::Move | Act::Leave) => {
            let over = dates::parted(&name).1.max(0) as u32;
            match std::mem::replace(&mut s.mem.edit(r).selected, over) == over {
                true => Then::Nothing,
                false => Then::Draws,
            }
        }
        (Panel::Suggested(r), Act::Release(0, _)) => {
            s.mem.edit(r).selected = dates::parted(clicked.unwrap_or_default()).1 as u32;
            accepts(s, r);
            Then::Nothing
        }
        _ => Then::Nothing,
    };
    happens(s, does, web(store).points)
}

/// The field has the suggestion that is selected, if one is.
fn accepts(s: &mut Step<'_, '_>, suggested: Ref<Suggested>) {
    let picker = open(s.interpreter, s.mem).expect("it is open");
    let field = s.mem.get(picker).of;
    if let Some(value) = s.mem.get(suggested).value(s.mem) {
        let document = s.mem.get(field).owner();
        frames::within_that_of(s.interpreter, s.mem, document, |interpreter, mem| {
            let given = [Value::object(field), value];
            tasks::queue_of_person(
                interpreter,
                mem,
                web(interpreter.store).picker_suggests,
                given,
            );
        });
    }
}

/// The suggestions that are open: the navigable of their document, their field, and how they stand.
type Offered = (Ref<Frame>, Ref<Node>, Ref<Suggested>);

fn offered(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Offered> {
    let picker = open(interpreter, mem).map(|picker| mem.get(picker))?;
    Some((picker.frame, picker.of, picker.suggested.some()?))
}

/// A key goes down or up in a page. Whether the suggestions of a field take it, and the value of the one that is taken by it before the page
/// hears of it.
pub fn hears(
    s: &mut Step<'_, '_>,
    key: &str,
    keys: Keys,
    is_down: bool,
) -> (bool, Option<[Value; 2]>) {
    let site = window::site(s.interpreter, s.mem);
    if !is_down {
        return (s.mem.get(site).mutes != 0, None);
    }
    let own = offered(s.interpreter, s.mem);
    let takes = own.map_or(Takes::No, |(.., r)| s.mem.edit(r).hears(key, keys));
    let is_taken = !matches!(takes, Takes::No | Takes::Accepts { goes_on: true });
    if (s.mem.get(site).mutes != 0) != is_taken {
        s.mem.edit(site).mutes = is_taken.into();
    }
    let Some((frame, field, r)) = own else {
        return (false, None);
    };
    match takes {
        Takes::No => {}
        Takes::Closes => ends(s.interpreter, s.mem, None, End::Left),
        Takes::Whole => {
            frames::inside(s.interpreter, s.mem, frame, |interpreter, mem| {
                tasks::queue(interpreter, mem, web(interpreter.store).picker_draws, []);
            });
        }
        Takes::Accepts { goes_on: false } => accepts(s, r),
        Takes::Accepts { goes_on: true } => {
            let value = s.mem.get(r).value(s.mem).expect("one is selected");
            return (false, Some([Value::object(field), value]));
        }
    }
    (is_taken, None)
}

/// The machine by which a person who writes in the field in `A` has its suggestions, where it has any that fit. `B`: whether the first is selected.
pub fn offers(s: &mut Step<'_, '_>) -> Next {
    let field = s.object(A);
    let states = states_of(s.interpreter, s.mem);
    if !suggestions::has(states, field) {
        return Next::Return(Value::UNDEFINED);
    }
    let all = suggestions::of(states, field);
    let own = offered(s.interpreter, s.mem).filter(|(_, of, _)| *of == field);
    let Some((frame, _, suggested)) = own.filter(|_| !all.is_empty()) else {
        if own.is_some() {
            ends(s.interpreter, s.mem, None, End::Left);
        }
        let given = [s.at(A), s.at(B)];
        return s.run_last(web(s.interpreter.store).picker_opens, given);
    };
    let all = suggestions::cells(s.mem, all);
    let is_first = s.at(B) == Value::TRUE;
    s.mem.edit(suggested).shows(all, is_first);
    frames::inside(s.interpreter, s.mem, frame, |interpreter, mem| {
        tasks::queue(interpreter, mem, web(interpreter.store).picker_draws, []);
    });
    Next::Return(Value::UNDEFINED)
}

/// WebFormControlElement::SetAutofillValue: the field in `A` has the suggestion in `B`, and the page hears of a key that is none, of `input`, and of
/// `change` where the value is another than the page heard of last.
pub fn suggests(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const HAD_FOCUS: usize = OWN + 1;
    const FOCUSED: i32 = 1;
    const DOWN: i32 = 2;
    const WRITTEN: i32 = 3;
    const CHANGED: i32 = 4;
    const UP: i32 = 5;
    const DONE: i32 = 6;
    let field = s.object(A);
    let document = s.mem.get(field).owner();
    let store = s.interpreter.store;
    let has_focus = focus::focused(s.mem, document) == Some(field);
    match s.stage() {
        0 => {
            ends(s.interpreter, s.mem, None, End::Left);
            s.set(HAD_FOCUS, Value::boolean(has_focus));
            match has_focus {
                true => s.to(FOCUSED),
                false => crate::focus::tell(s, field, "focus", Ref::NONE, GOT, FOCUSED),
            }
        }
        FOCUSED => fires(s, field, "keydown", 0, (GOT, DOWN)),
        DOWN => {
            let value = text::whole(store, s.mem, s.at(B)).to_string();
            let states = states_of(s.interpreter, s.mem);
            let value = suggestions::taken(states, field, &value);
            let old = control::value(store, s.mem, field);
            if focus::before(s.mem, document).is_none() {
                focus::note_before(s.mem, document, Some(old));
            }
            let new = text::of_str(s.mem, &value);
            control::set_value(s.mem, field, new);
            let length = value.encode_utf16().count() as u32;
            frame_selection::choose(s.interpreter, s.mem, field, (length, length), false);
            fires(s, field, "input", event::flag::COMPOSED, (GOT, WRITTEN))
        }
        WRITTEN => {
            let is_changed = typing::is_changed(store, s.mem, document, field);
            focus::note_before(s.mem, document, None);
            match is_changed {
                true => fires(s, field, "change", 0, (GOT, CHANGED)),
                false => s.to(CHANGED),
            }
        }
        CHANGED => fires(s, field, "keyup", 0, (GOT, UP)),
        UP if s.at(HAD_FOCUS) == Value::FALSE => {
            crate::focus::tell(s, field, "blur", Ref::NONE, GOT, DONE)
        }
        _ => Next::Return(Value::UNDEFINED),
    }
}

/// What an act of the pointer does in a calendar. `over`: the name of what it is on, and of what it clicked. `at`: where it is.
fn on_dates(
    s: &mut Step<'_, '_>,
    r: Ref<Dates>,
    act: &Pointer,
    (over, clicked): (&str, Option<&str>),
    at: [i32; 2],
) -> Then {
    let now = tasks::time(s.interpreter, s.mem);
    let dates = s.mem.edit(r);
    let slides = dates.slides;
    let (down, high) = (at[1] - dates.top_of_bar(), dates.height_of_years());
    match act.act {
        Act::Press(0, _) if over == "bar" => {
            s.mem.edit(slides).pulls(down, high, now);
            Then::Draws
        }
        Act::Press(0, _) => {
            let does = dates.goes_down(over);
            if let Some(by) = dates::way(over) {
                s.mem.edit(slides).holds(by, now);
            }
            does
        }
        Act::Move if s.mem.get(slides).is_pulled() => {
            s.mem.edit(slides).pulls(down, high, now);
            Then::Draws
        }
        Act::Release(0, _) => {
            let was_pulled = s.mem.edit(slides).ends(now);
            match clicked {
                Some(name) if !was_pulled => s.mem.edit(r).clicks(name),
                _ if was_pulled => Then::Draws,
                _ => Then::Nothing,
            }
        }
        Act::Wheel(by, _) => s.mem.edit(r).wheel(over, by[1]),
        _ => Then::Nothing,
    }
}

/// Does this to a calendar, which slides to where it stands by that, and has the task come that goes on with it.
fn slides_by(
    s: &mut Step<'_, '_>,
    r: Ref<Dates>,
    does: impl FnOnce(&mut Step<'_, '_>) -> Then,
) -> Then {
    let (slides, was) = (s.mem.get(r).slides, s.mem.get(r).place());
    let does = does(s);
    let now = tasks::time(s.interpreter, s.mem);
    let dates = s.mem.edit(r);
    let (to, jumps) = (dates.place(), dates.takes_jump());
    slides::follows(s.mem, slides, [was, to], (jumps, now));
    if let Some((number, delay)) = slides::next(s.mem, slides, now) {
        let machine = web(s.interpreter.store).picker_slides;
        let given = [Value::number(number.into())];
        tasks::queue_later(s.interpreter, s.mem, machine, given, delay);
    }
    does
}

/// The next frame of a calendar that slides, or that is pulled or turned on by a button that is down. `A`: the number of the task.
pub fn slides(s: &mut Step<'_, '_>) -> Next {
    let Some(Panel::Dates(r)) = panel(s) else {
        return Next::Return(Value::UNDEFINED);
    };
    let slides = s.mem.get(r).slides;
    let number = s.at(A).as_number().expect("`slides_by` gave it") as u32;
    if !slides::comes(s.mem, slides, number) {
        return Next::Return(Value::UNDEFINED);
    }
    let does = slides_by(s, r, |s| {
        let now = tasks::time(s.interpreter, s.mem);
        let at = s.mem.get(r).place().years;
        let to = s.mem.edit(slides).pulled(at, now);
        if to != at {
            s.mem.edit(r).stands_at(to);
        }
        if let Some(by) = s.mem.edit(slides).turns(now) {
            s.mem.edit(r).turns(by);
        }
        Then::Draws
    });
    happens(s, does, web(s.interpreter.store).points)
}

/// PagePopupController.setValue and closePopup: what an act in a picker that is no list leads to. `machine`: what does the act in a page.
fn happens(s: &mut Step<'_, '_>, does: Then, machine: Machine) -> Next {
    let store = s.interpreter.store;
    let (value, is_over) = match does {
        Then::Nothing => return Next::Return(Value::UNDEFINED),
        Then::Resizes => {
            tasks::queue(
                s.interpreter,
                s.mem,
                web(store).picker_fits,
                [Value::int(0)],
            );
            return Next::Return(Value::UNDEFINED);
        }
        Then::Others => {
            let picker = open(s.interpreter, s.mem).expect("its window is there");
            let field = s.mem.get(picker).of;
            let dates = dated(s, field);
            let [wide, _] = window::sizes(s.interpreter, s.mem).viewport();
            s.mem.edit(dates).is_second(wide);
            let picker = s.mem.edit(picker);
            (picker.dates, picker.choices) = (dates, Ref::NONE);
            tasks::queue(
                s.interpreter,
                s.mem,
                web(store).picker_fits,
                [Value::int(0)],
            );
            return s.run_last(web(store).picker_draws, []);
        }
        Then::Passes => {
            let Some(Panel::Colours(r)) = panel(s) else {
                unreachable!("it has a field");
            };
            s.mem.edit(r).passes = 1;
            tasks::queue(s.interpreter, s.mem, web(store).picker_reads, []);
            let act = s.at(A);
            return s.run_last(machine, [act]);
        }
        Then::Draws => (None, false),
        Then::Sets(value) => (Some(value), false),
        Then::Takes(value) => (Some(value), true),
        Then::Closes => (None, true),
    };
    let picker = open(s.interpreter, s.mem).expect("its window is there");
    let Picker {
        of: field, number, ..
    } = *s.mem.get(picker);
    let document = s.mem.get(field).owner();
    if let Some(value) = value {
        frames::within_that_of(s.interpreter, s.mem, document, |interpreter, mem| {
            let value = text::of_str(mem, &value);
            // It is there as the page hears of its last value.
            let ends = if is_over {
                Value::number(number.into())
            } else {
                Value::HOLE
            };
            let given = [Value::object(field), value, ends];
            tasks::queue_of_person(interpreter, mem, web(interpreter.store).picker_sets, given);
        });
        if is_over {
            return Next::Return(Value::UNDEFINED);
        }
    }
    if is_over {
        ends(s.interpreter, s.mem, None, End::Left);
        return Next::Return(Value::UNDEFINED);
    }
    s.run_last(web(s.interpreter.store).picker_draws, [])
}

/// Behind an act in a field of the picker whose realm runs: what stands there now, and which field has the focus.
pub fn reads(s: &mut Step<'_, '_>) -> Next {
    let Some(Panel::Colours(colours)) = panel(s) else {
        return Next::Return(Value::UNDEFINED);
    };
    s.mem.edit(colours).passes = 0;
    let store = s.interpreter.store;
    let document = window::document(s.interpreter, s.mem);
    let field = focus::focused(s.mem, document);
    let number = field.and_then(|r| named(s, r).strip_prefix("field ")?.parse::<usize>().ok());
    let Some((field, number)) = field.zip(number) else {
        return Next::Return(Value::UNDEFINED);
    };
    let typed = control::value(store, s.mem, field);
    let said = text::whole(store, s.mem, typed).to_string();
    // A press that brings the focus leaves all of it selected.
    if s.mem.get(colours).field() != Some(number) {
        frame_selection::enters(s.interpreter, s.mem, field);
        let all = (0, said.encode_utf16().count() as u32);
        frame_selection::choose(s.interpreter, s.mem, field, all, false);
    }
    let does = s.mem.edit(colours).reads(number, &said, typed, s.work);
    happens(s, does, web(store).types)
}

/// The element of the picker whose document this is that has this `id`.
fn by_id(states: States<'_>, document: Ref<Node>, name: &str) -> Option<Ref<Node>> {
    let mut all = states.tree(document);
    all.find(|r| {
        states.mem.get(*r).is_a(Kind::Element) && states.text(*r, "id").as_deref() == Some(name)
    })
}

/// Has the elements of the picker of a colour be as it stands.
fn dresses(s: &mut Step<'_, '_>, colours: Ref<Colours>, document: Ref<Node>) {
    let store = s.interpreter.store;
    for (id, what) in s.mem.get(colours).changes(store, s.mem) {
        let states = states_of(s.interpreter, s.mem);
        let r = by_id(states, document, &id).expect("its markup has it");
        let (name, new) = match &what {
            Has::Style(new) => ("style", &new[..]),
            Has::Class(new) => ("class", *new),
            Has::Text(new) => {
                if states.input_value(r) != *new {
                    let new = text::of_str(s.mem, new);
                    let was = frame_selection::in_field(store, s.mem, r);
                    control::set_value(s.mem, r, new);
                    frame_selection::forget(s.interpreter, s.mem, r, was);
                }
                continue;
            }
        };
        if states.text(r, name).as_deref() != Some(new) {
            let new = text::of_str(s.mem, new);
            let name = QName::plain(store.name(name));
            crate::element::change_of(s.interpreter, s.mem, r, name, Some(new));
        }
    }
}

/// Has the machine go on at the stage `then` with what this text is as the content of an element of the picker's own document, in the cell `into`.
fn written(
    s: &mut Step<'_, '_>,
    context: Ref<Node>,
    text: &str,
    (into, then): (usize, i32),
) -> Next {
    let text = text::of_str(s.mem, text);
    let context = Value::object(context);
    let given = [context, context, text, Value::UNDEFINED, Value::FALSE];
    s.run(web(s.interpreter.store).parse, given, into, then)
}

/// Has the document of a picker that is no list be what it stands as, with the focus where that says and what is under the pointer known.
/// That of a colour is written once, and its elements are changed.
pub fn draws(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const DRAWN: i32 = 1;
    const LOOKS: i32 = 2;
    const SIZES: i32 = 3;
    const PARSED: i32 = 4;
    let Some(panel) = panel(s) else {
        return Next::Return(Value::UNDEFINED);
    };
    let picker = open(s.interpreter, s.mem).expect("its window is there");
    let document = window::document(s.interpreter, s.mem);
    let store = s.interpreter.store;
    if s.stage() == 0 {
        let Some(body) = document::body(s.mem, document).some() else {
            return Next::Return(Value::UNDEFINED);
        };
        let markup = match panel {
            Panel::Dates(r) => {
                let (of, now) = (s.mem.get(r), tasks::time(s.interpreter, s.mem));
                let slides = s.mem.get(of.slides);
                of.markup(&slides.seen(s.mem, of.place(), of.height_of_years(), now))
            }
            Panel::Colours(r) => {
                let is_there =
                    |name| by_id(states_of(s.interpreter, s.mem), document, name).is_some();
                if is_there(s.mem.get(r).root()) {
                    return s.to(DRAWN);
                }
                s.mem.get(r).markup(s.mem)
            }
            Panel::Suggested(r) => s.mem.get(r).markup(store, s.mem),
            // It is written once, and what has the focus looks so by that.
            Panel::Choices(r) => {
                let all = by_id(states_of(s.interpreter, s.mem), document, "all");
                let class = text::of_str(s.mem, s.mem.get(r).class());
                let name = QName::plain(store.name("class"));
                let all = all.expect("the markup has it");
                crate::element::change_of(s.interpreter, s.mem, all, name, Some(class));
                return s.to(DRAWN);
            }
        };
        s.work.charge(markup.len() as u64 / 16);
        return written(s, body, &markup, (GOT, PARSED));
    }
    if s.stage() == PARSED {
        let new = s.object(GOT);
        let body = document::body(s.mem, document);
        return tree::fill(s, new, body, GOT, DRAWN);
    }
    if s.stage() == SIZES {
        let size = need!(fitting(s, panel));
        if s.mem.get(picker).size != size {
            let bar = bar(s) as u32;
            need!(wants(s, picker, size, (bar, false, true)));
        }
        let all = by_id(states_of(s.interpreter, s.mem), document, "all");
        let class = QName::plain(store.name("class"));
        let all = all.expect("the markup has it");
        crate::element::change_of(s.interpreter, s.mem, all, class, None);
        return s.to(LOOKS);
    }
    if s.stage() == LOOKS {
        let at = s.mem.get(picker).at;
        let over = need!(view::on_top(s, at)).map(|top| top.element);
        pointed::set_over(store, s.mem, document, over);
        s.mem.edit(picker).is_ready = 1;
        Changes::note(s.mem, document);
        return Next::Return(Value::UNDEFINED);
    }
    if let Panel::Suggested(r) = panel {
        let selected = format!("p{}", s.mem.get(r).selected);
        if let Some(r) = by_id(states_of(s.interpreter, s.mem), document, &selected) {
            let given = [Value::object(r)];
            return s.run(web(store).picker_chosen, given, GOT, SIZES);
        }
        return s.to(SIZES);
    }
    let (part, is_field, is_told) = match panel {
        Panel::Dates(r) => (s.mem.get(r).focus, false, false),
        Panel::Colours(r) => {
            dresses(s, r, document);
            let of = s.mem.get(r);
            // Blink's gives all but that button the focus by a script, which shows it.
            (
                of.focus,
                of.field().is_some(),
                of.focus != colours::part::OTHER,
            )
        }
        Panel::Choices(r) => (s.mem.get(r).focus, false, true),
        Panel::Suggested(_) => unreachable!("they have no focus"),
    };
    let found = by_id(
        states_of(s.interpreter, s.mem),
        document,
        &format!("p{part}"),
    );
    // It is to be seen from the first key on, and of a field always.
    let is_seen = is_told || !focus::is_pointed(s.mem, document);
    let is_other = focus::focused(s.mem, document) != found;
    if is_other || is_seen && !focus::is_visible(s.mem, document) {
        focus::set(s.mem, document, found.unwrap_or(Ref::NONE), is_seen);
        if let Some(r) = found.filter(|_| is_field && is_other) {
            let length = states_of(s.interpreter, s.mem).input_value(r).len() as u32;
            frame_selection::enters(s.interpreter, s.mem, r);
            frame_selection::choose(s.interpreter, s.mem, r, (0, length), false);
        }
    }
    if let (Panel::Choices(r), Some(line)) = (panel, found)
        && s.mem.get(r).is_by_key()
    {
        return s.run(web(store).picker_chosen, [Value::object(line)], GOT, LOOKS);
    }
    s.to(LOOKS)
}

/// A key turns the pages of the suggestions of a date.
fn turns(s: &mut Step<'_, '_>, choices: Ref<Choices>, is_on: bool) -> Next {
    let document = window::document(s.interpreter, s.mem);
    let all = by_id(states_of(s.interpreter, s.mem), document, "all").expect("the markup has it");
    let port = need!(view::asked(s, all, |view| view.scroller(all))).flatten();
    if let Some(port) = port {
        let [at, seen] = [port.at[1], port.size[1]].map(|of| of.pixels() / port.own);
        let to = s.mem.edit(choices).turns(is_on, [at, seen]);
        need!(view::scroll_on(s, all, |port| [None, Some(to * port.own)]));
    }
    s.run_last(web(s.interpreter.store).picker_draws, [])
}

/// MultipleFieldsTemporalInputTypeView::PickerIndicatorChooseValue: the control in `A` has the value in `B`, and the page hears `input`.
/// `C`: the number of the picker that ends with it.
pub fn sets(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const TOLD: i32 = 1;
    let (field, value) = (s.object(A), s.at(B));
    if s.stage() == TOLD {
        if let Some(number) = s.at(C).as_number() {
            is_refused(s.interpreter, s.mem, number as u32);
        }
        return Next::Return(Value::UNDEFINED);
    }
    let store = s.interpreter.store;
    let old = control::value(store, s.mem, field);
    // As in Chrome 159 an empty value is another than none, once.
    let had_none = states_of(s.interpreter, s.mem).has_no_value(field);
    if !had_none && text::whole(store, s.mem, old) == text::whole(store, s.mem, value) {
        return s.to(TOLD);
    }
    control::set_value(s.mem, field, value);
    fires(s, field, "input", event::flag::COMPOSED, (GOT, TOLD))
}

/// DidEndChooser: the page hears `change` of the control in `A`, if its value is another than the one in `B`, from before.
pub fn closed(s: &mut Step<'_, '_>) -> Next {
    if s.stage() != 0 {
        return Next::Return(Value::UNDEFINED);
    }
    let field = s.object(A);
    let store = s.interpreter.store;
    let now = control::value(store, s.mem, field);
    if text::whole(store, s.mem, now) == text::whole(store, s.mem, s.at(B)) {
        return Next::Return(Value::UNDEFINED);
    }
    fires(s, field, "change", 0, (OWN, 1))
}

fn fires(
    s: &mut Step<'_, '_>,
    at: Ref<Node>,
    kind: &str,
    flags: u16,
    (into, then): (usize, i32),
) -> Next {
    let flags = flags | event::flag::BUBBLES;
    let event = event::create(s.interpreter, s.mem, Home::Event, kind, flags, &[]);
    let given = [Value::object(event), Value::object(at), Value::int(OUTSIDE)];
    s.run(web(s.interpreter.store).dispatch, given, into, then)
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

/// The picker is gone, by the choice of this item of the select's list or without one. What the page hears of that is a part of what the person
/// did, so it goes before what they do next, as the end of the key that chose it.
fn ends(interpreter: &mut Interpreter<'_>, mem: &mut Mem, at: Option<u32>, end: End) {
    let Some(picker) = open(interpreter, mem) else {
        return;
    };
    let Picker {
        frame,
        of,
        goes_to,
        number,
        dates,
        colours,
        suggested,
        choices,
        before,
        ..
    } = *mem.get(picker);
    let site = window::site(interpreter, mem);
    mem.edit(site).picker = Ref::NONE;
    frames::goes_for_good(interpreter, mem, frame);

    let is_loose = !suggested.is_none();
    if !is_loose {
        let held = node::control_mut(mem, of);
        held.set(flag::OPEN, false);
        held.start = 0;
        Changes::note(mem, of);
    }
    let at = match end {
        End::Left => goes_to,
        _ => at.map_or(Value::HOLE, |at| Value::number(at.into())),
    };
    let document = mem.get(of).owner();
    frames::within_that_of(interpreter, mem, document, |interpreter, mem| {
        let given = [Value::object(of), at, Value::int(end as i32)];
        happened(interpreter, mem, || Happened::PickerGone(number));
        if is_loose {
            return;
        }
        pointed::set_active(interpreter.store, mem, document, None);
        let web = web(interpreter.store);
        if dates.is_none() && colours.is_none() && choices.is_none() {
            tasks::queue_of_person(interpreter, mem, web.picker_chose, given);
        } else {
            tasks::queue_of_person(interpreter, mem, web.picker_closed, [given[0], before]);
        }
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
