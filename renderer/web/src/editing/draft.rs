//! What a command of the person makes of the tree, worked out before the tree has any of it: the nodes as the changes so far leave them, and
//! what a caret meets among them. Blink's CompositeEditCommand lays the page out again between its steps; here a command asks the layout once,
//! before the first, and what stands beside what is read from the nodes and from the styles that they had then. So the whole of a command is
//! one step of the path, and its changes are a list that is applied, and taken back by `undo`.
//!
//! Residual. Not covered: a node that has another `display` or `white-space` where a command puts it than where it stood. The next diff builds:
//! the style of a moved node, from the resolver, for the new place. Absence shows as: a space that goes missing in a moved text.

use crate::state::States;
use renderer_dom::attributes::Attributes;
use renderer_dom::node::Node;
use renderer_dom::ranges::Point;
use renderer_dom::{Kind, QName, Tree, ranges};
use renderer_heap::Ref;
use renderer_js::text;
use renderer_layout::style::word;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

pub const NO_BREAK_SPACE: u16 = 0xA0;
const LINE_FEED: u16 = 0x0A;

/// A node of the tree, or one that the command makes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Id {
    Own(Ref<Node>),
    New(u32),
}

/// A place: before a unit of a text, or in a parent before a child, or behind the last.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spot {
    Text(Id, u32),
    Gap(Id, Option<Id>),
}

/// A node that is made.
#[derive(Clone, Debug)]
pub enum New {
    Text,
    /// An HTML element of this name, with the attributes of the other but for these, and with these.
    Element {
        name: &'static str,
        like: Option<Id>,
    },
}

/// A change of the tree. Those of a command are applied in their order, and taken back in the other.
#[derive(Clone, Debug)]
pub enum Change {
    /// The node has no parent and goes there.
    In {
        node: Id,
        parent: Id,
        before: Option<Id>,
    },
    /// The node leaves that place.
    Out {
        node: Id,
        parent: Id,
        before: Option<Id>,
    },
    Text {
        node: Id,
        at: u32,
        old: Vec<u16>,
        new: Vec<u16>,
    },
    /// An attribute, of no namespace.
    Says {
        node: Id,
        name: String,
        old: Option<String>,
        new: Option<String>,
    },
}

/// What a caret comes by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Meet {
    Unit(Id, u32),
    /// A `br`, or a line feed that is kept.
    Break(Id, Option<u32>),
    /// One thing with what is in it. `is_apart`: it is a block of its own.
    Atom(Id, bool),
    /// A block begins.
    Into(Id),
    /// One ends.
    Out(Id),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Show {
    Nothing,
    Inline,
    Break,
    Atom(bool),
    Block,
}

#[derive(Clone, Copy, Default, Debug)]
struct Links {
    parent: Option<Id>,
    previous: Option<Id>,
    next: Option<Id>,
    first: Option<Id>,
    last: Option<Id>,
}

pub struct Draft<'a> {
    pub states: States<'a>,
    /// The style that an element of the tree has.
    style: &'a dyn Fn(Ref<Node>) -> Arc<renderer_css::style::Style>,
    /// How high the box of one is.
    pub height: &'a dyn Fn(Ref<Node>) -> f64,
    /// The host that is edited, out of which nothing goes.
    pub host: Id,
    /// Whether that has texts alone: `plaintext-only`.
    pub is_plain_text: bool,
    pub made: Vec<New>,
    pub changes: Vec<Change>,
    links: HashMap<Id, Links>,
    texts: RefCell<HashMap<Id, Rc<Vec<u16>>>>,
    /// Which nodes of the tree are in the document, which no change of the plan alters.
    connected: RefCell<HashMap<Ref<Node>, bool>>,
    says: HashMap<(Id, String), Option<String>>,
    /// How many nodes and units were looked at.
    pub work: std::cell::Cell<u64>,
}

/// What names stand for, in HTML's own style sheet, for a node that has no style yet.
fn show_of(name: &str) -> Show {
    match name {
        "br" => Show::Break,
        "hr" => Show::Atom(true),
        "img" | "input" | "textarea" | "select" | "meter" | "progress" | "iframe" | "canvas"
        | "video" | "audio" | "object" | "embed" => Show::Atom(false),
        "head" | "script" | "style" | "template" | "title" | "meta" | "link" | "base"
        | "noscript" | "datalist" => Show::Nothing,
        "div" | "p" | "li" | "ul" | "ol" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
        | "blockquote" | "pre" | "address" | "dl" | "dt" | "dd" | "section" | "article"
        | "aside" | "center" | "details" | "dir" | "fieldset" | "figcaption" | "figure"
        | "footer" | "form" | "header" | "hgroup" | "listing" | "main" | "menu" | "nav"
        | "summary" | "xmp" | "table" | "caption" | "tbody" | "thead" | "tfoot" | "tr" | "td"
        | "th" => Show::Block,
        _ => Show::Inline,
    }
}

pub fn is_space(unit: u16) -> bool {
    matches!(unit, 0x20 | 0x09 | LINE_FEED)
}

impl<'a> Draft<'a> {
    pub fn new(
        states: States<'a>,
        style: &'a dyn Fn(Ref<Node>) -> Arc<renderer_css::style::Style>,
        height: &'a dyn Fn(Ref<Node>) -> f64,
        host: Ref<Node>,
    ) -> Draft<'a> {
        Draft {
            states,
            style,
            height,
            host: Id::Own(host),
            is_plain_text: false,
            made: Vec::new(),
            changes: Vec::new(),
            links: HashMap::new(),
            connected: RefCell::new(HashMap::new()),
            texts: RefCell::default(),
            says: HashMap::new(),
            work: std::cell::Cell::new(0),
        }
    }

    fn links(&self, id: Id) -> Links {
        if let Some(links) = self.links.get(&id) {
            return *links;
        }
        let Id::Own(r) = id else {
            return Links::default();
        };
        let node = self.states.mem.get(r);
        let own = |r: Ref<Node>| r.some().map(Id::Own);
        Links {
            parent: own(node.parent()),
            previous: own(node.previous()),
            next: own(node.next()),
            first: own(node.first()),
            last: own(node.last()),
        }
    }

    fn edit(&mut self, id: Id, change: impl FnOnce(&mut Links)) {
        let mut links = self.links(id);
        change(&mut links);
        self.links.insert(id, links);
    }

    pub fn parent(&self, id: Id) -> Option<Id> {
        self.links(id).parent
    }

    pub fn next(&self, id: Id) -> Option<Id> {
        self.links(id).next
    }

    pub fn previous(&self, id: Id) -> Option<Id> {
        self.links(id).previous
    }

    pub fn first(&self, id: Id) -> Option<Id> {
        self.links(id).first
    }

    pub fn last(&self, id: Id) -> Option<Id> {
        self.links(id).last
    }

    pub fn kids(&self, id: Id) -> Vec<Id> {
        std::iter::successors(self.first(id), |id| self.next(*id)).collect()
    }

    /// The node and those around it, up to the host.
    pub fn path(&self, id: Id) -> Vec<Id> {
        let host = self.host;
        std::iter::successors(Some(id), |id| self.parent(*id).filter(|_| *id != host)).collect()
    }

    pub fn is_in(&self, id: Id, around: Id) -> bool {
        let mut at = Some(id);
        while let Some(id) = at {
            if id == around {
                return true;
            }
            at = self.parent(id);
        }
        false
    }

    /// Whether the node is in the host still.
    pub fn is_there(&self, id: Id) -> bool {
        self.is_in(id, self.host)
    }

    pub fn is_text(&self, id: Id) -> bool {
        match id {
            Id::Own(r) => self.states.mem.get(r).is_a(Kind::Text),
            Id::New(at) => matches!(self.made[at as usize], New::Text),
        }
    }

    pub fn is_element(&self, id: Id) -> bool {
        match id {
            Id::Own(r) => self.states.mem.get(r).is_a(Kind::Element),
            Id::New(at) => matches!(self.made[at as usize], New::Element { .. }),
        }
    }

    /// Whether it is an HTML element of one of these names.
    pub fn is(&self, id: Id, names: &[&str]) -> bool {
        match id {
            Id::Own(r) => self.is_element(id) && self.states.is_one(r, names),
            Id::New(at) => match &self.made[at as usize] {
                New::Element {
                    like: Some(like), ..
                } => self.is(*like, names),
                New::Element { name, .. } => names.contains(name),
                New::Text => false,
            },
        }
    }

    pub fn text(&self, id: Id) -> Rc<Vec<u16>> {
        if let Some(text) = self.texts.borrow().get(&id) {
            return text.clone();
        }
        let found = match id {
            Id::Own(r) => {
                let (store, mem) = (self.states.store, self.states.mem);
                text::units(store, mem, mem.get(r).data())
            }
            Id::New(_) => Vec::new(),
        };
        self.work.set(self.work.get() + found.len() as u64 / 16);
        let found = Rc::new(found);
        self.texts.borrow_mut().insert(id, found.clone());
        found
    }

    pub fn length(&self, id: Id) -> u32 {
        self.text(id).len() as u32
    }

    /// What an attribute says.
    pub fn attribute(&self, id: Id, name: &str) -> Option<String> {
        if !self.is_element(id) {
            return None;
        }
        if let Some(said) = self.says.get(&(id, name.to_owned())) {
            return said.clone();
        }
        match id {
            Id::Own(_) => self.own_attribute(id, name),
            Id::New(at) => match &self.made[at as usize] {
                New::Element {
                    like: Some(like), ..
                } => self.own_attribute(*like, name),
                _ => None,
            },
        }
    }

    /// What a node of the tree itself has, before the plan.
    fn own_attribute(&self, id: Id, name: &str) -> Option<String> {
        let Id::Own(r) = id else {
            unreachable!("what is copied is of the tree");
        };
        self.states.text(r, name)
    }

    /// Whether a person may change what is in it: HTML §6.8.4 "editable".
    pub fn is_edited(&self, id: Id) -> bool {
        let mut at = Some(id);
        while let Some(id) = at {
            if id == self.host {
                return true;
            }
            if let Id::Own(r) = id
                && self.is_element(id)
                && let Some(said) = self.states.says_edited(r)
            {
                return said;
            }
            at = self.parent(id);
        }
        false
    }

    pub fn computed(&self, id: Id) -> Option<Arc<renderer_css::style::Style>> {
        match id {
            Id::Own(r) if self.is_element(id) && !self.is_fresh(id) => Some((self.style)(r)),
            Id::Own(_) if !self.is_text(id) && !self.is_element(id) => None,
            Id::New(at) => match &self.made[at as usize] {
                New::Element {
                    like: Some(like), ..
                } => self.computed(*like),
                _ => self.parent(id).and_then(|id| self.computed(id)),
            },
            _ => self.parent(id).and_then(|id| self.computed(id)),
        }
    }

    pub fn show(&self, id: Id) -> Show {
        const LEAVES: [&str; 13] = [
            "input", "textarea", "select", "meter", "progress", "img", "iframe", "canvas", "video",
            "audio", "object", "embed", "hr",
        ];
        self.work.set(self.work.get() + 1);
        if id == self.host {
            return Show::Block;
        }
        if self.is_text(id) {
            return Show::Inline;
        }
        let r = match id {
            Id::New(at) => {
                return match &self.made[at as usize] {
                    New::Element {
                        like: Some(like), ..
                    } => self.show(*like),
                    New::Element { name, .. } => show_of(name),
                    New::Text => Show::Inline,
                };
            }
            Id::Own(_) if !self.is_element(id) => return Show::Nothing,
            Id::Own(_) if self.is_fresh(id) => {
                let show = show_of(&self.name(id));
                let is_shut = self.attribute(id, "contenteditable");
                let is_shut = is_shut.is_some_and(|says| says.eq_ignore_ascii_case("false"));
                return match show {
                    Show::Block if is_shut => Show::Atom(true),
                    Show::Inline if is_shut => Show::Atom(false),
                    show => show,
                };
            }
            Id::Own(r) => r,
        };
        let style = (self.style)(r);
        let display = word(&style, "display");
        if display == "none" {
            return Show::Nothing;
        }
        if self.is(id, &["br"]) {
            return Show::Break;
        }
        let is_apart = !display.starts_with("inline") && display != "contents" && display != "ruby";
        if self.is(id, &LEAVES) || self.states.says_edited(r) == Some(false) {
            return Show::Atom(is_apart);
        }
        match is_apart {
            true => Show::Block,
            false => Show::Inline,
        }
    }

    pub fn is_inline_host(&self) -> bool {
        let style = self.computed(self.host);
        style.is_some_and(|style| word(&style, "display") == "inline")
    }

    /// Whether it is a block that is not edited, which no caret stands beside.
    pub fn is_island(&self, id: Id) -> bool {
        self.show(id) == Show::Atom(true) && self.first(id).is_some()
    }

    pub fn is_block(&self, id: Id) -> bool {
        self.show(id) == Show::Block
    }

    /// The nearest block around a node, or itself.
    pub fn block(&self, id: Id) -> Id {
        let up = |id: &Id| self.parent(*id).filter(|_| *id != self.host);
        let mut path = std::iter::successors(Some(id), up);
        path.find(|id| self.is_block(*id)).unwrap_or(self.host)
    }

    pub fn is_cell(&self, id: Id) -> bool {
        self.is(id, &["td", "th"])
    }

    /// What keeps its place in a table though all in it goes.
    pub fn is_of_table(&self, id: Id) -> bool {
        self.is(
            id,
            &[
                "td", "th", "tr", "tbody", "thead", "tfoot", "caption", "col", "colgroup",
            ],
        )
    }

    pub fn is_item(&self, id: Id) -> bool {
        self.is(id, &["li"])
    }

    pub fn is_list(&self, id: Id) -> bool {
        self.is(id, &["ul", "ol"])
    }

    /// Whether spaces of a text collapse, and whether its line feeds are kept.
    pub fn spaces(&self, id: Id) -> (bool, bool) {
        // An element that is not in the page yet has it from its `style`, its name or what is around it.
        const NAMES: [&str; 5] = ["pre", "listing", "xmp", "plaintext", "textarea"];
        let own = |id: &Id| {
            let said = self
                .is_restyled(*id)
                .then(|| self.says_spaces(*id))
                .flatten();
            let by_name = || {
                let is_kept = self.origin(*id).is_none() && self.is(*id, &NAMES);
                is_kept.then(|| "preserve".to_owned())
            };
            let computed = || {
                let style = self.origin(*id).and_then(|_| self.computed(*id))?;
                Some(word(&style, "white-space-collapse").to_owned())
            };
            said.or_else(by_name).or_else(computed)
        };
        let path = std::iter::successors(Some(id), |id| self.parent(*id));
        let mut path = path.filter(|id| self.is_element(*id));
        let collapses = path.find_map(|id| own(&id));
        let collapses = collapses.as_deref().unwrap_or("collapse");
        let keeps = matches!(collapses, "preserve" | "break-spaces");
        (!keeps, keeps || collapses == "preserve-breaks")
    }

    /// The node that a place is in.
    pub fn around(&self, spot: Spot) -> Id {
        match spot {
            Spot::Text(id, _) => self.parent(id).unwrap_or(self.host),
            Spot::Gap(id, _) => id,
        }
    }

    /// The text or the parent of a place.
    pub fn holder(&self, spot: Spot) -> Id {
        match spot {
            Spot::Text(id, _) | Spot::Gap(id, _) => id,
        }
    }

    pub fn before(&self, id: Id) -> Spot {
        Spot::Gap(self.parent(id).expect("a node in the host"), Some(id))
    }

    pub fn behind(&self, id: Id) -> Spot {
        Spot::Gap(self.parent(id).expect("a node in the host"), self.next(id))
    }

    /// The first place in a node.
    pub fn start_of(&self, id: Id) -> Spot {
        match self.is_text(id) {
            true => Spot::Text(id, 0),
            false => Spot::Gap(id, self.first(id)),
        }
    }

    /// The same, or before one that holds none: FirstPositionInOrBeforeNode.
    pub fn start_of_content(&self, id: Id) -> Spot {
        match self.show(id) {
            Show::Atom(_) | Show::Break => self.before(id),
            _ => self.start_of(id),
        }
    }

    pub fn end_of_content(&self, id: Id) -> Spot {
        match self.show(id) {
            Show::Atom(_) | Show::Break => self.behind(id),
            _ => self.end_of(id),
        }
    }

    pub fn end_of(&self, id: Id) -> Spot {
        match self.is_text(id) {
            true => Spot::Text(id, self.length(id)),
            false => Spot::Gap(id, None),
        }
    }

    /// The next thing from a place on, seen or not, and the place behind it. None at the end of the host.
    fn raw_next(&self, mut at: Spot) -> Option<(Meet, Spot)> {
        loop {
            self.work.set(self.work.get() + 1);
            at = match at {
                Spot::Text(id, unit) if unit < self.length(id) => {
                    let behind = Spot::Text(id, unit + 1);
                    let is_feed = self.text(id)[unit as usize] == LINE_FEED;
                    return Some(match is_feed && self.spaces(id).1 {
                        true => (Meet::Break(id, Some(unit)), behind),
                        false => (Meet::Unit(id, unit), behind),
                    });
                }
                Spot::Text(id, _) => self.behind(id),
                Spot::Gap(id, None) if id == self.host => return None,
                Spot::Gap(id, None) => match self.is_block(id) {
                    true => return Some((Meet::Out(id), self.behind(id))),
                    false => self.behind(id),
                },
                Spot::Gap(_, Some(id)) if self.is_text(id) => Spot::Text(id, 0),
                Spot::Gap(_, Some(id)) => match self.show(id) {
                    Show::Nothing => self.behind(id),
                    Show::Break => return Some((Meet::Break(id, None), self.behind(id))),
                    Show::Atom(is_apart) => {
                        return Some((Meet::Atom(id, is_apart), self.behind(id)));
                    }
                    Show::Block => return Some((Meet::Into(id), self.start_of(id))),
                    Show::Inline => self.start_of(id),
                },
            };
        }
    }

    /// The same the other way: a block that is gone into from behind is `Out`.
    fn raw_previous(&self, mut at: Spot) -> Option<(Meet, Spot)> {
        loop {
            self.work.set(self.work.get() + 1);
            at = match at {
                Spot::Text(id, unit) if unit > 0 => {
                    let before = Spot::Text(id, unit - 1);
                    let is_feed = self.text(id)[unit as usize - 1] == LINE_FEED;
                    return Some(match is_feed && self.spaces(id).1 {
                        true => (Meet::Break(id, Some(unit - 1)), before),
                        false => (Meet::Unit(id, unit - 1), before),
                    });
                }
                Spot::Text(id, _) => self.before(id),
                Spot::Gap(parent, next) => {
                    let previous = match next {
                        Some(next) => self.previous(next),
                        None => self.last(parent),
                    };
                    match previous {
                        None if parent == self.host => return None,
                        None => match self.is_block(parent) {
                            true => return Some((Meet::Into(parent), self.before(parent))),
                            false => self.before(parent),
                        },
                        Some(id) if self.is_text(id) => self.end_of(id),
                        Some(id) => match self.show(id) {
                            Show::Nothing => self.before(id),
                            Show::Break => {
                                return Some((Meet::Break(id, None), self.before(id)));
                            }
                            Show::Atom(is_apart) => {
                                return Some((Meet::Atom(id, is_apart), self.before(id)));
                            }
                            Show::Block => return Some((Meet::Out(id), self.end_of(id))),
                            Show::Inline => self.end_of(id),
                        },
                    }
                }
            };
        }
    }

    /// The first unit of a text between two places that is not seen, and the place behind it.
    pub fn unseen_from(&self, mut from: Spot, to: Spot) -> Option<(Id, u32, Spot)> {
        while from != to {
            let (meet, behind) = self.raw_next(from)?;
            if let Meet::Unit(id, unit) = meet
                && !self.is_seen(id, unit)
            {
                return Some((id, unit, behind));
            }
            from = behind;
            if let (Spot::Text(a, unit), Spot::Gap(..)) = (from, to)
                && unit == self.length(a)
                && self.behind(a) == to
            {
                return None;
            }
        }
        None
    }

    /// Whether the page has laid nothing of it out, as it is made here or comes from a fragment.
    fn is_fresh(&self, id: Id) -> bool {
        match id {
            Id::Own(r) => !self.is_connected(r),
            Id::New(_) => true,
        }
    }

    fn is_connected(&self, r: Ref<Node>) -> bool {
        let (mem, mut known) = (self.states.mem, self.connected.borrow_mut());
        let mut path = Vec::new();
        let mut at = r;
        let is_in = loop {
            if let Some(is_in) = known.get(&at) {
                break *is_in;
            }
            path.push(at);
            match mem.get(at).parent().some() {
                Some(parent) => at = parent,
                None => break renderer_dom::node::is_connected(mem, at),
            }
        };
        known.extend(path.into_iter().map(|r| (r, is_in)));
        is_in
    }

    /// The element of the page that this one has its look by the sheets from: itself, or that which it is a copy of.
    pub fn origin(&self, id: Id) -> Option<Ref<Node>> {
        let mut at = id;
        loop {
            match at {
                Id::Own(r) => return (!self.is_fresh(at)).then_some(r),
                Id::New(number) => match &self.made[number as usize] {
                    New::Element {
                        like: Some(like), ..
                    } => at = *like,
                    _ => return None,
                },
            }
        }
    }

    /// Whether its `style` is another than the page has.
    pub fn is_restyled(&self, id: Id) -> bool {
        self.origin(id).is_none() || self.says.contains_key(&(id, "style".to_owned()))
    }

    /// The names of the attributes of an element, of no namespace.
    pub fn attribute_names(&self, id: Id) -> Vec<String> {
        if !self.is_element(id) {
            return Vec::new();
        }
        let real = match id {
            Id::Own(_) => Some(id),
            Id::New(at) => match &self.made[at as usize] {
                New::Element { like, .. } => *like,
                New::Text => None,
            },
        };
        let mut names = Vec::new();
        if let Some(Id::Own(r)) = real {
            let mem = self.states.mem;
            let all = Attributes::all(mem, renderer_dom::node::attributes(mem, r));
            let name = |name: QName| self.states.store.text(name.local()).to_string();
            names = all.map(|of| name(of.0)).collect();
        }
        for ((of, name), said) in &self.says {
            if *of == id {
                names.retain(|other| other != name);
                if said.is_some() {
                    names.push(name.clone());
                }
            }
        }
        names
    }

    /// The name of an element.
    pub fn name(&self, id: Id) -> String {
        match id {
            Id::Own(r) => {
                let name = self.states.mem.get(r).name().local();
                self.states.store.text(name).to_string()
            }
            Id::New(at) => match &self.made[at as usize] {
                New::Element {
                    like: Some(like), ..
                } => self.name(*like),
                New::Element { name, .. } => (*name).to_owned(),
                New::Text => String::new(),
            },
        }
    }

    /// Whether an element has no attribute.
    pub fn is_plain(&self, id: Id) -> bool {
        self.attribute_names(id).is_empty()
    }

    fn unit(&self, id: Id, at: u32) -> u16 {
        self.text(id)[at as usize]
    }

    /// css-text-3 §4.1: whether a unit of a text is there for a caret, as a space behind another, or at the edge of a line, is not.
    pub fn is_seen(&self, id: Id, at: u32) -> bool {
        if !is_space(self.unit(id, at)) || !self.spaces(id).0 {
            return true;
        }
        match self.raw_previous(Spot::Text(id, at)) {
            Some((Meet::Unit(id, at), _)) => {
                if is_space(self.unit(id, at)) && self.spaces(id).0 {
                    return false;
                }
            }
            Some((Meet::Atom(_, false), _)) => {}
            _ => return false,
        }
        let mut from = Spot::Text(id, at + 1);
        loop {
            match self.raw_next(from) {
                Some((Meet::Unit(id, at), behind))
                    if is_space(self.unit(id, at)) && self.spaces(id).0 =>
                {
                    from = behind;
                }
                Some((Meet::Unit(..) | Meet::Atom(_, false), _)) => return true,
                _ => return false,
            }
        }
    }

    /// The next thing that is seen from a place on, and the place behind it.
    pub fn goes_on(&self, at: Spot) -> Option<(Meet, Spot)> {
        let mut found = self.raw_next(at)?;
        while let (Meet::Unit(id, unit), behind) = found
            && !self.is_seen(id, unit)
        {
            found = self.raw_next(behind)?;
        }
        Some(found)
    }

    /// The same back, with the place before it.
    pub fn goes_back(&self, at: Spot) -> Option<(Meet, Spot)> {
        let mut found = self.raw_previous(at)?;
        while let (Meet::Unit(id, unit), before) = found
            && !self.is_seen(id, unit)
        {
            found = self.raw_previous(before)?;
        }
        Some(found)
    }

    fn is_edge(meet: Option<Meet>) -> bool {
        !matches!(meet, Some(Meet::Unit(..) | Meet::Atom(_, false)))
    }

    pub fn is_start_of_paragraph(&self, at: Spot) -> bool {
        Self::is_edge(self.goes_back(at).map(|of| of.0))
    }

    pub fn is_end_of_paragraph(&self, at: Spot) -> bool {
        Self::is_edge(self.goes_on(at).map(|of| of.0))
    }

    /// Whether nothing that is seen stands before a place in its block.
    pub fn is_start_of_block(&self, at: Spot) -> bool {
        matches!(self.goes_back(at), None | Some((Meet::Into(_), _)))
    }

    /// The same behind it, but for a `br` that only holds the line open.
    pub fn is_end_of_block(&self, at: Spot) -> bool {
        match self.goes_on(at) {
            None | Some((Meet::Out(_), _)) => true,
            Some((Meet::Break(id, unit), behind)) => {
                self.holds_open(id, unit)
                    && matches!(self.goes_on(behind), None | Some((Meet::Out(_), _)))
            }
            _ => false,
        }
    }

    /// Whether a line break has no line behind it in its block, so that it shows only in that the line before it is there.
    pub fn holds_open(&self, id: Id, unit: Option<u32>) -> bool {
        let behind = match unit {
            Some(unit) => Spot::Text(id, unit + 1),
            None => self.behind(id),
        };
        matches!(
            self.goes_on(behind),
            None | Some((Meet::Out(_) | Meet::Into(_) | Meet::Atom(_, true), _))
        )
    }

    /// The line break at a place, if one is there.
    pub fn break_at(&self, at: Spot) -> Option<(Id, Option<u32>)> {
        match self.goes_on(at) {
            Some((Meet::Break(id, unit), _)) => Some((id, unit)),
            _ => None,
        }
    }

    /// Whether a caret may be in a block with nothing in it.
    fn has_line(&self, id: Id) -> bool {
        match id {
            _ if id == self.host || self.is_item(id) || self.is_cell(id) => true,
            Id::Own(r) => (self.height)(r) > 0.0,
            Id::New(_) => false,
        }
    }

    /// Blink's MostBackwardCaretPosition: the first place from which nothing that is seen lies up to this one, in its block.
    pub fn upstream(&self, at: Spot) -> Spot {
        let mut found = at;
        let mut from = at;
        loop {
            match self.raw_previous(from) {
                Some((Meet::Unit(id, unit), before)) => {
                    if self.is_seen(id, unit) {
                        return Spot::Text(id, unit + 1);
                    }
                    (from, found) = (before, before);
                }
                Some((Meet::Atom(id, false), _)) => {
                    return self.inside(self.behind(id));
                }
                Some((Meet::Atom(id, true), _) | (Meet::Break(id, None), _)) => {
                    return self.nearest(self.behind(id), found);
                }
                Some((Meet::Break(id, Some(unit)), _)) => {
                    return match found {
                        Spot::Text(..) => found,
                        Spot::Gap(..) => Spot::Text(id, unit + 1),
                    };
                }
                Some((Meet::Into(id), _)) => return self.nearest(self.start_of(id), found),
                Some((Meet::Out(id), _)) => return self.nearest(self.behind(id), found),
                None => return self.nearest(self.start_of(self.host), found),
            }
        }
    }

    /// The text that begins at a place, or else that place.
    fn inside(&self, at: Spot) -> Spot {
        let mut found = at;
        while let Spot::Gap(_, Some(id)) = found {
            found = match self.show(id) {
                Show::Inline if self.is_text(id) && self.length(id) > 0 => {
                    return Spot::Text(id, 0);
                }
                Show::Inline if !self.is_text(id) => self.start_of(id),
                Show::Nothing | Show::Inline => self.behind(id),
                _ => break,
            };
        }
        at
    }

    /// Of two places with nothing seen between them the one in a text, if one is.
    fn nearest(&self, edge: Spot, found: Spot) -> Spot {
        if matches!(found, Spot::Text(..)) {
            return found;
        }
        let mut at = edge;
        while let Spot::Gap(_, Some(id)) = at
            && at != found
        {
            if self.is_text(id) && self.length(id) > 0 {
                return Spot::Text(id, 0);
            }
            at = match self.show(id) {
                Show::Inline if !self.is_text(id) => self.start_of(id),
                Show::Nothing | Show::Inline => self.behind(id),
                _ => break,
            };
        }
        found
    }

    /// Blink's MostForwardCaretPosition: the last place up to which nothing that is seen lies, in its block.
    pub fn downstream(&self, at: Spot) -> Spot {
        let mut from = at;
        loop {
            match self.raw_next(from) {
                Some((Meet::Unit(id, unit), behind)) => {
                    if self.is_seen(id, unit) {
                        return Spot::Text(id, unit);
                    }
                    from = behind;
                }
                Some((Meet::Atom(id, _), _) | (Meet::Break(id, None), _)) => {
                    return self.before(id);
                }
                Some((Meet::Break(id, Some(unit)), _)) => return Spot::Text(id, unit),
                _ => {
                    return match from {
                        Spot::Text(..) => from,
                        _ => at,
                    };
                }
            }
        }
    }

    /// The one place that stands for all that show a caret there, or none where a caret cannot be.
    fn stands(&self, at: Spot) -> Option<Spot> {
        if !self.is_start_of_paragraph(at) {
            return Some(self.upstream(at));
        }
        if !matches!(
            self.goes_on(at),
            None | Some((Meet::Out(_) | Meet::Into(_), _))
        ) {
            return Some(self.downstream(at));
        }
        // An empty line: that of a line break before it, which holds it open, or of a block that has one. Before a block the next place is meant.
        let is_before_block = matches!(self.goes_on(at), Some((Meet::Into(_), _)));
        if let Some((Meet::Break(id, unit), _)) = self.goes_back(at)
            && !is_before_block
        {
            let before = match unit {
                Some(unit) => Spot::Text(id, unit),
                None => self.before(id),
            };
            return Some(match self.is_start_of_paragraph(before) {
                true => self.downstream(before),
                false => self.upstream(before),
            });
        }
        if let Some((Meet::Atom(id, true), _)) = self.goes_back(at)
            && !matches!(self.goes_on(at), Some((Meet::Into(_), _)))
        {
            return Some(self.behind(id));
        }
        let block = self.block(self.holder(at));
        let is_empty = self.is_start_of_block(self.end_of(block));
        (is_empty && self.has_line(block)).then_some(self.start_of(block))
    }

    /// Blink's CanonicalPositionOf: that, or the next place that has a caret, or else the last before it.
    pub fn canonical(&self, at: Spot) -> Option<Spot> {
        let mut from = at;
        loop {
            if let Some(found) = self.stands(from) {
                return Some(found);
            }
            match self.goes_on(from) {
                Some((_, behind)) => from = behind,
                None => break,
            }
        }
        let mut from = at;
        while let Some((_, before)) = self.goes_back(from) {
            if let Some(found) = self.stands(before) {
                return Some(found);
            }
            from = before;
        }
        None
    }

    /// The place itself, or the one before what is around it that is not shown.
    pub fn out_of_unseen(&self, at: Spot) -> Spot {
        let mut path = self.path(self.holder(at));
        path.pop();
        let last = path.into_iter().rfind(|id| self.show(*id) == Show::Nothing);
        last.map_or(at, |id| self.before(id))
    }

    /// Whether a caret is seen in the same place at both.
    pub fn is_same(&self, a: Spot, b: Spot) -> bool {
        a == b
            || match (self.canonical(a), self.canonical(b)) {
                (Some(a), Some(b)) => a == b,
                _ => false,
            }
    }

    /// The first place of the paragraph that a place is in, and the last.
    pub fn paragraph(&self, at: Spot) -> [Spot; 2] {
        let mut start = at;
        while let Some((meet, before)) = self.goes_back(start)
            && !Self::is_edge(Some(meet))
        {
            start = before;
        }
        let mut end = at;
        while let Some((meet, behind)) = self.goes_on(end)
            && !Self::is_edge(Some(meet))
        {
            end = behind;
        }
        [start, end]
    }

    /// Where a place is as the page has it, once the changes are made: with a node that is there already or will be.
    pub fn point(&self, at: Spot) -> (Id, u32) {
        match at {
            Spot::Text(id, unit) => (id, unit),
            Spot::Gap(parent, next) => {
                let kids = self.kids(parent);
                let at = next.and_then(|next| kids.iter().position(|id| *id == next));
                (parent, at.unwrap_or(kids.len()) as u32)
            }
        }
    }

    /// The place that a boundary point of the page is.
    pub fn spot(&self, (r, offset): Point) -> Spot {
        let id = Id::Own(r);
        if self.states.mem.get(r).is_a(Kind::Text) {
            return Spot::Text(id, offset.min(self.length(id)));
        }
        if !self.is_element(id) {
            return self.before(id);
        }
        let mut next = self.first(id);
        for _ in 0..offset {
            next = next.and_then(|id| self.next(id));
        }
        // What is in one thing for a caret is beside that.
        let path = self.path(id);
        let whole = path
            .iter()
            .rev()
            .find(|id| matches!(self.show(**id), Show::Atom(_) | Show::Break));
        match whole {
            Some(whole) if offset == 0 => self.before(*whole),
            Some(whole) => self.behind(*whole),
            None => Spot::Gap(id, next),
        }
    }

    pub fn make(&mut self, new: New) -> Id {
        self.made.push(new);
        Id::New(self.made.len() as u32 - 1)
    }

    pub fn element(&mut self, name: &'static str) -> Id {
        self.make(New::Element { name, like: None })
    }

    /// The same element once more, with nothing in it.
    pub fn copy(&mut self, id: Id) -> Id {
        let (name, like) = match id {
            Id::New(at) => match &self.made[at as usize] {
                New::Element { name, like } => (*name, *like),
                New::Text => unreachable!("an element is copied"),
            },
            Id::Own(_) => ("", Some(id)),
        };
        let copy = self.make(New::Element { name, like });
        // The nodes are made before the first change, so what the plan says of the one is said of the other too.
        let said = self.says.iter().filter(|of| of.0.0 == id);
        let said: Vec<_> = said.map(|of| (of.0.1.clone(), of.1.clone())).collect();
        for (name, new) in said {
            self.says(copy, &name, new);
        }
        copy
    }

    pub fn insert(&mut self, node: Id, at: Spot) {
        let (parent, before) = match at {
            Spot::Gap(parent, before) => (parent, before),
            Spot::Text(id, unit) if (0..unit).all(|at| !self.is_seen(id, at)) => {
                (self.around(at), Some(id))
            }
            Spot::Text(id, unit) if (unit..self.length(id)).all(|at| !self.is_seen(id, at)) => {
                (self.around(at), self.next(id))
            }
            Spot::Text(id, unit) => {
                self.split_text(id, unit, &mut []);
                (self.around(at), Some(id))
            }
        };
        debug_assert!(self.parent(node).is_none(), "a node goes in from nowhere");
        let previous = match before {
            Some(before) => self.previous(before),
            None => self.last(parent),
        };
        self.edit(node, |links| {
            (links.parent, links.previous, links.next) = (Some(parent), previous, before);
        });
        match previous {
            Some(previous) => self.edit(previous, |links| links.next = Some(node)),
            None => self.edit(parent, |links| links.first = Some(node)),
        }
        match before {
            Some(before) => self.edit(before, |links| links.previous = Some(node)),
            None => self.edit(parent, |links| links.last = Some(node)),
        }
        self.changes.push(Change::In {
            node,
            parent,
            before,
        });
    }

    /// Takes a node out, and has each of these places be where it was.
    pub fn remove(&mut self, node: Id, places: &mut [&mut Spot]) {
        let links = self.links(node);
        let parent = links.parent.expect("a node in the host");
        for place in places {
            let is_in = self.is_in(self.holder(**place), node);
            if is_in || **place == Spot::Gap(parent, Some(node)) {
                **place = Spot::Gap(parent, links.next);
            }
        }
        match links.previous {
            Some(previous) => self.edit(previous, |of| of.next = links.next),
            None => self.edit(parent, |of| of.first = links.next),
        }
        match links.next {
            Some(next) => self.edit(next, |of| of.previous = links.previous),
            None => self.edit(parent, |of| of.last = links.previous),
        }
        self.edit(node, |of| {
            (of.parent, of.previous, of.next) = (None, None, None);
        });
        self.changes.push(Change::Out {
            node,
            parent,
            before: links.next,
        });
    }

    /// DOM §4.10 "replace data", for these places too.
    pub fn replace(&mut self, id: Id, at: u32, count: u32, new: &[u16], places: &mut [&mut Spot]) {
        let mut text = (*self.text(id)).clone();
        let (from, to) = (at as usize, (at + count) as usize);
        let old: Vec<u16> = text.splice(from..to, new.iter().copied()).collect();
        if old == new {
            return;
        }
        self.texts.borrow_mut().insert(id, Rc::new(text));
        for place in places {
            if let Spot::Text(of, unit) = place
                && *of == id
                && *unit > at
            {
                *unit = match *unit > at + count {
                    true => *unit - count + new.len() as u32,
                    false if new.len() as u32 == count => *unit,
                    false => at,
                };
            }
        }
        self.changes.push(Change::Text {
            node: id,
            at,
            old,
            new: new.to_vec(),
        });
    }

    /// Blink's SplitTextNodeCommand: what is before the unit goes into a text of its own before this one, and these places with it.
    pub fn split_text(&mut self, id: Id, unit: u32, places: &mut [&mut Spot]) -> Id {
        let head = self.text(id)[..unit as usize].to_vec();
        let new = self.make(New::Text);
        self.insert(new, self.before(id));
        self.replace(new, 0, 0, &head, &mut []);
        self.replace(id, 0, unit, &[], &mut []);
        for place in places {
            if let Spot::Text(of, at) = **place
                && of == id
            {
                **place = match at <= unit {
                    true => Spot::Text(new, at),
                    false => Spot::Text(id, at - unit),
                };
            }
        }
        new
    }

    /// Blink's SplitElementCommand: what is before the child goes into an element like this one before it, which has the `id`.
    pub fn split_element(&mut self, id: Id, at: Option<Id>) -> Id {
        let new = self.copy(id);
        self.insert(new, self.before(id));
        while let Some(first) = self.first(id)
            && Some(first) != at
        {
            self.remove(first, &mut []);
            self.insert(first, Spot::Gap(new, None));
        }
        self.says(id, "id", None);
        new
    }

    pub fn says(&mut self, node: Id, name: &str, new: Option<String>) {
        let old = self.attribute(node, name);
        if old == new {
            return;
        }
        self.says.insert((node, name.to_owned()), new.clone());
        self.changes.push(Change::Says {
            node,
            name: name.to_owned(),
            old,
            new,
        });
    }

    /// Takes an element out and leaves what is in it.
    pub fn unwrap(&mut self, id: Id, places: &mut [&mut Spot]) {
        let to = self.parent(id).expect("a node in the host");
        let next = self.next(id);
        for place in places.iter_mut() {
            if let Spot::Gap(parent, before) = place
                && *parent == id
            {
                **place = Spot::Gap(to, before.or(next));
            }
        }
        for kid in self.kids(id) {
            self.remove(kid, &mut []);
            self.insert(kid, Spot::Gap(to, Some(id)));
        }
        self.remove(id, places);
    }

    /// Blink's CompositeEditCommand::Prune: a node with nothing in it that is seen goes, and those around it that have nothing but it.
    pub fn prune(&mut self, from: Id, places: &mut [&mut Spot]) {
        let is_bare = |draft: &Self, id: Id| {
            id != draft.host
                && draft.is_there(id)
                && !draft.is_of_table(id)
                && draft.first(id).is_none()
                && !matches!(draft.show(id), Show::Atom(_) | Show::Break)
        };
        let mut at = from;
        while is_bare(self, at) {
            let parent = self.parent(at).expect("it is below the host");
            self.remove(at, places);
            at = parent;
        }
    }

    /// Where a place is among others: which of two comes first in the tree's order.
    pub fn is_before(&self, a: Spot, b: Spot) -> bool {
        let steps = |at: Spot| {
            let (id, unit) = self.point(at);
            let mut steps = vec![unit * 2];
            let path = self.path(id);
            for id in &path[..path.len() - 1] {
                steps.push(self.point(self.before(*id)).1 * 2 + 1);
            }
            steps.reverse();
            steps
        };
        steps(a) < steps(b)
    }
}

/// Where a place of the page is when the node that it is in is there still.
pub fn is_live(states: States<'_>, (r, offset): Point) -> bool {
    let length = ranges::length(states.store, states.mem, r);
    offset <= length && renderer_dom::node::is_connected(states.mem, r)
}
