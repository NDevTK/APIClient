//! The style of each element of a tree, from the rules that match it, its attributes and the style around. Elements that the same
//! declarations match in one style share theirs. All of it is derived: made anew where the rules change. What a `Maker`
//! keeps is good for any tree under the same rules, a `Resolver` is one tree's.

use crate::block::{self, Block, Declaration, Of};
use crate::cascade::{Declared, Origin};
use crate::compute::Environment;
use crate::containers::Size;
use crate::effects::Layer;
use crate::hints::hints;
use crate::interpolate::Way;
use crate::keyframes::Frame;
use crate::matching::Matching;
use crate::motion;
use crate::numeric::Unit;
use crate::properties::{Property, longhand};
use crate::pseudo::Element;
use crate::recalc::{self, Round};
use crate::rule_set::RuleSet;
use crate::rules::{Found, Rules, context};
use crate::scopes::{self, Gather, Memos, Scopes};
use crate::selector::Simple;
use crate::style::{Computed, Heritage, Style};
use crate::styles::{self, Kind as ElementKind, Near, On, Styles};
use renderer_base::hash::Seeded;
use renderer_base::{Text, Work};
use renderer_dom::{Attributes, Kind, Node, QName, Space, Tree, attributes, node, shadow};
use renderer_heap::{Derived, Heap, Mem, Ref};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::task::Poll;

/// What of the style around one is made by, by places in memory.
#[derive(PartialEq, Eq, Hash)]
enum Around {
    Nothing,
    Heritage(Heritage),
    /// All of it, for one that has `Style::takes`.
    Whole(usize),
}

impl Around {
    fn of(style: Option<&Arc<Style>>) -> Around {
        style.map_or(Around::Nothing, |style| Around::Heritage(style.heritage()))
    }
}

/// What styles are the same by: that around, the rules in the order of the cascade, and the element's own blocks, by their places in memory,
/// which `Shared` keeps.
#[derive(PartialEq, Eq, Hash)]
struct Key {
    around: Around,
    /// `Style::font` of the root, or 0 for the root itself.
    root: usize,
    /// Each with the place of its `Rules`.
    rules: Vec<(usize, u32, u16)>,
    hints: usize,
    own: usize,
    /// Those of keyframes, over all others.
    over: Vec<(usize, Origin)>,
    kind: ElementKind,
    pseudo: Option<(Element, u32)>,
}

/// An element that a style is made for: its rules in the order of the cascade, and the styles of what is around it and of the root.
#[derive(Clone, Copy)]
pub(crate) struct Subject<'a> {
    pub rules: &'a Scopes,
    pub of: Matching<'a>,
    pub element: Ref<Node>,
    pub around: Option<&'a Arc<Style>>,
    pub root: Option<&'a Arc<Style>>,
    /// Those whose conditions hold: see `Resolver::holding`.
    pub found: &'a [Found],
    /// The sizes of the containers around it.
    pub containers: &'a dyn Fn() -> Size,
}

/// A style, with what its key names by a place in memory: nothing else comes to stand there as long as the key is there.
struct Shared {
    style: Arc<Style>,
    around: Option<Arc<Style>>,
    _root: Option<Arc<Style>>,
    _blocks: Vec<Arc<Block>>,
    _rules: Vec<Arc<RuleSet>>,
}

/// What the rules about an element declare, whatever of it wins: of the page's sheets all, and of the browser's which properties.
#[derive(Default)]
pub struct Said {
    pub by_page: Block,
    pub by_browser: Vec<Of>,
}

/// Styles kept. A page that makes more, such as one that writes a `style` for each frame of a movement, has them made again.
const KEPT: usize = 1 << 15;

/// An element's style, and what was found out on the way.
#[derive(Clone)]
pub(crate) struct Entry {
    pub style: Arc<Style>,
    /// The one that its rules give it alone, in what is around it without transitions: css-transitions-1 §3 "after-change style".
    pub plain: Arc<Style>,
    /// That one with its animations and no transition, which what is in it has its own of these from. The same as `style` where nothing
    /// around has a transition.
    pub passed: Arc<Style>,
    /// The rules for its pseudo-elements, if there are such.
    pub pseudo: Option<Arc<[Found]>>,
    /// Its own in the order of the cascade.
    pub rules: Arc<[Found]>,
    /// The elements in it, as of the last change that was followed up, and whether it had a shadow tree then.
    pub children: Arc<[Ref<Node>]>,
    pub is_host: bool,
    /// How many elements are around it.
    pub depth: u32,
    /// Each state of it that a rule asks, and whether it was in that when its last change was followed up.
    pub states: Arc<[(Simple, bool)]>,
    /// Its style asked for its place among its siblings.
    pub placed: bool,
    /// Its style, or that of a pseudo-element of it, asks for something of the containers around it.
    pub asks: bool,
}

/// What `Maker::each` makes for one.
pub(crate) struct Made {
    pub style: Arc<Style>,
    pub plain: Arc<Style>,
    pub passed: Arc<Style>,
    /// They asked for the element's place among its siblings.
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
    pub(crate) styles: Styles,
    shared: HashMap<Key, Shared, Seeded>,
    /// The blocks of `style` attributes and of hints, by their texts.
    blocks: HashMap<Text, Arc<Block>, Seeded>,
    /// Styles that were made, for measurements.
    pub made: u32,
}

/// The styles of a tree's elements, as far as they were asked for: where an element has one, those around it have theirs.
pub struct Resolver {
    pub(crate) memos: Memos,
    pub(crate) gather: Gather,
    pub(crate) entries: Derived<Node, Entry>,
    /// The sizes of the containers, as layout found them last.
    pub(crate) sizes: Derived<Node, Size>,
    /// What the attributes that `:host-context()` asks were of what is around such hosts, as far as that was looked at.
    pub(crate) facts: Derived<Node, u64>,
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
            sizes: self.sizes.clone(),
            facts: self.facts.clone(),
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
            sizes: Derived::new(heap),
            facts: Derived::new(heap),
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
            let passed = parent.map(|entry| entry.passed.clone());
            let parent = parent.map(|entry| entry.style.clone());
            if parent.is_none() {
                self.root = Some(next);
            }
            let root = self.root_of(of.mem, next);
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
            let asked = Cell::new(false);
            let subject = Subject {
                rules,
                of,
                element: next,
                around: parent.as_ref(),
                root: root.as_ref(),
                found: &self.holding(maker, rules, of, (next, false), &own, &asked),
                containers: &|| {
                    asked.set(true);
                    self.sizes(of, next, false)
                },
            };
            let made = maker.each(&subject, passed.as_ref());
            self.round.began(next, &made.plain);
            let asks = asked.get() || may_ask(rules, &pseudo, &made.style);
            let entry = Entry {
                style: made.style,
                plain: made.plain,
                passed: made.passed,
                pseudo,
                rules: own,
                children: recalc::children(of.mem, next),
                is_host: !node::shadow(of.mem, next).is_none(),
                depth,
                states: self.states(rules, of, next),
                placed: made.placed,
                asks,
            };
            self.entries.entry(next, || entry);
        }
    }

    /// Whether a rule is about a pseudo-element of an element that has its own style, in whatever state.
    pub fn has_pseudo(&self, element: Ref<Node>, name: Element) -> bool {
        self.has_pseudo_in(element, name, 0)
    }

    /// Whether one is about it in these of `pseudo::state`.
    pub fn has_pseudo_in(&self, element: Ref<Node>, name: Element, states: u16) -> bool {
        let entry = self.entries.get(element).expect("the element's style");
        let all = entry.pseudo.iter().flat_map(|all| all.iter());
        let mut own = all.filter(|found| found.pseudo == Some((name, 0)));
        own.any(|found| found.states & !states == 0)
    }

    /// css-pseudo-4 §4.1 Generated Content Pseudo-elements: whether a rule about this one of an element that has its own style declares its
    /// `content`. Without such a rule it computes to `none`, and there is no box.
    pub fn has_content(&self, rules: &Scopes, element: Ref<Node>, name: Element) -> bool {
        let entry = self.entries.get(element).expect("the element's style");
        let all = entry.pseudo.iter().flat_map(|all| all.iter());
        let mut own = all.filter(|found| found.pseudo == Some((name, 0)));
        own.any(|found| {
            rules
                .get(found.set)
                .get(found.rule)
                .is_some_and(|rule| rule.has_content)
        })
    }

    /// Which of these longhands the rules about a pseudo-element of an element declare.
    pub fn declares<const N: usize>(
        &self,
        rules: &Scopes,
        element: Ref<Node>,
        name: Element,
        longhands: [&str; N],
    ) -> [bool; N] {
        let entry = self.entries.get(element).expect("the element's style");
        let all = entry.pseudo.iter().flat_map(|all| all.iter());
        let own: Vec<Found> = all
            .filter(|found| found.pseudo == Some((name, 0)))
            .copied()
            .collect();
        let all = declared(rules, &own);
        longhands.map(|name| {
            let of = Of::Property(Property(longhand(name)));
            let mut all = all.iter().flat_map(|own| own.declarations);
            all.any(|own| own.of == of)
        })
    }

    /// What the rules say of an element that has its style, the later ones over those before them.
    pub fn said(&self, rules: &Scopes, element: Ref<Node>) -> Said {
        let mut said = Said::default();
        let entry = self.entries.get(element).expect("the element's style");
        for of in declared(rules, &entry.rules) {
            match of.origin {
                // As in Chrome 159 those that are important come last of a rule.
                Origin::Author => {
                    let all = of.declarations.iter().copied();
                    let (last, first): (Vec<_>, Vec<_>) = all.partition(|of| of.important);
                    said.by_page.merge(of.values, &first);
                    said.by_page.merge(of.values, &last);
                }
                _ => said
                    .by_browser
                    .extend(of.declarations.iter().map(|of| of.of)),
            }
        }
        said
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
        let around = self.entries.get(element);
        let around = &around.expect("the element's style is made first").style;
        self.pseudo_in(maker, rules, of, (element, around), (name, 0, None))
    }

    /// The same of one in these of `pseudo::state` that inherits from another style than the element's, as `::first-letter` from where its text
    /// is, and with these declarations as an element has them in its `style`.
    pub fn pseudo_in(
        &self,
        maker: &mut Maker,
        rules: &Scopes,
        of: Matching<'_>,
        (element, around): (Ref<Node>, &Arc<Style>),
        (name, states, own): ((Element, u32), u16, Option<&Text>),
    ) -> Arc<Style> {
        let entry = self
            .entries
            .get(element)
            .expect("the element's style is made first")
            .clone();
        let all = entry.pseudo.iter().flat_map(|all| all.iter());
        let block = own.map(|own| maker.block(of.store, own.clone(), false));
        let mut own: Vec<Found> = all
            .filter(|found| found.pseudo == Some(name) && found.states & !states == 0)
            .copied()
            .collect();
        rules.sort(&mut own);
        let asked = Cell::new(false);
        let own = self.holding(maker, rules, of, (element, true), &own, &asked);
        let asked = Cell::new(false);
        let kind = match name.0 {
            Element::Before | Element::After => ElementKind::Generated,
            Element::Backdrop => ElementKind::Backdrop,
            Element::FirstLetter => ElementKind::Letter,
            Element::FileSelectorButton => ElementKind::Labeled,
            _ => ElementKind::Plain,
        };
        let root = self.root_style(of.mem, element);
        let mut key = Key {
            around: Around::of(Some(around)),
            root: root.as_ref().map_or(0, |root| root.font()),
            rules: places(rules, &own),
            hints: 0,
            own: block
                .as_ref()
                .map_or(0, |block| Arc::as_ptr(block) as usize),
            over: Vec::new(),
            kind,
            pseudo: Some(name),
        };
        if let Some((style, _)) = maker.found(&mut key, Some(around)) {
            return style;
        }
        let mut declared = declared(rules, &own);
        let base = maker.styles.environment().base.clone();
        if let Some(block) = &block {
            let behind = declared.iter().position(|of| of.context > context::OWN);
            let behind = behind.unwrap_or(declared.len());
            declared.insert(
                behind,
                Declared::of_block(block, Origin::Author, base.as_deref()),
            );
        }
        let on = On {
            around: Some(around),
            root: root.as_deref(),
            attribute: &|name| {
                asked.set(true);
                attribute(of.store, of.mem, element, QName::plain(name))
            },
            place: &|| (0, 0),
            containers: &|| {
                asked.set(true);
                self.sizes(of, element, true)
            },
            kind,
            is_past: false,
            is_styled: None,
        };
        let style = Arc::new(maker.styles.make(of.store, &on, &declared));
        if !asked.get() {
            let from = (Some(around), root.as_ref());
            maker.keep(key, &style, from, Vec::new(), held(rules, &own));
        }
        style
    }

    /// The style that an element would have by its rules with this declaration, or none, over all of them, once it has its own.
    pub fn over(
        &self,
        maker: &mut Maker,
        rules: &Scopes,
        of: Matching<'_>,
        element: Ref<Node>,
        text: Text,
    ) -> Option<Arc<Style>> {
        let entry = self.entries.get(element)?;
        let around = shadow::around(of.store, of.mem, element);
        let around = around.and_then(|r| self.entries.get(r));
        let root = self.root_of(of.mem, element);
        let subject = Subject {
            rules,
            of,
            element,
            around: around.map(|entry| &entry.style),
            root: root.as_ref(),
            found: &self.holding(
                maker,
                rules,
                of,
                (element, false),
                &entry.rules,
                &Cell::new(false),
            ),
            containers: &|| self.sizes(of, element, false),
        };
        let over = [(maker.over_all(of.store, &text), Origin::Transition)];
        Some(maker.made_over(&subject, &over, How::Once).0)
    }

    /// The style of an element with what its animations make of it now, once it has its own.
    pub fn moved(
        &self,
        maker: &mut Maker,
        rules: &Scopes,
        of: Matching<'_>,
        element: Ref<Node>,
    ) -> Option<Arc<Style>> {
        let entry = self.entries.get(element)?;
        let around = shadow::around(of.store, of.mem, element);
        let around = around.and_then(|r| self.entries.get(r));
        let root = self.root_of(of.mem, element);
        let subject = Subject {
            rules,
            of,
            element,
            around: around.map(|entry| &entry.style),
            root: root.as_ref(),
            found: &self.holding(
                maker,
                rules,
                of,
                (element, false),
                &entry.rules,
                &Cell::new(false),
            ),
            containers: &|| self.sizes(of, element, false),
        };
        let layers = of.elements.effects(element, None);
        Some(match layers.is_empty() {
            true => entry.plain.clone(),
            false => maker.moved(&subject, &entry.plain, &layers),
        })
    }

    /// The style that a child of an element would have by these declarations alone, once the element has its own; or what they are to an
    /// element that is around nothing.
    pub fn within(
        &self,
        maker: &mut Maker,
        (store, mem): (&Store, &Mem),
        element: Option<Ref<Node>>,
        text: Text,
    ) -> Arc<Style> {
        let around = element.and_then(|element| self.entries.get(element));
        let around = around.map(|entry| entry.style.clone());
        let root = element.and_then(|element| self.root_style(mem, element));
        maker.alone(store, around.as_ref(), root.as_ref(), text)
    }

    /// The style that an element has by its own rules in one with this style, once it has its own: that of its copy in the shadow tree of a
    /// `use`, SVG 2 §5.6.
    pub fn copied(
        &self,
        maker: &mut Maker,
        rules: &Scopes,
        of: Matching<'_>,
        element: Ref<Node>,
        around: &Arc<Style>,
    ) -> Arc<Style> {
        let entry = self.entries.get(element);
        let own = &entry.expect("the element's style is made first").rules;
        let root = self.root_style(of.mem, element);
        let subject = Subject {
            rules,
            of,
            element,
            around: Some(around),
            root: root.as_ref(),
            found: &self.holding(maker, rules, of, (element, false), own, &Cell::new(false)),
            containers: &|| self.sizes(of, element, false),
        };
        maker.made(&subject).0
    }

    /// css-values-4 §6: the pixels that one of a unit is on an element, once it has its own style.
    pub fn length(
        &self,
        maker: &Maker,
        of: Matching<'_>,
        element: Ref<Node>,
        unit: Unit,
    ) -> Option<f64> {
        let near = Near {
            style: &self.entries.get(element)?.style,
            root: self.root_style(of.mem, element),
            sizes: self.sizes(of, element, false),
        };
        maker.styles.length(&near, 1.0, unit)
    }

    /// css-scoping-1 §3.5 Name-Defining Constructs: the keyframes of the name that an element's `animation-name` says, in the tree whose
    /// rule or `style` attribute says it.
    pub fn keyframes(
        &self,
        scopes: &Scopes,
        (store, mem): (&Store, &Mem),
        element: Ref<Node>,
        name: Name,
    ) -> Option<Vec<Frame>> {
        let entry = self.entries.get(element)?;
        let says = |all: &[Declaration]| all.iter().any(|one| motion::is_name(one.of));
        let own = style_of(store, mem, element);
        let own = own.filter(|text| says(&block::read(store, text, false).declarations));
        let by_rule = || {
            let mut found = entry.rules.iter().rev();
            let found = found.find(|found| says(declared(scopes, &[**found])[0].declarations));
            found.map(|found| found.set)
        };
        let set = match own {
            Some(_) => scopes.of(mem, element).iter().last(),
            None => by_rule(),
        };
        scopes.get(set?).keyframes(store, name)
    }

    /// The style of the root of the element's tree, if it is made.
    pub(crate) fn root_style(&self, mem: &Mem, element: Ref<Node>) -> Option<Arc<Style>> {
        let root = self.entries.get(scopes::root_of(mem, element));
        root.map(|entry| entry.style.clone())
    }

    /// What a style of the element itself has for the root's. None for the root, whose `rem` is of the font that it gets.
    pub(crate) fn root_of(&self, mem: &Mem, element: Ref<Node>) -> Option<Arc<Style>> {
        let is_root = scopes::root_of(mem, element) == element;
        self.root_style(mem, element).filter(|_| !is_root)
    }
}

/// What the declarations over all others are to the style that is made with them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum How {
    /// They come again, so the style is kept.
    Kept,
    Once,
    /// They are what moves now, of an element whose rules say so much of its look: see `On::is_styled`.
    Moved {
        is_styled: bool,
    },
    /// They are what the element had, and nothing that is around it now changes them.
    Past,
}

impl Maker {
    /// The style of the initial values.
    pub fn initial(&self) -> &Arc<Style> {
        self.styles.initial()
    }

    pub fn new(store: &Store, rules: &Rules, environment: Environment) -> Maker {
        Maker {
            styles: Styles::new(store, environment, rules.registered.clone()),
            shared: HashMap::default(),
            blocks: HashMap::default(),
            made: 0,
        }
    }

    /// The style that was kept by the key, with whether it was made in this very style around. Where there is none the key has all of that style
    /// from now on.
    fn found(&self, key: &mut Key, around: Option<&Arc<Style>>) -> Option<(Arc<Style>, bool)> {
        let shared = self.shared.get(key).or_else(|| {
            key.around = Around::Whole(around.map_or(0, |style| Arc::as_ptr(style) as usize));
            self.shared.get(key)
        })?;
        let is_same = shared.around.as_ref().map(Arc::as_ptr) == around.map(Arc::as_ptr);
        Some((shared.style.clone(), is_same))
    }

    /// Keeps a style that says nothing which its key does not. The key is one of `found`.
    fn keep(
        &mut self,
        mut key: Key,
        style: &Arc<Style>,
        (around, root): (Option<&Arc<Style>>, Option<&Arc<Style>>),
        blocks: Vec<Arc<Block>>,
        rules: Vec<Arc<RuleSet>>,
    ) {
        if self.shared.len() >= KEPT {
            self.shared.clear();
            self.blocks.clear();
        }
        if !style.takes {
            key.around = Around::of(around);
        }
        let shared = Shared {
            style: style.clone(),
            around: around.cloned(),
            _root: root.cloned(),
            _blocks: blocks,
            _rules: rules,
        };
        self.shared.insert(key, shared);
    }

    pub(crate) fn styles(&self) -> &Styles {
        &self.styles
    }

    pub(crate) fn block(&mut self, store: &Store, text: Text, quirks: bool) -> Arc<Block> {
        if let Some(block) = self.blocks.get(&text) {
            return block.clone();
        }
        let block = block::read(store, &text, quirks);
        let block = Arc::new(block);
        self.blocks.insert(text, block.clone());
        block
    }

    /// The computed value of a custom property in a style. One without a value has an empty one.
    pub fn custom(&self, style: &Style, name: Name) -> Computed {
        let value = self.styles.value(style, Of::Custom(name));
        value.unwrap_or_else(|| styles::of_text(Text::from("")))
    }

    /// Whether a transition of it has a way from the one to the other.
    pub fn is_continuous(
        &self,
        store: &Store,
        name: Name,
        ends: [&Computed; 2],
        current: &Computed,
    ) -> bool {
        let mixed = self
            .styles
            .mixed(store, name, ends, Way::Share(0.5), current);
        mixed.is_some()
    }

    /// The style of an element by its rules, and whether it asked for its place among its siblings.
    pub(crate) fn made(&mut self, subject: &Subject<'_>) -> (Arc<Style>, bool) {
        self.made_over(subject, &[], How::Kept)
    }

    /// The style by declarations alone, of what is no element.
    pub fn alone(
        &mut self,
        store: &Store,
        around: Option<&Arc<Style>>,
        root: Option<&Arc<Style>>,
        text: Text,
    ) -> Arc<Style> {
        let block = self.block(store, text, false);
        let base = self.styles.environment().base.clone();
        let declared = [Declared::of_block(&block, Origin::Author, base.as_deref())];
        let on = On {
            around: around.map(|style| &**style),
            root: root.map(|style| &**style),
            attribute: &|_| None,
            place: &|| (1, 1),
            containers: &|| [None; 2],
            kind: ElementKind::Plain,
            is_past: false,
            is_styled: None,
        };
        Arc::new(self.styles.make(store, &on, &declared))
    }

    /// The styles of an element for its `Entry`. `passed`: the one that it has its own from but for transitions.
    pub(crate) fn each(&mut self, subject: &Subject<'_>, passed: Option<&Arc<Style>>) -> Made {
        let (own, placed) = self.made(subject);
        let mut layers = subject.of.elements.effects(subject.element, None);
        let shown =
            |maker: &mut Maker, subject: &Subject<'_>, own: &Arc<Style>, layers: &[Layer]| {
                match layers.is_empty() {
                    true => own.clone(),
                    false => maker.moved(subject, own, layers),
                }
            };
        let style = shown(self, subject, &own, &layers);
        let is_alike = match (subject.around, passed) {
            (Some(around), Some(passed)) => Arc::ptr_eq(around, passed),
            _ => true,
        };
        let count = layers.len();
        layers.retain(|layer| !layer.is_transition);
        if is_alike && layers.len() == count {
            let passed = style.clone();
            return Made {
                style,
                plain: own,
                passed,
                placed,
            };
        }
        let subject = &Subject {
            around: passed,
            ..*subject
        };
        let plain = if is_alike { own } else { self.made(subject).0 };
        let passed = shown(self, subject, &plain, &layers);
        Made {
            style,
            plain,
            passed,
            placed,
        }
    }

    /// The declarations of the element's attribute `style`.
    pub(crate) fn own_block(&mut self, subject: &Subject<'_>) -> Option<Arc<Block>> {
        let Subject { of, element, .. } = *subject;
        let own = style_of(of.store, of.mem, element)?;
        let own = of.elements.exact_style(element).unwrap_or(own);
        Some(self.block(of.store, own, of.quirks))
    }

    /// The same with some declarations over all others.
    pub(crate) fn made_over(
        &mut self,
        subject: &Subject<'_>,
        over: &[(Arc<Block>, Origin)],
        how: How,
    ) -> (Arc<Style>, bool) {
        let Subject {
            rules,
            of,
            element,
            around,
            root,
            found,
            containers,
        } = *subject;
        let (store, mem) = (of.store, of.mem);
        let hints = hints(store, mem, element);
        let hints =
            (!hints.is_empty()).then(|| self.block(store, Text::from(hints.as_str()), false));
        let own = self.own_block(subject);
        let is_svg = |r: Ref<Node>| mem.get(r).name().space() == Space::Svg;
        let parent = mem.get(element).parent().some();
        let parent = parent.filter(|r| mem.get(*r).is_a(Kind::Element));
        let of_input = || {
            let kind = attribute(store, mem, element, QName::plain(store.name("type")));
            kind.map(|kind| kind.to_string().to_ascii_lowercase())
        };
        let of_html = || match mem.get(element).name() {
            name if !name.is_html() => ElementKind::Plain,
            name => match &store.text(name.local()).to_string()[..] {
                "input" => match of_input().as_deref() {
                    Some("checkbox" | "radio") => ElementKind::Mark,
                    Some("image") => ElementKind::Replaced,
                    Some("button" | "reset" | "submit") => ElementKind::Labeled,
                    _ => ElementKind::Control,
                },
                "select" if rows(store, mem, element).is_none() => ElementKind::Menu,
                "textarea" | "select" | "meter" | "progress" => ElementKind::Control,
                "button" => ElementKind::Button,
                "legend" => ElementKind::Legend,
                "table" => ElementKind::Table,
                "audio" | "br" | "canvas" | "embed" | "iframe" | "img" | "object" | "video"
                | "wbr" => ElementKind::Replaced,
                _ => ElementKind::Plain,
            },
        };
        let kind = match is_svg(element).then_some(parent).flatten() {
            Some(parent) if is_svg(parent) => ElementKind::Drawn,
            Some(_) => ElementKind::Svg,
            None => of_html(),
        };
        let place =
            |block: &Option<Arc<Block>>| block.as_ref().map_or(0, |b| Arc::as_ptr(b) as usize);
        let mut key = Key {
            around: Around::of(around),
            root: root.map_or(0, |root| root.font()),
            rules: places(rules, found),
            hints: place(&hints),
            own: place(&own),
            over: over
                .iter()
                .map(|(block, origin)| (Arc::as_ptr(block) as usize, *origin))
                .collect(),
            kind,
            pseudo: None,
        };
        let is_kept = how != How::Past;
        let kept = is_kept.then(|| self.found(&mut key, around)).flatten();
        if let Some((kept, is_same)) = &kept
            && (*is_same || cfg!(not(debug_assertions)))
        {
            return (kept.clone(), false);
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
        let above = over.iter();
        declared.extend(above.map(|(block, origin)| Declared::of_block(block, *origin, base)));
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
            containers: &|| {
                asked.set(true);
                containers()
            },
            kind,
            is_past: how == How::Past,
            is_styled: match how {
                How::Moved { is_styled } => Some(is_styled),
                _ => None,
            },
        };
        let style = Arc::new(self.styles.make(store, &on, &declared));
        if let Some((kept, _)) = kept {
            debug_assert!(
                kept.is(&style),
                "a style that another element's stands for says the same: its Heritage lacks something of the style around",
            );
            return (kept, false);
        }
        self.made += 1;
        if how == How::Kept && !asked.get() && !placed.get() {
            let blocks = over.iter().map(|(block, _)| block.clone());
            let blocks = blocks.chain([hints, own].into_iter().flatten());
            let from = (around, root);
            self.keep(key, &style, from, blocks.collect(), held(rules, found));
        }
        (style, placed.get())
    }
}

/// Whether one of the rules for the pseudo-elements of an element with this style, which are made each time that they are asked for, may ask for
/// something of a container.
pub(crate) fn may_ask(rules: &Scopes, found: &Option<Arc<[Found]>>, style: &Style) -> bool {
    let mut found = found.iter().flat_map(|all| all.iter());
    found.any(|found| {
        let rule = rules.get(found.set).get(found.rule);
        rule.expect("it was found").may.asks(style)
    })
}

/// What tells the rules from all others as long as `held` has theirs.
fn places(rules: &Scopes, found: &[Found]) -> Vec<(usize, u32, u16)> {
    let place = |found: &Found| {
        let (set, rule, layer) = rules.get(found.set).origin(found.rule);
        (Arc::as_ptr(set) as usize, rule, layer)
    };
    found.iter().map(place).collect()
}

fn held(rules: &Scopes, found: &[Found]) -> Vec<Arc<RuleSet>> {
    let mut all: Vec<Arc<RuleSet>> = Vec::new();
    for found in found {
        let (of, ..) = rules.get(found.set).origin(found.rule);
        if !all.iter().any(|one| Arc::ptr_eq(one, of)) {
            all.push(of.clone());
        }
    }
    all
}

pub(crate) fn declared<'a>(rules: &'a Scopes, found: &[Found]) -> Vec<Declared<'a>> {
    let one = |found: &Found| {
        let rules = rules.get(found.set);
        let at = rules.get(found.rule).expect("it was found");
        let used = rules.sheet(at.sheet);
        Declared::of_rule(used, at.rule, (found.context, at.layer))
    };
    found.iter().map(one).collect()
}

/// The text of the attribute `style`, unless a policy refuses it.
fn style_of(store: &Store, mem: &Mem, element: Ref<Node>) -> Option<Text> {
    let value = attributes::style(store, mem, element)?;
    Some(text::whole(store, mem, value))
}

/// HTML §15.5.16 The select element: how many rows its list box shows, or none for a drop-down box.
pub fn rows(store: &Store, mem: &Mem, select: Ref<Node>) -> Option<u32> {
    let of = |name| attribute(store, mem, select, QName::plain(store.name(name)));
    let size = of("size").and_then(|size| above_zero(&size.to_string()));
    match of("multiple") {
        Some(_) => Some(size.unwrap_or(4)).filter(|size| *size != 1),
        None => size.filter(|size| *size > 1),
    }
}

/// HTML §2.3.4.2 Non-negative integers, of an attribute that is limited to more than zero.
pub fn above_zero(value: &str) -> Option<u32> {
    let value = value.trim_ascii_start().trim_start_matches('+');
    let end = value.find(|c: char| !c.is_ascii_digit());
    let count = value[..end.unwrap_or(value.len())].parse().ok();
    count.filter(|count| *count > 0)
}

pub(crate) fn attribute(store: &Store, mem: &Mem, element: Ref<Node>, name: QName) -> Option<Text> {
    let value = Attributes::find(mem, node::attributes(mem, element), name);
    value.map(|value| text::whole(store, mem, value))
}

/// css-values-5 §10 Tree Counting Functions: the element's place among its siblings from 1, and how many they are.
pub(crate) fn place_of(mem: &Mem, element: Ref<Node>) -> (u32, u32) {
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
