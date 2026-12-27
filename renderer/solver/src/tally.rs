//! What the calls brought that nothing in a page made, by why each was made and how long it went on: docs/scheduler-policy.md. The next turn
//! goes to the one of which that says the most.

use std::collections::BTreeSet;

/// How many reasons there are: see `uncalled::For::kind`.
pub(crate) const KINDS: usize = 4;

/// That of the calls of functions which name an address.
pub(crate) const NAMES: usize = 3;

/// How many stages there are: the first turn, and then each time three times as many as all before it, the last of them without an end.
const STAGES: usize = 8;

/// The most work of a turn, as the product gives it.
const TURN: f64 = 1000.0;

/// Where a call stands: why it was made, and how many turns it had.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Stage {
    is_led: bool,
    kind: u8,
    of: u8,
}

/// How many requests came of how much work.
#[derive(Clone, Copy, Default)]
struct Brought {
    requests: u32,
    work: u64,
}

#[derive(Default)]
pub(crate) struct Tally([[[Brought; STAGES]; KINDS]; 2]);

impl Stage {
    /// `is_led`: its first path is at its end, and one goes on that was led to another arm.
    pub fn of(kind: usize, is_led: bool, turns: u32) -> Stage {
        let of = (u32::BITS - turns.leading_zeros()).div_ceil(2) as usize;
        debug_assert!(kind < KINDS, "{kind} is no reason");
        Stage {
            kind: kind as u8,
            is_led,
            of: of.min(STAGES - 1) as u8,
        }
    }
}

impl Tally {
    /// What is counted for a call of that kind, which is counted for those that are called for themselves too where it is of one that stands
    /// beside another: without such a one there is none beside it.
    fn counts(&mut self, stage: Stage, count: impl Fn(&mut Brought)) {
        let of = usize::from(stage.of);
        let kind = usize::from(stage.kind);
        for kind in BTreeSet::from([if kind == NAMES { NAMES } else { 0 }, kind]) {
            count(&mut self.0[usize::from(stage.is_led)][kind][of]);
        }
    }

    pub fn counts_work(&mut self, stage: Stage, work: u64) {
        self.counts(stage, |of| of.work += work);
    }

    pub fn counts_request(&mut self, stage: Stage) {
        self.counts(stage, |of| of.requests += 1);
    }

    /// How many requests came of a unit of work where one of the kind went on from the stage, to the end of that stage or of a later one,
    /// whichever says the most. One request more than came is taken to come of the turns of a single call, so that what nobody tried yet is
    /// tried, and a longer way later than a shorter one.
    pub fn value(&self, stage: Stage) -> f64 {
        let (mut requests, mut work, mut most) = (1.0, 0.0, 0.0);
        let all = self.0[usize::from(stage.is_led)][usize::from(stage.kind)].iter();
        for (i, brought) in all.enumerate().skip(usize::from(stage.of)) {
            requests += f64::from(brought.requests);
            work += brought.work as f64;
            most = f64::max(most, requests / (work + TURN * f64::from(1 << (2 * i))));
        }
        most
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What nothing is known of goes by its turns, and one whose kind asks late goes on where one of another kind does not.
    #[test]
    fn values() {
        let mut tally = Tally::default();
        let value =
            |tally: &Tally, kind, is_led, turns| tally.value(Stage::of(kind, is_led, turns));
        assert!(value(&tally, 0, false, 0) > value(&tally, 0, false, 1));
        assert!(value(&tally, 0, false, 1) > value(&tally, 0, false, 8));
        for kind in [1, 2] {
            for turns in [0, 1, 9] {
                tally.counts_work(Stage::of(kind, false, turns), 100_000);
            }
        }
        assert_eq!(value(&tally, 1, false, 1), value(&tally, 2, false, 1));
        let before = value(&tally, 0, false, 0);
        for _ in 0..50 {
            tally.counts_request(Stage::of(1, false, 9));
        }
        assert!(value(&tally, 1, false, 0) > value(&tally, 2, false, 0));
        assert!(value(&tally, 1, false, 9) > value(&tally, 1, false, 1));
        // One that is called for itself has others beside it.
        assert!(value(&tally, 0, false, 0) > before);
        // What the first paths bring says nothing of those that were led elsewhere.
        assert_eq!(value(&tally, 1, true, 9), value(&tally, 2, true, 9));
    }
}
