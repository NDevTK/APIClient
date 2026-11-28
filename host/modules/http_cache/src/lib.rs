//! The HTTP cache of Fetch §4.6 HTTP-network-or-cache fetch: one store whose keys carry the partition (Fetch
//! §2.8 HTTP cache partitions, keyed by §2.7 Network partition keys), storing, selecting, validating and
//! invalidating responses under RFC 9111 HTTP Caching as the followed Chromium's net::HttpCache does
//! (net/http/http_cache.cc, http_cache_transaction.cc, http_cache_util.cc, http_vary_data.cc and
//! http_response_headers.cc at 155.0.8059.84). Where RFC 9111 leaves a choice to the cache, the choice is
//! Chromium's; where Chromium departs from Fetch or RFC 9111 in what a page can observe and no measurement
//! states the departure, the standard's step is taken, and the site says so.
//!
//! The caller asks once per hop: `plan` says whether the hop is answered from the store, sent conditionally,
//! or sent; `complete` takes the network's reply and answers what the hop's response is. Clocks are the
//! caller's, microseconds since the epoch.
//!
//! Named residual. Not covered: a request with `Range` (Chromium's partial-content entries), which passes
//! through; the asynchronous revalidation of a stale-while-revalidate response, which is validated before use
//! as Chromium does for a request without LOAD_SUPPORT_ASYNC_REVALIDATION; No-Vary-Search; eviction; and the
//! store outliving the session. Next diff: the store persisted in the host's object store beside the cookie
//! jar. Their absence shows as a send this cache makes where Chrome answers from its cache: a range request
//! repeated, a stale-while-revalidate resource sent before use, or a resource loaded again in a new session.

mod date;
mod fields;
mod freshness;

pub use fields::Field;
pub use freshness::{Lifetimes, Validation, current_age, lifetimes, requires_validation};

use std::collections::HashMap;

use fields::{comma_values, first, has_value, request_value, trim_lws, values};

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
}

/// A response the cache stores or answers with: its status, whether it arrived over HTTP/1.1 or later, its
/// header fields in order, and its body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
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
}

/// What one hop does, from `HttpCache::plan`.
#[derive(Debug)]
pub enum Plan {
    /// The stored response answers the hop; nothing is sent.
    Stored(Response),
    /// The hop is sent with `validators` appended to its fields (If-None-Match, then If-Modified-Since, as
    /// ConditionalizeRequest sets them), and `HttpCache::complete` answers its response.
    Send(Transaction),
}

/// A send the cache is party to.
#[derive(Debug)]
pub struct Transaction {
    key: Key,
    mode: Mode,
    conditionalized: bool,
    pub validators: Vec<Field>,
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

/// One store for every partition, as Chromium keeps one HttpCache whose keys carry the partition.
#[derive(Default)]
pub struct HttpCache {
    entries: HashMap<Key, Entry>,
}

impl HttpCache {
    pub fn new() -> HttpCache {
        HttpCache::default()
    }

    /// The plan for one hop: `method`, and `request` the hop's fields as composed (Chromium's extra headers, the
    /// page's own among them), at `now`. `key` is None for a request whose partition is null, which passes
    /// through.
    pub fn plan(&self, key: Option<Key>, method: &str, request: &[Field], now: i64) -> Plan {
        let pass = |key: Key| {
            Plan::Send(Transaction {
                key,
                mode: Mode::None,
                conditionalized: false,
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
        let mode = match (method, flags, entry) {
            ("GET", LoadFlags::BypassCache, _) | ("GET", _, None) => Mode::Write,
            ("GET", _, Some(_))
            | ("HEAD", LoadFlags::Normal | LoadFlags::ValidateCache, Some(_)) => Mode::ReadWrite,
            _ => Mode::None,
        };
        let Some(entry) = entry.filter(|_| mode == Mode::ReadWrite) else {
            return Plan::Send(Transaction {
                key,
                mode,
                conditionalized: false,
                validators: Vec::new(),
            });
        };
        // HttpCache::Transaction::RequiresValidation.
        let vary_mismatch = match &entry.vary {
            Vary::None => false,
            Vary::Star => true,
            v => *v != vary_of(request, &entry.response.headers),
        };
        let validation = if vary_mismatch || flags == LoadFlags::ValidateCache {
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
                validators.push((b"if-none-match".to_vec(), e.to_vec()));
            }
            if let Some(lm) = last_modified {
                validators.push((b"if-modified-since".to_vec(), lm.to_vec()));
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
            validators,
        })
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
        // only; the standard's every unsafe method is taken, no measurement stating the difference.
        if !safe_method(method) && (200..=399).contains(&reply.status) && !tx.key.0.is_empty() {
            self.entries.remove(&tx.key);
        }
        let no_store = has_value(&reply.headers, "cache-control", "no-store");
        match tx.mode {
            Mode::None => reply,
            Mode::ReadWrite if tx.conditionalized && reply.status == 304 => {
                let entry = self
                    .entries
                    .get_mut(&tx.key)
                    .expect("a conditionalized send's stored response is in the store until its reply arrives");
                entry.response.headers = freshened(&entry.response.headers, &reply.headers);
                entry.request_time = request_time;
                entry.response_time = response_time;
                entry.vary = vary_of(request, &entry.response.headers);
                let mut r = entry.response.clone();
                // UpdateAndReportCacheability over the freshened fields.
                if has_value(&r.headers, "cache-control", "no-store") {
                    self.entries.remove(&tx.key);
                }
                if method == "HEAD" {
                    r.body.clear();
                }
                r
            }
            // A HEAD's full reply replaces nothing: the stored response it would have read is discarded.
            Mode::ReadWrite | Mode::Write if method == "HEAD" || no_store => {
                self.entries.remove(&tx.key);
                reply
            }
            Mode::ReadWrite | Mode::Write => {
                let stored = Response {
                    status: reply.status,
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
