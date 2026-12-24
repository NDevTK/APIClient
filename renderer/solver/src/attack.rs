//! Attacks: what an attacker's text is to become where the page uses it, and what counts as one that works.
//!
//! At a use the parser says where the attacker's units stand, a program is written that leaves that place and runs, and a text
//! of the source is sought that brings it there with every answer the path took. Then the page runs with that text, and only
//! the program itself says that it ran.

use crate::breakout::breakouts;
use crate::explorer::{Aim, Explorer, Here};
use crate::fact::{Fact, Step, steps};
use crate::way::{Mark, Unforced, Way};
use renderer_base::Text;
use renderer_heap::Value;
use renderer_js::store::Store;
use renderer_js::unknown::{self, Holds};
use renderer_js::{origin, text};
use renderer_page::source::Class;
use renderer_string_domain::{Place, Test};

/// What a path is to do that an attack's text leads.
pub(crate) struct Attack {
    /// Where the page uses the text.
    pub sink: &'static str,
    /// What its program calls `fired` with.
    pub number: i32,
    /// What has to stand in the text that is used.
    pub payload: Text,
}

/// An attack that ran its program on a page whose every step was its own.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Finding {
    pub sink: &'static str,
    /// What the attacker sets: each source by its name and the text it holds.
    pub steps: Vec<(String, String)>,
}

impl Finding {
    /// `None` where a text of the path is none that an attacker sets, or nothing was set at all.
    fn of(store: &Store, path: &Unforced<'_>, sink: &'static str) -> Option<Finding> {
        let steps = path.attack().filter(|steps| !steps.is_empty())?;
        let named = steps
            .into_iter()
            .map(|(source, text)| (store.text(source).to_string(), text.to_string()));
        Some(Finding {
            sink,
            steps: named.collect(),
        })
    }
}

impl Explorer<'_> {
    /// A script writes `text` into the document. Each attack on it is sought by itself; the page goes on as it would.
    pub(crate) fn write(&mut self, here: &Here, text: Value) {
        if here.attack().is_some() {
            return;
        }
        let steps = steps(self.store, &self.world.mem, text);
        let set = |step: &Step| match step {
            Step::Of(name) => here
                .way
                .source(*name)
                .is_some_and(|of| of.class == Class::Attacker),
            _ => false,
        };
        if !steps.iter().any(set) {
            return;
        }
        // The first unit that is an attacker's.
        let runs = text::runs(
            self.store,
            &self.world.mem,
            text,
            0,
            text::len(self.store, &self.world.mem, text),
        );
        let first = runs.iter().find(|run| {
            let name = self.world.mem.get(run.of).source();
            !run.made && name.is_some_and(|name| set(&Step::Of(name)))
        });
        let Some(first) = first.copied() else {
            return;
        };
        let other = self.world.fork();
        let mine = self.world.switch(other);
        let before = origin::Bound::Start(first.at);
        let before = text::cut_at(
            self.store,
            &mut self.world.mem,
            text,
            origin::Bound::Start(0),
            before,
        );
        let place = self.pages.place_behind(&mut self.world, before);
        drop(self.world.switch(mine));
        // One program for all: what tells the attacks apart is their texts, and one that works is enough.
        let number = self.attacks;
        self.attacks += 1;
        let mark = Mark::default();
        let mut from: Way = here.way.clone();
        from.marks = from.marks.with(mark.clone());
        for payload in breakouts(self.store, place, &format!("fired({number})"), true) {
            let fact = Fact {
                test: Test::Holds {
                    text: payload.clone(),
                    place: Place::First {
                        from: 0,
                        least: 0,
                        most: u32::MAX,
                    },
                },
                yes: true,
                given: true,
                holds: Holds::AtHand,
                steps: steps.clone(),
            };
            let attack = Attack {
                sink: "document.write",
                number,
                payload,
            };
            let aim = Aim::attack(attack, mark.clone());
            let sought = from.seeking(fact.clone());
            self.seek(&from, &sought, Some(&fact), aim);
        }
    }

    /// The program of an attack ran. Whether the path ends with that.
    pub(crate) fn fired(&mut self, here: &Here, value: Value) -> bool {
        let number = unknown::example(&self.world.mem, value).and_then(Value::as_int);
        let Some(attack) = here.attack().filter(|attack| Some(attack.number) == number) else {
            return false;
        };
        let finding = here.way.unforced();
        let finding = finding.and_then(|path| Finding::of(self.store, &path, attack.sink));
        if let Some(finding) = finding
            && !self.findings.contains(&finding)
        {
            self.findings.push(finding);
        }
        here.set_mark();
        true
    }
}
