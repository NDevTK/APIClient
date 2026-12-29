//! What the session does for service workers: `service_workers` has the registrations and says what is to be done, and here is it done, by the network,
//! the renderers (`solving::Solving::begins_service`) and the profile. A request comes here from `ZoneFetch::take_at_workers`, and goes back there with
//! what the worker answered, or without.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

use apiclient_messages::caches::{self, Head, Kind};
use apiclient_messages::service_workers::{
    AHEAD, Beside, Change, Does, Done, Event, Of, Registration, Says,
};
use apiclient_messages::timing::Delivery;
use apiclient_messages::visit::{NavigationType, Opens, PIECE, Stores, Window};
use apiclient_messages::{Bytes, Credentials, List, Request, Str};
use apiclient_net::Header;
use apiclient_net::stream::FromStream;
use apiclient_zone::chrome_request::CacheMode;
use apiclient_zone::egress_policy::{
    Actor, Body, Bytes as Holds, DocRecord, Driven, Pinned, Reach, Role,
};
use csp::sandbox::Flags;
use fetch_metadata::{Destination, Mode, potentially_trustworthy};
use url::Url;

use super::{RESERVE, Session, Then, clients};
use crate::document_place::DocumentPlace;
use crate::embedder_policy;
use crate::fetch::{
    Brought, DocumentRecord, FetchId, FetchRequest, Outcome, Response, WorkerNews, WorkerReply,
    headers_of, origin_of_url,
};
use crate::fetch_timing::{self, FetchTiming};
use crate::service_workers::{
    Act, Asks, At, By, Client, Fault, Fetch, Script, ServiceWorkers, Wants,
};
use crate::site::Site;
use crate::solving::{self, Named, Owed, PageId, Root};
use apiclient_sandbox::platform;

#[derive(Default)]
pub struct Serving {
    pub(super) all: ServiceWorkers,
    /// `Client.id` of those that a worker was told of, and the storage key of each document that comes, as it was asked for last.
    pub(super) ids: BTreeMap<Client, String>,
    coming: BTreeMap<FetchId, Option<String>>,
    /// The storage keys that the profile is asked for, with what waits for that.
    unread: BTreeMap<String, Vec<Waits>>,
    /// Those of them whose registrations the person took away since they were asked for.
    gone: BTreeSet<String>,
    /// The requests for what a document does to its registrations, by numbers of this one's.
    asked: BTreeMap<u64, Owed>,
    last: u64,
    /// The number of the last `Done::Has`.
    answers: u32,
    answering: Vec<Answering>,
    pub(super) goes: Vec<clients::Goes>,
    /// The requests that were sent beside the events of these numbers, until those are over.
    ahead: BTreeMap<(At, u32), Ahead>,
    /// Those whose worker and server are asked beside each other: §4.5 "race-network-and-fetch-handler".
    races: BTreeMap<FetchId, Race>,
    /// Those that a cache is looked in for, by the numbers of that: since when, and of which storage key.
    looks: BTreeMap<u64, (FetchId, Instant, String)>,
}

/// A request that a worker and its server are asked for: whoever has a good answer first answers it.
struct Race {
    /// The event of the worker, and the request that was sent beside it.
    event: (At, u32),
    sent: FetchId,
    /// The worker's own request for the same, which waits for what the server says, and that.
    asks: Option<Owed>,
    said: Option<Box<Outcome>>,
    /// The worker leaves it to the server, whatever that says.
    is_passed: bool,
    /// Whether the event is over.
    is_over: bool,
}

/// The same for somebody else.
fn again(of: &Outcome) -> Outcome {
    match of {
        Outcome::Response(response) => Outcome::Response(response.clone()),
        Outcome::Redirect(paused) => Outcome::Redirect(paused.clone()),
        _ => Outcome::NetworkError {
            why: "the server has no answer".to_owned(),
        },
    }
}

/// What became of one.
///
/// Residual. Not covered: a body that comes behind its head, since nobody may have asked for it yet: it is waited for as a whole. The next diff builds: a
/// stream that waits for who reads it. Absence shows as: a document of a worker with navigation preload that is shown no part of before all is there.
enum Ahead {
    Sent(FetchId),
    Came(Box<Outcome>),
    Taken,
}

enum Waits {
    Fetch(FetchId),
    Asks(Box<Owed>, Box<DocumentRecord>, Does),
}

/// A request that a worker answers, of whose answer the head is there.
struct Answering {
    at: At,
    number: u32,
    fetch: FetchId,
    head: Option<Head>,
    body: From,
    /// What of the body came, or how much of it is on its way where somebody has it as it comes, by this number.
    came: Vec<u8>,
    stream: Option<(u64, usize)>,
    length: u64,
    brought: Brought,
}

/// Where the body comes from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum From {
    Worker,
    /// The zone's own, of this request of the worker.
    Zone(Request),
    /// The profile's, by this number of its answer.
    Profile(u64),
}

impl Serving {
    pub fn serves(&mut self, fetch: FetchId) -> Option<Registration> {
        self.all.serves(Client::Comes(fetch))
    }

    /// What this fetch brings is of that storage key from here on. Of another than before it is another client: Fetch §4.5 HTTP-redirect fetch.
    fn goes_to(&mut self, fetch: FetchId, key: Option<String>) {
        let was = self.coming.insert(fetch, key.clone());
        if was.is_some_and(|was| was != key) {
            self.ids.remove(&Client::Comes(fetch));
        }
    }

    /// What this fetch brought is this document, or none that a worker serves.
    pub fn brings(&mut self, fetch: FetchId, root: Option<Root>) {
        self.coming.remove(&fetch);
        let id = self.ids.remove(&Client::Comes(fetch));
        if let (Some(id), Some(root)) = (id, root) {
            self.ids.insert(Client::Is(root), id);
        }
        self.all.comes(fetch, root);
    }

    /// The document is loaded.
    pub fn is_loaded(&mut self, root: Root) {
        self.all.is_loaded(root);
    }

    /// The person takes away what the storage keys keep of which this is true: their workers end, and what they were to answer fails.
    pub fn clears(&mut self, is_its: impl Fn(&str) -> bool) {
        let unread = self.unread.keys().filter(|key| is_its(key));
        self.gone.extend(unread.cloned());
        self.all.clears_keys(is_its);
    }

    /// The site of these storage keys locks, or was just opened: what is known of their workers is what the profile says when it is asked next. What
    /// it was asked before comes to nothing.
    pub fn forgets(&mut self, is_its: impl Fn(&str) -> bool) {
        let unread = self.unread.keys().filter(|key| is_its(key));
        self.gone.extend(unread.cloned());
        self.all.forgets_keys(is_its);
    }

    pub(super) fn id_of(&mut self, client: Client) -> String {
        let id = self.ids.entry(client).or_insert_with(|| {
            let [a, b] = [solving::random(), solving::random()];
            let whole = u128::from(a) << 64 | u128::from(b);
            // RFC 9562 §5.4 UUID Version 4.
            let whole = whole & !(0xf << 76 | 3 << 62) | 4 << 76 | 2 << 62;
            let text = format!("{whole:032x}");
            let parts = [
                &text[..8],
                &text[8..12],
                &text[12..16],
                &text[16..20],
                &text[20..],
            ];
            parts.join("-")
        });
        id.clone()
    }
}

/// The document that a worker's requests are of: at this address, for this storage key.
pub(super) fn record_of(key: &str, address: &str) -> Option<(DocumentRecord, Site)> {
    let url = Url::parse(address, None)?;
    let origin = origin_of_url(&url);
    let site = match key.split_once('^') {
        Some((_, site)) => Site::kept(site),
        None => Site::of_origin(&origin),
    };
    let prohibits_mixed = url.scheme() == "https";
    let record = DocumentRecord {
        name: "p1".to_owned(),
        place: DocumentPlace::new(address.to_owned(), origin),
        referrer_policy: Default::default(),
        record: DocRecord {
            reach: Reach::Observed,
            driven: false,
            pinned: false,
        },
        is_worker: false,
        is_cross_site: key.contains('^'),
        is_without_same_site: false,
        sandbox: Flags::NONE,
        embedder: embedder_policy::Policy::UnsafeNone,
        is_secure: true,
        prohibits_mixed,
        permissions: Arc::default(),
    };
    Some((record, site))
}

/// What an entry of a cache of this storage key has, as an answer.
fn of_entry(key: &str, (head, body): (Head, Vec<u8>)) -> WorkerReply {
    let origin = key.split('^').next().expect("a first part");
    let is_far = matches!(head.kind, Kind::Cors | Kind::Opaque)
        && !fetch_timing::is_allowed(origin, &headers_of(&head));
    WorkerReply {
        head,
        body,
        stream: None,
        brought: Brought {
            is_credentialed: true,
            is_far,
            delivery: Delivery::CacheStorage,
        },
    }
}

/// The request for a script that a job wants: as Chrome 159 sends it, of which that of a module has no cookies.
fn request(asks: &Asks, client: DocumentRecord) -> FetchRequest {
    let (destination, mode, credentials) = match asks.wants {
        Wants::Itself { is_module } => {
            let credentials = match is_module {
                true => Credentials::Omit,
                false => Credentials::SameOrigin,
            };
            (Destination::ServiceWorker, Mode::SameOrigin, credentials)
        }
        Wants::Imported => (Destination::Script, Mode::NoCors, Credentials::Include),
        Wants::Module => (Destination::ServiceWorker, Mode::Cors, Credentials::Omit),
    };
    let is_itself = matches!(asks.wants, Wants::Itself { .. });
    let name = is_itself.then(|| {
        (
            b"Service-Worker".to_vec(),
            b"script".to_vec(),
            Holds::Concrete,
        )
    });
    FetchRequest {
        method: "GET".to_owned(),
        url: asks.address.clone(),
        destination,
        mode,
        credentials,
        referrer: Some(client.url().to_owned()),
        referrer_policy: client.referrer_policy,
        page_headers: name.into_iter().collect(),
        body: None,
        body_class: Body::None,
        provenance: Reach::Derived,
        pinned: Pinned::Unpinned,
        driven: Driven::Undriven,
        address: Holds::Concrete,
        actor: Actor::Page,
        use_cors_preflight: false,
        integrity: String::new(),
        cache_mode: match asks.is_fresh {
            true => CacheMode::NoCache,
            false => CacheMode::Default,
        },
        streams: false,
        last_event_id: None,
        not_before: Instant::now(),
        is_behind: false,
        client: Some(DocumentRecord {
            is_worker: client.is_worker || !is_itself,
            ..client
        }),
        way: Default::default(),
        travels: None,
        around: Arc::new([]),
        is_attack: false,
        user_activation: false,
        asker: Role::Person.into(),
        asks_redirects: is_itself,
        is_prefetch: false,
        guards: Arc::new([]),
        keepalive: false,
        is_upgradeable: false,
        asks_for_form: false,
        by_worker: None,
        how: NavigationType::Navigates,
    }
}

/// The script that this outcome brings, or why it is none.
fn script(address: &str, outcome: &Outcome) -> Result<Script, Fault> {
    let response = match outcome {
        Outcome::Response(response) => response,
        Outcome::Redirect(_) => return Err(Fault::Redirect),
        _ => return Err(Fault::Network),
    };
    if !(200..300).contains(&response.status) {
        return Err(Fault::Status(response.status));
    }
    let header = |of: &Header| {
        Some(caches::Header {
            name: Str::new(String::from_utf8_lossy(&of.name).into_owned())?,
            value: Bytes::new(&of.value[..])?,
        })
    };
    let headers = response.headers.iter().map(header).collect::<Option<_>>();
    let last = response.url_list.last().expect("it has one");
    let head = Head {
        kind: match response.tainting {
            "cors" => Kind::Cors,
            "opaque" => Kind::Opaque,
            _ => Kind::Basic,
        },
        address: Str::new(&last[..]).ok_or(Fault::Network)?,
        redirected: response.url_list.len() > 1,
        status: response.status.into(),
        status_text: Bytes::new(&response.status_text[..]).ok_or(Fault::Network)?,
        headers: headers.and_then(List::new).ok_or(Fault::Network)?,
    };
    Ok(Script {
        address: address.to_owned(),
        head,
        body: response.body.clone(),
    })
}

/// The same the other way: what the worker's renderer has of it.
fn response(of: &Script) -> Response {
    let header = |of: &caches::Header| Header {
        name: of.name.as_bytes().to_vec(),
        value: of.value.to_vec(),
    };
    let mut list = vec![of.head.address.to_string()];
    if of.head.redirected {
        list.insert(0, of.address.clone());
    }
    Response {
        sent_on: Box::default(),
        came_back: None,
        status: u16::try_from(of.head.status).unwrap_or(200),
        status_text: of.head.status_text.to_vec(),
        headers: of.head.headers.iter().map(header).collect(),
        url_list: list.into(),
        body: of.body.clone(),
        stream: None,
        tainting: match of.head.kind {
            Kind::Cors => "cors",
            Kind::Opaque => "opaque",
            _ => "basic",
        },
        computed_type: String::new(),
        referrer: None,
        violates: Box::default(),
        is_posted: false,
        is_for_own_site: false,
        timing: FetchTiming::now(),
        served: None,
        fetch: None,
        is_by_worker: false,
        is_credentialed: false,
        length: of.body.len() as u64,
    }
}

impl Session {
    /// Takes what came to the workers and what they did. When the next thing is due by itself.
    pub(super) fn workers_go_on(&mut self) -> Option<Instant> {
        for at in self.solving.lost_services() {
            self.loses(&at);
        }
        for fetch in self.zone.take_at_workers() {
            self.offers(fetch);
        }
        while let Some((stream, news)) = self.zone.next_worker_news() {
            self.has_news(stream, news);
        }
        self.drops_unwanted();
        self.answers_go_on();
        self.clients_go_on();
        let (waiting, heads, next) = (&self.waiting, &self.heads, &self.next);
        let is_there = |client: Client| match client {
            Client::Is(root) => self.solving.is_there(root),
            Client::Comes(fetch) => {
                let is_it = |of: Option<FetchId>| of == Some(fetch);
                waiting.contains_key(&fetch)
                    || heads.values().any(|of| is_it(of.response.fetch))
                    || next.iter().any(|of| is_it(of.document.fetch))
                    || self.solving.is_coming(fetch)
            }
        };
        self.serving.all.retains(is_there);
        let asks = |root: Root| {
            let is_its =
                |of: &&Then| matches!(of, Then::Solving(owed) if owed.visits() == Some(root));
            waiting.values().filter(is_its).count()
        };
        self.serving.all.are_quiet(Instant::now(), asks);
        self.serving.ids.retain(|client, _| is_there(*client));
        self.serving
            .coming
            .retain(|fetch, _| is_there(Client::Comes(*fetch)));
        let due = self.serving.all.sweeps(Instant::now());
        self.acts_of_workers();
        due
    }

    /// Tells the workers of the requests that whoever made them gave up.
    fn drops_unwanted(&mut self) {
        let zone = &self.zone;
        self.serving
            .all
            .drops(|fetch| zone.at_worker(fetch).is_some());
        let is_gone =
            |of: &mut Answering| of.stream.is_none() && zone.at_worker(of.fetch).is_none();
        let gone: Vec<Answering> = self.serving.answering.extract_if(.., is_gone).collect();
        for Answering { at, number, .. } in gone {
            self.solving
                .tells_service(&at, Event::Drops { number }, None);
        }
    }

    /// The storage key of what this fetch brings, where a worker may serve that.
    fn key_of_coming(&self, fetch: FetchId) -> Option<String> {
        let asks = self.zone.at_worker(fetch)?;
        let url = Url::parse(asks.address, None)?;
        let origin = origin_of_url(&url);
        if asks.is_anew || !potentially_trustworthy(&origin) {
            return None;
        }
        let (Some(Then::Solving(owed)), Some(client), Some(top)) =
            (self.waiting.get(&fetch), asks.client, asks.top_level)
        else {
            return Session::key_of(&origin, false, &Site::of_origin(&origin));
        };
        if !client.is_secure || owed.is_apart() {
            return None;
        }
        match owed.brings_frame() {
            true => {
                let is_cross_site = client.is_cross_site || Site::of_url(&url) != *top;
                Session::key_of(&origin, is_cross_site, top)
            }
            false => Session::storage_key(client, top),
        }
    }

    /// The document of the visit that this fetch is of.
    ///
    /// Residual. Not covered: what a module worker imports before it runs, which its owner asks for. The next diff builds: the worker's document, named
    /// beside such a request. Absence shows as: a module worker below the scope of another service worker than its page's, whose imports come to that
    /// of the page.
    fn asked_by(&self, fetch: FetchId) -> Option<Client> {
        match self.waiting.get(&fetch) {
            Some(Then::Solving(owed)) => owed.visits().map(Client::Is),
            _ => None,
        }
    }

    /// The document in whose place the one is to stand that this fetch brings, where it is of this storage key: Chrome 159 has the event of a navigation
    /// name that as its client.
    fn replaces(&mut self, fetch: FetchId, key: &str) -> Option<Client> {
        let root = match self.waiting.get(&fetch)? {
            Then::Solving(owed) => self.solving.replaces(owed)?,
            Then::Seed { tab, .. } => self.tabs.get_mut(*tab)?.solved?,
            _ => return None,
        };
        let is_its = self.key_at(root).as_deref() == Some(key);
        is_its.then_some(Client::Is(root))
    }

    /// Whether a worker answers this fetch, which stands before that.
    fn offers(&mut self, fetch: FetchId) {
        let Some(asks) = self.zone.at_worker(fetch) else {
            return;
        };
        let (address, is_navigation) = (asks.address.to_owned(), asks.is_navigation);
        let is_workers = asks.is_workers;
        let (client, own) = match is_navigation {
            true => {
                let key = self.key_of_coming(fetch);
                self.serving.goes_to(fetch, key.clone());
                let Some(key) = key else {
                    return self.zone.goes_past_worker(&mut self.net, fetch);
                };
                if !self.serving.all.knows(&key) {
                    return self.reads(key, Waits::Fetch(fetch));
                }
                let all = &mut self.serving.all;
                let is_served = all.reserves((&key, &address), (fetch, is_workers));
                // A worker's script is asked for by who made it.
                let by = match is_workers {
                    true => self.asked_by(fetch),
                    false => self.replaces(fetch, &key),
                };
                (is_served.then_some(Client::Comes(fetch)), by)
            }
            false => {
                let client = self.asked_by(fetch);
                let client = client.filter(|client| self.serving.all.has_worker(*client));
                (client, client)
            }
        };
        let asked = client.and_then(|_| self.zone.for_worker(fetch));
        let (Some(client), Some(asked)) = (client, asked) else {
            return self.zone.goes_past_worker(&mut self.net, fetch);
        };
        let resulting = is_navigation.then(|| self.serving.id_of(client));
        let own = own.map(|own| self.serving.id_of(own));
        let asked = Fetch {
            fetch,
            asked,
            client: own.unwrap_or_default(),
            resulting: resulting.unwrap_or_default(),
            is_raced: false,
        };
        self.serving.all.fetches(client, asked);
    }

    /// Has the profile say what it has of this key, for which this waits.
    fn reads(&mut self, key: String, waits: Waits) {
        let all = self.serving.unread.entry(key.clone()).or_insert_with(|| {
            self.sites.asks_workers(key);
            Vec::new()
        });
        all.push(waits);
    }

    pub(super) fn workers_are_known(&mut self, key: String, bytes: Option<&[u8]>) {
        let bytes = bytes.filter(|_| !self.serving.gone.remove(&key));
        self.serving.all.is_known(&key, bytes);
        for waits in self.serving.unread.remove(&key).into_iter().flatten() {
            match waits {
                Waits::Fetch(fetch) => self.offers(fetch),
                Waits::Asks(owed, document, does) => {
                    self.asks_workers(*owed, (Some(key.clone()), *document), does);
                }
            }
        }
        self.acts_of_workers();
    }

    /// A document does this to the service workers of its key.
    pub(super) fn asks_workers(
        &mut self,
        owed: Owed,
        (key, document): (Option<String>, DocumentRecord),
        does: Does,
    ) {
        let may = owed.is_of_visit() || does == Does::Finds;
        let Some(key) = key.filter(|_| may && document.is_secure) else {
            return self.solving.workers_did(owed, &Done::Apart);
        };
        if !self.serving.all.knows(&key) {
            let waits = Waits::Asks(Box::new(owed), Box::new(document), does);
            return self.reads(key, waits);
        }
        if let Does::Names { .. } | Does::Matches { .. } = &does {
            let clients = self.clients_of(owed.page(), &does);
            return self.solving.workers_did(owed, &clients);
        }
        if let Does::Ahead { number } = does {
            return self.takes_ahead(owed, number);
        }
        if let Does::Navigates { client, address } = &does {
            return self.navigates(owed, client, address);
        }
        let serving = &mut self.serving;
        serving.last += 1;
        let by = By {
            key: &key,
            document: &document,
            worker: self.solving.service_at(owed.page()),
        };
        serving.all.asks(serving.last, &by, does);
        serving.asked.insert(serving.last, owed);
        self.acts_of_workers();
    }

    /// §3.6 NavigationPreloadManager: the request that the worker is to answer with this event is sent beside it.
    fn goes_ahead(&mut self, at: &At, number: u32) {
        let ahead = self.serving.all.is_ahead(at, number);
        let sent =
            ahead.and_then(|(of, value)| self.zone.sends_ahead(&mut self.net, of, Some(value)));
        if let Some(fetch) = sent {
            let at = (at.clone(), number);
            self.waiting
                .insert(fetch, Then::Ahead(at.0.clone(), number));
            self.serving.ahead.insert(at, Ahead::Sent(fetch));
        }
    }

    /// §4.5 "race-network-and-fetch-handler": the server is asked beside the worker.
    fn races(&mut self, at: &At, number: u32) {
        let Some(of) = self.serving.all.fetch_of(at, number) else {
            return;
        };
        let sent = self.zone.sends_ahead(&mut self.net, of, None);
        if let Some(sent) = sent {
            self.waiting.insert(sent, Then::Race(of));
            let race = Race {
                event: (at.clone(), number),
                sent,
                asks: None,
                said: None,
                is_passed: false,
                is_over: false,
            };
            self.serving.races.insert(of, race);
        }
    }

    /// The server's answer is there. It is that of the request where it is a good one, or where the worker has none.
    pub(super) fn has_race(&mut self, of: FetchId, outcome: Outcome) {
        let Some(race) = self.serving.races.get_mut(&of) else {
            return;
        };
        race.said = Some(Box::new(again(&outcome)));
        let (owed, is_passed) = (race.asks.take(), race.is_passed);
        if race.is_over {
            self.serving.races.remove(&of);
        }
        let is_good = matches!(&outcome, Outcome::Response(of) if (200..300).contains(&of.status));
        if let Some(owed) = owed {
            self.answers_asker(owed, again(&outcome));
        }
        if is_good || is_passed {
            self.server_answers(of, outcome);
        }
    }

    /// Where the server has no response the request is sent as any other, by which who made it hears why.
    fn server_answers(&mut self, of: FetchId, outcome: Outcome) {
        match outcome {
            Outcome::Response(response) => self.zone.is_raced(&mut self.net, of, response),
            Outcome::Redirect(paused) => self.zone.is_led_on(&mut self.net, of, *paused),
            _ => self.zone.goes_past_worker(&mut self.net, of),
        }
    }

    /// The worker has this for what it asked for as the request of its event.
    fn answers_asker(&mut self, owed: Owed, outcome: Outcome) {
        let outcome = match outcome {
            Outcome::Redirect(paused) if !owed.is_navigation() => {
                match self.zone.follows(&mut self.net, *paused) {
                    Some(fetch) => {
                        self.waiting.insert(fetch, Then::Solving(owed));
                        return;
                    }
                    None => Outcome::NetworkError {
                        why: "nobody follows that redirect".to_owned(),
                    },
                }
            }
            outcome => outcome,
        };
        let mut zone = solving::Zone {
            net: &mut self.net,
            fetch: &mut self.zone,
        };
        self.solving.answered(owed, outcome, &mut zone);
    }

    /// No worker answers this fetch.
    fn goes_on(&mut self, fetch: FetchId) {
        let said = match self.serving.races.get_mut(&fetch) {
            None => return self.zone.goes_past_worker(&mut self.net, fetch),
            Some(race) => {
                race.is_passed = true;
                race.said.as_ref().map(|said| again(said))
            }
        };
        if let Some(said) = said {
            self.server_answers(fetch, said);
        }
    }

    /// The event is over, or its worker. What somebody waits for has its answer yet.
    fn ends_races(&mut self, is_its: impl Fn(&At, u32) -> bool) {
        let zone = &self.zone;
        let is_over = |of: &FetchId, race: &mut Race| {
            let is_its = is_its(&race.event.0, race.event.1);
            let is_wanted = race.asks.is_some() || race.is_passed && zone.at_worker(*of).is_some();
            race.is_over |= is_its;
            is_its && !(race.said.is_none() && is_wanted)
        };
        let gone = self.serving.races.extract_if(.., is_over);
        for (_, race) in gone.collect::<Vec<_>>() {
            if self.waiting.remove(&race.sent).is_some() {
                self.zone.cancel(&mut self.net, race.sent);
            }
            if let Some(owed) = race.asks {
                let why = "the event that it is for is over".to_owned();
                self.answers_asker(owed, Outcome::NetworkError { why });
            }
        }
    }

    /// A cache of the key is to have it: §4.5 "cache".
    fn looks(&mut self, fetch: FetchId, key: String, name: Option<String>) {
        let Some(asked) = self.zone.for_worker(fetch) else {
            return self.zone.goes_past_worker(&mut self.net, fetch);
        };
        let number = self.sites.finds(key.clone(), name, asked);
        let looks = (fetch, Instant::now(), key);
        self.serving.looks.insert(number, looks);
    }

    /// What came of it is there, and the worker did not ask for it yet.
    pub(super) fn has_ahead(&mut self, at: At, number: u32, outcome: Outcome) {
        if let Some(of) = self.serving.ahead.get_mut(&(at, number)) {
            *of = Ahead::Came(Box::new(outcome));
        }
    }

    /// The worker asks for the reply.
    fn takes_ahead(&mut self, owed: Owed, number: u32) {
        let at = self.solving.service_at(owed.page()).cloned();
        let event = at.map(|at| (at, number));
        let mut races = self.serving.races.values_mut();
        if let Some(race) = races.find(|race| Some(&race.event) == event.as_ref()) {
            match &race.said {
                Some(said) => {
                    let said = again(said);
                    self.answers_asker(owed, said);
                }
                None => race.asks = Some(owed),
            }
            return;
        }
        let of = event.and_then(|event| self.serving.ahead.get_mut(&event));
        let outcome = match of {
            Some(Ahead::Sent(fetch)) if self.waiting.contains_key(fetch) => {
                self.waiting.insert(*fetch, Then::Solving(owed));
                return;
            }
            Some(of) => match std::mem::replace(of, Ahead::Taken) {
                Ahead::Came(outcome) => Some(*outcome),
                _ => None,
            },
            None => None,
        };
        let why = "no event waits for it".to_owned();
        let outcome = outcome.unwrap_or(Outcome::NetworkError { why });
        self.answers_asker(owed, outcome);
    }

    /// The event is over, or its worker: nobody has a use for what did not come by now.
    fn drops_ahead(&mut self, is_its: impl Fn(&At, u32) -> bool) {
        self.ends_races(&is_its);
        let ahead = &mut self.serving.ahead;
        let gone = ahead.extract_if(.., |(at, number), _| is_its(at, *number));
        let gone: Vec<Ahead> = gone.map(|(_, of)| of).collect();
        for of in gone {
            let Ahead::Sent(fetch) = of else {
                continue;
            };
            let Some(then) = self.waiting.remove(&fetch) else {
                continue;
            };
            self.zone.cancel(&mut self.net, fetch);
            if let Then::Solving(owed) = then {
                let why = "the event that it is for is over".to_owned();
                self.answers_asker(owed, Outcome::NetworkError { why });
            }
        }
    }

    pub(super) fn acts_of_workers(&mut self) {
        while let Some(act) = self.serving.all.next_act() {
            match act {
                Act::Asks(asks) => self.fetches_script(asks),
                Act::Begins(at) => {
                    if !self.begins_service(&at) {
                        self.serving.all.gone(&at);
                    }
                }
                Act::Sends(at, event) => {
                    let mut navigation = None;
                    if let Event::Fetches { number, beside, .. } = &event {
                        match beside {
                            Some(Beside::Preload) => self.goes_ahead(&at, *number),
                            Some(Beside::Race) => self.races(&at, *number),
                            None => {}
                        }
                        let fetch = self.serving.all.fetch_of(&at, *number);
                        if let Some(fetch) = fetch {
                            self.zone.asks_worker(fetch);
                        }
                        navigation = fetch.and_then(|of| self.zone.navigation(of));
                    }
                    self.solving.tells_service(&at, event, navigation);
                }
                Act::Ends(at) => {
                    self.solving.ends_service(&at);
                    self.drops_answers(&at);
                }
                Act::Answers(number, done) => {
                    if let Some(owed) = self.serving.asked.remove(&number) {
                        self.is_answered(owed, done);
                    }
                }
                Act::Tells(key, change) => self.tells_change(&key, change),
                Act::Claims(key, registration) => self.claims(&key, registration),
                Act::Routes(fetch, source) => self.zone.is_routed(fetch, source),
                Act::Looks(fetch, key, name) => self.looks(fetch, key, name),
                Act::GoesOn(fetch) => self.goes_on(fetch),
                Act::Again(fetch) => self.offers(fetch),
                Act::Fails(fetch) => self.zone.worker_answers(&mut self.net, fetch, None),
                Act::Keeps(key) => {
                    let kept = self.serving.all.kept(&key);
                    self.sites.keeps_workers(key, kept);
                }
            }
        }
    }

    fn is_answered(&mut self, owed: Owed, done: Done) {
        let Done::Has { registration, .. } = done else {
            return self.solving.workers_did(owed, &done);
        };
        self.serving.answers += 1;
        let (page, answer) = (owed.page(), self.serving.answers);
        let done = Done::Has {
            registration,
            answer,
        };
        self.solving.workers_did(owed, &done);
        self.solving.is_told_behind(page, answer);
    }

    fn claims(&mut self, key: &str, registration: u32) {
        let all = self.solving.documents();
        let all = all.filter(|(root, document, site)| {
            let is_its = Session::storage_key(document, site).as_deref() == Some(key);
            is_its && document.is_secure && self.solving.is_there(*root)
        });
        let all = all.map(|(root, document, _)| (root, document.url()));
        if let Some((told, all)) = self.serving.all.claims((key, registration), all) {
            self.solving.are_claimed(&told, &all);
        }
    }

    fn tells_change(&mut self, key: &str, change: Change) {
        let stores = Stores::Workers { change };
        self.solving.stored(None, &stores, |document, site| {
            Session::storage_key(document, site).as_deref() == Some(key)
        });
    }

    fn fetches_script(&mut self, asks: Asks) {
        let own = match (&asks.wants, &asks.by) {
            (Wants::Itself { .. }, Some(by)) => Some(by.clone()),
            _ => None,
        };
        let of = record_of(&asks.key, &asks.worker);
        let (record, site) = of.expect("the address of a worker was looked at");
        let request = request(&asks, own.unwrap_or(record));
        let fetch = self.zone.begin(&mut self.net, request, Some(site));
        self.waiting
            .insert(fetch, Then::WorkerScript(Box::new(asks)));
    }

    pub(super) fn has_script(&mut self, asks: &Asks, outcome: Outcome) {
        let is_cached = match &outcome {
            Outcome::Response(response) => response.timing.is_cached(),
            _ => false,
        };
        let came = script(&asks.address, &outcome);
        self.serving.all.came(asks, came, is_cached);
        self.acts_of_workers();
    }

    /// A worker asks for a script of its own: one that the zone has, or one that it imports for the first time.
    pub(super) fn asks_script(&mut self, owed: Owed, address: &str) {
        let Some(at) = self.solving.service_at(owed.page()).cloned() else {
            return;
        };
        let known = self.serving.all.script(&at, address);
        let may = self.serving.all.may_import(&at);
        let mut zone = solving::Zone {
            net: &mut self.net,
            fetch: &mut self.zone,
        };
        let outcome = match (known, may) {
            (Some(script), _) => Outcome::Response(response(&script)),
            (None, Some(is_fresh)) => {
                if let Some((fetch, owed)) = self.solving.imports(owed, is_fresh, &mut zone) {
                    self.waiting.insert(fetch, Then::Import(Box::new(owed), at));
                }
                return;
            }
            (None, None) => Outcome::NetworkError {
                why: "a service worker that is installed has no other script".to_owned(),
            },
        };
        self.solving.answered(owed, outcome, &mut zone);
    }

    pub(super) fn has_import(&mut self, owed: Owed, at: &At, outcome: Outcome) {
        if let Ok(script) = script(owed.address(), &outcome) {
            self.serving.all.imports(at, script);
        }
        let mut zone = solving::Zone {
            net: &mut self.net,
            fetch: &mut self.zone,
        };
        self.solving.answered(owed, outcome, &mut zone);
    }

    /// Whether the renderer of the worker is there now.
    fn begins_service(&mut self, at: &At) -> bool {
        let Some(runs) = self.serving.all.opens(at) else {
            return false;
        };
        let Some((document, site)) = record_of(&at.key, &runs.worker.address) else {
            return false;
        };
        let is_isolated = self.serving.all.embedder(at).isolates();
        let opens = || {
            let mut window = Window::COMMON;
            window.is_hidden = true;
            Some(Opens {
                kind: Str::new("text/html")?,
                browser: super::browser()?,
                window,
                time: solving::now(),
                within: Some(apiclient_messages::visit::Within {
                    around: List::new(Vec::new())?,
                    windows: List::new(Vec::new())?,
                    sandbox: document.sandbox.into(),
                    withheld: document.permissions.withheld().parts(),
                    is_cross_site: document.is_cross_site,
                    opens_alone: true,
                    site: Str::new(site.key())?,
                    base: Str::new("")?,
                    own: Str::new("")?,
                }),
                runs: Some(runs.clone()),
                isolated: is_isolated,
                seed: solving::random(),
                secret: std::array::from_fn(|_| solving::random()),
                ..Opens::at(document.url())?
            })
        };
        let room = platform::commit_room();
        let opens = opens().filter(|_| room > RESERVE);
        let of = (document, site);
        let script = self.serving.all.digest(at);
        let room = room.saturating_sub(RESERVE);
        self.solving
            .begins_service(&self.pump, (at, script), of, opens, room)
    }

    pub(super) fn loses(&mut self, at: &At) {
        self.solving.ends_service(at);
        self.serving.all.gone(at);
        self.drops_answers(at);
    }

    /// The renderer of a service worker says this. That of any other page says nothing by it.
    pub(super) fn service_says(&mut self, page: PageId, says: Says) {
        let Some(at) = self.solving.service_at(page).cloned() else {
            return;
        };
        match says {
            Says::Answers {
                number,
                of,
                has_body,
            } => self.answers(at, number, of, has_body),
            Says::Body { number, bytes } => self.has_body(&at, number, &bytes),
            Says::Whole { number, is_good } => self.is_whole(&at, number, is_good),
            says => {
                if let Says::Ends { number, .. } = &says {
                    self.solving.event_ends(page, *number);
                    self.drops_ahead(|of, event| *of == at && event == *number);
                }
                self.serving.all.says(&at, &says);
                self.acts_of_workers();
            }
        }
        self.answers_go_on();
    }

    /// A worker answers a request with this.
    fn answers(&mut self, at: At, number: u32, of: Of, has_body: bool) {
        let Some(fetch) = self.serving.all.answers(&at, number) else {
            return;
        };
        let mut brought = Brought::MADE;
        let (head, body) = match of {
            Of::Reply { request } => {
                let head = match self.solving.reply_of(&at, request) {
                    Named::Is(head, None, its) => {
                        brought = its;
                        Some(head)
                    }
                    Named::Is(..) | Named::Comes => None,
                    Named::Nothing => return self.is_no_answer(fetch),
                };
                let is_read = head.is_some() && has_body;
                let body = match is_read {
                    true => From::Worker,
                    false => From::Zone(request),
                };
                (head, body)
            }
            Of::Entry { entry } => {
                let number = self.sites.asks_reply(at.key.clone(), entry);
                (None, From::Profile(number))
            }
            Of::Made { head } if !solving::is_a_scripts(&head) => return self.is_no_answer(fetch),
            Of::Made { head } if has_body => (Some(head), From::Worker),
            Of::Made { head } => {
                let reply = WorkerReply {
                    head,
                    body: Vec::new(),
                    stream: None,
                    brought,
                };
                return self.zone.worker_answers(&mut self.net, fetch, Some(reply));
            }
        };
        let mut new = Answering {
            at,
            number,
            fetch,
            head,
            body,
            came: Vec::new(),
            stream: None,
            length: 0,
            brought,
        };
        if body == From::Worker && self.zone.is_streamed(fetch) {
            let stream = self.zone.stream_of_worker();
            let head = new.head.take().expect("the worker says the body alone");
            new.stream = Some((stream, 0));
            let reply = WorkerReply {
                head,
                body: Vec::new(),
                stream: Some(stream),
                brought,
            };
            self.zone.worker_answers(&mut self.net, fetch, Some(reply));
        }
        self.serving.answering.push(new);
        // Who asked has the head before anything of the body comes.
        self.settle();
    }

    fn is_no_answer(&mut self, fetch: FetchId) {
        self.zone.worker_answers(&mut self.net, fetch, None);
    }

    fn answering(&self, at: &At, number: u32) -> Option<usize> {
        let mut all = self.serving.answering.iter();
        all.position(|of| of.number == number && of.at == *at && of.body == From::Worker)
    }

    /// The next bytes of such a body.
    fn has_body(&mut self, at: &At, number: u32, bytes: &[u8]) {
        let Some(place) = self.answering(at, number) else {
            return;
        };
        let of = &mut self.serving.answering[place];
        of.length += bytes.len() as u64;
        let Some((stream, ahead)) = &mut of.stream else {
            of.came.extend_from_slice(bytes);
            if of.came.len() > Request::BODY {
                let of = self.serving.answering.remove(place);
                self.is_no_answer(of.fetch);
            } else {
                // Who waits for all of it takes it as it comes.
                let bytes = u32::try_from(bytes.len()).expect("a piece is short");
                let event = Event::Takes { number, bytes };
                self.solving.tells_service(at, event, None);
            }
            return;
        };
        let stream = *stream;
        *ahead += bytes.len();
        if *ahead > AHEAD + PIECE {
            // No renderer of ours sends so much that nobody took.
            return self.loses(at);
        }
        if !bytes.is_empty() {
            self.hear_stream(stream, FromStream::Bytes(bytes.to_vec()));
        }
    }

    fn is_whole(&mut self, at: &At, number: u32, is_good: bool) {
        let Some(place) = self.answering(at, number) else {
            return;
        };
        let mut of = self.serving.answering.remove(place);
        match (of.stream, is_good) {
            (Some((stream, _)), true) => {
                let length = if of.brought.is_far { 0 } else { of.length };
                let end = FromStream::Ended(Ok(length));
                self.hear_stream(stream, end);
            }
            (Some((stream, _)), false) => self.ends_early(stream),
            (None, true) => {
                let head = of.head.take().expect("it was said first");
                let reply = WorkerReply {
                    head,
                    body: of.came,
                    stream: None,
                    brought: of.brought,
                };
                self.zone
                    .worker_answers(&mut self.net, of.fetch, Some(reply));
            }
            (None, false) => self.is_no_answer(of.fetch),
        }
    }

    fn ends_early(&mut self, stream: u64) {
        let why = "the service worker ended".to_owned();
        let why = apiclient_net::SendError::Network(why);
        self.hear_stream(stream, FromStream::Ended(Err(why)));
    }

    /// Whoever has the body of an answer took some of it, or wants no more.
    fn has_news(&mut self, stream: u64, news: WorkerNews) {
        let mut all = self.serving.answering.iter_mut();
        let is_it = |of: &&mut Answering| of.stream.is_some_and(|(own, _)| own == stream);
        let Some(of) = all.find(is_it) else {
            return;
        };
        let (at, number) = (of.at.clone(), of.number);
        let event = match news {
            WorkerNews::Taken(bytes) => {
                let (_, ahead) = of.stream.as_mut().expect("just seen");
                *ahead = ahead.saturating_sub(bytes);
                let bytes = u32::try_from(bytes).unwrap_or(u32::MAX);
                Event::Takes { number, bytes }
            }
            WorkerNews::Dropped => {
                let is_other = |of: &Answering| of.at != at || of.number != number;
                self.serving.answering.retain(is_other);
                Event::Drops { number }
            }
        };
        self.solving.tells_service(&at, event, None);
    }

    /// The body of an entry is there that a worker answers with, or whether a cache has one that a route asks for.
    pub(super) fn has_entry(&mut self, number: u64, reply: Option<(Head, Vec<u8>)>) {
        if let Some((fetch, since, key)) = self.serving.looks.remove(&number) {
            let Some(reply) = reply else {
                return self.zone.goes_past_worker(&mut self.net, fetch);
            };
            self.zone.is_of_cache(fetch, since);
            let reply = of_entry(&key, reply);
            return self.zone.worker_answers(&mut self.net, fetch, Some(reply));
        }
        let mut all = self.serving.answering.iter();
        let place = all.position(|of| of.body == From::Profile(number));
        if let Some(place) = place {
            let of = self.serving.answering.remove(place);
            let reply = reply.map(|reply| of_entry(&of.at.key, reply));
            self.zone.worker_answers(&mut self.net, of.fetch, reply);
        }
    }

    /// Answers with those bodies that no worker may read, once they are whole.
    fn answers_go_on(&mut self) {
        let mut place = 0;
        while let Some(of) = self.serving.answering.get(place) {
            let From::Zone(request) = of.body else {
                place += 1;
                continue;
            };
            let reply = match self.solving.reply_of(&of.at, request) {
                Named::Comes => {
                    place += 1;
                    continue;
                }
                Named::Is(head, body, brought) => Some(WorkerReply {
                    head,
                    body: body.unwrap_or_default(),
                    stream: None,
                    brought,
                }),
                Named::Nothing => None,
            };
            let of = self.serving.answering.remove(place);
            self.zone.worker_answers(&mut self.net, of.fetch, reply);
        }
    }

    /// The renderer of the worker is gone, with what it had not said yet.
    fn drops_answers(&mut self, at: &At) {
        self.drops_ahead(|of, _| of == at);
        let is_its = |of: &mut Answering| of.at == *at && !matches!(of.body, From::Profile(_));
        let gone: Vec<Answering> = self.serving.answering.extract_if(.., is_its).collect();
        for of in gone {
            match of.stream {
                Some((stream, _)) => self.ends_early(stream),
                None => self.is_no_answer(of.fetch),
            }
        }
    }
}
