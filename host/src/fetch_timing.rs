//! Fetch §2.2.6 "fetch timing info": when the parts of a fetch were done by the host's clock, and what of it a page may read.

use std::time::{Duration, Instant};

use apiclient_messages::Str;
use apiclient_messages::timing::{Delivery, Routed, Source, Span, Timing};
use apiclient_net::load_timing::LoadTiming;
use apiclient_net::{Header, Protocol};
use url::Url;

use crate::fetch::{get, isomorphic, origin_of_url};

#[derive(Clone, Debug)]
pub struct FetchTiming {
    /// When it began, and when each redirect that it followed led on.
    began: Instant,
    redirects: Vec<Instant>,
    /// When the last request of it left, and what the network process said of that. None of one that the HTTP cache answered.
    sent: Option<Instant>,
    load: Option<(LoadTiming, Protocol)>,
    /// Fetch §2.2.5 "timing allow failed", which one answer of another origin on its way is enough for.
    is_kept: bool,
    /// Fetch §2 "final service worker start time", and whether what came is of that worker.
    worker: Option<Instant>,
    answered: Option<(Instant, Delivery)>,
    is_far: bool,
    routes: Option<Routes>,
}

/// What the static routes of its service worker came to: Service Workers §2.2 "service worker timing info".
#[derive(Clone, Copy, Debug)]
struct Routes {
    evaluated: Instant,
    looked: Option<Instant>,
    matched: Option<Source>,
    by: Option<Source>,
}

impl FetchTiming {
    pub fn now() -> Box<FetchTiming> {
        Box::new(FetchTiming {
            began: Instant::now(),
            redirects: Vec::new(),
            sent: None,
            load: None,
            is_kept: false,
            worker: None,
            answered: None,
            is_far: false,
            routes: None,
        })
    }

    /// Fetch §4.12 TAO check, of each answer. `is_basic`: its response tainting is "basic". `origin`: that of who asked, serialized.
    pub fn judges(&mut self, is_basic: bool, origin: &str, headers: &[Header]) {
        self.is_kept |= !is_basic && !is_allowed(origin, headers);
    }

    /// Whether a page may not know the times and the sizes of what came.
    pub fn is_kept(&self) -> bool {
        self.is_kept
    }

    /// Whether it may not know how long that was.
    pub fn is_far(&self) -> bool {
        self.is_kept || self.is_far
    }

    /// The static routes of the worker were asked now, of which this is the source for it.
    pub fn is_routed(&mut self, matched: Option<Source>) {
        self.routes = Some(Routes {
            evaluated: Instant::now(),
            looked: self.routes.and_then(|of| of.looked),
            matched,
            // Until somebody else has the answer.
            by: matched.map(|of| match of {
                Source::Race | Source::FetchEvent => Source::FetchEvent,
                Source::Network | Source::Cache => Source::Network,
            }),
        });
    }

    /// A cache has it, by such a route: it was looked for since `at`.
    pub fn is_of_cache(&mut self, at: Instant) {
        if let Some(routes) = &mut self.routes {
            (routes.looked, routes.by) = (Some(at), Some(Source::Cache));
        }
    }

    /// The server's answer to the same request, which was sent beside the worker, is that of this one.
    pub fn is_of_race(&mut self, of: &FetchTiming) {
        if let Some(routes) = &mut self.routes {
            routes.by = Some(Source::Network);
        }
        (self.sent, self.load) = (of.sent, of.load);
        (self.worker, self.is_kept) = (None, of.is_kept);
    }

    /// The worker has no answer to it: its server is asked.
    pub fn passes_worker(&mut self) {
        if let Some(routes) = &mut self.routes {
            routes.by = routes.matched.map(|_| Source::Network);
        }
    }

    /// Who else than the worker had it by a route, and whether the worker was asked as well.
    fn is_past(&self) -> Option<(Source, bool)> {
        let of = self.routes?;
        let (matched, by) = (of.matched?, of.by?);
        let is_past = matched != Source::FetchEvent && by != Source::FetchEvent;
        is_past.then_some((by, matched == Source::Race))
    }

    /// `Timing::routed`.
    pub fn routed(&self) -> Routed {
        let Some(of) = self.routes else {
            return Routed::NONE;
        };
        Routed {
            evaluated: self.since(of.evaluated),
            looked: of.looked.map_or(0, |at| self.since(at)),
            matched: of.matched,
            by: of.by,
        }
    }

    /// What is 0 there is none.
    fn since(&self, at: Instant) -> u32 {
        tenths(at.saturating_duration_since(self.began)).max(1)
    }

    /// `Timing::worker`. Where a route leads past the worker Chrome 159 has here when that was asked, but not for a navigation, nor where the server was
    /// before the worker.
    pub fn worker(&self, is_navigation: bool) -> u32 {
        let at = match self.is_past() {
            Some((_, is_raced)) if is_navigation || is_raced => None,
            Some(_) => self.routes.map(|of| of.evaluated),
            None => self.worker,
        };
        at.map_or(0, |at| self.since(at))
    }

    pub fn delivery(&self) -> Delivery {
        match (&self.answered, &self.load) {
            (Some((_, delivery)), _) => *delivery,
            (None, None) => Delivery::Cache,
            (None, Some(_)) => Delivery::Server,
        }
    }

    /// Whether no server was asked for the last of it.
    pub fn is_cached(&self) -> bool {
        self.load.is_none()
    }

    pub fn redirects(&mut self) {
        self.redirects.push(Instant::now());
        (self.sent, self.load) = (None, None);
    }

    /// A service worker is asked for it.
    pub fn asks_worker(&mut self) {
        self.worker = Some(Instant::now());
    }

    /// And that answered it. `is_far`: with what a page may not know the times and the sizes of, though it has those of its own worker.
    /// `delivery`: from where the worker had it.
    pub fn is_workers(&mut self, is_far: bool, delivery: Delivery) {
        self.answered = Some((Instant::now(), delivery));
        self.is_far = is_far;
    }

    pub fn leaves(&mut self) {
        self.sent = Some(Instant::now());
    }

    pub fn answers(&mut self, load: LoadTiming, protocol: Protocol) {
        self.load = Some((load, protocol));
    }

    /// When it began, which is what a page counts its times from.
    pub fn began(&self) -> Instant {
        self.began
    }

    /// What the page that it brought, or one that may know all of it, is told. `list`: the fetch's URL list. A navigation keeps redirects of
    /// another origin from the page (HTML §7.4.5 "has cross-origin redirects"), and for others `judges` looked at each.
    ///
    /// The network process has no say in what is before the request left or behind this moment.
    pub fn told(&self, list: &[String], headers: &[Header], is_navigation: bool) -> Timing {
        let now = tenths(self.began.elapsed());
        let since = |at: Instant| tenths(at.saturating_duration_since(self.began));
        let origin = |url: &String| Url::parse(url, None).map(|url| origin_of_url(&url));
        let last = list.last().and_then(origin);
        let is_its = !is_navigation || list.iter().all(|url| origin(url) == last);
        let led = self.redirects.last().map_or(0, |at| since(*at));
        let worker = self.worker(is_navigation);
        let fetch = match (self.is_past(), self.answered) {
            (Some((Source::Cache, _)), Some((at, _))) if !is_navigation => led.max(since(at)),
            (Some(_), _) => led,
            (None, _) => led.max(worker),
        };
        let is_raced = self.is_past().is_some_and(|(_, is_raced)| is_raced);
        let (load, protocol) = self.load.unzip();
        let base = self.sent.map_or(Duration::ZERO, |at| {
            at.saturating_duration_since(self.began)
        });
        let at = |micros: u64| {
            tenths(base.saturating_add(Duration::from_micros(micros))).clamp(fetch, now)
        };
        let span = |of: Option<[u64; 2]>, or: Span| {
            of.map_or(or, |[start, end]| Span {
                start: at(start),
                end: at(end),
            })
        };
        let connection = load.and_then(|of| of.connection);
        let lookup = connection.and_then(|of| of.lookup);
        let none = Span {
            start: fetch,
            end: fetch,
        };
        let lookup = span(lookup, none);
        let connect = connection.map(|of| of.connect);
        let answered = self.answered.map_or(fetch, |(at, _)| since(at).max(fetch));
        let part = |of: fn(&LoadTiming) -> u64| load.as_ref().map_or(answered, |load| at(of(load)));
        let (response, head) = (part(|of| of.response_start), part(|of| of.head_start));
        let text = |name| isomorphic(&get(headers, name).unwrap_or_default());
        let server = text("Server-Timing");
        Timing {
            redirects: if is_its {
                self.redirects.len() as u32
            } else {
                0
            },
            redirect: match is_its && !self.redirects.is_empty() {
                true => Span {
                    start: if worker <= led { worker } else { 0 },
                    end: led,
                },
                false => Span { start: 0, end: 0 },
            },
            fetch,
            connect: span(
                connect,
                Span {
                    start: lookup.end,
                    end: lookup.end,
                },
            ),
            lookup,
            secure: connection.and_then(|of| of.secure).map_or(0, at),
            request: match self.answered {
                Some(_) => fetch,
                None => part(|of| of.request_start),
            },
            response,
            interim: if response < head { response } else { 0 },
            head: if load.is_some() { head } else { 0 },
            protocol: Str::cut(protocol.map_or("", Protocol::name)),
            // Chrome 159 says so of whatever a worker answers a script or an element with, but not of what it has from its caches.
            delivery: match (self.delivery(), &self.answered) {
                (Delivery::Server, Some(_)) if !is_navigation => Delivery::Cache,
                (Delivery::Server, None) if !is_navigation && is_raced => Delivery::Cache,
                (delivery, _) => delivery,
            },
            worker,
            routed: self.routed(),
            encoding: Str::cut(&text("Content-Encoding")),
            server: Str::cut(match self.is_far {
                true => "",
                false => &server,
            }),
        }
    }
}

/// Whether the headers of an answer let the pages of this origin know of it.
pub fn is_allowed(origin: &str, headers: &[Header]) -> bool {
    let allowed = get(headers, "Timing-Allow-Origin").unwrap_or_default();
    let allowed = isomorphic(&allowed);
    let is_one = |value: &str| matches!(value.trim(), of if of == "*" || of == origin);
    allowed.split(',').any(is_one)
}

fn tenths(of: Duration) -> u32 {
    u32::try_from(of.as_micros() / 100).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_net::load_timing::ConnectTiming;

    /// What the network process says lies between the request and this moment, whatever it says, and a redirect of another origin is
    /// not told of.
    #[test]
    fn a_page_is_told_of_its_own_request() {
        let mut timing = FetchTiming::now();
        timing.redirects();
        timing.leaves();
        let load = LoadTiming {
            connection: Some(ConnectTiming {
                lookup: None,
                connect: [0, u64::MAX],
                secure: None,
            }),
            request_start: 0,
            response_start: 0,
            head_start: 0,
        };
        timing.answers(load, Protocol::H2);
        let near = ["https://a.test/1", "https://a.test/2"].map(str::to_owned);
        let far = ["https://b.test/1", "https://a.test/2"].map(str::to_owned);
        let told = timing.told(&near, &[], true);
        assert_eq!((told.redirects, &told.protocol[..]), (1, "h2"));
        assert_eq!(told.lookup.end, told.fetch);
        assert!(told.connect.end <= tenths(timing.began.elapsed()));
        let told = timing.told(&far, &[], true);
        assert_eq!((told.redirects, told.redirect.end), (0, 0));
    }
}
