//! HTML §13.2.6.4.7 The "in body" insertion mode, the list of active formatting elements and the adoption agency.

use crate::inert;
use crate::kinds::{self, SPECIAL};
use crate::modes::is_head_tag;
use crate::state::{Mode, State, Step, flag};
use crate::tree::{Next, Place, Token};
use renderer_content::store::Name;
use renderer_dom::custom::Walk;
use renderer_dom::{Attributes, Node, QName, Tree as _, flag as node_flag, node, shadow};
use renderer_heap::{Ref, Value};
use renderer_js::object::tag;
use renderer_js::text::{self, PIECE};

const HEADINGS: [Name; 6] = [Name::H1, Name::H2, Name::H3, Name::H4, Name::H5, Name::H6];

/// The elements whose start tags only end an open p element first, and whose end tags close all that is in them.
fn is_block(tag: Name) -> bool {
    type N = Name;
    #[rustfmt::skip]
    let is = matches!(tag,
        N::ADDRESS | N::ARTICLE | N::ASIDE | N::BLOCKQUOTE | N::CENTER | N::DETAILS | N::DIALOG | N::DIR | N::DIV | N::DL
        | N::FIELDSET | N::FIGCAPTION | N::FIGURE | N::FOOTER | N::HEADER | N::HGROUP | N::MAIN | N::MENU | N::NAV | N::OL
        | N::SEARCH | N::SECTION | N::SUMMARY | N::UL);
    is
}

fn is_heading(name: QName) -> bool {
    name.is_html() && HEADINGS.contains(&name.local())
}

impl Step<'_> {
    /// HTML §13.2.6.4.7 "close a p element", if one is in button scope.
    fn close_paragraph(&mut self) {
        if self.paragraphs > 0 && self.has_in_scope_or(Name::P, &[Name::BUTTON]) {
            self.imply_end_tags(Name::P);
            self.pop_until(&[Name::P]);
        }
    }

    pub fn in_body(&mut self, token: Token) -> Next {
        match token {
            Token::Comment(_) | Token::Instruction(..) => self.insert_data(token, None),
            Token::Doctype => Next::Done,
            Token::Start(tag) => self.body_start(tag),
            Token::End(tag) => self.body_end(tag),
            Token::Eof if !self.template_modes.is_empty() => self.end_in_template(),
            Token::Eof => {
                self.stop();
                Next::Done
            }
        }
    }

    fn body_start(&mut self, tag: Name) -> Next {
        match tag {
            Name::HTML => return self.html_again(),
            _ if is_head_tag(tag) => return self.head_element(tag),
            _ if is_block(tag) => {
                self.close_paragraph();
                self.insert_html(tag);
            }
            Name::P => {
                self.close_paragraph();
                self.insert_html(tag);
            }
            Name::BODY => {
                if self.has_body() && !self.has_template() {
                    self.set(flag::FRAMESET_NOT_OK, true);
                    let body = self.node(1);
                    self.add_attributes(body);
                }
            }
            Name::FRAMESET => {
                if self.has_body() && !self.has(flag::FRAMESET_NOT_OK) {
                    let body = self.node(1);
                    self.detach(body);
                    while self.open.len() > 1 {
                        self.pop();
                    }
                    self.insert_html(tag);
                    self.mode = Mode::InFrameset;
                }
            }
            Name::H1 | Name::H2 | Name::H3 | Name::H4 | Name::H5 | Name::H6 => {
                self.close_paragraph();
                if is_heading(self.current_name) {
                    self.pop();
                }
                self.insert_html(tag);
            }
            Name::PRE | Name::LISTING => {
                self.close_paragraph();
                self.insert_html(tag);
                self.set(flag::SKIP_LF | flag::FRAMESET_NOT_OK, true);
            }
            Name::FORM => {
                if self.form.is_none() || self.has_template() {
                    self.close_paragraph();
                    self.insert_form();
                }
            }
            Name::LI | Name::DD | Name::DT => {
                self.set(flag::FRAMESET_NOT_OK, true);
                self.close_item(if tag == Name::LI {
                    &[Name::LI]
                } else {
                    &[Name::DD, Name::DT]
                });
                self.close_paragraph();
                self.insert_html(tag);
            }
            Name::PLAINTEXT => {
                self.close_paragraph();
                self.insert_html(tag);
                self.state = State::PlainText;
            }
            Name::BUTTON => {
                self.close_block(Name::BUTTON, Name::EMPTY);
                self.reconstruct_formatting();
                self.insert_html(tag);
                self.set(flag::FRAMESET_NOT_OK, true);
            }
            Name::A => {
                self.close_link();
                self.reconstruct_formatting();
                self.insert_formatting(tag);
            }
            Name::NOBR => {
                self.reconstruct_formatting();
                if self.has_in_scope(Name::NOBR) {
                    self.adopt(Name::NOBR);
                    self.reconstruct_formatting();
                }
                self.insert_formatting(tag);
            }
            _ if kinds::has(QName::html(tag), kinds::FORMATTING) => {
                self.reconstruct_formatting();
                self.insert_formatting(tag);
            }
            _ if self.has(flag::INERT) && inert::is_plugin(tag) => {}
            Name::APPLET | Name::MARQUEE | Name::OBJECT => {
                self.reconstruct_formatting();
                self.insert_html(tag);
                self.insert_marker();
                self.set(flag::FRAMESET_NOT_OK, true);
            }
            Name::TABLE => {
                if !self.mem.get(self.mode_document()).has(node_flag::QUIRKS) {
                    self.close_paragraph();
                }
                self.insert_html(tag);
                self.set(flag::FRAMESET_NOT_OK, true);
                self.mode = Mode::InTable;
            }
            Name::AREA
            | Name::BR
            | Name::EMBED
            | Name::IMAGE
            | Name::IMG
            | Name::KEYGEN
            | Name::WBR => {
                self.reconstruct_formatting();
                // "Change the token's tag name to "img" and reprocess it. (Don't ask.)"
                self.insert_void(if tag == Name::IMAGE { Name::IMG } else { tag });
                self.set(flag::FRAMESET_NOT_OK, true);
            }
            Name::INPUT => {
                // The standard ignores the token in a fragment whose context is a select element; Chrome 159 inserts it.
                self.close_select();
                self.reconstruct_formatting();
                self.insert_void(tag);
                if !self.is_hidden_input() {
                    self.set(flag::FRAMESET_NOT_OK, true);
                }
            }
            Name::PARAM | Name::SOURCE | Name::TRACK => self.insert_void(tag),
            Name::HR => {
                self.close_paragraph();
                if self.has_in_scope(Name::SELECT) {
                    self.imply_end_tags(Name::EMPTY);
                }
                self.insert_void(tag);
                self.set(flag::FRAMESET_NOT_OK, true);
            }
            Name::TEXTAREA => {
                self.insert_text_element(tag, State::RcData);
                self.set(flag::SKIP_LF | flag::FRAMESET_NOT_OK, true);
            }
            Name::XMP => {
                self.close_paragraph();
                self.reconstruct_formatting();
                self.set(flag::FRAMESET_NOT_OK, true);
                self.insert_text_element(tag, State::RawText);
            }
            Name::IFRAME => {
                self.set(flag::FRAMESET_NOT_OK, true);
                self.insert_text_element(tag, State::RawText);
            }
            Name::NOEMBED => {
                self.insert_text_element(tag, State::RawText);
            }
            Name::NOSCRIPT if self.has(flag::SCRIPTING) => {
                self.insert_text_element(tag, State::RawText);
            }
            Name::SELECT => {
                if self.is_context(Name::SELECT) || self.close_select() {
                    return Next::Done;
                }
                self.reconstruct_formatting();
                self.insert_html(tag);
                self.set(flag::FRAMESET_NOT_OK, true);
            }
            Name::OPTION | Name::OPTGROUP => {
                if self.has_in_scope(Name::SELECT) {
                    self.imply_end_tags(if tag == Name::OPTION {
                        Name::OPTGROUP
                    } else {
                        Name::EMPTY
                    });
                } else if self.is_current(Name::OPTION) {
                    self.pop();
                }
                self.reconstruct_formatting();
                self.insert_html(tag);
            }
            Name::RB | Name::RTC | Name::RP | Name::RT => {
                if self.has_in_scope(Name::RUBY) {
                    self.imply_end_tags(if matches!(tag, Name::RP | Name::RT) {
                        Name::RTC
                    } else {
                        Name::EMPTY
                    });
                }
                self.insert_html(tag);
            }
            Name::MATH | Name::SVG => {
                self.reconstruct_formatting();
                self.insert_token(if tag == Name::SVG {
                    QName::svg(tag)
                } else {
                    QName::math(tag)
                });
                if self.has(flag::SELF_CLOSING) {
                    self.pop();
                }
            }
            Name::CAPTION
            | Name::COL
            | Name::COLGROUP
            | Name::FRAME
            | Name::HEAD
            | Name::TBODY
            | Name::TD
            | Name::TFOOT
            | Name::TH
            | Name::THEAD
            | Name::TR => {}
            _ => {
                self.reconstruct_formatting();
                self.insert_html(tag);
            }
        }
        Next::Done
    }

    /// Whether the second element on the stack is a body element.
    fn has_body(&self) -> bool {
        self.open.len() > 1 && self.name(1) == QName::html(Name::BODY)
    }

    fn is_context(&self, name: Name) -> bool {
        self.context
            .some()
            .is_some_and(|context| self.mem.get(context).name() == QName::html(name))
    }

    /// Closes the select element in scope, if there is one. Whether there was.
    fn close_select(&mut self) -> bool {
        let has_select = self.has_in_scope(Name::SELECT);
        if has_select {
            self.pop_until(&[Name::SELECT]);
        }
        has_select
    }

    pub fn is_hidden_input(&self) -> bool {
        self.token_value(Name::TYPE)
            .is_some_and(|value| self.is_value(value, "hidden"))
    }

    /// Inserts a form element for the token, which becomes the form element pointer's outside template contents.
    pub fn insert_form(&mut self) {
        let form = self.insert_html(Name::FORM);
        if !self.has_template() {
            self.form = form;
        }
    }

    /// The loop of the start tags "li", "dd" and "dt": closes the last element of `names`, unless another special one stands
    /// before it that is no address, div or p.
    #[inline(never)]
    fn close_item(&mut self, names: &[Name]) {
        for at in (0..self.open.len()).rev() {
            let name = self.name(at);
            self.walked += 1;
            if name.is_html() && names.contains(&name.local()) {
                self.imply_end_tags(name.local());
                return self.pop_until(&[name.local()]);
            }
            let is_passed =
                name.is_html() && matches!(name.local(), Name::ADDRESS | Name::DIV | Name::P);
            if kinds::has(name, SPECIAL) && !is_passed {
                return;
            }
        }
    }

    fn body_end(&mut self, tag: Name) -> Next {
        match tag {
            Name::TEMPLATE => return self.end_template(),
            Name::BODY | Name::HTML => {
                if self.has_in_scope(Name::BODY) {
                    self.mode = Mode::AfterBody;
                    if tag == Name::HTML {
                        return Next::Again;
                    }
                }
            }
            Name::BUTTON | Name::LISTING | Name::PRE | Name::SELECT => {
                self.close_block(tag, Name::EMPTY);
            }
            _ if is_block(tag) => {
                self.close_block(tag, Name::EMPTY);
            }
            Name::FORM => self.end_form(),
            Name::P => {
                if self.paragraphs == 0 || !self.has_in_scope_or(Name::P, &[Name::BUTTON]) {
                    self.insert_bare(Name::P);
                }
                self.close_paragraph();
            }
            Name::LI => {
                if self.has_in_scope_or(Name::LI, &[Name::OL, Name::UL]) {
                    self.imply_end_tags(Name::LI);
                    self.pop_until(&[Name::LI]);
                }
            }
            Name::DD | Name::DT => {
                self.close_block(tag, tag);
            }
            Name::H1 | Name::H2 | Name::H3 | Name::H4 | Name::H5 | Name::H6 => {
                if self.has_one_in_scope(&HEADINGS) {
                    self.imply_end_tags(Name::EMPTY);
                    self.pop_until(&HEADINGS);
                }
            }
            _ if kinds::has(QName::html(tag), kinds::FORMATTING) => self.adopt(tag),
            Name::APPLET | Name::MARQUEE | Name::OBJECT => {
                if self.close_block(tag, Name::EMPTY) {
                    self.clear_formatting();
                }
            }
            Name::BR => {
                self.reconstruct_formatting();
                self.insert_bare(Name::BR);
                self.pop();
                self.set(flag::FRAMESET_NOT_OK, true);
            }
            _ => self.end_any(tag),
        }
        Next::Done
    }

    /// Closes the HTML element `tag` if it is in scope, with implied end tags but for `but`. Whether it was.
    fn close_block(&mut self, tag: Name, but: Name) -> bool {
        let is_open = self.has_in_scope(tag);
        if is_open {
            self.imply_end_tags(but);
            self.pop_until(&[tag]);
        }
        is_open
    }

    #[inline(never)]
    fn end_form(&mut self) {
        if self.has_template() {
            // The standard closes the form with what is open in it; Chrome 159 stops at the first special element.
            return self.end_any(Name::FORM);
        }
        let form = std::mem::replace(&mut self.form, Ref::NONE);
        let Some(form) = form.some() else { return };
        let Some(at) = self.find_open(form) else {
            return;
        };
        if self.is_in_scope(at) {
            self.imply_end_tags(Name::EMPTY);
            self.remove_open(at);
        }
    }

    /// "Any other end tag".
    #[inline(never)]
    fn end_any(&mut self, tag: Name) {
        let tag = QName::html(tag);
        for at in (0..self.open.len()).rev() {
            let name = self.name(at);
            self.walked += 1;
            if name == tag {
                self.imply_end_tags(tag.local());
                while self.open.len() > at {
                    self.pop();
                }
                return;
            }
            if kinds::has(name, SPECIAL) {
                return;
            }
        }
    }

    // HTML §13.2.4.3 The list of active formatting elements.

    fn formatted(&self, at: u32) -> (Ref<Node>, Ref<Attributes>) {
        let get = |at| {
            self.formatting
                .get(self.mem, at)
                .expect("inside the list of formatting elements")
        };
        let attributes = get(at + 1).as_handle::<{ tag::STATE }, _>();
        (node::of_value(get(at)), attributes.unwrap_or(Ref::NONE))
    }

    fn set_formatted(&mut self, at: u32, node: Ref<Node>) {
        self.formatting.set(self.mem, at, node::value(node));
    }

    fn insert_formatting(&mut self, tag: Name) {
        let node = self.insert_html(tag);
        let attributes = node::attributes(self.mem, node);
        self.push_formatting(QName::html(tag), node, attributes);
    }

    /// "Push onto the list of active formatting elements", with the Noah's Ark clause.
    fn push_formatting(&mut self, name: QName, node: Ref<Node>, attributes: Ref<Attributes>) {
        let (mut at, mut same) = (self.formatting.len(), 0);
        while at > 0 {
            at -= 2;
            let (other, theirs) = self.formatted(at);
            if other.is_none() {
                break;
            }
            self.walked += 1;
            if self.mem.get(other).name() == name && self.are_same(attributes, theirs) {
                same += 1;
                // The list never holds more than three, so the third from the end is the earliest.
                if same == 3 {
                    self.remove_formatted(at);
                    break;
                }
            }
        }
        let attributes = Value::handle::<{ tag::STATE }, _>(attributes);
        self.formatting =
            std::mem::take(&mut self.formatting).extend(self.mem, [node::value(node), attributes]);
    }

    fn are_same(&mut self, a: Ref<Attributes>, b: Ref<Attributes>) -> bool {
        let count = Attributes::len(self.mem, a);
        self.walked += u64::from(count);
        a == b
            || count == Attributes::len(self.mem, b)
                && Attributes::all(self.mem, a).all(|(name, value)| {
                    Attributes::find(self.mem, b, name)
                        .is_some_and(|other| self.is_same_text(value, other))
                })
    }

    fn is_same_text(&self, a: Value, b: Value) -> bool {
        if a == b {
            return true;
        }
        let length = text::len(self.store, self.mem, a);
        if length != text::len(self.store, self.mem, b) {
            return false;
        }
        let ([mut x, mut y], mut at) = ([[0; PIECE]; 2], 0);
        while at < length {
            let count = (PIECE as u32).min(length - at);
            let (x, y) = (&mut x[..count as usize], &mut y[..count as usize]);
            text::read(self.store, self.mem, a, at, x);
            text::read(self.store, self.mem, b, at, y);
            if x != y {
                return false;
            }
            at += count;
        }
        true
    }

    #[inline(never)]
    fn remove_formatted(&mut self, at: u32) {
        self.settled = false;
        for i in at + 2..self.formatting.len() {
            let later = self.formatting.get(self.mem, i).expect("inside the list");
            self.formatting.set(self.mem, i - 2, later);
        }
        self.walked += u64::from(self.formatting.len() - at);
        let length = self.formatting.len() - 2;
        self.formatting = std::mem::take(&mut self.formatting).cut(self.mem, length);
    }

    #[inline(never)]
    fn find_formatted(&mut self, node: Ref<Node>) -> Option<u32> {
        let mut at = self.formatting.len();
        while at > 0 {
            at -= 2;
            self.walked += 1;
            if self.formatted(at).0 == node {
                return Some(at);
            }
        }
        None
    }

    fn is_open(&self, node: Ref<Node>) -> bool {
        self.mem.get(node).has(node_flag::OPEN)
    }

    /// "Reconstruct the active formatting elements"
    pub fn reconstruct_formatting(&mut self) {
        if std::mem::replace(&mut self.settled, true) {
            return;
        }
        let mut at = self.formatting.len();
        while at > 0 {
            let (node, _) = self.formatted(at - 2);
            if node.is_none() || self.is_open(node) {
                break;
            }
            at -= 2;
            self.walked += 1;
        }
        while at < self.formatting.len() {
            let (node, attributes) = self.formatted(at);
            let name = self.mem.get(node).name();
            let new = self.insert_with(name, attributes);
            self.set_formatted(at, new);
            at += 2;
        }
    }

    /// The last entry between the end of the list and its last marker that is an element `name`.
    fn last_formatted(&mut self, name: Name) -> Option<u32> {
        let mut at = self.formatting.len();
        while at > 0 {
            at -= 2;
            self.walked += 1;
            let (node, _) = self.formatted(at);
            if node.is_none() {
                return None;
            }
            if self.mem.get(node).name() == QName::html(name) {
                return Some(at);
            }
        }
        None
    }

    /// The first part of the rules for the start tag "a": an open link ends.
    #[inline(never)]
    fn close_link(&mut self) {
        let Some(at) = self.last_formatted(Name::A) else {
            return;
        };
        let (link, _) = self.formatted(at);
        self.adopt(Name::A);
        if let Some(at) = self.find_formatted(link) {
            self.remove_formatted(at);
        }
        if self.is_open(link) {
            let at = self.find_open(link).expect("its flag says it is open");
            self.remove_open(at);
        }
    }

    /// HTML §13.2.6.4.7 "adoption agency algorithm", for the tag name `subject`.
    pub fn adopt(&mut self, subject: Name) {
        if self.is_current(subject) {
            let last = self.formatting.len().checked_sub(2);
            let entry = last.map(|last| self.formatted(last).0);
            if entry == Some(self.current) {
                // Most tags are nested well: the steps below come to this.
                // What stood before the element in the list was open or a marker when it came, and is still.
                let settled = self.settled;
                self.pop();
                let length = self.formatting.len() - 2;
                self.formatting = std::mem::take(&mut self.formatting).cut(self.mem, length);
                self.settled = settled;
                return;
            }
            if self.find_formatted(self.current).is_none() {
                return self.pop();
            }
        }
        for _ in 0..8 {
            let Some(at) = self.last_formatted(subject) else {
                return self.end_any(subject);
            };
            let (formatting, _) = self.formatted(at);
            if !self.is_open(formatting) {
                return self.remove_formatted(at);
            }
            let open = self
                .find_open(formatting)
                .expect("its flag says it is open");
            if !self.is_in_scope(open) {
                return;
            }
            let block = (open + 1..self.open.len()).find(|i| kinds::has(self.name(*i), SPECIAL));
            let Some(block) = block else {
                while self.open.len() > open {
                    self.pop();
                }
                return self.remove_formatted(at);
            };
            self.adopt_once(at, open, block);
        }
    }

    /// The outer loop's steps from "Let commonAncestor" on: `at` is the formatting element's entry in the list, `open` its
    /// place on the stack and `block` the furthest block's.
    #[inline(never)]
    fn adopt_once(&mut self, at: u32, open: u32, block: u32) {
        let (formatting, attributes) = self.formatted(at);
        let ancestor = self.node(open - 1);
        let furthest = self.node(block);
        let mut last = furthest;
        // The bookmark is a place in the list: what stands there and behind it follows the new element.
        let (mut bookmark, mut is_moved) = (at, false);
        let mut taken = 0;
        for (count, i) in (open + 1..block).rev().enumerate() {
            let node = self.node(i);
            let mut entry = self.find_formatted(node);
            if let (true, Some(at)) = (count >= 3, entry) {
                self.remove_formatted(at);
                bookmark -= if at < bookmark { 2 } else { 0 };
                entry = None;
            }
            let Some(entry) = entry else {
                self.remove_open(i);
                taken += 1;
                continue;
            };
            let name = self.mem.get(node).name();
            let theirs = self.formatted(entry).1;
            let new = self.create(name, theirs, ancestor);
            self.set_formatted(entry, new);
            self.open.set(self.mem, i, node::value(new));
            self.left(node, name);
            self.entered(name);
            if !is_moved {
                (bookmark, is_moved) = (entry + 2, true);
            }
            self.detach(last);
            node::append(self.mem, new, last);
            last = new;
        }
        self.detach(last);
        let place = self.place(ancestor);
        self.insert_at(last, place);
        self.moved(last, Walk::Entered);

        let name = self.mem.get(formatting).name();
        let new = self.create(name, attributes, furthest);
        let mut child = self.mem.get(furthest).first();
        while let Some(node) = child.some() {
            child = self.mem.get(node).next();
            self.detach(node);
            node::append(self.mem, new, node);
            self.walked += 4;
        }
        let place = Place {
            parent: furthest,
            before: Ref::NONE,
        };
        self.insert_at(new, place);
        self.moved(new, Walk::Entered);

        let at = self
            .find_formatted(formatting)
            .expect("only elements between it and the block were taken from the list");
        self.remove_formatted(at);
        bookmark -= if at < bookmark { 2 } else { 0 };
        self.insert_formatted(bookmark, new, attributes);
        self.remove_open(open);
        // The formatting element and what was taken from between stood above the block.
        self.insert_open(block - taken, new, name);
    }

    pub fn detach(&mut self, node: Ref<Node>) {
        if !self.mem.get(node).parent().is_none() {
            self.moved(node, Walk::Left);
            shadow::child_changes(self.store, self.mem, node);
            shadow::leaves(self.store, self.mem, node);
            node::remove(self.mem, node);
        }
    }

    fn insert_formatted(&mut self, at: u32, node: Ref<Node>, attributes: Ref<Attributes>) {
        let attributes = Value::handle::<{ tag::STATE }, _>(attributes);
        let list =
            std::mem::take(&mut self.formatting).extend(self.mem, [Value::HOLE, Value::HOLE]);
        for i in (at..list.len() - 2).rev() {
            let later = list.get(self.mem, i).expect("inside the list");
            list.set(self.mem, i + 2, later);
        }
        list.set(self.mem, at, node::value(node));
        list.set(self.mem, at + 1, attributes);
        self.walked += u64::from(list.len() - at);
        self.formatting = list;
    }

    fn insert_open(&mut self, at: u32, node: Ref<Node>, name: QName) {
        let list = std::mem::take(&mut self.open).push(self.mem, Value::HOLE);
        for i in (at..list.len() - 1).rev() {
            let below = list.get(self.mem, i).expect("inside the stack");
            list.set(self.mem, i + 1, below);
        }
        list.set(self.mem, at, node::value(node));
        self.walked += u64::from(list.len() - at);
        self.open = list;
        self.entered(name);
        self.find_current();
    }
}
