//! The styles of a tree that changed: those that a change reaches are made again, and those of what is in them as long as they differ
//! (docs/renderer-design.md §13, "What a change reaches"). A machine that rests between two elements.
//!
//! A change says which node it was of and not what it changed, so what an element says of itself is held against its chain, and its
//! children against those that it had when its style was made. An element that left the tree is forgotten with all that was in it.

use crate::containers;
use crate::invalidation::{Above, Asks, Counted, Invalidation, Reach, Subjects, Ways};
use crate::matching::Matching;
use crate::memo::Own;
use crate::motion;
use crate::pseudo::State;
use crate::resolver::{Entry, Made, Maker, Resolver, Subject, may_ask, split};
use crate::rule_set::Context;
use crate::rules::{Around, Difference, Filter, Found, Key, Rules};
use crate::scopes::{self, Scopes, Sets};
use crate::selector::Simple;
use crate::selector_parser::lowered;
use crate::style::Style;
use crate::variables::Variables;
use renderer_base::Work;
use renderer_base::hash::Seeded;
use renderer_content::store::{Name, Store};
use renderer_dom::{Attributes, Kind, Node, QName, Tree, node, shadow};
use renderer_heap::{Derived, Heap, Mem, Ref};
use renderer_js::object::Class;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::BuildHasher;
use std::sync::Arc;
use std::task::Poll;

/// An element whose style a change made another.
pub struct Moved {
    pub element: Ref<Node>,
    /// The one that the rules gave it then, if it had one.
    pub before: Option<Arc<Style>>,
    /// The one that the rules give it, and that with the animations and transitions that there are.
    pub after: Arc<Style>,
    pub shown: Arc<Style>,
}

/// The styles that a tree had under other rules, or before a question was answered: what there was before a change.
#[derive(Clone)]
pub struct Past {
    entries: Derived<Node, Entry>,
    moved: HashMap<Ref<Node>, Option<Arc<Style>>, Seeded>,
    /// What there was before that, for those whose styles were not made again in between.
    older: Option<Arc<Past>>,
}

impl Past {
    /// These and no others.
    pub(crate) fn only(
        heap: &Arc<Heap>,
        moved: HashMap<Ref<Node>, Option<Arc<Style>>, Seeded>,
    ) -> Past {
        Past {
            entries: Derived::new(heap),
            moved,
            older: None,
        }
    }

    pub(crate) fn of(&self, r: Ref<Node>) -> Option<Arc<Style>> {
        let mut at = Some(self);
        while let Some(past) = at {
            if let Some(before) = past.moved.get(&r) {
                return before.clone();
            }
            if let Some(entry) = past.entries.get(r) {
                return Some(entry.plain.clone());
            }
            at = past.older.as_deref();
        }
        None
    }
}

/// Elements of which boxes were told, beyond which all count as changed.
const TOLD: usize = 1 << 14;

/// What of the changes was not followed up yet.
#[derive(Clone, Default)]
pub(crate) struct Round {
    /// Those that a change was of, and those of which nothing but whether the pointer is there is another.
    nodes: Vec<Ref<Node>>,
    pointed: Vec<Ref<Node>>,
    /// Those that left their place, each with what was in it.
    gone: Vec<Ref<Node>>,
    walks: Vec<Walk>,
    /// Containers that have another size, and elements in them: see `Resolver::look_in`.
    pub(crate) resized: Vec<Ref<Node>>,
    /// Whose style is to be made again, and whether their rules are to be found again.
    marks: HashMap<Ref<Node>, bool, Seeded>,
    /// The same by how deep they stand, since a style is made of that around.
    order: BTreeMap<u32, Vec<Ref<Node>>>,
    now: Option<(Ref<Node>, bool)>,
    /// The style of a root is another, which any style in the tree may have asked.
    anew: bool,
    /// Those above which all were asked already, and those of them that are still asked for what they have in them or beside them, once it is
    /// known of all changes of what they were.
    climbed: HashSet<Ref<Node>, Seeded>,
    asked: Vec<Ref<Node>>,
    changed: Asks,
    /// Those that came into the tree by a change that was looked at.
    come: HashSet<Ref<Node>, Seeded>,
    /// Those whose children were all asked what they are by a change beside them.
    beside: HashSet<Ref<Node>, Seeded>,
    /// Found as the first change is looked at, and which of its trees will be walked.
    hosts: Option<Arc<Hosts>>,
    hosted: HashSet<Ref<Node>, Seeded>,
    /// See `Resolver::take_told`: none where the boxes of all may be others.
    told: Told,
    is_all_told: bool,
    /// Elements that may begin to move, each with the style that it had at the last style change event, if it had one.
    pub moved: HashMap<Ref<Node>, Option<Arc<Style>>, Seeded>,
    pub past: Option<Arc<Past>>,
    /// Each that has another style counts, since a change that comes may still have it move.
    pub keeps_all: bool,
    /// For measurements: the elements whose rules were found again, and the nodes that were walked by.
    pub counts: [u32; 2],
}

/// Elements whose boxes may be others.
#[derive(Clone, Default, Debug)]
pub struct Told {
    pub changed: Vec<Ref<Node>>,
    /// Those of which nothing is another but their own style, the custom properties aside: they have boxes for the same pseudo-elements.
    pub restyled: Vec<Ref<Node>>,
}

impl Told {
    pub fn all(mut self) -> Vec<Ref<Node>> {
        self.changed.append(&mut self.restyled);
        self.changed
    }
}

/// The shadow trees whose rules ask of what is around their hosts.
struct Hosts {
    /// Each with the number of its rules.
    trees: Vec<(Ref<Node>, u16)>,
    /// Of each host and each that is around one, the places of the trees among these.
    around: HashMap<Ref<Node>, Vec<u32>, Seeded>,
    asks: Context,
}

impl Hosts {
    fn of(rules: &Scopes, mem: &Mem) -> Hosts {
        let is_shadow = |(root, _): &(Ref<Node>, u16)| mem.get(*root).is_a(Kind::Fragment);
        let trees: Vec<_> = rules.contexts().filter(is_shadow).collect();
        let mut around: HashMap<Ref<Node>, Vec<u32>, Seeded> = HashMap::default();
        let mut asks = Context::default();
        for (at, (root, set)) in trees.iter().enumerate() {
            let above = |r: &Ref<Node>| match mem.get(*r).parent().some() {
                None if mem.get(*r).is(Class::ShadowRoot) => Some(mem.get(*r).host()),
                parent => parent,
            };
            for r in std::iter::successors(Some(mem.get(*root).host()), above) {
                around.entry(r).or_default().push(at as u32);
            }
            asks.add(&rules.get(*set).context);
        }
        Hosts {
            trees,
            around,
            asks,
        }
    }

    /// A number for what is asked of the element.
    fn facts(&self, of: Matching<'_>, r: Ref<Node>) -> u64 {
        let all = Attributes::all(of.mem, node::attributes(of.mem, r));
        let all = all.map(|(name, value)| (lowered(of.store, name.local_name(of.store)), value));
        let all = all.filter(|(name, _)| self.asks.names.contains(name));
        let one = |(name, value)| {
            let text = renderer_js::text::whole(of.store, of.mem, value).to_string();
            Seeded::default().hash_one((name, text))
        };
        all.map(one).fold(0, u64::wrapping_add)
    }
}

/// A look through the elements that a change may reach.
#[derive(Clone)]
struct Walk {
    /// It goes through what is in it, from behind this child on if there is one.
    root: Ref<Node>,
    behind: Option<Ref<Node>>,
    at: Option<(Ref<Node>, i32)>,
    /// Each with the depth at which they stand, and those at any.
    near: Vec<(i32, Arc<Subjects>)>,
    deep: Vec<Arc<Subjects>>,
    /// Their chains are others.
    forgets: bool,
    /// The rules that it is by, and all those of the tree.
    set: u16,
    sets: Sets,
    /// It looks for parts, which may be those of a tree in this one.
    parts: bool,
}

impl Walk {
    fn new(root: Ref<Node>, behind: Option<Ref<Node>>, (sets, set): (Sets, u16)) -> Walk {
        Walk {
            root,
            behind,
            at: None,
            near: Vec::new(),
            deep: Vec::new(),
            forgets: false,
            set,
            sets,
            parts: false,
        }
    }

    fn all(root: Ref<Node>, behind: Option<Ref<Node>>, by: (Sets, u16)) -> Walk {
        let any = Subjects {
            any: true,
            ..Subjects::default()
        };
        Walk {
            deep: vec![Arc::new(any)],
            ..Walk::new(root, behind, by)
        }
    }

    fn add(&mut self, reach: &Reach) {
        let some = |of: &Arc<Subjects>| (!of.is_empty()).then(|| of.clone());
        let near = (1..).zip(&reach.near);
        self.near
            .extend(near.filter_map(|(depth, of)| Some((depth, some(of)?))));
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

/// Whether an animation or a transition may begin or end where an element had the one style and has the other.
fn may_move(was: Option<&Style>, now: &Style) -> bool {
    was.map_or_else(
        || motion::animates(now),
        |was| {
            motion::moves(now) || motion::moves(was) || motion::is_none(was) != motion::is_none(now)
        },
    )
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

    pub(crate) fn tell(&mut self, r: Ref<Node>) {
        self.tell_as(r, |told| &mut told.changed);
    }

    fn tell_as(&mut self, r: Ref<Node>, to: fn(&mut Told) -> &mut Vec<Ref<Node>>) {
        if self.told.changed.len() + self.told.restyled.len() >= TOLD {
            self.is_all_told = true;
            self.told = Told::default();
        }
        if !self.is_all_told {
            to(&mut self.told).push(r);
        }
    }

    /// css-transitions-1 §3 "style change event": the rules give the element another style than what `was`.
    pub(crate) fn moved(&mut self, r: Ref<Node>, was: Option<Arc<Style>>, plain: &Style) {
        if self.keeps_all || may_move(was.as_deref(), plain) {
            self.moved.entry(r).or_insert(was);
        }
    }

    /// The same for one whose style is made for the first time under these rules.
    pub(crate) fn began(&mut self, r: Ref<Node>, plain: &Style) {
        let was = self.past.as_ref().and_then(|past| past.of(r));
        self.moved(r, was, plain);
    }

    /// The nodes whose changes were not followed up yet.
    pub(crate) fn changes(&self) -> &[Ref<Node>] {
        &self.nodes
    }

    fn is_done(&self) -> bool {
        self.nodes.is_empty()
            && self.pointed.is_empty()
            && self.asked.is_empty()
            && self.gone.is_empty()
            && self.walks.is_empty()
            && self.resized.is_empty()
            && self.order.is_empty()
            && self.now.is_none()
    }
}

impl Resolver {
    /// The children, the attributes, the text or a state of these nodes changed.
    pub fn changed(&mut self, nodes: impl IntoIterator<Item = Ref<Node>>) {
        // An element that was only asked beside others is not looked for.
        for memo in self.memos.all() {
            for r in std::mem::take(&mut memo.made) {
                if self.entries.get(r).is_none() {
                    memo.forget(r);
                }
            }
            memo.settled();
        }
        self.now = None;
        let round = &mut self.round;
        // The tree that these went through is another.
        round.walks.iter_mut().for_each(|walk| walk.at = None);
        round.climbed.clear();
        round.beside.clear();
        round.hosts = None;
        round.hosted.clear();
        let mut seen: HashSet<Ref<Node>, Seeded> = round.nodes.iter().copied().collect();
        let new = nodes.into_iter().filter(|r| seen.insert(*r));
        round.nodes.extend(new);
    }

    /// Of these nothing changed but their `style` attribute, which no rule asks, or what animations make of them: they keep their rules.
    pub fn restyled(&mut self, nodes: impl IntoIterator<Item = Ref<Node>>) {
        nodes.into_iter().for_each(|r| self.mark(r, false));
    }

    /// Of these nothing changed but whether the pointer is over them or presses them. Where no rule goes up from what it is in, only those are
    /// matched again whose rules ask for that, and whom it reaches by it.
    pub fn pointed(
        &mut self,
        (store, mem): (&Store, &Mem),
        rules: &Scopes,
        document: Ref<Node>,
        nodes: impl IntoIterator<Item = Ref<Node>>,
    ) {
        let goes_up = |of: &Invalidation| {
            !(of.above.is_empty() && of.before.is_empty() && of.anywhere.is_empty())
        };
        let is_mere = !node::has_shadows(mem, document) && !rules.document().ways().any(goes_up);
        let is_one = |r: &Ref<Node>| {
            is_mere
                && mem.stands(*r)
                && self.entries.get(*r).is_some()
                && !is_of_control(store, mem, *r)
        };
        let (own, others): (Vec<_>, Vec<_>) = nodes.into_iter().partition(is_one);
        if !others.is_empty() {
            self.changed(others);
        }
        self.now = None;
        self.round.pointed.extend(own);
    }

    /// The document goes by these rules from now on, which differ by that from those before.
    pub fn exchange(&mut self, mem: &Mem, rules: &Scopes, document: Ref<Node>, by: &Difference) {
        // Nobody knows any more what those said of themselves whose changes are still to be looked at.
        self.round.changed.any |= !self.memos.exchange(rules.document());
        self.now = None;
        let mut subjects = by.subjects.clone();
        if let Some(memo) = self.memos.document() {
            memo.leave_said(&mut subjects);
        }
        let is_moved = |found: &Found| by.number(found.rule) != found.rule;
        let moves = |found: &Found| by.moves && found.set == 0 && is_moved(found);
        let moved = RefCell::new(Vec::new());
        self.entries.keep(|r, entry| {
            let mut all = entry
                .rules
                .iter()
                .chain(entry.pseudo.iter().flat_map(|of| of.iter()));
            if all.any(moves) {
                moved.borrow_mut().push(r);
            }
            true
        });
        // Many elements have the same row, and go on to have it.
        let mut known: HashMap<*const Found, Arc<[Found]>, Seeded> = HashMap::default();
        let mut renumber = |all: &mut Arc<[Found]>| {
            let new = known.entry(all.as_ptr()).or_insert_with(|| {
                let one = |found: &Found| Found {
                    rule: match moves(found) {
                        true => by.number(found.rule),
                        false => found.rule,
                    },
                    ..*found
                };
                all.iter().map(one).collect()
            });
            std::mem::replace(all, new.clone())
        };
        let mut before = Vec::new();
        for r in moved.into_inner() {
            let entry = self.entries.entry(r, || unreachable!("it is there"));
            before.push(renumber(&mut entry.rules));
            before.extend(entry.pseudo.as_mut().map(&mut renumber));
        }
        let Some(root) = children(mem, document).first().copied() else {
            return;
        };
        let sets = rules.of(mem, root);
        let mut walk = Walk::new(document, None, (sets, 0));
        walk.deep.push(subjects);
        if !walk.deep[0].is_empty() {
            self.round.walks.push(walk);
        }
    }

    /// The shadow tree of the root goes by other rules from now on. `renewed`: the number that those have, if others had it before.
    pub fn restyles(&mut self, mem: &Mem, root: Ref<Node>, renewed: Option<u16>) {
        if let Some(set) = renewed {
            self.memos.renew(set);
        }
        // That of another document has none: see `Scopes::of`.
        let is_shadow = mem.get(root).is_a(Kind::Fragment);
        let host = is_shadow.then(|| mem.get(root).host());
        let round = &mut self.round;
        for inside in [Some(root), host].into_iter().flatten() {
            round.gone.extend(children(mem, inside).iter());
        }
        round
            .nodes
            .extend(host.filter(|host| !round.nodes.contains(host)));
    }

    /// The elements whose styles, children or attributes are others since this was asked last, or none where all may be. Those that
    /// left the tree are among them. It is asked once `follow` is ready.
    pub fn take_told(&mut self) -> Option<Told> {
        debug_assert!(self.round.is_done(), "the changes are followed up first");
        let told = std::mem::take(&mut self.round.told);
        let is_all = std::mem::take(&mut self.round.is_all_told);
        (!is_all).then_some(told)
    }

    /// The elements whose styles are others since the last style change event, which is now.
    pub fn take_moved(&mut self, mem: &Mem) -> Vec<Moved> {
        debug_assert!(self.round.is_done(), "the changes are followed up first");
        let moved = std::mem::take(&mut self.round.moved).into_iter();
        let one = |(element, before): (Ref<Node>, Option<Arc<Style>>)| {
            let entry = self.entries.get(element).filter(|_| mem.stands(element))?;
            may_move(before.as_deref(), &entry.plain).then_some(())?;
            Some(Moved {
                element,
                before,
                after: entry.plain.clone(),
                shown: entry.style.clone(),
            })
        };
        moved.filter_map(one).collect()
    }

    /// Has the change of one be told once more, behind a change around it.
    pub fn put_back(&mut self, moved: Moved) {
        self.round.moved.insert(moved.element, moved.before);
    }

    /// For measurements: how many elements had their rules found again behind changes, and how many nodes were walked by for them.
    pub fn take_counts(&mut self) -> [u32; 2] {
        std::mem::take(&mut self.round.counts)
    }

    pub fn has_moved(&self) -> bool {
        !self.round.moved.is_empty()
    }

    /// What the resolver that takes its place is to know of the styles that there were.
    pub fn past(&self) -> Past {
        Past {
            entries: self.entries.clone(),
            moved: self.round.moved.clone(),
            older: self.round.past.clone(),
        }
    }

    /// None is needed once each element that is shown has its style.
    pub fn set_past(&mut self, past: Option<Arc<Past>>) {
        self.round.past = past;
    }

    /// An element and those in it whose own rules give them an animation, as far as they have styles.
    /// Each as one that had no style before.
    pub fn animated_in(&self, mem: &Mem, element: Ref<Node>) -> Vec<Moved> {
        let (mut open, mut all) = (vec![element], Vec::new());
        while let Some(r) = open.pop() {
            let Some(entry) = self.entries.get(r) else {
                continue;
            };
            if motion::animates(&entry.plain) {
                all.push(Moved {
                    element: r,
                    before: None,
                    after: entry.plain.clone(),
                    shown: entry.style.clone(),
                });
            }
            open.extend(entry.children.iter());
            let root = node::shadow(mem, r).some().filter(|_| entry.is_host);
            let within = root.map(|root| children(mem, root));
            open.extend(within.iter().flat_map(|all| all.iter()));
        }
        all
    }

    /// The style that the rules give an element that has one.
    pub fn plain(&self, element: Ref<Node>) -> Option<&Arc<Style>> {
        self.entries.get(element).map(|entry| &entry.plain)
    }

    /// The style of an element that has one.
    pub fn shown(&self, element: Ref<Node>) -> Option<&Arc<Style>> {
        self.entries.get(element).map(|entry| &entry.style)
    }

    /// Goes on with what the changes reach, behind which each style that is there is the one of now.
    pub fn follow(
        &mut self,
        maker: &mut Maker,
        rules: &Scopes,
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
            // What the changes were of may be gone by now, and nothing goes by it any more.
            if let Some(r) = self.round.nodes.pop() {
                if of.mem.stands(r) {
                    self.look(rules, of, r);
                }
                work.charge(8);
            } else if let Some(r) = self.round.pointed.pop() {
                if of.mem.stands(r) && self.entries.get(r).is_some() {
                    self.look_by_states(rules, of, r);
                }
                work.charge(8);
            } else if let Some(r) = self.round.asked.pop() {
                if of.mem.stands(r) {
                    self.asks(rules, of, r);
                }
                work.charge(1);
            } else if let Some(r) = self.round.gone.pop() {
                self.forget(rules, of.mem, r);
                work.charge(1);
            } else if let Some(r) = self.round.resized.pop() {
                if of.mem.stands(r) {
                    self.look_in(of, r, work);
                }
                work.charge(1);
            } else if let Some(mut walk) = self.round.walks.pop() {
                let mut here = walk.at.map(|(at, _)| at).into_iter().chain(walk.behind);
                if !here.all(|r| of.mem.stands(r)) {
                    (walk.at, walk.behind) = (None, None);
                }
                if of.mem.stands(walk.root) {
                    self.walk(rules, of, walk);
                }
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
        self.round.beside.clear();
        self.round.hosts = None;
        self.round.hosted.clear();
        self.round.changed = Asks::default();
        self.round.come.clear();
        Poll::Ready(())
    }

    pub(crate) fn mark(&mut self, r: Ref<Node>, matches: bool) {
        if let Some(entry) = self.entries.get(r) {
            self.round.mark(r, entry.depth, matches);
        }
    }

    fn forget(&mut self, rules: &Scopes, mem: &Mem, r: Ref<Node>) {
        let stands = mem.stands(r);
        if stands {
            self.memos.forget(rules.of(mem, r), r);
        }
        self.round.tell(r);
        self.round.moved.remove(&r);
        if let Some(entry) = self.entries.get(r) {
            self.round.gone.extend(entry.children.iter());
            let root = (stands && entry.is_host).then_some(r);
            let within = root.and_then(|r| node::shadow(mem, r).some());
            let within = within.map(|root| children(mem, root));
            self.round
                .gone
                .extend(within.iter().flat_map(|all| all.iter()));
            self.entries.remove(r);
            self.sizes.remove(r);
            self.facts.remove(r);
        }
    }

    /// Finds whom the change of a node reaches.
    fn look(&mut self, rules: &Scopes, of: Matching<'_>, r: Ref<Node>) {
        let node = of.mem.get(r);
        if node.is_a(Kind::Element) {
            return self.look_at(rules, of, r);
        }
        if node.has_children() {
            self.round.changed.any = true;
            self.look_beside(rules, of, r);
            // The children of a document or of a shadow root have none around that says which they were.
            let others = children(of.mem, r);
            let others = others.iter().filter(|child| Some(**child) != self.root);
            self.round.gone.extend(others);
            if node.is_a(Kind::Fragment)
                && let Some(host) = of.element(node.host())
            {
                self.round.tell(host);
                self.round.gone.extend(children(of.mem, host).iter());
            }
        } else if let Some(parent) = of.element(node.parent()) {
            // A slot may have the direction of a text that it shows.
            if let Some(slot) = shadow::assigned_slot(of.store, of.mem, r) {
                self.look_above(rules, of, slot);
            }
            self.look_at(rules, of, parent);
        }
    }

    fn look_at(&mut self, rules: &Scopes, of: Matching<'_>, r: Ref<Node>) {
        self.round.tell(r);
        self.look_above(rules, of, r);
        let sets = rules.of(of.mem, r);
        self.was(rules, of, r);
        let is_formed = is_of_control(of.store, of.mem, r);
        for set in sets.iter() {
            for ways in rules.get(set).ways() {
                self.look_anywhere(&ways.anywhere, of, r, (sets, set));
                if is_formed {
                    self.look_anywhere(&ways.forms, of, r, (sets, set));
                }
            }
        }
        self.look_within(rules, of, r);
        let parent = of.parent(r);
        let Some(entry) = self.entries.get(r).cloned() else {
            if let Some(is_told) = self.came(of, r) {
                if is_told {
                    self.has_now(rules, of, r);
                }
                return;
            }
            // One that stood there already without being asked for: what it said of itself is not known, nor what it had in it.
            self.round.changed.any = true;
            let siblings = parent.and_then(|parent| self.entries.get(parent));
            let siblings = siblings.map(|entry| entry.children.clone());
            let siblings = siblings.filter(|all| all.contains(&r));
            self.round
                .gone
                .extend(siblings.iter().flat_map(|all| all.iter()));
            return;
        };
        self.mark(r, true);

        let now = children(of.mem, r);
        let is_host = !node::shadow(of.mem, r).is_none();
        let has_others = now != entry.children;
        if has_others {
            let (old, new): (HashSet<_>, HashSet<_>) = (
                entry.children.iter().copied().collect(),
                now.iter().copied().collect(),
            );
            let others: Vec<Ref<Node>> = old.symmetric_difference(&new).copied().collect();
            // Of one that is gone it is not known what it was.
            let may_have = |r: &Ref<Node>| !of.mem.stands(*r) || has_control(of.mem, *r);
            if others.iter().any(may_have) {
                for set in sets.iter() {
                    for ways in rules.get(set).ways() {
                        self.look_anywhere(&ways.forms, of, r, (sets, set));
                    }
                }
            }
            for other in &others {
                match entry.children.contains(other) {
                    true => self.had(rules, of, *other),
                    false => {
                        self.has_now(rules, of, *other);
                        self.round.come.insert(*other);
                    }
                }
            }
            self.round.gone.extend(others);
            self.look_beside(rules, of, r);
            for child in now.iter() {
                if self.entries.get(*child).is_some_and(|entry| entry.placed) {
                    self.mark(*child, true);
                }
            }
        }
        if is_host != entry.is_host {
            self.round.gone.extend(now.iter());
        }
        if has_others || is_host != entry.is_host {
            let entry = self.entries.entry(r, || unreachable!("it is there"));
            (entry.children, entry.is_host) = (now.clone(), is_host);
        }
        for set in sets.iter() {
            if !has_others {
                break;
            }
            self.look_at_counted(rules.get(set), (sets, set), of, (r, &entry.children, &now));
            let same = entry.children.iter().zip(now.iter());
            let same = same.take_while(|(old, new)| old == new).last();
            let mut behind = Walk::new(r, same.map(|(_, new)| *new), (sets, set));
            let ways = rules.get(set).ways();
            ways.for_each(|ways| behind.add(&ways.behind));
            self.begin(of, r, behind, Walk::new(r, None, (sets, set)));
        }
        if has_others {
            let ends = |all: &[Ref<Node>]| [all.first().copied(), all.last().copied()];
            for end in ends(&entry.children)
                .into_iter()
                .chain(ends(&now))
                .flatten()
            {
                self.look_at_end(rules, of, end);
            }
        }
        for set in sets.iter() {
            self.look_by(rules.get(set), (sets, set), of, r);
        }
        // What is in these is what they say, be it a state or a hint.
        const SAYS: [Name; 4] = [Name::FIELDSET, Name::OPTGROUP, Name::SELECT, Name::TABLE];
        let name = of.mem.get(r).name();
        if name.is_html() && SAYS.contains(&name.local()) {
            for set in sets.iter() {
                self.round.walks.push(Walk::all(r, None, (sets, set)));
            }
        }
        self.look_by_states(rules, of, r);
    }

    /// Whether an element without a style came into the tree by one of the changes, and if so whether that one was looked at: else it will be,
    /// and finds all that came with it.
    fn came(&self, of: Matching<'_>, r: Ref<Node>) -> Option<bool> {
        let mut at = r;
        loop {
            if self.round.come.contains(&at) {
                return Some(true);
            }
            let parent = of.parent(at)?;
            if let Some(entry) = self.entries.get(parent) {
                return (!entry.children.contains(&at)).then_some(false);
            }
            at = parent;
        }
    }

    /// Whom the children of an element reach by their places among each other, which are others now: from the first one on that is another, where they
    /// are counted from the first, and up to the last one that is, where they are from the last.
    fn look_at_counted(
        &mut self,
        rules: &Rules,
        by: (Sets, u16),
        of: Matching<'_>,
        (r, old, now): (Ref<Node>, &[Ref<Node>], &[Ref<Node>]),
    ) {
        if rules.ways().all(|ways| ways.counted.is_empty()) {
            return;
        }
        let mut keys = Vec::new();
        self.memos
            .of(rules, of.store, by.1)
            .own(of, r)
            .keys(&mut keys);
        other_keys(of, r, &mut keys);
        let of_key = |key| rules.ways().filter_map(move |ways| ways.counted.get(key));
        let asked: Vec<_> = keys.iter().flat_map(of_key).collect();
        if asked.is_empty() {
            return;
        }
        let same = |(old, new): &(&Ref<Node>, &Ref<Node>)| old == new;
        let before = old.iter().zip(now).take_while(same).count();
        let behind = old
            .iter()
            .rev()
            .zip(now.iter().rev())
            .take_while(same)
            .count();
        for (at, child) in now.iter().enumerate() {
            let is_other = [at >= before, at < now.len() - behind];
            // One that came has no style yet.
            if is_other == [false; 2] || self.entries.get(*child).is_none() {
                continue;
            }
            keys.clear();
            self.memos
                .of(rules, of.store, by.1)
                .own(of, *child)
                .keys(&mut keys);
            other_keys(of, *child, &mut keys);
            let own = keys
                .iter()
                .flat_map(|key| asked.iter().filter_map(move |all| all.get(key)));
            let own = own.flat_map(|sides| sides.iter().zip(is_other));
            let own: Vec<&Counted> = own.filter(|(_, is)| *is).map(|(own, _)| own).collect();
            if own.iter().any(|own| own.is_subject) {
                self.mark(*child, true);
            }
            let (mut below, mut beside) =
                (Walk::new(*child, None, by), Walk::new(*child, None, by));
            add(own.iter().map(|own| &own.ways), &mut below, &mut beside);
            self.begin(of, *child, below, beside);
        }
    }

    /// The element is or was the first of the children of another, or the last one, and these are others.
    fn look_at_end(&mut self, rules: &Scopes, of: Matching<'_>, r: Ref<Node>) {
        if !of.mem.stands(r) || self.entries.get(r).is_none() {
            return;
        }
        let sets = rules.of(of.mem, r);
        let mut ways = sets.iter().flat_map(|set| rules.get(set).ways());
        if ways.any(|ways| ways.ends) {
            self.mark(r, true);
        }
        let mut is_other = |set| {
            let memo = self.memos.of(rules.get(set), of.store, set);
            let own = memo.own(of, r);
            memo.given(r).is_some_and(|chain| !own.is(chain))
        };
        // One that says something else of itself has a change of its own, which is looked at with the keys that it had.
        if !sets.iter().any(&mut is_other) {
            self.look_by_states(rules, of, r);
        }
    }

    /// Whom the element reaches by the states that it is in, itself among them, where these are others than when its last change was followed up.
    /// Of one without a style nobody knows that. It is asked for what comes up to it from below.
    fn look_by_states(&mut self, rules: &Scopes, of: Matching<'_>, r: Ref<Node>) {
        let was = self.entries.get(r).map(|entry| entry.states.clone());
        let now = self.states(rules, of, r);
        if was.as_ref() == Some(&now) {
            return;
        }
        self.mark(r, true);
        let is_new = |of: &Simple| {
            let Some(was) = &was else {
                return *of == Simple::State(State::FocusWithin);
            };
            let was = was.iter().find(|(state, _)| state == of);
            now.iter().any(|new| new.0 == *of && was != Some(new))
        };
        let sets = rules.of(of.mem, r);
        for set in sets.iter() {
            let own = rules.get(set);
            let mut keys = Vec::new();
            self.memos.of(own, of.store, set).own(of, r).keys(&mut keys);
            other_keys(of, r, &mut keys);
            let of_key = |key| own.ways().filter_map(move |ways| ways.states.get(key));
            let ways = keys.iter().flat_map(of_key).flatten();
            let ways = ways.filter(|(state, _)| is_new(state));
            let by = (sets, set);
            let (mut below, mut beside) = (Walk::new(r, None, by), Walk::new(r, None, by));
            add(ways.map(|(_, ways)| ways), &mut below, &mut beside);
            self.begin(of, r, below, beside);
        }
        if was.is_some() {
            self.entries.entry(r, || unreachable!("it is there")).states = now;
        }
    }

    /// See `Entry::states`.
    pub(crate) fn states(
        &mut self,
        rules: &Scopes,
        of: Matching<'_>,
        r: Ref<Node>,
    ) -> Arc<[(Simple, bool)]> {
        let mut all: Vec<(Simple, bool)> = Vec::new();
        for set in rules.of(of.mem, r).iter() {
            let own = rules.get(set);
            if own.ways().all(|ways| ways.states.is_empty()) {
                continue;
            }
            let mut keys = Vec::new();
            self.memos.of(own, of.store, set).own(of, r).keys(&mut keys);
            other_keys(of, r, &mut keys);
            let of_key = |key| own.ways().filter_map(move |ways| ways.states.get(key));
            for (state, _) in keys.iter().flat_map(of_key).flatten() {
                if !all.iter().any(|(known, _)| known == state) {
                    all.push((*state, of.stands(r, *state)));
                }
            }
        }
        all.into()
    }

    /// Whom a change of the element reaches by one row of rules and by what it says of itself.
    fn look_by(&mut self, rules: &Rules, by: (Sets, u16), of: Matching<'_>, r: Ref<Node>) {
        let memo = self.memos.of(rules, of.store, by.1);
        let own = memo.own(of, r);
        let chain = memo.given(r);
        if chain.is_some_and(|chain| own.is(chain)) {
            return;
        }
        let (mut below, mut beside) = (Walk::new(r, None, by), Walk::new(r, None, by));
        if let Some(chain) = chain.filter(|chain| !chain.open && !own.open) {
            let mut facts = Vec::new();
            own.differs(of.store, chain, &mut facts);
            let of_key = |key| rules.ways().filter_map(move |ways| ways.facts.get(key));
            add(facts.iter().flat_map(of_key), &mut below, &mut beside);
        } else {
            (below, beside) = (Walk::all(r, None, by), Walk::all(r, None, by));
        }
        memo.forget(r);
        below.forgets = true;
        self.begin(of, r, below, beside);
    }

    /// The rules of a shadow tree may ask of its host, and of what is around that.
    fn look_within(&mut self, rules: &Scopes, of: Matching<'_>, r: Ref<Node>) {
        if !node::has_shadows(of.mem, of.mem.get(r).owner()) {
            return;
        }
        let own = node::shadow(of.mem, r).some();
        let own = own.and_then(|root| Some((root, rules.of_tree(root)?)));
        let own = own.filter(|(_, set)| rules.get(*set).asks_host);
        let hosts = self.round.hosts.clone();
        let hosts = hosts.unwrap_or_else(|| Arc::new(Hosts::of(rules, of.mem)));
        self.round.hosts = Some(hosts.clone());
        let below = hosts.around.get(&r);
        let (was, now) = (
            self.facts.get(r).copied(),
            below.map(|_| hosts.facts(of, r)),
        );
        match now {
            Some(now) if was != Some(now) => *self.facts.entry(r, || now) = now,
            None if was.is_some() => self.facts.remove(r),
            _ => {}
        }
        let below = below.filter(|_| hosts.asks.is_open || was != now);
        let below = below.into_iter().flatten();
        let below = below.map(|at| hosts.trees[*at as usize]);
        for (root, set) in own.into_iter().chain(below) {
            if !self.round.hosted.insert(root) {
                continue;
            }
            let sets = children(of.mem, root);
            let Some(first) = sets.first() else {
                continue;
            };
            let sets = rules.of(of.mem, *first);
            self.round.walks.push(Walk::all(root, None, (sets, set)));
            self.mark(of.mem.get(root).host(), true);
        }
    }

    /// Whom a change reaches that stands above it, be it in the flat tree, and what is in an element whose direction is that of a text in
    /// it.
    fn look_above(&mut self, rules: &Scopes, of: Matching<'_>, r: Ref<Node>) {
        let dir = QName::plain(Name::DIR);
        let mut open = vec![r];
        while let Some(r) = open.pop() {
            if !self.round.climbed.insert(r) {
                continue;
            }
            if self.entries.get(r).is_some() {
                let own = Attributes::find(of.mem, node::attributes(of.mem, r), dir);
                let is_auto = || {
                    let own = own.map(|v| renderer_js::text::whole(of.store, of.mem, v));
                    let own = own.map(|own| own.to_string().to_ascii_lowercase());
                    own.is_some_and(|own| own != "ltr" && own != "rtl")
                };
                let by_text = own.is_some() || of.mem.get(r).name() == QName::html(Name::BDI);
                let is_by_text = by_text && (own.is_none() || is_auto());
                let sets = rules.of(of.mem, r);
                for set in sets.iter() {
                    let key = Key::Attribute(Name::DIR);
                    let ways = rules.get(set).ways().filter(|_| is_by_text);
                    for ways in ways.filter_map(|ways| ways.facts.get(&key)) {
                        let mut walk = Walk::new(r, None, (sets, set));
                        walk.add(&ways.below);
                        self.round.walks.push(walk);
                        self.mark(r, true);
                    }
                }
            }
            self.round.asked.push(r);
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

    /// The element may have one of these keys, or had one, and something of it is another.
    fn was(&mut self, rules: &Scopes, of: Matching<'_>, r: Ref<Node>) {
        // The state of what is in these follows from them.
        const OVER: [Name; 4] = [Name::FIELDSET, Name::LEGEND, Name::OPTGROUP, Name::SELECT];
        let name = of.mem.get(r).name();
        self.round.changed.any |= name.is_html() && OVER.contains(&name.local());
        self.round.changed.places = true;
        for set in rules.of(of.mem, r).iter() {
            let memo = self.memos.of(rules.get(set), of.store, set);
            let own = memo.own(of, r);
            let mut keys = Vec::new();
            own.keys(&mut keys);
            other_keys(of, r, &mut keys);
            if let Some(chain) = memo.given(r) {
                self.round.changed.any |= chain.open;
                chain.keys_all(of.store, &mut keys);
            }
            self.round.changed.any |= own.open;
            keys.retain(|key| *key != Key::Any);
            self.round.changed.keys.extend(keys);
        }
    }

    /// The same of an element that came into the tree, and of all that is in it.
    fn has_now(&mut self, rules: &Scopes, of: Matching<'_>, r: Ref<Node>) {
        let next = |at: &Ref<Node>| node::after(of.mem, r, *at).map(|(at, _)| at);
        for at in std::iter::successors(Some(r), next) {
            if self.round.changed.any {
                return;
            }
            if of.mem.get(at).is_a(Kind::Element) {
                self.was(rules, of, at);
            }
        }
    }

    /// And of one that left it, as far as it had a style. Of others nobody knows what they were.
    fn had(&mut self, rules: &Scopes, of: Matching<'_>, r: Ref<Node>) {
        let mut open = vec![r];
        while let Some(at) = open.pop().filter(|_| !self.round.changed.any) {
            let entry = self.entries.get(at);
            let children = entry.map(|entry| entry.children.clone());
            if let Some(children) = children.filter(|_| of.mem.stands(at)) {
                self.was(rules, of, at);
                open.extend(children.iter());
            } else {
                self.round.changed.any = true;
            }
        }
    }

    /// Asks an element whether a rule asks something of what is in it, and those beside it whether one asks that of those behind them.
    fn asks(&mut self, rules: &Scopes, of: Matching<'_>, r: Ref<Node>) {
        // Those beside one that nobody asked for may have a style by it.
        let has_style = |r: &Ref<Node>| self.entries.get(*r).is_some();
        if has_style(&r) || of.parent(r).as_ref().is_some_and(has_style) {
            let sets = rules.of(of.mem, r);
            let asks_focus = sets
                .iter()
                .any(|set| rules.get(set).ways().any(|ways| ways.focus));
            if asks_focus {
                self.look_by_states(rules, of, r);
            }
            for set in sets.iter() {
                let own = rules.get(set);
                for ways in own.ways().filter(|ways| !ways.above.is_empty()) {
                    self.look_from(own, (sets, set), of, (r, &ways.above));
                }
            }
        }
        if let Some(row) = of.mem.get(r).parent().some() {
            self.look_beside(rules, of, row);
        }
    }

    /// Something in one of the children of the node changed, or which they are: those before it may ask that.
    fn look_beside(&mut self, rules: &Scopes, of: Matching<'_>, row: Ref<Node>) {
        let first = children(of.mem, row).first().copied();
        let Some(sets) = first.map(|first| rules.of(of.mem, first)) else {
            return;
        };
        let asks = |set: &u16| {
            let mut ways = rules.get(*set).ways();
            ways.any(|ways| !ways.before.is_empty())
        };
        if !sets.iter().any(|set| asks(&set)) || !self.round.beside.insert(row) {
            return;
        }
        let row = children(of.mem, row);
        // One that nobody asked for may be what a style behind it goes by.
        let last = row.iter().rposition(|r| self.entries.get(*r).is_some());
        for child in &row[..last.map_or(0, |last| last + 1)] {
            for set in sets.iter().filter(asks) {
                let own = rules.get(set);
                for ways in own.ways().filter(|ways| !ways.before.is_empty()) {
                    self.look_from(own, (sets, set), of, (*child, &ways.before));
                }
            }
        }
    }

    /// Something changed that the element with one of these keys is asked for.
    fn look_from(
        &mut self,
        rules: &Rules,
        by: (Sets, u16),
        of: Matching<'_>,
        (r, asked): (Ref<Node>, &HashMap<Key, Vec<Above>, Seeded>),
    ) {
        let own = self.memos.of(rules, of.store, by.1).own(of, r);
        let (mut below, mut beside) = (Walk::new(r, None, by), Walk::new(r, None, by));
        let mut keys = Vec::new();
        own.keys(&mut keys);
        other_keys(of, r, &mut keys);
        // Which classes it has is the path's to say where they are from outside, and nobody asks it for this.
        let by_keys = keys.iter().filter_map(|key| asked.get(key));
        let all = asked.values().filter(|_| own.open);
        let all = all.chain(by_keys.filter(|_| !own.open)).flatten();
        // A name that comes or goes above it is a change of its own.
        let mut above_it: Option<Filter> = None;
        for above in all {
            if !above.asks.meets(&self.round.changed) {
                continue;
            }
            if !own.open && !above.names.own.iter().all(|key| keys.contains(key)) {
                continue;
            }
            if above.names.around != Around::default() {
                let around = above_it.unwrap_or_else(|| {
                    // Each change was looked at by now, so nothing is lost with a chain of before.
                    let memo = self.memos.of(rules, of.store, by.1);
                    let chain = memo.chain(of, r);
                    memo.get(chain).above
                });
                above_it = Some(around);
                if !around.may_have_all(above.names.around) {
                    continue;
                }
            }
            // A state that comes up from what is in the element may be the one that it lost.
            let by_state = !above.itself.states.is_empty();
            if by_state || self.has_one(rules, by.1, &above.itself, of, r) {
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

    fn look_anywhere(
        &mut self,
        all: &Arc<Subjects>,
        of: Matching<'_>,
        r: Ref<Node>,
        by: (Sets, u16),
    ) {
        if all.is_empty() {
            return;
        }
        let root = std::iter::successors(Some(r), |r| of.mem.get(*r).parent().some()).last();
        let root = root.expect("it begins with one");
        let is_it = |walk: &Walk| {
            let mut deep = walk.deep.iter();
            walk.root == root && deep.any(|of| Arc::ptr_eq(of, all))
        };
        if !self.round.walks.iter().any(is_it) {
            let mut walk = Walk::new(root, None, by);
            walk.deep.push(all.clone());
            self.round.walks.push(walk);
        }
    }

    /// One node of a walk, which is put back unless it was the last.
    fn walk(&mut self, rules: &Scopes, of: Matching<'_>, mut walk: Walk) {
        let enters = walk.at.is_some_and(|(at, depth)| {
            let has_more = walk.near.iter().any(|(near, _)| *near > depth);
            (has_more || !walk.deep.is_empty() || walk.forgets) && self.entries.get(at).is_some()
        });
        walk.at = walk.next(of.mem, enters);
        let Some((r, depth)) = walk.at else {
            return;
        };
        self.round.counts[1] += 1;
        if self.entries.get(r).is_some() {
            let near = walk.near.iter().filter(|(near, _)| *near == depth);
            let near = near.map(|(_, all)| all);
            let set = rules.get(walk.set);
            let mut all = near.chain(&walk.deep);
            if all.any(|all| self.has_one(set, walk.set, all, of, r)) {
                self.mark(r, true);
            }
            if walk.forgets {
                self.memos.hang_elsewhere(walk.sets, r);
            }
            if walk.parts {
                self.look_for_parts(rules, of, r);
            }
        }
        self.round.walks.push(walk);
    }

    /// Whether the element has one of the keys.
    fn has_one(
        &mut self,
        rules: &Rules,
        set: u16,
        all: &Subjects,
        of: Matching<'_>,
        r: Ref<Node>,
    ) -> bool {
        if all.any {
            return true;
        }
        let has = |key: Key| all.keys.contains(&key);
        if !all.keys.is_empty() {
            let memo = self.memos.of(rules, of.store, set);
            match memo.given(r) {
                Some(chain) => {
                    let classes = chain.classes.iter();
                    if chain.open
                        || has(Key::Tag(chain.tag))
                        || chain.id.is_some_and(|id| has(Key::Id(id)))
                        || { classes }.any(|class| has(Key::Class(*class)))
                    {
                        return true;
                    }
                }
                None => {
                    let own = memo.own(of, r);
                    let tag = of.mem.get(r).name().local_name(of.store);
                    let mut keys = vec![Key::Tag(lowered(of.store, tag))];
                    own.keys(&mut keys);
                    if own.open || keys.into_iter().any(has) {
                        return true;
                    }
                }
            }
        }
        let is_asked = |name: QName| {
            let name = lowered(of.store, name.local_name(of.store));
            all.attributes.contains(&name)
        };
        !all.attributes.is_empty()
            && Attributes::all(of.mem, node::attributes(of.mem, r)).any(|(name, _)| is_asked(name))
            || all.states.iter().any(|state| match state {
                State::Root => of.is_root(r),
                state => of.elements.is(r, *state),
            })
    }

    /// The parts in the shadow tree of the element may match other rules.
    fn look_for_parts(&mut self, rules: &Scopes, of: Matching<'_>, r: Ref<Node>) {
        let root = node::shadow(of.mem, r).some();
        let first = root.and_then(|root| children(of.mem, root).first().copied());
        let (Some(root), Some(first)) = (root, first) else {
            return;
        };
        if shadow::has(of.mem, root, shadow::flag::BROWSER) {
            let summary = children(of.mem, first).first().copied();
            let content = of.mem.get(first).next().some();
            for own in [summary, content].into_iter().flatten() {
                self.mark(own, true);
            }
            return;
        }
        let sets = rules.of(of.mem, first);
        let Some(set) = sets.iter().last() else {
            return;
        };
        let mut walk = Walk::new(root, None, (sets, set));
        walk.deep.push(Arc::new(Subjects {
            attributes: vec![of.store.name("part")],
            ..Subjects::default()
        }));
        walk.parts = true;
        self.round.walks.push(walk);
    }

    /// Makes the style of an element again.
    fn again(
        &mut self,
        maker: &mut Maker,
        rules: &Scopes,
        of: Matching<'_>,
        (r, matches): (Ref<Node>, bool),
        work: &mut Work,
    ) -> Poll<()> {
        let Some(old) = self.entries.get(r).cloned().filter(|_| of.mem.stands(r)) else {
            return Poll::Ready(());
        };
        let parent = shadow::around(of.store, of.mem, r).and_then(|r| self.entries.get(r));
        let around = parent.map(|entry| entry.passed.clone());
        let parent = parent.map(|entry| entry.style.clone());
        let root = self.root_of(of.mem, r);
        let (own, pseudo) = if matches {
            if self.now != Some(r) {
                self.gather.begin(rules, of, &self.entries, r);
                self.now = Some(r);
            }
            let step = self.gather.step(rules, of, &mut self.memos, r, work);
            let Poll::Ready(found) = step else {
                return Poll::Pending;
            };
            self.now = None;
            self.round.counts[0] += 1;
            split(rules, found)
        } else {
            (old.rules.clone(), old.pseudo.clone())
        };
        work.charge(8);
        let asked = Cell::new(false);
        let subject = Subject {
            rules,
            of,
            element: r,
            around: parent.as_ref(),
            root: root.as_ref(),
            found: &self.holding(maker, rules, of, (r, false), &own, &asked),
            containers: &|| {
                asked.set(true);
                self.sizes(of, r, false)
            },
        };
        let Made {
            mut style,
            plain,
            mut passed,
            placed,
        } = maker.each(&subject, around.as_ref());
        if !plain.is(&old.plain) {
            self.round.moved(r, Some(old.plain.clone()), &plain);
        }
        // One that says the same stays the one it was, so what is in the element keeps its own.
        if !self.round.anew && old.style.is(&style) {
            style = old.style.clone();
        }
        if !self.round.anew && old.passed.is(&passed) {
            passed = old.passed.clone();
        }
        let is_same = Arc::ptr_eq(&style, &old.style) && Arc::ptr_eq(&passed, &old.passed);
        if !is_same {
            // What goes by the font of the root goes by its style alone.
            self.round.anew |= parent.is_none() && style.font() != old.style.font();
            let hands = |to: &Style| to.heritage();
            let is_alike = !self.round.anew
                && hands(&style) == hands(&old.style)
                && hands(&passed) == hands(&old.passed);
            let heirs = match node::has_shadows(of.mem, of.mem.get(r).owner()) {
                true => scopes::heirs(of, r),
                false => old.children.to_vec(),
            };
            for heir in heirs {
                let entry = self.entries.get(heir);
                let takes =
                    |of: &Entry| [&of.style, &of.plain, &of.passed].iter().any(|of| of.takes);
                if !is_alike || entry.is_some_and(takes) {
                    self.mark(heir, false);
                }
            }
        }
        // A pseudo-element may have no box by what a custom property says, and have one by another value.
        let is_merely_styled = pseudo == old.pseudo
            && Variables::are_same(&style.variables, &old.style.variables)
            && Variables::are_same(&style.alone, &old.style.alone);
        if is_merely_styled && !is_same {
            self.round.tell_as(r, |told| &mut told.restyled);
        } else if !is_same || pseudo != old.pseudo {
            self.round.tell(r);
        }
        if !is_same && !containers::is_alike(&style, &old.style) {
            self.round.resized.push(r);
        }
        if pseudo != old.pseudo {
            // What it says of others is of those that a slot shows, and of the parts in its shadow tree.
            if shadow::is_slot(of.mem.get(r)) {
                for shown in shadow::assigned(of.store, of.mem, r) {
                    self.mark(shown, true);
                }
            }
            self.look_for_parts(rules, of, r);
        }
        // What stands around it may have it be in another state too.
        let states = match matches {
            true => self.states(rules, of, r),
            false => old.states.clone(),
        };
        let asks = asked.get() || may_ask(rules, &pseudo, &style);
        let entry = self.entries.entry(r, || unreachable!("it is there"));
        *entry = Entry {
            style,
            plain,
            passed,
            pseudo,
            rules: own,
            placed,
            states,
            asks,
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

/// Whether what a control is may follow from the element: it is one, or a custom element that may be, or is in one that has its value or its
/// choice from that.
fn is_of_control(store: &Store, mem: &Mem, r: Ref<Node>) -> bool {
    const SAYS: [Name; 5] = [
        Name::SELECT,
        Name::OPTION,
        Name::TEXTAREA,
        Name::OBJECT,
        Name::OUTPUT,
    ];
    let name = |r: Ref<Node>| mem.get(r).name();
    let is_custom = || {
        store
            .text(name(r).local())
            .units()
            .any(|unit| unit == u16::from(b'-'))
    };
    let is_one = |r: Ref<Node>| mem.get(r).is_a(Kind::Element) && name(r).is_html();
    let mut around = std::iter::successors(Some(r), |r| mem.get(*r).parent().some());
    is_one(r) && (is_control(mem, r) || is_custom())
        || around.any(|r| is_one(r) && SAYS.contains(&name(r).local()))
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
