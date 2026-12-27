//! In which order the paths of a page run, and the searches for the texts that lead them: docs/scheduler-policy.md.
//!
//! What waits is in a lane by how many acts of others its path has, the attacks apart; the lanes share the work. In a lane each item is there
//! for an arm: an answer at a place in the page's code, an act on an element of a kind, or a place that an attacker's text comes to. The arm
//! that had the fewest turns goes first. It is an order: each turn that an arm has makes what else waits for it later, and nothing is
//! dropped.
//!
//! Each step is of the logarithm of how many wait: an item stands under its arms, and an arm in the order by its turns.

use crate::attack::Site;
use crate::explorer::Item;
use crate::way::Way;
use renderer_base::hash::Seeded;
use renderer_js::store::Name;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::rc::Rc;

/// The number of one of `To`.
pub(crate) type Arm = u32;

/// The work that a turn may have, as the product gives it.
const TURN: u64 = 1000;

/// What a turn costs beside its work, in units of that: docs/scheduler-policy.md, "What a unit of work costs".
pub(crate) const BESIDE: u64 = 400;

/// How many turns an attack has before those that had none go on.
///
/// A placeholder: a proof on the pages of the tests takes fewer.
const ATTACK: u32 = 16;

/// What an arm is an answer to.
#[derive(PartialEq, Eq, Hash)]
pub(crate) enum To {
    /// A question at a place in the page's code, with yes or no.
    Question((u32, u32), bool),
    /// Where the page takes a message, in this round of acts: one that is loaded further does something else.
    Message(u32),
    /// Where it takes a click, on an element of this kind.
    Click(Name, u32),
    /// A place where an attacker's text comes to what may run it.
    Site(Rc<Site>),
    /// A call of the function of this code, which nothing in the page was seen to do.
    Call(u32),
    /// A made up reply to a request of this method and address without its query.
    Reply(Name),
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
    /// How many questions its path was asked.
    pub asked: u32,
    /// How many arms it was led to one behind the other. A text that is led on and on, as one of ever more members, has what was asked
    /// before, so that no question counts it.
    led: u32,
    /// How many turns it had, which stand for those of an arm where it has none.
    pub turns: u32,
    /// When it was put here first.
    came: Option<u64>,
}

impl Rank {
    pub fn of(arms: Rc<[Arm]>, way: &Way) -> Rank {
        Rank {
            arms,
            asked: way.questions(),
            ..Rank::default()
        }
    }

    /// Of what goes before all that its arm had no turn of yet, or, where it is not `first`, among them.
    pub fn before_others(first: bool) -> Rank {
        Rank {
            brought: first,
            ..Rank::default()
        }
    }

    /// The same for this arm, which had no turn yet.
    pub fn of_arm(&self, arm: Arm) -> Rank {
        Rank {
            arms: [arm].into(),
            brought: self.brought,
            ..Rank::default()
        }
    }

    /// Of an arm that a path of this place comes to.
    pub fn behind(&self, arm: Arm, way: &Way) -> Rank {
        Rank {
            led: self.led + 1,
            ..Rank::of([arm].into(), way)
        }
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
    /// Who came to something new in the last turn, by how often the arm had been served then, and by its place in the arm.
    fresh: BTreeSet<(u32, Place)>,
    /// Who is there for an arm. One of those that had several may have gone by another.
    by_arm: HashMap<Arm, BTreeSet<Place>, Seeded>,
    /// The arms that somebody is there for, by their turns.
    arms: BTreeSet<(u32, Arm)>,
    /// Who is there for none, by its own turns.
    others: BTreeSet<(u32, Place)>,
    /// How much work it had, twice as much for each act.
    had: u64,
}

/// Among those of an arm: how far the path is from the first, or how often the attack had its turns, and the number.
type Place = (u32, u64);

/// How many acts, and what for.
type Of = (usize, Kind);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
enum Kind {
    #[default]
    Path,
    /// A path with a call that nothing in the page was seen to do.
    Uncalled,
    Attack,
}

fn lane_of(item: &Item) -> Of {
    let kind = match (item.is_attack(), item.is_uncalled()) {
        (true, _) => Kind::Attack,
        (_, true) => Kind::Uncalled,
        _ => Kind::Path,
    };
    (item.steps(), kind)
}

#[derive(Default)]
pub(crate) struct Queue {
    /// Those whose worlds had gone and were made again: they go on before all others.
    owed: VecDeque<Item>,
    lanes: BTreeMap<Of, Lane>,
    /// The one that had the last turn, and how much work it had before.
    last: Of,
    now: u64,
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
    fn put(&mut self, number: u64, item: Item, served: &[u32]) {
        let rank = item.rank();
        let place = match item.is_attack() {
            // The oldest at a place of the page goes on first: once it has run its program there the others need not.
            true => (rank.turns / ATTACK, number),
            false => (rank.asked + rank.led, number),
        };
        let least = rank.arms.iter().map(|arm| served[*arm as usize]).min();
        if rank.brought && !item.is_attack() {
            self.fresh.insert((least.unwrap_or(rank.turns), place));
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
        self.waiting.insert(number, item);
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
        let item = self.waiting.remove(&number).expect("it is still here");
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
        let lanes = self.lanes.iter();
        let mut lanes = lanes.filter(|(_, lane)| !lane.waiting.is_empty());
        let least = lanes.next().map(|((acts, _), _)| *acts);
        least
            .into_iter()
            .chain(self.owed.iter().map(Item::steps))
            .min()
    }

    /// How many arms there are and how many of them had a turn: those of questions, and those of acts.
    pub fn arms(&self) -> [[usize; 2]; 2] {
        let mut all = [[0; 2]; 2];
        for (to, arm) in &self.numbers {
            let of = match to {
                To::Question(..) => &mut all[0],
                To::Message(_) | To::Click(..) => &mut all[1],
                To::Site(_) | To::Reply(_) | To::Call(_) => continue,
            };
            of[0] += 1;
            of[1] += usize::from(self.served[*arm as usize] > 0);
        }
        all
    }

    pub fn is_empty(&self) -> bool {
        self.acts().is_none()
    }

    pub fn put(&mut self, mut item: Item) {
        self.count += 1;
        let is_attack = item.is_attack();
        let came = *item.rank_mut().came.get_or_insert(self.count);
        let number = if is_attack { came } else { self.count };
        let lane = self.lanes.entry(lane_of(&item)).or_default();
        // One that had nothing waiting saved nothing up.
        if lane.waiting.is_empty() {
            lane.had = lane.had.max(self.now);
        }
        lane.put(number, item, &self.served);
    }

    pub fn put_first(&mut self, item: Item) {
        self.owed.push_front(item);
    }

    /// The last turn took so much work.
    pub fn charge(&mut self, work: u64) {
        let lane = self.lanes.entry(self.last).or_default();
        lane.had += work << self.last.0.min(32);
    }

    /// The next one. Its turn is counted.
    pub fn take(&mut self) -> Option<Item> {
        if let Some(item) = self.owed.pop_front() {
            self.last = lane_of(&item);
            return Some(item);
        }
        let lanes = self.lanes.iter();
        let lanes = lanes.filter(|(_, lane)| !lane.waiting.is_empty());
        // By when it would have had one more: each act more is a lane of its own, which would else go on at once.
        let next = |((acts, _), lane): &(&Of, &Lane)| lane.had + (TURN << (*acts).min(32));
        let next = lanes.min_by_key(next).map(|(of, lane)| (*of, lane.had));
        (self.last, self.now) = next?;
        let lane = self.lanes.get_mut(&self.last).expect("it was found");
        let (mut item, arm) = lane.take().expect("something waits there");
        let rank = item.rank_mut();
        rank.turns += 1;
        if let Some(arm) = arm {
            let chosen = rank.arms.iter().position(|of| *of == arm);
            rank.chosen = chosen.expect("it stood under its arms");
            self.serve(arm);
        }
        Some(item)
    }

    fn serve(&mut self, arm: Arm) {
        let had = &mut self.served[arm as usize];
        *had += 1;
        for lane in self.lanes.values_mut() {
            if lane.arms.remove(&(*had - 1, arm)) {
                lane.arms.insert((*had, arm));
            }
        }
    }

    /// Lets the worlds go of those that wait, the ones with the most acts and the youngest first, until there is room.
    pub fn let_go(&mut self, mut has_room: impl FnMut() -> bool) -> bool {
        for lane in self.lanes.values_mut().rev() {
            let mut all: Vec<_> = lane.waiting.iter_mut().collect();
            all.sort_unstable_by_key(|(number, _)| std::cmp::Reverse(**number));
            for (_, item) in all {
                item.let_go();
                if has_room() {
                    return true;
                }
            }
        }
        self.owed.iter_mut().rev().any(|item| {
            item.let_go();
            has_room()
        })
    }
}
