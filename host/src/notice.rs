//! The engine's one-way notices (qjs_host_notices), read as untrusted input and handed to the session
//! (session.rs) as what they ask: a `navigable.create` (a navigable whose document another agent cluster
//! hosts), a `navigable.open` (an auxiliary navigable the instance holds), a `windowproxy.post` (HTML §9.3.3
//! Posting messages across instances), a `useractivation.notify` (HTML §6.4.2's activation notification for an
//! ancestor another instance holds), a `world.gone` and the performing instance's `remoteop.*`. A load any of
//! them needs is the zone's fetch, which asks the egress decision as every act does. A presented instance's
//! `history.step` states a history step its document applied, its `history.load` and `history.leave` that a navigation of
//! the page's own went on to another document, and its `history.go` a traversal to one (core/frame/session_history.c),
//! its `unload.checked` that HTML §7.4.2.4's check if unloading is canceled ended for the person's navigation, an
//! instance of the person's world's `quit.checked` that its checks for the person's request to close the browser
//! ended, and the left instance's `unload.done` that the unload of the document the navigation replaced ended.
//!
//! The provision record (core/frame/navigable_notice.h's, `navigable.navigate` or `navigable.swap`: a
//! navigable's document of another agent cluster) shares their grammar and is asked by rendezvous instead
//! (core/frame/navigable_provision.h), so it is read here (`provision_record`) and answered by the session.

use apiclient_window::clipboard::Selection;
use apiclient_zone::document_name::name_parent;
use apiclient_zone::egress_policy::{
    DocRecord, Driven, Marks, Pinned, Reach, Stated, marks_contract,
};
use apiclient_zone::pending::clock_of;

use std::collections::VecDeque;

use apiclient_engine::process::EngineFailure;
use apiclient_view::identity::{Identity, Kind};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use fetch_metadata::Origin;
use url::Url;

use crate::context_menu::Place;
use crate::fetch::DocumentRecord;
use crate::navigation_controller::{Application, Applied};
use crate::permissions_policy::InheritedPolicy;
use crate::registry::{InstanceId, Registry};

/// navigable_notice.h's provision record: the split length, and each field's position in it.
const PROVISION_PARTS: usize = 31;
mod p {
    pub const DOCUMENT: usize = 1;
    pub const ADDRESS: usize = 2;
    pub const PROVENANCE: usize = 4;
    pub const DRIVEN: usize = 5;
    pub const PINNED: usize = 6;
    pub const ISSUER: usize = 7;
    pub const OPENER: usize = 8;
    pub const HELD: usize = 9;
    pub const CLOCK: usize = 10;
    pub const METHOD: usize = 11;
    pub const CONTENT_TYPE: usize = 12;
    pub const BODY: usize = 13;
    pub const SANDBOX_FLAGS: usize = 14;
    pub const TOP_LEVEL_URL: usize = 15;
    pub const PARENT: usize = 16;
    pub const CONTAINER_POLICY: usize = 17;
    pub const ANCESTOR_ORIGINS: usize = 18;
    pub const FRAME_OWNER: usize = 19;
    pub const CSP_SELF_ORIGIN: usize = 20;
    pub const COEP: usize = 21;
    pub const COEP_ENDPOINT: usize = 22;
    pub const COEP_REPORT_ONLY: usize = 23;
    pub const COEP_REPORT_ONLY_ENDPOINT: usize = 24;
    pub const REFERRER_POLICY: usize = 25;
    pub const ABOUT_BASE_URL: usize = 26;
    pub const STATED_TYPE: usize = 27;
    pub const STATED_BODY: usize = 28;
    pub const POLICY: usize = 29;
    pub const POLICY_REPORT_ONLY: usize = 30;
}

/// navigable_notice.h's child record: the split length, and each field's position in it.
const CHILD_PARTS: usize = 8;
mod k {
    pub const CHILD: usize = 1;
    pub const CREATOR: usize = 2;
    pub const CONTAINER_POLICY: usize = 3;
    pub const SANDBOX_FLAGS: usize = 4;
    pub const PROVENANCE: usize = 5;
    pub const DRIVEN: usize = 6;
    pub const PINNED: usize = 7;
}

/// navigable_notice.h's open record: the split length, and each field's position in it.
const OPEN_PARTS: usize = 8;
mod o {
    pub const CHILD: usize = 1;
    pub const CREATOR: usize = 2;
    pub const OPENER: usize = 3;
    pub const SANDBOX_FLAGS: usize = 4;
    pub const PROVENANCE: usize = 5;
    pub const DRIVEN: usize = 6;
    pub const PINNED: usize = 7;
}

/// navigable_notice.h's create record: the split length, and each field's position in it.
const CREATE_PARTS: usize = 31;
mod c {
    pub const CHILD: usize = 1;
    pub const CREATOR: usize = 2;
    pub const ADDRESS: usize = 3;
    pub const TOP_LEVEL_URL: usize = 5;
    pub const CSP_SELF_ORIGIN: usize = 6;
    pub const COEP: usize = 7;
    pub const COEP_ENDPOINT: usize = 8;
    pub const COEP_REPORT_ONLY: usize = 9;
    pub const COEP_REPORT_ONLY_ENDPOINT: usize = 10;
    pub const REFERRER_POLICY: usize = 11;
    pub const PARENT: usize = 12;
    pub const CONTAINER_POLICY: usize = 13;
    pub const ANCESTOR_ORIGINS: usize = 14;
    pub const FRAME_OWNER: usize = 15;
    pub const SANDBOX_FLAGS: usize = 16;
    pub const PROVENANCE: usize = 17;
    pub const GROUP: usize = 18;
    pub const DRIVEN: usize = 19;
    pub const PINNED: usize = 20;
    pub const OPENER: usize = 21;
    pub const CLOCK: usize = 22;
    pub const METHOD: usize = 23;
    pub const CONTENT_TYPE: usize = 24;
    pub const BODY: usize = 25;
    pub const ABOUT_BASE_URL: usize = 26;
    pub const STATED_TYPE: usize = 27;
    pub const STATED_BODY: usize = 28;
    pub const POLICY: usize = 29;
    pub const POLICY_REPORT_ONLY: usize = 30;
}

/// HTML §7.1.5's sandboxed origin browsing context flag, as SANDBOX_FLAGS orders it.
pub const SANDBOXED_ORIGIN: u16 = 1 << 4;

/// HTML §7.1.5 Sandboxing's flags in core/frame/sandboxing.h's order, as a creation sandboxing flag set names
/// them; `none` (SANDBOX_FLAGS_SERIALIZED_NONE) is the empty set.
pub const SANDBOX_FLAGS: [&str; 16] = [
    "sandboxed navigation browsing context flag",
    "sandboxed auxiliary navigation browsing context flag",
    "sandboxed top-level navigation without user activation browsing context flag",
    "sandboxed top-level navigation with user activation browsing context flag",
    "sandboxed origin browsing context flag",
    "sandboxed forms browsing context flag",
    "sandboxed pointer lock browsing context flag",
    "sandboxed scripts browsing context flag",
    "sandboxed automatic features browsing context flag",
    "sandboxed document.domain browsing context flag",
    "sandbox propagates to auxiliary browsing contexts flag",
    "sandboxed modals flag",
    "sandboxed orientation lock browsing context flag",
    "sandboxed presentation browsing context flag",
    "sandboxed downloads browsing context flag",
    "sandboxed custom protocols navigation browsing context flag",
];

/// A flag set's word (§7.1.5's names joined by commas, or `none`) as a mask over SANDBOX_FLAGS; None for a name
/// outside the list.
pub fn sandbox_mask(word: &str) -> Option<u16> {
    if word == "none" {
        return Some(0);
    }
    word.split(',').try_fold(0u16, |m, n| {
        SANDBOX_FLAGS
            .iter()
            .position(|f| *f == n)
            .map(|i| m | (1 << i))
    })
}

/// A mask's word, the inverse of sandbox_mask.
pub fn sandbox_word(mask: u16) -> String {
    if mask == 0 {
        return "none".to_owned();
    }
    let names: Vec<&str> = (0..SANDBOX_FLAGS.len())
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| SANDBOX_FLAGS[i])
        .collect();
    names.join(",")
}

/// A `navigable.create` notice: the child the creating document's agent cannot host, and every fact of HTML
/// §7.1.7's container and §7.3.1.3's create the hosting instance cannot derive.
pub struct Create {
    pub child: String,
    pub creator: String,
    pub address: String,
    pub top_level_url: String,
    pub csp: Vec<u8>,
    pub csp_report_only: Vec<u8>,
    pub csp_self_origin: String,
    pub coep: [String; 4],
    pub referrer_policy: String,
    pub parent: String,
    pub opener: String,
    /// Permissions Policy §9.5's answer for the child's document, None for an auxiliary navigable's (no
    /// container).
    pub container_policy: Option<InheritedPolicy>,
    pub ancestor_origins: String,
    pub frame_owner: String,
    /// `creator` or `new`: the browsing context group the engine creates the navigable in.
    pub group: String,
    /// The engine's statement of the child's creation sandboxing flag set, as a mask.
    pub sandbox: u16,
    pub provenance: Reach,
    pub driven: Driven,
    pub pinned: Pinned,
    /// The creating flow's reply clock (solver/engine.h's engine_notice_clock).
    pub clock: u64,
    /// HTML §7.4.5 step 6: None for a GET, else the POST resource's request content-type and body.
    pub post: Option<(String, Vec<u8>)>,
    pub local: Option<Local>,
}

/// The response an address names by itself, of which no request is made, for a document whose origin is opaque: an
/// iframe srcdoc's (HTML §7.4.5's create navigation params from a srcdoc resource), or a `data:` URL's (Fetch §4.3),
/// which the stating engine decoded, so the zone reads no such format.
pub struct Local {
    /// A srcdoc document's about base URL, its creator's base URL. It decides how the document's relative URLs
    /// resolve and no permission.
    pub about_base_url: Option<String>,
    /// Its Content-Type and body; None for a `data:` URL that names none, a load that failed.
    pub response: Option<(Vec<u8>, Vec<u8>)>,
}

/// The stated response of `address`, from its fields; None for an address that is fetched. `opaque` says whether the
/// document's sandboxing makes its origin opaque, `nested` whether its navigable has a parent.
fn local_response(
    address: &str,
    about_base: &str,
    content_type: Vec<u8>,
    body: Vec<u8>,
    opaque: bool,
    nested: bool,
) -> Result<Option<Local>, &'static str> {
    if content_type.iter().any(|b| matches!(b, b'\r' | b'\n' | 0)) {
        return Err("a stated Content-Type that is no header value");
    }
    let response = (!content_type.is_empty()).then_some((content_type, body));
    let srcdoc = address == "about:srcdoc";
    if !srcdoc && !Url::parse(address, None).is_some_and(|u| u.scheme() == "data") {
        return match (about_base, response) {
            ("-", None) => Ok(None),
            _ => Err("a response for an address that is fetched"),
        };
    }
    // An iframe srcdoc document takes its creator's origin (HTML §7.3.2.1), so it is in the creator's agent, unless
    // its sandboxing makes the origin opaque. Chrome navigates no top-level traversable to a data: URL.
    if !nested || srcdoc && (!opaque || response.is_none()) {
        return Err("a stated response another instance cannot hold");
    }
    let about_base_url = match (about_base, srcdoc) {
        ("-", false) => None,
        (base, true) if Url::parse(base, None).is_some() => Some(base.to_owned()),
        _ => return Err("an about base URL that disagrees with its address"),
    };
    Ok(Some(Local {
        about_base_url,
        response,
    }))
}

/// A `navigable.child` notice: a child navigable (HTML §7.3.1.3) the creating document's agent created and holds,
/// with the engine's statements about it.
pub struct Child {
    pub child: String,
    pub creator: String,
    /// Permissions Policy §9.5's answer the engine states for the child's initial about:blank.
    pub container_policy: InheritedPolicy,
    pub sandbox: u16,
    pub provenance: Reach,
    pub driven: Driven,
    pub pinned: Pinned,
}

/// A `navigable.open` notice: an auxiliary navigable the creating document's agent created and holds (HTML
/// §7.3.1.7 Navigable target names' rules for choosing a navigable), with the engine's statements about it.
pub struct Open {
    pub child: String,
    pub creator: String,
    /// The engine's claim of the opener, a navigable identity or `N`.
    pub opener: String,
    pub sandbox: u16,
    pub provenance: Reach,
    pub driven: Driven,
    pub pinned: Pinned,
}

/// A `navigable.navigate` or `navigable.swap` rendezvous: a navigable's load whose document another agent
/// cluster hosts (`swap` false), or which HTML §7.1.3.2 Browsing context group switches due to opener policy
/// builds in a new browsing context group (`swap` true, a top-level traversable's).
pub struct Provision {
    pub swap: bool,
    pub document: String,
    pub address: String,
    pub provenance: Reach,
    pub driven: Driven,
    pub pinned: Pinned,
    /// HTML §7.4.2.2 Beginning navigation's sourceDocument, by its world name.
    pub issuer: String,
    /// The engine's claim of the opener, a navigable identity or `N`.
    pub opener: String,
    /// The token of the response the zone holds for this load, or None when the zone is to load `address`.
    pub held: Option<String>,
    /// The issuing flow's reply clock (solver/engine.h's engine_notice_clock).
    pub clock: u64,
    /// HTML §7.4.5 step 6 for a load the zone makes: None for a GET, else the POST resource's request
    /// content-type and body.
    pub post: Option<(String, Vec<u8>)>,
    /// HTML §7.1.5's flag set the engine states for the new document, which the zone floors with its own record.
    pub sandbox: u16,
    /// What a nested navigable's container holds, as the navigating instance computed it; None for a top-level
    /// traversable.
    pub nesting: Option<Nesting>,
    /// HTML §7.1.7's clone of the initiator's policy container the load carries.
    pub container: InitiatorContainer,
    pub local: Option<Local>,
}

/// navigable_notice.h's container fields of a provision record, in the create record's grammars.
pub struct InitiatorContainer {
    pub csp: Vec<u8>,
    pub csp_report_only: Vec<u8>,
    pub csp_self_origin: String,
    pub coep: [String; 4],
    pub referrer_policy: String,
}

/// navigable_notice.h's nesting fields of a nested navigable's provision record, each in the create record's
/// grammar.
pub struct Nesting {
    /// HTML §8.1.3.1's top-level creation URL the navigable's creation gave it.
    pub top_level_url: String,
    /// HTML §7.3.1.3's parent navigable, a navigable identity.
    pub parent: String,
    /// Permissions Policy §9.5's answer for the container and the new document's origin.
    pub container_policy: InheritedPolicy,
    pub ancestor_origins: String,
    pub frame_owner: String,
}

/// solver/route_seed.h's `document.seed` record: the address HTML §7.4.4's URL and history update steps moved
/// the issuing document to without a load, with the declaring flow's marks.
pub struct RouteSeed {
    pub address: Url,
    pub provenance: Reach,
    pub driven: Driven,
    pub pinned: Pinned,
    /// The zone's own record of the declaring document, never the engine's claim about it.
    pub issuer: DocumentRecord,
    /// The finding whose attack claims the server answers `address` with the issuing document, or None for an address
    /// the page declared.
    pub finding: Option<Identity>,
}

/// What a notice asks of the session beyond this instance.
pub enum Effect {
    None,
    Create(Box<Create>),
    Child(Box<Child>),
    Open(Box<Open>),
    /// `document.seed`: an address the page declared one of its pages, judged by its issuer's record.
    Seed(Box<RouteSeed>),
    /// `windowproxy.post`, `windowproxy.load`, `windowproxy.resize`, `messageport.post` or `messageport.close`: the
    /// routed record (the notice up to its clock), the target
    /// document, the sending timeline's world vector and marks, the sending document named by that world, and the
    /// posting flow's clock.
    Post {
        record: String,
        target: String,
        world: String,
        marks: String,
        sender: String,
        clock: u64,
    },
    /// `useractivation.notify`: HTML §6.4.2's activation notification for the parent navigable's document
    /// `target`, routed as a post is, with the child navigable's document the sending instance holds under it
    /// and the document the activation triggering input event was dispatched in.
    Activation {
        record: String,
        target: String,
        world: String,
        marks: String,
        sender: String,
        child: String,
        activated: String,
        clock: u64,
    },
    /// `world.gone`: a world of this instance every peer may release.
    WorldGone(String),
    /// `clipboard.write` or `selection.write`: the text a copy or a cut of the person's puts on their clipboard, or what
    /// they selected and X11's PRIMARY holds, which the zone writes for such an act alone (clipboard_access.rs).
    ClipboardWrite(Selection, String),
    /// `contextmenu`: a right click the page left alone, whose menu the window opens for such an act alone.
    ContextMenu(Place),
    /// `cursor`: what the pointer looks like over a document, whose record page_cursor.rs reads.
    Cursor(String),
    /// `person.act`: an act of the person this instance's world states it performed, which the zone relays to the
    /// instance re-executing that world only as one it handed (attest_person_act).
    PersonAct(PersonActNotice),
    /// `world.parked`: a foreign world a park of this instance carried to its residue, by its vector.
    WorldParked(String),
    /// `remoteop.answer`: a completion one of this instance's timelines produced for the operation the zone
    /// handed it under `token`, with that timeline's world and marks, the completion relayed unread.
    RemoteAnswer {
        token: String,
        world: String,
        marks: String,
        clock: u64,
        completion: String,
    },
    /// `remoteop.exhausted`: no timeline of this instance will answer the operation under `token` again.
    RemoteExhausted(String),
    /// `remoteop.retracted`: this instance hands the operation under `token` back unanswered.
    RemoteRetracted(String),
    /// `history.step`: a history step the presented document applied, its distance from the current step, and
    /// the target entry's URL (a serialized URL).
    /// `history.entry`: what the traversable's current entry keeps for the next document there.
    HistoryEntry(String),
    HistoryStep {
        step: Applied,
        delta: i64,
        url: String,
    },
    /// `history.load`: `document` became the presented traversable's active one by a navigation of the page's own
    /// (core/frame/session_history.c's session_history_document_navigated).
    HistoryLoad {
        handling: Application,
        document: String,
        url: String,
    },
    /// `history.go`: the presented page traverses the history by that many steps, to an entry its document did not make.
    HistoryGo(i32),
    /// `history.leave`: a navigation of the presented page's own replaced its document by `document`, which the zone
    /// seated in another instance.
    HistoryLeave {
        handling: Application,
        document: String,
    },
    /// `navigation.restart`: the presented document's active entry is no longer one the address the person entered is a
    /// fragment of (Chromium's RestartCrossDocument).
    NavigationRestart,
    /// `proof.ran`: the page received the marker of the proof the person opened in it.
    ProofRan,
    /// `unload.checked <status>`: the check if unloading is canceled the person's navigation handed the presented
    /// instance ended, with "continue" or, where the person did not confirm its unload prompt,
    /// "canceled-by-beforeunload" (`canceled`).
    UnloadChecked {
        canceled: bool,
    },
    /// `quit.checked <status>`: the checks if unloading is canceled the person's request to close the browser handed
    /// an instance of the person's world ended, with "continue", or "canceled-by-beforeunload" where the person did
    /// not confirm an unload prompt (`canceled`).
    QuitChecked {
        canceled: bool,
    },
    /// `unload.done`: HTML §7.5.9's unload a document and its descendants, run for the document the person's
    /// navigation replaced, ended.
    UnloadDone,
}

fn reach_of(w: &str) -> Option<Reach> {
    Some(match w {
        "observed" => Reach::Observed,
        "derived" => Reach::Derived,
        "forced" => Reach::Forced,
        _ => return None,
    })
}

fn driven_of(w: &str) -> Option<Driven> {
    Some(match w {
        "driven" => Driven::Driven,
        "undriven" => Driven::Undriven,
        _ => return None,
    })
}

fn pinned_of(w: &str) -> Option<Pinned> {
    Some(match w {
        "pinned" => Pinned::Pinned,
        "unpinned" => Pinned::Unpinned,
        _ => return None,
    })
}

/// The typed contract over marks instance `at` stated about its own act of `act`'s kind (egress_policy.rs's
/// marks_contract), against the role the zone stamps on it and its records of the acting documents; an Err is
/// the instance's bad message.
pub fn stated_marks(
    reg: &Registry,
    at: InstanceId,
    act: Stated,
    m: Marks,
    docs: &[DocRecord],
    line: &str,
) -> Result<(), EngineFailure> {
    marks_contract(reg.role(at), act, m, docs)
        .map_err(|why| EngineFailure(format!("{why}: {line:?}")))
}

/// HTML §7.4.5 step 6's request of a record's method, content-type and body fields: None for a GET, the POST
/// resource otherwise; Err names what is wrong.
fn post_of(method: &str, ctype: &str, body: &str) -> Result<Option<(String, Vec<u8>)>, String> {
    match (method, ctype, body) {
        ("GET", "", "-") => Ok(None),
        ("POST", ctype, body) if !ctype.is_empty() && body != "-" => STANDARD
            .decode(body)
            .map(|b| Some((ctype.to_owned(), b)))
            .map_err(|e| format!("a POST body that is not base64 ({e})")),
        _ => Err("a method and body that are no §7.4.5 step 6 request".to_owned()),
    }
}

fn parse_create(f: &[&str], line: &str) -> Result<Create, EngineFailure> {
    let bad =
        |what: &str| EngineFailure(format!("a navigable.create notice states {what}: {line:?}"));
    if f.len() != CREATE_PARTS {
        return Err(bad(&format!(
            "{} fields where the record has {CREATE_PARTS}",
            f.len()
        )));
    }
    let b64 = |i: usize, what: &str| {
        STANDARD
            .decode(f[i])
            .map_err(|e| bad(&format!("a {what} that is not base64 ({e})")))
    };
    let post = post_of(f[c::METHOD], f[c::CONTENT_TYPE], f[c::BODY]).map_err(|e| bad(&e))?;
    if f[c::CHILD].is_empty() || f[c::CREATOR].is_empty() || f[c::ADDRESS].is_empty() {
        return Err(bad("an empty child, creator or address"));
    }
    let sandbox = sandbox_mask(f[c::SANDBOX_FLAGS])
        .ok_or_else(|| bad("a creation sandboxing flag set outside §7.1.5's flags"))?;
    let local = local_response(
        f[c::ADDRESS],
        f[c::ABOUT_BASE_URL],
        b64(c::STATED_TYPE, "stated Content-Type")?,
        b64(c::STATED_BODY, "stated body")?,
        sandbox & SANDBOXED_ORIGIN != 0,
        f[c::PARENT] != "u",
    )
    .map_err(&bad)?;
    if local.is_some() && post.is_some() {
        return Err(bad("a request for a stated response"));
    }
    let container_policy = InheritedPolicy::parse(f[c::CONTAINER_POLICY])
        .map_err(|why| bad(&format!("a container permissions policy with {why}")))?;
    // HTML §7.3.1.3: a child navigable has a parent and a container, an auxiliary one neither.
    if (f[c::PARENT] == "u") != container_policy.is_none() {
        return Err(bad(
            "a parent and a container permissions policy that disagree",
        ));
    }
    if f[c::PARENT] != "u" && !matches!(navigable_identity(f[c::PARENT]), Ok(Some(_))) {
        return Err(bad("a parent that is not a navigable identity"));
    }
    if !matches!(f[c::GROUP], "creator" | "new") {
        return Err(bad(
            "a browsing context group that is neither `creator` nor `new`",
        ));
    }
    Ok(Create {
        child: f[c::CHILD].to_owned(),
        creator: f[c::CREATOR].to_owned(),
        address: f[c::ADDRESS].to_owned(),
        top_level_url: f[c::TOP_LEVEL_URL].to_owned(),
        csp: b64(c::POLICY, "CSP list")?,
        csp_report_only: b64(c::POLICY_REPORT_ONLY, "report-only CSP list")?,
        csp_self_origin: f[c::CSP_SELF_ORIGIN].to_owned(),
        coep: [
            f[c::COEP].to_owned(),
            f[c::COEP_ENDPOINT].to_owned(),
            f[c::COEP_REPORT_ONLY].to_owned(),
            f[c::COEP_REPORT_ONLY_ENDPOINT].to_owned(),
        ],
        referrer_policy: f[c::REFERRER_POLICY].to_owned(),
        parent: f[c::PARENT].to_owned(),
        opener: f[c::OPENER].to_owned(),
        container_policy,
        ancestor_origins: f[c::ANCESTOR_ORIGINS].to_owned(),
        frame_owner: f[c::FRAME_OWNER].to_owned(),
        group: f[c::GROUP].to_owned(),
        sandbox,
        provenance: reach_of(f[c::PROVENANCE]).ok_or_else(|| bad("an unknown provenance"))?,
        driven: driven_of(f[c::DRIVEN]).ok_or_else(|| bad("an unknown drive mark"))?,
        pinned: pinned_of(f[c::PINNED]).ok_or_else(|| bad("an unknown witness mark"))?,
        clock: clock_of(f[c::CLOCK]).ok_or_else(|| bad("a clock that is not a count"))?,
        post,
        local,
    })
}

fn parse_child(f: &[&str], line: &str) -> Result<Child, EngineFailure> {
    let bad =
        |what: &str| EngineFailure(format!("a navigable.child notice states {what}: {line:?}"));
    if f.len() != CHILD_PARTS {
        return Err(bad(&format!(
            "{} fields where the record has {CHILD_PARTS}",
            f.len()
        )));
    }
    if f[k::CHILD].is_empty() || f[k::CREATOR].is_empty() {
        return Err(bad("an empty child or creator"));
    }
    // HTML §7.3.1.3: a child navigable has a container, so §9.5 was asked of one.
    let container_policy = InheritedPolicy::parse(f[k::CONTAINER_POLICY])
        .map_err(|why| bad(&format!("a container permissions policy with {why}")))?
        .ok_or_else(|| bad("no container for a child navigable"))?;
    Ok(Child {
        child: f[k::CHILD].to_owned(),
        creator: f[k::CREATOR].to_owned(),
        container_policy,
        sandbox: sandbox_mask(f[k::SANDBOX_FLAGS])
            .ok_or_else(|| bad("a creation sandboxing flag set outside §7.1.5's flags"))?,
        provenance: reach_of(f[k::PROVENANCE]).ok_or_else(|| bad("an unknown provenance"))?,
        driven: driven_of(f[k::DRIVEN]).ok_or_else(|| bad("an unknown drive mark"))?,
        pinned: pinned_of(f[k::PINNED]).ok_or_else(|| bad("an unknown witness mark"))?,
    })
}

fn parse_open(f: &[&str], line: &str) -> Result<Open, EngineFailure> {
    let bad =
        |what: &str| EngineFailure(format!("a navigable.open notice states {what}: {line:?}"));
    if f.len() != OPEN_PARTS {
        return Err(bad(&format!(
            "{} fields where the record has {OPEN_PARTS}",
            f.len()
        )));
    }
    if f[o::CHILD].is_empty() || f[o::CREATOR].is_empty() || f[o::OPENER].is_empty() {
        return Err(bad("an empty child, creator or opener"));
    }
    Ok(Open {
        child: f[o::CHILD].to_owned(),
        creator: f[o::CREATOR].to_owned(),
        opener: f[o::OPENER].to_owned(),
        sandbox: sandbox_mask(f[o::SANDBOX_FLAGS])
            .ok_or_else(|| bad("a creation sandboxing flag set outside §7.1.5's flags"))?,
        provenance: reach_of(f[o::PROVENANCE]).ok_or_else(|| bad("an unknown provenance"))?,
        driven: driven_of(f[o::DRIVEN]).ok_or_else(|| bad("an unknown drive mark"))?,
        pinned: pinned_of(f[o::PINNED]).ok_or_else(|| bad("an unknown witness mark"))?,
    })
}

/// A rendezvous op read as the provision record it is, or None for an op of another verb; an Err is a record
/// outside the engine's grammar.
pub fn provision_record(op: &str) -> Result<Option<Provision>, EngineFailure> {
    let f: Vec<&str> = op.split('\t').collect();
    if f[0] != "navigable.navigate" && f[0] != "navigable.swap" {
        return Ok(None);
    }
    parse_provision(&f, op).map(Some)
}

fn parse_provision(f: &[&str], line: &str) -> Result<Provision, EngineFailure> {
    let bad = |what: &str| EngineFailure(format!("a {} record states {what}: {line:?}", f[0]));
    if f.len() != PROVISION_PARTS {
        return Err(bad(&format!(
            "{} fields where the record has {PROVISION_PARTS}",
            f.len()
        )));
    }
    if [p::DOCUMENT, p::ADDRESS, p::ISSUER, p::OPENER, p::HELD]
        .iter()
        .any(|&i| f[i].is_empty())
    {
        return Err(bad(
            "an empty document, address, issuer, opener or held token",
        ));
    }
    // A held response's load is the zone's own record, so its record restates no request.
    let (held, post) = match f[p::HELD] {
        "-" => (
            None,
            post_of(f[p::METHOD], f[p::CONTENT_TYPE], f[p::BODY]).map_err(|e| bad(&e))?,
        ),
        token => {
            if (f[p::METHOD], f[p::CONTENT_TYPE], f[p::BODY]) != ("-", "", "-") {
                return Err(bad("a request beside a held response"));
            }
            (Some(token.to_owned()), None)
        }
    };
    let container_policy = InheritedPolicy::parse(f[p::CONTAINER_POLICY])
        .map_err(|why| bad(&format!("a container permissions policy with {why}")))?;
    // HTML §7.3.1.3: a nested navigable has a parent and a container; a top-level traversable states each
    // nesting field's word for none, and §7.1.3.2 swaps only a top-level one.
    let nesting = match (f[p::PARENT], container_policy) {
        ("u", None) => {
            if (
                f[p::TOP_LEVEL_URL],
                f[p::ANCESTOR_ORIGINS],
                f[p::FRAME_OWNER],
            ) != ("-", "none", "-,-")
            {
                return Err(bad(
                    "a top-level traversable's nesting fields other than their words for none",
                ));
            }
            None
        }
        (parent, Some(policy))
            if parent != "u" && f[p::TOP_LEVEL_URL] != "-" && f[0] != "navigable.swap" =>
        {
            Some(Nesting {
                top_level_url: f[p::TOP_LEVEL_URL].to_owned(),
                parent: parent.to_owned(),
                container_policy: policy,
                ancestor_origins: f[p::ANCESTOR_ORIGINS].to_owned(),
                frame_owner: f[p::FRAME_OWNER].to_owned(),
            })
        }
        _ => {
            return Err(bad(
                "a parent, container permissions policy and top-level creation URL that disagree",
            ));
        }
    };
    let b64 = |i: usize, what: &str| {
        STANDARD
            .decode(f[i])
            .map_err(|e| bad(&format!("a {what} that is not base64 ({e})")))
    };
    let container = InitiatorContainer {
        csp: b64(p::POLICY, "CSP list")?,
        csp_report_only: b64(p::POLICY_REPORT_ONLY, "report-only CSP list")?,
        csp_self_origin: f[p::CSP_SELF_ORIGIN].to_owned(),
        coep: [
            f[p::COEP].to_owned(),
            f[p::COEP_ENDPOINT].to_owned(),
            f[p::COEP_REPORT_ONLY].to_owned(),
            f[p::COEP_REPORT_ONLY_ENDPOINT].to_owned(),
        ],
        referrer_policy: f[p::REFERRER_POLICY].to_owned(),
    };
    let sandbox = sandbox_mask(f[p::SANDBOX_FLAGS])
        .ok_or_else(|| bad("a sandboxing flag set outside §7.1.5's flags"))?;
    let local = local_response(
        f[p::ADDRESS],
        f[p::ABOUT_BASE_URL],
        b64(p::STATED_TYPE, "stated Content-Type")?,
        b64(p::STATED_BODY, "stated body")?,
        sandbox & SANDBOXED_ORIGIN != 0,
        nesting.is_some(),
    )
    .map_err(&bad)?;
    if local.is_some() && (post.is_some() || held.is_some()) {
        return Err(bad("a request or a held response beside a stated one"));
    }
    Ok(Provision {
        swap: f[0] == "navigable.swap",
        document: f[p::DOCUMENT].to_owned(),
        address: f[p::ADDRESS].to_owned(),
        provenance: reach_of(f[p::PROVENANCE]).ok_or_else(|| bad("an unknown provenance"))?,
        driven: driven_of(f[p::DRIVEN]).ok_or_else(|| bad("an unknown drive mark"))?,
        pinned: pinned_of(f[p::PINNED]).ok_or_else(|| bad("an unknown witness mark"))?,
        issuer: f[p::ISSUER].to_owned(),
        opener: f[p::OPENER].to_owned(),
        held,
        clock: clock_of(f[p::CLOCK]).ok_or_else(|| bad("a clock that is not a count"))?,
        post,
        sandbox,
        nesting,
        container,
        local,
    })
}

/// A navigable identity (core/frame/remote_object.c's nav_encode: `W`, then each field base64 and terminated
/// by `.`, the document's world name first and its origin second) read as the document and origin it names;
/// None for remote_object.h's `N`. Err for a token outside that grammar.
pub fn navigable_identity(token: &str) -> Result<Option<(String, String)>, String> {
    if token == "N" {
        return Ok(None);
    }
    let parts: Vec<&str> = token.strip_prefix('W').unwrap_or("").split('.').collect();
    let field = |b: &str| {
        STANDARD
            .decode(b)
            .ok()
            .and_then(|v| String::from_utf8(v).ok())
            .ok_or_else(|| {
                format!("the navigable identity {token:?} holds a field that is not base64 UTF-8")
            })
    };
    if !token.starts_with('W') || parts.len() < 3 || parts.last() != Some(&"") {
        return Err(format!(
            "the navigable identity {token:?} is not nav_encode's `W` and '.'-terminated fields"
        ));
    }
    Ok(Some((field(parts[0])?, field(parts[1])?)))
}

/// One MessagePort a `windowproxy.post` record transferred (core/events/message_port.c's
/// message_port_holder_ship): the pair name, and whether the sending instance kept the pair's other end.
#[derive(Debug, PartialEq, Eq)]
pub struct ShippedPort {
    pub pair: String,
    pub entangled: bool,
}

/// The ports field of a routed `windowproxy.post` record, its last: `-`, or each transferred port as
/// `<16 hex>.<k>:<e|n>:<base64 messages separated by ';'>`, joined by ','. Port k names pair `<id>.<k>`, one
/// record id for all of them. None for a field outside that grammar.
pub fn post_ports(record: &str) -> Option<Vec<ShippedPort>> {
    let field = record.rsplit('\t').next()?;
    if field == "-" {
        return Some(Vec::new());
    }
    let mut out = Vec::new();
    let mut id: Option<&str> = None;
    for (k, one) in field.split(',').enumerate() {
        let mut parts = one.splitn(3, ':');
        let (pair, flag, messages) = (parts.next()?, parts.next()?, parts.next()?);
        let (pid, at) = pair.split_once('.')?;
        let hex = pid.len() == 16 && pid.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if !hex || at != k.to_string() || id.is_some_and(|i| i != pid) {
            return None;
        }
        id = Some(pid);
        let b64 = |m: &str| {
            !m.is_empty()
                && m.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
        };
        if !(messages.is_empty() || messages.split(';').all(b64)) {
            return None;
        }
        let entangled = match flag {
            "e" => true,
            "n" => false,
            _ => return None,
        };
        out.push(ShippedPort {
            pair: pair.to_owned(),
            entangled,
        });
    }
    Some(out)
}

/// The document a world vector's head names (world.c's world_serialize begins `<doc>:<session>:<serial>`), as
/// document-record.js's docRecordWorldDocument reads it; None for a head outside that grammar.
pub fn world_document(world: &str) -> Option<&str> {
    let head = world.split(',').next()?;
    let (rest, serial) = head.rsplit_once(':')?;
    let (doc, session) = rest.rsplit_once(':')?;
    let digits = |w: &str| !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit());
    (!doc.is_empty() && digits(session) && digits(serial)).then_some(doc)
}

/// A `document.seed` notice of instance `at` (solver/route_seed.h), judged by the zone's record of its issuer.
/// §7.4.4's steps only reach an address the document can have its URL rewritten to, and HTML §7.2.5 The History
/// interface refuses a target URL whose scheme, username, password, host or port differ from the document's,
/// so an address of another origin than the issuer's record, or no absolute URL, is a statement no page makes.
fn judge_route_seed(
    reg: &Registry,
    at: InstanceId,
    f: &[&str],
    line: &str,
) -> Result<Effect, EngineFailure> {
    let bad = |what: &str| EngineFailure(format!("a document.seed notice states {what}: {line:?}"));
    if f.len() != 7 {
        return Err(bad(&format!("{} fields where the record has 7", f.len())));
    }
    let finding = match f[6] {
        "" => None,
        id => Some(
            Identity::parse(id)
                .filter(|i| i.kind == Kind::Finding)
                .ok_or_else(|| bad("a claim of no finding"))?,
        ),
    };
    let Some(issuer) = reg.asker(at, f[5]) else {
        declined(
            &format!("document.seed {}", f[1]),
            "blocked-asker:issuer-unprovisioned",
        );
        return Ok(Effect::None);
    };
    let address = Url::parse(f[1], None).ok_or_else(|| bad("an address that is no URL"))?;
    let origin = crate::fetch::origin_of_url(&address);
    if !matches!(origin, Origin::Tuple { .. }) || origin != issuer.record.origin {
        return Err(bad(
            "an address of another origin than its issuer's, which §7.4.4 never moves a document to",
        ));
    }
    let seed = RouteSeed {
        address,
        provenance: reach_of(f[2]).ok_or_else(|| bad("an unknown provenance"))?,
        driven: driven_of(f[3]).ok_or_else(|| bad("an unknown drive mark"))?,
        pinned: pinned_of(f[4]).ok_or_else(|| bad("an unknown witness mark"))?,
        issuer: issuer.record.clone(),
        finding,
    };
    let m = Marks {
        provenance: seed.provenance,
        driven: seed.driven,
        pinned: seed.pinned,
    };
    stated_marks(reg, at, Stated::Document, m, &[issuer.record.record], line)?;
    Ok(Effect::Seed(Box::new(seed)))
}

pub fn declined(notice: &str, token: &str) {
    eprintln!(
        "[host] @DECLINED {}",
        serde_json::json!({"notice": notice, "reason": token})
    );
}

/// A `person.act` notice's fields (engine/host/solver/act_record.c): the act's kind, its document by its creation
/// path below the instance's seed, its target, and its due point and readiness. The detail field is not kept: the
/// zone composes it from its own record of the act.
#[derive(Debug)]
pub struct PersonActNotice {
    pub kind: String,
    pub doc: String,
    pub target: String,
    pub after: String,
    pub readiness: String,
    /// The zone's number of a pointer act, which its detail states back; 0 for any other act.
    pub act: u32,
}

/// The number a pointer act's detail states, None where it states none.
fn act_number(detail: &str) -> Option<u32> {
    let v: serde_json::Value = serde_json::from_str(detail).ok()?;
    u32::try_from(v.get("act")?.as_u64()?)
        .ok()
        .filter(|&n| n != 0)
}

/// Whether `kind` is an act of the person's mouse, whose handed record is found by its number: the moves the page could
/// not observe are stated by none.
fn is_pointer(kind: &str) -> bool {
    matches!(kind, "move" | "press" | "release" | "pointer-leave")
}

/// An act of the person's the zone handed a person's instance: its `person.act` kind, the document it went to (a
/// pointer act's or a wheel's over a child frame, as the zone's hit test routed it; None for an act on the document the
/// instance's own page shows once it performs the act, which the instance names), and its detail as the zone composes it from what it handed (a pointer act's point, a key's fields).
#[derive(Debug)]
pub struct HandedAct {
    pub kind: &'static str,
    pub doc: Option<String>,
    pub detail: String,
    /// The zone's number of a pointer act; 0 for any other act.
    pub act: u32,
}

/// The record relayed to the instance re-executing a person's world for notice `n` of that world's instance, whose
/// documents descend from the seed `seed` and of which `holds` answers whether the instance holds a document: the
/// oldest act in `handed` of the notice's kind and document, with the acts handed before it taken as performing
/// nothing (an act on a document that is no longer active, a move the page could not observe). The kind,
/// document and detail are the zone's; the instance states only what the zone cannot compute, the target's creation
/// name, the act's due point and the readiness it saw, and the target's word must be the one the kind addresses.
/// An act the zone never handed is refused: an engine's statement about itself grants nothing.
pub fn attest_person_act(
    handed: &mut VecDeque<HandedAct>,
    seed: &str,
    holds: impl Fn(&str) -> bool,
    n: &PersonActNotice,
) -> Result<String, String> {
    let name = format!("{seed}{}", n.doc);
    let at = handed.iter().position(|h| {
        h.kind == n.kind
            && h.act == n.act
            && match &h.doc {
                Some(d) => *d == name,
                None => holds(&name),
            }
    });
    let Some(at) = at else {
        let held: Vec<&str> = handed.iter().map(|h| h.kind).collect();
        return Err(format!(
            "the person's world stated a {} on {name:?} that the zone never handed it: it was handed {held:?}, and holds \
             that document: {}",
            n.kind,
            holds(&name)
        ));
    };
    let word = match n.kind.as_str() {
        "move" | "press" | "release" | "wheel" => None,
        "key" | "command" | "pointer-leave" => Some("document"),
        _ => Some("window"),
    };
    let targets_word = n.target == "document" || n.target == "window";
    if word.is_some_and(|w| w != n.target) || (word.is_none() && targets_word) {
        return Err(format!(
            "the person's world stated a {} at {:?}, which that act does not address",
            n.kind, n.target
        ));
    }
    let act = handed.drain(..=at).next_back().expect("position found it");
    Ok([
        act.kind,
        &n.doc,
        &n.target,
        &act.detail,
        &n.after,
        &n.readiness,
    ]
    .join("\t"))
}

/// What the request `op` reads where it is a paste's `clipboard.read [{"selection":"primary"}]`; None for another
/// request.
pub fn clipboard_read(op: &str) -> Result<Option<Selection>, EngineFailure> {
    Ok(match op.split_once('\t') {
        None if op == "clipboard.read" => Some(Selection::Clipboard),
        Some(("clipboard.read", r#"{"selection":"primary"}"#)) => Some(Selection::Primary),
        Some(("clipboard.read", _)) => {
            return Err(EngineFailure(format!(
                "a clipboard.read request names no selection: {op:?}"
            )));
        }
        _ => None,
    })
}

/// What a notice line of a person's act or of what it left over a document asks, whichever document the act was on, a page's or
/// one of the window's own surfaces' (chrome.rs); None for any other notice.
pub fn judge_person(line: &str) -> Result<Option<Effect>, EngineFailure> {
    let f: Vec<&str> = line.split('\t').collect();
    let verb = f[0];
    if verb == "clipboard.write" || verb == "selection.write" {
        let on = match verb {
            "clipboard.write" => Selection::Clipboard,
            _ => Selection::Primary,
        };
        // The text is the person's, so a refusal does not state it.
        let record = f.get(1).filter(|_| f.len() == 2);
        let text = record
            .and_then(|r| serde_json::from_str::<serde_json::Value>(r).ok())
            .and_then(|v| Some(v.get("text")?.as_str()?.to_owned()));
        return text
            .map(|t| Some(Effect::ClipboardWrite(on, t)))
            .ok_or_else(|| EngineFailure(format!("a {verb} notice is not one record of a text")));
    }
    // A text control of a script-less document changed under the person's keys, which only the window's own surfaces
    // are told apart by (chrome.rs); a page's changes nothing of the zone's.
    if verb == "field.value" {
        return Ok(Some(Effect::None));
    }
    if verb == "cursor" {
        let record = f.get(1).filter(|_| f.len() == 2);
        return record
            .map(|r| Some(Effect::Cursor((*r).to_owned())))
            .ok_or_else(|| EngineFailure(format!("a cursor notice is not one record: {line:?}")));
    }
    if verb == "contextmenu" {
        let place = f.get(1).filter(|_| f.len() == 2);
        return place
            .and_then(|r| Place::parse(r))
            .map(|p| Some(Effect::ContextMenu(p)))
            .ok_or_else(|| {
                EngineFailure(format!("a contextmenu notice is not one place: {line:?}"))
            });
    }
    if verb == "person.act" {
        // `person.act <kind> <document> <target> <detail> <after> <readiness>`: the instance re-executing the
        // person's world is the one reader of its grammar, and its refusal fails this instance.
        // The seed document's creation path is empty; every other field holds a word.
        if f.len() != 7 || f.iter().enumerate().any(|(k, x)| x.is_empty() && k != 2) {
            return Err(EngineFailure(format!(
                "a person.act notice is not six fields, only its document empty: {line:?}"
            )));
        }
        let act = match is_pointer(f[1]) {
            false => 0,
            true => act_number(f[4]).ok_or_else(|| {
                EngineFailure(format!(
                    "a person.act notice of the pointer states no number of its act: {line:?}"
                ))
            })?,
        };
        return Ok(Some(Effect::PersonAct(PersonActNotice {
            act,
            kind: f[1].to_owned(),
            doc: f[2].to_owned(),
            target: f[3].to_owned(),
            after: f[5].to_owned(),
            readiness: f[6].to_owned(),
        })));
    }
    Ok(None)
}

/// One notice line of instance `at`, judged, and what it asks of the session; an Err is a notice outside the
/// engine's grammar.
pub fn judge(reg: &Registry, at: InstanceId, line: &str) -> Result<Effect, EngineFailure> {
    if let Some(e) = judge_person(line)? {
        return Ok(e);
    }
    let f: Vec<&str> = line.split('\t').collect();
    let verb = f[0];
    if verb == "navigable.create" {
        let create = parse_create(&f, line)?;
        // The creator is a document of this instance and the child's name is minted from it (solver/world.c's
        // world_mint_doc), whatever the engine states.
        if reg.asker(at, &create.creator).is_none() {
            declined(
                &format!("{verb} {}", create.child),
                "blocked-asker:creator-unprovisioned",
            );
            return Ok(Effect::None);
        }
        if name_parent(&create.child) != Some(create.creator.as_str()) {
            declined(
                &format!("{verb} {}", create.child),
                "blocked-asker:child-not-minted",
            );
            return Ok(Effect::None);
        }
        // HTML §7.3.1.3 create a new child navigable: the parent is the container's node navigable, whose active
        // document is the creator, so the parent the zone hands the child and its record of the container agree.
        let parent = navigable_identity(&create.parent).ok().flatten();
        if parent.is_some_and(|(d, _)| d != create.creator) {
            declined(
                &format!("{verb} {}", create.child),
                "blocked-asker:parent-not-creator",
            );
            return Ok(Effect::None);
        }
        let creator = reg.asker(at, &create.creator).map(|s| s.record.record);
        let m = Marks {
            provenance: create.provenance,
            driven: create.driven,
            pinned: create.pinned,
        };
        stated_marks(reg, at, Stated::Document, m, creator.as_slice(), line)?;
        return Ok(Effect::Create(Box::new(create)));
    }
    if verb == "windowproxy.post" {
        // `windowproxy.post <target doc> <world> <marks> <target origin> <base64> <ports> <clock>`.
        let (record, clock) = line.rsplit_once('\t').expect("a split line holds a TAB");
        let (Some(clock), true, Some(marks), Some(_)) = (
            clock_of(clock),
            f.len() == 8,
            Marks::of_word(f.get(3).unwrap_or(&"")),
            post_ports(record),
        ) else {
            return Err(EngineFailure(format!(
                "a windowproxy.post notice is not its eight fields ending in a clock: {line:?}"
            )));
        };
        let Some(sender) = world_document(f[2]) else {
            return Err(EngineFailure(format!(
                "a windowproxy.post notice's world names no document: {line:?}"
            )));
        };
        // A sender no document of this instance accounts for is declined where the post is routed.
        let sent = reg.asker(at, sender).map(|s| s.record.record);
        stated_marks(reg, at, Stated::Act, marks, sent.as_slice(), line)?;
        return Ok(Effect::Post {
            record: record.to_owned(),
            target: f[1].to_owned(),
            world: f[2].to_owned(),
            marks: f[3].to_owned(),
            sender: sender.to_owned(),
            clock,
        });
    }
    if verb == "useractivation.notify" {
        // `useractivation.notify <parent doc> <world> <marks> <child doc> <activated doc> <clock>`.
        let (record, clock) = line.rsplit_once('\t').expect("a split line holds a TAB");
        let (Some(clock), true, Some(marks)) = (
            clock_of(clock),
            f.len() == 7 && f[1..6].iter().all(|x| !x.is_empty()),
            Marks::of_word(f.get(3).unwrap_or(&"")),
        ) else {
            return Err(EngineFailure(format!(
                "a useractivation.notify notice is not its seven fields ending in a clock: {line:?}"
            )));
        };
        let Some(sender) = world_document(f[2]) else {
            return Err(EngineFailure(format!(
                "a useractivation.notify notice's world names no document: {line:?}"
            )));
        };
        let sent = reg.asker(at, sender).map(|s| s.record.record);
        stated_marks(reg, at, Stated::Act, marks, sent.as_slice(), line)?;
        return Ok(Effect::Activation {
            record: record.to_owned(),
            target: f[1].to_owned(),
            world: f[2].to_owned(),
            marks: f[3].to_owned(),
            sender: sender.to_owned(),
            child: f[4].to_owned(),
            activated: f[5].to_owned(),
            clock,
        });
    }
    if verb == "windowproxy.load" {
        // `windowproxy.load <parent doc> <world> <marks> <child doc> <clock>`: HTML §7.5.8 completely finish loading
        // steps 3-4 for a child navigable's document whose container the parent's instance holds (Chromium's
        // RemoteFrame.DispatchLoadEventForFrameOwner). Routed as a post is, once the zone's frame tree says the
        // sender holds that child of that parent.
        let (record, clock) = line.rsplit_once('\t').expect("a split line holds a TAB");
        let (Some(clock), true, Some(marks)) = (
            clock_of(clock),
            f.len() == 6 && f[1..5].iter().all(|x| !x.is_empty()),
            Marks::of_word(f.get(3).unwrap_or(&"")),
        ) else {
            return Err(EngineFailure(format!(
                "a windowproxy.load notice is not its six fields ending in a clock: {line:?}"
            )));
        };
        let Some(sender) = world_document(f[2]) else {
            return Err(EngineFailure(format!(
                "a windowproxy.load notice's world names no document: {line:?}"
            )));
        };
        let sent = reg.asker(at, sender).map(|s| s.record.record);
        stated_marks(reg, at, Stated::Act, marks, sent.as_slice(), line)?;
        if let Err(token) = reg.child_of(at, f[1], f[4]) {
            declined(&format!("{verb} -> {}", f[1]), token);
            return Ok(Effect::None);
        }
        return Ok(Effect::Post {
            record: record.to_owned(),
            target: f[1].to_owned(),
            world: f[2].to_owned(),
            marks: f[3].to_owned(),
            sender: sender.to_owned(),
            clock,
        });
    }
    if verb == "windowproxy.resize" {
        // `windowproxy.resize <child doc> <world> <marks> <container doc> <width>,<height> <clock>`: HTML §15.3.2's size
        // of a child navigable whose document a peer holds, its container's content box in CSS pixels, stated by
        // the instance holding the container (Chromium's FrameVisualProperties). Routed as a post is; the zone's
        // frame tree is asked where it is routed (session.rs's route), since a created child is seated only when
        // its load ends and the record may be held for it until then.
        let (record, clock) = line.rsplit_once('\t').expect("a split line holds a TAB");
        let extent = |v: &str| v.parse::<f64>().is_ok_and(|x| x.is_finite() && x >= 0.0);
        let size = f
            .get(5)
            .and_then(|s| s.split_once(','))
            .is_some_and(|(w, h)| extent(w) && extent(h));
        let (Some(clock), true, Some(marks), true) = (
            clock_of(clock),
            f.len() == 7 && f[1..5].iter().all(|x| !x.is_empty()),
            Marks::of_word(f.get(3).unwrap_or(&"")),
            size,
        ) else {
            return Err(EngineFailure(format!(
                "a windowproxy.resize notice is not its seven fields ending in a clock: {line:?}"
            )));
        };
        let Some(sender) = world_document(f[2]) else {
            return Err(EngineFailure(format!(
                "a windowproxy.resize notice's world names no document: {line:?}"
            )));
        };
        let sent = reg.asker(at, sender).map(|s| s.record.record);
        stated_marks(reg, at, Stated::Act, marks, sent.as_slice(), line)?;
        return Ok(Effect::Post {
            record: record.to_owned(),
            target: f[1].to_owned(),
            world: f[2].to_owned(),
            marks: f[3].to_owned(),
            sender: sender.to_owned(),
            clock,
        });
    }
    if verb == "messageport.post" || verb == "messageport.close" {
        // `messageport.post <document> <world> <marks> <pair> <base64> <clock>`: HTML §9.4.4 step 7's task for
        // the other end of a pair a routed windowproxy.post shipped (core/events/message_port.c); and
        // `messageport.close <document> <world> <marks> <pair> <clock>`: §9.4.4's disentangle steps for it.
        let (record, clock) = line.rsplit_once('\t').expect("a split line holds a TAB");
        let pair = f
            .get(4)
            .and_then(|p| p.split_once('.'))
            .is_some_and(|(id, k)| {
                id.len() == 16
                    && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
                    && k.parse::<u32>().is_ok_and(|n| n.to_string() == k)
            });
        let close = verb == "messageport.close";
        let b64 = close
            || f.get(5).is_some_and(|m| {
                m.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
            });
        let (Some(clock), true, Some(marks), true, true) = (
            clock_of(clock),
            f.len() == if close { 6 } else { 7 },
            Marks::of_word(f.get(3).unwrap_or(&"")),
            pair,
            b64,
        ) else {
            return Err(EngineFailure(format!(
                "a {verb} notice is not its fields ending in a clock: {line:?}"
            )));
        };
        let Some(sender) = world_document(f[2]) else {
            return Err(EngineFailure(format!(
                "a {verb} notice's world names no document: {line:?}"
            )));
        };
        let sent = reg.asker(at, sender).map(|s| s.record.record);
        stated_marks(reg, at, Stated::Act, marks, sent.as_slice(), line)?;
        return Ok(Effect::Post {
            record: record.to_owned(),
            target: f[1].to_owned(),
            world: f[2].to_owned(),
            marks: f[3].to_owned(),
            sender: sender.to_owned(),
            clock,
        });
    }
    if verb == "history.step" {
        // `history.step <push|replace|traverse> <delta> <url>`.
        let step = match f.get(1) {
            Some(&"push") => Some(Applied::Push),
            Some(&"replace") => Some(Applied::Replace),
            Some(&"traverse") => Some(Applied::Traverse),
            _ => None,
        };
        let delta = f.get(2).and_then(|d| d.parse::<i64>().ok());
        let url = f
            .get(3)
            .filter(|u| url::Url::parse(u, None).is_some_and(|p| p.as_str() == **u));
        let (Some(step), Some(delta), Some(url), 4) = (step, delta, url, f.len()) else {
            return Err(EngineFailure(format!(
                "a history.step notice is not a step, a delta and a serialized URL: {line:?}"
            )));
        };
        return Ok(Effect::HistoryStep {
            step,
            delta,
            url: (*url).to_owned(),
        });
    }
    if verb == "history.entry" {
        // `history.entry <auto|manual> <x> <y> <base64>`: the text the next document at the entry is seated with.
        let number = |s: &str| s.is_empty() || s.parse::<f64>().is_ok_and(f64::is_finite);
        let base64 =
            |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=' | b'-' | b'_');
        let [_, mode @ ("auto" | "manual"), x, y, state] = f[..] else {
            return Err(EngineFailure(format!(
                "a history.entry notice is not a scroll restoration mode, a position and a state: {line:?}"
            )));
        };
        if !number(x) || !number(y) || x.is_empty() != y.is_empty() || !state.bytes().all(base64) {
            return Err(EngineFailure(format!(
                "a history.entry notice's position or state is none: {line:?}"
            )));
        }
        return Ok(Effect::HistoryEntry(format!("{mode}\t{x}\t{y}\t{state}")));
    }
    if verb == "history.go" {
        let delta = f.get(1).and_then(|d| d.parse::<i32>().ok());
        let (Some(delta @ (..=-1 | 1..)), 2) = (delta, f.len()) else {
            return Err(EngineFailure(format!(
                "a history.go notice is not a number of steps: {line:?}"
            )));
        };
        return Ok(Effect::HistoryGo(delta));
    }
    if verb == "history.load" || verb == "history.leave" {
        // `history.load <push|replace|reload> <document> <url>`, `history.leave <push|replace|reload> <document>`.
        let handling = match f.get(1) {
            Some(&"push") => Some(Application::Push),
            Some(&"replace") => Some(Application::Replace),
            Some(&"reload") => Some(Application::Reload),
            _ => None,
        };
        if verb == "history.leave" {
            let (Some(handling), 3) = (handling, f.len()) else {
                return Err(EngineFailure(format!(
                    "a history.leave notice is not a history handling and a document: {line:?}"
                )));
            };
            return Ok(Effect::HistoryLeave {
                handling,
                document: f[2].to_owned(),
            });
        }
        let url = f
            .get(3)
            .filter(|u| url::Url::parse(u, None).is_some_and(|p| p.as_str() == **u));
        let (Some(handling), Some(url), 4) = (handling, url, f.len()) else {
            return Err(EngineFailure(format!(
                "a history.load notice is not a history handling, a document and a serialized URL: {line:?}"
            )));
        };
        // The document is one this instance made for a navigable it holds, by its name.
        if reg.asker(at, f[2]).is_none() {
            return Err(EngineFailure(format!(
                "a history.load notice names a document its instance does not hold: {line:?}"
            )));
        }
        return Ok(Effect::HistoryLoad {
            handling,
            document: f[2].to_owned(),
            url: (*url).to_owned(),
        });
    }
    if verb == "navigation.restart" || verb == "proof.ran" {
        if f.len() != 1 {
            return Err(EngineFailure(format!(
                "a {verb} notice carries fields: {line:?}"
            )));
        }
        return Ok(if verb == "proof.ran" {
            Effect::ProofRan
        } else {
            Effect::NavigationRestart
        });
    }
    if verb == "unload.checked" || verb == "quit.checked" {
        let canceled = match f.get(1..) {
            Some(["continue"]) => false,
            Some(["canceled-by-beforeunload"]) => true,
            _ => {
                return Err(EngineFailure(format!(
                    "an {verb} notice is not one status: {line:?}"
                )));
            }
        };
        return Ok(if verb == "quit.checked" {
            Effect::QuitChecked { canceled }
        } else {
            Effect::UnloadChecked { canceled }
        });
    }
    if verb == "unload.done" {
        if f.len() != 1 {
            return Err(EngineFailure(format!(
                "an unload.done notice carries fields: {line:?}"
            )));
        }
        return Ok(Effect::UnloadDone);
    }
    if verb == "world.gone" {
        if f.len() != 2 || f[1].is_empty() {
            return Err(EngineFailure(format!(
                "a world.gone notice does not name one world: {line:?}"
            )));
        }
        return Ok(Effect::WorldGone(f[1].to_owned()));
    }
    if verb == "world.parked" {
        if f.len() != 2 || f[1].is_empty() {
            return Err(EngineFailure(format!(
                "a world.parked notice does not name one world vector: {line:?}"
            )));
        }
        return Ok(Effect::WorldParked(f[1].to_owned()));
    }
    if verb == "remoteop.answer" {
        // `remoteop.answer <token> <world> <marks> <clock> <completion>`: the completion is the remainder, since
        // only the fields before it have a boundary (remote_object.c's grammar may hold a TAB).
        let p: Vec<&str> = line.splitn(6, '\t').collect();
        let marks = (p.len() == 6).then(|| Marks::of_word(p[3])).flatten();
        let clock = (p.len() == 6).then(|| clock_of(p[4])).flatten();
        let (Some(marks), Some(clock)) = (
            marks.filter(|_| p[1..].iter().all(|x| !x.is_empty())),
            clock,
        ) else {
            return Err(EngineFailure(format!(
                "a remoteop.answer notice is not a token, a world, marks, a clock and a completion: {line:?}"
            )));
        };
        // The answering timeline's document is the performer's own, which the zone handed the operation to.
        stated_marks(reg, at, Stated::Act, marks, &[], line)?;
        return Ok(Effect::RemoteAnswer {
            token: p[1].to_owned(),
            world: p[2].to_owned(),
            marks: p[3].to_owned(),
            clock,
            completion: p[5].to_owned(),
        });
    }
    if verb == "remoteop.exhausted" || verb == "remoteop.retracted" {
        if f.len() != 2 || f[1].is_empty() {
            return Err(EngineFailure(format!(
                "a {verb} notice does not name one token: {line:?}"
            )));
        }
        return Ok(if verb == "remoteop.exhausted" {
            Effect::RemoteExhausted(f[1].to_owned())
        } else {
            Effect::RemoteRetracted(f[1].to_owned())
        });
    }
    if verb == "document.seed" {
        return judge_route_seed(reg, at, &f, line);
    }
    if verb == "navigable.child" {
        let child = parse_child(&f, line)?;
        // The creator is a document of this instance and the child's name is minted from it, whatever the
        // engine states; a creator no document accounts for is declined where the child is seated.
        if name_parent(&child.child) != Some(child.creator.as_str()) {
            declined(
                &format!("{verb} {}", child.child),
                "blocked-asker:child-not-minted",
            );
            return Ok(Effect::None);
        }
        let creator = reg.asker(at, &child.creator).map(|s| s.record.record);
        let m = Marks {
            provenance: child.provenance,
            driven: child.driven,
            pinned: child.pinned,
        };
        stated_marks(reg, at, Stated::Document, m, creator.as_slice(), line)?;
        return Ok(Effect::Child(Box::new(child)));
    }
    if verb == "navigable.open" {
        let open = parse_open(&f, line)?;
        // A creator no document of this instance accounts for is declined where the open is seated.
        let creator = reg.asker(at, &open.creator).map(|s| s.record.record);
        let m = Marks {
            provenance: open.provenance,
            driven: open.driven,
            pinned: open.pinned,
        };
        stated_marks(reg, at, Stated::Document, m, creator.as_slice(), line)?;
        return Ok(Effect::Open(Box::new(open)));
    }
    apiclient_check::dfail!(&format!(
        "the engine posted a `{verb}` notice, which this host does not route; build its arm"
    ));
    Ok(Effect::None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(fields: &[&str]) -> String {
        fields.join("\t")
    }

    #[test]
    fn post_ports_reads_the_ports_field() {
        let id = "0123456789abcdef";
        assert_eq!(
            post_ports("windowproxy.post\tx\tw\tm\t*\teA==\t-"),
            Some(Vec::new())
        );
        let two = format!("r\t-\t{id}.0:e:eA==;eB==,{id}.1:n:");
        assert_eq!(
            post_ports(&two),
            Some(vec![
                ShippedPort {
                    pair: format!("{id}.0"),
                    entangled: true
                },
                ShippedPort {
                    pair: format!("{id}.1"),
                    entangled: false
                },
            ])
        );
        // A port out of order, two record ids, a flag outside the grammar and a message outside base64.
        for bad in [
            format!("r\t{id}.1:e:"),
            format!("r\t{id}.0:e:,fedcba9876543210.1:e:"),
            format!("r\t{id}.0:x:"),
            format!("r\t{id}.0:e:e,A"),
            "r\t".to_owned(),
        ] {
            assert_eq!(post_ports(&bad), None, "{bad}");
        }
    }

    #[test]
    fn open_record() {
        let l = line(&[
            "navigable.open",
            "d1.1-0123456789abcdef",
            "d1",
            "N",
            "none",
            "observed",
            "undriven",
            "unpinned",
        ]);
        let f: Vec<&str> = l.split('\t').collect();
        let o = parse_open(&f, &l).unwrap_or_else(|e| panic!("{}", e.0));
        assert_eq!(o.child, "d1.1-0123456789abcdef");
        assert_eq!(
            (o.creator.as_str(), o.opener.as_str(), o.sandbox),
            ("d1", "N", 0)
        );
        assert!(parse_open(&f[..7], &l).is_err());
    }

    #[test]
    fn provision_record() {
        let mut fields = vec![
            "navigable.navigate",
            "d1.1-0123456789abcdef",
            "https://b.test/",
            "https://b.test",
            "observed",
            "undriven",
            "unpinned",
            "d1",
            "N",
            "-",
            "7",
            "POST",
            "text/plain",
            "aGk=",
            "sandboxed scripts browsing context flag",
            "-",
            "u",
            "null",
            "none",
            "-,-",
            "https://a.test",
            "unsafe-none",
            "",
            "unsafe-none",
            "",
            "no-referrer",
            "-",
            "",
            "",
            "ZGVmYXVsdC1zcmMgJ3NlbGYn",
            "",
        ];
        let l = line(&fields);
        let f: Vec<&str> = l.split('\t').collect();
        let p = parse_provision(&f, &l).unwrap_or_else(|e| panic!("{}", e.0));
        assert!(!p.swap && p.held.is_none() && p.clock == 7 && p.sandbox == 1 << 7);
        assert!(p.nesting.is_none());
        assert_eq!(
            (
                p.container.csp.as_slice(),
                p.container.referrer_policy.as_str()
            ),
            (&b"default-src 'self'"[..], "no-referrer")
        );
        assert_eq!(p.post, Some(("text/plain".to_owned(), b"hi".to_vec())));
        // A nested navigable's record carries its container's facts; a parent without them disagrees.
        let all = InheritedPolicy::TOP_LEVEL.serialize();
        let mut nested = fields.clone();
        nested[15] = "https://a.test/";
        nested[16] = "Wd1.";
        nested[17] = &all;
        nested[18] = "https://a.test";
        nested[19] = "0,0";
        let l = line(&nested);
        let f: Vec<&str> = l.split('\t').collect();
        let n = parse_provision(&f, &l).unwrap_or_else(|e| panic!("{}", e.0));
        let n = n
            .nesting
            .expect("a parent and a container make a nested record");
        assert_eq!(
            (
                n.top_level_url.as_str(),
                n.parent.as_str(),
                n.ancestor_origins.as_str(),
                n.frame_owner.as_str()
            ),
            ("https://a.test/", "Wd1.", "https://a.test", "0,0")
        );
        nested[17] = "null";
        let l = line(&nested);
        let f: Vec<&str> = l.split('\t').collect();
        assert!(parse_provision(&f, &l).is_err());
        nested[17] = &all;
        nested[0] = "navigable.swap";
        let l = line(&nested);
        let f: Vec<&str> = l.split('\t').collect();
        assert!(parse_provision(&f, &l).is_err());
        // A held response's record restates no request.
        fields[9] = "h3";
        let l = line(&fields);
        let f: Vec<&str> = l.split('\t').collect();
        assert!(parse_provision(&f, &l).is_err());
        fields[0] = "navigable.swap";
        fields[11] = "-";
        fields[12] = "";
        fields[13] = "-";
        let l = line(&fields);
        let f: Vec<&str> = l.split('\t').collect();
        let p = parse_provision(&f, &l).unwrap_or_else(|e| panic!("{}", e.0));
        assert!(p.swap && p.held.as_deref() == Some("h3") && p.post.is_none());
        // A flag set outside §7.1.5's names is outside the grammar.
        fields[14] = "sandboxed everything flag";
        let l = line(&fields);
        let f: Vec<&str> = l.split('\t').collect();
        assert!(parse_provision(&f, &l).is_err());
        fields[14] = "none";
        let l = line(&fields);
        // A rendezvous op of another verb is no provision record.
        assert!(matches!(super::provision_record(&l), Ok(Some(_))));
        assert!(matches!(
            super::provision_record("document.fetch\tx"),
            Ok(None)
        ));
    }

    /// An instance stating a child navigable it did not mint from the creator it names, or one with no
    /// container, is not seated; one minted from its creator is.
    #[test]
    fn dishonest_child() {
        let r = two_worlds();
        let child = |name: &str, creator: &str, policy: &str| {
            line(&[
                "navigable.child",
                name,
                creator,
                policy,
                "none",
                "derived",
                "undriven",
                "unpinned",
            ])
        };
        let all = "autoplay=Enabled;cross-origin-isolated=Disabled;focus-without-user-activation=Enabled;\
                   fullscreen=Enabled";
        assert!(matches!(
            judge(
                &r,
                InstanceId(2),
                &child("d1.1-0123456789abcdef", "d1", all)
            ),
            Ok(Effect::Child(_))
        ));
        assert!(matches!(
            judge(
                &r,
                InstanceId(2),
                &child("p1.1-0123456789abcdef", "d1", all)
            ),
            Ok(Effect::None)
        ));
        assert!(
            judge(
                &r,
                InstanceId(2),
                &child("d1.1-0123456789abcdef", "d1", "null")
            )
            .is_err()
        );
    }

    /// A registry holding the person's instance 1 (document `p1`) and a solving instance 2 (document `d1`).
    fn two_worlds() -> Registry {
        use crate::pay::observed_record;
        use crate::registry::{Navigable, Seated};
        use apiclient_zone::egress_policy::Role;
        let mut r = Registry::new();
        let a = url::Url::parse("https://a.test/", None).unwrap();
        for (id, role, name) in [(1, Role::Person, "p1"), (2, Role::Solving, "d1")] {
            let g = r.new_group(role);
            let k = r.agent_cluster_key(g, &a, false);
            r.add_instance(InstanceId(id), g, k, crate::fetch::origin_of_url(&a));
            r.seat(
                InstanceId(id),
                Seated {
                    record: observed_record(name, a.as_str()).unwrap(),
                    top_level_site: "https://a.test".to_owned(),
                    sandbox: 0,
                    navigable: Navigable::TopLevel(None),
                    declared: Default::default(),
                },
            );
        }
        r
    }

    /// The person's instance stating a forced, driven or pinned act, and any instance stating a document-making
    /// act `observed`, is a bad message; the same marks from a solving instance are its own act's.
    #[test]
    fn stated_marks_answer_to_the_role() {
        let r = two_worlds();
        let open = |creator: &str, marks: [&str; 3]| {
            let child = format!("{creator}.1-0123456789abcdef");
            line(&[
                "navigable.open",
                &child,
                creator,
                "N",
                "none",
                marks[0],
                marks[1],
                marks[2],
            ])
        };
        let post = |sender: &str, marks: &str| {
            line(&[
                "windowproxy.post",
                "x1",
                &format!("{sender}:1:1"),
                marks,
                "https://a.test",
                "eA==",
                "-",
                "0",
            ])
        };
        let activation = |sender: &str, marks: &str| {
            line(&[
                "useractivation.notify",
                "x1",
                &format!("{sender}:1:1"),
                marks,
                sender,
                sender,
                "0",
            ])
        };
        let plain = ["derived", "undriven", "unpinned"];
        assert!(matches!(
            judge(&r, InstanceId(1), &open("p1", plain)),
            Ok(Effect::Open(_))
        ));
        assert!(matches!(
            judge(&r, InstanceId(1), &activation("p1", &plain.join(","))),
            Ok(Effect::Activation { .. })
        ));
        // Short of its activated document.
        assert!(
            judge(
                &r,
                InstanceId(1),
                &line(&[
                    "useractivation.notify",
                    "x1",
                    "p1:1:1",
                    &plain.join(","),
                    "p1",
                    "0"
                ])
            )
            .is_err()
        );
        for marks in [
            ["forced", "undriven", "unpinned"],
            ["derived", "driven", "unpinned"],
            ["derived", "undriven", "pinned"],
        ] {
            assert!(judge(&r, InstanceId(1), &open("p1", marks)).is_err());
            assert!(matches!(
                judge(&r, InstanceId(2), &open("d1", marks)),
                Ok(Effect::Open(_))
            ));
            let word = marks.join(",");
            assert!(judge(&r, InstanceId(1), &post("p1", &word)).is_err());
            assert!(judge(&r, InstanceId(1), &activation("p1", &word)).is_err());
            assert!(matches!(
                judge(&r, InstanceId(2), &post("d1", &word)),
                Ok(Effect::Post { .. })
            ));
        }
        let seen = ["observed", "undriven", "unpinned"];
        assert!(judge(&r, InstanceId(2), &open("d1", seen)).is_err());
    }

    /// A child's load report (HTML §7.5.8 steps 3-4) is routed as a post is when the zone's frame tree says its
    /// sender holds that child of that parent, and declined otherwise.
    #[test]
    fn load_report_is_routed_from_the_child_held() {
        use crate::pay::observed_record;
        use crate::permissions_policy::InheritedPolicy;
        use crate::registry::{Navigable, Seated};
        use apiclient_zone::egress_policy::Role;
        let mut r = Registry::new();
        let g = r.new_group(Role::Person);
        let child = "p1.1-0123456789abcdef";
        for (id, url, name, navigable) in [
            (1, "https://a.test/", "p1", Navigable::TopLevel(None)),
            (
                2,
                "https://b.test/",
                child,
                Navigable::Child {
                    container: "p1".to_owned(),
                    inherited: InheritedPolicy::TOP_LEVEL,
                },
            ),
        ] {
            let u = url::Url::parse(url, None).unwrap();
            let k = r.agent_cluster_key(g, &u, true);
            r.add_instance(InstanceId(id), g, k, crate::fetch::origin_of_url(&u));
            r.seat(
                InstanceId(id),
                Seated {
                    record: observed_record(name, url).unwrap(),
                    top_level_site: "https://a.test".to_owned(),
                    sandbox: 0,
                    navigable,
                    declared: Default::default(),
                },
            );
        }
        // HTML §15.3.2's size crosses the other way: from the instance holding the container to the child.
        let resize = |kid: &str, container: &str, size: &str| {
            line(&[
                "windowproxy.resize",
                kid,
                "p1:0:1",
                "derived,undriven,unpinned",
                container,
                size,
                "7",
            ])
        };
        assert!(matches!(
            judge(&r, InstanceId(1), &resize(child, "p1", "400,300.5")),
            Ok(Effect::Post { ref target, ref sender, clock: 7, .. }) if target == child && sender == "p1"
        ));
        // The frame tree is asked where the record is routed (session.rs's route): the container is p1's,
        // which instance 1 holds and instance 2 does not.
        assert_eq!(r.container_of(InstanceId(1), child), Some("p1"));
        assert!(r.asker(InstanceId(2), "p1").is_none());
        assert!(judge(&r, InstanceId(1), &resize(child, "p1", "-1,300")).is_err());
        assert!(judge(&r, InstanceId(1), &resize(child, "p1", "inf,300")).is_err());
        let world = format!("{child}:0:1");
        let load = |parent: &str, kid: &str| {
            line(&[
                "windowproxy.load",
                parent,
                &world,
                "derived,undriven,unpinned",
                kid,
                "7",
            ])
        };
        assert!(matches!(
            judge(&r, InstanceId(2), &load("p1", child)),
            Ok(Effect::Post { ref target, clock: 7, .. }) if target == "p1"
        ));
        // Another parent, and a child the sender does not hold.
        assert!(matches!(
            judge(&r, InstanceId(2), &load("x1", child)),
            Ok(Effect::None)
        ));
        assert!(matches!(
            judge(&r, InstanceId(2), &load("p1", "p1.2-0123456789abcdef")),
            Ok(Effect::None)
        ));
        // Short of its child document.
        assert!(
            judge(
                &r,
                InstanceId(2),
                &line(&[
                    "windowproxy.load",
                    "p1",
                    &world,
                    "derived,undriven,unpinned",
                    "7"
                ])
            )
            .is_err()
        );
    }

    /// A child's create names a parent whose active document is the creator (HTML §7.3.1.3), and one naming
    /// another document is declined.
    #[test]
    fn create_parent_is_the_creator() {
        use crate::pay::observed_record;
        use crate::registry::{Navigable, Seated};
        use apiclient_zone::egress_policy::Role;
        let mut r = Registry::new();
        let g = r.new_group(Role::Solving);
        let u = url::Url::parse("https://a.test/", None).unwrap();
        let k = r.agent_cluster_key(g, &u, true);
        r.add_instance(InstanceId(1), g, k, crate::fetch::origin_of_url(&u));
        r.seat(
            InstanceId(1),
            Seated {
                record: observed_record("d1", "https://a.test/").unwrap(),
                top_level_site: "https://a.test".to_owned(),
                sandbox: 0,
                navigable: Navigable::TopLevel(None),
                declared: Default::default(),
            },
        );
        let identity = |doc: &str| {
            let origin = STANDARD.encode("https://a.test");
            format!("W{}.{origin}.", STANDARD.encode(doc))
        };
        let create = |parent: &str| {
            let mut f = vec![""; CREATE_PARTS];
            f[0] = "navigable.create";
            f[c::CHILD] = "d1.1-0123456789abcdef";
            f[c::CREATOR] = "d1";
            f[c::ADDRESS] = "https://b.test/";
            f[4] = "https://b.test";
            f[c::TOP_LEVEL_URL] = "https://a.test/";
            f[c::PARENT] = parent;
            f[c::CONTAINER_POLICY] = "autoplay=Enabled;cross-origin-isolated=Disabled;\
                                      focus-without-user-activation=Enabled;fullscreen=Enabled";
            f[c::SANDBOX_FLAGS] = "none";
            f[c::PROVENANCE] = "derived";
            f[c::GROUP] = "creator";
            f[c::DRIVEN] = "undriven";
            f[c::PINNED] = "unpinned";
            f[c::OPENER] = "N";
            f[c::CLOCK] = "7";
            f[c::METHOD] = "GET";
            f[c::BODY] = "-";
            f[c::ABOUT_BASE_URL] = "-";
            line(&f)
        };
        assert!(matches!(
            judge(&r, InstanceId(1), &create(&identity("d1"))),
            Ok(Effect::Create(_))
        ));
        assert!(matches!(
            judge(&r, InstanceId(1), &create(&identity("d2"))),
            Ok(Effect::None)
        ));
        assert!(judge(&r, InstanceId(1), &create("x")).is_err());
        // A sandboxed srcdoc frame's create, and the statements that make it one the creator's agent would hold.
        let srcdoc = |edit: &[(usize, &str)]| {
            let base = create(&identity("d1"));
            let mut f: Vec<&str> = base.split('\t').collect();
            let (html, ty) = (STANDARD.encode("<p>x"), STANDARD.encode("text/html"));
            f[c::ADDRESS] = "about:srcdoc";
            f[c::ABOUT_BASE_URL] = "https://a.test/dir/";
            f[c::STATED_TYPE] = &ty;
            f[c::STATED_BODY] = &html;
            f[c::SANDBOX_FLAGS] = SANDBOX_FLAGS[4];
            for &(at, value) in edit {
                f[at] = value;
            }
            judge(&r, InstanceId(1), &line(&f))
        };
        let Ok(Effect::Create(made)) = srcdoc(&[]) else {
            panic!("a sandboxed srcdoc frame's create was refused");
        };
        let made = made.local.expect("the create states a srcdoc resource");
        assert_eq!(
            made.response,
            Some((b"text/html".to_vec(), b"<p>x".to_vec()))
        );
        assert_eq!(made.about_base_url.as_deref(), Some("https://a.test/dir/"));
        for bad in [
            (c::SANDBOX_FLAGS, "none"),
            (c::ADDRESS, "https://b.test/"),
            (c::ABOUT_BASE_URL, "-"),
            (c::ABOUT_BASE_URL, "dir/"),
            (c::STATED_TYPE, ""),
            (c::PARENT, "u"),
        ] {
            assert!(srcdoc(&[bad]).is_err(), "{bad:?}");
        }
        // A data: frame's, whose origin its address makes opaque, with no about base URL; one whose URL names no
        // response is a load that failed.
        let data = [
            (c::ADDRESS, "data:text/html,<p>x"),
            (c::ABOUT_BASE_URL, "-"),
            (c::SANDBOX_FLAGS, "none"),
        ];
        let Ok(Effect::Create(made)) = srcdoc(&data) else {
            panic!("a data: frame's create was refused");
        };
        assert!(made.local.is_some_and(|l| l.response.is_some()));
        let Ok(Effect::Create(made)) = srcdoc(&[
            data[0],
            data[1],
            data[2],
            (c::STATED_TYPE, ""),
            (c::STATED_BODY, ""),
        ]) else {
            panic!("a failed data: frame's create was refused");
        };
        assert!(made.local.is_some_and(|l| l.response.is_none()));
        assert!(
            srcdoc(&[data[0], data[2]]).is_err(),
            "a data: URL with a base"
        );
    }

    /// A port pair's disentangle record (HTML §9.4.4) is routed as a post is, with no message field.
    #[test]
    fn port_disentangle_is_a_routed_record() {
        let r = two_worlds();
        let marks = "derived,undriven,unpinned";
        let close = |extra: &[&str]| {
            let mut f = vec![
                "messageport.close",
                "x1",
                "d1:1:1",
                marks,
                "0123456789abcdef.1",
            ];
            f.extend_from_slice(extra);
            f.push("0");
            line(&f)
        };
        let Ok(Effect::Post { record, target, .. }) = judge(&r, InstanceId(2), &close(&[])) else {
            panic!("a messageport.close notice was not a routed record");
        };
        assert_eq!(target, "x1");
        assert_eq!(record.split('\t').nth(4), Some("0123456789abcdef.1"));
        assert!(judge(&r, InstanceId(2), &close(&["eA=="])).is_err());
    }

    /// A route seed is judged by the zone's record of its issuer: an address of another origin is a bad message,
    /// an issuer the instance does not hold is declined, and the person's world states no forced route.
    #[test]
    fn route_seeds_answer_to_the_issuer_record() {
        let r = two_worlds();
        let seed = |address: &str, prov: &str, issuer: &str| {
            line(&[
                "document.seed",
                address,
                prov,
                "undriven",
                "unpinned",
                issuer,
                "",
            ])
        };
        let Ok(Effect::Seed(s)) = judge(
            &r,
            InstanceId(2),
            &seed("https://a.test/b", "derived", "d1"),
        ) else {
            panic!("a same-origin route of a seated issuer is a seed");
        };
        assert_eq!(
            (s.address.as_str(), s.issuer.name.as_str()),
            ("https://a.test/b", "d1")
        );
        assert!(judge(&r, InstanceId(2), &seed("https://b.test/", "derived", "d1")).is_err());
        assert!(judge(&r, InstanceId(2), &seed("not a url", "derived", "d1")).is_err());
        assert!(
            judge(
                &r,
                InstanceId(2),
                &seed("https://a.test/b", "observed", "d1")
            )
            .is_err()
        );
        assert!(matches!(
            judge(
                &r,
                InstanceId(2),
                &seed("https://a.test/b", "derived", "p1")
            ),
            Ok(Effect::None)
        ));
        assert!(judge(&r, InstanceId(1), &seed("https://a.test/b", "forced", "p1")).is_err());
        let claim = |finding: &str| {
            let l = seed("https://a.test/b", "forced", "d1");
            judge(&r, InstanceId(2), &format!("{l}{finding}"))
        };
        let id = "finding 0123456789abcdef0123456789abcdef";
        assert!(
            matches!(claim(id), Ok(Effect::Seed(s)) if s.finding.unwrap().to_string() == id),
            "a finding's claim names it"
        );
        assert!(claim("endpoint 0123456789abcdef0123456789abcdef").is_err());
        assert!(matches!(
            judge(&r, InstanceId(2), &seed("https://a.test/b", "forced", "d1")),
            Ok(Effect::Seed(_))
        ));
    }

    #[test]
    fn person_act_is_relayed_unread() {
        let reg = Registry::new();
        let at = InstanceId(1);
        let line = "person.act\tpress\t.2\tparse#4\t{\"clientX\":1,\"act\":9}\tnone\tcomplete";
        let Ok(Effect::PersonAct(n)) = judge(&reg, at, line) else {
            panic!("a person.act notice was not judged an act")
        };
        assert_eq!(
            (&n.kind[..], &n.doc[..], &n.target[..], n.act),
            ("press", ".2", "parse#4", 9)
        );
        for bad in [
            "person.act\tpress",
            "person.act\tpress\t.2\tparse#4\t{\"clientX\":1}\tnone\tcomplete",
            "person.act\t\t\tparse#4\t{}\tnone\tcomplete",
        ] {
            assert!(judge(&reg, at, bad).is_err(), "{bad:?} was taken");
        }
    }

    fn notice(kind: &str, doc: &str, target: &str) -> PersonActNotice {
        PersonActNotice {
            kind: kind.to_owned(),
            doc: doc.to_owned(),
            target: target.to_owned(),
            after: "none".to_owned(),
            readiness: "complete".to_owned(),
            act: u32::from(is_pointer(kind)) * 2,
        }
    }

    #[test]
    fn honest_person_act_takes_the_zones_record() {
        let mut handed = VecDeque::from([
            HandedAct {
                kind: "press",
                doc: Some("p.1".to_owned()),
                detail: "{\"clientX\":3}".to_owned(),
                act: 1,
            },
            HandedAct {
                kind: "key",
                doc: None,
                detail: "{\"key\":\"a\"}".to_owned(),
                act: 0,
            },
        ]);
        // The press performed nothing; the key is the act the instance states, with the zone's detail.
        let got = attest_person_act(
            &mut handed,
            "p",
            |d| d == "p",
            &notice("key", "", "document"),
        );
        assert_eq!(
            got.unwrap(),
            "key\t\tdocument\t{\"key\":\"a\"}\tnone\tcomplete"
        );
        assert!(handed.is_empty());
    }

    #[test]
    fn a_stated_move_is_the_one_of_its_number() {
        let mv = |act: u32| HandedAct {
            kind: "move",
            doc: Some("p".to_owned()),
            detail: format!("{{\"act\":{act}}}"),
            act,
        };
        let mut handed = VecDeque::from([mv(1), mv(2), mv(3)]);
        let got = attest_person_act(&mut handed, "p", |_| false, &notice("move", "", "parse#4"));
        assert_eq!(got.unwrap(), "move\t\tparse#4\t{\"act\":2}\tnone\tcomplete");
        assert_eq!(handed.len(), 1, "the move before it was observed by nobody");
    }

    /// A move over the window's page is performed by the document a link followed there has shown since.
    #[test]
    fn a_move_over_the_page_is_its_next_documents() {
        let mut handed = VecDeque::from([HandedAct {
            kind: "move",
            doc: None,
            detail: "{}".to_owned(),
            act: 2,
        }]);
        let n = notice("move", ".1-ab", "parse#4");
        assert!(attest_person_act(&mut handed, "p", |_| false, &n).is_err());
        let got = attest_person_act(&mut handed, "p", |d| d == "p.1-ab", &n);
        assert_eq!(got.unwrap(), "move\t.1-ab\tparse#4\t{}\tnone\tcomplete");
    }

    #[test]
    fn dishonest_person_act() {
        let handed = || {
            VecDeque::from([HandedAct {
                kind: "press",
                doc: Some("p".to_owned()),
                detail: "{}".to_owned(),
                act: 2,
            }])
        };
        // An act never handed, a press on another document, a key the zone handed none of, a document the
        // instance does not hold, and a press stated at the window.
        for (n, holds) in [
            (notice("press", ".9", "parse#4"), false),
            (notice("key", "", "document"), true),
            (notice("leave", ".3", "window"), false),
            (notice("press", "", "window"), true),
        ] {
            let mut h = handed();
            assert!(
                attest_person_act(&mut h, "p", |_| holds, &n).is_err(),
                "{n:?} was relayed"
            );
            assert_eq!(h.len(), 1, "a refused act consumed the zone's record");
        }
    }

    #[test]
    fn identities() {
        assert_eq!(navigable_identity("N"), Ok(None));
        // `W`, then base64 of `d1`, of `https://a.test` and of an empty name, each '.'-terminated.
        assert_eq!(
            navigable_identity("WZDE=.aHR0cHM6Ly9hLnRlc3Q=.."),
            Ok(Some(("d1".to_owned(), "https://a.test".to_owned())))
        );
        assert!(navigable_identity("WZDE=.aHR0cHM6Ly9hLnRlc3Q=").is_err());
        assert!(navigable_identity("d1").is_err());
        assert!(navigable_identity("W!!.aHR0cHM6Ly9hLnRlc3Q=..").is_err());
    }

    /// The `X(ID, name, ENCODING)` IDs of navigable_notice.h's `#define <list>(X)`, in order.
    fn header_ids(header: &str, list: &str) -> Vec<String> {
        let at = header
            .find(&format!("#define {list}(X)"))
            .unwrap_or_else(|| panic!("navigable_notice.h declares no {list}(X)"));
        let mut ids = Vec::new();
        for line in header[at..].lines() {
            let code = line.split("/*").next().expect("a line has a first part");
            for x in code.split("X(").skip(1) {
                ids.push(
                    x.split(',')
                        .next()
                        .expect("an entry has an ID")
                        .trim()
                        .to_owned(),
                );
            }
            if !line.trim_end().ends_with('\\') {
                break;
            }
        }
        assert!(!ids.is_empty(), "{list} lists no entry");
        ids
    }

    /// Each record's split length and every field position this module reads are navigable_notice.h's (index 0
    /// is the operation name), and SANDBOX_FLAGS is sandboxing.h's list in order, so the zone indexes a notice
    /// by the table the engine writes it from.
    #[test]
    fn tables_are_the_headers() {
        let h = include_str!("../../engine/host/browser/core/frame/navigable_notice.h");
        let check = |list: &str, parts: usize, read: &[(&str, usize)]| {
            let ids = header_ids(h, list);
            assert_eq!(parts, 1 + ids.len(), "{list}'s split length");
            for &(id, at) in read {
                let i = ids.iter().position(|x| x == id);
                assert_eq!(i.map(|i| 1 + i), Some(at), "{list}'s {id}");
            }
        };
        check(
            "NAVIGABLE_PROVISION_FIELDS",
            PROVISION_PARTS,
            &[
                ("DOCUMENT", p::DOCUMENT),
                ("ADDRESS", p::ADDRESS),
                ("PROVENANCE", p::PROVENANCE),
                ("DRIVEN", p::DRIVEN),
                ("PINNED", p::PINNED),
                ("ISSUER", p::ISSUER),
                ("OPENER", p::OPENER),
                ("HELD", p::HELD),
                ("CLOCK", p::CLOCK),
                ("METHOD", p::METHOD),
                ("CONTENT_TYPE", p::CONTENT_TYPE),
                ("BODY", p::BODY),
                ("SANDBOX_FLAGS", p::SANDBOX_FLAGS),
                ("TOP_LEVEL_URL", p::TOP_LEVEL_URL),
                ("PARENT", p::PARENT),
                ("CONTAINER_POLICY", p::CONTAINER_POLICY),
                ("ANCESTOR_ORIGINS", p::ANCESTOR_ORIGINS),
                ("FRAME_OWNER", p::FRAME_OWNER),
                ("CSP_SELF_ORIGIN", p::CSP_SELF_ORIGIN),
                ("COEP", p::COEP),
                ("COEP_ENDPOINT", p::COEP_ENDPOINT),
                ("COEP_REPORT_ONLY", p::COEP_REPORT_ONLY),
                ("COEP_REPORT_ONLY_ENDPOINT", p::COEP_REPORT_ONLY_ENDPOINT),
                ("REFERRER_POLICY", p::REFERRER_POLICY),
                ("ABOUT_BASE_URL", p::ABOUT_BASE_URL),
                ("STATED_TYPE", p::STATED_TYPE),
                ("STATED_BODY", p::STATED_BODY),
                ("POLICY", p::POLICY),
                ("POLICY_REPORT_ONLY", p::POLICY_REPORT_ONLY),
            ],
        );
        check(
            "NAVIGABLE_CHILD_FIELDS",
            CHILD_PARTS,
            &[
                ("CHILD", k::CHILD),
                ("CREATOR", k::CREATOR),
                ("CONTAINER_POLICY", k::CONTAINER_POLICY),
                ("SANDBOX_FLAGS", k::SANDBOX_FLAGS),
                ("PROVENANCE", k::PROVENANCE),
                ("DRIVEN", k::DRIVEN),
                ("PINNED", k::PINNED),
            ],
        );
        check(
            "NAVIGABLE_OPEN_FIELDS",
            OPEN_PARTS,
            &[
                ("CHILD", o::CHILD),
                ("CREATOR", o::CREATOR),
                ("OPENER", o::OPENER),
                ("SANDBOX_FLAGS", o::SANDBOX_FLAGS),
                ("PROVENANCE", o::PROVENANCE),
                ("DRIVEN", o::DRIVEN),
                ("PINNED", o::PINNED),
            ],
        );
        check(
            "NAVIGABLE_CREATE_FIELDS",
            CREATE_PARTS,
            &[
                ("CHILD", c::CHILD),
                ("CREATOR", c::CREATOR),
                ("ADDRESS", c::ADDRESS),
                ("TOP_LEVEL_URL", c::TOP_LEVEL_URL),
                ("CSP_SELF_ORIGIN", c::CSP_SELF_ORIGIN),
                ("COEP", c::COEP),
                ("COEP_ENDPOINT", c::COEP_ENDPOINT),
                ("COEP_REPORT_ONLY", c::COEP_REPORT_ONLY),
                ("COEP_REPORT_ONLY_ENDPOINT", c::COEP_REPORT_ONLY_ENDPOINT),
                ("REFERRER_POLICY", c::REFERRER_POLICY),
                ("PARENT", c::PARENT),
                ("CONTAINER_POLICY", c::CONTAINER_POLICY),
                ("ANCESTOR_ORIGINS", c::ANCESTOR_ORIGINS),
                ("FRAME_OWNER", c::FRAME_OWNER),
                ("SANDBOX_FLAGS", c::SANDBOX_FLAGS),
                ("PROVENANCE", c::PROVENANCE),
                ("GROUP", c::GROUP),
                ("DRIVEN", c::DRIVEN),
                ("PINNED", c::PINNED),
                ("OPENER", c::OPENER),
                ("CLOCK", c::CLOCK),
                ("METHOD", c::METHOD),
                ("CONTENT_TYPE", c::CONTENT_TYPE),
                ("BODY", c::BODY),
                ("ABOUT_BASE_URL", c::ABOUT_BASE_URL),
                ("STATED_TYPE", c::STATED_TYPE),
                ("STATED_BODY", c::STATED_BODY),
                ("POLICY", c::POLICY),
                ("POLICY_REPORT_ONLY", c::POLICY_REPORT_ONLY),
            ],
        );
        let s = include_str!("../../engine/host/browser/core/frame/sandboxing.h");
        let list = &s[s
            .find("#define SANDBOX_FLAG_LIST(X)")
            .expect("sandboxing.h declares SANDBOX_FLAG_LIST(X)")..];
        let list = &list[..list.find("\n\n").expect("the list ends at a blank line")];
        let texts: Vec<&str> = list
            .split("X(")
            .skip(1)
            .map(|x| x.split('"').nth(1).expect("an entry's text is quoted"))
            .collect();
        assert_eq!(texts, SANDBOX_FLAGS, "sandboxing.h's flag list");
        assert!(s.contains("#define SANDBOX_FLAGS_SERIALIZED_NONE \"none\""));
    }
}
