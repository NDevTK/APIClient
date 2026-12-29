//! HTML §13.2.6 Tree construction: what a token is given to, the stack of open elements, and where nodes go.

use crate::Rest;
use crate::gather::Source;
use crate::inert;
use crate::kinds::{self, FORMATTING, IMPLIED, IMPLIED_THOROUGHLY, SCOPE, TABLE_SCOPE, TEMPLATE};
use crate::state::{Mode, Step, flag};
use crate::unit::{LF, REPLACEMENT, Unit, is_space};
use renderer_base::Text;
use renderer_content::store::Name;
use renderer_dom::custom::{self, Agent, Definition, Walk};
use renderer_dom::{
    Attributes, Changes, Kind, Node, QName, Space, Tree as _, flag as node_flag, focus, node,
    observe, shadow,
};
use renderer_heap::{Cells, Ref, Value};
use renderer_js::object::ObjectValue;
use renderer_js::text::{self, PIECE};

/// A token but for characters. A tag's attributes and the fields of a DOCTYPE are the parser's own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Token {
    Start(Name),
    End(Name),
    Comment(Value),
    Instruction(Name, Value),
    Doctype,
    Eof,
}

/// What the rules made of a token.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Next {
    Done,
    /// "Reprocess the token", by the mode that is set now.
    Again,
}

/// HTML §13.2.6.1 "insertion location".
#[derive(Clone, Copy)]
pub struct Place {
    pub parent: Ref<Node>,
    pub before: Ref<Node>,
}

/// What Chromium's parser nests: an element that would lie deeper goes beside its parent. Pages can see it, the standard
/// leaves it to the engine (HTML §13.2.6, its last paragraph), and Chrome 159 was asked: of 600 div elements in a body, 511
/// are nested. It bounds the tree and no work: the stack of open elements goes on growing.
const NESTED: u32 = 512;

/// Places of eight bytes that most nodes take with a text, and that an attribute takes with its value.
const PLACES: usize = 10;
const ATTRIBUTE_PLACES: usize = 5;

/// Nodes made cost as much as this many instructions.
const NODE: u64 = 16;

const SCRIPT: QName = QName::html(Name::SCRIPT);
const SVG_SCRIPT: QName = QName::svg(Name::SCRIPT);
const STYLE: QName = QName::html(Name::STYLE);
const SVG_STYLE: QName = QName::svg(Name::STYLE);
const IMAGE: QName = QName::html(Name::IMG);
const SVG_IMAGE: QName = QName::svg(Name::IMAGE);
const INPUT: QName = QName::html(Name::INPUT);
const VIDEO: QName = QName::html(Name::VIDEO);
const AUDIO: QName = QName::html(Name::AUDIO);
const SOURCE: QName = QName::html(Name::SOURCE);
const LINK: QName = QName::html(Name::LINK);
const IFRAME: QName = QName::html(Name::IFRAME);
const FRAME: QName = QName::html(Name::FRAME);
const DETAILS: QName = QName::html(Name::DETAILS);
const META: QName = QName::html(Name::META);
const BASE: QName = QName::html(Name::BASE);
const BODY: QName = QName::html(Name::BODY);

impl Step<'_> {
    /// HTML §13.2.6 "tree construction dispatcher", for a token that is no character.
    pub fn build(&mut self, token: Token) {
        self.set(flag::SKIP_LF, false);
        if self.mode == Mode::InTableText {
            self.end_table_text();
        }
        while self.dispatch(token) == Next::Again {
            self.walked += 1;
        }
    }

    fn dispatch(&mut self, token: Token) -> Next {
        if token != Token::Eof && !self.is_html_for(token) {
            return self.foreign(token);
        }
        self.html_rules(token)
    }

    /// The rules of the section corresponding to the current insertion mode.
    pub fn html_rules(&mut self, token: Token) -> Next {
        match self.mode {
            Mode::Initial => self.initial(token),
            Mode::BeforeHtml => self.before_html(token),
            Mode::BeforeHead => self.before_head(token),
            Mode::InHead => self.in_head(token),
            Mode::InHeadNoscript => self.in_head_noscript(token),
            Mode::AfterHead => self.after_head(token),
            Mode::InBody => self.in_body(token),
            Mode::Text => self.in_text(token),
            Mode::InTable => self.in_table(token),
            Mode::InTableText => unreachable!("the table text was ended before the token"),
            Mode::InCaption => self.in_caption(token),
            Mode::InColumnGroup => self.in_column_group(token),
            Mode::InTableBody => self.in_table_body(token),
            Mode::InRow => self.in_row(token),
            Mode::InCell => self.in_cell(token),
            Mode::InTemplate => self.in_template(token),
            Mode::AfterBody => self.after_body(token),
            Mode::InFrameset => self.in_frameset(token),
            Mode::AfterFrameset => self.after_frameset(token),
            Mode::AfterAfterBody => self.after_after_body(token),
            Mode::AfterAfterFrameset => self.after_after_frameset(token),
        }
    }

    /// HTML §13.2.4.2 "adjusted current node": its name, and whether it is an annotation-xml element that takes HTML.
    fn adjusted(&self) -> (QName, bool) {
        if self.current_name.is_html() && self.context.is_none() {
            return (self.current_name, false);
        }
        let node = if self.open.len() == 1 && !self.context.is_none() {
            self.context
        } else {
            self.current
        };
        let node = self.mem.get(node);
        (node.name(), node.has(node_flag::HTML_INSIDE))
    }

    /// Whether the token goes by the rules of the insertion mode and not by those for foreign content.
    fn is_html_for(&self, token: Token) -> bool {
        if self.open.is_empty() {
            return true;
        }
        let (name, takes_html) = self.adjusted();
        if name.is_html() {
            return true;
        }
        let Token::Start(tag) = token else {
            return false;
        };
        kinds::is_text_point(name) && !matches!(tag, Name::MGLYPH | Name::MALIGNMARK)
            || kinds::is_annotation(name) && tag == Name::SVG
            || takes_html
            || kinds::is_svg_point(name)
    }

    /// Whether characters go by the rules of the insertion mode.
    fn is_html_for_characters(&self) -> bool {
        if self.open.is_empty() {
            return true;
        }
        let (name, takes_html) = self.adjusted();
        name.is_html() || kinds::is_text_point(name) || takes_html || kinds::is_svg_point(name)
    }

    /// Whether a CDATA section may begin: the adjusted current node is not HTML's.
    pub fn is_foreign_inside(&self) -> bool {
        !self.open.is_empty() && !self.adjusted().0.is_html()
    }

    // The characters.

    /// Units from `from` to `to` that are all whitespace, or all not: the end of the row that begins at `from`, and which.
    fn row<U: Unit>(&self, source: Source<'_, U>, from: u32, to: u32) -> (u32, bool) {
        let mut piece = [0; PIECE];
        let (mut at, mut first) = (from, None);
        while at < to {
            let count = self.text.read(self.store, self.mem, source, at, &mut piece);
            let count = count.min((to - at) as usize);
            for (i, unit) in piece[..count].iter().enumerate() {
                if *first.get_or_insert(is_space(*unit)) != is_space(*unit) {
                    return (at + i as u32, !is_space(*unit));
                }
            }
            at += count as u32;
        }
        (to, first.unwrap_or(true))
    }

    /// Whether units from `from` to `to` leave the frameset-ok flag as it is: whitespace, and in Chrome 159 also U+FFFD, for
    /// which HTML §13.2.6.4.7 makes no exception.
    fn keeps_frameset<U: Unit>(&self, source: Source<'_, U>, from: u32, to: u32) -> bool {
        let (end, blank) = self.row(source, from, to);
        if blank {
            return end == to;
        }
        let units = self.text.all(self.store, self.mem, source);
        let mut units = units[from as usize..to as usize].iter();
        units.all(|unit| is_space(*unit) || *unit == REPLACEMENT)
    }

    /// Whether units from `from` to `to` are all whitespace.
    fn is_blank<U: Unit>(&self, source: Source<'_, U>, from: u32, to: u32) -> bool {
        if let Some(run) = self.text.run(source) {
            let mut run = run[from as usize..to as usize].iter();
            return run.all(|unit| is_space(unit.unit()));
        }
        let (end, blank) = self.row(source, from, to);
        blank && end == to
    }

    /// Gives the characters gathered to the rules, which treat a row of them as they would each.
    pub fn characters<U: Unit>(&mut self, source: Source<'_, U>) {
        let end = self.text.len();
        self.walked += u64::from(end) / 16;
        if !self.has(flag::NULS) {
            let mut at = 0;
            if self.has(flag::SKIP_LF) {
                self.set(flag::SKIP_LF, false);
                let mut first = [0; PIECE];
                self.text.read(self.store, self.mem, source, 0, &mut first);
                at = u32::from(first[0] == LF);
            }
            return self.characters_between(source, at, end);
        }
        let units = self.text.all(self.store, self.mem, source);
        let mut at = 0;
        if self.has(flag::SKIP_LF) {
            // A U+0000 that comes to nothing does not stand before the line feed.
            let nulls = units.iter().take_while(|unit| **unit == 0).count();
            let before = if self.mode == Mode::Text { 0 } else { nulls };
            match units.get(before) {
                Some(unit) if *unit == LF => at = before as u32 + 1,
                None => return,
                _ => {}
            }
            self.set(flag::SKIP_LF, false);
        }
        while at < end {
            let row = units[at as usize..].iter().take_while(|unit| **unit != 0);
            let to = at + row.count() as u32;
            self.characters_between(source, at, to);
            if to < end {
                self.null_character();
            }
            at = to + 1;
        }
    }

    /// A character token that is U+0000: U+FFFD in foreign content and in an element that holds only text, and nothing
    /// elsewhere.
    ///
    /// The standard lets it end the modes before "in body" as any other character does, and a content's state replaces it
    /// though a fragment's mode be "in body"; Chrome 159 does neither, which `tests/chrome.mjs` asked with random markup.
    fn null_character(&mut self) {
        if !self.is_html_for_characters() || self.mode == Mode::Text {
            let value = Value::name(self.names.exact(self.store, &[REPLACEMENT]).0);
            self.insert_text(value);
        }
    }

    /// Switches from the modes that a character other than whitespace ends to one that takes it. Whether there is one.
    fn leave_for_characters(&mut self) -> bool {
        loop {
            match self.mode {
                Mode::Initial => self.leave_initial(),
                Mode::BeforeHtml => self.leave_before_html(),
                Mode::BeforeHead => self.leave_before_head(),
                Mode::InHead | Mode::InHeadNoscript => self.leave_head(),
                Mode::AfterHead => self.leave_after_head(),
                Mode::InColumnGroup => {
                    if !self.leave_column_group() {
                        return false;
                    }
                }
                Mode::AfterBody | Mode::AfterAfterBody => self.mode = Mode::InBody,
                Mode::InFrameset | Mode::AfterFrameset | Mode::AfterAfterFrameset => return false,
                _ => return true,
            }
        }
    }

    fn characters_between<U: Unit>(&mut self, source: Source<'_, U>, from: u32, to: u32) {
        let mut at = from;
        while at < to {
            if !self.is_html_for_characters() {
                if !self.has(flag::FRAMESET_NOT_OK) && !self.keeps_frameset(source, at, to) {
                    self.set(flag::FRAMESET_NOT_OK, true);
                }
                return self.insert_characters(source, at, to);
            }
            match self.mode {
                Mode::InBody | Mode::InCaption | Mode::InCell | Mode::InTemplate => {
                    return self.body_characters(source, at, to);
                }
                Mode::Text => return self.insert_characters(source, at, to),
                Mode::InTable | Mode::InTableBody | Mode::InRow => {
                    let is_table = self.current_name.is_html()
                        && matches!(
                            self.current_name.local(),
                            Name::TABLE
                                | Name::TBODY
                                | Name::TEMPLATE
                                | Name::TFOOT
                                | Name::THEAD
                                | Name::TR
                        );
                    if !is_table {
                        self.set(flag::FOSTER, true);
                        self.body_characters(source, at, to);
                        return self.set(flag::FOSTER, false);
                    }
                    self.original = self.mode;
                    self.mode = Mode::InTableText;
                }
                Mode::InTableText => {
                    if !self.is_blank(source, at, to) {
                        self.set(flag::TABLE_TEXT, true);
                    }
                    let more = self.value(source, at, to);
                    self.table_text = match self.table_text {
                        Value::HOLE => more,
                        before => text::join(self.store, self.mem, before, more)
                            .expect("a document shorter than the longest text"),
                    };
                    return;
                }
                _ => {
                    let (end, blank) = self.row(source, at, to);
                    if blank {
                        self.blank_characters(source, at, end);
                        at = end;
                    } else if !self.leave_for_characters() {
                        at = end;
                    }
                }
            }
        }
    }

    /// Whitespace in the modes that take no other character.
    fn blank_characters<U: Unit>(&mut self, source: Source<'_, U>, from: u32, to: u32) {
        match self.mode {
            Mode::Initial | Mode::BeforeHtml | Mode::BeforeHead => {}
            Mode::AfterBody | Mode::AfterAfterBody | Mode::AfterAfterFrameset => {
                self.body_characters(source, from, to);
            }
            _ => self.insert_characters(source, from, to),
        }
    }

    /// HTML §13.2.6.4.7 The "in body" insertion mode, a character token.
    fn body_characters<U: Unit>(&mut self, source: Source<'_, U>, from: u32, to: u32) {
        self.reconstruct_formatting();
        if !self.has(flag::FRAMESET_NOT_OK) && !self.keeps_frameset(source, from, to) {
            self.set(flag::FRAMESET_NOT_OK, true);
        }
        self.insert_characters(source, from, to);
    }

    /// The units from `from` to `to` of the characters gathered. Whitespace is a name: a page has few forms of it.
    fn value<U: Unit>(&mut self, source: Source<'_, U>, from: u32, to: u32) -> Value {
        let blank = to - from <= PIECE as u32 && !source.marked && self.is_blank(source, from, to);
        if let (true, Some(run)) = (blank, self.text.run(source)) {
            let run = &run[from as usize..to as usize];
            return Value::name(self.names.exact(self.store, run).0);
        }
        self.text.value(self.store, self.mem, source, from, to)
    }

    fn insert_characters<U: Unit>(&mut self, source: Source<'_, U>, from: u32, to: u32) {
        let value = self.value(source, from, to);
        self.insert_text(value);
    }

    /// HTML §13.2.6.4.10 The "in table text" insertion mode, anything else.
    fn end_table_text(&mut self) {
        let text = std::mem::replace(&mut self.table_text, Value::HOLE);
        self.mode = self.original;
        let is_text = self.has(flag::TABLE_TEXT);
        self.set(flag::TABLE_TEXT, false);
        if text == Value::HOLE {
            return;
        }
        if is_text {
            self.set(flag::FOSTER, true);
            self.reconstruct_formatting();
            self.set(flag::FRAMESET_NOT_OK, true);
        }
        self.insert_text(text);
        self.set(flag::FOSTER, false);
    }

    /// HTML §13.2.6.1 "insert a character" and "flush pending text": a row of characters is whole when it comes here.
    fn insert_text(&mut self, data: Value) {
        let Place { parent, before } = self.place(self.current);
        if self.mem.get(parent).is_a(Kind::Document) {
            return;
        }
        let previous = match before.some() {
            Some(before) => self.mem.get(before).previous(),
            None => self.mem.get(parent).last(),
        };
        self.walked += NODE;
        if let Some(previous) = previous.some() {
            let node = self.mem.get(previous);
            if node.is_a(Kind::Text) {
                let data = text::join(self.store, self.mem, node.data(), data)
                    .expect("a document shorter than the longest text");
                return node::set_data(self.mem, previous, data);
            }
        }
        let document = self.mem.get(parent).owner();
        let text = node::text(self.mem, document, data);
        self.link(text, Place { parent, before });
    }

    fn link(&mut self, node: Ref<Node>, place: Place) {
        self.mem.lives(PLACES);
        node::link(self.mem, place.parent, node, place.before);
        shadow::child_changes(self.store, self.mem, node);
        observe::added(self.mem, place.parent, node);
        focus::register(self.mem, node);
        if !self.began.is_before(place.parent) {
            Changes::note_children(self.mem, place.parent);
        }
    }

    // The stack of open elements.

    pub fn node(&self, at: u32) -> Ref<Node> {
        node::of_value(self.open.get(self.mem, at).expect("inside the stack"))
    }

    pub fn name(&self, at: u32) -> QName {
        self.mem.get(self.node(at)).name()
    }

    /// Finds the current node again, after the stack changed otherwise than by a push.
    pub fn find_current(&mut self) {
        match self.open.len().checked_sub(1) {
            Some(last) => {
                self.current = self.node(last);
                self.current_name = self.mem.get(self.current).name();
            }
            None => {
                self.current = Ref::NONE;
                self.current_name = QName::plain(Name::EMPTY);
            }
        }
    }

    pub fn push(&mut self, node: Ref<Node>, name: QName) {
        self.open = std::mem::take(&mut self.open).push(self.mem, node::value(node));
        (self.current, self.current_name) = (node, name);
        self.entered(name);
    }

    /// Notes that an element came onto the stack, wherever. That a formatting element is on it stands in the element since
    /// `create`, which makes none for another place.
    pub fn entered(&mut self, name: QName) {
        self.paragraphs += u32::from(name == QName::html(Name::P));
    }

    /// Notes that an element left the stack: HTML §13.2.4.2 "remove an element from the stack of open elements".
    ///
    /// Residual: "finish parsing the children" is not told to the element, since no element has steps for it yet. The first
    /// one that has, a style or a link, needs the call here, and shows its absence by never being processed.
    pub fn left(&mut self, node: Ref<Node>, name: QName) {
        self.paragraphs -= u32::from(name == QName::html(Name::P));
        if kinds::has(name, FORMATTING) {
            self.settled = false;
            self.mem.edit(node).set_flag(node_flag::OPEN, false);
        }
        let is_svg = name == QName::svg(Name::SVG) && !self.has(flag::AHEAD);
        if is_svg && !node::is_outer_svg(self.mem, node) {
            self.ended = std::mem::take(&mut self.ended).push(self.mem, Value::object(node));
            self.stopped = self.stopped.or(Some(Rest::Quantum));
        }
    }

    pub fn pop(&mut self) {
        let last = self.open.len().checked_sub(1).expect("a node to pop");
        self.left(self.current, self.current_name);
        self.open = std::mem::take(&mut self.open).cut(self.mem, last);
        self.find_current();
        self.walked += 1;
    }

    /// Takes the element at `at` out of the stack.
    pub fn remove_open(&mut self, at: u32) {
        let node = self.node(at);
        self.left(node, self.mem.get(node).name());
        for i in at + 1..self.open.len() {
            let below = self.open.get(self.mem, i).expect("inside the stack");
            self.open.set(self.mem, i - 1, below);
        }
        self.walked += u64::from(self.open.len() - at);
        let length = self.open.len() - 1;
        self.open = std::mem::take(&mut self.open).cut(self.mem, length);
        self.find_current();
    }

    /// Where on the stack `node` is.
    pub fn find_open(&mut self, node: Ref<Node>) -> Option<u32> {
        let value = node::value(node);
        let at = (0..self.open.len())
            .rev()
            .find(|i| self.open.get(self.mem, *i) == Some(value));
        self.walked += u64::from(self.open.len() - at.unwrap_or(0)) / 4;
        at
    }

    /// Whether the current node is the HTML element `name`.
    pub fn is_current(&self, name: Name) -> bool {
        self.current_name == QName::html(name)
    }

    /// The last element that `is` holds for before one that has one of `bits` or is `also`: HTML §13.2.4.2 "has an element
    /// target node in a specific scope".
    ///
    /// Residual: the walk is one step, as long as the stack below the element is deep, which it charges. Links from an element
    /// to the one before it of its name would answer at once; a page of a million elements open at once shows it.
    fn in_scope(&mut self, is: impl Fn(QName) -> bool, bits: u8, also: &[Name]) -> Option<u32> {
        for at in (0..self.open.len()).rev() {
            let name = self.name(at);
            self.walked += 1;
            if is(name) {
                return Some(at);
            }
            if kinds::has(name, bits) || name.is_html() && also.contains(&name.local()) {
                return None;
            }
        }
        None
    }

    /// "Has an element in scope", of the HTML element `name`.
    pub fn has_in_scope(&mut self, name: Name) -> bool {
        self.in_scope(|other| other == QName::html(name), SCOPE, &[])
            .is_some()
    }

    /// The same, where the HTML elements `also` end the scope too: "in button scope" and "in list item scope".
    pub fn has_in_scope_or(&mut self, name: Name, also: &[Name]) -> bool {
        let is = |other| other == QName::html(name);
        self.in_scope(is, SCOPE, also).is_some()
    }

    pub fn has_in_table_scope(&mut self, name: Name) -> bool {
        self.in_scope(|other| other == QName::html(name), TABLE_SCOPE, &[])
            .is_some()
    }

    /// Whether one of `names` is in scope.
    pub fn has_one_in_scope(&mut self, names: &[Name]) -> bool {
        let is = |other: QName| other.is_html() && names.contains(&other.local());
        self.in_scope(is, SCOPE, &[]).is_some()
    }

    pub fn has_one_in_table_scope(&mut self, names: &[Name]) -> bool {
        let is = |other: QName| other.is_html() && names.contains(&other.local());
        self.in_scope(is, TABLE_SCOPE, &[]).is_some()
    }

    /// Whether the element itself, on the stack at `at`, is in scope.
    pub fn is_in_scope(&mut self, at: u32) -> bool {
        let below = (at + 1..self.open.len()).all(|i| !kinds::has(self.name(i), SCOPE));
        self.walked += u64::from(self.open.len() - at);
        below
    }

    /// Whether a template element is on the stack: each brought its insertion mode. HTML §13.2.4.4 "parsing template contents"
    /// has a template as context too, for which Chrome 159 keeps the form element pointer all the same.
    pub fn has_template(&self) -> bool {
        !self.template_modes.is_empty()
            && (self.context.is_none()
                || self.template_modes.len() > 1
                || self.mem.get(self.context).name() != TEMPLATE)
    }

    /// HTML §13.2.6.3 "generate implied end tags", except for `but`.
    pub fn imply_end_tags(&mut self, but: Name) {
        while kinds::has(self.current_name, IMPLIED) && !self.is_current(but) {
            self.pop();
        }
    }

    pub fn imply_all_end_tags(&mut self) {
        while kinds::has(self.current_name, IMPLIED_THOROUGHLY) {
            self.pop();
        }
    }

    /// Pops elements until one of the HTML elements `names` has been popped.
    pub fn pop_until(&mut self, names: &[Name]) {
        loop {
            let is_last = self.current_name.is_html() && names.contains(&self.current_name.local());
            self.pop();
            if is_last {
                return;
            }
        }
    }

    /// "Clear the stack back to a table context" and its like: pops until the current node is one of `names`, a template or
    /// an html element.
    pub fn pop_to(&mut self, names: &[Name]) {
        while !self.current_name.is_html()
            || !names.contains(&self.current_name.local())
                && !matches!(self.current_name.local(), Name::TEMPLATE | Name::HTML)
        {
            self.pop();
        }
    }

    // Where nodes go, and making them.

    /// HTML §13.2.6.1 "appropriate place for inserting a node", with `target` as the override target.
    pub fn place(&mut self, target: Ref<Node>) -> Place {
        let is_plain = !self.has(flag::FOSTER) && self.open.len() <= NESTED;
        if is_plain && target == self.current && self.current_name != TEMPLATE {
            return Place {
                parent: target,
                before: Ref::NONE,
            };
        }
        let mut parent = target;
        let mut before = Ref::NONE;
        let name = self.mem.get(target).name();
        if self.has(flag::FOSTER)
            && name.is_html()
            && matches!(
                name.local(),
                Name::TABLE | Name::TBODY | Name::TFOOT | Name::THEAD | Name::TR
            )
        {
            let is = |name: QName| {
                name.is_html() && matches!(name.local(), Name::TABLE | Name::TEMPLATE)
            };
            let Some(at) = self.in_scope(is, 0, &[]) else {
                parent = self.node(0);
                return Place { parent, before };
            };
            let last = self.node(at);
            if self.name(at) == TEMPLATE {
                parent = last;
            } else if let Some(above) = self.mem.get(last).parent().some() {
                return Place {
                    parent: above,
                    before: last,
                };
            } else {
                parent = self.node(at - 1);
            }
        } else if self.open.len() > NESTED && target == self.current {
            parent = self.mem.get(parent).parent().some().unwrap_or(parent);
        }
        if self.mem.get(parent).name() == TEMPLATE {
            let contents = node::contents(self.mem, parent);
            parent = contents.some().unwrap_or(parent);
            before = Ref::NONE;
        }
        Place { parent, before }
    }

    /// The token's attributes, as `space` names them.
    fn token_attributes(&mut self, name: QName) -> Ref<Attributes> {
        let space = name.space();
        // The list of active formatting elements holds the token's attributes beside the element.
        let shared = kinds::has(QName::html(self.tag), FORMATTING);
        let all = self.all_attributes(space, shared && space == Space::Html);
        self.allowed(name, all, shared)
    }

    /// Those of an element of this name that this parser gives one.
    pub fn allowed(&mut self, name: QName, all: Ref<Attributes>, shared: bool) -> Ref<Attributes> {
        match self.has(flag::INERT) && !all.is_none() {
            true => inert::without_scripts(self.store, self.mem, name, all, shared),
            false => all,
        }
    }

    /// Tells the store what a form or a link of the token has it send, for who asks which texts the page has of itself. A value that only a script
    /// reads is no such one: it may be a number of the server's for each of the elements.
    fn tells_constants(&self) {
        let mut values = self.token_values();
        while let (Some(name), Some(value)) = (values.next(), values.next()) {
            let name = QName::of_value(name).map(|name| self.store.text(name.local()));
            let is_its = |name: &Text| {
                let all = ["value", "href", "src", "action", "formaction"];
                all.iter().any(|of| name.is(of))
            };
            if name.is_some_and(is_its) {
                self.store
                    .put_markup(&text::whole(self.store, self.mem, value).to_string());
            }
        }
    }

    fn all_attributes(&mut self, space: Space, shared: bool) -> Ref<Attributes> {
        if self.store.is_asked_constants() {
            self.tells_constants();
        }
        if space != Space::Html {
            let adjusted: Vec<Value> = self
                .token_values()
                .enumerate()
                .map(|(i, value)| match QName::of_value(value) {
                    Some(name) if i % 2 == 0 => {
                        self.names.foreign_attribute(space, name.local()).value()
                    }
                    _ => value,
                })
                .collect();
            return Attributes::of(self.mem, &adjusted, Cells::default(), false);
        }
        Attributes::of(self.mem, &self.attributes, *self.more_attributes, shared)
    }

    /// HTML §13.2.6.1 "create an element for a token", for a node that goes into `parent`.
    ///
    /// Residual: a customized built-in element that the parser makes again, as it does a formatting element, is upgraded at the next
    /// microtask and not constructed. The diff that has the adoption agency algorithm rest between two elements constructs it; until
    /// then its constructor finds it in the tree.
    pub fn create(
        &mut self,
        name: QName,
        attributes: Ref<Attributes>,
        parent: Ref<Node>,
    ) -> Ref<Node> {
        let (node, definition) = self.make(name, attributes, parent);
        if let Some(definition) = definition {
            self.upgrade(node, definition);
        }
        node
    }

    fn upgrade(&mut self, node: Ref<Node>, definition: Ref<Definition>) {
        let agent = custom::of(self.mem, node).expect("one that has definitions");
        custom::upgrades(self.mem, agent, node, definition);
    }

    /// The element, and the definition of the custom element that it is to be.
    fn make(
        &mut self,
        name: QName,
        attributes: Ref<Attributes>,
        parent: Ref<Node>,
    ) -> (Ref<Node>, Option<Ref<Definition>>) {
        let document = self.mem.get(parent).owner();
        let flags = match name {
            _ if kinds::has(name, FORMATTING) => node_flag::OPEN,
            // HTML §13.2.6.4.4 The "in head" insertion mode, a start tag whose tag name is "script".
            SCRIPT | SVG_SCRIPT if self.context.is_none() => node_flag::NOT_ASYNC,
            SCRIPT | SVG_SCRIPT => node_flag::NOT_ASYNC | node_flag::STARTED,
            _ => 0,
        };
        let node = node::element(self.store, self.mem, document, name, attributes, flags);
        let count = Attributes::len(self.mem, attributes);
        self.mem.lives(ATTRIBUTE_PLACES * count as usize);
        self.walked += NODE + u64::from(count) * 2;
        let is = match count {
            0 => None,
            _ => Attributes::find(self.mem, attributes, self.names.is).filter(|_| name.is_html()),
        };
        let is = is.map_or(Value::HOLE, |is| {
            let is = match is.as_name() {
                Some(_) => is,
                None => Value::name(text::name(self.store, self.mem, is).0),
            };
            custom::set_is(self.mem, node, is);
            is
        });
        let definition = custom::definition(self.store, self.mem, document, name, is);
        self.is_told(node, name, count);
        self.give_form(node, parent);
        (node, definition)
    }

    /// Notes an element for `Parser::take_made`.
    fn is_told(&mut self, node: Ref<Node>, name: QName, count: u32) {
        let is_told = match name {
            IMAGE | SVG_IMAGE | INPUT | VIDEO | AUDIO | SOURCE | LINK | DETAILS | META | BASE => {
                true
            }
            SCRIPT | SVG_SCRIPT if self.has(flag::AHEAD) => true,
            _ if self.names.of_drawings.contains(&name) => !self.has(flag::AHEAD),
            // `tell_style` has it once its text is there.
            STYLE | SVG_STYLE => false,
            // A policy may refuse a handler or a style, or have the nonce hidden, and a style may ask for something.
            _ if count > 0 && !self.has(flag::AHEAD) => {
                let attributes = node::attributes(self.mem, node);
                let mut all = Attributes::all(self.mem, attributes);
                all.any(|(name, _)| self.names.is_judged(self.store, name))
            }
            _ => false,
        };
        let is_container = matches!(name, IFRAME | FRAME);
        if is_told && count > 0 || is_container || name == BODY {
            self.made = std::mem::take(&mut self.made).push(self.mem, Value::object(node));
        }
        let rests = is_container || name == LINK && count > 0;
        if rests && !self.has(flag::AHEAD) {
            self.stopped = Some(Rest::Quantum);
        }
    }

    /// Notes a style element that has its text for `Parser::take_made`: HTML §4.2.6, "popped off the stack".
    pub fn tell_style(&mut self, node: Ref<Node>) {
        let name = self.mem.get(node).name();
        if matches!(name, STYLE | SVG_STYLE) {
            self.made = std::mem::take(&mut self.made).push(self.mem, Value::object(node));
            if !self.has(flag::AHEAD) {
                self.stopped = self.stopped.or(Some(Rest::Quantum));
            }
        }
    }

    /// Puts the custom element in the place of the one that stands for it, on the lists of the parser too.
    pub fn insert_held(&mut self, new: Ref<Node>) {
        let (held, mut place) = (std::mem::take(&mut self.held), self.held_place);
        self.held_place = Place {
            parent: Ref::NONE,
            before: Ref::NONE,
        };
        let name = self.mem.get(held).name();
        for list in [*self.open, *self.formatting] {
            for i in (0..list.len()).rev() {
                if list.get(self.mem, i) == Some(Value::object(held)) {
                    list.set(self.mem, i, Value::object(new));
                    break;
                }
            }
        }
        self.find_current();
        for known in [&mut self.head, &mut self.form] {
            if *known == held {
                *known = new;
            }
        }
        for flag in [node_flag::OPEN, node_flag::STARTED, node_flag::NOT_ASYNC] {
            let is_set = self.mem.get(held).has(flag);
            self.mem.edit(new).set_flag(flag, is_set);
        }
        let origin = node::origin(self.mem, held);
        if origin != Value::HOLE {
            node::set_origin(self.mem, new, origin);
        }
        let count = Attributes::len(self.mem, node::attributes(self.mem, new));
        self.is_told(new, name, count);
        self.give_form(new, place.parent);
        // The page's code ran since the place was found.
        self.detach(new);
        if place
            .before
            .some()
            .is_some_and(|before| self.mem.get(before).parent() != place.parent)
        {
            place.before = Ref::NONE;
        }
        let above = |r: &Ref<Node>| self.mem.get(*r).parent().some();
        if !std::iter::successors(Some(place.parent), above).any(|r| r == new) {
            self.insert_at(new, place);
        }
    }

    /// `node` left a document's tree, or came into one, with what is in it: HTML §4.13.7 hears of it.
    pub fn moved(&mut self, node: Ref<Node>, walk: Walk) {
        if let Some(agent) = custom::of(self.mem, node)
            && node::is_connected(self.mem, node)
        {
            Agent::walk(self.mem, agent, node, walk, [Value::HOLE; 2]);
        }
    }

    /// Step 14: a control that does not lie in the form that is open now is of that form all the same. Chrome 159 gives a control
    /// of a fragment none. One that lies in the form needs no word of it.
    fn give_form(&mut self, node: Ref<Node>, parent: Ref<Node>) {
        const CONTROLS: [QName; 8] = [
            QName::html(Name::BUTTON),
            QName::html(Name::FIELDSET),
            QName::html(Name::INPUT),
            QName::html(Name::OBJECT),
            QName::html(Name::OUTPUT),
            QName::html(Name::SELECT),
            QName::html(Name::TEXTAREA),
            IMAGE,
        ];
        let Some(form) = self.form.some().filter(|_| self.context.is_none()) else {
            return;
        };
        if !CONTROLS.contains(&self.mem.get(node).name()) || self.has_template() {
            return;
        }
        let above = |r: &Ref<Node>| self.mem.get(*r).parent().some();
        if !std::iter::successors(Some(parent), above).any(|r| r == form) {
            node::control_mut(self.mem, node).form = form;
            node::control_mut(self.mem, form).set(renderer_dom::control::flag::GIVES, true);
        }
    }

    /// HTML §13.2.6.1 "insert an element at the adjusted insertion location".
    pub fn insert_at(&mut self, node: Ref<Node>, place: Place) {
        let is_second = self.mem.get(place.parent).is_a(Kind::Document) && {
            let mut child = self.mem.get(place.parent).first();
            loop {
                let Some(node) = child.some() else {
                    break false;
                };
                if self.mem.get(node).is_a(Kind::Element) {
                    break true;
                }
                child = self.mem.get(node).next();
            }
        };
        if !is_second {
            self.link(node, place);
            shadow::enters(self.store, self.mem, node);
        }
    }

    /// HTML §13.2.6.1 "insert a foreign element", and of HTML's space an HTML one, for the current start tag token.
    pub fn insert_token(&mut self, name: QName) -> Ref<Node> {
        let attributes = self.token_attributes(name);
        let origin = self.origin;
        let node = self.insert_with(name, attributes);
        if origin != Value::HOLE {
            node::set_origin(self.mem, node, origin);
        }
        if self.has(flag::TWICE) && matches!(name, SCRIPT | SVG_SCRIPT) {
            node::set_has_twice(self.mem, node);
        }
        if kinds::is_annotation(name) && self.takes_html() {
            self.mem.edit(node).set_flag(node_flag::HTML_INSIDE, true);
        }
        node
    }

    /// Whether the token's encoding attribute makes an annotation-xml element an HTML integration point.
    fn takes_html(&self) -> bool {
        self.token_value(Name::ENCODING).is_some_and(|value| {
            self.is_value(value, "text/html") || self.is_value(value, "application/xhtml+xml")
        })
    }

    /// Whether a value is an ASCII case-insensitive match for `other`, which is in lowercase.
    pub fn is_value(&self, value: Value, other: &str) -> bool {
        let mut units = [0; PIECE];
        let units = &mut units[..other.len()];
        text::len(self.store, self.mem, value) as usize == other.len() && {
            text::read(self.store, self.mem, value, 0, units);
            units
                .iter()
                .zip(other.bytes())
                .all(|(a, b)| crate::names::lower(*a) == u16::from(b))
        }
    }

    pub fn insert_html(&mut self, name: Name) -> Ref<Node> {
        self.insert_token(QName::html(name))
    }

    /// Inserts an HTML element for a start tag token with no attributes.
    pub fn insert_bare(&mut self, name: Name) -> Ref<Node> {
        self.insert_with(QName::html(name), Ref::NONE)
    }

    pub fn insert_with(&mut self, name: QName, attributes: Ref<Attributes>) -> Ref<Node> {
        let place = self.place(self.current);
        let (node, definition) = self.make(name, attributes, place.parent);
        match definition {
            // No constructor runs while a fragment is parsed.
            Some(_) if self.context.is_none() => {
                (self.held, self.held_place) = (node, place);
                self.stopped = Some(Rest::Custom);
            }
            _ => {
                if let Some(definition) = definition {
                    self.upgrade(node, definition);
                }
                if !(self.has(flag::INERT) && inert::is_script(name)) {
                    self.insert_at(node, place);
                }
            }
        }
        self.push(node, name);
        node
    }

    /// Inserts an HTML element for the token and pops it at once.
    pub fn insert_void(&mut self, name: Name) {
        self.insert_html(name);
        self.pop();
    }

    /// HTML §13.2.6.1 "insert a comment" and "insert a processing instruction", at the end of `parent` or where nodes go.
    pub fn insert_data(&mut self, token: Token, parent: Option<Ref<Node>>) -> Next {
        let place = match parent {
            Some(parent) => Place {
                parent,
                before: Ref::NONE,
            },
            None => self.place(self.current),
        };
        let document = self.mem.get(place.parent).owner();
        let node = match token {
            Token::Comment(data) => node::comment(self.mem, document, data),
            Token::Instruction(target, data) => node::instruction(self.mem, document, target, data),
            _ => unreachable!("{token:?} has no data"),
        };
        self.walked += NODE;
        self.link(node, place);
        Next::Done
    }

    pub fn stop(&mut self) {
        self.set(flag::DONE, true);
        self.stopped = Some(Rest::Done);
    }
}
