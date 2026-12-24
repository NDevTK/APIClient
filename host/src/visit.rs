//! The person's visit of an address: the request that asks for its document, and what came of it.

use std::time::Instant;

use apiclient_zone::chrome_request::CacheMode;
use apiclient_zone::egress_policy::{Actor, Body, Bytes, DocRecord, Driven, Pinned, Reach, Role};
use apiclient_zone::request_referrer::ReferrerPolicy;
use fetch_metadata::Mode;
use url::Url;

use crate::fetch::{DocumentRecord, FetchRequest, Outcome, UNASKED_REDIRECT, origin_of_url};

/// The name of the document at the root of the person's page.
const ROOT: &str = "p1";

/// The navigation to the address that the person typed, reloaded or went back to, under a reload's `cache_mode`: a GET whose
/// destination is `document`, mode `navigate`, credentials `include`, with neither an initiator nor a referrer.
pub fn request(address: &str, cache_mode: CacheMode) -> FetchRequest {
    FetchRequest {
        method: "GET".to_owned(),
        url: address.to_owned(),
        destination: "document".to_owned(),
        mode: Mode::Navigate,
        credentials: "include".to_owned(),
        referrer: "no-referrer".to_owned(),
        referrer_policy: ReferrerPolicy::UnsafeUrl,
        page_headers: Vec::new(),
        body: None,
        body_class: Body::None,
        provenance: Reach::Observed,
        pinned: Pinned::Unpinned,
        driven: Driven::Unstated,
        address: Bytes::Concrete,
        actor: Actor::Tool,
        unsafe_request: false,
        use_cors_preflight: false,
        integrity: String::new(),
        cache_mode,
        not_before: Instant::now(),
        client: None,
        asker: Role::Person.into(),
        asks_redirects: false,
        keepalive: false,
    }
}

/// The document that a visit came to: the zone's record of it, at the address of its response, the MIME type of that response
/// and its bytes.
pub struct Document {
    pub record: DocumentRecord,
    pub computed_type: String,
    pub body: Vec<u8>,
}

/// The document of a visit of `address`, or why there is none.
pub fn document(address: &str, outcome: Outcome) -> Result<Document, String> {
    let response = match outcome {
        Outcome::Response(response) => response,
        Outcome::Declined(why) => return Err(format!("the zone refused {address}: {why}")),
        Outcome::NetworkError { why, .. } => {
            return Err(format!("{address} is a network error: {why}"));
        }
        Outcome::Redirect(_) => unreachable!("{UNASKED_REDIRECT}"),
    };
    let url = response.url_list.last();
    let url = url.expect("a response's URL list is never empty").clone();
    let origin = origin_of_url(&Url::parse(&url, None).expect("the zone asked for it"));
    eprintln!(
        "[host] @SEED {}",
        serde_json::json!({"seed": address, "url": url, "status": response.status,
                           "computedType": response.computed_type, "bytes": response.body.len()})
    );
    Ok(Document {
        record: DocumentRecord {
            name: ROOT.to_owned(),
            url,
            origin,
            record: DocRecord {
                reach: Reach::Observed,
                driven: false,
                pinned: false,
            },
        },
        computed_type: response.computed_type,
        body: response.body,
    })
}
