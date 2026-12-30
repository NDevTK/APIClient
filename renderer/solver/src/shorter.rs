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
use crate::attack::Attack;
use crate::explorer::{Aim, Explorer, Here, Item, Waiting};
use crate::queue::Rank;
use crate::stand::Stand;
use crate::table::Table;
use crate::way::{Later, Way};
use renderer_base::Text;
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

/// The text with `to` in each place of `from`, if it has one.
pub(crate) fn respelled(text: &Text, from: &Text, to: &Text) -> Option<Text> {
    let [text, from, to] = [text, from, to].map(ToString::to_string);
    text.contains(&from)
        .then(|| Text::from(&text.replace(&from, &to)[..]))
}

impl Explorer<'_> {
    /// The attack fired with its signs as escapes, which a page may have asked for and mostly does not. It runs once more with them as they are, and is
    /// stated so where that fires.
    pub(crate) fn tries_plain(&mut self, here: &Here, attack: &Attack, count: usize) {
        let Some(mut plain) = attack.plain(count) else {
            return;
        };
        let mut texts = Table::default();
        let mut is_there = false;
        for of in here.way.read() {
            let held = respelled(&of.held, &attack.payload, &plain.payload);
            is_there |= held.is_some();
            texts.set(of.name.0, held.unwrap_or_else(|| of.held.clone()));
        }
        if !is_there {
            return;
        }
        let mut way = here.way.start(Later::of(texts));
        way.is_led = true;
        let rank = Rank::of(Rc::default(), &here.way);
        plain.rank = rank.clone();
        self.queue.put(Item::World(Box::new(Waiting {
            stand: Stand::start(way),
            from: u32::MAX,
            others: here.way.asked(),
            aim: Some(Aim::attack(plain)),
            rank,
        })));
    }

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
                stand: Stand::start(way),
                from: u32::MAX,
                others: here.way.asked(),
                aim: Some(aim(rank.clone())),
                rank,
            })));
        }
    }
}
