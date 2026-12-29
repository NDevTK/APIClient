//! The person's visit of an address: the request that asks for its document, and what came of it.

use apiclient_messages::service_workers::Registration;
use apiclient_messages::timing::Timing;
use apiclient_messages::visit::NavigationType;
use apiclient_messages::{Credentials, Redirect};
use apiclient_net::Header;
use apiclient_net_stack::json_object;
use std::sync::Arc;
use std::time::Instant;

use apiclient_view::surface::Reached;
use apiclient_zone::chrome_request::CacheMode;
use apiclient_zone::egress_policy::{Actor, Body, Bytes, DocRecord, Driven, Pinned, Reach, Role};
use apiclient_zone::request_referrer::ReferrerPolicy;
use csp::Stated;
use csp::permissions::{Inherited, Policy as Permissions};
use csp::sandbox::Flags;
use fetch_metadata::{Destination, Mode, Origin, potentially_trustworthy};
use mime_sniff::Comes;
use url::Url;

use crate::document_place::DocumentPlace;
use crate::embedder_policy;
use crate::fetch::{
    DocumentRecord, FetchId, FetchRequest, Held, Outcome, Response, UNASKED_REDIRECT, address_of,
    get, is_attachment, isomorphic, origin_of_url, stated_policy,
};
use crate::isolation::{Stopped, Travels, Way};
use crate::opener_policy::{self, SentOn};
use crate::page_leave::Whose;

/// The name of the document at the root of the person's page.
const ROOT: &str = "p1";

/// What a navigation asks for.
pub struct To<'a> {
    pub address: &'a str,
    /// Under a reload's.
    pub cache_mode: CacheMode,
    /// The document that asked, now or when the entry was made: HTML §7.4.1.2 "initiator origin" and "request referrer". None for
    /// an address that the person named.
    pub by: Option<&'a DocumentRecord>,
    /// See `navigation_controller::Entry`.
    pub way: Way,
    pub travels: Option<Travels>,
    pub is_attack: bool,
    /// Who does it now.
    pub whose: Whose,
    pub form: Option<Form>,
}

/// What a form that a page submits sends with the address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Form {
    pub method: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    /// The page says that it is one, and not another request of its own that leaves the page.
    pub is_one: bool,
}

/// A navigation: destination `document`, mode `navigate`, credentials `include`. In Chrome 159.0.8154.112 a reload and a traversal
/// speak as the document that asked for the entry's first (`Sec-Fetch-Site`, `Referer`, a cookie's `SameSite`) and state the
/// person's act, a page's `history.back()` too; `location.reload()` speaks as the page itself.
pub fn request(to: To<'_>) -> FetchRequest {
    let form = to.form.unwrap_or(Form {
        method: "GET".to_owned(),
        headers: Vec::new(),
        body: None,
        is_one: false,
    });
    let headers = form.headers.into_iter();
    FetchRequest {
        is_upgradeable: false,
        asks_for_form: form.is_one,
        // Blink's DetermineCacheMode validates for a form that posts, which the same Chrome sends as `max-age=0`.
        cache_mode: match form.method.as_str() {
            "POST" => CacheMode::NoCache,
            _ => to.cache_mode,
        },
        streams: true,
        last_event_id: None,
        method: form.method,
        url: to.address.to_owned(),
        destination: Destination::Document,
        mode: Mode::Navigate,
        credentials: Credentials::Include,
        referrer: to.by.map(|by| by.url().to_owned()),
        referrer_policy: to
            .by
            .map_or(ReferrerPolicy::UnsafeUrl, |by| by.referrer_policy),
        page_headers: headers
            .map(|(name, value)| (name.into_bytes(), value.into_bytes(), Bytes::Concrete))
            .collect(),
        body_class: match form.body {
            Some(_) => Body::Concrete,
            None => Body::None,
        },
        body: form.body,
        provenance: match to.whose {
            Whose::Person => Reach::Observed,
            Whose::Page { .. } => Reach::Derived,
        },
        pinned: Pinned::Unpinned,
        driven: Driven::Undriven,
        address: Bytes::Concrete,
        actor: match to.whose {
            Whose::Person => Actor::Tool,
            Whose::Page { .. } => Actor::Page,
        },
        use_cors_preflight: false,
        integrity: String::new(),
        not_before: Instant::now(),
        is_behind: false,
        client: to.by.cloned(),
        user_activation: to.whose != Whose::Page { is_active: false },
        asker: Role::Person.into(),
        asks_redirects: false,
        is_prefetch: false,
        guards: Arc::new([]),
        way: to.way,
        travels: to.travels,
        around: Arc::new([]),
        is_attack: to.is_attack,
        keepalive: false,
        by_worker: Some(Redirect::Manual),
        how: how(to.cache_mode),
    }
}

/// How a navigation came to be that has what the caches keep so.
pub fn how(of: CacheMode) -> NavigationType {
    match of {
        CacheMode::NoCache | CacheMode::Reload => NavigationType::Reloads,
        CacheMode::ForceCache | CacheMode::OnlyIfCached => NavigationType::Traverses,
        CacheMode::Default | CacheMode::NoStore => NavigationType::Navigates,
    }
}

/// The page of an attacker that a finding is shown from: of a site of its own, as whom the browser opens the address that proves it. It has no
/// referrer to give, since the path that found it had none.
pub fn attackers_page() -> DocumentRecord {
    let url = "https://attacker.test/";
    let origin = origin_of_url(&Url::parse(url, None).expect("it is an address"));
    DocumentRecord {
        name: ROOT.to_owned(),
        place: DocumentPlace::new(url.to_owned(), origin),
        referrer_policy: ReferrerPolicy::NoReferrer,
        record: DocRecord {
            reach: Reach::Observed,
            driven: false,
            pinned: false,
        },
        is_worker: false,
        is_cross_site: false,
        is_without_same_site: false,
        sandbox: Flags::NONE,
        embedder: embedder_policy::Policy::UnsafeNone,
        is_secure: true,
        prohibits_mixed: true,
        permissions: Arc::default(),
    }
}

/// What a link of the document `by` has the person keep, within its origin. One that leads to another is a navigation as every other, which ends
/// in a file (measured, Chrome 159).
pub fn file(address: &str, by: &DocumentRecord, is_own: bool) -> FetchRequest {
    let request = request(To {
        address,
        cache_mode: CacheMode::Default,
        by: Some(by),
        way: Way::default(),
        travels: None,
        is_attack: false,
        whose: Whose::Page { is_active: false },
        form: None,
    });
    FetchRequest {
        destination: match is_own {
            true => Destination::None,
            false => request.destination,
        },
        ..request
    }
}

/// Whether a navigation that this came of ends in a file: HTML §7.4.5 has an attachment kept, and what the browser does not show.
pub fn is_file(response: &Response) -> bool {
    let is_shown = Comes::of(essence(&response.computed_type)).is_some();
    !matches!(response.status, 204 | 205) && (is_attachment(&response.headers) || !is_shown)
}

/// MIME Sniffing §4 "essence", what stands before the parameters.
pub fn essence(kind: &str) -> &str {
    kind.split(';').next().unwrap_or_default().trim()
}

/// The document that a visit came to: the zone's record of it, at the address of its response, the MIME type of that response
/// and its bytes.
pub struct Document {
    pub record: DocumentRecord,
    /// `document.referrer`: that of the request, whose redirects may have cut it.
    pub referrer: String,
    /// The value of the header `Refresh`, or empty.
    pub refresh: String,
    pub status: u16,
    /// Its headers that state Content Security Policies, each with whether it is one to enforce.
    pub policies: Vec<(bool, String)>,
    /// See `permissions`.
    pub permissions: String,
    /// See `endpoints`.
    pub endpoints: String,
    pub opener_policy: opener_policy::Policy,
    /// The responses that sent the navigation on.
    pub sent_on: Box<[SentOn]>,
    /// See `embedder_policy::is_isolated`.
    pub is_isolated: bool,
    pub computed_type: String,
    /// What is there of its bytes, and the send that the others come of, or none for one that has all.
    pub body: Vec<u8>,
    pub stream: Option<u64>,
    /// How long they were before their codings, of one that has all.
    pub length: u64,
    /// See `Response::is_for_own_site`.
    pub is_for_own_site: bool,
    /// Its response says `no-store`.
    pub is_unstored: bool,
    pub reached: Reached,
    /// When the navigation began, how it leads here, and what is said of its request.
    pub began: Instant,
    pub how: NavigationType,
    pub timing: Timing,
    /// See `Response::served` and `Response::fetch`.
    pub served: Option<Box<Registration>>,
    pub fetch: Option<FetchId>,
}

/// Content Security Policy §2.2.2 "Parse a response's CSPs": the headers that it reads, those that are to be enforced first.
pub fn policies(headers: &[Header]) -> Vec<(bool, String)> {
    let names = [
        ("Content-Security-Policy", true),
        ("Content-Security-Policy-Report-Only", false),
    ];
    let of = names.into_iter().flat_map(|(name, is_enforced)| {
        let of = headers.iter();
        let of = of.filter(move |of| of.name.eq_ignore_ascii_case(name.as_bytes()));
        of.map(move |of| (is_enforced, isomorphic(&of.value)))
    });
    of.collect()
}

/// Content Security Policy §6.3.2 `sandbox`: what the policies that are enforced forbid by it.
pub fn sandbox(policies: &[(bool, String)]) -> Flags {
    let enforced = policies.iter().filter(|(is_enforced, _)| *is_enforced);
    Flags::stated(enforced.map(|(_, header)| &header[..]))
}

/// Permissions Policy §9.1 "Process response policy": the values of its header, as one.
pub fn permissions(headers: &[Header]) -> String {
    isomorphic(&get(headers, "Permissions-Policy").unwrap_or_default())
}

/// HTTP Caching §5.2.2.5 no-store.
pub fn is_unstored(headers: &[Header]) -> bool {
    let words = isomorphic(&get(headers, "Cache-Control").unwrap_or_default());
    let mut words = words.split(',').map(str::trim);
    words.any(|word| word.eq_ignore_ascii_case("no-store"))
}

/// How a page of another site reaches the document of this response, which such a page is not known to be named by.
pub fn reached(headers: &[Header], url: &Url, policy: opener_policy::Policy) -> Reached {
    let value = |name| isomorphic(&get(headers, name).unwrap_or_default());
    let stated = Stated {
        enforced: &value("Content-Security-Policy"),
        reported: "",
        options: &value("X-Frame-Options"),
    };
    let other = Url::parse("https://attacker.test/", None);
    Reached {
        in_window: policy == opener_policy::Policy::UnsafeNone,
        in_frame: !stated.framed(Some(url), &[other]).refuses,
    }
}

/// Reporting API §3.2 The Reporting-Endpoints HTTP Response Header Field: its values, as one.
pub fn endpoints(headers: &[Header]) -> String {
    isomorphic(&get(headers, "Reporting-Endpoints").unwrap_or_default())
}

/// The document of a visit of `address`, or none where the page stays that is there: HTML §7.4.5
/// Populating a session history entry makes none of a 204 or a 205. What is a file does not come here (`is_file`).
///
/// `opaque`: the number of an origin that is no one else's, if this is to have one.
pub fn document(
    address: &str,
    response: Response,
    how: NavigationType,
    opaque: u64,
) -> Option<Document> {
    let url = response.url_list.last();
    let url = url.expect("a response's URL list is never empty").clone();
    let origin = origin_of_url(&Url::parse(&url, None).expect("the zone asked for it"));
    eprintln!(
        "[host] @SEED {}",
        json_object!("seed": address, "url": &url, "status": response.status,
                           "computedType": &response.computed_type)
    );
    if matches!(response.status, 204 | 205) {
        return None;
    }
    let refresh = get(&response.headers, "Refresh").unwrap_or_default();
    let policies = policies(&response.headers);
    let sandbox = sandbox(&policies);
    let is_secure = potentially_trustworthy(&origin);
    let embedder = embedder_policy::stated(&response.headers, is_secure);
    let opener_policy = opener_policy::stated(&response.headers, &origin);
    let own_url = Url::parse(&url, None).expect("the zone asked for it");
    let reached = reached(&response.headers, &own_url, opener_policy);
    let permissions = permissions(&response.headers);
    let own = address_of(&origin).filter(|_| !sandbox.is_alone());
    let permits = Permissions::new(Inherited::default(), own, &permissions);
    let is_alone = sandbox.is_alone();
    let origin = match origin {
        origin @ Origin::Tuple { .. } if !sandbox.is_alone() => origin,
        _ => Origin::Opaque(opaque),
    };
    Some(Document {
        timing: response
            .timing
            .told(&response.url_list, &response.headers, true),
        began: response.timing.began(),
        how,
        length: response.length,
        is_for_own_site: response.is_for_own_site,
        is_unstored: is_unstored(&response.headers),
        reached,
        referrer: response.referrer.unwrap_or_default(),
        refresh: isomorphic(&refresh),
        status: response.status,
        policies,
        permissions,
        endpoints: endpoints(&response.headers),
        opener_policy,
        sent_on: response.sent_on,
        is_isolated: embedder_policy::is_isolated(opener_policy, embedder),
        record: DocumentRecord {
            name: ROOT.to_owned(),
            place: DocumentPlace::new(url, origin),
            referrer_policy: stated_policy(&response.headers).unwrap_or_default(),
            record: DocRecord {
                reach: Reach::Observed,
                driven: false,
                pinned: false,
            },
            is_worker: false,
            is_cross_site: sandbox.is_alone(),
            is_without_same_site: false,
            sandbox,
            embedder,
            is_secure,
            prohibits_mixed: own_url.scheme() == "https",
            permissions: Arc::new(permits),
        },
        computed_type: response.computed_type,
        body: response.body,
        stream: response.stream,
        served: response.served.filter(|_| !is_alone),
        fetch: response.fetch,
    })
}

/// Why a navigation came to no response.
pub enum Missing {
    Error(String),
    Walled(Box<Stopped>),
    Form(Box<Held>),
}

/// The response that a navigation came to, or why there is none.
pub fn response(address: &str, outcome: Outcome) -> Result<Response, Missing> {
    match outcome {
        Outcome::Walled(of) => Err(Missing::Walled(of)),
        Outcome::Form(of) => Err(Missing::Form(of)),
        Outcome::Response(response) => Ok(response),
        Outcome::Declined(why) => Err(Missing::Error(format!("the zone refused {address}: {why}"))),
        Outcome::NetworkError { why } | Outcome::Lost { why } => Err(Missing::Error(format!(
            "{address} is a network error: {why}"
        ))),
        Outcome::Mixed => unreachable!("a tab goes to plain HTTP too"),
        Outcome::Forbidden(_) => unreachable!("nothing guards a visit"),
        Outcome::Redirect(_) => unreachable!("{UNASKED_REDIRECT}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// HTML §7.1.3 and §7.7, and `frame-ancestors`, which goes before `X-Frame-Options` where it stands.
    #[test]
    fn a_page_says_what_another_site_reaches_it_in() {
        let of = |stated: &[(&str, &str)]| {
            let headers = stated.iter().map(|(name, value)| Header {
                name: name.as_bytes().to_vec(),
                value: value.as_bytes().to_vec(),
            });
            let headers: Vec<Header> = headers.collect();
            let url = Url::parse("https://a.test/", None).unwrap();
            let origin = origin_of_url(&url);
            let of = reached(&headers, &url, opener_policy::stated(&headers, &origin));
            (of.in_window, of.in_frame)
        };
        let (options, opener) = ("X-Frame-Options", "Cross-Origin-Opener-Policy");
        let policy = "Content-Security-Policy";
        assert_eq!(of(&[]), (true, true));
        assert_eq!(of(&[(options, "SAMEORIGIN")]), (true, false));
        assert_eq!(
            of(&[(options, "DENY"), (policy, "frame-ancestors *")]),
            (true, true)
        );
        assert_eq!(of(&[(policy, "frame-ancestors 'self'")]), (true, false));
        assert_eq!(of(&[(opener, "same-origin")]), (false, true));
    }

    /// A policy that is enforced gives the page an origin that is no one else's, whose requests are of no site; one that is not does nothing.
    #[test]
    fn a_policy_takes_a_page_its_origin() {
        let of = |name: &str, value: &str| {
            let address = "https://a.test/";
            let response = Response {
                status: 200,
                status_text: b"OK".to_vec(),
                computed_type: "text/html".to_owned(),
                headers: vec![Header {
                    name: name.as_bytes().to_vec(),
                    value: value.as_bytes().to_vec(),
                }],
                url_list: [address.to_owned()].into(),
                body: Vec::new(),
                stream: None,
                tainting: "basic",
                referrer: None,
                violates: Box::default(),
                sent_on: Box::default(),
                came_back: None,
                is_posted: false,
                is_for_own_site: false,
                served: None,
                fetch: None,
                is_by_worker: false,
                is_credentialed: false,
                timing: crate::fetch_timing::FetchTiming::now(),
                length: 0,
            };
            let record = document(address, response, NavigationType::Navigates, 7)
                .expect("a page")
                .record;
            (
                record.origin().clone(),
                record.is_cross_site,
                record.sandbox,
            )
        };
        let own = origin_of_url(&Url::parse("https://a.test/", None).expect("an address"));
        let (policy, report) = (
            "Content-Security-Policy",
            "Content-Security-Policy-Report-Only",
        );
        assert_eq!(of(report, "sandbox"), (own.clone(), false, Flags::NONE));
        let words = "allow-scripts allow-same-origin";
        let flags = Flags::of(Some(words));
        assert_eq!(of(policy, &format!("sandbox {words}")), (own, false, flags));
        let alone = (Origin::Opaque(7), true, Flags::of(Some("")));
        assert_eq!(of(policy, "img-src *, sandbox"), alone);
    }
}
