//! What scripts do to the service workers of their storage key, what who runs the page says of them, and what a worker is told and says itself.

pub use crate::caches::does::Of;
pub use crate::request::How;

/// Service Workers §3.1.3 state.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u16)]
pub enum State {
    Installing = 0,
    Installed,
    Activating,
    Activated,
    Redundant,
    /// Of the worker itself, as its script runs for the first time.
    Parsed,
}

/// By the numbers of `State`.
pub const STATES: [&str; 6] = [
    "installing",
    "installed",
    "activating",
    "activated",
    "redundant",
    "parsed",
];

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Worker {
    /// No other worker or registration of the storage key has it.
    pub number: u32,
    pub address: String,
    pub state: State,
}

/// §4.2.4 "type", each by its place.
pub const KINDS: [&str; 3] = ["window", "worker", "sharedworker"];

/// §4.2 Client, as it was when somebody looked.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Client {
    pub id: String,
    pub address: String,
    /// The place in `KINDS`.
    pub kind: u8,
    /// Whether the document is in a frame.
    pub is_nested: bool,
    pub is_hidden: bool,
    pub is_focused: bool,
}

/// §2.3 "update via cache mode", each by its place.
pub const VIA_CACHE: [&str; 3] = ["imports", "all", "none"];

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Registration {
    pub number: u32,
    pub scope: String,
    /// The place in `VIA_CACHE`.
    pub via_cache: u8,
    /// Its installing, its waiting and its active worker.
    pub workers: [Option<Worker>; 3],
    /// §2.3 "navigation preload enabled flag" and "navigation preload header value".
    pub preloads: bool,
    pub preload: String,
}

/// The values of a request whose `Use` is `Serves`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Does {
    /// Which registrations there are.
    Finds,
    Registers {
        address: String,
        scope: String,
        is_module: bool,
        via_cache: u8,
    },
    /// Each of these has the number of a registration.
    Updates(u32),
    Unregisters(u32),
    Preloads(u32, bool),
    SetsPreload(u32, String),
    /// What the worker that asks does.
    SkipsWaiting,
    Claims,
    /// Which client has this name.
    Names(String),
    /// Which there are: of the kind at this place in `KINDS` or of all, and also those that it does not serve.
    Matches(Option<u8>, bool),
    /// The client of this name goes to the address.
    Navigates(String, String),
    /// The worker that asks has these static routes behind those that it stated before.
    Routes(Vec<Route>),
}

/// §4.5 RouterRule.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Route {
    /// Each part behind those that it is made of.
    pub condition: Vec<Condition>,
    pub source: Source,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Condition {
    Is(Box<Is>),
    /// One of so many before it.
    Or(u32),
    /// Not the one before it.
    Not,
}

/// What a request is to be: all that is said.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Is {
    /// The pattern strings of the parts of an address in their order, and whether the case of its letters is nothing.
    pub pattern: Option<([String; 8], bool)>,
    pub method: Option<String>,
    /// A word of `request::MODES`.
    pub mode: Option<String>,
    pub destination: Option<String>,
    /// Whether the worker runs.
    pub runs: Option<bool>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Source {
    /// The word of RouterSourceEnum.
    Is(String),
    /// The cache of this name.
    Cache(String),
}

/// Which exception a promise is rejected with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Error {
    Type,
    Security,
    Abort,
    InvalidState,
    NotFound,
}

impl Error {
    /// The name of the DOMException, or none for a TypeError.
    pub fn name(self) -> Option<&'static str> {
        match self {
            Error::Type => None,
            Error::Security => Some("SecurityError"),
            Error::Abort => Some("AbortError"),
            Error::InvalidState => Some("InvalidStateError"),
            Error::NotFound => Some("NotFoundError"),
        }
    }
}

/// What came of a `Does`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Done {
    Found(Vec<Registration>),
    /// Of `Registers` and `Updates`: the registration of this number, of which the document was told.
    /// The second number is that of `Change::Answered`.
    Has(u32, u32),
    /// Of the others: whether there was one to do it with.
    Did(bool),
    Fails(Error, String),
    /// Of `Names`, `Matches` and `Navigates`.
    Are(Vec<Client>),
    /// Nobody does it: the path has it in its own world.
    Apart,
}

/// What became of a registration, by its number.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Change {
    /// It is so from now on, or there is one more.
    Is(Registration),
    /// `updatefound` is due at it.
    Finds(u32),
    /// This worker is in the state, of which `statechange` tells.
    State(u32, State),
    /// It is found no more, though a document that it serves has it yet.
    Goes(u32),
    /// Its active worker is that of each document that it serves.
    Serves(u32),
    /// It serves the document of this window from now on.
    Claims(Registration, u32),
    /// What follows became of it behind the `Done::Has` of this number, which a realm of the page has or is to have first.
    Answered(u32),
}

/// The worker that a renderer is there for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Runs {
    pub worker: Worker,
    pub is_module: bool,
    pub registration: Registration,
}

/// A request as the worker has it: Fetch §2.2.5 Requests. What is a word there is its place in the list of `request`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Asked {
    pub method: String,
    pub address: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    pub destination: String,
    pub how: How,
    /// Empty for none.
    pub referrer: String,
    pub policy: &'static str,
    pub integrity: String,
    pub keepalive: bool,
    /// See `Request::navigation`.
    pub navigation: u8,
}

/// What the worker is told, each by a number that no other event of this renderer has.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Event {
    Installs(u32),
    Activates(u32),
    Fetches {
        number: u32,
        asked: Box<Asked>,
        client: String,
        resulting: String,
        beside: Option<Beside>,
    },
    /// So many more bytes were taken of what it answered this one with: it sends no more than `AHEAD` that are not.
    Takes(u32, u32),
    /// Nobody waits any more for what this one is answered with.
    Drops(u32),
}

/// The request is sent beside its event.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Beside {
    /// For `preloadResponse`.
    Preload,
    /// For who asks for the event's request, and for who made it, whichever of the two is first.
    Race,
}

/// How many bytes of the body of an answer may be on their way.
pub const AHEAD: u32 = 4 << 20;

/// §2.1 "set of event types to handle", of those that who runs the page has a use for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Handles {
    pub install: bool,
    pub activate: bool,
    pub fetch: bool,
    pub message: bool,
}

/// What the worker says of itself.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Says {
    /// Its script ran, and whether to its end.
    Runs(bool, Handles),
    /// Its script did not come, or is none.
    Fails,
    /// All that an event was given to wait for is settled, and whether well.
    Ends(u32, bool),
    /// No listener answers this request, and whether one prevented that it goes on without.
    Passes(u32, bool),
    /// What answers it, and whether a body follows.
    Answers(u32, Of, bool),
    Body(u32, Vec<u8>),
    /// Nothing more comes, and whether that is all of it.
    Whole(u32, bool),
    /// What was to answer it is no response, or was rejected.
    FailsFor(u32),
}
