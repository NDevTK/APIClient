//! The style rules of the sheets a document uses, by what an element must have for them to match, and which of them do.

use crate::cascade::{NO_LAYER, Origin};
use crate::containers::May;
use crate::counter_style::CounterStyles;
use crate::invalidation::{Invalidation, Subjects};
use crate::matching::{Matcher, Matching};
use crate::media::Machine;
use crate::media::container::Queries;
use crate::memo::Memo;
use crate::pseudo::{Element, State};
use crate::rule_set::{Context, Layers, RuleSet};
use crate::selector::{Selectors, Simple, Specificity};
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

/// Whether few elements are in the state at a time, so that asking each for it costs less than following every selector that does.
fn is_rare(state: State) -> bool {
    matches!(
        state,
        State::Root
            | State::Active
            | State::AnyLink
            | State::DialogInTopLayer
            | State::Focus
            | State::FocusVisible
            | State::FocusWithin
            | State::Fullscreen
            | State::Hover
            | State::Modal
            | State::PopoverInTopLayer
            | State::PopoverOpen
            | State::Target
            | State::WebkitFullScreen
    )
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
    /// The `@container` rule that it stands in, by its place in the `RuleSet::conditions` of its set and one more, or 0.
    pub within: u32,
    /// It declares `content`. What `all` says of it is the initial value, or that of another rule.
    pub has_content: bool,
    pub(crate) may: May,
}

/// The rules of all sheets of a tree, in the order in which they appear. They lie in a few sets, each of sheets that stand in a row, so where
/// a sheet comes or goes only the sets beside it are made anew.
#[derive(Default)]
pub struct Rules {
    parts: Vec<Part>,
    /// The states that are keys, and whether attributes are.
    states: Vec<State>,
    attributes: bool,
    /// Some of them stand in layers.
    is_layered: bool,
    /// css-properties-values-api-1 §2: of each name the last rule's.
    pub registered: Arc<Registry>,
    /// The names of attributes that are asked of what stands around an element.
    asked_around: HashSet<Name, Seeded>,
    pub(crate) asks_host: bool,
    pub(crate) context: Context,
    /// The `@font-face` rules, each by its sheet and its place among those of it.
    pub faces: Vec<(u32, u32)>,
    /// The last `@counter-style` of each name.
    pub counters: CounterStyles,
    /// Some declaration may name an image, and once somebody asks, the addresses of these with `Used::from` of the first sheet that
    /// names each.
    pub names_images: bool,
    images: OnceLock<HashMap<String, u32, Seeded>>,
    /// One of them has an animation or a transition begin.
    pub moves: bool,
    /// What the document's faces are by these rules, which whoever makes them derives once.
    pub derived: OnceLock<Arc<dyn Any + Send + Sync>>,
}

/// One of the sets of a document's rules.
#[derive(Clone)]
struct Part {
    set: Arc<RuleSet>,
    /// The numbers of its first sheet and of its first rule among all.
    sheet: u32,
    rule: u32,
    /// The places in the cascade of the layers that it names, by their numbers in it.
    layers: Vec<u16>,
}

impl Part {
    fn place(&self, rule: &Placed) -> Placed {
        Placed {
            sheet: self.sheet + rule.sheet,
            layer: self.layer(rule),
            ..*rule
        }
    }

    fn layer(&self, rule: &Placed) -> u16 {
        let own = self.layers.get(usize::from(rule.layer));
        own.copied().unwrap_or(NO_LAYER)
    }

    fn sheets(&self) -> Range<usize> {
        let first = self.sheet as usize;
        first..first + self.set.sheets.len()
    }

    fn rules(&self) -> Range<u32> {
        self.rule..self.rule + self.set.rules.len() as u32
    }
}

/// How many sets a tree has at most. Each is asked for each key of an element.
const PARTS: usize = 12;

/// Sheets that stand in a row and are to be one set, with the one that they are already.
struct Stretch {
    sheets: Range<usize>,
    old: Option<Arc<RuleSet>>,
    /// How much there is to be made where it is made anew.
    weight: usize,
}

/// The rows that these sheets lie in where others did before: as they were but where a sheet came or went. Neighbours of about one size become
/// one, so each rule is read again no more often than the logarithm of how many there are. Those of the browser stay by themselves.
fn rows(sheets: &[Used], old: &Rules) -> Vec<Stretch> {
    let (before, behind) = shared(sheets, old);
    let weight = |of: &Range<usize>| {
        let sheets = sheets[of.clone()].iter();
        sheets.map(|used| 1 + used.rules.len()).sum()
    };
    let new = |sheets: Range<usize>| Stretch {
        weight: weight(&sheets),
        sheets,
        old: None,
    };
    let count = old.count();
    let (new_end, old_end) = (sheets.len() - behind, count - behind);
    let (mut rows, mut last) = (Vec::new(), Vec::new());
    for part in &old.parts {
        let own = part.sheets();
        if own.end <= before {
            rows.push(Stretch {
                old: Some(part.set.clone()),
                ..new(own.clone())
            });
        } else if own.start < before {
            rows.push(new(own.start..before));
        }
        // It may have some on both sides.
        if own.start >= old_end {
            let own = own.start - old_end + new_end..own.end - old_end + new_end;
            last.push(Stretch {
                old: Some(part.set.clone()),
                ..new(own)
            });
        } else if own.end > old_end {
            last.push(new(new_end..own.end - old_end + new_end));
        }
    }
    let browsers = sheets.iter().take_while(|of| of.origin == Origin::Browser);
    let browsers = browsers.count();
    let between = [
        before..new_end.min(browsers).max(before),
        before.max(browsers).min(new_end)..new_end,
    ];
    rows.extend(between.into_iter().filter(|of| !of.is_empty()).map(new));
    rows.append(&mut last);
    loop {
        let is_too_many = rows.len() > PARTS;
        let are_near = |at: &usize| {
            let [one, other] = [&rows[*at], &rows[*at + 1]];
            let (least, most) = (one.weight.min(other.weight), one.weight.max(other.weight));
            one.sheets.start >= browsers && (is_too_many || most < 2 * least)
        };
        let all = (0..rows.len().saturating_sub(1)).filter(are_near);
        let Some(at) = all.min_by_key(|at| rows[*at].weight + rows[*at + 1].weight) else {
            return rows;
        };
        let other = rows.remove(at + 1);
        rows[at] = new(rows[at].sheets.start..other.sheets.end);
    }
}

/// How many of the sheets are the same from the first on, and of the others how many from the last on.
fn shared(sheets: &[Used], old: &Rules) -> (usize, usize) {
    let old: Vec<&Used> = old.sheets().collect();
    let is_same = |(a, b): &(&Used, &&Used)| {
        Arc::ptr_eq(&a.sheet, &b.sheet)
            && a.base == b.base
            && (a.origin, &a.rules, &a.layers) == (b.origin, &b.rules, &b.layers)
    };
    let before = sheets.iter().zip(&old).take_while(is_same).count();
    let behind = sheets[before..]
        .iter()
        .rev()
        .zip(old[before..].iter().rev());
    (before, behind.take_while(is_same).count())
}

pub(crate) fn once_each(mut keys: Vec<Key>) -> Vec<Key> {
    let mut seen: HashSet<Key, Seeded> = HashSet::default();
    keys.retain(|key| seen.insert(*key));
    keys
}

/// What the rules of a page have that those before them had not, or the other way around: Blink's RuleSetDiff, for sheets as a whole.
pub struct Difference {
    /// A rule that was there before is gone or has another number.
    pub(crate) moves: bool,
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
        let sheets: Vec<Used> = self.sheets().cloned().collect();
        let (before, behind) = shared(&sheets, old);
        let between = |rules: &Rules| before..rules.count() - behind;
        let mut others = [self, old].into_iter().flat_map(|rules| {
            let own = between(rules);
            rules.sheets().skip(own.start).take(own.len())
        });
        if !others.all(|used| is_by_selectors(&used.sheet)) {
            return None;
        }
        // The rules of the sheets in between, of both.
        let numbers = |rules: &Rules| {
            let own = between(rules);
            rules.first_of(own.start)..rules.first_of(own.end)
        };
        let (new, gone) = (numbers(self), numbers(old));
        // A layer that comes may have the others stand in another order.
        if self.is_layered || old.is_layered {
            let layers = |rules: &Rules, of: Range<u32>| -> Vec<u16> {
                let all = rules.all().map(|(_, placed)| placed.layer);
                all.skip(of.start as usize).take(of.len()).collect()
            };
            if layers(self, 0..new.start) != layers(old, 0..gone.start)
                || layers(self, new.end..self.end()) != layers(old, gone.end..old.end())
            {
                return None;
            }
        }
        let mut subjects = Subjects::default();
        for (rules, between) in [(self, &new), (old, &gone)] {
            let is_in = |part: &&Part| {
                let own = part.rules();
                own.start < between.end && between.start < own.end
            };
            for part in rules.parts.iter().filter(is_in) {
                for (key, run) in &part.set.keys {
                    let run = &part.set.entries[run.start as usize..run.end as usize];
                    let mut run = run.iter().map(|entry| part.rule + entry.rule);
                    if run.any(|rule| between.contains(&rule)) {
                        subjects.put(*key);
                    }
                }
            }
        }
        Some(Difference {
            moves: gone.start < old.end(),
            by: i64::from(new.end) - i64::from(gone.end),
            gone,
            subjects: Arc::new(subjects),
        })
    }

    /// The style rules of the sheets, each with whose it is, on the machine.
    ///
    /// Residual. Not covered: rules in `@scope` and `@starting-style`, and those for a pseudo-element that belongs to another, or is in a
    /// state that no part of a control or a scroll bar is in, which are left out. The next diffs build: a scope's root with its proximity, the
    /// style before the first one, and the styles of pseudo-elements. Absence shows as: a page that styles by `@scope` stands unstyled there,
    /// and `::part(x)::before` shows nothing.
    pub fn new(sheets: &[Used], machine: &Machine) -> Rules {
        Rules::after(&Rules::default(), sheets, machine)
    }

    /// The same where there were others on the machine before.
    pub fn after(old: &Rules, sheets: &[Used], machine: &Machine) -> Rules {
        let sets = rows(sheets, old).into_iter().map(|row| {
            row.old
                .unwrap_or_else(|| Arc::new(RuleSet::new(&sheets[row.sheets], machine)))
        });
        Rules::of(sets)
    }

    /// The rows of sheets that `after` would have, by where each begins.
    pub fn rows_after(old: &Rules, sheets: &[Used]) -> Vec<usize> {
        let rows = rows(sheets, old).into_iter();
        rows.map(|row| row.sheets.start).collect()
    }

    pub fn rows(&self) -> impl Iterator<Item = usize> {
        self.parts.iter().map(|part| part.sheet as usize)
    }

    /// How many rules lie in sets that others had not, for measurements.
    pub fn made_since(&self, old: &Rules) -> usize {
        let is_old = |part: &&Part| old.parts.iter().any(|one| Arc::ptr_eq(&one.set, &part.set));
        let new = self.parts.iter().filter(|part| !is_old(part));
        new.map(|part| part.set.rules.len()).sum()
    }

    fn of(sets: impl Iterator<Item = Arc<RuleSet>>) -> Rules {
        let mut all = Rules::default();
        let mut registered = Registry::default();
        let mut layers = Layers::default();
        for set in sets {
            let sheet = all.count() as u32;
            // The first stands for none, and is the same in all.
            let mut own: Vec<u16> = Vec::with_capacity(set.layers.len());
            for (at, node) in set.layers.iter().enumerate() {
                own.push(match at {
                    0 => 0,
                    _ => layers.put(own[usize::from(node.around)], node.name),
                });
            }
            for state in &set.states {
                if !all.states.contains(state) {
                    all.states.push(*state);
                }
            }
            all.attributes |= set.attributes;
            all.asked_around.extend(&set.asked_around);
            all.asks_host |= set.asks_host;
            all.context.add(&set.context);
            all.names_images |= set.names_images;
            all.moves |= set.moves;
            registered.extend(set.registered.iter().cloned());
            all.counters.own.extend(set.counters.iter().cloned());
            let faces = set.faces.iter().map(|(of, nth)| (sheet + of, *nth));
            all.faces.extend(faces);
            all.parts.push(Part {
                sheet,
                rule: all.end(),
                layers: own,
                set,
            });
        }
        let numbers = layers.numbers();
        for layer in all.parts.iter_mut().flat_map(|part| &mut part.layers) {
            if *layer != NO_LAYER {
                *layer = numbers
                    .get(usize::from(*layer))
                    .copied()
                    .unwrap_or(NO_LAYER);
            }
        }
        all.is_layered = !numbers.is_empty();
        all.registered = Arc::new(registered);
        all
    }

    /// What brought the first sheet that names this image, 0 for none.
    ///
    /// Residual. Not covered: an image that two sheets name, which belongs to the one whose declaration won. The next diff builds: the sheet
    /// beside the address in a computed value. Absence shows as: a `Referer` that is the other sheet's.
    pub fn names(&self, address: &str) -> u32 {
        let all = self.images.get_or_init(|| {
            let mut all = HashMap::default();
            for used in self.sheets() {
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

    pub fn sheets(&self) -> impl Iterator<Item = &Used> {
        self.parts.iter().flat_map(|part| &part.set.sheets)
    }

    /// How many sheets there are.
    fn count(&self) -> usize {
        self.parts.last().map_or(0, |part| part.sheets().end)
    }

    /// How many rules there are.
    fn end(&self) -> u32 {
        self.parts.last().map_or(0, |part| part.rules().end)
    }

    /// The number of the first rule of a sheet or of those behind it.
    fn first_of(&self, sheet: usize) -> u32 {
        let Some(part) = self
            .parts
            .iter()
            .find(|part| part.sheets().contains(&sheet))
        else {
            return self.end();
        };
        let is_before = |rule: &Placed| ((part.sheet + rule.sheet) as usize) < sheet;
        part.rule + part.set.rules.partition_point(is_before) as u32
    }

    /// The set of the sheet, and the sheet's place in it.
    fn part_of(&self, sheet: u32) -> (&Part, usize) {
        let at = self.parts.partition_point(|part| part.sheet <= sheet);
        let part = &self.parts[at - 1];
        (part, (sheet - part.sheet) as usize)
    }

    pub fn sheet(&self, sheet: u32) -> &Used {
        let (part, at) = self.part_of(sheet);
        &part.set.sheets[at]
    }

    fn part_with(&self, rule: u32) -> Option<(&Part, usize)> {
        let at = self.parts.partition_point(|part| part.rule <= rule);
        let part = &self.parts[at.checked_sub(1)?];
        Some((part, (rule - part.rule) as usize))
    }

    /// The rule that has the number, if there are so many.
    pub fn get(&self, rule: u32) -> Option<Placed> {
        let (part, at) = self.part_with(rule)?;
        Some(part.place(part.set.rules.get(at)?))
    }

    /// What tells the rule from all others as long as somebody holds the set: that, its number there and its place in the cascade.
    pub(crate) fn origin(&self, rule: u32) -> (&Arc<RuleSet>, u32, u16) {
        let (part, at) = self.part_with(rule).expect("it was found");
        (&part.set, at as u32, part.layer(&part.set.rules[at]))
    }

    fn all(&self) -> impl Iterator<Item = (&Part, Placed)> {
        let each = |part| move |rule| (part, Part::place(part, rule));
        self.parts
            .iter()
            .flat_map(move |part| part.set.rules.iter().map(each(part)))
    }

    /// Whether some rule stands in `@container`.
    pub fn asks_containers(&self) -> bool {
        let mut parts = self.parts.iter();
        parts.any(|part| !part.set.conditions.is_empty())
    }

    /// The conditions of the `@container` rules around a rule, the innermost first.
    pub(crate) fn conditions(&self, of: Placed) -> impl Iterator<Item = &Queries> {
        let set = &self.part_of(of.sheet).0.set;
        let get = |within: u32| Some(set.conditions[within.checked_sub(1)? as usize]);
        let all = std::iter::successors(get(of.within), move |own| get(own.within));
        all.map(|own| {
            let sheet = &set.sheets[own.sheet as usize].sheet;
            &sheet.containers[own.queries as usize]
        })
    }

    pub(crate) fn asked_around(&self) -> &HashSet<Name, Seeded> {
        &self.asked_around
    }

    /// Whether some selector asks the attribute, whose name is in lower case.
    pub(crate) fn asks(&self, name: Name) -> bool {
        self.parts.iter().any(|part| part.set.asked.contains(&name))
    }

    /// Whom the rules match otherwise once something changed, of each set.
    pub(crate) fn ways(&self) -> impl Iterator<Item = &Invalidation> {
        self.parts.iter().map(|part| &part.set.invalidation)
    }

    /// The last `@keyframes` rule of the name, by its place in its sheet.
    pub(crate) fn keyframes_of(&self, name: Name) -> Option<(&Used, u32)> {
        self.parts.iter().rev().find_map(|part| {
            let (sheet, at) = part.set.keyframes.get(&name)?;
            Some((&part.set.sheets[*sheet as usize], *at))
        })
    }

    /// The selectors of a key, by the place of their set and their numbers there.
    fn run(&self, key: Key) -> impl Iterator<Item = Run> {
        let parts = (0u32..).zip(&self.parts);
        parts.filter_map(move |(part, of)| Some((part, of.set.keys.get(&key)?.clone())))
    }

    /// How many selectors it holds, one for each of its keys.
    pub fn len(&self) -> usize {
        self.parts.iter().map(|part| part.set.entries.len()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Selectors of a set that stand in a row: its place among the sets, and their numbers there.
type Run = (u32, Range<u32>);

/// A rule that matches an element, or a pseudo-element of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Found {
    /// The pseudo-element and its argument, as in `Simple::Element`; none for the element itself.
    pub pseudo: Option<(Element, u32)>,
    /// Those of `pseudo::state` that the pseudo-element has to be in.
    pub states: u16,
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
    /// These selectors ask something else of an element: the place of the set of each, and its number there.
    rest: Vec<(u32, u32)>,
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
    /// The selectors that may match.
    runs: Vec<Run>,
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
        let run = |key: Key| rules.run(key);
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
                let all = (0..).zip(&rules.parts);
                let all = all.map(|(at, part)| (at, 0..part.set.entries.len() as u32));
                self.runs.extend(all);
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
        self.runs.extend(rules.run(Key::Host));
        (self.row, self.is_host) = (Some(Arc::default()), true);
    }

    /// The entry that is next.
    fn next(&mut self) -> Option<(u32, u32)> {
        while let Some((part, run)) = self.runs.last() {
            if run.start < run.end {
                return Some((*part, run.start));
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
            let part = &rules.parts[number.0 as usize];
            let entry = &part.set.entries[number.1 as usize];
            let sheet = part.set.rules[entry.rule as usize].sheet;
            let selectors = &part.set.sheets[sheet as usize].sheet.selectors;
            // The runs of the chain stand behind those of the attributes, and are taken first.
            let of_chain = self.row.is_none() && self.runs.len() > self.first;
            let (mut matches, mut beyond) = (entry.whole && of.html && !open, false);
            if !matches && above.may_have_all(entry.around) {
                let of = Matching {
                    selectors,
                    sheet: part.sheet + sheet,
                    ..of
                };
                if self.asked == Asked::Nothing {
                    self.matcher.ask(entry.complex, entry.part, element, false);
                    self.asked = Asked::Element;
                    self.tried += 1;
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
                rule: part.rule + entry.rule,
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
                Some((_, run)) => run.start += 1,
                None => self.done += 1,
            }
        }
        let chain = chain.filter(|_| self.row.is_none());
        let is_first = chain.is_some();
        if let Some(chain) = chain {
            let mut row = std::mem::take(&mut self.making);
            settle(&mut row.found);
            let row = Arc::new(row);
            let row = memo.found(chain, row);
            self.done = row.rest.len();
            self.row = Some(row);
        }
        let of_row = self.row.as_ref().map_or(0, |row| row.found.len());
        // Those of a row come in their order, and by themselves they are in it.
        if is_first || self.found.len() != of_row {
            settle(&mut self.found);
        }
        debug_assert!(
            self.found.is_sorted_by_key(order),
            "the same rules are found in the same order, whatever was known of the chain",
        );
        Poll::Ready(&self.found)
    }
}

/// The order of what is found.
fn order(found: &Found) -> (Option<(u8, u32)>, u16, u32) {
    let pseudo = found.pseudo;
    let pseudo = pseudo.map(|(element, argument)| (element as u8, argument));
    (pseudo, found.states, found.rule)
}

/// Leaves of each rule that was found by several of its selectors, or by several keys of one, that of the highest specificity.
fn settle(found: &mut Vec<Found>) {
    found.sort_unstable_by_key(|f| (order(f), std::cmp::Reverse(f.specificity)));
    found.dedup_by_key(|f| (f.pseudo, f.states, f.rule));
}
