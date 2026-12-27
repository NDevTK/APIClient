//! The functions of a page that no path called, and a call of each: docs/scheduler-policy.md. What they ask a server for is learned so where
//! nothing brings the page there, or nothing that a path does in time.

use crate::act::{Act, Does, Next, Stands};
use crate::explorer::{Explorer, Here, Waiting};
use crate::queue::{Arm, Queue, Rank, To};
use crate::stand::Stand;
use crate::tally::{NAMES, Stage, Tally};
use crate::way::Way;
use renderer_base::Text;
use renderer_content::code::{Compare, Op};
use renderer_heap::{Ref, Value};
use renderer_js::closures::{Closure, closures};
use renderer_js::interpret;
use renderer_js::property::Key;
use renderer_js::spot::{self, Sort, Spot};
use renderer_js::store::{Name, Store};
use renderer_js::unknown::{self, Question, as_unknown};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

/// A function of the page that nothing in it was seen to call.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Called {
    closure: Closure,
    /// Its arguments, as the source that says what they are.
    source: Name,
    place: Place,
}

/// Where a function stands: the script, by the number of its first code, and the unit that it begins at.
type Place = (u32, u32);

/// One that waits to be called, and the world that it stands in, by its number.
struct Waits {
    closure: Closure,
    base: usize,
}

/// What became of a function that nothing in the page called.
enum Of {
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
    /// When that is: see `Explorer::moment`.
    at: u32,
}

/// What a function was called for.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum For {
    /// One of those that lie as far from each other as they can.
    Itself,
    /// It names an address, or a part of one, in a text of its own: see [`those_that_name`].
    Names,
    /// It stands behind, or before, one whose call led to a request, with so many between them that led to none.
    Beside { misses: u32, is_behind: bool },
}

/// All that wait to be called, and which is next.
#[derive(Default)]
pub(crate) struct Uncalled {
    pub bases: Vec<Base>,
    all: BTreeMap<Place, Of>,
    /// Each by a number that is the less the farther it is from all with a less one: its place among those of its script with the bits
    /// turned round.
    spread: BTreeSet<(u32, Place)>,
    /// The same, of those that name an address.
    names: BTreeSet<(u32, Place)>,
    /// Where each of these begins, by the script.
    naming: HashMap<u32, HashSet<u32>>,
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

    /// For itself, beside one that led to a request, near it or farther, or for the address that it names.
    fn kind(self) -> usize {
        match self {
            For::Itself => 0,
            For::Beside {
                misses: 0..NEAR, ..
            } => 1,
            For::Beside { .. } => 2,
            For::Names => NAMES,
        }
    }
}

/// What the source of a function's arguments is called, before the function.
const ARGUMENTS: &str = "arguments of ";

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

/// How many records a walk through a world looks at for a unit of work.
const LOOKS: u64 = 4;

/// Whether the source is what a function was given that nothing was seen to call.
pub(crate) fn is_arguments(name: &str) -> bool {
    name.starts_with(ARGUMENTS)
}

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
        for all in [&mut self.spread, &mut self.names] {
            while all.first().is_some_and(|(_, place)| !waits(place)) {
                all.pop_first();
            }
        }
        let beside = self.beside.first().copied();
        let beside =
            beside.map(|(misses, place, is_behind)| (For::Beside { misses, is_behind }, place));
        let itself = self.spread.first().map(|(_, place)| (For::Itself, *place));
        let names = self.names.first().map(|(_, place)| (For::Names, *place));
        let value =
            |(why, place): &(For, Place)| tally.value(Stage::of(self.kind(*why, *place), false, 0));
        let all = itself.into_iter().chain(names).chain(beside);
        all.max_by(|a, b| value(a).total_cmp(&value(b)))
    }

    /// What is counted of its calls: those of one that names an address by themselves, whatever they are made for.
    fn kind(&self, why: For, place: Place) -> usize {
        match is_naming(&self.naming, place) {
            true => NAMES,
            false => why.kind(),
        }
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
                    (*why, *has_passed) = (reason, false);
                    if !is_naming(&self.naming, *place) {
                        queue.is_of_kind(*arm, reason.kind());
                    }
                    return;
                }
                Some((_, Of::Goes { .. } | Of::Asked)) | None => return,
            }
        }
    }
}

fn is_naming(all: &HashMap<u32, HashSet<u32>>, (script, from): Place) -> bool {
    all.get(&script).is_some_and(|all| all.contains(&from))
}

/// How many functions that asked for nothing lie at the most between one that did and one that is called for that, and between those that are
/// near.
///
/// Placeholders: the methods of a class that a generator wrote stand side by side, and those that somebody wrote among others.
const FAR: u32 = 16;
const NEAR: u32 = 2;

/// The functions of a script that have a string, or a part of a template, in their own code that is an address or a part of one: units without a
/// space, with a letter behind a `/` that begins it or is behind a name. The name of a file is none. Each by the unit that it begins at.
///
/// The text is not read as a script here: what is taken for one and is none costs a function its place in an order.
///
/// `functions`: where each begins and ends.
fn those_that_name(text: &Text, functions: impl Iterator<Item = (u32, u32)>) -> HashSet<u32> {
    let functions = functions.map(|(from, to)| (from, Reverse(to)));
    let mut functions: Vec<_> = functions.collect();
    functions.sort_unstable();
    let mut functions = functions.into_iter().peekable();
    let mut inside: Vec<(u32, u32)> = Vec::new();
    let mut found = HashSet::new();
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
                found.extend(inside.last().map(|of| of.0));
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
    /// The function, for a person.
    pub fn words(&self, store: &Store) -> String {
        let source = store.text(self.source).to_string();
        source[ARGUMENTS.len()..].to_owned()
    }
}

impl Explorer<'_> {
    /// The page stands on this path. What it can reach by now that no path called, and that no other world was seen to have, waits to be called
    /// from here.
    pub(crate) fn finds_uncalled(&mut self, here: &mut Here, stands: Stands) {
        let is_loaded = stands == Stands::Over || self.pages.is_loaded(&self.world);
        if !self.calls_uncalled || !here.way.is_new || !is_loaded || self.worked < self.walks_at {
            return;
        }
        // What a worker does goes on beside a call, whatever the page itself has set aside.
        if stands == Stands::Between && self.pages.has_workers(&mut self.world) {
            return;
        }
        here.way.is_new = false;
        // Its first scripts are there, and there is more to do than what they go on with.
        self.has_stood |= here.is_visits();
        let is_wanted = |code: u32| !self.called.contains(&code) && !self.known.contains(&code);
        let (found, looked) = closures(&self.world, is_wanted);
        // As much work of others lies between two walks as twice what this one was.
        self.walks_at = self.worked + 2 * looked as u64 / LOOKS;
        if found.is_empty() {
            return;
        }
        let mut way = here.way.clone();
        way.printed = self.pages.interpreter.printed.clone();
        let other = self.world.fork();
        let mine = self.world.switch(other);
        self.pages.waits_again(&mut self.world);
        let other = self.world.switch(mine);
        let base = self.uncalled.bases.len();
        self.uncalled.bases.push(Base {
            at: self.moment(here),
            stand: Stand::at(other, way),
        });
        let mut places: Vec<Place> = Vec::new();
        for closure in found {
            self.known.insert(closure.code);
            let (source, number) = self.store.source_of(closure.code);
            let from = source.tree.functions[number as usize].from;
            let place = (source.first_code, from);
            places.push(place);
            let waits = Of::Waits(Waits { closure, base });
            self.uncalled.all.insert(place, waits);
        }
        places.sort_unstable();
        for script in places.chunk_by(|a, b| a.0 == b.0) {
            for (i, place) in (0u32..).zip(script) {
                let (source, _) = self.store.source_of(place.0);
                let naming = self.uncalled.naming.entry(place.0);
                naming.or_insert_with(|| {
                    let functions = source.tree.functions.iter();
                    those_that_name(&source.text, functions.map(|of| (of.from, of.to)))
                });
                let all = match is_naming(&self.uncalled.naming, *place) {
                    true => &mut self.uncalled.names,
                    false => &mut self.uncalled.spread,
                };
                all.insert((i.reverse_bits(), *place));
            }
        }
        self.waits_to_call();
    }

    fn waits_to_call(&mut self) {
        let next = self.uncalled.next(&self.queue.tally);
        let kind = next.map(|(why, place)| self.uncalled.kind(why, place));
        self.queue.is_to_call(kind);
    }

    /// Another path goes on from where the next of them stands with a call of it, which it has at once.
    pub(crate) fn calls_next(&mut self) -> Option<Box<Waiting>> {
        let (why, place, Waits { closure, base }) = loop {
            let Some((why, place)) = self.uncalled.next(&self.queue.tally) else {
                self.waits_to_call();
                return None;
            };
            let of = self.uncalled.all.insert(place, Of::Over);
            let Some(Of::Waits(waits)) = of else {
                unreachable!("it waits to be called");
            };
            // Another path may have called it meanwhile.
            if !self.called.contains(&waits.closure.code) {
                break (why, place, waits);
            }
            if let For::Beside { misses, is_behind } = why {
                let queue = &mut self.queue;
                self.uncalled
                    .looks_beside(queue, place, misses + 1, is_behind);
            }
        };
        let source = self.arguments_of(closure.code);
        let mut bases = std::mem::take(&mut self.uncalled.bases);
        let mut stand = self.beside(&mut bases[base].stand);
        let at = bases[base].at;
        self.uncalled.bases = bases;
        let arm = self.queue.arm(To::Call(closure.code));
        let called = Called {
            closure,
            source,
            place,
        };
        let goes = Of::Goes {
            arm,
            why,
            has_passed: false,
        };
        self.uncalled.all.insert(place, goes);
        self.queue.is_of_kind(arm, self.uncalled.kind(why, place));
        self.queue.counts_turn(arm);
        stand.way.due = vec![Act {
            at,
            does: Does::Call(Rc::new(called)),
        }];
        let mut path = Waiting::at(stand);
        path.rank = Rank::of_call(arm);
        self.waits_to_call();
        Some(path.into())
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
    pub(crate) fn has_asked(&mut self, here: &Here) {
        let Some(place) = here.way.called().map(|called| called.place) else {
            return;
        };
        if matches!(self.uncalled.all.insert(place, Of::Asked), Some(Of::Asked)) {
            return;
        }
        let called = here.way.called().expect("just seen");
        let arm = self.queue.arm(To::Call(called.closure.code));
        self.queue.has_asked(arm);
        for is_behind in [false, true] {
            self.uncalled
                .looks_beside(&mut self.queue, place, 0, is_behind);
        }
        self.waits_to_call();
    }

    /// What the source of its arguments is called.
    fn arguments_of(&self, code: u32) -> Name {
        let (source, number) = self.store.source_of(code);
        let function = &source.tree.functions[number as usize];
        let (line, column) = source.position(function.from);
        let name = self.store.text(function.name).to_string();
        let name = if name.is_empty() { "a function" } else { &name };
        let script = self.store.source_number(code);
        let of = format!("{ARGUMENTS}{name} at {line}:{column} of script {script}");
        self.store.name(&of)
    }

    /// Of a path of such a call where nothing is left that came of it but answers to its requests, whether one of those may come. None of any
    /// other path, and where the function did not ask yet for what it is there for.
    pub(crate) fn is_behind_call(&mut self, here: &mut Here) -> Option<bool> {
        let is_done = here.way.called().is_some() && here.way.due.is_empty();
        let has_taken = (here.way.acts.last()).is_some_and(|act| act.does == Does::TakesUp);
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
        let Some((code, Op::GetProperty { to, object, site })) =
            op.map(|(code, at)| (code, code.ops[at]))
        else {
            return true;
        };
        object == to + 1 || code.sites[site as usize].name == Name::LENGTH
    }

    /// The answer for an argument of such a call, or a member of one, of which nothing is known: that it is there. Whoever calls the function gives it
    /// what it takes, and a request has all its parts then.
    pub(crate) fn is_given(&self, question: Question) -> Option<bool> {
        let (store, mem) = (self.store, &self.world.mem);
        let is_open = |v: Value| {
            let spot = spot::of(mem, v)
                .filter(|_| matches!(unknown::example(mem, v), None | Some(Value::UNDEFINED)));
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
            let spot = spot.filter(|spot| !is_more(spot));
            let whole = spot.map(|spot| Spot::place(store, mem, spot).0);
            let source = whole
                .and_then(as_unknown)
                .and_then(|of| mem.get(of).source());
            source.is_some_and(|source| is_arguments(&store.text(source).to_string()))
        };
        let is_none = |v| matches!(v, Value::UNDEFINED | Value::NULL);
        let (question, negated) = unknown::behind(store, mem, question);
        let answer = match question {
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

    /// Whether no path with the call of this one asked for anything.
    fn is_to_ask(&self, here: &Here) -> bool {
        let place = here.way.called().map(|called| called.place);
        place.is_some_and(|place| !matches!(self.uncalled.all[&place], Of::Asked))
    }

    /// The path calls it. What the page does with that is of a forced path. Whether it is there: a world that was made again has it at the same
    /// place.
    pub(crate) fn call(&mut self, here: &mut Here, called: &Called) -> bool {
        let of = &called.closure;
        if !of.is_in(&self.world.mem) {
            return false;
        }
        self.pages.call(&mut self.world, of, called.source);
        here.way.requests.sets_aside();
        here.way.force();
        true
    }
}

impl Way {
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
        let acts = self.acts.iter().chain(&self.due).rev();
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
            assert_eq!(found.contains(&0), is_one, "{text}");
            assert_eq!(
                found.len(),
                usize::from(is_one || inner.is_some()),
                "{text}"
            );
        }
    }
}
