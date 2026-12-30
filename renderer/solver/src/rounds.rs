//! The sides of one path that wait for the same answer at the same place without their worlds. A path that goes round a loop leaves one behind at each
//! round, and all of them are the path as it was further back: the last has what each is made of, and an earlier one is told by how far the path was.

use crate::explorer::Item;
use crate::gone::Gone;
use crate::queue::{Of, Rank};
use crate::station::Station;
use renderer_base::hash::Seeded;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

/// What a side has that the last of them has not. Beside this a round costs what the path itself keeps of its question.
#[derive(Clone)]
pub(crate) struct Round {
    pub question: u32,
    /// How many questions the path was asked before, and how many of the answers it was told.
    pub answers: u32,
    pub told: u32,
    /// Its place in the order: see [`Rank`].
    pub asked: u32,
    pub led: u32,
    pub number: u64,
    /// What the page had done by then, and the last station on the way.
    pub work: u64,
    pub station: Option<Rc<Station>>,
}

pub(crate) struct Rounds {
    /// The one behind most questions. It waits here like any other, by its `Round`, and stays when its turn was.
    last: Gone,
    /// In the order of their turns, of which there is one at the least.
    all: VecDeque<Round>,
    /// The rank of the first of them.
    first: Rank,
    /// How many questions the path had been asked at the first of all that were here, and the one at the same place before that: see [`Gone::previous`].
    begins: (u32, Option<u32>),
    /// Whether they wait for the turns of a call, where of two the later one is first: see [`Rounds::place`].
    is_calls: bool,
}

impl Rounds {
    /// `is_calls`: of the lane that it waits in.
    pub fn of(gone: Gone, number: u64, is_calls: bool) -> Rounds {
        let round = gone.round(number);
        Rounds {
            begins: (round.answers, gone.previous()),
            all: [round].into(),
            first: gone.rank.clone(),
            last: gone,
            is_calls,
        }
    }

    /// Where the side stands among those of its arm: the order of `Lane::by_arm`, or that of `Lane::by_call`.
    fn place(&self, of: &Round) -> (u32, u64) {
        match self.is_calls {
            true => (of.led, u64::MAX - of.number),
            false => (of.asked + of.led, of.number),
        }
    }

    /// The side is the same path as these, further on or further back.
    pub fn put(&mut self, gone: Gone, number: u64) {
        let round = gone.round(number);
        if round.answers < self.begins.0 {
            self.begins = (round.answers, gone.previous());
        }
        let place = self.place(&round);
        let at = self.all.partition_point(|of| self.place(of) < place);
        self.all.insert(at, round);
        if gone.is_behind(&self.last) {
            self.last = gone;
        }
        self.ranks();
    }

    fn ranks(&mut self) {
        if let Some(first) = self.all.front() {
            self.first.stands(first);
        }
    }

    /// The first of them, or `None` where all had their turns.
    pub fn first(&self) -> Option<&Round> {
        self.all.front()
    }

    pub fn take(&mut self) -> Option<Gone> {
        let round = self.all.pop_front()?;
        self.ranks();
        Some(self.last.at(round))
    }

    /// They wait in another lane from now on.
    pub fn moves(&mut self, is_calls: bool) {
        self.is_calls = is_calls;
        let mut all: Vec<Round> = std::mem::take(&mut self.all).into();
        all.sort_unstable_by_key(|of| self.place(of));
        self.all = all.into();
        self.ranks();
    }

    pub fn side(&self) -> &Gone {
        &self.last
    }

    pub fn rank(&self) -> &Rank {
        &self.first
    }
}

impl Item {
    /// Whether it is without what it was made of.
    pub fn is_gone(&self) -> bool {
        matches!(self, Item::Gone(_) | Item::Rounds(_))
    }

    /// A side that had no turn, with which others of its path may stand. `number`: that of the item.
    pub fn side(&self, number: u64) -> Option<&Gone> {
        match self {
            Item::Gone(gone) => gone.is_side(number).then_some(gone),
            Item::Rounds(all) => Some(all.side()),
            _ => None,
        }
    }

    /// The question of the last of the sides that it is, and the one before the first at the same place.
    fn ends(&self) -> Option<(u32, Option<u32>)> {
        match self {
            Item::Gone(gone) => Some((gone.question()?, gone.previous())),
            Item::Rounds(all) => Some((all.last.question()?, all.begins.1)),
            _ => None,
        }
    }
}

/// Where the item waits that a side goes on from, or that goes on from it: by its lane and its number.
#[derive(Default)]
pub(crate) struct Ends {
    /// By the question of its last side.
    behind: HashMap<u32, (Of, u64), Seeded>,
    /// By the question before its first.
    before: HashMap<u32, (Of, u64), Seeded>,
}

impl Ends {
    /// The item that the side may stand with.
    pub fn find(&self, gone: &Gone) -> Option<(Of, u64)> {
        let behind = gone.previous().and_then(|of| self.behind.get(&of));
        let before = || self.before.get(&gone.question()?);
        behind.or_else(before).copied()
    }

    pub fn put(&mut self, at: (Of, u64), item: &Item) {
        if let Some((last, previous)) = item.ends() {
            self.behind.insert(last, at);
            if let Some(previous) = previous {
                self.before.insert(previous, at);
            }
        }
    }

    /// The item of this number is no more what it was put as.
    pub fn take(&mut self, number: u64, item: &Item) {
        let Some((last, previous)) = item.ends() else {
            return;
        };
        let is_its = |at: Option<&(Of, u64)>| at.is_some_and(|at| at.1 == number);
        if is_its(self.behind.get(&last)) {
            self.behind.remove(&last);
        }
        if let Some(previous) = previous.filter(|of| is_its(self.before.get(of))) {
            self.before.remove(&previous);
        }
    }
}
