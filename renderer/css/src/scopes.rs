//! css-scoping-1 §3 Shadow Trees: the rules of a document and of its shadow trees, and which of them match an element: those of its own
//! tree, `:host` of its shadow tree, `::slotted()` of the trees whose slots it is in, and `::part()` of the trees around its own.
//!
//! Residual. Not covered: a pseudo-element of what `::slotted()` or `::part()` names, and a part in a state. The next diff builds: rules
//! with several pseudo-elements, one behind the other. Absence shows as: `::part(label)::before` that makes no box.

use crate::matching::{Matcher, Matching};
use crate::memo::Memo;
use crate::pseudo::Element;
use crate::resolver::Entry;
use crate::rules::{Finding, Found, Rules, context};
use crate::selector::ListId;
use renderer_base::Work;
use renderer_base::hash::Seeded;
use renderer_dom::shadow::{self, Fold};
use renderer_dom::{Attributes, Kind, Node, QName, Tree, node};
use renderer_heap::{Derived, Heap, Mem, Ref, Value};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use std::collections::HashMap;
use std::sync::Arc;
use std::task::Poll;

/// The numbers of the document's rules, which begin with the browser's, and of the browser's alone.
const DOCUMENT: u16 = 0;
const BROWSER: u16 = 1;

/// All rules that a document goes by, each row of them under a number that stays its own.
#[derive(Clone)]
pub struct Scopes {
    all: Vec<Arc<Rules>>,
    /// Those of the shadow trees, by their roots.
    trees: HashMap<Ref<Node>, u16, Seeded>,
}

/// The numbers of the rules for the elements of one tree.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sets {
    row: [u16; 2],
    count: u8,
}

impl Sets {
    pub fn iter(self) -> impl Iterator<Item = u16> {
        self.row.into_iter().take(self.count.into())
    }
}

impl Scopes {
    /// Whether a selector of any of them asks an attribute of this name.
    pub fn asks(&self, name: Name) -> bool {
        self.all.iter().any(|rules| rules.asks(name))
    }

    pub fn new(document: Arc<Rules>) -> Scopes {
        Scopes {
            all: vec![document],
            trees: HashMap::default(),
        }
    }

    pub fn document(&self) -> &Arc<Rules> {
        &self.all[usize::from(DOCUMENT)]
    }

    /// Has the document go by other rules.
    pub fn exchange(&mut self, document: Arc<Rules>) {
        self.all[usize::from(DOCUMENT)] = document;
    }

    /// Has the tree of the root go by these rules behind those of the browser. None where it goes by them already, and else the number that
    /// they have if no other tree goes by them: what was found out under that number is of others.
    pub fn put(
        &mut self,
        root: Ref<Node>,
        browser: &Arc<Rules>,
        rules: &Arc<Rules>,
    ) -> Option<Option<u16>> {
        if self.all.len() == usize::from(BROWSER) {
            self.all.push(browser.clone());
        }
        let is = |place: &usize| Arc::ptr_eq(&self.all[*place], rules);
        let old = self.trees.get(&root).copied();
        if old.is_some_and(|old| is(&usize::from(old))) {
            return None;
        }
        let mut all = usize::from(BROWSER) + 1..self.all.len();
        let is_used = |place: &usize| {
            let mut others = self.trees.iter().filter(|(other, _)| **other != root);
            others.any(|(_, of)| usize::from(*of) == *place)
        };
        let shared = all.clone().find(|place| is(place) && is_used(place));
        // A number that no tree goes by any more is given anew, so there are never more than there were trees at once.
        let place = shared.or_else(|| all.find(|place| !is_used(place)));
        let place = place.unwrap_or(self.all.len());
        match self.all.get_mut(place) {
            Some(of) => *of = rules.clone(),
            None => self.all.push(rules.clone()),
        }
        let number = u16::try_from(place).expect("fewer than 2^16 shadow trees with other sheets");
        self.trees.insert(root, number);
        Some(shared.is_none().then_some(number))
    }

    /// Forgets the trees that are not among these. Whether there was one.
    pub fn keep(&mut self, is: impl Fn(Ref<Node>) -> bool) -> bool {
        let count = self.trees.len();
        self.trees.retain(|root, _| is(*root));
        self.trees.len() != count
    }

    pub(crate) fn get(&self, set: u16) -> &Arc<Rules> {
        &self.all[usize::from(set)]
    }

    pub(crate) fn of_tree(&self, root: Ref<Node>) -> Option<u16> {
        self.trees.get(&root).copied()
    }

    /// The trees whose rules ask of what is around their hosts.
    pub(crate) fn contexts(&self) -> impl Iterator<Item = (Ref<Node>, u16)> + '_ {
        let trees = self.trees.iter().map(|(root, set)| (*root, *set));
        trees.filter(|(_, set)| self.get(*set).context.is_asked)
    }

    /// Those for the element's own tree: a shadow tree, or that of another document, whose elements a `use` shows: SVG 2 §5.6.
    pub(crate) fn of(&self, mem: &Mem, r: Ref<Node>) -> Sets {
        let document = mem.get(r).owner();
        let other = || self.trees.contains_key(&document).then_some(document);
        let Some(root) = shadow::tree_of(mem, r).or_else(other) else {
            return Sets {
                row: [DOCUMENT; 2],
                count: 1,
            };
        };
        match self.of_tree(root) {
            Some(own) => Sets {
                row: [BROWSER, own],
                count: 2,
            },
            // A tree that is not of the page.
            None => Sets {
                row: [DOCUMENT; 2],
                count: 0,
            },
        }
    }

    /// css-cascade-6 §3.1: puts rules that match an element in their order in the cascade, the strongest last.
    pub fn sort(&self, found: &mut [Found]) {
        found.sort_by_key(|found| {
            let of = self.get(found.set).get(found.rule);
            let of = of.expect("it was found");
            let weight = (of.layer, found.specificity);
            (of.origin, found.context, weight, found.set, found.rule)
        });
    }
}

/// What was found out about the elements for each row of rules.
#[derive(Clone)]
pub(crate) struct Memos {
    all: Vec<Option<Memo>>,
    heap: Arc<Heap>,
    /// For elements of another tree than the rules.
    plain: Memo,
}

impl Memos {
    pub fn new(heap: &Arc<Heap>, store: &Store) -> Memos {
        Memos {
            all: Vec::new(),
            heap: heap.clone(),
            plain: Memo::of_elements(heap, store),
        }
    }

    /// The number is that of other rules from now on.
    pub fn renew(&mut self, set: u16) {
        if let Some(memo) = self.all.get_mut(usize::from(set)) {
            *memo = None;
        }
    }

    /// The document goes by these rules now. Whether what elements say of themselves stays, as it does where the rules ask the same of what
    /// is around one.
    pub fn exchange(&mut self, rules: &Rules) -> bool {
        let Some(own) = self.all.get_mut(usize::from(DOCUMENT)) else {
            return true;
        };
        *own = own.take().and_then(|memo| memo.under(rules));
        own.is_some()
    }

    /// That of the document's rules, if there is one.
    pub fn document(&self) -> Option<&Memo> {
        self.all.get(usize::from(DOCUMENT))?.as_ref()
    }

    /// That of the rules with the number.
    pub fn of(&mut self, rules: &Rules, store: &Store, set: u16) -> &mut Memo {
        let place = usize::from(set);
        if self.all.len() <= place {
            self.all.resize_with(place + 1, || None);
        }
        self.all[place].get_or_insert_with(|| Memo::new(&self.heap, store, rules))
    }

    pub fn all(&mut self) -> impl Iterator<Item = &mut Memo> {
        self.plain.settled();
        self.all.iter_mut().flatten()
    }

    pub fn forget(&mut self, sets: Sets, r: Ref<Node>) {
        for set in sets.iter() {
            if let Some(Some(memo)) = self.all.get_mut(usize::from(set)) {
                memo.forget(r);
            }
        }
    }

    /// See `Memo::hangs_elsewhere`.
    pub fn hang_elsewhere(&mut self, sets: Sets, r: Ref<Node>) {
        for set in sets.iter() {
            if let Some(Some(memo)) = self.all.get_mut(usize::from(set)) {
                memo.hangs_elsewhere(r);
            }
        }
    }

    pub fn len(&self) -> usize {
        self.all.iter().flatten().map(Memo::len).sum()
    }
}

/// A question about which rules match an element.
#[derive(Debug)]
enum Asks {
    /// Those of its own tree with the number.
    Tree(u16),
    /// Those with `:host` of its shadow tree.
    Host(u16),
    /// Whether it matches the list of a rule that its slot has.
    Slot(Found, ListId),
}

/// The rules that match an element, being looked for. A plain value: what rests goes on from it.
#[derive(Default)]
pub(crate) struct Gather {
    finding: Finding,
    matcher: Matcher,
    /// What is still to be asked, the next one last.
    asks: Vec<Asks>,
    begun: bool,
    found: Vec<Found>,
}

/// What the rules of other trees go by: the styles that were made already, which are those of all that is around an element.
pub(crate) type Around<'a> = &'a Derived<Node, Entry>;

impl Gather {
    pub fn begin(&mut self, scopes: &Scopes, of: Matching<'_>, around: Around<'_>, r: Ref<Node>) {
        self.asks.clear();
        self.found.clear();
        self.begun = false;
        self.asks
            .extend(scopes.of(of.mem, r).iter().map(Asks::Tree));
        if !node::has_shadows(of.mem, of.mem.get(r).owner()) {
            return;
        }
        let root = node::shadow(of.mem, r);
        let own = root.some().and_then(|root| scopes.of_tree(root));
        self.asks.extend(own.map(Asks::Host));
        let mut context = context::SLOT;
        // A slot that is shown in another is no element of that one's flattened list, but what it shows is.
        let is_slot = shadow::is_slot(of.mem.get(r));
        let mut slot = shadow::assigned_slot(of.store, of.mem, r).filter(|_| !is_slot);
        while let Some(at) = slot {
            for found in of_others(around, at) {
                if let Some((Element::Slotted, list)) = found.pseudo {
                    let found = Found {
                        pseudo: None,
                        context,
                        ..*found
                    };
                    self.asks.push(Asks::Slot(found, ListId(list)));
                }
            }
            context = context.saturating_sub(1).max(context::HOST + 1);
            slot = shadow::assigned_slot(of.store, of.mem, at);
        }
        self.parts(scopes, of, around, r);
    }

    /// css-shadow-parts-1 §3 and §4: the rules of the trees around for the names that the element has there.
    fn parts(&mut self, scopes: &Scopes, of: Matching<'_>, around: Around<'_>, r: Ref<Node>) {
        let folded = shadow::folded_as(of.mem, r).zip(shadow::tree_of(of.mem, r));
        if let Some((fold, root)) = folded {
            return self.folds(around, of.mem.get(root).host(), fold);
        }
        let word = |r: Ref<Node>, name: &str| {
            let name = QName::plain(of.store.name(name));
            let value: Option<Value> = Attributes::find(of.mem, node::attributes(of.mem, r), name);
            value.map(|value| text::whole(of.store, of.mem, value).to_string())
        };
        let Some(names) = word(r, "part") else {
            return;
        };
        let name = |name: &str| of.store.name(name);
        let mut names: Vec<Name> = names.split_ascii_whitespace().map(name).collect();
        let mut context = context::PART;
        let mut root = shadow::tree_of(of.mem, r);
        while let Some(host) = root.map(|root| of.mem.get(root).host()) {
            for found in of_others(around, host) {
                let Some((Element::Part, wants)) = found.pseudo else {
                    continue;
                };
                let used = scopes.get(found.set).sheet(found.sheet(scopes));
                let selectors = &used.sheet.selectors;
                let wants = &selectors.names[wants as usize];
                if wants.iter().all(|name| names.contains(name)) {
                    let context = match found.context {
                        context::HOST => context::HOST,
                        _ => context,
                    };
                    self.found.push(Found {
                        pseudo: None,
                        context,
                        ..*found
                    });
                }
            }
            // §4.2 "exportparts": what the parts are called in the tree around.
            let given = word(host, "exportparts").unwrap_or_default();
            let mut next = Vec::new();
            for one in given.split(',') {
                let (inner, outer) = one.split_once(':').unwrap_or((one, one));
                if names.contains(&name(inner.trim_ascii())) {
                    next.push(name(outer.trim_ascii()));
                }
            }
            if next.is_empty() {
                return;
            }
            names = next;
            context = context.saturating_add(1);
            root = shadow::tree_of(of.mem, host);
        }
    }

    /// HTML §15.5.4: the rules that a details element has for what the browser put into it.
    fn folds(&mut self, around: Around<'_>, details: Ref<Node>, fold: Fold) {
        let name = match fold {
            Fold::Summary => Element::DefaultSummary,
            Fold::Content => Element::DetailsContent,
        };
        let is_for = |found: &&Found| matches!(found.pseudo, Some((element, _)) if element == name);
        let found = of_others(around, details).filter(is_for);
        self.found.extend(found.map(|found| Found {
            pseudo: None,
            context: match found.context {
                context::HOST => context::HOST,
                _ => context::PART,
            },
            ..*found
        }));
    }

    /// Goes on. Ready with the rules, each once for its context.
    pub fn step(
        &mut self,
        scopes: &Scopes,
        of: Matching<'_>,
        memos: &mut Memos,
        r: Ref<Node>,
        work: &mut Work,
    ) -> Poll<&[Found]> {
        while let Some(ask) = self.asks.last() {
            match *ask {
                Asks::Tree(set) | Asks::Host(set) => {
                    let rules = scopes.get(set);
                    let is_host = matches!(ask, Asks::Host(_));
                    let host = match (is_host, shadow::tree_of(of.mem, r)) {
                        (true, _) => r,
                        (false, Some(root)) => of.mem.get(root).host(),
                        (false, None) => Ref::NONE,
                    };
                    let of = Matching { host, ..of };
                    let memo = memos.of(rules, of.store, set);
                    if !self.begun {
                        match is_host {
                            true => self.finding.begin_host(rules),
                            false => self.finding.begin(rules, of, memo, r),
                        }
                        self.begun = true;
                    }
                    let step = self.finding.step(rules, of, memo, r, work);
                    let Poll::Ready(found) = step else {
                        return Poll::Pending;
                    };
                    let context = if is_host { context::HOST } else { context::OWN };
                    let found = found.iter().map(|found| Found {
                        set,
                        context,
                        ..*found
                    });
                    self.found.extend(found);
                }
                Asks::Slot(found, list) => {
                    let sheet = found.sheet(scopes);
                    let of = Matching {
                        selectors: &scopes.get(found.set).sheet(sheet).sheet.selectors,
                        sheet,
                        ..of
                    };
                    if !self.begun {
                        self.matcher = Matcher::list(of, list, r);
                        self.begun = true;
                    }
                    match self.matcher.step(of, &mut memos.plain, work) {
                        Poll::Pending => return Poll::Pending,
                        Poll::Ready(true) => self.found.push(found),
                        Poll::Ready(false) => {}
                    }
                }
            }
            self.asks.pop();
            self.begun = false;
        }
        Poll::Ready(&self.found)
    }
}

/// The rules that an element has for pseudo-elements of it, which name others.
fn of_others(around: Around<'_>, r: Ref<Node>) -> impl Iterator<Item = &Found> {
    let entry = around.get(r).and_then(|entry| entry.pseudo.as_ref());
    entry.into_iter().flat_map(|all| all.iter())
}

/// The elements in one that inherit from it: its children in the flat tree.
pub(crate) fn heirs(of: Matching<'_>, r: Ref<Node>) -> Vec<Ref<Node>> {
    let all = shadow::flat_children(of.store, of.mem, r);
    all.filter(|r| of.mem.get(*r).is_a(Kind::Element)).collect()
}

/// The outermost element of the tree that all others are in.
pub(crate) fn root_of(mem: &Mem, r: Ref<Node>) -> Ref<Node> {
    let mut at = r;
    loop {
        let mut parent = mem.get(at).parent();
        if parent
            .some()
            .is_some_and(|parent| mem.get(parent).is_a(Kind::Fragment))
        {
            parent = mem.get(parent).host();
        }
        match parent.some().filter(|r| mem.get(*r).is_a(Kind::Element)) {
            Some(parent) => at = parent,
            None => return at,
        }
    }
}

impl Found {
    /// The place of its sheet among those of its row.
    fn sheet(&self, scopes: &Scopes) -> u32 {
        let of = scopes.get(self.set).get(self.rule);
        of.expect("it was found").sheet
    }
}
