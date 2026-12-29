//! Those of a lane that have their world, by who of them has its turn last, as far as that is known: those go first where memory is short.

use crate::queue::{Arm, Place};
use renderer_base::hash::Seeded;
use std::collections::{BTreeSet, HashMap};

/// Where one stands that is there for no arm that is counted by its turns: the greatest goes first.
pub(crate) type Behind = (u32, u64, u64);

#[derive(Default)]
pub(crate) struct Warm {
    /// Each where it stands.
    all: HashMap<u64, Result<(Arm, Place), Behind>, Seeded>,
    by_arm: HashMap<Arm, BTreeSet<Place>, Seeded>,
    /// The arms by their turns. One that nobody here is there for any more may still be among them.
    arms: BTreeSet<(u32, Arm)>,
    others: BTreeSet<Behind>,
}

impl Warm {
    pub fn len(&self) -> usize {
        self.all.len()
    }

    /// It is there for this arm, which had so many turns.
    pub fn for_arm(&mut self, (served, arm): (u32, Arm), place: Place) {
        self.all.insert(place.1, Ok((arm, place)));
        self.by_arm.entry(arm).or_default().insert(place);
        self.arms.insert((served, arm));
    }

    pub fn other(&mut self, number: u64, behind: Behind) {
        self.all.insert(number, Err(behind));
        self.others.insert(behind);
    }

    /// It is here no more, or lets its world go.
    pub fn leaves(&mut self, number: u64) {
        match self.all.remove(&number) {
            Some(Ok((arm, place))) => {
                let all = self.by_arm.get_mut(&arm).expect("it stood under its arm");
                all.remove(&place);
                if all.is_empty() {
                    self.by_arm.remove(&arm);
                }
            }
            Some(Err(behind)) => _ = self.others.remove(&behind),
            None => {}
        }
    }

    /// The arm had one more turn, so many now.
    pub fn serves(&mut self, arm: Arm, served: u32) {
        if self.arms.remove(&(served - 1, arm)) {
            self.arms.insert((served, arm));
        }
    }

    /// Where the last of those stands that are there for an arm.
    pub fn last(&mut self) -> Option<(u32, Place)> {
        while let Some((served, arm)) = self.arms.last() {
            if let Some(all) = self.by_arm.get(arm) {
                return all.last().map(|place| (*served, *place));
            }
            self.arms.pop_last();
        }
        None
    }

    /// Takes the one that has its turn last.
    pub fn pop_last(&mut self) -> Option<u64> {
        let last = self.last().map(|(_, place)| place.1);
        let number = last.or_else(|| self.others.last().map(|(.., number)| *number))?;
        self.leaves(number);
        Some(number)
    }
}

#[cfg(test)]
mod tests {
    use super::Warm;

    #[test]
    fn who_has_its_turn_last_goes_first() {
        let mut warm = Warm::default();
        warm.for_arm((0, 7), (5, 1));
        warm.for_arm((2, 8), (1, 2));
        warm.for_arm((2, 8), (3, 3));
        warm.other(4, (0, 0, 4));
        warm.for_arm((3, 9), (0, 5));
        warm.leaves(5);
        for served in 1..=4 {
            warm.serves(7, served);
        }
        assert_eq!(warm.len(), 4);
        let all: Vec<u64> = std::iter::from_fn(|| warm.pop_last()).collect();
        assert_eq!(all, [1, 3, 2, 4]);
    }
}
