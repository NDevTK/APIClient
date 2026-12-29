//! Fetch §4.4 HTTP fetch, the steps for a request whose "service-workers mode" is "all": a service worker may answer it. The fetch stops there, before
//! the egress decision, since what a worker answers goes to nobody; the session has the workers and says how it goes on. One that no worker answers
//! is a request as any other from there on.

use apiclient_messages::caches::{self, Head, Kind};
use apiclient_messages::service_workers;
use apiclient_messages::timing::{Delivery, Source};
use apiclient_messages::{Bytes, Cache, List, Mode, Policy, Redirect, Str};
use apiclient_net::{Header, NetProcess};
use apiclient_view::endpoint::{Answerer as By, Outcome as ObservedOutcome};
use apiclient_zone::chrome_request::CacheMode;
use apiclient_zone::egress_policy::Bytes as Holds;
use apiclient_zone::request_referrer::ReferrerPolicy;
use fetch_metadata::{Destination, Origin};
use std::time::Instant;
use url::Url;

use super::{
    Answer, DocumentRecord, Exchange, Fetch, FetchId, Leg, Outcome, Paused, Response, Tainting,
    ZoneFetch, computed_type, origin_of_url,
};
use crate::embedder_policy;
use crate::fetch_timing::FetchTiming;
use crate::history_store;
use crate::site::Site;

/// A request that a worker may answer.
pub struct Asks<'a> {
    pub address: &'a str,
    /// Whether what it brings is a document or a worker, so that its address says who may answer it, and not its client.
    pub is_navigation: bool,
    pub is_workers: bool,
    /// The person loads it past every cache: Handle Fetch has no worker then.
    pub is_anew: bool,
    pub client: Option<&'a DocumentRecord>,
    pub top_level: Option<&'a Site>,
}

/// The headers of a request that are the browser's own, though a worker reads them.
pub const BROWSERS: [&str; 4] = [
    "user-agent",
    "sec-ch-ua",
    "sec-ch-ua-mobile",
    "sec-ch-ua-platform",
];

/// What a worker answers.
pub struct Reply {
    pub head: Head,
    pub body: Vec<u8>,
    /// Where the body comes behind its head: a number that `is_workers` knows.
    pub stream: Option<u64>,
    pub brought: Brought,
}

/// What the zone has of a response beside itself.
#[derive(Clone, Copy)]
pub struct Brought {
    /// Whether the request that brought it had credentials, of an opaque one. One of a cache is taken for such.
    ///
    /// Residual. Not covered: that of an entry of a cache. The next diff builds: the fact beside the entry's head. Absence shows as: a page with
    /// `Cross-Origin-Embedder-Policy: credentialless` that has no picture which its worker cached without credentials.
    pub is_credentialed: bool,
    /// Whether it is of another origin that lets no page know its times.
    pub is_far: bool,
    pub delivery: Delivery,
}

impl Brought {
    /// Of one that a script made.
    pub const MADE: Brought = Brought {
        is_credentialed: false,
        is_far: false,
        delivery: Delivery::Cache,
    };
}

/// See `ZoneFetch::navigation`.
pub struct Navigation(Box<Fetch>);

impl Navigation {
    /// Whether it is what is asked for with this method at this address.
    pub fn is(&self, method: &str, address: &str) -> bool {
        let own = self.0.url_list.last().expect("a URL list is never empty");
        self.0.method == method && own.as_str() == address
    }
}

/// The streams that come of workers have numbers that no send of the network process has.
const STREAMS: u64 = 1 << 63;

/// What became of a body that comes of a worker.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum News {
    Taken(usize),
    Dropped,
}

pub fn is_workers(stream: u64) -> bool {
    stream & STREAMS != 0
}

impl Fetch {
    /// Whether a worker may answer its next hop: of one that is no navigation the first, and those behind it as long as a worker leads there.
    pub(super) fn may_have_worker(&self) -> bool {
        let is_first = self.url_list.len() == 1;
        let may = is_first || self.is_led_by_worker || self.brings_client();
        self.asks_worker && self.r.by_worker.is_some() && may
    }

    /// The same request before its first hop, at the address that it came to, for no worker.
    fn again(&self) -> Fetch {
        let mut f = Fetch {
            hop: None,
            behind_worker: None,
            stream: None,
            timing: FetchTiming::now(),
            before: self.url_list.len() - 1,
            ..self.clone()
        };
        (f.r.by_worker, f.r.asks_redirects) = (None, true);
        // The tab goes nowhere by it.
        f.r.travels = None;
        f
    }

    /// Fetch §2.2.5 "non-subresource request".
    fn brings_client(&self) -> bool {
        self.navigation
            || matches!(
                self.r.destination,
                Destination::Worker | Destination::SharedWorker
            )
    }
}

impl ZoneFetch {
    /// Stops the fetch where it is one for a worker, whose hop is known now. Else its preflight is given back.
    pub(super) fn stops_at_worker(
        &mut self,
        net: &mut NetProcess,
        id: FetchId,
        preflight: Option<Exchange>,
    ) -> Option<Option<Exchange>> {
        let f = self
            .fetches
            .get_mut(&id)
            .expect("a hop of a fetch being made");
        if !f.may_have_worker() {
            return Some(preflight);
        }
        f.behind_worker = preflight.map(Box::new);
        let h = f.hop();
        let x = Exchange {
            act: f.act(),
            asks_credentials: f.hop().asks_credentials,
            answerer: h.answerer,
            refusal: None,
            key: None,
            partition: h.partition.clone(),
            hop: h.index,
            cookies: Vec::new(),
        };
        self.start(net, id, Leg::Worker, x);
        None
    }

    /// Those that stopped since the last call.
    pub fn take_at_workers(&mut self) -> Vec<FetchId> {
        std::mem::take(&mut self.at_workers)
    }

    /// One that stopped, or none that is no more.
    pub fn at_worker(&self, id: FetchId) -> Option<Asks<'_>> {
        let f = self.fetches.get(&id)?;
        let address = f.url_list.last().expect("a URL list is never empty");
        Some(Asks {
            address: address.as_str(),
            is_navigation: f.brings_client(),
            is_workers: f.brings_client() && !f.navigation,
            is_anew: f.navigation && f.r.cache_mode == CacheMode::Reload,
            client: f.r.client.as_ref(),
            top_level: f.top_level.as_ref(),
        })
    }

    /// The static routes of its worker were asked, of which this is the source for it.
    pub fn is_routed(&mut self, id: FetchId, source: Option<Source>) {
        if let Some(f) = self.fetches.get_mut(&id) {
            f.timing.is_routed(source);
        }
    }

    /// A cache has the answer to it, which was looked for since `at`.
    pub fn is_of_cache(&mut self, id: FetchId, at: Instant) {
        if let Some(f) = self.fetches.get_mut(&id) {
            f.timing.is_of_cache(at);
        }
    }

    /// A worker is asked for it now.
    pub fn asks_worker(&mut self, id: FetchId) {
        if let Some(f) = self.fetches.get_mut(&id) {
            f.timing.asks_worker();
        }
    }

    /// The request as a worker has it, or none where no message holds it.
    pub fn for_worker(&self, id: FetchId) -> Option<service_workers::Asked> {
        let f = self.fetches.get(&id)?;
        // What the network's part of the browser puts there is not the page's to read.
        const HIDDEN: [&str; 12] = [
            "accept-encoding",
            "accept-language",
            "cache-control",
            "content-length",
            "cookie",
            "origin",
            "pragma",
            "priority",
            "range",
            "referer",
            "sec-purpose",
            "last-event-id",
        ];
        let own = |name: &[u8]| {
            let mut own = f.page.iter();
            own.any(|(of, _, _)| of.eq_ignore_ascii_case(name))
        };
        let mut headers = Vec::new();
        for of in f.actual_fields(None, &[]) {
            let name = String::from_utf8_lossy(&of.name).to_ascii_lowercase();
            let is_hidden = name.starts_with("sec-fetch-") || HIDDEN.contains(&&name[..]);
            if !is_hidden || own(&of.name) {
                headers.push(caches::Header {
                    name: Str::new(name)?,
                    value: Bytes::new(of.value)?,
                });
            }
        }
        let current = f.url_list.last().expect("a URL list is never empty");
        // As the policy leaves it.
        let mut all = f.actual_fields(None, &[]).into_iter();
        let referrer = all.find(|of| of.name.eq_ignore_ascii_case(b"referer"));
        let referrer = referrer.map(|of| String::from_utf8_lossy(&of.value).into_owned());
        Some(service_workers::Asked {
            method: Str::new(&f.method[..])?,
            address: Str::new(current.as_str())?,
            headers: List::new(headers)?,
            body: match &f.body {
                Some(body) => Some(Bytes::new(&body[..])?),
                None => None,
            },
            destination: Str::cut(match f.r.destination {
                Destination::None => "",
                of => of.name(),
            }),
            mode: match f.r.mode {
                _ if f.navigation => Mode::Navigate,
                fetch_metadata::Mode::SameOrigin => Mode::SameOrigin,
                fetch_metadata::Mode::NoCors => Mode::NoCors,
                _ => Mode::Cors,
            },
            credentials: f.r.credentials.clone(),
            cache: match f.r.cache_mode {
                CacheMode::Default => Cache::Default,
                CacheMode::NoStore => Cache::NoStore,
                CacheMode::Reload => Cache::Reload,
                CacheMode::NoCache => Cache::NoCache,
                CacheMode::ForceCache => Cache::ForceCache,
                CacheMode::OnlyIfCached => Cache::OnlyIfCached,
            },
            redirect: f.r.by_worker.clone()?,
            referrer: Str::new(referrer.unwrap_or_default())?,
            policy: match f.policy {
                ReferrerPolicy::NoReferrer => Policy::NoReferrer,
                ReferrerPolicy::NoReferrerWhenDowngrade => Policy::NoReferrerWhenDowngrade,
                ReferrerPolicy::SameOrigin => Policy::SameOrigin,
                ReferrerPolicy::Origin => Policy::Origin,
                ReferrerPolicy::StrictOrigin => Policy::StrictOrigin,
                ReferrerPolicy::OriginWhenCrossOrigin => Policy::OriginWhenCrossOrigin,
                ReferrerPolicy::StrictOriginWhenCrossOrigin => Policy::StrictOriginWhenCrossOrigin,
                ReferrerPolicy::UnsafeUrl => Policy::UnsafeUrl,
            },
            integrity: Str::new(&f.r.integrity[..])?,
            keepalive: f.r.keepalive,
            goes: f.r.how.clone(),
        })
    }

    /// Sends the same request beside the one that a worker is asked for: Service Workers §3.6, with this word for the server, and §4.5
    /// "race-network-and-fetch-handler", without one.
    pub fn sends_ahead(
        &mut self,
        net: &mut NetProcess,
        id: FetchId,
        value: Option<Vec<u8>>,
    ) -> Option<FetchId> {
        let mut f = self.fetches.get(&id)?.again();
        f.r.streams = false;
        if let Some(value) = value {
            let name = b"Service-Worker-Navigation-Preload".to_vec();
            f.page.push((name, value, Holds::Concrete));
        }
        Some(self.begins(net, f))
    }

    /// The same request that was sent beside this one's worker was led on by its server: this one goes on from there.
    pub fn is_led_on(&mut self, net: &mut NetProcess, id: FetchId, mut paused: Paused) {
        let Some(mut f) = self.fetches.remove(&id) else {
            return;
        };
        let act = f.act();
        f.timing.is_of_race(&paused.f.timing);
        f.timing.redirects();
        let next = &mut paused.f;
        (next.r.asks_redirects, next.r.streams) = (f.r.asks_redirects, f.r.streams);
        (next.r.travels, next.r.by_worker) = (f.r.travels, f.r.by_worker);
        (next.asks_worker, next.timing) = (true, f.timing);
        self.release_behind(net, &act);
        if next.r.asks_redirects {
            let outcome = Outcome::Redirect(Box::new(paused));
            self.finished.push_back((id, outcome));
        } else if paused.resumable {
            self.fetches.insert(id, paused.f);
            self.hop(net, id);
        } else {
            let why = format!("no browser follows a redirect to {}", paused.target);
            self.finished.push_back((id, Outcome::NetworkError { why }));
        }
    }

    /// The worker asks for the request of its event, which was led on so: the fetch that follows that, or none where nobody does.
    pub fn follows(&mut self, net: &mut NetProcess, mut paused: Paused) -> Option<FetchId> {
        paused.f.r.asks_redirects = false;
        paused.resumable.then(|| self.begins(net, paused.f))
    }

    /// What the same request brought that was sent beside this one's worker is the answer to it.
    pub fn is_raced(&mut self, net: &mut NetProcess, id: FetchId, mut response: Response) {
        let Some(mut f) = self.fetches.remove(&id) else {
            return;
        };
        let act = f.act();
        f.timing.is_of_race(&response.timing);
        response.timing = f.timing;
        self.release_behind(net, &act);
        let outcome = Outcome::Response(response);
        self.finished.push_back((id, outcome));
    }

    /// The navigation that a worker is asked for, as it may ask for it itself: Fetch §5.4 Request class has no script make such a request, so it is
    /// that one or none.
    pub fn navigation(&self, id: FetchId) -> Option<Navigation> {
        let f = self.fetches.get(&id).filter(|f| f.navigation)?;
        let headers = self.for_worker(id)?.headers;
        let its = headers.iter().map(|of| (of.name.as_bytes(), &of.value));
        let its = its.filter(|(name, _)| !BROWSERS.iter().any(|of| of.as_bytes() == *name));
        let its = its.map(|(name, value)| (name.to_vec(), value.to_vec(), Holds::Concrete));
        let mut f = f.again();
        (f.navigation, f.page) = (false, its.collect());
        (f.r.destination, f.r.user_activation) = (Destination::None, false);
        Some(Navigation(Box::new(f)))
    }

    /// A worker asks for it. `streams`: it has the body as it comes.
    pub fn begin_navigation(
        &mut self,
        net: &mut NetProcess,
        of: &Navigation,
        (streams, not_before): (bool, Instant),
    ) -> FetchId {
        let mut f = (*of.0).clone();
        (f.r.streams, f.r.not_before) = (streams, not_before);
        self.begins(net, f)
    }

    /// No worker answers it: it goes to its server.
    pub fn goes_past_worker(&mut self, net: &mut NetProcess, id: FetchId) {
        if let Some(f) = self.fetches.get_mut(&id) {
            (f.asks_worker, f.is_led_by_worker) = (false, false);
            f.timing.passes_worker();
            let preflight = f.behind_worker.take();
            let address = f.url_list.last().expect("a URL list is never empty");
            let is_strict = self.strict.secures(address, history_store::now()).is_some();
            if is_strict || f.asks_for_form() {
                return self.hop(net, id);
            }
            match preflight {
                Some(preflight) => self.start(net, id, Leg::Preflight, *preflight),
                None => self.actual(net, id),
            }
        }
    }

    /// Whoever has the body of this send took so many bytes of it.
    pub fn stream_taken(&mut self, net: &mut NetProcess, send: u64, bytes: usize) {
        match is_workers(send) {
            true => self.worker_news.push_back((send, News::Taken(bytes))),
            false => net.stream_taken(send, bytes),
        }
    }

    pub fn next_worker_news(&mut self) -> Option<(u64, News)> {
        self.worker_news.pop_front()
    }

    /// Whether the body of its answer is wanted as it comes.
    pub fn is_streamed(&self, id: FetchId) -> bool {
        self.fetches.get(&id).is_some_and(|f| f.r.streams)
    }

    /// The number of a body that comes of a worker.
    pub fn stream_of_worker(&mut self) -> u64 {
        self.worker_streams += 1;
        STREAMS | self.worker_streams
    }

    /// A worker answers it so, or with nothing that may be an answer: Fetch §4.4, the steps behind "handle fetch".
    pub fn worker_answers(&mut self, net: &mut NetProcess, id: FetchId, reply: Option<Reply>) {
        let Some(mut f) = self.fetches.remove(&id) else {
            return;
        };
        let act = f.act();
        // The hop goes with the answer.
        let told = |f: &Fetch, answered| super::passive_send(f, Vec::new(), answered);
        let (told, outcome) = match reply
            .and_then(|reply| may_be(&f, reply))
            .filter(|of| is_let(&f, of))
        {
            None => {
                let why = "its service worker answered with a network error".to_owned();
                let told = told(&f, ObservedOutcome::NetworkError(why.clone()));
                (told, Some(Outcome::NetworkError { why }))
            }
            Some(mut reply) => {
                let leads = f.navigation || reply.head.kind != Kind::OpaqueRedirect;
                let current = f.url_list.last().expect("a URL list is never empty");
                let leads = leads.then(|| leads_to(&mut reply.head, current));
                let leads = leads.flatten();
                let answer = Answer {
                    status: u16::try_from(reply.head.status).unwrap_or(0),
                    status_text: reply.head.status_text.to_vec(),
                    headers: headers_of(&reply.head),
                    body: reply.body.clone(),
                };
                let answered = ObservedOutcome::Answered {
                    status: answer.status,
                    by: By::Worker,
                    mime: computed_type(&answer.headers, &answer.body),
                };
                let told = told(&f, answered);
                let outcome = match leads {
                    // One more hop, of which the worker may be asked again.
                    Some(true) => {
                        (f.asks_worker, f.is_led_by_worker) = (true, true);
                        f.tainting = Tainting::Basic;
                        self.after_actual(&mut f, answer, None)
                    }
                    Some(false) => Some(Outcome::NetworkError {
                        why: "its service worker redirected it to no address".to_owned(),
                    }),
                    None => Some(self.by_worker(&mut f, answer, reply)),
                };
                (told, outcome)
            }
        };
        self.passive.push(told);
        self.release_behind(net, &act);
        match outcome {
            Some(outcome) => self.finished.push_back((id, outcome)),
            None => {
                self.fetches.insert(id, f);
                self.hop(net, id);
            }
        }
    }

    fn by_worker(&mut self, f: &mut Fetch, answer: Answer, reply: Reply) -> Outcome {
        let h = f.hop.take().expect("it stopped at its hop");
        f.tainting = match reply.head.kind {
            Kind::Cors => Tainting::Cors,
            Kind::Opaque => Tainting::Opaque,
            Kind::OpaqueRedirect if !f.navigation => Tainting::Opaque,
            Kind::OpaqueRedirect => Tainting::Basic,
            Kind::Basic | Kind::Default | Kind::Error => Tainting::Basic,
        };
        let own = || f.own_list();
        let asked = f.url_list[0].to_string();
        let list = match (&reply.head.address[..], reply.head.redirected) {
            // A document has the address that it was asked for at, whichever the response is of: Chrome 159.
            _ if f.navigation => own(),
            ("", _) => own(),
            (address, false) => vec![address.to_owned()],
            (address, true) => vec![asked, address.to_owned()],
        };
        f.timing
            .is_workers(reply.brought.is_far, reply.brought.delivery);
        // There is no coding of it that anybody but the worker knows.
        let length = answer.body.len() as u64;
        match self.judged(f, h, answer, length, true) {
            Outcome::Response(response) => Outcome::Response(Response {
                url_list: list.into(),
                stream: reply.stream,
                is_by_worker: true,
                ..response
            }),
            outcome => outcome,
        }
    }
}

/// Fetch §4.4 HTTP fetch: whether the response is a redirect, and then whether that leads to an address, which stands whole in the head from now on.
/// `asked`: what one is relative to that a script made, where the standard has none that such a one leads to: Chrome 159.
fn leads_to(head: &mut Head, asked: &Url) -> Option<bool> {
    if !matches!(head.status, 301 | 302 | 303 | 307 | 308) {
        return None;
    }
    let mut all = Vec::from_iter(head.headers.iter().cloned());
    let its = all.iter_mut();
    let its = its.filter(|of| of.name.eq_ignore_ascii_case("location"));
    let mut its = Vec::from_iter(its);
    let [only] = &mut its[..] else {
        return (!its.is_empty()).then_some(false);
    };
    let base = Url::parse(&head.address, None);
    let base = base.as_ref().unwrap_or(asked);
    let to = Url::parse(&super::isomorphic(&only.value), Some(base));
    let to = to.and_then(|to| Bytes::new(to.as_str().as_bytes()));
    let is_good = to.is_some();
    if let Some(to) = to {
        only.value = to;
        head.headers = List::new(all).expect("as many as before");
    }
    Some(is_good)
}

pub fn headers_of(head: &Head) -> Vec<Header> {
    let header = |of: &caches::Header| Header {
        name: of.name.as_bytes().to_vec(),
        value: of.value.to_vec(),
    };
    head.headers.iter().map(header).collect()
}

/// Whether the client's embedder policy has it have this: Fetch §4.3 HTTP fetch, "cross-origin resource policy check" behind "handle fetch".
fn is_let(f: &Fetch, reply: &Reply) -> bool {
    let Some(client) = f.r.client.as_ref() else {
        return true;
    };
    let from = Url::parse(&reply.head.address, None).map(|of| origin_of_url(&of));
    let own = embedder_policy::Response {
        headers: &headers_of(&reply.head),
        origin: &from.unwrap_or(Origin::Opaque(0)),
        is_credentialed: reply.brought.is_credentialed,
    };
    reply.head.kind != Kind::Opaque
        || embedder_policy::may_have((&f.request_origin, client.embedder), &own, false)
}

/// Whether the request may have such a response.
fn may_be(f: &Fetch, reply: Reply) -> Option<Reply> {
    let kind = reply.head.kind;
    let is_no_cors = f.r.mode == fetch_metadata::Mode::NoCors;
    let redirect = f.r.by_worker.as_ref();
    let is_refused = match kind {
        Kind::Error => true,
        Kind::Opaque => !is_no_cors,
        Kind::Cors => f.r.mode == fetch_metadata::Mode::SameOrigin,
        Kind::OpaqueRedirect => redirect != Some(&Redirect::Manual),
        Kind::Basic | Kind::Default => false,
    };
    let is_led = reply.head.redirected && redirect != Some(&Redirect::Follow);
    (!is_refused && !is_led).then_some(reply)
}
