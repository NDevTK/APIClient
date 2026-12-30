//! The style rules of some sheets that stand in a row, by what an element must have for them to match: Blink's RuleSet. It does not change once
//! it is made, so documents and worlds that have the same sheets in a row share it.

use crate::block::Of;
use crate::cascade::NO_LAYER;
use crate::containers;
use crate::counter_style::CounterStyle;
use crate::invalidation::{Ask, Invalidation};
use crate::media::Machine;
use crate::motion;
use crate::properties::{Property, longhand};
use crate::pseudo::{self, State};
use crate::registered::Registered;
use crate::rules::{Around, InLayer, Key, Placed, Used, around, once_each};
use crate::selector::{Combinator, Complex, ListId, Selectors, Simple};
use crate::sheet::RuleKind;
use crate::value::Item;
use renderer_base::hash::Seeded;
use renderer_content::store::Name;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

/// How often each key stands in the selectors of some sheets. A class that many selectors name is one that many elements have, as that by which a
/// page's tool doubles the weight of each of its rules, so where a selector names several the one that the fewest name tells elements apart best.
#[derive(Default)]
pub(crate) struct Counts(HashMap<Key, u32, Seeded>);

impl Counts {
    fn of(sheets: &[Used]) -> Counts {
        let mut all = Counts::default();
        for used in sheets {
            let selectors = &used.sheet.selectors;
            let keys = selectors.parts.iter();
            for key in keys.filter_map(|part| Key::of(selectors, *part)) {
                *all.0.entry(key).or_default() += 1;
            }
        }
        all
    }

    /// How well one of these tells elements apart, the best first.
    pub(crate) fn cost(&self, keys: &[Key]) -> (Option<u32>, u32) {
        let count = |key: &Key| self.0.get(key).copied().unwrap_or(0);
        (
            keys.iter().map(|key| key.rank()).max(),
            keys.iter().map(count).sum(),
        )
    }
}

/// A selector of a rule, under one key.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Entry {
    /// The number of its rule in the set.
    pub rule: u32,
    /// Its number in the sheet's `Selectors`.
    pub complex: u32,
    pub around: Around,
    /// The part from which it is matched: behind that of its pseudo-elements.
    pub part: u32,
    /// The key is all it asks, but of a tag name in a document that is not HTML's, where its case counts.
    pub whole: bool,
    /// See `Found::states`.
    pub states: u16,
}

/// A `@container` rule that others stand in: by the number of its sheet and by its place there.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Condition {
    pub sheet: u32,
    pub queries: u32,
    /// As in `Placed`.
    pub within: u32,
}

/// The rules of these sheets on one machine. All numbers in it count from its own first sheet and rule.
#[derive(Default)]
pub(crate) struct RuleSet {
    pub sheets: Vec<Used>,
    /// The layer of each is the place of its node in `layers`.
    pub rules: Vec<Placed>,
    pub conditions: Vec<Condition>,
    /// Those of one key in a row.
    pub entries: Vec<Entry>,
    pub keys: HashMap<Key, Range<u32>, Seeded>,
    /// The states that are keys, and whether attributes are.
    pub states: Vec<State>,
    pub attributes: bool,
    pub layers: Vec<LayerNode>,
    /// The `@property` rules, in their order.
    pub registered: Vec<(Name, Registered)>,
    /// The names of attributes, in lower case, that some selector asks.
    pub asked: HashSet<Name, Seeded>,
    /// Those that are asked of what stands around an element.
    pub asked_around: HashSet<Name, Seeded>,
    pub invalidation: Invalidation,
    /// Some selector asks of the host more than whether it is that, or of what is around it.
    pub asks_host: bool,
    pub context: Context,
    /// The last `@keyframes` of each name, by its sheet and its place there.
    pub keyframes: HashMap<Name, (u32, u32), Seeded>,
    /// The `@font-face` rules, each by its sheet and its place among those of it.
    pub faces: Vec<(u32, u32)>,
    /// The `@counter-style` rules, in their order.
    pub counters: Vec<(String, Arc<CounterStyle>)>,
    /// Some declaration may name an image.
    pub names_images: bool,
    /// One of them has an animation or a transition begin.
    pub moves: bool,
}

/// What `:host-context()` asks of the host and of what is around it.
#[derive(Default)]
pub struct Context {
    pub is_asked: bool,
    /// The attributes, by their names in lower case.
    pub names: HashSet<Name, Seeded>,
    /// More than what those say and what an element is called: a state, or what stands beside it or in it.
    pub is_open: bool,
}

impl Context {
    fn asks(&mut self, all: &Selectors, list: ListId) {
        self.is_asked = true;
        let mut open = vec![list];
        while let Some(list) = open.pop() {
            for part in all.of(list).iter().flat_map(|one| all.parts(*one)) {
                match *part {
                    Simple::Universal | Simple::Tag(_) | Simple::CasedTag(_) => {}
                    Simple::Space(_) => {}
                    Simple::Combinator(Combinator::Descendant | Combinator::Child) => {}
                    Simple::Id(_) | Simple::CasedId(_) => drop(self.names.insert(Name::ID)),
                    Simple::Class(_) | Simple::CasedClass(_) => {
                        self.names.insert(Name::CLASS);
                    }
                    Simple::Attribute(at) => {
                        self.names.insert(all.attributes[at as usize].lower);
                    }
                    Simple::Is(list) | Simple::Where(list) | Simple::WebkitAny(list) => {
                        open.push(list);
                    }
                    Simple::Not(list) | Simple::Nesting(list) => open.push(list),
                    _ => self.is_open = true,
                }
            }
        }
    }

    pub fn add(&mut self, other: &Context) {
        self.is_asked |= other.is_asked;
        self.names.extend(&other.names);
        self.is_open |= other.is_open;
    }
}

/// A cascade layer that the sheets of a set name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct LayerNode {
    /// The place of the one that it is in, 0 for none.
    pub around: u16,
    pub name: LayerName,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum LayerName {
    Named(Name),
    /// One without a name, by the number of its import: see `InLayer`.
    OfImport(u32),
    /// One without a name that nothing else can be put in.
    Alone,
}

/// css-cascade-5 §6.4 Cascade Layers while the rules are read: a tree whose names stand in the order in which they come first.
///
/// Residual: more than 65,000 of them, whose rules count as in none.
#[derive(Default)]
pub(crate) struct Layers {
    /// The first is what holds them all, once there is one.
    pub nodes: Vec<LayerNode>,
    /// The layers in each.
    inside: Vec<Vec<u16>>,
    /// The layers that the rule stands in, each with the index behind it.
    open: Vec<(u32, u16)>,
}

impl Layers {
    /// Goes into the layers that a sheet stands in, for all of it.
    fn enter(&mut self, layers: &[InLayer]) {
        self.open.clear();
        for layer in layers {
            let node = match layer {
                InLayer::Named(name) => self.named(name),
                InLayer::Alone(number) => self.put(self.innermost(), LayerName::OfImport(*number)),
            };
            self.open.push((u32::MAX, node));
        }
    }

    fn innermost(&self) -> u16 {
        self.open.last().map_or(0, |(_, node)| *node)
    }

    fn named(&mut self, name: &[Name]) -> u16 {
        let around = self.innermost();
        let put = |at, part: &Name| self.put(at, LayerName::Named(*part));
        name.iter().fold(around, put)
    }

    /// The layer of the name in another one, made if it is not there.
    pub fn put(&mut self, around: u16, name: LayerName) -> u16 {
        if around == NO_LAYER {
            return NO_LAYER;
        }
        if self.nodes.is_empty() {
            self.nodes.push(LayerNode {
                around: 0,
                name: LayerName::Alone,
            });
            self.inside.push(Vec::new());
        }
        let inside = &self.inside[usize::from(around)];
        let is_it = |node: &&u16| self.nodes[usize::from(**node)].name == name;
        let old = inside.iter().find(is_it).copied();
        match old.filter(|_| name != LayerName::Alone) {
            Some(node) => node,
            None if self.nodes.len() >= usize::from(NO_LAYER) => NO_LAYER,
            None => {
                let node = self.nodes.len() as u16;
                self.nodes.push(LayerNode { around, name });
                self.inside.push(Vec::new());
                self.inside[usize::from(around)].push(node);
                node
            }
        }
    }

    /// The place of each in the cascade, the weakest first: what is in a layer comes before the rest of it.
    pub fn numbers(&self) -> Vec<u16> {
        let mut numbers = vec![NO_LAYER; self.nodes.len()];
        let mut open = vec![(0, 0)];
        let mut next = 0;
        while let Some((node, at)) = open.pop().filter(|_| !self.nodes.is_empty()) {
            match self.inside[usize::from(node)].get(at) {
                Some(inner) => open.extend([(node, at + 1), (*inner, 0)]),
                None => {
                    numbers[usize::from(node)] = next;
                    next += 1;
                }
            }
        }
        numbers
    }
}

/// Selectors by their keys, while they are gathered.
#[derive(Default)]
struct Keyed {
    places: HashMap<Key, usize, Seeded>,
    runs: Vec<(Key, Vec<Entry>)>,
}

impl Keyed {
    fn put(&mut self, key: Key, entry: Entry) {
        let at = *self.places.entry(key).or_insert(self.runs.len());
        if at == self.runs.len() {
            self.runs.push((key, Vec::new()));
        }
        self.runs[at].1.push(entry);
    }
}

/// What each element that a list matches has, and what its ancestors have.
#[derive(Clone, Default)]
struct Wants {
    /// One of these; none where the list is not known to want any.
    one_of: Option<Vec<Key>>,
    /// All of these.
    own: Vec<Key>,
    /// Its ancestors have all of these between them.
    around: Vec<Key>,
    /// The attributes that are asked of it, and of others.
    asked: Vec<Name>,
    asked_around: Vec<Name>,
}

impl Wants {
    /// What a selector wants from the part `from` on, where `lists` has what the lists in it do.
    fn of(
        all: &Selectors,
        (lists, counts): (&[Wants], &Counts),
        complex: Complex,
        from: u32,
    ) -> Wants {
        let mut wants = Wants::default();
        let parts = &all.parts[from as usize..complex.end as usize];
        let (mut subject, mut above) = (true, false);
        for part in parts {
            if let Simple::Combinator(combinator) = part {
                subject = false;
                above = matches!(combinator, Combinator::Descendant | Combinator::Child);
                continue;
            }
            if let Some(list) = part.list(all) {
                let of = &lists[list.0 as usize];
                let to = if subject {
                    &mut wants.asked
                } else {
                    &mut wants.asked_around
                };
                to.extend(&of.asked);
                wants.asked_around.extend(&of.asked_around);
                if matches!(part, Simple::Has(_)) {
                    wants.asked_around.extend(&of.asked);
                }
            }
            if let Simple::Attribute(at) = part {
                let to = if subject {
                    &mut wants.asked
                } else {
                    &mut wants.asked_around
                };
                to.push(all.attributes[*at as usize].lower);
            }
            let combined = match part {
                Simple::Is(list) | Simple::Where(list) => Some(list),
                Simple::WebkitAny(list) | Simple::Nesting(list) => Some(list),
                _ => None,
            };
            let key = match combined {
                Some(_) => None,
                None => Key::of(all, *part),
            };
            let key = key.as_slice();
            let (one_of, own, around) = match combined {
                Some(list) => {
                    let of = &lists[list.0 as usize];
                    (of.one_of.as_deref(), &of.own[..], &of.around[..])
                }
                None => ((!key.is_empty()).then_some(key), key, &[][..]),
            };
            if subject {
                wants.offer(one_of, counts);
                wants.own.extend(own);
            }
            if above {
                wants.around.extend(own);
            }
            if subject || above {
                wants.around.extend(around);
            }
        }
        wants
    }

    /// Takes the keys in place of those it has, if they tell elements apart better.
    fn offer(&mut self, keys: Option<&[Key]>, counts: &Counts) {
        let better = |keys: &&[Key]| {
            let own = self.one_of.as_ref();
            own.is_none_or(|own| counts.cost(keys) < counts.cost(own))
        };
        if let Some(keys) = keys.filter(better) {
            self.one_of = Some(keys.to_vec());
        }
    }

    /// Those of the lists of a sheet. A list stands behind those it holds, so what they want is known already.
    fn of_lists(all: &Selectors, counts: &Counts) -> Vec<Wants> {
        let mut lists: Vec<Wants> = Vec::with_capacity(all.lists.len());
        for list in &all.lists {
            let complexes = &all.complexes[list.start as usize..list.end as usize];
            let mut each: Vec<_> = complexes
                .iter()
                .map(|one| Wants::of(all, (&lists, counts), *one, one.start))
                .collect();
            let wants = if each.len() == 1 {
                each.remove(0)
            } else {
                let keys: Option<Vec<Vec<Key>>> =
                    each.iter_mut().map(|wants| wants.one_of.take()).collect();
                Wants {
                    one_of: keys.map(|keys| once_each(keys.concat())),
                    asked: each
                        .iter()
                        .flat_map(|wants| &wants.asked)
                        .copied()
                        .collect(),
                    asked_around: each
                        .iter()
                        .flat_map(|wants| &wants.asked_around)
                        .copied()
                        .collect(),
                    ..Wants::default()
                }
            };
            lists.push(wants);
        }
        lists
    }
}

impl RuleSet {
    /// Those of the sheets that hold on the machine.
    pub fn new(sheets: &[Used], machine: &Machine) -> RuleSet {
        let mut rules = RuleSet::default();
        let mut keyed = Keyed::default();
        let mut layers = Layers::default();
        let counts = Counts::of(sheets);
        let content = Of::Property(Property(longhand("content")));
        for (number, used) in sheets.iter().enumerate() {
            let Used {
                origin,
                sheet,
                rules: range,
                ..
            } = used;
            let lists = Wants::of_lists(&sheet.selectors, &counts);
            let parts = &sheet.selectors.parts;
            let is_asked = parts.iter().any(|part| matches!(part, Simple::HostIs(_)));
            for part in parts {
                if let Simple::HostContext(list) = part {
                    rules.context.asks(&sheet.selectors, *list);
                }
            }
            rules.asks_host |= is_asked;
            let asked = sheet.selectors.attributes.iter().map(|of| of.lower);
            rules.asked.extend(asked);
            let mut at = range.start;
            // The conditions that the rule stands in, each with the index behind it.
            let mut within: Vec<(u32, u32)> = Vec::new();
            layers.enter(&used.layers);
            rules.moves |= sheet.declarations.iter().any(|own| motion::is_of(own.of));
            let is_url = |item: &Item| matches!(item, Item::Url(_));
            rules.names_images |= sheet.values.items.iter().any(is_url);
            while let Some(rule) = sheet.rules.get(at as usize).filter(|_| at < range.end) {
                layers.open.retain(|(behind, _)| at < *behind);
                within.retain(|(behind, _)| at < *behind);
                let around = within.last().map_or(0, |(_, own)| *own);
                let goes_in = match &rule.kind {
                    RuleKind::Style(list) | RuleKind::NestedDeclarations(list) => {
                        let order = rules.rules.len() as u32;
                        let own = &rule.declarations;
                        let own = &sheet.declarations[own.start as usize..own.end as usize];
                        rules.rules.push(Placed {
                            sheet: number as u32,
                            rule: at,
                            origin: *origin,
                            layer: layers.open.last().map_or(NO_LAYER, |(_, node)| *node),
                            within: around,
                            has_content: own.iter().any(|own| own.of == content),
                            may: containers::May::of(sheet, rule, around != 0),
                        });
                        if !rule.declarations.is_empty() {
                            let of = (&lists[..], &counts);
                            rules.put(&sheet.selectors, of, *list, order, &mut keyed);
                        }
                        true
                    }
                    RuleKind::Media(media) => sheet.media[*media as usize].matches(machine),
                    RuleKind::Supports(_, holds) => *holds,
                    RuleKind::Container(queries) => {
                        rules.conditions.push(Condition {
                            sheet: number as u32,
                            queries: *queries,
                            within: around,
                        });
                        within.push((rule.behind, rules.conditions.len() as u32));
                        true
                    }
                    RuleKind::Layer(name) => {
                        let node = match name {
                            Some(name) => layers.named(&sheet.layers[*name as usize]),
                            None => layers.put(layers.innermost(), LayerName::Alone),
                        };
                        layers.open.push((rule.behind, node));
                        true
                    }
                    RuleKind::LayerNames(names) => {
                        for name in &sheet.layers[names.start as usize..names.end as usize] {
                            layers.named(name);
                        }
                        false
                    }
                    RuleKind::Property(name, Some(says)) => {
                        let says = sheet.registered[*says as usize].clone();
                        rules.registered.push((*name, says));
                        false
                    }
                    RuleKind::FontFace => {
                        let nth = sheet.faces.iter().position(|face| face.rule == at);
                        let nth = nth.expect("each such rule was read");
                        rules.faces.push((number as u32, nth as u32));
                        false
                    }
                    RuleKind::CounterStyle(_) => {
                        // One that says too little is none.
                        if let Some((_, name, style)) = sheet.counters.iter().find(|of| of.0 == at)
                        {
                            rules.counters.push((name.clone(), style.clone()));
                        }
                        false
                    }
                    RuleKind::Keyframes(name) => {
                        rules.keyframes.insert(*name, (number as u32, at));
                        false
                    }
                    _ => false,
                };
                at = if goes_in { at + 1 } else { rule.behind };
            }
        }
        for (key, run) in keyed.runs {
            let start = rules.entries.len() as u32;
            rules.entries.extend(run);
            match key {
                Key::Attribute(_) => rules.attributes = true,
                Key::State(state) => rules.states.push(state),
                _ => {}
            }
            rules.keys.insert(key, start..rules.entries.len() as u32);
        }
        let inherited = rules.invalidation.inherited.iter();
        rules.asked_around.extend(inherited);
        rules.layers = layers.nodes;
        rules.sheets = sheets.to_vec();
        rules
    }

    fn put(
        &mut self,
        all: &Selectors,
        of: (&[Wants], &Counts),
        list: ListId,
        rule: u32,
        to: &mut Keyed,
    ) {
        let list = all.list(list);
        for number in list.start..list.end {
            let complex = all.complexes[number as usize];
            let parts = all.parts(complex);
            let pseudo = |part: &Simple| *part == Simple::Combinator(Combinator::Pseudo);
            let skipped = parts.iter().rposition(pseudo).map_or(0, |at| at as u32 + 1);
            let states = match parts[..skipped.saturating_sub(1) as usize] {
                [] | [_] => 0,
                // Of a pseudo-element of another, or of one in a state that no part of a control or a bar is in, neither is here to ask.
                [Simple::Element(element, _), ref states @ ..] if element.has_states() => {
                    match pseudo::state::all(states) {
                        Some(states) => states,
                        None => continue,
                    }
                }
                _ => continue,
            };
            let part = complex.start + skipped;
            let wants = Wants::of(all, of, complex, part);
            self.asked_around.extend(&wants.asked_around);
            let around = around(wants.around);
            let whole = complex.end == part
                || complex.end - part == 1
                    && matches!(
                        all.parts[part as usize],
                        Simple::Universal
                            | Simple::Tag(_)
                            | Simple::Id(_)
                            | Simple::Class(_)
                            | Simple::CasedId(_)
                            | Simple::CasedClass(_)
                    );
            let entry = Entry {
                rule,
                complex: number,
                around,
                part,
                whole,
                states,
            };
            let ask = Ask {
                all,
                counts: of.1,
                subject: wants.one_of.as_deref(),
            };
            self.invalidation.put(&ask, part..complex.end);
            match wants.one_of {
                Some(keys) => keys.iter().for_each(|key| to.put(*key, entry)),
                None => to.put(Key::Any, entry),
            }
        }
    }
}
