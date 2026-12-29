//! Service Workers Appendix A: the registrations of each storage key, the jobs that change them, and which documents each serves. This has the states and
//! says what is to be done (`Act`): the session has the network, the renderers and the profile. A renderer's word is about its own worker alone, and what
//! it says that no worker of that state comes to is nothing.
//!
//! Residual. Not covered: a push or a sync, of which nothing tells. The next diff builds: the messages of a push service. Absence shows as: a site that
//! has no word for the person while none of its pages is open.

mod jobs;
mod kept;
mod routes;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use apiclient_messages::routes::{Route, Source};
use apiclient_messages::service_workers::{
    Asked, Beside, Change, Does, Done, Error, Event, Handles, Preload, Says, State, ViaCache,
    Worker,
};
use apiclient_messages::service_workers::{Registration as Told, Runs as Opens};
use apiclient_messages::timing;
use apiclient_messages::{Bytes, List, Mode, Str};
use apiclient_net::Header;
use crypto::digest::EvpMd;

use crate::embedder_policy::{self, Policy};
use crate::fetch::{DocumentRecord, FetchId};
use crate::solving::{DOCUMENT, Root};
use jobs::Job;
pub use jobs::{Asks, Fault, Script, Wants};
use routes::Routes;

/// ServiceWorkerVersion::kRequestTimeout and kStartNewWorkerTimeout, and kServiceWorkerDefaultIdleDelayInSeconds (159.0.8154.112).
const EVENT: Duration = Duration::from_mins(5);
const IDLE: Duration = Duration::from_secs(30);

/// How long the script of a worker that is installed may run as that begins: kStartInstalledWorkerTimeout (159.0.8154.112).
const BEGINS: Duration = Duration::from_mins(1);

/// How much of its time an event of a message is to have left, else it is none.
const WORTH: Duration = Duration::from_millis(100);

/// ServiceWorkerContext::kUpdateDelay: how long behind a navigation, once its document asks for nothing more or is gone, the script is asked for again.
const UPDATE: Duration = Duration::from_secs(1);

/// How long a document that is loaded asked for nothing by then: kNetworkQuietWindow (idleness_detector.h, 159.0.8154.112). Chrome looks at that with the next
/// task of its page, or two seconds later.
const QUIET: Duration = Duration::from_millis(500);
/// How many requests under way are nothing there: kNetworkQuietMaximumConnections, as Chrome 159 has a worker asked for again beside two that take long,
/// and not beside three.
const FEW: usize = 2;

/// §2.3 "stale": a day.
const STALE: u64 = 24 * 60 * 60;

/// A worker by its storage key and its number there.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct At {
    pub key: String,
    pub worker: u32,
}

/// What a registration serves: a document, or one that a navigation brings.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Client {
    Is(Root),
    Comes(FetchId),
}

/// What the session is to do, in this order.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// A job wants this script of its server: `came` is owed.
    Asks(Asks),
    /// The worker is to have a renderer, and its events follow. `gone` is owed where it cannot be.
    Begins(At),
    Sends(At, Event),
    Ends(At),
    /// To the request of this number.
    Answers(u64, Done),
    /// To each document of the storage key.
    Tells(String, Change),
    /// §4.3.4 claim() of this registration of the key: `claims` is owed.
    Claims(String, u32),
    /// The worker of this fetch has static routes, of which this is the source for it, or none is.
    Routes(FetchId, Option<timing::Source>),
    /// A cache of the key answers it, the one of this name or any, or else its server.
    Looks(FetchId, String, Option<String>),
    /// No worker answers this fetch.
    GoesOn(FetchId),
    /// It is a network error.
    Fails(FetchId),
    /// The worker ended before it answered, and is to be asked once more.
    Again(FetchId),
    /// The profile is to have the registrations of the key as they are.
    Keeps(String),
}

/// Who asks for what a `Does` says.
pub struct By<'a> {
    pub key: &'a str,
    pub document: &'a DocumentRecord,
    /// The worker that it is, where it is one.
    pub worker: Option<&'a At>,
}

#[derive(Default)]
pub struct ServiceWorkers {
    keys: BTreeMap<String, Keyed>,
    /// The registration that serves each, by its key and its number.
    served: BTreeMap<Client, (String, u32)>,
    /// Those of them that a navigation brought and that ask for something yet, and once they are loaded since when they do not.
    loading: BTreeMap<Client, Loading>,
    /// The fetches that a worker was asked for once more.
    again: BTreeSet<FetchId>,
    acts: VecDeque<Act>,
    /// The last number that a job was given.
    jobs: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Loading {
    Loads,
    Rests(Option<Instant>),
}

/// What stands for one storage key.
#[derive(Default)]
struct Keyed {
    /// The last number of a registration or a worker.
    last: u32,
    all: Vec<Registration>,
    /// Appendix A "scope to job queue map".
    jobs: BTreeMap<String, VecDeque<Job>>,
}

struct Registration {
    number: u32,
    scope: String,
    via_cache: ViaCache,
    preload: Preload,
    /// The worker whose script runs for the first time, which no script sees yet.
    begins: Option<Version>,
    installing: Option<Version>,
    waiting: Option<Version>,
    active: Option<Version>,
    /// "Last update check time", in seconds since 1970.
    checked: u64,
    /// §2.3 "unregistered": it is there until it serves nobody and does nothing. A `register()` of its scope has it back, as in Chrome 159.
    is_going: bool,
    /// When its script is asked for again, behind a navigation that it served.
    updates: Option<Instant>,
    /// How long the next update() of a worker of its own waits, and those that do, with their requests and who asks.
    delay: Option<Duration>,
    delayed: Vec<(Instant, u64, DocumentRecord)>,
}

/// A worker.
struct Version {
    number: u32,
    address: String,
    is_module: bool,
    state: State,
    /// §2.1 "script resource map", and which of them the worker asked for.
    scripts: Vec<(Arc<Script>, bool)>,
    /// None until its script ran.
    handles: Option<Handles>,
    skips_waiting: bool,
    routes: Routes,
    run: Option<Run>,
    /// What waits for it to be activated.
    held: Vec<Fetch>,
}

/// The renderer of a worker, from when it was asked for.
#[derive(Default)]
struct Run {
    last: u32,
    events: BTreeMap<u32, (What, Instant)>,
    /// Since when it has nothing to do.
    idle: Option<Instant>,
    /// Until when its script is to have run.
    begins: Option<Instant>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum What {
    Installs,
    Activates,
    /// A request that nothing answered yet.
    Fetches(FetchId),
    /// What is left of the event of one that was answered, or a message.
    Answered,
}

/// A request that a worker is to answer.
pub struct Fetch {
    pub fetch: FetchId,
    pub asked: Asked,
    pub client: String,
    pub resulting: String,
    /// Its server is asked beside the worker: `Beside::Race`.
    pub is_raced: bool,
}

pub fn now() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |now| now.as_secs())
}

impl Version {
    fn told(&self) -> Worker {
        Worker {
            number: self.number,
            address: Str::cut(&self.address),
            state: self.state,
        }
    }

    /// "Service Worker Has No Pending Events".
    fn is_still(&self) -> bool {
        self.held.is_empty() && self.run.as_ref().is_none_or(|run| run.events.is_empty())
    }
}

impl Registration {
    fn told(&self) -> Told {
        let of = |version: &Option<Version>| version.as_ref().map(Version::told);
        Told {
            number: self.number,
            scope: Str::cut(&self.scope),
            via_cache: self.via_cache,
            installing: of(&self.installing),
            waiting: of(&self.waiting),
            active: of(&self.active),
            preload: self.preload.clone(),
        }
    }

    fn versions(&self) -> impl Iterator<Item = &Version> {
        [&self.begins, &self.installing, &self.waiting, &self.active]
            .into_iter()
            .flatten()
    }

    fn versions_mut(&mut self) -> impl Iterator<Item = &mut Version> {
        let new = [&mut self.begins, &mut self.installing];
        let old = [&mut self.waiting, &mut self.active];
        new.into_iter().chain(old).flatten()
    }

    /// "Get Newest Worker".
    fn newest(&self) -> Option<&Version> {
        let all = [&self.installing, &self.waiting, &self.active];
        all.into_iter().flatten().next()
    }

    fn is_stale(&self) -> bool {
        now().saturating_sub(self.checked) > STALE
    }
}

impl ServiceWorkers {
    /// Whether what stands for the key was read from the profile.
    pub fn knows(&self, key: &str) -> bool {
        self.keys.contains_key(key)
    }

    pub fn next_act(&mut self) -> Option<Act> {
        self.acts.pop_front()
    }

    fn does(&mut self, act: Act) {
        self.acts.push_back(act);
    }

    fn tells(&mut self, key: &str, change: Change) {
        self.does(Act::Tells(key.to_owned(), change));
    }

    fn registration(&mut self, key: &str, number: u32) -> Option<&mut Registration> {
        let all = &mut self.keys.get_mut(key)?.all;
        all.iter_mut().find(|of| of.number == number)
    }

    /// The registration that has this worker.
    fn of(&mut self, at: &At) -> Option<&mut Registration> {
        let all = &mut self.keys.get_mut(&at.key)?.all;
        all.iter_mut()
            .find(|of| of.versions().any(|of| of.number == at.worker))
    }

    fn version(&mut self, at: &At) -> Option<&mut Version> {
        let mut all = self.of(at)?.versions_mut();
        all.find(|of| of.number == at.worker)
    }

    /// "Match Service Worker Registration": the one of the longest scope that the address begins with.
    fn found(&self, key: &str, address: &str) -> Option<&Registration> {
        let address = address.split('#').next().expect("a first part");
        let all = self.keys.get(key)?.all.iter();
        all.filter(|of| !of.is_going && address.starts_with(&of.scope))
            .max_by_key(|of| of.scope.len())
    }

    fn is_told(&mut self, key: &str, number: u32) {
        if let Some(told) = self.registration(key, number).map(|of| of.told()) {
            self.tells(key, Change::Is { registration: told });
        }
    }

    /// A document does this. Its answer is an `Act::Answers` of this number.
    pub fn asks(&mut self, number: u64, by: &By<'_>, does: Does) {
        let key = by.key;
        let apart = Act::Answers(number, Done::Apart);
        if !by.document.is_secure || !self.knows(key) {
            return self.does(apart);
        }
        match does {
            Does::Finds => {
                let all = self.keys[key].all.iter();
                let all = all.filter(|of| !of.is_going && of.newest().is_some());
                let all = List::new(all.map(Registration::told).collect());
                let done = all.map_or(Done::Apart, |registrations| Done::Found { registrations });
                self.does(Act::Answers(number, done));
            }
            Does::Registers { .. } | Does::Updates { .. } | Does::Unregisters { .. } => {
                self.asks_job(number, by, does);
            }
            Does::Preloads {
                registration,
                is_enabled,
            } => {
                let set = |of: &mut Preload| of.is_enabled = is_enabled;
                let what = "enable or disable navigation preload";
                self.sets_preload((number, key, what), registration, set);
            }
            Does::SetsPreload {
                registration,
                value,
            } => {
                let set = |of: &mut Preload| of.value = value;
                let what = "set navigation preload header";
                self.sets_preload((number, key, what), registration, set);
            }
            Does::SkipsWaiting => {
                if let Some(at) = by.worker {
                    if let Some(of) = self.version(at) {
                        of.skips_waiting = true;
                    }
                    self.tries(at);
                }
                self.does(Act::Answers(number, Done::Did { is: true }));
            }
            Does::Routes { routes } => self.adds_routes(number, by.worker, routes),
            // Which there are the session says.
            Does::Names { .. }
            | Does::Matches { .. }
            | Does::Navigates { .. }
            | Does::Ahead { .. } => self.does(apart),
            Does::Claims => {
                let active = by.worker.and_then(|at| {
                    let of = self.of(at)?;
                    let is_it = |active: &Version| active.number == at.worker;
                    of.active.as_ref().is_some_and(is_it).then_some(of.number)
                });
                let done = match active {
                    Some(registration) => {
                        self.does(Act::Claims(key.to_owned(), registration));
                        Done::Did { is: true }
                    }
                    None => Done::Fails {
                        error: Error::InvalidState,
                        why: Str::cut("Only the active worker can claim clients."),
                    },
                };
                self.does(Act::Answers(number, done));
            }
        }
    }

    fn sets_preload(
        &mut self,
        (number, key, what): (u64, &str, &str),
        registration: u32,
        set: impl FnOnce(&mut Preload),
    ) {
        let of = self.registration(key, registration);
        let done = match of.filter(|of| of.active.is_some()) {
            Some(of) => {
                set(&mut of.preload);
                self.is_told(key, registration);
                self.does(Act::Keeps(key.to_owned()));
                Done::Did { is: true }
            }
            None => Done::Fails {
                error: Error::InvalidState,
                why: Str::cut(&format!(
                    "Failed to {what}: The registration does not have an active worker."
                )),
            },
        };
        self.does(Act::Answers(number, done));
    }

    /// §4.3.4 claim(): the documents of the key, by their addresses, that no scope suits more than this one's are its own from now on. Those, and the
    /// registration as they are told of it.
    pub fn claims<'a>(
        &mut self,
        (key, registration): (&str, u32),
        documents: impl Iterator<Item = (Root, &'a str)>,
    ) -> Option<(Told, Vec<Root>)> {
        let is_its =
            |found: Option<&Registration>| found.is_some_and(|of| of.number == registration);
        let all = documents.filter(|(_, address)| is_its(self.found(key, address)));
        let all: Vec<Root> = all.map(|(root, _)| root).collect();
        let of = self.registration(key, registration)?;
        if !all.is_empty() {
            of.delay = None;
        }
        let told = of.told();
        for root in &all {
            let serves = (key.to_owned(), registration);
            self.served.insert(Client::Is(*root), serves);
        }
        self.sweeps_served(key);
        Some((told, all))
    }

    /// The registration that serves this one, as a renderer is told of it.
    pub fn serves(&mut self, client: Client) -> Option<Told> {
        let (key, number) = self.served.get(&client)?.clone();
        let of = self.registration(&key, number)?;
        of.active.is_some().then(|| of.told())
    }

    /// Whether this worker is that of the document now.
    pub fn is_served_by(&mut self, root: Root, at: &At) -> bool {
        let Some((key, number)) = self.served.get(&Client::Is(root)).cloned() else {
            return false;
        };
        let of = self.registration(&key, number);
        let active = of.and_then(|of| of.active.as_ref());
        key == at.key && active.is_some_and(|of| of.number == at.worker)
    }

    /// What the navigation of this fetch led to is this document, or nothing.
    pub fn comes(&mut self, fetch: FetchId, to: Option<Root>) {
        if to.is_none() {
            self.has_loaded(Client::Comes(fetch));
        }
        let Some(serves) = self.served.remove(&Client::Comes(fetch)) else {
            return;
        };
        let key = serves.0.clone();
        let loads = self.loading.remove(&Client::Comes(fetch));
        if let Some(root) = to {
            self.served.insert(Client::Is(root), serves);
            // Of one in a frame of its container's renderer nobody says when it is loaded.
            let is_told = root.1 == DOCUMENT;
            let loads = loads.map(|of| if is_told { of } else { Loading::Rests(None) });
            self.loading.extend(loads.map(|of| (Client::Is(root), of)));
        }
        self.sweeps_served(&key);
    }

    /// "Handle Service Worker Client Unload": those that are there no more have none any more.
    pub fn retains(&mut self, is_there: impl Fn(Client) -> bool) {
        let gone = self.served.keys().filter(|client| !is_there(**client));
        for client in Vec::from_iter(gone.copied()) {
            self.has_loaded(client);
            if let Some((key, _)) = self.served.remove(&client) {
                self.sweeps_served(&key);
            }
        }
    }

    /// The document is loaded.
    pub fn is_loaded(&mut self, root: Root) {
        if let Some(of) = self.loading.get_mut(&Client::Is(root)) {
            *of = Loading::Rests(None);
        }
    }

    /// How many requests of each document are under way. The script of the worker that serves those which did not for a while is asked for again.
    pub fn are_quiet(&mut self, now: Instant, asks: impl Fn(Root) -> usize) {
        let mut quiet = Vec::new();
        for (client, of) in &mut self.loading {
            let (Client::Is(root), Loading::Rests(since)) = (client, of) else {
                continue;
            };
            match asks(*root) > FEW {
                true => *since = None,
                false if now >= *since.get_or_insert(now) + QUIET => quiet.push(*client),
                false => {}
            }
        }
        quiet.into_iter().for_each(|client| self.has_loaded(client));
    }

    /// Nothing more is to come of it, which the last of those that the registration serves is waited for with.
    fn has_loaded(&mut self, client: Client) {
        if self.loading.remove(&client).is_none() {
            return;
        }
        let Some(serves) = self.served.get(&client).cloned() else {
            return;
        };
        let mut others = self.loading.keys().filter_map(|of| self.served.get(of));
        if others.any(|of| *of == serves) {
            return;
        }
        if let Some(of) = self.registration(&serves.0, serves.1) {
            of.updates = Some(Instant::now() + UPDATE);
        }
    }

    fn sweeps_served(&mut self, key: &str) {
        let all = self.keys.get(key).into_iter().flat_map(|of| &of.all);
        let all: Vec<u32> = all.map(|of| of.number).collect();
        for number in all {
            self.goes(key, number);
            self.tries_registration(key, number);
        }
    }

    fn has_clients(&self, key: &str, number: u32) -> bool {
        let mut all = self.served.values();
        all.any(|(of, registration)| of == key && *registration == number)
    }

    /// "Handle Fetch" of a navigation or of the script of a worker: the registration of this address serves what it brings from now on. Whether one
    /// does that has a worker to ask.
    pub fn reserves(
        &mut self,
        (key, address): (&str, &str),
        (fetch, is_workers): (FetchId, bool),
    ) -> bool {
        let was = self.served.remove(&Client::Comes(fetch));
        self.loading.remove(&Client::Comes(fetch));
        let found = self.found(key, address);
        let found = found.filter(|of| of.active.is_some()).map(|of| of.number);
        if let Some(number) = found {
            let serves = (key.to_owned(), number);
            self.served.insert(Client::Comes(fetch), serves);
            let of = self.registration(key, number).expect("just found");
            of.delay = None;
            // A worker says nothing of what it asks for yet.
            if is_workers {
                of.updates = Some(Instant::now() + UPDATE);
            } else {
                self.loading.insert(Client::Comes(fetch), Loading::Loads);
            }
        }
        if let Some((key, number)) = was {
            // It was asked, and the navigation went on: "Handle Fetch" ends with "Soft Update" of each.
            if found != Some(number)
                && let Some(of) = self.registration(&key, number)
            {
                of.updates = Some(Instant::now() + UPDATE);
            }
            self.sweeps_served(&key);
        }
        found.is_some()
    }

    /// The same of what a document asks for that the registration serves.
    pub fn has_worker(&mut self, client: Client) -> bool {
        let Some((key, number)) = self.served.get(&client).cloned() else {
            return false;
        };
        let of = self.registration(&key, number);
        of.is_some_and(|of| {
            if of.is_stale() && of.updates.is_none() {
                of.updates = Some(Instant::now());
            }
            of.active.is_some()
        })
    }

    /// §4.5.1 addRoutes(), what it does in the "service worker queue".
    fn adds_routes(
        &mut self,
        number: u64,
        worker: Option<&At>,
        routes: List<Route, { routes::MOST }>,
    ) {
        let version = worker.and_then(|at| self.version(at));
        let installs = version.filter(|of| of.state == State::Installing);
        let done = match installs {
            None => Err((Error::InvalidState, "The worker is installed.")),
            Some(version) => {
                let handles = version.handles.is_some_and(|of| of.fetch);
                let added = version.routes.adds(routes.to_vec(), handles);
                added.map_err(|why| (Error::Type, why))
            }
        };
        let done = match done {
            Ok(()) => Done::Did { is: true },
            Err((error, why)) => Done::Fails {
                error,
                why: Str::cut(&format!(
                    "Failed to execute 'addRoutes' on 'InstallEvent': {why}"
                )),
            },
        };
        self.does(Act::Answers(number, done));
    }

    /// "Handle Fetch" of this one, with the static routes of its worker before that itself. One of the acts that follow says what came of it, or
    /// `answers`.
    pub fn fetches(&mut self, client: Client, mut fetch: Fetch) {
        let id = fetch.fetch;
        let of = self.served.get(&client).cloned();
        let source = of.as_ref().and_then(|(key, number)| {
            let of = self.registration(key, *number)?;
            let active = of.active.as_ref()?;
            let is_run = |run: &Run| run.begins.is_none();
            let runs = active.run.as_ref().is_some_and(is_run);
            let source = active.routes.source(&fetch.asked, runs).cloned();
            (!active.routes.is_empty()).then_some(source)
        });
        if let Some(source) = source {
            let kind = source.as_ref().map(|of| match of {
                Source::Is { kind } => *kind,
                Source::Cache { .. } => timing::Source::Cache,
            });
            self.does(Act::Routes(id, kind));
            let key = || of.as_ref().expect("its worker has a key").0.clone();
            match (source, kind) {
                (Some(Source::Cache { name }), _) => {
                    return self.does(Act::Looks(id, key(), Some(name.to_string())));
                }
                (_, Some(timing::Source::Cache)) => return self.does(Act::Looks(id, key(), None)),
                (_, Some(timing::Source::Network)) => return self.does(Act::GoesOn(id)),
                (_, Some(timing::Source::Race)) => {
                    fetch.is_raced = &fetch.asked.method[..] == "GET";
                }
                (_, Some(timing::Source::FetchEvent) | None) => {}
            }
        }
        let active = of.and_then(|(key, number)| {
            let of = self.registration(&key, number)?;
            let active = of.active.as_mut()?;
            let handles = active.handles.is_some_and(|of| of.fetch && !of.is_empty);
            handles.then_some((key, active))
        });
        let Some((key, active)) = active else {
            return self.does(Act::GoesOn(id));
        };
        if active.state == State::Activating {
            active.held.push(fetch);
            return;
        }
        let worker = active.number;
        self.dispatches(&At { key, worker }, fetch);
    }

    fn dispatches(&mut self, at: &At, of: Fetch) {
        let Fetch {
            fetch,
            asked,
            client,
            resulting,
            is_raced,
        } = of;
        let is_enabled = self.of(at).is_some_and(|of| of.preload.is_enabled);
        let is_ahead = is_enabled && asked.mode == Mode::Navigate && &asked.method[..] == "GET";
        let beside = match (is_raced, is_ahead) {
            (true, _) => Some(Beside::Race),
            (false, true) => Some(Beside::Preload),
            (false, false) => None,
        };
        self.sends(at, What::Fetches(fetch), |number| Event::Fetches {
            beside,
            number,
            asked: Box::new(asked),
            client: Str::cut(&client),
            resulting: Str::cut(&resulting),
        });
    }

    /// Has the worker told of an event, and begins its renderer where it has none.
    fn sends(&mut self, at: &At, what: What, event: impl FnOnce(u32) -> Event) {
        if let Some(number) = self.has_event(at, what, Instant::now() + EVENT) {
            self.does(Act::Sends(at.clone(), event(number)));
        }
    }

    /// The number of one that lasts until then at the most. The worker has a renderer from now on.
    fn has_event(&mut self, at: &At, what: What, until: Instant) -> Option<u32> {
        let of = self.version(at)?;
        let begins = of.run.is_none();
        let run = of.run.get_or_insert_default();
        run.last += 1;
        run.idle = None;
        run.events.insert(run.last, (what, until));
        let number = run.last;
        if begins {
            run.begins = Some(Instant::now() + BEGINS);
            self.does(Act::Begins(at.clone()));
        }
        Some(number)
    }

    /// §3.1.5 postMessage(): the number of the event that brings the worker a message, if it is there to hear it. One that another worker posted, or
    /// it itself, lasts no longer than what that one does, so that they do not keep each other there: Chrome 159
    /// (service_worker_container_host.cc).
    pub fn hears(&mut self, at: &At, by: Option<&At>) -> Option<u32> {
        let now = Instant::now();
        let until = match by {
            None => now + EVENT,
            Some(by) => {
                let of = self.version(by)?;
                let run = of.run.as_ref()?;
                let last = run.events.values().map(|(_, until)| *until).max();
                let last = last.or(run.begins)?;
                (last >= now + WORTH).then_some(last)?
            }
        };
        let number = self.has_event(at, What::Answered, until)?;
        if by.is_none() {
            self.of(at).expect("just seen").delay = None;
        }
        Some(number)
    }

    /// The worker, as another one and a document hear of it.
    pub fn told(&mut self, at: &At) -> Option<Worker> {
        self.version(at).map(|of| of.told())
    }

    /// The fetch that this event of a worker is for, where nothing answered it yet, and what is said of that to the server where it is sent beside the
    /// event.
    pub fn is_ahead(&mut self, at: &At, number: u32) -> Option<(FetchId, Vec<u8>)> {
        let preload = &self.of(at)?.preload;
        let value = preload.is_enabled.then(|| preload.value.to_vec())?;
        Some((self.fetch_of(at, number)?, value))
    }

    /// The fetch that this event of a worker is for, where nothing answered it yet.
    pub fn fetch_of(&mut self, at: &At, number: u32) -> Option<FetchId> {
        let (what, _) = self.version(at)?.run.as_ref()?.events.get(&number)?;
        match what {
            What::Fetches(fetch) => Some(*fetch),
            _ => None,
        }
    }

    /// The same, and it is answered now.
    pub fn answers(&mut self, at: &At, number: u32) -> Option<FetchId> {
        let run = self.version(at)?.run.as_mut()?;
        let (what, _) = run.events.get_mut(&number)?;
        let What::Fetches(fetch) = *what else {
            return None;
        };
        *what = What::Answered;
        Some(fetch)
    }

    /// Tells the workers of the fetches that nobody waits for any more.
    pub fn drops(&mut self, is_there: impl Fn(FetchId) -> bool) {
        self.again.retain(|fetch| is_there(*fetch));
        let versions = self.keys.values().flat_map(|of| &of.all);
        let versions = versions.flat_map(Registration::versions);
        let mut gone = Vec::new();
        for version in versions {
            let events = version.run.iter().flat_map(|run| run.events.values());
            let fetches = events.filter_map(|(what, _)| match what {
                What::Fetches(fetch) => Some(*fetch),
                _ => None,
            });
            let held = version.held.iter().map(|of| of.fetch);
            gone.extend(fetches.chain(held).filter(|of| !is_there(*of)));
        }
        gone.into_iter().for_each(|fetch| self.is_dropped(fetch));
    }

    fn is_dropped(&mut self, fetch: FetchId) {
        let mut found = None;
        for (key, of) in &mut self.keys {
            for version in of.all.iter_mut().flat_map(Registration::versions_mut) {
                version.held.retain(|of| of.fetch != fetch);
                let events = version.run.iter_mut().flat_map(|run| &mut run.events);
                for (number, (what, _)) in events {
                    if *what == What::Fetches(fetch) {
                        *what = What::Answered;
                        let (key, worker) = (key.clone(), version.number);
                        found = Some((At { key, worker }, *number));
                    }
                }
            }
        }
        if let Some((at, number)) = found {
            self.does(Act::Sends(at, Event::Drops { number }));
        }
    }

    /// The embedder policy of the worker, by its script's response.
    pub fn embedder(&mut self, at: &At) -> Policy {
        let version = self.version(at);
        let itself = version.and_then(|of| {
            let mut scripts = of.scripts.iter().map(|(script, _)| script);
            scripts.find(|script| script.address == of.address)
        });
        let headers = itself.map(|script| script.head.headers.iter());
        let headers = headers.into_iter().flatten().map(|of| Header {
            name: of.name.as_bytes().to_vec(),
            value: of.value.to_vec(),
        });
        // None that is there is of an insecure context.
        embedder_policy::stated(&Vec::from_iter(headers), true)
    }

    /// What a solver that had this worker's script knows it by: its address and its bytes. What it imports for the first time comes as it runs.
    pub fn digest(&mut self, at: &At) -> Option<[u8; 32]> {
        let version = self.version(at)?;
        let mut scripts = version.scripts.iter().map(|(script, _)| script);
        let own = scripts.find(|script| script.address == version.address)?;
        let parts = [at.key.as_bytes(), own.address.as_bytes(), &own.body];
        let digest = EvpMd::Sha256.digest(&parts.join(&0));
        Some(digest.try_into().expect("it has 32 bytes"))
    }

    /// What the worker's renderer opens with.
    pub fn opens(&mut self, at: &At) -> Option<Opens> {
        let registration = self.of(at)?.told();
        let version = self.version(at)?;
        Some(Opens {
            worker: version.told(),
            is_module: version.is_module,
            registration,
        })
    }

    /// The renderer of a worker says this, but for what answers a fetch: see `answers`.
    pub fn says(&mut self, at: &At, says: &Says) {
        match says {
            Says::Runs { is_good, handles } => {
                let Some(of) = self.version(at) else {
                    return;
                };
                if let Some(run) = &mut of.run {
                    run.begins = None;
                }
                if of.handles.is_none() {
                    // A worker that throws as it begins is none.
                    of.handles = is_good.then_some(*handles);
                    return self.is_run(at, *is_good);
                }
                match is_good {
                    true => self.rests(at),
                    false => self.gone(at),
                }
            }
            Says::Fails => self.gone(at),
            Says::Ends { number, is_good } => self.is_over(at, *number, *is_good),
            Says::Passes {
                number,
                is_prevented,
            } => {
                if let Some(fetch) = self.answers(at, *number) {
                    self.does(match is_prevented {
                        true => Act::Fails(fetch),
                        false => Act::GoesOn(fetch),
                    });
                }
            }
            Says::FailsFor { number } => {
                if let Some(fetch) = self.answers(at, *number) {
                    self.does(Act::Fails(fetch));
                }
            }
            Says::Answers { .. } | Says::Body { .. } | Says::Whole { .. } => {}
        }
    }

    /// The lifetime of an event is over.
    fn is_over(&mut self, at: &At, number: u32, is_good: bool) {
        let run = self.version(at).and_then(|of| of.run.as_mut());
        let Some((what, _)) = run.and_then(|run| run.events.remove(&number)) else {
            return;
        };
        match what {
            What::Installs => self.is_installed(at, is_good),
            What::Activates => self.is_activated(at),
            What::Fetches(fetch) => self.does(Act::GoesOn(fetch)),
            What::Answered => {}
        }
        self.rests(at);
        self.tries(at);
        if let Some(number) = self.of(at).map(|of| of.number) {
            self.goes(&at.key, number);
        }
    }

    fn rests(&mut self, at: &At) {
        if let Some(run) = self.version(at).and_then(|of| of.run.as_mut())
            && run.events.is_empty()
        {
            run.idle.get_or_insert_with(Instant::now);
        }
    }

    /// The renderer of a worker is no more, or could not begin. What it was to do is not done: a document that it was to answer comes from the server and
    /// has no worker, and any other request asks once more, as in Chrome 159.
    pub fn gone(&mut self, at: &At) {
        let Some(version) = self.version(at) else {
            return;
        };
        let is_new = version.handles.is_none();
        let Some(run) = version.run.take() else {
            return;
        };
        self.does(Act::Ends(at.clone()));
        for (what, _) in run.events.into_values() {
            match what {
                What::Installs => self.is_installed(at, false),
                What::Activates => self.is_activated(at),
                What::Fetches(fetch) => {
                    self.loading.remove(&Client::Comes(fetch));
                    let is_navigation = self.served.remove(&Client::Comes(fetch)).is_some();
                    let act = match is_navigation {
                        true => Act::GoesOn(fetch),
                        false if self.again.insert(fetch) => Act::Again(fetch),
                        false => Act::Fails(fetch),
                    };
                    self.does(act);
                }
                What::Answered => {}
            }
        }
        if is_new {
            self.is_run(at, false);
        }
        self.tries(at);
    }

    /// "Terminate Service Worker".
    fn ends(&mut self, at: &At) {
        if let Some(version) = self.version(at) {
            let held = std::mem::take(&mut version.held);
            let run = version.run.take();
            if run.is_some() {
                self.does(Act::Ends(at.clone()));
            }
            let events = run.into_iter().flat_map(|run| run.events.into_values());
            let fetches = events.filter_map(|(what, _)| match what {
                What::Fetches(fetch) => Some(fetch),
                _ => None,
            });
            let fetches: Vec<FetchId> = fetches.chain(held.iter().map(|of| of.fetch)).collect();
            for fetch in fetches {
                self.does(Act::Fails(fetch));
            }
        }
    }

    /// "Update Worker State".
    fn is_in(&mut self, at: &At, state: State) {
        if let Some(version) = self.version(at) {
            version.state = state;
        }
        let worker = at.worker;
        self.tells(&at.key, Change::State { worker, state });
    }

    /// "Try Activate" of the registration that has this worker.
    fn tries(&mut self, at: &At) {
        if let Some(number) = self.of(at).map(|of| of.number) {
            self.tries_registration(&at.key, number);
        }
    }

    fn tries_registration(&mut self, key: &str, number: u32) {
        let is_left = !self.has_clients(key, number);
        let Some(of) = self.registration(key, number) else {
            return;
        };
        let Some(waiting) = &of.waiting else {
            return;
        };
        let may = match &of.active {
            None => true,
            Some(active) if active.state == State::Activating => false,
            Some(active) => active.is_still() && (is_left || waiting.skips_waiting),
        };
        if may {
            self.activates(key, number);
        }
    }

    /// "Activate".
    fn activates(&mut self, key: &str, number: u32) {
        let at = |worker| At {
            key: key.to_owned(),
            worker,
        };
        let of = self.registration(key, number).expect("just seen");
        let was = of.active.as_ref().map(|of| at(of.number));
        if let Some(was) = &was {
            self.ends(was);
            self.is_in(was, State::Redundant);
        }
        let of = self.registration(key, number).expect("just seen");
        let next = of.waiting.take().expect("it waited");
        let (next, handles) = (at(next.number), {
            let handles = next.handles;
            of.active = Some(next);
            handles
        });
        self.is_told(key, number);
        self.is_in(&next, State::Activating);
        self.tells(
            key,
            Change::Serves {
                registration: number,
            },
        );
        match handles.is_some_and(|of| of.activate) {
            true => self.sends(&next, What::Activates, |number| Event::Activates { number }),
            false => self.is_activated(&next),
        }
        self.does(Act::Keeps(key.to_owned()));
    }

    /// The last steps of that, which go on however the event ended.
    fn is_activated(&mut self, at: &At) {
        let Some(of) = self.version(at) else {
            return;
        };
        if of.state != State::Activating {
            return;
        }
        let held = std::mem::take(&mut of.held);
        self.is_in(at, State::Activated);
        for fetch in held {
            self.dispatches(at, fetch);
        }
        self.does(Act::Keeps(at.key.clone()));
    }

    /// "Try Clear Registration" of one that was unregistered, unless a job goes on, which may have it back.
    fn goes(&mut self, key: &str, number: u32) {
        let scope = self.registration(key, number).map(|of| of.scope.clone());
        let jobs = self.keys.get(key).map(|of| &of.jobs);
        let is_asked = scope.is_some_and(|of| jobs.is_some_and(|jobs| jobs.contains_key(&of)));
        if is_asked || self.has_clients(key, number) {
            return;
        }
        let of = self.registration(key, number);
        if of.is_some_and(|of| of.is_going && of.versions().all(Version::is_still)) {
            self.clears(key, number);
        }
    }

    /// "Clear Registration".
    fn clears(&mut self, key: &str, number: u32) {
        let Some(of) = self.registration(key, number) else {
            return;
        };
        let all: Vec<u32> = of.versions().map(|of| of.number).collect();
        let (delayed, scope) = (std::mem::take(&mut of.delayed), of.scope.clone());
        for (_, request, _) in delayed {
            self.does(Act::Answers(request, jobs::is_gone(&scope)));
        }
        let at = |worker| At {
            key: key.to_owned(),
            worker,
        };
        all.iter().for_each(|worker| self.ends(&at(*worker)));
        let of = self.registration(key, number).expect("just seen");
        (of.begins, of.installing) = (None, None);
        (of.waiting, of.active) = (None, None);
        if !all.is_empty() {
            self.is_told(key, number);
        }
        for worker in all {
            self.is_in(&at(worker), State::Redundant);
        }
        let keyed = self.keys.get_mut(key).expect("just seen");
        keyed.all.retain(|of| of.number != number);
        self.tells(
            key,
            Change::Goes {
                registration: number,
            },
        );
    }

    /// The person takes away what the keys keep of which this is true: no registration of theirs is left, whatever it serves.
    pub fn clears_keys(&mut self, is_its: impl Fn(&str) -> bool) {
        let keys = self.keys.iter().filter(|(key, _)| is_its(key));
        let all = keys.flat_map(|(key, of)| of.all.iter().map(|of| (key.clone(), of.number)));
        for (key, number) in Vec::from_iter(all) {
            self.served.retain(|_, of| *of != (key.clone(), number));
            self.clears(&key, number);
        }
        self.drops_jobs(is_its);
    }

    /// The storage keys of which this is true are as they were before the profile was asked for them: their workers end, and what they were to do
    /// fails. What the profile has of them stays.
    pub fn forgets_keys(&mut self, is_its: impl Fn(&str) -> bool) {
        self.drops_jobs(&is_its);
        let keys = self.keys.keys().filter(|key| is_its(key));
        for key in Vec::from_iter(keys.cloned()) {
            let numbers = { self.keys[&key].all.iter() }
                .flat_map(|of| of.versions().map(|of| of.number).collect::<Vec<_>>());
            for worker in Vec::from_iter(numbers) {
                self.ends(&At {
                    key: key.clone(),
                    worker,
                });
            }
            self.keys.remove(&key);
            let served = &mut self.served;
            served.retain(|_, of| of.0 != key);
            self.loading.retain(|client, _| served.contains_key(client));
        }
    }

    /// Ends the renderers that did nothing for a while, or too long one thing, and asks for the scripts again that it is time for. When the next is due.
    pub fn sweeps(&mut self, now: Instant) -> Option<Instant> {
        let (mut idle, mut late, mut old) = (Vec::new(), Vec::new(), Vec::new());
        let mut waited = Vec::new();
        let mut next: Option<Instant> = None;
        let mut due = |at: Instant| {
            if at > now {
                next = Some(next.map_or(at, |next| next.min(at)));
            }
            at <= now
        };
        for of in self.loading.values() {
            if let Loading::Rests(Some(since)) = of {
                due(*since + QUIET);
            }
        }
        for (key, keyed) in &mut self.keys {
            for of in &mut keyed.all {
                if of.updates.is_some_and(&mut due) {
                    of.updates = None;
                    old.push((key.clone(), of.number));
                }
                let first = of.delayed.iter().map(|(due, ..)| *due).min();
                if first.is_some_and(&mut due) {
                    waited.push((key.clone(), of.number));
                }
                for version in of.versions() {
                    let at = || At {
                        key: key.clone(),
                        worker: version.number,
                    };
                    let Some(run) = &version.run else {
                        continue;
                    };
                    let first = run.events.values().map(|(_, until)| *until);
                    let first = first.chain(run.begins).min();
                    if first.is_some_and(&mut due) {
                        late.push(at());
                    } else if run.idle.is_some_and(|since| due(since + IDLE)) {
                        idle.push(at());
                    }
                }
            }
        }
        idle.iter().for_each(|at| self.ends(at));
        late.iter().for_each(|at| self.gone(at));
        for (key, number) in old {
            self.updates(&key, number);
        }
        for (key, number) in waited {
            self.updates_late(&key, number, now);
        }
        next
    }
}

/// The header value that `setHeaderValue` was not called for: §2.3 "navigation preload header value".
fn no_preload() -> Preload {
    Preload {
        is_enabled: false,
        value: Bytes::new(&b"true"[..]).expect("it is short"),
    }
}
