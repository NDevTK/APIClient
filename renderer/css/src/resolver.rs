//! The style of each element of a tree, from the rules that match it, its attributes and the style around. Elements that the same
//! declarations match in one style share theirs. All of it is derived: made anew where the rules change. What a `Maker`
//! keeps is good for any tree under the same rules, a `Resolver` is one tree's.

use crate::block::{Block, BlockReader};
use crate::cascade::{Declared, Origin};
use crate::compute::Environment;
use crate::hints::hints;
use crate::matching::Matching;
use crate::pseudo::Element;
use crate::recalc::{self, Round};
use crate::rules::{Found, Rules, context};
use crate::scopes::{self, Gather, Memos, Scopes};
use crate::style::Style;
use crate::styles::{Kind as ElementKind, On, Styles};
use renderer_base::hash::Seeded;
use renderer_base::{Text, Work};
use renderer_dom::{Attributes, Kind, Node, QName, Space, Tree, node, shadow};
use renderer_heap::{Derived, Heap, Mem, Ref};
use renderer_js::store::Store;
use renderer_js::text;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::task::Poll;

/// What styles are the same by: that around, the rules in the order of the cascade, and the element's own blocks, by their places in memory,
/// which `Shared` keeps.
#[derive(PartialEq, Eq, Hash)]
struct Key {
    around: usize,
    /// Each with the place of its `Rules`.
    rules: Vec<(usize, u32)>,
    hints: usize,
    own: usize,
    kind: ElementKind,
    pseudo: Option<(Element, u32)>,
}

/// A style, with what its key names by a place in memory: nothing else comes to stand there as long as the key is there.
struct Shared {
    style: Arc<Style>,
    _around: Option<Arc<Style>>,
    _blocks: [Option<Arc<Block>>; 2],
    _rules: Vec<Arc<Rules>>,
}

/// Styles kept. A page that makes more, such as one that writes a `style` for each frame of a movement, has them made again.
const KEPT: usize = 1 << 15;

/// An element's style, and what was found out on the way.
#[derive(Clone)]
pub(crate) struct Entry {
    pub style: Arc<Style>,
    /// The rules for its pseudo-elements, if there are such.
    pub pseudo: Option<Arc<[Found]>>,
    /// Its own in the order of the cascade.
    pub rules: Arc<[Found]>,
    /// The elements in it, as of the last change that was followed up, and whether it had a shadow tree then.
    pub children: Arc<[Ref<Node>]>,
    pub is_host: bool,
    /// How many elements are around it.
    pub depth: u32,
    /// Its style asked for its place among its siblings.
    pub placed: bool,
}

/// The rules of an element in the order of the cascade, and those of its pseudo-elements.
pub(crate) fn split(rules: &Scopes, found: &[Found]) -> (Arc<[Found]>, Option<Arc<[Found]>>) {
    let (mut own, pseudo): (Vec<Found>, Vec<Found>) =
        found.iter().partition(|found| found.pseudo.is_none());
    rules.sort(&mut own);
    (own.into(), (!pseudo.is_empty()).then(|| pseudo.into()))
}

/// The styles that were made under one row of rules, and what else making them found out.
pub struct Maker {
    styles: Styles,
    shared: HashMap<Key, Shared, Seeded>,
    /// The blocks of `style` attributes and of hints, by their texts.
    blocks: HashMap<Text, Arc<Block>, Seeded>,
    own: QName,
    /// Styles that were made, for measurements.
    pub made: u32,
}

/// The styles of a tree's elements, as far as they were asked for: where an element has one, those around it have theirs.
pub struct Resolver {
    pub(crate) memos: Memos,
    pub(crate) gather: Gather,
    pub(crate) entries: Derived<Node, Entry>,
    /// The element whose rules are being looked for.
    pub(crate) now: Option<Ref<Node>>,
    /// The last one with a style that has no element around.
    pub(crate) root: Option<Ref<Node>>,
    pub(crate) round: Round,
}

/// For a world that goes on from the same styles, and finds the rules of the element that is next once more.
impl Clone for Resolver {
    fn clone(&self) -> Resolver {
        Resolver {
            memos: self.memos.clone(),
            gather: Gather::default(),
            entries: self.entries.clone(),
            now: None,
            root: self.root,
            round: self.round.clone(),
        }
    }
}

/// Chains that a resolver knows, beyond which it is worth more to begin with a new one.
const CHAINS: usize = 1 << 14;

impl Resolver {
    pub fn new(heap: &Arc<Heap>, store: &Store) -> Resolver {
        Resolver {
            memos: Memos::new(heap, store),
            gather: Gather::default(),
            entries: Derived::new(heap),
            now: None,
            root: None,
            round: Round::default(),
        }
    }

    /// Whether it holds much that no element has any longer, so a new one is to take its place.
    pub fn is_full(&self) -> bool {
        self.memos.len() > CHAINS
    }

    /// Whether the element has a style, be it one of before a change.
    pub fn has(&self, element: Ref<Node>) -> bool {
        self.entries.get(element).is_some()
    }

    /// The style of an element, once those around it are made.
    pub fn style(
        &mut self,
        maker: &mut Maker,
        rules: &Scopes,
        of: Matching<'_>,
        element: Ref<Node>,
        work: &mut Work,
    ) -> Poll<Arc<Style>> {
        if self.follow(maker, rules, of, work).is_pending() {
            return Poll::Pending;
        }
        let around = |r| shadow::around(of.store, of.mem, r);
        loop {
            if let Some(entry) = self.entries.get(element) {
                return Poll::Ready(entry.style.clone());
            }
            // The outermost that has none.
            let mut next = element;
            while let Some(parent) = around(next).filter(|r| self.entries.get(*r).is_none()) {
                next = parent;
            }
            let parent = around(next).and_then(|r| self.entries.get(r));
            let depth = parent.map_or(0, |entry| entry.depth + 1);
            let parent = parent.map(|entry| entry.style.clone());
            if parent.is_none() {
                self.root = Some(next);
            }
            let root = self.root_style(of.mem, next);
            if self.now != Some(next) {
                self.gather.begin(rules, of, &self.entries, next);
                self.now = Some(next);
            }
            let step = self.gather.step(rules, of, &mut self.memos, next, work);
            let Poll::Ready(found) = step else {
                return Poll::Pending;
            };
            self.now = None;
            let (own, pseudo) = split(rules, found);
            let (style, placed) = maker.made(rules, of, next, parent.as_ref(), root.as_ref(), &own);
            let entry = Entry {
                style,
                pseudo,
                rules: own,
                children: recalc::children(of.mem, next),
                is_host: !node::shadow(of.mem, next).is_none(),
                depth,
                placed,
            };
            self.entries.entry(next, || entry);
        }
    }

    /// The style of a pseudo-element of an element that has its own.
    pub fn pseudo(
        &self,
        maker: &mut Maker,
        rules: &Scopes,
        of: Matching<'_>,
        element: Ref<Node>,
        name: (Element, u32),
    ) -> Arc<Style> {
        let entry = self
            .entries
            .get(element)
            .expect("the element's style is made first")
            .clone();
        let all = entry.pseudo.iter().flat_map(|all| all.iter());
        let mut own: Vec<Found> = all
            .filter(|found| found.pseudo == Some(name))
            .copied()
            .collect();
        rules.sort(&mut own);
        let key = Key {
            around: Arc::as_ptr(&entry.style) as usize,
            rules: places(rules, &own),
            hints: 0,
            own: 0,
            kind: ElementKind::Generated,
            pseudo: Some(name),
        };
        if let Some(shared) = maker.shared.get(&key) {
            return shared.style.clone();
        }
        let declared = declared(rules, &own);
        let root = self.root_style(of.mem, element);
        let asked = Cell::new(false);
        let on = On {
            around: Some(&entry.style),
            root: root.as_deref(),
            attribute: &|name| {
                asked.set(true);
                attribute(of.store, of.mem, element, QName::plain(name))
            },
            place: &|| (0, 0),
            kind: match name.0 {
                Element::Before | Element::After => ElementKind::Generated,
                _ => ElementKind::Plain,
            },
        };
        let style = Arc::new(maker.styles.make(of.store, &on, &declared));
        if !asked.get() {
            maker.keep(
                key,
                &style,
                Some(&entry.style),
                [None, None],
                held(rules, &own),
            );
        }
        style
    }

    /// The style of the root of the element's tree, if it is made.
    pub(crate) fn root_style(&self, mem: &Mem, element: Ref<Node>) -> Option<Arc<Style>> {
        let root = self.entries.get(scopes::root_of(mem, element));
        root.map(|entry| entry.style.clone())
    }
}

impl Maker {
    pub fn new(store: &Store, rules: &Rules, environment: Environment) -> Maker {
        Maker {
            styles: Styles::new(store, environment, rules.registered.clone()),
            shared: HashMap::default(),
            blocks: HashMap::default(),
            own: QName::plain(store.name("style")),
            made: 0,
        }
    }

    fn keep(
        &mut self,
        key: Key,
        style: &Arc<Style>,
        around: Option<&Arc<Style>>,
        blocks: [Option<Arc<Block>>; 2],
        rules: Vec<Arc<Rules>>,
    ) {
        if self.shared.len() >= KEPT {
            self.shared.clear();
            self.blocks.clear();
        }
        let shared = Shared {
            style: style.clone(),
            _around: around.cloned(),
            _blocks: blocks,
            _rules: rules,
        };
        self.shared.insert(key, shared);
    }

    fn block(&mut self, store: &Store, text: Text, quirks: bool) -> Arc<Block> {
        if let Some(block) = self.blocks.get(&text) {
            return block.clone();
        }
        let mut reader = BlockReader::new(quirks);
        let work = &mut Work::new(u32::MAX);
        let block = match &text {
            Text::Latin1(units) => reader.step(&units[..], store, work),
            Text::Units(units) => reader.step(&units[..], store, work),
        };
        let Poll::Ready(block) = block else {
            unreachable!("it rests with work left");
        };
        let block = Arc::new(block);
        self.blocks.insert(text, block.clone());
        block
    }

    /// The style of an element by its rules, and whether it asked for its place among its siblings.
    pub(crate) fn made(
        &mut self,
        rules: &Scopes,
        of: Matching<'_>,
        element: Ref<Node>,
        around: Option<&Arc<Style>>,
        root: Option<&Arc<Style>>,
        found: &[Found],
    ) -> (Arc<Style>, bool) {
        let (store, mem) = (of.store, of.mem);
        let hints = hints(store, mem, element);
        let hints =
            (!hints.is_empty()).then(|| self.block(store, Text::from(hints.as_str()), false));
        let own = attribute(store, mem, element, self.own);
        let own = own.map(|text| self.block(store, text, of.quirks));
        let is_svg = |r: Ref<Node>| mem.get(r).name().space() == Space::Svg;
        let parent = mem.get(element).parent().some();
        let parent = parent.filter(|r| mem.get(*r).is_a(Kind::Element));
        let is_mark = || {
            let name = mem.get(element).name();
            let kind = attribute(store, mem, element, QName::plain(store.name("type")));
            let kind = kind.map(|kind| kind.to_string().to_ascii_lowercase());
            name.is_html()
                && store.text(name.local()).to_string() == "input"
                && matches!(kind.as_deref(), Some("checkbox" | "radio"))
        };
        let kind = if is_svg(element) && parent.is_some_and(|r| !is_svg(r)) {
            ElementKind::Svg
        } else if is_mark() {
            ElementKind::Mark
        } else {
            ElementKind::Plain
        };
        let place =
            |block: &Option<Arc<Block>>| block.as_ref().map_or(0, |b| Arc::as_ptr(b) as usize);
        let key = Key {
            around: around.map_or(0, |style| Arc::as_ptr(style) as usize),
            rules: places(rules, found),
            hints: place(&hints),
            own: place(&own),
            kind,
            pseudo: None,
        };
        if let Some(shared) = self.shared.get(&key) {
            return (shared.style.clone(), false);
        }
        let base = self.styles.environment().base.clone();
        let base = base.as_deref();
        let mut declared = declared(rules, found);
        if let Some(hints) = &hints {
            let first = declared.iter().position(|of| of.origin == Origin::Author);
            let first = first.unwrap_or(declared.len());
            declared.insert(first, Declared::of_block(hints, Origin::Hints, base));
        }
        if let Some(own) = &own {
            let behind = declared.iter().position(|of| of.context > context::OWN);
            let behind = behind.unwrap_or(declared.len());
            declared.insert(behind, Declared::of_block(own, Origin::Author, base));
        }
        // One that asks for what the key does not say is the element's alone.
        let (asked, placed) = (Cell::new(false), Cell::new(false));
        let on = On {
            around: around.map(|style| &**style),
            root: root.map(|style| &**style),
            attribute: &|name| {
                asked.set(true);
                attribute(store, mem, element, QName::plain(name))
            },
            place: &|| {
                placed.set(true);
                place_of(mem, element)
            },
            kind,
        };
        let style = Arc::new(self.styles.make(store, &on, &declared));
        self.made += 1;
        if !asked.get() && !placed.get() {
            self.keep(key, &style, around, [hints, own], held(rules, found));
        }
        (style, placed.get())
    }
}

/// What tells the rules from all others as long as `held` has theirs.
fn places(rules: &Scopes, found: &[Found]) -> Vec<(usize, u32)> {
    let place = |found: &Found| (Arc::as_ptr(rules.get(found.set)) as usize, found.rule);
    found.iter().map(place).collect()
}

fn held(rules: &Scopes, found: &[Found]) -> Vec<Arc<Rules>> {
    let mut all: Vec<Arc<Rules>> = Vec::new();
    for found in found {
        let of = rules.get(found.set);
        if !all.iter().any(|one| Arc::ptr_eq(one, of)) {
            all.push(of.clone());
        }
    }
    all
}

fn declared<'a>(rules: &'a Scopes, found: &[Found]) -> Vec<Declared<'a>> {
    let one = |found: &Found| {
        let rules = rules.get(found.set);
        let at = rules.get(found.rule).expect("it was found");
        let used = &rules.sheets()[at.sheet as usize];
        Declared::of_rule(used, at.rule, (found.context, at.layer))
    };
    found.iter().map(one).collect()
}

fn attribute(store: &Store, mem: &Mem, element: Ref<Node>, name: QName) -> Option<Text> {
    let value = Attributes::find(mem, node::attributes(mem, element), name);
    value.map(|value| text::whole(store, mem, value))
}

/// css-values-5 §10 Tree Counting Functions: the element's place among its siblings from 1, and how many they are.
fn place_of(mem: &Mem, element: Ref<Node>) -> (u32, u32) {
    let Some(parent) = mem.get(element).parent().some() else {
        return (1, 1);
    };
    let (mut place, mut count) = (0, 0);
    for r in node::children(mem, parent).filter(|r| mem.get(*r).is_a(Kind::Element)) {
        count += 1;
        if r == element {
            place = count;
        }
    }
    (place, count)
}
