//! What the calls brought that nothing in a page made, by why each was made and how long it went on: docs/scheduler-policy.md. The next turn
//! goes to the one of which that says the most.

/// How many reasons there are: see `uncalled::For::kind`.
pub(crate) const KINDS: usize = 3;

/// How many stages there are: the first turn, and then each time three times as many as all before it, the last of them without an end.
const STAGES: usize = 8;

/// The most work of a turn, as the product gives it.
const TURN: f64 = 1000.0;

/// Where a call stands: why it was made, and how many turns it had.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Stage {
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
pub(crate) struct Tally([[Brought; STAGES]; KINDS]);

impl Stage {
    pub fn of(kind: usize, turns: u32) -> Stage {
        let of = (u32::BITS - turns.leading_zeros()).div_ceil(2) as usize;
        debug_assert!(kind < KINDS, "{kind} is no reason");
        Stage {
            kind: kind as u8,
            of: of.min(STAGES - 1) as u8,
        }
    }
}

impl Tally {
    fn at(&mut self, stage: Stage) -> &mut Brought {
        &mut self.0[usize::from(stage.kind)][usize::from(stage.of)]
    }

    pub fn counts_work(&mut self, stage: Stage, work: u64) {
        self.at(stage).work += work;
    }

    pub fn counts_request(&mut self, stage: Stage) {
        self.at(stage).requests += 1;
    }

    /// How many requests came of a unit of work where one of the kind went on from the stage, to the end of that stage or of a later one,
    /// whichever says the most. One request more than came is taken to come of the turns of a single call, so that what nobody tried yet is
    /// tried, and a longer way later than a shorter one.
    pub fn value(&self, stage: Stage) -> f64 {
        let (mut requests, mut work, mut most) = (1.0, 0.0, 0.0);
        let all = self.0[usize::from(stage.kind)].iter();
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
        let value = |tally: &Tally, kind, turns| tally.value(Stage::of(kind, turns));
        assert!(value(&tally, 0, 0) > value(&tally, 0, 1));
        assert!(value(&tally, 0, 1) > value(&tally, 0, 8));
        for kind in [0, 1] {
            tally.counts_work(Stage::of(kind, 0), 100_000);
            tally.counts_work(Stage::of(kind, 1), 100_000);
            tally.counts_work(Stage::of(kind, 9), 100_000);
        }
        assert_eq!(value(&tally, 0, 1), value(&tally, 1, 1));
        for _ in 0..50 {
            tally.counts_request(Stage::of(1, 9));
        }
        assert!(value(&tally, 1, 0) > value(&tally, 0, 0));
        assert!(value(&tally, 1, 9) > value(&tally, 1, 1));
    }
}
