//! What was found out about a tree, which is derived: good until the tree changes, and never part of a world.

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
use std::sync::Arc;

/// The number of a chain: what an element and each of its ancestors are called, their ids and their class lists. Elements of one
/// chain differ to a selector only in what else it asks.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ChainId(u32);

/// The last link of a chain.
pub(crate) struct Chain {
    /// That of the parent.
    pub around: Option<ChainId>,
    /// Its local name in lower case.
    pub tag: Name,
    pub id: Option<Name>,
    pub classes: Arc<[Name]>,
    /// Its id or its class list holds units from outside: which keys it has is the path's to say.
    pub open: bool,
    /// The keys that stand on the links around, and with them those of this one.
    pub above: Filter,
    below: Filter,
    /// The style rules for its elements.
    pub row: Option<Arc<Row>>,
}

/// What a chain is found by.
#[derive(PartialEq, Eq, Hash)]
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
    /// Those values among all these that hold units from outside: each is a question of its own.
    outside: Vec<Value>,
}

/// That of a document and its `Rules`. It is made anew when they are, or when it held more than it is worth.
pub struct Memo {
    of: Derived<Node, ChainId>,
    chains: Vec<Chain>,
    numbers: HashMap<Link, ChainId, Seeded>,
    /// Class lists by the text of the attribute.
    lists: HashMap<Text, Arc<[Name]>, Seeded>,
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
            chains: Vec::new(),
            numbers: HashMap::default(),
            lists: HashMap::default(),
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

    /// The tree changed, or an attribute or a text in it. What is known of a chain stays.
    pub fn changed(&mut self) {
        self.of = Derived::new(&self.heap);
        self.places.clear();
        self.has.clear();
    }

    pub fn chain(&mut self, of: Matching<'_>, r: Ref<Node>) -> ChainId {
        if let Some(chain) = self.of.get(r) {
            return *chain;
        }
        debug_assert!(self.chained, "a query asks its elements themselves");
        let mut links = vec![r];
        let mut chain = loop {
            let Some(parent) = of.parent(links[links.len() - 1]) else {
                break None;
            };
            if let Some(chain) = self.of.get(parent) {
                break Some(*chain);
            }
            links.push(parent);
        };
        // From the outermost in.
        while let Some(r) = links.pop() {
            let id = self.link(of, chain, r);
            *self.of.entry(r, || id) = id;
            chain = Some(id);
        }
        chain.expect("the element's own")
    }

    /// The chain of an element whose parent's is `around`.
    fn link(&mut self, of: Matching<'_>, around: Option<ChainId>, r: Ref<Node>) -> ChainId {
        let attributes = node::attributes(of.mem, r);
        let (mut id, mut classes, mut asked, mut own) = (None, None, Vec::new(), Vec::new());
        let (mut outside, mut open) = (Vec::new(), false);
        for (name, value) in Attributes::all(of.mem, attributes) {
            let is_key = name == self.id || name == QName::plain(Name::CLASS);
            let told = of.told(value);
            let is_outside = unknown::known(of.mem, told).is_none();
            if is_key && is_outside {
                outside.push(told);
                open = true;
            }
            if name == self.id && text::len(of.store, of.mem, value) > 0 {
                id = Some(of.name(&text::units(of.store, of.mem, value)));
            } else if name == QName::plain(Name::CLASS) {
                classes = Some(self.words(of, value));
            }
            if self.attributes.is_empty() {
                continue;
            }
            let local = lowered(of.store, name.local_name(of.store));
            if self.attributes.contains(&local) {
                asked.push((name, text::whole(of.store, of.mem, value)));
                if is_outside && !is_key {
                    outside.push(told);
                }
                own.push(local);
            }
        }
        let name = of.mem.get(r).name();
        let link = Link {
            around,
            root: of.is_root(r),
            name,
            id,
            classes: classes.as_ref().map_or(0, |list| list.as_ptr() as usize),
            attributes: asked,
            outside,
        };
        let next = ChainId(self.chains.len() as u32);
        let number = *self.numbers.entry(link).or_insert(next);
        if number == next {
            let above = around.map_or_else(Filter::default, |around| self.get(around).below);
            let mut link = Chain {
                around,
                tag: lowered(of.store, name.local_name(of.store)),
                id,
                classes: classes.unwrap_or_default(),
                open,
                above,
                below: above,
                row: None,
            };
            let mut below = above;
            link.keys(|key| below.put(key));
            for name in own {
                below.put(Key::Attribute(name));
            }
            link.below = if open { Filter::ALL } else { below };
            self.chains.push(link);
        }
        number
    }

    pub(crate) fn get(&self, chain: ChainId) -> &Chain {
        &self.chains[chain.0 as usize]
    }

    pub(crate) fn get_mut(&mut self, chain: ChainId) -> &mut Chain {
        &mut self.chains[chain.0 as usize]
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
        let units = text::units(of.store, of.mem, v);
        let text = Text::from_units(&units);
        if let Some(list) = self.lists.get(&text) {
            return list.clone();
        }
        let words = units
            .split(|unit| is_space(*unit))
            .filter(|word| !word.is_empty());
        let list: Arc<[Name]> = words.map(|word| of.name(word)).collect();
        self.lists.insert(text, list.clone());
        list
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
}
