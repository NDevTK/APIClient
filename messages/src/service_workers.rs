//! Service Workers: what the zone, which has the registrations, and the renderers say to each other of them (docs/renderer-design.md §12). What a script
//! does to a registration is a request (`own::Own`) that has a `Does` and whose answer is a `Done`: it never leaves the zone. What
//! becomes of one is told each document of its storage key (`Stores::Workers`). The worker has a renderer of its own, which hears an `Event` and says
//! what came of it.

use crate::caches::{Head, Header};
use crate::field::{choice, record, whole};
use crate::requests::{Cache, Credentials, Mode, Policy, Redirect};
use crate::routes::{self, Route};
use crate::visit::{LONGEST, NavigationType, PIECE};
use crate::windows::Navigable;
use crate::{Bytes, List, Request, Str, ToRenderer};

type Address = Str<{ ToRenderer::ADDRESS }>;

/// How many registrations one storage key may have, and how many of its clients a worker is told of. A page that makes more has its next one fail.
///
/// A placeholder: what real sites make was not measured.
pub const MOST: usize = 1024;

choice! {
    /// §3.1.3 state. "Parsed" is for the worker itself alone, as its script runs for the first time.
    #[derive(Copy, PartialOrd, Ord)]
    pub enum State {
        Installing = 1,
        Installed = 2,
        Activating = 3,
        Activated = 4,
        Redundant = 5,
        Parsed = 6,
    }
}

record! {
    pub struct Worker {
        /// No other worker or registration of its storage key has it.
        pub number: u32,
        pub address: Address,
        pub state: State,
    }
}

choice! {
    /// §2.3 "update via cache mode".
    #[derive(Copy)]
    pub enum ViaCache {
        Imports = 1,
        All = 2,
        None = 3,
    }
}

record! {
    /// §2.3 "navigation preload enabled flag" and "navigation preload header value".
    pub struct Preload {
        pub is_enabled: bool,
        pub value: Bytes<{ ToRenderer::HEADER_NAME }>,
    }
}

record! {
    pub struct Registration {
        pub number: u32,
        pub scope: Address,
        pub via_cache: ViaCache,
        pub installing: Option<Worker>,
        pub waiting: Option<Worker>,
        pub active: Option<Worker>,
        pub preload: Preload,
    }
}

/// `Client.id`, by which a worker names a document.
pub type Id = Str<64>;

choice! {
    /// §4.2.4 type.
    #[derive(Copy)]
    pub enum Kind {
        Window = 1,
        Worker = 2,
        SharedWorker = 3,
    }
}

record! {
    /// §4.2 Client, as it was when somebody looked.
    pub struct Client {
        pub id: Id,
        pub address: Address,
        pub kind: Kind,
        /// Whether the document is in a frame.
        pub is_nested: bool,
        pub is_hidden: bool,
        pub is_focused: bool,
    }
}

choice! {
    /// What a script does.
    pub enum Does {
        /// Which registrations there are.
        Finds = 1,
        /// §3.4.3 register().
        Registers { address: Address, scope: Address, is_module: bool, via_cache: ViaCache, } = 2,
        /// §3.2.8 update().
        Updates { registration: u32, } = 3,
        /// §3.2.9 unregister().
        Unregisters { registration: u32, } = 4,
        /// §3.6 enable() and disable(), and setHeaderValue().
        Preloads { registration: u32, is_enabled: bool, } = 5,
        SetsPreload { registration: u32, value: Bytes<{ ToRenderer::HEADER_NAME }>, } = 6,
        /// §4.1.4 skipWaiting() of the worker that asks.
        SkipsWaiting = 7,
        /// §4.3.4 claim() of the same.
        Claims = 8,
        /// §4.3.1 get().
        Names { client: Id, } = 9,
        /// §4.3.2 matchAll(), of one kind or of all, and also of those that the worker does not serve.
        Matches { kind: Option<Kind>, is_of_all: bool, } = 10,
        /// §4.2.11 navigate().
        Navigates { client: Id, address: Address, } = 11,
        /// The request of this event, sent beside it: see `Beside`. No `Done` is its answer but the reply of the server.
        Ahead { number: u32, } = 12,
        /// §4.5.1 addRoutes() of the worker that asks.
        Routes { routes: List<Route, { routes::MOST }>, } = 13,
    }
}

choice! {
    /// Which exception a promise is rejected with.
    #[derive(Copy)]
    pub enum Error {
        Type = 1,
        Security = 2,
        Abort = 3,
        InvalidState = 4,
        NotFound = 5,
    }
}

choice! {
    /// What came of a `Does`.
    pub enum Done {
        Found { registrations: List<Registration, MOST>, } = 1,
        /// Of `Registers` and `Updates`: the document was told of the registration of this number before. What it is told behind this comes behind a
        /// `Change::Answered` of the same number, which is greater with each.
        Has { registration: u32, answer: u32, } = 2,
        /// Of the others: whether there was one to do it with.
        Did { is: bool, } = 3,
        Fails { error: Error, why: Str<{ 128 * 1024 }>, } = 4,
        /// Nothing is done: it is no act of the person's visit, or the document may have none.
        Apart = 5,
        /// Of `Names` and `Matches`, and of `Navigates`, with none where what it led to is of another storage key.
        Are { clients: List<Client, MOST>, } = 6,
    }
}

choice! {
    /// What became of a registration.
    pub enum Change {
        /// It is so from now on, or there is one more.
        Is { registration: Registration, } = 1,
        /// §3.2.10 `updatefound` is due at it.
        Finds { registration: u32, } = 2,
        /// The worker is in this state, of which `statechange` tells.
        State { worker: u32, state: State, } = 3,
        /// It is found no more, though a document that it serves has it yet.
        Goes { registration: u32, } = 4,
        /// Its active worker is that of each document that it serves.
        Serves { registration: u32, } = 5,
        /// §4.3.4: the document of this window is served by it from now on.
        Claims { registration: Registration, to: Navigable, } = 6,
        /// What follows became of it behind the `Done::Has` of this number, which the page has or is to have first.
        Answered { answer: u32, } = 7,
    }
}

record! {
    /// What the renderer of a worker opens with.
    pub struct Runs {
        pub worker: Worker,
        pub is_module: bool,
        pub registration: Registration,
    }
}

record! {
    /// §4.6 FetchEvent: a request as the worker has it.
    pub struct Asked {
        pub method: Str<256>,
        pub address: Address,
        pub headers: List<Header, 4096>,
        pub body: Option<Bytes<{ Request::BODY }>>,
        /// The word of `Request.destination`.
        pub destination: Str<32>,
        pub mode: Mode,
        pub credentials: Credentials,
        pub cache: Cache,
        pub redirect: Redirect,
        /// What a server would be told: empty for nothing.
        pub referrer: Address,
        pub policy: Policy,
        pub integrity: Str<{ 8 * 1024 }>,
        pub keepalive: bool,
        /// `Request.isReloadNavigation` and `isHistoryNavigation`.
        pub goes: NavigationType,
    }
}

choice! {
    /// Why a request is sent beside its event.
    #[derive(Copy)]
    pub enum Beside {
        /// §3.6 NavigationPreloadManager: `FetchEvent.preloadResponse` has the reply.
        Preload = 1,
        /// §4.5 "race-network-and-fetch-handler": who asks for `FetchEvent.request` has it.
        Race = 2,
    }
}

choice! {
    /// What the worker is told, by numbers of its own that begin anew with each renderer.
    pub enum Event {
        Installs { number: u32, } = 1,
        Activates { number: u32, } = 2,
        /// `beside`: the request is sent beside the event, of which the worker is to have the reply: `Does::Ahead`.
        Fetches { number: u32, asked: Box<Asked>, client: Str<64>, resulting: Str<64>, beside: Option<Beside>, } = 3,
        /// So many more bytes of what it answered this one with are taken: it sends no more than `AHEAD` that are not.
        Takes { number: u32, bytes: u32, } = 4,
        /// Nobody waits any more for what this one is answered with.
        Drops { number: u32, } = 5,
    }
}

/// How many bytes of the body of an answer may be on their way.
pub const AHEAD: usize = 4 << 20;

choice! {
    /// What a response is, as `caches::Of` has it.
    pub enum Of {
        /// The answer to this request of the worker, as the zone gave it.
        Reply { request: Request, } = 1,
        /// What this entry of a cache has.
        Entry { entry: u32, } = 2,
        /// What a script made.
        Made { head: Head, } = 3,
    }
}

record! {
    /// §2.1 "set of event types to handle", of those that the zone has a use for.
    #[derive(Copy)]
    pub struct Handles {
        pub install: bool,
        pub activate: bool,
        pub fetch: bool,
        /// §2.1 "all fetch listeners are empty flag".
        pub is_empty: bool,
        pub message: bool,
    }
}

choice! {
    /// What the renderer of a worker says of it.
    pub enum Says {
        /// Its script ran, however it ended, and this is what listens.
        Runs { is_good: bool, handles: Handles, } = 1,
        /// Its script did not come, or is none.
        Fails = 2,
        /// All that an event's `waitUntil()` was given is settled, and whether well.
        Ends { number: u32, is_good: bool, } = 3,
        /// No listener answers this request, so it goes on without the worker, or as a network error where one prevented that.
        Passes { number: u32, is_prevented: bool, } = 4,
        /// What answers it. Its body follows, where it has one that the zone has not itself.
        Answers { number: u32, of: Of, has_body: bool, } = 5,
        Body { number: u32, bytes: Bytes<PIECE>, } = 6,
        /// Nothing more comes, and whether that is all of it.
        Whole { number: u32, is_good: bool, } = 7,
        /// What was to answer it is no response, or was rejected.
        FailsFor { number: u32, } = 8,
    }
}

/// `Event` goes in parts of it, with all that `LONGEST` allows and the body of a request.
pub const EVENT: usize = LONGEST + Request::BODY;

whole!(Done Registration);

impl Registration {
    /// §A "Get Newest Worker".
    pub fn newest(&self) -> Option<&Worker> {
        let all = self.installing.as_ref().or(self.waiting.as_ref());
        all.or(self.active.as_ref())
    }
}
