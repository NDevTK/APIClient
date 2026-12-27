//! The functions of a page that no path called, and a call of each: docs/scheduler-policy.md. What they ask a server for is learned so where
//! nothing brings the page there, or nothing that a path does in time.

use crate::act::{Act, Does, Next, Stands};
use crate::explorer::{Explorer, Here, Waiting};
use crate::queue::{Arm, Queue, Rank, To};
use crate::stand::Stand;
use crate::tally::{Stage, Tally};
use crate::way::Way;
use renderer_js::closures::{Closure, closures};
use renderer_js::store::{Name, Store};
use std::collections::{BTreeMap, BTreeSet};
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

    /// For itself, or beside one that led to a request, near it or farther.
    fn kind(self) -> usize {
        match self {
            For::Itself => 0,
            For::Beside {
                misses: 0..NEAR, ..
            } => 1,
            For::Beside { .. } => 2,
        }
    }
}

/// What the source of a function's arguments is called, before the function.
const ARGUMENTS: &str = "arguments of ";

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
        while self.spread.first().is_some_and(|(_, place)| !waits(place)) {
            self.spread.pop_first();
        }
        let beside = self.beside.first().copied();
        let beside =
            beside.map(|(misses, place, is_behind)| (For::Beside { misses, is_behind }, place));
        let itself = self.spread.first().map(|(_, place)| (For::Itself, *place));
        let value = |(why, _): &(For, Place)| tally.value(Stage::of(why.kind(), 0));
        let both = itself.into_iter().chain(beside);
        both.max_by(|a, b| value(a).total_cmp(&value(b)))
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
                    _,
                    Of::Goes {
                        arm,
                        why,
                        has_passed,
                    },
                )) if reason.is_nearer(*why) => {
                    (*why, *has_passed) = (reason, false);
                    queue.is_of_kind(*arm, reason.kind());
                    return;
                }
                Some((_, Of::Goes { .. } | Of::Asked)) | None => return,
            }
        }
    }
}

/// How many functions that asked for nothing lie at the most between one that did and one that is called for that, and between those that are
/// near.
///
/// Placeholders: the methods of a class that a generator wrote stand side by side, and those that somebody wrote among others.
const FAR: u32 = 16;
const NEAR: u32 = 2;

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
                self.uncalled.spread.insert((i.reverse_bits(), *place));
            }
        }
        self.waits_to_call();
    }

    fn waits_to_call(&mut self) {
        let next = self.uncalled.next(&self.queue.tally);
        self.queue.is_to_call(next.map(|(why, _)| why.kind()));
    }

    /// Another path goes on from where the next of them stands with a call of it, which it has at once.
    pub(crate) fn calls_next(&mut self) -> Option<Box<Waiting>> {
        let (why, place, Waits { closure, base }) = loop {
            let (why, place) = self.uncalled.next(&self.queue.tally)?;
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
        self.queue.is_of_kind(arm, why.kind());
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
