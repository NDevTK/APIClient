//! The solver panel's rows and the feed that carries them: what the record store states about the product, as
//! computed facts and never a rank. A panel filters and sorts by the columns; the four record classes are the
//! only grouping. A row is keyed by what it is, and the feed numbers every change, so a panel re-composes only the
//! rows that changed since its last revision.

use std::collections::{BTreeMap, HashMap};

use crate::asked::Trail;
use crate::attack::Step;
use crate::body::Composed;
use crate::endpoint::{GroupKey, GroupRow, ObservedRow, Operation, RequestKind};
use crate::identity::Identity;
use crate::unknown::{Span, Stands, Unknown};

/// How the engine came to know a value.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Provenance {
    Observed,
    Derived,
    Forced,
}

/// The four classes of a record (docs/spec/tool-output.md).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum RecordClass {
    PlainApi,
    /// An API record that the page does not ask for by itself and that an attacker has it ask for. It is no finding.
    ReachableApi,
    /// A request that brings the attacker's own server what only the page has.
    RequestFinding,
    /// An attacker source reaching a DOM or script sink, proven by firing.
    SinkFinding,
}

/// The attacker's sources that the pieces of a request hold, each by its name.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AttackerRoots {
    pub address: Vec<String>,
    /// By header name.
    pub headers: Vec<(String, Vec<String>)>,
    pub body: Vec<String>,
}

/// Whether authority rides in the address (the egress signal, zone/egress_url.rs): a marker found is a fact,
/// and an address with none found, or one not concrete, is unknown.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum UrlAuthority {
    Found(String),
    Unknown,
}

/// The weakest constraint a record's sightings needed of one attacker source,
/// ordered weakest first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum InputClass {
    /// Any value.
    Any,
    /// A type alone.
    Type,
    /// A string or value domain: a substring, regexp, exclusion, bound or call predicate.
    Domain,
    /// One exact value.
    Exact,
}

/// One attacker source that a record depends on, by its name, and its class.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SourceInput {
    pub source: String,
    pub class: InputClass,
}

/// A part of a document's request in which an attack's differs from the one that fetched the document.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum RequestPart {
    Path,
    Query,
    /// Another site's page has the browser make it, so it has no cookies of SameSite=Strict, and says so.
    Site,
}

/// An example value, at the provenance of the record it is on (a record's values share its grade).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Example {
    pub text: String,
    pub provenance: Provenance,
}

/// One end of an interval a param's ordering gates proved, spelled as the page's literal.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Bound {
    pub value: String,
    pub inclusive: bool,
}

/// A method-call gate over a param (`path.startsWith("/api")`) and the arm the run took.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Predicate {
    pub method: String,
    pub arguments: Vec<String>,
    pub holds: bool,
}

/// A `==` that held over a param: the operand's ToString and its type.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LooseEq {
    pub value: String,
    pub kind: String,
}

/// What the page's own checks proved of a value on every observed path, and what the form control it was entered in asks
/// of it (HTML §4.10.5.3 Common input element attributes). An empty or absent member states no claim of its kind.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Domain {
    pub excludes: Vec<String>,
    pub minimum: Option<Bound>,
    pub maximum: Option<Bound>,
    pub predicates: Vec<Predicate>,
    pub loosely_equals: Vec<LooseEq>,
    pub input_type: Option<String>,
    pub pattern: Option<String>,
    pub min_length: Option<u64>,
    pub max_length: Option<u64>,
    pub required: bool,
    /// What its control offers, each a value and its label, and whether a person can give it another too.
    pub options: Vec<(String, String)>,
    pub is_free: bool,
}

/// Where in an address a param stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Location {
    Path,
    Query,
}

/// One param of a request's address.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Param {
    pub name: String,
    pub location: Location,
    /// What its value was read from, or None where the page's code wrote it.
    pub unknown: Option<Unknown>,
    pub examples: Vec<Example>,
    /// What may stand there, where the one example is empty since no path had a value.
    pub stands: Option<Stands>,
    /// The page leaves it out where there is none for it: so may the person.
    pub is_optional: bool,
    pub domain: Domain,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum BodyContent {
    /// The bytes the request sends, in a format whose structure is not read.
    Sent(Vec<u8>),
    Composed(Composed),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Body {
    pub mime: Option<String>,
    pub content: BodyContent,
}

/// A request the engine learned. A field the engine states no value for is None, which a panel shows as unknown.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ApiRow {
    pub partition: String,
    pub identity: Identity,
    pub kind: RequestKind,
    pub method: Span,
    /// The address up to its query.
    pub address: Vec<Span>,
    /// The URL the first span reads as against its document's base; None where the address begins with an unknown or
    /// the page's bytes there are no URL.
    pub resolved: Option<String>,
    /// The operations the request states.
    pub operations: Vec<Operation>,
    /// Whether they are the ones its body's example states, where the page's own bytes determine none.
    pub operations_by_example: bool,
    pub provenance: Provenance,
    /// The requests, by method and address, that its path was given a reply to which no server sent, the last first.
    pub made_up: Vec<String>,
    /// The function of the page whose call its path began with, where nothing in the page was seen to call it.
    pub uncalled: Option<String>,
    /// The renderer said more of it than is read: the rest is not here.
    pub is_cut: bool,
    /// Those of its values that no source has a part in and that the page's code names, as a constant. Any other was put together on the path.
    pub written: Vec<String>,
    /// How many of the texts that its path read were not the visit's, and how many answers the path was told that no text of it has.
    pub strays: u32,
    /// What its path was asked on its way.
    pub asked: Trail,
    /// The path that said it last, where a page of this session did.
    pub made: Option<MadeBy>,
    /// The requests whose replies it has values of, by the names of those sources (`Read::source`): a person who wants new ones sends these first.
    pub replies: Vec<(String, RequestOf)>,
    pub door: String,
    /// The page asks for it by itself, as it is opened.
    pub is_default: bool,
    /// The page asks for it as the person does something there, whatever address opened it.
    pub is_persons: bool,
    /// An attacker has the page ask for it, or for a form of it, that the page does not ask for by itself: the zone's word, over all records of its
    /// endpoint.
    pub is_reachable: bool,
    /// Which parts of it an attacker's input decides, where some are.
    pub attacker: Option<AttackerRoots>,
    /// Each Fetch credentials mode a sighting's producer stated; None for one whose producer stated none.
    pub credentials: Vec<Option<String>>,
    /// Each outcome of Fetch §4.1 Main fetch's same-origin test some sighting's address read: `same-origin`,
    /// `cross-origin` or `unknown`.
    pub destinations: Vec<String>,
    pub url_authority: UrlAuthority,
    /// Whether the method is safe (RFC 9110 §9.2.1 Safe Methods), so that its request asks for no change.
    pub safe_method: bool,
    /// The minimal input class per attacker source, sorted by source bytewise; None where no flow composed a
    /// sighting, empty where some path reached the record depending on no attacker source.
    pub input_class: Option<Vec<SourceInput>>,
    /// Those of the query.
    pub params: Vec<Param>,
    pub headers: Vec<Header>,
    pub body: Option<Body>,
    /// What the person's page itself sent to this address.
    pub sent_here: SentHere,
    /// How many times the runs asked for it, as of the row's last statement: at least so many.
    pub sightings: u64,
    /// A run where an attacker had the page ask for it, and chose what they can of it.
    pub attacked: Option<Attacked>,
}

/// A request that the page asked for where an attacker did this and each other step was the page's own. It was held back.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Attacked {
    /// What the attacker put where the page's own address has another text or none, by the names of the sources, a message as its JSON text.
    pub through: Vec<(String, String)>,
    pub steps: Vec<Step>,
    pub method: String,
    pub url: String,
    /// Its body where that is a text, and how many bytes it has.
    pub body: Option<String>,
    pub length: u64,
    pub cookies: Cookies,
    pub reached: Reached,
}

/// Which of the person's cookies a request of the page carries where the page is the document of its window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cookies {
    None,
    /// All that the server has set, those of SameSite=Strict too: it is the page's site that asks.
    All,
    /// RFC 6265bis §5.2 "Same-site" and "cross-site" Requests: those of SameSite=None, where the browser sends them to another site at all.
    OtherSite,
}

/// What a page of another site can have a document in, and still post to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Reached {
    /// HTML §7.1.3 Cross-origin opener policies: whether who opened it keeps a hold on its window.
    pub in_window: bool,
    /// Whether neither `frame-ancestors` nor `X-Frame-Options` keeps it out of a frame.
    pub in_frame: bool,
}

/// A request of the same page: its number there, and what it is known as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RequestOf {
    pub record: u32,
    pub row: Identity,
}

/// Where a request can be made again: a page, a document of its solver, and the number of the record there. It names nothing to anybody else.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MadeBy {
    pub page: u64,
    pub document: u32,
    pub record: u32,
}

impl ApiRow {
    pub fn class(&self) -> RecordClass {
        match self.is_reachable {
            true => RecordClass::ReachableApi,
            false => RecordClass::PlainApi,
        }
    }

    /// The run that shows how an attacker reaches it, where it is reachable.
    pub fn reached(&self) -> Option<&Attacked> {
        self.attacked.as_ref().filter(|_| self.is_reachable)
    }

    /// Whether an attacker reaches it only once the person did something on the page, as the run showed it.
    pub fn needs_person(&self) -> bool {
        let mut steps = self.attacked.iter().flat_map(|run| &run.steps);
        steps.any(|step| matches!(step, Step::Act(_)))
    }

    /// What its path rests on that is not the visit's, the less the nearer: a call that nobody made, replies that no server sent, and other
    /// texts and answers. Of two that come to one request the nearer has the examples.
    pub fn rests_on(&self) -> (bool, usize, u32) {
        (self.uncalled.is_some(), self.made_up.len(), self.strays)
    }
}

/// A header of a recorded request, its value's unknowns apart from the page's bytes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Header {
    pub name: String,
    pub value: Vec<Span>,
}

/// What the person's page itself sent to one address: each header by the last value it was sent with, and the method where
/// it used one alone. It is a reader's help where a record knows no value, and no part of the record.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct SentHere {
    pub method: Option<String>,
    pub headers: Vec<(String, String)>,
}

/// The request of the page that goes to the attacker's server.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LeftRequest {
    pub method: String,
    pub url: String,
    /// Fetch §2.2.5 Requests' credentials mode.
    pub credentials: &'static str,
}

/// An attack that ran its program on the page: a SinkFinding, or a RequestFinding, whose sink is a request that an attacker's source sends
/// to an origin it chooses.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FindingRow {
    pub partition: String,
    pub identity: Identity,
    pub class: RecordClass,
    pub sink: String,
    /// The names of the sources that the PoC is delivered through.
    pub sources: Vec<String>,
    /// The payload that fired.
    pub poc: String,
    /// The request that left, exactly for a RequestFinding.
    pub request: Option<LeftRequest>,
    /// The minimal input class per attacker source, sorted by source bytewise.
    pub input_class: Vec<SourceInput>,
    /// What differs between the request for the address the attack opens and the one that fetched this page: that the server answers it
    /// with this page is claimed and was not observed.
    /// Empty where the attack opens what this visit fetched.
    pub not_asked: Vec<RequestPart>,
    /// Whether a sandbox gives the document where it ran an origin that is no one else's, so that it has nothing of the site's.
    pub is_apart: bool,
    /// Whether one keeps that document from showing a dialog, so that nobody sees the one that the payload opens.
    pub is_silent: bool,
    /// Whether an address that the attack opens is of another origin than the page: only the renderer says that the page is reached by it.
    pub is_elsewhere: bool,
    pub attack: Vec<Step>,
}

/// A request solving worlds asked that the zone's egress decision refused (Egress), once per identity (its act
/// and the refusing signal value): recorded with what the zone computed about it and not sent, shown in its own
/// panel and never merged into the observed rows, which are the person's page's own traffic.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RefusedRow {
    /// The zone's order of its first refusal, which keys the row.
    pub seq: u64,
    pub method: String,
    pub url: String,
    /// The origin the request reaches, in the URL serializer's ASCII form (an IDN as punycode).
    pub origin: String,
    /// The refusing signal and its value, as the egress registry names them.
    pub signal: String,
    pub value: String,
    /// How many times solving worlds asked it.
    pub sightings: u64,
    /// Each distinct way it was judged, as the first sighting judged that way stated it.
    pub witnesses: Vec<RefusedWitness>,
}

/// One distinct judgement of a refused request.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RefusedWitness {
    /// The zone's number of the fetch it was an exchange of.
    pub fetch: u64,
    /// `preflight` or `actual`.
    pub leg: String,
    /// Whether a redirect's hop was refused.
    pub redirect: bool,
    pub destination: String,
    /// The requesting document's URL and origin; None for a request no document made.
    pub requester: Option<(String, String)>,
    /// The signal vector it was judged on, as `signal=value` words in the registry's order.
    pub signals: String,
}

/// What a page came to that is not built, in the renderer's words.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Construct {
    pub message: String,
}

/// The `GapRow::partition` of what this browser could not do, whatever the page.
pub const BROWSER: &str = "this browser";

/// A gap that a page of a partition came to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GapRow {
    pub partition: String,
    pub construct: Construct,
    /// How many pages of it did.
    pub reached: u64,
    /// Whether one of them did on the path that a visit takes: it is what a person would meet, and no arm that may have no input.
    pub on_visit: bool,
}

/// What a row is, which keys it in the feed.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RowKey {
    /// A gap, by its partition and construct.
    Gap(String, Construct),
    /// A record, by its partition and emission identity.
    Record(String, Identity),
    /// An endpoint's records.
    Group(GroupKey),
    /// What the person's page sent to an endpoint, by the endpoint.
    Observed(GroupKey),
    /// A refused request, by the zone's order.
    Refused(u64),
}

/// A row of a panel.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Row {
    Gap(GapRow),
    Api(Box<ApiRow>),
    Finding(Box<FindingRow>),
    Group(Box<GroupRow>),
    Observed(Box<ObservedRow>),
    Refused(Box<RefusedRow>),
}

impl Row {
    pub fn key(&self) -> RowKey {
        match self {
            Row::Gap(g) => RowKey::Gap(g.partition.clone(), g.construct.clone()),
            Row::Api(a) => RowKey::Record(a.partition.clone(), a.identity),
            Row::Finding(f) => RowKey::Record(f.partition.clone(), f.identity),
            Row::Group(g) => RowKey::Group(g.key.clone()),
            Row::Observed(o) => RowKey::Observed(o.key.clone()),
            Row::Refused(r) => RowKey::Refused(r.seq),
        }
    }
}

/// One change since a revision: a row added or replaced, or a key whose row is gone.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Change {
    Upsert(Row),
    Removed(RowKey),
}

/// The rows and their change order. Each change takes the next revision and moves its key to the end of the
/// order, so `changes_since` costs the changes after a revision, never the rows' count, and a removed key keeps
/// its place until it is upserted again, so a reader behind the removal is told of it.
#[derive(Default, Debug)]
pub struct Feed {
    revision: u64,
    order: BTreeMap<u64, RowKey>,
    rows: HashMap<RowKey, (u64, Option<Row>)>,
}

impl Feed {
    /// The revision of the last change, 0 before any.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn change(&mut self, key: RowKey, row: Option<Row>) {
        self.revision += 1;
        if let Some((at, _)) = self.rows.get(&key) {
            let moved = self.order.remove(at);
            debug_assert_eq!(
                moved.as_ref(),
                Some(&key),
                "a row's revision indexes its key"
            );
        }
        self.order.insert(self.revision, key.clone());
        self.rows.insert(key, (self.revision, row));
    }

    /// `row` added, or the row of its key replaced; an upsert of an equal row is no change.
    pub fn upsert(&mut self, row: Row) {
        let key = row.key();
        if matches!(self.rows.get(&key), Some((_, Some(r))) if *r == row) {
            return;
        }
        self.change(key, Some(row));
    }

    pub fn keys(&self) -> impl Iterator<Item = &RowKey> {
        let there = self.rows.iter().filter(|(_, (_, row))| row.is_some());
        there.map(|(key, _)| key)
    }

    /// The row of `key`, which has one, changed where it stands.
    pub fn edit(&mut self, key: &RowKey, change: impl FnOnce(&mut Row)) {
        let Some((at, Some(row))) = self.rows.get_mut(key) else {
            debug_assert!(false, "a row that is not in the feed was edited");
            return;
        };
        change(row);
        self.revision += 1;
        let moved = self
            .order
            .remove(at)
            .expect("a row's revision indexes its key");
        self.order.insert(self.revision, moved);
        *at = self.revision;
    }

    /// The row of `key` gone; a key with no row is no change.
    pub fn remove(&mut self, key: &RowKey) {
        if matches!(self.rows.get(key), Some((_, Some(_)))) {
            self.change(key.clone(), None);
        }
    }

    /// Every change after `revision`, oldest first, one per key at its latest state.
    pub fn changes_since(&self, revision: u64) -> Vec<Change> {
        self.order
            .range(revision + 1..)
            .map(|(_, key)| match &self.rows[key].1 {
                Some(row) => Change::Upsert(row.clone()),
                None => Change::Removed(key.clone()),
            })
            .collect()
    }

    /// The row of `key` now, if it has one.
    pub fn get(&self, key: &RowKey) -> Option<&Row> {
        self.rows.get(key).and_then(|(_, r)| r.as_ref())
    }

    /// The rows now, which every change since revision 0 folds to.
    pub fn rows(&self) -> impl Iterator<Item = &Row> {
        self.rows.values().filter_map(|(_, r)| r.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gap(message: &str, reached: u64) -> Row {
        Row::Gap(GapRow {
            partition: "https://a.test".to_owned(),
            construct: Construct {
                message: message.to_owned(),
            },
            reached,
            on_visit: false,
        })
    }

    /// A reader at a revision is told each changed key once, at its latest state; an equal upsert is no
    /// change; a removal reaches a reader behind it; the rows fold the whole feed.
    #[test]
    fn changes_since_a_revision() {
        let mut f = Feed::default();
        f.upsert(gap("a", 1));
        f.upsert(gap("b", 1));
        let seen = f.revision();
        assert_eq!(seen, 2);
        f.upsert(gap("a", 1));
        assert_eq!(f.revision(), 2, "an equal row is no change");
        assert!(f.changes_since(seen).is_empty());
        f.upsert(gap("a", 2));
        f.upsert(gap("a", 3));
        f.remove(&gap("b", 1).key());
        f.remove(&gap("c", 1).key());
        assert_eq!(
            f.changes_since(seen),
            vec![
                Change::Upsert(gap("a", 3)),
                Change::Removed(gap("b", 1).key())
            ]
        );
        assert_eq!(f.changes_since(0).len(), 2);
        assert_eq!(f.rows().collect::<Vec<_>>(), vec![&gap("a", 3)]);
    }
}
