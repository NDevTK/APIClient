//! The pages of the person's visits: each in a renderer of its own (host/renderer), which is given a page's bytes and work, runs
//! the path that the visit takes beside all others, and says what it found.

mod requests;
mod rows;

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use apiclient_messages::picture::{Area, Frame};
use apiclient_messages::records::Long;
use apiclient_messages::visit::{Did, Opens};
use apiclient_messages::{Credentials, Document, Field, On, ToHost, ToRenderer, Waits};
use apiclient_net::NetProcess;
use apiclient_renderer::{Asked, Event, Renderer};
use apiclient_sandbox::pump::{Next, PeerEvent, Pump};
use apiclient_sandbox::{Priority, Refused};
use apiclient_view::surface::{ApiRow, Construct, FindingRow};
use url::Url;

use crate::fetch::{DocumentRecord, FetchId, Outcome, ZoneFetch, serialized_origin};
use crate::font_service;
use crate::page_view::{Picture, Sees};

use rows::{AskedFor, Solved};

/// The one document of each renderer. A document that another one makes comes with the frames.
const DOCUMENT: Document = Document(1);

/// The work that a page is given at once, in the solver's units.
///
/// A placeholder: what a slice has to be for the choice between pages to be good was measured on no real site. It is far above what
/// the messages around it cost.
const SLICE: u32 = 4_000_000;

/// How many texts a page's searches may have been given in vain until it is taken to have none left that leads anywhere.
///
/// A placeholder as well: every row of testing/findings is found within it.
const TRIES: u32 = 8;

/// How many acts from outside may stand before the next on a path until the page is taken to have none left that leads anywhere.
///
/// A placeholder as well: a message that a page needs before it takes the one that matters is found within it.
const ACTS: u32 = 2;

/// How much that a visit did may wait for its moment before its page gets no more work. A page's own clock runs ahead of the
/// zone's, so one that does something each second would say without end what is not due for hours.
///
/// A placeholder: what a page does of this in the seconds that a person looks at it was measured on no real site.
const AHEAD: usize = 1000;

/// The most bytes of it, an item that fills a storage area several times over. A renderer that says more is ended.
const AHEAD_BYTES: usize = 128 << 20;

/// A page that is to be solved: the zone's record of it, what it finds there, and the bytes that its server sent.
pub struct Page {
    pub document: DocumentRecord,
    pub top_level_site: String,
    pub opens: Opens,
    pub body: Vec<u8>,
}

/// What the visit of a page did, whose moment has come.
pub struct Act {
    pub did: Did,
    /// The zone's record of the page as it was then.
    pub document: DocumentRecord,
}

/// What a page does.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum State {
    /// It has work left.
    Runs,
    /// It did its work, and this waits.
    Rests(Waits),
    /// Its renderer ends, or has ended.
    Ends,
}

/// Where the work on a page stands, for the person.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Standing {
    Works,
    /// Its renderer ended before its work was done.
    Gone,
    /// It was ended for the room it held.
    Paused,
    /// It has nothing left that leads anywhere.
    Done,
}

/// What a page said, as the rows of who keeps the records.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Said {
    Found(Box<FindingRow>),
    Record(Box<ApiRow>),
    Gap(Construct, On),
    /// A script threw this and nothing caught it.
    Threw(String, On),
}

/// What came of a page's renderer at once.
#[derive(Default)]
pub struct Heard {
    pub said: Vec<Said>,
    /// The requests that the zone's fetch began, for each of which `answered` is owed.
    pub owed: Vec<(FetchId, Owed)>,
    /// What it asks of the machine's fonts, for each of which `give_font` is owed.
    pub fonts: Vec<font_service::Asked>,
    /// Why the renderer ends that was to go on.
    pub gone: Option<String>,
    /// The page has nothing left now, after so many slices of work, and had something before.
    pub done: Option<u64>,
}

struct Solver {
    renderer: Renderer,
    document: DocumentRecord,
    top_level_site: String,
    /// The moment that the page's own clock counts from. It lies behind the one that the page began at by as much as a request of the
    /// visit came later than that clock had it, since what follows on that request is as much later too.
    began: Instant,
    state: State,
    /// How many slices of work it was given.
    slices: u64,
    /// How many requests of it have no answer, and questions about fonts.
    open: usize,
    crashed: Option<String>,
    /// Whether it was told that it has nothing left.
    is_told: bool,
    /// What each request that it made was asked for, by its number.
    asked: BTreeMap<u32, AskedFor>,
    /// Whether the person has the page before them, so that it has a visit.
    is_visited: bool,
    /// What the visit did whose moment on the page's clock, in milliseconds, has not come, in its order.
    acts: VecDeque<(u32, Did, DocumentRecord)>,
    /// How many bytes these are.
    acts_size: usize,
    /// The pictures of the visit that the window did not get yet, no more than its renderer may have unseen.
    frames: VecDeque<Frame>,
}

/// A request of a page that the zone's fetch is out for.
pub struct Owed {
    page: PageId,
    asked: Box<Asked>,
    /// When it left, or would have.
    since: Instant,
}

impl Owed {
    pub fn page(&self) -> PageId {
        self.page
    }
}

/// The number of a page, which is its renderer's among all processes that the zone hears.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct PageId(u64);

#[cfg(test)]
impl PageId {
    pub fn for_test(number: u64) -> PageId {
        PageId(number)
    }
}

/// The zone's own parts that a page's words reach.
pub struct Zone<'a> {
    pub net: &'a mut NetProcess,
    pub fetch: &'a mut ZoneFetch,
}

#[derive(Default)]
pub struct Solving {
    pages: BTreeMap<PageId, Solver>,
    /// The last page that was ended for its room while the person had it before them.
    paused: Option<PageId>,
}

/// Milliseconds since 1970.
pub fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let since = since.expect("the machine's clock is past 1970");
    u64::try_from(since.as_millis()).expect("it is not so late")
}

/// A number of the system's own randomness, so that no visit draws what another did.
pub fn random() -> u64 {
    let mut bytes = [0; 8];
    apiclient_sandbox::platform::fill_random(&mut bytes);
    u64::from_le_bytes(bytes)
}

/// The renderer's program, which stands beside this one.
fn program() -> PathBuf {
    crate::beside("apiclient-renderer-process")
}

/// Has a renderer start, seal itself and solve an empty page. Why it did not.
pub fn selftest(pump: &Pump) -> Result<(), String> {
    let mut renderer = Renderer::start(pump, &program(), &[], Priority::BestEffort);
    let renderer = renderer.as_mut().map_err(|refused| refused.0.clone())?;
    let opens = Opens::at("https://a.test/").expect("it is short");
    renderer.open(DOCUMENT, SLICE, &opens, b"<!doctype html>");
    loop {
        let Some(Next::Peer(_, event)) = pump.next_any(None) else {
            return Err("nothing came of it".to_owned());
        };
        for event in renderer.hear(event) {
            match event {
                Event::Said(ToHost::Resting { .. }) => {
                    renderer.end();
                    return Ok(());
                }
                // An empty page has its load events.
                Event::Long(_, long) if matches!(*long, Long::Did { .. }) => {}
                event => return Err(format!("{event:?}")),
            }
        }
    }
}

/// The bytes of what a page did.
fn size(did: &Did) -> usize {
    let mut bytes = Vec::new();
    did.write(&mut bytes);
    bytes.len()
}

/// Whether two addresses are one but for the parts from the path on.
fn is_near(a: &Url, b: &Url) -> bool {
    let near = |url: &Url| {
        (
            url.scheme().to_owned(),
            url.username().to_owned(),
            url.password().to_owned(),
            url.host_str().map(str::to_owned),
            url.port(),
        )
    };
    near(a) == near(b)
}

impl Solving {
    /// Gives the page that the person has before them from now on to a new renderer, which begins with it.
    /// `wants` is what of it the window shows first.
    pub fn open(&mut self, pump: &Pump, page: Page, wants: Area) -> Result<PageId, Refused> {
        let mut renderer = Renderer::start(pump, &program(), &[], Priority::BestEffort)?;
        renderer.open(DOCUMENT, SLICE, &page.opens, &page.body);
        renderer.say(&ToRenderer::Shown {
            document: DOCUMENT,
            frame: 0,
            wants,
        });
        let id = PageId(renderer.id());
        let new = Solver {
            renderer,
            document: page.document,
            top_level_site: page.top_level_site,
            began: Instant::now(),
            state: State::Runs,
            slices: 1,
            open: 0,
            crashed: None,
            is_told: false,
            asked: BTreeMap::new(),
            is_visited: true,
            acts: VecDeque::new(),
            acts_size: 0,
            frames: VecDeque::new(),
        };
        self.pages.insert(id, new);
        Ok(id)
    }

    /// The person left the page: what its visit did later never came to be, and what it asks for from now on is the solver's.
    pub fn leave(&mut self, page: PageId) {
        if let Some(page) = self.pages.get_mut(&page) {
            page.is_visited = false;
            page.acts.clear();
            page.acts_size = 0;
            page.frames.clear();
        }
    }

    /// The first thing that a visit did whose moment has come, or else when the next one's does.
    pub fn next_act(&mut self, now: Instant) -> Result<Act, Option<Instant>> {
        let pages = self.pages.iter_mut();
        let all = pages.filter_map(|(_, page)| {
            let at = page.acts.front()?.0;
            Some((page.moment(at), page))
        });
        let Some((at, page)) = all.min_by_key(|(at, _)| *at) else {
            return Err(None);
        };
        if at > now {
            return Err(Some(at));
        }
        let (_, did, document) = page.acts.pop_front().expect("it has a first");
        page.acts_size -= size(&did);
        Ok(Act { did, document })
    }

    /// The picture that a visit has now, where the window did not get it yet, or else when the next one is due.
    pub fn next_picture(&mut self, now: Instant) -> Result<Picture, Option<Instant>> {
        let mut next: Option<Instant> = None;
        for (id, page) in &mut self.pages {
            let due = page
                .frames
                .iter()
                .take_while(|of| page.moment(of.at) <= now);
            match due.count() {
                0 => {
                    let at = page.frames.front().map(|of| page.moment(of.at));
                    next = next.into_iter().chain(at).min();
                }
                // Those before the last are not seen any more.
                count => {
                    let frame = page.frames.drain(..count).next_back();
                    return Ok(Picture {
                        page: *id,
                        memory: page.renderer.memory().clone(),
                        frame: frame.expect("it has so many").into(),
                    });
                }
            }
        }
        Err(next)
    }

    /// The window shows this of a page, whose renderer may be gone by now.
    pub fn sees(&mut self, sees: &Sees) {
        if let Some(page) = self.pages.get_mut(&sees.page) {
            page.renderer.say(&ToRenderer::Shown {
                document: DOCUMENT,
                frame: sees.frame,
                wants: sees.area(),
            });
        }
    }

    /// The page whose renderer is this peer of the pump.
    pub fn page(&self, peer: u64) -> Option<PageId> {
        let id = PageId(peer);
        self.pages.contains_key(&id).then_some(id)
    }

    pub fn document(&self, page: PageId) -> &DocumentRecord {
        &self.pages[&page].document
    }

    /// Takes what came of a page's renderer. The page is gone once that ended.
    pub fn hear(&mut self, id: PageId, event: PeerEvent, zone: &mut Zone<'_>) -> Heard {
        let mut heard = Heard::default();
        let Heard {
            said,
            owed,
            fonts,
            gone,
            done,
        } = &mut heard;
        let mut has_ended = false;
        let page = self.pages.get_mut(&id).expect("a page that is solved");
        for event in page.renderer.hear(event) {
            match event {
                Event::Said(ToHost::Gap { what, on, .. }) => {
                    said.push(Said::Gap(rows::gap(&what), on))
                }
                Event::Said(ToHost::Threw { what, on, .. }) => {
                    said.push(Said::Threw(what.to_string(), on))
                }
                Event::Said(ToHost::Resting { waits, .. }) => page.state = State::Rests(waits),
                Event::Said(ToHost::Drawn { frame, .. }) => {
                    if page.is_visited {
                        page.frames.push_back(frame);
                    }
                }
                Event::Said(ToHost::Crashed { what }) => page.crashed = Some(what.to_string()),
                Event::Said(ToHost::AskFace { ask, question }) => {
                    page.open += 1;
                    fonts.push(font_service::Asked::Face(ask, question));
                }
                Event::Said(ToHost::AskFont { file }) => {
                    page.open += 1;
                    fonts.push(font_service::Asked::Bytes(file));
                }
                Event::Said(message) => unreachable!("{message:?} is a part of a request"),
                Event::Asked(asked) => match page.ask(&asked, zone) {
                    Ok((fetch, since)) => {
                        let page = id;
                        owed.push((fetch, Owed { page, asked, since }));
                    }
                    Err(why) => *gone = page.breaks(&why),
                },
                Event::Long(_, long) => match *long {
                    Long::Record { record } => {
                        let asked = record.asked.and_then(|number| page.asked.get(&number));
                        let row = page.solved(|of| rows::record(of, &record, asked));
                        said.push(Said::Record(Box::new(row)));
                    }
                    // Residual: another example of a record is not shown. The store is to add it to the row's; it shows as a
                    // parameter with one value where the page compares it with several.
                    Long::Sighting { .. } => {}
                    Long::Did { at, did } => {
                        if let Err(why) = page.did(at, did) {
                            *gone = page.breaks(&why);
                        }
                    }
                    Long::Finding { finding } => {
                        let row = page.solved(|of| rows::finding(of, &finding));
                        said.push(Said::Found(Box::new(row)));
                    }
                },
                Event::Broke(broken) => *gone = page.breaks(&format!("{broken:?}")),
                Event::Ended(exit) => {
                    has_ended = true;
                    if page.state != State::Ends {
                        page.state = State::Ends;
                        let crashed = page.crashed.take();
                        *gone = Some(match crashed {
                            Some(what) => format!("it crashed: {what}"),
                            None => format!("it ended: {exit:?}"),
                        });
                    }
                }
            }
        }
        let is_done = page.is_done();
        *done = (is_done && !page.is_told).then_some(page.slices);
        page.is_told = is_done;
        if has_ended {
            self.pages.remove(&id);
        }
        heard
    }

    /// The fetch for a request ended.
    pub fn answered(&mut self, owed: Owed, outcome: Outcome) {
        let Some(page) = self.pages.get_mut(&owed.page) else {
            return;
        };
        page.open -= 1;
        if page.state == State::Ends {
            return;
        }
        let answer = requests::answer(&owed.asked, outcome);
        let took = u32::try_from(owed.since.elapsed().as_millis()).unwrap_or(u32::MAX);
        page.renderer.answer(owed.asked.request, answer, took);
        page.goes_on();
    }

    /// The answer to what a page's renderer asked of the machine's fonts. Why the renderer ends, where no renderer of ours asks that.
    pub fn give_font(&mut self, page: PageId, answer: font_service::Answer) -> Option<String> {
        let page = self.pages.get_mut(&page)?;
        page.open -= 1;
        if page.state == State::Ends {
            return None;
        }
        match answer {
            font_service::Answer::Face(_, Err(refused)) => return page.breaks(refused.0),
            font_service::Answer::Face(ask, Ok(font)) => {
                page.renderer.say(&ToRenderer::Face { ask, font });
            }
            font_service::Answer::Bytes(file, bytes) => {
                page.renderer.font(file, &bytes.unwrap_or_default());
            }
        }
        page.goes_on();
        None
    }

    /// The pages that would go on with more work, each with the slices it had.
    pub fn ready(&self) -> impl Iterator<Item = (PageId, u64)> {
        let ready = self.pages.iter().filter(|(_, page)| page.is_ready());
        ready.map(|(id, page)| (*id, page.slices))
    }

    /// Gives a page that is ready its next slice.
    pub fn solve(&mut self, page: PageId) {
        let page = self.pages.get_mut(&page).expect("a page that is ready");
        page.slices += 1;
        page.state = State::Runs;
        page.renderer.say(&ToRenderer::Solve {
            document: DOCUMENT,
            work: SLICE,
        });
    }

    pub fn standing(&self, id: PageId) -> Standing {
        match self.pages.get(&id) {
            _ if self.paused == Some(id) => Standing::Paused,
            Some(page) if page.state != State::Ends => match page.is_done() {
                true => Standing::Done,
                false => Standing::Works,
            },
            _ => Standing::Gone,
        }
    }

    /// Ends the pages that have nothing left, but for the one that is shown, whose renderer the person may yet ask for more.
    pub fn end_done(&mut self, shown: Option<PageId>) {
        let pages = self.pages.iter_mut();
        for (_, page) in pages.filter(|(id, page)| Some(**id) != shown && page.is_done()) {
            page.end();
        }
    }

    /// Ends one page for the room that it holds: the oldest that is not shown, and the shown one last. Whether room comes back,
    /// which it does as well where a renderer still ends.
    pub fn end_one(&mut self, shown: Option<PageId>) -> bool {
        if self.pages.values().any(|page| page.state == State::Ends) {
            return true;
        }
        let oldest = self.pages.keys().find(|id| Some(**id) != shown);
        let Some(id) = oldest.or(self.pages.keys().next()).copied() else {
            return false;
        };
        if Some(id) == shown {
            self.paused = shown;
        }
        let page = self.pages.get_mut(&id).expect("it is one of them");
        page.end();
        eprintln!(
            "[host] @SOLVERPAUSED {}",
            serde_json::json!({"url": page.document.url, "shown": Some(id) == shown})
        );
        true
    }

    /// Whether any page works or waits for the zone.
    pub fn is_busy(&self) -> bool {
        let mut pages = self.pages.values();
        pages.any(|page| match page.state {
            State::Runs => true,
            State::Rests(_) => page.open > 0 || !page.acts.is_empty(),
            State::Ends => false,
        })
    }

    /// How many pages work.
    pub fn running(&self) -> usize {
        let pages = self.pages.values();
        pages.filter(|page| page.state == State::Runs).count()
    }

    /// Ends every page's renderer.
    pub fn end_all(&mut self) {
        for page in self.pages.values_mut() {
            page.end();
        }
    }
}

impl Solver {
    /// An answer came that it may have rested for.
    fn goes_on(&mut self) {
        if self.state == State::Rests(Waits::Answers) {
            self.state = State::Rests(Waits::Paths);
        }
    }

    /// Whether it rests and would go on with more work.
    fn has_more(&self) -> bool {
        match self.state {
            State::Rests(Waits::Paths) => true,
            State::Rests(Waits::Searches { tried }) => tried < TRIES,
            State::Rests(Waits::Acts { behind }) => behind < ACTS,
            _ => false,
        }
    }

    fn is_ready(&self) -> bool {
        self.has_more() && self.acts.len() < AHEAD && self.acts_size < AHEAD_BYTES / 2
    }

    /// It rests, and neither more work nor an answer that is owed would have it go on.
    fn is_done(&self) -> bool {
        matches!(self.state, State::Rests(_)) && !self.has_more() && self.open == 0
    }

    /// When the page's own clock has so many milliseconds.
    fn moment(&self, at: u32) -> Instant {
        self.began + Duration::from_millis(at.into())
    }

    /// The visit did something at that moment, which is now at the soonest.
    fn comes(&mut self, at: u32) {
        self.began += Instant::now().saturating_duration_since(self.moment(at));
    }

    /// Keeps what the visit did until its moment. The zone's record of the page follows its address, which stays in its origin:
    /// HTML §7.2.5 "can have its URL rewritten". Why not, where no page of ours comes to that.
    fn did(&mut self, at: u32, did: Did) -> Result<(), String> {
        if !self.is_visited {
            return Ok(());
        }
        if let Did::Entry { address, .. } = &did {
            let is = Url::parse(address, None).ok_or("an address that is none")?;
            let was = Url::parse(&self.document.url, None).expect("the zone's record has a URL");
            if !is_near(&is, &was) {
                return Err(format!("a page of {was} that stands at {is}"));
            }
            self.document.url = is.to_string();
        }
        self.comes(at);
        self.acts_size += size(&did);
        if self.acts_size > AHEAD_BYTES {
            return Err("more than the zone keeps of what is to come".to_owned());
        }
        self.acts.push_back((at, did, self.document.clone()));
        Ok(())
    }

    fn solved<T>(&self, row: impl FnOnce(&Solved<'_>) -> T) -> T {
        row(&Solved {
            address: &self.document.url,
            partition: &serialized_origin(&self.document.origin),
        })
    }

    /// Begins the fetch for a request, which leaves when real time comes to the moment that the page's clock had: that clock may
    /// be ahead, and no server is asked sooner than a browser would. With the moment.
    fn ask(&mut self, asked: &Asked, zone: &mut Zone<'_>) -> Result<(FetchId, Instant), String> {
        if self.is_visited && !asked.way.forced && !asked.way.pinned {
            self.comes(asked.at);
        }
        let at = Instant::now().max(self.moment(asked.at));
        let request = requests::request(asked, &self.document, self.is_visited, at)?;
        self.open += 1;
        let of = AskedFor {
            destination: asked.destination.name(),
            is_prefetch: asked.is_prefetch,
            credentials: match asked.credentials {
                Credentials::Omit => "omit",
                Credentials::SameOrigin => "same-origin",
                Credentials::Include => "include",
            },
        };
        self.asked.insert(asked.request.0, of);
        let site = Some(self.top_level_site.clone());
        Ok((zone.fetch.begin(zone.net, request, site), at))
    }

    fn end(&mut self) {
        if self.state != State::Ends {
            self.state = State::Ends;
            self.renderer.end();
        }
    }

    /// It said what no renderer of ours says, and is ended. Why, where it was to go on.
    fn breaks(&mut self, why: &str) -> Option<String> {
        let was = std::mem::replace(&mut self.state, State::Ends);
        self.renderer.end();
        (was != State::Ends).then(|| format!("it broke the conversation: {why}"))
    }
}
