//! What the paths of a page ask of outside, and what they get. Paths that ask the same are one request to who drives the page, and
//! its answer is one input that each of them has at its own moment: so long after it asked as the answer took. A path goes on
//! before an answer only where nothing that is still under way could have come first, so what a path does follows from what it
//! was given and never from which path ran before.
//!
//! Residual: a request that a server leaves open holds the solver's paths that wait for it, and their timers, until who sends it gives
//! up: how long an answer takes is known only once it is there. The next diff has the driver say how long a request has been open, which
//! an answer is no sooner than, as a visit has it (`person`). It shows as a page with a long poll whose forced paths rest while their
//! timers are due.

use crate::breakout::NOTHING;
use crate::explorer::{Did, Explorer, Here, Waiting};
use crate::step::{ATTACKER, Step};
use crate::trail::Trail;
use crate::way::Way;
use renderer_page::{Aim, Answer, Asked, Leaves, Pages, Reply, Sent};
use std::collections::HashMap;
use std::rc::Rc;

/// How the path came to be that asks. A path without either is what a visit of the page does.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Marks {
    /// Its texts do not give all of its answers.
    pub forced: bool,
    /// A source holds another text than on the visit.
    pub pinned: bool,
}

impl Marks {
    pub(crate) fn of(way: &Way) -> Marks {
        Marks {
            forced: way.given() > 0,
            pinned: way.has_acts() || way.read().any(|of| of.held != of.visit),
        }
    }

    /// Whether each of these is one of the other's: what was allowed to that path is allowed to this one.
    pub(crate) fn are_of(self, other: Marks) -> bool {
        self.forced <= other.forced && self.pinned <= other.pinned
    }
}

/// A request for who drives the page.
#[derive(Clone, Debug)]
pub struct Ask {
    pub number: u32,
    pub marks: Marks,
    pub sent: Rc<Sent>,
    /// When it was asked, in milliseconds since the page began, by its own clock.
    pub at: f64,
    /// How many of [`Explorer::did`] stood there before it.
    pub behind: usize,
}

/// What came of one.
#[derive(Clone, Debug)]
pub enum Came {
    /// Behind so many milliseconds.
    Answer { answer: Answer, took: f64 },
    /// It did not leave, and what the server would have said is not known: a path that waits for it does so for good.
    ///
    /// Residual: what the page does with an answer that nobody has is not seen. The next diff gives such a path a reply whose
    /// parts are all unknown. It shows as a page of whose forced paths nothing behind their first request is learned.
    Unsent,
}

/// Where the visit goes from the page, as [`Leaves`] says it.
#[derive(Clone, PartialEq, Debug)]
pub enum Left {
    To { sent: Box<Sent>, aim: Aim },
    Reload,
    Go(i32),
}

struct Entry {
    marks: Marks,
    /// What was asked, and how many equal ones its paths had asked before.
    sent: Rc<Sent>,
    before: u32,
    came: Option<Came>,
    /// The paths that rest until it is answered, or for good where it was not sent.
    waiting: Vec<Waiting>,
}

/// The requests that are equal, by how many equal ones their paths had asked before.
struct Equal {
    number: u32,
    /// The places among `Network::entries`, more than one where a path of fewer marks asked too.
    asked: Vec<Vec<u32>>,
}

#[derive(Default)]
pub(crate) struct Network {
    equal: HashMap<Rc<Sent>, Equal>,
    entries: Vec<Entry>,
    /// Those that who drives the page was not told of yet.
    asks: Vec<Ask>,
}

/// A request that has no answer on its path yet.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Open {
    /// Its number in the page.
    id: u32,
    /// Its place among the requests of all paths.
    entry: u32,
    /// When it was asked, on the path's clock.
    at: f64,
}

/// An answer that a path was given, and when.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Given {
    open: Open,
    pub at: f64,
}

/// What a path knows of its requests.
#[derive(Clone, Default)]
pub(crate) struct Requests {
    /// How many it asked of each equal one, by `Equal::number`.
    counts: Counts,
    open: Vec<Open>,
    /// Those of which it knows that they did not leave.
    unsent: Trail<Open>,
    pub given: Trail<Given>,
    pub count: u32,
}

/// What a path does that can do nothing before an answer comes or time passes.
pub(crate) enum Then {
    /// It goes on, as the page does by itself.
    Goes,
    /// It rests until the request at this place is answered.
    Rests(u32),
}

impl Network {
    /// The place of the entry for the request of a path, which asks at this moment and behind so many acts. Without them, none is asked that nobody asked yet.
    fn entry(
        &mut self,
        way: &mut Way,
        marks: Marks,
        sent: Sent,
        at: Option<(f64, usize)>,
    ) -> Option<u32> {
        let sent = Rc::new(sent);
        let next = u32::try_from(self.equal.len()).expect("requests that are in memory");
        let equal = self.equal.entry(sent.clone()).or_insert(Equal {
            number: next,
            asked: Vec::new(),
        });
        let before = way.requests.counts.get(equal.number);
        way.requests.counts.set(equal.number, before + 1);
        while equal.asked.len() <= before as usize {
            equal.asked.push(Vec::new());
        }
        let of = &mut equal.asked[before as usize];
        let entries = &self.entries;
        let mine = of.iter().copied();
        let mine = mine.filter(|at| entries[*at as usize].marks.are_of(marks));
        let is_worse = |at: &u32| match entries[*at as usize].came {
            Some(Came::Answer { .. }) => 0,
            None => 1,
            Some(Came::Unsent) => 2,
        };
        if let Some(found) = mine.min_by_key(is_worse) {
            return Some(found);
        }
        let (at, behind) = at?;
        let number = u32::try_from(self.entries.len()).expect("requests that are in memory");
        of.push(number);
        self.entries.push(Entry {
            marks,
            sent: sent.clone(),
            before,
            came: None,
            waiting: Vec::new(),
        });
        self.asks.push(Ask {
            number,
            marks,
            sent,
            at,
            behind,
        });
        Some(number)
    }
}

impl Explorer<'_> {
    /// The requests that were made since this was asked last. Each wants [`Explorer::came`].
    pub fn asks(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.network.asks)
    }

    /// Says what came of a request, once of each, and lets the paths go on that wait for it.
    pub fn came(&mut self, number: u32, came: Came) {
        let of = &mut self.network.entries[number as usize];
        assert!(of.came.is_none(), "request {number} was answered twice");
        let is_answered = matches!(came, Came::Answer { .. });
        of.came = Some(came);
        let (marks, sent, before) = (of.marks, of.sent.clone(), of.before);
        let waiting = std::mem::take(&mut of.waiting);
        self.wakes();
        for path in waiting {
            self.goes_on(path.into());
        }
        if !is_answered {
            return;
        }
        // An equal one that did not leave has this answer too, on a path that has gone on to nothing behind it.
        for other in self.network.equal[&sent].asked[before as usize].clone() {
            let of = &mut self.network.entries[other as usize];
            if !marks.are_of(of.marks) || !matches!(of.came, Some(Came::Unsent)) {
                continue;
            }
            for mut path in std::mem::take(&mut of.waiting) {
                path.stand.way.requests.finds(other, number);
                self.goes_on(path.into());
            }
        }
    }

    /// The page asks for something. Whether the path goes on, which it does not where `asks` is off and nobody asked before.
    pub(crate) fn asked(&mut self, here: &mut Here, asked: Asked, asks: bool) -> bool {
        let sent = self.pages.sent(&self.world, asked);
        if !leaves(&sent) {
            self.pages.answer(&mut self.world, asked.id, Answer::Failed);
            return true;
        }
        if self.serves(here, asked, &sent) {
            return true;
        }
        if let Some(written) = self.pages.parts(&self.world, asked).written
            && asked.purpose.runs()
            && !here.is_made_again()
        {
            self.loads(here, written);
        }
        let marks = Marks::of(&here.way);
        let at = self.time();
        let since = self.since();
        let entry = self.network.entry(
            &mut here.way,
            marks,
            sent,
            asks.then_some((since, self.did.len())),
        );
        if asks && !here.is_made_again() {
            self.assumes(here);
            self.record(here, asked, entry);
        }
        if let Some(entry) = entry {
            here.way.requests.open.push(Open {
                id: asked.id,
                entry,
                at,
            });
        }
        entry.is_some()
    }

    /// Whether an attack led the path to ask the attacker's own server for a script: then that answers with the attack's program, and
    /// nobody is asked.
    fn serves(&mut self, here: &mut Here, asked: Asked, sent: &Sent) -> bool {
        let Some(attack) = here.attack().filter(|_| asked.purpose.runs()) else {
            return false;
        };
        let host = url::Url::parse(&sent.address, None);
        let host = host.as_ref().and_then(|url| url.host_str());
        let is_attackers = |host: &str| {
            let before = host.strip_suffix(ATTACKER);
            before.is_some_and(|before| before.is_empty() || before.ends_with('.'))
        };
        if !host.is_some_and(is_attackers) {
            return false;
        }
        let body = format!("alert({})", attack.number);
        here.way.served.push(Step::Serve {
            address: sent.address.clone(),
            body: body.clone(),
        });
        let header = |name: &str, value: &str| (name.to_owned(), value.to_owned());
        let reply = Reply {
            url: sent.address.clone(),
            status: 200,
            headers: vec![
                header("Content-Type", "text/javascript"),
                header("Access-Control-Allow-Origin", "*"),
            ],
            body: body.into_bytes(),
            ..Reply::default()
        };
        let answer = Answer::Reply(reply);
        self.pages.answer(&mut self.world, asked.id, answer);
        true
    }

    /// The page goes to another document. The path goes on as long as it has work, as a page does until the other one is there.
    pub(crate) fn leaves(&mut self, here: &mut Here, to: Leaves, is_visit: bool) {
        let left = match to {
            Leaves::To(asked) => {
                let sent = self.pages.sent(&self.world, asked);
                if leaves(&sent) && !here.is_made_again() {
                    self.assumes(here);
                    self.record(here, asked, None);
                }
                Left::To {
                    sent: Box::new(sent),
                    aim: self.pages.aim(&self.world, asked),
                }
            }
            Leaves::Reload => Left::Reload,
            Leaves::Go(delta) => Left::Go(delta),
        };
        if is_visit {
            self.did.push((self.since(), Did::Left(left)));
        }
    }

    /// How many milliseconds the page is old on the path that runs, by its own clock.
    pub(crate) fn since(&self) -> f64 {
        self.time() - self.pages.interpreter.start
    }

    fn time(&self) -> f64 {
        self.world.mem.get(Pages::path(&self.world)).time
    }

    /// The page has nothing to do before so many milliseconds pass, or before an answer comes.
    pub(crate) fn waits(&mut self, here: &mut Here, passes: Option<f64>) -> Then {
        let now = self.time();
        // A path that is made again gets each answer when it had it.
        if let Some(given) = here.given_next() {
            if passes.is_none_or(|passes| given.at <= now + passes) {
                self.give_answer(here, given);
            }
            return Then::Goes;
        }
        if here.is_made_again() && passes.is_some() {
            return Then::Goes;
        }
        let next = self.next_answer(here);
        let of = &here.way.requests;
        if let Some(open) = of.open.iter().find(|open| self.awaits_at(open.entry)) {
            return Then::Rests(open.entry);
        }
        match (next, passes) {
            (Some(next), passes) => {
                if passes.is_none_or(|passes| next.at <= now + passes) {
                    self.give_answer(here, next);
                }
                Then::Goes
            }
            (None, Some(_)) => Then::Goes,
            (None, None) => {
                let last = of.unsent.iter().next();
                Then::Rests(last.expect("it waits for one of its requests").entry)
            }
        }
    }

    /// The first answer that the path has of its requests, no sooner than now, as far as they are known. Those that did not leave are not
    /// open any more.
    pub(crate) fn next_answer(&mut self, here: &mut Here) -> Option<Given> {
        let now = self.time();
        let of = &mut here.way.requests;
        let entries = &self.network.entries;
        let mut unsent = of.unsent.clone();
        let mut next: Option<Given> = None;
        of.open.retain(|open| {
            match entries[open.entry as usize].came {
                None => {}
                Some(Came::Answer { took, .. }) => {
                    let at = (open.at + took).max(now);
                    if next.is_none_or(|next| at < next.at) {
                        next = Some(Given { open: *open, at });
                    }
                }
                Some(Came::Unsent) => {
                    unsent = unsent.with(*open);
                    return false;
                }
            }
            true
        });
        of.unsent = unsent;
        next
    }

    /// Whether the request at this place may have an answer yet.
    fn awaits_at(&self, entry: u32) -> bool {
        self.network.entries[entry as usize].came.is_none()
    }

    pub(crate) fn awaits_of(&self, of: &Requests) -> bool {
        of.open.iter().any(|open| self.awaits_at(open.entry))
    }

    pub(crate) fn give_answer(&mut self, here: &mut Here, given: Given) {
        let of = &mut here.way.requests;
        of.open.retain(|open| open.id != given.open.id);
        of.given = of.given.with(given);
        of.count += 1;
        let passes = given.at - self.time();
        self.pages.pass(&mut self.world, passes);
        let came = &self.network.entries[given.open.entry as usize].came;
        let Some(Came::Answer { answer, .. }) = came else {
            unreachable!("only an answer is given");
        };
        let answer = answer.clone();
        self.pages.answer(&mut self.world, given.open.id, answer);
    }

    /// Whether the request at this place did not leave: a path that rests for it does so for good.
    pub(crate) fn is_unsent(&self, entry: u32) -> bool {
        matches!(
            self.network.entries[entry as usize].came,
            Some(Came::Unsent)
        )
    }

    /// Lets a path rest until the request at this place is answered.
    pub(crate) fn rest_for(&mut self, entry: u32, path: Waiting) {
        self.network.entries[entry as usize].waiting.push(path);
    }

    /// Whether a path rests for an answer that is to come.
    pub(crate) fn awaits(&self) -> bool {
        let mut entries = self.network.entries.iter();
        entries.any(|of| of.came.is_none() && !of.waiting.is_empty())
    }
}

impl Network {
    /// The paths that rest, those first that rest for good.
    pub fn paths(&mut self) -> impl Iterator<Item = &mut Waiting> {
        let (unsent, open): (Vec<_>, Vec<_>) = self
            .entries
            .iter_mut()
            .partition(|of| matches!(of.came, Some(Came::Unsent)));
        let all = unsent.into_iter().chain(open);
        all.flat_map(|of| of.waiting.iter_mut())
    }
}

impl Requests {
    /// Whether one of them did not leave, for which a path waits for good.
    pub fn waits(&self) -> bool {
        self.unsent.iter().next().is_some()
    }

    /// The request at the place `was` is the one at the place `is`, which was answered.
    fn finds(&mut self, was: u32, is: u32) {
        let (found, rest): (Vec<Open>, Vec<Open>) =
            self.unsent.iter().partition(|open| open.entry == was);
        let mut unsent = Trail::default();
        for open in rest.into_iter().rev() {
            unsent = unsent.with(open);
        }
        self.unsent = unsent;
        let found = found.into_iter().map(|open| Open { entry: is, ..open });
        self.open.extend(found);
    }
}

/// Whether a request is one that a server answers. Fetch §4.3 "scheme fetch" gives every other scheme but a few a network error, and
/// an address that is none has one too.
///
/// Residual: `data:` and `blob:` addresses, which the browser answers itself, fail with the others. The next diff has Fetch §6
/// "data: URLs" processor. It shows as a page whose `data:` image fires `error`.
fn leaves(sent: &Sent) -> bool {
    debug_assert!(!NOTHING.starts_with("http"), "an attack's image fails");
    sent.address.starts_with("http:") || sent.address.starts_with("https:")
}

/// How often each number was counted. Two paths share what they have in common, and what one counts copies as many levels as
/// there are.
#[derive(Clone, Default)]
struct Counts(Option<Rc<All>>);

type All = Level<Level<Level<Level<Counted>>>>;

/// So many numbers, by the last of their digits.
const WIDE: u32 = 32;

#[derive(Clone, Default)]
struct Counted([u32; WIDE as usize]);

#[derive(Clone)]
struct Level<T>([Option<Rc<T>>; WIDE as usize]);

impl<T> Default for Level<T> {
    fn default() -> Level<T> {
        Level([const { None }; WIDE as usize])
    }
}

/// A part of the counts, for the numbers below `MOST`.
trait Digits: Clone + Default {
    const MOST: u32;
    fn get(&self, number: u32) -> u32;
    fn set(&mut self, number: u32, is: u32);
}

impl Digits for Counted {
    const MOST: u32 = WIDE;

    fn get(&self, number: u32) -> u32 {
        self.0[number as usize]
    }

    fn set(&mut self, number: u32, is: u32) {
        self.0[number as usize] = is;
    }
}

impl<T: Digits> Digits for Level<T> {
    const MOST: u32 = WIDE * T::MOST;

    fn get(&self, number: u32) -> u32 {
        let below = self.0[(number % WIDE) as usize].as_ref();
        below.map_or(0, |below| below.get(number / WIDE))
    }

    fn set(&mut self, number: u32, is: u32) {
        let below = &mut self.0[(number % WIDE) as usize];
        Rc::make_mut(below.get_or_insert_default()).set(number / WIDE, is);
    }
}

impl Counts {
    fn get(&self, number: u32) -> u32 {
        self.0.as_ref().map_or(0, |all| all.get(number))
    }

    fn set(&mut self, number: u32, is: u32) {
        assert!(number < All::MOST, "more requests than memory holds");
        Rc::make_mut(self.0.get_or_insert_default()).set(number, is);
    }
}

#[cfg(test)]
mod tests {
    use super::Counts;

    #[test]
    fn counts_are_kept_apart() {
        let numbers = || (0..100).map(|i| i * 331);
        let mut all = vec![Counts::default()];
        for number in numbers() {
            let mut next = all.last().unwrap().clone();
            next.set(number, number + 1);
            all.push(next);
        }
        for (count, counts) in all.iter().enumerate() {
            for (i, number) in numbers().enumerate() {
                let is = if i < count { number + 1 } else { 0 };
                assert_eq!(counts.get(number), is);
            }
        }
    }
}
