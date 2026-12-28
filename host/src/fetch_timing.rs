//! Fetch §2.2.6 "fetch timing info": when the parts of a fetch were done by the host's clock, and what of it a page may read.

use std::time::{Duration, Instant};

use apiclient_messages::Str;
use apiclient_messages::timing::{Span, Timing};
use apiclient_net::load_timing::LoadTiming;
use apiclient_net::{Header, Protocol};
use url::Url;

use crate::fetch::{get, isomorphic, origin_of_url};

#[derive(Clone, Debug)]
pub struct FetchTiming {
    /// When it began, when its first request left, and when each redirect that it followed led on.
    began: Instant,
    first: Option<Instant>,
    redirects: Vec<Instant>,
    /// When the last request of it left, and what the network process said of that. None of one that the HTTP cache answered.
    sent: Option<Instant>,
    load: Option<(LoadTiming, Protocol)>,
    /// Fetch §2.2.5 "timing allow failed", which one answer of another origin on its way is enough for.
    is_kept: bool,
}

impl FetchTiming {
    pub fn now() -> Box<FetchTiming> {
        Box::new(FetchTiming {
            began: Instant::now(),
            first: None,
            redirects: Vec::new(),
            sent: None,
            load: None,
            is_kept: false,
        })
    }

    /// Fetch §4.12 TAO check, of each answer. `is_basic`: its response tainting is "basic". `origin`: that of who asked, serialized.
    pub fn judges(&mut self, is_basic: bool, origin: &str, headers: &[Header]) {
        let allowed = get(headers, "Timing-Allow-Origin").unwrap_or_default();
        let allowed = isomorphic(&allowed);
        let is_one = |value: &str| matches!(value.trim(), of if of == "*" || of == origin);
        self.is_kept |= !is_basic && !allowed.split(',').any(is_one);
    }

    /// Whether a page may not know the times and the sizes of what came.
    pub fn is_kept(&self) -> bool {
        self.is_kept
    }

    pub fn redirects(&mut self) {
        self.redirects.push(Instant::now());
        (self.sent, self.load) = (None, None);
    }

    pub fn leaves(&mut self) {
        self.sent = Some(Instant::now());
        self.first = self.first.or(self.sent);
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
        let fetch = self.redirects.last().map_or(0, |at| since(*at));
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
        let part = |of: fn(&LoadTiming) -> u64| load.as_ref().map_or(fetch, |load| at(of(load)));
        let (response, head) = (part(|of| of.response_start), part(|of| of.head_start));
        let text = |name| isomorphic(&get(headers, name).unwrap_or_default());
        Timing {
            redirects: if is_its {
                self.redirects.len() as u32
            } else {
                0
            },
            redirect: match is_its && !self.redirects.is_empty() {
                true => Span {
                    start: self.first.map_or(0, since),
                    end: fetch,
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
            request: part(|of| of.request_start),
            response,
            interim: if response < head { response } else { 0 },
            head: if load.is_some() { head } else { 0 },
            protocol: Str::cut(protocol.map_or("", Protocol::name)),
            is_cached: load.is_none(),
            encoding: Str::cut(&text("Content-Encoding")),
            server: Str::cut(&text("Server-Timing")),
        }
    }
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
