//! HTML §14.2 Parsing XML documents: what of a text comes into the document, and the page that Chrome 159 puts in front of what is not well
//! formed, which neither XML nor HTML says anything of.

use crate::Rest;
use crate::lexer::{Position, Token, Wrong};
use crate::reader::{Reader, State, Took, XMLNS};
use renderer_base::Text;
use renderer_dom::attributes::{self, Attributes};
use renderer_dom::custom;
use renderer_dom::node::flag as node_flag;
use renderer_dom::node::{self, Node};
use renderer_dom::{QName, Tree};
use renderer_heap::{Cells, Ref, Value};
use renderer_js::store::Name;
use renderer_js::text;

/// XMLDocumentParserRs: elements that lie deeper end the document.
const DEPTH: u32 = 5000;

/// The public identifiers whose documents know the entities of HTML.
const XHTML: [&str; 11] = [
    "-//W3C//DTD XHTML 1.0 Transitional//EN",
    "-//W3C//DTD XHTML 1.1//EN",
    "-//W3C//DTD XHTML 1.0 Strict//EN",
    "-//W3C//DTD XHTML 1.0 Frameset//EN",
    "-//W3C//DTD XHTML Basic 1.0//EN",
    "-//W3C//DTD XHTML 1.1 plus MathML 2.0//EN",
    "-//W3C//DTD XHTML 1.1 plus MathML 2.0 plus SVG 1.1//EN",
    "-//W3C//DTD MathML 2.0//EN",
    "-//WAPFORUM//DTD XHTML Mobile 1.0//EN",
    "-//WAPFORUM//DTD XHTML Mobile 1.1//EN",
    "-//WAPFORUM//DTD XHTML Mobile 1.2//EN",
];

fn is_script(name: QName) -> bool {
    [QName::html(Name::SCRIPT), QName::svg(Name::SCRIPT)].contains(&name)
}

fn is_style(name: QName) -> bool {
    [QName::html(Name::STYLE), QName::svg(Name::STYLE)].contains(&name)
}

impl Reader<'_> {
    fn name(&self, uri: Value, prefix: Value, local: Value) -> QName {
        let text = |of: Value| self.store.text(Name(of.as_name().expect("a name")));
        let given = |of: Value| (of != Value::name(Name::EMPTY.0)).then(|| text(of));
        let (uri, prefix) = (given(uri), given(prefix));
        QName::written(self.store, uri, prefix, text(local))
    }

    /// DOM §4.4 Interface Node, "node document" of what is made here: that of a template's contents is another.
    fn owner(&self) -> Ref<Node> {
        self.mem.get(self.current).owner()
    }

    fn append(&mut self, new: Ref<Node>) {
        node::append(self.mem, self.current, new);
    }

    /// The text that the characters go to has them.
    pub fn settles(&mut self) {
        if let Some(leaf) = std::mem::replace(&mut self.leaf, Ref::NONE).some() {
            let data = std::mem::replace(&mut self.leaf_text, Value::HOLE);
            node::set_data(self.mem, leaf, data);
        }
    }

    pub fn characters(&mut self, data: Value) {
        if self.leaf.is_none() {
            let nothing = Value::name(Name::EMPTY.0);
            self.leaf = node::text(self.mem, self.owner(), nothing);
            self.leaf_text = data;
            return self.append(self.leaf);
        }
        let before = self.leaf_text;
        self.leaf_text = text::join(self.store, self.mem, before, data).unwrap_or(before);
    }

    pub fn comment(&mut self, data: Value) {
        self.settles();
        let new = node::comment(self.mem, self.owner(), data);
        self.append(new);
    }

    pub fn cdata(&mut self, data: Value) {
        self.settles();
        let new = node::cdata_section(self.mem, self.owner(), data);
        self.append(new);
    }

    pub fn instruction(&mut self, target: &str, data: Value) {
        self.settles();
        let target = self.store.intern(Text::from(target));
        let new = node::instruction(self.mem, self.owner(), target, data);
        self.append(new);
        // It may name a style sheet.
        if self.is_shown && self.current == self.document {
            self.made = std::mem::take(&mut self.made).push(self.mem, node::value(new));
            self.stopped = Some(Rest::Quantum);
        }
    }

    pub fn doctype_ends(&mut self) -> Took {
        self.settles();
        let [name, public, system] = std::mem::take(&mut self.doctype);
        self.knows_html = !self.is_alone && XHTML.contains(&public.as_str());
        let name = self.store.intern(Text::from(name.as_str()));
        let [public, system] = [public, system].map(|of| self.text(&of));
        let new = node::doctype(self.mem, self.document, name, public, system);
        self.append(new);
        self.to(State::Content)
    }

    /// An element begins: its name as prefix, local name and namespace, the namespaces that it declares, which are those from `spaces`
    /// on, and its attributes as namespace, prefix, local name and value.
    pub fn open_element(
        &mut self,
        [prefix, local, uri]: [Value; 3],
        spaces: u32,
        attributes: &[[Value; 4]],
    ) -> Took {
        self.settles();
        let nothing = Value::name(Name::EMPTY.0);
        let own = (spaces..self.spaces.len()).step_by(2).map(|at| {
            let of = |i| self.spaces.get(self.mem, at + i).expect("inside the list");
            [of(0), of(1)]
        });
        let mut own: Vec<(String, [Value; 2])> =
            own.map(|of| (self.string(Some(of[0])), of)).collect();
        own.sort_by(|a, b| a.0.cmp(&b.0));
        let [xmlns, space] = ["xmlns", XMLNS].map(|of| self.intern(of));
        let mut pairs = Vec::with_capacity((own.len() + attributes.len()) * 2);
        for (_, [prefix, uri]) in own {
            let name = match prefix == nothing {
                true => self.name(space, nothing, xmlns),
                false => self.name(space, xmlns, prefix),
            };
            pairs.extend([name.value(), uri]);
        }
        for [uri, prefix, local, value] in attributes {
            pairs.extend([self.name(*uri, *prefix, *local).value(), *value]);
        }
        let written = self.name(uri, prefix, local);
        let (name, _) = written.apart(self.store);
        let flags = match (is_script(name), self.is_shown) {
            (true, true) => node_flag::NOT_ASYNC,
            // Nothing runs it, now or later: HTML §8.5.1 parseFromString().
            (true, false) => node_flag::NOT_ASYNC | node_flag::STARTED,
            (false, _) => 0,
        };
        self.walked += 1 + pairs.len() as u64;
        let own = Attributes::of(self.mem, &pairs, Cells::default(), false);
        let document = self.owner();
        let new = node::element(self.store, self.mem, document, written, own, flags);
        if self.waits_for(new, name) {
            (self.held, self.held_into) = (new, self.current);
            self.stopped = Some(Rest::Custom);
        } else {
            self.append(new);
            self.tells(new, name, !pairs.is_empty());
        }
        self.current = match name == QName::html(Name::TEMPLATE) {
            true => node::contents(self.mem, new).some().unwrap_or(new),
            false => new,
        };
        if self.open.len() / crate::reader::PER_OPEN >= DEPTH {
            return Err(self.wrong("Excessive node nesting."));
        }
        Ok(())
    }

    /// Whether a script defined an element of the name, whose constructor makes it: HTML §13.2.6.1 "create an element for a token". Those
    /// of a fragment are upgraded once they stand in a document.
    fn waits_for(&mut self, new: Ref<Node>, name: QName) -> bool {
        let is = QName::plain(self.store.name("is"));
        let is = Attributes::find(self.mem, node::attributes(self.mem, new), is);
        let is = is.filter(|_| name.is_html());
        let is = is.map_or(Value::HOLE, |value| match value.as_name() {
            Some(_) => value,
            None => self.intern(&self.string(Some(value))),
        });
        if is != Value::HOLE {
            custom::set_is(self.mem, new, is);
        }
        let document = self.owner();
        let Some(of) = custom::definition(self.store, self.mem, document, name, is) else {
            return false;
        };
        if !self.is_shown {
            let registry = custom::of(self.mem, new).expect("the definition's");
            custom::upgrades(self.mem, registry, new, of);
        }
        self.is_shown
    }

    /// Notes an element for `Parser::take_made`, which is asked before anything else is read where it brings a document or a sheet.
    fn tells(&mut self, new: Ref<Node>, name: QName, has_attributes: bool) {
        let is_container = [Name::IFRAME, Name::FRAME].map(QName::html).contains(&name);
        if is_container || has_attributes && !is_style(name) {
            self.made = std::mem::take(&mut self.made).push(self.mem, node::value(new));
        }
        if is_container || name == QName::html(Name::LINK) {
            self.stopped = Some(Rest::Quantum);
        }
    }

    /// An element ends that stands in the node `around`. `spaces`: how many namespaces there are without its own.
    pub fn close_element(&mut self, around: Value, spaces: u32) {
        self.settles();
        let own = self.current;
        let is_svg = self.mem.get(own).is_a(renderer_dom::Kind::Element)
            && self.mem.get(own).name() == QName::svg(Name::SVG);
        if is_svg && !node::is_outer_svg(self.mem, own) {
            self.ended = std::mem::take(&mut self.ended).push(self.mem, node::value(own));
            self.stopped = Some(Rest::Quantum);
        }
        if self.is_shown && self.held.is_none() {
            match self.mem.get(own).name() {
                name if is_script(name) => self.stopped = Some(Rest::Script(own)),
                name if is_style(name) => {
                    self.made = std::mem::take(&mut self.made).push(self.mem, node::value(own));
                    self.stopped = Some(Rest::Quantum);
                }
                _ => {}
            }
        }
        self.current = node::of_value(around);
        self.forget_spaces(spaces);
    }

    /// XMLErrors::InsertErrorMessageBlock.
    pub fn says(&mut self, wrong: &Wrong) {
        self.is_wrong = true;
        if self.is_fragment {
            return;
        }
        let html = |name: &str| QName::html(self.store.intern(Text::from(name)));
        let names = ["html", "body", "head", "style", "parsererror", "h3", "div"].map(html);
        let [html, body, head, style, error, heading, words] = names;
        let mut make = |name: QName, look: &str| {
            let new = node::element(self.store, self.mem, self.document, name, Ref::NONE, 0);
            if !look.is_empty() {
                let (look, name) = (text::of_str(self.mem, look), QName::plain(Name::STYLE));
                attributes::set(self.store, self.mem, new, name, look);
            }
            new
        };
        let block = make(
            error,
            "display: block; white-space: pre; border: 2px solid #c77; padding: 0 1em 0 1em; margin: 1em; \
             background-color: #fdd; color: black",
        );
        let first = make(heading, "");
        let said = make(words, "font-family:monospace;font-size:12px");
        let last = make(heading, "");
        let Position { row, column } = wrong.at;
        let what = format!(
            "error on line {} at column {}: {}",
            row + 1,
            column + 1,
            wrong.what
        );
        let parts = [
            (first, "This page contains the following errors:"),
            (said, &what),
            (
                last,
                "Below is a rendering of the page up to the first error.",
            ),
        ];
        for (part, words) in parts {
            node::append(self.mem, block, part);
            self.write(part, words);
        }
        let all: Vec<Ref<Node>> = node::children(self.mem, self.document).collect();
        let mut root = all.into_iter().find(|r| {
            let of = self.mem.get(*r);
            of.is_a(renderer_dom::Kind::Element)
        });
        let is_svg =
            root.filter(|root| self.mem.get(*root).name().space() == renderer_dom::Space::Svg);
        if root.is_none() || is_svg.is_some() {
            let mut make = |name: QName| {
                node::element(self.store, self.mem, self.document, name, Ref::NONE, 0)
            };
            let (outer, inner) = (make(html), make(body));
            if let Some(svg) = is_svg {
                let (head, style) = (make(head), make(style));
                node::append(self.mem, head, style);
                self.write(
                    style,
                    "html, body { height: 100% } parsererror + svg { width: 100%; height: 100% }",
                );
                node::append(self.mem, outer, head);
                node::remove(self.mem, svg);
                node::append(self.mem, inner, svg);
            }
            node::append(self.mem, outer, inner);
            node::append(self.mem, self.document, outer);
            root = Some(inner);
        }
        let root = root.expect("just made");
        let before = self.mem.get(root).first();
        node::insert(self.mem, root, block, before);
    }

    fn write(&mut self, into: Ref<Node>, words: &str) {
        let data = self.text(words);
        let new = node::text(self.mem, self.document, data);
        node::append(self.mem, into, new);
    }

    /// Reads one character more.
    pub fn takes(&mut self, c: char) -> Took {
        match self.lexer.take(c)? {
            Some(token) => self.token(token),
            None => Ok(()),
        }
    }
}

/// How a token that opens a value is kept between two steps.
pub fn quote_number(quote: Option<Token>) -> u32 {
    match quote {
        None => 0,
        Some(Token::Single) => 1,
        _ => 2,
    }
}

pub fn quote_of(number: u32) -> Option<Token> {
    match number {
        0 => None,
        1 => Some(Token::Single),
        _ => Some(Token::Double),
    }
}
