//! What the driver knows of a path beside its world. The two sides of a fork share all of it but the last question.

use crate::act::{Act, Does};
use crate::compose::Composing;
use crate::fact::{Fact, Held, Learned, Step, Wanted, digest};
use crate::network::{Given, Made, Open, Requests};
use crate::shared::Shared;
use crate::sources::{Read, Source, Sources};
use crate::station::Station;
use crate::step;
use crate::table::Table;
use crate::talk::Proposal;
use crate::trail::Trail;
use renderer_base::{Text, decode, json};
use renderer_heap::Root;
use renderer_js::store::{Name, Store};
use renderer_page::Rest;
use renderer_page::source::{Class, replied};
use std::cell::{Cell, RefCell};
use std::ops::Deref;
use std::rc::Rc;

/// Whether a text has led a path to an arm that runs, or waits, with its answer given: one that then goes everywhere the arm
/// would.
pub(crate) type Mark = Rc<Cell<bool>>;

/// What a path is to find at its first read of sources, by their names.
#[derive(Clone, Default)]
pub(crate) struct Later {
    texts: Table<Text>,
    /// How many of them it did not read yet.
    left: u32,
}

impl Later {
    pub fn of(texts: Table<Text>) -> Later {
        let left = texts.len();
        Later { texts, left }
    }

    /// What the path `of` read from where it stood as `way`, but for this text in its next source.
    pub fn behind(way: &Way, of: &Way, source: Name, held: Text) -> Later {
        let mut texts = of.sources.texts().clone();
        texts.set(source.0, held);
        let left = texts.len() - way.sources.texts().len();
        Later { texts, left }
    }

    /// The same for a path that goes on from there, where it read so many sources already.
    pub fn from(&self, read: u32) -> Later {
        let left = self.texts.len() - read;
        Later {
            texts: self.texts.clone(),
            left,
        }
    }

    pub fn get(&self, source: Name) -> Option<&Text> {
        self.texts.get(source.0)
    }

    /// Whether the path has read all of them.
    pub fn is_over(&self) -> bool {
        self.left == 0
    }
}

/// A question that a path was asked, and what it answered.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Answered {
    /// Its number among those of all paths. A path that is made again comes by the ones that it was asked before.
    pub question: u32,
    /// Where in the page's code it was asked.
    pub place: (u32, u32),
    /// How much the page had done by then, for the check that a path which is made again goes the same way.
    #[cfg(debug_assertions)]
    pub work: u64,
    pub answer: bool,
}

/// How far what an act led to goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Acting {
    #[default]
    Over,
    /// To the end of its task: the page had more to do.
    Task,
    /// Until the page waits: it stood, so all that it does comes of the act.
    Stood,
}

impl Acting {
    /// The same once the page rested so.
    #[must_use]
    pub fn behind(self, rest: &Rest) -> Acting {
        match rest {
            Rest::Waits { .. } | Rest::Done => Acting::Over,
            Rest::Between if self == Acting::Task => Acting::Over,
            _ => self,
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct Way {
    pub sources: Sources,
    pub later: Later,
    /// The questions it was asked that nothing on it had settled.
    answers: Trail<Answered>,
    /// The one that it has not answered yet, and where in the page's code that is asked.
    asks: Option<(u32, (u32, u32))>,
    /// Which of them had an answer that is not that of its texts: see [`Way::with`].
    told: Trail<u32>,
    /// How often it went on with what nobody did: see [`Way::force`].
    forces: u32,
    /// The comparisons of an unknown's size that a path with a call was asked once, by their arms: see [`Way::goes_round`].
    pub bounds: Table<()>,
    /// It goes on round a loop: see [`Way::leaps`].
    pub leap: Option<Leap>,
    /// The arms it comes from.
    pub marks: Trail<Mark>,
    /// How many marks of all paths were set as none of these was.
    clear: Cell<u32>,
    /// What it was asked of values in JSON that are no texts.
    pub values: Trail<Rc<Wanted>>,
    /// The names of those of which one is [`Wanted::is_found`].
    pub found: Table<()>,
    /// What was done to the page from outside, each once it stood, and what is to be done as it stands again.
    pub acts: Shared<Act>,
    pub due: Shared<Act>,
    /// How often it went on from a wait or had an act.
    pub stood: u32,
    /// Whether the page does what the last act led to.
    pub acting: Acting,
    /// A digest of what the page took from a person the last time that this was looked at, and how often it was the same before.
    pub takes: (u64, u32),
    /// The second of these as somebody did something last: a page that takes the same as before has little new to say to it.
    pub repeats: u32,
    /// When somebody does something to the page next, in milliseconds since it began, and how long they wait after that: none before it
    /// was loaded, or behind an act before the page waited again.
    pub invites: Option<(f64, f64)>,
    /// How often somebody might have done something before the page was loaded, and the work that the path had done the last time.
    pub rounds: u32,
    pub offered: u64,
    pub printed: Vec<String>,
    /// `Explorer::heard` as it was when it last came to need something from outside.
    pub heard: u32,
    /// What the page did on it.
    pub work: u64,
    /// The functions that it made since it was looked through, or since it called one, that nobody knew of as it did.
    pub makes: Makes,
    /// What `World::now` gave where it called a function that nothing had called, or 0.
    pub placed: u64,
    /// The world as it was then, while there is memory for it.
    pub before: Rc<RefCell<Option<Root>>>,
    /// What it took for the example's sake, unasked: see `renderer_js::assumed`.
    pub assumed: u64,
    pub requests: Requests,
    /// The replies to its requests that nobody sent.
    pub made: Trail<Rc<Made>>,
    /// The messages that it posted to other renderers and the visit did not, by `Event::digest`, and whether it did or heard one: see talk.rs.
    pub said: Table<()>,
    pub talks: bool,
    /// The windows of its frames whose document it asked for and the visit did not.
    pub own_frames: Table<()>,
    /// It is the page as a visitor has it who was here before, whose storage has what the page asks it for, and whose requests are answered: see
    /// kept.rs. So is all that parts from it.
    pub is_kept: bool,
    /// It went back to a read of another path, for another text. Such a path is not the visit's, though each text that it found is one of the visit's:
    /// what the visit finds that a path had not read yet was not known when it went back.
    pub is_led: bool,
    /// The names of the members, as [`Held`] has them, that the visitor's path takes to be in a reply and that this one does not.
    pub lacks: Table<()>,
    /// What the attacker's server answered it, in the order of the requests.
    pub served: Vec<step::Step>,
    /// The last that it came to and that is not built, where it went on without it.
    pub missed: Option<&'static str>,
    /// Whether it is there to make a request again, and how far it is.
    pub composing: Composing,
    /// The last on its way: see station.rs.
    pub station: Option<Rc<Station>>,
}

/// What a path was somewhere on its way. That has what the path was before in it, and so on, as far back as it read sources and stood: one goes behind
/// the other, since each inside of the next would take the stack their number.
#[derive(Default)]
pub(crate) struct Past(Way);

thread_local! {
    /// What is left of one that goes, and whether one does.
    static GOES: RefCell<(bool, Vec<Way>)> = const { RefCell::new((false, Vec::new())) };
}

impl From<Way> for Past {
    fn from(way: Way) -> Past {
        Past(way)
    }
}

impl Deref for Past {
    type Target = Way;

    fn deref(&self) -> &Way {
        &self.0
    }
}

impl Drop for Past {
    #[inline(never)]
    fn drop(&mut self) {
        let way = std::mem::take(&mut self.0);
        let is_inside = GOES.with_borrow_mut(|(goes, left)| {
            left.push(way);
            std::mem::replace(goes, true)
        });
        if is_inside {
            return;
        }
        while let Some(way) = GOES.with_borrow_mut(|(_, left)| left.pop()) {
            drop(way);
        }
        GOES.with_borrow_mut(|(goes, _)| *goes = false);
    }
}

/// What a path is before its first step: what it is to find, what is to be done to it, and what it is of.
#[derive(Clone)]
pub(crate) struct Start {
    later: Later,
    due: Shared<Act>,
    page: Option<Open>,
    marks: Trail<Mark>,
    lacks: Table<()>,
    is_kept: bool,
    is_led: bool,
}

impl Start {
    /// Whether a path from there begins as one from here does.
    pub fn is_same(&self, other: &Start) -> bool {
        self.is_kept == other.is_kept
            && self.is_led == other.is_led
            && self.page == other.page
            && self.due.is_same(&other.due)
            && self.marks.is_same(&other.marks)
            && self.lacks.is_same(&other.lacks)
            && self.later.left == other.later.left
            && self.later.texts.is_same(&other.later.texts)
    }

    /// One that is to find these texts, and is due the acts of `way`.
    pub fn of(way: &Way, later: Later) -> Start {
        Start {
            later,
            due: way.all_acts(0),
            page: way.requests.page(),
            marks: way.marks.clone(),
            lacks: way.lacks.clone(),
            is_kept: way.is_kept,
            is_led: way.is_led,
        }
    }

    pub fn way(self) -> Way {
        Way {
            marks: self.marks,
            later: self.later,
            due: self.due,
            requests: Requests::start(self.page),
            is_kept: self.is_kept,
            is_led: self.is_led,
            lacks: self.lacks,
            ..Way::default()
        }
    }

    /// The path as it stood somewhere on its way, `there`, with what it is to find and what is to be done to it from there.
    pub fn at(&self, there: &Way) -> Way {
        Way {
            marks: self.marks.clone(),
            later: self.later.from(there.sources.texts().len()),
            due: self.due.iter().skip(there.acts.len()).cloned().collect(),
            is_kept: self.is_kept,
            is_led: self.is_led,
            lacks: self.lacks.clone(),
            ..there.clone()
        }
    }

    /// See [`Way::is_replaced`].
    pub fn is_replaced(&self) -> bool {
        self.marks.iter().any(|mark| mark.get())
    }
}

/// A path that was given the same answer at round after round of a loop has it for some rounds more, which are twice as many the next time. At each
/// of them what ends the loop there waits as it does otherwise.
///
/// Else the n-th round had its turn behind those of all paths that left the loop before, each of which did as many rounds as it stands behind: to get
/// to a round was the square of its number, and nothing behind a loop over a text that a server's answer or an address has was found.
#[derive(Clone, Copy)]
pub(crate) struct Leap {
    place: (u32, u32),
    answer: bool,
    left: u32,
    size: u32,
    /// How many rounds it went on so, and how many questions the path had been asked before.
    pub done: u32,
    pub began: u32,
}

/// How many answers of a path are looked at for a loop, and how often it has to have gone round.
///
/// A placeholder: a loop with more questions than eight in a round is taken for none.
pub(crate) const LOOP: usize = 64;
const ROUNDS: usize = 8;

/// What a question is to a path that goes on round a loop.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Round {
    /// None of the loop's.
    None,
    /// Its texts have it go on.
    Has,
    /// It goes on though they have it leave.
    Given(bool),
}

impl Leap {
    /// The path is asked at this place, where its texts have this answer.
    pub fn round(&mut self, place: (u32, u32), likely: Option<bool>) -> Round {
        let round = match likely {
            _ if self.place != place => Round::None,
            Some(likely) if likely == self.answer => Round::Has,
            Some(_) if self.left > 0 => Round::Given(self.answer),
            _ => Round::None,
        };
        self.left -= u32::from(matches!(round, Round::Given(_)));
        round
    }

    /// The same for a path that has a text with which it goes on, and nothing given.
    pub fn with_text(self) -> Leap {
        Leap { left: 0, ..self }
    }
}

/// Functions by their codes, each once.
#[derive(Clone, Default)]
pub(crate) struct Makes(Trail<u32>, Table<()>);

impl Makes {
    pub fn is_empty(&self) -> bool {
        self.0.len() == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = u32> {
        self.0.iter().copied()
    }

    pub fn push(&mut self, code: u32) {
        if self.1.get(code).is_none() {
            self.0 = self.0.with(code);
            self.1.set(code, ());
        }
    }
}

impl Way {
    /// The path behind its next question, which it answered so. `likely` is the answer that its own operations give for its
    /// texts: any other was given to it, and nowhere else an answer is added, so that none is without that.
    #[must_use]
    pub fn with(&self, yes: bool, likely: Option<bool>, learned: Option<Learned>) -> Way {
        let given = likely != Some(yes);
        let mut way = self.clone();
        let (question, place) = way.asks.take().expect("a question that is answered");
        let number = self.questions();
        way.answers = self.answers.with(Answered {
            question,
            place,
            #[cfg(debug_assertions)]
            work: self.work,
            answer: yes,
        });
        if given {
            way.told = way.told.with(number);
        }
        match learned {
            None => {}
            Some(Learned::Text(mut fact)) => {
                (fact.given, fact.number) = (given, Some(number));
                way.learn(fact);
            }
            Some(Learned::Value(mut wanted)) => {
                (wanted.given, wanted.number) = (given, Some(number));
                wanted.around.iter().for_each(|held| way.know(held));
                for source in wanted.held.sources() {
                    if let Some(of) = way.sources.get(source) {
                        let digest = digest(of.digest, wanted.digest());
                        way.sources.learn(Source {
                            digest,
                            ..of.clone()
                        });
                    }
                }
                if wanted.is_found() {
                    way.found.set(wanted.held.name.0, ());
                }
                // A loop asks for one after the other of the same JSON.
                if let Some(last) = self.values.iter().next()
                    && last.held.steps == wanted.held.steps
                    && let Some(held) = Rc::get_mut(&mut wanted.held)
                {
                    held.steps = last.held.steps.clone();
                }
                way.values = self.values.with(Rc::new(wanted));
            }
        }
        way
    }

    /// Whether the last answer is one that the path had at each round of a loop: then it goes on with it for more of them.
    pub fn leaps(&mut self) -> bool {
        let last = self.answers.iter().take(LOOP);
        let mut last = last.map(|of| (of.place, of.answer));
        let Some((place, answer)) = last.next() else {
            return false;
        };
        let is_loop = last.filter(|of| *of == (place, answer)).count() >= ROUNDS;
        if is_loop {
            let before = self
                .leap
                .filter(|of| (of.place, of.answer) == (place, answer));
            let new = Leap {
                place,
                answer,
                left: 0,
                size: ROUNDS as u32,
                done: 0,
                began: self.questions(),
            };
            let before = before.unwrap_or(new);
            let size = before.size.saturating_mul(2);
            self.leap = Some(Leap {
                left: size,
                size,
                ..before
            });
        }
        is_loop
    }

    /// The path with one more thing to be sought of its texts, which they do not have.
    #[must_use]
    pub fn seeking(&self, mut fact: Fact) -> Way {
        fact.given = true;
        let mut way = self.clone();
        way.learn(fact);
        way
    }

    fn learn(&mut self, fact: Fact) {
        fact.held.iter().for_each(|held| self.know(held));
        let (fact, own) = (Rc::new(fact.clone()), fact.digest());
        for source in fact.each_source() {
            if let Some(of) = self.sources.get(source) {
                let learned = Source {
                    facts: of.facts.with(fact.clone()),
                    is_sought: of.is_sought || fact.is_sought(),
                    digest: digest(of.digest, own),
                    ..of.clone()
                };
                self.sources.learn(learned);
            }
        }
    }

    /// The path with a source for each value in JSON that it was asked, as who says its questions names them.
    #[must_use]
    pub fn with_values(&self) -> Way {
        let mut way = self.clone();
        self.values.iter().for_each(|of| way.know(&of.held));
        way
    }

    /// Has a source for the value in JSON, from now on.
    pub fn know(&mut self, held: &Rc<Held>) {
        if self.source(held.name).is_some() {
            return;
        }
        let of = held.sources().next().and_then(|name| self.source(name));
        // JSON that was computed, as of a number, says no source that another text could be put into: its values are what they are.
        let (class, read) = of.map_or_else(
            || {
                let root = RefCell::new(None);
                let way = Past::default();
                (Class::Other, Rc::new(Read { root, way }))
            },
            |of| (of.class, of.read.clone()),
        );
        let json = self.made(&held.steps);
        let text = json.and_then(|json| json::text(&json, &held.pointer));
        let text = Text::from_units(&text.unwrap_or_default());
        self.sources.push(Source {
            name: held.name,
            held: text.clone(),
            visit: text,
            class,
            facts: Trail::default(),
            is_sought: false,
            asked: RefCell::default(),
            digest: 0,
            read,
            is_made: false,
            within: Some(held.clone()),
        });
    }

    /// The text that the steps make of what the sources hold on this path. `None` where one of them does not decode.
    pub fn made(&self, steps: &[Step]) -> Option<Vec<u16>> {
        self.made_of(steps, |of| &of.held)
    }

    /// The same of what they held on the visit.
    pub fn made_on_visit(&self, steps: &[Step]) -> Option<Vec<u16>> {
        self.made_of(steps, |of| &of.visit)
    }

    fn made_of(&self, steps: &[Step], of: impl Fn(&Source) -> &Text) -> Option<Vec<u16>> {
        let mut texts: Vec<Vec<u16>> = Vec::new();
        for step in steps {
            let next = match step {
                Step::Known(text) | Step::Made(text) => text.units().collect(),
                Step::Of(name) => of(self.source(*name)?).units().collect(),
                Step::Join => {
                    let right = texts.pop()?;
                    [texts.pop()?, right].concat()
                }
                Step::Cut(cutting) => {
                    let of = texts.pop()?;
                    let (from, count) = cutting.of(&of);
                    of[from as usize..(from + count) as usize].to_vec()
                }
                Step::Group(group) => {
                    let of = texts.pop()?;
                    let (from, count) = group.place(&of).unwrap_or_default();
                    of[from as usize..(from + count) as usize].to_vec()
                }
                Step::Decode { plus } => decode::decoded(texts.pop()?, *plus)?,
            };
            texts.push(next);
        }
        texts.pop()
    }

    /// The sources that the page reads.
    pub fn read(&self) -> impl Iterator<Item = &Source> {
        self.sources.iter().filter(|of| of.within.is_none())
    }

    /// The sources that neither an attacker nor the person sets and that hold another text than on the visit.
    pub fn others(&self) -> impl Iterator<Item = &Source> {
        let changed = |of: &&Source| of.class == Class::Other && of.held != of.visit;
        self.read().filter(changed)
    }

    /// The path as a visit of the page, if it is one that the page alone shows: none that heard what another document said on a path of its own, whose steps
    /// nobody here knows.
    pub fn unforced(&self) -> Option<Unforced<'_>> {
        let is_one = self.given() == 0 && self.heard().next().is_none();
        is_one.then_some(Unforced(self))
    }

    /// What follows is done by nobody: the path is no visit from here on.
    pub fn force(&mut self) {
        self.forces += 1;
    }

    /// Whether all that it did yet is what the visit did, whatever is due on it.
    pub fn is_visits_so_far(&self) -> bool {
        self.given() == 0 && self.acts.is_empty() && self.sources.count_changed() == 0
    }

    /// Whether somebody outside does something to the page on it.
    pub fn has_acts(&self) -> bool {
        !self.acts.is_empty() || !self.due.is_empty()
    }

    /// How much of what it rests on nobody did yet: acts of others, and replies that were made up. Those of a visitor who was here before are what
    /// that visitor is.
    pub fn count_steps(&self) -> usize {
        let is_reply = |made: &&Rc<Made>| !made.is_item();
        let replies = match self.is_kept {
            true => 0,
            false => self.made.iter().filter(is_reply).count(),
        };
        self.count_acts() + replies
    }

    /// Whether it found an item in the storage that the visit has not.
    pub fn has_items(&self) -> bool {
        self.is_kept || self.made.iter().any(|made| made.is_item())
    }

    /// What it heard of the paths of others, in this order.
    pub fn heard(&self) -> impl Iterator<Item = &Proposal> {
        self.acts.iter().filter_map(|act| match &act.does {
            Does::Hears(of) => Some(&**of),
            _ => None,
        })
    }

    /// The origins of the documents that had a hand in these, each once.
    pub fn heard_of(&self) -> Vec<String> {
        let mut all = Vec::new();
        for origin in self
            .heard()
            .flat_map(|of| of.with.iter().chain([&of.origin]))
        {
            if !all.contains(origin) {
                all.push(origin.clone());
            }
        }
        all
    }

    pub fn count_acts(&self) -> usize {
        self.acts.len() + self.due.len()
    }

    /// All that is done to the page on the path, from the first act on or behind so many.
    pub fn all_acts(&self, behind: usize) -> Shared<Act> {
        if behind == 0 && self.due.is_empty() {
            return self.acts.clone();
        }
        let all = self.acts.iter().chain(self.due.iter());
        all.skip(behind).cloned().collect()
    }

    /// The path before its first step, which is to find these texts, and is due the acts of `self`.
    pub fn start(&self, later: Later) -> Way {
        Start::of(self, later).way()
    }

    /// A path at its start, as [`Way::start`] gives it, where it stood at this station on its way, `there`.
    pub fn starts_at(&self, there: &Way, station: Rc<Station>) -> Way {
        Way {
            station: Some(station),
            ..Start::of(self, self.later.clone()).at(there)
        }
    }

    /// Lets the worlds go that stand at its reads: what goes back there runs from the start.
    pub fn let_go(&self) {
        for of in self.sources.iter() {
            of.read.root.borrow_mut().take();
        }
        self.before.borrow_mut().take();
    }

    /// The same of a side, whose path has most of its reads with others that parted from there: those behind the last that let its own go. Each side of
    /// a loop would go through all that the loop read.
    pub fn let_last_go(&self) {
        self.before.borrow_mut().take();
        let mut last: Option<&Rc<Read>> = None;
        for of in self.sources.last_first() {
            // A value in JSON has the read of the text that it stands in.
            let is_its = last.is_some_and(|last| Rc::ptr_eq(last, &of.read));
            if !is_its && of.read.root.borrow_mut().take().is_none() {
                return;
            }
            last = Some(&of.read);
        }
    }

    pub fn source(&self, name: Name) -> Option<&Source> {
        self.sources.get(name)
    }

    /// The page reads the source for the first time.
    pub fn reads(&mut self, source: Source) {
        if let Some(text) = self.later.get(source.name) {
            debug_assert_eq!(*text, source.held, "a path finds what it is to find");
            self.later.left -= 1;
        }
        self.sources.push(source);
    }

    /// What it found, but for these sources.
    pub fn texts_but(&self, sources: &[Name]) -> Later {
        let mut texts = Table::default();
        for of in self.read().filter(|of| !sources.contains(&of.name)) {
            texts.set(of.name.0, of.held.clone());
        }
        Later::of(texts)
    }

    /// What it found and is to find, for one that is to do the same again.
    pub fn all_texts(&self) -> Later {
        let found = self.sources.texts();
        if self.later.is_over() {
            return Later::of(found.clone());
        }
        let mut texts = self.later.texts.clone();
        for of in self.read().filter(|of| self.later.get(of.name).is_none()) {
            texts.set(of.name.0, of.held.clone());
        }
        Later::of(texts)
    }

    /// Whether the texts are those of the visit, but for this one.
    pub fn finds_visits_beside(&self, source: &Source) -> bool {
        let its = u32::from(source.held != source.visit);
        self.sources.count_changed() == its
    }

    pub fn questions(&self) -> u32 {
        self.answers.len()
    }

    /// How much of it is no visit's.
    pub fn given(&self) -> u32 {
        self.told.len() + self.forces
    }

    pub fn told(&self) -> &Trail<u32> {
        &self.told
    }

    /// The path is asked its next question, at this place of the page's code.
    pub fn asks(&mut self, question: u32, place: (u32, u32)) {
        self.asks = Some((question, place));
    }

    /// The question that it has not answered yet, and where in the page's code that is asked.
    pub fn question_at(&self) -> Option<(u32, (u32, u32))> {
        self.asks
    }

    /// Its questions, with the one that it has not answered yet as if it had.
    pub fn asked(&self) -> Trail<Answered> {
        self.asks.map_or_else(
            || self.answers.clone(),
            |(question, place)| {
                self.answers.with(Answered {
                    question,
                    place,
                    #[cfg(debug_assertions)]
                    work: self.work,
                    answer: false,
                })
            },
        )
    }

    /// Whether the path has these answers and no more.
    pub fn answered(&self, others: &Trail<Answered>) -> bool {
        let answers = self.answers.iter().map(|asked| asked.answer);
        answers.eq(others.iter().map(|asked| asked.answer))
    }

    pub fn answers(&self) -> &Trail<Answered> {
        &self.answers
    }

    /// It has come to where a path was that was asked these and had these replies, and has them together with that and what parted from it.
    pub fn joins(&mut self, answers: &Trail<Answered>, told: &Trail<u32>, came: &Trail<Given>) {
        debug_assert!(self.answered(answers), "it is where that path was");
        (self.answers, self.told) = (answers.clone(), told.clone());
        if self.requests.given.len() == came.len() {
            self.requests.given = came.clone();
        }
    }

    /// Whether a text led another path to one of its arms. `set`: how many marks of all paths are.
    pub fn is_replaced(&self, set: u32) -> bool {
        let is = self.clear.get() != set && self.marks.iter().any(|mark| mark.get());
        if !is {
            self.clear.set(set);
        }
        is
    }
}

/// A path on which every answer was the page's own for the texts it found: what a page does that finds these texts. Only
/// [`Way::unforced`] makes one, and a finding is made of nothing else.
pub(crate) struct Unforced<'a>(&'a Way);

impl Unforced<'_> {
    pub fn served(&self) -> &[step::Step] {
        &self.0.served
    }

    pub fn acts(&self, store: &Store) -> impl Iterator<Item = step::Step> {
        self.0.acts.iter().flat_map(|act| act.steps(store, self.0))
    }

    /// What the attacker's server answers the scripts that read its replies.
    pub fn replies(&self, store: &Store) -> impl Iterator<Item = step::Step> {
        self.0.read().filter_map(|of| {
            let name = store.text(of.name).to_string();
            let (method, address) = replied(&name).filter(|_| of.class.is_attackers())?;
            Some(step::Step::Serve {
                method: method.to_owned(),
                address: address.to_owned(),
                body: of.held.to_string(),
            })
        })
    }

    /// The sources whose texts an attacker has to set for it, or `None` where one that is neither theirs nor the person's to set differs
    /// from the visit's.
    pub fn attack(&self) -> Option<Vec<&Source>> {
        let others = self.0.read().filter(|of| of.held != of.visit);
        others
            .filter(|of| of.class != Class::Person)
            .map(|of| of.class.is_attackers().then_some(of))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{Past, Way};
    use crate::sources::{Read, Source};
    use crate::trail::Trail;
    use renderer_base::Text;
    use renderer_js::store::Name;
    use renderer_page::source::Class;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn a_path_of_many_reads_goes_without_their_number_of_stack() {
        let mut way = Way::default();
        for i in 0..100_000 {
            let held = Text::from("a");
            let read = Read {
                root: RefCell::new(None),
                way: Past::from(std::mem::take(&mut way)),
            };
            way.reads(Source {
                name: Name(i),
                held: held.clone(),
                visit: held,
                is_made: false,
                class: Class::Other,
                facts: Trail::default(),
                is_sought: false,
                asked: RefCell::default(),
                digest: 0,
                read: Rc::new(read),
                within: None,
            });
        }
    }
}
