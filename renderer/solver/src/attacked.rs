//! Who has the page ask for a request, as the runs show it: the page by itself, as it is opened, or an attacker, with what they did for it. A request
//! of the first kind is the page's default however much of its address it carries, and none of either kind is a finding.

use crate::act::{self, Act, Does};
use crate::compose;
use crate::explorer::{Aim, Explorer, Here, Put};
use crate::record::{Place, Record, Source};
use crate::shorter::Asks;
use crate::step::Step;
use crate::way::Way;
use renderer_base::{Text, json};
use renderer_page::{Asked, Sent};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

/// A request of a record that left the page's code on a path that an attacker led and of which every other step is the page's own, or the person's on
/// their page, with a value in each part that the attacker chooses. Nobody was sent it.
#[derive(Clone, PartialEq, Debug)]
pub struct Attacked {
    pub record: u32,
    pub steps: Vec<Step>,
    pub sent: Sent,
}

/// What of a request an attacker chooses, each part by its source and the place in that.
type Parts = Vec<(String, String)>;

#[derive(Default)]
pub(crate) struct Attacks {
    /// The records that the page asks for by itself, and those that it asks for as the person alone does something there.
    by_default: HashSet<u32>,
    by_person: HashSet<u32>,
    /// Those that an attacker had it ask for, and whether the person did something for that too: of each kind one run is enough.
    led: HashSet<(u32, bool)>,
    /// Their runs, until the visit came to where it stands: it may ask for them too.
    waiting: Vec<Attacked>,
    /// With how many steps each was told of, at the least.
    steps: HashMap<u32, usize>,
    /// Those that a path goes to with a value for each part.
    filled: HashSet<(String, Parts)>,
}

impl Attacks {
    pub fn is_moot(&self, asks: &Asks) -> bool {
        self.steps
            .get(&asks.record)
            .is_some_and(|steps| *steps < asks.than)
    }
}

/// Who has a path take its way, where nothing on it had to be given.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Lead {
    /// Nobody did anything but open the page as it is.
    Default,
    /// An attacker opened it otherwise, or posted to it. The person may have done something there too.
    Attacker,
    /// The person alone did something on their page.
    Person,
}

impl Way {
    /// Whether the person did something on it.
    fn is_of_person(&self) -> bool {
        let is_theirs = |act: &Act| matches!(act.does, Does::Click(..) | Does::Fill(..));
        self.acts.iter().any(is_theirs)
    }
}

impl Explorer<'_> {
    /// None where something had to be given, and of the person's own visit, which is not looked at: see `Explorer::record`.
    pub(crate) fn led_by(&self, here: &Here) -> Option<Lead> {
        if self.person.is_some() || here.attack().is_some() || here.is_made_again() {
            return None;
        }
        let path = here.way.unforced()?;
        let set = path.attack()?;
        let (acts, is_posted) = (&here.way.acts, |act: &&Act| {
            matches!(act.does, Does::Post(_))
        });
        let mut posted = acts.iter().filter(is_posted);
        let is_heard = |act: &Act| act.heard(self.store, &here.way).is_some();
        // A message that nobody heard yet leads to nothing.
        Some(if !set.is_empty() || posted.any(is_heard) {
            Lead::Attacker
        } else if !here.way.due.is_empty() || !acts.iter().all(|act| is_posted(&act)) {
            Lead::Person
        } else {
            Lead::Default
        })
    }

    /// The page asks for it with nothing of an attacker's.
    pub(crate) fn asked_unled(&mut self, here: &Here, asked: Asked, by_person: bool) {
        let number = self.number_of(here, asked);
        let known = match by_person {
            true => &mut self.attacks_on.by_person,
            false => &mut self.attacks_on.by_default,
        };
        let number = number.filter(|number| known.insert(*number));
        self.unled.extend(number.map(|number| (number, by_person)));
    }

    /// The path comes to this request, which was recorded. A part that the attacker left out is given a value first, on a path of its own.
    pub(crate) fn attacked(&mut self, here: &Here, asked: Asked, sent: Sent) {
        if let Some(asks) = here.aim.as_ref().and_then(|aim| aim.asks) {
            let is_it = self.states_again(here, asked).alike == asks.alike;
            if is_it && !self.attacks_on.is_moot(&asks) {
                self.led_there(here, asks, sent);
            }
            return;
        }
        let (of, has_person) = (&self.attacks_on, here.way.is_of_person());
        let is_known = |number: &u32| {
            let is_led = |has_person| of.led.contains(&(*number, has_person));
            of.by_default.contains(number)
                || is_led(false)
                || has_person && (is_led(true) || of.by_person.contains(number))
        };
        let number = self.number_of(here, asked);
        let Some(number) = number.filter(|number| !is_known(number)) else {
            return;
        };
        let record = self.states_again(here, asked);
        if let Some((source, text)) = full(&record) {
            let of = (compose::own(&record), self.chosen(&record));
            if self.attacks_on.filled.insert(of) {
                let way = Rc::new(here.way.clone());
                let put = Put::Source(self.store.name(&source), text);
                let item = self.puts_in(Some(put), way.clone(), way.clone(), Aim::fill(&way));
                self.puts(item);
            }
            return;
        }
        self.attacks_on.led.insert((number, has_person));
        let asks = Asks {
            record: number,
            alike: record.alike,
            than: usize::MAX,
        };
        self.led_there(here, asks, sent);
    }

    /// The path has the page ask for this, which is told if it has fewer steps, and then once more for fewer still.
    fn led_there(&mut self, here: &Here, asks: Asks, sent: Sent) {
        let path = here.way.unforced().expect("nothing had to be given");
        let set = path.attack().expect("an attacker led the path");
        let (_, steps) = self.brought_about(&path, &set);
        let than = steps.len();
        if than >= asks.than {
            return;
        }
        let record = asks.record;
        self.attacks_on.steps.insert(record, than);
        self.attacks_on.waiting.push(Attacked {
            record,
            steps,
            sent,
        });
        self.tells_attacked();
        self.tries_shorter(here, |rank| Aim::to_ask(Asks { than, ..asks }, rank));
    }

    /// Once the visit stands, what waited and the page did not ask for by itself is an attacker's.
    pub(crate) fn tells_attacked(&mut self) {
        if !self.has_stood {
            return;
        }
        let all = std::mem::take(&mut self.attacks_on.waiting);
        let by_default = &self.attacks_on.by_default;
        let theirs = all
            .into_iter()
            .filter(|run| !by_default.contains(&run.record));
        self.attacked.extend(theirs);
    }

    fn chosen(&self, record: &Record) -> Parts {
        let runs = record.runs();
        let of = |place: &Place| {
            let source = &record.sources[place.source as usize];
            // Which of the messages it is says nothing of the request.
            let name = act::of_any(self.store, self.store.name(&source.name));
            let path = place.path.clone().unwrap_or_default();
            let is_chosen = source.class.is_attackers() && !is_whole(source, place);
            is_chosen.then(|| (self.store.text(name).to_string(), path))
        };
        let mut parts: Parts = (runs.iter())
            .flat_map(|run| run.from.iter().filter_map(of))
            .collect();
        parts.sort();
        parts.dedup();
        parts
    }
}

/// Whether the page took all that the source holds, though it reads nothing of it by itself: its path or its query, with the sign that it
/// begins with or without, or its fragment with the `#`. Who linked here is told of as a whole however it is cut.
fn is_whole(source: &Source, place: &Place) -> bool {
    let length = source
        .texts
        .as_ref()
        .map_or(0, |(_, held)| held.len() as u32);
    match &source.name[..] {
        "document.referrer" => true,
        "location.search" | "location.pathname" => place.from <= 1 && place.to == length,
        name => name.starts_with("location.") && place.from == 0 && place.to == length,
    }
}

/// The first of the attacker's sources that has nothing at a place which a part of the request is read from, with what may stand at each of them.
fn full(record: &Record) -> Option<(String, Text)> {
    let runs = record.runs();
    let mut values: BTreeMap<u32, Vec<(&str, Vec<u16>)>> = BTreeMap::new();
    for hole in &record.holes {
        let run = runs[hole.run as usize];
        let [place] = &run.from[..] else {
            continue;
        };
        let source = &record.sources[place.source as usize];
        let path = place
            .path
            .as_deref()
            .filter(|_| source.class.is_attackers());
        let Some((path, (_, held))) = path.zip(source.texts.as_ref()) else {
            continue;
        };
        // A record leaves out what only the solver put there.
        let held: Vec<u16> = held.units().collect();
        let value = compose::literal(hole.kind, &hole.stands.text);
        let is_nothing = |of: Range<usize>| {
            let is = |one: &str| held[of.clone()].iter().copied().eq(one.encode_utf16());
            ["null", "\"\"", "1"].into_iter().any(is) && held[of.clone()] != value
        };
        if json::at(&held, path).is_none_or(is_nothing) {
            values.entry(place.source).or_default().push((path, value));
        }
    }
    let (source, values) = values.into_iter().next()?;
    let source = &record.sources[source as usize];
    let (_, held) = source.texts.as_ref()?;
    let mut json: Vec<u16> = held.units().collect();
    for (path, value) in values {
        json = compose::with(&json, path, value)?;
    }
    Some((source.name.clone(), Text::from_units(&json)))
}
