//! The style rules of the sheets a document uses, by what an element must have for them to match, and which of them do.

use crate::cascade::{NO_LAYER, Origin};
use crate::containers;
use crate::counter_style::CounterStyles;
use crate::invalidation::{Ask, Invalidation, Subjects};
use crate::matching::{Matcher, Matching};
use crate::media::Machine;
use crate::media::container::Queries;
use crate::memo::Memo;
use crate::motion;
use crate::pseudo::{self, Element, State};
use crate::selector::{Combinator, Complex, ListId, Selectors, Simple, Specificity};
use crate::selector_parser::lowered;
use crate::sheet::{RuleKind, Sheet};
use crate::styles::Registry;
use crate::value::Item;
use renderer_base::Work;
use renderer_base::hash::Seeded;
use renderer_content::store::Name;
use renderer_dom::{Attributes, Node, node};
use renderer_heap::Ref;
use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::{Arc, OnceLock};
use std::task::Poll;
use url::{Base, Url};

/// What the subject of a selector must have: the one of its simple selectors that the fewest elements of a page have. Tag names
/// and attribute names are in lower case.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Key {
    Id(Name),
    Class(Name),
    Attribute(Name),
    Tag(Name),
    /// A state that few elements are in at a time.
    State(State),
    /// `:host`, which is none of the elements of the document itself.
    Host,
    /// Nothing that can be looked up.
    Any,
}

impl Key {
    /// How well it tells elements apart, the best first.
    pub(crate) fn rank(self) -> u32 {
        match self {
            Key::Id(_) => 0,
            Key::Class(_) => 1,
            Key::Attribute(_) | Key::State(_) | Key::Host => 2,
            Key::Tag(_) => 3,
            Key::Any => 4,
        }
    }

    /// That of a simple selector itself.
    pub(crate) fn of(all: &Selectors, part: Simple) -> Option<Key> {
        let low = |at: u32| all.cased[at as usize][1];
        Some(match part {
            Simple::Id(id) => Key::Id(id),
            Simple::CasedId(id) => Key::Id(low(id)),
            Simple::Class(class) => Key::Class(class),
            Simple::CasedClass(class) => Key::Class(low(class)),
            Simple::Attribute(at) => Key::Attribute(all.attributes[at as usize].lower),
            Simple::Tag(tag) => Key::Tag(tag),
            Simple::CasedTag(tag) => Key::Tag(low(tag)),
            Simple::State(state) if is_rare(state) => Key::State(state),
            Simple::Host | Simple::HostIs(_) | Simple::HostContext(_) => Key::Host,
            _ => return None,
        })
    }
}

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

/// Which keys stand on an element's ancestors, two bits for each: one that is not all there stands on none.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Filter([u64; 16]);

/// The hashes of some keys that all stand on the ancestors of an element which a selector is asked of, 0 for nothing.
pub(crate) type Around = [u16; 4];

/// Those of these that tell the most.
pub(crate) fn around(keys: Vec<Key>) -> Around {
    let mut named = once_each(keys);
    named.retain(|key| !matches!(key, Key::State(_) | Key::Host | Key::Any));
    named.sort_by_key(|key| key.rank());
    let mut around = Around::default();
    for (to, key) in around.iter_mut().zip(named) {
        *to = Filter::hash(key);
    }
    around
}

impl Filter {
    /// A key's hash. A number of the store is no input: it decides only how much is asked in vain.
    fn hash(key: Key) -> u16 {
        let (kind, name) = match key {
            Key::Id(name) => (1, name),
            Key::Class(name) => (2, name),
            Key::Tag(name) => (3, name),
            Key::Attribute(name) => (0, name),
            _ => return 0,
        };
        ((name.0 * 4 + kind).wrapping_mul(0x9E37_79B9) >> 16) as u16
    }

    /// The words and the bits in them of a hash.
    fn bits(hash: u16) -> [(usize, u64); 2] {
        [hash, hash.rotate_left(8)].map(|bit| (usize::from(bit >> 6 & 15), 1 << (bit & 63)))
    }

    /// Any key may stand there.
    pub const ALL: Filter = Filter([u64::MAX; 16]);

    pub fn put(&mut self, key: Key) {
        for (word, bit) in Filter::bits(Filter::hash(key)) {
            self.0[word] |= bit;
        }
    }

    pub(crate) fn may_have_all(&self, around: Around) -> bool {
        let mut asked = around.into_iter().filter(|hash| *hash != 0);
        asked.all(|hash| self.may_have(hash))
    }

    fn may_have(&self, hash: u16) -> bool {
        Filter::bits(hash)
            .iter()
            .all(|(word, bit)| self.0[*word] & bit != 0)
    }
}

/// A selector of a rule, under one key.
#[derive(Clone, Copy, Debug)]
struct Entry {
    /// The number of its rule in `Rules`.
    rule: u32,
    /// Its number in the sheet's `Selectors`.
    complex: u32,
    around: Around,
    /// The part from which it is matched: behind that of its pseudo-elements.
    part: u32,
    /// The key is all it asks, but of a tag name in a document that is not HTML's, where its case counts.
    whole: bool,
    /// See `Found::states`.
    states: u8,
}

/// A sheet that a document uses: whose it is, and what its addresses are relative to.
#[derive(Clone)]
pub struct Used {
    pub origin: Origin,
    pub sheet: Arc<Sheet>,
    pub base: Option<Arc<Base>>,
    /// Those of its rules that stand here, by their numbers: what names layers ahead of its imports stands before their sheets.
    pub rules: Range<u32>,
    /// The layers that the imports which led to it put it in, the outer one first.
    pub layers: Arc<[InLayer]>,
    /// What brought it, by the number that who uses it has for that, 0 for none.
    pub from: u32,
}

impl Used {
    /// A sheet by itself.
    pub fn whole(origin: Origin, sheet: Arc<Sheet>, base: Option<Arc<Base>>) -> Used {
        Used {
            origin,
            rules: 0..sheet.rules.len() as u32,
            sheet,
            base,
            layers: Arc::new([]),
            from: 0,
        }
    }
}

/// A layer that an import puts a sheet in.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum InLayer {
    Named(Box<[Name]>),
    /// One without a name, by the number that the import has among those of its document.
    Alone(u32),
}

/// Where a rule stands: its sheet, its number in it, and what the cascade asks of it.
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub sheet: u32,
    pub rule: u32,
    pub origin: Origin,
    pub layer: u16,
    /// The `@container` rule that it stands in, by its place in `Rules::conditions` and one more, or 0.
    pub within: u32,
}

/// A `@container` rule that others stand in: by the number of its sheet and by its place there.
#[derive(Clone, Copy, Debug)]
struct Condition {
    sheet: u32,
    queries: u32,
    /// As in `Placed`.
    within: u32,
}

/// css-cascade-5 §6.4 Cascade Layers while the rules are read: a tree whose names stand in the order in which they come first.
///
/// Residual: more than 65,000 of them, whose rules count as in none.
#[derive(Default)]
struct Layers {
    /// Each with its name, none for one that nothing else can be put in, and the layers in it. The first is what holds them all.
    nodes: Vec<(Option<Name>, Vec<u16>)>,
    /// The layers that the rule stands in, each with the index behind it.
    around: Vec<(u32, u16)>,
    /// Those of imports that have no name.
    alone: HashMap<u32, u16, Seeded>,
}

impl Layers {
    /// Goes into the layers that a sheet stands in, for all of it.
    fn enter(&mut self, layers: &[InLayer]) {
        self.around.clear();
        for layer in layers {
            let node = match layer {
                InLayer::Named(name) => self.node(Some(name)),
                InLayer::Alone(number) => match self.alone.get(number) {
                    Some(node) => *node,
                    None => {
                        let node = self.node(None);
                        self.alone.insert(*number, node);
                        node
                    }
                },
            };
            self.around.push((u32::MAX, node));
        }
    }

    fn node(&mut self, name: Option<&[Name]>) -> u16 {
        if self.nodes.is_empty() {
            self.nodes.push((None, Vec::new()));
        }
        let parts = match name {
            Some(parts) => parts.iter().map(|part| Some(*part)).collect(),
            None => vec![None],
        };
        let mut at = self.around.last().map_or(0, |(_, node)| *node);
        for part in parts {
            let inside = &self.nodes[usize::from(at)].1;
            let same = |node: &&u16| part.is_some() && self.nodes[usize::from(**node)].0 == part;
            at = match inside.iter().find(same) {
                Some(node) => *node,
                None if self.nodes.len() >= usize::from(NO_LAYER) => return NO_LAYER,
                None => {
                    let node = self.nodes.len() as u16;
                    self.nodes.push((part, Vec::new()));
                    self.nodes[usize::from(at)].1.push(node);
                    node
                }
            };
        }
        at
    }

    /// The place of each in the cascade, the weakest first: what is in a layer comes before the rest of it.
    fn numbers(&self) -> Vec<u16> {
        let mut numbers = vec![NO_LAYER; self.nodes.len()];
        let mut open = vec![(0, 0)];
        let mut next = 0;
        while let Some((node, inside)) = open.pop().filter(|_| !self.nodes.is_empty()) {
            match self.nodes[usize::from(node)].1.get(inside) {
                Some(inner) => open.extend([(node, inside + 1), (*inner, 0)]),
                None => {
                    numbers[usize::from(node)] = next;
                    next += 1;
                }
            }
        }
        numbers
    }
}

/// The style rules of some sheets, in the order in which they appear. Made anew when the sheets or what holds of their conditions change.
#[derive(Default)]
pub struct Rules {
    sheets: Vec<Used>,
    rules: Vec<Placed>,
    conditions: Vec<Condition>,
    /// Those of one key in a row.
    entries: Vec<Entry>,
    keys: HashMap<Key, Range<u32>, Seeded>,
    attributes: bool,
    /// The states that are keys.
    states: Vec<State>,
    /// css-properties-values-api-1 §2: of each name the last rule's.
    pub registered: Arc<Registry>,
    /// The names of attributes, in lower case, that some selector asks.
    pub(crate) asked: HashSet<Name, Seeded>,
    /// Those that are asked of what stands around an element.
    asked_around: HashSet<Name, Seeded>,
    pub(crate) invalidation: Invalidation,
    /// Some selector asks of the host more than whether it is that, or of what is around it.
    pub(crate) asks_host: bool,
    pub(crate) asks_context: bool,
    /// The last `@keyframes` of each name, by its sheet and its place there.
    pub(crate) keyframes: HashMap<Name, (u32, u32), Seeded>,
    /// The `@font-face` rules, each by its sheet and its place among those of it.
    pub faces: Vec<(u32, u32)>,
    /// The last `@counter-style` of each name.
    pub counters: CounterStyles,
    /// Some declaration may name an image, and once somebody asks, the addresses of these with `Used::from` of the first sheet that
    /// names each.
    pub names_images: bool,
    images: OnceLock<HashMap<String, u32, Seeded>>,
    /// Some value may be relative to a container.
    pub(crate) has_container_units: bool,
    /// One of them has an animation or a transition begin.
    pub moves: bool,
    /// What the document's faces are by these rules, which whoever makes them derives once.
    pub derived: OnceLock<Arc<dyn Any + Send + Sync>>,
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

fn once_each(mut keys: Vec<Key>) -> Vec<Key> {
    let mut seen: HashSet<Key, Seeded> = HashSet::default();
    keys.retain(|key| seen.insert(*key));
    keys
}

/// Whether few elements are in the state at a time, so that asking each for it costs less than following every selector that does.
fn is_rare(state: State) -> bool {
    matches!(
        state,
        State::Root
            | State::Active
            | State::Focus
            | State::FocusVisible
            | State::FocusWithin
            | State::Fullscreen
            | State::Hover
            | State::Modal
            | State::PopoverOpen
            | State::Target
            | State::WebkitFullScreen
    )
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
            let (one_of, own, around) = match combined {
                Some(list) => {
                    let of = &lists[list.0 as usize];
                    (of.one_of.clone(), of.own.clone(), &of.around[..])
                }
                None => {
                    let key = Key::of(all, *part);
                    (key.map(|key| vec![key]), key.into_iter().collect(), &[][..])
                }
            };
            if subject {
                wants.offer(one_of, counts);
                wants.own.extend(&own);
            }
            if above {
                wants.around.extend(&own);
            }
            if subject || above {
                wants.around.extend(around);
            }
        }
        wants
    }

    /// Takes the keys in place of those it has, if they tell elements apart better.
    fn offer(&mut self, keys: Option<Vec<Key>>, counts: &Counts) {
        let better = |keys: &Vec<Key>| {
            let own = self.one_of.as_ref();
            own.is_none_or(|own| counts.cost(keys) < counts.cost(own))
        };
        if let Some(keys) = keys.filter(better) {
            self.one_of = Some(keys);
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

/// What the rules of a page have that those before them had not, or the other way around: Blink's RuleSetDiff, for sheets as a whole.
pub struct Difference {
    /// The numbers of those that are gone, and by how many further on the ones behind them stand.
    gone: Range<u32>,
    by: i64,
    /// Whoever matches a rule that came or went has one of these.
    pub(crate) subjects: Arc<Subjects>,
}

impl Difference {
    /// The number that the rule of this one has now. One that is gone has none that another has.
    pub(crate) fn number(&self, was: u32) -> u32 {
        match was {
            _ if was < self.gone.start => was,
            _ if was < self.gone.end => u32::MAX,
            _ => (i64::from(was) + self.by) as u32,
        }
    }
}

/// Whether nothing in the sheet reaches an element but by a selector.
///
/// Residual. Not covered: a sheet with `@keyframes`, `@property` or `@counter-style`, for which all styles are made anew. The next diff builds:
/// the elements that name one of them. Absence shows as: a page that adds an animation with its sheet is slow at that frame.
fn is_by_selectors(sheet: &Sheet) -> bool {
    !sheet.rules.iter().any(|rule| {
        matches!(
            rule.kind,
            RuleKind::Keyframes(_) | RuleKind::Property(..) | RuleKind::CounterStyle(_)
        )
    })
}

impl Rules {
    /// How they differ from others on the same machine: by one row of sheets that came where another had stood. None where that reaches
    /// elements by more than the selectors of these.
    pub fn since(&self, old: &Rules) -> Option<Difference> {
        let is_same = |(a, b): &(&Used, &Used)| {
            Arc::ptr_eq(&a.sheet, &b.sheet)
                && a.base == b.base
                && (a.origin, &a.rules, &a.layers) == (b.origin, &b.rules, &b.layers)
        };
        let before = self.sheets.iter().zip(&old.sheets);
        let before = before.take_while(is_same).count();
        let (now, was) = (&self.sheets[before..], &old.sheets[before..]);
        let behind = now.iter().rev().zip(was.iter().rev());
        let behind = behind.take_while(is_same).count();
        let mut others = now[..now.len() - behind]
            .iter()
            .chain(&was[..was.len() - behind]);
        if !others.all(|used| is_by_selectors(&used.sheet)) {
            return None;
        }
        // The rules of the sheets in between, of both.
        let between = |rules: &Rules| {
            let place = |sheet: usize| {
                let is_before = |rule: &Placed| (rule.sheet as usize) < sheet;
                rules.rules.partition_point(is_before) as u32
            };
            place(before)..place(rules.sheets.len() - behind)
        };
        let (new, gone) = (between(self), between(old));
        let is_alike = |a: &Placed, b: &Placed| a.layer == b.layer;
        let start = new.start as usize;
        let mut kept = self.rules[..start].iter().zip(&old.rules[..start]);
        let mut last = self.rules[new.end as usize..]
            .iter()
            .zip(&old.rules[gone.end as usize..]);
        // A layer that comes may have the others stand in another order.
        if !kept.all(|(a, b)| is_alike(a, b)) || !last.all(|(a, b)| is_alike(a, b)) {
            return None;
        }
        let mut subjects = Subjects::default();
        for (rules, between) in [(self, &new), (old, &gone)] {
            for (key, run) in &rules.keys {
                let run = &rules.entries[run.start as usize..run.end as usize];
                if run.iter().any(|entry| between.contains(&entry.rule)) {
                    subjects.put(*key);
                }
            }
        }
        Some(Difference {
            by: i64::from(new.end) - i64::from(gone.end),
            gone,
            subjects: Arc::new(subjects),
        })
    }

    /// The style rules of the sheets, each with whose it is, on the machine.
    ///
    /// Residual. Not covered: rules in `@scope` and `@starting-style`, and those for a pseudo-element that is in a state or belongs to
    /// another, which are left out. The next diffs build: a scope's root with its proximity, the style before the first one, and the
    /// styles of pseudo-elements. Absence shows as: a page that styles by `@scope` stands unstyled there, and
    /// `::-webkit-scrollbar-thumb:hover` changes nothing.
    pub fn new(sheets: Vec<Used>, machine: &Machine) -> Rules {
        let _zs = renderer_base::zz::scope(9);
        let mut rules = Rules::default();
        let mut keyed = Keyed::default();
        let mut layers = Layers::default();
        let mut registered = Registry::default();
        let counts = Counts::of(&sheets);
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
            let is_context = |part: &Simple| matches!(part, Simple::HostContext(_));
            rules.asks_context |= parts.iter().any(is_context);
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
            rules.has_container_units |= containers::has_unit(&sheet.values);
            while let Some(rule) = sheet.rules.get(at as usize).filter(|_| at < range.end) {
                layers.around.retain(|(behind, _)| at < *behind);
                within.retain(|(behind, _)| at < *behind);
                let around = within.last().map_or(0, |(_, own)| *own);
                let goes_in = match &rule.kind {
                    RuleKind::Style(list) | RuleKind::NestedDeclarations(list) => {
                        let order = rules.rules.len() as u32;
                        rules.rules.push(Placed {
                            sheet: number as u32,
                            rule: at,
                            origin: *origin,
                            layer: layers.around.last().map_or(NO_LAYER, |(_, node)| *node),
                            within: around,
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
                        let name = name.map(|name| &sheet.layers[name as usize][..]);
                        let node = layers.node(name);
                        layers.around.push((rule.behind, node));
                        true
                    }
                    RuleKind::LayerNames(names) => {
                        for name in &sheet.layers[names.start as usize..names.end as usize] {
                            layers.node(Some(name));
                        }
                        false
                    }
                    RuleKind::Property(name, Some(says)) => {
                        let says = sheet.registered[*says as usize].clone();
                        registered.insert(*name, says);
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
                            rules.counters.own.insert(name.clone(), style.clone());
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
        let numbers = layers.numbers();
        for rule in &mut rules.rules {
            if rule.layer != NO_LAYER {
                rule.layer = numbers[usize::from(rule.layer)];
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
        rules.registered = Arc::new(registered);
        rules.sheets = sheets;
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
                // Of a pseudo-element of another, or of one in a state that no part of a control is in, neither is here to ask.
                [Simple::Element(element, _), ref states @ ..] if element.is_of_control() => {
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

    /// What brought the first sheet that names this image, 0 for none.
    ///
    /// Residual. Not covered: an image that two sheets name, which belongs to the one whose declaration won. The next diff builds: the sheet
    /// beside the address in a computed value. Absence shows as: a `Referer` that is the other sheet's.
    pub fn names(&self, address: &str) -> u32 {
        let all = self.images.get_or_init(|| {
            let mut all = HashMap::default();
            for used in &self.sheets {
                let values = &used.sheet.values;
                for item in &values.items {
                    let Item::Url(at) = item else { continue };
                    let own = values.texts[*at as usize].to_string();
                    let base = used.base.as_deref();
                    let parse =
                        |own| base.map_or_else(|| Url::parse(own, None), |of| of.parse(own));
                    // Such a one is nobody's to be told.
                    if !own.starts_with("data:")
                        && let Some(to) = parse(&own)
                    {
                        all.entry(to.as_str().to_owned()).or_insert(used.from);
                    }
                }
            }
            all
        });
        all.get(address).copied().unwrap_or(0)
    }

    pub fn sheets(&self) -> &[Used] {
        &self.sheets
    }

    /// The rule that has the number, if there are so many.
    pub fn get(&self, rule: u32) -> Option<Placed> {
        self.rules.get(rule as usize).copied()
    }

    /// Whether some rule stands in `@container`.
    pub fn asks_containers(&self) -> bool {
        !self.conditions.is_empty()
    }

    /// The conditions of the `@container` rules around a rule, the innermost first.
    pub(crate) fn conditions(&self, of: Placed) -> impl Iterator<Item = &Queries> {
        let get = |within: u32| Some(self.conditions[within.checked_sub(1)? as usize]);
        let all = std::iter::successors(get(of.within), move |own| get(own.within));
        all.map(|own| {
            let sheet = &self.sheets[own.sheet as usize].sheet;
            &sheet.containers[own.queries as usize]
        })
    }

    pub(crate) fn asked_around(&self) -> &HashSet<Name, Seeded> {
        &self.asked_around
    }

    /// How many selectors it holds, one for each of its keys.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// A rule that matches an element, or a pseudo-element of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Found {
    /// The pseudo-element and its argument, as in `Simple::Element`; none for the element itself.
    pub pseudo: Option<(Element, u32)>,
    /// Those of `pseudo::state` that the pseudo-element has to be in.
    pub states: u8,
    pub rule: u32,
    pub specificity: Specificity,
    /// The number of the `Rules` that it is one of, in `Scopes`.
    pub set: u16,
    /// Its tree seen from the element: see `context`.
    pub context: u8,
}

/// css-cascade-6 §3.1 "Context": where the tree of a rule stands to that of the element, the weakest of the normal ones first, in the order
/// of Chrome 159.
pub mod context {
    /// The shadow tree of the element itself, by `:host`.
    pub const HOST: u8 = 0;
    /// The one that has the slot it is in, by `::slotted()`; of slots in slots the outer ones stand below this.
    pub const SLOT: u8 = 99;
    /// Its own.
    pub const OWN: u8 = 100;
    /// That of its host, by `::part()`, and above this those around.
    pub const PART: u8 = 101;
}

/// The rules for the elements of one chain.
#[derive(Default, Debug)]
pub struct Row {
    /// These match each of them.
    found: Vec<Found>,
    /// These entries ask something else of an element.
    rest: Vec<u32>,
}

/// What the matcher is asked of the entry that is next.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Asked {
    #[default]
    Nothing,
    /// Whether the element matches.
    Element,
    /// Whether another of its chain could, since this one does not for a reason of its own.
    Chain,
}

/// The rules that match an element, being looked for: a plain value.
#[derive(Default)]
pub struct Finding {
    /// The entries that may match, by their numbers.
    runs: Vec<Range<u32>>,
    /// Those of the chain's row, if it has one, and how many are done.
    row: Option<Arc<Row>>,
    done: usize,
    /// How many runs are those of attributes and states, which come last and are no part of the row that is made if there is none.
    first: usize,
    making: Row,
    matcher: Matcher,
    asked: Asked,
    /// The element is the host of the tree that the rules are of.
    is_host: bool,
    found: Vec<Found>,
    /// Selectors that were followed past the index, for measurements.
    pub tried: u32,
}

impl Finding {
    /// Begins with another element.
    pub fn begin(&mut self, rules: &Rules, of: Matching<'_>, memo: &mut Memo, element: Ref<Node>) {
        self.found.clear();
        self.runs.clear();
        (self.asked, self.done) = (Asked::Nothing, 0);
        self.making = Row::default();
        self.is_host = false;
        let run = |key: Key| rules.keys.get(&key).cloned();
        // An element is told apart from others of its chain by its attributes and what it is.
        if rules.attributes {
            for (name, _) in Attributes::all(of.mem, node::attributes(of.mem, element)) {
                let name = lowered(of.store, name.local_name(of.store));
                self.runs.extend(run(Key::Attribute(name)));
            }
        }
        for state in &rules.states {
            let is = match state {
                State::Root => of.is_root(element),
                state => of.elements.is(element, *state),
            };
            if is {
                self.runs.extend(run(Key::State(*state)));
            }
        }
        let chain = memo.element(of, element);
        self.row = chain.row.get().cloned();
        if let Some(row) = &self.row {
            self.found.extend(&row.found);
        } else {
            self.first = self.runs.len();
            if chain.open {
                self.runs.push(0..rules.entries.len() as u32);
            } else {
                chain.keys(|key| self.runs.extend(run(key)));
                self.runs.extend(run(Key::Any));
            }
        }
    }

    /// Begins with the host of the tree that the rules are of, which only those with `:host` match.
    pub fn begin_host(&mut self, rules: &Rules) {
        self.found.clear();
        self.runs.clear();
        (self.asked, self.done) = (Asked::Nothing, 0);
        self.runs.extend(rules.keys.get(&Key::Host).cloned());
        (self.row, self.is_host) = (Some(Arc::default()), true);
    }

    /// The entry that is next.
    fn next(&mut self) -> Option<u32> {
        while let Some(run) = self.runs.last() {
            if run.start < run.end {
                return Some(run.start);
            }
            self.runs.pop();
        }
        self.row.as_ref()?.rest.get(self.done).copied()
    }

    /// Goes on. Ready with the rules, each once with the highest specificity it matches with, in the order in which they appear.
    pub fn step(
        &mut self,
        rules: &Rules,
        of: Matching<'_>,
        memo: &mut Memo,
        element: Ref<Node>,
        work: &mut Work,
    ) -> Poll<&[Found]> {
        let (chain, above, open) = if self.is_host {
            (None, Filter::ALL, true)
        } else {
            let chain = memo.chain(of, element);
            (Some(chain), memo.get(chain).above, memo.get(chain).open)
        };
        while let Some(number) = self.next() {
            if work.is_done() {
                return Poll::Pending;
            }
            let entry = &rules.entries[number as usize];
            let sheet = rules.rules[entry.rule as usize].sheet;
            let selectors = &rules.sheets[sheet as usize].sheet.selectors;
            // The runs of the chain stand behind those of the attributes, and are taken first.
            let of_chain = self.row.is_none() && self.runs.len() > self.first;
            let (mut matches, mut beyond) = (entry.whole && of.html && !open, false);
            if !matches && above.may_have_all(entry.around) {
                let of = Matching {
                    selectors,
                    sheet,
                    ..of
                };
                if self.asked == Asked::Nothing {
                    self.matcher.ask(entry.complex, entry.part, element, false);
                    self.asked = Asked::Element;
                    self.tried += 1;
                    renderer_base::zz::add(25, 1.0);
                    memo.beyond = false;
                }
                let Poll::Ready(found) = self.matcher.step(of, memo, work) else {
                    return Poll::Pending;
                };
                match self.asked {
                    Asked::Element if of_chain && memo.beyond && !found => {
                        self.asked = Asked::Chain;
                        self.matcher.ask(entry.complex, entry.part, element, true);
                        continue;
                    }
                    Asked::Chain => beyond = found,
                    _ => (matches, beyond) = (found, memo.beyond),
                }
                self.asked = Asked::Nothing;
            } else {
                work.charge(1);
            }
            let complex = selectors.complexes[entry.complex as usize];
            let pseudo = match selectors.parts[complex.start as usize] {
                Simple::Element(element, argument) => Some(element.with(argument)),
                _ => None,
            };
            let found = Found {
                pseudo,
                states: entry.states,
                rule: entry.rule,
                specificity: complex.specificity,
                set: 0,
                context: context::OWN,
            };
            if of_chain && beyond {
                self.making.rest.push(number);
            } else if of_chain && matches {
                self.making.found.push(found);
            }
            if matches {
                self.found.push(found);
            }
            match self.runs.last_mut() {
                Some(run) => run.start += 1,
                None => self.done += 1,
            }
        }
        if let Some(chain) = chain.filter(|_| self.row.is_none()) {
            let mut row = std::mem::take(&mut self.making);
            settle(&mut row.found);
            renderer_base::zz::add(27, 1.0);
            let row = Arc::new(row);
            let row = memo.found(chain, row);
            self.done = row.rest.len();
            self.row = Some(row);
        }
        renderer_base::zz::add(26, self.done as f64);
        let of_row = self.row.as_ref().map_or(0, |row| row.found.len());
        if self.found.len() != of_row {
            settle(&mut self.found);
        }
        Poll::Ready(&self.found)
    }
}

/// Leaves of each rule that was found by several of its selectors, or by several keys of one, that of the highest specificity.
fn settle(found: &mut Vec<Found>) {
    let pseudo = |f: &Found| {
        f.pseudo
            .map(|(element, argument)| (element as u8, argument))
    };
    found.sort_unstable_by_key(|f| {
        let specificity = std::cmp::Reverse(f.specificity);
        (pseudo(f), f.states, f.rule, specificity)
    });
    found.dedup_by_key(|f| (f.pseudo, f.states, f.rule));
}
