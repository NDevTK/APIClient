//! The styles of a tree that changed: those that a change reaches are made again, and those of what is in them as long as they differ
//! (docs/renderer-design.md §13, "What a change reaches"). A machine that rests between two elements.
//!
//! A change says which node it was of and not what it changed, so what an element says of itself is held against its chain, and its
//! children against those that it had when its style was made. An element that left the tree is forgotten with all that was in it.

use crate::invalidation::{Reach, Subjects, Ways};
use crate::matching::Matching;
use crate::memo::Own;
use crate::pseudo::State;
use crate::resolver::{Entry, Maker, Resolver, split};
use crate::rules::{Key, Rules};
use crate::selector_parser::lowered;
use renderer_base::Work;
use renderer_base::hash::Seeded;
use renderer_content::store::Name;
use renderer_dom::{Attributes, Kind, Node, QName, Tree, node, shadow};
use renderer_heap::{Mem, Ref};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::task::Poll;

/// Elements of which boxes were told, beyond which all count as changed.
const TOLD: usize = 1 << 14;

/// What of the changes was not followed up yet.
#[derive(Clone, Default)]
pub(crate) struct Round {
    /// Those that a change was of.
    nodes: Vec<Ref<Node>>,
    /// Those that left their place, each with what was in it.
    gone: Vec<Ref<Node>>,
    walks: Vec<Walk>,
    /// Whose style is to be made again, and whether their rules are to be found again.
    marks: HashMap<Ref<Node>, bool, Seeded>,
    /// The same by how deep they stand, since a style is made of that around.
    order: BTreeMap<u32, Vec<Ref<Node>>>,
    now: Option<(Ref<Node>, bool)>,
    /// The style of a root is another, which any style in the tree may have asked.
    anew: bool,
    /// Those above which all were asked already.
    climbed: HashSet<Ref<Node>, Seeded>,
    /// Elements whose boxes may be others, or none where all may be.
    told: Vec<Ref<Node>>,
    is_all_told: bool,
}

/// A look through the elements that a change may reach.
#[derive(Clone)]
struct Walk {
    /// It goes through what is in it, from behind this child on if there is one.
    root: Ref<Node>,
    behind: Option<Ref<Node>>,
    at: Option<(Ref<Node>, i32)>,
    near: Vec<Arc<Subjects>>,
    deep: Vec<Arc<Subjects>>,
    /// Their chains are others.
    forgets: bool,
}

impl Walk {
    fn new(root: Ref<Node>, behind: Option<Ref<Node>>) -> Walk {
        Walk {
            root,
            behind,
            at: None,
            near: Vec::new(),
            deep: Vec::new(),
            forgets: false,
        }
    }

    fn all(root: Ref<Node>, behind: Option<Ref<Node>>) -> Walk {
        let any = Subjects {
            any: true,
            ..Subjects::default()
        };
        Walk {
            deep: vec![Arc::new(any)],
            ..Walk::new(root, behind)
        }
    }

    fn add(&mut self, reach: &Reach) {
        let some = |of: &Arc<Subjects>| (!of.is_empty()).then(|| of.clone());
        self.near.extend(some(&reach.near));
        self.deep.extend(some(&reach.deep));
    }

    fn is_empty(&self) -> bool {
        self.near.is_empty() && self.deep.is_empty() && !self.forgets
    }

    /// The next node, and how deep it stands below the root; `enters`: what is in the one before is looked through.
    fn next(&self, mem: &Mem, enters: bool) -> Option<(Ref<Node>, i32)> {
        let begin = || match self.behind {
            // A sibling that went elsewhere meanwhile leaves all of them.
            Some(behind) if mem.get(behind).parent() == self.root => (behind, 1, false),
            _ => (self.root, 0, true),
        };
        let (mut at, mut depth, enters) = self
            .at
            .map_or_else(begin, |(at, depth)| (at, depth, enters));
        if enters {
            return node::after(mem, self.root, at).map(|(next, by)| (next, depth + by));
        }
        while at != self.root {
            if let Some(next) = mem.get(at).next().some() {
                return Some((next, depth));
            }
            (at, depth) = (mem.get(at).parent().some()?, depth - 1);
        }
        None
    }
}

/// The elements in a node, for `Entry::children`.
pub(crate) fn children(mem: &Mem, r: Ref<Node>) -> Arc<[Ref<Node>]> {
    let is_element = |r: &Ref<Node>| mem.get(*r).is_a(Kind::Element);
    node::children(mem, r).filter(is_element).collect()
}

impl Round {
    fn mark(&mut self, r: Ref<Node>, depth: u32, matches: bool) {
        let mut is_new = false;
        let mark = self.marks.entry(r).or_insert_with(|| {
            is_new = true;
            matches
        });
        *mark |= matches;
        if is_new {
            self.order.entry(depth).or_default().push(r);
        }
    }

    fn next(&mut self) -> Option<(Ref<Node>, bool)> {
        let mut first = self.order.first_entry()?;
        let r = first.get_mut().pop().expect("a depth that has some");
        if first.get().is_empty() {
            first.remove();
        }
        let matches = self.marks.remove(&r).expect("it was marked");
        Some((r, matches))
    }

    fn tell(&mut self, r: Ref<Node>) {
        if self.told.len() >= TOLD {
            self.is_all_told = true;
            self.told.clear();
        }
        if !self.is_all_told {
            self.told.push(r);
        }
    }

    fn is_done(&self) -> bool {
        self.nodes.is_empty()
            && self.gone.is_empty()
            && self.walks.is_empty()
            && self.order.is_empty()
            && self.now.is_none()
    }
}

impl Resolver {
    /// The children, the attributes, the text or a state of these nodes changed.
    pub fn changed(&mut self, nodes: impl IntoIterator<Item = Ref<Node>>) {
        // An element that was only asked beside others is not looked for.
        for r in std::mem::take(&mut self.memo.made) {
            if self.entries.get(r).is_none() {
                self.memo.forget(r);
            }
        }
        self.memo.settled();
        self.now = None;
        let round = &mut self.round;
        // The tree that these went through is another.
        round.walks.iter_mut().for_each(|walk| walk.at = None);
        round.climbed.clear();
        let mut seen: HashSet<Ref<Node>, Seeded> = round.nodes.iter().copied().collect();
        let new = nodes.into_iter().filter(|r| seen.insert(*r));
        round.nodes.extend(new);
    }

    /// The elements whose styles, children or attributes are others since this was asked last, or none where all may be. Those that
    /// left the tree are among them. It is asked once `follow` is ready.
    pub fn take_told(&mut self) -> Option<Vec<Ref<Node>>> {
        debug_assert!(self.round.is_done(), "the changes are followed up first");
        let told = std::mem::take(&mut self.round.told);
        let is_all = std::mem::take(&mut self.round.is_all_told);
        (!is_all).then_some(told)
    }

    /// Goes on with what the changes reach, behind which each style that is there is the one of now.
    pub fn follow(
        &mut self,
        maker: &mut Maker,
        rules: &Rules,
        of: Matching<'_>,
        work: &mut Work,
    ) -> Poll<()> {
        if self.round.is_done() {
            return Poll::Ready(());
        }
        loop {
            if work.is_done() {
                return Poll::Pending;
            }
            if let Some(r) = self.round.nodes.pop() {
                self.look(rules, of, r);
                work.charge(8);
            } else if let Some(r) = self.round.gone.pop() {
                self.forget(r);
                work.charge(1);
            } else if let Some(walk) = self.round.walks.pop() {
                self.walk(of, walk);
                work.charge(1);
            } else if let Some((r, matches)) = self.round.now.take().or_else(|| self.round.next()) {
                if self
                    .again(maker, rules, of, (r, matches), work)
                    .is_pending()
                {
                    self.round.now = Some((r, matches));
                    return Poll::Pending;
                }
            } else {
                break;
            }
        }
        self.round.anew = false;
        self.round.climbed.clear();
        Poll::Ready(())
    }

    fn mark(&mut self, r: Ref<Node>, matches: bool) {
        if let Some(entry) = self.entries.get(r) {
            self.round.mark(r, entry.depth, matches);
        }
    }

    fn forget(&mut self, r: Ref<Node>) {
        self.memo.forget(r);
        self.round.tell(r);
        if let Some(entry) = self.entries.get(r) {
            self.round.gone.extend(entry.children.iter());
            self.entries.remove(r);
        }
    }

    /// Finds whom the change of a node reaches.
    fn look(&mut self, rules: &Rules, of: Matching<'_>, r: Ref<Node>) {
        let node = of.mem.get(r);
        if node.is_a(Kind::Element) {
            return self.look_at(rules, of, r);
        }
        if node.has_children() {
            // The children of a document or of a shadow root have none around that says which they were.
            let others = children(of.mem, r);
            let others = others.iter().filter(|child| Some(**child) != self.root);
            self.round.gone.extend(others);
        } else if let Some(parent) = of.element(node.parent()) {
            self.look_at(rules, of, parent);
        }
    }

    fn look_at(&mut self, rules: &Rules, of: Matching<'_>, r: Ref<Node>) {
        self.round.tell(r);
        self.look_above(rules, of, r);
        self.look_anywhere(&rules.invalidation.anywhere, of, r);
        let forms = &rules.invalidation.forms;
        if !forms.is_empty() && is_of_form(of.mem, r) {
            self.look_anywhere(forms, of, r);
        }
        let parent = of.parent(r);
        let Some(entry) = self.entries.get(r).cloned() else {
            // One that stood there already without being asked for: what it said of itself is not known.
            let siblings = parent.and_then(|parent| self.entries.get(parent));
            let siblings = siblings.map(|entry| entry.children.clone());
            let siblings = siblings.filter(|all| all.contains(&r));
            self.round
                .gone
                .extend(siblings.iter().flat_map(|all| all.iter()));
            return;
        };
        self.mark(r, true);

        let mut below = Walk::new(r, None);
        let now = children(of.mem, r);
        if now != entry.children {
            let (old, new): (HashSet<_>, HashSet<_>) = (
                entry.children.iter().copied().collect(),
                now.iter().copied().collect(),
            );
            let others: Vec<Ref<Node>> = old.symmetric_difference(&new).copied().collect();
            if !forms.is_empty() && others.iter().any(|r| has_control(of.mem, *r)) {
                self.look_anywhere(forms, of, r);
            }
            self.round.gone.extend(others);
            below.add(&rules.invalidation.children);
            for child in now.iter() {
                if self.entries.get(*child).is_some_and(|entry| entry.placed) {
                    self.mark(*child, true);
                }
            }
            let entry = self.entries.entry(r, || unreachable!("it is there"));
            entry.children = now;
        }

        let own = self.memo.own(of, r);
        let chain = self.memo.given(r);
        let is_same = chain.is_some_and(|chain| own.is(chain));
        let is_known = chain.is_some_and(|chain| !chain.outside) && !own.is_outside();
        let name = of.mem.get(r).name();
        // What is in these is what they say, be it a state or a hint.
        let says = [Name::FIELDSET, Name::OPTGROUP, Name::SELECT, Name::TABLE];
        let mut beside = Walk::new(r, None);
        if is_same || is_known {
            let mut keys = Vec::new();
            own.keys(&mut keys);
            if let Some(chain) = chain.filter(|_| !is_same) {
                let mut facts = Vec::new();
                own.differs(of.store, chain, &mut facts);
                keys.extend(facts.iter().copied());
                let ways = facts
                    .iter()
                    .filter_map(|key| rules.invalidation.facts.get(key));
                add(ways, &mut below, &mut beside);
            }
            other_keys(of, r, &mut keys);
            let ways = keys
                .iter()
                .filter_map(|key| rules.invalidation.states.get(key));
            add(ways, &mut below, &mut beside);
        } else {
            (below, beside) = (Walk::all(r, None), Walk::all(r, None));
        }
        if name.is_html() && says.contains(&name.local()) {
            below = Walk::all(r, None);
        }
        if !is_same {
            self.memo.forget(r);
            below.forgets = true;
        }
        self.begin(of, r, below, beside);
    }

    /// Whom a change reaches that stands above it, be it in the flat tree, and what is in an element whose direction is that of a text in
    /// it.
    fn look_above(&mut self, rules: &Rules, of: Matching<'_>, r: Ref<Node>) {
        let above = &rules.invalidation.above;
        let dir = QName::plain(Name::DIR);
        let direction = rules.invalidation.facts.get(&Key::Attribute(Name::DIR));
        let mut open = vec![r];
        while let Some(r) = open.pop() {
            if !self.round.climbed.insert(r) {
                continue;
            }
            if self.entries.get(r).is_some() {
                if !above.is_empty() {
                    self.look_from(rules, of, r);
                }
                let own = Attributes::find(of.mem, node::attributes(of.mem, r), dir);
                let is_auto = || {
                    let own = own.map(|v| renderer_js::text::whole(of.store, of.mem, v));
                    let own = own.map(|own| own.to_string().to_ascii_lowercase());
                    own.is_some_and(|own| own != "ltr" && own != "rtl")
                };
                let by_text = own.is_some() || of.mem.get(r).name() == QName::html(Name::BDI);
                if let Some(ways) = direction.filter(|_| by_text)
                    && (own.is_none() || is_auto())
                {
                    let mut walk = Walk::new(r, None);
                    walk.add(&ways.below);
                    self.round.walks.push(walk);
                    self.mark(r, true);
                }
            }
            let parent = of.parent(r);
            let flat = shadow::flat_parent(of.store, of.mem, r);
            open.extend(parent);
            if let Some(flat) = of
                .element(flat.unwrap_or_default())
                .filter(|_| flat != parent)
            {
                // A host has the focus that something in its shadow tree has.
                self.mark(flat, true);
                open.push(flat);
            }
        }
    }

    /// Something in the element changed.
    fn look_from(&mut self, rules: &Rules, of: Matching<'_>, r: Ref<Node>) {
        let own = self.memo.own(of, r);
        if own.is_outside() {
            self.mark(r, true);
            self.round.walks.push(Walk::all(r, None));
            let parent = of.parent(r);
            self.round
                .walks
                .extend(parent.map(|parent| Walk::all(parent, Some(r))));
            return;
        }
        let (mut below, mut beside) = (Walk::new(r, None), Walk::new(r, None));
        let mut keys = Vec::new();
        own.keys(&mut keys);
        other_keys(of, r, &mut keys);
        for above in keys
            .iter()
            .filter_map(|key| rules.invalidation.above.get(key))
        {
            // A state that comes up from what is in the element may be the one that it lost.
            let mut keys = above.itself.keys.iter();
            let by_state = keys.any(|key| matches!(key, Key::State(_)));
            if by_state || self.has_one(&above.itself, of, r) {
                self.mark(r, true);
            }
            add(std::iter::once(&above.ways), &mut below, &mut beside);
        }
        self.begin(of, r, below, beside);
    }

    /// Looks through what is in the element, and what stands behind it.
    fn begin(&mut self, of: Matching<'_>, r: Ref<Node>, below: Walk, beside: Walk) {
        if !below.is_empty() {
            self.round.walks.push(below);
        }
        if let Some(parent) = of.parent(r).filter(|_| !beside.is_empty()) {
            self.round.walks.push(Walk {
                root: parent,
                behind: Some(r),
                ..beside
            });
        }
    }

    fn look_anywhere(&mut self, all: &Arc<Subjects>, of: Matching<'_>, r: Ref<Node>) {
        if all.is_empty() {
            return;
        }
        let root = std::iter::successors(Some(r), |r| of.mem.get(*r).parent().some()).last();
        let root = root.expect("it begins with one");
        let is_it = |walk: &Walk| {
            let mut deep = walk.deep.iter();
            deep.any(|of| Arc::ptr_eq(of, all))
        };
        if !self.round.walks.iter().any(is_it) {
            let mut walk = Walk::new(root, None);
            walk.deep.push(all.clone());
            self.round.walks.push(walk);
        }
    }

    /// One node of a walk, which is put back unless it was the last.
    fn walk(&mut self, of: Matching<'_>, mut walk: Walk) {
        let enters = walk.at.is_some_and(|(at, _)| {
            (!walk.deep.is_empty() || walk.forgets) && self.entries.get(at).is_some()
        });
        walk.at = walk.next(of.mem, enters);
        let Some((r, depth)) = walk.at else {
            return;
        };
        if self.entries.get(r).is_some() {
            let near = walk.near.iter().filter(|_| depth == 1);
            if near.chain(&walk.deep).any(|all| self.has_one(all, of, r)) {
                self.mark(r, true);
            }
            if walk.forgets {
                self.memo.forget(r);
            }
        }
        self.round.walks.push(walk);
    }

    /// Whether the element has one of the keys.
    fn has_one(&mut self, all: &Subjects, of: Matching<'_>, r: Ref<Node>) -> bool {
        if all.any || all.keys.is_empty() {
            return all.any;
        }
        let has = |key: Key| all.keys.contains(&key);
        let tag = of.mem.get(r).name().local_name(of.store);
        if has(Key::Tag(lowered(of.store, tag))) {
            return true;
        }
        let mut keys = Vec::new();
        match self.memo.given(r) {
            Some(chain) if chain.outside => return true,
            Some(chain) => chain.keys(|key| keys.push(key)),
            None => {
                let own = self.memo.own(of, r);
                if own.is_outside() {
                    return true;
                }
                own.keys(&mut keys);
            }
        }
        if keys.into_iter().any(has) {
            return true;
        }
        let mut attributes = Attributes::all(of.mem, node::attributes(of.mem, r));
        attributes
            .any(|(name, _)| has(Key::Attribute(lowered(of.store, name.local_name(of.store)))))
            || all.keys.iter().any(|key| match key {
                Key::State(State::Root) => of.is_root(r),
                Key::State(state) => of.elements.is(r, *state),
                _ => false,
            })
    }

    /// Makes the style of an element again.
    fn again(
        &mut self,
        maker: &mut Maker,
        rules: &Rules,
        of: Matching<'_>,
        (r, matches): (Ref<Node>, bool),
        work: &mut Work,
    ) -> Poll<()> {
        let Some(old) = self.entries.get(r).cloned() else {
            return Poll::Ready(());
        };
        let parent = of.parent(r).and_then(|r| self.entries.get(r));
        let parent = parent.map(|entry| entry.style.clone());
        let root = self.root_style(of.mem, r);
        let (own, pseudo) = if matches {
            if self.now != Some(r) {
                self.finding.begin(rules, of, &mut self.memo, r);
                self.now = Some(r);
            }
            let step = self.finding.step(rules, of, &mut self.memo, r, work);
            let Poll::Ready(found) = step else {
                return Poll::Pending;
            };
            self.now = None;
            split(rules, found)
        } else {
            (old.rules.clone(), old.pseudo.clone())
        };
        work.charge(8);
        let (mut style, placed) = maker.made(rules, of, r, parent.as_ref(), root.as_ref(), &own);
        // One that says the same stays the one it was, so what is in the element keeps its own.
        if !self.round.anew && old.style.is(&style) {
            style = old.style.clone();
        }
        let is_same = Arc::ptr_eq(&style, &old.style);
        if !is_same {
            self.round.anew |= parent.is_none();
            for child in old.children.iter() {
                self.mark(*child, false);
            }
        }
        if !is_same || pseudo != old.pseudo {
            self.round.tell(r);
        }
        let entry = self.entries.entry(r, || unreachable!("it is there"));
        *entry = Entry {
            style,
            pseudo,
            rules: own,
            placed,
            ..old
        };
        Poll::Ready(())
    }
}

/// HTML §4.10.2 Categories: whether it is a form or one of what a form has, or what says something of these.
fn is_control(mem: &Mem, r: Ref<Node>) -> bool {
    const ALL: [Name; 10] = [
        Name::FORM,
        Name::FIELDSET,
        Name::BUTTON,
        Name::INPUT,
        Name::OBJECT,
        Name::OUTPUT,
        Name::SELECT,
        Name::TEXTAREA,
        Name::OPTION,
        Name::PROGRESS,
    ];
    let name = mem.get(r).name();
    name.is_html() && ALL.contains(&name.local())
}

/// Whether what a control is may follow from the element: it is one, or is in one.
fn is_of_form(mem: &Mem, r: Ref<Node>) -> bool {
    let is_one = |r: &Ref<Node>| mem.get(*r).is_a(Kind::Element) && is_control(mem, *r);
    std::iter::successors(Some(r), |r| mem.get(*r).parent().some()).any(|r| is_one(&r))
}

fn has_control(mem: &Mem, r: Ref<Node>) -> bool {
    let is_one = |r: &Ref<Node>| mem.get(*r).is_a(Kind::Element) && is_control(mem, *r);
    std::iter::successors(Some(r), |at| node::after(mem, r, *at).map(|(at, _)| at))
        .any(|r| is_one(&r))
}

/// The keys of an element beside its id and its classes.
fn other_keys(of: Matching<'_>, r: Ref<Node>, to: &mut Vec<Key>) {
    let low = |name: QName| lowered(of.store, name.local_name(of.store));
    to.extend([Key::Tag(low(of.mem.get(r).name())), Key::Any]);
    let attributes = Attributes::all(of.mem, node::attributes(of.mem, r));
    to.extend(attributes.map(|(name, _)| Key::Attribute(low(name))));
}

fn add<'a>(all: impl Iterator<Item = &'a Ways>, below: &mut Walk, beside: &mut Walk) {
    for ways in all {
        below.add(&ways.below);
        beside.add(&ways.beside);
    }
}

impl Own {
    fn keys(&self, to: &mut Vec<Key>) {
        to.extend(self.id.map(Key::Id));
        to.extend(
            self.classes
                .iter()
                .flat_map(|all| all.iter())
                .map(|name| Key::Class(*name)),
        );
    }
}
