//! What was found out about a tree, which is derived: good until the tree changes, and never part of a world.

use crate::invalidation::Subjects;
use crate::matching::Matching;
use crate::rules::{Filter, Key, Row, Rules};
use crate::selector::ListId;
use crate::selector_parser::lowered;
use crate::unit::is_space;
use renderer_base::Text;
use renderer_base::hash::Seeded;
use renderer_content::store::{Name, Store};
use renderer_dom::{Attributes, Node, QName, Tree, node};
use renderer_heap::{Derived, Heap, Ref, Value};
use renderer_js::{text, unknown};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

/// The number of a chain: what an element and each of its ancestors are called, their ids and their class lists. Elements of one
/// chain differ to a selector only in what else it asks.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ChainId(u32);

/// The last link of a chain.
#[derive(Clone)]
pub(crate) struct Chain {
    /// That of the parent.
    pub around: Option<ChainId>,
    /// Its local name in lower case.
    pub tag: Name,
    pub id: Option<Name>,
    pub classes: Arc<[Name]>,
    /// Its id or its class list holds units from outside: which keys it has is the path's to say.
    pub open: bool,
    /// Those of its attributes that selectors ask of what is around an element.
    pub asked: Vec<(QName, Text)>,
    /// Those values among all these that hold units from outside, each with the name of its attribute in lower case. An element that has the very
    /// same ones answers as it did.
    outside: Vec<(Name, Value)>,
    /// Or one of what the links around say.
    within_outside: bool,
    /// The keys that stand on the links around, and with them those of this one.
    pub above: Filter,
    below: Filter,
    /// The style rules for its elements, once they were looked for.
    pub row: OnceLock<Arc<Row>>,
}

/// What a chain is found by.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Link {
    around: Option<ChainId>,
    /// It is the root of a document, and not of a tree outside of one.
    root: bool,
    name: QName,
    id: Option<Name>,
    /// The place of the class list in memory, which `Memo::lists` keeps.
    classes: usize,
    /// Those of its attributes that selectors ask of what is around an element, in the order in which they stand.
    attributes: Vec<(QName, Text)>,
    /// Those values among all these that hold units from outside, each with the name of its attribute: each is a question of its own.
    outside: Vec<(Name, Value)>,
}

/// All chains of a document, whichever of its elements have them now. Worlds share those that they had when they parted, and each has what
/// it finds behind that for itself: what it finds first makes a layer over the others.
#[derive(Clone, Default)]
struct Known {
    before: Option<Arc<Known>>,
    /// How many chains there are in the layers before.
    from: u32,
    chains: Vec<Chain>,
    numbers: HashMap<Link, ChainId, Seeded>,
    /// Class lists by the text of the attribute, as the store names it.
    lists: HashMap<Name, Arc<[Name]>, Seeded>,
}

impl Known {
    fn len(&self) -> usize {
        self.from as usize + self.chains.len()
    }

    fn layers(&self) -> impl Iterator<Item = &Known> {
        std::iter::successors(Some(self), |layer| layer.before.as_deref())
    }

    fn chain(&self, chain: ChainId) -> &Chain {
        let mut layers = self.layers();
        let layer = layers.find(|layer| layer.from <= chain.0);
        let layer = layer.expect("the first layer is from none");
        &layer.chains[(chain.0 - layer.from) as usize]
    }

    fn number(&self, link: &Link) -> Option<ChainId> {
        self.layers()
            .find_map(|layer| layer.numbers.get(link).copied())
    }

    fn list(&self, text: Name) -> Option<&Arc<[Name]>> {
        self.layers().find_map(|layer| layer.lists.get(&text))
    }

    /// The same in one layer, with no rules found for any.
    fn without_rows(&self) -> Known {
        let layers: Vec<&Known> = self.layers().collect();
        let mut all = Known::default();
        for layer in layers.into_iter().rev() {
            all.chains.extend(layer.chains.iter().map(|chain| Chain {
                row: OnceLock::new(),
                ..chain.clone()
            }));
            let numbers = layer.numbers.iter();
            all.numbers
                .extend(numbers.map(|(link, number)| (link.clone(), *number)));
            let lists = layer.lists.iter();
            all.lists
                .extend(lists.map(|(text, list)| (*text, list.clone())));
        }
        all
    }

    fn weight(&self) -> usize {
        self.chains.len() + self.lists.len()
    }

    /// The layer that is this world's alone, for one thing more. It takes those before it into itself that are no larger with that, so there
    /// are no more of them than the logarithm of what they hold.
    fn own(known: &mut Arc<Known>) -> &mut Known {
        if Arc::get_mut(known).is_none() {
            let from = u32::try_from(known.len()).expect("fewer chains than memory holds");
            *known = Arc::new(Known {
                before: Some(known.clone()),
                from,
                ..Known::default()
            });
        }
        let own = Arc::get_mut(known).expect("it was just made");
        let is_small = |own: &Known| {
            let before = own.before.as_ref();
            before.is_some_and(|before| before.weight() <= own.weight() + 1)
        };
        while is_small(own) {
            let before = own.before.take().expect("just seen");
            let mut before = Arc::unwrap_or_clone(before);
            before.chains.append(&mut own.chains);
            before.numbers.extend(own.numbers.drain());
            before.lists.extend(own.lists.drain());
            *own = before;
        }
        own
    }
}

/// What an element says of itself that a chain holds.
pub(crate) struct Own {
    pub id: Option<Name>,
    pub classes: Option<Arc<[Name]>>,
    /// See `Chain::asked`.
    pub asked: Vec<(QName, Text)>,
    /// See `Link::outside`.
    outside: Vec<(Name, Value)>,
    pub open: bool,
    /// The names of what it was asked, in lower case.
    names: Vec<Name>,
}

/// That of a document and its `Rules`. It is made anew when they are, or when it held more than it is worth.
#[derive(Clone)]
pub struct Memo {
    /// Whether it is that of now, too: once something around the element is another, its last link still says what it said of itself.
    of: Derived<Node, (ChainId, bool)>,
    /// The elements that got their chain since `made` was taken.
    pub(crate) made: Vec<Ref<Node>>,
    /// Shared with the worlds that went on from the same styles.
    known: Arc<Known>,
    places: HashMap<(Ref<Node>, bool, bool), u32, Seeded>,
    pub(crate) has: HashMap<(u32, ListId, Ref<Node>), bool, Seeded>,
    /// Something was asked of an element that its chain does not say.
    pub(crate) beyond: bool,
    /// The names, in lower case, of the attributes that a chain says.
    pub(crate) attributes: HashSet<Name, Seeded>,
    /// Elements have chains.
    pub(crate) chained: bool,
    heap: Arc<Heap>,
    pub(crate) id: QName,
}

impl Memo {
    pub fn new(heap: &Arc<Heap>, store: &Store, rules: &Rules) -> Memo {
        Memo {
            of: Derived::new(heap),
            made: Vec::new(),
            known: Arc::default(),
            places: HashMap::default(),
            has: HashMap::default(),
            beyond: false,
            attributes: rules.asked_around().clone(),
            chained: true,
            heap: heap.clone(),
            id: QName::plain(store.name("id")),
        }
    }

    /// That of a query, which no rules are for: elements are asked themselves, and no chain is made.
    pub fn of_elements(heap: &Arc<Heap>, store: &Store) -> Memo {
        Memo {
            chained: false,
            ..Memo::new(heap, store, &Rules::default())
        }
    }

    /// The same for other rules, if a chain says to them what it said to those before.
    pub(crate) fn under(self, rules: &Rules) -> Option<Memo> {
        let is_same = self.attributes == *rules.asked_around();
        is_same.then(|| Memo {
            known: Arc::new(self.known.without_rows()),
            ..self
        })
    }

    /// The tree changed, or an attribute or a text in it. What is known of a chain stays.
    pub fn changed(&mut self) {
        self.of = Derived::new(&self.heap);
        self.made.clear();
        self.settled();
    }

    /// The tree is another, and those elements whose chain is another are told by `forget`.
    pub(crate) fn settled(&mut self) {
        self.places.clear();
        self.has.clear();
    }

    pub(crate) fn forget(&mut self, r: Ref<Node>) {
        self.of.remove(r);
    }

    /// What is around the element has another chain, and so it has.
    pub(crate) fn hangs_elsewhere(&mut self, r: Ref<Node>) {
        if let Some((chain, _)) = self.of.get(r).copied() {
            *self.of.entry(r, || unreachable!("it is there")) = (chain, false);
        }
    }

    fn now(&self, r: Ref<Node>) -> Option<ChainId> {
        let (chain, is_now) = self.of.get(r)?;
        is_now.then_some(*chain)
    }

    /// Leaves of these names those that some chain says, as no element that was matched has another. All stay where one says what only a path
    /// knows.
    pub(crate) fn leave_said(&self, of: &mut Arc<Subjects>) {
        let mut said: HashSet<Key, Seeded> = HashSet::default();
        for chain in self.known.layers().flat_map(|layer| &layer.chains) {
            if chain.open {
                return;
            }
            chain.keys(|key| _ = of.keys.contains(&key) && said.insert(key));
        }
        if said.len() < of.keys.len() {
            Arc::make_mut(of).keys = said;
        }
    }

    /// How many chains it knows.
    pub(crate) fn len(&self) -> usize {
        self.known.len()
    }

    /// The chain that the element was given last, if there is one: what it said of itself then.
    pub(crate) fn given(&self, r: Ref<Node>) -> Option<&Chain> {
        self.of.get(r).map(|(chain, _)| self.get(*chain))
    }

    pub fn chain(&mut self, of: Matching<'_>, r: Ref<Node>) -> ChainId {
        if let Some(chain) = self.now(r) {
            return chain;
        }
        debug_assert!(self.chained, "a query asks its elements themselves");
        let mut links = vec![r];
        let mut chain = loop {
            let Some(parent) = of.parent(links[links.len() - 1]) else {
                break None;
            };
            if let Some(chain) = self.now(parent) {
                break Some(chain);
            }
            links.push(parent);
        };
        // From the outermost in.
        while let Some(r) = links.pop() {
            let id = self.link(of, chain, r);
            *self.of.entry(r, || (id, true)) = (id, true);
            self.made.push(r);
            chain = Some(id);
        }
        chain.expect("the element's own")
    }

    /// What the element says of itself now.
    pub(crate) fn own(&mut self, of: Matching<'_>, r: Ref<Node>) -> Own {
        let attributes = node::attributes(of.mem, r);
        let (mut id, mut classes, mut asked, mut own) = (None, None, Vec::new(), Vec::new());
        let (mut outside, mut open) = (Vec::new(), false);
        for (name, value) in Attributes::all(of.mem, attributes) {
            let is_key = name == self.id || name == QName::plain(Name::CLASS);
            let told = of.told(value);
            let is_outside = unknown::known(of.mem, told).is_none();
            let local = lowered(of.store, name.local_name(of.store));
            if is_key && is_outside {
                outside.push((local, told));
                open = true;
            }
            if name == self.id && text::len(of.store, of.mem, value) > 0 {
                id = Some(of.name_in(value));
            } else if name == QName::plain(Name::CLASS) {
                classes = Some(self.words(of, value));
            }
            if self.attributes.is_empty() {
                continue;
            }
            if self.attributes.contains(&local) {
                asked.push((name, text::whole(of.store, of.mem, value)));
                if is_outside && !is_key {
                    outside.push((local, told));
                }
                own.push(local);
            }
        }
        Own {
            id,
            classes,
            asked,
            outside,
            open,
            names: own,
        }
    }

    /// The chain of an element whose parent's is `around`.
    fn link(&mut self, of: Matching<'_>, around: Option<ChainId>, r: Ref<Node>) -> ChainId {
        let own = self.own(of, r);
        let name = of.mem.get(r).name();
        let link = Link {
            around,
            root: of.is_root(r),
            name,
            id: own.id,
            classes: own.place(),
            attributes: own.asked,
            outside: own.outside,
        };
        if let Some(number) = self.known.number(&link) {
            return number;
        }
        let number = ChainId(self.known.len() as u32);
        let above = around.map_or_else(Filter::default, |around| self.get(around).below);
        let mut new = Chain {
            around,
            tag: lowered(of.store, name.local_name(of.store)),
            id: own.id,
            classes: own.classes.unwrap_or_default(),
            open: own.open,
            asked: link.attributes.clone(),
            outside: link.outside.clone(),
            within_outside: !link.outside.is_empty()
                || around.is_some_and(|around| self.get(around).within_outside),
            above,
            below: above,
            row: OnceLock::new(),
        };
        let mut below = above;
        new.keys(|key| below.put(key));
        for name in own.names {
            below.put(Key::Attribute(name));
        }
        new.below = if own.open { Filter::ALL } else { below };
        let known = Known::own(&mut self.known);
        known.chains.push(new);
        known.numbers.insert(link, number);
        number
    }

    pub(crate) fn get(&self, chain: ChainId) -> &Chain {
        self.known.chain(chain)
    }

    /// The rules for the elements of a chain were found. Worlds that have the chain in common have them too, but where they went by what
    /// this path answered of a text from outside, which another may answer otherwise.
    pub(crate) fn found(&mut self, chain: ChainId, row: Arc<Row>) -> Arc<Row> {
        if self.get(chain).within_outside {
            let own = Arc::get_mut(&mut self.known).filter(|own| own.from <= chain.0);
            if own.is_none() {
                return row;
            }
        }
        self.get(chain).row.get_or_init(|| row).clone()
    }

    pub(crate) fn element(&mut self, of: Matching<'_>, r: Ref<Node>) -> &Chain {
        let chain = self.chain(of, r);
        self.get(chain)
    }

    /// The element's place among its siblings, or among those of its type, from 1, if they were counted; `last`: from the last.
    pub(crate) fn place(&self, r: Ref<Node>, last: bool, typed: bool) -> Option<u32> {
        self.places.get(&(r, last, typed)).copied()
    }

    pub(crate) fn put_place(&mut self, r: Ref<Node>, last: bool, typed: bool, place: u32) {
        self.places.insert((r, last, typed), place);
    }

    /// The class list of the attribute's value.
    fn words(&mut self, of: Matching<'_>, v: Value) -> Arc<[Name]> {
        let text = text::name(of.store, of.mem, v);
        if let Some(list) = self.known.list(text) {
            return list.clone();
        }
        let units: Vec<u16> = of.store.text(text).units().collect();
        let words = units
            .split(|unit| is_space(*unit))
            .filter(|word| !word.is_empty());
        let list: Arc<[Name]> = words.map(|word| of.name(word)).collect();
        let lists = &mut Known::own(&mut self.known).lists;
        lists.insert(text, list.clone());
        list
    }
}

impl Own {
    /// The keys of what it says otherwise than the chain, of both.
    pub fn differs(&self, store: &Store, chain: &Chain, to: &mut Vec<Key>) {
        if self.id != chain.id {
            to.extend([self.id, chain.id].into_iter().flatten().map(Key::Id));
        }
        let own = self.classes.as_deref().unwrap_or_default();
        for (one, other) in [(own, &*chain.classes), (&*chain.classes, own)] {
            let lost = one.iter().filter(|class| !other.contains(class));
            to.extend(lost.map(|class| Key::Class(*class)));
        }
        for (one, other) in [(&self.asked, &chain.asked), (&chain.asked, &self.asked)] {
            let lost = one.iter().filter(|asked| !other.contains(asked));
            to.extend(lost.map(|(name, _)| Key::Attribute(lowered(store, name.local_name(store)))));
        }
        for (one, other) in [
            (&self.outside, &chain.outside),
            (&chain.outside, &self.outside),
        ] {
            let lost = one.iter().filter(|asked| !other.contains(asked));
            to.extend(lost.map(|(name, _)| Key::Attribute(*name)));
        }
    }

    fn place(&self) -> usize {
        let classes = self.classes.as_ref();
        classes.map_or(0, |list| list.as_ptr() as usize)
    }

    /// Whether an element that says this of itself, and is called the same, keeps the chain.
    pub fn is(&self, chain: &Chain) -> bool {
        self.id == chain.id
            && self.classes.as_deref().unwrap_or_default() == &*chain.classes
            && self.asked == chain.asked
            && self.outside == chain.outside
    }
}

impl Chain {
    /// The keys that rules for its elements may lie under, each once, but for those of attributes.
    pub fn keys(&self, mut put: impl FnMut(Key)) {
        self.id.into_iter().for_each(|id| put(Key::Id(id)));
        for (i, class) in self.classes.iter().enumerate() {
            if !self.classes[..i].contains(class) {
                put(Key::Class(*class));
            }
        }
        put(Key::Tag(self.tag));
    }

    /// The same with those of the attributes that it keeps.
    pub fn keys_all(&self, store: &Store, to: &mut Vec<Key>) {
        self.keys(|key| to.push(key));
        let low = |name: &QName| lowered(store, name.local_name(store));
        to.extend(self.asked.iter().map(|(name, _)| Key::Attribute(low(name))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each of many worlds, one gone on from the other, finds its chains and those of before, and none of another that parted from it.
    #[test]
    fn worlds_share_the_chains_of_before() {
        let link = |i: usize| Link {
            around: None,
            root: false,
            name: QName::plain(Name::CLASS),
            id: None,
            classes: i,
            attributes: Vec::new(),
            outside: Vec::new(),
        };
        let put = |known: &mut Arc<Known>, i: usize| {
            let number = ChainId(known.len() as u32);
            let own = Known::own(known);
            own.numbers.insert(link(i), number);
            own.chains.push(Chain {
                around: None,
                tag: Name(i as u32),
                id: None,
                classes: Arc::default(),
                open: false,
                asked: Vec::new(),
                outside: Vec::new(),
                within_outside: false,
                above: Filter::default(),
                below: Filter::default(),
                row: OnceLock::new(),
            });
        };
        let mut known = Arc::new(Known::default());
        let mut worlds = Vec::new();
        for i in 0..1000 {
            let mut other = known.clone();
            put(&mut other, 10_000 + i);
            put(&mut known, i);
            worlds.extend([(known.clone(), i, i), (other, i, 10_000 + i)]);
        }
        for (known, i, last) in &worlds {
            assert_eq!(known.len(), i + 1);
            assert!(known.layers().count() <= 12);
            for (at, of) in (0..*i).step_by(97).map(|at| (at, at)).chain([(*i, *last)]) {
                let number = known.number(&link(of)).expect("it was put there");
                assert_eq!(
                    (number.0, known.chain(number).tag.0),
                    (at as u32, of as u32)
                );
            }
            assert!(known.number(&link(10_000 + 2 * i - last)).is_none());
        }
    }
}
