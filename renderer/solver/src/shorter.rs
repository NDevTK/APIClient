//! The steps of a finding that it does not need. A path comes to a sink with all that was done on its way, and some of that brought nothing about: a
//! message that a listener heard and left alone, a click beside the point. So the page runs again from its start with the same texts and without
//! one of the acts, for each of them, and where the program runs all the same the finding is stated anew with what is left, and that is tried so in
//! its turn. What a step is for is known by what the page does without it.
//!
//! The same goes for a request that an attacker brings about (`attacked`), where the page is to ask for that again.
//!
//! Residual. Not covered: steps of which only two together are needed for nothing. The next diff builds: pairs, once no step alone goes. Absence shows as:
//! a finding with a click that opens something and one that closes it.

use crate::act::Act;
use crate::explorer::{Aim, Explorer, Here, Item, Waiting};
use crate::queue::Rank;
use crate::stand::Stand;
use crate::way::{Later, Way};
use std::rc::Rc;

/// What a path is to ask for with fewer steps than another did.
#[derive(Clone, Copy)]
pub(crate) struct Asks {
    /// The number of its record, and what tells that request apart.
    pub record: u32,
    pub alike: u64,
    /// Once a run is known that has not so many this one is moot.
    pub than: usize,
}

impl Way {
    /// The path from its start with the same texts, and without the act of this number, whose own sources are read no more.
    fn without(&self, at: usize, later: Later) -> Way {
        let mut way = self.start(later);
        let all = self.acts.iter().enumerate();
        let left = all.filter(|(own, _)| *own != at);
        way.due = left
            .map(|(own, act)| Act {
                // Each act is a moment by itself.
                at: act.at - u32::from(own > at),
                does: act.does.clone(),
            })
            .collect();
        way.is_led = true;
        way
    }
}

impl Explorer<'_> {
    /// `aim`: what each path is to come to.
    pub(crate) fn tries_shorter(&mut self, here: &Here, aim: impl Fn(Rank) -> Aim) {
        for (at, act) in here.way.acts.iter().enumerate() {
            // One that nobody heard is no step.
            if !act.is_done() || act.steps(self.store, &here.way).is_empty() {
                continue;
            }
            let own: Vec<_> = act.sources(self.store);
            let way = here.way.without(at, here.way.texts_but(&own));
            let rank = Rank::of(Rc::default(), &here.way);
            self.queue.put(Item::World(Box::new(Waiting {
                stand: Stand::new(way),
                from: u32::MAX,
                others: here.way.places().clone(),
                aim: Some(aim(rank.clone())),
                rank,
            })));
        }
    }
}
