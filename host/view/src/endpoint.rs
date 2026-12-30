//! What an endpoint is and how its requests are grouped (docs/spec/tool-output.md): the origin a request goes to, its
//! method and its path, and under them the requests that carry the same parts.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

use crate::identity::Identity;
use crate::surface::{Body, Param};

/// Why a segment is a parameter.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Basis {
    /// The page's code computed it from an unknown.
    Computed,
    /// The value it was seen with has an identifier's form, which is a guess the reader can split.
    Likely,
}

/// One segment of an endpoint's path. Two that hold the same bytes and stand an unknown at the same place are equal,
/// whatever the unknown is called and why it is one.
#[derive(Clone, Debug)]
pub enum Part {
    /// The bytes the address holds there.
    Literal(String),
    Param {
        /// The page's bytes before and behind the unknown.
        before: String,
        behind: String,
        /// What a reader calls it, no other param of the template's name.
        name: String,
        basis: Basis,
    },
}

impl Part {
    /// What equality reads: the segment's bytes, or those before and behind its unknown.
    fn bytes(&self) -> (&str, Option<&str>) {
        match self {
            Part::Literal(s) => (s, None),
            Part::Param { before, behind, .. } => (before, Some(behind)),
        }
    }
}

impl PartialEq for Part {
    fn eq(&self, other: &Part) -> bool {
        self.bytes() == other.bytes()
    }
}

impl Eq for Part {}

impl PartialOrd for Part {
    fn partial_cmp(&self, other: &Part) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Part {
    fn cmp(&self, other: &Part) -> Ordering {
        self.bytes().cmp(&other.bytes())
    }
}

impl Hash for Part {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.bytes().hash(state);
    }
}

impl fmt::Display for Part {
    /// The segment's bytes, its unknown as its name in braces.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Part::Literal(s) => f.write_str(s),
            Part::Param {
                before,
                behind,
                name,
                ..
            } => write!(f, "{before}{{{name}}}{behind}"),
        }
    }
}

/// A template as the path it is.
pub fn template_text(template: &[Part]) -> String {
    template.iter().map(|p| format!("/{p}")).collect()
}

/// What a server that answers every request at one address reads to tell them apart.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Operation {
    /// The member that names it: `operationName`, `query`, `sha256Hash` or `method`.
    pub member: String,
    pub value: String,
}

/// An endpoint: where its requests go, by what method, at which path, for which operation.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct GroupKey {
    /// The origin the request is sent to, in the URL serializer's ASCII form, and never the page's. Where no run
    /// determined it, the spelling of the unknown the address begins with, `{…}`: two addresses nobody knows are
    /// one server's only where they come from one place.
    pub origin: String,
    pub method: String,
    /// The path's segments after its first `/`; a path that ends in `/` ends in an empty one.
    pub template: Vec<Part>,
    /// None where its requests state none. A batch is of each operation it states.
    pub operation: Option<Operation>,
}

impl fmt::Display for GroupKey {
    /// The endpoint in one line, each unknown as `{}`: two are one line only where they are one endpoint.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.method, self.origin)?;
        for part in &self.template {
            let (before, behind) = part.bytes();
            write!(f, "/{before}")?;
            if let Some(behind) = behind {
                write!(f, "{{}}{behind}")?;
            }
        }
        let operation = self.operation.as_ref();
        operation.map_or(Ok(()), |of| write!(f, " {}", of.value))
    }
}

/// What a request is, by who composes it and what answers it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum RequestKind {
    /// The page's own code or its form composed it, and its reply is no static file by its bytes; or its reply is a script
    /// that handed data to a function its query names.
    Call,
    /// A document's address: a navigation that sends no body.
    Page,
    /// A call whose address no run determined, which names no endpoint.
    Undetermined,
    /// A script, style, image, font or media element's load, or a reply whose bytes are such a file.
    Asset,
}

impl RequestKind {
    /// The kind's word.
    pub fn token(self) -> &'static str {
        match self {
            RequestKind::Call => "call",
            RequestKind::Page => "page",
            RequestKind::Undetermined => "undetermined",
            RequestKind::Asset => "asset",
        }
    }
}

/// Who had the answer to a request.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answerer {
    Server,
    /// The browser's HTTP cache.
    Cache,
    /// The service worker of the site, from this machine.
    Worker,
}

/// How the zone answered a request of the person's world.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// A response, with the MIME type its bytes compute to, empty for none.
    Answered {
        status: u16,
        by: Answerer,
        mime: String,
    },
    /// Fetch's network error, with why.
    NetworkError(String),
    /// It did not leave, with why.
    Unsent(String),
}

/// Who had a request sent.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Sender {
    Page,
    /// From the panel.
    Person,
    Solver,
}

/// The last request of a sender's to an endpoint, and what came of it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Sent {
    pub by: Sender,
    pub outcome: Outcome,
    /// When that was, in microseconds since the epoch.
    pub at: i64,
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
    /// How many requests of other operations the page sent in one batch with it, which `body` leaves out.
    pub beside: usize,
    /// Whether the request included credentials, and the names of the cookies it sent.
    pub credentialed: bool,
    pub cookies: Vec<String>,
    pub outcome: Outcome,
}

/// What the person's page sent to one endpoint (Passive discovery), as the zone recorded it: shown beside the
/// solver's records and never merged into them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ObservedRow {
    pub key: GroupKey,
    /// The records' endpoint that takes these requests' address, where one does, whose row names this one.
    pub group: Option<GroupKey>,
    /// As GroupRow's.
    pub split: Vec<usize>,
    /// The first of RequestKind's order that one of its requests is.
    pub kind: RequestKind,
    pub exchanges: u64,
    /// In the order the page first sent one of each.
    pub requests: Vec<ObservedRequest>,
}

/// What the records and the person's page sent at one of a template's params.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GroupParam {
    pub name: String,
    pub basis: Basis,
    /// How many distinct values the records hold, and the first few of them.
    pub distinct: usize,
    pub values: Vec<String>,
}

/// One endpoint's records, which a reader is shown as one row. It merges none of them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GroupRow {
    pub key: GroupKey,
    /// The first of RequestKind's order that one of its records is.
    pub kind: RequestKind,
    /// The records, by partition and identity.
    pub records: Vec<(String, Identity)>,
    /// How many of them are observed, derived and forced.
    pub grades: [usize; 3],
    pub params: Vec<GroupParam>,
    /// What the person's page sent here, by its own addresses' endpoints, which stand as their own rows.
    pub observed: Vec<GroupKey>,
    /// Who had one sent here, each once, in the order of `Sender`. Nobody did where it is empty.
    pub sent: Vec<Sent>,
    /// The segments that are their own bytes because the reader split the guess that grouped them.
    pub split: Vec<usize>,
}
