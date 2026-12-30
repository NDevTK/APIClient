//! What the paths of a page ask of outside, and what they get. Paths that ask the same are one request to who drives the page, and
//! its answer is one input that each of them has at its own moment: so long after it asked as the answer took. A path goes on
//! before an answer only where nothing that is still under way could have come first, so what a path does follows from what it
//! was given and never from which path ran before.
//!
//! Residual: a request that a server leaves open holds the solver's paths that wait for it, and their timers, until who sends it gives
//! up: how long an answer takes is known only once it is there. The next diff has the driver say how long a request has been open, which
//! an answer is no sooner than, as a visit has it (`person`). It shows as a page with a long poll whose forced paths rest while their
//! timers are due.

use crate::attacked::Lead;
use crate::breakout::NOTHING;
use crate::explorer::{Did, Explorer, Here, Item, READS, Waiting};
use crate::queue::{Rank, To};
use crate::shared::Shared;
use crate::stand::{Stand, drifts};
use crate::step::Step;
use crate::table::Table;
use crate::trail::Trail;
use crate::way::Way;
use renderer_base::Work;
use renderer_compile::compiler::{Compiler, Step as Read};
use renderer_content::source::Entry as Entered;
use renderer_heap::Value;
use renderer_js::store::Name;
use renderer_page::caches::{Does, Done};
use renderer_page::databases;
use renderer_page::locks;
use renderer_page::service_workers;
use renderer_page::source::{is_attackers, is_item};
use renderer_page::{
    Aim, Answer, Asked, Comes, Destination, Ends, Filter, Happened, Heard, Leaves, Load, Own,
    Pages, Reply, Says, Sent, TextPiece, Use, Wants, Weighs, text_of_script,
};
use std::collections::HashMap;
use std::rc::Rc;

/// How the path came to be that asks. A path without either is what a visit of the page does.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Marks {
    /// Its texts do not give all of its answers.
    pub forced: bool,
    /// A source holds another text than on the visit, or somebody did something to the page.
    pub pinned: bool,
}

impl Marks {
    pub(crate) fn of(way: &Way) -> Marks {
        Marks {
            forced: way.given() > 0,
            // One that is due did nothing yet, and a path that is made again has it due from its start.
            pinned: !way.acts.is_empty() || way.sources.count_changed() > 0,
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
    /// What [`Sent::document`] and [`Sent::loads`] of later ones say for its document is one more than this, so that 0 is the page's own.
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
    /// It did not leave, and what the server would have said is not known. A path that waits for it does so for good, and another goes on with
    /// a reply that is made up: see [`Made`].
    Unsent,
}

/// Where the visit goes from the page, as [`Leaves`] says it.
#[derive(Clone, PartialEq, Debug)]
pub enum Left {
    To { sent: Box<Sent>, aim: Aim },
    Reload(u32),
    Go(u32, i32),
}

/// The answer to a request for a script on the visit that a person has before them, whose text is read before the page has it.
pub(crate) struct Ahead {
    number: u32,
    came: Came,
    text: Compiler,
}

/// The length of a text that is worth that, in units: a shorter one is read in less time than a frame takes.
const LONG: usize = 1 << 16;

struct Entry {
    marks: Marks,
    /// Of a request for a script, what it is.
    script: Option<Entered>,
    /// What came so far of one that has more than one answer, a socket's and one that comes in pieces, each so many milliseconds behind
    /// the asking. One that did not leave has `came` alone.
    heard: Vec<(Comes, f64)>,
    /// What was asked, and how many equal ones its paths had asked before.
    sent: Rc<Sent>,
    is_whole: bool,
    before: u32,
    came: Option<Came>,
    /// What the page may know of how it came: said before the last of it.
    load: Load,
    /// When it was asked by the page's clock, and how much time had gone by outside of the page then.
    at: f64,
    asked: f64,
    /// The paths that rest until it is answered, or for good where it was not sent, each with the moment until which it does: see
    /// [`Then::Rests`].
    waiting: Vec<(Option<f64>, Waiting)>,
}

impl Entry {
    /// Whether what came first is an error of the network, whether the server refuses, and whether it has nothing to say, whole or in pieces.
    fn says_nothing(&self) -> (bool, bool, bool) {
        let first = self.heard.first().map(|(comes, _)| comes);
        let ends = |comes: &Comes| matches!(comes, Comes::Ends(_));
        match (&self.came, first) {
            (Some(Came::Answer { answer, .. }), _) => match answer {
                Answer::Failed | Answer::Forbidden(_) => (true, true, true),
                Answer::Reply(reply) => (false, reply.status >= 400, reply.body.is_empty()),
                _ => (false, false, false),
            },
            (_, Some(Comes::Head(reply))) => {
                let is_empty = self.heard.get(1).is_some_and(|(next, _)| ends(next));
                (false, reply.status >= 400, is_empty)
            }
            (_, Some(Comes::Ends(_) | Comes::Forbidden(_))) => (true, true, true),
            _ => (false, false, false),
        }
    }
}

/// The requests that are equal, by how many equal ones their paths had asked before.
struct Equal {
    number: u32,
    /// The places among `Network::entries`, more than one where a path of fewer marks asked too.
    asked: Vec<Vec<u32>>,
}

#[derive(Default)]
pub(crate) struct Network {
    /// Beside each whether a path had a value for each part of it: see filled.rs.
    equal: HashMap<(Rc<Sent>, bool), Equal>,
    entries: Vec<Entry>,
    /// Those that who drives the page was not told of yet.
    asks: Vec<Ask>,
}

/// A reply that nobody sent, to a request that did not leave. What the page reads of it is unknown, and its text is sought as that of any
/// source is: so the path learns what such a reply has to say by what the page asks of it. The path is forced from there on. The text of a
/// reply that came is made up too where the page was given another status of it: what a server sends beside a refusal is not what it would
/// have sent.
///
/// Residual. Not covered: a header of one, where a redirect led, and an error of the network in its place. The next diff builds: the headers
/// as sources, asked for by name. Absence shows as: a page that goes by a header has the one arm that a reply of JSON has.
#[derive(Clone, Debug)]
pub(crate) struct Made {
    /// The number of its request in the page, and the method and address of that. Of an item of the storage 0, and the name of the source.
    pub id: u32,
    pub to: String,
}

impl Made {
    pub fn is_item(&self) -> bool {
        is_item(&self.to)
    }

    /// What it is, for a person: the address without what a page puts behind its path, and not all of a long one.
    pub fn words(&self) -> String {
        const MOST: usize = 160;
        let to = self.to.split(['?', '#']).next().unwrap_or_default();
        to.chars().take(MOST).collect()
    }
}

/// How many milliseconds such a reply takes. A placeholder: any order that the event loop allows is one of a visit, and what of a page tells
/// two of them apart on forced paths was not looked at.
const MADE_BEHIND: f64 = 1.0;

/// What it says: JSON with nothing in it, which most of what a script asks a server for is read as.
pub(crate) const MADE: &str = "{}";

/// A request that has no answer on its path yet.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Open {
    /// Its number in the page.
    id: u32,
    /// Its place among the requests of all paths.
    entry: u32,
    /// When it was asked, on the path's clock.
    at: f64,
    /// How much of [`Entry::heard`] the path was given.
    heard: u32,
    behind: Behind,
}

/// How a path goes on whose request did not leave.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Behind {
    /// Nothing of the page hears that nothing came.
    Nothing,
    /// A script reads what comes, so a reply is made up: see [`Made`].
    Reply,
    /// The page waits for a file of its own. A path that somebody forced goes on as if there were none, or nothing in it where that is a style
    /// sheet, which is what a page is made to bear.
    File,
    Sheet,
}

impl Behind {
    fn of(purpose: Use, mode: &str) -> Behind {
        match purpose {
            Use::Fetch | Use::Exchange | Use::Pauses if mode != "no-cors" => Behind::Reply,
            Use::Style | Use::BlockingStyle | Use::RenderBlockingStyle | Use::Import => {
                Behind::Sheet
            }
            Use::Blocks
            | Use::Deferred
            | Use::Async
            | Use::Ordered
            | Use::Worker
            | Use::Imported
            | Use::Module
            | Use::JsonModule
            | Use::TextModule
            | Use::StyleModule
            | Use::Image
            | Use::LazyImage
            | Use::Backdrop
            | Use::Drawing
            | Use::Font
            | Use::Track
            | Use::Media => Behind::File,
            _ => Behind::Nothing,
        }
    }
}

/// An answer that a path was given, and when.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Given {
    open: Open,
    pub at: f64,
    /// When it came, which was before that where the path was busy: by this it stands among all else that came.
    pub came: f64,
    /// It is none: the request did not leave, and the path is the one that goes on without a reply.
    is_none: bool,
    /// It is one that is made up, whatever came.
    is_made: bool,
}

/// The number in the page of the request that stands for what the page hears of other renderers, and its place among those of all paths: see
/// told.rs. Each path has it open, and what comes of it has its moment on the page's clock.
pub(crate) const TOLD: u32 = u32::MAX;
pub(crate) const TOLD_AT: u32 = 0;

/// The place of that of the page's own document, where its text comes in pieces.
const PAGE_AT: u32 = 1;

impl Open {
    /// The request that the clock of its agent is asked by.
    fn clock(&self) -> u32 {
        if self.id == TOLD { 0 } else { self.id }
    }
}

impl Given {
    /// Which of the things that come of its request it is.
    pub fn heard(&self) -> u32 {
        self.open.heard
    }

    /// The number of its request in the page.
    pub fn id(&self) -> u32 {
        self.open.id
    }

    /// The place of that among the requests of all paths.
    pub fn entry(&self) -> u32 {
        self.open.entry
    }
}

/// What a path knows of its requests.
#[derive(Clone, Default)]
pub(crate) struct Requests {
    /// How many it asked of each equal one, by `Equal::number`.
    counts: Table<u32>,
    /// The place among the requests of all paths of each that asked for a style sheet or a script, by its number in the page.
    named: Table<u32>,
    /// Those that asked for something and may have an answer to come, or more of one.
    open: Shared<Open>,
    /// The same of what the page asked for before a call that nobody made, while the path is there for what came of that.
    aside: Shared<Open>,
    /// The first of these as the path began: the page's own document, where its text comes in pieces.
    page: Option<Open>,
    /// Those of which it knows that they did not leave.
    unsent: Trail<Open>,
    /// The last moment until which an agent computed while no answer came: none that is known later has one before it, or a path that is made again
    /// would have it sooner than this one had.
    passed: Option<f64>,
    pub given: Trail<Given>,
    pub count: u32,
}

/// What a path does that can do nothing before an answer comes or time passes.
pub(crate) enum Then {
    /// The page's clock goes on.
    Goes,
    /// An answer comes to it, or did before.
    Gives,
    /// It rests until the request at this place is answered, or until as much time has gone by outside of the page that what it does next
    /// comes before any answer: HTML §8.1.7.3 has the event loop go on while a fetch is out, and one may never end. In milliseconds since
    /// the page began, by [`Explorer::clock`]; none where nothing else is due.
    Rests(u32, Option<f64>),
    /// It is made again, and its page waits where it went on: see [`drifts`].
    Drifts,
}

impl Requests {
    /// No answer comes to what the page asked for until now, before [`Requests::takes_up`].
    pub fn sets_aside(&mut self) {
        self.aside.append(&mut self.open);
    }

    pub fn takes_up(&mut self) {
        self.open.append(&mut self.aside);
    }
}

/// What of the request the zone would take for that of a renderer that lies: host/src/solving/requests.rs.
fn refused(sent: &Sent) -> Option<String> {
    // These have headers and addresses of their own kinds, which no script gives, and what the page has itself no server is asked for.
    let is_special = matches!(sent.destination, Destination::Socket | Destination::Events);
    // Where a document of another renderer has its frame go, the zone alone knows: what is asked for has the number of that and no address.
    let goes = sent.frame.as_ref().is_some_and(|frame| frame.goes != 0);
    if is_special || goes || sent.own.is_some() || sent.loads != 0 {
        return None;
    }
    let bytes = |text: &str| request_headers::byte_string(text);
    let mut all = Vec::new();
    for (name, value) in &sent.headers {
        let Some(value) = bytes(value) else {
            return Some(format!("the value of the header {name:?}"));
        };
        all.push((name.as_bytes(), value));
    }
    let headers = all.iter().map(|(name, value)| (*name, &value[..]));
    let is_address = url::Url::parse(&sent.address, None).is_some();
    request_headers::refused(&sent.method, headers)
        .or_else(|| (!is_address).then(|| format!("the address {:?}", sent.address)))
}

impl Network {
    pub fn new() -> Network {
        let mut new = Network::default();
        new.entries.push(Entry {
            marks: Marks::default(),
            script: None,
            heard: Vec::new(),
            sent: Sent::of_page("").into(),
            is_whole: true,
            before: 0,
            came: None,
            load: Load::default(),
            at: 0.0,
            asked: 0.0,
            waiting: Vec::new(),
        });
        new
    }

    /// This came of other renderers, at this moment on the page's clock.
    pub fn has_told(&mut self, comes: Comes, at: f64) {
        self.entries[TOLD_AT as usize].heard.push((comes, at));
    }

    /// Those of the paths that rest which are such rest no more.
    pub fn lets_go(&mut self, mut is_such: impl FnMut(&mut Waiting) -> bool) -> Vec<Waiting> {
        let mut all = Vec::new();
        for of in &mut self.entries {
            let these = of.waiting.extract_if(.., |(_, path)| is_such(path));
            all.extend(these.map(|(_, path)| path));
        }
        all
    }

    /// What a path knows that begins, by its clock, with a document whose text is still to come. That is as a request with the number 0, of which
    /// nobody is told, and whose pieces come to each path at the moment that they came.
    pub fn page(&mut self, address: &str, start: f64) -> Requests {
        let mut way = Way::default();
        let (sent, now) = (Sent::of_page(address), (Some((0.0, 0)), 0.0));
        let entry = self.entry(&mut way, Marks::default(), (sent, true), now);
        self.asks.clear();
        debug_assert_eq!(entry, Some(PAGE_AT), "nobody asked before");
        let page = Open {
            id: 0,
            entry: entry.expect("nobody asked before"),
            at: start,
            heard: 0,
            behind: Behind::Nothing,
        };
        Requests::start(Some(page))
    }

    /// The place of the entry for the request of a path, which asks at this moment and behind so many acts. Without them, none is asked that nobody asked yet.
    /// `is_whole`: whether it has a value for each part, else it is held back.
    fn entry(
        &mut self,
        way: &mut Way,
        marks: Marks,
        (sent, is_whole): (Sent, bool),
        (at, gone): (Option<(f64, usize)>, f64),
    ) -> Option<u32> {
        let sent = Rc::new(sent);
        let next = u32::try_from(self.equal.len()).expect("requests that are in memory");
        let equal = self.equal.entry((sent.clone(), is_whole)).or_insert(Equal {
            number: next,
            asked: Vec::new(),
        });
        let before = way.requests.counts.get(equal.number).copied();
        let before = before.unwrap_or(0);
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
        // A method that nobody knows is none that a request could have, and such a one is not asked for.
        let is_one = is_whole && !sent.method.is_empty();
        let why = refused(&sent).filter(|_| is_one);
        if let Some(why) = &why {
            let headers = &sent.headers;
            debug_assert!(
                false,
                "a request that no script can make: {why} of {headers:?}"
            );
            renderer_base::check::reached(
                file!(),
                line!(),
                "a request that no script can make is not asked for",
            );
        }
        let is_one = is_one && why.is_none();
        self.entries.push(Entry {
            marks,
            script: None,
            heard: Vec::new(),
            sent: sent.clone(),
            is_whole,
            before,
            came: (!is_one).then_some(Came::Unsent),
            load: Load::default(),
            at,
            asked: gone,
            waiting: Vec::new(),
        });
        self.asks.extend(is_one.then_some(Ask {
            number,
            marks,
            sent,
            at,
            behind,
        }));
        Some(number)
    }

    /// Whether the request at this place was held back for a part that it has no value for, and is one by which a script only asks a server for something:
    /// RFC 9110 §9.2.1 "Safe Methods".
    pub fn is_held(&self, entry: u32) -> bool {
        let of = &self.entries[entry as usize];
        let is_safe = matches!(&of.sent.method[..], "GET" | "HEAD" | "OPTIONS");
        !of.is_whole && is_safe && of.sent.destination == Destination::None
    }

    pub fn sent(&self, entry: u32) -> &Sent {
        &self.entries[entry as usize].sent
    }

    /// The place of the entry for the request that goes in the place of this one, which was held back, and is asked for when that was: no path need run as
    /// a value for it comes.
    pub fn fills(&mut self, sent: Sent, (held, behind): (u32, usize), gone: f64) -> u32 {
        let at = (self.entries[held as usize].at, behind);
        let marks = Marks {
            forced: true,
            pinned: false,
        };
        let entry = self.entry(&mut Way::default(), marks, (sent, true), (Some(at), gone));
        entry.expect("it is asked now")
    }
}

/// What a path hears of a reply that is there whole, where it heard this piece of the one before: all of it with the head, since that one's pieces say
/// nothing of how long this is.
fn in_its_place(reply: Reply, comes: &Comes) -> Vec<Comes> {
    match comes {
        Comes::Head(_) => {
            let body = reply.body.to_vec();
            let head = Reply {
                body: Vec::new().into(),
                ..reply
            };
            vec![Comes::Head(head), Comes::Bytes(body)]
        }
        Comes::Bytes(_) => Vec::new(),
        Comes::Ends(_) | Comes::Forbidden(_) => vec![Comes::Ends(Ends::Whole)],
        Comes::Socket(_) | Comes::Markup(_) | Comes::Told(_) => {
            unreachable!("none of these is of a reply")
        }
    }
}

impl Explorer<'_> {
    /// The requests that were made since this was asked last. Each wants [`Explorer::came`].
    pub fn asks(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.network.asks)
    }

    /// Says what the page may know of how the answer came: before that, or its head.
    pub fn loaded(&mut self, number: u32, load: Load) {
        self.network.entries[number as usize].load = load;
    }

    /// Says how long the body of an answer that came in pieces was before its codings: before its end.
    pub fn measured(&mut self, number: u32, length: u64) {
        self.network.entries[number as usize].load.sizes.encoded = length;
    }

    /// Says what came of a request, once of each, and lets the paths go on that wait for it. A long script is read first where a person has the
    /// page before them, between the page's own work, as Chrome reads it on another thread: until then the page has frames and hears them.
    ///
    /// Who has a reply whole gives it so, and a page that wants it in pieces hears those: one that a server sends has them too.
    pub fn came(&mut self, number: u32, came: Came) {
        let is_whole = self.network.sent(number).wants == Wants::Whole;
        let came = match came {
            Came::Answer {
                answer: Answer::Reply(mut reply),
                took,
            } if !is_whole => {
                let body = std::mem::take(&mut reply.body);
                self.heard(number, Comes::Head(reply), took);
                if !body.is_empty() {
                    self.heard(number, Comes::Bytes(body.to_vec()), took);
                }
                return self.heard(number, Comes::Ends(Ends::Whole), took);
            }
            came => came,
        };
        let script = self.network.entries[number as usize].script.clone();
        if let Some(entry) = script.filter(|_| self.person.is_some())
            && let Came::Answer {
                answer: Answer::Reply(reply),
                ..
            } = &came
            && reply.body.len() >= LONG
        {
            let text = text_of_script(reply, matches!(entry, Entered::Module));
            let text = Compiler::text(text.into(), entry);
            self.ahead.push_back(Ahead { number, came, text });
            return;
        }
        self.has_come(number, came);
    }

    /// Reads a piece of the first script that came and that the page has not yet, unless it is the page's turn.
    pub(crate) fn reads_ahead(&mut self) -> bool {
        let Some(first) = self.ahead.front_mut().filter(|_| self.ahead_first > 0) else {
            return false;
        };
        self.ahead_first = self.ahead_first.saturating_sub(u64::from(READS));
        let read = first.text.step(self.store, &mut Work::new(READS));
        if !matches!(read, Read::More) {
            // One that is wrong or not built is found so again by who evaluates it.
            let Ahead { number, came, .. } = self.ahead.pop_front().expect("just seen");
            self.has_come(number, came);
        }
        true
    }

    fn has_come(&mut self, number: u32, came: Came) {
        let mut came = came;
        if let Came::Answer { took, .. } = &mut came {
            *took = self.took(number, *took);
        }
        let of = &mut self.network.entries[number as usize];
        assert!(of.came.is_none(), "request {number} was answered twice");
        let is_answered = matches!(came, Came::Answer { .. });
        of.came = Some(came);
        self.learns_from(number);
        self.wakes_of(number);
        if is_answered {
            self.gives_equal(number);
        }
    }

    /// What a server says in JSON are examples for the parts of records that have no value. The reply to this request is there, whole or in all its pieces.
    fn learns_from(&mut self, number: u32) {
        let of = &self.network.entries[number as usize];
        let whole = match &of.came {
            Some(Came::Answer {
                answer: Answer::Reply(reply),
                ..
            }) => Some(reply),
            _ => None,
        };
        let head = of.heard.iter().find_map(|(comes, _)| match comes {
            Comes::Head(head) => Some(head),
            _ => None,
        });
        let is_said = |reply: &&Reply| {
            (200..300).contains(&reply.status) && reply.kind_of_content().contains("json")
        };
        let Some(reply) = whole.or(head).filter(is_said) else {
            return;
        };
        let pieces = of.heard.iter().filter_map(|(comes, _)| match comes {
            Comes::Bytes(bytes) => Some(&bytes[..]),
            _ => None,
        });
        let body: Vec<&[u8]> = [&reply.body[..]].into_iter().chain(pieces).collect();
        let body = body.concat();
        let text = String::from_utf8_lossy(&body);
        let better = (self.examples).hears(&of.sent.method, &of.sent.address, &text);
        self.is_better(better);
    }

    /// How long this took by the page's clock, which is told now of a request: see `Person::moment`.
    fn took(&mut self, number: u32, took: f64) -> f64 {
        let asked = self.network.entries[number as usize].at;
        match &mut self.person {
            Some(person) => {
                let at = person.moment(asked + took);
                self.gone = self.gone.max(at);
                at - asked
            }
            None => took,
        }
    }

    /// Lets the paths go on that wait for the request at this place.
    fn wakes_of(&mut self, number: u32) {
        let waiting = std::mem::take(&mut self.network.entries[number as usize].waiting);
        self.wakes();
        for (_, path) in waiting {
            self.goes_on(path.into());
        }
    }

    /// An equal one that did not leave has the answer of this one too, on a path that has gone on to nothing behind it.
    fn gives_equal(&mut self, number: u32) {
        let of = &self.network.entries[number as usize];
        let (marks, before) = (of.marks, of.before);
        let equal = (of.sent.clone(), of.is_whole);
        for other in self.network.equal[&equal].asked[before as usize].clone() {
            let of = &mut self.network.entries[other as usize];
            if !marks.are_of(of.marks) || !matches!(of.came, Some(Came::Unsent)) {
                continue;
            }
            for (_, mut path) in std::mem::take(&mut of.waiting) {
                path.stand.way.requests.finds(other, number);
                self.goes_on(path.into());
            }
        }
    }

    /// The next piece of the text of a document that comes in pieces, or its end, so many milliseconds after the page began.
    pub fn reads(&mut self, text: TextPiece<&str>, at: f64) {
        let text = text.map(|text| self.store.name(text));
        let first = self.network.entries.get(PAGE_AT as usize);
        let first = first.map(|of| of.sent.destination);
        assert_eq!(first, Some(Destination::Document), "its text was whole");
        self.heard(PAGE_AT, Comes::Markup(text), at);
    }

    /// Says what came next of a request that has more than one answer, so many milliseconds behind its asking, and lets the paths go on that
    /// wait for it.
    pub fn heard(&mut self, number: u32, comes: Comes, took: f64) {
        let took = self.took(number, took);
        let of = &mut self.network.entries[number as usize];
        assert!(of.came.is_none(), "request {number} did not leave");
        if let Comes::Bytes(bytes) = &comes {
            of.load.sizes.decoded += bytes.len() as u64;
        }
        let is_whole = matches!(comes, Comes::Ends(Ends::Whole));
        of.heard.push((comes, took));
        let is_first = of.heard.len() == 1;
        if is_whole {
            self.learns_from(number);
        }
        self.wakes_of(number);
        if is_first {
            self.gives_equal(number);
        }
    }

    /// The page does something with a socket, or gives a request up. The visit that a person has before them does it to the server; a path
    /// of the solver is given what that visit's was, so its own only has to be as if it had left.
    fn says(&mut self, here: &mut Here, asked: Asked, (socket, says): (u32, Says), sent: Sent) {
        let open = &here.way.requests.open;
        let place = open.iter().position(|open| open.id == socket);
        let entry = place.map(|at| open[at].entry);
        let is_message = matches!(says, Says::Text | Says::Bytes);
        if is_message && !here.is_made_again() {
            self.assumes(here);
            self.record(here, asked, entry);
        }
        Pages::was_said(&mut self.world, asked);
        if says == Says::Drops {
            here.way.requests.gives_up(socket);
        }
        let (Some(place), Some(number)) = (place, entry) else {
            return;
        };
        if says != Says::Drops && self.person.is_none() && !is_message {
            here.way.requests.open.remove(place);
        }
        let bytes = sent.body.unwrap_or_default();
        if self.person.is_some() {
            let did = Did::Says {
                number,
                says,
                bytes,
            };
            self.did.push((self.since(), did));
            return;
        }
        let heard = match says {
            Says::Text | Says::Bytes => Heard::Left(bytes.len() as u32),
            // RFC 6455 §7.1.5 "the WebSocket connection close code" of a frame without one is 1005.
            Says::Closes(code) => Heard::Closed {
                is_clean: true,
                code: code.unwrap_or(1005),
                reason: String::from_utf8(bytes).expect("a reason is written in UTF-8"),
            },
            Says::Drops => return,
        };
        self.pages
            .hears(&mut self.world, socket, &Comes::Socket(heard));
    }

    /// The page asks for something. Whether the path goes on, which it does not where `asks` is off and nobody asked before.
    pub(crate) fn asked(&mut self, here: &mut Here, asked: Asked, asks: bool) -> bool {
        let mut sent = self.pages.sent(&self.world, asked);
        // Paths that ask the same number their requests each in its own way.
        sent.by = sent.by.map(|id| {
            let known = here.way.requests.named.get(id).copied();
            known.expect("a sheet or a script was asked for ahead of what it names")
        });
        if let Some(says) = sent.says {
            self.says(here, asked, says, sent);
            return true;
        }
        if asked.purpose == Use::Window {
            // Behind a click that only a path makes, so no visit has its window open.
            self.leaves_to(here, asked, &sent);
            return true;
        }
        let names = matches!(
            sent.destination,
            Destination::Style
                | Destination::Script
                | Destination::Worker
                | Destination::SharedWorker
                | Destination::ServiceWorker
        );
        if let Some(own) = &sent.own
            && self.person.is_none()
            && (here.way.composing.of.is_some() || Marks::of(&here.way) != Marks::default())
        {
            // What such a path does is in its own world, whatever stood in what the visit has.
            let apart = match own {
                Own::Caches(Does::Finds | Does::Reads(_))
                | Own::Workers(service_workers::Does::Finds)
                | Own::Databases(databases::Does::Comes { .. } | databases::Does::Lists) => None,
                Own::Caches(_) => Some(Answer::Kept(Done::Apart)),
                Own::Workers(_) => Some(Answer::Served(service_workers::Done::Apart)),
                Own::Databases(_) => Some(Answer::Databases(databases::Done::Apart)),
                Own::Locks(_) => Some(Answer::Locks(locks::Done::Apart)),
                Own::Weighs => Some(Answer::Weighs(Weighs::NOTHING)),
            };
            if let Some(apart) = apart {
                self.pages.answer(&mut self.world, asked.id, 0, apart);
                return true;
            }
        }
        if !leaves(&sent) {
            self.pages
                .answer(&mut self.world, asked.id, 0, Answer::Failed);
            return true;
        }
        if here.way.composing.of.is_some() {
            if !self.comes_to(here, asked) {
                self.asks_again(here, asked, sent);
            }
            return true;
        }
        if self.serves(here, asked, &sent) {
            return true;
        }
        if let Some(written) = self.pages.parts(&self.world, asked).written
            && !here.is_made_again()
        {
            if asked.purpose.runs() {
                self.loads(here, written);
            } else if is_of_a_script(asked.purpose) {
                self.sends(here, written);
            }
        }
        let lead = self.led_by(here);
        let led = (lead == Some(Lead::Attacker)).then(|| sent.clone());
        let marks = Marks::of(&here.way);
        let name = self.without_query(&sent);
        let behind = Behind::of(asked.purpose, sent.mode);
        let is_script = sent.destination == Destination::Script;
        let at = self.pages.time_of(&self.world, asked.id);
        let since = self.since();
        let wants = sent.wants;
        let lacking = self.lacking(here, asked);
        // A document that a frame has by itself, as `srcdoc` and `data:` say it, is nothing of a server's, nor is what a page keeps.
        let is_served =
            sent.own.is_none() && (asked.purpose != Use::Frame || sent.address.starts_with("http"));
        let entry = self.network.entry(
            &mut here.way,
            marks,
            (sent, lacking.is_none()),
            (asks.then_some((since, self.did.len())), self.gone),
        );
        if let Some(entry) = entry.filter(|_| is_script) {
            self.network.entries[entry as usize].script = Some(match asked.purpose {
                Use::Module => Entered::Module,
                _ => Entered::Script,
            });
        }
        if asks && is_served && !here.is_made_again() && asked.purpose != Use::FrameLoads {
            self.assumes(here);
            let is_new = self.record(here, asked, entry) && self.is_another(name);
            match led {
                Some(sent) => self.attacked(here, asked, sent),
                None if lead.is_some() => {
                    self.asked_unled(here, asked, lead == Some(Lead::Person));
                }
                None => {}
            }
            // Where the page goes on with what such a function gave, it asks for what it asks for anyway.
            let is_placed = here
                .way
                .called()
                .is_some_and(|called| called.instead.is_some());
            let is_calls = is_of_a_script(asked.purpose) && (is_new || !is_placed);
            if is_calls || is_new && asked.purpose.runs() {
                self.has_asked(here, is_new);
            }
            self.asked_new += u64::from(is_new && is_of_a_script(asked.purpose));
            here.brings |= is_new;
            here.rank.loads |= is_new && is_script;
        }
        if let Some(mut entry) = entry {
            let went = lacking.and_then(|of| self.went_for(entry, &of));
            entry = went.filter(|_| !names).unwrap_or(entry);
            debug_assert!(
                self.network.sent(entry).wants == wants,
                "a request has the reply of one that takes it as {:?}, and wants it as {wants:?}",
                self.network.sent(entry).wants
            );
            if names {
                here.way.requests.named.set(asked.id, entry);
            }
            here.way.requests.open.push(Open {
                id: asked.id,
                entry,
                at,
                heard: 0,
                behind,
            });
        }
        entry.is_some()
    }

    /// The page asks on a path that makes a request again for one that comes before that: it has the answers that the path of the record had for
    /// its request of this number, whatever it asks for now, and nobody is asked.
    fn asks_again(&mut self, here: &mut Here, asked: Asked, sent: Sent) {
        let names = matches!(
            sent.destination,
            Destination::Style
                | Destination::Script
                | Destination::Worker
                | Destination::SharedWorker
                | Destination::ServiceWorker
        );
        let behind = Behind::of(asked.purpose, sent.mode);
        let at = self.pages.time_of(&self.world, asked.id);
        let marks = Marks {
            forced: true,
            pinned: true,
        };
        // A script that stands still for a reply has none that comes in pieces, though it was one that does not on the path of the record.
        let own = here.way.composing.entry(asked.id);
        let own = own.filter(|own| self.network.sent(*own).wants == sent.wants);
        let equal = self
            .network
            .entry(&mut here.way, marks, (sent, true), (None, self.gone));
        let Some(entry) = own.or(equal) else {
            return;
        };
        if names {
            here.way.requests.named.set(asked.id, entry);
        }
        here.way.requests.open.push(Open {
            id: asked.id,
            entry,
            at,
            heard: 0,
            behind,
        });
    }

    /// The method and the address without its query, as one name.
    fn without_query(&self, sent: &Sent) -> Name {
        let address = sent.address.split(['?', '#']).next().unwrap_or_default();
        self.store.name(&format!("{} {address}", sent.method))
    }

    /// Whether a request that no path had made says something of the app. One that is asked anew with another value in its query, as a poll with
    /// the time in it, says less each time: the first does, and then each that makes them twice as many.
    fn is_another(&mut self, name: Name) -> bool {
        let count = self.asked_of.entry(name).or_default();
        *count += 1;
        count.is_power_of_two()
    }

    /// Whether the path asks the attacker's own server for something: a script, which is the attack's program, or what a script reads, whose
    /// text is a source. Then nobody is asked.
    fn serves(&mut self, here: &mut Here, asked: Asked, sent: &Sent) -> bool {
        if !is_attackers(&sent.address) {
            return false;
        }
        let fails = match asked.purpose {
            Use::Socket => Some(Comes::Socket(Heard::Failed)),
            Use::Events => Some(Comes::Ends(Ends::Refused)),
            _ => None,
        };
        if let Some(fails) = fails {
            if here.attack().is_none() && !here.is_made_again() {
                self.asks_attackers(here, asked, sent);
            }
            self.pages.hears(&mut self.world, asked.id, &fails);
            return true;
        }
        let (kind, body) = match here.attack() {
            Some(attack) if asked.purpose.runs() => {
                let body = format!("alert({})", attack.number);
                here.way.served.push(Step::Serve {
                    method: sent.method.clone(),
                    address: sent.address.clone(),
                    body: body.clone(),
                });
                ("text/javascript", body)
            }
            _ if is_of_a_script(asked.purpose) => {
                if here.attack().is_none() && !here.is_made_again() {
                    self.asks_attackers(here, asked, sent);
                }
                // An example that is a text as well as JSON, as that of a message is.
                ("text/html", "\"\"".to_owned())
            }
            _ => return false,
        };
        let header = |name: &str, value: &str| (name.to_owned(), value.to_owned());
        let origin = url::Url::parse(&self.address, None);
        let origin = origin.map_or("null".to_owned(), |url| url.origin().to_string());
        let reply = Reply {
            url: sent.address.clone(),
            status: 200,
            kind: Filter::Cors,
            headers: vec![
                header("Content-Type", kind),
                header("Access-Control-Allow-Origin", &origin),
                header("Access-Control-Allow-Credentials", "true"),
            ],
            body: body.into_bytes().into(),
            ..Reply::default()
        };
        let answer = Answer::Reply(reply);
        self.pages.answer(&mut self.world, asked.id, 0, answer);
        true
    }

    /// Says the request of a navigation, whose answer the page hears nothing of. Whether the path is there for all it does, and not for one request.
    fn leaves_to(&mut self, here: &mut Here, asked: Asked, sent: &Sent) -> bool {
        if here.way.composing.of.is_some() {
            self.comes_to(here, asked);
            return false;
        }
        if leaves(sent) && !here.is_made_again() {
            self.assumes(here);
            here.brings |= self.record(here, asked, None);
        }
        true
    }

    /// The page goes to another document. The path goes on as long as it has work, as a page does until the other one is there.
    pub(crate) fn leaves(&mut self, here: &mut Here, to: Leaves, is_visit: bool) {
        let left = match to {
            Leaves::To(asked) => {
                let sent = self.pages.sent(&self.world, asked);
                if !self.leaves_to(here, asked, &sent) {
                    return;
                }
                Left::To {
                    sent: Box::new(sent),
                    aim: self.pages.aim(&self.world, asked),
                }
            }
            Leaves::Reload(document) => Left::Reload(document),
            Leaves::Go(document, delta) => Left::Go(document, delta),
        };
        if is_visit {
            self.did.push((self.since(), Did::Left(left)));
        }
    }

    /// How many milliseconds the page is old on the path that runs, by its own clock.
    pub(crate) fn since(&self) -> f64 {
        self.time() - self.pages.interpreter.start
    }

    pub(crate) fn time(&self) -> f64 {
        self.world.mem.get(Pages::path(&self.world)).time
    }

    /// The page has nothing to do before so many milliseconds pass, or before an answer comes.
    pub(crate) fn waits(&mut self, here: &mut Here, passes: Option<f64>) -> Then {
        let now = self.time();
        // A path that is made again gets each answer when it had it.
        if let Some(given) = here.given_next() {
            if passes.is_none_or(|passes| given.at <= now + passes) {
                self.give_answer(here, given);
                return Then::Gives;
            }
            return Then::Goes;
        }
        if let Some(given) = here.awaits_request()
            && passes.is_none()
        {
            let sent = &self.network.entries[given.open.entry as usize].sent;
            let at = given.at - self.pages.interpreter.start;
            drifts(&format!(
                "{} {} has its answer at {at} ms and is not asked for: {}",
                sent.method,
                sent.address,
                here.says_replay()
            ));
            return Then::Drifts;
        }
        let has_left = here.way.composing.has_left();
        if here.is_made_again() && !has_left && passes.is_some() {
            return Then::Goes;
        }
        let next = self.next_answer(here);
        let of = &here.way.requests;
        // An answer that is not there yet took at least as long as it was not.
        let late = |open: &Open| {
            let asked = self.network.entries[open.entry as usize].asked;
            (open.at + self.gone - asked, open.entry)
        };
        let out = of.open.iter().filter(|open| self.awaits_at(open));
        let first = out.map(late).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((until, entry)) = first {
            let moments = [next.map(|next| next.at), passes.map(|passes| now + passes)];
            let moment = moments.into_iter().flatten().min_by(f64::total_cmp);
            if moment.is_none_or(|moment| moment > until) {
                let more = moment.map(|moment| self.gone + moment - until);
                return Then::Rests(entry, more);
            }
        }
        match (next, passes) {
            (Some(next), passes) => {
                if passes.is_some_and(|passes| next.at > now + passes) {
                    return Then::Goes;
                }
                self.passes_to_told(here, &next);
                match here.way.composing.of.is_some() {
                    true => self.give_answer(here, next),
                    false => self.has_answer(here, next),
                }
                Then::Gives
            }
            (None, Some(_)) => Then::Goes,
            // A socket that is open holds nothing up, and what comes over it may be all that is to come.
            (None, None) => {
                let asked = |all: &Shared<Open>| all.iter().find(|open| open.id != TOLD).copied();
                let last = of.unsent.iter().next().copied().or_else(|| asked(&of.open));
                // A call that nobody made may wait for what the page itself asked before it.
                let last = last.or_else(|| asked(&of.aside));
                Then::Rests(last.expect("it waits for one of its requests").entry, None)
            }
        }
    }

    /// An agent of the page computes, and the others may have the answers that come until this moment.
    pub(crate) fn hears_until(&mut self, here: &mut Here, until: f64) {
        let had = here.given_next();
        let next = match here.is_made_again() {
            true => had,
            false => had.or_else(|| self.next_answer(here)),
        };
        let Some(given) = next.filter(|given| given.at <= until) else {
            here.way.requests.passed = Some(until);
            return;
        };
        match had {
            None => self.has_answer(here, given),
            Some(_) => self.give_answer(here, given),
        }
    }

    /// The first answer that the path has of its requests, no sooner than now, as far as they are known. Those that did not leave are not
    /// open any more.
    pub(crate) fn next_answer(&mut self, here: &mut Here) -> Option<Given> {
        let is_composing = here.way.composing.of.is_some();
        let mut told = here.way.requests.open.iter().filter(|open| open.id == TOLD);
        let told = told.next().map(|open| open.heard);
        let may_hear = !is_composing && told.is_some_and(|number| self.may_hear(here, number));
        let of = &mut here.way.requests;
        let entries = &self.network.entries;
        let (mut unsent, passed) = (of.unsent.clone(), of.passed);
        let mut next: Option<Given> = None;
        of.open.retain(|open| {
            let of = &entries[open.entry as usize];
            let mut comes = |took: f64| {
                let now = self.pages.time_of(&self.world, open.clock());
                let came = open.at + took;
                let at = came.max(now);
                let at = passed.map_or(at, |passed| at.max(passed.next_up()));
                if next.is_none_or(|next| came < next.came) {
                    let is_none = false;
                    next = Some(Given {
                        open: *open,
                        at,
                        came,
                        is_none,
                        is_made: false,
                    });
                }
            };
            match of.came {
                None if open.id == TOLD && !may_hear => {}
                None => {
                    let heard = of.heard.get(open.heard as usize);
                    heard.iter().for_each(|(_, took)| comes(*took));
                }
                Some(Came::Answer { took, .. }) => comes(took),
                Some(Came::Unsent)
                    if open.behind != Behind::Nothing && self.person.is_none() && !is_composing =>
                {
                    comes(MADE_BEHIND);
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

    /// Whether something may come of the request that a path's clock waits for: its answer, or the next piece of a body, where none is there
    /// that the path has not. A socket that is open and an event stream that has begun hold no clock.
    fn awaits_at(&self, open: &Open) -> bool {
        if open.id == TOLD {
            return false;
        }
        let of = &self.network.entries[open.entry as usize];
        let holds = matches!(of.sent.wants, Wants::Sniffed)
            || of.sent.wants == Wants::Pieces && of.sent.destination != Destination::Events;
        let is_first = open.heard == 0;
        of.came.is_none() && of.heard.len() <= open.heard as usize && (is_first || holds)
    }

    /// Notes what the page did on the visit, which who drives it is told.
    pub(crate) fn happened(&mut self, here: &Here) {
        let at = self.since();
        for of in self.pages.happened(&mut self.world) {
            let did = match of.what {
                // One that has ended has no more to come.
                Happened::Took { request, bytes } => {
                    let mut open = here.way.requests.open.iter();
                    let Some(open) = open.find(|open| open.id == request) else {
                        continue;
                    };
                    let number = open.entry;
                    Did::Took { number, bytes }
                }
                _ => Did::Here(of),
            };
            self.did.push((at, did));
        }
    }

    /// Whether anything may come yet of one of them.
    pub(crate) fn awaits_of(&self, of: &Requests) -> bool {
        let asked = of.open.iter().filter(|open| open.id != TOLD);
        let mut entries = asked.map(|open| &self.network.entries[open.entry as usize]);
        entries.any(|of| of.came.is_none() && of.heard.last().is_none_or(|last| !last.0.is_last()))
    }

    /// The request did not leave, and what the page does with a reply is to be seen. A path that somebody forced goes on with one that is made
    /// up. Of any other that would be the end as a visit, so another path does. One that is led goes as the one that it is led after.
    fn makes_up(&mut self, here: &mut Here, given: Given) {
        let none = Given {
            is_none: true,
            ..given
        };
        let has_made = here.way.made.len();
        let given = match &here.aim {
            Some(aim) if aim.made <= has_made => none,
            None if here.way.given() == 0 && given.open.behind != Behind::Reply => none,
            None if here.way.given() == 0 => {
                self.has_other(here, given);
                none
            }
            _ => given,
        };
        self.give_answer(here, given);
    }

    /// Another path goes on from here with this answer.
    fn has_other(&mut self, here: &Here, given: Given) {
        let other = self.world.fork();
        let mine = self.world.switch(other);
        let mut way = here.way.clone();
        way.printed = self.pages.interpreter.printed.clone();
        self.gives(&mut way, given);
        self.pages.waits_again(&mut self.world);
        let other = self.world.switch(mine);
        let sent = &self.network.entries[given.open.entry as usize].sent;
        let to = self.without_query(sent);
        let arm = self.queue.arm(To::Reply(to));
        let rank = Rank::of([arm].into(), &way);
        let mut path = Waiting::at(Stand::at(other, way));
        path.rank = rank;
        self.queue.put(Item::World(path.into()));
    }

    /// The path has the answer that is next. Beside one that has an error of the network where a script reads the reply another goes on with
    /// one that is made up, as beside one whose request did not leave: what the page does with a reply is to be seen all the same. A path that
    /// somebody forced does so itself, and where the server refuses it or has nothing to say: what the page does with that is seen on the visit.
    fn has_answer(&mut self, here: &mut Here, given: Given) {
        if self.is_unsent(given.open.entry) {
            return self.makes_up(here, given);
        }
        let (has_failed, is_refused, is_empty) = self.network.entries[given.open.entry as usize]
            .says_nothing();
        // What the server refuses who is not signed in is no answer to the visitor who was here before.
        let is_first = given.open.behind == Behind::Reply && given.open.heard == 0;
        let is_forced = Marks::of(&here.way).forced;
        if is_first && (is_refused && here.way.is_kept || (is_refused || is_empty) && is_forced) {
            let is_made = true;
            return self.give_answer(here, Given { is_made, ..given });
        }
        let is_free = here.aim.is_none() && here.way.given() == 0;
        if has_failed && is_free && is_first {
            let is_made = true;
            self.has_other(here, Given { is_made, ..given });
        }
        self.give_answer(here, given);
    }

    pub(crate) fn give_answer(&mut self, here: &mut Here, given: Given) {
        self.gives(&mut here.way, given);
        if given.id() == TOLD {
            self.has_heard(here, given.heard());
        }
    }

    fn gives(&mut self, way: &mut Way, given: Given) {
        let of = &mut way.requests;
        of.given = of.given.with(given);
        of.count += 1;
        let (id, at) = (given.open.clock(), given.at);
        self.pages.passes_to(&mut self.world, id, at);
        let renewed = way.composing.renewed(id).cloned().map(|reply| {
            let is_own = self.is_own(&reply.url);
            Reply {
                kind: if is_own { Filter::Basic } else { Filter::Cors },
                ..reply
            }
        });
        let of = &mut way.requests;
        let entry = &mut self.network.entries[given.open.entry as usize];
        let piece = entry.heard.get_mut(given.open.heard as usize);
        if let Some((comes, _)) = piece.filter(|_| !given.is_made) {
            let is_last = comes.is_last();
            of.open.retain_mut(|open| {
                let is_it = open.id == given.open.id;
                open.heard += u32::from(is_it);
                !(is_it && is_last)
            });
            // Nobody has the visit again that a person has before them.
            let comes = match self.person {
                Some(_) => std::mem::replace(comes, Comes::Bytes(Vec::new())),
                None => comes.clone(),
            };
            match comes {
                Comes::Markup(text) => {
                    let text = text.map(|text| Value::name(text.0));
                    self.pages.feed(&mut self.world, 0, text);
                }
                Comes::Told(number) => {
                    let changes = self.told.get(number).changes();
                    self.pages.changed(&mut self.world, &changes);
                }
                comes => {
                    let (which, load) = ((given.open.id, given.open.entry + 1), &entry.load);
                    let all = match renewed {
                        Some(reply) => in_its_place(reply, &comes),
                        None => vec![comes],
                    };
                    for comes in all {
                        self.pages
                            .hears_with(&mut self.world, which, &comes, Some(load));
                    }
                }
            }
            return;
        }
        of.open.retain(|open| open.id != given.open.id);
        if given.is_none {
            of.unsent = of.unsent.with(given.open);
            return;
        }
        let entry = &self.network.entries[given.open.entry as usize];
        let is_unsent = matches!(entry.came, Some(Came::Unsent));
        let answer = match &entry.came {
            _ if let Some(reply) = renewed => Answer::Reply(reply),
            Some(Came::Answer { answer, .. }) if !given.is_made => answer.clone(),
            Some(Came::Unsent) if given.open.behind == Behind::File => Answer::Failed,
            Some(Came::Unsent) if given.open.behind == Behind::Sheet => {
                let empty = self.made_up(given.open.entry, "text/css", "");
                Answer::Reply(empty)
            }
            _ if given.is_made || is_unsent => {
                let to = format!("{} {}", entry.sent.method, entry.sent.address);
                let id = given.open.id;
                way.made = way.made.with(Rc::new(Made { id, to }));
                way.force();
                Answer::Reply(self.made_up(given.open.entry, "application/json", MADE))
            }
            _ => unreachable!("only what came is given"),
        };
        let number = given.open.entry + 1;
        let load = &self.network.entries[given.open.entry as usize].load;
        let which = (given.open.id, number);
        self.pages
            .answer_with(&mut self.world, which, answer, Some(load));
    }

    /// Whether the address is of the page's origin.
    fn is_own(&self, address: &str) -> bool {
        let origin = |address: &str| {
            let url = url::Url::parse(address, None);
            url.map(|url| url.origin().to_string())
        };
        origin(address) == origin(&self.address)
    }

    fn made_up(&self, entry: u32, kind: &str, body: &str) -> Reply {
        let sent = &self.network.entries[entry as usize].sent;
        let is_own = self.is_own(&sent.address);
        Reply {
            url: sent.address.clone(),
            status: 200,
            kind: if is_own { Filter::Basic } else { Filter::Cors },
            headers: vec![("Content-Type".to_owned(), kind.to_owned())],
            body: body.as_bytes().into(),
            is_made: true,
            ..Reply::default()
        }
    }

    /// Whether the answer that the path had last is to a request that it had made before, as a page does that renews its session.
    pub(crate) fn had_the_same(&self, way: &Way) -> bool {
        let given = &way.requests.given;
        let last = given.len().checked_sub(1).and_then(|last| given.get(last));
        let last = last.expect("an answer was given to it");
        self.network.entries[last.open.entry as usize].before > 0 || self.was_told_again(last)
    }

    /// Whether the request at this place did not leave: a path that rests for it does so for good.
    pub(crate) fn is_unsent(&self, entry: u32) -> bool {
        matches!(
            self.network.entries[entry as usize].came,
            Some(Came::Unsent)
        )
    }

    /// Lets a path rest until the request at this place is answered.
    pub(crate) fn rest_for(&mut self, entry: u32, until: Option<f64>, path: Waiting) {
        let waiting = &mut self.network.entries[entry as usize].waiting;
        waiting.push((until, path));
    }

    /// Lets the paths go on whose next step comes before any answer, by the time that has gone by.
    pub(crate) fn wakes_late(&mut self) {
        let gone = self.gone;
        let is_due = |(until, _): &mut (Option<f64>, Waiting)| until.is_some_and(|at| at <= gone);
        let entries = self.network.entries.iter_mut();
        let due = entries.flat_map(|of| of.waiting.extract_if(.., is_due));
        let due: Vec<Waiting> = due.map(|(_, path)| path).collect();
        for path in due {
            self.goes_on(path.into());
        }
    }

    /// When the first of them does.
    pub(crate) fn goes_on_at(&self) -> Option<f64> {
        let waiting = self.network.entries.iter().flat_map(|of| &of.waiting);
        waiting
            .filter_map(|(until, _)| *until)
            .min_by(f64::total_cmp)
    }

    /// Whether a path rests for an answer that is to come.
    pub(crate) fn awaits(&self) -> bool {
        let asked = &self.network.entries[TOLD_AT as usize + 1..];
        let mut entries = asked.iter();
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
        all.flat_map(|of| of.waiting.iter_mut().map(|(_, path)| path))
    }
}

impl Requests {
    /// What the same path knew as it began.
    /// `page`: see [`Requests::page`].
    pub fn start(page: Option<Open>) -> Requests {
        let told = Open {
            id: TOLD,
            entry: TOLD_AT,
            at: 0.0,
            heard: 0,
            behind: Behind::Nothing,
        };
        Requests {
            page,
            open: page.into_iter().chain([told]).collect(),
            ..Requests::default()
        }
    }

    pub fn page(&self) -> Option<Open> {
        self.page
    }

    /// Whether the request of this number may have an answer to come.
    pub fn has_open(&self, id: u32) -> bool {
        self.open.iter().any(|open| open.id == id)
    }

    /// The numbers of those that may have an answer to come, in the page and among the requests of all paths.
    pub fn open_ones(&self) -> impl Iterator<Item = (u32, u32)> {
        let asked = self.open.iter().filter(|open| open.id != TOLD);
        asked.map(|open| (open.id, open.entry))
    }

    /// Whether one of them did not leave, for which a path waits for good.
    pub fn waits(&self) -> bool {
        self.unsent.iter().next().is_some()
    }

    /// The path wants no answer to its request of this number any more.
    fn gives_up(&mut self, id: u32) {
        self.open.retain(|open| open.id != id);
        if self.unsent.iter().any(|open| open.id == id) {
            let left: Vec<Open> = self
                .unsent
                .iter()
                .filter(|open| open.id != id)
                .copied()
                .collect();
            let left = left.into_iter().rev();
            self.unsent = left.fold(Trail::default(), |all, open| all.with(open));
        }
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

/// Whether a script of the page asks for it as it likes, and hears what comes.
fn is_of_a_script(purpose: Use) -> bool {
    matches!(
        purpose,
        Use::Fetch | Use::Exchange | Use::Pauses | Use::Beacon | Use::Socket | Use::Events
    )
}

/// Whether a request is one that a server answers. Fetch §4.3 "scheme fetch" gives every other scheme but a few a network error, and
/// an address that is none has one too.
/// The browser answers a `data:` and a `blob:` one itself, of which nobody is told.
/// Where a frame goes, who runs the page says of any address.
fn leaves(sent: &Sent) -> bool {
    debug_assert!(!NOTHING.starts_with("http"), "an attack's image fails");
    sent.destination == Destination::Frame
        || sent.address.starts_with("http:")
        || sent.address.starts_with("https:")
        || matches!(sent.destination, Destination::Socket | Destination::Own)
}
