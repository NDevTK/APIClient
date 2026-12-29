//! What the calls brought that nothing in a page made, by why each was made and how long it went on: docs/scheduler-policy.md. The next turn
//! goes to the one of which that says the most.

use crate::purpose::Purpose;
use std::collections::{BTreeSet, HashMap};

/// That of the calls of functions which make one that names an address.
pub(crate) const HOLDS: usize = 3;

/// That of the calls in the place of another that has the function's name.
pub(crate) const IN_PLACE: usize = 4;

/// That of the calls at another moment.
pub(crate) const AGAIN: usize = 5;

/// That of such calls once the function returned, as who called it goes on.
pub(crate) const RETURNED: usize = 6;

/// That of the calls in the place of another that has not.
pub(crate) const ELSEWHERE: usize = 7;

/// That of the calls of functions that nobody made: `inside.rs`.
pub(crate) const INSIDE: usize = 8;

/// The first of those of functions which name an address.
const NAMES: usize = 9;

/// That of the calls of functions which name an address, at each moment of the page for itself: one where all of them lack something says nothing
/// of the next. `is_again`: they were found elsewhere.
pub(crate) fn names_at(moment: usize, is_again: bool) -> usize {
    NAMES + 2 * moment + usize::from(is_again)
}

/// How many stages there are: the first turn, and then each time three times as many as all before it, the last of them without an end.
const STAGES: usize = 8;

/// The most work of a turn, as the product gives it.
const TURN: f64 = 1000.0;

/// How many turns the call of a function that names an address has as one, since few ask for anything before: half as many again as the 17 to 22
/// that a method of NocoDB's interface takes, whose client joins its settings anew for each request.
const WHOLE: u32 = 32;

/// How many calls of functions that name an address are taken to have asked before the first did.
///
/// A placeholder: of those of NocoDB's interface one in three asks at a moment where it can, and where one in three does, four of a hundred
/// pages would give up on them behind eight that did not.
const LIKELY: f64 = 3.0;

/// Where a call or an arm stands: what it is there for, and how many turns it had.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Stage {
    kind: Kind,
    of: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
enum Kind {
    /// A call that asked for nothing yet, by why it was made. `is_led`: its first path is at its end, and one goes on that was led to another arm.
    Call {
        is_led: bool,
        why: u16,
    },
    Arm(Purpose),
}

/// How often something came of how much work: a request of a call, and of an arm anything new.
#[derive(Clone, Copy, Default)]
struct Brought {
    times: u32,
    work: u64,
}

impl Brought {
    const NONE: Brought = Brought { times: 0, work: 0 };
}

#[derive(Default)]
pub(crate) struct Tally(HashMap<Kind, [Brought; STAGES]>);

/// The number of the stage of one that had so many turns.
fn stage(turns: u32) -> u8 {
    let of = (u32::BITS - turns.leading_zeros()).div_ceil(2) as usize;
    of.min(STAGES - 1) as u8
}

impl Stage {
    /// That of a call.
    pub fn of(why: usize, is_led: bool, turns: u32) -> Stage {
        let of = match (why == IN_PLACE || why >= NAMES) && turns < WHOLE {
            true => 0,
            false => stage(turns),
        };
        // Where a question led to the path it says little why the function was called.
        let why = if is_led { 0 } else { why };
        let why = u16::try_from(why).expect("a page has fewer moments");
        let kind = Kind::Call { is_led, why };
        Stage { kind, of }
    }

    pub fn of_arm(what: Purpose, turns: u32) -> Stage {
        let kind = Kind::Arm(what);
        let of = stage(turns);
        Stage { kind, of }
    }
}

impl Kind {
    /// Whether a function names an address and nothing was tried with it: more has to speak against it.
    fn is_likely(self) -> bool {
        let Kind::Call { why, .. } = self else {
            return false;
        };
        let why = usize::from(why);
        why == IN_PLACE || why >= NAMES && (why - NAMES).is_multiple_of(2)
    }

    /// How many turns the first stage has.
    fn first(self) -> u32 {
        match self {
            Kind::Call { why, .. } if usize::from(why) == IN_PLACE || usize::from(why) >= NAMES => {
                WHOLE
            }
            _ => 1,
        }
    }
}

impl Tally {
    /// What is counted for a call of that kind, which is counted for those that are called for themselves too where it is of one that stands
    /// beside another: without such a one there is none beside it.
    fn counts(&mut self, stage: Stage, count: impl Fn(&mut Brought)) {
        let itself = match stage.kind {
            Kind::Call { is_led, why } if usize::from(why) < HOLDS => Kind::Call { is_led, why: 0 },
            kind => kind,
        };
        for kind in BTreeSet::from([itself, stage.kind]) {
            count(&mut self.0.entry(kind).or_default()[usize::from(stage.of)]);
        }
    }

    pub fn counts_work(&mut self, stage: Stage, work: u64) {
        self.counts(stage, |of| of.work += work);
    }

    pub fn counts_new(&mut self, stage: Stage) {
        self.counts(stage, |of| of.times += 1);
    }

    /// How often something came of a unit of work where one of the kind went on from the stage, to the end of that stage or of a later one,
    /// whichever says the most. Once more than it came is taken to come of the turns of a single one, so that what nobody tried yet is
    /// tried, and a longer way later than a shorter one.
    pub fn value(&self, stage: Stage) -> f64 {
        let like = match stage.kind.is_likely() {
            true => LIKELY,
            false => 1.0,
        };
        let (mut times, mut work, mut most) = (like, 0.0, 0.0);
        let all = self.0.get(&stage.kind);
        let all = all.unwrap_or(&[Brought::NONE; STAGES]).iter();
        for (i, brought) in all.enumerate().skip(usize::from(stage.of)) {
            times += f64::from(brought.times);
            work += brought.work as f64;
            let way = match i {
                0 => stage.kind.first(),
                _ => 1 << (2 * i),
            };
            most = f64::max(most, times / (work + like * TURN * f64::from(way)));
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
            tally.counts_new(Stage::of(1, false, 9));
        }
        assert!(value(&tally, 1, false, 0) > value(&tally, 2, false, 0));
        assert!(value(&tally, 1, false, 9) > value(&tally, 1, false, 1));
        // One that is called for itself has others beside it.
        assert!(value(&tally, 0, false, 0) > before);
        // What the first paths bring says nothing of those that were led elsewhere.
        assert_eq!(value(&tally, 1, true, 9), value(&tally, 2, true, 9));
    }

    /// Of two arms that had as many turns the one of a kind whose arms brought something then stands before one of a kind whose did not, and one of a
    /// kind that nobody tried before both.
    #[test]
    fn values_of_arms() {
        let mut tally = Tally::default();
        let [good, poor] = [Purpose::Click, Purpose::Fill];
        for turn in 0..100 {
            for what in [good, poor] {
                tally.counts_work(Stage::of_arm(what, 0), 1000);
            }
            if turn % 5 == 0 {
                tally.counts_new(Stage::of_arm(good, 0));
            }
        }
        let value = |what| tally.value(Stage::of_arm(what, 0));
        assert!(value(good) > value(poor));
        assert!(value(Purpose::Message) > value(good));
    }
}
