//! The style of each element of a tree, from the rules that match it, its attributes and the style around. Elements that the same
//! declarations match in one style share theirs. All of it is derived: made anew where the tree or the rules change. What a `Maker`
//! keeps is good for any tree under the same rules, a `Resolver` is one tree's.
//!
//! Residual. Not covered: what of it a change leaves as it was, so each change makes all styles anew, but for those that are shared. The
//! next diff builds the ways from a changed fact to its subjects (docs/renderer-design.md §13). Absence shows as: a page that writes a
//! class and reads a style in turn takes time by its elements for each.

use crate::block::{Block, BlockReader};
use crate::cascade::{Declared, Origin};
use crate::compute::Environment;
use crate::hints::hints;
use crate::matching::Matching;
use crate::memo::Memo;
use crate::pseudo::Element;
use crate::rules::{Finding, Found, Rules};
use crate::style::Style;
use crate::styles::{Kind as ElementKind, On, Styles};
use renderer_base::hash::Seeded;
use renderer_base::{Text, Work};
use renderer_dom::{Attributes, Kind, Node, QName, Space, Tree, node};
use renderer_heap::{Derived, Heap, Mem, Ref};
use renderer_js::store::Store;
use renderer_js::text;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::task::Poll;

/// What styles are the same by: that around, the rules in the order of the cascade, and the element's own blocks, by their places in memory,
/// which `Maker` keeps.
#[derive(PartialEq, Eq, Hash)]
struct Key {
    around: usize,
    rules: Vec<u32>,
    hints: usize,
    own: usize,
    kind: ElementKind,
}

/// An element's style, and what was found out on the way for its pseudo-elements.
#[derive(Clone)]
struct Entry {
    style: Arc<Style>,
    /// The rules for its pseudo-elements, if there are such.
    pseudo: Option<Arc<[Found]>>,
}

/// The styles that were made under one row of rules, and what else making them found out.
pub struct Maker {
    styles: Styles,
    shared: HashMap<Key, Arc<Style>, Seeded>,
    /// The blocks of `style` attributes and of hints, by their texts.
    blocks: HashMap<Text, Arc<Block>, Seeded>,
    own: QName,
    /// Styles that were made, for measurements.
    pub made: u32,
}

/// The styles of a tree's elements, as far as they were asked for.
pub struct Resolver {
    memo: Memo,
    finding: Finding,
    entries: Derived<Node, Entry>,
    /// The element whose rules are being looked for.
    now: Option<Ref<Node>>,
}

impl Resolver {
    pub fn new(heap: &Arc<Heap>, store: &Store, rules: &Rules) -> Resolver {
        Resolver {
            memo: Memo::new(heap, store, rules),
            finding: Finding::default(),
            entries: Derived::new(heap),
            now: None,
        }
    }

    /// The tree changed, or an attribute or a text in it.
    pub fn changed(&mut self, heap: &Arc<Heap>) {
        self.memo.changed();
        self.entries = Derived::new(heap);
        self.now = None;
    }

    /// The style of an element, once those around it are made.
    pub fn style(
        &mut self,
        maker: &mut Maker,
        rules: &Rules,
        of: Matching<'_>,
        element: Ref<Node>,
        work: &mut Work,
    ) -> Poll<Arc<Style>> {
        let around = |r: Ref<Node>| {
            let parent = of.mem.get(r).parent().some();
            parent.filter(|r| of.mem.get(*r).is_a(Kind::Element))
        };
        loop {
            if let Some(entry) = self.entries.get(element) {
                return Poll::Ready(entry.style.clone());
            }
            // The outermost that has none.
            let mut next = element;
            while let Some(parent) = around(next).filter(|r| self.entries.get(*r).is_none()) {
                next = parent;
            }
            let parent = around(next)
                .and_then(|r| self.entries.get(r))
                .map(|entry| entry.style.clone());
            let root = self.root(of.mem, next);
            if self.now != Some(next) {
                self.finding.begin(rules, of, &mut self.memo, next);
                self.now = Some(next);
            }
            let step = self.finding.step(rules, of, &mut self.memo, next, work);
            let Poll::Ready(found) = step else {
                return Poll::Pending;
            };
            let (mut own, pseudo): (Vec<Found>, Vec<Found>) =
                found.iter().partition(|found| found.pseudo.is_none());
            self.now = None;
            rules.sort(&mut own);
            let entry = Entry {
                style: maker.made(rules, of, next, parent.as_ref(), root.as_ref(), &own),
                pseudo: (!pseudo.is_empty()).then(|| pseudo.into()),
            };
            self.entries.entry(next, || entry);
        }
    }

    /// The style of a pseudo-element of an element that has its own.
    pub fn pseudo(
        &self,
        maker: &mut Maker,
        rules: &Rules,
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
        let declared = declared(rules, &own);
        let root = self.root(of.mem, element);
        let on = On {
            around: Some(&entry.style),
            root: root.as_deref(),
            attribute: &|name| attribute(of.store, of.mem, element, QName::plain(name)),
            place: &|| (0, 0),
            kind: match name.0 {
                Element::Before | Element::After => ElementKind::Generated,
                _ => ElementKind::Plain,
            },
        };
        Arc::new(maker.styles.make(of.store, &on, &declared))
    }

    /// The style of the root of the element's tree, if it is made.
    fn root(&self, mem: &Mem, element: Ref<Node>) -> Option<Arc<Style>> {
        let parent = |r: &Ref<Node>| {
            let parent = mem.get(*r).parent().some();
            parent.filter(|r| mem.get(*r).is_a(Kind::Element))
        };
        let root = std::iter::successors(Some(element), parent).last()?;
        self.entries.get(root).map(|entry| entry.style.clone())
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

    fn made(
        &mut self,
        rules: &Rules,
        of: Matching<'_>,
        element: Ref<Node>,
        around: Option<&Arc<Style>>,
        root: Option<&Arc<Style>>,
        found: &[Found],
    ) -> Arc<Style> {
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
            rules: found.iter().map(|found| found.rule).collect(),
            hints: place(&hints),
            own: place(&own),
            kind,
        };
        if let Some(style) = self.shared.get(&key) {
            return style.clone();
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
            declared.push(Declared::of_block(own, Origin::Author, base));
        }
        // One that asks for what the key does not say is the element's alone.
        let asked = Cell::new(false);
        let on = On {
            around: around.map(|style| &**style),
            root: root.map(|style| &**style),
            attribute: &|name| {
                asked.set(true);
                attribute(store, mem, element, QName::plain(name))
            },
            place: &|| {
                asked.set(true);
                place_of(mem, element)
            },
            kind,
        };
        let style = Arc::new(self.styles.make(store, &on, &declared));
        self.made += 1;
        if !asked.get() {
            self.shared.insert(key, style.clone());
        }
        style
    }
}

fn declared<'a>(rules: &'a Rules, found: &[Found]) -> Vec<Declared<'a>> {
    let one = |found: &Found| {
        let at = rules.get(found.rule).expect("it was found");
        Declared::of_rule(&rules.sheets()[at.sheet as usize], at.rule, at.layer)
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
