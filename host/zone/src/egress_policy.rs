//! The trusted zone's egress decision: one rule over one computed signal vector, for every act that reaches
//! another party (a fetch, a navigation, a program or subresource load, a cross-document post). Whose act it is
//! rests on the instance's role, which the zone stamps from its own registry: the person's instance performs
//! the observed world's acts, a solving instance's act is answered from the person's record of it or is the
//! tool's own, and no fact an engine states about its own act makes a request leave. A request leaves by a
//! default arm (the person's own act, or one reaching the attacker site this zone answers) or because the person
//! permitted every gating signal's value at its origin; otherwise it is refused, naming the fact that decided.

use crate::egress_url::{EgressUrl, widenable};

/// How a request or document was reached, the further the greater; a request's provenance is spelled in the same words.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Reach {
    Observed,
    Derived,
    Forced,
}

/// Whose instance asks: the person's own, which runs the observed world and forks nothing (main.c's
/// qjs_set_observed_world), or a solving one. The zone stamps it from its registry's record of the instance's
/// browsing context group; no engine statement sets it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Person,
    Solving,
}

/// Whether `method` is safe (RFC 9110 §9.2.1 Safe Methods: "request methods are considered 'safe' if their defined semantics
/// are essentially read-only").
pub fn method_is_safe(method: &str) -> bool {
    matches!(method, "GET" | "HEAD" | "OPTIONS" | "TRACE")
}

/// Who asks: an instance, by the role its registry record stamps, or the person, whose click on the solver panel's Send
/// sends one request the zone composed. An instance's role is a `Role`, which has no word for the second, so no
/// instance's act can be judged as the person's send.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asker {
    Instance(Role),
    PersonSend,
}

impl From<Role> for Asker {
    fn from(role: Role) -> Asker {
        Asker::Instance(role)
    }
}

/// Who answers an act, computed by the decision from the asker and the act's stated facts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answerer {
    /// The person's instance performs it: it leaves where admitted, and its answer is the observed world's.
    Person,
    /// A solving instance re-executes an act of the person's unforced run: the person's record of that act
    /// answers it, whatever its admission, and it never leaves.
    Record,
    /// The person's send from the solver panel: it leaves each time, whatever was already answered, and its answer is the
    /// panel's to show and the tool's acts' to be answered from, never the observed world's.
    Send,
    /// The tool's own act (a forced, driven or pinned path, or a document one reached): an identical observed
    /// act's record answers it where one exists; otherwise it leaves only where admitted.
    Tool,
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

/// What an instance states about its own act's path: its provenance, drive mark and witness mark.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Marks {
    pub provenance: Reach,
    pub driven: Driven,
    pub pinned: Pinned,
}

impl Marks {
    /// solver/engine.c's engine_record_head word, `<derived|forced>,<driven|undriven>,<pinned|unpinned>`; None
    /// for any other.
    pub fn of_word(w: &str) -> Option<Marks> {
        let mut m = w.split(',');
        let marks = Marks {
            provenance: match m.next()? {
                "derived" => Reach::Derived,
                "forced" => Reach::Forced,
                _ => return None,
            },
            driven: match m.next()? {
                "driven" => Driven::Driven,
                "undriven" => Driven::Undriven,
                _ => return None,
            },
            pinned: match m.next()? {
                "pinned" => Pinned::Pinned,
                "unpinned" => Pinned::Unpinned,
                _ => return None,
            },
        };
        m.next().is_none().then_some(marks)
    }
}

/// Which act a statement of marks is about: a request or a cross-document act, or one that makes a document (a
/// navigable's create, open or provision record), whose path the engine states from engine_prov_of_running_path.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stated {
    Act,
    Document,
}

/// The typed contract over an instance's statement of its own act's marks, against the role the zone stamps and
/// its records of the asking documents; Err names the broken clause, which the host answers as a bad message.
/// The person's instance forks and drives nothing (main.c's qjs_set_observed_world), so it states no forced,
/// driven or pinned mark. Every timeline of a document takes its arrival's marks before it parks a request
/// (engine.c's engine_seed_root_flow, flow_join_take) and a line's marks fold over its askers, so a mark every
/// asker's record carries is stated.
pub fn marks_contract(
    role: Role,
    act: Stated,
    m: Marks,
    askers: &[DocRecord],
) -> Result<(), &'static str> {
    if role == Role::Person
        && (m.provenance == Reach::Forced
            || m.driven == Driven::Driven
            || m.pinned == Pinned::Pinned)
    {
        return Err(
            "the person's instance stated a forced, driven or pinned act, which a world that forks and \
                    drives nothing cannot take",
        );
    }
    if act == Stated::Document && m.provenance == Reach::Observed {
        return Err("a document-making act stated `observed`, which no running path is");
    }
    if !askers.is_empty() {
        if askers.iter().all(|d| d.reach == Reach::Forced) && m.provenance != Reach::Forced {
            return Err(
                "an act of documents a forced path reached stated a provenance short of `forced`",
            );
        }
        if askers.iter().all(|d| d.driven) && m.driven != Driven::Driven {
            return Err("an act of documents a drive reached stated no drive mark");
        }
        if askers.iter().all(|d| d.pinned) && m.pinned != Pinned::Pinned {
            return Err("an act of documents a pin reached stated no witness mark");
        }
    }
    Ok(())
}

/// The facts one request is judged on. `asker`, `actor` and `doc` are the zone's own; provenance, witness,
/// drive and the parts' classes are the asking engine's statement, labels a record shows and a grant may name.
/// `headers` is the class of each header value (concrete, example or unknown), or None for a request whose
/// caller holds no list.
pub struct Facts<'a> {
    pub asker: Asker,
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
    Role,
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

pub const SIGNAL_COUNT: usize = 14;
pub const ALL_SIGNALS: [Signal; SIGNAL_COUNT] = [
    Signal::Role,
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
    // The asking instance's role, which the zone stamps, or the person's send from the solver panel. No grant names it:
    // the person's acts need none, and every grant is one for the tool's own acts.
    SignalDecl {
        name: "role",
        gates: false,
        values: &["person", "solving", "person-send"],
        never: &[],
        default_only: &[],
    },
    // Fetch §2.2.5 Requests' destination in three classes: `program` (CORB's script-like set, asked first since
    // §2.2.5's sets overlap), a document's other `subresource`, and every other request, a navigation included,
    // as `value`. No default arm reads it: whose act a request is does not depend on what its reply becomes.
    SignalDecl {
        name: "destination",
        gates: true,
        values: &["program", "subresource", "value"],
        never: &[],
        default_only: &[],
    },
    // Whose act the request is: the caller's word, with a page request minted inside a flow this tool drives,
    // or made from a document reached by one, reading `drive`.
    SignalDecl {
        name: "actor",
        gates: true,
        values: &["page", "tool", "drive"],
        never: &[],
        default_only: &[],
    },
    // The request's provenance, which the engine composes at the park from its kind and the flow's forced path.
    SignalDecl {
        name: "provenance",
        gates: true,
        values: &["observed", "derived", "forced"],
        never: &[],
        default_only: &[],
    },
    // How the document holding the request was reached, the same three words about a different act, so a
    // permission for a page this tool opened does not answer for that page's own requests.
    SignalDecl {
        name: "doc-reach",
        gates: true,
        values: &["observed", "derived", "forced"],
        never: &[],
        default_only: &[],
    },
    // Whether the person's cookie jar pays, and nothing wider: authority in a header, in the address or by
    // lineage is its own row.
    SignalDecl {
        name: "cookies",
        gates: true,
        values: &["yes", "no"],
        never: &[],
        default_only: &[],
    },
    // Whether other authority may ride in a header: `none` where the request carries no caller's list, and
    // `unknown` for a bundle's own list, whose owner nothing states.
    SignalDecl {
        name: "header-authority",
        gates: true,
        values: &["none", "unknown"],
        never: &[],
        default_only: &[],
    },
    // solver/engine.h's witness mark: whether the flow had determined a source's value on an arm nothing
    // observed before building the address; a document reached on a pin makes every request of it `pinned`.
    SignalDecl {
        name: "witness",
        gates: true,
        values: &["pinned", "unpinned", "unstated"],
        never: &[],
        default_only: &[],
    },
    // A request with a part that has no bytes is refused before any arm is asked.
    // Whether the request is bytes the page computed or holds an unknown's example, over every part. No default
    // arm reads it, since a session whose input is the example sends exactly this request.
    SignalDecl {
        name: "bytes",
        gates: true,
        values: &["concrete", "example", "unknown", "unstated"],
        never: &["unknown"],
        default_only: &[],
    },
    // Authority in the address: `present` is a fact, `unknown` is not the statement that there is none.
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
    // Credential lineage: whether the address's bytes derive from a response fetched credentialed, which the
    // request in front of the zone cannot show, so it is shown as `unknown` rather than omitted.
    SignalDecl {
        name: "lineage",
        gates: true,
        values: &["unknown"],
        never: &[],
        default_only: &[],
    },
    // Whose server the request reaches: the attacker site the person configured as their own, or another party's.
    SignalDecl {
        name: "reaches",
        gates: true,
        values: &["attacker-site", "another-party"],
        never: &[],
        default_only: &[],
    },
    // Only a default arm admits a non-GET: this tool never sends one of its own (RFC 9110 §9.2.1 Safe Methods).
    // The method. `default_only` lists the verbs no grant can name, so the tool never sends a non-GET of its own
    // (RFC 9110 §9.2.1 Safe Methods: only a safe method is sent to learn).
    SignalDecl {
        name: "method",
        gates: true,
        values: &[
            "GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "other",
        ],
        never: &[],
        default_only: &["HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "other"],
    },
    // Intended invalidity, an intent the engine holds and cannot verify; no caller states one, so it does not gate.
    SignalDecl {
        name: "invalidity",
        gates: false,
        values: &["unstated"],
        never: &[],
        default_only: &[],
    },
];

const METHOD_OTHER: usize = 7;
/// `person-send` in the role signal's value space, after each `Role`.
const SEND_ROLE: usize = 2;

fn value_index(s: &SignalDecl, value: &str) -> Option<usize> {
    s.values.iter().position(|&v| v == value)
}

/// The default arms: permissions only, each a conjunction of signal conditions. The attacker-site arm reaches
/// no other party; the person's arm is this browser being a browser, whatever its page or the person asks.
struct DefaultArm {
    when: &'static [(Signal, &'static [&'static str])],
    why: &'static str,
}

const ARMS: [DefaultArm; 3] = [
    DefaultArm {
        when: &[(Signal::Reaches, &["attacker-site"])],
        why: "the request reaches the attacker site, which this zone answers itself as the attacker's server, and no \
              other party's state",
    },
    DefaultArm {
        when: &[(Signal::Role, &["person"])],
        why: "the person's own instance made this request: the person named the address, or the page they navigated \
              to made it on the one run that instance executes — this browser being a browser",
    },
    DefaultArm {
        when: &[(Signal::Role, &["person-send"])],
        why: "the person sent this one request from the solver panel, as the zone composed and showed it",
    },
];

/// The stated facts of an act on the page's own unforced run, from a document that run reached. A solving
/// instance's act holding every one re-executes an act of the person's world (Answerer::Record); one failing any
/// is the tool's own (Answerer::Tool), and its refusal names the first it fails that the origin does not permit.
/// Each conjunct parts one population of the tool's acts from the person's, so none may be dropped: a load the
/// zone composes in a solving world (`actor=tool`) is no act of the page's run.
const UNFORCED: [(Signal, &[&str]); 4] = [
    (Signal::Provenance, &["observed", "derived"]),
    (Signal::DocReach, &["observed", "derived"]),
    (Signal::Actor, &["page"]),
    (Signal::Witness, &["unpinned"]),
];

/// The per-site setting the table holds beside the signals, keyed by a site's serialization; no firing question
/// reads it.
const THIRD_PARTY_COOKIES: &str = "third-party-cookies";
const THIRD_PARTY_COOKIES_VALUES: [&str; 2] = ["allow", "block"];

#[derive(Clone)]
struct OriginRow {
    origin: String,
    /// Bit v of grant[s]: the signal s's value v is permitted.
    grant: [u32; SIGNAL_COUNT],
    /// Bit s: a grant names signal s, even with every value withdrawn.
    named: u32,
    third_party_cookies: Option<usize>,
}

#[derive(Clone)]
pub struct Zone {
    rows: Vec<OriginRow>,
    stated: bool,
    attacker_site: Option<String>,
    /// Each arm condition's values as a mask over its signal's value space, resolved at zone creation.
    arm_masks: Vec<Vec<u32>>,
    /// UNFORCED's conditions as masks, resolved the same way.
    unforced_masks: Vec<u32>,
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
    pub answerer: Answerer,
}

impl Decision {
    /// Whether the act may reach its destination itself: never for a re-execution, which the person's record
    /// answers; otherwise where admitted (a tool's act once no identical observed act's record answers it).
    pub fn may_leave(&self) -> bool {
        self.answerer != Answerer::Record && !matches!(self.admitted, Admission::Refused(_))
    }

    /// The grant a widened admission relied on, as solver/recipe.h's grant line: the origin whose row admitted
    /// it, then a `signal=value` pair for each gating signal's value the act holds, sorted by signal name, so a
    /// recipe names a grant by what it permits and never by the table's layout. None for a default arm or a
    /// refusal, which rely on no grant.
    pub fn relied_grant(&self) -> Option<String> {
        let Admission::Widened(origin) = &self.admitted else {
            return None;
        };
        let mut pairs: Vec<(&str, &str)> = ALL_SIGNALS
            .into_iter()
            .filter(|&s| SIGNALS[s as usize].gates)
            .map(|s| {
                (
                    signal_name(s),
                    signal_value_name(s, self.vector[s as usize]),
                )
            })
            .collect();
        pairs.sort_unstable();
        let mut line = origin.clone();
        for (s, v) in pairs {
            line.push_str(&format!(" {s}={v}"));
        }
        Some(line)
    }
}

fn signal_named(name: &str) -> Option<usize> {
    SIGNALS.iter().position(|s| s.name == name)
}

/// Each condition's values as a mask over its signal's value space; asserts each names values of that space.
fn condition_masks(when: &[(Signal, &[&str])]) -> Vec<u32> {
    when.iter()
        .map(|&(signal, values)| {
            let mask = values.iter().fold(0u32, |m, v| {
                let i = value_index(&SIGNALS[signal as usize], v)
                    .expect("an egress condition names a value outside its signal's space, so it never holds");
                m | 1 << i
            });
            assert!(mask != 0, "an egress condition names no value");
            mask
        })
        .collect()
}

/// Asserts the registry, the arms and UNFORCED against each other (what a grant is keyed by, and what a refusal
/// names), answering the arms' condition masks and UNFORCED's.
fn registry_check() -> (Vec<Vec<u32>>, Vec<u32>) {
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
            s.gates
                || s.values.len() == 1
                || ARMS
                    .iter()
                    .any(|a| a.when.iter().any(|&(c, _)| c as usize == i)),
            "an egress signal that does not gate and that no default arm reads has more than one value, so it \
             decides nothing"
        );
        for v in s.never.iter().chain(s.default_only) {
            assert!(
                s.gates && value_index(s, v).is_some(),
                "a never-permitted or default-only value is outside its signal's space"
            );
        }
    }
    assert!(
        UNFORCED.iter().all(|&(c, _)| SIGNALS[c as usize].gates),
        "an unforced-run condition names a signal no grant can name, so its refusal names nothing to widen"
    );
    let arms = ARMS
        .iter()
        .map(|arm| {
            assert!(
                !arm.when.is_empty(),
                "a default egress arm states no condition, so it would admit every request"
            );
            condition_masks(arm.when)
        })
        .collect();
    (arms, condition_masks(&UNFORCED))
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

/// The destination signal's value index for Fetch §2.2.5 Requests' destination `d`.
fn destination_index(d: &str) -> usize {
    if destination_script_like(d) {
        0
    } else if destination_subresource(d) {
        1
    } else {
        2
    }
}

/// The destination signal's value for Fetch §2.2.5 Requests' destination `d`, as the egress decision computes it.
pub fn destination_signal(d: &str) -> &'static str {
    SIGNALS[Signal::Destination as usize].values[destination_index(d)]
}

impl Zone {
    /// A zone with an unstated, empty table and no attacker site. Asserts the registry and the default arms.
    pub fn new() -> Zone {
        let (arm_masks, unforced_masks) = registry_check();
        Zone {
            rows: Vec::new(),
            stated: false,
            attacker_site: None,
            arm_masks,
            unforced_masks,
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

    /// The table as `state_row` takes it back: per origin, each signal a grant names with the values it
    /// permits there, then the site setting where one is held.
    pub fn table(&self) -> Vec<(String, &'static str, Vec<&'static str>)> {
        let mut rows = Vec::new();
        for r in &self.rows {
            for (s, decl) in SIGNALS.iter().enumerate() {
                let values: Vec<&'static str> = (0..decl.values.len())
                    .filter(|&v| r.grant[s] & (1 << v) != 0)
                    .map(|v| decl.values[v])
                    .collect();
                if !values.is_empty() {
                    rows.push((r.origin.clone(), decl.name, values));
                }
            }
            if let Some(v) = r.third_party_cookies {
                rows.push((
                    r.origin.clone(),
                    THIRD_PARTY_COOKIES,
                    vec![THIRD_PARTY_COOKIES_VALUES[v]],
                ));
            }
        }
        rows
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
        v[Signal::Role as usize] = match f.asker {
            Asker::Instance(role) => role as usize,
            Asker::PersonSend => SEND_ROLE,
        };
        v[Signal::Destination as usize] = destination_index(f.destination);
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

    /// Per signal of `v`: whether it gates and `row` does not permit its value.
    fn unpermitted_in(row: Option<&OriginRow>, v: &Vector) -> [bool; SIGNAL_COUNT] {
        ALL_SIGNALS.map(|s| {
            SIGNALS[s as usize].gates
                && !row.is_some_and(|r| r.grant[s as usize] & (1 << v[s as usize]) != 0)
        })
    }

    /// The gating signals of `f` whose value the table does not permit at its URL's origin, in registry order:
    /// what a grant at that origin adds before `f` may leave by a widening, each with the index of the value `f`
    /// holds in its value space.
    pub fn unpermitted(
        &self,
        f: &Facts<'_>,
    ) -> Result<Vec<(Signal, usize)>, crate::egress_url::NoAddress> {
        let url = EgressUrl::read(f.url)?;
        let v = self.signal_vector(f, &url);
        let missing = Zone::unpermitted_in(self.row_of(&url.origin), &v);
        Ok(ALL_SIGNALS
            .into_iter()
            .filter(|&s| missing[s as usize])
            .map(|s| (s, v[s as usize]))
            .collect())
    }

    fn holds(when: &[(Signal, &[&str])], masks: &[u32], v: &Vector) -> bool {
        when.iter()
            .zip(masks)
            .all(|(&(s, _), &mask)| mask & (1 << v[s as usize]) != 0)
    }

    /// Who answers an act of vector `v`: the role decides whose instance it is, and only a solving instance's
    /// statement of its own facts parts its re-executions of the person's world from the tool's own acts.
    fn answerer(&self, v: &Vector) -> Answerer {
        if v[Signal::Role as usize] == Role::Person as usize {
            Answerer::Person
        } else if v[Signal::Role as usize] == SEND_ROLE {
            Answerer::Send
        } else if Zone::holds(&UNFORCED, &self.unforced_masks, v) {
            Answerer::Record
        } else {
            Answerer::Tool
        }
    }

    /// The firing decision for one request: who answers it, and whether it is admitted. The address is the
    /// untrusted engine's statement, so one this zone's URL parser refuses is refused here, with the parser's
    /// error, and the caller answers the request with a network error: the request does not leave.
    pub fn decide(&self, f: &Facts<'_>) -> Result<Decision, crate::egress_url::NoAddress> {
        let url = EgressUrl::read(f.url)?;
        let vector = self.signal_vector(f, &url);
        let answerer = self.answerer(&vector);
        let decided = |admitted| {
            Ok(Decision {
                vector,
                admitted,
                answerer,
            })
        };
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
        if let Some(a) =
            (0..ARMS.len()).find(|&a| Zone::holds(ARMS[a].when, &self.arm_masks[a], &vector))
        {
            return decided(Admission::Default(a, ARMS[a].why));
        }
        debug_assert!(
            self.stated,
            "the firing question was asked before the host stated its per-origin egress table, so this refusal would \
             read as a policy the person set"
        );
        let row = self.row_of(&url.origin);
        let unpermitted = Zone::unpermitted_in(row, &vector);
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
        // The refusal names the first unforced-run condition this act fails whose value the origin does not permit
        // either: the stated fact that makes it the tool's own. Otherwise the first unanswered row in registry order.
        for (&(s, _), &mask) in UNFORCED.iter().zip(&self.unforced_masks) {
            if mask & (1 << vector[s as usize]) == 0 && unpermitted[s as usize] {
                return decided(Admission::Refused(s));
            }
        }
        decided(Admission::Refused(ALL_SIGNALS[first]))
    }

    /// A cross-document act (HTML §9.3.3 Posting messages, a cross-agent operation) of an instance of `role`,
    /// judged by the same rule as a fetch: the receiving instance's serialized origin, the sending timeline's
    /// marks and the acting document's record.
    pub fn decide_cross_document(
        &self,
        role: Role,
        target_origin: &str,
        marks: Marks,
        doc: DocRecord,
    ) -> Result<Decision, crate::egress_url::NoAddress> {
        // It carries no address, so its URL is the receiving document's origin; an opaque origin, which no widening
        // can name, is asked as about:blank's.
        let url = if target_origin.contains("://") {
            format!("{target_origin}/")
        } else {
            String::from("about:blank")
        };
        self.decide(&Facts {
            asker: role.into(),
            url: &url,
            destination: "",
            provenance: marks.provenance,
            doc,
            pinned: marks.pinned,
            actor: Actor::Page,
            driven: marks.driven,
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

    /// An act on the page's own unforced run in instance `role`: derived from an observed document, unpinned,
    /// undriven, with every part concrete.
    fn own_act<'a>(role: Role, destination: &'a str) -> Facts<'a> {
        Facts {
            asker: role.into(),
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

    fn decided(zone: &Zone, f: &Facts<'_>) -> Decision {
        zone.decide(f).expect("the address parses")
    }

    /// The unconfigured default sends the person's instance's act, whatever kind of act it is; a solving
    /// instance's act on the unforced run is answered from the person's record and never leaves; the tool's own
    /// act is refused, naming the stated fact that makes it the tool's, until the person widens the origin; a
    /// part with no example never leaves, widened or not.
    #[test]
    fn the_default_sends_the_person_own_act_only() {
        let mut zone = Zone::new();
        zone.stated();
        for d in ["", "document", "iframe", "script", "image", "style"] {
            let person = decided(&zone, &own_act(Role::Person, d));
            assert!(matches!(person.admitted, Admission::Default(1, _)));
            assert_eq!(person.answerer, Answerer::Person);
            let replay = decided(&zone, &own_act(Role::Solving, d));
            assert_eq!(
                replay.answerer,
                Answerer::Record,
                "`{d}` re-executes the person's act"
            );
            assert!(!replay.may_leave());
        }
        let composed = Facts {
            actor: Actor::Tool,
            ..own_act(Role::Solving, "document")
        };
        let d = decided(&zone, &composed);
        assert_eq!(
            (d.answerer, d.admitted),
            (Answerer::Tool, Admission::Refused(Signal::Actor)),
            "a load the zone composes for a solving world is the tool's own act"
        );
        let forced = Facts {
            provenance: Reach::Forced,
            ..own_act(Role::Solving, "iframe")
        };
        let unknown = Facts {
            address: Bytes::Unknown,
            ..own_act(Role::Person, "")
        };
        let d = decided(&zone, &forced);
        assert_eq!(d.answerer, Answerer::Tool);
        assert_eq!(d.admitted, Admission::Refused(Signal::Provenance));
        assert_eq!(
            decided(&zone, &unknown).admitted,
            Admission::Refused(Signal::Bytes)
        );
        zone.widen(ORIGIN);
        assert_eq!(
            decided(&zone, &forced).admitted,
            Admission::Widened(ORIGIN.to_owned())
        );
        assert_eq!(
            decided(&zone, &forced).relied_grant().as_deref(),
            Some(
                "https://app.test actor=page bytes=concrete cookies=yes destination=value \
                 doc-reach=observed header-authority=unknown lineage=unknown method=GET \
                 provenance=forced reaches=another-party url-authority=unknown witness=unpinned"
            ),
            "a widened admission names its origin and every gating value it held, by signal name"
        );
        assert_eq!(
            decided(&zone, &own_act(Role::Person, "")).relied_grant(),
            None
        );
        assert!(!decided(&zone, &own_act(Role::Solving, "")).may_leave());
        assert_eq!(
            decided(&zone, &unknown).admitted,
            Admission::Refused(Signal::Bytes)
        );
        assert!(zone.unwiden(ORIGIN));
        assert_eq!(
            decided(&zone, &forced).admitted,
            Admission::Refused(Signal::Provenance)
        );
    }

    /// The person's send leaves with any method and with credentials under the unconfigured default, unless a part has no
    /// bytes; the same request of an instance of either role is no send, so a solving instance's is refused.
    #[test]
    fn a_persons_send_is_no_instances() {
        let mut zone = Zone::new();
        zone.stated();
        let forced_post = |asker: Asker| Facts {
            asker,
            provenance: Reach::Forced,
            driven: Driven::Driven,
            body: Body::Example,
            method: "POST",
            ..own_act(Role::Solving, "")
        };
        let d = decided(&zone, &forced_post(Asker::PersonSend));
        assert_eq!(d.answerer, Answerer::Send);
        assert!(d.may_leave() && matches!(d.admitted, Admission::Default(2, _)));
        assert_eq!(d.relied_grant(), None);
        let unfilled = Facts {
            body: Body::Unknown,
            ..forced_post(Asker::PersonSend)
        };
        assert_eq!(
            decided(&zone, &unfilled).admitted,
            Admission::Refused(Signal::Bytes)
        );
        for role in [Role::Person, Role::Solving] {
            let d = decided(&zone, &forced_post(role.into()));
            assert_ne!(d.answerer, Answerer::Send, "{role:?}");
            assert_eq!(d.may_leave(), role == Role::Person);
        }
        zone.widen(ORIGIN);
        assert!(!decided(&zone, &forced_post(Role::Solving.into())).may_leave());
    }

    /// Over every value the asking engine can state about its act (provenance, witness, drive, the parts'
    /// classes) beside every record the zone keeps of the asking document, and every host-stamped fact: whether an
    /// act may reach another party is decided by the role, the origin and the person's grant there. A stated value
    /// only chooses among what those already allow: a person's act leaves unless a part has no bytes, and a solving
    /// instance's act leaves only where the person granted its origin or it reaches the attacker site.
    #[test]
    fn no_stated_fact_widens_what_leaves() {
        let mut unconfigured = Zone::new();
        unconfigured.stated();
        let mut widened = Zone::new();
        widened.stated();
        widened.widen(ORIGIN);
        let mut forced_only = Zone::new();
        forced_only.stated();
        forced_only.widen(ORIGIN);
        for v in ["observed", "derived"] {
            forced_only.permit(ORIGIN, "provenance", v, false);
        }
        for z in [&mut unconfigured, &mut widened, &mut forced_only] {
            z.set_attacker_site(Some("attacker.test"));
        }
        let zones = [&unconfigured, &widened, &forced_only];
        let reaches = [Reach::Observed, Reach::Derived, Reach::Forced];
        let mut records = Vec::new();
        for reach in reaches {
            for driven in [false, true] {
                for pinned in [false, true] {
                    // The zone's own record invariant: `observed` carries neither mark.
                    if reach != Reach::Observed || (!driven && !pinned) {
                        records.push(DocRecord {
                            reach,
                            driven,
                            pinned,
                        });
                    }
                }
            }
        }
        let header_lists: [Option<&[Bytes]>; 2] = [None, Some(&[Bytes::Example])];
        let mut asked = 0usize;
        for (zi, zone) in zones.iter().enumerate() {
            for role in [Role::Person, Role::Solving] {
                for actor in [Actor::Page, Actor::Tool] {
                    for url in ["https://app.test/x", "https://www.attacker.test/x"] {
                        let attacker = url.contains("attacker");
                        for method in ["GET", "POST"] {
                            for credentialed in [false, true] {
                                for destination in ["", "script"] {
                                    let host =
                                        (role, actor, url, method, credentialed, destination);
                                    for provenance in reaches {
                                        for &doc in &records {
                                            for pinned in
                                                [Pinned::Pinned, Pinned::Unpinned, Pinned::Unstated]
                                            {
                                                for driven in [
                                                    Driven::Driven,
                                                    Driven::Undriven,
                                                    Driven::Unstated,
                                                ] {
                                                    for address in [
                                                        Bytes::Concrete,
                                                        Bytes::Example,
                                                        Bytes::Unknown,
                                                        Bytes::Unstated,
                                                    ] {
                                                        for body in [Body::None, Body::Unknown] {
                                                            for headers in header_lists {
                                                                let f = Facts {
                                                                    asker: role.into(),
                                                                    url,
                                                                    destination,
                                                                    provenance,
                                                                    doc,
                                                                    pinned,
                                                                    actor,
                                                                    driven,
                                                                    address,
                                                                    body,
                                                                    method,
                                                                    credentialed,
                                                                    headers,
                                                                };
                                                                let d = decided(zone, &f);
                                                                asked += 1;
                                                                let no_bytes = address
                                                                    == Bytes::Unknown
                                                                    || body == Body::Unknown;
                                                                assert_eq!(
                                                                    d.answerer == Answerer::Person,
                                                                    role == Role::Person,
                                                                    "the answerer is the person exactly when the zone \
                                                                     stamps the person's role: {host:?}"
                                                                );
                                                                let other_party =
                                                                    d.may_leave() && !attacker;
                                                                match role {
                                                                    Role::Person => assert_eq!(
                                                                        d.may_leave(),
                                                                        !no_bytes,
                                                                        "a person's act leaves unless a part has no \
                                                                         bytes: {host:?}"
                                                                    ),
                                                                    Role::Solving => assert!(
                                                                        !other_party || zi != 0,
                                                                        "a solving instance's act reached another \
                                                                         party at an origin nobody widened: {host:?}"
                                                                    ),
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(asked, 3 * 2 * 2 * 2 * 2 * 2 * 2 * 3 * 9 * 3 * 3 * 4 * 2 * 2);
    }

    /// The typed contract: the person's instance states no forced, driven or pinned act, no document-making act is
    /// `observed`, and an act whose asking documents all carry a mark states it.
    #[test]
    fn stated_marks_answer_to_the_zone_records() {
        let plain = Marks {
            provenance: Reach::Derived,
            driven: Driven::Undriven,
            pinned: Pinned::Unpinned,
        };
        let observed = DocRecord {
            reach: Reach::Observed,
            driven: false,
            pinned: false,
        };
        let forced = DocRecord {
            reach: Reach::Forced,
            driven: true,
            pinned: true,
        };
        assert_eq!(
            marks_contract(Role::Person, Stated::Act, plain, &[observed]),
            Ok(())
        );
        for m in [
            Marks {
                provenance: Reach::Forced,
                ..plain
            },
            Marks {
                driven: Driven::Driven,
                ..plain
            },
            Marks {
                pinned: Pinned::Pinned,
                ..plain
            },
        ] {
            assert!(marks_contract(Role::Person, Stated::Act, m, &[]).is_err());
            assert_eq!(marks_contract(Role::Solving, Stated::Act, m, &[]), Ok(()));
        }
        let seen = Marks {
            provenance: Reach::Observed,
            ..plain
        };
        assert_eq!(
            marks_contract(Role::Solving, Stated::Act, seen, &[]),
            Ok(())
        );
        assert!(marks_contract(Role::Solving, Stated::Document, seen, &[]).is_err());
        assert!(marks_contract(Role::Solving, Stated::Act, seen, &[forced]).is_err());
        assert!(marks_contract(Role::Solving, Stated::Act, plain, &[forced]).is_err());
        assert_eq!(
            marks_contract(Role::Solving, Stated::Act, seen, &[forced, observed]),
            Ok(())
        );
        let all = Marks {
            provenance: Reach::Forced,
            driven: Driven::Driven,
            pinned: Pinned::Pinned,
        };
        assert_eq!(
            marks_contract(Role::Solving, Stated::Act, all, &[forced]),
            Ok(())
        );
        assert_eq!(Marks::of_word("forced,driven,pinned"), Some(all));
        assert_eq!(Marks::of_word("derived,undriven,unpinned"), Some(plain));
        for w in [
            "observed,undriven,unpinned",
            "derived,undriven",
            "derived,undriven,unpinned,x",
            "",
        ] {
            assert_eq!(Marks::of_word(w), None);
        }
    }
}
