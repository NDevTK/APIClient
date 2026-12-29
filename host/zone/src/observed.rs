//! What the person's page sent, exchange by exchange as the zone's egress recorded it, gathered by endpoint
//! (docs/spec/tool-output.md). An endpoint holds one request for each set of names the page sent it, so an exchange that
//! repeats one changes a count and adds nothing.

use fetch_metadata::Destination;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::egress_url::origin_serialization;
use apiclient_view::body::{Composed, NodeValue};
use apiclient_view::endpoint::{
    Basis, GroupKey, ObservedRequest, ObservedRow, Outcome, Part, RequestKind,
};
use apiclient_view::surface::{Body, BodyContent, Domain, Example, Location, Param, Provenance};
use url::Url;

use crate::json_fields::Way;
use crate::operation::Stated;
use crate::splits::Splits;
use crate::{json_fields, operation, sent_body, template};

/// How many earlier values of a param or a body leaf a request keeps beside its last one: what a reader is shown, a
/// placeholder no measurement stands behind.
const EARLIER_VALUES: usize = 8;

/// One request of the person's world and its answer, in the zone's own bytes.
#[derive(Clone, Debug)]
pub struct Exchange {
    pub method: String,
    /// The URL as the zone's parser serialized it, with no fragment.
    pub url: String,
    pub destination: Destination,
    pub is_prefetch: bool,
    pub redirected: bool,
    pub requester: Option<(String, String)>,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    pub credentialed: bool,
    pub cookies: Vec<String>,
    pub outcome: Outcome,
}

fn kind_of(x: &Exchange) -> RequestKind {
    // A file of a page that may come next, or that page itself: no script reads the answer.
    if x.is_prefetch {
        return RequestKind::Asset;
    }
    match x.destination {
        // A form's POST is composed by the page; a link's address and a form's GET name a document.
        of if of.is_navigation() && x.body.is_none() => RequestKind::Page,
        of if of.is_navigation() => RequestKind::Call,
        // Fetch §2.2.5 Requests: `fetch()`, XMLHttpRequest, sendBeacon() and EventSource have the empty destination. The
        // page's own code reads what they answer, a script's text too, so the reply's type decides nothing.
        Destination::None => RequestKind::Call,
        _ => RequestKind::Asset,
    }
}

fn param(name: &str, location: Location, value: &str) -> Param {
    Param {
        name: name.to_owned(),
        location,
        unknown: None,
        examples: vec![example(value)],
        stands: None,
        is_optional: false,
        domain: Domain::default(),
    }
}

/// The query's params as the request spelled them, one for each `&` part.
fn query(q: Option<&str>) -> Vec<Param> {
    let parts = q.into_iter().flat_map(|q| q.split('&'));
    parts
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (name, value) = p.split_once('=').unwrap_or((p, ""));
            param(name, Location::Query, value)
        })
        .collect()
}

/// The value `address`, one of `template`'s, holds at each of its params.
fn path_params(template: &[Part], address: &str) -> Vec<Param> {
    // Every address of a template has as many segments, and only its path may hold a `/` after the origin's.
    let segments = address
        .rsplitn(template.len() + 1, '/')
        .take(template.len());
    let values: Vec<&str> = segments.collect();
    template
        .iter()
        .zip(values.into_iter().rev())
        .filter_map(|(p, v)| match p {
            Part::Literal(_) => None,
            Part::Param {
                name,
                before,
                behind,
                ..
            } => {
                let own = v
                    .strip_prefix(&**before)
                    .and_then(|v| v.strip_suffix(&**behind));
                let own =
                    own.expect("an address of the template holds the bytes around its unknown");
                Some(param(name, Location::Path, own))
            }
        })
        .collect()
}

fn example(text: &str) -> Example {
    Example {
        text: text.to_owned(),
        provenance: Provenance::Observed,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Place {
    Path,
    Query,
    Body,
}

impl Place {
    fn of(p: &Param) -> Place {
        if p.location == Location::Path {
            Place::Path
        } else {
            Place::Query
        }
    }
}

/// Where a value stands in a request: a param's name, or a body leaf's under the names that hold it.
type Slot = (Place, Vec<String>);

/// Each node of `c` with its place, the items of one array sharing one. None for a field that is not set.
fn places(c: &Composed) -> Vec<Option<Slot>> {
    let all = c.nodes.iter().zip(json_fields::ways(&c.nodes));
    let place = |(node, way)| (!json_fields::is_unset(node)).then_some((Place::Body, way));
    all.map(place).collect()
}

fn composed(b: &mut Option<Body>) -> Option<&mut Composed> {
    match b.as_mut().map(|b| &mut b.content) {
        Some(BodyContent::Composed(c)) => Some(c),
        _ => None,
    }
}

/// What makes two requests to one endpoint the same one: what they are for and the names they carry.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Shape {
    destination: Destination,
    redirected: bool,
    credentialed: bool,
    headers: BTreeSet<String>,
    slots: BTreeSet<Slot>,
}

/// An endpoint of the person's world: its row, and for each of the row's requests its shape and the values it was sent
/// with at each place, the last one last.
#[derive(Debug)]
pub struct Endpoint {
    pub row: ObservedRow,
    held: Vec<(Shape, BTreeMap<Slot, VecDeque<String>>)>,
    /// The documents that sent each of the row's requests, oldest first, by the session's numbers for the zone's records.
    documents: Vec<Vec<usize>>,
    /// Of an endpoint a split may divide or an undone one join: the last exchange of each address and request.
    kept: BTreeMap<(String, usize), Kept>,
}

/// Exchanges of one address and one request: the last of them, who sent them and how many there were.
#[derive(Clone, Debug)]
pub struct Kept {
    pub exchange: Exchange,
    pub documents: Vec<usize>,
    pub times: u64,
}

/// One request's `now` sent at their slots: at each slot, the values earlier requests sent there and this one does not,
/// the last one first. The items of an array share a slot, and none of them is an earlier value of another.
fn sent(
    values: &mut BTreeMap<Slot, VecDeque<String>>,
    now: Vec<(Slot, String)>,
) -> BTreeMap<Slot, Vec<String>> {
    let mut own: BTreeMap<Slot, Vec<String>> = BTreeMap::new();
    for (slot, value) in now {
        let at = own.entry(slot).or_default();
        if !at.contains(&value) {
            at.push(value);
        }
    }
    let mut before = BTreeMap::new();
    for (slot, own) in own {
        let held = values.entry(slot.clone()).or_default();
        held.retain(|x| !own.contains(x));
        let earlier = held.iter().rev().take(EARLIER_VALUES);
        before.insert(slot, earlier.cloned().collect());
        while held.len() > EARLIER_VALUES {
            held.pop_front();
        }
        held.extend(own);
    }
    before
}

/// What one exchange sent to one endpoint: the endpoint, the body as the structure the page sent, and of a batch the
/// requests of this endpoint's operation alone, with how many it held `beside` them.
#[derive(Clone, Debug)]
pub struct SentTo {
    pub key: GroupKey,
    pub body: Option<Body>,
    pub beside: usize,
}

/// What `x` sent to each endpoint under the reader's `splits`: one for each operation it states.
pub fn read(x: &Exchange, splits: &Splits) -> Vec<SentTo> {
    let mime = x
        .headers
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case("content-type"));
    let body = x.body.as_ref().filter(|b| !b.is_empty());
    let body = body.map(|b| sent_body::read(mime.map(|(_, v)| v.as_str()), b));
    let url =
        Url::parse(&x.url, None).expect("an exchange's URL is one the zone's parser serialized");
    let path = url.path();
    let file = kind_of(x) == RequestKind::Asset;
    let (template, mut values) = template::of(path.strip_prefix('/').unwrap_or(path), file);
    let mut key = GroupKey {
        origin: origin_serialization(&url),
        method: x.method.clone(),
        template,
        operation: None,
    };
    splits.apply(&mut key, &mut values);
    let structure = body.as_ref().and_then(|b| match &b.content {
        BodyContent::Composed(c) => Some(c),
        BodyContent::Sent(_) => None,
    });
    let pairs = url.query().into_iter().flat_map(|q| q.split('&'));
    let pairs: Vec<(&str, &str)> = pairs.filter_map(|p| p.split_once('=')).collect();
    let operations = operation::of(structure, &pairs);
    if operations.is_empty() {
        let beside = 0;
        return vec![SentTo { key, body, beside }];
    }
    let part = |s: Stated| {
        let mut own = body.clone();
        let mut beside = 0;
        if let Some(c) = composed(&mut own)
            && !s.items.is_empty()
        {
            (*c, beside) = operation::alone(c, &s.items);
        }
        SentTo {
            key: GroupKey {
                operation: Some(s.operation),
                ..key.clone()
            },
            body: own,
            beside,
        }
    };
    operations.into_iter().map(part).collect()
}

impl Endpoint {
    pub fn new(key: GroupKey, split: Vec<usize>) -> Endpoint {
        Endpoint {
            row: ObservedRow {
                key,
                group: None,
                split,
                kind: RequestKind::Asset,
                exchanges: 0,
                requests: Vec::new(),
            },
            held: Vec::new(),
            documents: Vec::new(),
            kept: BTreeMap::new(),
        }
    }

    /// Every exchange kept, the endpoint given up.
    pub fn into_kept(self) -> impl Iterator<Item = Kept> {
        self.kept.into_values()
    }

    /// The documents that sent the row's request `k`.
    pub fn documents(&self, k: usize) -> &[usize] {
        &self.documents[k]
    }

    pub fn all_documents(&self) -> impl Iterator<Item = usize> {
        self.documents.iter().flatten().copied()
    }

    /// Has the lists of its bodies read by their places that `known` has. Those of them that are now. What a field had before is not known where its
    /// list was read otherwise.
    pub fn lays(&mut self, known: &BTreeSet<Way>) -> BTreeSet<Way> {
        let mut all = BTreeSet::new();
        for (request, (shape, values)) in self.row.requests.iter_mut().zip(&mut self.held) {
            let Some(body) = composed(&mut request.body) else {
                continue;
            };
            if json_fields::lays(body, known) {
                shape.slots.retain(|of| of.0 != Place::Body);
                values.retain(|of, _| of.0 != Place::Body);
                let at = places(body);
                for (node, slot) in body.nodes.iter_mut().zip(at) {
                    let Some(slot) = slot else { continue };
                    if let NodeValue::Leaf(leaf) = &mut node.value {
                        leaf.others.clear();
                        let text = leaf.spans.iter().filter_map(|of| of.text.as_deref());
                        values
                            .entry(slot.clone())
                            .or_default()
                            .push_back(text.collect());
                    }
                    shape.slots.insert(slot);
                }
            }
            all.extend(json_fields::laid(&body.nodes));
        }
        all
    }

    /// Exchanges of this endpoint, whose last sent `body` with `beside` others; whether no earlier one had its shape.
    pub fn add(&mut self, new: &Kept, mut body: Option<Body>, beside: usize) -> bool {
        let x = new.exchange.clone();
        let kind = kind_of(&x);
        let (address, q) = match x.url.split_once('?') {
            Some((a, q)) => (a.to_owned(), Some(q)),
            None => (x.url.clone(), None),
        };
        let mut params = path_params(&self.row.key.template, &address);
        params.extend(query(q));
        let at = composed(&mut body).map(|c| places(c)).unwrap_or_default();
        let named = |p: &Param| (Place::of(p), vec![p.name.clone()]);
        let shape = Shape {
            destination: x.destination,
            redirected: x.redirected,
            credentialed: x.credentialed,
            headers: x
                .headers
                .iter()
                .map(|(n, _)| n.to_ascii_lowercase())
                .collect(),
            slots: params
                .iter()
                .map(named)
                .chain(at.iter().flatten().cloned())
                .collect(),
        };
        let known = self.held.iter().position(|(s, _)| *s == shape);
        let k = known.unwrap_or_else(|| {
            self.held.push((shape, BTreeMap::new()));
            self.documents.push(Vec::new());
            self.held.len() - 1
        });
        let sent_by = |seen: &mut Vec<usize>| {
            for d in &new.documents {
                if !seen.contains(d) {
                    seen.push(*d);
                }
            }
        };
        sent_by(&mut self.documents[k]);
        let guessed = |p: &Part| match p {
            Part::Param { basis, .. } => *basis == Basis::Likely,
            Part::Literal(s) => template::identifier(s, false).is_some(),
        };
        if self.row.key.template.iter().any(guessed) {
            let kept = self.kept.entry((address.clone(), k)).or_insert(Kept {
                times: 0,
                documents: Vec::new(),
                exchange: x.clone(),
            });
            kept.times += new.times;
            kept.exchange = x.clone();
            sent_by(&mut kept.documents);
        }
        let values = &mut self.held[k].1;
        let mut now: Vec<(Slot, String)> = params
            .iter()
            .map(|p| (named(p), p.examples[0].text.clone()))
            .collect();
        if let Some(c) = composed(&mut body) {
            for (n, slot) in c.nodes.iter().zip(&at) {
                if let (NodeValue::Leaf(leaf), Some(slot)) = (&n.value, slot) {
                    let text = leaf.spans.iter().map(|of| of.text.as_deref());
                    let text: Option<String> = text.collect();
                    now.push((slot.clone(), text.expect("a sent leaf states its text")));
                }
            }
        }
        let before = sent(values, now);
        for p in &mut params {
            let earlier = before[&named(p)].iter();
            p.examples.extend(earlier.map(|v| example(v)));
        }
        if let Some(c) = composed(&mut body) {
            for (n, slot) in c.nodes.iter_mut().zip(&at) {
                if let (NodeValue::Leaf(leaf), Some(slot)) = (&mut n.value, slot) {
                    leaf.others.clone_from(&before[slot]);
                }
            }
        }
        let was = known.map_or(0, |k| self.row.requests[k].exchanges);
        let request = ObservedRequest {
            kind,
            exchanges: was + new.times,
            destination: x.destination.name().to_owned(),
            redirected: x.redirected,
            requester: x.requester,
            address,
            params,
            headers: x.headers,
            body,
            beside,
            credentialed: x.credentialed,
            cookies: x.cookies,
            outcome: x.outcome,
        };
        match known {
            Some(k) => self.row.requests[k] = request,
            None => self.row.requests.push(request),
        }
        self.row.exchanges += new.times;
        self.row.kind = self
            .row
            .requests
            .iter()
            .map(|r| r.kind)
            .min()
            .expect("an endpoint holds the request just added");
        known.is_none()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use apiclient_view::body::Encoding;
    use apiclient_view::endpoint::{Answerer, template_text};

    /// `x` added to `e`, one of the endpoints it was sent to.
    fn add(e: &mut Endpoint, x: Exchange, document: Option<usize>) -> bool {
        let mut parts = read(&x, &Splits::default()).into_iter();
        let part = parts.find(|p| p.key == e.row.key);
        let part = part.expect("an exchange of this endpoint");
        let new = Kept {
            exchange: x,
            documents: document.into_iter().collect(),
            times: 1,
        };
        e.add(&new, part.body, part.beside)
    }

    /// The one endpoint `x` was sent to.
    pub fn key_of(x: &Exchange) -> GroupKey {
        let mut parts = read(x, &Splits::default());
        assert_eq!(parts.len(), 1);
        parts.remove(0).key
    }

    pub fn exchange(method: &str, url: &str, destination: Destination, mime: &str) -> Exchange {
        Exchange {
            method: method.to_owned(),
            url: url.to_owned(),
            destination,
            is_prefetch: false,
            redirected: false,
            requester: Some((
                "https://www.a.test/".to_owned(),
                "https://www.a.test".to_owned(),
            )),
            headers: Vec::new(),
            body: None,
            credentialed: false,
            cookies: Vec::new(),
            outcome: Outcome::Answered {
                status: 200,
                by: Answerer::Server,
                mime: mime.to_owned(),
            },
        }
    }

    fn gql(body: &str) -> Exchange {
        Exchange {
            headers: vec![(
                "Content-Type".to_owned(),
                "text/plain;charset=UTF-8".to_owned(),
            )],
            body: Some(body.as_bytes().to_vec()),
            ..exchange(
                "POST",
                "https://gql.a.test/gql",
                Destination::None,
                "application/json",
            )
        }
    }

    /// A poll adds no request: it moves the count, and its earlier values stand beside the last one's.
    #[test]
    fn a_poll_is_one_request() {
        let mut e = Endpoint::new(key_of(&gql("[]")), vec![]);
        for k in 0..100 {
            let new = add(
                &mut e,
                gql(&format!(r#"[{{"at":{k}}},{{"at":{k}}}]"#)),
                Some(k % 2),
            );
            assert_eq!(new, k == 0);
        }
        assert!(add(&mut e, gql(r#"[{"other":1}]"#), None));
        assert_eq!((e.documents(0), e.documents(1)), (&[0, 1][..], &[][..]));
        assert_eq!((e.row.exchanges, e.row.requests.len()), (101, 2));
        let r = &e.row.requests[0];
        assert_eq!((r.kind, r.exchanges), (RequestKind::Call, 100));
        let Some(BodyContent::Composed(c)) = r.body.as_ref().map(|b| &b.content) else {
            panic!("a JSON body")
        };
        assert_eq!(c.encoding, Encoding::Json);
        let NodeValue::Leaf(leaf) = &c.nodes[2].value else {
            panic!("{c:?}")
        };
        assert_eq!(leaf.spans[0].text.as_deref(), Some("99"));
        assert_eq!(
            leaf.others,
            ["98", "97", "96", "95", "94", "93", "92", "91"]
        );
    }

    /// A batch is several requests sent together: each endpoint has its own alone, and none is an earlier value of another.
    #[test]
    fn a_batch_is_each_operation_alone() {
        let batch = |a: u32, b: u32| {
            gql(&format!(
                r#"[{{"operationName":"A","v":{a}}},{{"operationName":"B","v":{b}}},{{"operationName":"A","v":{b}}}]"#
            ))
        };
        let parts = read(&batch(1, 2), &Splits::default());
        assert_eq!(parts.len(), 2);
        assert_eq!((parts[0].beside, parts[1].beside), (1, 2));
        let mut e = Endpoint::new(parts[0].key.clone(), vec![]);
        assert!(add(&mut e, batch(1, 2), None));
        assert!(!add(&mut e, batch(3, 4), None));
        let r = &e.row.requests[0];
        let Some(BodyContent::Composed(c)) = r.body.as_ref().map(|b| &b.content) else {
            panic!("a JSON body")
        };
        assert_eq!(c.nodes[0].value, NodeValue::Array(2));
        let leaves: Vec<(&str, &[String])> = c
            .nodes
            .iter()
            .filter_map(|n| match &n.value {
                NodeValue::Leaf(l) => Some((l.spans[0].text.as_deref()?, &l.others[..])),
                _ => None,
            })
            .collect();
        let earlier = ["2".to_owned(), "1".to_owned()];
        assert_eq!(
            leaves,
            [("A", &[][..]), ("3", &earlier), ("A", &[]), ("4", &earlier)]
        );
    }

    /// Two addresses that differ in an identifier are one endpoint, whose param holds both.
    #[test]
    fn an_identifier_groups_two_addresses() {
        let at = |id: u32| {
            exchange(
                "GET",
                &format!("https://a.test/users/{id}/posts?n=1"),
                Destination::None,
                "",
            )
        };
        let mut e = Endpoint::new(key_of(&at(7)), vec![]);
        assert!(add(&mut e, at(7), None));
        assert!(!add(&mut e, at(8), None));
        let p = &e.row.requests[0].params[0];
        let values: Vec<&str> = p.examples.iter().map(|e| e.text.as_str()).collect();
        assert_eq!((p.name.as_str(), p.location), ("users id", Location::Path));
        assert_eq!(values, ["8", "7"]);
    }

    #[test]
    fn a_query_keeps_its_spelling() {
        let at = |q: &str| {
            exchange(
                "GET",
                &format!("https://a.test/s/?{q}"),
                Destination::None,
                "text/html",
            )
        };
        let mut e = Endpoint::new(key_of(&at("")), vec![]);
        add(&mut e, at("q=a%20b&q=c&flag"), None);
        assert!(!add(&mut e, at("q=d&flag&q=c"), None));
        let r = &e.row.requests[0];
        assert_eq!(r.address, "https://a.test/s/");
        let texts = |k: usize| -> Vec<&str> {
            r.params[k]
                .examples
                .iter()
                .map(|e| e.text.as_str())
                .collect()
        };
        assert_eq!(r.params.len(), 3);
        assert_eq!(texts(0), ["d", "a%20b"], "`q=c` is this request's too");
        let template = template_text(&e.row.key.template);
        assert_eq!(template, "/s/");
    }

    /// What a request is follows from who asks for it, never from its address or its reply's type.
    #[test]
    fn a_kind_is_a_fact_of_the_exchange() {
        let k = |d: Destination, mime: &str| {
            kind_of(&exchange("GET", "https://a.test/api.js", d, mime))
        };
        assert_eq!(k(Destination::None, "application/json"), RequestKind::Call);
        assert_eq!(k(Destination::None, ""), RequestKind::Call);
        assert_eq!(k(Destination::None, "text/javascript"), RequestKind::Call);
        assert_eq!(k(Destination::None, "image/svg+xml"), RequestKind::Call);
        assert_eq!(
            k(Destination::Script, "application/json"),
            RequestKind::Asset
        );
        assert_eq!(k(Destination::IFrame, "text/html"), RequestKind::Page);
        let mut post = exchange(
            "POST",
            "https://a.test/login",
            Destination::Document,
            "text/html",
        );
        post.body = Some(b"a=b".to_vec());
        assert_eq!(kind_of(&post), RequestKind::Call);
        post.outcome = Outcome::NetworkError("refused".to_owned());
        assert_eq!(kind_of(&post), RequestKind::Call);
    }
}
