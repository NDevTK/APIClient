//! In which order the paths of a page run, and the searches for the texts that lead them: docs/scheduler-policy.md.
//!
//! Where a path is asked something, each answer is an arm: the place in the page's code, and yes or no. What waits is there for an arm that
//! no path took, or goes on from one. First comes what stands for an arm that was served least beside one of the arms that its path took
//! before: a new arm is new beside all of them, and one that is old may still be new beside another. Of two that are alike in that the one
//! whose path was asked less comes first, and then the older. It is an order: each turn that an arm has makes it later, and nothing is
//! dropped.

use crate::counts::Counts;
use crate::explorer::Item;
use crate::trail::Trail;
use renderer_base::hash::Seeded;
use std::collections::{BTreeMap, HashMap, VecDeque};

/// An answer at a place in the page's code, by its number.
pub(crate) type Arm = u32;

/// The arms that a path took, each once.
#[derive(Clone, Default)]
pub(crate) struct Met {
    known: Counts,
    all: Trail<Arm>,
}

impl Met {
    pub fn take(&mut self, arm: Arm) {
        if self.known.get(arm) == 0 {
            self.known.set(arm, 1);
            self.all = self.all.with(arm);
        }
    }
}

/// What the place of an item in the order is found by.
#[derive(Clone, Default)]
pub(crate) struct Rank {
    /// The arm that it is there for. None for what is there for none: a path from the page's start, or an attack.
    pub arm: Option<Arm>,
    pub met: Met,
    /// How many questions its path was asked.
    pub asked: u32,
    /// How many turns it had, which stand for those of an arm where it has none.
    pub turns: u32,
}

/// The least that the arm was served beside another, how much its path was asked, and when the item came.
type Place = (u32, u32, u64);

#[derive(Default)]
pub(crate) struct Queue {
    /// Those whose worlds had gone and were made again: they go on before all others.
    owed: VecDeque<Item>,
    /// At the place that each had when it was looked at last. It has only become later since.
    waiting: BTreeMap<Place, Item>,
    count: u64,
    numbers: HashMap<((u32, u32), bool), Arm, Seeded>,
    /// How many turns an arm had, and how many beside each other arm of its path.
    served: HashMap<Arm, u32, Seeded>,
    beside: HashMap<(Arm, Arm), u32, Seeded>,
}

impl Queue {
    pub fn arm(&mut self, place: (u32, u32), answer: bool) -> Arm {
        let next = self.numbers.len() as u32;
        *self.numbers.entry((place, answer)).or_insert(next)
    }

    /// How many arms there are, and how many of them had a turn.
    pub fn arms(&self) -> [usize; 2] {
        [self.numbers.len(), self.served.len()]
    }

    pub fn is_empty(&self) -> bool {
        self.owed.is_empty() && self.waiting.is_empty()
    }

    pub fn put(&mut self, item: Item) {
        self.count += 1;
        let place = self.place(item.rank(), self.count);
        self.waiting.insert(place, item);
    }

    pub fn put_first(&mut self, item: Item) {
        self.owed.push_front(item);
    }

    /// The next one. Its turn is counted.
    pub fn take(&mut self) -> Option<Item> {
        if let Some(item) = self.owed.pop_front() {
            return Some(item);
        }
        loop {
            let (was, mut item) = self.waiting.pop_first()?;
            let is = self.place(item.rank(), was.2);
            let next = self.waiting.first_key_value();
            if next.is_some_and(|(next, _)| *next < is) {
                self.waiting.insert(is, item);
                continue;
            }
            self.serve(item.rank_mut());
            return Some(item);
        }
    }

    fn place(&self, rank: &Rank, came: u64) -> Place {
        let Some(arm) = rank.arm else {
            return (rank.turns, 0, came);
        };
        let mut least = self.served.get(&arm).copied().unwrap_or(0);
        for other in rank.met.all.iter().filter(|other| **other != arm) {
            if least == 0 {
                break;
            }
            let beside = self.beside.get(&(*other, arm)).copied();
            least = least.min(beside.unwrap_or(0));
        }
        (least, rank.asked, came)
    }

    fn serve(&mut self, rank: &mut Rank) {
        rank.turns += 1;
        let Some(arm) = rank.arm else {
            return;
        };
        *self.served.entry(arm).or_default() += 1;
        for other in rank.met.all.iter().filter(|other| **other != arm) {
            *self.beside.entry((*other, arm)).or_default() += 1;
        }
    }

    /// All of them, the one that would come last first.
    pub fn items(&mut self) -> impl Iterator<Item = &mut Item> {
        self.waiting
            .values_mut()
            .rev()
            .chain(self.owed.iter_mut().rev())
    }
}
