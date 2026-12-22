//! What an endpoint is and how its requests are grouped (docs/spec/tool-output.md): the origin a request goes to, its
//! method and its path, and under them the requests that carry the same parts.

use crate::surface::{Body, Param};

/// One segment of an endpoint's path.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Part {
    /// The bytes the address holds there.
    Literal(String),
}

/// An endpoint: where its requests go, by what method, at which path.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct GroupKey {
    /// The origin the request is sent to, in the URL serializer's ASCII form, and never the page's.
    pub origin: String,
    pub method: String,
    /// The path's segments after its first `/`; a path that ends in `/` ends in an empty one.
    pub template: Vec<Part>,
}

/// What a request is, by who composes it and what answers it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum RequestKind {
    /// The page's own code or its form composed it, and its reply is no static file by its bytes.
    Call,
    /// A document's address: a navigation that sends no body.
    Page,
    /// A call whose address no run determined, which names no endpoint.
    Undetermined,
    /// A script, style, image, font or media element's load, or a reply whose bytes are such a file.
    Asset,
}

impl RequestKind {
    /// The kind's word, solver/endpoint.h's ENDPOINT_KINDS.
    pub fn token(self) -> &'static str {
        match self {
            RequestKind::Call => "call",
            RequestKind::Page => "page",
            RequestKind::Undetermined => "undetermined",
            RequestKind::Asset => "asset",
        }
    }

    pub fn of_token(t: &str) -> Option<RequestKind> {
        [
            RequestKind::Call,
            RequestKind::Page,
            RequestKind::Undetermined,
            RequestKind::Asset,
        ]
        .into_iter()
        .find(|k| k.token() == t)
    }
}

/// How the zone answered a request of the person's world.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// A response, from the network or the HTTP cache, with the MIME type its bytes compute to, empty for none.
    Answered {
        status: u16,
        from_cache: bool,
        mime: String,
    },
    /// Fetch's network error, with why.
    NetworkError(String),
    /// The egress decision's refusal token.
    Declined(String),
}

/// The requests of one endpoint that carry the same query, header and body names, by the last one the page sent. A
/// param's examples and a body leaf's `others` hold what earlier ones sent there, the latest first.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ObservedRequest {
    pub kind: RequestKind,
    pub exchanges: u64,
    /// Fetch §2.2.5 Requests' destination.
    pub destination: String,
    /// Whether a server's redirect chose the address, and not the page.
    pub redirected: bool,
    /// The requesting document's URL and origin; None for a navigation the person typed.
    pub requester: Option<(String, String)>,
    /// The address without its query, which `params` hold as the request spelled it.
    pub address: String,
    pub params: Vec<Param>,
    /// The headers the page set, and the body's Content-Type; never one the browser adds.
    pub headers: Vec<(String, String)>,
    pub body: Option<Body>,
    /// Whether the request included credentials, and the names of the cookies it sent.
    pub credentialed: bool,
    pub cookies: Vec<String>,
    pub outcome: Outcome,
}

/// What the person's page sent to one endpoint (Passive discovery), as the zone's egress recorded it: shown beside the
/// solver's records and never merged into them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ObservedRow {
    pub key: GroupKey,
    /// The first of RequestKind's order that one of its requests is.
    pub kind: RequestKind,
    pub exchanges: u64,
    /// In the order the page first sent one of each.
    pub requests: Vec<ObservedRequest>,
}
