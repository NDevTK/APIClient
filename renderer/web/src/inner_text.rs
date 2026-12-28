//! HTML §3.2.7 The innerText and outerText properties.
//!
//! Residual. Not covered: a text that a style adds, a first letter with a transform of its own, and a rest within the walk over the elements
//! once their styles are there. The next diff builds: the walk over the lines that layout made, which has all three. Absence shows as: a
//! `text-transform` of `::first-letter` that the text does not have, and one step as long as the element has nodes.

use crate::editing::frame_selection;
use crate::editing::styled_markup::Flats;
use crate::focus::Rendering;
use crate::given::Given;
use crate::member::{Act, Built, attribute_of_steps};
use crate::select::Answers;
use crate::sheets;
use crate::state::States;
use crate::tree::{self, Mode, is_connected};
use crate::{computed, exception, markup, node as nodes, range, window};
use renderer_content::store::Name;
use renderer_css::style::Style;
use renderer_dom::node::{self, Node};
use renderer_dom::ranges::Point;
use renderer_dom::{Kind, QName, Tree, shadow};
use renderer_heap::{Mem, Ref};
use renderer_js::machine::{B, Early, Next, OWN, Step};
use renderer_js::need;
use renderer_js::store::Store;
use renderer_js::text;
use renderer_layout::style::word;
use renderer_layout::tree::cases::transformed;
use std::sync::Arc;

pub const HTML: &[Built] = &[
    attribute_of_steps("innerText", read, |s| write(s, false)),
    Built {
        name: "outerText",
        does: Act::Steps(0, read),
        sets: Some(Act::Steps(3, |s| write(s, true))),
    },
];

/// The "get the text steps".
pub fn read(s: &mut Step<'_, '_>) -> Next {
    let this = s.object(B);
    let page = window::document(s.interpreter, s.mem);
    if s.mem.get(this).owner() != page || !is_connected(s.mem, this) {
        return nodes::text_content(s);
    }
    let found = need!(rendered(s, this, None));
    match found {
        None => nodes::text_content(s),
        Some(units) => Next::Return(text::of_units(s.mem, &units)),
    }
}

/// Whom the text of a range is for: Blink's TextIteratorBehavior.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum For {
    /// The stringification of a selection.
    Script,
    /// The clipboard: with the words for its pictures and what is written in its fields, and no letter in another case than it was written in.
    Copy,
}

/// What a range that has something in it shows.
pub fn of_range(s: &mut Step<'_, '_>, ends: [Point; 2], reads: For) -> Early<Vec<u16>> {
    let [start, end] = ends;
    let above = |r: &Ref<Node>| s.mem.get(*r).parent().some();
    let includes = |r: &Ref<Node>| std::iter::successors(Some(end.0), above).any(|of| of == *r);
    let is_one = |r: &Ref<Node>| s.mem.get(*r).is_a(Kind::Element) && includes(r);
    let around = std::iter::successors(Some(start.0), above).find(is_one);
    let root = nodes::document_element(s.mem, s.mem.get(start.0).owner()).some();
    let Some(mut around) = around.or(root) else {
        return Ok(Vec::new());
    };
    // Whether a space at an end is seen goes by the line that it is in.
    while let Some(parent) = shadow::around(s.interpreter.store, s.mem, around) {
        let styled = computed::ready(s, around)?;
        let answers = Answers::new(s.interpreter.store, s.mem);
        let style = styled.whole_style(&answers, around, None);
        let is_in_line = matches!(word(&style, "display"), "inline" | "contents");
        if let Err(question) = answers.settled() {
            sheets::forget(s.mem);
            return Err(Next::Ask(question));
        }
        if !is_in_line {
            break;
        }
        around = parent;
    }
    let part = Part {
        start,
        end,
        first: match node::has_data(s.mem.get(start.0)) {
            true => Some(start.0),
            false => range::from(s.mem, start),
        },
        stop: match node::has_data(s.mem.get(end.0)) {
            true => None,
            false => range::from(s.mem, end),
        },
        is_before: !node::has_data(s.mem.get(end.0))
            && (end.1 == 0 || node::children(s.mem, end.0).nth(end.1 as usize).is_some()),
        reads,
    };
    Ok(rendered(s, around, Some(part))?.unwrap_or_default())
}

/// A part of what an element has: its two ends, the first node of it in the tree's order, and the first behind it, if its end is in no text.
struct Part {
    start: Point,
    end: Point,
    first: Option<Ref<Node>>,
    stop: Option<Ref<Node>>,
    /// It ends before something in an element, so the lines that end before that are in it.
    is_before: bool,
    reads: For,
}

/// What the element shows, or a part of that, or none for one that is not rendered, once the styles of all in it are there.
fn rendered(s: &mut Step<'_, '_>, this: Ref<Node>, part: Option<Part>) -> Early<Option<Vec<u16>>> {
    let is_flat = part.as_ref().is_some_and(|part| part.reads == For::Copy);
    let states = States {
        store: s.interpreter.store,
        mem: s.mem,
    };
    let end = is_flat.then(|| Flats(states).behind(this)).flatten();
    let mut at = Some(this);
    let mut count = 0;
    while let Some(now) = at {
        if s.mem.get(now).is_a(Kind::Element) {
            computed::ready(s, now)?;
        }
        count += 1;
        let states = States {
            store: s.interpreter.store,
            mem: s.mem,
        };
        at = match is_flat {
            true => Flats(states).after(now).filter(|r| Some(*r) != end),
            false => node::after(s.mem, this, now).map(|found| found.0),
        };
    }
    s.work.charge(count);
    let store: &Store = s.interpreter.store;
    let styled = computed::ready(s, this)?;
    let answers = Answers::new(store, s.mem);
    let style = |r| styled.whole_style(&answers, r, None);
    let states = States { store, mem: s.mem };
    let mut shown = Shown {
        states,
        style: &style,
        units: Vec::new(),
        breaks: 0,
        space: None,
        starts: true,
        spaced: false,
        is_apart: false,
        is_ended: false,
        has_text: false,
        tasks: vec![Task::Element(this, false)],
        is_inside: part.is_none(),
        part,
    };
    let rendering = states.rendering(this, &style);
    let found = (rendering != Rendering::None).then(|| {
        if rendering == Rendering::Skipped {
            shown.tasks.clear();
        }
        while let Some(task) = shown.tasks.pop() {
            shown.go_on(task);
        }
        shown.units
    });
    if let Err(question) = answers.settled() {
        sheets::forget(s.mem);
        return Err(Next::Ask(question));
    }
    Ok(found)
}

/// "Rendered text collection steps" with what CSS Text §4.1 does to white space on the way.
struct Shown<'a> {
    states: States<'a>,
    style: &'a dyn Fn(Ref<Node>) -> Arc<Style>,
    units: Vec<u16>,
    /// The greatest "required line break count" since the last unit.
    breaks: usize,
    /// A space that may collapse waits for what comes behind it: whether it is asked for.
    space: Option<bool>,
    /// Nothing is in the line yet.
    starts: bool,
    /// The last unit is a space that may collapse with one behind it.
    spaced: bool,
    /// A box or a picture stands between the last unit and the next one.
    is_apart: bool,
    /// The last unit is a line's end that is no block's.
    is_ended: bool,
    /// The walk was in a text that is asked for, be it with nothing of it.
    has_text: bool,
    /// What is still to be done, the last first.
    tasks: Vec<Task>,
    /// What alone is asked for, and whether the walk is in it.
    part: Option<Part>,
    is_inside: bool,
}

enum Task {
    /// An element, which is a box of a row or a grid if so.
    Element(Ref<Node>, bool),
    /// The children of an element from one on, and one of the flat tree.
    Children(Ref<Node>, Within),
    Child(Ref<Node>, Within),
    Requires(usize),
    /// Behind an inner box of a line, a cell, a row, and a box that is out of the flow.
    Inner,
    Cell(Ref<Node>),
    Row(Ref<Node>),
    Around {
        starts: bool,
        spaced: bool,
    },
}

#[derive(Clone, Copy)]
struct Within {
    flow: Flow,
    /// Its boxes are items, and a text is one by itself.
    is_flexible: bool,
    /// A select has options alone.
    is_select: bool,
    /// Of a details element that is closed the summary alone is there.
    only: Option<Ref<Node>>,
}

/// What of a style says how a text goes.
#[derive(Clone, Copy)]
struct Flow {
    is_seen: bool,
    keeps_spaces: bool,
    keeps_breaks: bool,
    /// `text-transform`.
    case: &'static str,
}

const NEW_LINE: u16 = 0x0A;
const SPACE: u16 = 0x20;

impl Shown<'_> {
    fn put(&mut self, unit: u16) {
        let breaks = std::mem::take(&mut self.breaks);
        let breaks = match self.units.is_empty() {
            true if self.has_text && self.part.is_some() => breaks.min(1),
            true => 0,
            false => breaks,
        };
        self.units.extend(std::iter::repeat_n(NEW_LINE, breaks));
        self.units.push(unit);
        (self.spaced, self.is_ended) = (false, false);
    }

    /// Something stands in the line, so that the space before it does not collapse.
    fn settle(&mut self) {
        if let Some(is_inside) = self.space.take() {
            if is_inside {
                self.put(SPACE);
            }
            self.spaced = true;
        }
    }

    /// A line ends here, and what is behind it goes that many lines down.
    fn requires(&mut self, breaks: usize) {
        // Of a range there is no line's end before its first text, and one that a `br` or a kept line feed ended has none by its block too.
        let is_part = self.part.is_some();
        let less = usize::from(is_part && self.is_ended);
        if self.is_inside && (!is_part || self.has_text) {
            self.breaks = self.breaks.max(breaks - less.min(breaks));
        }
        (self.space, self.starts, self.spaced) = (None, true, false);
    }

    /// A line break or a tab that belongs to the text.
    fn ends_with(&mut self, unit: u16) {
        self.space = None;
        if self.is_inside {
            self.put(unit);
            self.is_ended = unit == NEW_LINE;
        }
        self.starts = true;
    }

    /// The walk comes to a node.
    fn comes_to(&mut self, r: Ref<Node>) {
        let Some(part) = &self.part else {
            return;
        };
        let (starts, stops) = (part.first == Some(r), part.stop == Some(r));
        let ends = self.is_inside && stops && part.is_before;
        self.is_inside = (self.is_inside || starts) && !stops;
        if ends {
            self.ends();
        }
    }

    /// What is asked for ends behind the lines that ended.
    fn ends(&mut self) {
        let breaks = std::mem::take(&mut self.breaks);
        if !self.units.is_empty() {
            self.units.extend(std::iter::repeat_n(NEW_LINE, breaks));
        }
    }

    fn text(&mut self, r: Ref<Node>, flow: Flow) {
        self.comes_to(r);
        let is_inside = self.is_inside;
        let ends = self.part.as_ref().map(|part| [part.start, part.end]);
        self.is_inside &= ends.is_none_or(|[_, end]| end.0 != r);
        if is_inside && ends.is_some_and(|[_, end]| end == (r, 0)) {
            self.ends();
        }
        if !flow.is_seen {
            return;
        }
        self.has_text |= is_inside;
        let States { store, mem } = self.states;
        let given = text::whole(store, mem, mem.get(r).data());
        let mut before = match self.space.is_some() || self.breaks > 0 {
            true => SPACE,
            false => self.units.last().copied().unwrap_or(SPACE),
        };
        if std::mem::take(&mut self.is_apart) {
            before = SPACE;
        }
        let units: Vec<u16> = given.units().collect();
        // What is asked for of it, and what is around that, which says whether a space at an end is seen.
        let from = |end: Point| (end.0 == r).then_some(end.1 as usize);
        let [start, end] = ends.map_or([None; 2], |ends| ends.map(from));
        let end = if is_inside {
            end.unwrap_or(units.len())
        } else {
            0
        };
        let end = end.min(units.len());
        let start = start.unwrap_or(0).min(end);
        for (piece, is_inside) in [
            (0..start, false),
            (start..end, true),
            (end..units.len(), false),
        ] {
            if piece.is_empty() {
                continue;
            }
            let before = piece.start.checked_sub(1).map_or(before, |at| units[at]);
            for unit in transformed(&units[piece], Some(flow.case), before) {
                self.unit(unit, flow, is_inside);
            }
        }
    }

    fn unit(&mut self, unit: u16, flow: Flow, is_inside: bool) {
        let puts = |this: &mut Self| match is_inside {
            true => this.put(unit),
            false => this.spaced = false,
        };
        match unit {
            NEW_LINE if flow.keeps_breaks => {
                self.space = None;
                puts(self);
                self.starts = true;
            }
            SPACE | 0x09 | NEW_LINE | 0x0D if !flow.keeps_spaces => {
                if !self.starts && !self.spaced && self.space.is_none() {
                    self.space = Some(is_inside);
                }
            }
            _ => {
                self.settle();
                puts(self);
                self.starts = false;
            }
        }
    }

    fn go_on(&mut self, task: Task) {
        let mem = self.states.mem;
        match task {
            Task::Element(r, is_item) => self.element(r, is_item),
            Task::Children(at, within) => {
                if let Some(at) = at.some() {
                    self.tasks.push(Task::Children(mem.get(at).next(), within));
                    self.tasks.push(Task::Child(at, within));
                }
            }
            Task::Child(at, within) => match mem.get(at).kind() {
                _ if within.only.is_some_and(|only| only != at) => {}
                Kind::Text | Kind::CDataSection if within.is_select => {}
                Kind::Text | Kind::CDataSection if within.is_flexible => {
                    let units = text::units(self.states.store, mem, mem.get(at).data());
                    if units.iter().any(|unit| !crate::reflect::is_space(*unit)) {
                        self.requires(1);
                        self.text(at, within.flow);
                        self.requires(1);
                    }
                }
                Kind::Text | Kind::CDataSection => self.text(at, within.flow),
                Kind::Element => self.tasks.push(Task::Element(at, within.is_flexible)),
                _ => {}
            },
            Task::Requires(breaks) => self.requires(breaks),
            Task::Inner => {
                (self.space, self.starts, self.spaced) = (None, false, false);
                self.is_apart = true;
            }
            Task::Cell(r) => {
                self.space = None;
                if follows(mem, r, |of| {
                    word(&(self.style)(of), "display") == "table-cell"
                }) {
                    self.ends_with(0x09);
                }
            }
            Task::Row(r) => {
                if self.is_followed_by_a_row(r) {
                    self.ends_with(NEW_LINE);
                }
            }
            Task::Around { starts, spaced } => (self.starts, self.spaced) = (starts, spaced),
        }
    }

    fn inside(&mut self, r: Ref<Node>, flow: Flow, is_flexible: bool) {
        let within = Within {
            flow,
            is_flexible,
            is_select: self.states.is_one(r, &["select", "optgroup"]),
            only: self
                .is_folded(r)
                .then(|| shadow::summary_of(self.states.mem, r).unwrap_or(Ref::NONE)),
        };
        let States { store, mem } = self.states;
        let is_copy = self.part.as_ref().is_some_and(|of| of.reads == For::Copy);
        if is_copy && node::has_shadows(mem, mem.get(r).owner()) {
            let from = self.tasks.len();
            let all = shadow::flat_children(store, mem, r);
            self.tasks.extend(all.map(|r| Task::Child(r, within)));
            return self.tasks[from..].reverse();
        }
        let first = mem.get(r).first();
        self.tasks.push(Task::Children(first, within));
    }

    /// One element, which is a box of a row or a grid with `is_item`.
    fn element(&mut self, r: Ref<Node>, is_item: bool) {
        self.comes_to(r);
        let states = self.states;
        let is = |names: &[&str]| states.is_one(r, names);
        let own = (self.style)(r);
        let of = |name| word(&own, name);
        let display = of("display");
        if display == "none" || is(&["noscript"]) || is(&["script", "style"]) && display == "inline"
        {
            return;
        }
        if is(&["br"]) {
            return self.ends_with(NEW_LINE);
        }
        const REPLACED: [&str; 12] = [
            "audio", "canvas", "embed", "iframe", "img", "input", "meter", "progress", "textarea",
            "video", "frame", "map",
        ];

        let collapse = of("white-space-collapse");
        let is_copy = self
            .part
            .as_ref()
            .is_some_and(|part| part.reads == For::Copy);
        // css-ui-4 §6.1: what cannot be selected is no part of a selection's text.
        let is_off = self.part.is_some() && of("user-select") == "none";
        let flow = Flow {
            is_seen: of("visibility") == "visible" && !is_off,
            keeps_spaces: matches!(collapse, "preserve" | "break-spaces"),
            keeps_breaks: collapse != "collapse",
            case: if is_copy {
                "none"
            } else {
                of("text-transform")
            },
        };
        let is_out = matches!(of("position"), "absolute" | "fixed");
        let is_floating = of("float") != "none" && !is_item;
        let is_inner = matches!(
            display,
            "inline-block" | "inline-flex" | "inline-grid" | "inline-table"
        );
        let is_inline = !is_out
            && !is_floating
            && !is_item
            && (is_inner || matches!(display, "inline" | "contents" | "ruby" | "ruby-text"));
        let is_flexible = matches!(display, "flex" | "grid" | "inline-flex" | "inline-grid");
        // Of a select a selection has nothing, and a box out of the flow parts no lines in it.
        let is_part = self.part.is_some();
        if is_copy && flow.is_seen && self.is_inside {
            let words = states.mem.get(r).name() == QName::html(Name::IMG);
            let words = words.then(|| states.value(r, "alt")).flatten();
            let words = words.map(|of| text::whole(states.store, states.mem, of).to_string());
            if let Some(words) = words {
                self.settle();
                words.encode_utf16().for_each(|unit| self.put(unit));
                self.starts &= words.is_empty();
                return;
            }
            if frame_selection::takes(states, r) {
                return self.written(r);
            }
        }
        if REPLACED[..11].contains(&&states.html_name(r)[..])
            || is_part && !is_copy && is(&["select"])
        {
            if is_part && (is_out || is_floating) {
            } else if is_inline {
                self.settle();
                self.is_apart = true;
                (self.starts, self.spaced) = (false, false);
            } else {
                self.requires(1);
            }
            return;
        }
        if is_inline && !is_inner {
            return self.inside(r, flow, false);
        }
        if is_inline {
            self.settle();
            self.is_apart = true;
            (self.starts, self.spaced) = (true, false);
            self.tasks.push(Task::Inner);
            return self.inside(r, flow, is_flexible);
        }
        if display == "table-cell" && !is_out && !is_floating {
            (self.space, self.starts) = (None, true);
            self.tasks.push(Task::Cell(r));
            return self.inside(r, flow, false);
        }
        if display == "table-row" && !is_out && !is_floating {
            self.tasks.push(Task::Row(r));
            return self.inside(r, flow, false);
        }
        if matches!(
            display,
            "table-row-group" | "table-header-group" | "table-footer-group"
        ) {
            return self.inside(r, flow, false);
        }
        // The line around a box that is out of the flow goes on behind it.
        if is_out || is_floating {
            self.settle();
            let (starts, spaced) = (self.starts, self.spaced);
            self.tasks.push(Task::Around { starts, spaced });
        }
        // Of a range Chrome 159 says a second line behind a paragraph alone.
        let breaks = match self.part {
            None if is(&["p"]) => [2, 2],
            Some(_) if !(is_out || is_floating) && is(&["p"]) => [1, 2],
            Some(_) if is_out || is_floating => [0, 0],
            _ => [1, 1],
        };
        if breaks != [0, 0] {
            self.requires(breaks[0]);
            self.tasks.push(Task::Requires(breaks[1]));
        }
        if of("content-visibility") != "hidden" {
            self.inside(r, flow, is_flexible);
        }
    }

    /// What is written in a field stands in lines of its own, and the spaces around the field stay.
    fn written(&mut self, r: Ref<Node>) {
        let mut units = self.states.written_in(r).to_vec();
        if self.states.is_input(r, &["password"]) {
            units.fill(0x2022);
        }
        self.settle();
        self.requires(1);
        units.into_iter().for_each(|unit| self.put(unit));
        self.requires(1);
        self.starts = false;
    }

    /// HTML §15.5.4: whether it is a details element whose content is skipped, as `::details-content` says.
    fn is_folded(&self, r: Ref<Node>) -> bool {
        let mem = self.states.mem;
        let own = shadow::folded_content(mem, r);
        own.is_some_and(|own| word(&(self.style)(own), "content-visibility") == "hidden")
    }

    /// Whether a row of the same table comes behind this one, in it or in a group of rows that follows.
    fn is_followed_by_a_row(&self, r: Ref<Node>) -> bool {
        let mem = self.states.mem;
        let display = |of: Ref<Node>| word(&(self.style)(of), "display").to_owned();
        if follows(mem, r, |of| display(of) == "table-row") {
            return true;
        }
        let above = mem.get(r).parent();
        display(above).ends_with("-group")
            && follows(mem, above, |of| {
                let shown = display(of);
                shown == "table-row"
                    || shown.ends_with("-group")
                        && node::children(mem, of)
                            .any(|of| mem.get(of).is_a(Kind::Element) && display(of) == "table-row")
            })
    }
}

/// Whether one of the elements behind this one under its parent is such.
fn follows(mem: &Mem, r: Ref<Node>, is_one: impl Fn(Ref<Node>) -> bool) -> bool {
    let mut behind = std::iter::successors(mem.get(r).next().some(), |r| mem.get(*r).next().some());
    behind.any(|of| mem.get(of).is_a(Kind::Element) && is_one(of))
}

/// The setters: the "rendered text fragment" of the text given takes the place of the children, or of the element itself.
fn write(s: &mut Step<'_, '_>, is_outer: bool) -> Next {
    let this = s.object(B);
    let store: &Store = s.interpreter.store;
    if is_outer && s.stage() != 0 {
        return markup::join_around(s);
    }
    let parent = s.mem.get(this).parent();
    if is_outer && parent.is_none() {
        let why = "The element has no parent.";
        return exception::next(s, "NoModificationAllowedError", why);
    }
    let document = s.mem.get(this).owner();
    let units = text::units(store, s.mem, s.given(0));
    let name = QName::plain(Name::EMPTY);
    let fragment = node::fragment(s.mem, document, name);
    let mut rest = &units[..];
    loop {
        let end = rest.iter().position(|unit| matches!(unit, 0x0A | 0x0D));
        let line = &rest[..end.unwrap_or(rest.len())];
        if !line.is_empty() || is_outer && units.is_empty() {
            let line = text::of_units(s.mem, line);
            let line = node::text(s.mem, document, line);
            node::link(s.mem, fragment, line, Ref::NONE);
        }
        let Some(end) = end else { break };
        let line = node::element(store, s.mem, document, QName::html(Name::BR), Ref::NONE, 0);
        node::link(s.mem, fragment, line, Ref::NONE);
        let is_pair = rest[end..].starts_with(&[0x0D, 0x0A]);
        rest = &rest[end + if is_pair { 2 } else { 1 }..];
    }
    s.work.charge(units.len() as u64);
    if !is_outer {
        return tree::replace_all(s, fragment, this);
    }
    markup::keep_around(s, this);
    tree::insert_then(s, fragment, parent, this, Mode::Replace, OWN, 1)
}
