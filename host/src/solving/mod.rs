//! The pages of the person's visits: each in a renderer of its own (host/renderer), which is given a page's bytes and work, runs
//! the path that the visit takes beside all others, and says what it found.

mod requests;
mod rows;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use apiclient_messages::records::Long;
use apiclient_messages::{Credentials, Destination, Document, Str, ToHost, ToRenderer, Waits};
use apiclient_net::NetProcess;
use apiclient_renderer::{Asked, Event, Renderer};
use apiclient_sandbox::pump::{Next, PeerEvent, Pump};
use apiclient_sandbox::{Priority, Refused};
use apiclient_view::surface::{ApiRow, Construct, FindingRow};

use crate::fetch::{DocumentRecord, FetchId, Outcome, ZoneFetch, serialized_origin};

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

/// A page that is to be solved: the zone's record of it, and the bytes that its server sent.
pub struct Page {
    pub document: DocumentRecord,
    pub top_level_site: String,
    pub body: Vec<u8>,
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
    Gap(Construct),
    /// A script threw this and nothing caught it.
    Threw(String),
}

/// What came of a page's renderer at once.
#[derive(Default)]
pub struct Heard {
    pub said: Vec<Said>,
    /// The requests that the zone's fetch began, for each of which `answered` is owed.
    pub owed: Vec<(FetchId, Owed)>,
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
    /// How many requests of it have no answer.
    open: usize,
    crashed: Option<String>,
    /// Whether it was told that it has nothing left.
    is_told: bool,
    /// What each request that it made was asked for, by its number.
    asked: BTreeMap<u32, AskedFor>,
}

/// A request of a page that the zone's fetch is out for.
pub struct Owed {
    page: PageId,
    asked: Box<Asked>,
    /// When it left, or would have.
    since: Instant,
}

/// The number of a page, which is its renderer's among all processes that the zone hears.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct PageId(u64);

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
fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let since = since.expect("the machine's clock is past 1970");
    u64::try_from(since.as_millis()).expect("it is not so late")
}

/// A number of the system's own randomness, so that no visit draws what another did.
fn random() -> u64 {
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
    renderer.say(&ToRenderer::Commit {
        document: DOCUMENT,
        address: Str::new("https://a.test/").expect("it is short"),
        name: Str::new("").expect("it is short"),
        time: 0,
        seed: 0,
        work: SLICE,
    });
    renderer.body(DOCUMENT, b"<!doctype html>");
    loop {
        let Some(Next::Peer(_, event)) = pump.next_any(None) else {
            return Err("nothing came of it".to_owned());
        };
        match renderer.hear(event).into_iter().next() {
            // A part of a message.
            None => {}
            Some(Event::Said(ToHost::Resting { .. })) => {
                renderer.end();
                return Ok(());
            }
            Some(event) => return Err(format!("{event:?}")),
        }
    }
}

impl Solving {
    /// Gives a page to a new renderer, which begins with it. `None` where its address is longer than a renderer takes.
    pub fn open(&mut self, pump: &Pump, page: Page) -> Result<Option<PageId>, Refused> {
        let Some(address) = Str::new(page.document.url.clone()) else {
            return Ok(None);
        };
        let mut renderer = Renderer::start(pump, &program(), &[], Priority::BestEffort)?;
        renderer.say(&ToRenderer::Commit {
            document: DOCUMENT,
            address,
            name: Str::new("").expect("it is short"),
            time: now(),
            seed: random(),
            work: SLICE,
        });
        renderer.body(DOCUMENT, &page.body);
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
        };
        self.pages.insert(id, new);
        Ok(Some(id))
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
            gone,
            done,
        } = &mut heard;
        let mut has_ended = false;
        let page = self.pages.get_mut(&id).expect("a page that is solved");
        for event in page.renderer.hear(event) {
            match event {
                Event::Said(ToHost::Found { finding, .. }) => {
                    let row = page.solved(|of| rows::finding(of, &finding));
                    said.push(Said::Found(Box::new(row)));
                }
                Event::Said(ToHost::Gap { what, .. }) => said.push(Said::Gap(rows::gap(&what))),
                Event::Said(ToHost::Threw { what, .. }) => said.push(Said::Threw(what.to_string())),
                Event::Said(ToHost::Resting { waits, .. }) => page.state = State::Rests(waits),
                Event::Said(ToHost::Crashed { what }) => page.crashed = Some(what.to_string()),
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
        if page.state == State::Rests(Waits::Answers) {
            page.state = State::Rests(Waits::Paths);
        }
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
        pages.any(|page| page.state == State::Runs || page.open > 0 && page.state != State::Ends)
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
    fn is_ready(&self) -> bool {
        match self.state {
            State::Rests(Waits::Paths) => true,
            State::Rests(Waits::Searches { tried }) => tried < TRIES,
            _ => false,
        }
    }

    /// It rests, and neither more work nor an answer that is owed would have it go on.
    fn is_done(&self) -> bool {
        matches!(self.state, State::Rests(_)) && !self.is_ready() && self.open == 0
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
        let since = Duration::from_millis(asked.at.into());
        let now = Instant::now();
        if !asked.way.forced && !asked.way.pinned {
            self.began += now.saturating_duration_since(self.began + since);
        }
        let at = now.max(self.began + since);
        let request = requests::request(asked, &self.document, at)?;
        self.open += 1;
        let of = AskedFor {
            destination: match asked.destination {
                Destination::None => "",
                Destination::Script => "script",
                Destination::Image => "image",
            },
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
