//! The solver panel's rows and the feed that carries them: what the record store states about the product, as
//! computed facts and never a rank. A panel filters and sorts by the columns; the four record classes are the
//! only grouping. A row is keyed by what it is, and the feed numbers every change, so a panel re-composes only the
//! rows that changed since its last revision.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use crate::assumptions::Assumptions;
use crate::body::{Composed, Span};
use crate::endpoint::{GroupKey, GroupRow, ObservedRow, Operation, RequestKind};
use crate::identity::Identity;

/// How the engine came to know a value (solver/engine.h's engine_provenance_token).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Provenance {
    Observed,
    Derived,
    Forced,
}

impl Provenance {
    pub fn of_token(t: &str) -> Option<Provenance> {
        match t {
            "observed" => Some(Provenance::Observed),
            "derived" => Some(Provenance::Derived),
            "forced" => Some(Provenance::Forced),
            _ => None,
        }
    }
}

/// Which source a value's bytes entered through, a fact independent of its provenance: a location.hash value
/// is observed and attacker-rooted, a forced one may be either.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Root {
    /// A literal: no source.
    Literal,
    /// An attacker source, by its name (`location.hash`, `window.name`, a postMessage route).
    Attacker(String),
    /// A source no attacker sets (a server's bytes, app state), by its name.
    Other(String),
    /// An unknown whose bytes entered through no source this engine minted (a drive's own argument).
    Unsourced,
}

/// One span of a displayed value.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Segment {
    pub text: String,
    pub provenance: Provenance,
    pub root: Root,
}

/// The colour a segment is drawn in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shade {
    Observed,
    Derived,
    Forced,
    AttackerRooted,
}

/// The one colouring every column uses: an attacker root is what a reader must see first, so it wins over how
/// the value was learned.
pub fn colour(s: &Segment) -> Shade {
    match (&s.root, s.provenance) {
        (Root::Attacker(_), _) => Shade::AttackerRooted,
        (_, Provenance::Observed) => Shade::Observed,
        (_, Provenance::Derived) => Shade::Derived,
        (_, Provenance::Forced) => Shade::Forced,
    }
}

/// CLAUDE.md's four record classes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum RecordClass {
    /// A request no attacker source roots, or one that can change or reach nothing.
    PlainApi,
    /// A request whose address, a header or its body an attacker source roots.
    SecurityApi,
    /// A request whose origin an attacker source chooses, as Fetch's same-origin test decides it.
    RequestFinding,
    /// An attacker source reaching a DOM or script sink, proven by firing.
    SinkFinding,
}

/// Which sources an address's bytes entered through (endpoint.h's `addressRoot`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AddressRoot {
    /// The run held no concolic address: its class is `concrete`.
    Concrete,
    /// A concolic address whose bytes entered through nothing the engine minted as a source.
    Unrooted,
    /// The sources, as solver/concolic.h's `concolic_root_c` spells them, possibly a set.
    Sources(String),
}

/// What an attacker source roots on a security-relevant record: each piece's first marking sighting's root.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AttackerRoots {
    pub address: Option<String>,
    /// By header name.
    pub headers: Vec<(String, String)>,
    /// Every distinct root the body's pieces carry.
    pub body: Vec<String>,
    /// Whether every marking sighting's path needed a victim act.
    pub victim_act: bool,
}

/// Whether authority rides in the address (the egress signal, zone/egress_url.rs): a marker found is a fact,
/// and an address with none found, or one not concrete, is unknown.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum UrlAuthority {
    Found(String),
    Unknown,
}

/// One sighting's delivery: whether a victim act stands on its path, and its declared sources as the
/// engine's JSON text (endpoint.h's `attackerNeeds` and `attackerPart`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Delivery {
    pub victim_act: bool,
    pub sources: String,
}

/// What the attacker needs to deliver to a security-relevant record.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Needs {
    /// Whether some marking sighting was rooted in address components alone.
    pub common: bool,
    pub deliveries: Vec<Delivery>,
}

/// An attacker's part in a request (endpoint.h's `attackerPart`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PartKind {
    /// A piece of the request is the attacker's (`ApiRow::attacker`).
    Shaped,
    /// The request is sent only where an attacker brings something about: `triggers`.
    Triggered,
    /// Sent only for a message or a value of the attacker's, which no run handed only that has shown it can bring.
    Unproven,
    /// The open page sends it, by itself or after a person's act.
    Opened,
    /// No sighting is on a path an attacker reaches.
    None,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AttackerPart {
    pub part: PartKind,
    /// Whether the open page sends it only after a person's act; None where it does not send it by being open.
    pub victim_act: Option<bool>,
    /// What each kind of sighting needed of an attacker, empty where some sighting needed nothing.
    pub triggers: Vec<Delivery>,
}

/// The weakest constraint a record's sightings needed of one attacker source (concolic.h's ConcolicInputClass),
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

impl InputClass {
    pub fn from_token(t: &str) -> Option<InputClass> {
        match t {
            "any" => Some(InputClass::Any),
            "type" => Some(InputClass::Type),
            "domain" => Some(InputClass::Domain),
            "exact" => Some(InputClass::Exact),
            _ => None,
        }
    }
}

/// One attacker source a record depends on, by the declared source name its spans' roots spell, and its class.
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
    /// A header the server was seen to answer by.
    Header(HeaderDiffers),
}

/// A request header as the document's load `sent` it and as the attacker's page's has it when it is `opened`; None for one
/// not sent. `Cookie`'s value is the cookies' names.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct HeaderDiffers {
    pub name: String,
    pub sent: Option<String>,
    pub opened: Option<String>,
}

/// One priced decision a sighting's path rested on (solver/flow.h's flow_priced_each): `absent-arm`
/// or `environment-arm`, and the source or root it names.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Assumption {
    pub kind: String,
    pub name: String,
}

/// One thing a fire rested on that no attacker's page does (solver/attack.h's attack_missing): an Assumption, or a
/// `state`, `caller`, `address` or `input-arm`. `by` is who else could put a `state` in place, `sibling-subdomain`
/// or `plain-http`, or `page:` and the address of a page of the origin whose code stores an attacker's input there; empty
/// where nobody is known to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Missing {
    pub of: Assumption,
    pub by: Vec<String>,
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
    /// A select's options, each its value and its label.
    pub options: Vec<(String, String)>,
}

/// One param of a request's address (endpoint.h's param keys).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Param {
    pub name: String,
    /// `path` or `query`.
    pub location: String,
    /// `unknown` or `concrete`.
    pub value_class: String,
    pub examples: Vec<Example>,
    pub domain: Domain,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum BodyContent {
    /// The bytes the request sends, in base64, in a format the engine reads no structure of.
    Sent(String),
    Composed(Composed),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Body {
    pub mime: Option<String>,
    pub content: BodyContent,
}

/// What firing a witness established (solver/witness_verify.h).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verification {
    NoCandidate,
    Candidate,
    Verified,
}

/// One assumption a witness's flow made at the act.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Assumed {
    /// A source the path's `===` determined: the value's ToString and its type.
    Pin {
        source: String,
        value: String,
        kind: String,
    },
    /// A branch arm over an input another party sets or a drive minted, as the condition's shape and its
    /// ToBoolean, and what it is over.
    Branch {
        decision: String,
        taken: bool,
        over: Vec<Over>,
    },
    /// A native operation over such an input settling on another completion than its machine's real one.
    Outcome {
        decision: String,
        completion: i64,
        over: Vec<Over>,
    },
}

impl Assumed {
    /// The key a record's list is in the order of: pins, branches, then completions, each by its text.
    pub fn order(&self) -> (u8, &str, &str, &str, i64, &[Over]) {
        match self {
            Assumed::Pin {
                source,
                value,
                kind,
            } => (0, source, value, kind, 0, &[]),
            Assumed::Branch {
                decision,
                taken,
                over,
            } => (1, decision, "", "", i64::from(*taken), over),
            Assumed::Outcome {
                decision,
                completion,
                over,
            } => (2, decision, "", "", *completion, over),
        }
    }
}

/// What an assumed decision is over (concolic.h's CONCOLIC_DECISION_OVER), in that order: a decision lists each
/// population its subject's root holds a member of.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Over {
    /// Application state the observed world lacks.
    State,
    /// An attacker source.
    Attacker,
    /// A hole a drive of code the page never called minted: its argument, receiver or closure binding.
    Driven,
}

impl Over {
    pub fn from_token(t: &str) -> Option<Over> {
        match t {
            "state" => Some(Over::State),
            "attacker" => Some(Over::Attacker),
            "driven" => Some(Over::Driven),
            _ => None,
        }
    }
}

/// A verified witness's proof, as a fire-verified PoC states one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Proof {
    /// The attack (solver/attack.h's JSON text), and the recipe in hex with its SHA-256.
    Proven {
        attack: String,
        recipe_digest: String,
        recipe: String,
    },
    /// Why the verifying run's acts are not a PoC's.
    Refused(String),
}

/// One sighting witness of a record, where a flow stood at the sighting.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Witness {
    pub verification: Verification,
    /// The first such sighting's world (solver/world.h's world_name) and its path coordinate there, in work.
    pub world: String,
    pub work: u64,
    /// The flow's acts in performance order as the engine's JSON text (solver/act_list.h); None where a called
    /// member has no act a person performs.
    pub acts: Option<String>,
    pub assumed: Assumptions,
    pub proof: Option<Proof>,
    /// How many things it relies on: its acts and what its path assumed, which a record's sightings are chosen by.
    pub relies: usize,
}

/// A request the engine learned (endpoint.h's record keys): a PlainApi or SecurityApi record, since a request
/// whose origin an attacker source chooses is the request class's finding and never an endpoint record. A field
/// the engine states no value for is None, which a panel shows as unknown.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ApiRow {
    pub partition: String,
    pub identity: Identity,
    pub class: RecordClass,
    pub kind: RequestKind,
    pub method: String,
    /// The path shape: a concrete address's bytes, or a concolic one's shape with `{hole}` segments.
    pub address: String,
    /// The same address as spans whose texts concatenate to it: the page's bytes as literals at the record's
    /// provenance, and each hole with the root of the unknowns it spells.
    pub address_spans: Vec<Segment>,
    /// The URL the first span reads as against its document's base; None where the address begins with an unknown or
    /// the page's bytes there are no URL.
    pub resolved: Option<String>,
    /// The operations the request states.
    pub operations: Vec<Operation>,
    /// Whether they are the ones its body's example states, where the page's own bytes determine none.
    pub operations_by_example: bool,
    pub provenance: Provenance,
    /// Whether the sighting was minted in a drive of a function the page never called.
    pub driven: bool,
    pub door: String,
    pub address_class: String,
    pub witness_class: String,
    pub address_root: AddressRoot,
    pub attacker: Option<AttackerRoots>,
    /// Each Fetch credentials mode a sighting's producer stated; None for one whose producer stated none.
    pub credentials: Vec<Option<String>>,
    /// Each outcome of Fetch §4.1 Main fetch's same-origin test some sighting's address read: `same-origin`,
    /// `cross-origin` or `unknown` (endpoint.h's `destinations`).
    pub destinations: Vec<String>,
    pub url_authority: UrlAuthority,
    pub needs: Option<Needs>,
    pub part: AttackerPart,
    /// Whether the method is safe (RFC 9110 §9.2.1 Safe Methods), so that its request asks for no change.
    pub safe_method: bool,
    /// The minimal assumption sets; None where no flow composed a sighting.
    pub assumes: Option<Vec<Assumptions>>,
    /// The minimal input class per attacker source, sorted by source bytewise; None where no flow composed a
    /// sighting, empty where some path reached the record depending on no attacker source.
    pub input_class: Option<Vec<SourceInput>>,
    pub params: Vec<Param>,
    pub headers: Vec<Header>,
    pub body: Option<Body>,
    /// What the person's page itself sent to this address.
    pub sent_here: SentHere,
    /// How many times the runs asked for it, as of the row's last statement: at least so many.
    pub sightings: u64,
    /// The sightings that rely on the fewest things, by the engine's number for each in the order it was told; None for
    /// one no flow stood at.
    pub witnesses: BTreeMap<u64, Option<Arc<Witness>>>,
}

impl ApiRow {
    /// The sighting a person follows: of those whose acts a person can perform, or else of all, the one that relies on
    /// the fewest things, and among equals the first told.
    pub fn simplest(&self) -> Option<&Witness> {
        let sightings = self.witnesses.values().flatten().map(Arc::as_ref);
        sightings.min_by_key(|w| (w.acts.is_none(), w.relies))
    }
}

impl ApiRow {
    /// Whether the page's code determines the method: an unknown one is the engine's spelling, which is no HTTP token
    /// (RFC 9110 §5.6.2 Tokens).
    pub fn method_known(&self) -> bool {
        !self.method.contains(['{', '(', ' '])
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

/// How an attacker puts the bytes of a finding's or a parked search's source in front of the victim (solve.c's
/// emit_delivery). A field the engine wrote nothing for is None.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct FindingDelivery {
    /// The source's declared browser delivery (`delivery`), and the prefix and key a reproduction writes.
    pub kind: Option<String>,
    pub prefix: Option<String>,
    pub key: Option<String>,
    /// What a breakout had to survive, and what a run measured arriving.
    pub source_encodes: Option<String>,
    pub source_delivers: Option<String>,
    /// For a cross-document message, the routes the target leaves the attacker page.
    pub message_routes: Option<Vec<String>>,
    /// For a referrer, the policy the attacker page is served under.
    pub attacker_policy: Option<String>,
    /// The state no attacker writes that a parked search's source is; None for a finding, whose source an attacker
    /// writes.
    pub precondition: Option<String>,
    /// Whether the path pinned an attacker's principal (`none` or `unforgeable`), and its pins as JSON text.
    pub principal_demand: Option<String>,
    pub principal_pins: Option<String>,
    /// The origins a variant run may choose among, as JSON text.
    pub origin_candidates: Option<String>,
}

/// The request a request finding's fire observed leaving for the attacker's host (solve.h's `requestLeft`), with the
/// egress signals the zone computes from it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LeftRequest {
    pub method: String,
    pub url: String,
    /// What the URL's bytes are (core/fetch/fetch.h's address class): `concrete` or `example`.
    pub address_class: String,
    /// Fetch §2.2.5 Requests' destination, the empty string included, and the egress policy's destination signal
    /// over it.
    pub destination: String,
    pub destination_signal: &'static str,
    /// Fetch §2.2.5 Requests' credentials mode.
    pub credentials: String,
    pub url_authority: UrlAuthority,
}

/// A fire-verified finding (solve.h's solve_json_array keys): a SinkFinding, or a RequestFinding for the
/// request class, whose sink is a request an attacker source sends to an origin it chooses.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FindingRow {
    pub partition: String,
    pub identity: Identity,
    pub class: RecordClass,
    pub sink: String,
    /// The injection source the PoC is delivered through.
    pub source: String,
    /// The payload that fired.
    pub poc: String,
    /// What firing means for the sink's class.
    pub fires_on: String,
    /// The request that left, exactly for a RequestFinding.
    pub request: Option<LeftRequest>,
    /// The search's cost in document re-runs, and how many runs its delivery probe reached the sink in.
    pub searched: u64,
    pub delivery_probed: Option<u64>,
    pub delivery: FindingDelivery,
    /// The attacker sources beside the root the fired run delivered, as JSON text.
    pub pinned_sources: Option<String>,
    /// The person's acts the fire was verified under, as JSON text; None for a bare delivery.
    pub acts: Option<String>,
    /// The minimal input class per attacker source, sorted by source bytewise.
    pub input_class: Vec<SourceInput>,
    /// What differs between the request for the address the attack opens and the one that fetched this page
    /// (solver/attack.h's `notAsked`): that the server answers it with this page is claimed and was not observed.
    /// Empty where the attack opens what this visit fetched.
    pub not_asked: Vec<RequestPart>,
    /// The attack (solver/attack.h's JSON text), and the recipe it fired from in hex with its SHA-256.
    pub attack: String,
    pub recipe_digest: String,
    pub recipe: String,
}

/// Who performs the act that reaches an entry point (solver/entry_point.h's EntryBy).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Performer {
    /// The attacker's own document.
    Attacker,
    /// The victim, whose ordinary interaction the attacker induces.
    Victim,
}

/// What an attacker source hands an entry point's listener.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum EntryValue {
    /// A JS value of these language types, as typeof spells them with null apart.
    Js(Vec<String>),
    /// A byte sequence (a dropped file's).
    Bytes,
}

/// One attacker source an entry point's act hands its listener, by its declared name.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EntrySource {
    pub name: String,
    pub value: EntryValue,
}

/// One distinct finished path that reached an entry point.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EntryPath {
    /// The class the path held of each source, aligned with the row's `sources`.
    pub classes: Vec<InputClass>,
    /// The acts its flow performed to reach the entry point, as a PoC's `acts` (solver/act_list.h), each message's
    /// data and origin composed from its domain; None where a member of its chain has no act a person performs.
    pub acts: Option<String>,
    /// What refused a message's data composition, where one did.
    pub compose_refused: Option<String>,
}

/// A JavaScript entry point a page registers (solver/entry_point.h's row): a listener an act another party
/// performs reaches, with the sources the act hands it. A SecurityApi row when a source is handed
/// and an attacker reaches it, else a PlainApi row.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EntryRow {
    pub partition: String,
    pub identity: Identity,
    pub class: RecordClass,
    /// The act's kind (core/events/listener_act.h): `message`, `click`, `dispatch`, `input` or `drop`.
    pub act: String,
    /// The event type the act dispatches, and the locator of the target it is dispatched at.
    pub event_type: String,
    pub target: String,
    /// The listener's own name, where it has one.
    pub handler: Option<String>,
    /// The listener body's cross-session name, 16 lower-case hex digits.
    pub listener: String,
    /// The serialized origin of the listener's document.
    pub origin: String,
    pub by: Performer,
    /// A message act's attacker route to the Window (`opener`, `frame` or `none`), and at `none` what refuses
    /// both; None for a victim's act.
    pub route: Option<String>,
    pub route_refused: Option<String>,
    pub sources: Vec<EntrySource>,
    /// Whether some path an attacker reaches met it, and each distinct finished one of those.
    pub reached: bool,
    pub paths: Vec<EntryPath>,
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

/// A gap's construct: the DFAIL site's file and its literal message (solver/gap_report.h's identity).
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Construct {
    pub site_file: String,
    pub message: String,
}

/// A DFAIL construct a run crossed, in a partition.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GapRow {
    pub partition: String,
    pub construct: Construct,
    pub site_line: u32,
    /// How many crossings the instances of this partition reported.
    pub reached: u64,
}

/// A sink search: the sink class's name and the injection source it searches from, the pair solve.c's `solved`
/// matches a finding by.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Search {
    pub sink: String,
    pub source: String,
}

/// One policy's refusal of a parked search's breakout (solve.h's `policyBlocks`): the directive that refused, the
/// policy that holds it, and the payload.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PolicyBlock {
    pub directive: String,
    pub policy: String,
    pub poc: String,
}

/// One sender a path to a sink pinned (solve.h's `principalPins` row): the declared principal it compared and the
/// value it must equal.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SenderPin {
    pub principal: String,
    pub equals: String,
    /// The type the page wrote `equals` as, and whether it compared with `==`.
    pub kind: String,
    pub loose: bool,
    /// The identity compared, the principal itself or a derivation of it; None where the engine names none.
    pub subject: Option<String>,
}

/// What became of the paths to a search's sink that an attacker reaches (solver/solve.h's `attackerRoute`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AttackerRoute {
    /// Some came, and the search tried each.
    Tried,
    /// The exploration ended and none came.
    None,
    /// One is still to try or may still come, so nothing says that no attacker reaches the sink.
    Open,
}

/// One instance's parked search (solve.h's parked shape): how far it got and the source's declared delivery.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParkedSearch {
    /// What became of the paths to the sink that rest on nothing an attacker does not do.
    pub route: AttackerRoute,
    /// The candidate runs it seeded (`tried`), and the breakouts whose own bytes arrived at the sink
    /// (`reached`).
    pub tried: u64,
    pub reached: u64,
    /// Every payload it built was tried and nothing of it is left to run.
    pub over: bool,
    /// What stopped its payloads (`why`), the engine's word, where it says.
    pub why: Option<String>,
    /// What the least demanding run of a payload rested on that no attacker does (solver/attack.h's
    /// attack_missing), where one ran; `why` is then `forced`.
    pub missing: Vec<Missing>,
    /// The senders the search waits on behind unforgeable checks (`senderDemand`): each inner list is one path's, whose
    /// senders are needed together, and any one list is enough. Empty where no path pinned a sender.
    pub sender_demand: Vec<Vec<SenderPin>>,
    /// The policies that refused a breakout on its own path; empty where none did.
    pub policy_blocks: Vec<PolicyBlock>,
    pub delivery: FindingDelivery,
}

/// A sink an attacker source reached whose search has fired no breakout, in a partition: no record, since
/// nothing was proven, and never a statement that the sink is safe. No row stands for a search a finding of
/// its partition solved.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParkedRow {
    pub partition: String,
    pub search: Search,
    /// The class a fire would file: RequestFinding for the request class's search, else SinkFinding.
    pub class: RecordClass,
    /// Each instance's search of it, in the order the store numbered the instances.
    pub searches: Vec<ParkedSearch>,
}

/// What a row is, which keys it in the feed.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RowKey {
    /// A gap, by its partition and construct.
    Gap(String, Construct),
    /// A parked search, by its partition and search.
    Parked(String, Search),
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
    Parked(Box<ParkedRow>),
    Api(Box<ApiRow>),
    Finding(Box<FindingRow>),
    Entry(Box<EntryRow>),
    Group(Box<GroupRow>),
    Observed(Box<ObservedRow>),
    Refused(Box<RefusedRow>),
}

impl Row {
    pub fn key(&self) -> RowKey {
        match self {
            Row::Gap(g) => RowKey::Gap(g.partition.clone(), g.construct.clone()),
            Row::Parked(p) => RowKey::Parked(p.partition.clone(), p.search.clone()),
            Row::Api(a) => RowKey::Record(a.partition.clone(), a.identity),
            Row::Finding(f) => RowKey::Record(f.partition.clone(), f.identity),
            Row::Entry(e) => RowKey::Record(e.partition.clone(), e.identity),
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

    fn gap(file: &str, reached: u64) -> Row {
        Row::Gap(GapRow {
            partition: "https://a.test".to_owned(),
            construct: Construct {
                site_file: file.to_owned(),
                message: "unbuilt".to_owned(),
            },
            site_line: 7,
            reached,
        })
    }

    #[test]
    fn an_attacker_root_colours_every_provenance() {
        for p in [
            Provenance::Observed,
            Provenance::Derived,
            Provenance::Forced,
        ] {
            let s = Segment {
                text: "x".to_owned(),
                provenance: p,
                root: Root::Attacker("location.hash".to_owned()),
            };
            assert_eq!(colour(&s), Shade::AttackerRooted);
        }
        let s = Segment {
            text: "x".to_owned(),
            provenance: Provenance::Forced,
            root: Root::Other("{ytcfg.data_}".to_owned()),
        };
        assert_eq!(colour(&s), Shade::Forced);
    }

    /// A reader at a revision is told each changed key once, at its latest state; an equal upsert is no
    /// change; a removal reaches a reader behind it; the rows fold the whole feed.
    #[test]
    fn changes_since_a_revision() {
        let mut f = Feed::default();
        f.upsert(gap("a.c", 1));
        f.upsert(gap("b.c", 1));
        let seen = f.revision();
        assert_eq!(seen, 2);
        f.upsert(gap("a.c", 1));
        assert_eq!(f.revision(), 2, "an equal row is no change");
        assert!(f.changes_since(seen).is_empty());
        f.upsert(gap("a.c", 2));
        f.upsert(gap("a.c", 3));
        f.remove(&gap("b.c", 1).key());
        f.remove(&gap("c.c", 1).key());
        assert_eq!(
            f.changes_since(seen),
            vec![
                Change::Upsert(gap("a.c", 3)),
                Change::Removed(gap("b.c", 1).key())
            ]
        );
        assert_eq!(f.changes_since(0).len(), 2);
        assert_eq!(f.rows().collect::<Vec<_>>(), vec![&gap("a.c", 3)]);
    }
}
