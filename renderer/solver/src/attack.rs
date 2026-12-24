//! Attacks: what an attacker's text is to become where the page uses it, and what counts as one that works.
//!
//! At a use the parser says where the attacker's units stand, a program is written that leaves that place and runs, and a text
//! of the source is sought that brings it there with every answer the path took. Then the page runs with that text, and only
//! the program itself says that it ran.

use crate::breakout::breakouts;
use crate::explorer::{Aim, Explorer, Here};
use crate::fact::{Fact, Step, steps};
use crate::way::{Source, Unforced, Way};
use renderer_base::{Text, decode};
use renderer_heap::Value;
use renderer_js::store::{Name, Store};
use renderer_js::unknown::{self, Holds};
use renderer_js::{origin, text};
use renderer_page::source::Class;
use renderer_string_domain::{Place, Test};
use std::collections::HashSet;
use std::rc::Rc;

/// What a path is to do that an attack's text leads.
pub(crate) struct Attack {
    /// What its program calls `fired` with.
    pub number: i32,
    /// The program's markup, as the source spells it.
    pub payload: Text,
    /// The use it is of.
    of: Rc<Use>,
    /// Which of the texts for that place it is.
    turn: usize,
}

impl Attack {
    /// With the next text for the place, this one having run nothing.
    pub fn next(self) -> Attack {
        let turn = self.turn + 1;
        Attack { turn, ..self }
    }
}

/// A text with an attacker's units where the page uses it.
struct Use {
    sink: &'static str,
    /// Where in the page's code, and where in what it is written into.
    site: Site,
    /// The path that came there, and what makes the text.
    way: Way,
    steps: Vec<Step>,
}

type Site = ((u32, u32), renderer_html::Place);

/// The uses that were attacked. Of a site where a program ran no other is tried, and paths that differ in nothing an attack
/// could meet come to it once.
#[derive(Default)]
pub(crate) struct Sites {
    fired: HashSet<Site>,
    tried: HashSet<Tried>,
}

/// What an attack can meet on a path: the questions asked of its sources, by their digests, and whether one was given
/// an answer.
#[derive(PartialEq, Eq, Hash)]
struct Tried {
    site: Site,
    asked: Vec<(Name, u64)>,
    given: bool,
}

/// An attack that ran its program on a page whose every step was its own.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Finding {
    pub sink: &'static str,
    /// What the attacker sets: each source by its name and the text it holds.
    pub steps: Vec<(String, String)>,
    /// Whether one of them is an address that the server was not asked for, which may answer another document there.
    pub not_asked: bool,
}

impl Finding {
    /// `None` where a text of the path is none that an attacker sets, or nothing was set at all.
    fn of(store: &Store, path: &Unforced<'_>, sink: &'static str) -> Option<Finding> {
        let of = path.attack().filter(|of| !of.is_empty())?;
        let named = |of: &&Source| (store.text(of.name).to_string(), of.held.to_string());
        Some(Finding {
            sink,
            steps: of.iter().map(named).collect(),
            not_asked: of.iter().any(|of| of.class == Class::Address),
        })
    }
}

impl Explorer<'_> {
    /// A script writes `text` into the document at this place of its code. An attack on it is sought by itself; the page goes on
    /// as it would.
    pub(crate) fn write(&mut self, here: &Here, text: Value, site: (u32, u32)) {
        // Where another text is not the visit's, no attack is a finding.
        //
        // Residual: what such a path would run is not said. The diff that states what a sink's attack rested on seeks it too.
        if here.attack().is_some() || here.way.others().next().is_some() {
            return;
        }
        let steps = steps(self.store, &self.world.mem, text);
        let sources = steps.iter().filter_map(|step| match step {
            Step::Of(name) => here.way.source(*name),
            _ => None,
        });
        let set: Vec<&Source> = sources.filter(|of| of.class.is_attackers()).collect();
        if set.is_empty() {
            return;
        }
        // The first unit that is an attacker's.
        let length = text::len(self.store, &self.world.mem, text);
        let runs = text::runs(self.store, &self.world.mem, text, 0, length);
        let first = runs.iter().find(|run| {
            let name = self.world.mem.get(run.of).source();
            set.iter().any(|of| Some(of.name) == name)
        });
        let Some(at) = first.map(|run| run.at) else {
            return;
        };
        let site = (site, self.place_at(text, at));
        let tried = Tried {
            site,
            asked: set.iter().map(|of| (of.name, of.asked)).collect(),
            given: here.way.given() > 0,
        };
        if self.sites.fired.contains(&site) || !self.sites.tried.insert(tried) {
            return;
        }
        self.attacks += 1;
        self.seek_attack(Attack {
            number: self.attacks,
            payload: Text::from(""),
            of: Rc::new(Use {
                sink: "document.write",
                site,
                way: here.way.clone(),
                steps,
            }),
            turn: 0,
        });
    }

    /// Where the parser stands once it has read the text that a script writes up to this unit.
    fn place_at(&mut self, text: Value, at: u32) -> renderer_html::Place {
        let other = self.world.fork();
        let mine = self.world.switch(other);
        let [from, to] = [0, at].map(origin::Bound::Start);
        let before = text::cut_at(self.store, &mut self.world.mem, text, from, to);
        let place = self.pages.place_behind(&mut self.world, before);
        drop(self.world.switch(mine));
        place
    }

    /// Whether another attack on the same use ran its program by now.
    pub(crate) fn is_moot(&self, attack: &Attack) -> bool {
        self.sites.fired.contains(&attack.of.site)
    }

    /// Seeks a text of the source that brings the attack's to its place.
    pub(crate) fn seek_attack(&mut self, attack: Attack) {
        let of = attack.of.clone();
        if self.is_moot(&attack) {
            return;
        }
        let program = format!("fired({})", attack.number);
        let texts = breakouts(self.store, of.site.1, &program, true);
        let Some(payload) = texts.into_iter().nth(attack.turn) else {
            return;
        };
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
            steps: of.steps.clone(),
        };
        let payload = spelled(&payload, &of.steps);
        let aim = Aim::attack(Attack { payload, ..attack });
        let sought = of.way.seeking(fact.clone());
        self.seek(&of.way, &sought, Some(&fact), aim);
    }

    /// The program of an attack ran. Whether the path ends with that: it goes on, and the next text is tried behind it, where
    /// what it did is nothing that a visit does.
    pub(crate) fn fired(&mut self, here: &Here, value: Value) -> bool {
        let number = unknown::example(&self.world.mem, value).and_then(Value::as_int);
        let Some(attack) = here.attack().filter(|attack| Some(attack.number) == number) else {
            return false;
        };
        let finding = here.way.unforced();
        let finding = finding.and_then(|path| Finding::of(self.store, &path, attack.of.sink));
        if self.is_moot(attack) {
            return true;
        }
        if let Some(finding) = finding {
            self.sites.fired.insert(attack.of.site);
            self.findings.push(finding);
            return true;
        }
        false
    }
}

/// The payload in the text of a source that the page decodes: every unit that a part of an address does not keep, and those
/// that pages part one at, by its escapes.
fn spelled(payload: &Text, steps: &[Step]) -> Text {
    if !steps.iter().any(|step| matches!(step, Step::Decode { .. })) {
        return payload.clone();
    }
    let characters = char::decode_utf16(payload.units()).map(|c| c.expect("a program's markup"));
    let spelled = characters.map(|c| match c {
        c if c.is_ascii_alphanumeric() || "()/.=!*-_".contains(c) => c.to_string(),
        c => decode::escapes(c).to_string(),
    });
    Text::from(&spelled.collect::<String>()[..])
}
