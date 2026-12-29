//! Requests with a part that an attacker chooses, or that the page sends for them alone, each as a run had it: which record it is, and what the attacker
//! did for it. Whether that is a fault is for who reads it to say: no such request is a finding.

use crate::act::{self, Does};
use crate::attack::Sink;
use crate::compose;
use crate::explorer::{Aim, Explorer, Here, Put};
use crate::record::{Place, Record, Source};
use crate::step::Step;
use crate::way::{Acting, Unforced};
use renderer_base::{Text, json};
use renderer_page::{Asked, Sent};
use std::collections::{BTreeMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

/// A request of a record that left the page's code on a path of which every step is the page's own, with a value in each part that an attacker
/// chooses. Nobody was sent it.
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
    /// The requests that the page makes with nothing of an attacker's, as [`compose::own`] has them. The same with its address in them, as who counts
    /// visits is told, are no one's but its own.
    own: HashSet<String>,
    /// Those that an attacker chooses no part of, until the visit came to where it stands: it may make them too.
    waiting: Vec<(String, Attacked)>,
    stated: HashSet<u32>,
    /// Those that a path goes to with a value for each part.
    filled: HashSet<(String, Parts)>,
}

/// RFC 9110 §9.2.1 Safe Methods.
fn is_safe(method: &str) -> bool {
    matches!(method, "GET" | "HEAD" | "OPTIONS" | "TRACE")
}

impl Explorer<'_> {
    /// Whether a request of the path says what an attacker chooses, or what the page asks for without one. That of the person's own visit is not
    /// looked at: see `Explorer::record`.
    pub(crate) fn may_be_attacked(&self, here: &Here, method: &str) -> bool {
        let is_free = self.person.is_none() && here.attack().is_none() && !here.is_made_again();
        let path = here.way.unforced().filter(|_| is_free);
        let set = path.as_ref().and_then(Unforced::attack);
        set.is_some_and(|set| !set.is_empty() || !is_safe(method))
    }

    /// The path comes to this request, which was recorded. A part that the attacker left out is given a value first, on a path of its own.
    pub(crate) fn attacked(&mut self, here: &Here, asked: Asked, sent: Sent) {
        let record = self.states_again(here, asked);
        let own = compose::own(&record);
        let path = here.way.unforced().expect("it may be attacked");
        let Some(finding) = self.finding(&path, Sink::Request) else {
            self.attacks_on.own.insert(own);
            return;
        };
        let parts = self.chosen(&record);
        let is_posted =
            matches!(here.way.acts.last(), Some(act) if matches!(act.does, Does::Post(_)));
        // While it loads by an address of theirs, or as a listener has their message.
        let is_for_them = match here.way.acts.is_empty() {
            true => !here.way.is_loaded(),
            false => is_posted && here.way.acting != Acting::Over,
        };
        if parts.is_empty() && (is_safe(&sent.method) || !is_for_them) {
            return;
        }
        let number = self.number_of(here, asked);
        let Some(number) = number.filter(|number| !self.attacks_on.stated.contains(number)) else {
            return;
        };
        if let Some((source, text)) = full(&record) {
            if self.attacks_on.filled.insert((own, parts)) {
                let way = Rc::new(here.way.clone());
                let put = Put::Source(self.store.name(&source), text);
                let item = self.puts_in(Some(put), way.clone(), way.clone(), Aim::fill(&way));
                self.puts(item);
            }
            return;
        }
        let run = Attacked {
            record: number,
            steps: finding.steps,
            sent,
        };
        if parts.is_empty() && here.way.acts.is_empty() {
            self.attacks_on.waiting.push((own, run));
        } else {
            self.attacks_on.stated.insert(number);
            self.attacked.push(run);
        }
        self.tells_attacked();
    }

    /// Once the visit stands, what waited and the page does not ask for by itself is an attacker's.
    pub(crate) fn tells_attacked(&mut self) {
        if !self.has_stood {
            return;
        }
        for (own, run) in std::mem::take(&mut self.attacks_on.waiting) {
            if !self.attacks_on.own.contains(&own) && self.attacks_on.stated.insert(run.record) {
                self.attacked.push(run);
            }
        }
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

/// Whether the page took all that the source holds, though it reads nothing of it by itself: its query, or its fragment with the `#`. Who linked
/// here is told of as a whole however it is cut.
fn is_whole(source: &Source, place: &Place) -> bool {
    let length = source
        .texts
        .as_ref()
        .map_or(0, |(_, held)| held.len() as u32);
    match &source.name[..] {
        "document.referrer" => true,
        "location.search" => place.from <= 1 && place.to == length,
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
        let is_nothing = |of: Range<usize>| {
            [&b"null"[..], b"\"\""].iter().any(|no| {
                held[of.clone()]
                    .iter()
                    .copied()
                    .eq(no.iter().map(|unit| u16::from(*unit)))
            })
        };
        if json::at(&held, path).is_none_or(is_nothing) {
            let value = compose::literal(hole.kind, &hole.stands.text);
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
