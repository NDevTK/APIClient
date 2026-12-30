//! The functions of a page that no path called, and a call of each: docs/scheduler-policy.md. What they ask a server for is learned so where
//! nothing brings the page there, or nothing that a path does in time.

use crate::act::{Act, Does, Next, Stands};
use crate::explorer::{Explorer, Here, Waiting};
use crate::filled;
use crate::in_place::{Ground, InPlace, name_of};
use crate::inside::{Asked, Inside};
use crate::queue::{Arm, Queue, To};
use crate::readers::Readers;
use crate::record;
use crate::sources::Source;
use crate::stand::Stand;
use crate::stands;
use crate::tally::{
    AGAIN, ELSEWHERE, HOLDS, IN_PLACE, INSIDE, READS, Stage, Tally, names_at, read_of,
};
use crate::way::{Makes, Way};
use renderer_base::{Text, json};
use renderer_content::code::{Compare, Op};
use renderer_content::tree::FunctionKind;
use renderer_heap::{Ref, Value};
use renderer_js::closures::{Closure, closures};
use renderer_js::inside::values_of;
use renderer_js::interpret;
use renderer_js::object::{Object, ObjectValue};
use renderer_js::operate;
use renderer_js::property::Key;
use renderer_js::spot::{self, ARGUMENTS, SCOPE, Sort, Spot, is_of_code};
use renderer_js::state::OneValue;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_js::unknown::{self, Question, as_unknown};
use renderer_page::source::replied;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

/// A function of the page that nothing in it was seen to call.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Called {
    pub closure: Closure,
    /// Its arguments, as the source that says what they are.
    pub source: Name,
    pub place: Place,
    /// Where it is called in the place of another, the number of that one's code.
    pub instead: Option<u32>,
    /// Where it is called, whether it was called elsewhere first, and whether it threw there.
    pub ground: Ground,
    pub is_again: bool,
    pub threw: bool,
    /// Its name in the object that held it as it was found.
    pub name: Option<Name>,
    /// Where a call in the place of another made it, how far that one was by then.
    pub by: Option<Stage>,
    /// The code of one that nobody made, where that is called and `closure` is any other of its text, and which functions of the page led to
    /// requests by then.
    pub inside: Option<(u32, Rc<Asked>)>,
}

/// Where a function stands: the script, by the number of its first code, and the unit that it begins at.
pub(crate) type Place = (u32, u32);

/// One that waits to be called, and the world that it stands in, by its number.
pub(crate) struct Waits {
    closure: Closure,
    base: usize,
    /// Its name in the object that holds it.
    pub name: Option<Name>,
}

/// What became of a function that nothing in the page called.
pub(crate) enum Of {
    Waits(Waits),
    /// It was called, and asked for nothing yet. Whether the one behind it was looked at since it has this reason.
    Goes {
        arm: Arm,
        why: For,
        has_passed: bool,
    },
    /// It asked for something, and those beside it were looked at.
    Asked,
    /// It is over, or somebody else called it.
    Over,
}

/// A path that stood, from which others go on with a call each.
pub(crate) struct Base {
    pub stand: Stand,
    /// Where a call in the place of another gave it, how far that one was by then.
    pub by: Option<Stage>,
    /// When that is: see `Explorer::moment`.
    pub at: u32,
}

/// What a function was called for.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum For {
    /// One of those that lie as far from each other as they can.
    Itself,
    /// It names an address, or a part of one, in a text of its own: see [`those_that_name`].
    ///
    /// It was found at the moment of this number, or on the path of a call: see [`Uncalled::moments`].
    Names(usize),
    /// One that it makes does.
    Holds,
    /// It threw when it was called by itself, and is called in the place of another that has its name.
    InPlace,
    /// The same, of another that has not.
    Elsewhere,
    /// It asked for nothing, and is called at another moment.
    Again,
    /// The same of one that names an address, at the moment of this number.
    NamesAgain(usize),
    /// Nobody made it, and it calls one that sent what it was given: see `inside.rs`.
    Inside,
    /// It reads what one reads that led to a request, by the kind that says what: see `readers.rs`.
    Reads(usize),
    /// It stands behind, or before, one whose call led to a request, with so many between them that led to none.
    Beside { misses: u32, is_behind: bool },
}

/// All that wait to be called, and which is next.
#[derive(Default)]
pub(crate) struct Uncalled {
    pub bases: Vec<Base>,
    /// The number of that of the visit as it stood last, and of one where it stood before that and functions were found.
    last: Option<usize>,
    /// The visit stood there, and was not looked through so soon behind the last time: see [`Explorer::walks_late`].
    is_owed: bool,
    /// The visit was over with functions that it was not looked through for, and that is not owed either.
    is_missed: bool,
    /// The visit's own objects say what the page has under a name: see [`Explorer::sees_state`].
    has_visits_state: bool,
    before: Option<(usize, usize)>,
    pub all: BTreeMap<Place, Of>,
    /// Each by a number that is the less the farther it is from all with a less one: its own among the functions of its script with the bits
    /// turned round, whatever others wait or were found with it.
    spread: BTreeSet<(u32, Place)>,
    /// The same, of those that name an address.
    names: BTreeMap<usize, BTreeSet<(u32, Place)>>,
    /// The moment of each.
    found_at: HashMap<Place, usize>,
    /// How many moments of the page there are, each with a number behind [`MADE`]. What is found on the path of a call has 0.
    moments: usize,
    /// The same, of those in which a function does.
    holds: BTreeSet<(u32, Place)>,
    /// Where each of these begins, by the script, and whether it names one itself.
    pub naming: HashMap<u32, HashMap<u32, bool>>,
    pub in_place: InPlace,
    pub inside: Inside,
    pub readers: Readers,
    /// Where one that led to a request has another beside it: how many led to none on the way there.
    beside: BTreeSet<(u32, Place, bool)>,
}

impl For {
    fn is_nearer(self, than: For) -> bool {
        match (self, than) {
            (For::Beside { misses, .. }, For::Beside { misses: other, .. }) => misses < other,
            (one, other) => one > other,
        }
    }

    /// Whether it was called elsewhere first.
    fn is_again(self) -> bool {
        use For::{Again, Elsewhere, InPlace, NamesAgain};
        matches!(self, InPlace | Elsewhere | Again | NamesAgain(_))
    }

    /// For itself, beside one that led to a request, near it or farther, or for the address that it names.
    fn kind(self) -> usize {
        match self {
            For::Itself => 0,
            For::Beside {
                misses: 0..NEAR, ..
            } => 1,
            For::Beside { .. } => 2,
            For::Names(moment) => names_at(moment, false),
            For::NamesAgain(moment) => names_at(moment, true),
            For::Holds => HOLDS,
            For::InPlace => IN_PLACE,
            For::Elsewhere => ELSEWHERE,
            For::Again => AGAIN,
            For::Inside => INSIDE,
            For::Reads(kind) => kind,
        }
    }
}

/// What the language asks of any object, or finds above it: no member of what somebody gives a function as data.
const METHODS: [&str; 9] = [
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "then",
    "toJSON",
    "toLocaleString",
    "toString",
    "valueOf",
];

/// How many units of the work of others lie between two walks through a world, for each record that the first of them came to:
/// docs/scheduler-policy.md.
const WALK: u64 = 4;

impl Uncalled {
    /// The next: of one that is far from all that were called, and of one beside a function that led to a request, that of which more is said.
    fn next(&mut self, tally: &Tally) -> Option<(For, Place)> {
        let waits = |place: &Place| matches!(self.all[place], Of::Waits(_));
        while self
            .beside
            .first()
            .is_some_and(|(_, place, _)| !waits(place))
        {
            self.beside.pop_first();
        }
        for all in [&mut self.spread, &mut self.holds]
            .into_iter()
            .chain(self.names.values_mut())
        {
            while all.first().is_some_and(|(_, place)| !waits(place)) {
                all.pop_first();
            }
        }
        let beside = self.beside.first().copied();
        let beside =
            beside.map(|(misses, place, is_behind)| (For::Beside { misses, is_behind }, place));
        let itself = self.spread.first().map(|(_, place)| (For::Itself, *place));
        self.names.retain(|_, all| !all.is_empty());
        let names = self.names.iter();
        let names =
            names.map(|(moment, all)| (For::Names(*moment), all.first().expect("one is left").1));
        let holds = self.holds.first().map(|(_, place)| (For::Holds, *place));
        let elsewhere = self.in_place.next();
        let inside = self.inside.next().map(|place| (For::Inside, place));
        let waits = |place: &Place| matches!(self.all[place], Of::Waits(_));
        let reads = self.readers.next(waits, tally);
        let reads = reads.map(|(kind, place)| (For::Reads(kind), place));
        let valued = |(why, place)| {
            let stage = Stage::of(self.kind(why, place), false, 0);
            (tally.value(stage), (why, place))
        };
        let all = itself
            .into_iter()
            .chain(names)
            .chain(holds)
            .chain(beside)
            .chain(elsewhere)
            .chain(inside)
            .chain(reads);
        let best = all.map(valued).max_by(|(a, _), (b, _)| a.total_cmp(b));
        best.map(|(_, next)| next)
    }

    /// What is counted of its calls: those of one that names an address by themselves, whatever they are made for.
    pub fn kind(&self, why: For, place: Place) -> usize {
        match is_naming(&self.naming, place) {
            _ if why.is_again() || matches!(why, For::Inside | For::Reads(_)) => why.kind(),
            Some(true) => names_at(self.found_at[&place], false),
            Some(false) => HOLDS,
            None => why.kind(),
        }
    }

    /// The kinds that its call is one of beside that, and which of all says how it goes on: the one of which most is expected.
    pub fn kinds_of_call(&self, why: For, place: Place, tally: &Tally) -> (usize, Rc<[usize]>) {
        let kind = self.kind(why, place);
        let value = |kind: &usize| tally.value(Stage::of(*kind, false, 1));
        let all = self.readers.ways(place).chain([kind]);
        let best = all.max_by(|a, b| value(a).total_cmp(&value(b)));
        let any = read_of(kind).map(|_| READS + kind % 2);
        let also = self.readers.kinds(place).chain([kind]).chain(any);
        (
            best.expect("there is one"),
            BTreeSet::from_iter(also).into_iter().collect(),
        )
    }

    /// Looks at the one next to the place in its script, with so many between it and one that led to a request: it is to be called, or it goes on
    /// for another reason than before.
    fn looks_beside(&mut self, queue: &mut Queue, from: Place, misses: u32, is_behind: bool) {
        let ((script, mut at), mut misses) = (from, misses);
        while misses < FAR {
            let next = match is_behind {
                true => self
                    .all
                    .range_mut((script, at + 1)..=(script, u32::MAX))
                    .next(),
                false => self.all.range_mut((script, 0)..(script, at)).next_back(),
            };
            let reason = For::Beside { misses, is_behind };
            match next {
                Some((place, Of::Over)) => (at, misses) = (place.1, misses + 1),
                Some((place, Of::Waits(_))) => {
                    self.beside.insert((misses, *place, is_behind));
                    return;
                }
                Some((
                    place,
                    Of::Goes {
                        arm,
                        why,
                        has_passed,
                    },
                )) if reason.is_nearer(*why) => {
                    let is_reader = matches!(why, For::Reads(_));
                    (*why, *has_passed) = (reason, false);
                    if is_naming(&self.naming, *place).is_none() && !is_reader {
                        queue.is_of_kind(*arm, reason.kind());
                    }
                    return;
                }
                Some((_, Of::Goes { .. } | Of::Asked)) | None => return,
            }
        }
    }
}

pub(crate) fn is_naming(
    all: &HashMap<u32, HashMap<u32, bool>>,
    (script, from): Place,
) -> Option<bool> {
    all.get(&script)?.get(&from).copied()
}

/// The moment of the functions that a call in the place of another made.
pub(crate) const MADE: usize = 1;

/// How many functions that asked for nothing lie at the most between one that did and one that is called for that, and between those that are
/// near.
///
/// Placeholders: the methods of a class that a generator wrote stand side by side, and those that somebody wrote among others.
const FAR: u32 = 16;
const NEAR: u32 = 2;

/// The functions of a script that have a string, or a part of a template, in their own code that is an address or a part of one: units without a
/// space, with a letter behind a `/` that begins it or is behind a name. The name of a file is none. Each by the unit that it begins at, and
/// those that they are in, which do not name one themselves.
///
/// The text is not read as a script here: what is taken for one and is none costs a function its place in an order.
///
/// `functions`: where each begins and ends.
fn those_that_name(text: &Text, functions: impl Iterator<Item = (u32, u32)>) -> HashMap<u32, bool> {
    let functions = functions.map(|(from, to)| (from, Reverse(to)));
    let mut functions: Vec<_> = functions.collect();
    functions.sort_unstable();
    let mut functions = functions.into_iter().peekable();
    let mut inside: Vec<(u32, u32)> = Vec::new();
    let mut found = HashMap::new();
    // Of the text that a quote began: whether it has such a `/`, whether a dot is behind the last, and the unit before.
    let mut part: Option<(bool, bool, u8)> = None;
    for (at, unit) in (0..).zip(text.units()) {
        inside.truncate(inside.iter().rposition(|of| of.1 > at).map_or(0, |i| i + 1));
        while let Some((from, Reverse(to))) = functions.next_if(|of| of.0 <= at) {
            inside.push((from, to));
        }
        let unit = u8::try_from(unit).unwrap_or(b'_');
        part = match (unit, part) {
            (b'"' | b'\'' | b'`' | b'$', Some((true, false, _))) => {
                for (from, _) in &inside {
                    found.entry(*from).or_insert(false);
                }
                found.extend(inside.last().map(|of| (of.0, true)));
                (unit != b'$').then_some((false, false, 0))
            }
            (b'"' | b'\'' | b'`' | b'}', _) => Some((false, false, 0)),
            (b'$' | b'<' | b'>' | b'\\' | b'(' | b')' | b'{', _) => None,
            (_, Some(_)) if unit.is_ascii_whitespace() => None,
            (b'/', Some((is_one, _, before))) => Some((
                is_one,
                false,
                if before == 0 || before.is_ascii_alphanumeric() {
                    b'/'
                } else {
                    b':'
                },
            )),
            (_, Some((is_one, has_dot, before))) => Some((
                is_one || before == b'/' && unit.is_ascii_alphabetic(),
                has_dot || unit == b'.',
                unit,
            )),
            (_, None) => None,
        };
    }
    found
}

impl Called {
    /// What a path with this call is there for.
    pub fn to(&self) -> To {
        match self.instead {
            None if self.inside.is_some() => To::Inside(self.code()),
            None if self.is_again => To::Again(self.closure.code, self.ground),
            None => To::Call(self.closure.code),
            Some(other) => To::InPlace(self.closure.code, other),
        }
    }

    /// The function that is called.
    pub fn code(&self) -> u32 {
        self.inside.as_ref().map_or(self.closure.code, |of| of.0)
    }

    /// The same, for a person.
    pub fn words(&self, store: &Store) -> String {
        let source = store.text(self.source).to_string();
        let own = [ARGUMENTS, SCOPE].into_iter();
        let mut own = own.filter_map(|begins| source.strip_prefix(begins));
        own.next().expect("the source of a call").to_owned()
    }
}

impl Explorer<'_> {
    /// The page stands on this path. What it can reach by now that no path called, and that no other world was seen to have, waits to be called
    /// from here.
    pub(crate) fn finds_uncalled(&mut self, here: &mut Here, stands: Stands) {
        let is_loaded = stands == Stands::Over || self.pages.is_loaded(&self.world);
        let is_inside = here.way.called().is_some_and(|of| of.inside.is_some());
        if !self.calls_uncalled || here.way.makes.is_empty() || !is_loaded || is_inside {
            return;
        }
        if here.is_visits() {
            let of = self.base(here);
            let bases = &mut self.uncalled.bases;
            let is_first = self.uncalled.last.is_none();
            let last = *self.uncalled.last.get_or_insert(bases.len());
            match bases.get_mut(last) {
                Some(last) => *last = of,
                None => bases.push(of),
            }
            let uncalled = &mut self.uncalled;
            if is_first {
                uncalled.moments += 1;
                let moment = MADE + uncalled.moments;
                uncalled.in_place.stands(Ground::Moment(last), moment);
            }
            if let Some((before, moment)) = uncalled.before.take() {
                uncalled.in_place.stands(Ground::Moment(before), moment);
            }
        }
        // What came of a call is there on its own path alone, and no more than the call made is to be looked through.
        let from = here.way.called().map_or(0, |_| here.way.placed);
        if from == 0 && self.worked < self.walks_at {
            self.uncalled.is_owed |= here.is_visits();
            return;
        }
        // What a worker does goes on beside a call, whatever the page itself has set aside.
        if stands == Stands::Between && self.pages.has_workers(&mut self.world) {
            return;
        }
        self.uncalled.is_owed &= !here.is_visits();
        let makes = std::mem::take(&mut here.way.makes);
        // Its first scripts are there, and there is more to do than what they go on with.
        self.has_stood |= here.is_visits();
        self.tells_attacked();
        // Many paths part from one that calls a function, as at each round of a loop, and what each has behind the call is as long as that one was.
        if from > 0 && !makes.iter().any(|code| self.is_unknown(code)) {
            return;
        }
        let before = here.way.before.clone();
        // Another path of the page's own is as good until the visit comes there.
        self.uncalled.has_visits_state |= here.is_visits();
        let is_wanted = |code: u32| self.is_unknown(code);
        let sees = here.is_visits() || from == 0 && !self.uncalled.has_visits_state;
        let mut state = sees.then(|| OneValue::new(self.store, &self.world.mem));
        let also = &mut |r, object: &Object| {
            if let Some(state) = &mut state {
                state.sees(r, object);
            }
        };
        let (found, looked) =
            closures(&self.world, from, before.borrow().as_ref(), is_wanted, also);
        if let Some(state) = state {
            let state = state.ends().collect();
            self.sees_state(state);
        }
        self.looked += looked as u64;
        // What one of a call made it paid for itself.
        match from {
            0 => self.walks_at = self.worked + looked as u64 * WALK,
            _ => self.walked += looked as u64,
        }
        if found.is_empty() {
            return;
        }
        let base = self.uncalled.bases.len();
        let of = self.base(here);
        self.uncalled.bases.push(of);
        let is_own = here.way.called().is_none();
        self.uncalled.moments += usize::from(is_own);
        let moment = if is_own {
            MADE + self.uncalled.moments
        } else {
            0
        };
        if here.is_visits() {
            self.uncalled.before = Some((base, moment));
        } else if is_own {
            let ground = Ground::Moment(base);
            self.uncalled.in_place.stands(ground, moment);
        }
        self.wait_to_be_called(found, base, moment);
    }

    /// The visit is over, and was looked through or will be.
    pub(crate) fn sees_end(&mut self, here: &Here) {
        let is_open = self.calls_uncalled && !here.way.makes.is_empty();
        self.uncalled.is_missed = is_open && !self.uncalled.is_owed;
    }

    /// Whether functions of a page that is over were seen by nobody.
    pub(crate) fn misses(&self) -> bool {
        self.uncalled.is_missed || self.uncalled.is_owed
    }

    /// What the page's own objects have is an example for what nobody gave: see [`OneValue`].
    fn sees_state(&mut self, all: Vec<(Name, Value, u32)>) {
        let (store, mem) = (self.store, &self.world.mem);
        // What a file of the app says under a name is one of all that may stand there, and no value of this page: its numbers for errors, its words for a
        // sort. What a server said, be it in a script of the page's markup, is.
        let of = |(name, v, _): (Name, Value, u32)| {
            let (kind, text, is_of_app) = match operate::kind(v) {
                operate::Kind::Text(v) => {
                    let text = text::whole(store, mem, v);
                    let is_literal = store.is_literal(&text);
                    let text = text.to_string();
                    // Where its servers are is no word of many.
                    let is_of_app = is_literal && !filled::is_address(&text);
                    (record::Kind::Text, text, is_of_app)
                }
                operate::Kind::Number(v) => {
                    (record::Kind::Number, renderer_js::number::text(v), true)
                }
                // One of the two is as good as the other.
                operate::Kind::Boolean(_) => return None,
                _ => unreachable!("it is one of these"),
            };
            let is_told = !is_of_app || store.is_inline(&text);
            let name = store.text(name).to_string();
            // Nor is a number one, but for that of a thing.
            let is_one = kind == record::Kind::Text || stands::identifies(&name).is_some();
            (is_told && is_one).then_some((name, (kind, text)))
        };
        let better = self.examples.sees(all.into_iter().filter_map(of).collect());
        self.is_better(better);
    }

    /// Looks the visit through as it stood last, where that was put off for the work of others and there is none. Whether anything is to be called now.
    ///
    /// Residual. Not covered: a visit whose world went there for want of memory. The next diff builds: the way back to it, as a path has one. Absence
    /// shows as: a page of which nothing is called, whose memory others took as it came to rest.
    pub(crate) fn walks_late(&mut self) -> bool {
        let last = self.uncalled.last;
        self.uncalled.is_missed &= !self.uncalled.is_owed;
        let Some(last) = last.filter(|_| std::mem::take(&mut self.uncalled.is_owed)) else {
            return false;
        };
        let Some(root) = self.uncalled.bases[last].stand.root.take() else {
            return false;
        };
        let mine = self.world.switch(root);
        self.has_stood = true;
        let is_wanted = |code: u32| self.is_unknown(code);
        let mut state = OneValue::new(self.store, &self.world.mem);
        let also = &mut |r, object: &Object| state.sees(r, object);
        let (found, looked) = closures(&self.world, 0, None, is_wanted, also);
        let state = state.ends().collect();
        self.sees_state(state);
        self.looked += looked as u64;
        let has_found = !found.is_empty();
        if has_found {
            self.uncalled.moments += 1;
            self.wait_to_be_called(found, last, MADE + self.uncalled.moments);
        }
        let root = self.world.switch(mine);
        self.uncalled.bases[last].stand.root = Some(root);
        has_found
    }

    /// Whether nothing called the function yet, and nobody waits to. The code of a script, a module or the fields of a class is none that a page calls.
    pub(crate) fn is_unknown(&self, code: u32) -> bool {
        let is_function = || {
            let (source, number) = self.store.source_of(code);
            use FunctionKind::{Eval, Fields, Module, Script, Statics};
            let kind = source.tree.functions[number as usize].kind;
            !matches!(kind, Script | Module | Eval | Fields | Statics)
        };
        !self.is_called(code) && !self.known.contains(&code) && is_function()
    }

    /// The path ran on, and these are functions that it made.
    pub(crate) fn has_made(&mut self, here: &mut Here) {
        let made = std::mem::take(self.pages.interpreter.made.get_mut());
        for code in made {
            match self.is_unknown(code) {
                true => here.way.makes.push(code),
                false => drop(self.pages.interpreter.known.insert(code, ())),
            }
        }
    }

    /// These were found in the world of this base.
    pub(crate) fn wait_to_be_called(&mut self, found: Vec<Closure>, base: usize, moment: usize) {
        self.reads_callers(&found, base);
        let mut has_futile = false;
        let mut places: Vec<(Place, u32)> = Vec::new();
        let mut read = Vec::new();
        for closure in found {
            self.known.insert(closure.code);
            let (source, number) = self.store.source_of(closure.code);
            let from = source.tree.functions[number as usize].from;
            let place = (source.first_code, from);
            places.push((place, number));
            let names = self.uncalled.readers.names(source);
            let names = &names[number as usize];
            let values = [0, 1].map(|how| {
                let names = values_of(self.store, &self.world.mem, closure.function, names.of(how));
                let object = (how == 0).then_some(closure.this);
                let all = names.into_iter().chain(object);
                all.filter(|v| v.as_object().is_some()).collect()
            });
            read.push((place, number.reverse_bits(), values));
            let name = name_of(self.store, &self.world.mem, &closure);
            let waits = Waits {
                closure,
                base,
                name,
            };
            has_futile |= self.uncalled.in_place.is_futile(name);
            self.uncalled.all.insert(place, Of::Waits(waits));
        }
        for (place, number) in places {
            let (source, _) = self.store.source_of(place.0);
            let naming = self.uncalled.naming.entry(place.0);
            naming.or_insert_with(|| {
                let functions = source.tree.functions.iter();
                those_that_name(&source.text, functions.map(|of| (of.from, of.to)))
            });
            let all = match is_naming(&self.uncalled.naming, place) {
                Some(true) => {
                    self.uncalled.found_at.insert(place, moment);
                    self.uncalled.names.entry(moment).or_default()
                }
                Some(false) => &mut self.uncalled.holds,
                None => &mut self.uncalled.spread,
            };
            all.insert((number.reverse_bits(), place));
        }
        for (place, spread, values) in read {
            let tally = &self.queue.tally;
            self.uncalled.readers.waits(place, spread, values, tally);
        }
        if has_futile {
            self.leaves_out();
        }
        self.waits_to_call();
    }

    /// The path as it stands here, for others to go on from.
    pub(crate) fn base(&mut self, here: &Here) -> Base {
        let mut way = here.way.clone();
        way.printed = self.pages.interpreter.printed.clone();
        let other = self.world.fork();
        let mine = self.world.switch(other);
        self.pages.waits_again(&mut self.world);
        let other = self.world.switch(mine);
        Base {
            at: self.moment(here),
            by: None,
            stand: Stand::at(other, way),
        }
    }

    /// The path as it stands there, for another to go on from, and when that is. `None` where the function is not there.
    pub(crate) fn there(&mut self, base: &mut Base, closure: &Closure) -> Option<(Stand, u32)> {
        let is_in = base.stand.root.take().is_none_or(|root| {
            self.enter(root);
            let is_in = closure.is_in(&self.world.mem);
            base.stand.root = Some(self.leave());
            is_in
        });
        is_in.then(|| (self.beside(&mut base.stand), base.at))
    }

    pub(crate) fn waits_to_call(&mut self) {
        let next = self.uncalled.next(&self.queue.tally);
        let kind = next.map(|(why, place)| self.uncalled.kind(why, place));
        self.queue.is_to_call(kind);
    }

    /// Another path goes on from where the next of them stands with a call of it, which it has at once.
    pub(crate) fn calls_next(&mut self) -> Option<Box<Waiting>> {
        let (why, place, waits) = loop {
            let Some((why, place)) = self.uncalled.next(&self.queue.tally) else {
                self.waits_to_call();
                return None;
            };
            match why {
                For::Inside => match self.calls_inside(place) {
                    None => continue,
                    path => return path,
                },
                _ if !why.is_again() => {}
                _ => match self.calls_on(why) {
                    None => continue,
                    path => return path,
                },
            }
            let of = self.uncalled.all.insert(place, Of::Over);
            let Some(Of::Waits(waits)) = of else {
                unreachable!("it waits to be called");
            };
            // Another path may have called it meanwhile.
            if !self.is_called(waits.closure.code) {
                self.uncalled.inside.alone.remove(&waits.closure.code);
                break (why, place, waits);
            }
            if let For::Beside { misses, is_behind } = why {
                let queue = &mut self.queue;
                self.uncalled
                    .looks_beside(queue, place, misses + 1, is_behind);
            }
        };
        let mut bases = std::mem::take(&mut self.uncalled.bases);
        let stand = self.beside(&mut bases[waits.base].stand);
        let at = bases[waits.base].at;
        self.uncalled.bases = bases;
        let called = self.called(place, waits, false);
        self.uncalled.in_place.calls(called.ground);
        Some(self.goes_with(stand, at, called, why))
    }

    /// A call of one that waits, by itself where it was found. `threw`: that is known without it.
    pub(crate) fn called(&self, place: Place, waits: Waits, threw: bool) -> Called {
        let Waits {
            closure,
            base,
            name,
        } = waits;
        Called {
            source: self.source_of(ARGUMENTS, closure.code),
            inside: None,
            closure,
            place,
            instead: None,
            ground: Ground::Moment(base),
            is_again: false,
            threw,
            name,
            by: self.uncalled.bases[base].by,
        }
    }

    /// The path rests, or is at its end. Where its call asked for nothing in its first turn beside one that did, the next one is looked at too.
    pub(crate) fn looks_past(&mut self, here: &Here, is_over: bool) {
        let Some(place) = here.way.called().map(|called| called.place) else {
            return;
        };
        let of = self.uncalled.all.get_mut(&place);
        let Some(Of::Goes {
            arm,
            why,
            has_passed,
        }) = of
        else {
            return;
        };
        let (arm, why, had_passed) = (*arm, *why, std::mem::replace(has_passed, true));
        if !had_passed {
            self.wants_place(here, is_over);
        }
        if is_over && !self.queue.has_call(arm) {
            self.uncalled.all.insert(place, Of::Over);
        }
        if let (For::Beside { misses, is_behind }, false) = (why, had_passed) {
            let queue = &mut self.queue;
            self.uncalled
                .looks_beside(queue, place, misses + 1, is_behind);
        }
        self.waits_to_call();
    }

    /// The path came to a request. Where it has a call of which no path did, that is what the function is there for.
    /// `is_new`: no path had asked for that.
    pub(crate) fn has_asked(&mut self, here: &Here, is_new: bool) {
        let Some(place) = here.way.called().map(|called| called.place) else {
            return;
        };
        if matches!(self.uncalled.all.insert(place, Of::Asked), Some(Of::Asked)) {
            return;
        }
        let called = here.way.called().expect("just seen");
        if let Some((code, _)) = &called.inside {
            self.uncalled.inside.alone.remove(code);
            let arm = self.queue.arm(called.to());
            self.queue.has_asked(arm, is_new);
            return self.waits_to_call();
        }
        // Without that one it would not be there.
        if let Some(stage) = called.by.filter(|_| is_new) {
            self.queue.tally.counts_request(stage);
        }
        self.uncalled.in_place.has_asked(called);
        self.uncalled.readers.has_asked(place);
        let to = called.to();
        let arm = self.queue.arm(to);
        self.queue.has_asked(arm, is_new);
        for is_behind in [false, true] {
            self.uncalled
                .looks_beside(&mut self.queue, place, 0, is_behind);
        }
        self.waits_to_call();
    }

    /// What the source of its arguments is called, or of what is around it too.
    pub(crate) fn source_of(&self, begins: &str, code: u32) -> Name {
        let (source, number) = self.store.source_of(code);
        let function = &source.tree.functions[number as usize];
        let (line, column) = source.position(function.from);
        let name = self.store.text(function.name).to_string();
        let name = if name.is_empty() { "a function" } else { &name };
        let script = self.store.source_number(code);
        let of = format!("{begins}{name} at {line}:{column} of script {script}");
        self.store.name(&of)
    }

    /// Of a path of such a call where nothing is left that came of it but answers to its requests, whether one of those may come. None of any
    /// other path, and where the function did not ask yet for what it is there for.
    pub(crate) fn is_behind_call(&mut self, here: &mut Here) -> Option<bool> {
        let is_done = here.way.called().is_some() && here.way.due.is_empty();
        let has_taken = (here.way.acts.last()).is_some_and(|act| matches!(act.does, Does::TakesUp));
        if !is_done
            || has_taken
            || here.is_made_again()
            || !self.pages.is_behind_call(&mut self.world)
        {
            return None;
        }
        let has_more = self.next_answer(here).is_some() || self.awaits_of(&here.way.requests);
        Some(has_more)
    }

    /// Where nothing is left that came of the call, and it owes a result and asked for nothing yet, it may wait for what the page was about to do
    /// before: the page goes on with that, once.
    ///
    /// Residual: one that asked for something and then waits for that ends there. The next diff goes on with such a path where its promise waits
    /// for no request of its own. Absence shows as: a function whose second request stands behind a promise of the page's is named with the first.
    pub(crate) fn takes_up(&mut self, here: &mut Here) -> bool {
        if !self.is_to_ask(here)
            || self.is_behind_call(here) != Some(false)
            || !self.pages.owes_result(&mut self.world)
        {
            return false;
        }
        let at = self.moment(here);
        let does = Does::TakesUp;
        here.way.due.push(Act { at, does });
        matches!(self.acts(here, true), Next::Done)
    }

    /// Whether the property that the path is to read is read off a list: it is called, as the instruction before a call has the object right behind
    /// where the function goes, or it is the length or an element.
    fn is_as_of_a_list(&self) -> bool {
        let at = interpret::asks_at(&self.world.mem, &self.world.stack);
        let op = at.map(|(code, at)| (self.store.code(code), at as usize));
        match op.map(|(code, at)| (code, code.ops[at])) {
            Some((code, Op::GetProperty { to, object, site })) => {
                object == to + 1 || code.sites[site as usize].name == Name::LENGTH
            }
            _ => true,
        }
    }

    /// The answer for an argument of such a call, or a member of one, of which nothing is known: that it is there. Whoever calls the function gives it
    /// what it takes, and a request has all its parts then. A reply that is made up for the visitor who was here before is as full: they have
    /// something, and a list of theirs one element. What the page looks for among texts of its own is the first of them: a list of all that is good
    /// for it is what a page writes down, and an app has one of the roles that it shows itself to.
    pub(crate) fn is_given(&self, here: &Here, question: Question) -> Option<bool> {
        let (store, mem, way) = (self.store, &self.world.mem, &here.way);
        let is_full = |source: Name| {
            let name = store.text(source).to_string();
            is_of_code(&name) || way.is_kept && replied(&name).is_some()
        };
        let is_open = |v: Value| {
            let spot = spot::of(mem, v);
            // A list has one element, an object no member more than the page asks for and no function, and none is inside of another of its name.
            let is_more = |spot: &Ref<Spot>| {
                let key = mem.get(*spot).key;
                let mut above = mem.get(*spot).above.some();
                let is_inside = std::iter::from_fn(|| {
                    let of = mem.get(above?);
                    above = of.above.some();
                    Some(of.key == key)
                });
                let is_method = |name: Name| METHODS.contains(&&store.text(name).to_string()[..]);
                as_unknown(key).is_some()
                    || matches!(Key::from_kept(key), Key::Name(name) if is_method(name))
                    || matches!(Key::from_kept(key), Key::Index(1..))
                    || is_inside.into_iter().any(|is| is)
            };
            let spot = spot.filter(|spot| !is_more(spot) && !self.is_probed(*spot));
            let Some((whole, pointer)) = spot.map(|spot| Spot::place(store, mem, spot)) else {
                return false;
            };
            let source = as_unknown(whole).and_then(|of| mem.get(of).source());
            let source = source.filter(|of| is_full(*of));
            // One that was put there, as the path of the other answer has it, is asked for itself.
            let is_there = |of: &Source| {
                let held: Vec<u16> = of.held.units().collect();
                json::at(&held, &pointer).is_some()
            };
            let is_open = |of: &Source| of.is_made && !is_there(of);
            let lacks = |source: Name| {
                let member = store.name(&format!("{} {pointer}", store.text(source)));
                way.lacks.get(member.0).is_some()
            };
            source.is_some_and(|source| {
                way.source(source).is_none_or(is_open) && !(way.is_kept && lacks(source))
            })
        };
        let is_none = |v| matches!(v, Value::UNDEFINED | Value::NULL);
        let is_text = |v: Value| {
            let is_it = text::is_text(v) && as_unknown(v).is_none();
            is_it && !METHODS.contains(&&text::whole(store, mem, v).to_string()[..])
        };
        let is_looked_for = || interpret::is_asked_inside(mem, &self.world.stack);
        let (question, negated) = unknown::behind(store, mem, question);
        let answer = match question {
            Question::Compare(Compare::StrictEqual, a, b)
                if (is_open(a) && is_text(b) || is_text(a) && is_open(b)) && is_looked_for() =>
            {
                true
            }
            Question::Truth(v) if is_open(v) => true,
            // What the page reads of it and calls is a list's, and what it reads alone may be a member that is called as one of these.
            Question::Is(v, Sort::List) if is_open(v) => self.is_as_of_a_list(),
            // It is what it is taken for first.
            Question::Is(v, sort) if is_open(v) && sort != Sort::Nothing => true,
            Question::Nullish(v) | Question::Is(v, Sort::Nothing) if is_open(v) => false,
            Question::Compare(compare, a, b)
                if is_open(a) && is_none(b) || is_none(a) && is_open(b) =>
            {
                matches!(compare, Compare::NotEqual | Compare::StrictNotEqual)
            }
            _ => return None,
        };
        Some(answer != negated)
    }

    /// Whether the page asks any value for this member: what it reads there says nothing of what a reply holds.
    fn is_probed(&self, spot: Ref<Spot>) -> bool {
        let Key::Name(name) = Key::from_kept(self.world.mem.get(spot).key) else {
            return false;
        };
        let interpreter = &self.pages.interpreter;
        let at = interpret::asks_at(&self.world.mem, &self.world.stack);
        let site = at.and_then(|(code, at)| interpreter.site_before(code, at as usize, name));
        site.is_some_and(|site| interpreter.probes(site))
    }

    /// Whether the question is if a text is one of the names that every object has, as a key is asked that names something on an object: the first
    /// path takes it for none.
    pub(crate) fn is_of_every_object(&self, question: Question) -> bool {
        if !matches!(
            question,
            Question::Match(_, _, 0) | Question::Compare(Compare::StrictEqual, ..)
        ) {
            return false;
        }
        let (store, mem) = (self.store, &self.world.mem);
        let holds = |text: &str| {
            let text = Value::name(store.name(text).0);
            let known = question.map(|v| Some(if as_unknown(v).is_some() { text } else { v }));
            known.is_some_and(|known| known.of_known(store, mem) == Ok(true))
        };
        // A pattern of the page's own that has one of them has as well what is none.
        METHODS
            .iter()
            .any(|name| holds(name) && !holds(&format!("{name}s")))
    }

    /// Whether no path with the call of this one asked for anything.
    fn is_to_ask(&self, here: &Here) -> bool {
        let place = here.way.called().map(|called| called.place);
        place.is_some_and(|place| !matches!(self.uncalled.all[&place], Of::Asked))
    }

    /// The path calls it. What the page does with that is of a forced path. Whether it is there: a world that was made again has functions of its
    /// own.
    pub(crate) fn call(&mut self, here: &mut Here, called: &Called) -> bool {
        let before = self.world.fork();
        let Some(of) = self.walks.find(&self.world, &called.closure) else {
            return false;
        };
        here.way.before = Rc::new(Some(before).into());
        here.way.placed = self.world.now();
        here.way.makes = Makes::default();
        let inside = called.inside.as_ref().map(|of| of.0);
        self.pages.call(&mut self.world, &of, called.source, inside);
        here.way.requests.sets_aside();
        here.way.force();
        true
    }
}

impl Way {
    /// Whether the next act is due while a script runs.
    pub fn is_due_inside(&self) -> bool {
        let is_drop = |act: &Act| matches!(act.does, Does::Drops);
        self.meets().is_some() || self.due.first().is_some_and(is_drop)
    }

    /// The function whose call the path is to meet next, for another in its place: the number of its code.
    pub fn meets(&self) -> Option<u32> {
        match &self.due.first()?.does {
            Does::Call(called) => called.instead,
            _ => None,
        }
    }

    /// The answer where nothing says one: yes. But a call's path goes round once in a loop over what nobody knows the end of: where it is asked at
    /// the same place again which of two is less, it is the other. And no path takes a pattern to match behind a match. That is the order in which
    /// the two answers go on and no end of either: the path of the other waits, one arm further from the first with each round.
    pub fn goes_round(&mut self, question: Question, asked: Arm) -> bool {
        if let Question::Match(_, _, 1..) = question {
            return false;
        }
        let is_bound = matches!(
            question,
            Question::Compare(
                Compare::Less | Compare::LessEqual | Compare::Greater | Compare::GreaterEqual,
                ..
            )
        );
        if !is_bound || self.called().is_none() {
            return true;
        }
        let is_first = self.bounds.get(asked).is_none();
        self.bounds.set(asked, ());
        is_first
    }

    /// The function of the page that it was given a call of last.
    pub fn called(&self) -> Option<&Rc<Called>> {
        let acts = self.acts.iter().chain(self.due.iter()).rev();
        acts.filter_map(|act| match &act.does {
            Does::Call(called) => Some(called),
            _ => None,
        })
        .next()
    }
}

#[cfg(test)]
mod tests {
    use super::those_that_name;
    use crate::way::Way;
    use renderer_base::Text;
    use renderer_heap::Value;
    use renderer_js::unknown::Question;

    /// A pattern that strips an argument would else match it for ever. The other answer waits like that of any question.
    #[test]
    fn a_path_takes_one_match() {
        let mut way = Way::default();
        let mut takes = |at| way.goes_round(Question::Match(1, Value::UNDEFINED, at), 0);
        assert_eq!([takes(0), takes(1), takes(4)], [true, false, false]);
    }

    #[test]
    fn functions_name_addresses() {
        let texts = [
            ("() => '/api/users'", true),
            ("id => `${base}/users/${id}`", true),
            ("() => 'v1/users'", true),
            ("() => 'https://a.test/users'", true),
            ("() => './chunk/a.js'", false),
            ("() => 'and / or'", false),
            ("a => a / b / 'c'", false),
            ("() => '</p>'", false),
            ("() => { const inner = () => '/api/users' }", false),
        ];
        for (text, is_one) in texts {
            let inner = text.find("() => '/api/users' }").filter(|at| *at > 0);
            let functions = [(0, text.len() as u32)].into_iter();
            let functions = functions.chain(inner.map(|at| (at as u32, at as u32 + 18)));
            let found = those_that_name(&Text::from(text), functions);
            assert_eq!(found.get(&0) == Some(&true), is_one, "{text}");
            assert_eq!(
                found.len(),
                usize::from(is_one) + 2 * usize::from(inner.is_some()),
                "{text}"
            );
        }
    }
}
