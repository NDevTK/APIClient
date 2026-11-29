//! The trusted zone's egress decision: one rule over one computed signal vector, for every act that reaches
//! another party (a fetch, a navigation, a program or subresource load, a cross-document post). A request leaves
//! by a default arm (the page's own act on its unforced run, the attacker site this zone answers, or the load a
//! person asked for) or because the person permitted every gating signal's value at its origin; otherwise it is
//! refused, naming the fact that decided. The native port of extension/lib/safe-fetch.js's registry, default
//! arms, per-origin table and firing walk, answering in the same vocabulary.

use crate::egress_url::{EgressUrl, widenable};

/// How a request or document was reached; a request's provenance is spelled in the same words.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reach {
    Observed,
    Derived,
    Forced,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pinned {
    Pinned,
    Unpinned,
    Unstated,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Actor {
    Page,
    Tool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Driven {
    Driven,
    Undriven,
    Unstated,
}

/// The class of a request part's bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bytes {
    Concrete,
    Example,
    Unknown,
    Unstated,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Body {
    None,
    Concrete,
    Example,
    Unknown,
}

/// The zone's record of the document a request is made from: how it was reached, and whether a drive or a pin
/// reached it. A record stating `observed` carries neither mark (document-record.js's docRecord).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DocRecord {
    pub reach: Reach,
    pub driven: bool,
    pub pinned: bool,
}

/// The facts one request is judged on, every one stated by its caller. `headers` is the class of each header
/// value (concrete, example or unknown), or None for a request whose caller holds no list.
pub struct Facts<'a> {
    pub url: &'a str,
    /// Fetch §2.2.5 Requests' destination.
    pub destination: &'a str,
    pub provenance: Reach,
    pub doc: DocRecord,
    pub pinned: Pinned,
    pub actor: Actor,
    pub driven: Driven,
    pub address: Bytes,
    pub body: Body,
    pub method: &'a str,
    pub credentialed: bool,
    pub headers: Option<&'a [Bytes]>,
}

/// The signals, in the order a refusal names rows the deciding rule does not.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Signal {
    Destination,
    Actor,
    Provenance,
    DocReach,
    Cookies,
    HeaderAuthority,
    Witness,
    Bytes,
    UrlAuthority,
    Lineage,
    Reaches,
    Method,
    Invalidity,
}

pub const SIGNAL_COUNT: usize = 13;
pub const ALL_SIGNALS: [Signal; SIGNAL_COUNT] = [
    Signal::Destination,
    Signal::Actor,
    Signal::Provenance,
    Signal::DocReach,
    Signal::Cookies,
    Signal::HeaderAuthority,
    Signal::Witness,
    Signal::Bytes,
    Signal::UrlAuthority,
    Signal::Lineage,
    Signal::Reaches,
    Signal::Method,
    Signal::Invalidity,
];

/// A signal's declaration: its name, whether a grant can name it, its value space, the values no setting
/// permits (`never`) and the values only a default arm admits (`default_only`).
struct SignalDecl {
    name: &'static str,
    gates: bool,
    values: &'static [&'static str],
    never: &'static [&'static str],
    default_only: &'static [&'static str],
}

/// The registry, in the order a surface shows it and a refusal names a row the deciding rule does not; each
/// declaration states what its values mean, and `signal_vector` computes them.
const SIGNALS: [SignalDecl; SIGNAL_COUNT] = [
    /// Fetch §2.2.5 Requests' destination in three classes: `program` (CORB's script-like set, asked first since
    /// §2.2.5's sets overlap), a document's other `subresource`, and every other request, a navigation included,
    /// as `value`. No default arm reads it: whose act a request is does not depend on what its reply becomes.
    SignalDecl {
        name: "destination",
        gates: true,
        values: &["program", "subresource", "value"],
        never: &[],
        default_only: &[],
    },
    /// Whose act the request is: the caller's word, with a page request minted inside a flow this tool drives,
    /// or made from a document reached by one, reading `drive`.
    SignalDecl {
        name: "actor",
        gates: true,
        values: &["page", "tool", "drive"],
        never: &[],
        default_only: &[],
    },
    /// The request's provenance, which the engine composes at the park from its kind and the flow's forced path.
    SignalDecl {
        name: "provenance",
        gates: true,
        values: &["observed", "derived", "forced"],
        never: &[],
        default_only: &[],
    },
    /// How the document holding the request was reached, the same three words about a different act, so a
    /// permission for a page this tool opened does not answer for that page's own requests.
    SignalDecl {
        name: "doc-reach",
        gates: true,
        values: &["observed", "derived", "forced"],
        never: &[],
        default_only: &[],
    },
    /// Whether the person's cookie jar pays, and nothing wider: authority in a header, in the address or by
    /// lineage is its own row.
    SignalDecl {
        name: "cookies",
        gates: true,
        values: &["yes", "no"],
        never: &[],
        default_only: &[],
    },
    /// Whether other authority may ride in a header: `none` where the request carries no caller's list, and
    /// `unknown` for a bundle's own list, whose owner nothing states.
    SignalDecl {
        name: "header-authority",
        gates: true,
        values: &["none", "unknown"],
        never: &[],
        default_only: &[],
    },
    /// solver/engine.h's witness mark: whether the flow had determined a source's value on an arm nothing
    /// observed before building the address; a document reached on a pin makes every request of it `pinned`.
    SignalDecl {
        name: "witness",
        gates: true,
        values: &["pinned", "unpinned", "unstated"],
        never: &[],
        default_only: &[],
    },
    // A request with a part that has no bytes is refused before any arm is asked.
    /// Whether the request is bytes the page computed or holds an unknown's example, over every part. No default
    /// arm reads it, since a session whose input is the example sends exactly this request.
    SignalDecl {
        name: "bytes",
        gates: true,
        values: &["concrete", "example", "unknown", "unstated"],
        never: &["unknown"],
        default_only: &[],
    },
    /// Authority in the address: `present` is a fact, `unknown` is not the statement that there is none.
    SignalDecl {
        name: "url-authority",
        gates: true,
        values: &["present", "unknown"],
        never: &[],
        default_only: &[],
    },
    // Named residual. Not covered: credential lineage, so every request reads `unknown`. Next diff: a
    // `credentialed` bit on the response the engine ingests, carried into the concolic value's source identity
    // and stated beside the provenance word. Its absence shows as every request at an origin reading
    // `lineage=unknown`, including addresses built from a logged-in reply.
    /// Credential lineage: whether the address's bytes derive from a response fetched credentialed, which the
    /// request in front of the zone cannot show, so it is shown as `unknown` rather than omitted.
    SignalDecl {
        name: "lineage",
        gates: true,
        values: &["unknown"],
        never: &[],
        default_only: &[],
    },
    /// Whose server the request reaches: the attacker site the person configured as their own, or another party's.
    SignalDecl {
        name: "reaches",
        gates: true,
        values: &["attacker-site", "another-party"],
        never: &[],
        default_only: &[],
    },
    // Only a default arm admits a non-GET: this tool never sends one of its own (RFC 9110 §9.2.1 Safe Methods).
    /// The method. `default_only` lists the verbs no grant can name, so the tool never sends a non-GET of its own
    /// (RFC 9110 §9.2.1 Safe Methods: only a safe method is sent to learn).
    SignalDecl {
        name: "method",
        gates: true,
        values: &[
            "GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "other",
        ],
        never: &[],
        default_only: &["HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "other"],
    },
    /// Intended invalidity, an intent the engine holds and cannot verify; no caller states one, so it does not gate.
    SignalDecl {
        name: "invalidity",
        gates: false,
        values: &["unstated"],
        never: &[],
        default_only: &[],
    },
];

const METHOD_OTHER: usize = 7;

fn value_index(s: &SignalDecl, value: &str) -> Option<usize> {
    s.values.iter().position(|&v| v == value)
}

/// The default arms: permissions only, each a conjunction of signal conditions. `decides` marks the rule a
/// refusal is read against. The attacker-site arm reaches no other party; the tool arm is the load a person
/// asked for; the deciding arm is the page's own act on its own unforced run, and each of its conjuncts refuses
/// one population, so none may be dropped. `observed` marks an arm whose requests are the observed world's own
/// acts (the person's load and the page's unforced run), whose answers a forced world's identical request reuses.
struct DefaultArm {
    decides: bool,
    observed: bool,
    when: &'static [(Signal, &'static [&'static str])],
    why: &'static str,
}

const ARMS: [DefaultArm; 3] = [
    DefaultArm {
        decides: false,
        observed: false,
        when: &[(Signal::Reaches, &["attacker-site"])],
        why: "the request reaches the attacker site, which this zone answers itself as the attacker's server, and no \
              other party's state",
    },
    DefaultArm {
        decides: false,
        observed: true,
        when: &[
            (Signal::Actor, &["tool"]),
            (Signal::Provenance, &["observed"]),
            (Signal::DocReach, &["observed"]),
        ],
        why: "the person named this address, or their own browser made exactly this request, in a document it \
              navigated to — so loading it is this browser being a browser",
    },
    DefaultArm {
        decides: true,
        observed: true,
        when: &[
            (Signal::Provenance, &["observed", "derived"]),
            (Signal::DocReach, &["observed", "derived"]),
            (Signal::Actor, &["page"]),
            (Signal::Witness, &["unpinned"]),
        ],
        why: "the analysed page's own code made this request on its own unforced run, from a document that run \
              reached, with an address resting on nothing this engine chose — what a browser loading the page sends",
    },
];

/// The per-site setting the table holds beside the signals, keyed by a site's serialization; no firing question
/// reads it.
const THIRD_PARTY_COOKIES: &str = "third-party-cookies";
const THIRD_PARTY_COOKIES_VALUES: [&str; 2] = ["allow", "block"];

struct OriginRow {
    origin: String,
    /// Bit v of grant[s]: the signal s's value v is permitted.
    grant: [u32; SIGNAL_COUNT],
    /// Bit s: a grant names signal s, even with every value withdrawn.
    named: u32,
    third_party_cookies: Option<usize>,
}

pub struct Zone {
    rows: Vec<OriginRow>,
    stated: bool,
    attacker_site: Option<String>,
    /// Each arm condition's values as a mask over its signal's value space, resolved at zone creation.
    arm_masks: Vec<Vec<u32>>,
}

/// One request's signal vector: each signal's value, an index into that signal's value space.
pub type Vector = [usize; SIGNAL_COUNT];

#[derive(Debug, PartialEq, Eq)]
pub enum Admission {
    /// Refused, naming the signal whose value is `vector[refused]`.
    Refused(Signal),
    /// A default arm's index and its sentence.
    Default(usize, &'static str),
    /// The widened origin.
    Widened(String),
}

#[derive(Debug)]
pub struct Decision {
    pub vector: Vector,
    pub admitted: Admission,
}

fn signal_named(name: &str) -> Option<usize> {
    SIGNALS.iter().position(|s| s.name == name)
}

/// Asserts the registry and the arms against each other (what a grant is keyed by, and what a refusal names),
/// answering each arm condition's value mask.
fn registry_check() -> Vec<Vec<u32>> {
    for (i, s) in SIGNALS.iter().enumerate() {
        assert!(
            !s.values.is_empty() && s.values.len() <= 32,
            "an egress signal declares no value space, so no grant can name it"
        );
        assert!(
            SIGNALS[..i].iter().all(|o| o.name != s.name),
            "an egress signal is declared twice; a grant is keyed by name"
        );
        assert!(
            s.gates || s.values.len() == 1,
            "an egress signal that does not gate has more than one value, so every grant would permit all of them"
        );
        for v in s.never.iter().chain(s.default_only) {
            assert!(
                s.gates && value_index(s, v).is_some(),
                "a never-permitted or default-only value is outside its signal's space"
            );
        }
    }
    assert!(
        ARMS.iter().filter(|a| a.decides).count() == 1,
        "the default egress arms name no deciding rule, or more than one"
    );
    ARMS.iter()
        .map(|arm| {
            assert!(!arm.when.is_empty(), "a default egress arm states no condition, so it would admit every request");
            arm.when
                .iter()
                .map(|&(signal, values)| {
                    let mask = values.iter().fold(0u32, |m, v| {
                        let i = value_index(&SIGNALS[signal as usize], v)
                            .expect("a default egress arm names a value outside its signal's space, so it never holds");
                        m | 1 << i
                    });
                    assert!(mask != 0, "a default egress arm condition names no value");
                    mask
                })
                .collect()
        })
        .collect()
}

/// Whether a signal and value are ones a grant may name, as a reason or None: "not-a-signal", "does-not-gate",
/// "not-a-value", "never-permitted", "default-only".
pub fn signal_usable(signal: &str, value: &str) -> Option<&'static str> {
    let Some(s) = signal_named(signal) else {
        return Some("not-a-signal");
    };
    let decl = &SIGNALS[s];
    if !decl.gates {
        return Some("does-not-gate");
    }
    if value_index(decl, value).is_none() {
        return Some("not-a-value");
    }
    if decl.never.contains(&value) {
        return Some("never-permitted");
    }
    decl.default_only.contains(&value).then_some("default-only")
}

/// Fetch §2.2.5 Requests: "A request's destination is script-like if it is "audioworklet", "paintworklet",
/// "script", "serviceworker", "sharedworker", or "worker"."
fn destination_script_like(d: &str) -> bool {
    [
        "audioworklet",
        "paintworklet",
        "script",
        "serviceworker",
        "sharedworker",
        "worker",
    ]
    .contains(&d)
}

/// Fetch §2.2.5's subresource request destinations minus the empty string, which is what a fetch() and an XHR
/// carry: the positive list, because §2.2.5's sets do not partition its enumeration.
/// Named residual. Not covered: a subresource the page's markup or code names whose destination is the empty
/// string. Next diff: the park kind on the pending line beside the destination, saying whose algorithm is owed
/// the reply. Its absence shows as a `destination=value` refusal for an address the document's markup declares.
fn destination_subresource(d: &str) -> bool {
    [
        "audio",
        "audioworklet",
        "font",
        "image",
        "json",
        "manifest",
        "paintworklet",
        "script",
        "style",
        "text",
        "track",
        "video",
        "xslt",
    ]
    .contains(&d)
}

impl Zone {
    /// A zone with an unstated, empty table and no attacker site. Asserts the registry and the default arms.
    pub fn new() -> Zone {
        Zone {
            rows: Vec::new(),
            stated: false,
            attacker_site: None,
            arm_masks: registry_check(),
        }
    }

    /// The person's attacker site (a registrable domain), or None for none configured.
    pub fn set_attacker_site(&mut self, site: Option<&str>) {
        self.attacker_site = site.map(str::to_owned);
    }

    fn row_of(&self, origin: &str) -> Option<&OriginRow> {
        self.rows.iter().find(|r| r.origin == origin)
    }

    fn row_made(&mut self, origin: &str) -> &mut OriginRow {
        let i = match self.rows.iter().position(|r| r.origin == origin) {
            Some(i) => i,
            None => {
                self.rows.push(OriginRow {
                    origin: origin.to_owned(),
                    grant: [0; SIGNAL_COUNT],
                    named: 0,
                    third_party_cookies: None,
                });
                self.rows.len() - 1
            }
        };
        &mut self.rows[i]
    }

    /// The table is stated once, before any question reads it: each row names an origin, a signal or site setting,
    /// and the values a stored grant permits. Rows a build no longer knows permit nothing and are dropped.
    pub fn state_row(&mut self, origin: &str, name: &str, values: &[&str]) {
        assert!(
            !self.stated,
            "a host stated its per-origin egress table a second time, which would replace standing grants"
        );
        assert!(
            widenable(origin).is_none(),
            "a host stated a permitted origin that is not one; its store is corrupt"
        );
        if name == THIRD_PARTY_COOKIES {
            // A site setting holds one value; a stored row holding another count, or a value this build does not
            // know, is dropped.
            if let [v] = values
                && let Some(i) = THIRD_PARTY_COOKIES_VALUES.iter().position(|k| k == v)
            {
                self.row_made(origin).third_party_cookies = Some(i);
            }
            return;
        }
        // A stored value this build no longer knows permits nothing and is dropped, never asserted: this is the one
        // place the zone reads its own store as input.
        for v in values {
            if signal_usable(name, v).is_some() {
                continue;
            }
            let s = signal_named(name).expect("a usable signal is a declared one");
            let bit =
                1u32 << value_index(&SIGNALS[s], v).expect("a usable value is a declared one");
            let r = self.row_made(origin);
            r.grant[s] |= bit;
            r.named |= 1 << s;
        }
    }

    pub fn stated(&mut self) {
        assert!(
            !self.stated,
            "a host stated its per-origin egress table a second time, which would replace standing grants"
        );
        self.stated = true;
    }

    /// One signal value at one origin, added or (allow false) withdrawn. Asserts the origin is widenable and the
    /// value is one a grant may name.
    pub fn permit(&mut self, origin: &str, signal: &str, value: &str, allow: bool) {
        assert!(
            self.stated,
            "an egress permission was changed before the host stated its table, whose restore would undo it"
        );
        assert!(
            widenable(origin).is_none(),
            "an egress permission was asked for at something that is not an origin"
        );
        assert!(
            signal_usable(signal, value).is_none(),
            "an egress permission names a signal value no grant may name"
        );
        let s = signal_named(signal).expect("a usable signal is a declared one");
        let bit =
            1u32 << value_index(&SIGNALS[s], value).expect("a usable value is a declared one");
        if allow {
            let r = self.row_made(origin);
            r.grant[s] |= bit;
            r.named |= 1 << s;
        } else if let Some(i) = self.rows.iter().position(|r| r.origin == origin) {
            self.rows[i].grant[s] &= !bit;
        }
    }

    /// Every value a grant may name of every gating signal, at one origin.
    pub fn widen(&mut self, origin: &str) {
        for s in SIGNALS.iter().filter(|s| s.gates) {
            for v in s.values {
                if signal_usable(s.name, v).is_none() {
                    self.permit(origin, s.name, v, true);
                }
            }
        }
    }

    /// Withdraws every signal grant at one origin (site settings stay); answers whether any was there.
    pub fn unwiden(&mut self, origin: &str) -> bool {
        assert!(
            self.stated,
            "an egress permission was revoked before the host stated its table, whose restore would undo it"
        );
        let Some(r) = self.rows.iter_mut().find(|r| r.origin == origin) else {
            return false;
        };
        let had = r.named != 0;
        r.grant = [0; SIGNAL_COUNT];
        r.named = 0;
        had
    }

    fn signal_vector(&self, f: &Facts<'_>, url: &EgressUrl) -> Vector {
        assert!(
            !f.method.is_empty(),
            "a signal vector was asked for without the method that decides it; an omitted fact would be answered by \
             whichever arm its predicate reaches first"
        );
        assert!(
            f.doc.reach != Reach::Observed || (!f.doc.driven && !f.doc.pinned),
            "a document record states `observed` with a drive or witness mark"
        );
        let mut v: Vector = [0; SIGNAL_COUNT];
        v[Signal::Destination as usize] = if destination_script_like(f.destination) {
            0
        } else if destination_subresource(f.destination) {
            1
        } else {
            2
        };
        v[Signal::Actor as usize] =
            if f.actor == Actor::Page && (f.driven == Driven::Driven || f.doc.driven) {
                2
            } else {
                f.actor as usize
            };
        v[Signal::Provenance as usize] = f.provenance as usize;
        v[Signal::DocReach as usize] = f.doc.reach as usize;
        v[Signal::Cookies as usize] = if f.credentialed { 0 } else { 1 };
        v[Signal::HeaderAuthority as usize] = if f.headers.is_some() { 1 } else { 0 };
        v[Signal::Witness as usize] = if f.doc.pinned { 0 } else { f.pinned as usize };
        // The weakest class over every part: unknown, then unstated, then example, then concrete.
        let mut part = [false; 4];
        part[f.address as usize] = true;
        for &class in f.headers.unwrap_or(&[]) {
            assert!(
                class != Bytes::Unstated,
                "a header value's class is concrete, example or unknown"
            );
            part[class as usize] = true;
        }
        match f.body {
            Body::None => {}
            Body::Concrete => part[Bytes::Concrete as usize] = true,
            Body::Example => part[Bytes::Example as usize] = true,
            Body::Unknown => part[Bytes::Unknown as usize] = true,
        }
        v[Signal::Bytes as usize] = if part[2] {
            2
        } else if part[3] {
            3
        } else if part[1] {
            1
        } else {
            0
        };
        v[Signal::UrlAuthority as usize] = if url.authority.is_some() { 0 } else { 1 };
        v[Signal::Lineage as usize] = 0;
        let attacker = self.attacker_site.as_deref().is_some_and(|site| {
            url.hostname == site
                || url
                    .hostname
                    .strip_suffix(site)
                    .is_some_and(|head| head.ends_with('.'))
        });
        v[Signal::Reaches as usize] = if attacker { 0 } else { 1 };
        v[Signal::Method as usize] = match value_index(&SIGNALS[Signal::Method as usize], f.method)
        {
            Some(m) if m != METHOD_OTHER => m,
            _ => METHOD_OTHER,
        };
        v[Signal::Invalidity as usize] = 0;
        for (s, decl) in SIGNALS.iter().enumerate() {
            debug_assert!(
                v[s] < decl.values.len(),
                "an egress signal computed a value outside its declared space, which no grant can permit"
            );
        }
        v
    }

    fn arm_admits(&self, a: usize, v: &Vector) -> bool {
        ARMS[a]
            .when
            .iter()
            .zip(&self.arm_masks[a])
            .all(|(&(s, _), &mask)| mask & (1 << v[s as usize]) != 0)
    }

    /// Whether a request of vector `v` is the observed world's own act: an arm marked `observed` admits it,
    /// whichever arm the decision took.
    pub fn observed_world(&self, v: &Vector) -> bool {
        (0..ARMS.len()).any(|a| ARMS[a].observed && self.arm_admits(a, v))
    }

    /// The firing decision for one request. The address is the untrusted engine's statement, so one this zone's
    /// URL parser refuses is refused here, with the parser's error, and the caller answers the request with a
    /// network error: the request does not leave.
    pub fn decide(&self, f: &Facts<'_>) -> Result<Decision, url::ParseError> {
        let url = EgressUrl::read(f.url)?;
        let vector = self.signal_vector(f, &url);
        let decided = |admitted| Ok(Decision { vector, admitted });
        // A value no setting permits refuses before any arm is asked.
        for s in ALL_SIGNALS {
            let decl = &SIGNALS[s as usize];
            if decl.never.contains(&decl.values[vector[s as usize]]) {
                return decided(Admission::Refused(s));
            }
        }
        // Named residual. Not covered: Local Network Access §2.2's local network request, a target whose IP
        // address space is less public than the requesting document's (§2.1; loopback and `localhost`, private
        // blocks, `.local`). Next diff states both spaces among the facts and gates on them as Chrome does. Its
        // absence shows as a public page's request to a loopback or private address admitted by a default arm.
        if let Some(a) = (0..ARMS.len()).find(|&a| self.arm_admits(a, &vector)) {
            return decided(Admission::Default(a, ARMS[a].why));
        }
        debug_assert!(
            self.stated,
            "the firing question was asked before the host stated its per-origin egress table, so this refusal would \
             read as a policy the person set"
        );
        let row = self.row_of(&url.origin);
        let unpermitted: Vec<bool> = ALL_SIGNALS
            .iter()
            .map(|&s| {
                SIGNALS[s as usize].gates
                    && !row.is_some_and(|r| r.grant[s as usize] & (1 << vector[s as usize]) != 0)
            })
            .collect();
        // Named residual. Not covered: the destructive-path deny list, the floor under the tool's own autonomy: a
        // widened request that spends the session and is not observed is refused where a path segment or query
        // token, raw or percent-decoded and with `-`, `_` and `.` removed, ends a session or a resource (`logout`,
        // `delete`, ...). Next diff builds it here, before the widened admission. Its absence shows as a widened
        // forced request to such a path leaving the zone.
        let Some(first) = ALL_SIGNALS.iter().position(|&s| unpermitted[s as usize]) else {
            let r = row.expect(
                "a request every gating signal of which is permitted has a row that permits them",
            );
            return decided(Admission::Widened(r.origin.clone()));
        };
        // The refusal names the first condition of the deciding rule this request fails whose value the origin does
        // not permit either; where the person permitted every such fact, the first unanswered row in registry order.
        for (a, arm) in ARMS.iter().enumerate().filter(|(_, arm)| arm.decides) {
            for (&(s, _), &mask) in arm.when.iter().zip(&self.arm_masks[a]) {
                if mask & (1 << vector[s as usize]) == 0 && unpermitted[s as usize] {
                    return decided(Admission::Refused(s));
                }
            }
        }
        decided(Admission::Refused(ALL_SIGNALS[first]))
    }

    /// A cross-document act (HTML §9.3.3 Posting messages, a cross-agent operation), judged by the same rule as a
    /// fetch: the receiving instance's serialized origin, the sending timeline's `<derived|forced>,<driven|undriven>,
    /// <pinned|unpinned>` marks and the acting document's record.
    pub fn decide_cross_document(
        &self,
        target_origin: &str,
        marks: &str,
        doc: DocRecord,
    ) -> Result<Decision, url::ParseError> {
        let m: Vec<&str> = marks.split(',').collect();
        assert!(
            m.len() == 3
                && (m[0] == "derived" || m[0] == "forced")
                && (m[1] == "driven" || m[1] == "undriven")
                && (m[2] == "pinned" || m[2] == "unpinned"),
            "a cross-document act's marks are not the word engine_record_head writes"
        );
        // It carries no address, so its URL is the receiving document's origin; an opaque origin, which no widening
        // can name, is asked as about:blank's.
        let url = if target_origin.contains("://") {
            format!("{target_origin}/")
        } else {
            String::from("about:blank")
        };
        self.decide(&Facts {
            url: &url,
            destination: "",
            provenance: if m[0] == "forced" {
                Reach::Forced
            } else {
                Reach::Derived
            },
            doc,
            pinned: if m[2] == "pinned" {
                Pinned::Pinned
            } else {
                Pinned::Unpinned
            },
            actor: Actor::Page,
            driven: if m[1] == "driven" {
                Driven::Driven
            } else {
                Driven::Undriven
            },
            address: Bytes::Concrete,
            body: Body::None,
            method: "GET",
            credentialed: false,
            headers: None,
        })
    }
}

impl Default for Zone {
    fn default() -> Zone {
        Zone::new()
    }
}

pub fn signal_name(s: Signal) -> &'static str {
    SIGNALS[s as usize].name
}

pub fn signal_value_name(s: Signal, value: usize) -> &'static str {
    let values = SIGNALS[s as usize].values;
    debug_assert!(
        value < values.len(),
        "an egress signal value index is out of range"
    );
    values[value]
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGIN: &str = "https://app.test";

    /// The page's own document-scoped act on its unforced run: derived from an observed document, unpinned,
    /// undriven, with every part concrete.
    fn own_act<'a>(destination: &'a str) -> Facts<'a> {
        Facts {
            url: "https://app.test/api/x",
            destination,
            provenance: Reach::Derived,
            doc: DocRecord {
                reach: Reach::Observed,
                driven: false,
                pinned: false,
            },
            pinned: Pinned::Unpinned,
            actor: Actor::Page,
            driven: Driven::Undriven,
            address: Bytes::Concrete,
            body: Body::None,
            method: "GET",
            credentialed: true,
            headers: Some(&[]),
        }
    }

    fn admitted(zone: &Zone, f: &Facts<'_>) -> Admission {
        zone.decide(f).expect("the address parses").admitted
    }

    /// The unconfigured default sends the page's own act on its unforced run, whatever kind of act it is, and
    /// refuses the same act on a forced path, by a tool, or holding a part with no example, until the person
    /// widens the origin; a part with no example never leaves, widened or not.
    #[test]
    fn the_default_sends_the_page_own_unforced_act_only() {
        let mut zone = Zone::new();
        zone.stated();
        for d in ["", "document", "iframe", "script", "image", "style"] {
            assert!(
                matches!(admitted(&zone, &own_act(d)), Admission::Default(..)),
                "the page's own unforced `{d}` load fires by a default arm"
            );
        }
        let forced = Facts {
            provenance: Reach::Forced,
            ..own_act("iframe")
        };
        let tool = Facts {
            actor: Actor::Tool,
            ..own_act("")
        };
        let unknown = Facts {
            address: Bytes::Unknown,
            ..own_act("")
        };
        assert_eq!(
            admitted(&zone, &forced),
            Admission::Refused(Signal::Provenance),
            "a forced route is refused, naming its provenance"
        );
        assert!(matches!(admitted(&zone, &tool), Admission::Refused(_)));
        assert_eq!(admitted(&zone, &unknown), Admission::Refused(Signal::Bytes));
        zone.widen(ORIGIN);
        assert_eq!(
            admitted(&zone, &forced),
            Admission::Widened(ORIGIN.to_owned())
        );
        assert_eq!(
            admitted(&zone, &tool),
            Admission::Widened(ORIGIN.to_owned())
        );
        assert_eq!(admitted(&zone, &unknown), Admission::Refused(Signal::Bytes));
        assert!(zone.unwiden(ORIGIN));
        assert_eq!(
            admitted(&zone, &forced),
            Admission::Refused(Signal::Provenance)
        );
    }
}
