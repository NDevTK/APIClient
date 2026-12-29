//! Whom the rules of a document match otherwise once something of an element changed, by what they ask of others than their subject. An
//! element whose own facts changed is matched again in any case, so a rule that asks its subject alone stands in none of these sets.

use crate::pseudo::State;
use crate::rule_set::Counts;
use crate::rules::{self, Around, Key};
use crate::selector::{Combinator, Complex, ListId, Selectors, Simple};
use renderer_base::hash::Seeded;
use renderer_content::store::Name;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::{Arc, LazyLock};

/// What one of the elements has that a change may reach.
#[derive(Clone, Default, Debug)]
pub(crate) struct Subjects {
    /// Nothing is known of them, so it is any.
    pub any: bool,
    /// Those that a chain says, and apart the others, for which an element is asked itself.
    pub keys: HashSet<Key, Seeded>,
    pub attributes: Vec<Name>,
    pub states: Vec<State>,
}

/// Those at some depth below where the change was and those anywhere in it.
#[derive(Clone, Debug)]
pub(crate) struct Reach {
    /// By how many levels they are below it, from one on: those that nothing but `>` and siblings stand between.
    pub near: [Arc<Subjects>; NEAR],
    pub deep: Arc<Subjects>,
}

impl Default for Reach {
    fn default() -> Reach {
        // Most facts decide about none at most of these places.
        static NONE: LazyLock<Arc<Subjects>> = LazyLock::new(Arc::default);
        Reach {
            near: std::array::from_fn(|_| NONE.clone()),
            deep: NONE.clone(),
        }
    }
}

/// Those that are further below count as being anywhere in it.
pub(crate) const NEAR: usize = 4;

/// Where the subjects stand that a fact of an element decides about.
#[derive(Clone, Default, Debug)]
pub(crate) struct Ways {
    /// Among its children, and among all that is in it.
    pub below: Reach,
    /// Among the siblings behind it, and in them.
    pub beside: Reach,
}

#[derive(Clone, Default, Debug)]
pub(crate) struct Above {
    /// The element itself, where it is one of these.
    pub itself: Arc<Subjects>,
    pub ways: Ways,
    pub asks: Asks,
    pub names: Names,
}

/// What an element and its ancestors have where any selector goes by this: all of these.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub(crate) struct Names {
    pub own: Vec<Key>,
    pub around: Around,
}

/// Of what a change has to be for the answer of a `:has()` to be another.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub(crate) struct Asks {
    /// Of anything.
    pub any: bool,
    /// Of which children an element has, or of their order.
    pub places: bool,
    /// Of an element that has one of these, before or behind it.
    pub keys: HashSet<Key, Seeded>,
}

impl Asks {
    /// Whether what changed may be of these.
    pub fn meets(&self, changed: &Asks) -> bool {
        let (few, many) = match self.keys.len() < changed.keys.len() {
            true => (&self.keys, &changed.keys),
            false => (&changed.keys, &self.keys),
        };
        self.any
            || changed.any
            || self.places && changed.places
            || few.iter().any(|key| many.contains(key))
    }

    /// What the list of a `:has()` asks. An element that comes to match one of its compounds, or no longer does, has the compound's key.
    fn of(ask: &Ask<'_>, list: ListId) -> Asks {
        let mut asks = Asks::default();
        for one in ask.all.of(list) {
            let parts = ask.all.parts(*one);
            let is_end = |part: &Simple| matches!(part, Simple::Combinator(_));
            for compound in parts.split_inclusive(is_end) {
                let own = compound.iter().filter(|part| !is_end(part));
                if own.clone().all(|part| *part == Simple::Anchor) {
                    continue;
                }
                match own_keys(ask, compound) {
                    Some(keys) => asks.keys.extend(keys),
                    None => asks.any = true,
                }
                let mut open = compound.to_vec();
                while let Some(part) = open.pop() {
                    asks.part(part);
                    let inner = part.list(ask.all).map(|list| ask.all.of(list));
                    let inner = inner.into_iter().flatten();
                    open.extend(inner.flat_map(|one| ask.all.parts(*one)));
                }
            }
        }
        asks
    }

    /// What a part asks by itself, without what is in its list.
    fn part(&mut self, part: Simple) {
        match part {
            Simple::Combinator(Combinator::NextSibling) | Simple::Nth(_) => self.places = true,
            // What is around the element says these.
            Simple::Lang(_) | Simple::Dir(_) | Simple::Host => self.any = true,
            Simple::State(state) => match state {
                State::FirstChild | State::LastChild | State::OnlyChild | State::Empty => {
                    self.places = true;
                }
                State::FirstOfType | State::LastOfType | State::OnlyOfType => self.places = true,
                State::Default | State::Indeterminate | State::Valid | State::Invalid => {
                    self.any = true;
                }
                State::UserValid | State::UserInvalid | State::FocusWithin => self.any = true,
                State::ReadOnly | State::ReadWrite => self.any = true,
                _ => {}
            },
            _ => {}
        }
    }
}

/// Whom the place of an element among its siblings decides about, be it counted from the first of them or, the second of two, from the last.
#[derive(Clone, Default, Debug)]
pub(crate) struct Counted {
    /// Itself.
    pub is_subject: bool,
    pub ways: Ways,
}

/// What a compound says of the element that the one that it is asked of is a child of.
type Parent = Option<Vec<Key>>;

#[derive(Default, Debug)]
pub(crate) struct Invalidation {
    /// By a class, an id or an attribute that the element got or lost, or whose value is another.
    pub facts: HashMap<Key, Ways, Seeded>,
    /// By what an element is or has that is asked for this state, once that is another: as Blink's RuleFeatureSet has a set for each
    /// pseudo-class.
    pub states: HashMap<Key, Vec<(Simple, Ways)>, Seeded>,
    /// The children of an element are others or stand in another order: by what the element has, `Key::Any` where no rule says that, and by what one
    /// of its children has, what `:nth-child()` and the like ask of that one.
    pub counted: HashMap<Key, HashMap<Key, [Counted; 2], Seeded>, Seeded>,
    /// The same for those from the first child on that is another, by `+` and `~`.
    pub behind: Reach,
    /// A subject asks whether it is the first of the children or the last one.
    pub ends: bool,
    /// Something is asked for `:focus-within`.
    pub focus: bool,
    /// By what an element that has the key is through any change of what is in it: `:has()`.
    pub above: HashMap<Key, Vec<Above>, Seeded>,
    /// The same of the siblings before it and before what it is in: a `:has()` that looks beside its element.
    pub before: HashMap<Key, Vec<Above>, Seeded>,
    /// Wherever they are in the document.
    pub anywhere: Arc<Subjects>,
    /// The same by a change of a form or a control, whose states others of the form decide.
    ///
    /// Residual. Not covered: whether the control answers otherwise than before, without which nobody else of its form does. The next diff
    /// builds: the form states beside `Entry::states`, and the controls of a form without a look through its document. Absence shows as: each
    /// letter typed into a field has the whole document walked once.
    pub forms: Arc<Subjects>,
    /// Attributes whose value goes on to what is in the element, which selectors ask by another name.
    pub inherited: Vec<Name>,
}

/// Where the subject of a rule stands, seen from the element that a compound is asked of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum To {
    Itself,
    /// So many levels below it, or none where that is not said.
    Below(Option<usize>),
    /// The same below its parent, behind it.
    Beside(Option<usize>),
}

/// By how many levels the subject is below what the element is among.
fn among(to: To) -> Option<usize> {
    match to {
        To::Itself => Some(1),
        To::Below(levels) => deeper(levels),
        To::Beside(levels) => levels,
    }
}

fn deeper(levels: Option<usize>) -> Option<usize> {
    levels.map(|levels| levels + 1)
}

impl Subjects {
    pub fn is_empty(&self) -> bool {
        let is_known = self.attributes.is_empty() && self.states.is_empty();
        !self.any && self.keys.is_empty() && is_known
    }

    pub fn put(&mut self, key: Key) {
        match key {
            Key::Any => self.any = true,
            // Nothing that is looked through is the host of its own tree.
            Key::Host => {}
            Key::Attribute(name) if self.attributes.contains(&name) => {}
            Key::Attribute(name) => self.attributes.push(name),
            Key::State(state) if self.states.contains(&state) => {}
            Key::State(state) => self.states.push(state),
            Key::Id(_) | Key::Class(_) | Key::Tag(_) => _ = self.keys.insert(key),
        }
    }

    fn add(this: &mut Arc<Subjects>, subject: Option<&[Key]>) {
        let to = Arc::make_mut(this);
        match subject {
            Some(keys) => keys.iter().for_each(|key| to.put(*key)),
            None => to.any = true,
        }
    }
}

impl Reach {
    fn at(&mut self, levels: Option<usize>) -> &mut Arc<Subjects> {
        match levels {
            Some(levels @ 1..=NEAR) => &mut self.near[levels - 1],
            _ => &mut self.deep,
        }
    }
}

impl Ways {
    fn add(&mut self, to: To, subject: Option<&[Key]>) {
        let reach = match to {
            To::Itself => return,
            To::Below(levels) => self.below.at(levels),
            To::Beside(levels) => self.beside.at(levels),
        };
        Subjects::add(reach, subject);
    }
}

/// One rule being looked through.
pub(crate) struct Ask<'a> {
    pub all: &'a Selectors,
    pub counts: &'a Counts,
    /// Its subject has one of these, or none is known.
    pub subject: Option<&'a [Key]>,
}

impl Invalidation {
    /// Takes in what a selector asks from its part `parts.start` on.
    pub fn put(&mut self, ask: &Ask<'_>, parts: Range<u32>) {
        let mut open = vec![(parts, To::Itself, vec![Key::Any], Vec::new(), None)];
        while let Some((parts, mut to, mut keys, mut outer, around)) = open.pop() {
            let parts = &ask.all.parts[parts.start as usize..parts.end as usize];
            let mut done = 0;
            for compound in parts.split_inclusive(|part| matches!(part, Simple::Combinator(_))) {
                keys = own_keys(ask, compound).unwrap_or(keys);
                let parent = parent_of(ask, &parts[done..], &around);
                for part in compound {
                    // What stands around the element of a list stands around that of its own selectors' subjects.
                    let above = || {
                        let mut all = names_above(ask.all, &parts[done..]);
                        all.extend(&outer);
                        all
                    };
                    let names = || Names {
                        own: names(ask.all, compound),
                        around: rules::around(above()),
                    };
                    if let Some(list) = self.part(ask, *part, to, (&keys, &parent, &names)) {
                        let (each, above) = (ask.all.of(list).iter(), above());
                        open.extend(each.map(|one| {
                            let (own, above) = (one.start..one.end, above.clone());
                            (own, to, keys.clone(), above, parent.clone())
                        }));
                    }
                }
                done += compound.len();
                outer.clear();
                to = match compound[compound.len() - 1] {
                    Simple::Combinator(Combinator::Descendant) => To::Below(None),
                    Simple::Combinator(Combinator::Child) => To::Below(match to {
                        To::Itself => Some(1),
                        To::Below(levels) => deeper(levels),
                        To::Beside(levels) => levels,
                    }),
                    Simple::Combinator(Combinator::NextSibling | Combinator::SubsequentSibling) => {
                        Subjects::add(self.behind.at(among(to)), ask.subject);
                        To::Beside(match to {
                            To::Itself => Some(1),
                            To::Below(levels) => deeper(levels),
                            To::Beside(levels) => levels,
                        })
                    }
                    _ => to,
                };
                if !matches!(
                    compound.last(),
                    Some(Simple::Combinator(Combinator::Pseudo))
                ) {
                    keys = vec![Key::Any];
                }
            }
        }
    }

    /// The place of an element among its siblings is asked, counted from the first and from the last or from one of these, where the subject is
    /// from there on.
    fn places(
        &mut self,
        ask: &Ask<'_>,
        to: To,
        (keys, parent): (&[Key], &Parent),
        from: [bool; 2],
    ) {
        for parent in parent.as_deref().unwrap_or(&[Key::Any]) {
            let all = self.counted.entry(*parent).or_default();
            for key in keys {
                let own = all.entry(*key).or_default().iter_mut().zip(from);
                for (own, _) in own.filter(|(_, is_asked)| *is_asked) {
                    own.is_subject |= to == To::Itself;
                    own.ways.add(to, ask.subject);
                }
            }
        }
    }

    /// What one part asks, or the list in it that is asked of the same element.
    fn part(
        &mut self,
        ask: &Ask<'_>,
        part: Simple,
        to: To,
        (keys, parent, names): (&[Key], &Parent, &dyn Fn() -> Names),
    ) -> Option<ListId> {
        let inherited = |this: &mut Invalidation, name: Name| {
            let ways = this.facts.entry(Key::Attribute(name)).or_default();
            ways.add(To::Below(None), ask.subject);
            ways.add(to, ask.subject);
            if !this.inherited.contains(&name) {
                this.inherited.push(name);
            }
        };
        match part {
            Simple::Id(_) | Simple::CasedId(_) | Simple::Class(_) | Simple::CasedClass(_) => {
                self.fact(ask, part, to);
            }
            Simple::Attribute(_) => self.fact(ask, part, to),
            Simple::Is(list) | Simple::Where(list) | Simple::WebkitAny(list) => return Some(list),
            Simple::Not(list) | Simple::Nesting(list) => return Some(list),
            Simple::Has(list) => match looks(ask.all, list) {
                Looks::Within => {
                    let asks = Asks::of(ask, list);
                    above(&mut self.above, ask, to, (keys, asks, names()));
                }
                Looks::Beside => {
                    let asks = Asks::of(ask, list);
                    above(&mut self.before, ask, to, (keys, asks, names()));
                }
                Looks::Around => Subjects::add(&mut self.anywhere, ask.subject),
            },
            Simple::Nth(at) => {
                let nth = &ask.all.nths[at as usize];
                self.places(ask, to, (keys, parent), [!nth.last, nth.last]);
                if nth.of.is_some() {
                    Subjects::add(&mut self.anywhere, ask.subject);
                }
            }
            Simple::Lang(_) => inherited(self, Name::LANG),
            Simple::Dir(_) => inherited(self, Name::DIR),
            Simple::State(state) => match state {
                State::FirstChild | State::LastChild | State::OnlyChild => {
                    self.ends |= to == To::Itself;
                    self.state(ask, part, to, keys);
                }
                State::FirstOfType | State::LastOfType | State::OnlyOfType => {
                    let from = [state != State::LastOfType, state != State::FirstOfType];
                    self.places(ask, to, (keys, parent), from);
                }
                State::Default | State::Indeterminate | State::Valid | State::Invalid => {
                    Subjects::add(&mut self.forms, ask.subject);
                }
                State::UserValid | State::UserInvalid => {
                    Subjects::add(&mut self.forms, ask.subject);
                }
                // It goes up from the element that has the focus, which the change is noted of.
                State::FocusWithin => {
                    self.focus = true;
                    self.state(ask, part, to, keys);
                }
                State::ReadOnly | State::ReadWrite => {
                    inherited(self, Name::CONTENTEDITABLE);
                    self.state(ask, part, to, keys);
                }
                _ => self.state(ask, part, to, keys),
            },
            Simple::Custom(_) => self.state(ask, part, to, keys),
            _ => {}
        }
        None
    }

    fn fact(&mut self, ask: &Ask<'_>, part: Simple, to: To) {
        if to != To::Itself {
            let key = Key::of(ask.all, part).expect("a name is a key");
            self.facts.entry(key).or_default().add(to, ask.subject);
        }
    }

    fn state(&mut self, ask: &Ask<'_>, state: Simple, to: To, keys: &[Key]) {
        // An element that changes is matched again, so what is asked of itself is of no use here but where the change is of another.
        let is_known = to == To::Itself && state != Simple::State(State::FocusWithin);
        for key in keys.iter().filter(|_| !is_known) {
            let all = self.states.entry(*key).or_default();
            let at = all.iter().position(|(of, _)| *of == state);
            let at = at.unwrap_or_else(|| {
                all.push((state, Ways::default()));
                all.len() - 1
            });
            all[at].1.add(to, ask.subject);
        }
    }
}

/// What the parent has of the element that the first of these compounds is asked of, or none where they do not say it. `around`: what is known of
/// that where they end before.
fn parent_of(ask: &Ask<'_>, parts: &[Simple], around: &Parent) -> Parent {
    let mut compounds = parts.split_inclusive(|part| matches!(part, Simple::Combinator(_)));
    while let Some(compound) = compounds.next() {
        match compound.last() {
            Some(Simple::Combinator(Combinator::Child)) => {
                return compounds.next().and_then(|parent| own_keys(ask, parent));
            }
            // A sibling has the same parent.
            Some(Simple::Combinator(Combinator::NextSibling | Combinator::SubsequentSibling)) => {}
            Some(Simple::Combinator(_)) => return None,
            _ => return around.clone(),
        }
    }
    None
}

/// Those that a compound names by itself.
fn names(all: &Selectors, compound: &[Simple]) -> Vec<Key> {
    let own = compound.iter().filter_map(|part| Key::of(all, *part));
    own.filter(|key| !matches!(key, Key::State(_) | Key::Host))
        .collect()
}

/// The names that the ancestors of an element have, of which these are the parts from its own compound on.
fn names_above(all: &Selectors, parts: &[Simple]) -> Vec<Key> {
    let mut names = Vec::new();
    let mut is_above = false;
    for part in parts {
        match part {
            // What is around a sibling is around the element.
            Simple::Combinator(of) => {
                is_above = matches!(of, Combinator::Descendant | Combinator::Child);
            }
            part if is_above => names.extend(Key::of(all, *part)),
            _ => {}
        }
    }
    names
}

/// By a change of what is asked, an element that has one of these keys is another.
fn above(
    all: &mut HashMap<Key, Vec<Above>, Seeded>,
    ask: &Ask<'_>,
    to: To,
    (keys, asks, names): (&[Key], Asks, Names),
) {
    for key in keys {
        let all = all.entry(*key).or_default();
        let is_it = |above: &Above| above.names == names && above.asks == asks;
        let at = all.iter().position(is_it);
        let at = at.unwrap_or_else(|| {
            all.push(Above {
                asks: asks.clone(),
                names: names.clone(),
                ..Above::default()
            });
            all.len() - 1
        });
        if to == To::Itself {
            Subjects::add(&mut all[at].itself, ask.subject);
        } else {
            all[at].ways.add(to, ask.subject);
        }
    }
}

/// Where all stands that the list of a `:has()` asks, seen from its element.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Looks {
    Within,
    /// Among the siblings behind it, or in them.
    Beside,
    /// A list in it that has a combinator may ask what is around the element.
    Around,
}

fn looks(all: &Selectors, list: ListId) -> Looks {
    let is_combined = |list: ListId| {
        let mut parts = all.of(list).iter().flat_map(|one| all.parts(*one));
        parts.any(|part| matches!(part, Simple::Combinator(_)) || part.list(all).is_some())
    };
    let one = |one: &Complex| {
        let parts = all.parts(*one);
        if parts
            .iter()
            .filter_map(|part| part.list(all))
            .any(is_combined)
        {
            return Looks::Around;
        }
        let mut leads = parts.iter().rev();
        match leads.find(|part| matches!(part, Simple::Combinator(_))) {
            Some(Simple::Combinator(Combinator::NextSibling | Combinator::SubsequentSibling)) => {
                Looks::Beside
            }
            Some(Simple::Combinator(Combinator::Pseudo)) => Looks::Around,
            _ => Looks::Within,
        }
    };
    all.of(list).iter().map(one).max().unwrap_or(Looks::Within)
}

/// Of these an element that the compound matches has one, and few others do.
fn own_keys(ask: &Ask<'_>, compound: &[Simple]) -> Option<Vec<Key>> {
    let (all, cost) = (ask.all, |keys: &[Key]| ask.counts.cost(keys));
    let is_said = |key: &Key| !matches!(key, Key::State(_) | Key::Host);
    let of = |part: &Simple| match *part {
        Simple::Is(list) | Simple::Where(list) | Simple::Nesting(list) => {
            let each = all.of(list).iter().map(|one| {
                // The names that its own subject has, and no list in it.
                let own = all.parts(*one).iter();
                let own = own.take_while(|part| !matches!(part, Simple::Combinator(_)));
                let own = own.filter_map(|part| Key::of(all, *part)).filter(is_said);
                own.min_by_key(|key| cost(&[*key]))
            });
            each.collect::<Option<Vec<Key>>>()
                .filter(|all| !all.is_empty())
        }
        part => Key::of(all, part).filter(is_said).map(|key| vec![key]),
    };
    let each = compound.iter().filter_map(of);
    each.min_by_key(|keys| cost(keys))
}
