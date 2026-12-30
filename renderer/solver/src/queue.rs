//! In which order the paths of a page run, and the searches for the texts that lead them: docs/scheduler-policy.md.
//!
//! What waits is in a lane by how many acts of others its path has, the attacks apart, and apart what a person can do on the page as the visit
//! has it; the lanes share the work. In a lane each item is there
//! for an arm: an answer at a place in the page's code, an act on an element of a kind, or a place that an attacker's text comes to. The arm
//! that had the fewest turns goes first. It is an order: each turn that an arm has makes what else waits for it later, and nothing is
//! dropped.
//!
//! Each step is of the logarithm of how many wait: an item stands under its arms, and an arm in the order by its turns.

use crate::attack::Site;
use crate::explorer::Item;
use crate::gone::Gone;
use crate::in_place::Ground;
use crate::kept::Visitor;
use crate::rounds::{Ends, Round, Rounds};
use crate::tally::{Stage, Tally};
use crate::warm::{Behind, Warm};
use crate::way::Way;
use renderer_base::hash::Seeded;
use renderer_js::store::Name;
use renderer_page::service_workers::made::Made;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::rc::Rc;

/// The number of one of `To`.
pub(crate) type Arm = u32;

/// The work that a turn may have, as the product gives it.
const TURN: u64 = 1000;

/// What a turn costs beside its work, in units of that: docs/scheduler-policy.md, "What a unit of work costs".
pub(crate) const BESIDE: u64 = 400;

/// How many turns the first stage of an act has.
///
/// A placeholder: on the apps of testing/apps.mjs a click takes up to thirty, and one that fills a form some hundreds.
const ACT: u32 = 256;

/// The same for a path on its way to the question that a text was found for: its first stage ends behind so many.
///
/// A placeholder: docs/scheduler-policy.md has how long such ways are.
const WAY: u32 = 1 << 13;

/// How many turns an attack has before those that had none go on.
///
/// A placeholder: a proof on the pages of the tests takes fewer.
const ATTACK: u32 = 16;

/// In how many turns in a row a path goes on by its own clock, or by one more answer to the same request, and comes to nothing until it leaves its
/// lane for that of the timers.
///
/// A placeholder: docs/scheduler-policy.md.
const TICKS: u32 = 8;

/// How many turns a path of a call has before those that were led to one arm more.
///
/// A placeholder: a request by axios takes 29.
const CALL: u32 = 64;

/// What an arm is an answer to.
#[derive(PartialEq, Eq, Hash)]
pub(crate) enum To {
    /// A question at a place in the page's code, with yes or no.
    ///
    /// Residual. Not covered: which member of a reply is read there, so all that a framework reads by one function of its own have one arm. The next diff
    /// builds: arms told apart by the member, or by the function that had it read. Absence shows as: a view for one role that never comes, where
    /// the answer about the role was asked for once at a place that had many turns.
    Question((u32, u32), bool),
    /// Where the page takes a message, in this round of acts: one that is loaded further does something else.
    Message(u32),
    /// Where a service worker has a listener for this.
    Serve(Made, u32),
    /// Where it takes a click, on an element of this kind.
    Click(Name, u32),
    /// Where it has fields that a person fills, and then clicks a button of this kind, or presses Enter in one of this kind.
    Fill(Name, bool, u32),
    /// A place where an attacker's text comes to what may run it.
    Site(Rc<Site>),
    /// A call of the function of this code, which nothing in the page was seen to do.
    Call(u32),
    /// The same, of one that nobody made.
    Inside(u32),
    /// The same, in the place of a call of the function of the second one.
    InPlace(u32, u32),
    /// The same, on this ground.
    Again(u32, Ground),
    /// A made up reply to a request of this method and address without its query.
    Reply(Name),
    /// An item of the storage that the visit did not find, by the name of its source.
    Item(Name),
}

/// What the place of an item in the order is found by.
#[derive(Clone, Default)]
pub(crate) struct Rank {
    /// The arm that it is there for, or those of which it takes one, the one that was served least. None for what is there for none: a
    /// path from the page's start.
    arms: Rc<[Arm]>,
    /// Which of them it is, once it had a turn.
    chosen: usize,
    /// Its last turn came to code or to a request that no path had come to.
    pub brought: bool,
    /// In how many turns in a row it went on by its own clock, or by one more answer to the same request, and came to nothing new.
    pub ticks: u32,
    /// It asked for a script that no path had asked for, and has not come to rest behind that.
    pub loads: bool,
    /// The arm of the call on its path that nothing in the page made.
    pub call: Option<Arm>,
    /// How many questions its path was asked.
    pub asked: u32,
    /// How many arms it was led to one behind the other. A text that is led on and on, as one of ever more members, has what was asked
    /// before, so that no question counts it.
    led: u32,
    /// How many turns it had, which stand for those of an arm where it has none.
    pub turns: u32,
    /// When it was put here first.
    came: Option<u64>,
    /// It is in what the page does at an act of others, or in what loads a new script, or on its way: when that began, and how many turns it had.
    pub goes_on: bool,
    /// A text was found for it, and it has not come to the question which that is for. The page does there what it did for the path that was asked.
    pub is_on_way: bool,
    began: Option<u64>,
    acted: u32,
    /// It is one of [`Kept`](crate::kept::Kept).
    pub visitors: Option<Visitor>,
}

impl Rank {
    pub fn of(arms: Rc<[Arm]>, way: &Way) -> Rank {
        Rank {
            arms,
            asked: way.questions(),
            ..Rank::default()
        }
    }

    /// Of a path with a call that nothing in the page made.
    pub fn of_call(arm: Arm) -> Rank {
        Rank {
            arms: [arm].into(),
            call: Some(arm),
            ..Rank::default()
        }
    }

    /// Of a path that is there for no arm, but beside the first of a visitor who was here before.
    pub fn of_visitor(of: Visitor, way: &Way) -> Rank {
        Rank {
            visitors: Some(of),
            ..Rank::of([].into(), way)
        }
    }

    /// Of an arm that a path of this place comes to.
    pub fn behind(&self, arm: Arm, way: &Way) -> Rank {
        Rank {
            led: self.led + 1,
            call: self.call,
            ..Rank::of([arm].into(), way)
        }
    }

    /// The same of an arm that leaves a loop at this round of so many that the path went on for, behind so many questions: the first, the second, the
    /// fourth and so on stand as if they were the first ones, and each other behind as many as it did rounds. What a page does behind few rounds and
    /// behind many is told by these, and one behind each has the page go round as often as all before it together.
    pub fn leaves_loop(mut self, round: u32, began: u32) -> Rank {
        match round.is_power_of_two() {
            true => (self.led, self.asked) = (self.led + round.ilog2(), began),
            false => self.led += round,
        }
        self
    }

    /// The same before its first turn.
    pub fn as_it_came(&self) -> Rank {
        Rank {
            turns: self.turns - 1,
            came: None,
            ..self.clone()
        }
    }

    pub fn led(&self) -> u32 {
        self.led
    }

    /// The arm that it is there for, where that is one.
    pub fn one_arm(&self) -> Option<Arm> {
        match self.arms[..] {
            [arm] => Some(arm),
            _ => None,
        }
    }

    /// Whether it had no turn yet, and nothing tells it from others behind as many questions but this number.
    pub fn is_new(&self, number: u64) -> bool {
        let had_none = self.turns == 0 && self.ticks == 0 && !self.brought && !self.loads;
        had_none && !self.goes_on && self.visitors.is_none() && self.came == Some(number)
    }

    /// It is that of this round.
    pub fn stands(&mut self, of: &Round) {
        (self.asked, self.led, self.came) = (of.asked, of.led, Some(of.number));
    }

    /// Whether the turn came to something new, and whether the path went on in it as `ticks` has it.
    pub fn had_turn(&mut self, brings: bool, is_same: bool) {
        self.brought = brings;
        self.ticks = match is_same && !brings {
            true => self.ticks + 1,
            false => 0,
        };
    }

    /// It was woken again and again, and came to nothing.
    pub fn only_ticks(&self) -> bool {
        self.ticks >= TICKS
    }

    pub fn chosen(&self) -> usize {
        self.chosen
    }

    /// It has taken the one, and leaves the others.
    pub fn takes(&mut self) {
        let one = self.arms[self.chosen];
        (self.arms, self.chosen) = ([one].into(), 0);
    }
}

/// Those that wait whose paths have so many acts: the ones on their way to a proof apart from the others.
#[derive(Default)]
struct Lane {
    /// Each by the number that it came with.
    waiting: HashMap<u64, Item, Seeded>,
    /// Those of them that have what they were made of.
    warm: Warm,
    /// Who came to something new in the last turn, by how often the arm had been served then, and by its place in the arm.
    fresh: BTreeSet<(u32, Place)>,
    /// Who is in what the page does at an act, by how many turns it had, as the number of its stage, and then by when it began. An act that is
    /// half done brings nothing, so of a stage the first goes on to its end; and each stage has as many turns as another, the first together
    /// with all else that waits here, so that none that takes long waits for ever, and none that never ends holds up the others. Of those on their
    /// way the first of a stage is the one that was asked the least before its question.
    acting: BTreeMap<u32, BTreeSet<(u32, u64, u64)>>,
    /// How many turns each stage had, and that of the last turn.
    stages: BTreeMap<u32, u64>,
    stage: u32,
    /// Who is there for an arm. One of those that had several may have gone by another.
    by_arm: HashMap<Arm, BTreeSet<Place>, Seeded>,
    /// The arms that somebody is there for, by their turns.
    arms: BTreeSet<(u32, Arm)>,
    /// Who is there for none, by its own turns.
    others: BTreeSet<(u32, Place)>,
    /// The functions that were called and asked for nothing yet, each with the paths that have a call of it: those first that were led to the
    /// fewest arms and had the fewest turns.
    calls: BTreeMap<Stage, BTreeSet<Arm>>,
    by_call: HashMap<Arm, (Stage, Paths), Seeded>,
    /// How much work it had, twice as much for each act, and less where it brings more than others: see [`Yield`].
    had: u64,
    brings: Yield,
}

/// How many new requests came of how much work, the last of it counted for most.
#[derive(Clone, Copy, Default)]
struct Yield {
    asked: u64,
    work: u64,
}

/// The work after which half of what was counted is forgotten.
const FORGETS: u64 = 1 << 21;

/// How many times the share of another a lane has at the most that brings more requests for its work.
///
/// A placeholder.
const SHARES: u64 = 4;

/// What the calls of functions that nothing called are taken to bring before that is known.
///
/// It is that of the first two million units of them on Open WebUI: docs/scheduler-policy.md.
const CALLS_BRING: Yield = Yield {
    asked: 700 << 8,
    work: FORGETS,
};

impl Yield {
    fn counts(&mut self, asked: u64, work: u64) {
        (self.asked, self.work) = (self.asked + (asked << 8), self.work + work);
        if self.work > FORGETS {
            (self.asked, self.work) = (self.asked / 2, self.work / 2);
        }
    }

    /// How many times as much it brings as all do, in quarters, from one time to `SHARES`.
    fn share(self, all: Yield) -> u64 {
        let [one, other] = [(self.asked, all.work), (all.asked, self.work)]
            .map(|(a, b)| u128::from(a) * u128::from(b));
        (4 * one)
            .checked_div(other)
            .map_or(4, |share| share.clamp(4, 4 * u128::from(SHARES)) as u64)
    }
}

/// Among those of an arm: how far the path is from the first, or how often the attack had its turns, and the number.
pub(crate) type Place = (u32, u64);

/// Those of a function: how far each is from the first, when it came, the last first, and its number.
type Paths = BTreeSet<(u32, Reverse<u64>, u64)>;

/// How many acts, what for, and how often a page took the same before the last of them, or how often the count of a timer's turns was doubled.
pub(crate) type Of = (usize, Kind, u32);

/// Who has the next turn.
pub(crate) enum Turn {
    Of(Item),
    /// The next of the functions that nothing called, which is to be.
    Call,
    /// The next of the paths of a visitor who was here before.
    Visitor,
}

/// The lane of the paths of a visitor who was here before.
const VISITOR: Of = (0, Kind::Visitor, 0);

/// How many acts a path with a call has at the least, the call itself not counted.
const CALLS: usize = 0;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub(crate) enum Kind {
    #[default]
    Path,
    /// A path of the visit, with nothing told to it and no other text, and then an act: what a person can do on the page that is there.
    Act,
    /// The paths of a visitor who was here before, which [`Kept`](crate::kept::Kept) has.
    Visitor,
    /// What parted from these, and the others that found an item in the storage which the visit has not.
    Items,
    /// A call that nothing in the page was seen to do, until it asked a server for something.
    Call,
    /// What else came of one.
    Called,
    /// What goes on by its own clock and comes to nothing.
    Timer,
    Attack,
    /// Those on their way to the question that a text was found for.
    Way,
}

#[derive(Default)]
pub(crate) struct Queue {
    /// Those whose worlds had gone and were made again: they go on before all others.
    owed: VecDeque<Item>,
    lanes: BTreeMap<Of, Lane>,
    /// In which lanes the sides are that went, by the numbers of their questions and their own. Of [`Rounds`] the first is here.
    sides: BTreeMap<(u32, u64), Of>,
    /// Where the sides are that went before their first turn and with which others of their path may stand.
    ends: Ends,
    /// The one that had the last turn, and how much work it had before.
    last: Of,
    now: u64,
    brings: Yield,
    pub tally: Tally,
    /// The kind of the next function that nothing called, if there is one.
    next_call: Option<usize>,
    /// Whether a path of the visitor waits.
    has_visitor: bool,
    /// The calls that asked for nothing yet, by their arms: why each was made, as `uncalled::For::kind` says it, and how many turns its paths
    /// had.
    calls: HashMap<Arm, (usize, u32), Seeded>,
    /// The further kinds that each of them is one of.
    kinds: HashMap<Arm, Rc<[usize]>, Seeded>,
    /// Of the call that had the last turn: where it stood.
    pub stage: Option<Stage>,
    /// The same of its further kinds.
    beside: Vec<Stage>,
    count: u64,
    numbers: HashMap<To, Arm, Seeded>,
    /// How many turns each arm had, by its number.
    served: Vec<u32>,
}

/// Where the next of a lane is found.
enum Next {
    Fresh,
    Arm(Arm),
    Other,
}

impl Lane {
    /// `behind`: where it stands among those that are there for no arm.
    fn waits(&mut self, number: u64, item: Item, behind: Behind) {
        if !item.is_gone() {
            self.warm.other(number, behind);
        }
        self.waiting.insert(number, item);
    }

    fn leaves(&mut self, number: u64) -> Option<Item> {
        self.warm.leaves(number);
        self.waiting.remove(&number)
    }

    /// A side that had no turn stands here no more. `rank`: its own.
    fn forgets(&mut self, number: u64, rank: &Rank, is_calls: bool, served: &[u32]) {
        self.leaves(number);
        if is_calls {
            let arm = rank.call.expect("its lane is that of the calls");
            let came = Reverse(rank.came.expect("it was put here"));
            if let Some((_, paths)) = self.by_call.get_mut(&arm) {
                paths.remove(&(rank.led, came, number));
                if paths.is_empty() {
                    self.take_stage(arm);
                    self.by_call.remove(&arm);
                }
            }
            return;
        }
        let arm = rank.one_arm().expect("a side is there for one");
        if let Some(all) = self.by_arm.get_mut(&arm) {
            all.remove(&(rank.asked + rank.led, number));
            if all.is_empty() {
                self.by_arm.remove(&arm);
                self.arms.remove(&(served[arm as usize], arm));
            }
        }
    }

    fn put_call(&mut self, number: u64, item: Item, arm: Arm, of: (usize, u32)) {
        let rank = item.rank();
        // One path goes on to where it ends or asks, and none for ever.
        let rounds = u32::BITS - (rank.turns / CALL).leading_zeros();
        // Of those that were led to as many, that whose question was asked last: where a path threw, what it was asked just before says more of
        // that than what it was asked first.
        let came = Reverse(rank.came.expect("it was put here"));
        let behind = (rank.led + rounds, u64::MAX - came.0, number);
        let place = (rank.led + rounds, came, number);
        let new = || (Stage::of(of.0, false, of.1), BTreeSet::new());
        self.by_call.entry(arm).or_insert_with(new).1.insert(place);
        self.waits(number, item, behind);
        self.moves(arm, of);
    }

    /// The function stands nowhere among the others.
    fn take_stage(&mut self, arm: Arm) {
        if let Some((stage, _)) = self.by_call.get(&arm)
            && let Some(all) = self.calls.get_mut(stage)
        {
            all.remove(&arm);
            if all.is_empty() {
                self.calls.remove(stage);
            }
        }
    }

    /// The function has its place by its kind and its turns and by the first of its paths, if one here has a call of it.
    fn moves(&mut self, arm: Arm, (kind, turns): (usize, u32)) {
        self.take_stage(arm);
        if let Some((at, paths)) = self.by_call.get_mut(&arm) {
            let is_led = paths.first().is_some_and(|(led, ..)| *led > 0);
            let stage = Stage::of(kind, is_led, turns);
            *at = stage;
            self.calls.entry(stage).or_default().insert(arm);
        }
    }

    /// Takes the first path with a call of it.
    fn take_call(&mut self, arm: Arm) -> Option<Item> {
        let (_, paths) = self.by_call.get_mut(&arm)?;
        let (.., number) = paths.pop_first().expect("one that has none is not here");
        if paths.is_empty() {
            self.take_stage(arm);
            self.by_call.remove(&arm);
        }
        self.leaves(number)
    }

    fn put(&mut self, number: u64, item: Item, served: &[u32]) {
        let rank = item.rank();
        let place = match item.is_attack() {
            // The oldest at a place of the page goes on first: once it has run its program there the others need not.
            true => (rank.turns / ATTACK, number),
            false => (rank.asked + rank.led, number),
        };
        if rank.goes_on && !item.is_attack() {
            let began = rank.began.expect("it was put here");
            let doubled = |of: u32| u32::BITS - (rank.acted / of).leading_zeros();
            let (stage, asked) = match rank.is_on_way {
                true => (doubled(WAY), rank.asked + rank.led),
                // What loads a script has the share of all the rest, and does not go before that.
                false => (doubled(ACT) + u32::from(rank.loads), 0),
            };
            if stage > 0 && !self.acting.contains_key(&stage) {
                // It saved nothing up.
                let now = self.stages.get(&self.stage).copied().unwrap_or(0);
                let had = self.stages.entry(stage).or_default();
                *had = now.max(*had);
            }
            let all = self.acting.entry(stage).or_default();
            all.insert((asked, began, number));
            self.waits(number, item, (stage, began, number));
            return;
        }
        let arms = rank.arms.iter().map(|arm| (served[*arm as usize], *arm));
        let least = arms.min();
        let turns = least.map_or(rank.turns, |(served, _)| served);
        if rank.brought && !item.is_attack() {
            self.fresh.insert((turns, place));
        }
        for arm in rank.arms.iter() {
            let all = self.by_arm.entry(*arm).or_default();
            if all.is_empty() {
                self.arms.insert((served[*arm as usize], *arm));
            }
            all.insert(place);
        }
        if rank.arms.is_empty() {
            self.others.insert((rank.turns, place));
        }
        match least {
            Some(arm) if !item.is_gone() => {
                self.warm.for_arm(arm, place);
                self.waiting.insert(number, item);
            }
            _ => self.waits(number, item, (turns, number, number)),
        }
    }

    /// The first of an arm that is still here.
    fn first(&mut self, arm: Arm, served: u32) -> Option<Place> {
        let all = self.by_arm.get_mut(&arm)?;
        while let Some(place) = all.first().copied() {
            if self.waiting.contains_key(&place.1) {
                return Some(place);
            }
            all.pop_first();
        }
        self.by_arm.remove(&arm);
        self.arms.remove(&(served, arm));
        None
    }

    /// The next one and the arm that it goes on for.
    fn take(&mut self) -> Option<(Item, Option<Arm>)> {
        let acting: usize = self.acting.values().map(BTreeSet::len).sum();
        let first = (self.waiting.len() > acting).then_some(0);
        let stages = self.acting.keys().copied().chain(first);
        let had = |stage: &u32| (self.stages.get(stage).copied().unwrap_or(0), *stage);
        self.stage = stages.min_by_key(had)?;
        *self.stages.entry(self.stage).or_default() += 1;
        if let Some(mut all) = self.acting.remove(&self.stage) {
            let (.., number) = all.pop_first().expect("a stage without one is not here");
            if !all.is_empty() {
                self.acting.insert(self.stage, all);
            }
            let item = self.leaves(number);
            return Some((item.expect("it is still here"), None));
        }
        while (self.fresh.first()).is_some_and(|(_, place)| !self.waiting.contains_key(&place.1)) {
            self.fresh.pop_first();
        }
        while (self.others.first()).is_some_and(|(_, place)| !self.waiting.contains_key(&place.1)) {
            self.others.pop_first();
        }
        let mut arm = None;
        while let Some((served, of)) = self.arms.first().copied() {
            if let Some(place) = self.first(of, served) {
                arm = Some((served, place, of));
                break;
            }
        }
        // Whether it brings nothing new, its turns, and its place.
        let all = [
            self.fresh
                .first()
                .map(|(turns, place)| ((false, *turns, *place), Next::Fresh)),
            arm.map(|(turns, place, of)| ((turns > 0, turns, place), Next::Arm(of))),
            self.others
                .first()
                .map(|(turns, place)| ((*turns > 0, *turns, *place), Next::Other)),
        ];
        let next = all.into_iter().flatten().min_by_key(|(place, _)| *place);
        let ((_, _, (_, number)), next) = next?;
        let item = self.leaves(number).expect("it is still here");
        let arm = match next {
            Next::Arm(arm) => {
                self.by_arm.get_mut(&arm).expect("it has one").pop_first();
                Some(arm)
            }
            Next::Fresh | Next::Other => item.rank().arms.get(item.rank().chosen).copied(),
        };
        Some((item, arm))
    }
}

impl Queue {
    /// The next of the functions that nothing called is one of this kind, or there is none.
    pub fn is_to_call(&mut self, kind: Option<usize>) {
        let lane = (CALLS, Kind::Call, 0);
        if self.next_call.is_none() && kind.is_some() && !self.has_waiting(lane) {
            let new = || Lane {
                brings: CALLS_BRING,
                ..Lane::default()
            };
            let lane = self.lanes.entry(lane).or_insert_with(new);
            lane.had = lane.had.max(self.now);
        }
        self.next_call = kind;
    }

    /// Whether a path of a visitor who was here before waits.
    pub fn has_visitor(&mut self, has: bool) {
        if has && !self.has_visitor {
            let lane = self.lanes.entry(VISITOR).or_default();
            lane.had = lane.had.max(self.now);
        }
        self.has_visitor = has;
    }

    fn has_waiting(&self, of: Of) -> bool {
        if of == VISITOR {
            return self.has_visitor;
        }
        let is_next = of == (CALLS, Kind::Call, 0) && self.next_call.is_some();
        is_next
            || self
                .lanes
                .get(&of)
                .is_some_and(|lane| !lane.waiting.is_empty())
    }

    /// The call of this arm is made for that reason from now on.
    pub fn is_of_kind(&mut self, arm: Arm, kind: usize) {
        let of = self.calls.entry(arm).or_insert((kind, 0));
        of.0 = kind;
        for lane in self.lanes.values_mut() {
            lane.moves(arm, *of);
        }
    }

    /// Whether the call asked for nothing yet.
    pub fn is_to_ask(&self, arm: Arm) -> bool {
        self.calls.contains_key(&arm)
    }

    /// The call has its first turn, and is one of these kinds too.
    pub fn is_also(&mut self, arm: Arm, kinds: Rc<[usize]>) {
        self.kinds.insert(arm, kinds);
        self.stands_beside(arm, 0);
    }

    /// Where the call stands that has its turn, by its further kinds. A path that was led to another arm says little of the function.
    fn stands_beside(&mut self, arm: Arm, turns: u32) {
        let of = self
            .kinds
            .get(&arm)
            .filter(|_| !self.stage.is_some_and(Stage::is_led));
        let of = of.into_iter().flat_map(|of| of.iter());
        let of = of.map(|kind| Stage::of(*kind, false, turns));
        self.beside = of
            .filter(|of| self.stage.is_none_or(|own| own.kind() != of.kind()))
            .collect();
    }

    /// The path that has its turn asked for something, for which this call was made. `is_new`: no path had asked for that.
    pub fn has_asked(&mut self, arm: Arm, is_new: bool) {
        // Many functions may ask for the same, and the next of them brings it once more.
        let all = self.stage.into_iter().chain(self.beside.iter().copied());
        for stage in all.filter(|_| is_new) {
            self.tally.counts_request(stage);
        }
        self.calls.remove(&arm);
        self.kinds.remove(&arm);
        let mut left = Vec::new();
        for lane in self.lanes.values_mut() {
            left.extend(std::iter::from_fn(|| lane.take_call(arm)));
        }
        left.into_iter().for_each(|item| self.put(item));
    }

    /// Whether a path waits that has the call.
    pub fn has_call(&self, arm: Arm) -> bool {
        let mut lanes = self.lanes.values();
        lanes.any(|lane| lane.by_call.contains_key(&arm))
    }

    /// The next of the calls: the one that waits, or none for a further function.
    fn next_call(&mut self) -> Turn {
        let is_next = |_: &usize| self.last.0 == CALLS;
        let lane = self.lanes.get(&self.last).expect("it was found");
        let waiting = lane.calls.iter();
        let waiting = waiting.map(|(stage, all)| (*stage, all.first().copied()));
        let next = self.next_call.filter(is_next);
        let next = next.map(|kind| (Stage::of(kind, false, 0), None));
        // Of two of which the same is said, the one that is further.
        let next = waiting
            .chain(next)
            .map(|(stage, arm)| (self.tally.value(stage), stage, arm))
            .max_by(|(one, a, one_goes), (other, b, other_goes)| {
                let further = a.cmp(b).then(one_goes.is_some().cmp(&other_goes.is_some()));
                one.total_cmp(other).then(further)
            });
        let (_, stage, arm) = next.expect("something waits there");
        self.stage = Some(stage);
        let Some(arm) = arm else {
            return Turn::Call;
        };
        let lane = self.lanes.get_mut(&self.last).expect("it was found");
        let item = lane.take_call(arm);
        let mut item = self.parts(item.expect("the function has a place among the others"));
        item.rank_mut().turns += 1;
        self.stands_beside(arm, self.calls[&arm].1);
        self.counts_turn(arm);
        Turn::Of(item)
    }

    /// A path with the call has a turn.
    pub fn counts_turn(&mut self, arm: Arm) {
        let of = self.calls.get_mut(&arm).expect("it asked for nothing yet");
        of.1 += 1;
        for lane in self.lanes.values_mut() {
            lane.moves(arm, *of);
        }
    }

    /// How often the share of a lane is halved: once for each act, and for each time that the page took the same. What a person does
    /// first on the page that is there is as near as what the page does by itself. What parted from a visitor
    /// who was here before has half a share, as what is one act deeper. Of a timer that comes to nothing it is halved each time its turns have doubled.
    fn halves((acts, kind, repeats): Of) -> usize {
        let of_visitor = usize::from(kind == Kind::Items && acts == 0);
        (acts - usize::from(kind == Kind::Act) + of_visitor + repeats as usize).min(32)
    }

    fn lane_of(&self, item: &Item) -> Of {
        let (call, of) = (item.rank().call, item.lane());
        let kind = match call {
            _ if item.is_attack() => Kind::Attack,
            _ if item.rank().is_on_way => Kind::Way,
            _ if item.rank().only_ticks() => return (0, Kind::Timer, item.rank().ticks.ilog2()),
            Some(arm) if self.calls.contains_key(&arm) => Kind::Call,
            Some(_) => Kind::Called,
            None if of.is_visits_with_acts => Kind::Act,
            None if of.has_items => Kind::Items,
            None => Kind::Path,
        };
        // A call that nobody made is no act of somebody, and what comes of it is there for that alone.
        let is_calls = matches!(kind, Kind::Call | Kind::Called);
        (of.steps - usize::from(is_calls), kind, of.repeats)
    }

    pub fn arm(&mut self, to: To) -> Arm {
        let next = self.served.len() as u32;
        let arm = *self.numbers.entry(to).or_insert(next);
        if arm == next {
            self.served.push(0);
        }
        arm
    }

    /// The fewest acts that one of those that wait has.
    pub fn acts(&self) -> Option<usize> {
        let mut lanes = self.lanes.iter().filter(|(of, _)| self.has_waiting(**of));
        let least = lanes.next().map(|((acts, ..), _)| *acts);
        least
            .into_iter()
            .chain(self.owed.iter().map(|item| item.lane().steps))
            .min()
    }

    /// How many arms there are and how many of them had a turn: those of questions, and those of acts.
    pub fn arms(&self) -> [[usize; 2]; 2] {
        let mut all = [[0; 2]; 2];
        for (to, arm) in &self.numbers {
            let of = match to {
                To::Question(..) => &mut all[0],
                To::Message(_) | To::Serve(..) | To::Click(..) | To::Fill(..) => &mut all[1],
                To::Site(_)
                | To::Reply(_)
                | To::Item(_)
                | To::Call(_)
                | To::InPlace(..)
                | To::Inside(..)
                | To::Again(..) => {
                    continue;
                }
            };
            of[0] += 1;
            of[1] += usize::from(self.served[*arm as usize] > 0);
        }
        all
    }

    /// How much work the lane had that had the last turn, before it: what one is to have that comes new.
    pub fn now(&self) -> u64 {
        self.now
    }

    pub fn is_empty(&self) -> bool {
        self.acts().is_none()
    }

    /// The lane, which saved nothing up if it had nothing waiting.
    fn lane(&mut self, of: Of) -> &mut Lane {
        let lane = self.lanes.entry(of).or_default();
        if lane.waiting.is_empty() {
            lane.had = lane.had.max(self.now);
        }
        lane
    }

    /// Puts it into the lane by its place there.
    fn places(&mut self, of: Of, number: u64, item: Item) {
        if let Some(question) = item.question() {
            self.sides.insert((question, number), of);
        }
        self.lane(of);
        let lane = self.lanes.get_mut(&of).expect("just made");
        match (of.1, item.rank().call) {
            (Kind::Call, Some(arm)) => {
                lane.put_call(number, item, arm, self.calls[&arm]);
            }
            _ => lane.put(number, item, &self.served),
        }
    }

    /// Those that are left of them wait in this lane, by the first.
    fn stand(&mut self, of: Of, all: Box<Rounds>) {
        if let Some(number) = all.first().map(|of| of.number) {
            let item = Item::Rounds(all);
            self.ends.put((of, number), &item);
            self.places(of, number, item);
        }
    }

    /// Takes the first of several that wait as one, and the others wait on where they did.
    fn parts(&mut self, item: Item) -> Item {
        if let Some(came) = item.rank().came.filter(|_| item.is_gone()) {
            self.ends.take(came, &item);
        }
        match item {
            Item::Rounds(mut all) => {
                let first = all.take().expect("one of them waits");
                self.stand(self.last, all);
                Item::Gone(first.into())
            }
            item => item,
        }
    }

    /// Puts a side that went to those of its path that wait for the same arm, or gives it back where none does.
    fn joins(&mut self, of: Of, number: u64, item: Item) -> Option<Item> {
        let gone = match item {
            Item::Gone(gone) if gone.is_side(number) => gone,
            item => return Some(item),
        };
        let others = self.ends.find(&gone).filter(|(lane, _)| *lane == of);
        let others = others.and_then(|(_, first)| {
            let others = self.lanes.get_mut(&of)?.waiting.get_mut(&first)?;
            let is_its = others.side(first)?.is_beside(&gone);
            is_its.then_some((first, others))
        });
        let Some((first, others)) = others else {
            let item = Item::Gone(gone);
            self.ends.put((of, number), &item);
            return Some(item);
        };
        self.ends.take(first, others);
        let is_calls = of.1 == Kind::Call;
        let (rank, question) = (others.rank().clone(), others.question());
        let mut all = match std::mem::replace(others, Item::None) {
            Item::Rounds(all) => all,
            Item::Gone(one) => Rounds::of(*one, first, is_calls).into(),
            _ => unreachable!("a side stands there"),
        };
        all.put(*gone, number);
        if all.first().is_some_and(|of| of.number == first) {
            *others = Item::Rounds(all);
            self.ends.put((of, first), others);
            return None;
        }
        // Another is the first of them from now on, and the lane is never without one between the two.
        self.stand(of, all);
        let lane = self.lanes.get_mut(&of).expect("they wait there");
        lane.forgets(first, &rank, is_calls, &self.served);
        self.sides
            .remove(&(question.expect("a side has one"), first));
        None
    }

    pub fn put(&mut self, mut item: Item) {
        self.count += 1;
        if let Some(came) = item.rank().came.filter(|_| item.is_gone()) {
            self.ends.take(came, &item);
        }
        if matches!(item, Item::Rounds(_)) {
            let of = self.lane_of(&item);
            if let Item::Rounds(mut all) = item {
                all.moves(of.1 == Kind::Call);
                self.stand(of, all);
            }
            return;
        }
        let is_attack = item.is_attack();
        let rank = item.rank_mut();
        let came = *rank.came.get_or_insert(self.count);
        match rank.goes_on {
            true => _ = rank.began.get_or_insert(self.count),
            false => (rank.began, rank.acted) = (None, 0),
        }
        let number = if is_attack { came } else { self.count };
        let of = self.lane_of(&item);
        if let Some(item) = self.joins(of, number, item) {
            self.places(of, number, item);
        }
    }

    pub fn put_first(&mut self, item: Item) {
        self.owed.push_front(item);
    }

    /// The last turn took so much work, and the page made so many requests in it that no path had made.
    ///
    /// Gives the kinds of the call that had it.
    pub fn charge(&mut self, work: u64, asked: u64) -> Vec<usize> {
        let mut kinds = Vec::new();
        for stage in self.stage.take().into_iter().chain(self.beside.drain(..)) {
            self.tally.counts_work(stage, work);
            kinds.push(stage.kind());
        }
        let lane = self.lanes.entry(self.last).or_default();
        if self.last.1 == Kind::Way {
            lane.had += work << Self::halves(self.last);
            return kinds;
        }
        self.brings.counts(asked, work);
        lane.brings.counts(asked, work);
        // A page behind a sign-in is drawn for long before it asks for anything, and nothing says how far it is until then.
        let share = match self.last {
            VISITOR => 4 * SHARES,
            _ => lane.brings.share(self.brings),
        };
        lane.had += (work * 4 / share) << Self::halves(self.last);
        kinds
    }

    /// The next one. Its turn is counted.
    pub fn take(&mut self) -> Option<Turn> {
        if let Some(item) = self.owed.pop_front() {
            self.last = self.lane_of(&item);
            return Some(Turn::Of(item));
        }
        // The way to a question is nobody's turn: one of them goes on between two turns of the others.
        let is_waiting = |of: &Of| self.has_waiting(*of);
        let has = |is_way: bool| {
            self.lanes
                .keys()
                .any(|of| (of.1 == Kind::Way) == is_way && is_waiting(of))
        };
        let is_ways = has(true) && (self.last.1 != Kind::Way || !has(false));
        let lanes = self.lanes.iter();
        let lanes = lanes.filter(|(of, _)| (of.1 == Kind::Way) == is_ways && is_waiting(of));
        // By when it would have had one more: each act more is a lane of its own, which would else go on at once.
        let next = |(of, lane): &(&Of, &Lane)| lane.had + (TURN << Self::halves(**of));
        let next = lanes.min_by_key(next).map(|(of, lane)| (*of, lane.had));
        let (last, had) = next?;
        self.last = last;
        if !is_ways {
            self.now = had;
        }
        match self.last.1 {
            Kind::Call => return Some(self.next_call()),
            Kind::Visitor => return Some(Turn::Visitor),
            _ => {}
        }
        let lane = self.lanes.get_mut(&self.last).expect("it was found");
        let (item, arm) = lane.take().expect("something waits there");
        let mut item = self.parts(item);
        if let Some(question) = item.question() {
            let is_here = |of: &Of, number| self.lanes[of].waiting.contains_key(&number);
            let all = self.sides_of(question);
            let gone: Vec<_> = all.filter(|(number, of)| !is_here(of, *number)).collect();
            for (number, _) in gone {
                self.sides.remove(&(question, number));
            }
        }
        let rank = item.rank_mut();
        // What the page does at an act is one turn, however long it is.
        if rank.goes_on {
            rank.acted += 1;
            return Some(Turn::Of(item));
        }
        rank.turns += 1;
        if let Some(arm) = arm {
            let chosen = rank.arms.iter().position(|of| *of == arm);
            rank.chosen = chosen.expect("it stood under its arms");
            self.serve(arm);
        }
        Some(Turn::Of(item))
    }

    fn serve(&mut self, arm: Arm) {
        let had = &mut self.served[arm as usize];
        *had += 1;
        for lane in self.lanes.values_mut() {
            if lane.arms.remove(&(*had - 1, arm)) {
                lane.arms.insert((*had, arm));
            }
            lane.warm.serves(arm, *had);
        }
    }

    /// The path that was asked this is made again, and comes by the question: those of its sides that went are there again, if one that has kept its
    /// world stands behind them. `side` makes one of it.
    pub fn comes_by(&mut self, question: u32, mut side: impl FnMut(&Gone) -> Item) {
        let all: Vec<_> = self.sides_of(question).collect();
        for (number, of) in all {
            let lane = self.lanes.get_mut(&of).expect("it waited there");
            let last = lane.warm.last();
            let Some(item) = lane.waiting.get_mut(&number) else {
                self.sides.remove(&(question, number));
                continue;
            };
            let rank = item.rank();
            let first = rank.arms.first();
            let arm = first.map(|arm| (self.served[*arm as usize], *arm));
            let place = (rank.asked + rank.led, number);
            if let Some(arm) = arm.filter(|(served, _)| last > Some((*served, place))) {
                self.ends.take(number, item);
                let others = match std::mem::replace(item, Item::None) {
                    Item::Gone(gone) => {
                        *item = side(&gone);
                        None
                    }
                    Item::Rounds(mut all) => {
                        *item = side(&all.take().expect("one of them waits"));
                        Some(all)
                    }
                    _ => unreachable!("its world went"),
                };
                lane.warm.for_arm(arm, place);
                self.sides.remove(&(question, number));
                if let Some(others) = others {
                    self.stand(of, others);
                }
            }
        }
    }

    fn sides_of(&self, question: u32) -> impl Iterator<Item = (u64, Of)> {
        let all = self.sides.range((question, 0)..=(question, u64::MAX));
        all.map(|((_, number), of)| (*number, *of))
    }

    /// Whether [`Queue::comes_by`] has any to look at.
    pub fn has_sides(&self, question: u32) -> bool {
        self.sides_of(question).next().is_some()
    }

    /// Lets the worlds go of those that wait, those first that have their turn last, until there is room.
    pub fn let_go(&mut self, mut has_room: impl FnMut() -> bool) -> bool {
        // Each lane has its share of the work, so the last of the longest waits longest.
        while let Some((of, lane)) = (self.lanes.iter_mut()).max_by_key(|(_, lane)| lane.warm.len())
            && let Some(number) = lane.warm.pop_last()
        {
            let of = *of;
            let item = lane.waiting.get_mut(&number).expect("it waits here");
            item.let_go();
            let item = std::mem::replace(item, Item::None);
            let rank = item.rank().clone();
            let item = self.joins(of, number, item);
            let lane = self.lanes.get_mut(&of).expect("it waits there");
            let place = lane.waiting.get_mut(&number).expect("it waits here");
            match (item, &place) {
                (Some(item), _) => {
                    if let Some(question) = item.question() {
                        self.sides.insert((question, number), of);
                    }
                    *place = item;
                }
                (None, Item::None) => {
                    lane.forgets(number, &rank, of.1 == Kind::Call, &self.served);
                }
                // It is the first of its path's now.
                (None, _) => {}
            }
            if has_room() {
                return true;
            }
        }
        false
    }

    /// The same of those that go on before all others.
    pub fn lets_owed_go(&mut self, mut has_room: impl FnMut() -> bool) -> bool {
        self.owed
            .iter_mut()
            .rev()
            .filter(|item| !item.is_gone())
            .any(|item| {
                item.let_go();
                has_room()
            })
    }
}
