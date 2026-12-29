//! The HTTP cache of Fetch §4.6 HTTP-network-or-cache fetch: one store whose keys carry the partition (§2.8
//! HTTP cache partitions, §2.7 Network partition keys), storing, selecting, validating and invalidating
//! responses under RFC 9111 HTTP Caching as Chromium 159.0.8154.112's net::HttpCache does (net/http's
//! http_cache.cc, http_cache_transaction.cc, http_cache_util.cc, http_vary_data.cc, http_response_headers.cc).
//! Where RFC 9111 leaves a choice, it is Chromium's; where Chromium departs from the standard unmeasured, the
//! standard's step is taken and the site says so. Per hop, `plan` answers from the store or says how to send,
//! and `complete` answers the response from the network's reply. Clocks are the caller's, in microseconds.
//!
//! Named residual. Not covered: `Range` requests (passed through), asynchronous stale-while-revalidate
//! (validated before use, as Chromium without LOAD_SUPPORT_ASYNC_REVALIDATION), No-Vary-Search, the
//! cache lock's timeout, and the store outliving the session. Next diff: the store persisted in the profile
//! (host/src/profile.rs), never the shared object store, since its entries are one person's responses. Their absence shows as a send where Chrome answers from its cache (a repeated range request, a
//! stale-while-revalidate resource sent before use, a resource loaded in a new session), and as a request
//! queued behind a held response staying queued where Chrome's bypasses the entry.

mod date;
mod fields;
mod freshness;
mod store;

pub use date::http_date;
pub use fields::Field;
pub use freshness::{Lifetimes, Validation, current_age, lifetimes, requires_validation};

use std::collections::HashSet;

use fields::{comma_values, first, has_value, request_value, trim_lws, values};
use store::Store;

/// A cache key: net::HttpCache::GenerateCacheKey with the split cache Chrome enables
/// (`credential_key/upload_id/_dk_[s_][cn_]<top-frame site> <frame site> <url>`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key(String);

impl Key {
    /// The key of a request for `url` (Fetch §2.2.5's current URL without its fragment or credentials, as
    /// HttpUtil::SpecForRequest writes it) from a frame whose site is `frame_site` under a top-level traversable
    /// whose site is `top_frame_site`, both serialized schemeful sites. `subframe_document` is a request for a
    /// child navigable's document; `cross_site_main_frame_navigation` a top-level navigation whose initiator is
    /// not same-site with `url`. A request whose partition is null has no key, and the caller passes it through.
    pub fn new(
        top_frame_site: &str,
        frame_site: &str,
        subframe_document: bool,
        cross_site_main_frame_navigation: bool,
        url: &str,
    ) -> Key {
        debug_assert!(
            !url.contains('#'),
            "a cache key's URL holds a fragment, which HttpUtil::SpecForRequest strips: the caller passed the URL as \
             the page wrote it"
        );
        // kSplitCacheByIncludeCredentials is disabled by default, so the credential key is always `1`, and a
        // request with no upload identifier (every request this zone composes) has upload id 0.
        Key(format!(
            "1/0/_dk_{}{}{top_frame_site} {frame_site} {url}",
            if subframe_document { "s_" } else { "" },
            if cross_site_main_frame_navigation {
                "cn_"
            } else {
                ""
            },
        ))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The sites that it is of: that of the page, that of the frame, and the address of the response.
    fn parts(&self) -> [&str; 3] {
        let of = self.0.strip_prefix("1/0/_dk_").expect("each begins so");
        let of = of.strip_prefix("s_").unwrap_or(of);
        let mut parts = of.strip_prefix("cn_").unwrap_or(of).splitn(3, ' ');
        std::array::from_fn(|_| parts.next().expect("it has three"))
    }

    /// Whether it is of an address of this origin, in the pages of a top-level site.
    fn is_of(&self, top_frame_site: &str, origin: &str) -> bool {
        let [top, _, url] = self.parts();
        let rest = url.strip_prefix(origin);
        top == top_frame_site && rest.is_some_and(|rest| rest.starts_with('/'))
    }
}

/// A response the cache stores or answers with: its status and the text of that, whether it arrived over HTTP/1.1 or later, its
/// header fields in order, and its body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub status_text: Vec<u8>,
    pub http_1_1_or_later: bool,
    pub headers: Vec<Field>,
    pub body: Vec<u8>,
}

/// HttpVaryData: the request's value of each field the stored response's `Vary` names, an absent field as the
/// empty value, or `Star` for `Vary: *`, which matches no request.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Vary {
    None,
    Star,
    Values(Vec<Vec<u8>>),
}

fn vary_of(request: &[Field], response: &[Field]) -> Vary {
    if has_value(response, "vary", "*") {
        return Vary::Star;
    }
    let names = values(response, "vary");
    if names.is_empty() {
        return Vary::None;
    }
    Vary::Values(
        names
            .into_iter()
            .map(|n| request_value(request, n).unwrap_or_default().to_vec())
            .collect(),
    )
}

/// One stored response, with the request and response times RFC 9111 §4.2.3 Calculating Age reads.
#[derive(Clone, Debug)]
struct Entry {
    response: Response,
    request_time: i64,
    response_time: i64,
    vary: Vary,
}

/// net's load flags a request's own fields imply (http_cache_util::GetLoadFlagsForExtraHeaders), strongest
/// first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LoadFlags {
    Normal,
    /// `If-Unmodified-Since`, `If-Match` or `If-Range`: no read, no write.
    DisableCache,
    /// `Cache-Control: no-cache` or `Pragma: no-cache`: no read.
    BypassCache,
    /// `Cache-Control: max-age=0`: no read without validation.
    ValidateCache,
}

fn load_flags(request: &[Field]) -> LoadFlags {
    let matches = |name: &[u8], value: &str| {
        request_value(request, name).is_some_and(|v| {
            comma_values(v)
                .iter()
                .any(|p| p.eq_ignore_ascii_case(value.as_bytes()))
        })
    };
    if [b"if-unmodified-since".as_slice(), b"if-match", b"if-range"]
        .iter()
        .any(|n| request_value(request, n).is_some())
    {
        LoadFlags::DisableCache
    } else if matches(b"cache-control", "no-cache") || matches(b"pragma", "no-cache") {
        LoadFlags::BypassCache
    } else if matches(b"cache-control", "max-age=0") {
        LoadFlags::ValidateCache
    } else {
        LoadFlags::Normal
    }
}

/// The transaction's mode (HttpCache::Transaction's mode_): whether it reads the stored response and whether
/// it writes the reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    None,
    Write,
    ReadWrite,
    /// The request has the validators of the page's own, which are those of the stored response: a 304 is the page's, and freshens that.
    Update,
}

/// What a request says of a stored response that is stale (Fetch §2.2.5 Requests, "cache mode").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stale {
    /// It is asked for again.
    Validated,
    /// "force-cache": LOAD_SKIP_CACHE_VALIDATION, which uses it as it is.
    Used,
    /// "only-if-cached": the same with LOAD_ONLY_FROM_CACHE, so the request never leaves.
    Only,
}

/// What one hop does, from `HttpCache::plan`.
#[derive(Debug)]
pub enum Plan {
    /// The stored response answers the hop; nothing is sent.
    Stored(Response),
    /// The hop is sent with `validators` appended to its fields (If-None-Match, then If-Modified-Since, as
    /// ConditionalizeRequest sets them), and `HttpCache::complete` answers its response, or `abandon` ends it.
    Send(Transaction),
    /// Another send is writing the key; the hop is planned again once that send completes or is abandoned.
    Busy(Key),
    /// No stored response answers a request that asks for no other (ERR_CACHE_MISS); nothing is sent.
    Miss,
}

/// A send the cache is party to. One that writes holds its key until `complete` or `abandon` takes it back.
#[derive(Debug)]
pub struct Transaction {
    key: Key,
    mode: Mode,
    conditionalized: bool,
    /// The stored entry of a send that is conditionalized, or that updates, which its 304 freshens even when an invalidation doomed it.
    stored: Option<Box<Entry>>,
    pub validators: Vec<Field>,
}

impl Transaction {
    /// The key this send writes, which it holds; None for a send that neither reads nor writes the store.
    pub fn writes(&self) -> Option<&Key> {
        (self.mode != Mode::None && !self.key.0.is_empty()).then_some(&self.key)
    }
}

/// RFC 9110 §9.2.1 Safe Methods.
fn safe_method(method: &str) -> bool {
    matches!(method, "GET" | "HEAD" | "OPTIONS" | "TRACE")
}

/// HttpResponseHeaders::Persist with the transient fields skipped (HttpResponseInfo::MakePickle): the fields a
/// stored response keeps.
fn persisted(h: &[Field]) -> Vec<Field> {
    // AddNonCacheableHeaders: the names a `Cache-Control: no-cache="a, b"` value lists.
    let mut dropped: Vec<Vec<u8>> = values(h, "cache-control")
        .into_iter()
        .filter_map(|v| {
            let p = b"no-cache=\"";
            (v.len() > p.len() && v.starts_with(p) && v.ends_with(b"\""))
                .then(|| &v[p.len()..v.len() - 1])
        })
        .flat_map(|list| list.split(|&b| b == b','))
        .map(trim_lws)
        .filter(|n| !n.is_empty())
        .map(<[u8]>::to_ascii_lowercase)
        .collect();
    for n in [
        "set-cookie",
        "set-cookie2",
        "clear-site-data",
        "www-authenticate",
        "proxy-authenticate",
        "connection",
        "proxy-connection",
        "keep-alive",
        "trailer",
        "transfer-encoding",
        "upgrade",
        "content-range",
        "strict-transport-security",
    ] {
        dropped.push(n.as_bytes().to_vec());
    }
    h.iter()
        .filter(|(n, _)| !dropped.iter().any(|d| n.eq_ignore_ascii_case(d)))
        .cloned()
        .collect()
}

/// HttpResponseHeaders::Update: a 304's fields replace the stored ones of the same names, except those
/// ShouldUpdateHeader keeps, the 304's first and the stored ones after.
fn freshened(stored: &[Field], not_modified: &[Field]) -> Vec<Field> {
    const KEPT: [&str; 19] = [
        "connection",
        "proxy-connection",
        "keep-alive",
        "www-authenticate",
        "proxy-authenticate",
        "proxy-authorization",
        "te",
        "trailer",
        "transfer-encoding",
        "upgrade",
        "content-location",
        "content-md5",
        "etag",
        "content-encoding",
        "content-range",
        "content-type",
        "content-length",
        "x-frame-options",
        "x-xss-protection",
    ];
    let updates = |n: &[u8]| {
        !KEPT.iter().any(|k| n.eq_ignore_ascii_case(k.as_bytes()))
            && ![b"x-content-".as_slice(), b"x-webkit-"]
                .iter()
                .any(|p| n.len() >= p.len() && n[..p.len()].eq_ignore_ascii_case(p))
    };
    let new: Vec<Field> = not_modified
        .iter()
        .filter(|(n, _)| updates(n))
        .cloned()
        .collect();
    let mut out = new.clone();
    out.extend(
        stored
            .iter()
            .filter(|(n, _)| !new.iter().any(|(m, _)| m.eq_ignore_ascii_case(n)))
            .cloned(),
    );
    out
}

/// One store for every partition, as Chromium keeps one HttpCache whose keys carry the partition. Sends are
/// concurrent, so a key has one writer at a time, as net::HttpCache's ActiveEntry admits one writer and queues
/// the rest (the cache lock): a hop that would read or write a key another send is writing is answered `Busy`,
/// and an unsafe method's invalidation while the key is written dooms the writer's entry.
pub struct HttpCache {
    entries: Store,
    /// The keys a send out is writing (each held by one Transaction).
    writing: HashSet<Key>,
    /// The written keys an invalidation doomed while their send was out: that send's reply is not stored.
    doomed: HashSet<Key>,
}

impl HttpCache {
    /// `memory`: how many bytes the machine has, of which the store takes a part.
    pub fn new(memory: u64) -> HttpCache {
        HttpCache {
            entries: Store::new(memory),
            writing: HashSet::new(),
            doomed: HashSet::new(),
        }
    }

    /// Nothing is kept of a page, a frame or an address of which this is true, and nothing of what is on its way to one.
    pub fn forgets(&mut self, is_its: impl Fn(&str) -> bool) {
        let is_its = |key: &Key| key.parts().into_iter().any(&is_its);
        self.entries.removes(is_its);
        let written: Vec<Key> = self
            .writing
            .iter()
            .filter(|key| is_its(key))
            .cloned()
            .collect();
        self.doomed.extend(written);
    }

    /// The plan for one hop: `method`, and `request` the hop's fields as composed (Chromium's extra headers, the
    /// page's own among them), at `now`. `key` is None for a request whose partition is null, which passes
    /// through. A plan that writes holds its key until the transaction is completed or abandoned.
    pub fn plan(&mut self, key: Option<Key>, method: &str, request: &[Field], now: i64) -> Plan {
        self.plan_as(Stale::Validated, key, method, request, now)
    }

    /// `plan` of a request with this cache mode.
    pub fn plan_as(
        &mut self,
        stale: Stale,
        key: Option<Key>,
        method: &str,
        request: &[Field],
        now: i64,
    ) -> Plan {
        if let Some(key) = &key {
            self.entries.uses(key);
        }
        let plan = match self.plan_unheld(stale, key, method, request, now) {
            Plan::Send(_) if stale == Stale::Only => Plan::Miss,
            plan => plan,
        };
        if let Plan::Send(tx) = &plan
            && let Some(k) = tx.writes()
        {
            let fresh = self.writing.insert(k.clone());
            debug_assert!(fresh, "a plan writes a key only another send does not hold");
        }
        plan
    }

    fn plan_unheld(
        &self,
        stale: Stale,
        key: Option<Key>,
        method: &str,
        request: &[Field],
        now: i64,
    ) -> Plan {
        let pass = |key: Key| {
            Plan::Send(Transaction {
                key,
                mode: Mode::None,
                conditionalized: false,
                stored: None,
                validators: Vec::new(),
            })
        };
        let Some(key) = key else {
            // Fetch §4.6: a null partition sets the cache mode to "no-store". The transaction still records
            // nothing; an empty key is never stored under.
            return pass(Key(String::new()));
        };
        let flags = load_flags(request);
        if flags == LoadFlags::DisableCache || request_value(request, b"range").is_some() {
            return pass(key);
        }
        let entry = self.entries.get(&key);
        // external_validation_, with BeginExternallyConditionalizedRequest.
        let own = [
            (b"if-none-match".as_slice(), "etag"),
            (b"if-modified-since", "last-modified"),
        ];
        let mut own = own
            .into_iter()
            .filter_map(|(name, of)| request_value(request, name).map(|value| (value, of)))
            .peekable();
        if own.peek().is_some() {
            let is_of = |entry: &&Entry| {
                method == "GET"
                    && own.all(|(value, of)| first(&entry.response.headers, of) == Some(value))
            };
            let Some(entry) = entry.filter(is_of) else {
                return pass(key);
            };
            if self.writing.contains(&key) {
                return Plan::Busy(key);
            }
            return Plan::Send(Transaction {
                key,
                mode: Mode::Update,
                conditionalized: false,
                stored: Some(Box::new(entry.clone())),
                validators: Vec::new(),
            });
        }
        let mode = match (method, flags, entry) {
            ("GET", LoadFlags::BypassCache, _) | ("GET", _, None) => Mode::Write,
            ("GET", _, Some(_))
            | ("HEAD", LoadFlags::Normal | LoadFlags::ValidateCache, Some(_)) => Mode::ReadWrite,
            _ => Mode::None,
        };
        if mode != Mode::None && self.writing.contains(&key) {
            return Plan::Busy(key);
        }
        let Some(entry) = entry.filter(|_| mode == Mode::ReadWrite) else {
            return Plan::Send(Transaction {
                key,
                mode,
                conditionalized: false,
                stored: None,
                validators: Vec::new(),
            });
        };
        // HttpCache::Transaction::RequiresValidation.
        let vary_mismatch = match &entry.vary {
            Vary::None => false,
            Vary::Star => true,
            v => *v != vary_of(request, &entry.response.headers),
        };
        let validation = if vary_mismatch {
            Validation::Synchronous
        } else if stale != Stale::Validated {
            Validation::None
        } else if flags == LoadFlags::ValidateCache {
            Validation::Synchronous
        } else {
            requires_validation(
                entry.response.status,
                &entry.response.headers,
                entry.request_time,
                entry.response_time,
                now,
            )
        };
        if validation == Validation::None {
            let mut r = entry.response.clone();
            if method == "HEAD" {
                r.body.clear();
            }
            return Plan::Stored(r);
        }
        // ConditionalizeRequest: a stored 200 or 206 with an entity tag (from HTTP/1.1 on) or a Last-Modified,
        // the latter not trusted across a Vary mismatch.
        let h = &entry.response.headers;
        let etag = first(h, "etag").filter(|e| !e.is_empty() && entry.response.http_1_1_or_later);
        let last_modified = first(h, "last-modified").filter(|v| !v.is_empty() && !vary_mismatch);
        let mut validators = Vec::new();
        if matches!(entry.response.status, 200 | 206) {
            if let Some(e) = etag {
                validators.push((b"If-None-Match".to_vec(), e.to_vec()));
            }
            if let Some(lm) = last_modified {
                validators.push((b"If-Modified-Since".to_vec(), lm.to_vec()));
            }
        }
        let conditionalized = !validators.is_empty();
        Plan::Send(Transaction {
            key,
            mode: if conditionalized {
                Mode::ReadWrite
            } else {
                Mode::Write
            },
            conditionalized,
            stored: conditionalized.then(|| Box::new(entry.clone())),
            validators,
        })
    }

    /// Clear Site Data §4.2.2 "Clear cache for origin": all goes that the pages of this site have of the origin, both serialized.
    pub fn clears(&mut self, top_frame_site: &str, origin: &str) {
        let is_its = |key: &Key| key.is_of(top_frame_site, origin);
        self.entries.removes(is_its);
        let written = self.writing.iter().filter(|key| is_its(key));
        self.doomed.extend(written.cloned());
    }

    /// A send whose reply never arrived (a network error): its key is released and the store is unchanged.
    pub fn abandon(&mut self, tx: Transaction) {
        if let Some(k) = tx.writes() {
            let held = self.writing.remove(k);
            debug_assert!(held, "a writing transaction holds its key until it ends");
            self.doomed.remove(k);
        }
    }

    /// The response a sent hop is answered with, given the network's `reply` to `method` with `request` (the
    /// fields `plan` saw, before its validators), sent at `request_time` and received at `response_time`; the
    /// store is updated as Fetch §4.6's steps after HTTP-network fetch ask.
    pub fn complete(
        &mut self,
        tx: Transaction,
        method: &str,
        request: &[Field],
        request_time: i64,
        response_time: i64,
        reply: Response,
    ) -> Response {
        // Fetch §4.6: an unsafe method's non-error reply invalidates the stored responses of its target URI
        // (RFC 9111 §4.4 Invalidating Stored Responses). Chromium invalidates on POST, PUT, DELETE and PATCH
        // only; the standard's every unsafe method is taken, no measurement stating the difference. A key
        // another send is writing is doomed (HttpCache::DoomActiveEntry): that send's reply is not stored.
        if !safe_method(method) && (200..=399).contains(&reply.status) && !tx.key.0.is_empty() {
            self.entries.remove(&tx.key);
            if self.writing.contains(&tx.key) && tx.writes().is_none() {
                self.doomed.insert(tx.key.clone());
            }
        }
        let doomed = match tx.writes() {
            Some(k) => {
                let held = self.writing.remove(k);
                debug_assert!(held, "a writing transaction holds its key until it ends");
                self.doomed.remove(k)
            }
            None => false,
        };
        let no_store = has_value(&reply.headers, "cache-control", "no-store");
        match tx.mode {
            Mode::None => reply,
            Mode::ReadWrite | Mode::Update
                if (tx.conditionalized || tx.mode == Mode::Update) && reply.status == 304 =>
            {
                let mut entry = *tx
                    .stored
                    .expect("a conditionalized send carries the stored entry it validates");
                entry.response.headers = freshened(&entry.response.headers, &reply.headers);
                entry.request_time = request_time;
                entry.response_time = response_time;
                entry.vary = vary_of(request, &entry.response.headers);
                let mut r = entry.response.clone();
                // UpdateAndReportCacheability over the freshened fields.
                if has_value(&r.headers, "cache-control", "no-store") || doomed {
                    self.entries.remove(&tx.key);
                } else {
                    self.entries.insert(tx.key, entry);
                }
                if method == "HEAD" {
                    r.body.clear();
                }
                match tx.mode {
                    Mode::Update => reply,
                    _ => r,
                }
            }
            // A HEAD's full reply replaces nothing: the stored response it would have read is discarded.
            _ if method == "HEAD" || no_store || doomed => {
                self.entries.remove(&tx.key);
                reply
            }
            Mode::ReadWrite | Mode::Write | Mode::Update => {
                let stored = Response {
                    status: reply.status,
                    status_text: reply.status_text.clone(),
                    http_1_1_or_later: reply.http_1_1_or_later,
                    headers: persisted(&reply.headers),
                    body: reply.body.clone(),
                };
                self.entries.insert(
                    tx.key,
                    Entry {
                        vary: vary_of(request, &stored.headers),
                        response: stored,
                        request_time,
                        response_time,
                    },
                );
                reply
            }
        }
    }
}

#[cfg(test)]
mod tests;
