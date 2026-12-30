//! The pages of the person's visits (host/renderer). Each has two renderers: one runs the visit alone, which is the page that the
//! person sees, and whose words alone act for the person; the other runs all paths, that of the visit too, and says what it found. So
//! solving delays no frame, and neither ends with the other.
//!
//! The clock of a visit is the real one, from the moment on that the page began: one that computes for long has passed the frames it missed, and
//! it goes on while the tab is behind another. The solver's renderer has none of it: docs/spec/scheduler.md.
//!
//! Residual. Not covered: the time for which the machine sleeps, that `Instant` leaves out on Linux and macOS, as Chrome's performance.now()
//! does; its Date has it. The next diff builds: the wall clock beside the other in what the visit is told. Absence shows as: `new Date()` that
//! is late by as long as a laptop was closed.

mod again;
mod composing;
mod dragging;
mod exchange;
mod films;
mod fit;
mod frames;
mod full_screen;
mod history;
mod left;
mod opaque_bodies;
mod pickers;
mod pointing;
mod ports;
mod posted;
mod questions;
mod replay;
mod requests;
mod rows;
mod seen;
mod serving;
mod shapes;
mod silent;
mod sockets;
mod standing;
mod streams;
mod windows;
mod worker_replay;

#[cfg(test)]
pub use requests::tests::document as a_document;

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use apiclient_loudspeaker::Loudspeaker;
use apiclient_messages::caches::{self, Does, Of};
use apiclient_messages::databases;
use apiclient_messages::locks;
use apiclient_messages::own::{Own, Weighs};
use apiclient_messages::picture::{Frame, Wanted, Whose};
use apiclient_messages::ports::Does as PortDoes;
use apiclient_messages::records::Long;
use apiclient_messages::service_workers;
use apiclient_messages::sockets::{Hears, Says};
use apiclient_messages::streams::Wants;
use apiclient_messages::timing::Delivery;
use apiclient_messages::visit::{
    Act as OfPointer, Bounds, Choice, Clip, Content, Did, Input, Key as OfKey, LONGEST, Opens,
    Owner, Permits, Permitted, Place, Saved, Size, Stores, Target, Window, Zoom,
};
use apiclient_messages::windows::{Change, Name, Navigable, Post, Proposed, To as PostTo};
use apiclient_messages::{
    Bytes, Cache, Client, Destination, Document, Field, List, Mode, On, Paths, Redirect, Request,
    Str, ToHost, ToRenderer, Waits,
};
use apiclient_net::NetProcess;
use apiclient_net::stream::FromStream;
use apiclient_net::web_socket::FromSocket;
use apiclient_net_stack::json_object;
use apiclient_renderer::{Answer, Asked, Event, Renderer, Reply};
use apiclient_sandbox::pump::{Next, PeerEvent, Pump};
use apiclient_sandbox::{Exit, Refused, platform};
use apiclient_view::identity::Identity;
use apiclient_view::surface::{ApiRow, Attacked, Construct, FindingRow, Reached};
use apiclient_window::Cursor;
use apiclient_window::clipboard::{self, Selection, Stamp};
use csp::permissions::{Inherited, Policy as Permissions, To};
use csp::sandbox::Flags;
use fetch_metadata::{Origin, potentially_trustworthy};
use url::Url;

use crate::accelerators::Command;
use crate::document_place::DocumentPlace;
use crate::embedder_policy;
use crate::fetch::pace::{Budget, Fetched};
use crate::fetch::{
    Brought, DocumentRecord, FetchId, Navigation, Outcome, Response, ZoneFetch, address_of,
    origin_of_url, serialized_origin, stated_policy,
};
use crate::file_chooser;
use crate::find_bar::ToNext;
use crate::font_service;
use crate::isolation::{self, Wall};
use crate::opener_policy;
use crate::page_leave;
use crate::page_view::{self, Picture, Sees};
use crate::site::Site;
use crate::site_store::Kept;
use crate::visit;
use apiclient_zone::chrome_request::CacheMode;

pub use composing::{Composed, Renewed, Set};
pub use dragging::{Drag, Fell, ForBrowser, Given, Taken};
pub use frames::Framed;
use frames::{Around, Container, Far, Going};
use history::Coming;
pub use history::Shows;
use opaque_bodies::{Has as Opaque, OpaqueBodies};
use pickers::Picker;
pub use pointing::Passed;
use pointing::{Axes, Held, Passing, Turned};
use questions::Told;
use replay::{Came, Has, Replay};
use requests::Namer;
use rows::{AskedFor, Solved};
pub use serving::Named;
use serving::Services;
use silent::Pinged;
use sockets::{Socket, Sockets};
pub use standing::Begins;
use standing::Workers;
use streams::Streams;
use windows::{Goes, Windows};
pub use windows::{Id as WindowId, Steps};

/// The page's own document in each of its renderers.
pub const DOCUMENT: Document = Document(1);

/// The work that a page is given at once, in the solver's units.
///
/// A placeholder: what a slice has to be for the choice between pages to be good was measured on no real site. It is far above what
/// the messages around it cost.
const SLICE: u32 = 4_000_000;

/// The solvers have together one part in so many of the machine's memory at the most.
///
/// A placeholder: docs/scheduler-policy.md.
const PART: u64 = 4;

/// Behind so much work it is asked how much of that went into making paths again. Where it is half or more, a solver whose page nobody sees does not go on
/// with that memory.
///
/// A placeholder: a few slices, so that one long way back does not say it.
const LOOKED: u64 = 4 * SLICE as u64;

/// The least memory that a solver is begun and kept with. A heap stands in 21 MB, all of which it keeps for its last steps
/// (renderer/heap/src/arena.rs).
///
/// A placeholder too: below what a page needs its solver ends for its memory, so what settles it is what real sites take.
const LEAST: u64 = 64 << 20;

/// How many bytes all solvers may have of a machine with so much memory, where it has `free` for them.
fn share(machine: u64, free: u64) -> u64 {
    (machine / PART).min(free)
}

/// How many of the bytes that all of so many solvers have are one's: half for that of the page that the person sees, and as much for each of the others.
/// `seen`: whether it is that one, or `None` where that page has none.
///
/// A placeholder: docs/scheduler-policy.md.
fn part(all: u64, live: usize, seen: Option<bool>) -> u64 {
    let others = live as u64 - u64::from(seen.is_some());
    match seen {
        None => all / others,
        Some(true) if others == 0 => all,
        Some(true) => all / 2,
        Some(false) => all / 2 / others,
    }
}

/// How much of the messages that a visit hears its solver keeps for its paths, by `Post::weight`: a page may post for as long as it is there.
const TOLD: u64 = 64 << 20;

/// Whether a script may have made it, or had it of an address that no server answers.
pub fn is_a_scripts(head: &caches::Head) -> bool {
    let is_made = matches!(head.kind, caches::Kind::Default | caches::Kind::Error);
    let mut here = ["data:", "blob:"].iter();
    head.status < 1000 && (is_made || here.any(|of| head.address.starts_with(of)))
}

/// How many bytes the solver of a page is told of what its visit asked for and kept, in all: `seen.rs`. A page may ask for ever, and each is read there.
///
/// A placeholder.
const SEEN: usize = 16 << 20;

/// How many replies of a page the zone says something of where a script has a cache keep them.
const HEADS: usize = 4096;

/// How many solvers go on within so many bytes, each with the least at least: one, and as many more as the half has beside that one.
fn most(all: u64) -> usize {
    let others = all / 2 / LEAST;
    usize::try_from(others + u64::from(all >= LEAST)).unwrap_or(usize::MAX)
}

/// How much work the solver of a page that its own script left goes on for without anything new: it is worth less than the page that the
/// script went to, and a script may go on to ever new ones.
///
/// A placeholder, as the next is: how late a solver finds something behind so much work without was measured on no real site.
const QUIET: u64 = 2 * SLICE as u64;

/// HTML §6.4.1 "transient activation duration": 5 seconds in Chrome. What a page asks for so soon behind a press is the person's.
pub const ACTIVE: Duration = Duration::from_secs(5);

/// How many such pages one line of them has solvers for.
const BEHIND: usize = 8;

/// What a visit takes of the machine at the least beside what its heap says: an idle one has 18 MB of its own and a megabyte or so in the
/// processes around it (measured, a page of one line in the release build, Linux, 27 December 2026).
const FRAME: u64 = 24 << 20;

/// How many messages a renderer may have unread before it hears of nothing more that other renderers of its page did, and when to look again.
const UNREAD: usize = 64;
const LOOKS: Duration = Duration::from_millis(5);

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
    pub top_level_site: Site,
    pub opens: Opens,
    /// The page that this one came of by an act of its own, or that the person loaded again, or the one whose frame shows it.
    pub from: Option<PageId>,
    /// The bytes that are there, and the send that the others come of, or none for one that has all.
    pub body: Vec<u8>,
    pub stream: Option<u64>,
    /// How long they were before their codings, of one that has all.
    pub length: u64,
    /// The person loaded it past the cache, as all that it asks for before it is loaded.
    pub is_anew: bool,
    /// See `fetch::Response::is_for_own_site`.
    pub is_for_own_site: bool,
    /// See `visit::Document::is_unstored`.
    pub is_unstored: bool,
    pub opener_policy: opener_policy::Policy,
    pub reached: Reached,
    /// Whether the person has it solved, which the documents of its frames and the shared workers that it makes take from it.
    pub is_solved: bool,
}

/// What the visit of a page did, whose moment has come.
pub struct Act {
    pub page: PageId,
    /// Which of its documents did it.
    pub of: Document,
    pub did: Did,
    /// The zone's record of the page as it was then.
    pub document: DocumentRecord,
}

/// What a renderer does.
#[derive(Clone, PartialEq, Eq, Debug)]
enum State {
    /// It has work left.
    Runs,
    /// It did its work, and this waits.
    Rests(Waits),
    /// Its renderer ends, or has ended.
    Ends,
}

/// Where the solver's work on a page stands, for the person.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Standing {
    /// The person does not have it solved.
    Off,
    Works,
    /// Its renderer ended before its work was done.
    Gone,
    /// It was ended for the room it held.
    Paused,
    /// It has too few bytes to go on with, and its page is one that nobody sees.
    Stands,
    /// It ended with more paths left than there is memory for, as it had so many bytes.
    Full(u64),
    /// It has nothing left that leads anywhere.
    Done,
}

/// What a page said, as the rows of who keeps the records.
#[derive(Clone, PartialEq, Debug)]
pub enum Said {
    /// With how much work the solver was at, but for the slice that it is in.
    Found(Box<FindingRow>, u64),
    Record(Box<ApiRow>),
    /// The page asks for that of a record with nothing of an attacker's: as it is opened, or, where that is said, as the person does something there.
    Unled(Identity, bool),
    /// An attacker had it ask for that of a record.
    Attacked(Identity, Box<Attacked>),
    Gap(Construct, On),
    /// A script threw this and nothing caught it.
    Threw(String, On),
    /// What came of the request of this number that was to be made again.
    Composed(u32, Composed),
}

/// What came of a page's renderer at once.
#[derive(Default)]
pub struct Heard {
    pub said: Vec<Said>,
    /// What paths of its solver posted to documents of other renderers, for each of which `proposes` is owed.
    pub proposes: Vec<Proposed>,
    /// The requests that the zone's fetch began, for each of which `answered` is owed.
    pub owed: Vec<(FetchId, Owed)>,
    /// Those of the visit's requests that it wants no more, whose fetches are out: `cancelled` is owed for each.
    pub cancels: Vec<Request>,
    /// What it asks of the machine's fonts, for each of which `give_font` is owed.
    pub fonts: Vec<font_service::Asked>,
    /// Why the renderer ends that was to go on.
    pub gone: Option<Gone>,
    /// The page has nothing left now, after so much work, and had something before.
    pub done: Option<u64>,
    /// Documents for frames of it that are to begin, for each of which `frame` is owed or `frame_loads`.
    pub framed: Vec<Framed>,
    /// What it says of its windows, with the document that did.
    windows: Vec<(Document, Change)>,
    /// The tabs that its documents opened, for each of which `opens_tab` is owed.
    pub opened: Vec<Opened>,
    /// The pieces of files that its documents had the person keep.
    saved: Vec<(Document, Saved)>,
    /// Those that show one and have another size now.
    sized: Vec<(Root, (Size, Zoom, Owner))>,
    /// Those that no frame shows any more.
    left: Vec<Root>,
    /// The dialogs of documents that are gone, which nobody sees.
    unasked: Vec<u32>,
    /// Their messages, which nobody is to have.
    unposted: Vec<Post>,
    /// What came behind the opening of a window, for which `goes_on` is owed once the tab is there: it may be about that one.
    pub rest: Vec<Event>,
}

/// A window that a document opened, and that is a tab's where it may be one: HTML §7.3.2.2 "create a new auxiliary browsing context".
pub struct Opened {
    /// The document, by the zone's record of it.
    pub by: Root,
    pub document: DocumentRecord,
    window: Navigable,
    opener: Navigable,
    name: Name,
    /// It is a popup, which is to stand so.
    pub popup: Option<Bounds>,
}

/// A renderer that ended before its time.
pub struct Gone {
    pub is_visits: bool,
    /// Whether frames alone showed its documents.
    pub is_framed: bool,
    pub why: String,
}

/// How many inputs a page is through with: what they lead to at once is done, as the tasks of a click and the frame that shows it.
#[derive(Default)]
struct Settled {
    inputs: u32,
    /// How many it had at a rest with more due soon, and when by its own clock that was.
    open: Option<(u32, u32)>,
}

impl Settled {
    /// It rests at this time of its own with so many inputs. `is_awaited`: the frame that shows them is still to come. A page that has something
    /// due without end is through with them all the same once so much of its time has gone by since.
    fn rests(&mut self, waits: &Waits, (inputs, is_awaited): (u32, bool), at: u32) {
        const SOON: u32 = 50;
        if is_awaited {
            self.open = None;
            return;
        }
        let is_open = match waits {
            Waits::Paths => return,
            Waits::Time { at: next } => *next <= at.saturating_add(SOON),
            _ => false,
        };
        if !is_open {
            (self.inputs, self.open) = (inputs, None);
            return;
        }
        let (had, from) = *self.open.get_or_insert((inputs, at));
        if at >= from.saturating_add(SOON) {
            (self.inputs, self.open) = (had, (had != inputs).then_some((inputs, at)));
        }
    }

    fn has(&self, inputs: u32) -> bool {
        self.inputs.wrapping_sub(inputs) < u32::MAX / 2
    }
}

/// One of the two renderers of a page.
struct Worker {
    renderer: Renderer,
    state: State,
    /// The zone's records of the documents that its frames have here, and of its workers.
    frames: BTreeMap<Document, DocumentRecord>,
    /// Of a solver: the documents that stand beside its first, themselves and those of their frames, each with the outermost that it is in.
    beside: HashMap<Document, Document>,
    /// How much work it did until it rested last, and how many inputs of the person it had.
    done: u64,
    /// See `ToHost::Resting`: how much of it was behind what other renderers said to paths at their end, and how often one heard that.
    heard: [u64; 2],
    inputs: u32,
    /// How many of these it had when it rested last.
    taken: u32,
    /// The same that it is through with.
    settled: Settled,
    room: Room,
    /// How many bytes of memory it had as it rested last, and how far the visit was in it, by the page's clock.
    holds: u64,
    at: u32,
    /// An answer reached it since its slice began, and more of a document that is to stand in it.
    is_told: bool,
    is_read: bool,
    /// When something that the person sees of the visit moves by itself.
    moves: Option<u32>,
    /// How many requests of it have no answer, its document's among them until all of that is there, and questions about fonts. A socket is one
    /// until nothing more comes of it on the visit, and for the solver, which is done with what came so far, until it is open.
    open: usize,
    crashed: Option<String>,
    /// How much work it had done as it said a record or a finding last.
    news: u64,
    /// What the paths of each document were asked.
    told: HashMap<Document, Told>,
    /// The requests that it is to make again and said nothing of yet.
    composes: BTreeSet<u32>,
}

/// Whether a solver has the memory that it needs.
#[derive(Default)]
struct Room {
    /// How much work it did, and how much of that went into making paths again, as this was looked at last.
    looked: (u64, u64),
    /// How many bytes it may take, and how many were too few to go on with.
    may: u64,
    too_few: Option<u64>,
}

impl Room {
    fn is_enough(&self, memory: u64) -> bool {
        self.too_few.is_none_or(|had| memory > had)
    }

    /// Whether one that rests with so many bytes is to give some back, where its part is so many now. An eighth is a placeholder: what is free
    /// changes with each program of the machine, and to give back is work.
    fn is_too_much(&self, holds: u64, part: u64) -> bool {
        part < self.may && holds > part + part / 8
    }

    /// It did so much, of which so much went into making paths again. `is_full`: its paths took all.
    fn did(&mut self, is_full: bool, done: u64, again: u64) {
        let work = done.saturating_sub(self.looked.0);
        let ways = again.saturating_sub(self.looked.1);
        if is_full || work >= LOOKED && ways >= work / 2 {
            self.too_few = Some(self.may);
        }
        if work >= LOOKED {
            self.looked = (done, again);
        }
    }
}

/// A document that a tab shows, or whose container is in another renderer, by its page and its number there.
pub type Root = (PageId, Document);

/// What the zone has of such a document.
struct Shown {
    /// None of one that a tab shows.
    around: Option<Around>,
    /// See `Page::is_unstored`, and whether a script of the page had such an answer: `Solving::is_let_go`.
    is_unstored: bool,
    had_unstored: bool,
    /// The site of the outermost document of its tab.
    site: Site,
    /// The number of its window in its own renderer, and how large it was told that this is.
    window: Navigable,
    sizes: Window,
    /// How its container turns it in the window of the tab.
    axes: Axes,
    /// The send that its bytes still come of, where it is not the first of its page.
    stream: Option<u64>,
    /// Its number in the page's solver, of one that is there beside the first.
    solved: Option<Document>,
    /// Whether its container's page was told that it may have a use for the wheel: see `Input::Holds`.
    is_held: bool,
    /// How far the wheel was turned for it.
    turned: Turned,
    /// The cookies that it was told of last.
    cookies: List<Str<LONGEST>, 4096>,
}

/// What a request for the document of a frame was asked among.
struct Among {
    /// The window of the frame.
    place: WindowId,
    /// The origins of the documents around the frame, the innermost first.
    origins: Arc<[Origin]>,
    /// The outermost of the page's documents around it.
    root: Document,
}

/// HTML §7.5.9 Unloading documents: the last document of a page hears `pagehide`, and what it does by that has an effect where that is not on the page.
pub struct Hides {
    /// The visit ends then, whether the document has heard it or not: Chrome's kUnloadTimeout (render_frame_host_impl.cc, 159.0.8154.112).
    until: Instant,
    /// The tab that it was in, and the site of the outermost document there.
    pub tab: Option<WindowId>,
    pub site: Site,
}

/// The page of the document that another page loaded again, whose solver goes on for both.
struct Again {
    of: PageId,
    /// What the solver of the other page finds as it opens, while not all of its document is there: that may be another one after all.
    unless: Option<Box<Opens>>,
}

/// A page, from its visit's beginning until nothing of it runs: HTML §8.1.2 "agent clusters" has the documents of one origin in a tab in one,
/// whose first is the one that it began with.
struct Visited {
    /// What its solver may have fetched, and what it had.
    budget: Arc<Budget>,
    /// What it was asked for by, and what came.
    address: String,
    body: Vec<u8>,
    /// How long those were before their codings, once all are there.
    length: u64,
    /// The first of the pages that led to it: see `Page::from`.
    line: PageId,
    /// The page whose solver this one has in place of one of its own: that which it loaded again.
    solved_with: Option<Again>,
    document: DocumentRecord,
    /// That of its first document: see `Shown::site`.
    top_level_site: Site,
    /// Whether a frame showed that.
    is_of_frame: bool,
    /// The moment that the page's own clock counts from.
    began: Instant,
    /// None once the person left the page, or where the renderer ended by itself.
    visit: Option<Worker>,
    solver: Option<Worker>,
    replay: Replay,
    /// How many bytes more the solver is told of what the visit asked for and kept.
    told_room: usize,
    sockets: Sockets,
    streams: Streams,
    /// What its documents ask of what the session has: their caches, their service workers and the scripts of one. It was not told of these yet.
    keeps: VecDeque<Owed>,
    /// The last replies that the visit's scripts had, by request, as a cache keeps them, and the bodies that no script may read.
    heads: BTreeMap<u32, Had>,
    opaque_bodies: OpaqueBodies,
    /// The send that the bytes of its document still come of.
    stream: Option<u64>,
    /// What it did whose moment on that clock has not come, in its order.
    acts: VecDeque<(u32, Document, Did, DocumentRecord)>,
    /// How many bytes these are.
    acts_size: usize,
    /// When the person last pressed something in it.
    pressed: Option<Instant>,
    /// Whether the last of these asked for the menu, until one opened by that, and if so whether it was a key.
    menu: Option<bool>,
    pinged: Option<Pinged>,
    /// The press that it opened a window by.
    opened: Option<Instant>,
    /// The press behind which it had the person keep a file last, where it had: none is one before the first.
    kept_by: Option<Option<Instant>>,
    /// Whether its scripts asked for another page last without an act of the person, and whether that led away from it.
    goes_itself: bool,
    is_left_so: bool,
    /// Where nobody has any document of it before them any more, while the last hears that it goes.
    hides: Option<Hides>,
    reels: films::Reels,
    /// The pictures of the visit that the window did not get yet, no more than its renderer may have unseen.
    frames: VecDeque<(Document, Frame)>,
    /// What it said to `Input::Draws`: the number of the asking, and that of the frame.
    drawn: Vec<(Document, u32, u32)>,
    /// What each request that the solver made was asked for, by its number.
    asked: BTreeMap<u32, AskedFor>,
    /// The style sheets and scripts that each of the renderers was given, by whether it is the visit's and by the number of its request.
    namers: BTreeMap<(bool, u32), Namer>,
    /// What each request was for and what became of it, in words, for whoever reads why a renderer was ended for one.
    fates: BTreeMap<(bool, u32), (String, &'static str)>,
    /// Whether it was told that the solver has nothing left.
    is_told: bool,
    /// The person loads it past the cache, until it is loaded.
    is_anew: bool,
    /// See `Page::is_for_own_site`.
    is_for_own_site: bool,
    opener_policy: opener_policy::Policy,
    reached: Reached,
    /// See `Page::is_solved`.
    is_solved: bool,
    /// How much of messages its solver was told, by `Post::weight`.
    told: u64,
    /// The origins of whose paths its solver was brought a message, and how many messages those were.
    heard_of: BTreeSet<Str<1024>>,
    proposed: u32,
    /// How many cookies it set, by its visit's word, whose moment has come.
    written: u32,
    /// How many bytes the solver had as it ended for want of more.
    full: Option<u64>,
    /// Whether the visit has no work for now, whatever is due in it: see `standing`.
    is_frozen: bool,
    /// What the SharedWorkers ask that its solver has beside it.
    workers: worker_replay::Asks,
    /// Whether it is a page of the browser's own, which asks for nothing.
    is_own: bool,
    /// Whether it is there for a service worker.
    is_service: bool,
    /// What this one was told of the requests that it is to answer, by the numbers of their events.
    events: BTreeMap<u32, serving::Told>,
    /// Those of its documents that a tab shows or whose containers are in other renderers, and of those of its frames which of its own they are in.
    roots: BTreeMap<Document, Shown>,
    inner: BTreeMap<Document, Document>,
    /// Which of them the visit's frames show.
    stands: left::Stands,
    /// Of the requests for documents of frames that have no answer.
    among: BTreeMap<Request, Among>,
    /// The sends of documents that nobody shows any more.
    dropped: Vec<u64>,
    /// Where documents of other renderers have its frames go, by the windows of these.
    goes: BTreeMap<Navigable, Going>,
    /// What is to come of each request for the document of a frame, and what came of those whose tabs were not told yet.
    coming: BTreeMap<Request, Coming>,
    went: Vec<(Navigable, Shows)>,
    /// What the requests of its visit led to for whose frame another renderer has the document, or none does.
    far: BTreeMap<Request, Far>,
}

/// All of a reply but its body.
struct Had {
    head: caches::Head,
    brought: Brought,
    /// Whether its last address is of another origin than the document that asked.
    is_far: bool,
}

/// A request of a page that the zone's fetch is out for.
pub struct Owed {
    who: Who,
    asked: Box<Asked>,
    /// Its place among those of the visit, where it is one.
    place: Option<usize>,
    /// When it left, or would have.
    since: Instant,
}

impl Owed {
    pub fn page(&self) -> PageId {
        self.who.page
    }

    pub fn is_of_visit(&self) -> bool {
        self.who.is_visits
    }

    pub fn address(&self) -> &str {
        &self.asked.address
    }

    /// Whether it asks for the document of a frame.
    pub fn brings_frame(&self) -> bool {
        self.asked.frame.is_some()
    }

    /// Whether it asks for what a navigation brings, by which it follows no redirect.
    pub fn is_navigation(&self) -> bool {
        self.asked.mode == Mode::Navigate
    }

    /// Whether what it asks for has an origin that is no one else's, by its container's word or since the one that asks has.
    pub fn is_apart(&self) -> bool {
        let frame = self.asked.frame.as_ref();
        let is_alone = frame.is_some_and(|of| Flags::held(of.sandbox).is_alone());
        is_alone || self.asked.client == Client::Data
    }

    /// Whether it is this one of that renderer.
    pub fn is_of(&self, who: Who, request: Request) -> bool {
        self.who == who && self.asked.request == request
    }

    /// Whether it goes on when its document is left.
    pub fn is_keepalive(&self) -> bool {
        self.asked.keepalive
    }

    pub fn is_socket(&self) -> bool {
        self.asked.destination == Destination::Socket
    }

    /// The document of a visit that asked it, where one did.
    pub fn visits(&self) -> Option<Root> {
        let root = (self.who.page, self.asked.document);
        self.who.is_visits.then_some(root)
    }

    /// Whether the visit of this page made it.
    pub fn is_visits(&self, page: PageId) -> bool {
        self.who.page == page && self.place.is_some()
    }
}

/// What a document asks that no server is asked for.
pub struct Keeps {
    pub owed: Owed,
    pub document: DocumentRecord,
    /// The site of its tab.
    pub site: Site,
    pub what: Asks,
}

pub enum Asks {
    /// What it does to its caches, or what comes of it where that is known already. `Solving::caches_did` is owed.
    Caches(Result<Does, caches::Done>),
    /// The same of its service workers: `Solving::workers_did`.
    Workers(service_workers::Does),
    /// The same of its databases: `Solving::databases_did`.
    Databases(databases::Does),
    /// The same of its locks: `Solving::locks_did`.
    Locks(locks::Does),
    /// How much its storage key keeps: `Solving::weighed`.
    Weighs,
    /// A service worker asks for a script of its own at this address: `Solving::answered`, or `imports` first.
    Script(String),
}

/// One of the renderers of a page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Who {
    page: PageId,
    is_visits: bool,
}

impl Who {
    pub fn page(self) -> PageId {
        self.page
    }
}

/// The number of a page, which no other of this session has.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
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

impl Zone<'_> {
    /// The number of an origin that is no one else's.
    fn opaque(&mut self) -> u64 {
        self.fetch.opaque()
    }
}

#[derive(Default)]
pub struct Solving {
    last: u64,
    /// Once a page has a film.
    loudspeaker: Option<Loudspeaker>,
    /// The tabs that the person has be silent.
    silent: BTreeSet<WindowId>,
    pages: BTreeMap<PageId, Visited>,
    /// The last page whose solver was ended for its room while the person had it before them.
    paused: Option<PageId>,
    /// `--disable-popup-blocking`: a window needs no act of the person.
    pub opens_freely: bool,
    /// `--solver-work`: how much work the solver of a page does at most, for who measures it.
    pub most: Option<u64>,
    /// Whether a page may open a tab.
    pub has_tabs: bool,
    windows: Windows,
    standing: Workers,
    services: Services,
    /// How many navigations of frames it told renderers of.
    goes: u32,
    /// How many requests it had made again.
    composes: u32,
    /// The documents that frames showed and show no more, of which the window was not told yet.
    lost: Vec<Root>,
    /// What pages of these numbers had for frames that is a file, and pieces of files that pages have themselves.
    kept: Vec<(PageId, Response)>,
    saved: Vec<(Root, Saved)>,
    /// The number of the last act of the pointer, and the last ones that pages were given, which they may say are for their frames.
    acts_at: u32,
    hand: VecDeque<Passing>,
    held: Option<Held>,
    /// What the person drags, and where they had the pointer last, with the buttons that were down behind that.
    drag: Option<Drag>,
    /// What the person let go of over a document that is to have its files first.
    falls: Option<Given>,
    /// The last link that fell on a document, until that opens it.
    fell: Option<Fell>,
    last_pointer: Option<(apiclient_messages::visit::Pointer, u32)>,
    /// What the person did with the pointer, and when, behind a press whose document is not known yet: see `Solving::keeps_behind`.
    behind: VecDeque<(Root, Input, Instant)>,
    /// When they did what they are told of now, where that is not just now.
    acted: Option<Instant>,
    picker: Option<Picker>,
    keys: VecDeque<GivenKey>,
    /// The tabs in whose pages the person did something that their histories were not told of.
    touched: BTreeSet<WindowId>,
}

/// What hears the keys that the person presses in the tab of this document: the page, and there a window or a picker's document.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hearer {
    tab: Root,
    page: PageId,
    at: Result<Navigable, Document>,
}

/// A key that a page was given, and what the browser does by it where the page has no use for it.
struct GivenKey {
    page: PageId,
    act: u32,
    command: Command,
    /// When the person pressed it, and what the clipboard had then.
    pressed: Instant,
    clipboard: Stamp,
}

/// More keys than a page is behind with where it answers at all.
const KEYS: usize = 64;

/// Where a navigation of a page's document leads.
pub enum Leads {
    /// This tab goes there.
    Tab(WindowId, Box<Target>),
    /// A frame does, or a document goes to a fragment of itself.
    Done,
    /// The document may not have the window go there.
    Nowhere,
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

/// The solver of a page was ended, or was not begun, for the room that it takes.
fn says_paused(url: &str, is_shown: bool) {
    eprintln!(
        "[host] @SOLVERPAUSED {}",
        json_object!("url": url, "shown": is_shown)
    );
}

/// The renderer's program, which stands beside this one.
fn program() -> PathBuf {
    crate::beside("apiclient-renderer-process")
}

/// Has a renderer start, seal itself and solve an empty page. Why it did not.
pub fn selftest(pump: &Pump) -> Result<(), String> {
    let mut renderer = Renderer::start(pump, &program(), &[], Paths::All);
    let renderer = renderer.as_mut().map_err(|refused| refused.0.clone())?;
    let opens = Opens::at("https://a.test/").expect("it is short");
    renderer.open(DOCUMENT, (SLICE, u64::MAX), &opens);
    renderer.reads(DOCUMENT, 0, b"<!doctype html>", Some(15));
    loop {
        let Some(Next::Peer(_, event)) = pump.next_any(None) else {
            return Err("nothing came of it".to_owned());
        };
        match renderer.hear(event).into_iter().next() {
            None => {}
            Some(Event::Said(ToHost::Resting { .. })) => {
                renderer.end();
                return Ok(());
            }
            Some(event) => return Err(format!("{event:?}")),
        }
    }
}

/// What the pointer looks like by one of css-ui-4 §5.1.1's keywords.
pub fn cursor(name: &str) -> Option<Cursor> {
    match name {
        "none" => Some(Cursor::Hidden),
        name => name.parse().ok().map(Cursor::Named),
    }
}

/// The bytes of what a page did.
fn size(did: &Did) -> usize {
    let mut bytes = Vec::new();
    did.write(&mut bytes);
    bytes.len()
}

/// How many milliseconds have gone by since then.
fn took(since: Instant) -> u32 {
    u32::try_from(since.elapsed().as_millis()).unwrap_or(u32::MAX)
}

/// Whether the person means the page by this, as Chrome counts it for the entries that a page makes ([`NavigationController::is_acted_in`]): not a key
/// that goes with others alone, nor one with Alt, by which the browser goes back itself.
///
/// [`NavigationController::is_acted_in`]: crate::navigation_controller::NavigationController::is_acted_in
fn is_act(input: &Input) -> bool {
    match input {
        Input::Pointer { pointer } => matches!(pointer.act, OfPointer::Press { .. }),
        Input::Key { key } => {
            let own = ["Alt", "Control", "Meta", "Shift", "Escape"];
            key.is_down && !key.keys.alt && !own.contains(&&key.key[..])
        }
        _ => false,
    }
}

/// Whether this asks for a page's menu, and whether as a key: UI Events §3.5.8 "contextmenu". For the button in Chrome for Mac, the first one
/// with Ctrl is as the second.
fn asks_menu(input: &Input) -> Option<bool> {
    match input {
        Input::Pointer { pointer } => match pointer.act {
            OfPointer::Press { button, .. } => {
                let is_as_second = cfg!(target_os = "macos") && button == 0 && pointer.keys.control;
                (button == 2 || is_as_second).then_some(false)
            }
            _ => None,
        },
        Input::Key { key } => {
            let is_one = match &key.key[..] {
                "ContextMenu" => !key.keys.shift,
                "F10" => key.keys.shift,
                _ => false,
            };
            (key.is_down && is_one).then_some(true)
        }
        _ => None,
    }
}

/// Whether the address is that of this document with a fragment.
fn is_fragment(document: &str, to: &str) -> bool {
    let bare = |of: &str| of.split('#').next().map(str::to_owned);
    to.contains('#') && bare(document) == bare(to)
}

/// HTML §7.2.5 "can have its URL rewritten": of a page of HTTP the parts from the path on may be others, and of any other its fragment alone.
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
    let is_free = matches!(a.scheme(), "http" | "https");
    near(a) == near(b) && (is_free || (a.path(), a.query()) == (b.path(), b.query()))
}

/// What a document finds as it opens in a solver: its paths are no person's, and none is another for what the person allowed.
fn of_no_person(opens: &Opens) -> Opens {
    let mut opens = opens.clone();
    opens.permits = Permits {
        clipboard_read: Permitted::Asks,
        local_network: Permitted::Asks,
        loopback_network: Permitted::Asks,
    };
    opens
}

impl Worker {
    /// Has a renderer begin with a page, of whose document these bytes are there, and where no others come how long all were before their codings.
    fn start(
        pump: &Pump,
        paths: Paths,
        memory: u64,
        opens: &Opens,
        (body, whole): (&[u8], Option<u64>),
    ) -> Result<Worker, Refused> {
        let is_visit = paths == Paths::Visit;
        let mut renderer = Renderer::start(pump, &program(), &[], paths)?;
        eprintln!(
            "[host] @RENDERER {}",
            json_object!("url": &opens.address[..], "isVisit": is_visit, "pids": renderer.pids())
        );
        let opens = if is_visit {
            opens.clone()
        } else {
            of_no_person(opens)
        };
        renderer.open(DOCUMENT, (SLICE, memory), &opens);
        renderer.reads(DOCUMENT, 0, body, whole);
        Ok(Worker {
            renderer,
            state: State::Runs,
            frames: BTreeMap::new(),
            beside: HashMap::new(),
            done: 0,
            heard: [0; 2],
            room: Room::default(),
            holds: 0,
            at: 0,
            inputs: 0,
            taken: 0,
            settled: Settled::default(),
            open: whole.is_none().into(),
            is_told: false,
            is_read: false,
            moves: None,
            crashed: None,
            news: 0,
            told: HashMap::new(),
            composes: BTreeSet::new(),
        })
    }

    /// Has a document stand beside its first in the window of this number. Its own number.
    fn joins(&mut self, window: Navigable, opens: &Opens, record: DocumentRecord) -> Document {
        let number = self.renderer.joins(DOCUMENT, window, opens);
        self.frames.insert(number, record);
        self.open += 1;
        number
    }

    /// Gives a document of it the next of its bytes, so many milliseconds after its page began. `last`: nothing comes behind them, and
    /// all were so many before their codings.
    fn reads(&mut self, document: Document, at: u32, bytes: &[u8], last: Option<u64>) {
        if self.state == State::Ends {
            return;
        }
        self.open -= usize::from(last.is_some());
        self.renderer.reads(document, at, bytes, last);
        // It may have rested with nothing to wait for: only the zone knows of a document that another renderer's frame is to show.
        match self.state {
            State::Rests(_) => self.state = State::Rests(Waits::Paths),
            _ => self.is_read = true,
        }
    }

    /// Gives it the next slice of work, so many milliseconds after its page began, and so many bytes of memory.
    fn runs(&mut self, at: u32, memory: u64) {
        self.room.too_few = None;
        self.gives(SLICE, at, memory);
    }

    fn gives(&mut self, work: u32, at: u32, memory: u64) {
        self.state = State::Runs;
        self.room.may = memory;
        (self.is_told, self.is_read, self.moves) = (false, false, None);
        self.renderer.say(&ToRenderer::Solve {
            document: DOCUMENT,
            work,
            memory,
            at,
        });
    }

    /// `page`: the zone's record of the page's own document. `root`: the outermost document that the one that asks is in. The number of the
    /// document that it brings, where it is one.
    fn answer(
        &mut self,
        asked: &Asked,
        answer: Answer,
        took: u32,
        (page, root): (&DocumentRecord, Document),
    ) -> Option<Document> {
        self.open -= 1;
        if self.state == State::Ends {
            return None;
        }
        // HTML §7.1.6 Policy containers: one of its own, from its response.
        let is_secure = self.record(root, page).is_secure;
        let (address, policy, stated, permissions, embedder, is_secure) = match &answer {
            Answer::Reply(reply) => {
                let headers = requests::headers_of(reply);
                let policy = stated_policy(&headers).unwrap_or_default();
                let stated = visit::sandbox(&visit::policies(&headers));
                let permissions = visit::permissions(&headers);
                let url = Url::parse(&reply.address, None);
                let origin = url.map(|url| origin_of_url(&url));
                // One that no server sent is as its container is.
                let is_its = !requests::is_served(&reply.address);
                let is_trusted = |origin| is_its || potentially_trustworthy(origin);
                let is_secure = is_secure && origin.as_ref().is_none_or(is_trusted);
                let embedder = origin.map(|_| embedder_policy::stated(&headers, is_secure));
                (
                    reply.address.clone(),
                    policy,
                    stated,
                    permissions,
                    embedder,
                    is_secure,
                )
            }
            _ => (
                String::new(),
                Default::default(),
                Flags::NONE,
                String::new(),
                None,
                is_secure,
            ),
        };
        let document = self.renderer.answer(asked, answer, took);
        if let Some(document) = document {
            if let Some(root) = self.beside.get(&asked.document).copied() {
                self.beside.insert(document, root);
            }
            let by = self.record(asked.document, page);
            // A frame's own document may ask, whose flags are not those of the next one.
            let sandbox = match &asked.frame {
                Some(frame) => {
                    let around = self.record(root, page).sandbox;
                    around.with(Flags::held(frame.sandbox))
                }
                None => by.sandbox,
            };
            let withheld = match &asked.frame {
                Some(frame) => frames::hands_down(&by.permissions, frame, To::Own),
                None => by.permissions.withheld(),
            };
            let own = address_of(by.origin());
            let record = DocumentRecord {
                place: DocumentPlace::new(address, by.origin().clone()),
                referrer_policy: policy,
                is_worker: matches!(
                    asked.destination,
                    Destination::Worker | Destination::SharedWorker | Destination::ServiceWorker
                ),
                sandbox: sandbox.with(stated),
                embedder: embedder.unwrap_or(by.embedder),
                is_secure,
                permissions: Arc::new(Permissions::new(withheld, own, &permissions)),
                ..by.clone()
            };
            self.frames.insert(document, record);
        }
        self.goes_on();
        document
    }

    /// The document that this request led to in another renderer is loaded, so many milliseconds behind the word that it is there.
    fn frame_loads(&mut self, request: Request, took: u32) {
        if self.state != State::Ends {
            self.renderer
                .say(&ToRenderer::FrameLoaded { request, took });
            self.goes_on();
        }
    }

    /// The zone's record of a document of this renderer.
    fn record<'a>(&'a self, document: Document, page: &'a DocumentRecord) -> &'a DocumentRecord {
        match document {
            DOCUMENT => page,
            document => &self.frames[&document],
        }
    }

    /// Tells it what came of a request that has more than one answer.
    fn hears(&mut self, request: Request, came: Came, took: u32) {
        if self.state != State::Ends {
            match came {
                Came::Socket(hears) => self.renderer.say(&ToRenderer::Socket {
                    request,
                    took,
                    hears,
                }),
                Came::Stream(comes) => self.renderer.comes(request, comes, took),
                Came::FrameLoaded => return self.frame_loads(request, took),
            }
            self.goes_on();
        }
    }

    /// Why the renderer ends, where no renderer of ours asks that.
    fn give_font(&mut self, answer: font_service::Answer) -> Option<String> {
        self.open -= 1;
        if self.state == State::Ends {
            return None;
        }
        match answer {
            font_service::Answer::Face(_, Err(refused)) => return self.breaks(refused.0),
            font_service::Answer::Face(ask, Ok(font)) => {
                self.renderer.say(&ToRenderer::Face { ask, font });
            }
            font_service::Answer::Bytes(file, bytes) => {
                self.renderer.font(file, bytes);
            }
        }
        self.goes_on();
        None
    }

    /// An answer came that it may have rested for, and which may come before the moment that it rests until.
    fn goes_on(&mut self) {
        match self.state {
            State::Rests(Waits::Answers | Waits::Time { .. }) => {
                self.state = State::Rests(Waits::Paths);
            }
            State::Runs => self.is_told = true,
            _ => {}
        }
    }

    /// It rests and says for what. Whatever reached it while it ran may have come behind those words: it is asked once more where it rests for an
    /// answer or for a moment, and where that was a document, of which one that has nothing left does not know.
    fn rests(&mut self, waits: Waits) {
        self.state = State::Rests(waits);
        if std::mem::take(&mut self.is_read) || !self.composes.is_empty() {
            self.state = State::Rests(Waits::Paths);
        }
        if std::mem::take(&mut self.is_told) {
            self.goes_on();
        }
    }

    /// The moment that it rests until, in milliseconds since its page began.
    fn moment(&self) -> Option<u32> {
        match self.state {
            State::Rests(Waits::Time { at }) => Some(at),
            _ => None,
        }
    }

    /// When it would go on with more work, or something that the person sees of it moves.
    fn due(&self) -> Option<u32> {
        let own = self.moment().or_else(|| self.has_more().then_some(0));
        let rests = matches!(self.state, State::Rests(_));
        own.into_iter().chain(self.moves.filter(|_| rests)).min()
    }

    /// Whether it rests and would go on with more work.
    fn has_more(&self) -> bool {
        match self.state {
            State::Rests(Waits::Paths | Waits::Time { .. }) => true,
            State::Rests(Waits::Searches { tried }) => tried < TRIES,
            State::Rests(Waits::Acts { behind }) => behind < ACTS,
            _ => false,
        }
    }

    /// It rests, and neither more work nor an answer that is owed would have it go on.
    fn is_done(&self) -> bool {
        let is_full = self.state == State::Rests(Waits::Memory);
        matches!(self.state, State::Rests(_)) && !is_full && !self.has_more() && self.open == 0
    }

    /// Whether it goes on with so many bytes: where the last were too few, with more of them, or, unless it ended there, as the person sees its
    /// page.
    fn goes_on_with(&self, memory: u64, is_shown: bool) -> bool {
        let is_full = self.state == State::Rests(Waits::Memory);
        let is_more = self.room.is_enough(memory);
        is_more && is_full || self.has_more() && (is_more || is_shown)
    }

    /// Whether nothing comes of it any more.
    fn is_over(&self) -> bool {
        self.state == State::Ends || self.is_done()
    }

    /// Whether it works or waits for the zone.
    fn is_busy(&self) -> bool {
        match self.state {
            State::Runs => true,
            State::Rests(_) => self.open > 0,
            State::Ends => false,
        }
    }

    /// Ends one that nobody wants anything more of, at once.
    fn stop(&mut self) {
        self.state = State::Ends;
        self.renderer.stop();
    }

    fn end(&mut self) {
        if self.state != State::Ends {
            self.state = State::Ends;
            self.renderer.end();
        }
    }

    /// Whether it rested behind all that was done to it.
    fn has_taken(&self) -> bool {
        self.taken == self.inputs
    }

    /// Whether it rested behind the first so many.
    fn has_had(&self, inputs: u32) -> bool {
        self.taken.wrapping_sub(inputs) < u32::MAX / 2
    }

    /// It said what no renderer of ours says, and is ended. Why, where it was to go on.
    fn breaks(&mut self, why: &str) -> Option<String> {
        let was = std::mem::replace(&mut self.state, State::Ends);
        self.renderer.end();
        (was != State::Ends).then(|| format!("it broke the conversation: {why}"))
    }

    /// Its process ended. Why, where it was to go on.
    fn ended(&mut self, exit: &Exit) -> Option<String> {
        let was = std::mem::replace(&mut self.state, State::Ends);
        (was != State::Ends).then(|| match self.crashed.take() {
            Some(what) => format!("it crashed: {what}"),
            None => format!("it ended: {exit:?}"),
        })
    }
}

impl Solving {
    /// The window of a new tab that no page opened.
    pub fn tab(&mut self) -> WindowId {
        self.windows.tab()
    }

    /// The window of a new tab that a page opened without a hold on it, which has this name.
    pub fn named_tab(&mut self, name: &str) -> WindowId {
        let tab = self.windows.tab();
        self.windows.names(tab, name);
        tab
    }

    /// The next document of the tab is to be in no group with others: see `Windows::parts`.
    pub fn parts(&mut self, tab: WindowId) -> WindowId {
        self.windows.parts(tab)
    }

    /// Whether the two tabs are in one group, where their documents may reach each other.
    pub fn is_beside(&self, one: WindowId, other: WindowId) -> bool {
        self.windows.is_beside(one, other)
    }

    /// The sites of the documents that a tab has, those in frames among them.
    pub fn sites_in(&self, tab: WindowId) -> Vec<Site> {
        let pages = self.windows.pages_in(tab).into_iter();
        pages.filter_map(|page| self.own_site(page)).collect()
    }

    /// The site of the document whose script opened the window of the tab, where it has a hold on that still.
    pub fn opener_site(&self, tab: WindowId) -> Option<Site> {
        self.own_site(self.windows.opener(tab)?)
    }

    /// The site of the page's documents, whatever is around them.
    pub fn own_site(&self, page: PageId) -> Option<Site> {
        let page = self.pages.get(&page)?;
        Some(Site::of_origin(page.document.origin()))
    }

    /// Whether `wall` keeps a document of the page in the window `own` from this one of another tab. Within one tab it is the embedder's choice whom it
    /// has beside it. A popup that came from the isolated site is that one's to lead, and the page there may send it messages, nothing else.
    ///
    /// Residual. Not covered: that a frame in the page of such a popup sees that a window of the isolated site is there, and how many frames that
    /// has. The next diff builds: `Windows::next_change` leaves out what the reader's site has no hold on. Absence shows as: `length` of such a window
    /// that changes there.
    fn is_walled(
        &self,
        (page, own): (PageId, Navigable),
        (to, is_message): (Navigable, bool),
        wall: &Wall<'_>,
    ) -> bool {
        let across = self.windows.across(page, (own, to));
        let Some(site) = self.own_site(page).filter(|_| !across.is_empty()) else {
            return false;
        };
        let came_from = |window| {
            let tab = self.windows.tab_of(page, window)?;
            let mut popups = wall.popups.iter();
            popups.find(|(of, _)| *of == tab).map(|(_, site)| site)
        };
        if came_from(to) == Some(&site) {
            return false;
        }
        let is_top = self.windows.at(page, own) == self.windows.tab_of(page, own);
        let sent_by = came_from(own).filter(|_| is_message && is_top);
        let mut across = across.into_iter().filter_map(|page| self.own_site(page));
        across.any(|other| sent_by != Some(&other) && !wall.isolation.holds(&site, &other))
    }

    /// The name that the window of the tab has for its next document: see `Windows::name`.
    pub fn name(&mut self, tab: WindowId, is_kept: bool) -> Name {
        self.windows.name(tab, is_kept)
    }

    /// Whether a page opened the window of this tab, and it is not to forget that.
    pub fn is_opened(&self, tab: WindowId) -> bool {
        self.windows.is_opened(tab)
    }

    /// The tab is gone, with all that is in it.
    pub fn closes(&mut self, tab: WindowId) {
        self.silent.remove(&tab);
        self.windows.closes(tab);
        self.lets_gone();
    }

    /// This tab stands before the person from now on.
    pub fn comes_to_front(&mut self, tab: WindowId) {
        self.windows.comes_to_front(tab);
    }

    /// The tab that this window of a page is in.
    pub fn tab_at(&self, page: PageId, window: Navigable) -> Option<WindowId> {
        self.windows.tab_of(page, window)
    }

    /// The tab that a document is in.
    pub fn tab_of(&self, (page, document): Root) -> Option<WindowId> {
        let window = self.shown_with(page, document)?.window;
        self.windows.tab_of(page, window)
    }

    /// The tab's own document, which this one is in or is.
    fn top_of(&self, root: Root) -> Option<Root> {
        let (page, window) = self.windows.shown(self.tab_of(root)?)?;
        Some((page, self.root_at(page, window)?))
    }

    /// Gives the page that the person has in a tab from now on to two new renderers, or its document to the renderer that has those of its origin
    /// in a tab that this one is in a group with. `wants` is what of it the window shows first.
    ///
    /// `room`: how many bytes the machine has left for the solvers.
    ///
    /// Residual. Not covered: the solver of a document that goes to such a renderer once the solver of that is gone. The next diff builds: a solver
    /// that begins with it. Absence shows as: a window that a page opened of its own site long after, of which the panel has nothing.
    pub fn open(
        &mut self,
        pump: &Pump,
        tab: WindowId,
        page: Page,
        wants: Wanted,
        room: u64,
    ) -> Result<Root, Refused> {
        let whole = page.stream.is_none().then_some(page.length);
        if let Some(id) = self.cluster(tab, page.document.origin()) {
            let shown = Shown {
                around: None,
                is_unstored: page.is_unstored,
                had_unstored: false,
                site: page.top_level_site,
                window: Navigable::OWN,
                sizes: page.opens.window.clone(),
                axes: Axes::default(),
                stream: page.stream,
                is_held: true,
                turned: Turned::default(),
                solved: None,
                cookies: page.opens.cookies.clone(),
            };
            let document = self.joins(
                (id, tab),
                shown,
                (page.document, (&page.body[..], whole)),
                &page.opens,
            );
            self.shows_first((id, document), wants);
            return Ok((id, document));
        }
        let id = self.begins_tab(pump, tab, page, wants, room)?;
        Ok((id, DOCUMENT))
    }

    fn begins_tab(
        &mut self,
        pump: &Pump,
        tab: WindowId,
        page: Page,
        wants: Wanted,
        room: u64,
    ) -> Result<PageId, Refused> {
        self.begins(pump, page, wants, (tab, None), room)
    }

    /// Begins a page with its visit and its solver, or with none for one that has a solver, or for which there is no room.
    fn begins(
        &mut self,
        pump: &Pump,
        page: Page,
        wants: Wanted,
        place: (WindowId, Option<Around>),
        room: u64,
    ) -> Result<PageId, Refused> {
        let is_framed = place.1.is_some();
        let again = page.is_solved.then(|| self.same(&page, is_framed));
        let again = again.flatten();
        if !page.is_solved || again.is_some() {
            let id = self.begin(pump, page, wants, None, place)?;
            self.pages.get_mut(&id).expect("it began").solved_with = again;
            return Ok(id);
        }
        let Some(memory) = self.makes_room(room, is_framed) else {
            let id = self.begin(pump, page, wants, None, place)?;
            self.has_no_room(id);
            return Ok(id);
        };
        let body = (&page.body[..], page.stream.is_none().then_some(page.length));
        let solver = Worker::start(pump, Paths::All, memory, &page.opens, body);
        let solver = solver.map_err(|why| crate::refused(&why)).ok();
        self.begin(pump, page, wants, solver, place)
    }

    /// The window shows this of a document that began in a renderer with others.
    fn shows_first(&mut self, (page, document): Root, wants: Wanted) {
        let page = self.pages.get_mut(&page).expect("it has the document");
        let visit = page.visit.as_mut().expect("it is there");
        visit.renderer.say(&ToRenderer::Shown {
            document,
            frame: 0,
            wants,
        });
    }

    /// Whether the document may have a tab, which is so for one behind an act of the person. Its first document, an `about:blank` that its opener's
    /// renderer has, with its window, which is of these sizes. Where it may not, the page hears that the window is closed.
    pub fn opens_tab(
        &mut self,
        opened: Opened,
        may: bool,
        sizes: Window,
        wants: Wanted,
    ) -> Option<(WindowId, Root)> {
        let Opened {
            by: (id, of),
            window,
            opener,
            name,
            document,
            popup: _,
        } = opened;
        let may = may && self.opens_window((id, of));
        let tab = may.then(|| self.windows.opened(id, (window, opener, name)));
        let Some(tab) = tab.flatten() else {
            let change = Change::Leaves { window };
            self.has(id, Input::Windows { change });
            return None;
        };
        let shown = Shown {
            around: None,
            is_unstored: false,
            had_unstored: false,
            site: Site::of_origin(document.origin()),
            window,
            sizes: sizes.clone(),
            axes: Axes::default(),
            stream: None,
            is_held: true,
            turned: Turned::default(),
            solved: None,
            cookies: List::new(Vec::new()).expect("none"),
        };
        let record = DocumentRecord {
            place: DocumentPlace::new("about:blank".to_owned(), document.origin().clone()),
            is_cross_site: false,
            // Its opener is in no sandbox, or in one that windows escape.
            sandbox: Flags::NONE,
            permissions: Arc::new(Permissions::new(
                Inherited::default(),
                address_of(document.origin()),
                "",
            )),
            ..document
        };
        let page = self.pages.get_mut(&id).expect("it opened a window");
        let at = page.at(Instant::now());
        let visit = page.visit.as_mut().expect("it opened a window");
        visit.inputs += 1;
        let number = visit.renderer.stands(DOCUMENT, at, window, sizes);
        if let State::Rests(_) = visit.state {
            visit.state = State::Rests(Waits::Paths);
        }
        visit.frames.insert(number, record);
        page.roots.insert(number, shown);
        self.shows_first((id, number), wants);
        Some((tab, (id, number)))
    }

    /// A page is not solved, for the room that this would take. The panel says so of the page of a tab.
    fn has_no_room(&mut self, id: PageId) {
        let page = &self.pages[&id];
        if !page.is_of_frame {
            self.paused = Some(id);
        }
        says_paused(page.document.url(), !page.is_of_frame);
    }

    /// The page whose solver goes on for this one, which its own acts led back to the same document (`again`). Pages that load themselves again,
    /// or go in circles, would have a solver each time, of which none comes far. Where another document stands there now, the solver of the
    /// one before ends, and what it found is in the records. A document that is not all there may be the same: see `Again`.
    fn same(&mut self, to: &Page, is_framed: bool) -> Option<Again> {
        let line = self.pages.get(&to.from?)?.line;
        let of = self.solved_at(line, to.document.url(), is_framed)?;
        let page = &self.pages[&of];
        if page.address == to.document.url() && page.stream.is_none() {
            if to.stream.is_some() {
                let unless = Some(Box::new(to.opens.clone()));
                return Some(Again { of, unless });
            }
            if again::is_same(&page.body, &to.body) {
                return Some(Again { of, unless: None });
            }
        }
        self.end_solver(of);
        None
    }

    /// The page of a line that has the solver at the place of this address, which its query and its fragment are no part of. For the document
    /// of a frame they are, since many stand beside each other that differ in no more.
    fn solved_at(&self, line: PageId, address: &str, is_framed: bool) -> Option<PageId> {
        let place = |address: &str| match is_framed {
            true => Some(address.to_owned()),
            false => address.split(['?', '#']).next().map(str::to_owned),
        };
        let has_it = |(id, page): (&PageId, &Visited)| {
            let mut solver = page.solver.iter();
            let is_its = page.line == line && page.is_of_frame == is_framed;
            let is_there = is_its && solver.any(|of| of.state != State::Ends);
            (is_there && place(&page.address) == place(address)).then_some(*id)
        };
        self.pages.iter().find_map(has_it)
    }

    /// The sites of the tabs whose pages the person has solved.
    pub fn solved_sites(&self) -> impl Iterator<Item = &Site> {
        let all = self.pages.values().filter(|page| page.is_solved);
        all.map(|page| &page.top_level_site)
    }

    /// Whether the person has this page solved.
    pub fn is_solved(&self, page: PageId) -> bool {
        self.pages.get(&page).is_some_and(|page| page.is_solved)
    }

    /// The person has those pages solved no more: their solvers end, and of what their visits hear nothing is kept for one, so none begins for them later.
    /// Which these are, whose requests are the caller's to give up.
    pub fn ends_solvers(&mut self, is_off: impl Fn(&Site) -> bool) -> BTreeSet<PageId> {
        let mut gone = BTreeSet::new();
        let all = self.pages.iter_mut();
        for (id, page) in all.filter(|(_, page)| page.is_solved && is_off(&page.top_level_site)) {
            page.is_solved = false;
            page.is_told |= page.solver.as_ref().is_some_and(Worker::is_done);
            page.solved_with = None;
            page.replay.is_for_none();
            page.solver.iter_mut().for_each(Worker::stop);
            gone.insert(*id);
        }
        self.paused.take_if(|id| gone.contains(id));
        gone
    }

    fn end_solver(&mut self, of: PageId) {
        let page = self.pages.get_mut(&of).expect("a page that has one");
        page.solver.iter_mut().for_each(Worker::stop);
    }

    /// Begins the solvers of the pages that were taken for others until all of their documents was there, where they are none of them.
    pub fn begin_late(&mut self, pump: &Pump, room: u64) {
        let is_known = |page: &Visited| {
            let again = page.solved_with.as_ref();
            page.stream.is_none() && again.is_some_and(|again| again.unless.is_some())
        };
        let known = self.pages.iter().filter(|(_, page)| is_known(page));
        let known: Vec<PageId> = known.map(|(id, _)| *id).collect();
        for id in known {
            let page = self.pages.get_mut(&id).expect("just seen");
            let again = page.solved_with.as_mut().expect("just seen");
            let opens = again.unless.take().expect("just seen");
            let page = &self.pages[&id];
            if let Some(of) = self.solved_at(page.line, &page.address, page.is_of_frame) {
                let before = &self.pages[&of];
                let is_one = before.address == page.address && before.stream.is_none();
                if is_one && again::is_same(&before.body, &page.body) {
                    let page = self.pages.get_mut(&id).expect("just seen");
                    page.solved_with = Some(Again { of, unless: None });
                    continue;
                }
                self.end_solver(of);
            }
            let memory = self.makes_room(room, self.pages[&id].is_of_frame);
            let page = self.pages.get_mut(&id).expect("just seen");
            page.solved_with = None;
            let Some(memory) = memory else {
                self.has_no_room(id);
                continue;
            };
            let solver = Worker::start(
                pump,
                Paths::All,
                memory,
                &opens,
                (&page.body, Some(page.length)),
            );
            page.solver = solver.map_err(|why| crate::refused(&why)).ok();
        }
    }

    /// The page whose solver this one has: itself, but where it was loaded again.
    pub fn solves(&self, page: PageId) -> PageId {
        let of = self.pages.get(&page).and_then(|of| of.solved_with.as_ref());
        of.map_or(page, |again| again.of)
    }

    /// The number that its records have for it: see `MadeBy`.
    pub fn number(&self, page: PageId) -> u64 {
        self.solves(page).0
    }

    /// How many bytes one more solver has where the machine has `room` left for them, for which the oldest end where they are too many. None
    /// where there is no room for one at all, or for the document of a frame beside the others: it is no reason to end the page around it.
    fn makes_room(&mut self, room: u64, is_framed: bool) -> Option<u64> {
        let (live, all) = self.all(room);
        if is_framed && most(all) <= live {
            return None;
        }
        let count = most(all).min(live + 1);
        for _ in count..live + 1 {
            self.end_oldest(None);
        }
        all.checked_div(count as u64)
    }

    /// Whether the solvers are too many for the room that the machine has left for them.
    pub fn is_short(&self, room: u64) -> bool {
        let (live, all) = self.all(room);
        most(all) < live
    }

    /// How many solvers go on, and how many bytes there are for all of them where the machine has `room` left.
    fn all(&self, room: u64) -> (usize, u64) {
        let live = self.solvers().filter(|(_, of)| of.state != State::Ends);
        let (count, holds) = live.fold((0, 0u64), |(count, holds), (_, of)| {
            (count + 1, holds.saturating_add(of.holds))
        });
        let free = holds.saturating_add(room);
        (count, share(platform::machine_memory(), free))
    }

    /// Gives a page of the browser's own, which holds what `fill` says, to a renderer that has nothing else.
    pub fn open_own(&mut self, pump: &Pump, page: Page, wants: Wanted) -> Result<PageId, Refused> {
        let tab = self.windows.tab();
        let id = self.begin(pump, page, wants, None, (tab, None))?;
        self.pages.get_mut(&id).expect("it began").is_own = true;
        Ok(id)
    }

    /// The window that shows its first document, and what is around that where it is in a frame: its windows began then.
    fn begin(
        &mut self,
        pump: &Pump,
        page: Page,
        wants: Wanted,
        solver: Option<Worker>,
        (window, around): (WindowId, Option<Around>),
    ) -> Result<PageId, Refused> {
        let mut page = page;
        let id = PageId(self.last + 1);
        if around.is_none() {
            let origin = Str::cut(&frames::shown(page.document.origin()));
            self.windows.opens(id, window, origin);
            let others = List::new(self.windows.news(id));
            page.opens.others = others.expect("no tabs have so many windows");
        }
        let body = (&page.body[..], page.stream.is_none().then_some(page.length));
        let visit = Worker::start(pump, Paths::Visit, u64::MAX, &page.opens, body);
        let mut visit = visit.inspect_err(|_| {
            let container = around.as_ref().map(|around| around.page);
            self.windows.is_near((id, Navigable::OWN), container);
            self.windows.forgets(id);
        })?;
        visit.renderer.say(&ToRenderer::Shown {
            document: DOCUMENT,
            frame: 0,
            wants,
        });
        self.last += 1;
        let is_of_frame = around.is_some();
        let shown = Shown {
            around,
            is_unstored: page.is_unstored,
            had_unstored: false,
            site: page.top_level_site.clone(),
            window: Navigable::OWN,
            sizes: page.opens.window.clone(),
            axes: Axes::default(),
            stream: None,
            is_held: true,
            turned: Turned::default(),
            solved: None,
            cookies: page.opens.cookies.clone(),
        };
        let from = page.from.and_then(|from| self.pages.get(&from));
        let new = Visited {
            budget: Arc::default(),
            address: page.document.url().to_owned(),
            body: page.body,
            length: page.length,
            line: from.map_or(id, |from| from.line),
            solved_with: None,
            document: page.document,
            top_level_site: page.top_level_site,
            is_of_frame,
            began: Instant::now(),
            visit: Some(visit),
            solver,
            replay: Replay::default(),
            told_room: SEEN,
            sockets: Sockets::default(),
            streams: Streams::default(),
            keeps: VecDeque::new(),
            heads: BTreeMap::new(),
            opaque_bodies: OpaqueBodies::default(),
            stream: page.stream,
            acts: VecDeque::new(),
            acts_size: 0,
            pressed: None,
            menu: None,
            pinged: None,
            opened: None,
            kept_by: None,
            goes_itself: false,
            is_left_so: false,
            hides: None,
            reels: films::Reels::default(),
            frames: VecDeque::new(),
            drawn: Vec::new(),
            asked: BTreeMap::new(),
            namers: BTreeMap::new(),
            fates: BTreeMap::new(),
            is_told: false,
            is_anew: page.is_anew,
            is_for_own_site: page.is_for_own_site,
            opener_policy: page.opener_policy,
            reached: page.reached,
            is_solved: page.is_solved,
            told: 0,
            heard_of: BTreeSet::new(),
            proposed: 0,
            written: 0,
            full: None,
            is_frozen: false,
            workers: worker_replay::Asks::default(),
            is_own: false,
            is_service: false,
            events: BTreeMap::new(),
            roots: BTreeMap::from([(DOCUMENT, shown)]),
            inner: BTreeMap::new(),
            stands: left::Stands::default(),
            among: BTreeMap::new(),
            dropped: Vec::new(),
            goes: BTreeMap::new(),
            coming: BTreeMap::new(),
            went: Vec::new(),
            far: BTreeMap::new(),
        };
        self.pages.insert(id, new);
        Ok(id)
    }

    /// The page opens a window: whether an act of the person is behind that, which is so for one (Chrome's PopupBlocker and
    /// UserActivationState::ConsumeIfActive).
    pub fn opens_window(&mut self, (page, document): Root) -> bool {
        let may = self
            .flags((page, document))
            .is_some_and(Flags::may_open_free);
        let page = self.pages.get_mut(&page);
        let Some(page) = page.filter(|_| self.has_tabs && may) else {
            return false;
        };
        if self.opens_freely {
            return true;
        }
        let pressed = page.pressed;
        let is_new = pressed.is_some_and(|at| at.elapsed() < ACTIVE) && page.opened != pressed;
        if is_new {
            page.opened = pressed;
        }
        is_new
    }

    /// Whether the person did something in the page since it had them keep a file, or it had not yet: it has from now on.
    pub fn may_keep(&mut self, page: PageId) -> bool {
        let Some(page) = self.pages.get_mut(&page) else {
            return false;
        };
        let is_new = page.kept_by != Some(page.pressed);
        page.kept_by = Some(page.pressed);
        is_new
    }

    /// The files that came for frames since this was asked last.
    pub fn kept(&mut self) -> Vec<(PageId, Response)> {
        std::mem::take(&mut self.kept)
    }

    /// The pieces of files that pages had since then.
    pub fn saved(&mut self) -> Vec<(Root, Saved)> {
        std::mem::take(&mut self.saved)
    }

    /// HTML §6.4.1 "transient activation" by what the person did here, whatever the page says of it.
    /// When the person did in the page what it is active by.
    pub fn active_since(&self, page: PageId) -> Option<Instant> {
        let pressed = self.pages.get(&page).and_then(|page| page.pressed);
        pressed.filter(|at| at.elapsed() < ACTIVE)
    }

    /// The page asked for another in its place.
    pub fn asks_to_go(&mut self, page: PageId) {
        if let Some(page) = self.pages.get_mut(&page) {
            let is_persons = |pressed: Instant| pressed.elapsed() < ACTIVE;
            page.goes_itself = !page.pressed.is_some_and(is_persons);
        }
    }

    /// The person left the document of a tab: what it did later never came to be. Its page is solved on. `is_its`: whether the page asked for that.
    /// Whether nobody has any document of the page any more.
    pub fn leave(&mut self, (id, document): Root, is_its: bool) -> bool {
        if let Some(page) = self.pages.get_mut(&id) {
            page.is_left_so = is_its && page.goes_itself;
            self.retires((id, document));
            self.lets_gone();
        }
        self.pages.get(&id).is_none_or(|page| page.roots.is_empty())
    }

    /// The window has no use for a page of the browser's own.
    pub fn leaves_own(&mut self, page: PageId) {
        let tab = self.tab_of((page, DOCUMENT));
        self.leave((page, DOCUMENT), false);
        if let Some(tab) = tab {
            self.closes(tab);
        }
    }

    /// Nobody has any document of the page before them.
    fn ends(&mut self, id: PageId) {
        let page = self.pages.get_mut(&id).expect("it has a document");
        page.visit.iter_mut().for_each(Worker::end);
        self.ends_acts(id);
        self.shows_none(id);
    }

    /// The last document of the page is left. What of it had not come to be does not any more.
    fn hides(&mut self, root: Root) {
        let tab = self.tab_of(root);
        let site = self.site(root).expect("a page with a document");
        self.ends_acts(root.0);
        if !self.tells(root.0, root.1, Input::Retires) {
            return self.ends(root.0);
        }
        self.shows_none(root.0);
        let page = self.pages.get_mut(&root.0).expect("it was just told");
        page.hides = Some(Hides {
            until: Instant::now() + page_leave::HELD,
            tab,
            site,
        });
    }

    fn ends_acts(&mut self, id: PageId) {
        let page = self.pages.get_mut(&id).expect("it has a document");
        page.acts.clear();
        page.acts_size = 0;
        page.frames.clear();
    }

    /// Where the page was whose last document hears that it goes, or has.
    pub fn hidden(&self, id: PageId) -> Option<&Hides> {
        self.pages.get(&id)?.hides.as_ref()
    }

    /// Whether a document hears yet that it goes: any, or that of this page.
    pub fn is_hiding(&self, id: Option<PageId>) -> bool {
        let mut pages = self
            .pages
            .iter()
            .filter(|(of, _)| id.is_none_or(|id| **of == id));
        pages.any(|(_, page)| page.hides.is_some() && page.is_heard())
    }

    /// Ends the visits that were left and have heard it, or had their time: those of these pages.
    pub fn ends_hidden(&mut self, now: Instant) -> Vec<PageId> {
        let mut ended = Vec::new();
        for (id, page) in &mut self.pages {
            let is_over =
                |of: &Hides| of.until <= now || page.visit.as_ref().is_none_or(Worker::has_taken);
            if page.is_heard() && page.hides.as_ref().is_some_and(is_over) {
                page.visit.iter_mut().for_each(Worker::end);
                ended.push(*id);
            }
        }
        ended
    }

    /// No renderer shows the documents of the page any more.
    fn shows_none(&mut self, id: PageId) {
        let page = self.pages.get_mut(&id).expect("it has a document");
        for (document, of) in std::mem::take(&mut page.roots) {
            self.lost.push((id, document));
            page.stands.leaves(document, Instant::now());
            page.dropped.extend(of.stream);
            let container = of.around.map(|around| around.page);
            self.windows.is_near((id, of.window), container);
        }
        self.windows.forgets(id);
        self.loses_films(id);
    }

    /// The frame or the tab shows this document no more. Its page ends with the last.
    fn retires(&mut self, (id, document): Root) {
        let Some(page) = self.pages.get_mut(&id) else {
            return;
        };
        if page.roots.keys().eq([&document]) {
            return self.hides((id, document));
        }
        let Some(of) = page.roots.remove(&document) else {
            return;
        };
        self.lost.push((id, document));
        if of.stream.is_some() {
            page.dropped.extend(of.stream);
            page.visit.iter_mut().for_each(|visit| visit.open -= 1);
        }
        let inner = std::mem::take(&mut page.acts).into_iter();
        let (gone, stay) = inner.partition(|(_, by, ..)| page.outer_of(*by) == document);
        let gone: VecDeque<_> = gone;
        page.acts = stay;
        page.acts_size -= gone.iter().map(|(_, _, did, _)| size(did)).sum::<usize>();
        for (_, _, did, _) in gone {
            if let Did::Posts { post } = did {
                self.windows.refuses(id, &post);
            }
        }
        self.tells(id, document, Input::Retires);
        let container = of.around.map(|around| around.page);
        self.windows.is_near((id, of.window), container);
    }

    /// The documents whose windows are gone go too, with those in their frames.
    fn lets_gone(&mut self) {
        while let Some((page, window)) = self.windows.next_gone() {
            if let Some(document) = self.root_at(page, window) {
                self.retires((page, document));
            }
        }
    }

    fn root_at(&self, page: PageId, window: Navigable) -> Option<Document> {
        let mut roots = self.pages.get(&page)?.roots.iter();
        roots
            .find(|(_, of)| of.window == window)
            .map(|(document, _)| *document)
    }

    /// The first thing that a visit did whose moment has come, or else when the next one's does.
    pub fn next_act(&mut self, now: Instant) -> Result<Act, Option<Instant>> {
        let all = self.pages.iter_mut().filter_map(|(id, page)| {
            let at = page.acts.front()?.0;
            Some((page.moment(at), *id, page))
        });
        let Some((at, id, page)) = all.min_by_key(|(at, ..)| *at) else {
            return Err(None);
        };
        if at > now {
            return Err(Some(at));
        }
        let (_, of, did, document) = page.acts.pop_front().expect("it has a first");
        page.acts_size -= size(&did);
        Ok(Act {
            page: id,
            of,
            did,
            document,
        })
    }

    /// The documents that a frame showed when this was asked last, and shows no more.
    pub fn lost(&mut self) -> Vec<Root> {
        self.sweeps_picker();
        std::mem::take(&mut self.lost)
    }

    /// The picture that a document has now, where the window did not get it yet, or else when the next one is due.
    pub fn next_picture(&mut self, now: Instant) -> Result<Picture, Option<Instant>> {
        let pages: Vec<PageId> = self.pages.keys().copied().collect();
        let picture = pages.into_iter().find_map(|id| self.picture_of(id, now));
        let Some(picture) = picture else {
            let pages = self.pages.values();
            let next = pages.filter_map(|page| Some(page.moment(page.frames.front()?.1.at)));
            let next = next.min();
            return self
                .next_film(now)
                .map_err(|film| film.into_iter().chain(next).min());
        };
        if let Some((container, Whose::Window { window })) = picture.within {
            // A turn over a document that has no use for any is for the page around it at once.
            let frame = &picture.frame;
            let is_held = !frame.holds.is_empty()
                || !frame.scrollers.is_empty()
                || frame.across + frame.down > 0;
            let shown = self.shown(picture.of).expect("it is in a frame");
            if std::mem::replace(&mut shown.is_held, is_held) != is_held {
                self.has(container, Input::Holds { window, is_held });
            }
        }
        Ok(picture)
    }

    fn picture_of(&mut self, id: PageId, now: Instant) -> Option<Picture> {
        let picker = self.picker.as_ref().filter(|own| own.is_of(id));
        let picker = picker.and_then(|own| Some((own.document()?, own.root())));
        while let page = self.pages.get_mut(&id)?
            && page.moment(page.frames.front()?.1.at) <= now
        {
            let (document, frame) = page.frames.pop_front().expect("just seen");
            let mut others = page.frames.iter();
            // Those before the last of a document are not seen any more, nor are those of one that is gone.
            if others.any(|(of, new)| *of == document && page.moment(new.at) <= now) {
                continue;
            }
            let memory = page.visit.as_ref().map(|of| of.renderer.memory().clone());
            let field = picker.filter(|(picker, _)| *picker == document);
            let field = field.map(|(_, field)| field);
            let within = match page.roots.get(&document) {
                None if field.is_none() => continue,
                None => None,
                Some(shown) => match &shown.around {
                    None => None,
                    Some(around) => {
                        let window = self.windows.number(around.page, (id, shown.window));
                        // Its container may be gone by now.
                        let Some(window) = window else {
                            continue;
                        };
                        Some((around.page, Whose::Window { window }))
                    }
                },
            };
            let of = (id, document);
            if let Some((memory, top)) = memory.zip(self.top_of(field.unwrap_or(of))) {
                return Some(Picture {
                    of,
                    top,
                    within,
                    is_picker: field.is_some(),
                    memory,
                    frame: frame.into(),
                });
            }
        }
        None
    }

    /// The window shows this of a page, whose renderer may be gone by now.
    pub fn sees(&mut self, sees: &Sees) {
        let (page, document) = sees.of;
        let Some(page) = self.pages.get_mut(&page) else {
            return self.sees_film(sees);
        };
        let wants = sees.wants();
        if let Some(shown) = page.roots.get_mut(&document) {
            shown.axes = Axes::of(wants.map.as_ref());
        }
        if let Some(visit) = &mut page.visit {
            visit.renderer.say(&ToRenderer::Shown {
                document,
                frame: sees.frame,
                wants,
            });
        }
    }

    /// The window wants to know which frame has the document as it is now: `is_drawn` says it, under this number.
    pub fn draws(&mut self, (page, document): Root, number: u32) {
        self.tells(page, document, Input::Draws { number });
    }

    /// What was asked by `draws` and is answered since this was asked last.
    pub fn is_drawn(&mut self) -> Vec<(Root, u32, u32)> {
        let mut all = Vec::new();
        for (id, page) in &mut self.pages {
            let own = page.drawn.drain(..);
            all.extend(own.map(|(of, number, frame)| ((*id, of), number, frame)));
        }
        all
    }

    /// The person does this to the document of a tab, now. Whether there is a visit that takes it.
    pub fn person(&mut self, root: Root, input: Input) -> bool {
        match self.keeps_behind(root, &input) {
            Some(()) => self.pages.contains_key(&root.0),
            None => self.gives_person(root, input),
        }
    }

    fn gives_person(&mut self, (id, document): Root, mut input: Input) -> bool {
        if let Input::Pointer { pointer } = &input {
            self.last_pointer = Some((pointer.clone(), pointer.buttons));
            if self.drags_on((id, document), pointer) {
                return true;
            }
        }
        if let Input::Pointer { pointer } = &mut input {
            self.acts_at += 1;
            pointer.number = self.acts_at;
        }
        if let Input::Pointer { pointer } = &input
            && let Some(is_taken) = self.holds((id, document), pointer)
        {
            return is_taken;
        }
        let own = self.shown_with(id, document).map(|of| of.window);
        self.person_at(id, (own.unwrap_or(Navigable::OWN), document), input)
    }

    /// Which page has the document that has the focus in the tab of this one, and in which window.
    fn focused(&self, (id, document): Root) -> (PageId, Navigable) {
        let own = self.shown_with(id, document).map(|of| of.window);
        let own = own.unwrap_or(Navigable::OWN);
        let tab = self.windows.tab_of(id, own);
        let focused = tab.and_then(|tab| self.windows.focused(tab));
        focused.unwrap_or((id, own))
    }

    /// Whether the person asked for the menu by the last thing that they did in this page, and just now: with the key for it or by the pointer. One
    /// menu comes of that. How long ago it was.
    pub fn takes_menu(&mut self, page: PageId, is_by_key: bool) -> Option<Duration> {
        let page = self.pages.get_mut(&page)?;
        let is_asked = page.menu.take() == Some(is_by_key);
        let since = page.pressed.filter(|_| is_asked)?.elapsed();
        (since < ACTIVE).then_some(since)
    }

    /// They chose this in the menu for a document, which is an act of theirs in it as a key is.
    pub fn chooses(&mut self, (page, document): Root, choice: Choice) {
        if let Some(page) = self.pages.get_mut(&page) {
            page.pressed = Some(Instant::now());
        }
        self.tells(page, document, Input::Menu { choice });
    }

    /// They look for a text in the documents of a tab: the roots that were asked, in the order of their windows.
    pub fn finds(&mut self, tab: WindowId, number: u32, text: &str) -> Vec<Root> {
        let all = self.windows.roots(tab).into_iter();
        let all = all.filter_map(|(page, window)| Some((page, self.root_at(page, window)?)));
        let mut all: Vec<Root> = all.collect();
        let input = Input::Finds {
            number,
            text: Str::cut(text),
        };
        all.retain(|(page, document)| self.tells(*page, *document, input.clone()));
        all
    }

    pub fn finds_next(&mut self, next: ToNext) -> bool {
        let ToNext {
            root: (page, document),
            number,
            is_on,
            is_anew,
            wraps,
        } = next;
        let input = Input::FindsNext {
            number,
            is_on,
            is_anew,
            wraps,
        };
        self.tells(page, document, input)
    }

    pub fn ends_find(&mut self, (page, document): Root, selects: bool) {
        self.tells(page, document, Input::EndsFind { selects });
    }

    /// The document that this one is seen in a window with: its own, or that around it.
    pub fn outer(&self, (page, document): Root) -> Option<Root> {
        let of = self.pages.get(&page)?;
        Some((page, of.outer_of(document)))
    }

    /// The person pastes into what has their keys.
    pub fn pastes(&mut self, to: Hearer, clip: &Clip) {
        self.does(to.page, |renderer, at| {
            renderer.pastes(DOCUMENT, at, None, clip)
        });
    }

    /// Whether this document has the keys that what `hearer` names hears.
    pub fn is_hearer(&self, hearer: Hearer, (page, document): Root) -> bool {
        let root = hearer.at.ok().and_then(|window| self.root_at(page, window));
        // Of the documents that one renderer has it knows itself which has the focus.
        let outer = self.pages.get(&page).map(|of| of.outer_of(document));
        hearer.page == page && root.is_none_or(|root| Some(root) == outer)
    }

    /// What is on the clipboard, for the document's read of this number, or nothing where it may not have it.
    pub fn has_clipboard(&mut self, (page, document): Root, number: u32, clip: Option<&Clip>) {
        match clip {
            Some(clip) => {
                self.does_in((page, document), |renderer, document, at| {
                    renderer.pastes(document, at, Some(number), clip);
                });
            }
            None => _ = self.tells(page, document, Input::ReadsNothing { number }),
        }
    }

    /// The person allows the site of each tab of `tabs` this from now on.
    pub fn permits(&mut self, tabs: &[WindowId], now: Permits) {
        let of = self.pages.iter();
        let all = of.flat_map(|(of, page)| page.roots.keys().map(|root| (*of, *root)));
        let its = |root: &Root| self.tab_of(*root).is_some_and(|tab| tabs.contains(&tab));
        for (page, document) in all.filter(its).collect::<Vec<_>>() {
            self.tells(page, document, Input::Permits { now });
        }
    }

    /// What has the keys in the tab of this document, where the document has them.
    pub fn hearer(&self, tab: Root) -> Hearer {
        let (page, at) = match self.picker_with_keys(tab) {
            Some((page, picker)) => (page, Err(picker)),
            None => {
                let (page, window) = self.focused(tab);
                (page, Ok(window))
            }
        };
        Hearer { tab, page, at }
    }

    /// Until when the key that the person presses next waits, as the last one may be the browser's: until its page has said so or is through with
    /// it, and no longer than what it would lead to may come.
    pub fn next_key(&self, now: Instant) -> Option<Instant> {
        if let Some(until) = self.next_key_behind(now) {
            return Some(until);
        }
        let last = self.keys.back()?;
        let until = last.pressed + ACTIVE;
        let visit = self.pages.get(&last.page).map(|page| &page.visit);
        (until > now && visit.is_some_and(Option::is_some)).then_some(until)
    }

    /// Something else has the keys now: what a page says of those that it was given before does nothing any more.
    pub fn forgets_keys(&mut self) {
        self.keys.clear();
    }

    /// A key of the person's in the tab of this document goes to the one that has the focus. `or`: what the browser does by it where no page has a use
    /// for it, which is to be done at once where there is no page to ask.
    pub fn key(&mut self, root: Root, mut key: OfKey, or: Option<Command>) -> Option<Command> {
        self.acts_at += 1;
        let act = self.acts_at;
        key.act = act;
        let input = Input::Key { key };
        let Hearer { page, at, .. } = self.hearer(root);
        let is_taken = match at {
            Err(picker) => self.tells(page, picker, input),
            Ok(window) => self.person_at(page, (window, DOCUMENT), input),
        };
        if !is_taken {
            return or;
        }
        if self.keys.len() == KEYS {
            self.keys.pop_front();
        }
        self.keys.extend(or.map(|command| GivenKey {
            page,
            act,
            command,
            pressed: Instant::now(),
            clipboard: match command {
                Command::Paste => clipboard::stamp(Selection::Clipboard),
                _ => Stamp::default(),
            },
        }));
        None
    }

    /// What an input method does goes the same way, for the text alone: the key that it is of comes by itself.
    pub fn has_method_do(&mut self, root: Root, input: Input) {
        let Hearer { page, at, .. } = self.hearer(root);
        match at {
            Err(picker) => _ = self.tells(page, picker, input),
            Ok(window) => _ = self.person_at(page, (window, DOCUMENT), input),
        }
    }

    /// The page leaves the key of this number. What the browser does by it, and what the clipboard had when it was pressed, where the page was
    /// given that one and what has the keys was the same all the time: see `forgets_keys`. A page that says so later than the act is the
    /// person's is not heard. Those before it are held back.
    pub fn leaves_key(&mut self, page: PageId, act: u32) -> Option<(Command, Stamp)> {
        let is_it = |of: &&GivenKey| (of.page, of.act) == (page, act);
        let found = self.keys.iter().find(is_it);
        let found = found.filter(|of| of.pressed.elapsed() < ACTIVE);
        let found = found.map(|of| (of.command, of.clipboard));
        self.had_key(page, act);
        found
    }

    /// A page is through with the key of this number, and with those before it.
    pub fn had_key(&mut self, page: PageId, act: u32) {
        self.keys.retain(|of| of.page != page || of.act > act);
    }

    /// The document of a tab has such a window from now on, and what is in its frames is seen where that is.
    pub fn window(&mut self, root: Root, window: Window) {
        let of_tab = (window.is_hidden, window.is_full);
        let tab = self.tab_of(root);
        self.tells(
            root.0,
            root.1,
            Input::Window {
                window: window.clone(),
            },
        );
        if let Some(shown) = self.shown(root) {
            shown.sizes = window;
        }
        let mut others = Vec::new();
        for (of, page) in &mut self.pages {
            for (document, shown) in &mut page.roots {
                let sizes = &mut shown.sizes;
                let is_other = (sizes.is_hidden, sizes.is_full) != of_tab;
                if is_other && self.windows.tab_of(*of, shown.window) == tab {
                    (sizes.is_hidden, sizes.is_full) = of_tab;
                    others.push((*of, *document, shown.sizes.clone()));
                }
            }
        }
        for (of, document, window) in others {
            self.tells(of, document, Input::Window { window });
        }
    }

    /// As `person`, to a document of the page in the window that has it.
    fn person_at(&mut self, id: PageId, (window, of): (Navigable, Document), input: Input) -> bool {
        let is_press = match &input {
            Input::Pointer { pointer } => matches!(pointer.act, OfPointer::Press { .. }),
            Input::Key { .. } => true,
            _ => false,
        };
        let way = self.windows.around(id, window).into_iter().chain([id]);
        let way = way.filter(|_| is_press);
        let tab = self.windows.keyed(id, window).filter(|_| is_act(&input));
        self.touched.extend(tab.map(|(tab, _)| tab));
        for of in way.collect::<BTreeSet<_>>() {
            if let Some(page) = self.pages.get_mut(&of) {
                page.pressed = Some(Instant::now());
                // A key that is let go asks for nothing, and takes nothing back.
                if !matches!(&input, Input::Key { key } if !key.is_down) {
                    page.menu = asks_menu(&input).filter(|_| of == id);
                }
            }
            if of != id {
                self.has(of, Input::Touches);
            }
        }
        if let Input::Pointer { pointer } = &input {
            if self.hand.len() == Passing::MOST {
                self.hand.pop_front();
            }
            if let OfPointer::Wheel { by, .. } = pointer.act {
                self.is_turned((id, of), by);
            }
            self.hand.push_back(Passing {
                root: (id, of),
                pointer: pointer.clone(),
                to: BTreeSet::new(),
            });
        }
        let is_taken = self.tells(id, of, input);
        if is_taken {
            self.pings(id, of);
        }
        is_taken
    }

    /// The page, which is one of the browser's own, holds this from now on. Whether it is there.
    pub fn fill(&mut self, id: PageId, content: &Content) -> bool {
        debug_assert!(self.pages.get(&id).is_none_or(|page| page.is_own));
        self.does(id, |renderer, at| renderer.fill(DOCUMENT, at, content))
    }

    /// Says an input, with the milliseconds since the page began.
    fn does(&mut self, id: PageId, says: impl FnOnce(&mut Renderer, u32)) -> bool {
        let acted = self.acted.unwrap_or_else(Instant::now);
        let Some(page) = self.pages.get_mut(&id) else {
            return false;
        };
        let at = page.at(acted);
        let visit = page.visit.as_mut();
        let visit = visit.filter(|visit| visit.state != State::Ends);
        let is_taken = visit.is_some();
        if let Some(visit) = visit {
            visit.inputs += 1;
            says(&mut visit.renderer, at);
            if let State::Rests(_) = visit.state {
                visit.state = State::Rests(Waits::Paths);
            }
        }
        is_taken
    }

    /// Says to the page's own solver what its visit hears of other renderers, as `does` says that: with its moment on the clock of the visit.
    fn tells_solver(&mut self, id: PageId, says: impl FnOnce(&mut Renderer, u32)) {
        let Some(page) = self.pages.get_mut(&id) else {
            return;
        };
        let at = page.at(Instant::now());
        if let Some(solver) = page.solver.as_mut().filter(|of| of.state != State::Ends) {
            solver.inputs += 1;
            says(&mut solver.renderer, at);
            solver.goes_on();
            // It may have had nothing left before.
            if let State::Rests(_) = solver.state {
                solver.state = State::Rests(Waits::Paths);
            }
        }
    }

    /// Whether the solver of a page keeps one more message of this weight. Its paths are those of a visit that heard no more behind the last one.
    fn may_tell_solver(&mut self, id: PageId, weight: u32) -> bool {
        let Some(page) = self.pages.get_mut(&id).filter(|page| page.solver.is_some()) else {
            return false;
        };
        let was = page.told;
        page.told = was.saturating_add(weight.into());
        if was <= TOLD && page.told > TOLD {
            eprintln!(
                "[host] @SOLVERMISSES {}",
                json_object!("url": page.document.url(), "what": "the messages of its visit from here on")
            );
        }
        page.told <= TOLD
    }

    /// How much was done to the page's visit so far.
    pub fn inputs(&self, id: PageId) -> u32 {
        let visit = self.pages.get(&id).and_then(|page| page.visit.as_ref());
        visit.map_or(0, |visit| visit.inputs)
    }

    /// Whether the zone has heard all that the first so many of what was done to the page led to, whatever was done to it since. So it is where it
    /// has no visit any more.
    pub fn is_through(&self, id: PageId, inputs: u32) -> bool {
        let Some(page) = self.pages.get(&id) else {
            return true;
        };
        let went = |acts: &VecDeque<_>| {
            let mut all = acts.iter();
            all.any(|(_, _, did, _): &(u32, Document, Did, DocumentRecord)| {
                matches!(did, Did::Entry { .. } | Did::LeavesKey { .. })
            })
        };
        let is_so = |visit: &Worker| visit.settled.has(inputs);
        page.visit.as_ref().is_none_or(is_so) && !went(&page.acts)
    }

    /// Whether the page has rested behind all that was done to it.
    pub fn has_taken(&self, id: PageId) -> bool {
        let page = self.pages.get(&id);
        let visit = page.and_then(|page| page.visit.as_ref());
        visit.is_some_and(Worker::has_taken)
    }

    /// Whose renderer is this peer of the pump.
    pub fn who(&self, peer: u64) -> Option<Who> {
        let is_its = |of: &Option<Worker>| of.as_ref().is_some_and(|of| of.renderer.id() == peer);
        self.pages.iter().find_map(|(id, page)| {
            let is_visits = is_its(&page.visit);
            (is_visits || is_its(&page.solver)).then_some(Who {
                page: *id,
                is_visits,
            })
        })
    }

    pub fn document(&self, who: Who) -> &DocumentRecord {
        &self.pages[&who.page].document
    }

    /// The site of the tab that its document came in.
    pub fn top_level_site(&self, who: Who) -> &Site {
        &self.pages[&who.page].top_level_site
    }

    /// Takes what came of one of a page's renderers, which is gone once it ended, and the page with the last.
    pub fn hear(&mut self, who: Who, event: PeerEvent, zone: &mut Zone<'_>) -> Heard {
        let page = self.pages.get_mut(&who.page).expect("a page that is open");
        let worker = page.worker(who.is_visits);
        let worker = worker.as_mut().expect("a renderer that did not end");
        let events = worker.renderer.hear(event);
        self.takes(who, events, zone)
    }

    /// Takes the rest of what came at once, unless its renderer is gone by now.
    pub fn goes_on(&mut self, who: Who, rest: Vec<Event>, zone: &mut Zone<'_>) -> Heard {
        let page = self.pages.get_mut(&who.page);
        match page.is_some_and(|page| page.worker(who.is_visits).is_some()) {
            true => self.takes(who, rest, zone),
            false => Heard::default(),
        }
    }

    fn takes(&mut self, who: Who, events: Vec<Event>, zone: &mut Zone<'_>) -> Heard {
        let mut heard = Heard::default();
        let page = self.pages.get_mut(&who.page).expect("a page that is open");
        let worker = page.worker(who.is_visits);
        let worker = worker.as_mut().expect("a renderer that did not end");
        // What a visit says that the person has left did not come to be, nor does what a renderer says behind that for which it is ended.
        let is_left = worker.state == State::Ends;
        let is_hidden = who.is_visits && page.hides.is_some();
        let mut events = events.into_iter();
        while let Some(mut event) = events.next() {
            if is_hidden && !is_heard_of_hidden(&event) {
                continue;
            }
            if let Event::Asked(asked) = &mut event
                && is_hidden
            {
                // Chromium's ImageLoader, whose requests outlive a document that asks for them as it goes: what pages count their visits by.
                asked.keepalive |= matches!(
                    asked.destination,
                    Destination::Image | Destination::ImageSet
                );
            }
            // Behind what broke it, nothing that it says is done.
            let is_heard = !is_left && heard.gone.is_none();
            if let Event::Asked(asked) = &mut event
                && is_heard
                && who.is_visits
                && let Some(frame) = asked.frame.clone()
            {
                let Some(among) = self.among(who.page, frame.window) else {
                    self.stays(who.page, asked);
                    continue;
                };
                if !self.comes_again(who.page, asked) {
                    self.stays(who.page, asked);
                    continue;
                }
                if let Some(far) = self.stands_at(who.page, asked) {
                    self.moves(who.page, far, asked);
                    continue;
                }
                let page = self.pages.get_mut(&who.page).expect("just seen");
                page.among.insert(asked.request, among);
            }
            if is_heard || matches!(event, Event::Ended(_)) {
                let page = self.pages.get_mut(&who.page).expect("just seen");
                let why = page.takes(who, event, zone, &mut heard);
                heard.gone = heard.gone.or(why.map(|why| Gone {
                    is_visits: who.is_visits,
                    is_framed: who.is_visits && page.is_framed(),
                    why,
                }));
                for (of, change) in std::mem::take(&mut heard.windows) {
                    self.windows_are((who.page, of), change, &mut heard);
                }
                let page = self.pages.get(&who.page).expect("just seen");
                let may = |document| {
                    let visit = page.visit.as_ref();
                    let record = visit.map(|visit| visit.record(document, &page.document));
                    record.is_some_and(|record| record.sandbox.may_download())
                };
                let saved = std::mem::take(&mut heard.saved).into_iter();
                let saved = saved.filter(|(document, _)| may(*document));
                let saved = saved.map(|(document, file)| ((who.page, document), file));
                self.saved.extend(saved);
            }
            if !heard.opened.is_empty() {
                heard.rest = events.collect();
                break;
            }
        }
        let page = self.pages.get_mut(&who.page).expect("just seen");
        let solver = page.solver.as_ref();
        let is_all = |solver: &Worker| self.most.is_some_and(|most| solver.done >= most);
        let is_done = solver.is_some_and(|solver| solver.is_done() || is_all(solver));
        let done = solver.map(|solver| solver.done);
        heard.done = done.filter(|_| is_done && !page.is_told);
        let is_ended = solver.is_none_or(|solver| solver.state == State::Ends);
        page.is_told = is_done || is_ended && page.is_told;
        page.lets_go(zone);
        let is_over = page.visit.as_ref().is_none_or(|of| of.state == State::Ends);
        let is_gone = page.visit.is_none() && page.solver.is_none();
        if is_over {
            // One that ended before it was loaded is loaded for who waits for that.
            let around = page.roots.values().filter_map(|of| of.around.as_ref());
            let loads = Vec::from_iter(around.map(|around| (around.page, around.request)));
            self.shows_none(who.page);
            for (page, request) in loads {
                self.frame_loads(page, request);
            }
        }
        if is_gone {
            self.drag_loses(who.page);
            self.pages.remove(&who.page);
        }
        for root in std::mem::take(&mut heard.left) {
            self.retires(root);
        }
        for post in std::mem::take(&mut heard.unposted) {
            self.windows.refuses(who.page, &post);
        }
        for number in std::mem::take(&mut heard.unasked) {
            self.answers(who.page, number, None);
        }
        self.lets_gone();
        for (root, size) in std::mem::take(&mut heard.sized) {
            self.sizes(root, size);
        }
        heard
    }

    /// The document of a page says this of a window.
    fn windows_are(&mut self, by: Root, change: Change, heard: &mut Heard) {
        let page = self.pages.get_mut(&by.0).expect("it speaks");
        match &change {
            Change::Enters { window, .. } => page.stands.enters(*window, by.1),
            Change::Leaves { window } => page.stands.removed(*window, by.1, Instant::now()),
            Change::Local { window } => page.stands.comes(*window, by.1, None, Instant::now()),
            _ => {}
        }
        match change {
            Change::Opens {
                window,
                opener,
                name,
                popup,
            } => {
                let page = self.pages.get(&by.0).expect("it speaks");
                let visit = page.visit.as_ref().expect("the visit alone says it");
                heard.opened.push(Opened {
                    by,
                    document: visit.record(by.1, &page.document).clone(),
                    window,
                    opener: opener.unwrap_or(Navigable::OWN),
                    name,
                    popup,
                });
            }
            change => {
                if let Some((window, place)) = self.windows.changes(by.0, change) {
                    self.stood(by.0, window, &place);
                }
            }
        }
    }

    /// The tab that the document closes by its window, if it may: HTML §7.2.2.1 `close()`.
    pub fn closes_tab(&self, by: Root, window: Navigable, wall: &Wall<'_>) -> Option<WindowId> {
        match self.may_lead(by, (window, false), wall)? {
            windows::Leads::Tab(tab) => Some(tab),
            windows::Leads::Frame(..) => None,
        }
    }

    /// What is around this window of a frame of the page, or none where it is no such one.
    fn among(&self, page: PageId, window: Navigable) -> Option<Among> {
        let place = self.windows.frame(page, window)?;
        let origin = |page: &PageId| Some(self.pages.get(page)?.document.origin().clone());
        let around = self.windows.around(page, window);
        let root = self.windows.root_around(page, window);
        let root = root.and_then(|root| self.root_at(page, root));
        Some(Among {
            place,
            origins: around.iter().filter_map(origin).collect(),
            root: root.unwrap_or(DOCUMENT),
        })
    }

    /// A renderer asked for the document of a window that is no frame of its page, or is none any more: whatever stands in it stays.
    fn stays(&mut self, page: PageId, asked: &Asked) {
        let page = self.pages.get_mut(&page).expect("it asks");
        page.visit.as_mut().expect("it asks").open += 1;
        page.replay.passes(asked.at);
        let place = page.replay.makes(asked.clone());
        let answer = requests::stays(asked, None);
        page.replay.answered(place, answer.clone(), 0, None);
        page.answers(true, asked, answer, 0);
    }

    /// The document that the frame of this request shows, where another renderer has it and the address is a fragment of its own: §7.4.2.2
    /// "navigate" has it stay then.
    fn stands_at(&self, page: PageId, asked: &Asked) -> Option<Root> {
        let of = asked.frame.as_ref()?;
        let is_moved = of.goes == 0 && asked.method == "GET" && asked.cache == Cache::Default;
        let (shown, window) = self.windows.shows_document(page, of.window)?;
        let far = (shown, self.root_at(shown, window)?);
        (is_moved && is_fragment(self.address(far)?, &asked.address)).then_some(far)
    }

    /// Where the document stands, by the zone's record of it.
    fn address(&self, (page, document): Root) -> Option<&str> {
        let page = self.pages.get(&page)?;
        let visit = page.visit.as_ref()?;
        Some(visit.record(document, &page.document).url())
    }

    /// The document of a frame goes to a fragment of itself, as its container asked.
    fn moves(&mut self, container: PageId, far: Root, asked: &Asked) {
        let page = self.pages.get_mut(&container).expect("it asks");
        let visit = page.visit.as_mut().expect("it asks");
        visit.open += 1;
        page.replay.passes(asked.at);
        let place = page.replay.makes(asked.clone());
        let is_its = |of: &mut Far| matches!(of, Far::Is(root, _) if *root == far);
        page.far.retain(|_, of| !is_its(of));
        page.far.insert(asked.request, Far::Moves(far));
        page.replay.answered(place, Answer::Elsewhere, 0, None);
        page.answers(true, asked, Answer::Elsewhere, 0);
        let around = self.shown(far).and_then(|of| of.around.as_mut());
        if let Some(around) = around {
            around.request = asked.request;
        }
        let of = asked.frame.as_ref().expect("it is for a frame");
        self.goes_to_fragment(far, &asked.address, of.replaces);
    }

    fn shown(&mut self, (page, document): Root) -> Option<&mut Shown> {
        self.pages.get_mut(&page)?.roots.get_mut(&document)
    }

    fn goes_to_fragment(&mut self, (page, document): Root, address: &str, replaces: bool) {
        // One that no message holds leads nowhere.
        let Some(address) = Str::new(address) else {
            return;
        };
        self.tells(page, document, Input::Moves { address, replaces });
    }

    /// The document that this request of a page's visit led to in another renderer is loaded, or there is none. It is said once, behind
    /// what the document did to its windows before.
    pub fn frame_loads(&mut self, page: PageId, request: Request) {
        for change in self.windows.news(page) {
            self.has(page, Input::Windows { change });
        }
        let Some(page) = self.pages.get_mut(&page) else {
            return;
        };
        let Some(Far::Is(_, loads)) = page.far.get_mut(&request) else {
            return;
        };
        if let Some(since) = loads.take() {
            page.far_is_loaded(request, took(since));
        }
    }

    /// The document that a frame shows has a window of this size from now on.
    fn sizes(&mut self, root: Root, (size, zoom, owner): (Size, Zoom, Owner)) {
        let Some(Shown { sizes, .. }) = self.shown(root) else {
            return;
        };
        (sizes.page, sizes.zoom, sizes.owner) = (size, zoom, owner);
        let window = sizes.clone();
        self.tells(root.0, root.1, Input::Window { window });
    }

    /// The page in the group of this tab whose documents are of the origin, if there is one: HTML §8.1.2 "agent clusters".
    fn cluster(&self, tab: WindowId, origin: &Origin) -> Option<PageId> {
        let is_one = |id: &PageId| {
            let page = self.pages.get(id);
            page.is_some_and(|page| page.document.origin() == origin) && self.is_live(*id)
        };
        let found = self.windows.pages(tab).into_iter().find(is_one);
        found.filter(|_| !matches!(origin, Origin::Opaque(_)))
    }

    /// Gives a document for a frame to the renderer that has those of its origin, or to one of its own, where all documents that the frames of
    /// the page show have room for one more. `room`: how many bytes the machine has left. Whether it is there: if not, its container shows
    /// nothing and is told that it is loaded.
    pub fn frame(
        &mut self,
        pump: &Pump,
        framed: Framed,
        mut opens: Opens,
        room: u64,
    ) -> Option<Root> {
        let Framed {
            around, document, ..
        } = framed;
        let (of, request, window) = (around.page, around.request, around.window);
        let sizes = opens.window.clone();
        let is_wanted = |page: &Visited| {
            let is_live = page
                .visit
                .as_ref()
                .is_some_and(|of| of.state != State::Ends);
            is_live && page.far.contains_key(&request)
        };
        if !self.pages.get(&of).is_some_and(is_wanted)
            || self.windows.frame(of, window) != Some(around.place)
        {
            return None;
        }
        self.windows.empties_at(of, window);
        self.lets_gone();
        let place = around.place;
        if let Some(page) = self.cluster(place, document.record.origin()) {
            let shown = Shown {
                around: Some(around),
                is_unstored: document.is_unstored,
                had_unstored: false,
                site: framed.top_level_site,
                window: Navigable::OWN,
                sizes,
                axes: Axes::default(),
                stream: document.stream,
                is_held: true,
                turned: Turned::default(),
                solved: None,
                cookies: opens.cookies.clone(),
            };
            let whole = document.stream.is_none().then_some(document.length);
            let found = (document.record, (&document.body[..], whole));
            let number = self.joins((page, place), shown, found, &opens);
            let is = Far::Is((page, number), Some(Instant::now()));
            let container = self.pages.get_mut(&of).expect("it asked for it");
            container.far.insert(request, is);
            return Some((page, number));
        }
        let has_room = self.has_room(of, room);
        let id = PageId(self.last + 1);
        let within = opens.within.as_mut().expect("what is around it was said");
        if has_room {
            let origin = Str::cut(&frames::shown(document.record.origin()));
            let windows = List::new(self.windows.begins(id, (of, window), origin));
            within.windows = windows.expect("the origins of as many were said");
            let others = List::new(self.windows.news(id));
            opens.others = others.expect("no tabs have so many windows");
        }
        let page = Page {
            document: document.record,
            top_level_site: framed.top_level_site,
            opens,
            from: Some(of),
            body: document.body,
            stream: document.stream,
            length: document.length,
            is_anew: self.pages.get(&around.page).is_some_and(|of| of.is_anew),
            is_for_own_site: document.is_for_own_site,
            is_unstored: document.is_unstored,
            opener_policy: document.opener_policy,
            reached: document.reached,
            is_solved: self.is_solved(of),
        };
        let nothing = page_view::first([0; 2]);
        let place = (place, Some(around));
        let begun = has_room.then(|| self.begins(pump, page, nothing, place, room));
        let begun = begun.and_then(|begun| begun.map_err(|why| crate::refused(&why)).ok());
        let shown = match begun {
            Some(begun) => {
                debug_assert_eq!(begun, id, "its windows are those of another");
                Far::Is((id, DOCUMENT), Some(Instant::now()))
            }
            None => Far::Nothing,
        };
        let container = self.pages.get_mut(&of).expect("just seen");
        container.far.insert(request, shown);
        if begun.is_none() {
            container.far_is_loaded(request, 0);
        }
        begun.map(|page| (page, DOCUMENT))
    }

    /// The document of this window stands beside those of a page, which has their origin. Its number there.
    fn joins(
        &mut self,
        (id, window): (PageId, WindowId),
        mut shown: Shown,
        (record, (body, whole)): (DocumentRecord, (&[u8], Option<u64>)),
        opens: &Opens,
    ) -> Document {
        self.windows.joins(id, window);
        for change in self.windows.news(id) {
            self.has(id, Input::Windows { change });
        }
        let window = self.windows.number_of(id, window);
        shown.window = window.expect("it was told of all windows");
        let page = self.pages.get_mut(&id).expect("a page that is live");
        let at = page.at(Instant::now());
        let visit = page.visit.as_mut().expect("a page that is live");
        let number = visit.joins(shown.window, opens, record.clone());
        visit.reads(number, at, body, whole);
        let solver = page.solver.as_mut().filter(|of| of.state != State::Ends);
        shown.solved = solver.map(|solver| {
            let number = solver.joins(shown.window, &of_no_person(opens), record);
            solver.beside.insert(number, number);
            solver.reads(number, at, body, whole);
            number
        });
        page.roots.insert(number, shown);
        number
    }

    /// The page set a cookie, which the zone's store has now, or refused.
    pub fn writes(&mut self, page: PageId) {
        if let Some(page) = self.pages.get_mut(&page) {
            page.written = page.written.wrapping_add(1);
        }
    }

    /// Tells each document of the visits that sees other cookies than it was told of last. `of`: what the zone's store has for one.
    pub fn tells_cookies(&mut self, mut of: impl FnMut((&DocumentRecord, &Site)) -> Vec<String>) {
        let mut all = Vec::new();
        for (id, page) in &mut self.pages {
            let Some(visit) = page.visit.as_ref().filter(|of| of.state != State::Ends) else {
                continue;
            };
            for (document, shown) in &mut page.roots {
                let own = visit.record(*document, &page.document);
                let found = of((own, &shown.site)).into_iter();
                let found = found
                    .map(Str::new)
                    .collect::<Option<_>>()
                    .and_then(List::new);
                if let Some(found) = found.filter(|found| *found != shown.cookies) {
                    shown.cookies = found.clone();
                    let written = page.written;
                    let all_of = Stores::Cookies {
                        all: found,
                        written,
                    };
                    all.push(((*id, *document), all_of));
                }
            }
        }
        self.tells_stores(all);
    }

    fn tells_stores(&mut self, all: Vec<(Root, Stores)>) {
        for ((page, document), stores) in all {
            let its = match document {
                DOCUMENT => Some(DOCUMENT),
                _ => self.shown((page, document)).and_then(|of| of.solved),
            };
            if let Some(its) = its {
                self.tells_solver(page, |renderer, at| renderer.stores(its, at, &stores));
            }
            self.does(page, |renderer, at| renderer.stores(document, at, &stores));
        }
    }

    /// The page hears of this about what the storage key has, by the key that `of` gives a document and the site of its tab.
    pub fn tells_page(
        &mut self,
        page: PageId,
        stores: Stores,
        mut is_its: impl FnMut(&DocumentRecord, &Site) -> bool,
    ) {
        let Some(of) = self.pages.get(&page) else {
            return;
        };
        let Some(visit) = of.visit.as_ref() else {
            return;
        };
        let mut roots = of.roots.iter();
        let root = roots
            .find(|(document, shown)| is_its(visit.record(**document, &of.document), &shown.site));
        let to = root.map(|(document, _)| ((page, *document), stores));
        self.tells_stores(to.into_iter().collect());
    }

    /// A document of this page, or the person where there is none, did this to what a storage key has, by the key that `of` gives a document and the site of its tab.
    pub fn stored(
        &mut self,
        by: Option<PageId>,
        stores: &Stores,
        mut is_its: impl FnMut(&DocumentRecord, &Site) -> bool,
    ) {
        let mut all = Vec::new();
        for (id, page) in self.pages.iter().filter(|(id, _)| Some(**id) != by) {
            let Some(visit) = page.visit.as_ref() else {
                continue;
            };
            let mut roots = page.roots.iter();
            let root = roots.find(|(document, shown)| {
                is_its(visit.record(**document, &page.document), &shown.site)
            });
            all.extend(root.map(|(document, _)| ((*id, *document), stores.clone())));
        }
        self.tells_stores(all);
    }

    /// It posts a message to a window of another renderer.
    pub fn posts(&mut self, page: PageId, post: Post, wall: &Wall<'_>) {
        if let PostTo::Window { from, to, .. } = &post.to
            && self.is_walled((page, *from), (*to, true), wall)
        {
            return self.windows.refuses(page, &post);
        }
        let is_acted = self.is_acted(page);
        self.windows.posts(page, post, is_acted);
    }

    /// A path of the page's solver posted a message. It goes to the solver of the page whose document is to have it, and to no visit, where that one of the visit
    /// would go to its renderer.
    pub fn proposes(&mut self, page: PageId, of: Proposed, wall: &Wall<'_>) {
        if self.is_walled((page, of.own), (of.other, true), wall) {
            return;
        }
        let with = of.with.clone();
        let Some((hears, of)) = self.windows.proposes(page, of) else {
            return;
        };
        let weight = Post::weight(of.value.len(), 0);
        if !self.may_tell_solver(hears, weight) {
            return;
        }
        if let Some(page) = self.pages.get_mut(&hears) {
            page.heard_of.extend(with.iter().cloned());
            page.heard_of.insert(of.origin.clone());
            page.proposed += 1;
        }
        self.tells_solver(hears, |renderer, _| renderer.proposes(DOCUMENT, &of));
    }

    /// Whether the person did something in the page.
    fn is_acted(&self, page: PageId) -> bool {
        self.pages.get(&page).is_some_and(|of| of.pressed.is_some())
    }

    /// It does something with a port that the zone knows.
    pub fn port_does(&mut self, page: PageId, does: &PortDoes) {
        self.windows.ports.does(page, does);
    }

    /// What its sandboxes forbid a document, by the zone's record of it.
    fn flags(&self, (page, of): Root) -> Option<Flags> {
        let page = self.pages.get(&page)?;
        Some(page.visit.as_ref()?.record(of, &page.document).sandbox)
    }

    /// Whether a document may have the window go somewhere: see `Windows::leads`. `is_tops`: whether to the site of the page around all.
    fn may_lead(
        &self,
        (page, of): Root,
        (window, is_tops): (Navigable, bool),
        wall: &Wall<'_>,
    ) -> Option<windows::Leads> {
        let own = self.shown_with(page, of).map(|of| of.window);
        let own = own.unwrap_or(Navigable::OWN);
        if self.is_walled((page, own), (window, false), wall) {
            return None;
        }
        let pressed = self.pages.get(&page).and_then(|page| page.pressed);
        let aim = windows::By {
            sandbox: self.flags((page, of))?,
            is_touched: pressed.is_some(),
            is_active: pressed.is_some_and(|pressed| pressed.elapsed() < ACTIVE),
            is_tops,
        };
        self.windows.leads((page, own), window, &aim)
    }

    /// A document of this page goes somewhere, or has another window go there. What is left to be done for that. An address that `wall` keeps it from is
    /// no fragment of what stands there, but a navigation, which ends at the wall.
    pub fn leads(
        &mut self,
        page: PageId,
        (of, to, by): (Document, Target, &DocumentRecord),
        is_reload: bool,
        wall: &Wall<'_>,
    ) -> Leads {
        let own = self.shown_with(page, of).map(|of| of.window);
        let own = own.unwrap_or(Navigable::OWN);
        let window = match to.other {
            Some(window) => window,
            None if is_reload => own,
            None => Navigable::OWN,
        };
        let url = Url::parse(&to.address, None);
        let url = url.filter(|url| matches!(url.scheme(), "http" | "https"));
        let site = self.site((page, of));
        let to_site = url.map(|url| Site::of_url(&url));
        let is_tops = to_site.is_some() && to_site == site;
        let by_site = Site::of_origin(by.origin());
        let reaches = to_site.is_none_or(|to| wall.isolation.reaches(&by_site, &to));
        let Some(leads) = self.may_lead((page, of), (window, is_tops), wall) else {
            return Leads::Nowhere;
        };
        // §7.4.2.2, step 14: a fragment of the document that is there is no navigation to another.
        let far = self.windows.shows_document(page, window);
        let far = far.filter(|(shown, _)| *shown != page && !is_reload);
        let far = far.map(|(shown, window)| {
            let document = self.root_at(shown, window);
            (shown, document.unwrap_or(DOCUMENT))
        });
        let is_here = |far: &Root| {
            let address = self.address(*far);
            address.is_some_and(|address| is_fragment(address, &to.address))
        };
        if let Some(far) = far.filter(|_| reaches).filter(is_here) {
            self.goes_to_fragment(far, &to.address, to.replaces);
            return Leads::Done;
        }
        let (shown, window) = match leads {
            windows::Leads::Tab(tab) => return Leads::Tab(tab, Box::new(to)),
            windows::Leads::Frame(shown, window) => (shown, window),
        };
        self.goes += 1;
        let number = self.goes;
        let going = Going {
            number,
            to,
            by: by.clone(),
            is_reload,
            back: None,
        };
        let page = self
            .pages
            .get_mut(&shown)
            .expect("a page that shows a window");
        page.goes.insert(window, going);
        let goes = Input::FrameGoes {
            window,
            number,
            is_first: false,
        };
        self.has(shown, goes);
        Leads::Done
    }

    /// Tells the visits what is new of the windows of their pages' other renderers, and what was posted to them. When there is more to say than a
    /// renderer reads, the next moment to look.
    pub fn tells_windows(&mut self) -> Option<Instant> {
        let mut is_all = true;
        for page in self.windows.waiting() {
            loop {
                let visit = self.pages.get_mut(&page).and_then(|of| of.visit.as_mut());
                let unsent = visit.map(|of| of.renderer.unread());
                if unsent.is_some_and(|unsent| unsent > UNREAD) {
                    is_all = false;
                    break;
                }
                let Some(goes) = self.windows.next(page) else {
                    break;
                };
                self.goes(page, goes);
            }
        }
        let owed = std::mem::take(&mut self.windows.ports.owed);
        let mut all: BTreeMap<PageId, u32> = BTreeMap::new();
        for (page, weight) in owed {
            *all.entry(page).or_default() += weight;
        }
        for (page, weight) in all {
            self.has(page, Input::PostsTaken { weight });
        }
        (!is_all).then(|| Instant::now() + LOOKS)
    }

    fn has(&mut self, page: PageId, input: Input) -> bool {
        self.tells(page, DOCUMENT, input)
    }

    /// Something is done to a document of the page, now. Whether there is a visit that takes it.
    fn tells(&mut self, page: PageId, document: Document, input: Input) -> bool {
        self.does_in((page, document), |renderer, document, at| {
            renderer.input(document, at, input);
        })
    }

    /// The renderer hears it as said to the outermost of its documents that this one is in. It knows by the number of what it asked who that was.
    fn does_in(
        &mut self,
        (page, document): Root,
        says: impl FnOnce(&mut Renderer, Document, u32),
    ) -> bool {
        let of = self.pages.get(&page);
        let outer = of.map_or(document, |of| of.outer_of(document));
        self.does(page, |renderer, at| says(renderer, outer, at))
    }

    /// Another document is to take the place of the one in the tab, or none: it and those in its frames are asked whether they want the person to be
    /// asked before. Those that will say it.
    pub fn asks_to_leave(&mut self, tab: WindowId) -> BTreeSet<Root> {
        let of = self.pages.iter();
        let all = of.flat_map(|(of, page)| page.roots.keys().map(|root| (*of, *root)));
        let its = all.filter(|root| self.tab_of(*root) == Some(tab));
        let its: Vec<Root> = its.collect();
        let tells = |root: &Root| self.tells(root.0, root.1, Input::AsksToLeave);
        its.into_iter().filter(tells).collect()
    }

    /// Whether a document may ask the person for their files: where they just did something in its page.
    pub fn may_choose(&self, page: PageId) -> bool {
        let pressed = self.pages.get(&page).and_then(|page| page.pressed);
        pressed.is_some_and(|pressed| pressed.elapsed() < ACTIVE)
    }

    /// Gives a document the next piece of the files that the person chose for it. Whether it is there.
    pub fn gives(&mut self, (page, document): Root, piece: file_chooser::Piece) -> bool {
        self.does_in((page, document), |renderer, document, _| {
            renderer.say(&match piece {
                file_chooser::Piece::File {
                    name,
                    kind,
                    modified,
                } => ToRenderer::File {
                    document,
                    name: Str::cut(&name),
                    kind: Str::cut(kind),
                    modified,
                },
                file_chooser::Piece::Bytes(bytes) => ToRenderer::FileBytes {
                    document,
                    bytes: Bytes::new(bytes).expect("a piece is no longer"),
                },
            });
        })
    }

    /// It has all of them, or the person left.
    pub fn chosen(&mut self, (page, document): Root, number: u32, is_left: bool) {
        self.tells(page, document, Input::Chosen { number, is_left });
    }

    /// The person said OK to the dialog of this number, with what they wrote, or did not.
    pub fn answers(&mut self, page: PageId, number: u32, answer: Option<&str>) {
        let text = Str::new(answer.unwrap_or_default());
        let input = Input::Answers {
            number,
            is_ok: answer.is_some(),
            // Nobody writes so much by hand, and the field of a page's own text is no longer.
            text: text.unwrap_or_else(|| Str::new("").expect("it is short")),
        };
        self.has(page, input);
    }

    /// A document has this window have the focus. The tab that comes to the front by that: another than its own, which it may have so where its page
    /// opened that or where the person just did something in it (dom_window.cc of Chrome 159, `DOMWindow::focus`).
    pub fn focuses(
        &mut self,
        root: Root,
        (window, is_left): (Navigable, bool),
        wall: &Wall<'_>,
    ) -> Option<WindowId> {
        let (own, to) = (self.tab_of(root), self.windows.tab_of(root.0, window));
        let from = self.shown_with(root.0, root.1).map(|of| of.window);
        if self.is_walled(
            (root.0, from.unwrap_or(Navigable::OWN)),
            (window, false),
            wall,
        ) {
            return None;
        }
        if own != to {
            let pressed = self.pages.get(&root.0).and_then(|page| page.pressed);
            let is_active = pressed.is_some_and(|pressed| pressed.elapsed() < ACTIVE);
            if !is_active && !self.windows.is_opened_by(to?, root.0) {
                return None;
            }
        }
        self.windows.focuses(root.0, window, is_left);
        to.filter(|_| own != to)
    }

    /// Tab goes on from this page into the window of a frame in it that another shows, or into what is around one of its own.
    pub fn tabs(&mut self, page: PageId, window: Navigable, is_on: bool) {
        let to = match self.windows.shows_document(page, window) {
            Some((shown, _)) if shown == page => self.windows.container(page, window),
            shown => shown.filter(|_| self.windows.root_around(page, window).is_some()),
        };
        if let Some((page, window)) = to {
            self.has(page, Input::Tabs { window, is_on });
        }
    }

    /// This document of the page has no use for a turn of the wheel, which the one around it may have. It says so of no more than the person turned.
    ///
    /// Residual. Not covered: a container that is made larger itself. The next diff builds: the root that a container is in, whose scale it is.
    /// Absence shows as: a page in a scaled frame that goes too far by a wheel over a frame in it.
    pub fn turns(&mut self, page: PageId, of: Document, by: Place) {
        let shown = self.pages.get_mut(&page).and_then(|page| {
            let root = page.outer_of(of);
            page.roots.get_mut(&root)
        });
        let turned = shown.and_then(|of| {
            let scale = of.axes.scale();
            let by = Place(by.0 * scale, by.1 * scale);
            Some((of.window, of.turned.takes(by)?))
        });
        let Some((own, by)) = turned else {
            return;
        };
        if let Some((page, window)) = self.windows.container(page, own) {
            let around = self.windows.root_around(page, window);
            let around = around.and_then(|around| self.root_at(page, around));
            self.is_turned((page, around.unwrap_or(DOCUMENT)), by);
            self.has(page, Input::Turns { window, by });
        }
    }

    /// The wheel was turned for this document.
    fn is_turned(&mut self, (page, root): Root, by: Place) {
        let page = self.pages.get_mut(&page);
        if let Some(of) = page.and_then(|page| page.roots.get_mut(&root)) {
            of.turned.adds(by);
        }
    }

    fn goes(&mut self, page: PageId, goes: Goes) {
        match goes {
            Goes::Window(change) => {
                let input = Input::Windows { change };
                self.tells_solver(page, |renderer, at| {
                    renderer.input(DOCUMENT, at, input.clone())
                });
                self.has(page, input);
            }
            Goes::Message(posted) => {
                let weight = Post::weight(posted.value.len(), posted.ports.len());
                if self.may_tell_solver(page, weight) {
                    self.tells_solver(page, |renderer, at| renderer.brings(DOCUMENT, at, &posted));
                }
                self.does(page, |renderer, at| renderer.brings(DOCUMENT, at, &posted));
            }
            Goes::PortCloses(port) => {
                let input = Input::PortCloses { port };
                self.tells_solver(page, |renderer, at| {
                    renderer.input(DOCUMENT, at, input.clone())
                });
                self.has(page, input);
            }
            Goes::Focus(window, is_left) => {
                self.has(page, Input::Focuses { window, is_left });
            }
        }
    }

    /// Whether the visits of the documents in the frames of this page may be one more: they have together, with their films, the same share of the machine
    /// as the solvers have.
    fn has_room(&self, page: PageId, room: u64) -> bool {
        let held = self.held(page).into_iter().fold(0, u64::saturating_add);
        let free = held.saturating_add(room);
        held.saturating_add(FRAME) <= share(platform::machine_memory(), free)
    }

    /// The site of the outermost document of the tab that this one is in.
    pub fn site(&self, (page, document): Root) -> Option<Site> {
        self.pages
            .get(&page)
            .map(|page| page.site(document).clone())
    }

    /// What is around the outermost of the page's documents that this one is in, where a frame shows that.
    pub fn around(&self, page: PageId, document: Document) -> Option<&Around> {
        self.shown_with(page, document)?.around.as_ref()
    }

    fn shown_with(&self, page: PageId, document: Document) -> Option<&Shown> {
        let page = self.pages.get(&page)?;
        page.roots.get(&page.outer_of(document))
    }

    /// Gives the solvers what is known by now of the requests of their visits' paths.
    pub fn replay(&mut self, zone: &mut Zone<'_>) -> Vec<(FetchId, Owed)> {
        self.answers_workers();
        let mut owed = Vec::new();
        for (id, page) in &mut self.pages {
            page.lets_go(zone);
            if page.visit.as_ref().is_none_or(Worker::is_over) {
                page.replay.ends();
            }
            // Until a message comes the visit does nothing.
            if let Some(visit) = &page.visit
                && visit.open
                    == page.sockets.all.len()
                        + page.streams.of_visit()
                        + usize::from(page.stream.is_some())
                        + page.roots.values().filter(|of| of.stream.is_some()).count()
                && matches!(visit.state, State::Rests(_))
                && !visit.has_more()
            {
                page.replay.rests(page.at(Instant::now()));
            }
            let who = Who {
                page: *id,
                is_visits: false,
            };
            let is_live = |of: &Worker| of.state != State::Ends;
            let has_solver = page.solver.as_ref().is_some_and(is_live);
            if has_solver {
                for seen in page.replay.untold() {
                    page.tells_of_visit(&seen);
                }
            }
            let known = page.replay.known().into_iter();
            // A solver that is gone waits for nothing.
            for (asked, has) in known.filter(|_| has_solver) {
                match has {
                    Has::Answer(answer, took, namer) => {
                        let place = (false, asked.request.0);
                        page.namers.extend(namer.map(|namer| (place, namer)));
                        page.answers(false, &asked, *answer, took);
                    }
                    Has::More => {
                        if let Some(solver) = &mut page.solver {
                            solver.open -= 1;
                        }
                    }
                    Has::Nothing => {
                        let began = page.fetches((who, None), asked, None, zone);
                        owed.extend(began.expect("a request that was looked at as it came"));
                    }
                }
            }
            let heard = page.replay.heard();
            if let Some(solver) = &mut page.solver {
                for (request, came, took) in heard {
                    solver.hears(request, came, took);
                }
            }
        }
        owed
    }

    /// What documents ask of what the session has.
    pub fn keeps(&mut self) -> Vec<Keeps> {
        let mut all = Vec::new();
        for page in self.pages.values_mut() {
            while let Some(owed) = page.keeps.pop_front() {
                let does = match &owed.asked.own {
                    Some(Own::Caches { does }) => Some(does),
                    _ => None,
                };
                if does.is_some_and(|does| page.waits_for_body(does)) {
                    // Those behind it come behind it.
                    page.keeps.push_front(owed);
                    break;
                }
                let asked = &owed.asked;
                let what = match &asked.own {
                    Some(Own::Caches { does }) => Asks::Caches(page.with_heads(does)),
                    Some(Own::Workers { does }) => Asks::Workers(does.clone()),
                    Some(Own::Databases { does }) => Asks::Databases(does.clone()),
                    Some(Own::Locks { does }) => Asks::Locks(does.clone()),
                    Some(Own::Weighs) => Asks::Weighs,
                    None => Asks::Script(asked.address.clone()),
                };
                let worker = match owed.who.is_visits {
                    true => page.visit.as_ref(),
                    false => page.solver.as_ref(),
                };
                let Some(worker) = worker else {
                    continue;
                };
                let document = owed.asked.document;
                let record = worker.record(document, &page.document).clone();
                all.push(Keeps {
                    owed,
                    document: record,
                    site: page.site(document).clone(),
                    what,
                });
            }
        }
        all
    }

    /// This came of what a document did to its databases.
    pub fn databases_did(&mut self, owed: Owed, done: &databases::Done) {
        let answer = Answer::of_kept(done.bytes());
        self.keeps_did(owed, answer);
    }

    /// So much the storage key of the document keeps that asked.
    pub fn weighed(&mut self, owed: Owed, of: &Weighs) {
        self.keeps_did(owed, Answer::of_kept(of.bytes()));
    }

    /// This came of what a document asked of its locks.
    pub fn locks_did(&mut self, owed: Owed, done: &locks::Done) {
        let answer = Answer::of_kept(done.bytes());
        self.keeps_did(owed, answer);
    }

    fn keeps_did(&mut self, owed: Owed, answer: Answer) {
        let Some(page) = self.pages.get_mut(&owed.who.page) else {
            return;
        };
        let took = took(owed.since);
        if let Some(place) = owed.place {
            page.replay.answered(place, answer.clone(), took, None);
        }
        page.answers(owed.who.is_visits, &owed.asked, answer, took);
    }

    /// This came of what a document did to its caches.
    pub fn caches_did(&mut self, owed: Owed, kept: Kept) {
        let answer = match kept {
            Kept::Done(done) => Answer::of_kept(done.bytes()),
            Kept::Body(Some(body)) => Answer::of_kept(body),
            Kept::Body(None) => Answer::Failed,
        };
        self.keeps_did(owed, answer);
    }

    /// The fetch for a request ended.
    /// The document that it brings the visit's renderer, where it is one.
    pub fn answered(&mut self, owed: Owed, outcome: Outcome, zone: &mut Zone<'_>) -> Option<Root> {
        if !self.pages.contains_key(&owed.who.page) {
            if let Outcome::Response(Response {
                stream: Some(stream),
                ..
            }) = outcome
            {
                zone.fetch.drop_stream(zone.net, stream);
            }
            return None;
        }
        let of = &owed.asked;
        // Of `fetch()` and XMLHttpRequest.
        let is_scripts = of.destination == Destination::None && !of.keepalive && !of.is_prefetch;
        let is_unstored = owed.who.is_visits
            && is_scripts
            && matches!(&outcome, Outcome::Response(of) if crate::visit::is_unstored(&of.headers));
        let document = (owed.who.page, of.document);
        let top = match is_unstored {
            true => self.top_of(document),
            false => None,
        };
        if let Some(top) = top {
            self.had_unstored(top);
        }
        let page = self.pages.get_mut(&owed.who.page).expect("just seen");
        if owed.asked.wants != Wants::Whole {
            page.begins(owed, outcome, zone);
            return None;
        }
        if !owed.who.is_visits && owed.asked.frame.is_some() {
            page.solver_shows(&owed, outcome, zone.opaque());
            return None;
        }
        let mut outcome = outcome;
        if let Some(place) = owed.place.filter(|_| owed.asked.frame.is_some()) {
            let opaque = zone.opaque();
            let among = page.among.remove(&owed.asked.request);
            let container = page.container(owed.who, &owed.asked, among.as_ref());
            let address = history::address(&owed.asked, &outcome);
            let way = page.coming.get(&owed.asked.request).map(|of| &of.way[..]);
            let way = match &outcome {
                Outcome::Response(of) => way.map(|way| isolation::way(way, &of.sent_on)),
                _ => None,
            };
            // A renderer that asked by a number has no address to take the fragment from.
            if let Outcome::Response(response) = &mut outcome
                && owed.asked.frame.as_ref().is_some_and(|of| of.goes != 0)
            {
                let last = response.url_list.last_mut().expect("it has one");
                last.clone_from(&address);
            }
            let came = container.map(|of| of.answered(&owed.asked, outcome, opaque));
            if let (Some(way), Some(coming)) = (way, page.coming.get_mut(&owed.asked.request)) {
                coming.way = way;
            }
            match came.unwrap_or(frames::Came::Nothing) {
                frames::Came::Near(near) => {
                    page.has_come(owed.asked.request, address);
                    outcome = near;
                }
                came => {
                    let came = match came {
                        frames::Came::File(response) => {
                            self.kept.push((owed.who.page, response));
                            frames::Came::Stays(None)
                        }
                        came => came,
                    };
                    let took = took(owed.since);
                    let asked = (&*owed.asked, place, address);
                    page.shows_far(owed.who, asked, came, took);
                    return None;
                }
            }
        }
        let by = page.namer_of(owed.who, &owed.asked);
        let by = by.expect("it was looked at as it was asked for");
        let namer = Namer::of(&owed.asked, &outcome, by);
        let place = (owed.who.is_visits, owed.asked.request.0);
        page.namers
            .extend(namer.clone().map(|namer| (place, namer)));
        page.has_head(&owed, &outcome);
        let answer = requests::answer(&owed.asked, outcome);
        let took = took(owed.since);
        if let Some(place) = owed.place {
            if page.sockets.asked.remove(&owed.asked.request).is_some() {
                page.sockets.is_shaken(false);
            }
            page.replay.answered(place, answer.clone(), took, namer);
        }
        let is_visits = owed.who.is_visits;
        let document = page.answers(is_visits, &owed.asked, answer, took);
        document
            .filter(|_| is_visits)
            .map(|document| (owed.who.page, document))
    }

    /// The fetch of a request that its page gave up was ended. What its server would have said to another path is not known.
    pub fn cancelled(&mut self, owed: Owed) {
        if let Some(page) = self.pages.get_mut(&owed.who.page) {
            let took = took(owed.since);
            page.among.remove(&owed.asked.request);
            if let Some(place) = owed.place {
                page.replay.answered(place, Answer::Unsent, took, None);
            }
            page.answers(owed.who.is_visits, &owed.asked, Answer::Failed, took);
        }
    }

    /// This came of the reply to this send, behind its head.
    pub fn hear_stream(&mut self, send: u64, event: FromStream, zone: &mut Zone<'_>) {
        let mut pages = self.pages.values_mut();
        // A page that has gone has none.
        let has_it = |page: &&mut Visited| {
            page.stream == Some(send)
                || page.root_of(send).is_some()
                || page.streams.all.contains_key(&send)
        };
        match pages.find(has_it) {
            Some(page) if page.stream == Some(send) => page.reads_on(send, &event, zone),
            Some(page) if page.root_of(send).is_some() => page.root_reads(send, &event, zone),
            Some(page) => page.streams_on(send, event, zone),
            None => {}
        }
    }

    /// The person stops what stands in the tab.
    pub fn stops(&mut self, tab: WindowId) {
        let is_its = |(page, of): (&PageId, &Visited)| {
            let its = of
                .roots
                .iter()
                .filter(|(_, shown)| self.windows.tab_of(*page, shown.window) == Some(tab));
            its.map(|(document, _)| (*page, *document))
                .collect::<Vec<_>>()
        };
        let all: Vec<Root> = self.pages.iter().flat_map(is_its).collect();
        for (page, document) in all {
            self.tells(page, document, Input::Stops);
        }
    }

    /// The document was stopped: what is still to come of its text is not wanted, and ends for the page as one that is cut off does.
    pub fn is_stopped(&mut self, (id, document): Root, zone: &mut Zone<'_>) {
        let Some(page) = self.pages.get_mut(&id) else {
            return;
        };
        let end = FromStream::Ended(Ok(0));
        let send = match document {
            DOCUMENT => page.stream,
            document => page.roots.get(&document).and_then(|of| of.stream),
        };
        if let Some(send) = send {
            match document {
                DOCUMENT => page.reads_on(send, &end, zone),
                _ => page.root_reads(send, &end, zone),
            }
            zone.fetch.drop_stream(zone.net, send);
        }
        let around = page.roots.get(&document).and_then(|of| of.around.as_ref());
        if let Some((container, request)) = around.map(|of| (of.page, of.request)) {
            self.frame_loads(container, request);
        }
    }

    /// The handshake of a socket left, which the network process has by this id from now on.
    pub fn opens(&mut self, owed: Owed, id: u64, zone: &mut Zone<'_>) {
        let page = self.pages.get_mut(&owed.who.page);
        let place = owed.place.expect("the visit alone opens one");
        let Some(page) = page else {
            return zone.fetch.drop_socket(zone.net, id);
        };
        let request = owed.asked.request;
        let is_dropped = page.sockets.asked.remove(&request);
        let socket = Socket::new(owed.asked, place, owed.since);
        page.sockets.all.insert(id, socket);
        if is_dropped.expect("it was asked for") {
            page.drops(request, zone);
        }
    }

    /// The document of a visit whose WebSocket the network process has by this id.
    pub fn root_of_socket(&self, id: u64) -> Option<Root> {
        let mut pages = self.pages.iter();
        pages.find_map(|(page, of)| Some((*page, of.sockets.all.get(&id)?.asked.document)))
    }

    /// This came of the socket that the network process has by this id.
    pub fn hear_socket(&mut self, id: u64, event: FromSocket) {
        let mut pages = self.pages.values_mut();
        // A page that has gone has none.
        if let Some(page) = pages.find(|page| page.sockets.all.contains_key(&id)) {
            page.hears(id, event);
        }
    }

    /// The answer to what a page's renderer asked of the machine's fonts.
    pub fn give_font(&mut self, who: Who, answer: font_service::Answer) -> Option<Gone> {
        let page = self.pages.get_mut(&who.page)?;
        let why = page.worker(who.is_visits).as_mut()?.give_font(answer)?;
        Some(Gone {
            is_visits: who.is_visits,
            is_framed: who.is_visits && page.is_framed(),
            why,
        })
    }

    /// Gives each visit that has something to do now its next slice of work.
    pub fn run_visits(&mut self, now: Instant) {
        for page in self.pages.values_mut() {
            let (at, due) = (page.at(now), page.due());
            if let (Some(due), Some(visit)) = (due, &mut page.visit)
                && due <= at
            {
                visit.runs(at, u64::MAX);
            }
        }
    }

    /// When the next visit has something to do, or the next solver that waits for a moment.
    pub fn next_run(&self) -> Option<Instant> {
        // With every slot taken one of those that work rests before another goes on.
        let has_slot = self.has_slot();
        let all = self.pages.values().flat_map(|page| {
            let solver = page.solver.as_ref().filter(|_| has_slot);
            let solver = solver.and_then(Worker::moment);
            [page.due(), solver].map(|at| Some(page.moment(at?)))
        });
        let hides = self.pages.values().filter(|page| page.is_heard());
        let hides = hides.filter_map(|page| Some(page.hides.as_ref()?.until));
        all.flatten().chain(hides).min()
    }

    /// The pages whose solvers would go on with more work now, each with the work that it did. `shown`: the page that the person sees, `room`: what the
    /// machine has left for the solvers.
    pub fn ready(
        &self,
        now: Instant,
        shown: Option<PageId>,
        room: u64,
    ) -> impl Iterator<Item = (PageId, u64)> {
        let is_due = move |id: PageId, page: &Visited, solver: &Worker| {
            solver.goes_on_with(self.part_of(id, shown, room), Some(id) == shown)
                && solver.moment().is_none_or(|at| at <= page.at(now))
        };
        self.pages.iter().filter_map(move |(id, page)| {
            let solver = page.solver.as_ref()?;
            let is_there = matches!(solver.state, State::Rests(_))
                && self.most.is_none_or(|most| solver.done < most);
            (is_there && is_due(*id, page, solver)).then_some((*id, solver.done))
        })
    }

    /// How many bytes the solver of the page may take, which did not end.
    fn part_of(&self, page: PageId, shown: Option<PageId>, room: u64) -> u64 {
        let own = self.pages[&page].solver.as_ref();
        debug_assert!(
            own.is_some_and(|of| of.state != State::Ends),
            "it is one of those that share"
        );
        let (live, all) = self.all(room);
        let has_shown = shown.and_then(|page| self.pages.get(&page)?.solver.as_ref());
        let has_shown = has_shown.is_some_and(|of| of.state != State::Ends);
        part(all, live, has_shown.then_some(Some(page) == shown))
    }

    /// Ends the solver of the page that the person sees where its paths take all the memory that there is for it.
    pub fn end_full(&mut self, shown: Option<PageId>, room: u64) {
        let is_full = |of: &Worker| of.state == State::Rests(Waits::Memory);
        let solver = shown.and_then(|id| self.pages.get(&id)?.solver.as_ref());
        let Some((id, solver)) = shown.zip(solver.filter(|of| is_full(of))) else {
            return;
        };
        if !solver.goes_on_with(self.part_of(id, shown, room), true) {
            let page = self.pages.get_mut(&id).expect("just seen");
            let solver = page.solver.as_mut().expect("just seen");
            page.full = Some(solver.holds);
            solver.end();
        }
    }

    /// Has the solvers that rest and nobody sees give back what they have beyond their part, which one has that stands still, or waits for a moment
    /// or an answer: the one in view would make its paths again beside them. It is no slice of work, and needs no processor for long.
    pub fn give_back(&mut self, shown: Option<PageId>, room: u64) {
        let has_too_much = |(id, page): (&PageId, &Visited)| {
            let rests = |of: &&Worker| matches!(of.state, State::Rests(_));
            let solver = page.solver.as_ref().filter(rests)?;
            let part = (Some(*id) != shown).then(|| self.part_of(*id, shown, room))?;
            let is_too_much = solver.room.is_too_much(solver.holds, part);
            is_too_much.then_some((*id, part))
        };
        let all: Vec<_> = self.pages.iter().filter_map(has_too_much).collect();
        for (id, part) in all {
            let page = self.pages.get_mut(&id).expect("just seen");
            let at = page.at(Instant::now());
            let solver = page.solver.as_mut().expect("just seen");
            solver.gives(0, at, part);
        }
    }

    /// Gives a page that is ready its next slice, where the machine has `room` left for the solvers.
    pub fn solve(&mut self, page: PageId, shown: Option<PageId>, room: u64) {
        let memory = self.part_of(page, shown, room);
        let page = self.pages.get_mut(&page).expect("a page that is ready");
        let at = page.at(Instant::now());
        let solver = page.solver.as_mut();
        solver.expect("a page that is ready").runs(at, memory);
    }

    fn solvers(&self) -> impl Iterator<Item = (PageId, &Worker)> {
        let pages = self.pages.iter();
        pages.filter_map(|(id, page)| Some((*id, page.solver.as_ref()?)))
    }

    /// Says of each page what its solver's requests are behind: the person has the page `shown` before them, and a visit that works now may ask for the
    /// same as the solver, which came there first.
    pub fn says_place(&self, shown: Option<PageId>, now: Instant) {
        for (id, page) in &self.pages {
            let works = |visit: &Worker| {
                visit.state == State::Runs || visit.due().is_some_and(|due| due <= page.at(now))
            };
            let is_busy = page.visit.as_ref().is_some_and(works);
            page.budget.stands(Some(*id) == shown, is_busy);
        }
    }

    /// What was fetched for the paths of a page that the visit does not take.
    pub fn fetched(&self, id: PageId) -> Fetched {
        let page = self.pages.get(&self.solves(id));
        page.map_or(Fetched::default(), |page| page.budget.fetched())
    }

    pub fn standing(&self, id: PageId) -> Standing {
        let id = self.solves(id);
        let page = self.pages.get(&id);
        match page.and_then(|page| page.solver.as_ref()) {
            // Of one that was done nothing is missed.
            _ if page.is_some_and(|page| !page.is_solved && !page.is_told) => Standing::Off,
            _ if self.paused == Some(id) => Standing::Paused,
            Some(solver) if solver.state != State::Ends => match solver.is_done() {
                true => Standing::Done,
                false if solver.state != State::Runs && solver.room.too_few.is_some() => {
                    Standing::Stands
                }
                false => Standing::Works,
            },
            _ => match page.and_then(|page| page.full) {
                Some(memory) => Standing::Full(memory),
                // It was ended once it had nothing left.
                None if page.is_some_and(|page| page.is_told) => Standing::Done,
                None => Standing::Gone,
            },
        }
    }

    /// Whether the renderer that runs the visit of a page is there.
    pub fn is_live(&self, id: PageId) -> bool {
        let page = self.pages.get(&id);
        let visit = page.and_then(|page| page.visit.as_ref());
        visit.is_some_and(|visit| visit.state != State::Ends)
    }

    /// Whether a visit goes on that is a page of the site of this host, or is in one. A shared worker or a service worker is no page: the person sees
    /// none of it, and it may go on for long.
    pub fn visits_site(&self, host: &str) -> bool {
        let mut pages = self.pages.iter();
        pages.any(|(id, page)| page.is_heard() && page.is_at(host) && !self.is_workers(*id))
    }

    /// Ends each renderer of those pages. What the zone has of a page goes with the last of them.
    pub fn ends_site(&mut self, host: &str) {
        for page in self.pages.values_mut().filter(|page| page.is_at(host)) {
            page.visit.iter_mut().for_each(Worker::end);
            page.solver.iter_mut().for_each(Worker::stop);
        }
    }

    /// Ends the solvers that have nothing left, but for that of the page that is shown, which the person may yet ask for more. Of the pages that
    /// their own scripts left, those end too that found nothing new for `QUIET`, and in each line the oldest beyond `BEHIND`.
    pub fn end_done(&mut self, shown: Option<PageId>) {
        let mut lines: BTreeMap<PageId, usize> = BTreeMap::new();
        for (id, page) in self.pages.iter_mut().rev() {
            let Some(solver) = &mut page.solver else {
                continue;
            };
            if solver.state == State::Ends || Some(*id) == shown {
                continue;
            }
            // The visit in a frame may yet be told something by the documents around it.
            let is_awaited = page.is_of_frame
                && (page.visit.as_ref()).is_some_and(|visit| visit.state != State::Ends);
            let mut is_over = solver.is_done() && !is_awaited;
            if page.is_left_so {
                let behind = lines.entry(page.line).or_default();
                *behind += 1;
                is_over |= *behind > BEHIND || solver.done >= solver.news + QUIET;
            }
            if is_over {
                solver.stop();
            }
        }
    }

    /// Ends one solver for the room that it holds: the oldest whose page is not shown, and that of the shown one last. The page itself
    /// stays. Whether room comes back, which it does as well where a renderer still ends.
    pub fn end_one(&mut self, shown: Option<PageId>) -> bool {
        let ends = |of: &Option<Worker>| of.as_ref().is_some_and(|of| of.state == State::Ends);
        let mut pages = self.pages.values();
        if pages.any(|page| ends(&page.visit) || ends(&page.solver)) {
            return true;
        }
        self.end_oldest(shown)
    }

    fn end_oldest(&mut self, shown: Option<PageId>) -> bool {
        let live = self.solvers().filter(|(_, of)| of.state != State::Ends);
        let ids: Vec<_> = live.map(|(id, _)| id).collect();
        let oldest = ids.iter().find(|id| Some(**id) != shown);
        let Some(id) = oldest.or(ids.first()).copied() else {
            return false;
        };
        if Some(id) == shown {
            self.paused = shown;
        }
        let page = self.pages.get_mut(&id).expect("it is one of them");
        let units = page.solver.as_ref().map_or(0, |solver| solver.done);
        eprintln!(
            "[host] @SOLVERROOM {}",
            json_object!("url": page.document.url(), "units": units)
        );
        page.solver.iter_mut().for_each(Worker::end);
        says_paused(page.document.url(), Some(id) == shown);
        true
    }

    /// Whether anything of a page works, or waits for the zone or for its moment.
    pub fn is_busy(&self) -> bool {
        self.pages.values().any(|page| {
            let visit = page.visit.as_ref();
            !page.acts.is_empty()
                || visit.is_some_and(|visit| visit.is_busy() || visit.has_more())
                || page.solver.as_ref().is_some_and(Worker::is_busy)
        })
    }

    /// Whether one more solver may work: as many do at once as leave a core of the machine to all else.
    pub fn has_slot(&self) -> bool {
        let most = std::thread::available_parallelism().map_or(1, |n| n.get().max(2) - 1);
        let running = self.solvers().filter(|(_, of)| of.state == State::Runs);
        running.count() < most
    }

    /// Ends every renderer, and says how far each solver came: in the solver's units, but for the slice it is at.
    pub fn end_all(&mut self) {
        for page in self.pages.values_mut() {
            if let Some(solver) = page.solver.as_ref().filter(|of| of.state != State::Ends) {
                let open: Vec<&str> = page.replay.open().take(8).collect();
                eprintln!(
                    "[host] @SOLVERWORK {}",
                    json_object!("url": page.document.url(), "units": solver.done, "memory": solver.holds,
                        "at": solver.at, "heard": solver.heard[0], "woken": solver.heard[1],
                        "proposed": page.proposed,
                        "state": format!("{:?}", solver.state), "waits_for": open.join(" "))
                );
            }
            let workers = page.visit.iter_mut().chain(&mut page.solver);
            workers.for_each(Worker::end);
        }
    }
}

/// Whether what a visit says counts whose last document is left: what it asks for, and what it writes where others read. That it wants no answer any
/// more is no reason to give up what it asks for as it goes, which Chrome 159 has sent by then, `keepalive` or not: what of that has no answer once
/// its renderer is through is given up then.
fn is_heard_of_hidden(event: &Event) -> bool {
    match event {
        Event::Said(said) => matches!(
            said,
            ToHost::Resting { .. }
                | ToHost::Gap { .. }
                | ToHost::Threw { .. }
                | ToHost::Crashed { .. }
                | ToHost::Socket { .. }
        ),
        Event::Asked(asked) => asked.frame.is_none(),
        Event::Long(_, long) => {
            let did = |did: &Did| matches!(did, Did::Cookie { .. } | Did::Stored { .. });
            matches!(&**long, Long::Did { did: of, .. } if did(of))
        }
        Event::Broke(_) | Event::Ended(_) => true,
    }
}

impl Visited {
    /// Whether it is of the site of this host, or in a page of that.
    fn is_at(&self, host: &str) -> bool {
        let own = Site::of_origin(self.document.origin());
        let shown = self.roots.values().map(|of| &of.site);
        let mut all = shown.chain([&own, &self.top_level_site]);
        all.any(|site| site.host() == Some(host))
    }

    /// The solver learns this of the visit, if one is there and has room for it.
    fn tells_of_visit(&mut self, seen: &[u8]) {
        let solver = self.solver.as_mut().filter(|of| of.state != State::Ends);
        if let Some((solver, left)) = solver.zip(self.told_room.checked_sub(seen.len())) {
            self.told_room = left;
            solver.renderer.sees(DOCUMENT, seen);
        }
    }

    /// Whether its visit goes on.
    fn is_heard(&self) -> bool {
        let visit = self.visit.as_ref();
        visit.is_some_and(|visit| visit.state != State::Ends)
    }

    /// The outermost of its documents that this one is in, or itself.
    fn outer_of(&self, document: Document) -> Document {
        self.inner.get(&document).copied().unwrap_or(document)
    }

    fn is_framed(&self) -> bool {
        !self.roots.is_empty() && self.roots.values().all(|of| of.around.is_some())
    }

    /// See `Shown::site`.
    fn site(&self, document: Document) -> &Site {
        let of = self.roots.get(&self.outer_of(document));
        of.map_or(&self.top_level_site, |of| &of.site)
    }

    /// Who asks for the document of a frame, if its renderer is there still.
    fn container(&self, who: Who, asked: &Asked, among: Option<&Among>) -> Option<Container<'_>> {
        let (visit, among) = (self.visit.as_ref()?, among?);
        Some(Container {
            place: Some(among.place),
            page: who.page,
            record: visit.record(asked.document, &self.document),
            sandbox: visit.record(among.root, &self.document).sandbox,
            around: self
                .roots
                .get(&among.root)
                .and_then(|of| of.around.as_ref()),
            origins: among.origins.clone(),
            is_cross_site: visit.record(among.root, &self.document).is_cross_site,
            top_level_site: self.site(among.root),
            by: None,
        })
    }

    /// Tells both renderers what came of a request of the visit for the document of a frame that is not theirs.
    fn shows_far(
        &mut self,
        who: Who,
        (asked, place, address): (&Asked, usize, String),
        mut came: frames::Came,
        took: u32,
    ) {
        if let frames::Came::Far(framed) = &mut came {
            let back = self.coming.get(&asked.request);
            let back = back.and_then(|of| of.back.as_ref());
            let back = back.filter(|of| of.address == address);
            framed.state = back.map_or(Arc::default(), |of| of.state.clone());
        }
        match came {
            frames::Came::Stays(_) => _ = self.coming.remove(&asked.request),
            _ => self.has_come(asked.request, address),
        }
        let (answer, far) = match came {
            frames::Came::Far(framed) => (Answer::Elsewhere, Some(Far::Comes(framed))),
            frames::Came::Nothing => (Answer::Failed, None),
            frames::Came::Stays(load) => (requests::stays(asked, load), None),
            frames::Came::Near(_) | frames::Came::File(_) | frames::Came::Elsewhere => {
                unreachable!("it was taken before, or is none of the visit's")
            }
        };
        self.far.extend(far.map(|far| (asked.request, far)));
        self.replay.answered(place, answer.clone(), took, None);
        self.answers(who.is_visits, asked, answer, took);
    }

    /// Tells the solver what came for a frame or a window that one of its paths made: the document, if it is one for the renderer of its container or its
    /// opener. It is judged as the visit's are, and of one that is for another renderer the frame hears that it is loaded.
    ///
    /// Residual. Not covered: a file that comes there, and the document of another origin. The next diff builds: the solver of that document, which has no
    /// visit (docs/renderer-design.md section 12). Absence shows as: a checkout in a frame that only a click makes, with no request of its own.
    fn solver_shows(&mut self, owed: &Owed, outcome: Outcome, opaque: u64) {
        let asked = &*owed.asked;
        let solver = self.solver.as_ref().expect("it asks");
        let record = solver.record(asked.document, &self.document);
        let around = self.roots.get(&DOCUMENT);
        let around = around.and_then(|of| of.around.as_ref());
        let beyond = around.iter().flat_map(|of| of.origins.iter().cloned());
        let container = Container {
            page: owed.who.page,
            place: None,
            record,
            sandbox: record.sandbox,
            around,
            origins: std::iter::once(record.origin().clone())
                .chain(beyond)
                .collect(),
            is_cross_site: record.is_cross_site,
            top_level_site: self.site(DOCUMENT),
            by: None,
        };
        let came = match asked.destination {
            Destination::Document => container.opened(asked, outcome),
            _ => container.answered(asked, outcome, opaque),
        };
        let parts = |response: &Response| {
            let origin = record.origin();
            let from = opener_policy::Stands {
                policy: self.opener_policy,
                origin: origin.clone(),
                // What came there before states the policy of the page, or none where that lets it.
                is_initial: true,
            };
            let to = opener_policy::stated(&response.headers, origin);
            opener_policy::parts(&from, &response.sent_on, (to, origin), false)
        };
        let is_apart = matches!(&came, frames::Came::Near(Outcome::Response(response))
            if asked.destination == Destination::Document && parts(response));
        let answer = match came {
            frames::Came::Near(outcome) if is_apart => match requests::answer(asked, outcome) {
                Answer::Reply(reply) => Answer::Reply(Reply { is_apart, ..reply }),
                answer => answer,
            },
            frames::Came::Near(outcome) => requests::answer(asked, outcome),
            frames::Came::Elsewhere => Answer::Elsewhere,
            frames::Came::Nothing => Answer::Failed,
            frames::Came::Stays(load) => requests::stays(asked, load),
            frames::Came::File(_) => requests::stays(asked, None),
            frames::Came::Far(_) => unreachable!("no window of the visit has it"),
        };
        let took = took(owed.since);
        let is_elsewhere = answer == Answer::Elsewhere;
        self.answers(false, asked, answer, took);
        if is_elsewhere && let Some(solver) = &mut self.solver {
            solver.frame_loads(asked.request, took);
        }
    }

    /// The document beside the first that the bytes of this send are of.
    fn root_of(&self, send: u64) -> Option<Document> {
        let mut roots = self.roots.iter();
        let found = roots.find(|(_, of)| of.stream == Some(send));
        found.map(|(document, _)| *document)
    }

    /// This came of that document.
    fn root_reads(&mut self, send: u64, event: &FromStream, zone: &mut Zone<'_>) {
        let at = self.at(Instant::now());
        let document = self.root_of(send).expect("it is looked for");
        // One that was cut off ends where it does, as in Chrome.
        let (bytes, last) = match event {
            FromStream::Bytes(bytes) => (&bytes[..], None),
            FromStream::Ended(length) => (&[][..], Some(length.clone().unwrap_or_default())),
        };
        let shown = self.roots.get(&document).expect("just seen");
        let visit = (&mut self.visit, Some(document));
        for (of, document) in [visit, (&mut self.solver, shown.solved)] {
            if let (Some(of), Some(document)) = (of, document) {
                of.reads(document, at, bytes, last);
            }
        }
        match last.is_some() {
            true => self.roots.get_mut(&document).expect("just seen").stream = None,
            false => zone.fetch.stream_taken(zone.net, send, bytes.len()),
        }
    }

    fn far_is_loaded(&mut self, request: Request, took: u32) {
        if let Some(visit) = &mut self.visit {
            visit.frame_loads(request, took);
        }
        if let Some(place) = self.replay.place_of(request) {
            self.replay.hears(place, Came::FrameLoaded, took);
        }
    }

    /// The number of the document that it brings, where it is one.
    fn answers(
        &mut self,
        is_visits: bool,
        asked: &Asked,
        answer: Answer,
        took: u32,
    ) -> Option<Document> {
        let page = self.document.clone();
        if let Some((_, fate)) = self.fates.get_mut(&(is_visits, asked.request.0)) {
            *fate = match &answer {
                Answer::Reply(_) => "had a reply",
                Answer::Failed => "failed",
                Answer::Forbidden(_) => "was forbidden behind a redirect",
                Answer::Unsent => "was not sent",
                Answer::Elsewhere => "is elsewhere",
            };
        }
        let root = match is_visits {
            true => self.outer_of(asked.document),
            false => {
                let solver = self.solver.as_ref();
                let beside = solver.and_then(|of| of.beside.get(&asked.document));
                beside.copied().unwrap_or(DOCUMENT)
            }
        };
        let stays = matches!(&answer, Answer::Reply(reply) if reply.stays());
        if is_visits {
            self.reels.came(asked, &answer);
        }
        let worker = self.worker(is_visits).as_mut();
        let document = worker.and_then(|worker| worker.answer(asked, answer, took, (&page, root)));
        if !is_visits {
            return document;
        }
        if let Some(document) = document {
            self.inner.insert(document, root);
        }
        if let Some(frame) = asked.frame.as_ref().filter(|_| !stays) {
            let by = asked.document;
            (self.stands).comes(frame.window, by, document, Instant::now());
        }
        document
    }

    /// The outcome of a request of the visit's, whose reply a script may have a cache keep.
    fn has_head(&mut self, owed: &Owed, outcome: &Outcome) {
        if !owed.who.is_visits {
            return;
        }
        if let Some(head) = requests::kept_head(&owed.asked, outcome) {
            let brought = match outcome {
                Outcome::Response(of) => Brought {
                    is_credentialed: of.is_credentialed,
                    is_far: of.timing.is_far(),
                    delivery: of.timing.delivery(),
                },
                _ => Brought {
                    is_credentialed: true,
                    is_far: false,
                    delivery: Delivery::Server,
                },
            };
            let own = self.visit.as_ref();
            let own = own.map(|of| of.record(owed.asked.document, &self.document).origin());
            let from = Url::parse(&head.address, None).map(|of| origin_of_url(&of));
            let had = Had {
                is_far: own != from.as_ref(),
                head,
                brought,
            };
            self.heads.insert(owed.asked.request.0, had);
            if self.heads.len() > HEADS {
                self.heads.pop_first();
            }
        }
    }

    /// Whether the body of a reply that is to be kept is still to come, of one that the renderer has not itself.
    fn waits_for_body(&self, does: &Does) -> bool {
        let Does::Puts { entries, .. } = does else {
            return false;
        };
        entries.iter().any(|new| match &new.of {
            Of::Reply { request } => self.opaque_bodies.of(request.0) == Opaque::Comes,
            _ => false,
        })
    }

    /// The same with the zone's own word of each reply in it. Nothing is kept of what names one that it has none of.
    fn with_heads(&self, does: &Does) -> Result<Does, caches::Done> {
        let Does::Puts { cache, entries } = does else {
            return Ok(does.clone());
        };
        let is_part = |new: &caches::New| match &new.of {
            Of::Reply { request } => {
                let head = self.heads.get(&request.0).map(|had| &had.head);
                head.is_some_and(|of| of.kind == caches::Kind::Opaque && of.status == 206)
            }
            _ => false,
        };
        if entries.iter().any(is_part) {
            return Err(caches::Done::IsPart);
        }
        let new = |new: &caches::New| {
            let mut body = new.body.clone();
            let of = match &new.of {
                Of::Reply { request } => {
                    let head = self.heads.get(&request.0)?.head.clone();
                    if head.kind == caches::Kind::Opaque {
                        let Opaque::Is(bytes) = self.opaque_bodies.of(request.0) else {
                            return None;
                        };
                        body = Some(Bytes::new(bytes)?);
                    }
                    Of::Made { head }
                }
                // A server's reply has the number of its request, or that of its entry.
                Of::Made { head } if !is_a_scripts(head) => return None,
                of => of.clone(),
            };
            let (address, headers) = (new.address.clone(), new.headers.clone());
            Some(caches::New {
                address,
                headers,
                of,
                body,
            })
        };
        let entries = entries.iter().map(new).collect::<Option<Vec<_>>>();
        let entries = entries.and_then(List::new).ok_or(caches::Done::Apart)?;
        let cache = *cache;
        Ok(Does::Puts { cache, entries })
    }

    /// The visit wants the socket of this request no more.
    fn drops(&mut self, request: Request, zone: &mut Zone<'_>) {
        if let Some(is_dropped) = self.sockets.asked.get_mut(&request) {
            *is_dropped = true;
        }
        let Some(id) = self.sockets.of(request) else {
            return;
        };
        zone.fetch.drop_socket(zone.net, id);
        let socket = self.sockets.all.remove(&id).expect("just seen");
        if !socket.is_open {
            self.sockets.is_shaken(false);
            return self.has_none(socket, Answer::Unsent);
        }
        if let Some(visit) = &mut self.visit {
            visit.open -= 1;
        }
    }

    /// No connection came of the request of the visit that this was to be the socket of.
    fn has_none(&mut self, socket: Socket, answer: Answer) {
        let took = took(socket.since);
        self.replay
            .answered(socket.place, answer.clone(), took, None);
        self.answers(true, &socket.asked, answer, took);
    }

    /// This came of the document, which has its moment in both renderers. The solver goes on with one that the person left: they asked for it,
    /// and what it holds is what is solved.
    fn reads_on(&mut self, send: u64, event: &FromStream, zone: &mut Zone<'_>) {
        let at = self.at(Instant::now());
        // One that was cut off ends where it does, as in Chrome.
        let (bytes, last) = match event {
            FromStream::Bytes(bytes) => (&bytes[..], None),
            FromStream::Ended(length) => (&[][..], Some(length.clone().unwrap_or_default())),
        };
        let workers = self.visit.iter_mut().chain(&mut self.solver);
        workers.for_each(|of| of.reads(DOCUMENT, at, bytes, last));
        self.body.extend_from_slice(bytes);
        if let Some(length) = last {
            (self.stream, self.length) = (None, length);
        } else {
            zone.fetch.stream_taken(zone.net, send, bytes.len());
        }
    }

    /// Lets go of the sockets and the streams of a renderer that is no more.
    fn lets_go(&mut self, zone: &mut Zone<'_>) {
        let is_gone = |of: &Worker| of.state == State::Ends;
        let mut workers = self.visit.iter().chain(&self.solver);
        if workers.all(is_gone)
            && let Some(send) = self.stream.take()
        {
            zone.fetch.drop_stream(zone.net, send);
        }
        for send in std::mem::take(&mut self.dropped) {
            zone.fetch.drop_stream(zone.net, send);
        }
        for is_visits in [true, false] {
            if self.worker(is_visits).as_ref().is_none_or(is_gone) {
                let all = self.streams.take_of(is_visits);
                all.into_iter()
                    .for_each(|send| zone.fetch.drop_stream(zone.net, send));
            }
        }
        if self.visit.as_ref().is_none_or(is_gone) {
            for id in std::mem::take(&mut self.sockets.all).into_keys() {
                zone.fetch.drop_socket(zone.net, id);
            }
        }
    }

    fn hears(&mut self, id: u64, event: FromSocket) {
        let socket = self.sockets.all.get_mut(&id).expect("it is of this page");
        let is_first = !std::mem::replace(&mut socket.is_open, true);
        let all = socket.hears(event);
        let (request, place, took) = (socket.asked.request, socket.place, took(socket.since));
        if is_first {
            self.sockets.is_shaken(all != [Hears::Failed]);
        }
        let is_over = all.last().is_some_and(Hears::is_last);
        let over = is_over.then(|| self.sockets.all.remove(&id).expect("just seen"));
        if let (true, Some(socket)) = (is_first, over) {
            return self.has_none(socket, Answer::Failed);
        }
        if let Some(visit) = &mut self.visit {
            visit.open -= usize::from(is_over);
        }
        for hears in all {
            // How far the server is with the page's messages is the visit's alone.
            if self.has_solver() && !matches!(hears, Hears::Read { .. }) {
                self.replay.hears(place, Came::Socket(hears.clone()), took);
            }
            if let Some(visit) = &mut self.visit {
                visit.hears(request, Came::Socket(hears), took);
            }
        }
    }

    /// Whether a solver goes the ways of the visit after it, or may come to.
    fn has_solver(&self) -> bool {
        let is_open = |again: &Again| again.unless.is_some();
        self.solver.is_some()
            || self.replay.is_kept()
            || self.solved_with.as_ref().is_some_and(is_open)
    }

    fn worker(&mut self, is_visits: bool) -> &mut Option<Worker> {
        match is_visits {
            true => &mut self.visit,
            false => &mut self.solver,
        }
    }

    /// Takes what one of the two said. Why it ends, where it was to go on. Which of them may say what, the conversation judged
    /// (host/renderer/src/conversation.rs).
    fn takes(
        &mut self,
        who: Who,
        event: Event,
        zone: &mut Zone<'_>,
        heard: &mut Heard,
    ) -> Option<String> {
        let is_visits = who.is_visits;
        let speaks = match &event {
            Event::Asked(asked) => Some(asked.document),
            Event::Long(document, long) => match &**long {
                // What became of a window is said by whichever document is there.
                Long::Did { did, .. } if !matches!(did, Did::Windows { .. }) => Some(*document),
                _ => None,
            },
            _ => None,
        };
        let speaks = speaks.filter(|_| is_visits);
        if speaks.is_some_and(|by| !self.stands.hears(by, Instant::now())) {
            self.refuses_left(event, heard);
            return None;
        }
        // The solver's run of the visit's path is not the visit.
        let on = |on: On| match on {
            On::Visit | On::VisitToo if !is_visits => On::Other,
            on => on,
        };
        let worker = self.worker(is_visits);
        let worker = worker.as_mut().expect("a renderer that did not end");
        if let Event::Long(_, long) = &event
            && matches!(**long, Long::Record { .. } | Long::Finding { .. })
        {
            worker.news = worker.done;
        }
        let said = match event {
            Event::Said(ToHost::Gap {
                what, of, on: at, ..
            }) => Said::Gap(rows::gap(&what, &of), on(at)),
            Event::Said(ToHost::Threw { what, on: at, .. }) => {
                Said::Threw(what.to_string(), on(at))
            }
            Event::Said(ToHost::Resting {
                waits,
                at,
                inputs,
                is_awaited,
                memory,
                done,
                again,
                heard,
                woken,
                ..
            }) => {
                let worker = self.worker(is_visits).as_mut().expect("just seen");
                worker.room.did(waits == Waits::Memory, done, again);
                worker.done = done;
                worker.heard = [heard, woken];
                worker.taken = inputs;
                worker.settled.rests(&waits, (inputs, is_awaited), at);
                let has_all = inputs == worker.inputs;
                (worker.holds, worker.at) = (memory, at);
                let is_full = waits == Waits::Memory;
                worker.rests(if has_all || is_full {
                    waits
                } else {
                    Waits::Paths
                });
                if is_visits {
                    self.replay.passes(at);
                }
                return None;
            }
            Event::Said(ToHost::Moves { at, .. }) => {
                let worker = self.worker(is_visits).as_mut().expect("just seen");
                worker.moves = Some(at);
                return None;
            }
            Event::Said(ToHost::Drawn { document, frame }) => {
                self.frames.push_back((document, frame));
                return None;
            }
            Event::Said(ToHost::Film {
                document,
                film,
                does,
            }) => {
                self.reels.does(document, film, does);
                return None;
            }
            Event::Said(ToHost::IsDrawn {
                document,
                number,
                frame,
            }) => {
                self.drawn.push((document, number, frame));
                return None;
            }
            Event::Said(ToHost::Socket { request, says }) => {
                match (says, self.sockets.of(request)) {
                    (Says::Drops, _) => self.drops(request, zone),
                    (says, Some(id)) => {
                        let socket = self.sockets.all.get_mut(&id).expect("just seen");
                        socket.does(zone.net, id, says);
                    }
                    // The network process ended it meanwhile, and the renderer hears that.
                    (_, None) => {}
                }
                return None;
            }
            Event::Said(ToHost::Cancel { request }) => {
                self.cancels(request, zone, heard);
                return None;
            }
            Event::Said(ToHost::Taken { request, bytes }) => {
                if let Some(send) = self.streams.of(request) {
                    zone.fetch.stream_taken(zone.net, send, bytes as usize);
                }
                return None;
            }
            Event::Said(ToHost::Crashed { what }) => {
                worker.crashed = Some(what.to_string());
                return None;
            }
            Event::Said(ToHost::AskFace { ask, question }) => {
                worker.open += 1;
                heard.fonts.push(font_service::Asked::Face(ask, question));
                return None;
            }
            Event::Said(ToHost::AskFont { file }) => {
                worker.open += 1;
                heard.fonts.push(font_service::Asked::Bytes(file));
                return None;
            }
            Event::Said(ToHost::FrameGone { request, .. }) => {
                if let Some(Far::Is(root, _) | Far::Moves(root)) = self.far.remove(&request) {
                    heard.left.push(root);
                }
                return None;
            }
            Event::Said(ToHost::FrameSized {
                request,
                size,
                zoom,
                owner,
                ..
            }) => {
                match self.far.remove(&request) {
                    Some(Far::Comes(mut framed)) => {
                        framed.sized = (size, zoom, owner);
                        heard.framed.push(*framed);
                        self.far.insert(request, Far::Nothing);
                    }
                    Some(Far::Is(root, loads)) => {
                        heard.sized.push((root, (size, zoom, owner)));
                        self.far.insert(request, Far::Is(root, loads));
                    }
                    Some(Far::Moves(root)) => {
                        heard.sized.push((root, (size, zoom, owner)));
                        self.far.insert(request, Far::Is(root, None));
                        self.far_is_loaded(request, 0);
                    }
                    was => self.far.extend(was.map(|was| (request, was))),
                }
                return None;
            }
            Event::Said(message) => unreachable!("{message:?} is a part of a request"),
            Event::Asked(asked) => {
                worker.open += 1;
                return match self.asks(who, asked, zone) {
                    Ok(owed) => {
                        heard.owed.extend(owed);
                        None
                    }
                    Err(why) => self.breaks(is_visits, &why),
                };
            }
            Event::Long(document, long) => match *long {
                Long::Record { record } => {
                    worker.told.entry(document).or_default().record(&record);
                    let asked = record.asked.and_then(|number| self.asked.get(&number));
                    let worker = if is_visits { &self.visit } else { &self.solver };
                    let told = &worker.as_ref().expect("just seen").told;
                    let none = Told::default();
                    let told = told.get(&document).unwrap_or(&none);
                    let row = self.solved(|of| rows::record(of, &record, asked, told));
                    Said::Record(self.said_by(who, document, &record, row))
                }
                Long::Better { record, hole } => {
                    let told = worker.told.get_mut(&document);
                    let record = told.and_then(|told| told.better(record, hole).cloned())?;
                    let asked = record.asked.and_then(|number| self.asked.get(&number));
                    let worker = if is_visits { &self.visit } else { &self.solver };
                    let told = &worker.as_ref().expect("just seen").told[&document];
                    let row = self.solved(|of| rows::record(of, &record, asked, told));
                    Said::Record(self.said_by(who, document, &record, row))
                }
                Long::Attacked { record, run } => {
                    let row = worker.told.get(&document)?.row_of(record)?;
                    let run = self.solved(|of| rows::attacked(of, &run))?;
                    Said::Attacked(row, Box::new(run))
                }
                Long::Proposes { of } => {
                    if !of.with.iter().all(|with| self.heard_of.contains(with)) {
                        return self.breaks(is_visits, "a message behind one that it did not have");
                    }
                    heard.proposes.push(of);
                    return None;
                }
                Long::Unled { record, by_person } => {
                    Said::Unled(worker.told.get(&document)?.row_of(record)?, by_person)
                }
                Long::Composed { number, end } => match self.composed(document, number, &end) {
                    Some(composed) => Said::Composed(number, composed),
                    None => return self.breaks(is_visits, "a request that nobody has made again"),
                },
                Long::Text { text } => {
                    worker.told.entry(document).or_default().text(&text);
                    return None;
                }
                Long::Question { question } => {
                    worker.told.entry(document).or_default().question(&question);
                    return None;
                }
                // A document that a frame of it is to show comes with no moment, so neither do the windows.
                Long::Did {
                    did: Did::Windows { change },
                    ..
                } => {
                    heard.windows.push((document, change));
                    return None;
                }
                Long::Did {
                    did:
                        Did::FrameStands {
                            window,
                            address,
                            text,
                            replaces,
                        },
                    ..
                } => {
                    let made = (window, address.to_string(), text.to_vec());
                    let done = self.has_made(document, made, replaces);
                    return done.err().and_then(|why| self.breaks(is_visits, &why));
                }
                // Nor do the pieces of a file, which goes on when the page is left.
                Long::Did {
                    did: Did::Saves { file },
                    ..
                } => {
                    heard.saved.push((document, file));
                    return None;
                }
                Long::Did { at, did } => {
                    if let Some(seen) = seen::kept(&did).filter(|_| is_visits) {
                        self.tells_of_visit(&seen.bytes());
                    }
                    let done = self.did(document, at, did);
                    return done.err().and_then(|why| self.breaks(is_visits, &why));
                }
                Long::Finding { finding } => {
                    let done = worker.done;
                    let Some(row) = self.solved(|of| rows::finding(of, &finding)) else {
                        eprintln!(
                            "[host] @FINDINGREFUSED {}",
                            json_object!("url": self.document.url(), "why": "its attack opens no page of the web")
                        );
                        return None;
                    };
                    Said::Found(Box::new(row), done)
                }
            },
            Event::Broke(broken) => return self.breaks(is_visits, &format!("{broken:?}")),
            Event::Ended(exit) => {
                let why = worker.ended(&exit);
                let left = std::mem::take(&mut worker.composes).into_iter();
                (heard.said).extend(left.map(|number| Said::Composed(number, Composed::Gone)));
                *self.worker(is_visits) = None;
                return why;
            }
        };
        heard.said.push(said);
        None
    }

    /// A script of a document that is gone did this. As in Chrome 159 nothing comes of it: a request fails, and a dialog is not shown.
    fn refuses_left(&mut self, event: Event, heard: &mut Heard) {
        let visit = self.visit.as_mut().expect("the visit said it");
        match event {
            Event::Asked(asked) => {
                visit.open += 1;
                self.among.remove(&asked.request);
                let place = self.replay.makes((*asked).clone());
                self.replay.answered(place, Answer::Failed, 0, None);
                self.answers(true, &asked, Answer::Failed, 0);
            }
            Event::Long(_, long) => {
                if let Long::Did { did, .. } = *long {
                    match did {
                        Did::Asks { number, .. } => heard.unasked.push(number),
                        Did::Posts { post } => heard.unposted.push(post),
                        _ => {}
                    }
                }
            }
            _ => unreachable!("no other is a document's"),
        }
    }

    fn breaks(&mut self, is_visits: bool, why: &str) -> Option<String> {
        self.worker(is_visits).as_mut()?.breaks(why)
    }

    /// When the visit would go on with more work, by the page's clock, where the zone has room for what it does.
    fn due(&self) -> Option<u32> {
        let has_room = self.acts.len() < AHEAD && self.acts_size < AHEAD_BYTES / 2;
        let visit = self.visit.as_ref();
        visit.filter(|_| has_room && !self.is_frozen)?.due()
    }

    /// When the page's own clock has so many milliseconds.
    fn moment(&self, at: u32) -> Instant {
        self.began + Duration::from_millis(at.into())
    }

    /// How many milliseconds the page's own clock may have now.
    fn at(&self, now: Instant) -> u32 {
        let since = now.saturating_duration_since(self.began).as_millis();
        u32::try_from(since).unwrap_or(u32::MAX)
    }

    /// Keeps what the visit did until its moment. The zone's record of a document follows its address, which stays in its origin:
    /// HTML §7.2.5 "can have its URL rewritten". Why not, where no page of ours comes to that.
    fn did(&mut self, document: Document, at: u32, mut did: Did) -> Result<(), String> {
        let visit = self.visit.as_mut().expect("the visit did it");
        let record = match document {
            DOCUMENT => &mut self.document,
            document => visit
                .frames
                .get_mut(&document)
                .expect("it is one of a frame"),
        };
        if let Did::Entry { address, .. } = &mut did {
            let is = Url::parse(address, None).ok_or("an address that is none")?;
            let was = Url::parse(record.url(), None).expect("the zone's record has a URL");
            if !is_near(&is, &was) {
                return Err(format!("a page of {was} that stands at {is}"));
            }
            // As the zone spells it, since the renderer's text may seem another.
            *address = Str::new(is.as_str()).ok_or("an address longer than any")?;
            record.place = record.place.at(is.to_string());
        }
        if let Did::Leaves { to } = &did {
            let headers = to.headers.iter();
            let headers: Vec<_> = headers.map(|of| (&of.name[..], &of.value[..])).collect();
            if !shapes::is_form(&to.method, &headers, to.body.is_some()) {
                return Err(format!("a navigation by {:?} with {headers:?}", to.method));
            }
            if shapes::posts_in_sandbox(&to.method, record.sandbox) {
                return Err("a form that the sandbox forbids".to_owned());
            }
        }
        let record = record.clone();
        if let Did::Cursor { name } = &did
            && cursor(name).is_none()
        {
            return Err(format!("the cursor {:?}", &name[..]));
        }
        self.is_anew &= document != DOCUMENT || did != Did::Loaded;
        self.replay.passes(at);
        self.acts_size += size(&did);
        if self.acts_size > AHEAD_BYTES {
            return Err("more than the zone keeps of what is to come".to_owned());
        }
        self.acts.push_back((at, document, did, record));
        Ok(())
    }

    fn solved<T>(&self, row: impl FnOnce(&Solved<'_>) -> T) -> T {
        row(&Solved {
            address: self.document.url(),
            partition: &serialized_origin(self.document.origin()),
            is_for_own_site: self.is_for_own_site,
            reached: self.reached,
        })
    }

    /// A renderer asks for something: a visit of the zone's fetch at once, and the solver on that path of what the visit was given.
    fn asks(
        &mut self,
        who: Who,
        mut asked: Box<Asked>,
        zone: &mut Zone<'_>,
    ) -> Result<Option<(FetchId, Owed)>, String> {
        if self.is_own {
            return Err("a page of the browser's own asks for nothing".to_owned());
        }
        if who.is_visits && asked.destination == Destination::Document {
            return Err("a window of the zone's own by a request".to_owned());
        }
        if asked.mode == Mode::Navigate && asked.frame.is_none() && !self.may_navigate(&asked) {
            return Err(format!("a navigation of nothing to {}", asked.address));
        }
        let frame = asked.frame.as_ref().filter(|_| who.is_visits);
        let goes = frame.map(|of| (of.window, of.goes)).filter(|of| of.1 != 0);
        let is_frames = frame.is_some();
        let mut how = (frame.is_some_and(|of| of.replaces), None);
        let mut by = None;
        if let Some((window, number)) = goes {
            let going = self.goes.remove(&window);
            let Some(going) = going.filter(|of| of.number == number) else {
                // It goes to another place by now.
                self.replay.makes((*asked).clone());
                self.answers(true, &asked, requests::stays(&asked, None), 0);
                return Ok(None);
            };
            how.0 |= going.to.replaces || going.is_reload;
            how.1 = going.back.clone();
            by = Some(going.asks(&mut asked));
        }
        if is_frames {
            let own = self.visit.as_ref().expect("it asks");
            let own = own.record(asked.document, &self.document);
            let coming = Coming::of(&asked, by.as_ref().unwrap_or(own).clone(), how);
            self.coming.insert(asked.request, coming);
        }
        let of = format!("{:?} {}", asked.destination, asked.address);
        self.fates
            .insert((who.is_visits, asked.request.0), (of, "is open"));
        if who.is_visits {
            self.replay.passes(asked.at);
            let place = self.replay.makes(replay::summed(&asked));
            return self.fetches((who, by), asked, Some(place), zone);
        }
        let of = AskedFor {
            destination: requests::destination(&asked.destination),
            is_prefetch: asked.is_prefetch,
            credentials: asked.credentials.clone(),
        };
        self.asked.insert(asked.request.0, of);
        if asked.way.forced || asked.way.pinned {
            return self.fetches((who, None), asked, None, zone);
        }
        let is_workers = asked.destination == Destination::SharedWorker;
        if is_workers || self.workers.of.contains_key(&asked.document) {
            self.workers.waits.push(replay::summed(&asked));
            return Ok(None);
        }
        if asked.own.is_some() {
            // Of what it would put there no more is needed than what tells it from another: a solver keeps nothing.
            self.replay.asks(Box::new(replay::summed(&asked)));
            return Ok(None);
        }
        if !requests::is_far(&asked, &self.document) {
            let from = (&self.document, self.namer_of(who, &asked)?);
            requests::request(&asked, from, false, self.began, zone.opaque())?;
        }
        self.replay.asks(asked);
        Ok(None)
    }

    /// The style sheet or the script that a request says it is named by.
    fn namer_of(&self, who: Who, asked: &Asked) -> Result<Option<&Namer>, String> {
        let Some(by) = asked.by else {
            return Ok(None);
        };
        let place = (who.is_visits, by.0);
        let why = || {
            let whose = if who.is_visits { "visit" } else { "solver" };
            let (of, fate) = match self.fates.get(&place) {
                Some((of, fate)) => (&of[..], *fate),
                None => ("nothing", "was never asked for"),
            };
            let (address, to) = (&asked.address, &asked.destination);
            let (own, by) = (asked.request.0, by.0);
            format!(
                "the {whose}'s request {own}, {to:?} {address}, by request {by}, which was for {of} and {fate}"
            )
        };
        self.namers.get(&place).map(Some).ok_or_else(why)
    }

    /// Begins the fetch for a request, which leaves when real time comes to the moment that the page's clock had: that clock may
    /// be ahead, and no server is asked sooner than a browser would.
    fn fetches(
        &mut self,
        (who, by): (Who, Option<DocumentRecord>),
        asked: Box<Asked>,
        place: Option<usize>,
        zone: &mut Zone<'_>,
    ) -> Result<Option<(FetchId, Owed)>, String> {
        let is_script = match asked.destination {
            Destination::ServiceWorker => true,
            Destination::Script => asked.mode == Mode::NoCors,
            _ => false,
        };
        if asked.own.is_some() || self.is_service && is_script {
            self.keeps.push_back(Owed {
                who,
                asked,
                place,
                since: Instant::now(),
            });
            return Ok(None);
        }
        self.asks_server((who, by), asked, place, zone)
    }

    /// Fetch §5.4 "new Request(input, init)" has no page make a request of this mode: a service worker has that of a navigation in its scope, and may
    /// ask for it as it was, which goes nowhere but to its own origin.
    fn may_navigate(&self, asked: &Asked) -> bool {
        let is_own = |url: Url| origin_of_url(&url) == *self.document.origin();
        self.is_service
            && asked.redirect != Redirect::Follow
            && Url::parse(&asked.address, None).is_some_and(is_own)
    }

    fn asks_server(
        &mut self,
        (who, by): (Who, Option<DocumentRecord>),
        asked: Box<Asked>,
        place: Option<usize>,
        zone: &mut Zone<'_>,
    ) -> Result<Option<(FetchId, Owed)>, String> {
        if !who.is_visits && requests::is_far(&asked, &self.document) {
            // It is recorded, and nobody loads it.
            self.answers(false, &asked, Answer::Elsewhere, 0);
            let solver = self.solver.as_mut().expect("it asks");
            solver.frame_loads(asked.request, 0);
            return Ok(None);
        }
        if asked.frame.is_some() && who.is_visits && !requests::is_served(&asked.address) {
            let opaque = zone.opaque();
            let among = self.among.remove(&asked.request);
            let container = self.container(who, &asked, among.as_ref());
            let container = container.expect("it asks");
            let container = Container {
                by: by.as_ref(),
                ..container
            };
            let came = container.has_itself(&asked, opaque);
            let place = place.expect("the visit's own");
            let address = asked.address.clone();
            self.shows_far(who, (&*asked, place, address), came, 0);
            return Ok(None);
        }
        // The visit asked by the person's clock. So what came of it has the moment that it came at, as the bytes of a document do, and the page hears
        // both in the order that they came in.
        let since = match who.is_visits {
            true => self.moment(asked.at),
            false => Instant::now().max(self.moment(asked.at)),
        };
        let worker = match who.is_visits {
            true => self.visit.as_ref(),
            false => self.solver.as_ref(),
        };
        let worker = worker.expect("a renderer that asks");
        let record = worker.record(asked.document, &self.document);
        // What is around the frame is the same, whoever has it go there.
        let among = self.among.get(&asked.request);
        let by = among.map(|among| DocumentRecord {
            is_cross_site: worker.record(among.root, &self.document).is_cross_site,
            prohibits_mixed: worker.record(among.root, &self.document).prohibits_mixed,
            ..by.as_ref().unwrap_or(record).clone()
        });
        let from = (by.as_ref().unwrap_or(record), self.namer_of(who, &asked)?);
        let request = requests::request(&asked, from, who.is_visits, since, zone.opaque())?;
        let mut request = request;
        let is_told = |of: &&String| self.events.values().any(|told| told.referrer == **of);
        if let Some(referrer) = asked.referrer.as_ref().filter(is_told) {
            request.referrer = Some(referrer.clone());
        }
        let told = self.events.values().flat_map(|told| &told.headers);
        for (name, value) in told {
            let is_it = |(own, of): &(Vec<u8>, Vec<u8>)| {
                own.eq_ignore_ascii_case(name.as_bytes()) && of == value
            };
            request.page_headers.retain(|of| !is_it(of));
        }
        let mut told = self.events.values().filter_map(|of| of.navigation.as_ref());
        let is_it = |of: &&Navigation| of.is(&asked.method, &asked.address);
        let is_navigation = asked.mode == Mode::Navigate && asked.frame.is_none();
        if let Some(navigation) = told.find(is_it).filter(|_| is_navigation) {
            let how = (request.streams, since);
            let fetch = zone.fetch.begin_navigation(zone.net, navigation, how);
            let owed = Owed {
                who,
                asked,
                place,
                since,
            };
            return Ok(Some((fetch, owed)));
        }
        // Chrome's FrameLoadType::kReloadBypassingCache, whose documents ask for all with FetchCacheMode::kBypassCache until they are loaded.
        if self.is_anew && who.is_visits && request.cache_mode == CacheMode::Default {
            request.cache_mode = CacheMode::Reload;
        }
        request.is_behind = who.is_visits && !self.acts.is_empty();
        request.budget = (!who.is_visits).then(|| self.budget.clone());
        if let Some(among) = among {
            request.around = among.origins.clone();
        }
        if let Some(coming) = self.coming.get(&asked.request).filter(|_| who.is_visits) {
            request.way = coming.way.clone();
        }
        if let (Destination::Socket, Some(place)) = (&asked.destination, place) {
            let Some(delay) = self.sockets.delay(since, random()) else {
                // Chrome's ERR_INSUFFICIENT_RESOURCES.
                self.has_none(Socket::new(asked, place, since), Answer::Failed);
                return Ok(None);
            };
            request.not_before = since + delay;
            self.sockets.asked.insert(asked.request, false);
        }
        let site = match asked.destination {
            // The window of a tab, whose document is the outermost, so its cookies are those of its own site, also where the page that opens it stands in one of
            // another. Chrome sends them so at a click. This one is of a solver's path, whose click nobody made; the visit has such a window only behind an act of the
            // person's (`window::may_open`).
            Destination::Document => Site::of_origin(record.origin()),
            _ => self.site(asked.document).clone(),
        };
        let site = Some(site);
        let fetch = zone.fetch.begin(zone.net, request, site);
        let owed = Owed {
            who,
            asked,
            place,
            since,
        };
        Ok(Some((fetch, owed)))
    }
}

#[cfg(test)]
mod tests {
    use super::{LEAST, LOOKED, Room, Settled, Waits, most, part, share};

    #[test]
    fn a_page_with_a_frame_due_without_end_is_through_with_a_press_too() {
        let mut of = Settled::default();
        let time = |at| Waits::Time { at };
        of.rests(&Waits::Paths, (1, false), 1000);
        of.rests(&time(1016), (2, true), 1000);
        of.rests(&time(1300), (2, true), 1200);
        assert!(!of.has(2), "the frame that shows it is late");
        of.rests(&time(1316), (2, false), 1300);
        of.rests(&time(1332), (3, false), 1316);
        assert!(!of.has(2), "its next frame is due soon");
        of.rests(&time(1366), (3, false), 1350);
        assert!(of.has(2) && !of.has(3), "the third came later");
        of.rests(&time(1500), (3, false), 1366);
        assert!(of.has(3), "nothing is due soon");
        of.rests(&Waits::Nothing, (5, false), 1370);
        assert!(of.has(5) && !of.has(6));
    }

    #[test]
    fn the_solvers_share_a_part_of_the_machine_and_no_more_than_it_has_left() {
        const GIB: u64 = 1 << 30;
        assert_eq!(share(32 * GIB, 30 * GIB), 8 * GIB);
        assert_eq!(share(32 * GIB, 2 * GIB), 2 * GIB);
        assert_eq!(most(2 * GIB), 17);
        assert_eq!([GIB / 16, GIB / 32].map(most), [1, 0]);
    }

    #[test]
    fn memory_is_too_little_where_half_of_the_work_makes_paths_again() {
        let mut room = Room {
            may: 100,
            ..Room::default()
        };
        room.did(false, LOOKED - 1, LOOKED - 1);
        assert!(room.is_enough(1), "it was not looked at yet");
        room.did(false, 2 * LOOKED, LOOKED / 2);
        assert!(room.is_enough(1), "a quarter went there");
        room.did(false, 3 * LOOKED, LOOKED);
        assert!(!room.is_enough(100) && room.is_enough(101));
        room.too_few = None;
        room.did(true, 3 * LOOKED, LOOKED);
        assert!(!room.is_enough(100), "its paths take all");
        let gives = [(100, 100), (90, 80), (91, 80), (20, 80)];
        let gives = gives.map(|(holds, part)| room.is_too_much(holds, part));
        assert_eq!(gives, [false, false, true, false]);
    }

    #[test]
    fn the_solver_of_the_page_in_view_has_half() {
        const GIB: u64 = 1 << 30;
        assert_eq!(part(4 * GIB, 1, Some(true)), 4 * GIB);
        assert_eq!(part(4 * GIB, 5, Some(true)), 2 * GIB);
        assert_eq!(part(4 * GIB, 5, Some(false)), GIB / 2);
        assert_eq!(part(4 * GIB, 4, None), GIB);
        for all in [LEAST, 3 * LEAST, 5 * GIB / 3] {
            let live = most(all);
            assert!(live == 1 || part(all, live, Some(false)) >= LEAST);
        }
    }
}
