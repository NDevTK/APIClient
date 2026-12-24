//! One top-level session's instances: an engine process per agent cluster the registry holds, stepped together
//! until every one is done or stalled with nothing owed, every request paid through the zone and every notice
//! judged. A `navigable.create` the egress decision admits seats its document in a new instance of its cluster
//! (HTML §8.1.2.2 obtain a similar-origin window agent: one agent per cluster, one engine instance per agent),
//! and a `windowproxy.post` is routed as typed text to the instance holding its target, stamped with the sending
//! instance's origin from the zone's own record.
//!
//! A create whose agent cluster another instance already runs joins its document to that instance (qjs_join),
//! and a cross-agent operation (`windowproxy.*`, `object.*`) is handed to the instance holding its target and
//! answered through that instance's notices.
//!
//! A top-level traversable's document of another agent cluster (a `navigable.navigate`, a `navigable.swap`, or
//! a create with no parent) is seated the same way in its browsing context group, with the opener the zone
//! recorded when the auxiliary navigable was opened (`navigable.open`), never the one the engine claims.

//!
//! Named residual. Not covered: a due point for `world.gone`, a join and an operation's answer (written before
//! the receiver's next step), and a record reaching a receiver past its due point, which takes it late. Next
//! diffs: those due points, then a late record taken by the receiver re-executed to its due point. Absence shows
//! as an operation's answer landing in the asker before a reply that arrived earlier on the cluster's line.
//!
//! Novelty against the product: each instance reports to the record store in its stamp's partition. It is
//! handed the partition's identities before its document is parsed and before each step, and what it filed
//! (qjs_novelty_take) is folded in after each step, so what one instance learns reaches its peers at their next
//! step boundary, whatever the wall clock reads; the surface rows that changed (qjs_record_take) are folded into
//! the store's rows beside it.
//!
//! Solving instances are stepped in Level 1's order (level1.rs), up to PICK_LAG + 1 steps out at once, each
//! step's account and identities absorbed in pick order; the person's world is stepped apart from that order.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::Write;
#[cfg(target_os = "linux")]
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use apiclient_zone::egress_url::origin_serialization;
use fetch_metadata::{Mode, Origin};
use sha2::{Digest, Sha256};
use url::Url;

use apiclient_compositor::{Frame, Ink, flatten, surface_at};
use apiclient_engine::abi::{
    ENGINE_STEP_DONE, ENGINE_STEP_PARKING, ENGINE_STEP_STALLED, ENGINE_STEP_YIELD,
    EVENT_LOOP_WORK_PER_MS, InitFacts,
};
use apiclient_engine::ahead::{Ahead, AheadInk};
use apiclient_engine::process::{EngineFailure, EngineProcess, Limits, engine_text, room_is_short};
use apiclient_engine::protocol::{
    Grade, PERSON_KEY_ALT, PERSON_KEY_ALT_GRAPH, PERSON_KEY_CAPS_LOCK, PERSON_KEY_CONTROL,
    PERSON_KEY_META, PERSON_KEY_NUM_LOCK, PERSON_KEY_SHIFT, PaintLayer, PersonKey, PersonWheel,
    Picture, PointerKind,
};
use apiclient_engine::spill_store::Standing;
use apiclient_net::{Header, NetProcess};
use apiclient_sandbox::CodeFile;
use apiclient_sandbox::pump::{Next, Pump};
use apiclient_view::identity::Identity;
use apiclient_window::clipboard::{self, Selection};
use apiclient_window::{Cursor, CursorIcon, Key, Modifiers};
use apiclient_zone::chrome_request::CacheMode;
use apiclient_zone::document_name::name_parent;
use apiclient_zone::egress_policy::{
    Actor, Admission, Answerer, Body, Bytes, Decision, DocRecord, Driven, Marks, Pinned, Reach,
    Role, Stated, signal_name, signal_value_name,
};
use apiclient_zone::request_referrer::{ReferrerPolicy, request_referrer};

use crate::bad_message::{self, World, received_bad_message};
use crate::chrome::{ChromeInput, Found};
use crate::chrome_document::{ChromeState, Intent};
use crate::clipboard_access::{self, Access};
use crate::confirmation::{Answer, Ask, Confirmation};
use crate::context_menu::{Item, Menu, Place};
use crate::egress_list::{EgressList, Group};
use crate::environment;
use crate::fetch::{
    DocumentRecord, FetchId, FetchRequest, Grant, Outcome, Paused, Preview, Response, SentBy,
    UNASKED_REDIRECT, ZoneFetch, header_block, isomorphic, origin_of_url, site_of_origin,
    site_of_url,
};
use crate::gap_list::GapList;
use crate::level1::{self, Level1, Pick};
use crate::navigation_controller::{
    Application, Applied, NavigationController, NavigationId, Source, Traversal,
};
use crate::notice::{
    self, Child, Create, Effect, HandedAct, Local, Open, PersonActNotice, Provision, RouteSeed,
    SANDBOXED_ORIGIN, attest_person_act, declined, navigable_identity, sandbox_word,
    world_document,
};
use crate::operations::{self, Handed};
use crate::page_cursor;
use crate::panel_document::{self, PanelIntent, PanelState, RowRef, Section, Solver, Tab};
use crate::panel_document::{Panel, Room};
use crate::panel_width::PanelWidth;
use crate::park_store::{ParkStore, Residue, blob_digest, blob_names};
use crate::pay::{Paying, Payment};
use crate::permissions_policy::{DeclaredPolicy, DocumentPolicy, InheritedPolicy};
use crate::person_send::{Speaker, stripped};
use crate::poc_page::ATTACKER_SITE;
use crate::pointer::PointerInput;
use crate::process_singleton::{ProcessSingleton, SecondStart, StoreLock};
use crate::random_key::{self, PageSecret, RandomKey};
use crate::record_detail::ProofRun;
use crate::record_list::{self, RecordList};
use crate::registry::{
    AgentClusterKey, GroupId, InstanceId, Navigable, Opener, Registry, Seated, requests_oac,
    serialized_origin,
};
use crate::requests::{self, Asked, Held, Owed, Rendezvous};
use crate::result_delta;
use crate::scrolled::Scrolled;
use crate::send_form::{Reply, Sent};
use crate::text_edit::TextEdit;
use crate::text_filter::TextFilter;
use crate::ui::PersonAct;
use crate::web_test;
use crate::{pay, secure_context};
use apiclient_view::endpoint::{Outcome as ObservedOutcome, Part};
use apiclient_view::surface::{Feed, RefusedRow, RefusedWitness, Row, RowKey};
use apiclient_zone::omnibox::{self, Typed};
use apiclient_zone::pending::PendingLine;
use apiclient_zone::record_store::{RecordStore, Reporter};
use apiclient_zone::state_chain::Proposal;

/// PEER_RECORD_LATENCY_WORK, equal to the engine's ENGINE_REPLY_LATENCY_WORK: the
/// latency of a record one instance causes in a peer, in engine work. A placeholder heuristic with no evidence
/// (HTML §9.3.3 Posting messages names no delay); the evidence that would set it is the delivery time of
/// cross-origin messages measured in Chrome, converted at core/timing/event_loop.h's EVENT_LOOP_WORK_PER_MS.
const PEER_RECORD_LATENCY_WORK: u64 = 5_000_000;

/// How many solving picks may stand between a pick and the last one whose account and identities it reads, so
/// up to PICK_LAG + 1 solving steps are out at once. A constant, so no host's core count sets what a step is paid.
/// A placeholder: no measurement chose it.
const PICK_LAG: u64 = 3;

/// How long the page in view works without a rest before the window says so: the length from which Long Tasks API §1
/// Introduction counts a task as one the person notices.
const LONG_TASK: Duration = Duration::from_millis(50);

/// How long the person waits on a page that is asked to unload, as Chrome does (render_frame_host_impl.cc's
/// kUnloadTimeout, 500 ms): on a check if unloading is canceled, before a navigation's fetch or a close of the browser
/// goes on as if the page answered "continue", and on a closed page's unloading. Measured in Chrome 155.0.8059.84: the
/// request left 0.49 s after a 2 s `beforeunload` listener began, and as a 0.3 s one ended. Host time, which no
/// scheduler currency reads.
const UNLOAD_TIMEOUT: Duration = Duration::from_millis(500);

/// How long the browser's exit goes on for a keepalive request not yet written, once the pages have closed: Chrome
/// 159.0.8154.112 writes a beacon that waited for one of the page's six connections 0.15 s after the close, and is gone 0.2 to
/// 0.45 s after it whatever a server holds.
const EXIT_SENDS: Duration = Duration::from_millis(400);

/// HTML §7.1.5's flags this file reads, as notice.rs's SANDBOX_FLAGS orders them.
const SANDBOXED_AUXILIARY_NAVIGATION: u16 = 1 << 1;
const SANDBOX_PROPAGATES_TO_AUXILIARY: u16 = 1 << 10;

/// The engine every instance of the session runs: the shipped WASM module, compiled, or the native program the
/// development vehicle starts unsandboxed.
#[derive(Clone)]
pub enum EngineBinary {
    Wasm(Arc<CodeFile>),
    #[cfg(target_os = "linux")]
    Native(PathBuf),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// Stepped each turn.
    Running,
    /// Its last step stalled with nothing owed; a record routed into it wakes it.
    Stalled,
    /// Its frontier is done.
    Done,
    /// Its frontier was written down with members left in it: at the person's stop, or as every one rested on a refusal.
    Parked,
    /// It failed, or answered what the zone refuses, and was shut down (bad_message.rs); its failure is in the
    /// session's `gone`.
    Gone,
}

impl State {
    /// Whether the instance takes nothing more: its frontier is done or written down, or it is gone.
    fn ended(self) -> bool {
        matches!(self, State::Done | State::Parked | State::Gone)
    }
}

/// The memory kept free for the page the person sees while its solvers run, for the calls it cannot wait in: a frame's pictures and
/// their copy, some times over. A choice: a window of 1400 by 825 is 4.4 MiB.
const PAGE_RESERVE: u64 = 64 << 20;

/// What the solvers did for a page that waits for room (solver_yields).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Yield {
    /// A process of theirs ended, so there is more now.
    Freed,
    /// One is writing its frontier down, and its process ends after that.
    Waits,
    /// None of them holds any.
    None,
}

/// What an instance rested on as its frontier came to be written down.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Rest {
    /// None: it had work to run.
    Work,
    /// Its next timer or frame.
    Time,
    /// A fetch it asked for.
    Reply,
    /// A refusal, for every member; the engine wrote it down unasked.
    Refusal,
    /// An act of the person or a message of another document, as a page that finished loading does.
    Nothing,
}

/// The person's request to close the browser (the window's close, SIGINT, SIGHUP), as Chromium 155's quit takes it
/// (chrome/browser/lifetime/browser_close_manager.cc's TryToCloseBrowsers): each instance of the person's world checks
/// if unloading is canceled for its top-level traversables in turn, their unload prompts waiting for the person, and
/// only once every check continued, or ran out of UNLOAD_TIMEOUT, are the traversables closed and the session stopped;
/// a canceled check withdraws the request (CancelBrowserClose) and the browser runs on.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Quit {
    Idle,
    Checking {
        /// The instances whose check is still to run, in order, the first one handed its `quit` and not yet answered.
        asked: VecDeque<InstanceId>,
        /// When the first one's check times out; None while the person reads a prompt it showed.
        until: Option<Instant>,
    },
    /// Every check continued: the person's world closes (person_closed) and the session stops.
    Committed,
}

/// The person's close of the window as one instance of the person's world takes it (person_closed).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Close {
    NotHanded,
    /// Handed, and the instance has not rested since its last delivery.
    Running,
    /// Handed, and the instance rested with nothing delivered since: its share of the close has run.
    Rested,
}

/// A record another instance's notice caused here, written before this instance's next step.
enum Delivery {
    /// `sent` is the sender's own reply clock at the notice, the point the record's world vector is read at.
    Route {
        record: String,
        stamp: String,
        due: i64,
        sent: u64,
    },
    WorldGone(String),
    /// A cross-agent operation the zone hands this instance to perform (qjs_perform), due as a Route is.
    Perform {
        token: String,
        record: String,
        due: i64,
        sent: u64,
    },
    /// A peer timeline's completion for this instance's rendezvous `req` (qjs_host_answer_remote), with the
    /// answering instance's reply clock at the answer; the zone's own answer has neither a world nor a clock.
    Answer {
        req: u32,
        world: String,
        marks: String,
        sent: Option<u64>,
        completion: String,
    },
    /// No peer timeline will answer this instance's rendezvous `req` again (qjs_host_answers_exhausted).
    Exhausted(u32),
    /// A second document of this instance's agent cluster (qjs_join): its bytes, its qjs_init facts in order
    /// and its arrival word.
    Join {
        html: Vec<u8>,
        facts: Vec<Vec<u8>>,
        arrival: String,
    },
    /// The person's act the person's world stated, relayed to the solving instance re-executing that world
    /// (qjs_person_act), and that world's end (qjs_person_ended).
    PersonAct(String),
    PersonEnded,
    /// The person's navigation of the presented traversable began (qjs_person_navigate), and the person left it for
    /// another instance's document (qjs_person_leave): written before the presented instance's next step, so no
    /// call reaches a process whose step is out.
    PersonNavigate,
    /// The person entered an address that is a fragment of the presented document's (qjs_person_fragment), written
    /// before the instance's next step.
    PersonFragment(String),
    /// The person traversed by this delta to an entry the instance holds (qjs_person_traverse), written before its next step.
    PersonTraverse(i32),
    /// The person chose this editing command in the window's menu (qjs_person_command), written before the instance's next
    /// step.
    PersonCommand(&'static str),
    /// The history entry of the document that became the page's, before its first script runs.
    HistoryEntry(String),
    /// The person asked to close the browser (qjs_person_quit), written before the instance's next step.
    PersonQuit,
    /// The person navigated away from the instance's page, or `closed` it (qjs_person_leave): the last of their acts on it.
    PersonLeave {
        closed: bool,
    },
    /// The display's next reading the person's window stated with a resize (qjs_person_display), which the
    /// solving instance re-executing the person's world adopts before that world's resize act is relayed.
    PersonDisplay(String),
    /// The answer a fetch of the zone ended with, and the line it answers, owed until it is written.
    Owed {
        owed: Owed,
        clears: Clears,
    },
}

/// The line a delivered answer stops being owed for.
enum Clears {
    /// A `qjs_pending` request, by its identity.
    Line(String),
    /// A rendezvous, by its id.
    Req(u32),
}

/// Whose request a waiting route's load makes (`load_route`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum RouteAsk {
    /// The attack's own open of a claimed address.
    Outside,
    /// The person's navigation from another page, made again.
    Navigated,
    /// A person typing the address.
    Typed,
}

/// How a document's load ended, as seating reads it: the zone's refusal, Fetch's network error, or the
/// response's URL, header list and bytes (fetched now, or held from the instance's own load).
enum Load {
    Refused(String),
    Failed(String),
    Loaded {
        url: String,
        headers: Vec<Header>,
        body: Vec<u8>,
        /// The referrer of the document it creates (HTML §7.5.1), empty for none.
        referrer: String,
    },
}

impl Load {
    fn of(outcome: Outcome) -> Load {
        match outcome {
            Outcome::Declined(token) => Load::Refused(token),
            Outcome::NetworkError { why, .. } => Load::Failed(why),
            Outcome::Redirect(_) => unreachable!("{UNASKED_REDIRECT}"),
            Outcome::Response(r) => Load::Loaded {
                url: r
                    .url_list
                    .last()
                    .expect("a response's URL list is never empty")
                    .clone(),
                headers: r.headers,
                body: r.body,
                referrer: r.referrer,
            },
        }
    }
}

/// HTML §7.4.2.2 Beginning navigation's request of `address` for `destination`, made from `client`'s document:
/// mode `navigate`, credentials `include`, its referrer that document, and a body only for §7.4.5 step 6's POST
/// resource; `marks` are the notice's provenance, drive mark and witness mark, `role` the asking instance's,
/// and `not_before` when real time reaches the notice's clock.
/// Named residual. Not covered: the address `client`'s document has now, where the zone's record of it is of the document
/// seated before it or of its address before history.pushState(). Next diff states the referrer source on
/// navigable_notice.h's create and provision records, as `document.fetch` does. Absence shows as: a cross-origin frame's
/// request under `unsafe-url` naming the page's earlier address.
fn navigation_request(
    address: &str,
    destination: &str,
    client: &Seated,
    referrer_policy: ReferrerPolicy,
    post: &Option<(String, Vec<u8>)>,
    (provenance, driven, pinned): (Reach, Driven, Pinned),
    (role, not_before): (Role, Instant),
) -> FetchRequest {
    let (page_headers, body, body_class, method) = match post {
        None => (Vec::new(), None, Body::None, "GET"),
        Some((ctype, bytes)) => (
            vec![(
                b"Content-Type".to_vec(),
                ctype.as_bytes().to_vec(),
                Bytes::Concrete,
            )],
            Some(bytes.clone()),
            Body::Concrete,
            "POST",
        ),
    };
    FetchRequest {
        method: method.to_owned(),
        url: address.to_owned(),
        destination: destination.to_owned(),
        mode: Mode::Navigate,
        credentials: "include".to_owned(),
        referrer: client.record.url.clone(),
        referrer_policy,
        page_headers,
        body,
        body_class,
        provenance,
        pinned,
        driven,
        address: Bytes::Unstated,
        actor: Actor::Page,
        unsafe_request: false,
        use_cors_preflight: false,
        integrity: String::new(),
        cache_mode: CacheMode::Default,
        not_before,
        client: Some(client.record.clone()),
        again: false,
        asker: role.into(),
        asks_redirects: false,
        keepalive: false,
    }
}

/// What a send is asked about with: every byte of its head but the cookies' values.
fn sent_lines(p: &Preview) -> Vec<String> {
    let mut l = vec![format!("{} {}", p.method(), p.url())];
    l.extend(p.headers().iter().map(|(n, v)| format!("{n}: {v}")));
    l.push(if p.cookies.is_empty() {
        "No cookies".to_owned()
    } else {
        let named = |c: &String| match c.as_str() {
            "" => "(one with no name)".to_owned(),
            c => c.to_owned(),
        };
        let names: Vec<String> = p.cookies.iter().map(named).collect();
        format!("Cookies: {}", names.join(", "))
    });
    l
}

/// How a send's fetch ended, as the form shows it.
fn sent_outcome(o: &Outcome) -> Sent {
    let reply = |r: &Response| Reply {
        status: r.status,
        url: r.url_list.last().cloned().unwrap_or_default(),
        headers: r
            .headers
            .iter()
            .map(|h| (isomorphic(&h.name), isomorphic(&h.value)))
            .collect(),
        body: r.body.clone(),
    };
    match o {
        Outcome::Declined(why) => Sent::Failed(why.clone()),
        Outcome::NetworkError { why, .. } => Sent::Failed(why.clone()),
        Outcome::Redirect(p) => Sent::Redirected {
            reply: reply(&p.response),
            target: p.target.clone(),
            followed: p.resumable,
        },
        Outcome::Response(r) => Sent::Replied(reply(r)),
    }
}

/// What the session does with the outcome of one of the zone's fetches.
enum Then {
    /// Answers instance `at`'s pending line.
    Pay {
        at: InstanceId,
        payment: Payment,
        key: String,
    },
    /// Answers instance `at`'s rendezvous.
    Rendezvous { at: InstanceId, r: Rendezvous },
    /// Seats the child navigable's document.
    Provision(Box<Provisioning>),
    /// Seats a top-level traversable's document.
    TopLevel(Box<TopLevel>),
    /// Seats a route's document (`load_route`) as a new solving root: its site, name, address and record.
    Route {
        site: String,
        name: String,
        address: String,
        record: DocRecord,
        claim: Option<(String, Identity)>,
        /// How it is asked for.
        ask: RouteAsk,
        chain: Option<Proposal>,
    },
    /// Shows the reply of the person's send of this number in the solver panel's form.
    PersonSend(u64),
    /// Seats the person's top-level document in a new engine process: the seed, or a navigation of the person's
    /// traversable the window's session history began.
    Seed {
        seed: String,
        navigation: Option<NavigationId>,
    },
}

/// A `navigable.create` whose load is out: what seating its document needs once the load ends.
struct Provisioning {
    at: InstanceId,
    c: Create,
    creator: Seated,
    sandbox: u16,
    /// Permissions Policy §9.5's inherited policy the instance stated for the child's document, which the zone
    /// floors once the load has given the child its origin.
    policy: InheritedPolicy,
    record: DocRecord,
    what: String,
}

/// A top-level traversable's document another agent cluster hosts (an auxiliary navigable created at its
/// destination, or a navigation into a peer or a new browsing context group), whose load is out or held: what
/// seating it needs.
struct TopLevel {
    /// The instance whose notice asked.
    at: InstanceId,
    document: String,
    address: String,
    /// The browsing context group its browsing context is in.
    group: GroupId,
    /// HTML §7.2.2.4's opener its browsing context has: the engine's identity token and the zone's record.
    opener: Option<(String, Opener)>,
    /// Whether a peer holds a WindowProxy for its navigable.
    referenced: bool,
    /// Whether that navigable is the traversable the window presents.
    presented: bool,
    record: DocRecord,
    sandbox: u16,
    /// The asking flow's reply clock.
    clock: u64,
    what: String,
}

/// A document the zone seats in its agent cluster's instance: the instance that holds the cluster, or a new
/// one of it.
struct NewDocument<'a> {
    /// The instance whose notice asked.
    by: InstanceId,
    group: GroupId,
    cluster: AgentClusterKey,
    seated: Seated,
    html: Vec<u8>,
    facts: InitFacts<'a>,
    referenced: bool,
    /// Whether the window presents its traversable, once the document that asked is left.
    presented: bool,
    cookies: Option<String>,
    clock: u64,
    what: &'a str,
}

/// A routed record (`route`) to a child whose load is out, routed once its document is seated or refused.
struct HeldPost {
    from: InstanceId,
    record: String,
    marks: String,
    sender: String,
    clock: u64,
}

/// The load of an `address` whose response the notice states, for which nothing is sent. Its document's referrer is what a
/// request from the document at `initiator` under `policy` would carry, as Chrome 159.0.8154.112 gives an iframe srcdoc
/// document its container's origin; HTML §7.5.1 has none, for want of a request.
fn local_load(address: &str, local: &Local, initiator: &str, policy: ReferrerPolicy) -> Load {
    match &local.response {
        Some((content_type, body)) => Load::Loaded {
            url: address.to_owned(),
            headers: vec![Header {
                name: b"Content-Type".to_vec(),
                value: content_type.clone(),
            }],
            body: body.clone(),
            referrer: request_referrer(initiator, policy, initiator, address).unwrap_or_default(),
        },
        None => Load::Failed(format!("{address} names no response")),
    }
}

/// The identity of a `qjs_pending` request (solver/pending_index.h's PendRequestKey), which one qjs_provide
/// answers whichever of its lines named it.
fn identity_key(p: &PendingLine) -> String {
    [
        &p.method,
        &p.mode,
        &p.referrer_policy,
        &p.referrer,
        &p.headers_key,
        &p.body_key,
        &p.occurrence,
        &p.url,
    ]
    .map(String::as_str)
    .join("\t")
}

/// `f`'s facts in qjs_init's order, owned.
fn facts_owned(f: &InitFacts<'_>) -> Vec<Vec<u8>> {
    [
        f.url,
        f.doc_id,
        f.headers,
        f.top_level_url,
        f.inherited_csp,
        f.inherited_csp_report_only,
        f.inherited_csp_self_origin,
        f.inherited_coep,
        f.inherited_coep_endpoint,
        f.inherited_coep_report_only,
        f.inherited_coep_report_only_endpoint,
        f.inherited_referrer_policy,
        f.parent_navigable,
        f.opener_navigable,
        f.container_policy,
        f.ancestor_origins,
        f.frame_owner,
        f.creation_sandbox_flags,
        f.about_base_url,
        f.referrer,
    ]
    .iter()
    .map(|b| b.to_vec())
    .collect()
}

/// facts_owned's vector read back as the facts.
fn facts_view(v: &[Vec<u8>]) -> InitFacts<'_> {
    InitFacts {
        url: &v[0],
        doc_id: &v[1],
        headers: &v[2],
        top_level_url: &v[3],
        inherited_csp: &v[4],
        inherited_csp_report_only: &v[5],
        inherited_csp_self_origin: &v[6],
        inherited_coep: &v[7],
        inherited_coep_endpoint: &v[8],
        inherited_coep_report_only: &v[9],
        inherited_coep_report_only_endpoint: &v[10],
        inherited_referrer_policy: &v[11],
        parent_navigable: &v[12],
        opener_navigable: &v[13],
        container_policy: &v[14],
        ancestor_origins: &v[15],
        frame_owner: &v[16],
        creation_sandbox_flags: &v[17],
        about_base_url: &v[18],
        referrer: &v[19],
    }
}

/// A route a page declared, before Level 1 picks it: everything its load states, and nothing sent or seated.
struct WaitingRoute {
    /// The declaring instance and its document, for the line its load prints.
    from: InstanceId,
    issuer: String,
    /// The site its document ranks under.
    site: String,
    address: String,
    provenance: Reach,
    driven: Driven,
    pinned: Pinned,
    record: DocRecord,
    claim: Option<(String, Identity)>,
    /// The run of a chain across pages it is loaded for (`join_chains`).
    chain: Option<Proposal>,
}

/// The cadence an instance's surface is read at while its frontier runs, since a real page's rarely drains: an output
/// cadence, which orders nothing the scheduler runs. The step that ends a frontier is read at once.
const PARTIAL_EVERY: Duration = Duration::from_millis(750);

/// The share of its time an instance's surface reads may take, as one part in this many: a surface that costs more to
/// read than the cadence allows is read less often, so what a run finds never slows what it runs.
const PARTIAL_SHARE: u32 = 20;

struct Instance {
    id: InstanceId,
    process: EngineProcess,
    /// The instance runs the person's own world (qjs_set_observed_world): one world, forking nothing.
    observed: bool,
    url: String,
    /// The key its park is kept under in the park store: its first document's name and address (residue_key).
    residue: String,
    /// The instance's origin as a receiving page reads a sender's (HTML §7.1.1: `null` for an opaque one).
    stamp: String,
    /// Where the instance's reply clocks start on the cluster's line (reply-schedule.js's path origin).
    path_origin: u64,
    state: State,
    /// Its frontier is to be written down: asked by the zone (qjs_request_park), or begun by the engine.
    parking: bool,
    /// What it rested on when the person's stop reached it; None before one.
    rest: Option<Rest>,
    /// Its last step answered ENGINE_STEP_PARKING: members of its frontier are written, so nothing is handed to it
    /// until a step answers DONE.
    writing: bool,
    /// When its surface document was last read (surface_partial), and whether a step has run since.
    /// Where the page's own run stands in it, as its last surface document said (solver/engine.h's engine_page_run_json).
    page_run: serde_json::Value,
    last_partial: Instant,
    /// …and what that read took, composing, decoding and folding it.
    partial_took: Duration,
    partial_owed: bool,
    inbox: Vec<Delivery>,
    /// Its account with the record store, in the partition of its stamp.
    reporter: Reporter,
    /// Its origin's site (HTML §7.1.1.1 Sites), the Level 1 tree's node above it.
    site: String,
    /// The person navigated away from its document (person_left), or closed the window (person_closed): it is
    /// handed no act after that.
    left: bool,
    /// The unload of the document it left ended (`unload.done`).
    unloaded: bool,
    /// Since when the page it shows the person is at work without a rest.
    busy: Option<Instant>,
    /// Its page is left and unloaded, so its frontier is written down and its process ends (end_left).
    ends: bool,
    /// Its room was taken for a page the person sees (make_room), so it ended before it had run what it could.
    yielded: bool,
    /// Where the person's close stands in it (person_closed), and when it no longer waits for the page's unloading.
    close: Close,
    close_until: Option<Instant>,
    /// The last display reading of the environment it resumed a residue under; None for one that resumed none.
    resumed_reading: Option<u32>,
    /// The history entry its first document was seated at, which its park keeps (park_store.rs's Residue).
    seated_at: Option<String>,
    /// The run of a chain across pages it makes (`join_chains`).
    chain: Option<Proposal>,
    /// The quits handed to it whose `quit.checked` it has not stated.
    quits_owed: u32,
    /// The person's instance whose document this one's navigation replaced, while that document's unload runs:
    /// HTML §7.4.6.1 apply the history step runs afterPotentialUnloads, after which this document's scripts may run,
    /// once the unload ended (`unload.done`), so this instance takes no step until then. Only for a same-site
    /// navigation: Chrome 155 unloads a cross-site document in its own renderer process in parallel, measured
    /// running the new document's script while the old one's pagehide listener still ran.
    after_unload: Option<InstanceId>,
    /// Its worlds a peer may hold a segment of: each field of a world vector its posts, operations and answers
    /// carried that names one of its own documents, less those it announced gone (`world.gone`).
    crossed: BTreeSet<String>,
    /// When it was seated, the instant its clock's 0 stands for while nothing paces it.
    seated: Instant,
    /// How its clock keeps real time; None for a solving instance, whose clock is work alone.
    pace: Option<Pace>,
    /// The serial and the content of the last frame the zone took of each document it holds (qjs_paint_serial), "" its
    /// root's: a child document's frame is of its embedder's content alone.
    painted: BTreeMap<String, (u64, u64)>,
    /// The person's acts the zone handed it that it has not yet stated performed: the zone's record a `person.act`
    /// notice is attested against (attest_person_act).
    handed: VecDeque<HandedAct>,
    /// What the act its world performs may still do with the person's clipboard. Nothing between acts.
    clipboard: Access,
}

/// An instance whose page's timers and frames keep real time (qjs_pace_clock): real time follows its clock from one
/// wait to the next, so a page kept busy past several deadlines runs them late and never makes up for them in a
/// burst, as Chrome's timers do not.
struct Pace {
    /// An instant and the moment of the instance's clock, in milliseconds, it stands for.
    from: (Instant, f64),
    /// The moment the resting instance waits for, and when that is.
    wait: Option<(Instant, f64)>,
}

impl Pace {
    fn new(now: Instant) -> Pace {
        Pace {
            from: (now, 0.0),
            wait: None,
        }
    }

    /// The instance, asked at `now`, waits for moment `ms` of its clock. A moment real time already passed is due at
    /// once and stands for `now`.
    fn waits(&mut self, ms: f64, now: Instant) {
        let ahead = Duration::from_secs_f64((ms - self.from.1).max(0.0) / 1000.0);
        self.wait = Some(((self.from.0 + ahead).max(now), ms));
    }

    /// The moment to tell the instance, once its wait is over at `now`.
    fn reached(&mut self, now: Instant) -> Option<f64> {
        let wait = self.wait.take_if(|(at, _)| *at <= now)?;
        self.from = wait;
        Some(wait.1)
    }
}

impl Instance {
    /// When real time reaches the moment `clock` of its clock, before which nothing its worlds asked then leaves
    /// (fetch.rs's FetchRequest::not_before).
    /// Named residual. Not covered: a solving session resumed from a park, whose timelines' moments are counted from its
    /// new seating, so a request asked late in the page's life waits that long again. Next diff builds: the real time
    /// the earlier sessions reached, kept with the park. Its absence shows as a granted request of a resumed session
    /// that leaves later than its page's own clock says.
    fn asked_at(&self, clock: u64) -> Instant {
        let ms = clock as f64 / EVENT_LOOP_WORK_PER_MS;
        let (at, base) = self.pace.as_ref().map_or((self.seated, 0.0), |p| p.from);
        at + Duration::from_secs_f64((ms - base).max(0.0) / 1000.0)
    }

    /// When its owed partial is read: PARTIAL_EVERY after its last one, or as long after as keeps the reads within
    /// PARTIAL_SHARE.
    fn partial_at(&self) -> Instant {
        self.last_partial + PARTIAL_EVERY.max(self.partial_took * (PARTIAL_SHARE - 1))
    }

    /// Its frontier is written down from its next step on (send_step), and its process then ends.
    fn write_down(&mut self) {
        self.ends = true;
        self.state = State::Running;
    }

    /// Its frontier begins to be written down, stated as `[host] @PARKING <json>` with what it rested on: `rest`, unless
    /// the person's stop found it (note_rests).
    fn begin_park(&mut self, rest: Rest) {
        self.parking = true;
        let rest = *self.rest.get_or_insert(rest);
        eprintln!(
            "[host] @PARKING {}",
            serde_json::json!({"instance": self.id.0, "person": self.observed, "rest": format!("{rest:?}")})
        );
    }

    /// The state its last step ended it in, by the count its last result document `doc` states of what a park wrote,
    /// each park begun or written stated as `[host] @PARKED <json>`, `members` the ones
    /// written and `left` the ones the store had no room for.
    fn end_park(
        &self,
        doc: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<State, EngineFailure> {
        let count = |k: &str| {
            let n = doc.get(k).and_then(serde_json::Value::as_u64);
            n.ok_or_else(|| EngineFailure(format!("the result document states no count {k}")))
        };
        let (records, bytes, left, members) = (
            count("_parkRecords")?,
            count("_parkBytes")?,
            count("_parkLeft")?,
            count("_parkMembers")?,
        );
        if self.parking || records > 0 {
            eprintln!(
                "[host] @PARKED {}",
                serde_json::json!({"instance": self.id.0, "person": self.observed, "members": members,
                                   "records": records, "bytes": bytes, "left": left})
            );
        }
        Ok(if records > 0 {
            State::Parked
        } else {
            State::Done
        })
    }

    /// Whether it rests until real time reaches its next timer or frame.
    fn waits_for_time(&self) -> bool {
        self.state == State::Stalled && self.pace.as_ref().is_some_and(|p| p.wait.is_some())
    }
}

/// The picture the window shows: `document` of instance `at`, whose next one may be the page already, so an act on what
/// the person sees is the document's they see it of or nobody's.
#[derive(PartialEq)]
struct Last {
    at: InstanceId,
    document: String,
    picture: Picture,
}

/// A document a navigation of the presented page's own leads to, seated in another instance, whose scripts wait until the
/// page's instance states that the navigation goes on to it (`history.leave`) and has unloaded its own document.
struct Arriving {
    from: InstanceId,
    at: InstanceId,
    cluster: (GroupId, AgentClusterKey),
    document: String,
    url: String,
    /// The display's last reading as it was seated, and the person's resizes since.
    display_call: u32,
    resizes: Vec<PersonAct>,
}

/// The page the person's navigation leaves: its instance, and the name of its document, which is the page again if the
/// navigation is stopped.
struct LeftPage {
    at: InstanceId,
    page: Option<String>,
}

/// Where the person's world is shown: the window's sink for its pictures, and the instance holding the
/// person's top-level document once one is seated.
struct PageView {
    /// The window's sink for the person's world's pictures: None while it has none to show, as a crashed tab.
    show: Box<dyn FnMut(Option<Picture>)>,
    /// What closes the window (close_window), and closed it already where the session was held.
    quit: std::sync::Arc<crate::quit_watch::QuitWatch>,
    raise: Box<dyn Fn()>,
    /// The window's pointer over the page: the sink, the cursor of each document under it, and the one it has.
    dress: Box<dyn Fn(Cursor)>,
    cursors: BTreeMap<String, Cursor>,
    dressed: Cursor,
    root: Option<InstanceId>,
    /// The document the person's top-level traversable shows, by name: the root's first, or the one a navigation of the
    /// page's own made since.
    page: Option<String>,
    /// The page's title, empty while its document has stated none, and whether that document loads still.
    title: String,
    page_loads: bool,
    /// The fetch of a navigation of the page's own, until it is answered.
    navigates: Option<FetchId>,
    /// Who asked for each document a navigation of the page's own fetched, until the page goes on to it.
    sources: BTreeMap<String, Source>,
    arriving: Option<Arriving>,
    /// The instance whose document the person navigated away from, until the navigation's document is seated:
    /// HTML §7.4.6.1 unloads the displayed document when the new one is applied, and a navigation that is not
    /// applied leaves it in place.
    leaving: Option<LeftPage>,
    /// The proof the person opened, until its page is left.
    proof: Option<OpenedProof>,
    /// The address the person entered last that the presented instance was handed as a fragment navigation.
    entered: Option<String>,
    /// The person's navigation while the presented document's check if unloading is canceled runs.
    check: Option<UnloadCheck>,
    /// The unload prompts the person's world's paused tasks asked, oldest first; the surface shows the first.
    prompts: VecDeque<Prompt>,
    /// The person's acts in the page's area, as the window's thread hands them, and those taken from it that no
    /// instance has been handed yet, each with the document it goes to: a click's, as the zone's hit test routed
    /// it, or None for the root's document when it is handed. An act waits while its instance's step is out.
    acts: Receiver<PersonAct>,
    owed: VecDeque<(Option<String>, PersonAct)>,
    /// The display's latest reading the window stated (environment.rs's `reading`), which the session's
    /// environment holds, and the one the root's top-level traversable shows: the latest its instance adopted,
    /// and each resize handed to it since.
    display_call: u32,
    root_call: u32,
    /// Where the chrome's state goes: the chrome thread, which draws each one (chrome.rs); and the intents its
    /// hit test found, which the zone validates against the state it showed.
    chrome: Sender<ChromeInput<ChromeState>>,
    intents: Receiver<Found<ChromeState>>,
    /// The chrome's state as the zone keeps it.
    shown: ChromeState,
    /// The session history of the person's top-level traversable.
    history: NavigationController,
    panel: PanelView,
    /// The last whole picture of the person's top-level document, which stays until the page's next document has one, and
    /// the last picture of each child document another of the person's
    /// instances paints, which the zone composes into it (`composed`).
    last: Option<Last>,
    /// The document whose last frame was withheld, being blank and the document still loading.
    withheld: Option<(InstanceId, String)>,
    surfaces: BTreeMap<String, Picture>,
    /// The page as the person scrolled it while its own frame is not there yet, and the picture of that, which `last` is
    /// behind.
    scrolled: Scrolled,
    slid: Option<Picture>,
    /// The serial of the page's frame `last` is, None where that is another page's or none.
    marked: Option<u64>,
    /// Device pixels per CSS pixel, the scale of every picture the zone composes (environment.rs).
    ratio: f64,
    /// How many context menus were opened, which numbers them, and what the open one is over: the instance, and the
    /// address of the link there.
    menus: u32,
    menu_at: Option<(InstanceId, Option<String>)>,
    /// The person's presses the zone handed each document, which bound the activations routed to its ancestors.
    presses: BTreeMap<String, Presses>,
    mouse: Mouse,
}

/// Where the person's mouse is among the documents of the page they see, as Chromium's RenderWidgetHostInputEventRouter
/// keeps it: the documents it is over, the top-level one first and each embedding the next, and the one a press began
/// in, which keeps the pointer until every button is up.
#[derive(Default)]
struct Mouse {
    /// The documents under the pointer, the page first and the innermost last.
    over: Vec<String>,
    grab: Option<String>,
    /// The pointer acts handed so far, which number them.
    acts: u32,
    /// When the next move may be handed, one frame after the last, and whether one is held until then.
    next_move: Option<Instant>,
    held: bool,
}

/// The page past the window's edges as it was asked of the engine process `peer`.
struct Reading {
    peer: u64,
    margin: i32,
    asked: Instant,
}

/// The pointer over what says nothing of it.
const ARROW: Cursor = Cursor::Named(CursorIcon::Default);

/// The time between two moves handed to a document: a frame at the refresh rate the engine models (rendering.c's 60 Hz),
/// since Chrome dispatches the moves of a frame as one before it renders.
const MOVE_EVERY: Duration = Duration::from_micros(16_667);

/// How much of the page is read past each edge of the window, in windows. A choice: a turn of the wheel is a seventh of one
/// or less, and a page's frame for it takes a second or two at the most on the largest pages measured.
const AHEAD_WINDOWS: u32 = 1;

/// A person's world and the solving browsing context group re-executing it (ROOT_NAME's group). Each document of
/// the person's world has its counterpart there under the same creation path below the root (operations.rs's
/// observed_name reads the two namespaces alike), so a document's acts go to the solving instance its counterpart
/// is seated in, whichever of the person's instances performed them.
struct Replay {
    person: GroupId,
    /// None while the trunk waits for the park store (WaitingTrunk).
    solving: Option<GroupId>,
    display: ReplayedDisplay,
    /// The records of acts on documents whose counterpart no solving instance has seated yet, by that counterpart's
    /// name, in the person's order: the re-execution has not created it yet.
    held: BTreeMap<String, Vec<String>>,
}

/// The window's display readings as the solving root of a replay counts them. One that resumes a residue runs under the
/// environment of the run that parked it, whose own later readings come before every one of this window's.
struct ReplayedDisplay {
    /// The window's reading the person's world began on; each later one is an act of that world.
    first: u32,
    /// The last of the window's readings the trunk's record holds.
    held: u32,
    /// How far the trunk's calls are ahead of the window's.
    ahead: i64,
    /// The later readings handed to the person's world while the trunk waits, in order.
    waiting: Vec<(u32, String)>,
}

impl ReplayedDisplay {
    fn call(&self, window: u32) -> u32 {
        u32::try_from(i64::from(window) + self.ahead)
            .expect("a reading after the first is after the trunk's first")
    }

    /// The trunk seated: `resumed` is the last reading of the residue's environment, and None for a trunk of this
    /// session's, which holds the window's up to `window`. Answers the waiting readings it is still to be handed.
    fn seated(&mut self, resumed: Option<u32>, window: u32) -> Vec<String> {
        let waiting = std::mem::take(&mut self.waiting);
        let Some(last) = resumed else {
            self.held = window;
            return Vec::new();
        };
        self.ahead = i64::from(last) - i64::from(self.first);
        self.held = waiting.last().map_or(self.first, |(call, _)| *call);
        waiting
            .iter()
            .map(|(call, r)| environment::as_call(r, self.call(*call)))
            .collect()
    }

    /// The window's reading `call` handed to the person's world: what the trunk, `seated` or not, is handed of it now.
    fn next(&mut self, call: u32, reading: &str, seated: bool) -> Option<String> {
        if !seated {
            self.waiting.push((call, reading.to_owned()));
            return None;
        }
        if call <= self.held {
            return None;
        }
        self.held = call;
        Some(environment::as_call(reading, self.call(call)))
    }

    /// An attested act's record as the trunk performs it: a resize names the reading by the trunk's own call.
    fn act(&self, record: String) -> String {
        if self.ahead == 0 || !record.starts_with("resize\t") {
            return record;
        }
        let mut fields: Vec<&str> = record.split('\t').collect();
        let detail: serde_json::Value =
            serde_json::from_str(fields[3]).expect("the zone composed the detail");
        let window = detail["displayCall"]
            .as_u64()
            .and_then(|c| u32::try_from(c).ok())
            .expect("the zone states a resize's reading");
        let detail = serde_json::json!({"displayCall": self.call(window)}).to_string();
        fields[3] = &detail;
        fields.join("\t")
    }
}

/// A document of the person's whose solving instance is not seated yet: the frontier that instance resumes is still being
/// written down, by the finishing host of the last session or by the instance of an earlier visit (seat_waiting).
struct WaitingTrunk {
    doc: pay::SeedDocument,
    /// The person's root instance it re-executes; None for one that failed as it was seated.
    person: Option<InstanceId>,
    /// The replay, where the person's world ended first.
    ended: Option<Replay>,
}

/// The person's navigation of the presented traversable from the browser UI while HTML §7.4.2.2 navigate's
/// in-parallel check if unloading is canceled (§7.4.2.4) runs in the instance presenting the document it leaves:
/// the fetch begins on the instance's answer or once UNLOAD_TIMEOUT passed, and the navigation's document is
/// seated only once the check answered, as Chrome commits only once the `beforeunload` listeners returned.
struct UnloadCheck {
    at: InstanceId,
    address: String,
    cache_mode: CacheMode,
    id: NavigationId,
    /// When the check was written into the instance; None while it waits for the instance's next step.
    asked: Option<Instant>,
    /// The instance stated the check ended, or it ended itself.
    answered: bool,
    /// The navigation's fetch has begun.
    begun: bool,
    /// The person stopped the navigation before the fetch began: it goes nowhere, and the instance's answer is taken.
    stopped: bool,
    /// An unload prompt was shown before the fetch began, which stops the timeout as Chrome's dialog stops its
    /// unload timer: the check then ends only with its answer.
    prompted: bool,
    /// Each navigation fetch that ended before the check answered, in order, as `Then::Seed`'s fields.
    held: Vec<(String, Option<NavigationId>, Outcome)>,
}

/// A finding's proof the person opened in their page: the navigation, the marker its witness posts, and whether its
/// document is the one shown.
struct OpenedProof {
    id: NavigationId,
    marker: String,
    seated: bool,
}

/// HTML §7.4.2.4's unload prompt a task of the person's world paused on: its instance, the rendezvous the person's
/// answer is written to, and the surface's ask.
struct Prompt {
    at: InstanceId,
    req: u32,
    ask: u64,
}

/// A trunk's unload prompts against the person's answers: the rendezvous it asked that no relayed answer has met yet,
/// the answers relayed before it asked, each in order, and whether the person's world ended, after which no person
/// answers one.
#[derive(Default)]
struct TrunkPrompts {
    asked: VecDeque<u32>,
    answered: VecDeque<bool>,
    ended: bool,
}

/// HTML §6.4.2's activation triggering input events one press of the person's dispatches: `pointerdown` with
/// pointerType "mouse" and `mousedown`, each notified before it is dispatched (mouse_event_manager.c).
const ACTIVATION_EVENTS_PER_PRESS: u32 = 2;

/// The person's presses handed to one document, in activation triggering input events, and the activations the
/// zone routed for each of its ancestors since: one per event, so an instance holding the document activates
/// another instance's document only as often as the person's input notified it.
#[derive(Default)]
struct Presses {
    events: u32,
    routed: BTreeMap<String, u32>,
}

/// What the session does to the window itself.
pub struct WindowSinks {
    /// Shows a picture of the person's world, or none while it has none (a crashed tab).
    pub show: Box<dyn FnMut(Option<Picture>)>,
    /// What closes the window, as the session begins to stop or where it is held.
    pub quit: std::sync::Arc<crate::quit_watch::QuitWatch>,
    /// Brings the window to the person's front.
    pub raise: Box<dyn Fn()>,
    /// What the pointer looks like over the page.
    pub dress: Box<dyn Fn(Cursor)>,
}

/// The page area's display as the window opened: its environment lines and the device pixel ratio they state.
pub struct PageDisplay {
    pub environment: String,
    pub ratio: f64,
}

/// The zone's end of the solver panel: the panel thread that draws it (chrome.rs over panel_document.rs) and
/// the intents its hit test found, the window's layout, which docks the panel while it is open, and the Surface
/// list the zone keeps from the record store's feed.
pub struct PanelLink {
    pub to: Sender<ChromeInput<Panel>>,
    pub intents: Receiver<Found<Panel>>,
    /// The window's sink for whether the panel is docked.
    pub layout: Box<dyn FnMut(bool)>,
    /// How many row slots the panel's document holds, and what the panel's area has room for.
    pub slots: usize,
    pub room: Room,
    /// Where the width the person gives it is kept.
    pub width: PanelWidth,
    /// The window's sink for the confirmation it draws over everything (confirmation.rs), and the person's
    /// answers.
    pub confirm: Box<dyn FnMut(Option<Confirmation>)>,
    pub answers: Receiver<Answer>,
}

/// A grant the zone asked the person to confirm: the ask's number, the origin and the values it permits there,
/// exactly as the surface showed them.
struct GrantAsk {
    ask: u64,
    origin: String,
    permits: Vec<(&'static str, &'static str)>,
}

/// The row the arrow keys stand on: one by what it is, or the first or the last in view of the next state shown.
enum RowCursor {
    On(RowRef),
    First,
    Last,
}

struct PanelView {
    link: PanelLink,
    open: bool,
    tab: Tab,
    findings: RecordList,
    api: RecordList,
    egress: EgressList,
    gaps: GapList,
    /// What the person types to filter every tab.
    filter: TextFilter,
    /// Where the solving stood as the last turn saw it.
    solver: Solver,
    behind: Option<(u64, u64)>,
    /// The state the panel was last handed; None before it first opened.
    shown: Option<PanelState>,
    /// Whether the panel has the person's keys: they clicked in it last, and not in the page or the toolbar.
    focused: bool,
    cursor: Option<RowCursor>,
    /// The wheel's turn over the panel in CSS pixels that has moved no row yet.
    wheel: f64,
    /// The asks made so far, and the one shown.
    asks: u64,
    asked: Option<GrantAsk>,
    /// The send the person is asked to confirm, by its ask, as it was shown; and the ones they made that the zone has not
    /// begun.
    asked_send: Option<(u64, PendingSend)>,
    sends: Vec<PendingSend>,
    /// How many were made, which numbers them.
    sent: u64,
    /// The redirect the form's send stopped at, which the person can follow.
    stopped: Option<Box<Paused>>,
}

/// The one request a send is.
enum Leaving {
    /// The form's, in the partition of a top-level site.
    First(Box<FetchRequest>, String),
    /// The target of the redirect the last one stopped at.
    Next(Box<Paused>),
}

impl Leaving {
    fn preview(&self, zone: &mut ZoneFetch) -> Result<Preview, String> {
        match self {
            Leaving::First(r, site) => zone.preview((**r).clone(), site.clone()),
            Leaving::Next(p) => zone.preview_next(p),
        }
    }
}

/// A send from the panel's form as the zone composed it, with what the person was shown of it.
struct PendingSend {
    request: Leaving,
    shown: Preview,
    /// What the form showed when it was asked.
    before: Sent,
    /// Its number, which the reply answers the form by.
    n: u64,
}

impl PanelView {
    /// The Send form's request composed as its document would speak it.
    fn ask_send(&mut self, zone: &mut ZoneFetch, speakers: &[Speaker]) {
        if let Some(form) = self.api.form_mut() {
            let composed = form.request(speakers);
            self.send(zone, composed.map(|(r, s)| Leaving::First(Box::new(r), s)));
        }
    }

    /// The request the redirect the last send stopped at asks for.
    fn ask_next(&mut self, zone: &mut ZoneFetch) {
        let stopped = self.stopped.take();
        self.send(
            zone,
            stopped
                .map(Leaving::Next)
                .ok_or_else(|| "the redirect is no longer held".to_owned()),
        );
    }

    /// `request` sent, or shown to the person on the window's own surface first: where it spends their session or may change
    /// something, and where a server chose its target.
    fn send(&mut self, zone: &mut ZoneFetch, request: Result<Leaving, String>) {
        let Some(form) = self.api.form_mut() else {
            return;
        };
        self.sent += 1;
        self.stopped = None;
        let (n, before) = (self.sent, form.sent.clone());
        let composed = request.and_then(|request| {
            let shown = request.preview(zone)?;
            Ok(PendingSend {
                request,
                shown,
                before,
                n,
            })
        });
        let send = match composed {
            Ok(s) => s,
            Err(why) => {
                form.sent = Sent::No(why);
                return;
            }
        };
        if matches!(send.request, Leaving::First(..)) && !send.shown.confirmed_first() {
            form.sent = Sent::Out(n);
            self.sends.push(send);
            return;
        }
        form.sent = Sent::Asked;
        self.asks += 1;
        let c = Confirmation {
            ask: self.asks,
            kind: Ask::Send {
                head: sent_lines(&send.shown),
                body: send.shown.body().unwrap_or_default().to_vec(),
            },
        };
        self.asked_send = Some((self.asks, send));
        (self.link.confirm)(Some(c));
    }

    /// The person's answer `a` to a send they were asked about, or false where it answers another ask. What leaves is what
    /// was shown: one the zone would compose otherwise by now is asked about again.
    fn answered_send(&mut self, zone: &mut ZoneFetch, a: Answer) -> bool {
        let Some((_, send)) = self.asked_send.take_if(|(ask, _)| *ask == a.ask) else {
            return false;
        };
        let sent = if !a.confirmed {
            match send.request {
                Leaving::First(..) => Sent::No("you cancelled it".to_owned()),
                // The redirect stands, to be followed after all.
                Leaving::Next(p) => {
                    self.stopped = Some(p);
                    send.before
                }
            }
        } else if send
            .request
            .preview(zone)
            .is_ok_and(|now| now == send.shown)
        {
            let n = send.n;
            self.sends.push(send);
            Sent::Out(n)
        } else {
            if let Some(form) = self.api.form_mut() {
                form.sent = send.before;
            }
            self.send(zone, Ok(send.request));
            return true;
        };
        if let Some(form) = self.api.form_mut() {
            form.sent = sent;
        }
        true
    }

    /// The grant that releases group `g`'s requests, computed now, handed to the window's surface for the person
    /// to confirm; where none does any longer, the ask is refused.
    fn ask_grant(&mut self, zone: &ZoneFetch, g: Group) {
        let (permits, released) = match zone.grant(&g.0, &g.1, &g.2) {
            Grant::Releases { permits, released } => (permits, released),
            Grant::None(why) => {
                eprintln!(
                    "[host] @PANELREFUSED {}",
                    serde_json::json!({"intent": "Grant", "why": why})
                );
                return;
            }
        };
        self.asks += 1;
        let c = Confirmation {
            ask: self.asks,
            kind: Ask::Grant {
                origin: g.0.clone(),
                permits: permits.iter().map(|(s, v)| format!("{s}={v}")).collect(),
                released: released
                    .iter()
                    .map(|(seq, _)| {
                        let r = zone.refused(*seq);
                        format!("{} {}", r.method, r.url)
                    })
                    .collect(),
            },
        };
        self.asked = Some(GrantAsk {
            ask: self.asks,
            origin: g.0,
            permits,
        });
        (self.link.confirm)(Some(c));
    }

    /// The person's answer `a` from the window's surface: a confirmation of the ask shown permits its values on
    /// the zone's live policy and in the profile. An answer to an ask a later one replaced changes nothing. Answers whether the
    /// policy changed.
    fn answered(&mut self, zone: &mut ZoneFetch, a: Answer) -> bool {
        let Some(asked) = self.asked.take_if(|k| k.ask == a.ask) else {
            eprintln!(
                "[host] @PANELREFUSED {}",
                serde_json::json!({"intent": "Answer", "why": "the surface answered an ask it no longer shows"})
            );
            return false;
        };
        if !a.confirmed {
            return false;
        }
        zone.confirmed(&asked.origin, &asked.permits);
        let words: Vec<String> = asked
            .permits
            .iter()
            .map(|(s, v)| format!("{s}={v}"))
            .collect();
        eprintln!(
            "[host] @EGRESSGRANT {}",
            serde_json::json!({"origin": asked.origin, "permits": words})
        );
        true
    }

    /// The shown tab's state, a detail read from `feed` and a refusal group's release from `zone`'s policy,
    /// handed to the panel thread while the panel is open.
    fn show(&mut self, feed: &Feed, zone: &ZoneFetch, speakers: &[Speaker]) {
        if self.open {
            let PanelLink { slots, room, .. } = self.link;
            let mut state = match self.tab {
                Tab::Findings => self.findings.view(room, feed, speakers),
                Tab::Api => self.api.view(room, feed, speakers),
                Tab::NotSent => self.egress.view(room, &|o, s, v| zone.grant(o, s, v)),
                Tab::Gaps => self.gaps.view(room),
            };
            let (requests, ways_in) = (
                self.api.count(Section::Requests),
                self.api.count(Section::EntryPoints),
            );
            state.counts = [
                self.findings.count(Section::Proven),
                (requests.0 + ways_in.0, requests.1 + ways_in.1),
                self.egress.count(),
                self.gaps.count(),
            ];
            state.unproven = self.findings.count(Section::Unproven).0;
            state.filter = self.filter.text().to_owned();
            let halves = |e: &TextEdit| {
                let (before, after) = e.halves();
                (before.to_owned(), after.to_owned())
            };
            state.typing = self.filter.editing.as_ref().map(halves);
            state.solver = self.solver;
            state.behind = self.behind;
            let edge = match self.cursor {
                Some(RowCursor::First) => state.rows.first(),
                Some(RowCursor::Last) => state.rows.last(),
                Some(RowCursor::On(_)) | None => None,
            };
            if let Some(row) = edge {
                self.cursor = Some(RowCursor::On(row.key.clone()));
            }
            if let Some(at) = self.at_cursor(&state) {
                state.selected = Some(at);
            }
            self.shown = Some(state.clone());
            // The panel thread ends only when the zone drops its end.
            let _ = self
                .link
                .to
                .send(ChromeInput::State(Panel { slots, state, room }));
        }
    }

    /// The slot of the row the arrow keys stand on, where `state` shows it.
    fn at_cursor(&self, state: &PanelState) -> Option<usize> {
        let Some(RowCursor::On(key)) = &self.cursor else {
            return None;
        };
        state.rows.iter().position(|r| r.key == *key)
    }

    /// The view moved by `by` rows, or lines of a detail; whether it could.
    fn scroll(&mut self, by: isize) -> bool {
        let to = self
            .shown
            .as_ref()
            .and_then(|seen| record_list::moved(seen, self.link.room.slots, by));
        let Some(to) = to else { return false };
        match self.tab {
            Tab::Findings => self.findings.show_from(to),
            Tab::Api => self.api.show_from(to),
            Tab::NotSent => self.egress.show_from(to),
            Tab::Gaps => self.gaps.show_from(to),
        }
        true
    }

    /// The wheel's turn since the last taken as whole rows or lines; whether the view moved.
    fn turn_wheel(&mut self) -> bool {
        let detail = self.shown.as_ref().is_some_and(|s| s.detail.is_some());
        let step = f64::from(panel_document::step(detail));
        let by = (self.wheel / step).trunc();
        self.wheel -= by * step;
        by != 0.0 && self.scroll(by as isize)
    }

    /// The person's key `k` on the focused panel, no field of which is edited: the arrows walk the rows, or move a
    /// detail's lines, Enter opens the row they stand on and Escape leaves the detail. Whether it did anything.
    fn navigate(&mut self, k: &Key) -> bool {
        let Some(seen) = self.shown.clone() else {
            return false;
        };
        let at = self.at_cursor(&seen);
        let act = |p: &mut PanelView, intent| p.act(intent, &seen).is_ok();
        match (k.key.as_str(), &seen.detail) {
            ("PageUp", _) => act(self, PanelIntent::PageUp),
            ("PageDown", _) => act(self, PanelIntent::PageDown),
            ("Home", _) => self.scroll(isize::MIN),
            ("End", _) => self.scroll(isize::MAX),
            ("Escape" | "ArrowLeft", Some(_)) => act(self, PanelIntent::List),
            ("ArrowUp", Some(_)) => self.scroll(-1),
            ("ArrowDown", Some(_)) => self.scroll(1),
            ("Enter" | "ArrowRight", None) => {
                at.is_some_and(|slot| act(self, PanelIntent::Row(slot)))
            }
            ("ArrowUp" | "ArrowDown", None) => {
                let down = k.key == "ArrowDown";
                let next = match at {
                    Some(slot) if down => seen.rows.get(slot + 1),
                    Some(slot) => slot.checked_sub(1).map(|s| &seen.rows[s]),
                    // Keys that begin in the list, or whose row was scrolled out of view, begin at the view's edge.
                    None => None,
                };
                if let Some(row) = next {
                    self.cursor = Some(RowCursor::On(row.key.clone()));
                    return true;
                }
                if at.is_some() && !self.scroll(if down { 1 } else { -1 }) {
                    return false;
                }
                self.cursor = Some(if down == at.is_some() {
                    RowCursor::Last
                } else {
                    RowCursor::First
                });
                true
            }
            _ => false,
        }
    }

    /// Every tab's list passed through the filter as it stands.
    fn refilter(&mut self) {
        let words = self.filter.words();
        self.findings.filter(&words);
        self.api.filter(&words);
        self.egress.filter(&words);
        self.gaps.filter(&words);
    }

    /// The person went on to something else: what they typed in the filter or a field stands.
    fn leave_field(&mut self) {
        self.filter.leave();
        self.api.leave_field();
    }

    /// Whether the filter or a field of the panel takes the person's keys.
    fn typing(&self) -> bool {
        self.filter.editing.is_some() || (self.tab == Tab::Api && self.api.typing())
    }

    fn key(&mut self, k: &Key) {
        if self.filter.editing.is_some() {
            self.filter.key(k);
            self.refilter();
        } else {
            self.api.key(k);
        }
    }

    /// The person's `intent` on the panel that showed `seen`, validated against it: one made on another tab
    /// than the zone's is refused, and the rest are the shown tab's list's. Close is the caller's.
    fn act(&mut self, intent: PanelIntent, seen: &PanelState) -> Result<(), String> {
        match intent {
            PanelIntent::Close => unreachable!("the panel's close toggles the PageView's panel"),
            _ if seen.tab != self.tab => Err("the panel showed another tab".to_owned()),
            PanelIntent::Tab(t) if t == self.tab => Err("the panel showed that tab".to_owned()),
            PanelIntent::Tab(t) => {
                self.leave_field();
                self.tab = t;
                Ok(())
            }
            PanelIntent::Filter | PanelIntent::FilterClear if seen.detail.is_some() => {
                Err("the panel showed a detail, which is not filtered".to_owned())
            }
            PanelIntent::Filter => {
                self.filter.edit();
                Ok(())
            }
            PanelIntent::FilterClear => {
                self.filter.clear();
                self.refilter();
                Ok(())
            }
            PanelIntent::PageUp | PanelIntent::PageDown => {
                let shown = match &seen.detail {
                    Some(d) => d.lines.len(),
                    None => seen.rows.len(),
                } as isize;
                let up = intent == PanelIntent::PageUp;
                if self.scroll(if up { -shown } else { shown }) {
                    Ok(())
                } else {
                    Err("the view showed its end".to_owned())
                }
            }
            _ => {
                self.filter.leave();
                if let PanelIntent::Row(k) = intent {
                    self.cursor = seen.rows.get(k).map(|r| RowCursor::On(r.key.clone()));
                }
                match self.tab {
                    Tab::Findings => self.findings.act(intent, seen),
                    Tab::Api => self.api.act(intent, seen),
                    Tab::NotSent => self.egress.act(intent, seen),
                    Tab::Gaps => self.gaps.act(intent, seen),
                }
            }
        }
    }
}

impl PageView {
    /// The chrome's state for a top-level traversable at `address`, loading or not, handed to the chrome
    /// thread; an edit of the omnibox ends, the history buttons show the session history's entries around the
    /// current one, and the tab is titled with the address until the document's first whole picture states its
    /// title.
    fn state(&mut self, address: &str, loading: bool) {
        self.shown = ChromeState {
            title: address.to_owned(),
            address: address.to_owned(),
            loading,
            crashed: false,
            can_back: self.history.can_go_back(),
            can_forward: self.history.can_go_forward(),
            editing: None,
            panel_open: self.shown.panel_open,
            solver: self.shown.solver,
            found: self.shown.found,
            findings: self.shown.findings,
            menu: None,
        };
        self.show_state();
    }

    /// The ongoing navigation `id`'s document, at `url`, made the traversable's active one: the omnibox shows its
    /// address, redirects included, and the history buttons the entries around it.
    fn committed(&mut self, id: NavigationId, url: &str) {
        self.history.finalize(id, url);
        self.entered = None;
        match &mut self.proof {
            Some(p) if p.id == id => p.seated = true,
            held => {
                *held = None;
                self.panel.findings.proof_is(ProofRun::NoPage);
            }
        }
        self.shown.title = url.to_owned();
        self.shown.address = url.to_owned();
        self.shown.can_back = self.history.can_go_back();
        self.shown.can_forward = self.history.can_go_forward();
        self.show_state();
    }

    /// Whether the page with a root loads, or a navigation away from it goes on.
    fn still_loads(&self) -> bool {
        self.page_loads
            || self.navigates.is_some()
            || self.check.as_ref().is_some_and(|c| !c.stopped)
    }

    /// The fetch of a navigation of the page's own is `out`, or was answered: the tab shows that it loads, as Chrome's
    /// does from the click on a link.
    fn page_navigates(&mut self, out: Option<FetchId>) {
        self.navigates = out;
        let loads = self.still_loads();
        if self.shown.loading != loads {
            self.shown.loading = loads;
            self.show_state();
        }
    }

    /// The page shown is the one there was before a navigation that ended without a document: its address, its title and
    /// whether it loads.
    fn resumes(&mut self) {
        let current = self.history.current_url().map(str::to_owned);
        let address = current.unwrap_or_else(|| self.shown.address.clone());
        self.state(&address, self.still_loads());
        if !self.title.is_empty() {
            self.shown.title.clone_from(&self.title);
            self.show_state();
        }
    }

    /// The person's instance is gone: the tab shows it crashed and the page's area no picture, until the person
    /// reloads or navigates (Chromium's sad tab); the address, an edit and the root stand, so the session keeps
    /// presenting it.
    fn crashed(&mut self) {
        self.panel.findings.proof_is(ProofRun::NoPage);
        self.history.document_gone();
        self.owed.clear();
        self.scrolled.drop_waiting();
        self.slid = None;
        self.page_loads = false;
        self.navigates = None;
        self.shown.loading = false;
        self.shown.crashed = true;
        (self.show)(None);
        self.show_state();
    }

    /// The solver panel opened or closed: the window docks it, the toolbar's toggle shows it, and an opened panel
    /// is handed the list.
    fn toggle_panel(&mut self, feed: &Feed, zone: &ZoneFetch, speakers: &[Speaker]) {
        let p = &mut self.panel;
        p.open = !p.open;
        (p.link.layout)(p.open);
        p.show(feed, zone, speakers);
        self.shown.panel_open = p.open;
        self.show_state();
    }

    /// The first unload prompt owed on the zone's surface, or the surface withdrawn when none is.
    fn show_prompt(&mut self) {
        let c = self.prompts.front().map(|p| Confirmation {
            ask: p.ask,
            kind: Ask::Leave,
        });
        (self.panel.link.confirm)(c);
    }

    /// `document` at `url` is the page from now on, and loads.
    fn shows(&mut self, document: String, url: &str) {
        self.page = Some(document);
        self.title.clear();
        self.page_loads = true;
        self.shown.address = url.to_owned();
        self.shown.can_back = self.history.can_go_back();
        self.shown.can_forward = self.history.can_go_forward();
        self.shown.loading = true;
        self.show_state();
    }

    /// The document the person sees and its picture, while it is the page still: of a page left whose picture stands until
    /// the next one has something to show, nothing is there to act on.
    fn seen(&self) -> Option<(&str, &Picture)> {
        let page = self.page.as_ref();
        let last = self.last.as_ref();
        let last = last.filter(|l| self.root == Some(l.at) && page == Some(&l.document))?;
        Some((&last.document, self.slid.as_ref().unwrap_or(&last.picture)))
    }

    /// Shows the page, scrolled as the person has it.
    fn show_page(&mut self) {
        let Some(last) = &self.last else {
            return;
        };
        let surfaces = &self.surfaces;
        let child = |document: &str| {
            let of = surfaces.get(document).filter(|c| c.framed)?;
            Some(flat(of, surfaces))
        };
        self.slid = self
            .scrolled
            .picture(&last.picture, child)
            .filter(|_| self.root == Some(last.at));
        let shown = match &self.slid {
            Some(p) => Picture {
                layers: Vec::new(),
                ..p.clone()
            },
            None => composed(&last.picture, surfaces),
        };
        (self.show)(Some(shown));
    }

    /// Owes the pointer act `p` of the page's area to the documents it concerns: the one under it, or the one a press in
    /// progress began in. A document the pointer left is told first, the innermost before those embedding it, and each
    /// that embeds the one it entered is told of the move, whose hit test finds its frame element. An act on a page that
    /// shows nothing yet is on nothing.
    fn route_pointer(&mut self, p: PointerInput) {
        let Some((root, last)) = self.seen() else {
            return;
        };
        let place = |doc: &str| {
            let (x, y) = match doc == root {
                true => (0.0, 0.0),
                false => surface_origin(last, &self.surfaces, doc)?,
            };
            Some((p.client.0 - x / self.ratio, p.client.1 - y / self.ratio))
        };
        let mut owed: Vec<(String, PointerInput)> = Vec::new();
        if let Some(doc) = self.mouse.grab.clone() {
            // Its document may have gone, with its frame, while the button was down.
            if let Some(client) = place(&doc) {
                owed.push((doc, PointerInput { client, ..p }));
            }
        } else {
            let mut under = match p.kind {
                PointerKind::Leave => Vec::new(),
                _ => documents_at(root, last, &self.surfaces, self.ratio, p.client),
            };
            let over: Vec<String> = under.iter().map(|(d, _)| d.clone()).collect();
            for old in self.mouse.over.iter().rev().filter(|d| !over.contains(d)) {
                let left = PointerInput {
                    kind: PointerKind::Leave,
                    client: place(old).unwrap_or(p.client),
                    movement: (0.0, 0.0),
                    button: 0,
                    clicks: 0,
                    ..p
                };
                owed.push((old.clone(), left));
            }
            if let Some((doc, client)) = under.pop() {
                if over != self.mouse.over {
                    // From the innermost that embeds both the document left and the one entered.
                    let both = over
                        .iter()
                        .zip(&self.mouse.over)
                        .take_while(|(a, b)| a == b);
                    let from = both.count().saturating_sub(1);
                    for (embedder, client) in under.into_iter().skip(from) {
                        let entered = PointerInput {
                            kind: PointerKind::Move,
                            client,
                            button: 0,
                            clicks: 0,
                            ..p
                        };
                        owed.push((embedder, entered));
                    }
                }
                if p.kind == PointerKind::Press {
                    self.mouse.grab = Some(doc.clone());
                }
                owed.push((doc, PointerInput { client, ..p }));
            }
            self.mouse.over = over;
        }
        if p.buttons == 0 {
            self.mouse.grab = None;
        }
        // A document the pointer is over no more says its cursor again when it comes back.
        let mouse = &self.mouse;
        self.cursors
            .retain(|d, _| mouse.over.contains(d) || mouse.grab.as_ref() == Some(d));
        self.dress();
        for (doc, p) in owed {
            if let Some((Some(waiting), PersonAct::Pointer(q))) = self.owed.back_mut()
                && *waiting == doc
                && q.coalesces(&p)
            {
                q.coalesce(p);
                continue;
            }
            self.owed.push_back((Some(doc), PersonAct::Pointer(p)));
        }
    }

    /// The pointer over the page looks as the document it is in says: the one a press in progress began in, or the innermost
    /// under it. The arrow, where that said nothing yet or the page is another one now.
    fn dress(&mut self) {
        let over = self
            .mouse
            .over
            .last()
            .filter(|_| self.mouse.over.first() == self.page.as_ref());
        let document = self.mouse.grab.as_ref().or(over);
        let cursor = document.and_then(|d| self.cursors.get(d)).unwrap_or(&ARROW);
        if self.dressed != *cursor {
            self.dressed = cursor.clone();
            (self.dress)(self.dressed.clone());
        }
    }

    fn show_state(&self) {
        // The chrome thread ends only when the zone drops its end.
        let _ = self.chrome.send(ChromeInput::State(self.shown.clone()));
    }

    /// The person's key press while the omnibox is edited, applied to the edit; the address it names once
    /// `Enter` is pressed and the zone's omnibox reads one.
    fn edit(&mut self, k: &Key) -> Option<String> {
        let e = self.shown.editing.as_mut()?;
        if !e.key(k) {
            match k.key.as_str() {
                "Escape" => self.shown.editing = None,
                "Enter" => match omnibox::classify(&e.text) {
                    Typed::Navigate(u) => return Some(u.to_string()),
                    Typed::Refused(why) => eprintln!(
                        "[host] @OMNIBOXREFUSED {}",
                        serde_json::json!({"text": e.text, "why": why})
                    ),
                },
                _ => return None,
            }
        }
        self.show_state();
        None
    }
}

/// A text read for the paste that instance asked for as that rendezvous; None where the clipboard holds none.
type ClipboardText = (InstanceId, u32, Option<String>);

pub struct Session {
    /// The window showing the person's world; None for a headless run.
    view: Option<PageView>,
    pump: Pump,
    engine: EngineBinary,
    limits: Limits,
    digest: String,
    pub net: NetProcess,
    pub zone: ZoneFetch,
    pub reg: Registry,
    /// The merged surface of every document and session, which each instance's result grows.
    store: RecordStore,
    /// The profile's park documents, which a solving root resumes from and its park is kept in; none for a run
    /// with no profile's residues (keep_parks).
    parks: Option<ParkStore>,
    /// The lock `parks` stands under, held to the session's end; or, while the finishing host of the last session
    /// holds it, where it arrives, and the trunks waiting for it.
    park_lock: Option<StoreLock>,
    park_lock_owed: Option<Receiver<StoreLock>>,
    waiting_trunks: Vec<WaitingTrunk>,
    /// The person's group each solving group was seated to re-execute, kept once the person left it.
    visits: BTreeMap<GroupId, GroupId>,
    /// This process's hold on the profile until release_profile, and the starts it was handed while the person
    /// decides whether to close the browser.
    singleton: Option<ProcessSingleton>,
    /// Where the clipboard's thread hands each text read, with the paste's instance and rendezvous.
    clipboard_reads: (Sender<ClipboardText>, Receiver<ClipboardText>),
    starts: Vec<SecondStart>,
    /// The documents a record was seen in, each once: the zone's own records, which a person's send speaks as.
    speakers: Vec<Speaker>,
    /// The zone's revision of its refused requests (ZoneFetch::refused_since) the store holds.
    refused_seen: u64,
    /// The order solving instances are stepped in, one step at a time.
    level1: Level1,
    held: Held,
    /// Where the person's request to close the browser stands, and how many of the platform's close requests the
    /// session has taken (platform::close_requests).
    quit: Quit,
    closes_taken: u64,
    /// When the stop no longer waits for a keepalive request to be written (EXIT_SENDS); None before the pages have closed.
    exit_sends: Option<Instant>,
    /// No instance ran and nothing was owed to one while one rested on what only a peer or the person could bring, so
    /// the session ended: every frontier is written down as at the person's stop.
    rested: bool,
    instances: Vec<Instance>,
    /// The solving browsing context group re-executing each person's world that still runs, by that world's
    /// root instance: the person's acts its instances state are relayed to it (relay_person_act).
    replays: BTreeMap<InstanceId, Replay>,
    /// The unload prompts (HTML §7.4.2.4) of each solving instance that re-executes a person's world, against the
    /// person's answers relayed to it.
    trunk_prompts: BTreeMap<InstanceId, TrunkPrompts>,
    /// The documents the zone refused to make, with the refusal: a post naming one is declined with it.
    unmade: BTreeMap<Named, String>,
    /// The documents it seated for a create or a provision, by the group whose instance asked.
    made: BTreeSet<Named>,
    /// How many route documents of each address this session has named (`route_name`).
    routes: BTreeMap<String, u64>,
    /// The declared routes Level 1 has not picked, in declaration order, each under its number.
    waiting_routes: BTreeMap<u64, WaitingRoute>,
    /// How many routes were declared this session.
    routes_declared: u64,
    /// The address each route's load ended at, where a redirect made it another: its document's.
    route_landed: BTreeMap<String, String>,
    /// What each route document seated began from (`route_start`), as digests: the same start is the same run.
    routes_seated: BTreeSet<[u8; 32]>,
    /// The pages the person's world navigated to or moved its address to, by address, and the last of each instance of that
    /// world, which the person is on (`page_behind`).
    person_pages: BTreeSet<String>,
    person_on: BTreeMap<InstanceId, String>,
    /// The findings' claims about a server that were put to the egress decision, by origin, each with whether it was
    /// refused. None is put to it twice, however its load ended, except a refused one after the person's next grant.
    claims: BTreeMap<(String, Identity), bool>,
    /// The foreign world vectors each instance's park carried to its residue (engine.c's
    /// engine_notify_worlds_parked).
    parked_worlds: Vec<(InstanceId, String)>,
    /// The cross-agent operations handed to a performing instance, by the token the zone minted.
    operations: operations::Table,
    /// HTML §9.4.4's entangled pairs that span two instances, by the pair name a routed `windowproxy.post`
    /// shipped one end under: the instance that kept the other end, and the instance the shipped end went to.
    port_pairs: BTreeMap<String, (InstanceId, InstanceId)>,
    /// The zone's fetches that are out (the seed's navigation, a pending request, a rendezvous's fetch, a child's
    /// load), with what their outcomes answer; each answer is written before its instance's next step.
    waiting: BTreeMap<FetchId, Then>,
    /// The pending requests (by identity) and rendezvous each instance is owed an answer for.
    owed_lines: BTreeSet<(InstanceId, String)>,
    owed_reqs: BTreeSet<(InstanceId, u32)>,
    /// The documents whose load is out, with the posts routed to them meanwhile.
    loading: BTreeMap<Named, Vec<HeldPost>>,
    /// The address each document a navigable notice named was announced at.
    addresses: BTreeMap<Named, String>,
    /// The provision rendezvous waiting on a document's load: the first ask and each arm forked
    /// while it was out, every one answered from the one provisioning (`seated_or_refused`).
    provision_askers: BTreeMap<Named, Vec<(InstanceId, u32)>>,
    /// The container document of each child navigable whose `navigable.create` load is out, by the child: the
    /// frame tree's record of a child the zone has not seated yet, whose surface its embedder's picture names from
    /// the create on (surfaces_of). Taken when the load ends (`seated_or_refused`).
    creating: BTreeMap<Named, String>,
    /// Web-test mode's report (web_test.rs) and the top-level instance whose console it reads; None in the
    /// product.
    web_test: Option<(web_test::Report, Option<InstanceId>)>,
    /// The session's environment, `api call value` lines (environment.rs) stated to every instance before
    /// `qjs_init`: the zone's wall clock and the window's display where a window shows the session, or the
    /// environment a recorded run read (`state_recorded_environment`).
    environment: String,
    /// The random key of every instance and what it is derived from.
    random: random_key::Keys,
    /// The failures of the instances that went (bad_message.rs), in the order they went, which the session's end
    /// states.
    gone: Vec<EngineFailure>,
    /// What the solving root's `@RESULTDELTA` partials have stated (result_delta.rs).
    partials: result_delta::Ledger,
}

/// The record store's set texts `texts` stated to `inst`. Before qjs_init they precede the document, so the
/// markup its parse records is judged against them.
pub fn learn(inst: &mut EngineProcess, texts: &[String]) -> Result<(), EngineFailure> {
    for text in texts {
        inst.qjs_novelty_learn(text.as_bytes())?;
    }
    Ok(())
}

/// A document as the instances of a browsing context group name it: every group's first document has the name its world's
/// has, and a name below it is minted from what its page did, so two groups name documents alike.
type Named = (GroupId, String);

/// Refuses a picture of document `doc`, painted by instance `at`, that embeds a surface the zone's record does not
/// make the document of a child navigable whose container is in `doc`: the registry's, or `creating`'s for a child
/// whose create is loading. A child's documents are minted below its container (registry.rs's Navigable::Child),
/// so composing descends and ends.
fn surfaces_of(
    reg: &Registry,
    creating: &BTreeMap<Named, String>,
    at: InstanceId,
    p: &Picture,
    doc: &str,
) -> Result<(), EngineFailure> {
    p.layers
        .iter()
        .try_for_each(|l| embeds(reg, creating, at, l, doc))
}

/// surfaces_of for one layer.
fn embeds(
    reg: &Registry,
    creating: &BTreeMap<Named, String>,
    at: InstanceId,
    l: &PaintLayer,
    doc: &str,
) -> Result<(), EngineFailure> {
    let PaintLayer::Surface { document, .. } = l else {
        return Ok(());
    };
    let group = reg.group(at).expect("a painting instance is in a group");
    let container = reg
        .container_of(at, document)
        .or_else(|| creating.get(&(group, document.clone())).map(String::as_str));
    refuse_unless(
        container == Some(doc),
        format!("a picture of {doc} embeds {document}, which is not a child of it"),
    )
}

/// `p` with each child's picture composed in at its surface (compositor::flatten), each child composed first; a
/// child with no picture yet shows nothing there.
fn composed(p: &Picture, surfaces: &BTreeMap<String, Picture>) -> Picture {
    let mut out = p.clone();
    out.rgba = flat(p, surfaces).into_rgba();
    out.layers.clear();
    out
}

/// The ink `l` lays, a child surface showing `child`.
fn ink<'a>(l: &'a PaintLayer, child: Option<&'a Frame>) -> Ink<'a> {
    match l {
        PaintLayer::Picture(px) => Ink::Picture(px),
        PaintLayer::Surface {
            origin,
            clip,
            radii,
            ..
        } => Ink::Surface {
            child,
            origin: *origin,
            clip: *clip,
            radii: *radii,
        },
        PaintLayer::GroupBegin(o) => Ink::GroupBegin(*o),
        PaintLayer::GroupEnd => Ink::GroupEnd,
    }
}

/// The documents under `client`, a point of the top-level document `root`'s viewport in CSS pixels, over the pictures
/// `last` and `surfaces` compose into: each with the point in its own viewport, the outermost first and the one the act
/// goes to last (Chromium's RenderWidgetHostInputEventRouter over viz hit-test data). A child with no picture yet takes
/// it at its surface.
fn documents_at(
    root: &str,
    last: &Picture,
    surfaces: &BTreeMap<String, Picture>,
    ratio: f64,
    client: (f64, f64),
) -> Vec<(String, (f64, f64))> {
    let mut found = vec![(root.to_owned(), client)];
    let mut picture = Some(last);
    let (mut x, mut y) = (client.0 * ratio, client.1 * ratio);
    while let Some(p) = picture {
        let inks: Vec<Ink<'_>> = std::iter::once(Ink::Picture(&p.rgba))
            .chain(p.layers.iter().map(|l| ink(l, None)))
            .collect();
        let Some(k) = surface_at(p.width, p.height, &inks, x, y) else {
            break;
        };
        let PaintLayer::Surface {
            document, origin, ..
        } = &p.layers[k - 1]
        else {
            unreachable!(
                "surface_at answers a surface layer, and the first ink is the first picture"
            )
        };
        x -= f64::from(origin.0);
        y -= f64::from(origin.1);
        found.push((document.clone(), (x / ratio, y / ratio)));
        picture = surfaces.get(document).filter(|c| c.framed);
    }
    found
}

/// The origin of document `doc`'s viewport in the picture `p`, in device pixels, where `p` or a document it embeds
/// shows it.
fn surface_origin(
    p: &Picture,
    surfaces: &BTreeMap<String, Picture>,
    doc: &str,
) -> Option<(f64, f64)> {
    p.layers.iter().find_map(|l| {
        let PaintLayer::Surface {
            document, origin, ..
        } = l
        else {
            return None;
        };
        let at = (f64::from(origin.0), f64::from(origin.1));
        if document == doc {
            return Some(at);
        }
        let child = surfaces.get(document).filter(|c| c.framed)?;
        let (x, y) = surface_origin(child, surfaces, doc)?;
        Some((at.0 + x, at.1 + y))
    })
}

fn flat(p: &Picture, surfaces: &BTreeMap<String, Picture>) -> Frame {
    if p.layers.is_empty() {
        return Frame::new(p.width, p.height, p.rgba.clone())
            .expect("a checked picture is a frame");
    }
    let children: Vec<Option<Frame>> = p
        .layers
        .iter()
        .map(|l| match l {
            PaintLayer::Surface { document, .. } => surfaces
                .get(document)
                .filter(|c| c.framed)
                .map(|c| flat(c, surfaces)),
            _ => None,
        })
        .collect();
    let inks: Vec<Ink<'_>> = std::iter::once(Ink::Picture(&p.rgba))
        .chain(
            p.layers
                .iter()
                .zip(&children)
                .map(|(l, child)| ink(l, child.as_ref())),
        )
        .collect();
    flatten(p.width, p.height, &inks)
}

/// An engine's answer is input: one outside what the ABI states is the engine failing, never a zone assert.
pub fn refuse_unless(ok: bool, why: String) -> Result<(), EngineFailure> {
    if ok { Ok(()) } else { Err(EngineFailure(why)) }
}

/// The test_forced.c abi_main order (init, load to completion, the peer reference and arrival, begin), with the
/// zone's statements the extension's bridge makes in that window: the agent's cookies, the attacker's site and
/// the module's digest.
pub fn seat_document(
    inst: &mut EngineProcess,
    html: &[u8],
    facts: &InitFacts<'_>,
    referenced: bool,
    arrival: &[u8],
    cookies: Option<&[u8]>,
    begin: &Begin<'_>,
) -> Result<(), EngineFailure> {
    let r = inst.qjs_init(html, facts)?;
    refuse_unless(r == 0, format!("qjs_init refused the document ({r})"))?;
    let r = loop {
        let r = inst.qjs_load()?;
        if r != 1 {
            break r;
        }
    };
    refuse_unless(
        r == 0,
        format!("qjs_load answered {r}, neither 1 (more) nor 0 (installed)"),
    )?;
    if let Some(pairs) = cookies {
        inst.qjs_receive_cookies(pairs)?;
    }
    inst.qjs_set_referenced(referenced)?;
    inst.qjs_set_arrival(arrival)?;
    // The attacker's site where the person configured none. Named residual. Not covered: a site the person configures, and its check (one
    // uncredentialed GET of a fresh name under it, no redirect followed). Next diff builds the setting in the
    // host's chrome and that check through the zone's fetch. Its absence shows as every run stating this site.
    inst.qjs_set_attacker_site(ATTACKER_SITE.as_bytes())?;
    inst.qjs_set_binary_digest(begin.digest)?;
    for blob in begin.blobs {
        inst.qjs_park_blob_put(blob)?;
    }
    if let Some(marker) = begin.proof {
        inst.qjs_watch_proof(marker)?;
    }
    if let Some(record) = begin.history {
        inst.qjs_seat_history_entry(record)?;
    }
    if let Some(seen) = begin.seen {
        inst.qjs_set_seen(seen)?;
    }
    if let Some(readers) = begin.readers {
        inst.qjs_set_readers(readers)?;
    }
    inst.qjs_begin(begin.recipes, begin.writer)
}

/// What qjs_begin seeds an instance with: the digest of the module it runs, and a residue (its records, the
/// blobs they name and the digest of the module that parked them) or none (all empty).
pub struct Begin<'a> {
    pub digest: &'a [u8],
    pub recipes: &'a [u8],
    pub blobs: &'a [Vec<u8>],
    pub writer: &'a [u8],
    /// The marker of the proof the person opened in the document.
    pub proof: Option<&'a str>,
    /// The session history entry the document stands at (navigation_controller.rs's `seat_record`).
    pub history: Option<&'a str>,
    /// How the server was seen to tell the document's load from an attack's open of it (pay.rs's seen_text); None for a
    /// document that open loaded.
    pub seen: Option<&'a str>,
    /// The pages that use what this one stores (`readers_text`).
    pub readers: Option<&'a str>,
}

impl<'a> Begin<'a> {
    /// No residue: the frontier seeds its boot flow.
    pub fn fresh(digest: &'a [u8]) -> Begin<'a> {
        Begin {
            digest,
            recipes: b"",
            blobs: &[],
            writer: b"",
            proof: None,
            history: None,
            seen: None,
            readers: None,
        }
    }

    /// `residue`, where there is one, else none.
    pub fn of(digest: &'a [u8], residue: Option<&'a Residue>) -> Begin<'a> {
        match residue {
            Some(r) => Begin {
                digest,
                recipes: &r.recipes,
                blobs: &r.blobs,
                writer: r.writer.as_bytes(),
                proof: None,
                history: r.history.as_deref(),
                seen: None,
                readers: None,
            },
            None => Begin::fresh(digest),
        }
    }
}

/// The park store's key for an instance whose first document is named `name` at `url`: the engine names a
/// resumed instance by the root its residue was parked under (cold_resume checks it), so the name is part of it.
fn residue_key(name: &str, url: &str) -> String {
    format!("{name} {url}")
}

/// The record of a document created by a navigation the record `own` states, from a document whose record is
/// `creator` (document-record.js's docRecordJoin): the further reach and either mark.
fn join(creator: DocRecord, own: DocRecord) -> DocRecord {
    DocRecord {
        reach: creator.reach.max(own.reach),
        driven: creator.driven || own.driven,
        pinned: creator.pinned || own.pinned,
    }
}

/// The world and marks fields of an answer the zone computed from its record (qjs_host_answer_remote): no peer
/// timeline computed it, so it commits the asker to none (solver/engine.h's ENGINE_ADDRESSEE_NONE).
const ZONE_ANSWER: &str = "-";

/// The refusal token of a cross-document act's decision, or None where the act is delivered. A solving
/// instance's re-execution of the person's world's act (Answerer::Record) is delivered although it never leaves:
/// its target is an instance of the same solving world (Session::peer_holder), the re-execution of the document
/// the person's act reached, so it reaches no party outside that world, as a record answers a request.
fn cross_document_refusal(d: &Decision) -> Option<String> {
    match d.admitted {
        Admission::Refused(s) if d.answerer != Answerer::Record => Some(format!(
            "blocked-signal:{}={}",
            signal_name(s),
            signal_value_name(s, d.vector[s as usize])
        )),
        _ => None,
    }
}

/// document-record.js's docRecordArrival: the record as qjs_set_arrival's word.
fn arrival_word(r: DocRecord) -> String {
    format!(
        "{},{},{}",
        String::from_utf8_lossy(pay::reach_word(r.reach)),
        if r.driven { "driven" } else { "undriven" },
        if r.pinned { "pinned" } else { "unpinned" }
    )
}

/// HTML §7.1.1's serialization of an origin as a page reads it.
fn stamp_of(o: &Origin) -> String {
    match o {
        Origin::Opaque(_) => "null".to_owned(),
        t => serialized_origin(t),
    }
}

/// Permissions Policy §9.7 steps 2 and 3 over the zone's records of the creator (Registry::policies): the
/// instance's §9.5 answer `stated` for a child document of `origin`, floored by a record's policy at that
/// record's origin and at the child's; a feature any record allows stays the statement's.
fn container_floor(
    stated: InheritedPolicy,
    creator: &[(Origin, DocumentPolicy)],
    origin: &Origin,
) -> InheritedPolicy {
    creator
        .iter()
        .map(|(o, p)| stated.floored(p, o, origin))
        .reduce(InheritedPolicy::either)
        .expect("the zone records at least one policy for a document it answers")
}

/// The record and creation sandboxing flag set of an auxiliary navigable `creator` opened, whose notice states
/// `own` and `own_sandbox`, by HTML §7.3.1.7 Navigable target names' rules for choosing a navigable over the
/// zone's record of the creator: None where "sandboxingFlagSet has the sandboxed auxiliary navigation browsing
/// context flag set", which creates none; the creator's flags joined in where its "sandbox propagates to
/// auxiliary browsing contexts flag is set". The risk marks join whatever the flags do (document-record.js's
/// docRecordAuxiliary): they describe this tool's act, which no attribute the page writes opts out of.
fn auxiliary(creator: &Seated, own: DocRecord, own_sandbox: u16) -> Option<(DocRecord, u16)> {
    if creator.sandbox & SANDBOXED_AUXILIARY_NAVIGATION != 0 {
        return None;
    }
    let inherited = if creator.sandbox & SANDBOX_PROPAGATES_TO_AUXILIARY != 0 {
        creator.sandbox
    } else {
        0
    };
    Some((join(creator.record.record, own), own_sandbox | inherited))
}

/// The engine's opener claim `token` against the opener `allowed` the zone's record holds: `N` always stands
/// (an engine may state less), an identity only when it names that document at that origin. Ok holds the
/// opener the document is seated with; Ok(Err) is the refusal token; Err a token outside nav_encode's grammar.
#[allow(clippy::type_complexity)]
fn opener_claim(
    token: &str,
    allowed: Option<&Opener>,
) -> Result<Result<Option<(String, Opener)>, &'static str>, EngineFailure> {
    let Some((doc, origin)) = navigable_identity(token).map_err(EngineFailure)? else {
        return Ok(Ok(None));
    };
    Ok(match allowed {
        Some(a) if a.doc == doc && a.origin == origin => Ok(Some((token.to_owned(), a.clone()))),
        _ => Err("blocked-asker:opener-foreign"),
    })
}

/// HTML §7.5.1 Shared document creation infrastructure's facts for a document that is its own top-level
/// traversable's (engine/top_level_facts.mjs): its top-level creation URL is its own address; nothing is
/// inherited, since §7.1.7 clones no creator's policy container for it; it has no parent, container or
/// ancestor list. Its opener (`N` for none), creation sandboxing flag set and referrer are the caller's.
pub fn top_level_facts<'a>(
    url: &'a [u8],
    doc_id: &'a [u8],
    headers: &'a [u8],
    opener: &'a [u8],
    sandbox: &'a [u8],
    referrer: &'a [u8],
) -> InitFacts<'a> {
    InitFacts {
        url,
        doc_id,
        headers,
        top_level_url: url,
        inherited_csp: b"",
        inherited_csp_report_only: b"",
        inherited_csp_self_origin: b"",
        inherited_coep: b"unsafe-none",
        inherited_coep_endpoint: b"",
        inherited_coep_report_only: b"unsafe-none",
        inherited_coep_report_only_endpoint: b"",
        inherited_referrer_policy: b"strict-origin-when-cross-origin",
        parent_navigable: b"u",
        opener_navigable: opener,
        container_policy: b"null",
        ancestor_origins: b"none",
        frame_owner: b"-,-",
        creation_sandbox_flags: sandbox,
        about_base_url: b"",
        referrer,
    }
}

impl Session {
    pub fn new(
        pump: Pump,
        engine: EngineBinary,
        limits: Limits,
        digest: String,
        net: NetProcess,
        zone: ZoneFetch,
        store: RecordStore,
    ) -> Session {
        Session {
            view: None,
            pump,
            engine,
            limits,
            digest,
            net,
            zone,
            reg: Registry::new(),
            store,
            parks: None,
            park_lock: None,
            park_lock_owed: None,
            waiting_trunks: Vec::new(),
            visits: BTreeMap::new(),
            singleton: None,
            clipboard_reads: std::sync::mpsc::channel(),
            starts: Vec::new(),
            speakers: Vec::new(),
            refused_seen: 0,
            level1: Level1::default(),
            held: Held::default(),
            quit: Quit::Idle,
            exit_sends: None,
            closes_taken: 0,
            rested: false,
            instances: Vec::new(),
            replays: BTreeMap::new(),
            trunk_prompts: BTreeMap::new(),
            unmade: BTreeMap::new(),
            made: BTreeSet::new(),
            routes: BTreeMap::new(),
            waiting_routes: BTreeMap::new(),
            routes_declared: 0,
            route_landed: BTreeMap::new(),
            routes_seated: BTreeSet::new(),
            person_pages: BTreeSet::new(),
            person_on: BTreeMap::new(),
            claims: BTreeMap::new(),
            parked_worlds: Vec::new(),
            operations: operations::Table::default(),
            port_pairs: BTreeMap::new(),
            waiting: BTreeMap::new(),
            owed_lines: BTreeSet::new(),
            owed_reqs: BTreeSet::new(),
            loading: BTreeMap::new(),
            addresses: BTreeMap::new(),
            provision_askers: BTreeMap::new(),
            creating: BTreeMap::new(),
            web_test: None,
            environment: environment::wall_clock(std::time::SystemTime::now())
                + &environment::platform(),
            random: random_key::Keys::default(),
            gone: Vec::new(),
            partials: result_delta::Ledger::default(),
        }
    }

    /// A new browsing context group for the document `name`, which one of instance `at`'s opened.
    fn group_opened(&mut self, at: InstanceId, name: &str) -> GroupId {
        let opener = self
            .reg
            .group(at)
            .expect("the registry holds the opening instance");
        let group = self.reg.new_group(self.reg.role(at));
        self.random.opened(opener, name, group);
        group
    }

    /// Web-test mode (web_test.rs): the top-level document's report lines printed, and its harness's verdict
    /// ending the session. Asked before the top-level document is seated.
    pub fn run_web_tests(&mut self) {
        assert!(
            self.instances.is_empty(),
            "web-test mode is asked before the top-level document is seated"
        );
        self.web_test = Some((web_test::Report::default(), None));
    }

    /// Takes other processes' starts on the profile `singleton` holds, and lets go of it at the session's end.
    pub fn stand_on(&mut self, singleton: ProcessSingleton) {
        singleton.wakes(self.pump.waker());
        self.singleton = Some(singleton);
    }

    /// Each start another process handed this host on its profile: the window comes to the front and opens the
    /// start's address as one the person entered. While the person is asked whether to close the browser it waits
    /// for what they decide, and a host with no window takes none.
    fn take_second_starts(&mut self) {
        let quitting = self.quit != Quit::Idle;
        while let Some(mut s) = self.singleton.as_ref().and_then(ProcessSingleton::next) {
            let Some(v) = self.view.as_ref().filter(|_| s.start.window) else {
                s.refused("another host is running on this user data directory");
                continue;
            };
            (v.raise)();
            if quitting {
                s.wait();
            }
            self.starts.push(s);
        }
        if quitting {
            return;
        }
        for s in std::mem::take(&mut self.starts) {
            match s.start.seed.as_deref().map(omnibox::classify) {
                Some(Typed::Refused(why)) => {
                    s.refused(&why.to_string());
                    continue;
                }
                Some(Typed::Navigate(u)) => self.enter_address(u.to_string()),
                None => {}
            }
            s.opened();
        }
    }

    /// The profile let go of once nothing of this session changes it any more: the person's pages unloaded, and each
    /// solving step begun before the stop was folded into the record store. The solving instances write their
    /// frontiers down after this, under the park store's own lock, so a host started now waits for neither.
    fn release_profile(&mut self) {
        self.store.release();
        self.singleton = None;
        eprintln!("[host] @PROFILERELEASED {{}}");
    }

    /// How many bytes of solving instance `i`'s park the store can keep beside the other solving instances', None for a
    /// session that keeps none.
    fn park_room(&self, i: usize) -> Option<u64> {
        let stopping = self.stopping();
        let sharing = self
            .instances
            .iter()
            .filter(|x| !x.observed && (x.ends || stopping) && x.process.peer_id().is_some())
            .count() as u64;
        self.parks
            .as_ref()
            .map(|p| p.room(&self.instances[i].residue, self.limits.tier.budget()) / sharing.max(1))
    }

    /// The person asked the host to stop, the session came to rest (`rested`), or in web-test mode the harness printed
    /// its verdict.
    fn stopping(&self) -> bool {
        apiclient_sandbox::platform::session_ending()
            || self.rested
            || self.quit == Quit::Committed
            || self.web_test.as_ref().is_some_and(|(r, _)| r.done())
    }

    /// The platform's close requests since the last taken. One arriving while no quit runs begins one: each instance
    /// of the person's world is asked in turn, and a session with no window, or with no such instance, stops at
    /// once. One arriving while a quit is checked or committed asks nothing more, as Chromium's quit does.
    fn take_close_requests(&mut self) {
        let held = self.view.as_ref().is_some_and(|v| v.quit.is_held());
        if held && !apiclient_sandbox::platform::session_ending() {
            // The window went while the session was held, so no page is asked, as one is not that does not answer.
            if self.quit != Quit::Committed {
                eprintln!("[host] @QUITCOMMITTED {{\"held\":true}}");
                self.quit = Quit::Committed;
            }
            return;
        }
        let n = apiclient_sandbox::platform::close_requests();
        if n == self.closes_taken {
            return;
        }
        self.closes_taken = n;
        if self.quit != Quit::Idle || apiclient_sandbox::platform::session_ending() {
            return;
        }
        let asked: VecDeque<InstanceId> = self
            .instances
            .iter()
            .filter(|x| self.view.is_some() && x.observed && !x.state.ended() && !x.left)
            .map(|x| x.id)
            .collect();
        eprintln!(
            "[host] @QUITASKED {}",
            serde_json::json!({"instances": asked.iter().map(|a| a.0).collect::<Vec<_>>()})
        );
        self.quit = Quit::Checking { asked, until: None };
        self.quit_next();
    }

    /// The quit's next instance handed its check, or, with none left, the quit committed.
    fn quit_next(&mut self) {
        let Quit::Checking { asked, until } = &mut self.quit else {
            unreachable!("quit_next runs only while a quit is checked");
        };
        *until = Some(Instant::now() + UNLOAD_TIMEOUT);
        match asked.front() {
            Some(&at) => {
                self.deliver(at, Delivery::PersonQuit);
            }
            None => {
                eprintln!("[host] @QUITCOMMITTED {{}}");
                self.quit = Quit::Committed;
            }
        }
    }

    /// Instance `i` stated its checks for the person's quit ended (`quit.checked`): a canceled one withdraws the quit,
    /// and one that continued hands the next instance its check. One that answers a check that timed out changes
    /// nothing, and one for no quit the zone asked of it is `i`'s failure.
    fn quit_checked(&mut self, i: usize, canceled: bool) -> Result<(), EngineFailure> {
        let me = &mut self.instances[i];
        refuse_unless(
            me.quits_owed > 0,
            "a quit.checked for no quit the zone asked".to_owned(),
        )?;
        me.quits_owed -= 1;
        let (at, late) = (me.id, me.quits_owed > 0);
        let Quit::Checking { asked, .. } = &mut self.quit else {
            return Ok(());
        };
        if late || asked.front() != Some(&at) {
            return Ok(());
        }
        asked.pop_front();
        if canceled {
            eprintln!(
                "[host] @QUITCANCELED {}",
                serde_json::json!({"instance": at.0, "why": "canceled-by-beforeunload"})
            );
            self.quit = Quit::Idle;
            apiclient_sandbox::platform::withdraw_close_requests();
        } else {
            self.quit_next();
        }
        Ok(())
    }

    /// Each check of the quit whose time ran out goes on as one that continued, and when the next one does.
    fn quit_due(&mut self) -> Option<Instant> {
        while let Quit::Checking { asked, until } = &mut self.quit {
            let at = (*until)?;
            if at > Instant::now() {
                return Some(at);
            }
            let late = asked
                .pop_front()
                .expect("a quit asks the first one it holds");
            eprintln!(
                "[host] @UNLOADTIMEOUT {}",
                serde_json::json!({"instance": late.0, "of": "quit"})
            );
            self.quit_next();
        }
        None
    }

    /// Instance `at` showed the person a prompt of its check, or they answered one: the quit waits while one stands,
    /// and times the check afresh after, as Chrome's beforeunload_timeout_ is stopped and restarted.
    fn quit_prompt(&mut self, at: InstanceId) {
        let shown = self
            .view
            .as_ref()
            .is_some_and(|v| v.prompts.iter().any(|p| p.at == at));
        if let Quit::Checking { asked, until } = &mut self.quit
            && asked.front() == Some(&at)
        {
            *until = (!shown).then(|| Instant::now() + UNLOAD_TIMEOUT);
        }
    }

    /// Instance `at` ended: a quit asking it, or yet to, asks the rest.
    fn quit_instance_ended(&mut self, at: InstanceId) {
        let Quit::Checking { asked, .. } = &mut self.quit else {
            return;
        };
        let first = asked.front() == Some(&at);
        asked.retain(|&a| a != at);
        if first {
            self.quit_next();
        }
    }

    /// The person's navigation to the address `seed` they named, as a browser loads a typed address; its
    /// document is seated in an engine process of its own once the load ends.
    pub fn navigate_seed(&mut self, seed: &str) {
        let navigation = self.view.as_mut().map(|v| v.history.navigate(seed));
        self.navigate(seed, CacheMode::Default, navigation);
    }

    /// The person's navigation to `address`, under a reload's `cache_mode` (HTML §7.4.3 Reloading and traversing),
    /// as the window's session history began it (`navigation`).
    fn navigate(&mut self, seed: &str, cache_mode: CacheMode, navigation: Option<NavigationId>) {
        let mut source = Source::default();
        if let Some(v) = &mut self.view {
            v.state(seed, true);
            source = navigation.map_or(source, |id| v.history.source(id));
        }
        let id = self.zone.begin(
            &mut self.net,
            pay::seed_request(seed, cache_mode, source),
            None,
        );
        self.waiting.insert(
            id,
            Then::Seed {
                seed: seed.to_owned(),
                navigation,
            },
        );
    }

    /// Resume each solving instance from its first document's residue in `parks`, and keep its park there.
    /// The store is this host's under `lock`; one a finishing host still holds arrives later, and no solving
    /// instance is seated before it, since its own park would replace the frontier that host is writing down.
    pub fn keep_parks(&mut self, parks: ParkStore, lock: Result<StoreLock, Receiver<StoreLock>>) {
        assert!(
            self.instances.is_empty(),
            "the park store is attached before any document is seated"
        );
        self.parks = Some(parks);
        match lock {
            Ok(l) => self.park_lock = Some(l),
            Err(owed) => {
                eprintln!("[host] @PARKSTOREHELD {{}}");
                self.park_lock_owed = Some(owed);
            }
        }
    }

    /// Shows the person's world in a window: each picture of the person's top-level document is handed to
    /// `show`, and every instance runs under the page area's `display` (environment.rs). Asked before the first
    /// document is seated.
    pub fn show_pages(
        &mut self,
        window: WindowSinks,
        display: PageDisplay,
        acts: Receiver<PersonAct>,
        chrome: Sender<ChromeInput<ChromeState>>,
        intents: Receiver<Found<ChromeState>>,
        panel: PanelLink,
    ) {
        assert!(
            self.instances.is_empty(),
            "the window is attached before the person's document is seated"
        );
        self.view = Some(PageView {
            show: window.show,
            quit: window.quit,
            raise: window.raise,
            dress: window.dress,
            cursors: BTreeMap::new(),
            dressed: ARROW,
            root: None,
            page: None,
            title: String::new(),
            page_loads: false,
            navigates: None,
            sources: BTreeMap::new(),
            arriving: None,
            leaving: None,
            check: None,
            proof: None,
            entered: None,
            prompts: VecDeque::new(),
            acts,
            owed: VecDeque::new(),
            display_call: 0,
            root_call: 0,
            chrome,
            intents,
            shown: ChromeState {
                title: String::new(),
                address: String::new(),
                loading: false,
                crashed: false,
                can_back: false,
                can_forward: false,
                editing: None,
                panel_open: false,
                solver: Solver::Running,
                found: 0,
                findings: 0,
                menu: None,
            },
            history: NavigationController::new(),
            panel: PanelView {
                link: panel,
                open: false,
                tab: Tab::Findings,
                findings: RecordList::new(Tab::Findings),
                api: RecordList::new(Tab::Api),
                filter: TextFilter::default(),
                solver: Solver::Running,
                behind: None,
                shown: None,
                focused: false,
                cursor: None,
                wheel: 0.0,
                egress: EgressList::default(),
                gaps: GapList::default(),
                asks: 0,
                asked: None,
                asked_send: None,
                sent: 0,
                stopped: None,
                sends: Vec::new(),
            },
            last: None,
            withheld: None,
            surfaces: BTreeMap::new(),
            scrolled: Scrolled::default(),
            slid: None,
            marked: None,
            ratio: display.ratio,
            menus: 0,
            menu_at: None,
            presses: BTreeMap::new(),
            mouse: Mouse::default(),
        });
        self.environment.push_str(&display.environment);
        if let Some(fonts) = &self.limits.fonts {
            self.environment
                .push_str(&environment::font_table(fonts.name()));
        }
    }

    /// A re-execution of a recorded run: every instance runs under `environment`, the `api call value` lines of
    /// that run's result's `environment`, in place of the zone's draw, so the run reads the values the recorded
    /// one read on whatever engine build runs it. Asked before the first document is seated, and only of a
    /// session no window shows, since a window states the person's own display.
    pub fn state_recorded_environment(&mut self, environment: String) {
        assert!(
            self.instances.is_empty(),
            "a recorded environment is stated before the first document is seated"
        );
        assert!(
            self.view.is_none(),
            "a recorded environment was stated to a session a window shows, whose display is the person's"
        );
        self.environment = environment;
    }

    /// A new engine process of the session's engine, running the person's own world (`observed`) or solving;
    /// the system refusing to sandbox it ends the host. Its random values are drawn from `random`.
    pub fn spawn(
        &mut self,
        observed: bool,
        random: RandomKey,
    ) -> Result<EngineProcess, EngineFailure> {
        self.spawn_in(observed, None, random)
    }

    /// `spawn`, running under `residue`'s recorded environment where it resumes one: its recipe replays the run
    /// that parked it, so it reads that run's clock and display and draws its random values.
    fn spawn_in(
        &mut self,
        observed: bool,
        residue: Option<&Residue>,
        random: RandomKey,
    ) -> Result<EngineProcess, EngineFailure> {
        let random = residue
            .and_then(|r| RandomKey::of_environment(&r.environment))
            .unwrap_or(random);
        let mut process = self.spawn_process(observed);
        if let Some(id) = process.peer_id() {
            let role = match observed {
                true => Role::Person,
                false => Role::Solving,
            };
            self.random.handed(InstanceId(id), role, random.clone());
        }
        match self.prepare(&mut process, observed, residue, &random) {
            Ok(()) => Ok(process),
            Err(f) => Err(self.unseated(process, observed, f)),
        }
    }

    /// `process`, a new instance of the person's world (`observed`) or a solving one that failed with `f`
    /// before the zone seated it, shut down and recorded (bad_message.rs) by the rule a seated one goes by.
    fn unseated(
        &mut self,
        mut process: EngineProcess,
        observed: bool,
        f: EngineFailure,
    ) -> EngineFailure {
        let id = process.peer_id();
        let f = received_bad_message(&mut process, world_of(observed), id, f);
        self.gone.push(f.clone());
        f
    }

    /// A new process made an instance of the session: the person's world or solving, under its environment.
    fn prepare(
        &self,
        process: &mut EngineProcess,
        observed: bool,
        residue: Option<&Residue>,
        random: &RandomKey,
    ) -> Result<(), EngineFailure> {
        if observed {
            process.qjs_set_observed_world()?;
        }
        // Every request the network sees for a page is asked by its person's world, windowed or headless: a
        // re-execution is answered from that world's record or waits for it (ZoneFetch::start). So that world alone
        // keeps real time. Web-test mode's world does not: its one server is the test's own.
        // Named residual. Not covered: a request the tool composed or a forced path made, which leaves only where
        // the person widened its origin, at the solving clock's speed. Next diff builds: the asker's moment on the
        // pending line, and the zone holding the send until real time since the session began reaches it. Absence
        // shows as: a widened origin's server counting a forced world's poll faster than its interval.
        if observed && self.web_test.is_none() {
            process.qjs_pace_clock()?;
        }
        // Web-test mode's profile allows popups, as wptrunner's Chrome profile sets the `popups` content setting
        // (tools/wptrunner/wptrunner/browsers/chrome.py); the product's blocks them, as Chrome's default does.
        if self.web_test.is_some() {
            process.qjs_set_popups_allowed()?;
        }
        // The person's world and every solving world run under one clock and the display the person sees; with
        // no window each instance draws the modelled display, which is one value everywhere.
        let environment = match residue {
            None => self.environment.clone() + &random.line(),
            Some(r) if RandomKey::of_environment(&r.environment).is_some() => r.environment.clone(),
            Some(r) => r.environment.clone() + &random.line(),
        };
        process.qjs_adopt_environment(environment.as_bytes())
    }

    /// The person waits on their own world's instances alone; the solving ones run on what those leave of the cores.
    fn spawn_process(&self, observed: bool) -> EngineProcess {
        let priority = match observed {
            true => apiclient_sandbox::Priority::UserBlocking,
            false => apiclient_sandbox::Priority::BestEffort,
        };
        match &self.engine {
            EngineBinary::Wasm(compiled) => EngineProcess::spawn(
                &self.pump,
                apiclient_sandbox::Role::Engine,
                priority,
                compiled,
                self.limits.clone(),
            )
            .unwrap_or_else(|r| crate::refused(&r)),
            #[cfg(target_os = "linux")]
            EngineBinary::Native(program) => EngineProcess::spawn_native_for_dev(
                &self.pump,
                apiclient_sandbox::Role::Engine,
                priority,
                program,
                self.limits.clone(),
            ),
        }
    }

    /// A new instance's account with the record store, for a document of origin `origin`, and its first
    /// handover, which seat_document states before the document.
    pub fn reporter(&mut self, origin: &Origin) -> (Reporter, Vec<String>) {
        let mut r = self.store.reporter(&stamp_of(origin));
        let learn = self.store.owed(&mut r);
        (r, learn)
    }

    /// A top-level traversable's document, seated in `process`, in a browsing context group of its own whose
    /// instances run in `role`: the person's own world, which the window shows, or a solving one. A solving
    /// instance with no person's world beside it (a document record's run) performs none of the page's acts:
    /// nobody navigated to its document, so no act of its unforced run is the person's.
    pub fn add_root(
        &mut self,
        mut process: EngineProcess,
        seated: Seated,
        oac: bool,
        reporter: Reporter,
        role: Role,
        secret: PageSecret,
    ) -> Result<(), EngineFailure> {
        let observed = role == Role::Person;
        let id = InstanceId(process.peer_id().ok_or_else(|| {
            EngineFailure("the engine process ended while it was seated".to_owned())
        })?);
        let mut left = None;
        if let Some(v) = &mut self.view
            && v.root.is_none()
            && observed
        {
            v.root = Some(id);
            v.page = Some(seated.record.name.clone());
            // Names of the last page's group, which this one's documents take again.
            v.surfaces.clear();
            v.mouse.over.clear();
            v.mouse.grab = None;
            // Seated in the turn that spawned it, under the session's environment as it stood.
            v.root_call = v.display_call;
            v.title.clear();
            v.page_loads = true;
            left = v.leaving.take().map(|l| l.at);
        }
        if let Some((_, root)) = &mut self.web_test {
            assert!(
                observed && root.is_none(),
                "web-test mode seats one top-level document, the person's own"
            );
            *root = Some(id);
            process.tap_console();
        }
        let url = Url::parse(&seated.record.url, None)
            .expect("the seated document's URL is one the zone parsed");
        // HTML §7.3.1.2's create a fresh top-level traversable: a null opener, so a new browsing context group.
        let group = self.reg.new_group(role);
        self.random.page(group, secret);
        // An opaque origin's cluster is its own (HTML §8.1.2.2, keyed by origin), as registry.rs's opaque_origin
        // keys one.
        let cluster = match &seated.record.origin {
            Origin::Opaque(_) => AgentClusterKey::Origin(serialized_origin(&seated.record.origin)),
            Origin::Tuple { .. } => self.reg.agent_cluster_key(group, &url, oac),
        };
        self.reg
            .add_instance(id, group, cluster, seated.record.origin.clone());
        let stamp = stamp_of(&seated.record.origin);
        debug_assert_eq!(
            reporter.partition(),
            stamp,
            "an instance reports in its own stamp's partition"
        );
        let site = level1::site(&seated.record.origin);
        if !observed {
            self.level1.seat(&site, &seated.record.url, id);
        }
        let same_site = left.is_some_and(|old| self.instances[self.index_of(old)].site == site);
        self.instances.push(Instance {
            id,
            process,
            observed,
            url: seated.record.url.clone(),
            residue: residue_key(&seated.record.name, &seated.record.url),
            reporter,
            stamp,
            path_origin: 0,
            state: State::Running,
            parking: false,
            rest: None,
            writing: false,
            page_run: serde_json::Value::Null,
            last_partial: Instant::now(),
            partial_took: Duration::ZERO,
            partial_owed: false,
            inbox: Vec::new(),
            site,
            left: false,
            close: Close::NotHanded,
            close_until: None,
            quits_owed: 0,
            resumed_reading: None,
            seated_at: None,
            chain: None,
            after_unload: None,
            unloaded: false,
            busy: None,
            ends: false,
            yielded: false,
            crossed: BTreeSet::new(),
            seated: Instant::now(),
            pace: (observed && self.web_test.is_none()).then(|| Pace::new(Instant::now())),
            painted: BTreeMap::new(),
            handed: VecDeque::new(),
            clipboard: Access::default(),
        });
        self.reg.seat(id, seated);
        if let Some(old) = left
            && self.person_left(old)
            && same_site
        {
            let n = self.index_of(id);
            self.instances[n].after_unload = Some(old);
        }
        Ok(())
    }

    /// The person's navigation away from instance `old`'s document applied: the instance unloads it before its next
    /// step and, presented no more, ends once its timelines finish. Answers whether it was handed the leave: one
    /// that ended has no document to unload.
    fn person_left(&mut self, old: InstanceId) -> bool {
        let i = self.index_of(old);
        if self.instances[i].state.ended() {
            return false;
        }
        self.instances[i].left = true;
        self.deliver(old, Delivery::PersonLeave { closed: false });
        true
    }

    /// Instance `i` stated that the unload of the document the person's navigation replaced ended (`unload.done`):
    /// the navigation's document's scripts may run. One the person did not navigate away from is refused.
    fn unload_done(&mut self, i: usize) -> Result<(), EngineFailure> {
        let x = &self.instances[i];
        refuse_unless(
            x.observed && x.left && x.close == Close::NotHanded,
            "an unload.done from an instance the person did not navigate away from".to_owned(),
        )?;
        let at = x.id;
        self.instances[i].unloaded = true;
        self.unload_ended(at);
        Ok(())
    }

    /// Whether instance `i` runs only documents of pages the person has left: none of them stands under the traversable's
    /// document, one arriving in it or one it may go back to, nor in a traversable another document opened; and what of the
    /// person's leaving ran in its group is over.
    /// Named residual. Not covered: a popup of the page left, of the page's own agent, which no window shows and which ends
    /// with it, where Chrome's stays. Next diff builds: a window for a traversable a page opened, whose instance the
    /// window then keeps. Absence shows as: a popup's timers silent once its opener was left.
    fn left_behind(&self, i: usize) -> bool {
        let Some(v) = &self.view else { return false };
        let at = self.instances[i].id;
        let group = self.reg.group(at);
        let kept = [
            v.root,
            v.leaving.as_ref().map(|l| l.at),
            v.arriving.as_ref().map(|a| a.at),
            v.check.as_ref().map(|c| c.at),
        ];
        let shown = kept.into_iter().flatten().any(|k| {
            k == at || {
                let names = [
                    v.page.as_deref(),
                    v.arriving.as_ref().map(|a| &a.document[..]),
                ];
                self.reg.group(k) == group
                    && self.reg.documents(at).any(|d| {
                        let top = self.reg.top_level_of(at, &d.record.name);
                        top.is_none_or(|(n, _)| names.contains(&Some(n)))
                    })
            }
        });
        let opened = || {
            let mut tops = self.reg.documents(at);
            tops.any(|d| matches!(self.reg.top_level_of(at, &d.record.name), Some((_, true))))
        };
        // The unload of a page runs in every instance that holds a document of it, and its own ends last.
        let leaving = || {
            self.instances.iter().any(|x| {
                x.observed
                    && x.left
                    && !(x.unloaded || x.state.ended())
                    && self.reg.group(x.id) == group
            })
        };
        !shown
            && !opened()
            && !leaving()
            && !self.instances.iter().any(|x| x.after_unload == Some(at))
    }

    /// Each process of the person's world whose pages the person has left ends: its frontier is written down, as at the
    /// person's stop, and once it is its record is taken and the process torn down. What the page's unloading sent stays
    /// owed to the network process, as a keepalive request outlives its document (Fetch §2.2.5 Requests).
    ///
    /// Named residual. Not covered: Fetch §2.4 Fetch groups' termination of the left page's other requests, which go on so that
    /// the solving run is answered from their replies. Next diff: ZoneFetch gives them up as `end_fetches` does, the acts kept
    /// as ones the person's world was never answered. Its absence shows as a server's connections to a left page staying open.
    fn end_left(&mut self, stepping: impl Fn(usize) -> bool) {
        for i in 0..self.instances.len() {
            let x = &self.instances[i];
            let rests =
                x.state.ended() || x.unloaded || x.state == State::Stalled && x.inbox.is_empty();
            if !x.observed
                || x.process.peer_id().is_none()
                || !rests
                || (x.ends && !x.state.ended())
                || stepping(i)
                || !self.left_behind(i)
            {
                continue;
            }
            let at = x.id;
            self.reg.release_instance(at);
            if x.state.ended() {
                self.end_instance(i);
            } else {
                self.instances[i].write_down();
            }
        }
    }

    /// Whether the page at `address` is one the person was on and left, or that replaced itself before they could act on it.
    fn page_behind(&self, address: &str) -> bool {
        self.person_pages.contains(address)
            && !self
                .instances
                .iter()
                .filter(|x| x.observed && !x.left)
                .any(|x| self.person_on.get(&x.id).unwrap_or(&x.url) == address)
    }

    /// Whether the solving of the page at `address` is about a page the person left: that page, or for a chain's run every page
    /// it goes on to.
    fn solves_behind(&self, address: &str, chain: Option<&Proposal>) -> bool {
        chain.map_or_else(
            || self.page_behind(address),
            |p| p.reads.iter().all(|(_, page)| self.page_behind(page)),
        )
    }

    /// When solving instance `i` is stepped, against the others: 0 as its frontier is written down, 2 as it solves a page the
    /// person left, else 1. The person's own attention orders these, before Level 1 ranks what stands alike.
    fn stage(&self, i: usize) -> u8 {
        let x = &self.instances[i];
        let left = self.solves_behind(&x.url, x.chain.as_ref());
        let visit = self
            .reg
            .group(x.id)
            .is_some_and(|g| self.visits.contains_key(&g));
        match (x.ends, left || visit && self.behind(i)) {
            (true, _) => 0,
            (false, false) => 1,
            (false, true) => 2,
        }
    }

    /// Whether solving instance `i` solves a page that is not the one in view: one the person left, whose unloading is over,
    /// or a route.
    fn behind(&self, i: usize) -> bool {
        let x = &self.instances[i];
        let root = self.view.as_ref().and_then(|v| v.root);
        let group = self.reg.group(x.id);
        let of = group.and_then(|g| self.visits.get(&g));
        !x.observed
            && root.is_some_and(|r| self.reg.group(r).as_ref() != of)
            && !group.is_some_and(|g| self.replays_person(g))
    }

    /// The solving instances behind the page in view (`behind`). They go on while the system has room for them; once it
    /// is short of it (process.rs's room_is_short) the oldest browsing context group's frontier is written down and its
    /// processes end, one group at a time, the next once their room is given back. A group whose every frontier is done or
    /// written down ends at once. Seating order is the order of the visits.
    fn end_behind(&mut self, stepping: impl Fn(usize) -> bool) {
        if self.parks.is_none() || self.park_lock_owed.is_some() {
            return;
        }
        let live: Vec<(usize, GroupId)> = (0..self.instances.len())
            .filter(|&i| self.instances[i].process.peer_id().is_some() && self.behind(i))
            .filter_map(|i| Some((i, self.reg.group(self.instances[i].id)?)))
            .collect();
        for &(i, group) in &live {
            let mut of = live.iter().filter(|(_, g)| *g == group);
            if of.all(|&(k, _)| self.instances[k].state.ended() && !stepping(k)) {
                self.end_instance(i);
            }
        }
        let ending = self.instances.iter().any(|x| x.ends && !x.state.ended());
        let mut on = live
            .iter()
            .filter(|(i, _)| !self.instances[*i].state.ended());
        if let Some(&(_, oldest)) = on.next()
            && !ending
            && room_is_short(&self.limits.tier)
        {
            self.end_solving(oldest);
        }
    }

    /// The instances that wait inside their step for memory the platform refused them are given it: the rule is that a page the
    /// person sees is refused only when nothing else of ours holds any. Its wait stands while a solver gives its room back, and
    /// what else asks, or asks as the session ends, is given what there is. What `ahead` asks, the instance drawing the page past
    /// the window's edges, is a convenience: it takes from nobody and leaves PAGE_RESERVE. Such a picture is the first to go.
    fn make_room(&mut self, ahead: Option<usize>, stepping: impl Fn(usize) -> bool) {
        for i in 0..self.instances.len() {
            let Some(bytes) = self.instances[i].process.room_wanted() else {
                continue;
            };
            let drawn_ahead = ahead == Some(i);
            let kept = if drawn_ahead { PAGE_RESERVE } else { 0 };
            let seen = self.instances[i].observed
                && !self.instances[i].left
                && !drawn_ahead
                && !self.stopping();
            let mut fits = self.instances[i].process.room_fits(bytes + kept);
            if seen && !fits && self.view.as_mut().is_some_and(|v| v.scrolled.let_go()) {
                fits = self.instances[i].process.room_fits(bytes);
            }
            let mut waits = false;
            while seen && !fits && !waits {
                match self.solver_yields(&stepping) {
                    Yield::Freed => fits = self.instances[i].process.room_fits(bytes),
                    Yield::Waits => waits = true,
                    Yield::None => break,
                }
            }
            if waits {
                continue;
            }
            eprintln!(
                "[host] @ROOM {}",
                serde_json::json!({"instance": self.instances[i].id.0, "wanted": bytes, "given": fits})
            );
            self.instances[i].process.give_room(kept);
        }
        // What is asked of the person's page in place, where it cannot wait (process.rs's give_room), finds this much free.
        let root = self.view.as_ref().and_then(|v| v.root);
        let page = root.map(|r| &self.instances[self.index_of(r)]);
        let short = page.is_some_and(|x| {
            !x.state.ended() && x.process.peer_id().is_some() && !x.process.room_fits(PAGE_RESERVE)
        });
        let let_go = short && self.view.as_mut().is_some_and(|v| v.scrolled.let_go());
        if short && !let_go && !self.stopping() {
            let _ = self.solver_yields(&stepping);
        }
    }

    /// One step of taking room from the solvers for a page the person sees, one browsing context group after another: those
    /// behind it first, the oldest first, and its own last. Each writes its frontier down, and its process then ends.
    ///
    /// Named residual. Not covered: the solver of the page in view going on once there is room again. Next diff builds: its
    /// park resumed by end_behind's rule read the other way. Its absence shows as a panel that says the solver is paused beside
    /// a machine with memory to spare, until the person reloads.
    fn solver_yields(&mut self, stepping: &impl Fn(usize) -> bool) -> Yield {
        let live: Vec<usize> = (0..self.instances.len())
            .filter(|&k| {
                !self.instances[k].observed && self.instances[k].process.peer_id().is_some()
            })
            .collect();
        let over = |s: &Session, k: usize| s.instances[k].state.ended() && !stepping(k);
        if let Some(&k) = live.iter().find(|&&k| over(self, k)) {
            self.end_instance(k);
            return Yield::Freed;
        }
        if live.iter().any(|&k| self.instances[k].ends) {
            return Yield::Waits;
        }
        let first = live.iter().min_by_key(|&&k| (!self.behind(k), k));
        let Some(group) = first.and_then(|&k| self.reg.group(self.instances[k].id)) else {
            return Yield::None;
        };
        self.end_solving(group);
        for k in live {
            self.instances[k].yielded |= self.reg.group(self.instances[k].id) == Some(group);
        }
        Yield::Waits
    }

    /// How many of the requests the page in view made the solver's own run of it has made again, and how many the page did,
    /// while it is behind (solver/engine.h's engine_page_run_json).
    fn behind_page(&self) -> Option<(u64, u64)> {
        let root = self.view.as_ref()?.root?;
        let made = |x: &Instance| x.page_run.get("requests")?.as_u64();
        let page = made(&self.instances[self.index_of(root)])?;
        let mut of = (0..self.instances.len())
            .filter(|&i| !self.instances[i].observed && self.stage(i) != 2);
        let solver = made(&self.instances[of.next()?])?;
        (solver < page).then_some((solver, page))
    }

    /// The frontier of every solving instance of `group` is written down from its next step on, for its process to end.
    fn end_solving(&mut self, group: GroupId) {
        for x in &mut self.instances {
            if !x.observed && !x.state.ended() && !x.ends && self.reg.group(x.id) == Some(group) {
                x.write_down();
            }
        }
    }

    /// Where the work on the page in view stands, the one state the toggle and the panel show. The solving instances of pages
    /// the person left count for nothing here; one that rests until something new reaches it has run what it could.
    fn solver(&self) -> Solver {
        let loading = self.view.as_ref().is_some_and(|v| v.shown.loading);
        let of = |i: &usize| !self.instances[*i].observed && self.stage(*i) != 2;
        let own: Vec<State> = (0..self.instances.len())
            .filter(of)
            .map(|i| self.instances[i].state)
            .collect();
        let yielded = (0..self.instances.len())
            .filter(of)
            .any(|i| self.instances[i].yielded);
        let busy = |x: &Instance| x.busy.is_some_and(|t| t.elapsed() >= LONG_TASK);
        if !self.waiting_trunks.is_empty() {
            Solver::Waiting
        } else if own.is_empty() || own.contains(&State::Running) {
            Solver::Running
        } else if own.iter().all(|s| *s == State::Gone) {
            Solver::Stopped
        } else if yielded {
            Solver::Paused
        } else if loading || self.instances.iter().any(busy) {
            Solver::Page
        } else {
            Solver::Done
        }
    }

    /// When the page in view, at work now, will have been so for LONG_TASK, while the window says it is done.
    fn busy_due(&self) -> Option<Instant> {
        let done = self
            .view
            .as_ref()
            .is_some_and(|v| v.panel.solver == Solver::Done);
        let since = self.instances.iter().filter_map(|x| x.busy);
        since.map(|t| t + LONG_TASK).min().filter(|_| done)
    }

    /// Each instance's standing in the sharing of the system's room: the person's pages in view, what has work to run, and
    /// what has none.
    fn stand(&mut self) {
        for x in &mut self.instances {
            x.busy = (x.observed && !x.left && x.state == State::Running)
                .then(|| x.busy.unwrap_or_else(Instant::now));
            if x.process.peer_id().is_none() {
                continue;
            }
            x.process.stand(match x.state {
                s if s.ended() => Standing::Resting,
                _ if x.observed && !x.left => Standing::Served,
                State::Stalled => Standing::Resting,
                _ => Standing::Working,
            });
        }
    }

    /// The document instance `old` held stopped holding back the one that replaced it: its unload ended, or the
    /// instance ended with it, as Chrome commits once the renderer it waited on is gone.
    fn unload_ended(&mut self, old: InstanceId) {
        // One that ended before its navigation went on to a document leaves that document unshown.
        if self
            .view
            .as_ref()
            .and_then(|v| v.arriving.as_ref())
            .is_some_and(|a| a.from == old)
        {
            self.discard_arriving();
        }
        for x in &mut self.instances {
            if x.after_unload == Some(old) {
                x.after_unload = None;
            }
        }
    }

    /// The document seated for a navigation of the page's own that will not go on to it, none of whose scripts ran, is
    /// ended with its instance, as Chrome discards the speculative frame of a navigation another replaced.
    fn discard_arriving(&mut self) {
        let Some(a) = self.view.as_mut().and_then(|v| v.arriving.take()) else {
            return;
        };
        let i = self.index_of(a.at);
        let x = &mut self.instances[i];
        if x.state == State::Gone {
            return;
        }
        let why = x
            .process
            .shutdown_for_bad_message(EngineFailure("its navigation was replaced".to_owned()));
        eprintln!(
            "[host] @DISCARDED {}",
            serde_json::json!({"instance": a.at.0, "document": a.document, "url": a.url, "why": why.0})
        );
        x.state = State::Gone;
        x.inbox.clear();
        self.held.end(a.at);
        self.reg.release_cluster(a.cluster.0, &a.cluster.1);
    }

    /// The window closed, once, as the session begins to stop: nothing may keep it open any more (every unload check
    /// continued), and what the session still does, the pages' unloading and the solver's parks, needs no window.
    /// Chrome 159.0.8154.112 hides its window at the same point (browser_view.cc's OnWindowCloseRequested).
    fn close_window(&mut self) {
        if let Some(v) = &self.view {
            v.quit.close();
        }
    }

    /// The person's quit committed, which quits the user agent: it closes every top-level traversable of the
    /// person's world (HTML §7.3.1.6 close a top-level traversable, its check having run as the quit's), the
    /// presented one and the person's popups alike, as Chrome 155 closes a popup the person closes (pagehide,
    /// visibilitychange). Each instance of the person's world is handed the close once its step is back and closes
    /// the traversables it holds the active document of; one holding none closes nothing. A web-test verdict's stop
    /// closes nothing, and the session's end (platform::session_ending) closes nothing either, as Chrome 155 exits on
    /// SIGTERM with no beforeunload or pagehide.
    fn person_closed(&mut self, out: &BTreeMap<u64, usize>) {
        let ending = apiclient_sandbox::platform::session_ending();
        if !(ending || self.quit == Quit::Committed) || self.view.is_none() {
            return;
        }
        // No person answers a prompt after the stop: each shown or owed is answered unconfirmed.
        while self.view.as_ref().is_some_and(|v| !v.prompts.is_empty()) {
            self.prompt_answered(false);
        }
        if ending {
            return;
        }
        self.discard_arriving();
        for i in 0..self.instances.len() {
            let x = &self.instances[i];
            if !x.observed || x.state.ended() || x.left || out.values().any(|&k| k == i) {
                continue;
            }
            let at = x.id;
            let v = self.view.as_mut().expect("tested above");
            if v.root == Some(at) || v.leaving.as_ref().is_some_and(|l| l.at == at) {
                v.root = None;
                v.page = None;
                v.leaving = None;
                v.owed.clear();
                v.scrolled.drop_waiting();
                v.check = None;
            }
            // The close supersedes a check of the page's unloading that was not written yet, a navigation's or the quit's.
            self.instances[i]
                .inbox
                .retain(|d| !matches!(d, Delivery::PersonNavigate | Delivery::PersonQuit));
            self.instances[i].left = true;
            self.instances[i].close = Close::Running;
            self.instances[i].close_until = Some(Instant::now() + UNLOAD_TIMEOUT);
            self.deliver(at, Delivery::PersonLeave { closed: true });
        }
    }

    /// While the person's close is owed or runs, the person's world is not written down: a traversable's
    /// destruction reaches the person's other instances (its child navigables' documents), which a park would
    /// stop taking it, so they park once each has rested with nothing delivered since its close. A page that unloads
    /// for longer than UNLOAD_TIMEOUT is waited on no more, as Chrome's ClosePageTimeout closes it.
    fn person_closing(&self) -> bool {
        self.quit == Quit::Committed
            && !apiclient_sandbox::platform::session_ending()
            && self.view.is_some()
            && self.instances.iter().any(|x| {
                x.observed
                    && !x.state.ended()
                    && match x.close {
                        Close::NotHanded => !x.left,
                        Close::Running => x.close_until.is_some_and(|t| t > Instant::now()),
                        Close::Rested => false,
                    }
            })
    }

    /// When the next page still unloading is waited on no more.
    fn close_due(&self) -> Option<Instant> {
        self.instances
            .iter()
            .filter(|x| x.close == Close::Running && !x.parking)
            .filter_map(|x| x.close_until)
            .filter(|&t| t > Instant::now())
            .min()
    }

    /// Steps every running instance and serves the zone's fetches until no instance runs and no fetch is owed
    /// to a live instance: each running instance's step is sent as soon as its last turn finished, every answer
    /// is taken as it arrives (`Pump::next_any`), the network process's among them, so no instance's work quantum
    /// waits on another's and none waits on a network round trip. A record for an instance waits in its inbox for
    /// its next step, never written into a step that is out.
    pub fn run(&mut self) -> Result<(), EngineFailure> {
        self.settle()?;
        let mut out: BTreeMap<u64, usize> = BTreeMap::new();
        // Solving picks in order: `picks` issued, `absorbed` of them folded in; each unabsorbed pick's number by
        // its instance, and each answered one held, by number, until the picks before it are folded in.
        let (mut picks, mut absorbed) = (0u64, 0u64);
        let mut pick_of: BTreeMap<usize, u64> = BTreeMap::new();
        // A held pick's step, or None for an instance that failed on it, whose pick is absorbed with no turn.
        let mut held: BTreeMap<u64, (usize, Option<i32>)> = BTreeMap::new();
        let mut reading: Option<Reading> = None;
        loop {
            self.take_close_requests();
            self.take_second_starts();
            self.take_clipboard_reads();
            self.take_park_lock();
            self.seat_waiting()?;
            let quit_due = self.quit_due();
            if self.stopping() {
                // The person's stop: the window closes, the presented traversable is closed behind it, and a
                // resting instance is stepped so it writes its frontier down.
                self.close_window();
                self.person_closed(&out);
                self.note_rests();
                self.wake_stalled();
                if !self.person_closing() {
                    self.exit_sends
                        .get_or_insert_with(|| Instant::now() + EXIT_SENDS);
                }
                let late = self.exit_sends.is_some_and(|t| t <= Instant::now());
                for id in self.zone.end_fetches(&mut self.net, !late) {
                    self.waiting.remove(&id);
                }
                if let Some(s) = &mut self.singleton {
                    s.finishing();
                    self.starts.clear();
                    if pick_of.is_empty() && !self.person_closing() {
                        self.release_profile();
                    }
                }
            }
            // The profile is let go of before the first solving instance is stepped to write its frontier down.
            let releasing = self.stopping() && self.singleton.is_some();
            let partial_due = self.pay_partials(&out, &pick_of);
            let paced_due = self.pay_waits(&out);
            let early_due = self.zone.start_due(&mut self.net, Instant::now());
            self.hand_person_acts(&out);
            let ahead_due = self.ask_ahead(&mut out, &mut reading);
            let move_due = self
                .view
                .as_ref()
                .filter(|v| v.mouse.held)
                .and_then(|v| v.mouse.next_move)
                .filter(|&t| t > Instant::now());
            self.unload_check_progress()?;
            self.join_chains();
            // A navigation the person's act began may have ended at once, answered with no send (the HTTP cache):
            // nothing else would hand it on.
            self.settle()?;
            let stepping = |i: usize| out.values().any(|&k| k == i) || pick_of.contains_key(&i);
            let ahead = reading.as_ref().and_then(|r| out.get(&r.peer).copied());
            self.make_room(ahead, stepping);
            if !self.stopping() && matches!(self.quit, Quit::Idle) {
                self.end_left(stepping);
                self.end_behind(stepping);
            }
            self.stand();
            // The person's world is served apart and never ranked: each of its instances is stepped as soon as its
            // last turn finished. Solving steps are picked in Level 1's order with a fixed lag: pick k is made
            // once the picks before k - PICK_LAG are absorbed, and those only, since a pick is absorbed in pick
            // order whenever its step finished. So pick k reads exactly their accounts and identities, the
            // instances out are exactly the later picks, and the order and what a step is paid are a function of
            // work, never of the host's core count or of which step finished first.
            loop {
                let ready = |x: &Instance, i: usize| {
                    x.state == State::Running
                        && x.after_unload.is_none()
                        && !pick_of.contains_key(&i)
                        && !out.values().any(|&k| k == i)
                };
                let next = match self
                    .instances
                    .iter()
                    .enumerate()
                    .find(|(i, x)| x.observed && ready(x, *i))
                {
                    Some((i, _)) => Some(i),
                    None if picks <= absorbed + PICK_LAG && !releasing => {
                        let candidate = |x: &Instance| level1::Candidate {
                            site: x.site.clone(),
                            address: x.url.clone(),
                            pick: Pick::Step(x.id),
                        };
                        // One whose frontier is written down to give its room back goes first, and one that solves a
                        // page the person left is stepped only where nothing else is ready.
                        let of = |stage: u8| {
                            let all = self.instances.iter().enumerate();
                            all.filter(|(i, x)| {
                                !x.observed && ready(x, *i) && self.stage(*i) == stage
                            })
                            .map(|(_, x)| candidate(x))
                            .collect::<Vec<_>>()
                        };
                        let mut candidates = of(0);
                        if candidates.is_empty() {
                            candidates = of(1);
                            candidates.extend(self.route_candidates(false));
                        }
                        if candidates.is_empty() {
                            candidates = of(2);
                            candidates.extend(self.route_candidates(true));
                        }
                        match self.level1.pick(&candidates, self.store.profile_size()) {
                            Some(Pick::Step(id)) => Some(self.index_of(id)),
                            // A load holds no pick: its instance is one once it is seated.
                            Some(Pick::Load(n)) => {
                                self.load_route(n);
                                self.settle()?;
                                continue;
                            }
                            None => None,
                        }
                    }
                    None => None,
                };
                let Some(i) = next else { break };
                if !self.instances[i].observed {
                    pick_of.insert(i, picks);
                    picks += 1;
                }
                let sent = self.named(i, |s| {
                    s.send_step(i)?;
                    s.instances[i]
                        .process
                        .peer_id()
                        .ok_or_else(|| EngineFailure("the engine process ended".to_owned()))
                });
                match sent {
                    Ok(peer) => {
                        out.insert(peer, i);
                    }
                    Err(f) => {
                        self.fail_instance(i, f);
                        if let Some(&k) = pick_of.get(&i) {
                            held.insert(k, (i, None));
                            self.absorb_picks(&mut held, &mut absorbed, &mut pick_of);
                        }
                    }
                }
            }
            // A re-execution waits for the act the person's instance performs; once the person's world rests, every
            // act still awaited is one it never performed: the trunk read an input the person's instance did not. A
            // session that seats no person's world (a document record's run) has no record to wait for, and one
            // whose person's instance failed performed only what it reached before, so what its re-execution asks
            // past that is unobserved too. A path resumed from a park performs the acts of its own earlier visit again.
            if self.zone.awaits_observed() && self.person_rests() {
                debug_assert!(
                    self.stopping()
                        || !self.instances.iter().any(|x| x.observed)
                        || self
                            .instances
                            .iter()
                            .any(|x| x.observed && x.state == State::Gone)
                        || self.instances.iter().any(|x| x.resumed_reading.is_some()),
                    "the solving trunk re-executing the person's world asked {}, which the person's world, at rest \
                     with nothing owed, never asked: the trunk read an input the person's record does not hold",
                    self.zone.first_awaited_observed()
                );
                self.zone.decline_unobserved_replays(&mut self.net);
                self.settle()?;
                continue;
            }
            // An instance can fail while its step is out, for an answer another instance's turn asked of it: its
            // step answers nothing now, and its pick is folded in with no turn.
            let lost: Vec<(u64, usize)> = out
                .iter()
                .filter(|&(_, &i)| self.instances[i].state == State::Gone)
                .map(|(&peer, &i)| (peer, i))
                .collect();
            for (peer, i) in lost {
                out.remove(&peer);
                reading.take_if(|r| r.peer == peer);
                if let Some(&k) = pick_of.get(&i) {
                    held.insert(k, (i, None));
                }
            }
            self.absorb_picks(&mut held, &mut absorbed, &mut pick_of);
            debug_assert!(
                !out.is_empty() || held.is_empty(),
                "a solving step stayed held with no pick before it out"
            );
            if out.is_empty() && !self.owes() && !self.presenting() && paced_due.is_none() {
                if self.rested || self.instances.iter().all(|x| x.state.ended()) {
                    return Ok(());
                }
                self.rested = true;
                continue;
            }
            // With no process left (the network process too has ended), a window still takes the person's acts
            // and stop; a session no window shows has returned above.
            let due = partial_due
                .into_iter()
                .chain(paced_due)
                .chain(move_due)
                .chain(ahead_due)
                .chain(early_due)
                .chain(quit_due)
                .chain(self.close_due())
                .chain(self.exit_sends.filter(|&t| t > Instant::now()))
                .chain(self.busy_due())
                .min();
            let quit = self.view.as_ref().map(|v| v.quit.clone());
            let wait = || {
                self.pump.next_any(due).unwrap_or_else(|| {
                    assert!(
                        out.is_empty() && self.view.is_some(),
                        "a step or a send that is out is a peer the pump holds"
                    );
                    self.pump.next_wake()
                })
            };
            let next = match quit {
                Some(q) => q.resting(wait),
                None => wait(),
            };
            let (peer, ev) = match next {
                // The person's stop, while every instance's step and the network's sends may be out: the loop's
                // head wakes the resting instances, and each instance parks at its next step.
                Next::Stop => continue,
                // The window's thread handed the session something, which the loop's head takes, or the zone made a
                // connection the network process waits on.
                Next::Woken => {
                    self.net.connected();
                    continue;
                }
                // An owed partial, a paced instance's wait or a request's asking moment, which the loop's head pays.
                Next::Due => continue,
                Next::Peer(peer, ev) => (peer, ev),
            };
            if Some(peer) == self.net.peer_id() {
                for (send, answer) in self.net.take(ev) {
                    self.zone.on_answer(&mut self.net, send, answer);
                }
                self.settle()?;
                continue;
            }
            let Some(&i) = out.get(&peer) else {
                // An engine process that writes or ends while it owes nothing has broken the protocol.
                let Some(x) = self
                    .instances
                    .iter()
                    .position(|x| x.process.peer_id() == Some(peer))
                else {
                    panic!(
                        "the pump reported peer {peer}, which is no instance and owes the zone no answer"
                    )
                };
                let f = EngineFailure(format!(
                    "instance {} at {} sent {ev:?} while it owed no answer",
                    self.instances[x].id.0, self.instances[x].url
                ));
                self.fail_instance(x, f);
                continue;
            };
            if let Some(r) = reading.take_if(|r| r.peer == peer) {
                match self.named(i, |s| s.instances[i].process.ahead_event(ev)) {
                    Ok(None) => reading = Some(r),
                    answered => {
                        out.remove(&peer);
                        let taken = answered.and_then(|a| {
                            let a = a.expect("no answer is the arm above");
                            self.named(i, |s| s.take_ahead(i, &r, a))
                        });
                        if let Err(f) = taken {
                            self.fail_instance(i, f);
                        }
                    }
                }
                continue;
            }
            let step = match self.named(i, |s| s.instances[i].process.step_event(ev)) {
                Ok(None) => continue,
                Ok(Some(step)) => Some(step),
                Err(f) => {
                    self.fail_instance(i, f);
                    None
                }
            };
            out.remove(&peer);
            let Some(&k) = pick_of.get(&i) else {
                if let Some(step) = step {
                    self.turn(i, step);
                }
                continue;
            };
            held.insert(k, (i, step));
            self.absorb_picks(&mut held, &mut absorbed, &mut pick_of);
        }
    }

    /// Each held pick folded in, in pick order from `absorbed`, while the next is held: its instance's turn
    /// taken, or none for an instance that failed on it.
    fn absorb_picks(
        &mut self,
        held: &mut BTreeMap<u64, (usize, Option<i32>)>,
        absorbed: &mut u64,
        pick_of: &mut BTreeMap<usize, u64>,
    ) {
        while let Some((j, step)) = held.remove(absorbed) {
            if let Some(step) = step {
                self.turn(j, step);
            }
            pick_of.remove(&j);
            *absorbed += 1;
        }
    }

    /// The rest of instance `i`'s turn after its step answered `step` (after_step); a failure there is `i`'s.
    fn turn(&mut self, i: usize, step: i32) {
        if let Err(f) = self.named(i, |s| s.after_step(i, step)) {
            self.fail_instance(i, f);
        }
    }

    /// Instance `i`, which failed with `f` or answered what the zone refuses, shut down and recorded
    /// (bad_message.rs); only it ends, and every kind of instance by this one rule. It takes nothing more, as
    /// one whose frontier is done: a peer waiting on its answer is refused when it lists again, Level 1 never
    /// picks it again, and the session's end states its failure. The person's shows the crashed tab, which waits
    /// for the person's reload or navigation, as Chromium's sad tab does. Each of its worlds that crossed to a
    /// peer is delivered as gone to every live peer (main.c's qjs_world_gone), since none of them can run again.
    fn fail_instance(&mut self, i: usize, f: EngineFailure) {
        let x = &mut self.instances[i];
        // One whose frontier is done still holds its result until the session's end, so it can still fail; one
        // that is gone has no process to fail again.
        debug_assert!(
            x.state != State::Gone,
            "instance {} failed after it was gone: {}",
            x.id.0,
            f.0
        );
        let f = received_bad_message(&mut x.process, world_of(x.observed), Some(x.id.0), f);
        x.state = State::Gone;
        x.inbox.clear();
        let worlds = std::mem::take(&mut x.crossed);
        let at = x.id;
        for (k, peer) in self.instances.iter_mut().enumerate() {
            if k != i && !peer.state.ended() {
                peer.inbox
                    .extend(worlds.iter().map(|w| Delivery::WorldGone(w.clone())));
            }
        }
        self.held.end(at);
        self.gone.push(f);
        self.person_world_ended(at);
        self.unload_ended(at);
        self.prompts_ended(at);
        self.quit_instance_ended(at);
        if let Some(v) = &mut self.view
            && v.root == Some(at)
        {
            v.crashed();
        }
        // A navigation waiting on its check proceeds, as Chrome's does when the renderer it asked is gone.
        if let Some(c) = self.view.as_mut().and_then(|v| v.check.as_mut())
            && c.at == at
        {
            c.answered = true;
        }
        self.wake_stalled();
    }

    /// The fields of `vector`, a world vector instance `i` sent a peer, that name a document `i` holds: worlds a
    /// peer may hold a segment of until `i` announces them gone. A field naming another instance's document is
    /// that instance's world, which a segment `i` materialized carried into the vector.
    fn crossed(&mut self, i: usize, vector: &str) {
        let at = self.instances[i].id;
        for field in vector.split(',') {
            let group = self
                .reg
                .group(at)
                .expect("a stepped instance is in a group");
            if world_document(field).is_some_and(|d| self.reg.holder_in(group, d) == Some(at)) {
                self.instances[i].crossed.insert(field.to_owned());
            }
        }
    }

    /// The person's acts the window handed over, each given to the instance holding its document (a pointer act's as the
    /// zone's hit test routed it, `documents_at`) in the order the person performed them, between two of its
    /// steps; one whose step is out takes them after it. An act given wakes a resting instance, since it is the
    /// person's answer to the wait. The instance states each act it performs as `person.act`, at its target and
    /// due point, which `relay_person_act` hands the solving instance re-executing that world.
    fn hand_person_acts(&mut self, out: &BTreeMap<u64, usize>) {
        let solver = self.solver();
        let behind = self.behind_page().filter(|_| solver == Solver::Running);
        let Some(v) = &mut self.view else {
            return;
        };
        v.mouse.held = false;
        let mut typed = None;
        let mut choices = Vec::new();
        let acts: Vec<PersonAct> = v.acts.try_iter().collect();
        for act in acts {
            match act {
                // Routed as the person saw the page: over the pictures composed when the act arrived.
                PersonAct::Pointer(p) => {
                    if p.kind == PointerKind::Press {
                        v.panel.leave_field();
                        v.panel.focused = false;
                    }
                    v.route_pointer(p);
                }
                // Routed to the document it is over. One that waits behind another over the same document adds to it, as
                // Chromium's MouseWheelEventQueue coalesces the wheels a busy renderer has not taken.
                PersonAct::Wheel {
                    client,
                    screen,
                    delta,
                    modifiers,
                } => {
                    let over = client;
                    let (doc, client, page) = match v.seen() {
                        Some((root, last)) => {
                            let (doc, at) = documents_at(root, last, &v.surfaces, v.ratio, client)
                                .pop()
                                .expect("the top-level document is under every point");
                            let page = doc == root;
                            (Some(doc), at, page)
                        }
                        None => continue,
                    };
                    let added = match v.owed.back_mut() {
                        Some((
                            waiting,
                            PersonAct::Wheel {
                                delta: sum,
                                modifiers: held,
                                ..
                            },
                        )) if *waiting == doc
                            && *held == modifiers
                            && (sum.0 + delta.0, sum.1 + delta.1) != (0.0, 0.0) =>
                        {
                            *sum = (sum.0 + delta.0, sum.1 + delta.1);
                            true
                        }
                        _ => false,
                    };
                    // One turned sideways or with a key held does something else (mouse_wheel_event_manager.c).
                    if page {
                        let plain = delta.0 == 0.0 && modifier_bits(&modifiers) == 0;
                        let down = if plain { delta.1 * v.ratio } else { 0.0 };
                        let over = (over.0 * v.ratio, over.1 * v.ratio);
                        v.scrolled.turn(over, down, added);
                        if v.scrolled.to().is_some() || v.slid.is_some() {
                            v.show_page();
                        }
                    }
                    if added {
                        continue;
                    }
                    v.owed.push_back((
                        doc,
                        PersonAct::Wheel {
                            client,
                            screen,
                            delta,
                            modifiers,
                        },
                    ));
                }
                // A reading joins the environment every later instance adopts, so the person's next instance
                // shows it from the start; the root is handed it in its place among the person's acts.
                PersonAct::Resize { call, ref reading } => {
                    assert_eq!(
                        call,
                        v.display_call + 1,
                        "the window states its display readings in order"
                    );
                    v.display_call = call;
                    self.environment.push_str(reading);
                    if let Some(a) = &mut v.arriving {
                        a.resizes.push(PersonAct::Resize {
                            call,
                            reading: reading.clone(),
                        });
                    }
                    v.owed.push_back((None, act));
                }
                // Chromium binds F12 to the developer tools' toggle, which the browser handles before the page or
                // the omnibox (chrome/browser/ui/accelerator_table.cc's kDevToolsAcceleratorMap, 159.0.8154.112);
                // the solver panel stands where the developer tools dock.
                PersonAct::Key(ref k) if k.key == "F12" => {
                    if k.pressed {
                        v.toggle_panel(self.store.feed(), &self.zone, &self.speakers)
                    }
                }
                // While the omnibox is edited its edit takes the presses, and the releases reach nothing.
                PersonAct::Key(ref k) if v.shown.editing.is_some() => {
                    if k.pressed {
                        typed = v.edit(k).or(typed)
                    }
                }
                // So does a field of the solver panel's Send form.
                PersonAct::Key(ref k) if v.panel.open && v.panel.typing() => {
                    if k.pressed {
                        v.panel.key(k);
                        v.panel.show(self.store.feed(), &self.zone, &self.speakers);
                    }
                }
                // And the panel the person clicked in last, as the developer tools take a page's keys.
                PersonAct::Key(ref k) if v.panel.open && v.panel.focused => {
                    if k.pressed && v.panel.navigate(k) {
                        v.panel.show(self.store.feed(), &self.zone, &self.speakers);
                    }
                }
                PersonAct::Key(_) => v.owed.push_back((None, act)),
                PersonAct::PanelWheel(delta) => v.panel.wheel += delta,
                PersonAct::Menu { number, chosen } => choices.push((number, chosen)),
                PersonAct::PanelArea { width, height } => {
                    let slots = v.panel.link.slots;
                    let room = Room::of(width, height);
                    // Named residual. Not covered: a window moved to a taller monitor than the one it opened on. Next
                    // diff seats the panel's document again with the slots that one holds. Absence shows as empty space
                    // under the panel's last row there.
                    v.panel.link.room = Room {
                        slots: room.slots.min(slots),
                        ..room
                    };
                    v.panel.show(self.store.feed(), &self.zone, &self.speakers);
                }
                PersonAct::PanelWidth(width) => v.panel.link.width.write(width),
            }
        }
        for (number, chosen) in choices {
            self.menu_answered(number, chosen);
        }
        let v = self.view.as_mut().expect("tested above");
        let intents: Vec<(Intent, Modifiers)> =
            v.intents.try_iter().map(|(i, m, ())| (i, m)).collect();
        if v.panel.turn_wheel() {
            v.panel.show(self.store.feed(), &self.zone, &self.speakers);
        }
        for (intent, modifiers) in intents {
            self.chrome_intent(intent, modifiers);
            self.view.as_mut().expect("tested above").panel.focused = false;
        }
        let v = self.view.as_mut().expect("tested above");
        let panel: Vec<_> = v.panel.link.intents.try_iter().collect();
        let feed = self.store.feed();
        for (intent, _, seen) in panel {
            v.panel.focused = intent != PanelIntent::Close;
            let acted = match intent {
                PanelIntent::Close if v.panel.open => {
                    v.toggle_panel(feed, &self.zone, &self.speakers);
                    Ok(())
                }
                PanelIntent::Close => Err("the panel is closed".to_owned()),
                _ => v
                    .panel
                    .act(intent, &seen)
                    .map(|()| v.panel.show(feed, &self.zone, &self.speakers)),
            };
            match acted {
                Ok(()) => {}
                Err(why) => eprintln!(
                    "[host] @PANELREFUSED {}",
                    serde_json::json!({"intent": format!("{intent:?}"), "why": why})
                ),
            }
        }
        v.panel.api.open_form(&self.store);
        let split = v.panel.api.take_split();
        if v.panel.api.take_send() {
            v.panel.ask_send(&mut self.zone, &self.speakers);
            v.panel.show(feed, &self.zone, &self.speakers);
        }
        if v.panel.api.take_follow() {
            v.panel.ask_next(&mut self.zone);
            v.panel.show(feed, &self.zone, &self.speakers);
        }
        let opened = v.panel.findings.take_opened(feed);
        if v.panel.findings.copied(feed, &self.speakers) | v.panel.api.copied(feed, &self.speakers)
        {
            v.panel.show(feed, &self.zone, &self.speakers);
        }
        if let Some(g) = v.panel.egress.take_asked() {
            v.panel.ask_grant(&self.zone, g);
        }
        let answers: Vec<Answer> = v.panel.link.answers.try_iter().collect();
        let mut prompted = Vec::new();
        for a in answers {
            if v.prompts.front().is_some_and(|p| p.ask == a.ask) {
                prompted.push(a.confirmed);
            } else if v.panel.answered_send(&mut self.zone, a) {
                v.panel.show(feed, &self.zone, &self.speakers);
            } else if v.panel.answered(&mut self.zone, a) {
                self.claims.retain(|_, refused| !*refused);
                v.panel.show(feed, &self.zone, &self.speakers);
            }
        }
        // The person's split of a guess regroups the store's rows, which the fold below brings to the list.
        if let Some((endpoint, part, split)) = split {
            self.store.split(&endpoint, part, split);
        }
        let feed = self.store.feed();
        // The record store's novelty since the last turn, which the panel and its toggle's counts show live.
        let refused = v.panel.egress.fold(feed);
        let gaps = v.panel.gaps.fold(feed);
        let folded = v.panel.findings.fold(feed);
        let findings = v.panel.findings.solver_works(solver.works(), feed) || folded;
        let page = v.history.current_url();
        let moved = page.is_some_and(|url| v.panel.api.on_page(url));
        let api = v.panel.api.fold(feed) || moved;
        let stood = (v.panel.solver, v.panel.behind);
        (v.panel.solver, v.panel.behind) = (solver, behind);
        let turned = stood != (solver, behind);
        if api || refused || gaps || findings || turned {
            let findings = v.panel.findings.count(Section::Proven).0;
            let requests = v.panel.api.count(Section::Requests).0;
            let found = requests + v.panel.api.count(Section::EntryPoints).0;
            let state = (solver, found, findings);
            if state != (v.shown.solver, v.shown.found, v.shown.findings) {
                (v.shown.solver, v.shown.found, v.shown.findings) = state;
                v.show_state();
            }
            v.panel.show(feed, &self.zone, &self.speakers);
        }
        for send in std::mem::take(&mut v.panel.sends) {
            let id = match send.request {
                Leaving::First(mut r, site) => {
                    r.not_before = Instant::now();
                    self.zone.begin(&mut self.net, *r, Some(site))
                }
                Leaving::Next(p) => self.zone.resume(&mut self.net, *p),
            };
            self.waiting.insert(id, Then::PersonSend(send.n));
        }
        for confirmed in prompted {
            self.prompt_answered(confirmed);
        }
        // An opened proof is a load, since its payload runs as its page's own code does; an address the person enters is
        // one unless it is a fragment of the document's.
        if let Some((address, marker)) = opened {
            let v = self.view.as_mut().expect("tested above");
            let id = v.history.navigate(&address);
            v.proof = Some(OpenedProof {
                id,
                marker,
                seated: false,
            });
            self.navigate_person(&address, CacheMode::Default, id);
        } else if let Some(address) = typed {
            self.enter_address(address);
        }
        // In the person's order: an act waits while its instance's step is out, and those after it wait too.
        let root = self.root_document();
        let group = self
            .view
            .as_ref()
            .and_then(|v| v.root)
            .and_then(|r| self.reg.group(r));
        while let Some((doc, act)) = self.view.as_mut().and_then(|v| v.owed.pop_front()) {
            let (Some(doc), Some(group)) = (doc.clone().or_else(|| root.clone()), group) else {
                // No document is seated yet: the act waits for the root's.
                let v = self.view.as_mut().expect("an act was owed to it");
                v.owed.push_front((doc, act));
                return;
            };
            // An act on a document no instance of the page's group holds any more, or on a crashed one, reaches
            // nothing.
            let Some(at) = self.reg.holder_in(group, &doc) else {
                continue;
            };
            let i = self.index_of(at);
            assert!(
                self.instances[i].observed,
                "the zone routed the person's act to {doc}, which a solving instance holds"
            );
            // Nor does one on a world that ended or is being written down.
            if self.instances[i].state.ended() || self.instances[i].writing {
                continue;
            }
            debug_assert!(
                !self.instances[i].left,
                "the zone routed the person's act {act:?} to {doc}, whose instance the person left"
            );
            if out.values().any(|&k| k == i) {
                let v = self.view.as_mut().expect("an act was owed to it");
                v.owed.push_front((Some(doc), act));
                return;
            }
            // A move or a wheel is handed only once its instance took the one before it, and a move once a frame, so
            // neither a fast mouse nor a busy page grows a queue; an act that follows it lets it go at once, since the
            // page sees both.
            let gathered = match &act {
                PersonAct::Pointer(p) if p.kind == PointerKind::Move => Some(true),
                PersonAct::Wheel { .. } => Some(false),
                _ => None,
            };
            if let Some(moves) = gathered
                && self.view.as_ref().is_some_and(|v| v.owed.is_empty())
            {
                let waits = self.named(i, |s| s.instances[i].process.qjs_person_gathered_waiting());
                let v = self.view.as_mut().expect("tested above");
                let early = moves && v.mouse.next_move.is_some_and(|t| t > Instant::now());
                match waits {
                    Ok(waits) if waits || early => {
                        v.mouse.held = true;
                        v.owed.push_front((Some(doc), act));
                        return;
                    }
                    Ok(_) => {}
                    Err(f) => {
                        self.fail_instance(i, f);
                        continue;
                    }
                }
            }
            let handed = self.named(i, |s| {
                match act {
                    PersonAct::Pointer(p) => {
                        let v = s.view.as_mut().expect("tested above");
                        v.mouse.acts += 1;
                        let number = v.mouse.acts;
                        let (kind, activates) = match p.kind {
                            PointerKind::Move => ("move", false),
                            PointerKind::Press => ("press", true),
                            PointerKind::Release => ("release", false),
                            PointerKind::Leave => ("pointer-leave", false),
                        };
                        if p.kind == PointerKind::Move {
                            v.mouse.next_move = Some(Instant::now() + MOVE_EVERY);
                        }
                        if activates {
                            v.presses.entry(doc.clone()).or_default().events +=
                                ACTIVATION_EVENTS_PER_PRESS;
                        }
                        let act = p.person(number);
                        s.instances[i].process.qjs_person_pointer(&doc, act)?;
                        let detail = serde_json::json!({"clientX": act.client.0, "clientY": act.client.1,
                            "screenX": act.screen.0, "screenY": act.screen.1, "movementX": act.movement.0,
                            "movementY": act.movement.1, "button": act.button, "buttons": act.buttons,
                            "modifiers": act.modifiers, "clicks": act.clicks, "act": number});
                        s.handed_act(i, kind, Some(doc.clone()), detail, number);
                    }
                    PersonAct::Wheel {
                        client,
                        screen,
                        delta,
                        modifiers,
                    } => {
                        let modifiers = modifier_bits(&modifiers);
                        s.instances[i].process.qjs_person_wheel(
                            &doc,
                            PersonWheel {
                                client,
                                screen,
                                delta,
                                modifiers,
                            },
                        )?;
                        let detail = serde_json::json!({"clientX": client.0, "clientY": client.1,
                            "screenX": screen.0, "screenY": screen.1, "deltaX": delta.0, "deltaY": delta.1,
                            "modifiers": modifiers});
                        s.handed_person(i, "wheel", Some(doc.clone()), detail);
                        let v = s.view.as_mut().expect("tested above");
                        if v.page.as_ref() == Some(&doc) {
                            v.scrolled.hand();
                        }
                    }
                    PersonAct::Resize { call, reading } => {
                        let v = s.view.as_mut().expect("tested above");
                        // A reading the root's instance adopted before it started is no act of its own.
                        if call > v.root_call {
                            debug_assert_eq!(
                                call,
                                v.root_call + 1,
                                "the root is handed each reading after the one it shows"
                            );
                            v.root_call = call;
                            s.instances[i]
                                .process
                                .qjs_person_resize(reading.as_bytes())?;
                            let detail = serde_json::json!({"displayCall": call});
                            s.handed_person(i, "resize", None, detail);
                            // The person's world states the act only once it performs it, so the reading
                            // reaches the solving instance first.
                            if let Some(key) = s.replay_of(i) {
                                let trunk = s.counterpart(i, key, &doc).ok();
                                let r = s.replays.get_mut(&key).expect("replay_of found it");
                                let stated = r.display.next(call, &reading, r.solving.is_some());
                                if let (Some(to), Some(lines)) = (trunk, stated) {
                                    s.deliver(to, Delivery::PersonDisplay(lines));
                                }
                            }
                        }
                    }
                    PersonAct::Key(k) => {
                        let k = person_key(&k);
                        s.instances[i].process.qjs_person_key(&k)?;
                        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
                        let detail = serde_json::json!({"pressed": k.pressed, "repeat": k.repeat,
                            "key": text(&k.key), "code": text(&k.code), "text": text(&k.text),
                            "location": k.location, "keyCode": k.key_code, "modifiers": k.modifiers});
                        s.handed_person(i, "key", None, detail);
                    }
                    PersonAct::PanelWheel(_)
                    | PersonAct::PanelArea { .. }
                    | PersonAct::PanelWidth(_)
                    | PersonAct::Menu { .. } => {
                        unreachable!("an act on the panel or the menu is owed to no document")
                    }
                }
                Ok(())
            });
            if let Err(f) = handed {
                self.fail_instance(i, f);
                continue;
            }
            let x = &mut self.instances[i];
            if x.state == State::Stalled {
                x.state = State::Running;
            }
        }
    }

    /// The name of the document the person's top-level traversable shows, once one is seated.
    fn root_document(&self) -> Option<String> {
        self.view.as_ref()?.page.clone()
    }

    /// The intent of the chrome's element the person clicked, validated against the state the zone showed: an
    /// intent the shown state disables is refused, as a disabled control does nothing. Back and forward traverse
    /// the session history by a delta of one (HTML §7.4.3 Reloading and traversing, from the browser UI).
    fn chrome_intent(&mut self, intent: Intent, modifiers: Modifiers) {
        let v = self
            .view
            .as_mut()
            .expect("the chrome's intents reach a session a window shows");
        let refused = |why: &str| {
            eprintln!(
                "[host] @CHROMEREFUSED {}",
                serde_json::json!({"intent": format!("{intent:?}"), "why": why})
            );
        };
        match intent {
            Intent::Back if !v.shown.can_back => refused("the session history has no entry before"),
            Intent::Forward if !v.shown.can_forward => {
                refused("the session history has no entry after")
            }
            Intent::Back | Intent::Forward => {
                let delta = if intent == Intent::Back { -1 } else { 1 };
                match v.history.traverse_by_delta(delta).expect(
                    "the zone enables a history button only over an entry its history holds",
                ) {
                    Traversal::CrossDocument(id, url) => {
                        self.navigate_person(&url, CacheMode::Default, id)
                    }
                    Traversal::SameDocument(delta) => self.traverse_person(delta),
                }
            }
            Intent::Address => {
                // The first click selects the address, and the next puts the caret in it, as Chrome's do.
                match &mut v.shown.editing {
                    Some(e) if e.all => e.all = false,
                    Some(_) => return,
                    None => v.shown.editing = Some(TextEdit::of_all(&v.shown.address)),
                }
                v.show_state();
            }
            Intent::Panel => v.toggle_panel(self.store.feed(), &self.zone, &self.speakers),
            Intent::Reload if v.shown.loading => refused("the traversable is loading"),
            Intent::Stop if !v.shown.loading => refused("nothing is loading"),
            Intent::Stop => self.stop_loading(),
            // Chromium's reload button reloads bypassing the cache when Shift or Control is held
            // (chrome/browser/ui/views/toolbar/reload_button.cc, 159.0.8154.112), and validates otherwise.
            Intent::Reload => {
                let a = v.shown.address.clone();
                let id = v.history.reload();
                let mode = if modifiers.shift || modifiers.control {
                    CacheMode::Reload
                } else {
                    CacheMode::NoCache
                };
                self.navigate_person(&a, mode, id);
            }
        }
    }

    /// The person's stop button: their navigation away from the page is aborted and the page is theirs again, and a page
    /// that loads still stops loading, as Chromium's FrameTreeNode::StopLoading has it.
    fn stop_loading(&mut self) {
        let v = self
            .view
            .as_mut()
            .expect("the person stops a page a window shows");
        let mut aborted = None;
        match &mut v.check {
            Some(c) if !c.begun => {
                c.stopped = true;
                aborted = Some(c.address.clone());
            }
            _ if v.root.is_none() => aborted = Some(v.shown.address.clone()),
            _ => {}
        }
        if let Some(address) = aborted {
            eprintln!(
                "[host] @NAVIGATIONABORTED {}",
                serde_json::json!({"url": address, "why": "stopped"})
            );
            v.history.stop();
            if v.proof.take_if(|p| !p.seated).is_some() {
                v.panel.findings.proof_is(ProofRun::NoPage);
                v.panel.show(self.store.feed(), &self.zone, &self.speakers);
            }
        }
        if let Some(l) = v.leaving.take() {
            v.root = Some(l.at);
            v.page = l.page;
        }
        let loads = std::mem::take(&mut v.page_loads) | v.navigates.take().is_some();
        v.resumes();
        let Some(at) = v.root else { return };
        let gone = self.instances[self.index_of(at)].state == State::Gone;
        if gone {
            self.view.as_mut().expect("tested above").crashed();
        } else if loads {
            self.deliver(at, Delivery::PersonCommand("Stop"));
        }
    }

    /// Instance `i`'s world was right-clicked at `place`: the window's menu opened there, where such an act of the
    /// person's is the one it performs, else refused.
    fn open_menu(&mut self, i: usize, place: Place) {
        let me = &mut self.instances[i];
        if !std::mem::take(&mut me.clipboard.menu) {
            eprintln!(
                "[host] @MENUREFUSED {}",
                serde_json::json!({"instance": me.id.0, "person": me.observed})
            );
            return;
        }
        let at = me.id;
        let v = self
            .view
            .as_mut()
            .expect("an act of the person's is performed under a window");
        v.menus += 1;
        v.shown.menu = Some(Menu {
            number: v.menus,
            rows: place.rows(v.shown.can_back, v.shown.can_forward),
        });
        v.menu_at = Some((at, place.link));
        v.show_state();
    }

    /// Instance `i` stated the cursor over a document it holds. One the pointer has left since says nothing of it.
    fn page_cursor(&mut self, i: usize, record: &str) -> Result<(), EngineFailure> {
        let me = &self.instances[i];
        let Some(v) = self.view.as_mut().filter(|_| me.observed) else {
            return Err(EngineFailure(
                "a cursor was stated by an instance no window shows".to_owned(),
            ));
        };
        let Some((path, cursor)) = page_cursor::parse(record, v.ratio) else {
            return Err(EngineFailure(format!(
                "a cursor notice is not one cursor: {:?}",
                record.chars().take(200).collect::<String>()
            )));
        };
        let document = format!("{}{path}", pay::PERSON_ROOT_NAME);
        let group = self
            .reg
            .group(me.id)
            .expect("a seated instance is in a group");
        refuse_unless(
            self.reg.holder_in(group, &document) == Some(me.id),
            format!("a cursor was stated over {document}, which another instance holds"),
        )?;
        if v.mouse.over.contains(&document) || v.mouse.grab.as_ref() == Some(&document) {
            v.cursors.insert(document, cursor);
            v.dress();
        }
        Ok(())
    }

    /// The person chose `chosen` of the menu `number`, or closed it; one the zone has replaced since asks nothing.
    fn menu_answered(&mut self, number: u32, chosen: Option<Item>) {
        let v = self.view.as_mut().expect("a menu is a window's");
        let Some(menu) = v.shown.menu.take_if(|m| m.number == number) else {
            return;
        };
        let (at, link) = v.menu_at.take().expect("an open menu is over a place");
        v.show_state();
        let Some(item) = chosen else { return };
        assert!(
            menu.rows.iter().any(|r| r.item == item && r.enabled),
            "the window chose {item:?}, which its menu does not offer"
        );
        match item {
            Item::Back => self.chrome_intent(Intent::Back, Modifiers::default()),
            Item::Forward => self.chrome_intent(Intent::Forward, Modifiers::default()),
            Item::Reload => self.chrome_intent(Intent::Reload, Modifiers::default()),
            Item::CopyLink => {
                let link = link.expect("a menu offers a link's address over a link");
                if let Err(why) = clipboard::write_text(Selection::Clipboard, &link) {
                    eprintln!(
                        "[host] @CLIPBOARDREFUSED {}",
                        serde_json::json!({"of": "link", "why": why})
                    );
                }
            }
            // The page may have gone since, and an instance that ended or was left takes nothing.
            Item::Command(c) => {
                if !self.instances[self.index_of(at)].left {
                    self.deliver(at, Delivery::PersonCommand(c));
                }
            }
        }
    }

    /// The person entered `address`: a fragment of the presented document's address is its instance's to navigate to
    /// (HTML §7.4.2.2 navigate step 16), and any other is loaded.
    fn enter_address(&mut self, address: String) {
        let v = self
            .view
            .as_mut()
            .expect("the person enters an address in a window");
        let root = v
            .root
            .filter(|_| !v.shown.crashed && v.check.as_ref().is_none_or(|c| c.stopped))
            .filter(|_| v.history.is_fragment(&address));
        if let Some(at) = root.filter(|r| !self.instances[self.index_of(*r)].state.ended()) {
            let v = self.view.as_mut().expect("tested above");
            v.shown.editing = None;
            v.shown.address.clone_from(&address);
            v.show_state();
            v.entered = Some(address.clone());
            self.deliver(at, Delivery::PersonFragment(address));
            return;
        }
        let v = self.view.as_mut().expect("tested above");
        let id = v.history.navigate(&address);
        self.navigate_person(&address, CacheMode::Default, id);
    }

    /// Instance `i` states that the address the person entered is no fragment of its document's entry any more: it is
    /// loaded.
    fn restart_navigation(&mut self, i: usize) -> Result<(), EngineFailure> {
        let at = self.instances[i].id;
        let v = self.view.as_mut().filter(|v| v.root == Some(at));
        let Some(address) = v.and_then(|v| v.entered.take()) else {
            return Err(EngineFailure(
                "a navigation.restart for no address the zone handed this instance".to_owned(),
            ));
        };
        let handed = &mut self.instances[i].handed;
        if let Some(k) = handed.iter().rposition(|h| h.kind == "fragment") {
            handed.remove(k);
        }
        eprintln!(
            "[host] @NAVIGATIONRESTART {}",
            serde_json::json!({"instance": at.0, "url": address})
        );
        let v = self.view.as_mut().expect("tested above");
        let id = v.history.navigate(&address);
        self.navigate_person(&address, CacheMode::Default, id);
        Ok(())
    }

    /// Instance `i` states that the proof the person opened in it ran.
    fn proof_ran(&mut self, i: usize) -> Result<(), EngineFailure> {
        let at = self.instances[i].id;
        let v = self.view.as_mut().filter(|v| v.root == Some(at));
        let Some(v) = v.filter(|v| v.proof.as_ref().is_some_and(|p| p.seated)) else {
            return Err(EngineFailure(
                "a proof.ran from an instance the zone handed no proof".to_owned(),
            ));
        };
        v.panel.findings.proof_is(ProofRun::Ran);
        v.panel.show(self.store.feed(), &self.zone, &self.speakers);
        Ok(())
    }

    /// The person's navigation of their top-level traversable to `address`, which they typed, reloaded (under a
    /// reload's `cache_mode`) or traversed to, as its session history began it (`id`): its document is seated in
    /// a new instance once the load ends, as the seed's is. The document the person leaves stays presented as
    /// `leaving` until then, and is unloaded when the new one is seated (person_left).
    /// A presented document's instance is first handed HTML §7.4.2.2 navigate's check if unloading is canceled
    /// (UnloadCheck); a navigation begun while that check runs and before its fetch began replaces the one it waits
    /// for.
    fn navigate_person(&mut self, address: &str, cache_mode: CacheMode, id: NavigationId) {
        let v = self
            .view
            .as_ref()
            .expect("the person navigates a traversable a window shows");
        let live = v
            .root
            .filter(|r| !v.shown.crashed && !self.instances[self.index_of(*r)].state.ended());
        let v = self.view.as_mut().expect("tested above");
        match (&mut v.check, live) {
            (Some(c), _) if !c.begun => {
                c.stopped = false;
                c.address = address.to_owned();
                c.cache_mode = cache_mode;
                c.id = id;
                v.state(address, true);
            }
            (None, Some(at)) => {
                v.check = Some(UnloadCheck {
                    at,
                    address: address.to_owned(),
                    cache_mode,
                    id,
                    asked: None,
                    answered: false,
                    begun: false,
                    stopped: false,
                    prompted: false,
                    held: Vec::new(),
                });
                v.state(address, true);
                self.deliver(at, Delivery::PersonNavigate);
            }
            _ => self.begin_person_navigation(address, cache_mode, id),
        }
    }

    /// The person's navigation's fetch begun: the presented document stays shown as `leaving` until the
    /// navigation's document is seated.
    fn begin_person_navigation(&mut self, address: &str, cache_mode: CacheMode, id: NavigationId) {
        let v = self
            .view
            .as_mut()
            .expect("the person navigates a traversable a window shows");
        if let Some(at) = v.root.take() {
            let page = v.page.take();
            v.leaving = Some(LeftPage { at, page });
        }
        v.owed.clear();
        v.scrolled.drop_waiting();
        v.navigates = None;
        v.sources.clear();
        v.history.document_left();
        self.discard_arriving();
        self.navigate(address, cache_mode, Some(id));
    }

    /// The person's navigation's check written into instance `i`: the timeout's clock starts, and a thread wakes
    /// the session's loop once it ran out.
    fn unload_check_asked(&mut self, i: usize) {
        let v = self
            .view
            .as_mut()
            .expect("a navigation's check is written under a window");
        let c = v
            .check
            .as_mut()
            .expect("a navigation's check is written while the navigation waits on it");
        debug_assert!(
            c.at == self.instances[i].id && c.asked.is_none(),
            "a navigation's check was written into instance {} twice, or into one it was not handed to",
            self.instances[i].id.0
        );
        c.asked = Some(Instant::now());
        let waker = self.pump.waker();
        std::thread::spawn(move || {
            std::thread::sleep(UNLOAD_TIMEOUT);
            waker.wake();
        });
        self.handed_person(i, "navigate", None, serde_json::json!({}));
    }

    /// Instance `i` stated that the person's navigation's check ended (`unload.checked`): one it was never
    /// handed, or one it already answered, is refused. A check `canceled` before the fetch began aborts the
    /// navigation (HTML §7.4.2.2 navigate: "If unloadPromptCanceled is not "continue" ... Abort these steps"), and
    /// the omnibox shows the current address, loading no more, as Chrome's does; after the fetch began, Chrome
    /// 155 commits whatever the person answered (ui17's reading), so the status is not read.
    fn unload_checked(&mut self, i: usize, canceled: bool) -> Result<(), EngineFailure> {
        let at = self.instances[i].id;
        let v = self.view.as_mut();
        let Some(v) = v.filter(|v| {
            v.check
                .as_ref()
                .is_some_and(|c| c.at == at && c.asked.is_some() && !c.answered)
        }) else {
            return Err(EngineFailure(
                "an unload.checked for no check the zone handed this instance".to_owned(),
            ));
        };
        let c = v.check.as_mut().expect("tested above");
        c.answered = true;
        if canceled && !c.begun {
            v.check = None;
            v.history.stop();
            v.resumes();
            eprintln!(
                "[host] @NAVIGATIONABORTED {}",
                serde_json::json!({"why": "canceled-by-beforeunload"})
            );
        }
        Ok(())
    }

    /// HTML §7.4.2.4's unload prompt, asked by instance `i`'s paused task as rendezvous `req`: shown on the zone's
    /// surface once the prompts before it are answered, the person's Leave or Cancel its answer
    /// (`prompt_answered`). One shown while the person's navigation has not begun its fetch stops the check's
    /// timeout. After the person's stop no person answers, so it is answered unconfirmed at once ("If the user did
    /// not confirm the page navigation"). Answers whether it was answered now.
    fn unload_prompt(&mut self, i: usize, req: u32) -> Result<bool, EngineFailure> {
        let at = self.instances[i].id;
        let replays = self.reg.group(at).is_some_and(|g| self.replays_person(g));
        if !self.instances[i].observed && (replays || self.trunk_prompts.contains_key(&at)) {
            return self.trunk_prompt(i, req);
        }
        refuse_unless(
            self.instances[i].observed && self.view.is_some(),
            "an unload.prompt from an instance outside the person's world".to_owned(),
        )?;
        if self.stopping() {
            self.handed_person(
                i,
                "unload-prompt",
                None,
                serde_json::json!({"confirmed": false}),
            );
            Owed::HostAnswer {
                req,
                answer: "false".to_owned(),
            }
            .write(&mut self.instances[i].process)?;
            return Ok(true);
        }
        self.owed_reqs.insert((at, req));
        let v = self.view.as_mut().expect("tested above");
        if let Some(c) = &mut v.check
            && !c.begun
        {
            c.prompted = true;
        }
        v.panel.asks += 1;
        v.prompts.push_back(Prompt {
            at,
            req,
            ask: v.panel.asks,
        });
        if v.prompts.len() == 1 {
            v.show_prompt();
        }
        self.quit_prompt(at);
        Ok(false)
    }

    /// The unload prompt solving instance `i`'s trunk, the path re-executing the person's world, asked as rendezvous
    /// `req`: the person's answer, which the person's world states as its act and the zone relays to the instance
    /// holding the document's counterpart (relay_person_act), answers it, now when it was relayed before the ask.
    /// Answers whether it was answered now.
    fn trunk_prompt(&mut self, i: usize, req: u32) -> Result<bool, EngineFailure> {
        let at = self.instances[i].id;
        let q = self.trunk_prompts.entry(at).or_default();
        let owed = match q.answered.pop_front() {
            Some(confirmed) => Owed::HostAnswer {
                req,
                answer: confirmed.to_string(),
            },
            None if q.ended => Owed::HostDecline {
                req,
                reason: "the person's world ended with the prompt unanswered".to_owned(),
            },
            None => {
                q.asked.push_back(req);
                self.owed_reqs.insert((at, req));
                return Ok(false);
            }
        };
        owed.write(&mut self.instances[i].process)?;
        Ok(true)
    }

    /// The person's act `record` relayed to solving instance `to`, and an unload prompt's answer after it: the oldest
    /// prompt `to` asked takes it, or it waits for `to`'s next ask.
    fn deliver_person_act(&mut self, to: InstanceId, record: String) {
        let confirmed = record.starts_with("unload-prompt\t").then(|| {
            let detail = record
                .split('\t')
                .nth(3)
                .expect("an attested act is six fields");
            serde_json::from_str::<serde_json::Value>(detail).expect("the zone composed the detail")
                ["confirmed"]
                == serde_json::Value::Bool(true)
        });
        self.deliver(to, Delivery::PersonAct(record));
        let Some(confirmed) = confirmed else {
            return;
        };
        let q = self.trunk_prompts.entry(to).or_default();
        let Some(req) = q.asked.pop_front() else {
            q.answered.push_back(confirmed);
            return;
        };
        self.deliver(
            to,
            Delivery::Owed {
                owed: Owed::HostAnswer {
                    req,
                    answer: confirmed.to_string(),
                },
                clears: Clears::Req(req),
            },
        );
    }

    /// The person answered the prompt shown: written into its instance before its next step, and the next prompt
    /// shown.
    fn prompt_answered(&mut self, confirmed: bool) {
        let v = self
            .view
            .as_mut()
            .expect("a prompt is answered under a window");
        let p = v
            .prompts
            .pop_front()
            .expect("an answer matched the prompt shown");
        v.show_prompt();
        eprintln!(
            "[host] @UNLOADPROMPT {}",
            serde_json::json!({"instance": p.at.0, "confirmed": confirmed})
        );
        self.quit_prompt(p.at);
        let i = self.index_of(p.at);
        self.handed_person(
            i,
            "unload-prompt",
            None,
            serde_json::json!({"confirmed": confirmed}),
        );
        self.deliver(
            p.at,
            Delivery::Owed {
                owed: Owed::HostAnswer {
                    req: p.req,
                    answer: confirmed.to_string(),
                },
                clears: Clears::Req(p.req),
            },
        );
    }

    /// Instance `at` ended: its prompts are owed to no task.
    fn prompts_ended(&mut self, at: InstanceId) {
        if let Some(v) = &mut self.view
            && v.prompts.iter().any(|p| p.at == at)
        {
            let shown = v.prompts.front().map(|p| p.ask);
            v.prompts.retain(|p| p.at != at);
            if v.prompts.front().map(|p| p.ask) != shown {
                v.show_prompt();
            }
        }
    }

    /// The person's navigation moved on by its check: its fetch begun once the check answered or the timeout ran
    /// out, and, once the check answered, each navigation fetch that ended meanwhile seated in order.
    fn unload_check_progress(&mut self) -> Result<(), EngineFailure> {
        let Some(c) = self.view.as_mut().and_then(|v| v.check.as_mut()) else {
            return Ok(());
        };
        if c.stopped {
            if c.answered {
                self.view.as_mut().expect("tested above").check = None;
            }
            return Ok(());
        }
        let timed_out = !c.prompted && c.asked.is_some_and(|t| t.elapsed() >= UNLOAD_TIMEOUT);
        if !c.begun && (c.answered || timed_out) {
            c.begun = true;
            let (address, cache_mode, id) = (c.address.clone(), c.cache_mode, c.id);
            if !c.answered {
                eprintln!(
                    "[host] @UNLOADCHECKTIMEOUT {}",
                    serde_json::json!({"url": address})
                );
            }
            self.begin_person_navigation(&address, cache_mode, id);
        }
        let v = self.view.as_mut().expect("tested above");
        if v.check.as_ref().is_some_and(|c| c.answered && c.begun) {
            let c = v.check.take().expect("tested above");
            for (seed, navigation, outcome) in c.held {
                self.seat_seed(&seed, navigation, outcome)?;
            }
        }
        Ok(())
    }

    /// The person's traversal by `delta` to an entry the presented document's instance holds, handed to it as the
    /// person's act (§7.4.3 from the browser UI); the history moves when the instance states the step applied.
    fn traverse_person(&mut self, delta: i32) {
        let v = self
            .view
            .as_ref()
            .expect("the person traverses a traversable a window shows");
        let root = v
            .root
            .expect("the history holds entries only of a presented document");
        if !self.instances[self.index_of(root)].writing {
            self.deliver(root, Delivery::PersonTraverse(delta));
        }
    }

    /// Instance `i` states what the traversable's current entry keeps: the document's that stands at it, whether the
    /// person is leaving it or not.
    fn history_entry(&mut self, i: usize, kept: String) -> Result<(), EngineFailure> {
        let at = self.instances[i].id;
        refuse_unless(
            self.instances[i].observed,
            "a history.entry from an instance no window presents".to_owned(),
        )?;
        let v = self
            .view
            .as_mut()
            .expect("an observed instance runs under a window");
        if v.root == Some(at) || v.leaving.as_ref().is_some_and(|l| l.at == at) {
            v.history.stated(kept);
        }
        Ok(())
    }

    /// A history step instance `i` states its document applied: the presented document's moves the session
    /// history and the omnibox's address, a step the zone's record refutes fails the instance, and one of a
    /// document the person navigated away from is dropped, since that document is no longer the traversable's.
    fn history_step(
        &mut self,
        i: usize,
        step: Applied,
        delta: i64,
        url: &str,
    ) -> Result<(), EngineFailure> {
        let at = self.instances[i].id;
        refuse_unless(
            self.instances[i].observed,
            "a history.step from an instance no window presents".to_owned(),
        )?;
        let v = self
            .view
            .as_mut()
            .expect("an observed instance runs under a window");
        if v.root != Some(at) {
            eprintln!(
                "[host] @HISTORYSTEPDROPPED {}",
                serde_json::json!({"url": url, "why": "the document is no longer the traversable's"})
            );
            return Ok(());
        }
        v.history
            .applied(step, delta, url)
            .map_err(|why| EngineFailure(format!("history.step: {why}")))?;
        v.shown.address = v
            .history
            .current_url()
            .expect("a step applied leaves a current entry")
            .to_owned();
        v.shown.can_back = v.history.can_go_back();
        v.shown.can_forward = v.history.can_go_forward();
        v.show_state();
        Ok(())
    }

    /// A navigation of the presented page's own, a link followed or a form sent, made `document` of its instance `i` the
    /// traversable's: the omnibox and the session history go on to it, and the window shows the last document's picture
    /// until this one has its own. Its URL is one the instance's origin can have, whatever the instance states.
    fn page_loaded(
        &mut self,
        i: usize,
        handling: Application,
        document: String,
        url: &str,
    ) -> Result<(), EngineFailure> {
        let at = self.instances[i].id;
        refuse_unless(
            self.instances[i].observed,
            "a history.load from an instance no window presents".to_owned(),
        )?;
        let parsed = Url::parse(url, None).expect("notice.rs judged the URL");
        let of_the_instance = self.reg.origin(at).map(serialized_origin)
            == Some(serialized_origin(&origin_of_url(&parsed)));
        refuse_unless(
            of_the_instance || parsed.scheme() == "about",
            format!("history.load states {url}, which is not of the instance's origin"),
        )?;
        let v = self
            .view
            .as_mut()
            .expect("an observed instance runs under a window");
        if v.root != Some(at) {
            eprintln!(
                "[host] @HISTORYLOADDROPPED {}",
                serde_json::json!({"url": url, "why": "the instance no longer holds the traversable's document"})
            );
            return Ok(());
        }
        v.history
            .loaded(
                handling,
                url,
                v.sources.remove(&document).unwrap_or_default(),
            )
            .map_err(|why| EngineFailure(format!("history.load: {why}")))?;
        eprintln!(
            "[host] @PAGE {}",
            serde_json::json!({"document": document, "handling": format!("{handling:?}"), "instance": at.0, "url": url})
        );
        v.shows(document, url);
        self.discard_arriving();
        Ok(())
    }

    /// A navigation of the presented page's own goes on to `document`, which the zone seated in another instance for it:
    /// that instance presents the page from now on, and the one left unloads its document as after the person's
    /// navigation. Which instance and address those are is the zone's record of the navigation; one it seated nothing
    /// for is refused, and one the page has gone on from since is dropped.
    fn page_left(
        &mut self,
        i: usize,
        handling: Application,
        document: &str,
    ) -> Result<(), EngineFailure> {
        let from = self.instances[i].id;
        let Some(v) = self.view.as_mut().filter(|v| v.root == Some(from)) else {
            eprintln!(
                "[host] @HISTORYLOADDROPPED {}",
                serde_json::json!({"document": document, "why": "the instance no longer holds the traversable's document"})
            );
            return Ok(());
        };
        let Some(a) = v
            .arriving
            .take_if(|a| a.from == from && a.document == document)
        else {
            return Err(EngineFailure(format!(
                "history.leave names {document}, which the zone seated for no navigation of the page"
            )));
        };
        v.history
            .loaded(
                handling,
                &a.url,
                v.sources.remove(&a.document).unwrap_or_default(),
            )
            .map_err(|why| EngineFailure(format!("history.leave: {why}")))?;
        eprintln!(
            "[host] @PAGE {}",
            serde_json::json!({"document": a.document, "handling": format!("{handling:?}"), "instance": a.at.0, "url": a.url})
        );
        v.root = Some(a.at);
        v.root_call = a.display_call;
        v.mouse.over.clear();
        v.mouse.grab = None;
        v.check = None;
        // What the person did to the document left is no act of the next one; the window's size is.
        v.owed.clear();
        v.scrolled.drop_waiting();
        v.owed.extend(a.resizes.into_iter().map(|r| (None, r)));
        v.shows(a.document, &a.url);
        if let Some(record) = v.history.seat_record() {
            self.deliver(a.at, Delivery::HistoryEntry(record));
        }
        if !self.person_left(from) {
            self.unload_ended(from);
        }
        Ok(())
    }

    /// The presented page traverses the history by `delta` to an entry its document did not make, or to none, which the
    /// zone's history says: the entry's document is loaded as for the person's Back.
    fn page_traverses(&mut self, i: usize, delta: i32) -> Result<(), EngineFailure> {
        let at = self.instances[i].id;
        refuse_unless(
            self.instances[i].observed,
            "a history.go from an instance no window presents".to_owned(),
        )?;
        let v = self
            .view
            .as_mut()
            .expect("an observed instance runs under a window");
        if v.root != Some(at) {
            return Ok(());
        }
        match v.history.traverse_by_delta(delta) {
            Some(Traversal::CrossDocument(id, url)) => {
                self.navigate_person(&url, CacheMode::Default, id);
                Ok(())
            }
            Some(Traversal::SameDocument(_)) => Err(EngineFailure(format!(
                "history.go by {delta} is to an entry the page's own document made"
            ))),
            None => Ok(()),
        }
    }

    /// Whether the window presents a person's world that has not ended: it rests on the person's next act, so
    /// the session waits for that or for the stop. A gone one is presented as the crashed tab, which waits for
    /// the person's reload or navigation. After the person's stop no act comes, so nothing is presented to wait on.
    fn presenting(&self) -> bool {
        !self.stopping()
            && self.view.as_ref().is_some_and(|v| {
                v.shown.crashed
                    || v.check.is_some()
                    || v.root.is_some_and(|r| {
                        let state = self.instances[self.index_of(r)].state;
                        !matches!(state, State::Done | State::Parked)
                    })
            })
    }

    /// Who asks for a navigation instance `at` stated at `clock` of its clock, and when real time reaches that moment.
    fn asker(&self, at: InstanceId, clock: u64) -> (Role, Instant) {
        (
            self.reg.role(at),
            self.instances[self.index_of(at)].asked_at(clock),
        )
    }

    /// Whether the person's world rests: none of its instances runs or waits for a timer and nothing is owed to one, so it asks
    /// nothing more until the person acts. A seed, provision or top-level load out may be the person's.
    fn person_rests(&self) -> bool {
        let observed = |at: &InstanceId| self.instances[self.index_of(*at)].observed;
        self.instances
            .iter()
            .all(|x| !x.observed || (x.state != State::Running && !x.waits_for_time()))
            && !self.waiting.values().any(|t| match t {
                Then::Seed { .. } | Then::Provision(_) | Then::TopLevel(_) => true,
                Then::Route { .. } | Then::PersonSend(_) => false,
                Then::Pay { at, .. } | Then::Rendezvous { at, .. } => observed(at),
            })
    }

    /// Whether a fetch that is out answers the seed, a load, an instance that has not finished, or a keepalive
    /// request: Fetch §2.4 Fetch groups terminates a record at its group's termination only when "keepalive is
    /// false", so a keepalive send stays owed after its instance ends, until the network process answers it. The
    /// person's stop is the browser's exit, which waits on no server: from then on nothing is owed but the writing of a
    /// keepalive request whose moment has come, for EXIT_SENDS at the most. An instance that waits for a reply is written down
    /// with its request unanswered, and a session that resumes it asks again.
    fn owes(&self) -> bool {
        if self.stopping() {
            return self
                .waiting
                .keys()
                .any(|&id| !self.zone.early(id) && !self.zone.written(&self.net, id));
        }
        !self.waiting_trunks.is_empty()
            || self.waiting.values().any(|t| match t {
                Then::Seed { .. }
                | Then::PersonSend(_)
                | Then::Provision(_)
                | Then::TopLevel(_)
                | Then::Route { .. } => true,
                Then::Pay { at, payment, .. } => {
                    payment.keepalive() || !self.instances[self.index_of(*at)].state.ended()
                }
                Then::Rendezvous { at, .. } => !self.instances[self.index_of(*at)].state.ended(),
            })
    }

    /// What each instance rests on, kept before the stop wakes it.
    fn note_rests(&mut self) {
        let mut asked = BTreeSet::new();
        for t in self.waiting.values() {
            if let Then::Pay { at, .. } | Then::Rendezvous { at, .. } = t {
                asked.insert(*at);
            }
        }
        for x in &mut self.instances {
            let rest = match x.state {
                State::Running => Rest::Work,
                State::Stalled if x.waits_for_time() => Rest::Time,
                State::Stalled if asked.contains(&x.id) => Rest::Reply,
                State::Stalled => Rest::Nothing,
                State::Done | State::Parked | State::Gone => continue,
            };
            x.rest.get_or_insert(rest);
        }
    }

    /// Every resting instance stepped again, to look anew at what it lists: a target it waited on was seated or
    /// finished, or the person asked to stop.
    fn wake_stalled(&mut self) {
        for x in &mut self.instances {
            if x.state == State::Stalled {
                x.state = State::Running;
            }
        }
    }

    /// Each fetch that ended handed to what it answers.
    fn settle(&mut self) -> Result<(), EngineFailure> {
        loop {
            let finished = self.zone.take_finished();
            if finished.is_empty() {
                return Ok(());
            }
            for (id, outcome) in finished {
                let then = self
                    .waiting
                    .remove(&id)
                    .expect("every fetch the session began waits in its table");
                match then {
                    Then::Pay { at, payment, key } => {
                        let owed = pay::paid(payment, outcome);
                        self.owe(at, owed, Clears::Line(key));
                    }
                    Then::Rendezvous { at, r } => {
                        if let Some(v) = &mut self.view
                            && v.navigates == Some(id)
                        {
                            v.page_navigates(None);
                            if let (Outcome::Response(a), Some(source)) =
                                (&outcome, r.document().and_then(|d| v.sources.get_mut(d)))
                            {
                                source.referrer.clone_from(&a.referrer);
                            }
                        }
                        let req = r.req();
                        let owed =
                            requests::answered(r, outcome, &mut self.reg, &mut self.held, at);
                        self.owe(at, owed, Clears::Req(req));
                    }
                    Then::Provision(p) => self.provisioned(*p, Load::of(outcome))?,
                    Then::TopLevel(t) => self.top_level_loaded(*t, Load::of(outcome))?,
                    Then::PersonSend(n) => {
                        if let Some(v) = &mut self.view {
                            // A form the person closed or changed meanwhile asks for no reply.
                            if let Some(form) = v.panel.api.form_mut()
                                && form.sent == Sent::Out(n)
                            {
                                form.sent = sent_outcome(&outcome);
                                if let Outcome::Redirect(p) = outcome {
                                    v.panel.stopped = Some(p);
                                }
                            }
                            v.panel.show(self.store.feed(), &self.zone, &self.speakers);
                        }
                    }
                    Then::Seed { seed, navigation } => {
                        // The document is seated once the left document's check answered.
                        match self.view.as_mut().and_then(|v| v.check.as_mut()) {
                            Some(c) if navigation.is_some() && !c.answered => {
                                c.held.push((seed, navigation, outcome))
                            }
                            _ => self.seat_seed(&seed, navigation, outcome)?,
                        }
                    }
                    Then::Route {
                        site: _,
                        name,
                        address,
                        record,
                        claim,
                        ask,
                        chain,
                    } => {
                        let out = chain.clone();
                        self.seat_route(&name, &address, record, claim, (ask, chain), outcome)?;
                        if let Some(p) = out
                            && !self.instances.iter().any(|x| x.chain.as_ref() == Some(&p))
                        {
                            self.store.chains.ended(&p);
                        }
                    }
                }
            }
        }
    }

    /// `owed` written into instance `at` before its next step; an instance that finished is owed nothing.
    fn owe(&mut self, at: InstanceId, owed: Owed, clears: Clears) {
        let t = self.index_of(at);
        if self.instances[t].state.ended() {
            self.clear(at, clears);
            return;
        }
        self.deliver(at, Delivery::Owed { owed, clears });
    }

    fn clear(&mut self, at: InstanceId, clears: Clears) {
        let was = match clears {
            Clears::Line(key) => self.owed_lines.remove(&(at, key)),
            Clears::Req(req) => self.owed_reqs.remove(&(at, req)),
        };
        debug_assert!(was, "an answer clears a line the instance was owed");
    }

    /// The seed's document seated twice, from the one reply: in the person's own instance, which runs the observed
    /// world and is what the window shows, and in a solving instance, which re-executes it (CLAUDE.md: "The world
    /// the person sees is served apart from solving, by its own instance"). HTML §7.4.2.2 Beginning navigation of
    /// a typed address (no initiator, user-activated), the reply seated at its response URL, each agent's cookie
    /// store holding the zone's document-visible view for that URL (main.c's qjs_receive_cookies). A top-level
    /// document a person names has the facts engine/top_level_facts.mjs states for one: nothing inherited, no
    /// parent, opener or container, the empty creation sandboxing flag set, no peer reference, and the arrival
    /// `observed,undriven,unpinned`. Under a window a failed load commits the error document instead
    /// (seat_error_document); with no window the session ends with no result, since there is no document. A
    /// navigation of the window's traversable that a later one superseded seats nothing (HTML §7.4.2.5 Aborting
    /// navigation); the ongoing one's document becomes the traversable's active one first.
    fn seat_seed(
        &mut self,
        seed: &str,
        navigation: Option<NavigationId>,
        outcome: Outcome,
    ) -> Result<(), EngineFailure> {
        let mut led = false;
        if let Some(id) = navigation {
            let v = self
                .view
                .as_ref()
                .expect("a window's navigation answers its view");
            led = v.history.source(id).initiator.is_some();
            if !v.history.is_ongoing(id) {
                eprintln!(
                    "[host] @NAVIGATIONABORTED {}",
                    serde_json::json!({"url": seed, "why": "superseded"})
                );
                return Ok(());
            }
        }
        let mut doc = match pay::seed_document(seed, led, outcome) {
            Ok(doc) => doc,
            Err(why) if self.view.is_some() => {
                return self.seat_error_document(seed, navigation, &why);
            }
            Err(why) => {
                eprintln!("[host] the session ended: {why}");
                std::process::exit(1);
            }
        };
        if let Some(id) = navigation {
            let v = self.view.as_mut().expect("tested above");
            v.committed(id, &doc.url);
            doc.history = v.history.seat_record();
        }
        let person = pay::observed_record(pay::PERSON_ROOT_NAME, &doc.url)
            .expect("the zone's response URL is a URL");
        let seated =
            |s: &Self, before: usize| (s.instances.len() > before).then(|| s.instances[before].id);
        let before = self.instances.len();
        self.seat_root(&doc, person, Role::Person, false)?;
        let person = seated(self, before);
        // Web-test mode's verdict is the person's world's report alone, which the person's instance runs as a
        // browser does (one world, forking nothing). A solving instance would add nothing the verdict reads, and
        // its failure (a forced flow's DCHECK) would end the session before the harness printed its verdict.
        if self.web_test.is_some() {
            return Ok(());
        }
        // The solving root's group re-executes the person's presented world, taking the person's acts as that
        // world performs them.
        let person = person.filter(|_| self.view.is_some());
        let first = self.view.as_ref().map_or(0, |v| v.root_call);
        if let Some(p) = person {
            let replay = Replay {
                person: self.reg.group(p).expect("a seated instance is in a group"),
                solving: None,
                display: ReplayedDisplay {
                    first,
                    held: first,
                    ahead: 0,
                    waiting: Vec::new(),
                },
                held: BTreeMap::new(),
            };
            self.replays.insert(p, replay);
        }
        let trunk = WaitingTrunk {
            doc,
            person,
            ended: None,
        };
        self.waiting_trunks.push(trunk);
        self.seat_waiting()
    }

    /// The park store's lock, once the finishing host of the last session let go of it, unless the session stops by
    /// then: it wrote no frontier, so it leaves that host's in place.
    fn take_park_lock(&mut self) {
        let Some(owed) = self.park_lock_owed.as_ref().filter(|_| !self.stopping()) else {
            return;
        };
        let Ok(lock) = owed.try_recv() else {
            return;
        };
        self.park_lock = Some(lock);
        self.park_lock_owed = None;
        eprintln!("[host] @PARKSTORETAKEN {{}}");
    }

    /// Each trunk that waits seated, once the frontier its document's last visit left is in the park store: a visit of this
    /// session still being solved is written down first, so coming back to a page goes on with it.
    fn seat_waiting(&mut self) -> Result<(), EngineFailure> {
        if self.stopping() {
            self.waiting_trunks.clear();
        }
        // While the browser may be about to end, none is started; a page may still keep it.
        if self.park_lock_owed.is_some() || apiclient_sandbox::platform::closing() {
            return Ok(());
        }
        for t in std::mem::take(&mut self.waiting_trunks) {
            let key = residue_key(&t.doc.record.name, &t.doc.record.url);
            let last = self
                .instances
                .iter()
                .find(|x| !x.observed && x.residue == key && x.process.peer_id().is_some());
            let last = last.map(|x| x.id).filter(|_| self.parks.is_some());
            match last {
                Some(at) => {
                    let group = self.reg.group(at);
                    let group = group.expect("a seated instance is in a group");
                    // Its record of the visit ends with the unloading of the page.
                    if !self.replays_person(group) {
                        self.end_solving(group);
                    }
                    self.waiting_trunks.push(t);
                }
                None => self.seat_trunk(t)?,
            }
        }
        Ok(())
    }

    /// The seed's solving instance seated, and the acts the person's world performed meanwhile handed to it. One
    /// whose person's world ended, or never began, is told that none follow.
    fn seat_trunk(&mut self, t: WaitingTrunk) -> Result<(), EngineFailure> {
        let before = self.instances.len();
        let replays = self.view.is_some();
        self.seat_root(&t.doc, t.doc.record.clone(), Role::Solving, replays)?;
        let Some(trunk) = self.instances.get(before).map(|x| x.id) else {
            if let Some(p) = t.person {
                self.replays.remove(&p);
            }
            return Ok(());
        };
        let Some(window) = self.view.as_ref().map(|v| v.display_call) else {
            return Ok(());
        };
        let resumed = self.instances[before].resumed_reading;
        let group = self
            .reg
            .group(trunk)
            .expect("a seated instance is in a group");
        if let Some(p) = &t.ended {
            self.visits.insert(group, p.person);
        }
        if let Some(r) = t.person.and_then(|p| self.replays.get_mut(&p)) {
            r.solving = Some(group);
            self.visits.insert(group, r.person);
            for lines in r.display.seated(resumed, window) {
                self.deliver(trunk, Delivery::PersonDisplay(lines));
            }
            self.release_held_acts(group, &t.doc.record.name);
            return Ok(());
        }
        if let Some(mut r) = t.ended {
            for lines in r.display.seated(resumed, window) {
                self.deliver(trunk, Delivery::PersonDisplay(lines));
            }
            for record in r.held.remove(&t.doc.record.name).unwrap_or_default() {
                self.deliver_person_act(trunk, r.display.act(record));
            }
            never_performed(&r.held);
        }
        self.deliver(trunk, Delivery::PersonEnded);
        Ok(())
    }

    /// The person's navigation of `address` whose load failed with `why`: HTML §7.4.5 populates its entry with the
    /// error document (error_page.rs), a new opaque origin's, which commits as any document does, so the left
    /// document unloads and the omnibox shows the address. It is the person's alone: there is no page for a
    /// solving instance to re-execute.
    fn seat_error_document(
        &mut self,
        address: &str,
        navigation: Option<NavigationId>,
        why: &str,
    ) -> Result<(), EngineFailure> {
        eprintln!(
            "[host] @ERRORDOCUMENT {}",
            serde_json::json!({"url": address, "why": why})
        );
        let v = self
            .view
            .as_mut()
            .expect("an error document is seated under a window");
        if let Some(id) = navigation {
            v.committed(id, address);
            v.proof = None;
            v.panel.findings.proof_is(ProofRun::NoPage);
        }
        let record = DocumentRecord {
            name: pay::PERSON_ROOT_NAME.to_owned(),
            url: address.to_owned(),
            origin: self.reg.opaque_origin().0,
            record: DocRecord {
                reach: Reach::Observed,
                driven: false,
                pinned: false,
            },
        };
        // The engine derives the document's origin and flags from its response, so the response states what
        // §7.5.7 makes true of this document: CSP's `sandbox` directive sets the sandboxed origin flag (a new
        // opaque origin, the zone's record's) and the sandboxed scripts flag (no script runs).
        let (name, value) = (b"Content-Security-Policy".to_vec(), b"sandbox".to_vec());
        let header_block = [&name[..], b": ", &value[..]].concat();
        let doc = pay::SeedDocument {
            url: address.to_owned(),
            status: 200,
            computed_type: "text/html".to_owned(),
            headers: vec![(name, value)],
            header_block,
            body: crate::error_page::document(address, why),
            referrer: None,
            history: self.view.as_ref().and_then(|v| v.history.seat_record()),
            record: record.clone(),
            outside: false,
            chain: None,
            secret: PageSecret::draw(),
        };
        self.seat_root(&doc, record, Role::Person, false)
    }

    /// The person's act `n` the person's instance `i` stated, relayed to the solving instance holding the
    /// counterpart of its document (`counterpart`) before that instance's next step, as the zone's own record of the
    /// act it handed `i` composes it (attest_person_act); a statement of an act the zone never handed is `i`'s
    /// failure. Every instance of the person's world is relayed by this one rule, its root's and a cross-origin
    /// frame's alike. An act on a document the re-execution has not created yet is held until its counterpart is
    /// seated (`seat_in_cluster`). The requests the relayed act leads to stay the page's unforced run (actor `page`,
    /// unpinned), so the egress policy answers each from the person's record of the identical request and sends
    /// none (Answerer::Record). An instance of a world no solving group re-executes (one seated with no window)
    /// relays nothing.
    fn relay_person_act(&mut self, i: usize, n: PersonActNotice) -> Result<(), EngineFailure> {
        if !self.instances[i].observed {
            return Err(EngineFailure(format!(
                "a solving instance stated a person's act, which only the person's world performs: {n:?}"
            )));
        }
        if self.view.is_none() {
            return Ok(());
        }
        let at = self.instances[i].id;
        let reg = &self.reg;
        // A document name is unique within its browsing context group only: every person's root is the seed.
        let group = reg.group(at).expect("a seated instance is in a group");
        let record = attest_person_act(
            &mut self.instances[i].handed,
            pay::PERSON_ROOT_NAME,
            |d| reg.holder_in(group, d) == Some(at),
            &n,
        )
        .map_err(EngineFailure)?;
        self.instances[i].clipboard = clipboard_access::of_act(&record);
        let Some(key) = self.replay_of(i) else {
            return Ok(());
        };
        let doc = format!("{}{}", pay::PERSON_ROOT_NAME, n.doc);
        match self.counterpart(i, key, &doc) {
            Ok(to) => {
                let record = self.replays[&key].display.act(record);
                self.deliver_person_act(to, record);
            }
            Err(name) => {
                let r = self.replays.get_mut(&key).expect("replay_of found it");
                r.held.entry(name).or_default().push(record);
            }
        }
        Ok(())
    }

    /// The person's world instance `i` runs, by its root instance (a key of `replays`): None for a solving
    /// instance and for a world no solving group re-executes.
    fn replay_of(&self, i: usize) -> Option<InstanceId> {
        let group = self.reg.group(self.instances[i].id)?;
        self.replays
            .iter()
            .find(|(_, r)| r.person == group)
            .map(|(&k, _)| k)
    }

    /// The solving instance of the replay `key` holding the counterpart of `doc`, a document the person's
    /// instance `i` holds: the counterpart of the document seated in `i` that `doc` is or was minted from, since a
    /// same-origin child is minted inside its parent's instance in both worlds. Err with the counterpart's name
    /// while no solving instance has seated it.
    fn counterpart(&self, i: usize, key: InstanceId, doc: &str) -> Result<InstanceId, String> {
        let at = self.instances[i].id;
        let r = &self.replays[&key];
        let mut seated = doc;
        while self.reg.seated_in(r.person, seated) != Some(at) {
            seated = name_parent(seated).unwrap_or_else(|| {
                panic!(
                    "the person's act names {doc}, which instance {} does not hold",
                    at.0
                )
            });
        }
        let name = operations::replayed_name(seated).unwrap_or_else(|| {
            panic!("the person's document {seated} is not named below its root")
        });
        let solving = r.solving.and_then(|g| self.reg.seated_in(g, &name));
        solving.ok_or(name)
    }

    /// The person's clipboard, or `primary`, read for the paste instance `i`'s world performs, asked as rendezvous `req`; its text is
    /// written into `i` alone. Any other ask, a solving instance's re-execution of the paste among them, is refused at
    /// once with nothing read: that paste enters nothing there. Answers whether it was answered now.
    fn clipboard_read(&mut self, i: usize, req: u32, on: Selection) -> Result<bool, EngineFailure> {
        let me = &mut self.instances[i];
        let at = me.id;
        if me.clipboard.read != Some(on) {
            eprintln!(
                "[host] @CLIPBOARDREFUSED {}",
                serde_json::json!({"instance": at.0, "of": "read", "on": format!("{on:?}"), "person": me.observed})
            );
            let refused = Owed::HostDecline {
                req,
                reason: "no paste of the person's asks for their clipboard".to_owned(),
            };
            refused.write(&mut me.process)?;
            return Ok(true);
        }
        me.clipboard.read = None;
        self.owed_reqs.insert((at, req));
        let (to, waker) = (self.clipboard_reads.0.clone(), self.pump.waker());
        clipboard::read_text(on, move |text| {
            // A session that ended takes nothing.
            if to.send((at, req, text)).is_ok() {
                waker.wake();
            }
        });
        Ok(false)
    }

    /// Each clipboard text read since the last turn, handed to the paste that asked for it, or that there was none.
    fn take_clipboard_reads(&mut self) {
        while let Ok((at, req, text)) = self.clipboard_reads.1.try_recv() {
            eprintln!(
                "[host] @CLIPBOARDREAD {}",
                serde_json::json!({"instance": at.0, "bytes": text.as_ref().map(String::len)})
            );
            let answer = match text {
                Some(t) => serde_json::json!({"text": t}),
                None => serde_json::Value::Null,
            };
            let owed = Owed::HostAnswer {
                req,
                answer: answer.to_string(),
            };
            self.owe(at, owed, Clears::Req(req));
        }
    }

    /// Instance `i`'s world copied or selected `text`: put on `on` where such an act of the person's is the one it
    /// performs, else refused.
    fn clipboard_write(&mut self, i: usize, on: Selection, text: &str) {
        let me = &mut self.instances[i];
        let whose = serde_json::json!({"instance": me.id.0, "person": me.observed});
        clipboard_access::write(&mut me.clipboard, on, text, whose);
    }

    /// The zone's record of the person's act it handed instance `i` (attest_person_act), which a window's person does.
    fn handed_person(
        &mut self,
        i: usize,
        kind: &'static str,
        doc: Option<String>,
        detail: serde_json::Value,
    ) {
        self.handed_act(i, kind, doc, detail, 0);
    }

    /// The same for a pointer act, the zone's `act`-th.
    fn handed_act(
        &mut self,
        i: usize,
        kind: &'static str,
        doc: Option<String>,
        detail: serde_json::Value,
        act: u32,
    ) {
        if self.view.is_some() && self.instances[i].observed {
            self.instances[i].handed.push_back(HandedAct {
                kind,
                doc,
                detail: detail.to_string(),
                act,
            });
        }
    }

    /// The person's instance `at` ended: where it was the last of its world, every solving instance re-executing that
    /// world takes no act after those relayed, and an act whose document the re-execution never created is stated unperformed.
    fn person_world_ended(&mut self, at: InstanceId) {
        let group = self.reg.group(at);
        // The page's own navigations keep its world in the group: it goes on in the instances still running there.
        let goes_on = self
            .instances
            .iter()
            .any(|x| x.id != at && x.observed && !x.state.ended() && self.reg.group(x.id) == group);
        let key = self
            .replays
            .iter()
            .find(|(_, r)| Some(r.person) == group)
            .map(|(&k, _)| k)
            .filter(|_| !goes_on);
        let Some(r) = key.and_then(|k| self.replays.remove(&k)) else {
            return;
        };
        let Some(solving) = r.solving else {
            let mut waiting = self.waiting_trunks.iter_mut();
            if let Some(t) = waiting.find(|t| t.person == Some(at)) {
                t.person = None;
                t.ended = Some(r);
            }
            return;
        };
        never_performed(&r.held);
        let ended: Vec<InstanceId> = self
            .instances
            .iter()
            .filter(|x| self.reg.group(x.id) == Some(solving))
            .map(|x| x.id)
            .collect();
        for id in ended {
            self.deliver(id, Delivery::PersonEnded);
            // A prompt the person's world never answered is one no person confirmed.
            let q = self.trunk_prompts.entry(id).or_default();
            q.ended = true;
            for req in std::mem::take(&mut q.asked) {
                self.deliver(
                    id,
                    Delivery::Owed {
                        owed: Owed::HostDecline {
                            req,
                            reason: "the person's world ended with the prompt unanswered"
                                .to_owned(),
                        },
                        clears: Clears::Req(req),
                    },
                );
            }
        }
    }

    /// The acts held for `name`, a document just seated in the solving group `group`, delivered to its instance
    /// after the document, in the person's order.
    fn release_held_acts(&mut self, group: GroupId, name: &str) {
        let Some(records) = self
            .replays
            .values_mut()
            .find(|r| r.solving == Some(group))
            .and_then(|r| {
                let held = r.held.remove(name)?;
                Some(
                    held.into_iter()
                        .map(|a| r.display.act(a))
                        .collect::<Vec<_>>(),
                )
            })
        else {
            return;
        };
        let to = self
            .reg
            .seated_in(group, name)
            .expect("the document was just seated");
        for record in records {
            self.deliver_person_act(to, record);
        }
    }

    /// Whether a solving instance newly spawned in `group` re-executes a person's world still running, so it
    /// takes the acts relayed to it (qjs_set_replays_person).
    fn replays_person(&self, group: GroupId) -> bool {
        self.replays.values().any(|r| r.solving == Some(group))
    }

    /// `doc` seated under `record` as a new top-level traversable's document, in an instance of `role`; a solving
    /// one re-executes the person's presented world where `replays_person`.
    fn seat_root(
        &mut self,
        doc: &pay::SeedDocument,
        record: DocumentRecord,
        role: Role,
        replays_person: bool,
    ) -> Result<(), EngineFailure> {
        let replays = role == Role::Solving;
        debug_assert!(
            replays || !replays_person,
            "the person's own instance was seated as re-executing the person's world"
        );
        // An instance that fails before it is seated is gone (`spawn`, `unseated`): the person's shows the
        // crashed tab.
        // A solving root resumes the residue its document's last run parked, under that run's environment.
        // A chain's run begins its page anew, since an earlier visit's paths were not told of its readers.
        let resumes = replays && doc.chain.is_none();
        let residue = self.residue(&residue_key(&record.name, &record.url), resumes);
        let mut process = match self.spawn_in(!replays, residue.as_ref(), doc.secret.root_key()) {
            Ok(p) => p,
            Err(_) => {
                self.root_gone(replays);
                return Ok(());
            }
        };
        let (reporter, oac) = match self.seat_root_document(
            &mut process,
            doc,
            &record,
            replays,
            replays_person,
            residue.as_ref(),
        ) {
            Ok(r) => r,
            Err(f) => {
                self.unseated(process, !replays, f);
                self.root_gone(replays);
                return Ok(());
            }
        };
        let declared = DeclaredPolicy::from_response(
            doc.headers.iter().map(|(n, v)| (&n[..], &v[..])),
            &record.origin,
        );
        // A top-level document's top-level site is its own origin's (an error document's is opaque).
        let seated = Seated {
            top_level_site: site_of_origin(&record.origin),
            record,
            sandbox: 0,
            navigable: Navigable::TopLevel(None),
            declared,
        };
        let resumed = residue
            .as_ref()
            .map(|r| environment::last_reading(&r.environment));
        let seated_at = residue.map_or(doc.history.clone(), |r| r.history);
        self.add_root(process, seated, oac, reporter, role, doc.secret.clone())?;
        let root = self.instances.last_mut().expect("the root was just added");
        root.resumed_reading = resumed;
        root.seated_at = seated_at;
        root.chain.clone_from(&doc.chain);
        if let Some(p) = &doc.chain {
            let pages = p.reads.iter().map(|(_, page)| page.clone()).collect();
            self.reg.goes_on_to(root.id, pages);
        }
        Ok(())
    }

    /// `doc` seated under `record` in `process`; answers the instance's account with the record store and
    /// whether its response requests an origin-keyed agent cluster.
    fn seat_root_document(
        &mut self,
        process: &mut EngineProcess,
        doc: &pay::SeedDocument,
        record: &DocumentRecord,
        replays: bool,
        replays_person: bool,
        residue: Option<&Residue>,
    ) -> Result<(Reporter, bool), EngineFailure> {
        // The window presents the person's top-level traversable, whose world then lives while it is open, and
        // the solving root re-executes that world, taking the person's acts as it performs them. A route's root
        // runs a world of its own.
        if !replays && self.view.is_some() {
            process.qjs_set_presented()?;
        }
        if replays_person {
            process.qjs_set_replays_person()?;
        }
        let facts = top_level_facts(
            doc.url.as_bytes(),
            record.name.as_bytes(),
            &doc.header_block,
            b"N",
            b"none",
            doc.referrer.as_deref().unwrap_or("-").as_bytes(),
        );
        // An opaque origin's document reads no cookie: HTML §3.1.4 Resource metadata management's cookie getter
        // throws a "SecurityError" DOMException for it.
        let cookies = match record.origin {
            Origin::Opaque(_) => "[]".to_owned(),
            Origin::Tuple { .. } => self.zone.document_view_pairs(&doc.url, true),
        };
        let digest = self.digest.clone();
        // Named residual. Not covered: this visit's own entry in an instance that resumes an earlier visit's paths, whose
        // recordings began at that visit's. Next diff builds: the seat as the first input of a path, in the engine, so both
        // visits' paths stand in one instance. Absence shows as: a solved page come back to by Reload branching on the
        // `history.state` or the scroll position of its first visit.
        let seat = residue.map_or(doc.history.as_deref(), |r| r.history.as_deref());
        let seen = (replays && !doc.outside)
            .then(|| self.seen_as(&doc.url))
            .flatten();
        let readers = doc.chain.as_ref().map(|p| self.readers_text(p));
        let view = self.view.as_ref().filter(|_| !replays);
        let proof = view
            .and_then(|v| v.proof.as_ref())
            .filter(|p| p.seated)
            .map(|p| p.marker.clone());
        let (mut reporter, known) = self.reporter(&doc.record.origin);
        reporter.page_is(&doc.url);
        learn(process, &known)?;
        seat_document(
            process,
            &doc.body,
            &facts,
            false,
            arrival_word(record.record).as_bytes(),
            Some(cookies.as_bytes()),
            &Begin {
                proof: proof.as_deref(),
                history: seat,
                seen: seen.as_deref(),
                readers: readers.as_deref().filter(|r| !r.is_empty()),
                ..Begin::of(digest.as_bytes(), residue)
            },
        )?;
        // A top-level document's top-level creation URL is its own.
        Ok((
            reporter,
            requests_oac(&doc.headers, secure_context(&doc.url)),
        ))
    }

    /// A top-level traversable's root that failed as it was seated: the person's shows the crashed tab, which
    /// waits for the person's reload or navigation; a solving one's failure is in `gone`.
    fn root_gone(&mut self, replays: bool) {
        if !replays && let Some(v) = &mut self.view {
            v.crashed();
        }
    }

    /// What a solving instance of the document at `url` is told of how its server tells the load from an attack's open
    /// (pay.rs's seen_text), or None where no load of it is known.
    fn seen_as(&self, url: &str) -> Option<String> {
        Some(pay::seen_text(&self.zone.navigation(url)?.outside))
    }

    /// The residue kept under `key` for an instance about to be seated, where it is a solving one (`solving`): the
    /// person's world runs its page once and resumes nothing.
    fn residue(&self, key: &str, solving: bool) -> Option<Residue> {
        let r = self.parks.as_ref().filter(|_| solving)?.residue(key)?;
        if environment::fonts_of(&r.environment) != environment::fonts_of(&self.environment) {
            // Named residual. Not covered: a park made on another font table, whose text may have been laid out in fonts the
            // machine no longer has, so its document is explored anew. Next diff builds: the table's answers and the files they
            // named kept with the park. Absence shows as: this record after the person installs a font.
            eprintln!("[host] @RESIDUEFONTS {}", serde_json::json!({"key": key}));
            return None;
        }
        eprintln!(
            "[host] @RESIDUE {}",
            serde_json::json!({"key": key, "bytes": r.recipes.len(), "writer": r.writer,
                               "blobs": r.blobs.len(),
                               "blobBytes": r.blobs.iter().map(Vec::len).sum::<usize>()})
        );
        Some(r)
    }

    /// `f`'s failure, naming instance `i`.
    fn named<T>(
        &mut self,
        i: usize,
        f: impl FnOnce(&mut Session) -> Result<T, EngineFailure>,
    ) -> Result<T, EngineFailure> {
        let (id, url) = (self.instances[i].id, self.instances[i].url.clone());
        f(self).map_err(|e| EngineFailure(format!("instance {} at {url}: {}", id.0, e.0)))
    }

    /// Instance `i`'s inbox written, what the product gained since its last handover stated, the person's stop
    /// asked, and its step sent.
    fn send_step(&mut self, i: usize) -> Result<(), EngineFailure> {
        // What arrives while the frontier is written down waits in the inbox, as it does for a finished instance.
        if self.instances[i].writing {
            return self.instances[i].process.send_step();
        }
        for d in std::mem::take(&mut self.instances[i].inbox) {
            let me = &mut self.instances[i];
            match d {
                Delivery::Route {
                    record,
                    stamp,
                    due,
                    sent,
                } => me
                    .process
                    .qjs_route(record.as_bytes(), stamp.as_bytes(), due, sent)?,
                Delivery::WorldGone(world) => me.process.qjs_world_gone(world.as_bytes())?,
                Delivery::Perform {
                    token,
                    record,
                    due,
                    sent,
                } => me
                    .process
                    .qjs_perform(token.as_bytes(), record.as_bytes(), due, sent)?,
                Delivery::Answer {
                    req,
                    world,
                    marks,
                    sent,
                    completion,
                } => {
                    let taken = me.process.qjs_host_answer_remote(
                        req,
                        world.as_bytes(),
                        marks.as_bytes(),
                        sent,
                        completion.as_bytes(),
                    )?;
                    eprintln!(
                        "[host] @REMOTEANSWER {}",
                        serde_json::json!({"to": me.id.0, "req": req, "world": world, "taken": taken})
                    );
                }
                Delivery::Exhausted(req) => me.process.qjs_host_answers_exhausted(req)?,
                // The person's instance stated the record; the zone relays it unread, so a refusal is the failure of
                // the world taking it, named with the record.
                Delivery::PersonAct(record) => {
                    let why = me.process.qjs_person_act(&record)?;
                    refuse_unless(
                        why.is_empty(),
                        format!(
                            "the person's world stated the act {record:?}, which its re-execution refused: {}",
                            String::from_utf8_lossy(&why)
                        ),
                    )?;
                }
                Delivery::PersonEnded => me.process.qjs_person_ended()?,
                Delivery::PersonNavigate => {
                    me.process.qjs_person_navigate()?;
                    self.unload_check_asked(i);
                }
                Delivery::PersonFragment(url) => {
                    me.process.qjs_person_fragment(&url)?;
                    self.handed_person(i, "fragment", None, serde_json::json!({"url": url}));
                }
                Delivery::PersonTraverse(delta) => {
                    me.process.qjs_person_traverse(delta)?;
                    self.handed_person(i, "traverse", None, serde_json::json!({"delta": delta}));
                }
                Delivery::PersonCommand(command) => {
                    me.process.qjs_person_command(command)?;
                    self.handed_person(i, "command", None, serde_json::json!({"command": command}));
                }
                Delivery::HistoryEntry(record) => me.process.qjs_seat_history_entry(&record)?,
                Delivery::PersonQuit => {
                    me.process.qjs_person_quit()?;
                    me.quits_owed += 1;
                    self.handed_person(i, "quit", None, serde_json::json!({}));
                }
                Delivery::PersonLeave { closed } => {
                    me.process.qjs_person_leave(closed)?;
                    self.handed_person(i, "leave", None, serde_json::json!({"closed": closed}));
                }
                Delivery::PersonDisplay(lines) => {
                    me.process.qjs_person_display(lines.as_bytes())?
                }
                Delivery::Join {
                    html,
                    facts,
                    arrival,
                } => {
                    let r = me
                        .process
                        .qjs_join(&html, &facts_view(&facts), arrival.as_bytes())?;
                    refuse_unless(r == 0, format!("qjs_join refused the document ({r})"))?;
                }
                Delivery::Owed { owed, clears } => {
                    owed.write(&mut me.process)?;
                    let at = me.id;
                    self.clear(at, clears);
                }
            }
        }
        let stopping = self.stopping();
        let closing = self.person_closing();
        // The solving instances that stop together share what the store can keep, evenly.
        let me = &self.instances[i];
        let room = ((stopping || me.ends) && !me.parking && !me.observed)
            .then(|| self.park_room(i))
            .flatten();
        let me = &mut self.instances[i];
        // Stepped for another reason, it states its wait again when it next rests.
        if let Some(pace) = &mut me.pace {
            pace.wait = None;
        }
        learn(&mut me.process, &self.store.owed(&mut me.reporter))?;
        // The person asked the host to stop. A resting member is paged, never dropped, so the frontier is
        // written down from the next step boundary until a step answers DONE (main.c's qjs_request_park), and the
        // result is printed as at any end, then the park document (qjs_park_next), which finish keeps in the
        // profile's park store for the next run's qjs_begin.
        if !me.parking && (me.ends || stopping && !(me.observed && closing)) {
            if let Some(bytes) = room {
                me.process.qjs_park_room(bytes)?;
            }
            me.process.qjs_request_park()?;
            me.begin_park(Rest::Work);
        }
        me.process.send_step()
    }

    /// Instance `i`'s pictures after its step, where a window shows the person's world: each child document it holds
    /// that another instance's document embeds, and the root's own picture, composed and shown.
    fn present(&mut self, i: usize) -> Result<(), EngineFailure> {
        let at = self.instances[i].id;
        // A notice of this step may have failed the instance, which then has no picture to read.
        if self.instances[i].state == State::Gone || !self.instances[i].observed {
            return Ok(());
        }
        let Some(v) = &mut self.view else {
            return Ok(());
        };
        // A picture is read once for each frame an update the rendering painted, never for a step that painted none:
        // its pixels cross two processes.
        let me = &mut self.instances[i];
        // The child documents a person's instance holds are painted for the zone to compose into their
        // embedders' pictures (Chromium's surface embedding): the embedder's instance never holds their pixels.
        let mut recompose = false;
        for doc in self.reg.child_documents(at) {
            let (mark, _) = me.process.qjs_paint_serial(Some(&doc))?;
            if me.painted.get(&doc) == Some(&(mark.serial, mark.content)) {
                continue;
            }
            me.painted.insert(doc.clone(), (mark.serial, mark.content));
            let p = me.process.qjs_paint_document(&doc)?;
            refuse_unless(
                p.grade != Grade::Forced,
                "the person's own instance painted a forced world".to_owned(),
            )?;
            surfaces_of(&self.reg, &self.creating, at, &p, &doc)?;
            if v.surfaces.get(&doc) != Some(&p) {
                v.surfaces.insert(doc, p);
                recompose = v.root != Some(at);
            }
        }
        if v.root == Some(at) {
            // Named residual. Not covered: frames paced by the window's redraw requests at HTML §8.1.7.3's
            // update the rendering; the engine's rendering opportunities fall on its own clock. Next diff builds the
            // window's frame request carried to the engine as the rendering opportunity, on the person's clock. How
            // its absence would show: a page's requestAnimationFrame loop running as fast as the engine steps rather
            // than at the display's rate.
            let (mark, title) = me.process.qjs_paint_serial(None)?;
            let loaded = mark.loaded;
            // The tab loads from the person's navigation until their document is completely loaded (HTML §7.5.8
            // Finishing the loading process, after §13.2.7 The end's load event), as Chromium's spinner does.
            if v.page_loads && loaded {
                v.page_loads = false;
                v.shown.loading = v.still_loads();
                if v.proof.as_ref().is_some_and(|p| p.seated) {
                    v.panel.findings.proof_is(ProofRun::NotRun);
                    v.panel.show(self.store.feed(), &self.zone, &self.speakers);
                }
                v.show_state();
            }
            if me.painted.get("") != Some(&(mark.serial, mark.content))
                || (loaded
                    && v.withheld
                        .as_ref()
                        .is_some_and(|(w, d)| *w == at && v.page.as_ref() == Some(d)))
            {
                me.painted
                    .insert(String::new(), (mark.serial, mark.content));
                // The person's own instance runs one world and forks nothing, so its picture is never of a forced
                // path; it lives while the window is open, so its last frame is read with its timeline standing.
                let p = me.process.qjs_paint()?;
                refuse_unless(
                    p.grade != Grade::Forced,
                    "the person's own instance painted a forced world".to_owned(),
                )?;
                let page = v
                    .page
                    .clone()
                    .expect("the presented instance's page is named");
                surfaces_of(&self.reg, &self.creating, at, &p, &page)?;
                if p.framed && p.complete {
                    // The page left stays until the next one has something to show, as Chrome 159.0.8154.112 holds its last
                    // frame, measured, to the first text and for 0.5 s at most. Here the end of the load bounds it and not
                    // a time: a blank page has nothing to act on, and white is no truer of it than the page left.
                    let replaces = v
                        .last
                        .as_ref()
                        .is_some_and(|l| (l.at, &l.document) != (at, &page));
                    v.withheld = (replaces && !loaded && p.blank()).then(|| (at, page.clone()));
                    let last = Some(Last {
                        at,
                        document: page,
                        picture: p,
                    });
                    if v.withheld.is_none() && v.last != last {
                        if replaces || v.last.is_none() {
                            eprintln!(
                                "[host] @SHOWN {}",
                                serde_json::json!({"document": v.page, "instance": at.0, "url": v.shown.address})
                            );
                        }
                        v.last = last;
                        recompose = true;
                    }
                    v.marked = v.withheld.is_none().then_some(mark.serial);
                }
            }
            // The tab shows the title of the document its page has a frame of, or its address where it has none.
            if mark.serial != 0 {
                v.title = serde_json::from_str(&title)
                    .map_err(|e| EngineFailure(format!("qjs_paint_serial's title: {e}")))?;
                let title = match &v.title {
                    t if t.is_empty() => v.shown.address.clone(),
                    t => t.clone(),
                };
                if v.shown.title != title {
                    v.shown.title = title;
                    v.show_state();
                }
            }
            if v.marked == Some(mark.serial)
                && let Some(last) = &v.last
                && last.at == at
            {
                v.scrolled.stands(at, &last.document, mark, Instant::now());
                recompose = recompose || v.scrolled.to().is_some() || v.slid.is_some();
            }
        }
        if recompose
            && let Some(last) = &v.last
            && self.reg.group(last.at) == self.reg.group(at)
        {
            v.show_page();
        }
        Ok(())
    }

    /// Asks for the page past the window's edges once its content stood long enough (Scrolled::due), where nothing its instance
    /// owes or is owed waits: its answer is `out` as a step's is, so the window goes on while it is drawn. Answers when to ask,
    /// where that is later.
    fn ask_ahead(
        &mut self,
        out: &mut BTreeMap<u64, usize>,
        reading: &mut Option<Reading>,
    ) -> Option<Instant> {
        let v = self.view.as_ref()?;
        let at = v.root?;
        let shown = &v.last.as_ref().filter(|l| l.at == at)?.picture;
        let (width, height) = (shown.width, shown.height);
        let i = self.index_of(at);
        let x = &self.instances[i];
        if x.state.ended() || x.writing || x.left || out.values().any(|&k| k == i) {
            return None;
        }
        let asked = Instant::now();
        let due = v.scrolled.due(at)?;
        if due > asked {
            return Some(due);
        }
        let margin = height.saturating_mul(AHEAD_WINDOWS).min(i32::MAX as u32);
        // Three layers of it: what stays, what scrolls and what sticks, beside the room a frame may need.
        let picture = u64::from(width) * (u64::from(height) + 2 * u64::from(margin)) * 4;
        if !self.instances[i]
            .process
            .room_fits(3 * picture + PAGE_RESERVE)
        {
            let reading = Reading {
                peer: 0,
                margin: margin as i32,
                asked,
            };
            if let Err(f) = self.take_ahead(i, &reading, Err("no room".to_owned())) {
                self.fail_instance(i, f);
            }
            return None;
        }
        let sent = self.named(i, |s| {
            let p = &mut s.instances[i].process;
            p.send_ahead(margin)?;
            p.peer_id()
                .ok_or_else(|| EngineFailure("the engine process ended".to_owned()))
        });
        match sent {
            Ok(peer) => {
                out.insert(peer, i);
                *reading = Some(Reading {
                    peer,
                    margin: margin as i32,
                    asked,
                });
            }
            Err(f) => self.fail_instance(i, f),
        }
        None
    }

    /// The page past the window's edges instance `i` answered `reading` with.
    fn take_ahead(
        &mut self,
        i: usize,
        reading: &Reading,
        ahead: Result<Ahead, String>,
    ) -> Result<(), EngineFailure> {
        let at = self.instances[i].id;
        let Some(v) = self.view.as_mut().filter(|v| v.root == Some(at)) else {
            return Ok(());
        };
        let Some(page) = &v.page else {
            return Ok(());
        };
        for l in ahead.iter().flat_map(|a| &a.layers) {
            if let AheadInk::Surface(surface) = &l.ink {
                embeds(&self.reg, &self.creating, at, surface, page)?;
            }
        }
        let took = reading.asked.elapsed();
        eprintln!(
            "[host] @AHEAD {}",
            match &ahead {
                Ok(a) =>
                    serde_json::json!({"instance": at.0, "at": a.at, "end": a.end, "layers": a.layers.len(),
                                            "held": a.held.len(), "ms": took.as_millis() as u64}),
                Err(why) => serde_json::json!({"instance": at.0, "refused": why}),
            }
        );
        v.scrolled
            .reads(ahead.ok(), reading.margin, reading.asked, took);
        if v.scrolled.to().is_some() || v.slid.is_some() {
            v.show_page();
        }
        Ok(())
    }

    /// The rest of instance `i`'s turn after its step answered `step`: the notices it posted judged, its pictures
    /// read (present) once they are, so the zone's frame tree holds the children the step created, the rendezvous
    /// it lists answered or fetched for and the requests it is owed fetched for, each line the zone already owes an
    /// answer skipped. A stalled step that nothing answered at once rests the instance until a delivery wakes it.
    fn after_step(&mut self, i: usize, step: i32) -> Result<(), EngineFailure> {
        let at = self.instances[i].id;
        fold_passive(
            &mut self.store,
            &mut self.zone,
            &mut self.speakers,
            &self.reg,
        );
        fold_refused(&mut self.store, &self.zone, &mut self.refused_seen);
        // The profile's size when this step was paid, before what it filed is absorbed: Level 1's discount clock.
        let paid_at = self.store.profile_size();
        let me = &mut self.instances[i];
        if step == ENGINE_STEP_PARKING {
            // A frontier whose every member rests on a refusal is written down without the zone asking.
            if !me.parking {
                me.begin_park(Rest::Refusal);
            }
            me.writing = true;
            return self.notices(i);
        }
        me.writing = false;
        if !me.observed {
            speak(&mut self.speakers, &self.reg, me);
            absorb(&mut self.store, me)?;
            let account = level1::Account::parse(&me.process.qjs_level1_account()?)
                .map_err(|why| EngineFailure(format!("qjs_level1_account: {why}")))?;
            self.level1
                .account(&me.site, me.id, account, paid_at)
                .map_err(EngineFailure)?;
        }
        me.partial_owed = true;
        let mut end = State::Done;
        if step == ENGINE_STEP_DONE {
            let doc = self.surface_partial(i)?;
            end = self.instances[i].end_park(&doc)?;
        } else if me.partial_at() <= Instant::now() {
            self.surface_partial(i)?;
        }
        let me = &mut self.instances[i];
        if let Some((report, Some(root))) = &mut self.web_test
            && *root == at
        {
            for record in me.process.take_console() {
                report.record(&record);
            }
        }
        self.notices(i)?;
        self.present(i)?;
        if step == ENGINE_STEP_DONE {
            self.instances[i].state = end;
            self.held.end(at);
            self.person_world_ended(at);
            self.unload_ended(at);
            self.prompts_ended(at);
            self.quit_instance_ended(at);
            // An instance waiting on this one's answer is refused now, which it learns by listing again.
            self.wake_stalled();
            return Ok(());
        }
        refuse_unless(
            step == ENGINE_STEP_YIELD || step == ENGINE_STEP_STALLED,
            format!("qjs_step answered {step}"),
        )?;
        let mut answered = false;
        let asked = self.instances[i].process.qjs_host_requests()?;
        let asked = engine_text(&asked, "the engine's host requests")?;
        // In the order the engine asked them: its rendezvous ids are minted in ask order (a fork's re-issue mints
        // a new one), while it lists them by frontier position. The first provision of an agent cluster's
        // document seats the cluster's instance and later ones join it, so the order the zone seats them in is
        // the order the timelines asked, as one-way notices were drained in emission order.
        let mut lines: Vec<&str> = asked.split('\n').filter(|l| !l.is_empty()).collect();
        lines.sort_by_key(|l| l.split('\t').next().and_then(|id| id.parse::<u32>().ok()));
        for line in lines {
            let asked = requests::split_line(line)?;
            if operations::is_operation(asked.op) {
                answered |= self.ask_operation(i, asked.req, asked.asker, asked.op, asked.clock)?;
                continue;
            }
            if self.owed_reqs.contains(&(at, asked.req)) {
                continue;
            }
            if let Some(on) = notice::clipboard_read(asked.op)? {
                answered |= self.clipboard_read(i, asked.req, on)?;
                continue;
            }
            if asked.op == "unload.prompt" {
                answered |= self.unload_prompt(i, asked.req)?;
                continue;
            }
            if let Some(p) = notice::provision_record(asked.op)? {
                self.owed_reqs.insert((at, asked.req));
                self.provision_top_level(i, asked.req, asked.asker, p)?;
                continue;
            }
            let not_before = self.instances[i].asked_at(asked.clock);
            let asker = self.reg.asker(at, asked.asker).map(|s| s.record.clone());
            match requests::answer(
                &mut self.net,
                &mut self.zone,
                &self.reg,
                &mut self.held,
                at,
                asked,
                not_before,
            )? {
                Asked::Now(owed) => {
                    owed.write(&mut self.instances[i].process)?;
                    answered = true;
                }
                Asked::Fetching(id, r) => {
                    self.owed_reqs.insert((at, asked.req));
                    let page = r.document().filter(|d| {
                        matches!(
                            self.reg.navigable_of(at, d),
                            Some(Navigable::TopLevel(None))
                        )
                    });
                    if let Some(document) = page
                        && let Some(v) = self.view.as_mut().filter(|v| v.root == Some(at))
                    {
                        let source = Source {
                            referrer: String::new(),
                            initiator: asker,
                        };
                        v.sources.insert(document.to_owned(), source);
                        v.page_navigates(Some(id));
                    }
                    self.waiting.insert(id, Then::Rendezvous { at, r });
                }
            }
        }
        let pending = self.instances[i].process.qjs_pending()?;
        let pending = engine_text(&pending, "the engine's pending list")?;
        for line in pending.split('\n').filter(|l| !l.is_empty()) {
            let p =
                PendingLine::parse(line).map_err(|e| EngineFailure(format!("{e}: {line:?}")))?;
            let key = identity_key(&p);
            if self.owed_lines.contains(&(at, key.clone())) {
                continue;
            }
            let not_before = self.instances[i].asked_at(p.asked);
            match pay::pay_line(
                &mut self.instances[i].process,
                &mut self.net,
                &mut self.zone,
                &self.reg,
                at,
                not_before,
                p,
            )? {
                Paying::Now(owed) => {
                    owed.write(&mut self.instances[i].process)?;
                    answered = true;
                }
                Paying::Fetching(id, payment) => {
                    self.owed_lines.insert((at, key.clone()));
                    self.waiting.insert(id, Then::Pay { at, payment, key });
                }
            }
        }
        self.settle()?;
        let me = &mut self.instances[i];
        if step == ENGINE_STEP_STALLED && !answered && me.inbox.is_empty() {
            me.state = State::Stalled;
            // Its world performs no act any more.
            me.clipboard = Access::default();
            if let Some(pace) = &mut me.pace
                && let Some(ms) = me.process.qjs_paced_wait()?
            {
                pace.waits(ms, Instant::now());
            }
            if me.close == Close::Running {
                me.close = Close::Rested;
            }
        }
        Ok(())
    }

    /// Instance `i`'s surface document read: its gaps and, for a solving instance, its parked searches folded into
    /// the record store, which the panel shows, and the solving root's surface printed as what changed since its
    /// last partial (`@RESULTDELTA`); its whole document is printed once, at the end, and a peer's and the person's
    /// world's are other documents.
    ///
    /// Named residual. Not covered: the engine composes the whole surface document for each partial. Next diff
    /// builds: qjs_surface_document answering only the records changed since its last answer. Absence shows as: the
    /// zone's time per partial growing with the surface while its delta stays small.
    ///
    /// Answers the document's members.
    fn surface_partial(
        &mut self,
        i: usize,
    ) -> Result<serde_json::Map<String, serde_json::Value>, EngineFailure> {
        let root = self.solving_root() == Some(i);
        let began = Instant::now();
        let me = &mut self.instances[i];
        let mut doc = result_members(&me.process.qjs_surface_document()?)?;
        fold_gaps(&mut self.store, me, &doc)?;
        if !me.observed {
            fold_parked(&mut self.store, me, &doc);
        }
        me.page_run = doc
            .get("pageRun")
            .cloned()
            .ok_or_else(|| EngineFailure("a surface document states no pageRun".to_owned()))?;
        if root {
            state_person_run(&mut doc, &self.instances)?;
        }
        let me = &mut self.instances[i];
        if root && let Some(delta) = self.partials.delta(&doc) {
            put_delta(&delta);
        }
        me.last_partial = Instant::now();
        me.partial_took = me.last_partial - began;
        me.partial_owed = false;
        Ok(doc)
    }

    /// Reads the partial each instance at rest owes whose time has come, and answers when the next one falls due, at
    /// which the loop's wait ends: an instance whose steps all ran before its next partial fell due takes no
    /// later step to read them after. One whose step is out (`out`) or not yet folded in (`pick_of`) is read after
    /// that step, and one whose frontier is being written down after the step that ends it.
    fn pay_partials(
        &mut self,
        out: &BTreeMap<u64, usize>,
        pick_of: &BTreeMap<usize, u64>,
    ) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        for i in 0..self.instances.len() {
            let x = &self.instances[i];
            let stepping = pick_of.contains_key(&i) || out.values().any(|&k| k == i);
            if !x.partial_owed || x.state == State::Gone || x.writing || stepping {
                continue;
            }
            let at = x.partial_at();
            if at > Instant::now() {
                next = Some(next.map_or(at, |n| n.min(at)));
            } else if let Err(f) = self.named(i, |s| s.surface_partial(i)) {
                self.fail_instance(i, f);
            }
        }
        next
    }

    /// Steps again each instance whose wait for its next timer or frame is over, and answers when the next one is. One that is
    /// `out`, a resting one asked for its page past the window's edges, is told once it answered.
    fn pay_waits(&mut self, out: &BTreeMap<u64, usize>) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        for i in 0..self.instances.len() {
            let x = &mut self.instances[i];
            if !x.waits_for_time() || out.values().any(|&k| k == i) {
                continue;
            }
            let pace = x.pace.as_mut().expect("tested above");
            let Some(ms) = pace.reached(Instant::now()) else {
                let (at, _) = pace.wait.expect("a wait that is not over stands");
                next = Some(next.map_or(at, |n| n.min(at)));
                continue;
            };
            x.state = State::Running;
            if let Err(f) = self.named(i, |s| s.instances[i].process.qjs_paced_reached(ms)) {
                self.fail_instance(i, f);
            }
        }
        next
    }

    /// The one-way notices instance `i` posted, judged and applied in the order it posted them.
    fn notices(&mut self, i: usize) -> Result<(), EngineFailure> {
        let me = &mut self.instances[i];
        let at = me.id;
        let notices = me.process.qjs_host_notices()?;
        let notices = engine_text(&notices, "the engine's notices")?;
        for line in notices.split('\n').filter(|l| !l.is_empty()) {
            let effect = notice::judge(&self.reg, at, line)?;
            self.apply(i, effect)?;
        }
        Ok(())
    }

    /// The solving root: the first solving instance seated, whose document is the session's `@RESULT`. Instances
    /// are only ever appended, so it keeps its index, gone or not.
    fn solving_root(&self) -> Option<usize> {
        self.instances.iter().position(|x| !x.observed)
    }

    fn index_of(&self, id: InstanceId) -> usize {
        self.instances
            .iter()
            .position(|x| x.id == id)
            .unwrap_or_else(|| {
                panic!("the registry holds instance {id:?}, which the session does not")
            })
    }

    /// The instance other than `from` holding the document `target`, among the instances of `from`'s role. A
    /// browsing context group never mixes roles and no WindowProxy reaches across groups, so a name of the other
    /// role's world is one no document of the asker's world accounts for.
    fn peer_holder(&self, from: InstanceId, target: &str) -> Option<InstanceId> {
        self.reg
            .holder_in(self.reg.group(from)?, target)
            .filter(|&t| t != from)
    }

    fn apply(&mut self, i: usize, effect: Effect) -> Result<(), EngineFailure> {
        match effect {
            Effect::None => Ok(()),
            Effect::Create(c) => self.provision(i, *c),
            Effect::Child(c) => self.child(i, *c),
            Effect::Open(o) => self.open(i, *o),
            Effect::Seed(r) => {
                self.route_seed(i, *r);
                Ok(())
            }
            Effect::Post {
                record,
                target,
                world,
                marks,
                sender,
                clock,
            } => {
                self.crossed(i, &world);
                self.route(i, &record, &target, &marks, &sender, clock);
                Ok(())
            }
            Effect::Activation {
                record,
                target,
                world,
                marks,
                sender,
                child,
                activated,
                clock,
            } => {
                self.crossed(i, &world);
                if let Err(token) = self.activation_admitted(i, &target, &child, &activated) {
                    declined(&format!("useractivation.notify -> {target}"), token);
                    return Ok(());
                }
                self.route(i, &record, &target, &marks, &sender, clock);
                Ok(())
            }
            Effect::HistoryEntry(kept) => self.history_entry(i, kept),
            Effect::HistoryStep { step, delta, url } => self.history_step(i, step, delta, &url),
            Effect::HistoryLoad {
                handling,
                document,
                url,
            } => self.page_loaded(i, handling, document, &url),
            Effect::HistoryGo(delta) => self.page_traverses(i, delta),
            Effect::HistoryLeave { handling, document } => self.page_left(i, handling, &document),
            Effect::UnloadChecked { canceled } => self.unload_checked(i, canceled),
            Effect::NavigationRestart => self.restart_navigation(i),
            Effect::ProofRan => self.proof_ran(i),
            Effect::ClipboardWrite(on, text) => {
                self.clipboard_write(i, on, &text);
                Ok(())
            }
            Effect::ContextMenu(place) => {
                self.open_menu(i, place);
                Ok(())
            }
            Effect::Cursor(record) => self.page_cursor(i, &record),
            Effect::QuitChecked { canceled } => self.quit_checked(i, canceled),
            Effect::UnloadDone => self.unload_done(i),
            Effect::PersonAct(n) => self.relay_person_act(i, n),
            Effect::WorldGone(world) => {
                self.instances[i].crossed.remove(&world);
                // Broadcast: the sender does not track which peers a flow reached, and releasing a world with no
                // segment is a no-op (main.c's qjs_world_gone).
                for (k, x) in self.instances.iter_mut().enumerate() {
                    if k != i && !x.state.ended() {
                        x.inbox.push(Delivery::WorldGone(world.clone()));
                    }
                }
                Ok(())
            }
            Effect::RemoteAnswer {
                token,
                world,
                marks,
                clock,
                completion,
            } => {
                let from = self.instances[i].id;
                let Some(h) = self.operations.of(&token, from) else {
                    return Err(EngineFailure(format!(
                        "a remoteop.answer names the token {token}, which this zone did not hand this instance"
                    )));
                };
                // One timeline answers one question once: the answering flow spends the token as it answers.
                refuse_unless(
                    !h.by.contains(&world),
                    format!("the timeline {world} answered the operation {token} twice"),
                )?;
                // The person's instance runs one timeline of each document, so the person's operation has one
                // completion, which the answer record keeps where it means the same in every instance.
                if h.answerer == Answerer::Person {
                    refuse_unless(
                        h.by.is_empty(),
                        format!(
                            "a second timeline ({world}) answered the person's operation {token}, and the person's world does not fork"
                        ),
                    )?;
                    if operations::completion_portable(&completion) {
                        let op = operations::OperationAct::of(&h.record);
                        self.zone.record.keep_completion(&op, &completion);
                    }
                }
                h.by.push(world.clone());
                let (asker, req) = (h.asker, h.req);
                self.crossed(i, &world);
                self.deliver(
                    asker,
                    Delivery::Answer {
                        req,
                        world,
                        marks,
                        sent: Some(clock),
                        completion,
                    },
                );
                Ok(())
            }
            Effect::RemoteExhausted(token) => {
                let from = self.instances[i].id;
                refuse_unless(
                    self.operations.of(&token, from).is_some(),
                    format!(
                        "a remoteop.exhausted names the token {token}, which this zone did not hand this instance"
                    ),
                )?;
                let h = self
                    .operations
                    .spend(&token)
                    .expect("the token was just found");
                self.deliver(h.asker, Delivery::Exhausted(h.req));
                Ok(())
            }
            Effect::RemoteRetracted(token) => {
                // The performing instance parked holding the operation: it is asked again, of the instance that
                // holds its document now.
                let from = self.instances[i].id;
                refuse_unless(
                    self.operations.of(&token, from).is_some(),
                    format!(
                        "a remoteop.retracted names the token {token}, which this zone did not hand this instance"
                    ),
                )?;
                let h = self
                    .operations
                    .take(&token)
                    .expect("the token was just found");
                let a = self.index_of(h.asker);
                if self.instances[a].state.ended() {
                    return Ok(());
                }
                // The asker answers for its own ask: a failure there is its, never the retracting instance's.
                if let Err(f) = self.ask_operation(a, h.req, &h.asker_doc, &h.record, h.clock) {
                    self.fail_instance(a, f);
                }
                Ok(())
            }
            Effect::WorldParked(vector) => {
                // Written at one site, inside the park the zone asked for (qjs_request_park).
                refuse_unless(
                    self.instances[i].parking,
                    format!(
                        "a world.parked notice ({vector}) arrived outside a park this zone asked for"
                    ),
                )?;
                self.parked_worlds.push((self.instances[i].id, vector));
                Ok(())
            }
        }
    }

    /// HTML §6.4.2's activation notification for an ancestor instance `i` does not hold, judged against the zone's
    /// frame-tree record (Registry::activation_ancestor) and, in the person's world, against the presses the zone
    /// handed `activated`, one routed activation per ancestor for each activation triggering input event: only
    /// the person's input in a descendant activates an ancestor, as Chromium's browser process propagates a
    /// frame's activation through the frame tree it holds. Err is the refusal token.
    fn activation_admitted(
        &mut self,
        i: usize,
        target: &str,
        child: &str,
        activated: &str,
    ) -> Result<(), &'static str> {
        let from = self.instances[i].id;
        self.reg
            .activation_ancestor(from, target, child, activated)?;
        if self.reg.role(from) == Role::Solving {
            return Ok(());
        }
        let p = self
            .view
            .as_mut()
            .and_then(|v| v.presses.get_mut(activated))
            .ok_or("blocked-activation:no-person-press")?;
        let routed = p.routed.entry(target.to_owned()).or_default();
        if *routed >= p.events {
            return Err("blocked-activation:no-person-press");
        }
        *routed += 1;
        Ok(())
    }

    /// A record crossing instances (HTML §9.3.3 Posting messages, §6.4.2's activation notification, §7.5.8's load
    /// report): it is judged by the one firing rule under the sending document's record and the sending timeline's
    /// marks, and routed whole to the instance holding the target, due a latency after the posting flow's point on
    /// the cluster's line (reply-schedule.js's replyPeerDue).
    fn route(
        &mut self,
        i: usize,
        record: &str,
        target: &str,
        marks: &str,
        sender: &str,
        clock: u64,
    ) {
        let verb = record
            .split('\t')
            .next()
            .expect("a split yields a first field");
        let what = format!("{verb} -> {target}");
        let named = self.named_by(self.instances[i].id, target);
        if let Some(held) = self.loading.get_mut(&named) {
            held.push(HeldPost {
                from: self.instances[i].id,
                record: record.to_owned(),
                marks: marks.to_owned(),
                sender: sender.to_owned(),
                clock,
            });
            return;
        }
        if let Some(why) = self.unmade.get(&named) {
            declined(&what, why);
            return;
        }
        let from = self.instances[i].id;
        let Some(to) = self.peer_holder(from, target) else {
            declined(&what, "blocked-asker:target-unprovisioned");
            return;
        };
        let Some(sent) = self.reg.asker(from, sender) else {
            declined(&what, "blocked-asker:asker-unprovisioned");
            return;
        };
        let t = self.index_of(to);
        match self.instances[t].state {
            State::Done => {
                declined(&what, "the target's instance has finished its frontier");
                return;
            }
            State::Parked => {
                declined(&what, "the target's instance was written down");
                return;
            }
            State::Gone => {
                declined(&what, "the target's instance is gone");
                return;
            }
            State::Running | State::Stalled => {}
        }
        let target_origin = serialized_origin(
            self.reg
                .origin(to)
                .expect("the registry holds the target's instance"),
        );
        let marks = Marks::of_word(marks).expect("notice.rs judged the post's marks word");
        match self.zone.policy.decide_cross_document(
            self.reg.role(from),
            &target_origin,
            marks,
            sent.record.record,
        ) {
            Err(e) => {
                declined(
                    &what,
                    &format!("the zone's URL parser refuses {target_origin}: {e}"),
                );
                return;
            }
            Ok(d) => {
                if let Some(token) = cross_document_refusal(&d) {
                    declined(&what, &token);
                    return;
                }
            }
        }
        // A port message reaches only the instance the zone's registry holds the pair's other end in. A post's
        // shipped pairs are registered as it is routed: a pair already held between two other instances is a
        // second claim on it, and the post is declined. A disentangle (HTML §9.4.4) ends the pair in the registry
        // as it is routed, so neither end's later message crosses. Only a `windowproxy.post` transfers ports; an
        // activation notice, a load report or a child size ships none.
        let shipped = match verb {
            "messageport.post" | "messageport.close" => {
                let pair = record
                    .split('\t')
                    .nth(4)
                    .expect("notice.rs judged the record's pair");
                let held = self.port_pairs.get(pair).copied();
                if !held.is_some_and(|(a, b)| (a, b) == (from, to) || (b, a) == (from, to)) {
                    declined(&what, "blocked-asker:port-pair-unheld");
                    return;
                }
                if verb == "messageport.close" {
                    self.port_pairs.remove(pair);
                }
                Vec::new()
            }
            "windowproxy.post" => {
                notice::post_ports(record).expect("notice.rs judged the post's ports field")
            }
            "windowproxy.resize" => {
                // HTML §15.3.2's size reaches a child only from the instance holding its container document, by
                // the zone's frame tree, asked here because a created child is seated only when its load ends.
                let container = record
                    .split('\t')
                    .nth(4)
                    .expect("notice.rs judged the record's container field");
                let held = self.reg.asker(from, container).is_some();
                if !held || self.reg.container_of(from, target) != Some(container) {
                    declined(&what, "blocked-asker:not-container");
                    return;
                }
                Vec::new()
            }
            "useractivation.notify" | "windowproxy.load" => Vec::new(),
            _ => unreachable!(
                "route was handed a {verb} record, which notice.rs routes no effect of"
            ),
        };
        let ends = (from, to);
        if shipped
            .iter()
            .any(|p| p.entangled && self.port_pairs.get(&p.pair).is_some_and(|e| *e != ends))
        {
            declined(&what, "blocked-asker:port-pair-claimed");
            return;
        }
        for p in shipped.iter().filter(|p| p.entangled) {
            self.port_pairs.insert(p.pair.clone(), ends);
        }
        let due = i128::from(self.instances[i].path_origin)
            + i128::from(clock)
            + i128::from(PEER_RECORD_LATENCY_WORK)
            - i128::from(self.instances[t].path_origin);
        let due = i64::try_from(due).expect("a due point on the cluster's line fits i64");
        let stamp = self.instances[i].stamp.clone();
        let x = &mut self.instances[t];
        x.inbox.push(Delivery::Route {
            record: record.to_owned(),
            stamp: stamp.clone(),
            due,
            sent: clock,
        });
        if x.state == State::Stalled {
            x.state = State::Running;
        }
        eprintln!(
            "[host] @ROUTED {}",
            serde_json::json!({"from": from.0, "to": to.0, "target": target, "senderOrigin": stamp, "due": due,
                "ports": shipped.len()})
        );
    }

    /// `d` written into instance `to` before its next step, which a stalled instance is woken for.
    fn deliver(&mut self, to: InstanceId, d: Delivery) {
        let t = self.index_of(to);
        let x = &mut self.instances[t];
        if x.state.ended() {
            return;
        }
        x.inbox.push(d);
        if x.state == State::Stalled {
            x.state = State::Running;
        }
        if x.close == Close::Rested {
            x.close = Close::Running;
        }
    }

    /// A cross-agent operation instance `i`'s document `asker` asked by rendezvous `req`, read as input and
    /// routed to the instance holding its target, judged by the one firing rule as a post is. A refusal is a
    /// decline, which the asking flow forks into a waiting arm and a failure arm. Synchronous reads suspend the
    /// asking flow only: the performing instance answers by running a program on its own frontier, and every
    /// completion arrives through its notices.
    /// Answers whether the zone refused the operation at once.
    fn ask_operation(
        &mut self,
        i: usize,
        req: u32,
        asker: &str,
        op: &str,
        clock: u64,
    ) -> Result<bool, EngineFailure> {
        let from = self.instances[i].id;
        // The asking instance lists an operation every step until a peer timeline answers it; the zone already
        // holds one it handed. Steps run concurrently, so a listing can cross the exhaustion that spent its token:
        // the asker hears the answers and the exhaustion at its next step, and the operation is not performed again.
        let token = operations::Table::token(from, req);
        if self.operations.holds(&token) || self.operations.spent(&token) {
            return Ok(false);
        }
        let verb = op.split('\t').next().unwrap_or(op);
        let what = format!("{verb} rendezvous {req}");
        let refuse = |s: &mut Session, why: &str| -> Result<bool, EngineFailure> {
            declined(&what, why);
            s.instances[i]
                .process
                .qjs_host_decline(req, why.as_bytes())
                .map(|_| true)
        };
        let o = match operations::parse(op) {
            Ok(o) => o,
            Err(why) => return refuse(self, &why),
        };
        let Some(marks) = Marks::of_word(o.marks) else {
            return Err(EngineFailure(format!(
                "an operation's marks are not the word engine_record_head writes: {op:?}"
            )));
        };
        self.crossed(i, o.world);
        let Some(asked) = self.reg.asker(from, asker).map(|s| s.record.record) else {
            return refuse(self, "blocked-asker:asker-unprovisioned");
        };
        notice::stated_marks(&self.reg, from, Stated::Act, marks, &[asked], op)?;
        let named = self.named_by(from, o.target);
        if let Some(why) = self.unmade.get(&named).cloned() {
            return refuse(self, &why);
        }
        // A child whose load is out is asked once its document is seated or refused.
        if self.loading.contains_key(&named) {
            return Ok(false);
        }
        let Some(to) = self.peer_holder(from, o.target) else {
            return refuse(self, "blocked-asker:target-unprovisioned");
        };
        let target_origin = serialized_origin(
            self.reg
                .origin(to)
                .expect("the registry holds the target's instance"),
        );
        let d = match self.zone.policy.decide_cross_document(
            self.reg.role(from),
            &target_origin,
            marks,
            asked,
        ) {
            Err(e) => {
                return refuse(
                    self,
                    &format!("the zone's URL parser refuses {target_origin}: {e}"),
                );
            }
            Ok(d) => d,
        };
        // The tool's operation identical to one the person's instance asked is answered from the person's
        // completion, as fetch.rs answers the tool's act from the person's record, and is never performed; one
        // identical to the person's operation still being answered waits for it, listed again at the next step.
        if d.answerer == Answerer::Tool {
            let identity = operations::OperationAct::of(op);
            if let Some(completion) = self.zone.record.completion_for(&identity, Answerer::Tool) {
                self.operations.serve(token.clone());
                eprintln!(
                    "[host] @SERVED {}",
                    serde_json::json!({"from": from.0, "token": token, "verb": o.verb, "target": o.target})
                );
                self.deliver(
                    from,
                    Delivery::Answer {
                        req,
                        world: ZONE_ANSWER.to_owned(),
                        marks: ZONE_ANSWER.to_owned(),
                        sent: None,
                        completion,
                    },
                );
                return Ok(false);
            }
            if self.operations.person_answering(&identity) {
                return Ok(false);
            }
        }
        let t = self.index_of(to);
        match self.instances[t].state {
            State::Done => return refuse(self, "the target's instance has finished its frontier"),
            State::Parked => return refuse(self, "the target's instance was written down"),
            State::Gone => return refuse(self, "the target's instance is gone"),
            State::Running | State::Stalled => {}
        }
        // An instance writing its frontier down hands back what it holds (remoteop.retracted) and takes nothing
        // new: the asking flow stays suspended on the operation, which its own park records.
        if self.instances[t].parking {
            return Ok(false);
        }
        if let Some(token) = cross_document_refusal(&d) {
            return refuse(self, &token);
        }
        self.operations.hand(
            token.clone(),
            Handed {
                asker: from,
                req,
                asker_doc: asker.to_owned(),
                record: op.to_owned(),
                performer: to,
                answerer: d.answerer,
                by: Vec::new(),
                clock,
            },
        );
        // Due a latency after the asking flow's point on the cluster's line, as a routed record is (route).
        let due = i128::from(self.instances[i].path_origin)
            + i128::from(clock)
            + i128::from(PEER_RECORD_LATENCY_WORK)
            - i128::from(self.instances[t].path_origin);
        let due = i64::try_from(due).expect("a due point on the cluster's line fits i64");
        eprintln!(
            "[host] @PERFORM {}",
            serde_json::json!({"from": from.0, "to": to.0, "token": token, "verb": o.verb, "target": o.target,
                               "world": o.world, "due": due})
        );
        self.deliver(
            to,
            Delivery::Perform {
                token,
                record: op.to_owned(),
                due,
                sent: clock,
            },
        );
        Ok(false)
    }

    fn refuse_create(&mut self, child: Named, what: &str, reason: String) {
        declined(what, &reason);
        self.unmade.insert(child, reason);
    }

    /// The document instance `at`'s group names `name`.
    fn named_by(&self, at: InstanceId, name: &str) -> Named {
        let group = self
            .reg
            .group(at)
            .expect("the registry holds an instance that names a document");
        (group, name.to_owned())
    }

    /// Whether a navigable notice names a document the zone already provisions, loads or refused, at
    /// `address`: solver/world.c's world_mint_doc re-mints a creation's name in every timeline whose history
    /// made it, so the first notice serves them all. One at another address is two documents claiming one name,
    /// refused. Records the address of a name not yet held.
    fn name_held(&mut self, what: &str, role: &str, name: &Named, address: &str) -> bool {
        match self.addresses.get(name) {
            None => {
                self.addresses.insert(name.clone(), address.to_owned());
                false
            }
            Some(first) => {
                if first != address {
                    declined(what, &format!("blocked-asker:{role}-readdressed"));
                }
                true
            }
        }
    }

    /// A route instance `i`'s page declared (solver/route_seed.h), put on the frontier as a new top-level
    /// document in a solving instance, at the issuer's site. Its load is the tool's act, whichever world declared
    /// it: the page changed its URL and loaded nothing, so the zone composes the request a person typing the
    /// address would send (`seed_request`) under the solving role and the tool as actor, and the egress decision
    /// records it and sends it only where the person widened the origin, or answers it from the person's
    /// identical act. It is a row until Level 1 picks it (`load_route`): a page that declares routes for ever fills a
    /// list. A page's repeat is not deduplicated: Level 1 ranks it by what its address newly produced. A finding's claim is
    /// asked of its server once, whatever it answered: the answer re-runs the same searches, and one that claims again
    /// asks what this request answered.
    fn route_seed(&mut self, i: usize, r: RouteSeed) {
        let address = r.address.to_string();
        let claim = r.finding.map(|f| (origin_serialization(&r.address), f));
        if let Some(c) = &claim
            && self.claims.insert(c.clone(), false).is_some()
        {
            declined(
                &format!("document.seed {address}"),
                &format!("claim-asked:{}", c.1),
            );
            return;
        }
        // The tool reached the document, so its record is driven: none of its acts re-executes the person's world.
        let record = join(
            r.issuer.record,
            DocRecord {
                reach: r.provenance,
                driven: true,
                pinned: r.pinned == Pinned::Pinned,
            },
        );
        if self.instances[i].observed && claim.is_none() {
            self.person_pages.insert(address.clone());
            self.person_on.insert(self.instances[i].id, address.clone());
        }
        self.routes_declared += 1;
        self.waiting_routes.insert(
            self.routes_declared,
            WaitingRoute {
                from: self.instances[i].id,
                issuer: r.issuer.name,
                site: level1::site(&origin_of_url(&r.address)),
                address,
                provenance: r.provenance,
                driven: r.driven,
                pinned: r.pinned,
                record,
                claim,
                chain: None,
            },
        );
    }

    /// Loads the writer's page of each chain across pages the store proposes (apiclient_zone::state_chain), in an instance
    /// that is told which pages use what it stores: a run of the writer's page, then of the reader's. Both loads are the
    /// person's own, answered from their records, so nothing is sent.
    fn join_chains(&mut self) {
        for x in &mut self.instances {
            if x.state.ended()
                && let Some(p) = x.chain.take()
            {
                self.store.chains.ended(&p);
            }
        }
        if self.stopping() {
            return;
        }
        let zone = &self.zone;
        let held = |page: &str| zone.navigation(page).is_some_and(|n| n.person.is_some());
        for p in self.store.chains.proposals(held) {
            let url = Url::parse(&p.writer, None).expect("a page the zone loaded has a URL");
            let from = self
                .instances
                .iter()
                .find(|x| !x.observed && x.url.split('#').next() == Some(&p.writer))
                .map_or(InstanceId(0), |x| x.id);
            self.routes_declared += 1;
            self.waiting_routes.insert(
                self.routes_declared,
                WaitingRoute {
                    from,
                    issuer: "chain".to_owned(),
                    site: level1::site(&origin_of_url(&url)),
                    address: p.writer.clone(),
                    provenance: Reach::Derived,
                    driven: Driven::Driven,
                    pinned: Pinned::Unpinned,
                    record: DocRecord {
                        reach: Reach::Derived,
                        driven: true,
                        pinned: false,
                    },
                    claim: None,
                    chain: Some(p),
                },
            );
        }
    }

    /// `p`'s readers as solver/state_chain.h's state_chain_set_readers takes them.
    fn readers_text(&self, p: &Proposal) -> String {
        let mut text = String::new();
        for (name, page) in &p.reads {
            // A name is the engine's word, and neither separator is in the one a read spells.
            if name.contains(['\t', '\n']) {
                continue;
            }
            text += &format!("R\t{name}\t{page}\n");
            let seen = self.seen_as(page).unwrap_or_default();
            for l in seen.lines() {
                text += &format!("H\t{l}\n");
            }
        }
        text
    }

    /// The waiting routes Level 1 may pick, as its candidates. One whose document is loading, or has an instance whose
    /// frontier is not done, waits for it: that instance explores what a second load of the address would. One load of
    /// a site is out at a time, since a document whose load is out is the site's unserved document being served.
    /// None is loaded while the system is short of room (process.rs's room_is_short): one more instance would end another.
    /// `left` asks for the pages the person left, which wait as the instances that solve such pages do (`stage`).
    fn route_candidates(&self, left: bool) -> Vec<level1::Candidate> {
        if self.stopping() || room_is_short(&self.limits.tier) {
            return Vec::new();
        }
        let loading: Vec<&str> = self
            .waiting
            .values()
            .filter_map(|t| match t {
                Then::Route { site, .. } => Some(site.as_str()),
                _ => None,
            })
            .collect();
        self.waiting_routes
            .iter()
            .map(|(&n, r)| {
                let document = self.route_landed.get(&r.address).unwrap_or(&r.address);
                (n, r, document)
            })
            .filter(|(_, r, document)| {
                // A chain's run goes on where no other instance of its page does.
                self.solves_behind(&r.address, r.chain.as_ref()) == left
                    && !loading.contains(&r.site.as_str())
                    && (r.chain.is_some()
                        || !self.instances.iter().any(|x| {
                            !x.observed && !x.state.ended() && !x.ends && x.url == **document
                        }))
            })
            .map(|(n, r, document)| level1::Candidate {
                site: r.site.clone(),
                address: document.clone(),
                pick: Pick::Load(n),
            })
            .collect()
    }

    /// The load of waiting route `n`, which Level 1 picked: its request put to the egress decision.
    fn load_route(&mut self, n: u64) {
        let r = self
            .waiting_routes
            .remove(&n)
            .expect("a picked route is one still waiting");
        let name = self.route_name(&r.address);
        // A claimed address is asked for as the attack opens it. The person's own load of a page is made again as it was, so
        // its record answers it and nothing is sent; any other page is asked for as a person typing its address does.
        let person = self
            .zone
            .navigation(&r.address)
            .and_then(|n| n.person.clone());
        let (ask, mut request) = match person {
            _ if r.claim.is_some() => (
                RouteAsk::Outside,
                pay::outside_request(&r.address, "document"),
            ),
            Some(p) if p.client.is_some() => (RouteAsk::Navigated, p),
            Some(p) => (RouteAsk::Typed, p),
            None => (
                RouteAsk::Typed,
                pay::seed_request(&r.address, CacheMode::Default, Source::default()),
            ),
        };
        request.provenance = r.provenance;
        request.driven = r.driven;
        request.pinned = r.pinned;
        request.actor = Actor::Tool;
        request.asker = Role::Solving.into();
        request.asks_redirects = false;
        request.not_before = Instant::now();
        let id = self.zone.begin(&mut self.net, request, None);
        eprintln!(
            "[host] @ROUTESEED {}",
            serde_json::json!({"from": r.from.0, "issuer": r.issuer, "address": r.address,
                               "document": name, "fetch": id.number(), "ask": format!("{ask:?}")})
        );
        self.waiting.insert(
            id,
            Then::Route {
                site: r.site,
                name,
                address: r.address,
                record: r.record,
                claim: r.claim,
                ask,
                chain: r.chain,
            },
        );
    }

    /// The name of the next route document at `address`: `r`, the first sixteen hex digits of the address's
    /// SHA-256, `-` and how many came before it this session, so a park residue is kept under the address it
    /// is about and never under a position in this session's stream. It holds no `.`, so it names a root.
    fn route_name(&mut self, address: &str) -> String {
        let digest = Sha256::digest(address.as_bytes());
        let hex: String = digest[..8].iter().map(|b| format!("{b:02x}")).collect();
        let k = self.routes.entry(address.to_owned()).or_insert(0);
        *k += 1;
        format!("r{hex}-{k}")
    }

    /// The digest of everything a route's instance runs `doc` from: its address, marks, referrer and reply, how it was
    /// asked for, and the cookies its script sees.
    fn route_start(&mut self, doc: &pay::SeedDocument) -> [u8; 32] {
        let cookies = self.zone.document_view_pairs(&doc.url, true);
        let marks = format!("{:?} {} {:?}", doc.record.record, doc.outside, doc.chain);
        let mut h = Sha256::new();
        for part in [
            doc.url.as_bytes(),
            marks.as_bytes(),
            doc.referrer.as_deref().unwrap_or_default().as_bytes(),
            &doc.header_block,
            &doc.body,
            cookies.as_bytes(),
        ] {
            h.update((part.len() as u64).to_le_bytes());
            h.update(part);
        }
        h.finalize().into()
    }

    /// A route's load ended with `outcome`: its document seated as a new solving root, or the refusal recorded.
    fn seat_route(
        &mut self,
        name: &str,
        address: &str,
        record: DocRecord,
        claim: Option<(String, Identity)>,
        (ask, chain): (RouteAsk, Option<Proposal>),
        outcome: Outcome,
    ) -> Result<(), EngineFailure> {
        if let (Some(c), Outcome::Declined(_)) = (claim, &outcome) {
            self.claims.insert(c, true);
        }
        let referrer = match &outcome {
            Outcome::Response(r) => r.referrer.clone(),
            _ => String::new(),
        };
        match pay::loaded_document(address, name, record, outcome) {
            Ok(mut doc) => {
                doc.referrer = (ask == RouteAsk::Navigated).then_some(referrer);
                doc.outside = ask == RouteAsk::Outside;
                doc.chain = chain;
                let r = doc.record.clone();
                if r.url != address {
                    self.route_landed.insert(address.to_owned(), r.url.clone());
                }
                let start = self.route_start(&doc);
                if !self.routes_seated.insert(start) {
                    declined(&format!("document.seed {address}"), "seated-already");
                    return Ok(());
                }
                self.seat_root(&doc, r, Role::Solving, false)
            }
            Err(why) => {
                declined(&format!("document.seed {address}"), &why);
                Ok(())
            }
        }
    }

    /// A `navigable.child` of instance `i`: a child navigable its agent created and holds (HTML §7.3.1.3), seated
    /// with its initial about:blank (HTML §7.3.2.1: the creator's origin, no response, so §9.1 declares nothing)
    /// so the documents a navigation of it supersedes are known to be a child navigable's. Its creation sandboxing
    /// flag set and §9.5 policy are floored by the zone's record of the creator, as a peer child's are.
    fn child(&mut self, i: usize, c: Child) -> Result<(), EngineFailure> {
        let at = self.instances[i].id;
        let what = format!("navigable.child {}", c.child);
        let Some(creator) = self.reg.asker(at, &c.creator).cloned() else {
            declined(&what, "blocked-asker:creator-unprovisioned");
            return Ok(());
        };
        let named = self.named_by(at, &c.child);
        let record = join(
            creator.record.record,
            DocRecord {
                reach: c.provenance,
                driven: c.driven == Driven::Driven,
                pinned: c.pinned == Pinned::Pinned,
            },
        );
        if self.reg.reached_again(named.0, &c.child, record) || self.unmade.contains_key(&named) {
            return Ok(());
        }
        let origin = creator.record.origin.clone();
        let creator_policies = self
            .reg
            .policies(at, &c.creator)
            .expect("the zone answers the policies of a document it judged the creator");
        let inherited = container_floor(c.container_policy, &creator_policies, &origin);
        self.reg.seat(
            at,
            Seated {
                top_level_site: creator.top_level_site.clone(),
                record: DocumentRecord {
                    name: c.child,
                    url: "about:blank".to_owned(),
                    origin,
                    record,
                },
                sandbox: c.sandbox | creator.sandbox,
                navigable: Navigable::Child {
                    container: c.creator,
                    inherited,
                },
                declared: DeclaredPolicy::default(),
            },
        );
        Ok(())
    }

    /// A `navigable.open` of instance `i`: an auxiliary navigable its agent created and holds, recorded so a
    /// later navigation of it into a peer is bounded by the zone's record rather than the engine's word. Its
    /// initial about:blank document (HTML §7.3.2.1 Creating browsing contexts: the creator's origin) is seated
    /// in the creating instance under the record §7.3.1.7's rules compose from the creator's, with the opener
    /// HTML §7.3.2.1's create a new auxiliary browsing context and document gives it: the creator, or none.
    /// It reaches no other party, so no egress decision is asked: its navigation away is a fetch, judged under
    /// the creating instance's role as every load is.
    fn open(&mut self, i: usize, o: Open) -> Result<(), EngineFailure> {
        let at = self.instances[i].id;
        let what = format!("navigable.open {}", o.child);
        let Some(creator) = self.reg.asker(at, &o.creator).cloned() else {
            declined(&what, "blocked-asker:creator-unprovisioned");
            return Ok(());
        };
        if name_parent(&o.child) != Some(o.creator.as_str()) {
            declined(&what, "blocked-asker:child-not-minted");
            return Ok(());
        }
        let named = self.named_by(at, &o.child);
        let own = DocRecord {
            reach: o.provenance,
            driven: o.driven == Driven::Driven,
            pinned: o.pinned == Pinned::Pinned,
        };
        let composed = auxiliary(&creator, own, o.sandbox);
        let again = composed.is_some_and(|(r, _)| self.reg.reached_again(named.0, &o.child, r));
        if again || self.unmade.contains_key(&named) {
            return Ok(());
        }
        let allowed = Opener {
            doc: o.creator.clone(),
            origin: self.instances[i].stamp.clone(),
        };
        let opener = match opener_claim(&o.opener, Some(&allowed))? {
            Ok(opener) => opener,
            Err(token) => {
                self.refuse_create(named, &what, token.to_owned());
                return Ok(());
            }
        };
        let Some((record, sandbox)) = composed else {
            self.refuse_create(named, &what, "blocked-asker:child-sandboxed".to_owned());
            return Ok(());
        };
        let origin = creator.record.origin.clone();
        self.reg.seat(
            at,
            Seated {
                top_level_site: site_of_origin(&origin),
                record: DocumentRecord {
                    name: o.child,
                    url: "about:blank".to_owned(),
                    origin,
                    record,
                },
                sandbox,
                navigable: Navigable::TopLevel(opener.map(|(_, o)| o)),
                // HTML §7.3.2.1's initial about:blank has no response, so §9.5's policy declares nothing.
                declared: DeclaredPolicy::default(),
            },
        );
        Ok(())
    }

    /// A `navigable.create` of instance `i`: HTML §7.4.5's load of the child's address, made from the creating
    /// document, begun; its document is seated when the load ends (`provisioned`). Posts routed to the child
    /// meanwhile are held for it, and operations on it wait.
    fn provision(&mut self, i: usize, c: Create) -> Result<(), EngineFailure> {
        let at = self.instances[i].id;
        let what = format!("navigable.create {} {}", c.child, c.address);
        let named = self.named_by(at, &c.child);
        if self.name_held(&what, "child", &named, &c.address) {
            return Ok(());
        }
        let creator = self
            .reg
            .asker(at, &c.creator)
            .expect("notice.rs judged the creator a document of this instance")
            .clone();
        if c.parent == "u" {
            return self.provision_auxiliary(i, c, &creator, what);
        }
        // HTML §7.1.5: a child's creation sandboxing flag set holds its parent's active set, so the zone's record
        // of the creator is a floor under the engine's statement.
        let sandbox = c.sandbox | creator.sandbox;
        let container_policy = c
            .container_policy
            .expect("notice.rs pairs a child's parent with its container");
        let record = join(
            creator.record.record,
            DocRecord {
                reach: c.provenance,
                driven: c.driven == Driven::Driven,
                pinned: c.pinned == Pinned::Pinned,
            },
        );
        let policy = ReferrerPolicy::named(&c.referrer_policy)
            .unwrap_or(ReferrerPolicy::StrictOriginWhenCrossOrigin);
        // HTML §7.4.2.2 Beginning navigation's request for a child navigable, made from the creating document.
        // Named residual. Not covered: a `frame`, `object` or `embed` container, whose destination the create
        // record does not carry. Next diff: the container's destination on navigable_notice.h's create record.
        // Its absence shows as `Sec-Fetch-Dest: iframe` on a <frame>'s cross-origin load.
        let marks = (c.provenance, c.driven, c.pinned);
        if let Some(local) = &c.local {
            // The document's origin is opaque by its address or by its flags, which seat_child reads from the zone's
            // record (`sandbox`), and so is its agent cluster.
            let load = local_load(&c.address, local, &creator.record.url, policy);
            self.loading.insert(named.clone(), Vec::new());
            self.creating.insert(named, c.creator.clone());
            return self.provisioned(
                Provisioning {
                    at,
                    c,
                    creator,
                    sandbox,
                    policy: container_policy,
                    record,
                    what,
                },
                load,
            );
        }
        let request = navigation_request(
            &c.address,
            "iframe",
            &creator,
            policy,
            &c.post,
            marks,
            self.asker(at, c.clock),
        );
        let id = self
            .zone
            .begin(&mut self.net, request, Some(creator.top_level_site.clone()));
        self.loading.insert(named.clone(), Vec::new());
        self.creating.insert(named, c.creator.clone());
        self.waiting.insert(
            id,
            Then::Provision(Box::new(Provisioning {
                at,
                c,
                creator,
                sandbox,
                policy: container_policy,
                record,
                what,
            })),
        );
        Ok(())
    }

    /// A create with no parent: HTML §7.3.1.7's auxiliary navigable created at its destination, which the
    /// engine does only under `noopener` (core/frame/navigable.c), so in a new browsing context group
    /// (§7.3.1.2's create a new top-level traversable given a null opener). Its load is a top-level
    /// traversable's, made from the creating document, and its document is seated as one.
    fn provision_auxiliary(
        &mut self,
        i: usize,
        c: Create,
        creator: &Seated,
        what: String,
    ) -> Result<(), EngineFailure> {
        let at = self.instances[i].id;
        let named = self.named_by(at, &c.child);
        let allowed = Opener {
            doc: c.creator.clone(),
            origin: self.instances[i].stamp.clone(),
        };
        let opener = match opener_claim(&c.opener, Some(&allowed))? {
            Ok(opener) => opener,
            Err(token) => {
                self.refuse_create(named, &what, token.to_owned());
                return Ok(());
            }
        };
        // navigable.c states the group `new` exactly where it creates the navigable with a null opener.
        refuse_unless(
            (c.group == "new") == (c.opener == "N"),
            format!(
                "{what} states the group `{}` beside the opener {}",
                c.group, c.opener
            ),
        )?;
        let own = DocRecord {
            reach: c.provenance,
            driven: c.driven == Driven::Driven,
            pinned: c.pinned == Pinned::Pinned,
        };
        let Some((record, sandbox)) = auxiliary(creator, own, c.sandbox) else {
            self.refuse_create(named, &what, "blocked-asker:child-sandboxed".to_owned());
            return Ok(());
        };
        let group = if c.group == "new" {
            self.group_opened(at, &c.child)
        } else {
            self.reg
                .group(at)
                .expect("the registry holds the creating instance")
        };
        let policy = ReferrerPolicy::named(&c.referrer_policy)
            .unwrap_or(ReferrerPolicy::StrictOriginWhenCrossOrigin);
        let marks = (c.provenance, c.driven, c.pinned);
        let request = navigation_request(
            &c.address,
            "document",
            creator,
            policy,
            &c.post,
            marks,
            self.asker(at, c.clock),
        );
        // A top-level traversable's partition is its destination's own site.
        let id = self.zone.begin(&mut self.net, request, None);
        self.loading.insert(named, Vec::new());
        let referenced = opener.is_some();
        self.waiting.insert(
            id,
            Then::TopLevel(Box::new(TopLevel {
                at,
                document: c.child,
                address: c.address,
                group,
                opener,
                referenced,
                presented: false,
                record,
                sandbox,
                clock: c.clock,
                what,
            })),
        );
        Ok(())
    }

    /// A `navigable.navigate` or `navigable.swap` rendezvous `req` of instance `i`'s document `asker`: a
    /// top-level traversable's document another agent cluster hosts, from the response the zone holds for the
    /// load or from the zone's load of its address, answered `{"seated": <document>}` once seated or refused in
    /// the zone's words (core/frame/navigable_provision.h), and the engine moves its navigable only on the
    /// answer. Its record is the issuing document's (HTML §7.4.2.2's sourceDocument) and the navigable's joined
    /// with the record's marks, so it keeps every mark above it; its flags are the navigable's. A navigation
    /// keeps the browsing context, its group and its opener (HTML §7.2.2.4 Accessing related windows), as the
    /// zone recorded it, and the navigating instance's proxy names the document; HTML §7.1.3.2 Browsing context
    /// group switches due to opener policy builds it in a new group with no opener, and nothing names it. An arm
    /// forked while the rendezvous was out asks again under the same document name (solver/engine.c re-issues an
    /// unanswered rendezvous at a fork), and is answered from the one provisioning.
    fn provision_top_level(
        &mut self,
        i: usize,
        req: u32,
        asker: &str,
        p: Provision,
    ) -> Result<(), EngineFailure> {
        let at = self.instances[i].id;
        let verb = if p.swap {
            "navigable.swap"
        } else {
            "navigable.navigate"
        };
        let what = format!("{verb} {} {}", p.document, p.address);
        let refused = |why: &str| {
            declined(&what, why);
            Err(why.to_owned())
        };
        let doc = p.document.as_str();
        if self.reg.asker(at, asker).is_none() {
            let r = refused("blocked-asker:asker-unprovisioned");
            self.answer_provision(at, req, doc, r);
            return Ok(());
        }
        let Some(issuer) = self.reg.asker(at, &p.issuer).cloned() else {
            let r = refused("blocked-asker:issuer-unprovisioned");
            self.answer_provision(at, req, doc, r);
            return Ok(());
        };
        let m = Marks {
            provenance: p.provenance,
            driven: p.driven,
            pinned: p.pinned,
        };
        notice::stated_marks(
            &self.reg,
            at,
            Stated::Document,
            m,
            &[issuer.record.record],
            &what,
        )?;
        let Some(outgoing) = name_parent(doc) else {
            let r = refused("blocked-asker:document-not-minted");
            self.answer_provision(at, req, doc, r);
            return Ok(());
        };
        let named = self.named_by(at, doc);
        let left = self.named_by(at, outgoing);
        if let Some(why) = self.unmade.get(&left).cloned() {
            let r = refused(&why);
            self.answer_provision(at, req, doc, r);
            return Ok(());
        }
        let Some(nav) = self.reg.asker(at, outgoing).cloned() else {
            let r = refused("blocked-asker:navigable-unprovisioned");
            self.answer_provision(at, req, doc, r);
            return Ok(());
        };
        if self.name_held(&what, "document", &named, &p.address) {
            if self.addresses.get(&named) != Some(&p.address) {
                let r = Err("blocked-asker:document-readdressed".to_owned());
                self.answer_provision(at, req, doc, r);
            } else if self.loading.contains_key(&named) {
                self.provision_askers
                    .entry(named)
                    .or_default()
                    .push((at, req));
            } else {
                let outcome = self.provisioned_outcome(&named);
                self.answer_provision(at, req, doc, outcome);
            }
            return Ok(());
        }
        // The zone's own record of the outgoing document says whether its navigable is nested, and the engine's
        // nesting fields must agree with it.
        match (&nav.navigable, p.nesting.is_some()) {
            (Navigable::Child { .. }, true) => {
                return self.provision_nested(at, req, p, issuer, nav, what);
            }
            (Navigable::TopLevel(_), false) => {}
            _ => {
                let r = refused("blocked-asker:nesting-misstated");
                self.answer_provision(at, req, doc, r);
                return Ok(());
            }
        }
        let opener = if p.swap {
            // §7.3.2.3 creates the new browsing context with a null opener: a swap severs it.
            refuse_unless(
                p.opener == "N",
                format!("{what} claims the opener {}", p.opener),
            )?;
            None
        } else {
            let allowed = match self.reg.opener_of(at, &p.document) {
                Ok(a) => a,
                Err(token) => {
                    self.refuse_create(named, &what, token.to_owned());
                    self.answer_provision(at, req, &p.document, Err(token.to_owned()));
                    return Ok(());
                }
            };
            match opener_claim(&p.opener, allowed.as_ref())? {
                Ok(o) => o,
                Err(token) => {
                    self.refuse_create(named, &what, token.to_owned());
                    self.answer_provision(at, req, &p.document, Err(token.to_owned()));
                    return Ok(());
                }
            }
        };
        let record = join(
            join(issuer.record.record, nav.record.record),
            DocRecord {
                reach: p.provenance,
                driven: p.driven == Driven::Driven,
                pinned: p.pinned == Pinned::Pinned,
            },
        );
        let group = if p.swap {
            self.group_opened(at, &p.document)
        } else {
            self.reg
                .group(at)
                .expect("the registry holds the navigating instance")
        };
        // The zone's own record says whose navigable the outgoing document is of: the page's, or a popup's.
        let presented = self.view.as_ref().is_some_and(|v| {
            v.root == Some(at)
                && v.page
                    .as_ref()
                    .and_then(|page| self.reg.asker(at, page))
                    .is_some_and(|page| page.record.name == nav.record.name)
        });
        // Named residual. Not covered: the initiator's policy container the record carries reaches a top-level
        // document as none (top_level_facts). Next diff hands it to that document's facts. Its absence shows as
        // a top-level local-scheme document another instance seats answering with no CSP its initiator's
        // container holds.
        let t = TopLevel {
            at,
            document: p.document.clone(),
            address: p.address.clone(),
            group,
            opener,
            referenced: !p.swap,
            presented,
            record,
            // HTML §7.1.5: the engine's statement can only add flags to the zone's record of the navigable.
            sandbox: nav.sandbox | p.sandbox,
            clock: p.clock,
            what,
        };
        self.loading.insert(named.clone(), Vec::new());
        self.provision_askers
            .entry(named.clone())
            .or_default()
            .push((at, req));
        let Some(token) = p.held else {
            // HTML §7.4.2.2's request for a top-level traversable, made from the issuing document under the
            // default referrer policy, its partition the destination's own site.
            // Named residual. Not covered: the issuing document's own referrer policy (a `Referrer-Policy`
            // header or a `<meta name=referrer>`), which the provision record does not carry. Next diff: the
            // issuer's policy container's referrer policy on navigable_notice.h's provision record. Its absence
            // shows as a full-URL `Referer` on a peer navigation from a page whose policy is `no-referrer`.
            let request = navigation_request(
                &p.address,
                "document",
                &issuer,
                ReferrerPolicy::StrictOriginWhenCrossOrigin,
                &p.post,
                (p.provenance, p.driven, p.pinned),
                self.asker(at, p.clock),
            );
            let id = self.zone.begin(&mut self.net, request, None);
            self.waiting.insert(id, Then::TopLevel(Box::new(t)));
            return Ok(());
        };
        // A held token names a response the zone fetched for this instance's own §7.4.5 load and judged then
        // (requests.rs), so that response is the load and no decision is asked again; every arm that shares the
        // send is seated from it.
        let Some(r) = self.held.get(at, &token, &p.address) else {
            self.refuse_create(
                named.clone(),
                &t.what,
                "blocked-asker:held-response-unknown".to_owned(),
            );
            return self.seated_or_refused(&named);
        };
        let load = Load::Loaded {
            url: r.url.clone(),
            headers: r.headers.clone(),
            body: r.body.clone(),
            referrer: r.referrer.clone(),
        };
        self.top_level_loaded(t, load)
    }
    /// A `navigable.navigate` rendezvous `req` of instance `at` for a nested navigable (`nav` the zone's record
    /// of its outgoing document, a child navigable's): its document is seated as HTML §7.3.1.3's create seats a
    /// cross-origin child's (`provisioned`), under the record of its parent's document, the container's, with
    /// the facts the navigating instance computed where the container is. A child navigable has no opener
    /// (HTML §7.2.2.4). The load is HTML §7.4.2.2's request for a child navigable, made from the issuing
    /// document, partitioned by the parent's top-level site.
    /// The child's instance is created with the initiator's policy container the record carries (HTML §7.1.7's
    /// determine navigation params policy container reads it for a local-scheme response).
    fn provision_nested(
        &mut self,
        at: InstanceId,
        req: u32,
        p: Provision,
        issuer: Seated,
        nav: Seated,
        what: String,
    ) -> Result<(), EngineFailure> {
        let nesting = p
            .nesting
            .expect("provision_top_level routes only a nested record here");
        let doc = p.document.clone();
        let refuse = |s: &mut Self, why: &str| -> Result<(), EngineFailure> {
            declined(&what, why);
            s.answer_provision(at, req, &doc, Err(why.to_owned()));
            Ok(())
        };
        // HTML §7.3.1.3: a child navigable's parent is its container's node navigable for the navigable's life, so
        // the parent the engine states names the container document the zone recorded for it, a document of the
        // navigating instance.
        let Navigable::Child {
            container: recorded,
            ..
        } = &nav.navigable
        else {
            panic!("provision_top_level routed {what} here with a top-level traversable's record");
        };
        let stated = navigable_identity(&nesting.parent).ok().flatten();
        if stated.is_none_or(|(d, _)| d != *recorded) {
            return refuse(self, "blocked-asker:parent-misstated");
        }
        let Some(container) = self.reg.asker(at, recorded).cloned() else {
            return refuse(self, "blocked-asker:parent-unprovisioned");
        };
        if p.opener != "N" {
            return refuse(self, "blocked-asker:child-opener");
        }
        let record = join(
            join(issuer.record.record, nav.record.record),
            DocRecord {
                reach: p.provenance,
                driven: p.driven == Driven::Driven,
                pinned: p.pinned == Pinned::Pinned,
            },
        );
        let c = Create {
            child: doc.clone(),
            creator: recorded.clone(),
            address: p.address.clone(),
            top_level_url: nesting.top_level_url,
            csp: p.container.csp,
            csp_report_only: p.container.csp_report_only,
            csp_self_origin: p.container.csp_self_origin,
            coep: p.container.coep,
            referrer_policy: p.container.referrer_policy,
            parent: nesting.parent,
            opener: p.opener,
            container_policy: Some(nesting.container_policy),
            ancestor_origins: nesting.ancestor_origins,
            frame_owner: nesting.frame_owner,
            group: "creator".to_owned(),
            sandbox: p.sandbox,
            provenance: p.provenance,
            driven: p.driven,
            pinned: p.pinned,
            clock: p.clock,
            post: p.post,
            local: p.local,
        };
        // HTML §7.1.5: the engine's statement can only add flags to the zone's record of the navigable.
        let sandbox = nav.sandbox | p.sandbox;
        let prov = Provisioning {
            at,
            c,
            creator: container,
            sandbox,
            policy: nesting.container_policy,
            record,
            what: what.clone(),
        };
        let named = self.named_by(at, &doc);
        self.loading.insert(named.clone(), Vec::new());
        self.provision_askers
            .entry(named.clone())
            .or_default()
            .push((at, req));
        if let Some(local) = &prov.c.local {
            let load = local_load(
                &p.address,
                local,
                &issuer.record.url,
                ReferrerPolicy::named(&prov.c.referrer_policy)
                    .unwrap_or(ReferrerPolicy::StrictOriginWhenCrossOrigin),
            );
            return self.provisioned(prov, load);
        }
        let Some(token) = p.held else {
            let request = navigation_request(
                &p.address,
                "iframe",
                &issuer,
                ReferrerPolicy::named(&prov.c.referrer_policy)
                    .unwrap_or(ReferrerPolicy::StrictOriginWhenCrossOrigin),
                &prov.c.post,
                (p.provenance, p.driven, p.pinned),
                self.asker(at, p.clock),
            );
            let id = self.zone.begin(
                &mut self.net,
                request,
                Some(prov.creator.top_level_site.clone()),
            );
            self.waiting.insert(id, Then::Provision(Box::new(prov)));
            return Ok(());
        };
        // A held response is the zone's own load for this navigation, judged when it was fetched.
        let Some(r) = self.held.get(at, &token, &p.address) else {
            self.refuse_create(
                named.clone(),
                &what,
                "blocked-asker:held-response-unknown".to_owned(),
            );
            return self.seated_or_refused(&named);
        };
        let load = Load::Loaded {
            url: r.url.clone(),
            headers: r.headers.clone(),
            body: r.body.clone(),
            referrer: r.referrer.clone(),
        };
        self.provisioned(prov, load)
    }

    /// The child's load ended with `load`: its document seated in a new instance of its agent cluster,
    /// referenced (a peer holds a WindowProxy for it), its record the creator's joined with the notice's, or
    /// joined to the instance already running that cluster; then the posts held for it routed.
    fn provisioned(&mut self, p: Provisioning, load: Load) -> Result<(), EngineFailure> {
        let child = self.named_by(p.at, &p.c.child);
        self.seat_child(p, load)?;
        self.seated_or_refused(&child)
    }

    /// The posts held for the document `name`, whose load ended, routed; every provision rendezvous that
    /// named it answered; and every instance whose operation waited on it asked to list again.
    fn seated_or_refused(&mut self, name: &Named) -> Result<(), EngineFailure> {
        let held = self
            .loading
            .remove(name)
            .expect("a document whose load ended was loading");
        self.creating.remove(name);
        for h in held {
            let i = self.index_of(h.from);
            self.route(i, &h.record, &name.1, &h.marks, &h.sender, h.clock);
        }
        for (at, req) in self.provision_askers.remove(name).unwrap_or_default() {
            let outcome = self.provisioned_outcome(name);
            self.answer_provision(at, req, &name.1, outcome);
        }
        self.wake_stalled();
        Ok(())
    }

    /// How the provisioning of the document `name`, whose load is not out, ended: seated, or the zone's refusal.
    /// A name no provisioning made is refused: the engine named it, and the engine's statement is input.
    fn provisioned_outcome(&self, name: &Named) -> Result<(), String> {
        if let Some(why) = self.unmade.get(name) {
            return Err(why.clone());
        }
        if !self.made.contains(name) {
            return Err("blocked-asker:document-unprovisioned".to_owned());
        }
        Ok(())
    }

    /// Provision rendezvous `req` of instance `at` answered with `outcome`, written before its next step: the
    /// `document` seated (core/frame/navigable_provision.h's `{"seated": <document>}`), or the zone's refusal,
    /// which the engine forks into a waiting arm and a failure arm whose navigable keeps its document.
    fn answer_provision(
        &mut self,
        at: InstanceId,
        req: u32,
        document: &str,
        outcome: Result<(), String>,
    ) {
        let owed = match outcome {
            Ok(()) => Owed::HostAnswer {
                req,
                answer: serde_json::json!({ "seated": document }).to_string(),
            },
            Err(reason) => Owed::HostDecline { req, reason },
        };
        self.owed_reqs.insert((at, req));
        self.owe(at, owed, Clears::Req(req));
    }

    fn seat_child(&mut self, p: Provisioning, load: Load) -> Result<(), EngineFailure> {
        let Provisioning {
            at,
            c,
            creator,
            sandbox,
            policy,
            record,
            what,
        } = p;
        let Some((url, headers, bytes, loaded, referrer)) =
            self.load_parts(self.named_by(at, &c.child), &c.address, &what, load)
        else {
            return Ok(());
        };
        let u = Url::parse(&url, None)
            .unwrap_or_else(|| panic!("the child's URL {url:?} is not a URL"));
        let group = self
            .reg
            .group(at)
            .expect("the registry holds the creating instance");
        let secure = secure_context(&url) && secure_context(&c.top_level_url);
        let (origin, cluster) =
            self.origin_and_cluster(group, &u, &headers, loaded, sandbox, secure);
        if self.reg.cluster(group, &cluster) == Some(at) {
            // The server chose this origin, so it is refused rather than asserted: a cross-origin load whose
            // response was redirected back to the creator's own cluster belongs to the navigable here, which
            // handed the load to a peer, and that return is not built (core/frame/navigable.c names it).
            self.refuse_create(
                self.named_by(at, &c.child),
                &what,
                format!("its response {url} is of the creating instance's own agent cluster"),
            );
            return Ok(());
        }
        let creator_policies = self
            .reg
            .policies(at, &c.creator)
            .expect("notice.rs judged the creator a document of this instance");
        let policy = container_floor(policy, &creator_policies, &origin);
        let declared = DeclaredPolicy::from_response(
            headers.iter().map(|h| (&h.name[..], &h.value[..])),
            &origin,
        );
        let block = header_block(&headers);
        let sandbox_flags = sandbox_word(sandbox);
        let container_policy = policy.serialize();
        let coep = &c.coep;
        let facts = InitFacts {
            url: url.as_bytes(),
            doc_id: c.child.as_bytes(),
            headers: &block,
            top_level_url: c.top_level_url.as_bytes(),
            inherited_csp: &c.csp,
            inherited_csp_report_only: &c.csp_report_only,
            inherited_csp_self_origin: c.csp_self_origin.as_bytes(),
            inherited_coep: coep[0].as_bytes(),
            inherited_coep_endpoint: coep[1].as_bytes(),
            inherited_coep_report_only: coep[2].as_bytes(),
            inherited_coep_report_only_endpoint: coep[3].as_bytes(),
            inherited_referrer_policy: c.referrer_policy.as_bytes(),
            parent_navigable: c.parent.as_bytes(),
            opener_navigable: c.opener.as_bytes(),
            container_policy: container_policy.as_bytes(),
            ancestor_origins: c.ancestor_origins.as_bytes(),
            frame_owner: c.frame_owner.as_bytes(),
            creation_sandbox_flags: sandbox_flags.as_bytes(),
            about_base_url: c
                .local
                .as_ref()
                .and_then(|l| l.about_base_url.as_deref())
                .unwrap_or("")
                .as_bytes(),
            referrer: referrer.as_bytes(),
        };
        // An opaque origin holds no cookies; a tuple origin's document sees the store as a document of its
        // top-level traversable's site does.
        let cookies = matches!(origin, Origin::Tuple { .. }).then(|| {
            let same_site = site_of_url(&u) == creator.top_level_site;
            self.zone.document_view_pairs(&url, same_site)
        });
        let seated = Seated {
            record: DocumentRecord {
                name: c.child.clone(),
                url: url.clone(),
                origin,
                record,
            },
            top_level_site: creator.top_level_site.clone(),
            sandbox,
            navigable: Navigable::Child {
                container: c.creator.clone(),
                inherited: policy,
            },
            declared,
        };
        self.seat_in_cluster(NewDocument {
            by: at,
            group,
            cluster,
            seated,
            html: bytes,
            facts,
            referenced: true,
            presented: false,
            cookies,
            clock: c.clock,
            what: &what,
        })
    }

    /// A top-level traversable's load ended with `load`: its document seated in its agent cluster's instance
    /// in its browsing context group, as HTML §7.5.1 creates a document for a navigable with no parent, its
    /// opener the one the zone recorded; then the posts held for it routed.
    fn top_level_loaded(&mut self, t: TopLevel, load: Load) -> Result<(), EngineFailure> {
        let document = self.named_by(t.at, &t.document);
        self.seat_top_level(t, load)?;
        self.seated_or_refused(&document)
    }

    fn seat_top_level(&mut self, t: TopLevel, load: Load) -> Result<(), EngineFailure> {
        let Some((url, headers, bytes, loaded, referrer)) =
            self.load_parts(self.named_by(t.at, &t.document), &t.address, &t.what, load)
        else {
            return Ok(());
        };
        let u = Url::parse(&url, None)
            .unwrap_or_else(|| panic!("the top-level URL {url:?} is not a URL"));
        // A top-level document's top-level creation URL is its own.
        let secure = secure_context(&url);
        let (origin, cluster) =
            self.origin_and_cluster(t.group, &u, &headers, loaded, t.sandbox, secure);
        if self.reg.cluster(t.group, &cluster) == Some(t.at) {
            // As for a child: a cross-origin load the server redirected back to the navigating instance's own
            // cluster belongs to the navigable there, and that return is not built (core/frame/navigable.c).
            self.refuse_create(
                self.named_by(t.at, &t.document),
                &t.what,
                format!("its response {url} is of the navigating instance's own agent cluster"),
            );
            return Ok(());
        }
        let declared = DeclaredPolicy::from_response(
            headers.iter().map(|h| (&h.name[..], &h.value[..])),
            &origin,
        );
        let block = header_block(&headers);
        let sandbox_flags = sandbox_word(t.sandbox);
        let opener = t.opener.as_ref().map_or("N", |(token, _)| token.as_str());
        let facts = top_level_facts(
            url.as_bytes(),
            t.document.as_bytes(),
            &block,
            opener.as_bytes(),
            sandbox_flags.as_bytes(),
            referrer.as_bytes(),
        );
        // A top-level document is same-site with its own top-level traversable's.
        let cookies = matches!(origin, Origin::Tuple { .. })
            .then(|| self.zone.document_view_pairs(&url, true));
        let seated = Seated {
            record: DocumentRecord {
                name: t.document.clone(),
                url: url.clone(),
                origin,
                record: t.record,
            },
            top_level_site: site_of_url(&u),
            sandbox: t.sandbox,
            navigable: Navigable::TopLevel(t.opener.as_ref().map(|(_, o)| o.clone())),
            declared,
        };
        self.seat_in_cluster(NewDocument {
            by: t.at,
            group: t.group,
            cluster,
            seated,
            html: bytes,
            facts,
            referenced: t.referenced,
            presented: t.presented,
            cookies,
            clock: t.clock,
            what: &t.what,
        })
    }

    /// A load's response URL, header list, bytes and whether it loaded; None when the zone refused it, which
    /// refuses the document `name`. A load that did not load still gives the navigable a document, an empty
    /// one of a new opaque origin.
    #[allow(clippy::type_complexity)]
    fn load_parts(
        &mut self,
        name: Named,
        address: &str,
        what: &str,
        load: Load,
    ) -> Option<(String, Vec<Header>, Vec<u8>, bool, String)> {
        match load {
            Load::Refused(token) => {
                self.refuse_create(name, what, token);
                None
            }
            Load::Failed(why) => {
                eprintln!(
                    "[host] @LOADFAILED {}",
                    serde_json::json!({"notice": what, "why": why})
                );
                Some((
                    address.to_owned(),
                    Vec::new(),
                    Vec::new(),
                    false,
                    String::new(),
                ))
            }
            Load::Loaded {
                url,
                headers,
                body,
                referrer,
            } => Some((url, headers, body, true, referrer)),
        }
    }

    /// HTML §7.3.2.1's determine the origin of a document at `u` in `group` and its agent cluster: a new opaque
    /// origin for a load that did not load or under the sandboxed origin flag, the URL's otherwise (itself
    /// opaque for a `data:` URL), keyed as §8.1.2.2 obtains its agent.
    fn origin_and_cluster(
        &mut self,
        group: GroupId,
        u: &Url,
        headers: &[Header],
        loaded: bool,
        sandbox: u16,
        secure: bool,
    ) -> (Origin, AgentClusterKey) {
        let tuple = origin_of_url(u);
        if !loaded || sandbox & SANDBOXED_ORIGIN != 0 || matches!(tuple, Origin::Opaque(_)) {
            return self.reg.opaque_origin();
        }
        let pairs: Vec<(Vec<u8>, Vec<u8>)> = headers
            .iter()
            .map(|h| (h.name.clone(), h.value.clone()))
            .collect();
        let key = self
            .reg
            .agent_cluster_key(group, u, requests_oac(&pairs, secure));
        (tuple, key)
    }

    /// `d`'s document seated: HTML §8.1.2.2 obtain a similar-origin window agent, so a cluster that already runs
    /// takes it as a further document of its agent (qjs_join), under its own record, which its requests and
    /// notices are judged against; otherwise a new instance of the cluster, its reply clocks starting a latency
    /// after the asking flow's point on the cluster's line.
    fn seat_in_cluster(&mut self, d: NewDocument<'_>) -> Result<(), EngineFailure> {
        let arrival = arrival_word(d.seated.record.record);
        let (name, url, origin) = (
            d.seated.record.name.clone(),
            d.seated.record.url.clone(),
            d.seated.record.origin.clone(),
        );
        let asked = self.named_by(d.by, &name);
        let top_level = matches!(d.seated.navigable, Navigable::TopLevel(_));
        // Named residual. Not covered: a page that goes to an origin another instance of its group already hosts, which is
        // seated apart from it: the document it left there, or a popup's or a frame's. Next diff joins it to that
        // instance and has it present the joined document. Absence shows as: a page back at an origin whose popup is still
        // open reaching that popup as if it were of another origin.
        if d.presented {
            self.discard_arriving();
            self.reg.release_cluster(d.group, &d.cluster);
        }
        if let Some(holder) = self.reg.cluster(d.group, &d.cluster) {
            self.made.insert(asked);
            self.reg.seat(holder, d.seated);
            eprintln!(
                "[host] @JOINED {}",
                serde_json::json!({"instance": holder.0, "by": d.by.0, "document": name, "url": url,
                                   "origin": serialized_origin(&origin)})
            );
            self.deliver(
                holder,
                Delivery::Join {
                    html: d.html,
                    facts: facts_owned(&d.facts),
                    arrival,
                },
            );
            self.release_held_acts(d.group, &name);
            return Ok(());
        }
        // A document joins the world its creator runs: the person's own instances run only it.
        let observed = self.instances[self.index_of(d.by)].observed;
        // A new instance that fails before it is seated is gone (`spawn`, `unseated`), and the document is
        // refused as the zone refuses one it will not make: the failure is the new instance's, never its creator's.
        const GONE: &str = "the instance seating it is gone";
        let key = residue_key(&name, &url);
        let residue = self.residue(&key, !observed);
        let opaque = matches!(origin, Origin::Opaque(_));
        let random = self.random.next(d.group, &d.cluster, opaque, &name);
        let Ok(mut process) = self.spawn_in(observed, residue.as_ref(), random) else {
            self.refuse_create(asked, d.what, GONE.to_owned());
            return Ok(());
        };
        let digest = self.digest.clone();
        let (mut reporter, known) = self.reporter(&origin);
        if matches!(d.seated.navigable, Navigable::TopLevel(_)) {
            reporter.page_is(&url);
        }
        // A solving instance of a group re-executing the person's world takes the acts on its documents.
        let replays = !observed && self.replays_person(d.group);
        let seen = (!observed && top_level)
            .then(|| self.seen_as(&url))
            .flatten();
        let seated = learn(&mut process, &known).and_then(|()| {
            if d.presented {
                process.qjs_set_presented()?;
            }
            if replays {
                process.qjs_set_replays_person()?;
            }
            seat_document(
                &mut process,
                &d.html,
                &d.facts,
                d.referenced,
                arrival.as_bytes(),
                d.cookies.as_deref().map(str::as_bytes),
                &Begin {
                    seen: seen.as_deref(),
                    ..Begin::of(digest.as_bytes(), residue.as_ref())
                },
            )
        });
        if let Err(f) = seated {
            self.unseated(process, observed, f);
            self.refuse_create(asked, d.what, GONE.to_owned());
            return Ok(());
        }
        let id = InstanceId(process.peer_id().ok_or_else(|| {
            EngineFailure("a provisioned engine process ended while it was seated".to_owned())
        })?);
        let cluster = (d.group, d.cluster.clone());
        self.reg
            .add_instance(id, d.group, d.cluster, origin.clone());
        debug_assert_eq!(
            self.reg.role(id) == Role::Person,
            observed,
            "a document joined a world other than its creator's: its group's role is not its instance's"
        );
        self.reg.seat(id, d.seated);
        self.made.insert(asked);
        let site = level1::site(&origin);
        if !observed {
            self.level1.seat(&site, &url, id);
        }
        let path_origin = self.instances[self.index_of(d.by)]
            .path_origin
            .checked_add(d.clock)
            .and_then(|p| p.checked_add(PEER_RECORD_LATENCY_WORK))
            .ok_or_else(|| {
                EngineFailure(format!("{} states a clock past the cluster's line", d.what))
            })?;
        eprintln!(
            "[host] @PROVISIONED {}",
            serde_json::json!({"instance": id.0, "by": d.by.0, "document": name, "url": url,
                               "origin": serialized_origin(&origin), "pathOrigin": path_origin})
        );
        self.instances.push(Instance {
            id,
            process,
            observed,
            url: url.clone(),
            residue: key,
            reporter,
            stamp: stamp_of(&origin),
            path_origin,
            state: State::Running,
            parking: false,
            rest: None,
            writing: false,
            page_run: serde_json::Value::Null,
            last_partial: Instant::now(),
            partial_took: Duration::ZERO,
            unloaded: false,
            busy: None,
            ends: false,
            yielded: false,
            partial_owed: false,
            inbox: Vec::new(),
            site,
            left: false,
            close: Close::NotHanded,
            close_until: None,
            quits_owed: 0,
            resumed_reading: residue
                .as_ref()
                .map(|r| environment::last_reading(&r.environment)),
            chain: None,
            seated_at: residue.as_ref().and_then(|r| r.history.clone()),
            after_unload: d.presented.then_some(d.by),
            crossed: BTreeSet::new(),
            seated: Instant::now(),
            pace: (observed && self.web_test.is_none()).then(|| Pace::new(Instant::now())),
            painted: BTreeMap::new(),
            handed: VecDeque::new(),
            clipboard: Access::default(),
        });
        if d.presented {
            let v = self.view.as_mut().expect("a page is presented by a window");
            v.arriving = Some(Arriving {
                from: d.by,
                at: id,
                cluster,
                document: name.clone(),
                url,
                display_call: v.display_call,
                resizes: Vec::new(),
            });
        }
        self.release_held_acts(d.group, &name);
        Ok(())
    }

    /// The solving root's result document on stdout as `@RESULT <json>`, and its park document (the ';'-joined
    /// records qjs_begin takes) as `@PARK <records>` where it has one; each solving peer's on stderr as `[host]
    /// @PEERRESULT <head> <json>` and `[host] @PEERPARK <head> <records>` (two documents are two finding sets,
    /// never merged), and each instance of the person's world's as `[host] @OBSERVEDRESULT <head> <json>`; each
    /// solving instance's last identities folded into the record store, with its partition's size after as
    /// `[host] @SURFACE <json>`, and its park kept in the park store under its key; every instance torn down. What
    /// was filed after the profile was let go of, which no file holds, is counted as `[host] @SURFACEUNWRITTEN <json>`.
    /// An instance gone during the session prints nothing, one failing here goes as it fails (bad_message.rs),
    /// and a session any instance left ends in a failure naming them. Named residual. Not covered: the zone's
    /// acceptance of a result document by the census row sets the engine declares, so a document is printed as the
    /// engine wrote it. Next diff: the row sets generated into the host and asserted here. Its absence shows as
    /// a census row the engine stopped writing read by testing/census as a zero.
    pub fn finish(mut self) -> Result<(), EngineFailure> {
        // Named residual. Not covered: an index from a parked foreign world to the residue holding it, kept past
        // the session. Next diff builds it beside the park document's store. Its absence shows as these lines
        // being the only record of a residue's foreign worlds.
        for (id, vector) in &self.parked_worlds {
            eprintln!(
                "[host] @WORLDPARKED {}",
                serde_json::json!({"instance": id.0, "world": vector})
            );
        }
        fold_passive(
            &mut self.store,
            &mut self.zone,
            &mut self.speakers,
            &self.reg,
        );
        fold_refused(&mut self.store, &self.zone, &mut self.refused_seen);
        for k in 0..self.instances.len() {
            // One whose page the person left, or that went, was recorded as it ended.
            if self.instances[k].process.peer_id().is_some() {
                self.end_instance(k);
            }
        }
        let (store, gone) = (self.store, self.gone);
        // Each solving step before the release was folded in there, and a park runs no page code, so a count here is
        // something a step filed late.
        if store.unwritten() > 0 {
            eprintln!(
                "[host] @SURFACEUNWRITTEN {}",
                serde_json::json!({"changes": store.unwritten()})
            );
        }
        // A session an instance left has no whole result: what it would have found is missing from the surface.
        match gone.first() {
            None => Ok(()),
            Some(f) => Err(EngineFailure(format!(
                "{} instance(s) of the session went; the first: {}",
                gone.len(),
                f.0
            ))),
        }
    }

    /// Instance `k`, whose frontier is done or written down, ends: its result is printed, what it solved is kept in the
    /// profile's park store, and its process is torn down.
    fn end_instance(&mut self, k: usize) {
        let root = self.solving_root() == Some(k);
        let x = &mut self.instances[k];
        let world = world_of(x.observed);
        let Taken { doc, park, blobs } = match take_result(&mut self.store, x) {
            Ok(r) => r,
            Err(f) => {
                let f = received_bad_message(&mut x.process, world, Some(x.id.0), f);
                self.gone.push(f);
                return;
            }
        };
        x.partial_owed = false;
        let head = serde_json::json!({"instance": x.id.0, "url": x.url, "origin": x.stamp,
                                      "ended": format!("{:?}", x.state),
                                      "rest": x.rest.map(|r| format!("{r:?}"))});
        if x.observed {
            // The person's own world: what it observed is passive discovery, shown beside the solver's surface and never
            // merged into it; it parks no frontier.
            eprintln!(
                "[host] @OBSERVEDRESULT {head} {}",
                String::from_utf8_lossy(&doc)
            );
        } else {
            if root {
                put_result(&doc, &park);
            } else {
                eprintln!(
                    "[host] @PEERRESULT {head} {}",
                    String::from_utf8_lossy(&doc)
                );
                if !park.is_empty() {
                    eprintln!("[host] @PEERPARK {head} {}", String::from_utf8_lossy(&park));
                }
            }
            // Every solving instance's park is kept, the root's and each peer's, under its own key.
            let left = Residue {
                writer: self.digest.clone(),
                environment: environment::of_result(&doc) + &self.random.of(x.id).line(),
                history: x.seated_at.clone(),
                recipes: park,
                blobs,
            };
            if let Some(parks) = &self.parks
                && !parks.put(&x.residue, &left, self.limits.tier.budget())
            {
                eprintln!(
                    "[host] @PARKREFUSED {}",
                    serde_json::json!({"key": x.residue, "bytes": left.recipes.len(),
                                       "blobBytes": left.blobs.iter().map(Vec::len).sum::<usize>(),
                                       "budget": self.limits.tier.budget()})
                );
            }
        }
        if let Err(f) = x.process.qjs_teardown() {
            bad_message::gone(world, Some(x.id.0), &f);
            self.gone.push(f);
        }
    }
}

/// What an instance leaves when the session ends: its result document, its park document and the bytes of each
/// blob the park's `B` records name, in record order.
struct Taken {
    doc: Vec<u8>,
    park: Vec<u8>,
    blobs: Vec<Vec<u8>>,
}

/// Instance `x`'s result document, its park document and the bytes of each blob the park's `B` records name, its
/// last identities folded into `store` first where it solves, with its partition's size after as `[host] @SURFACE
/// <json>`. The zone hashes each blob itself: one whose bytes are not the digest and length its record names is
/// the engine's bad message.
fn take_result(store: &mut RecordStore, x: &mut Instance) -> Result<Taken, EngineFailure> {
    if !x.observed {
        absorb(store, x)?;
        eprintln!(
            "[host] @SURFACE {}",
            serde_json::json!({"instance": x.id.0, "partition": x.reporter.partition(),
                               "identities": store.partition_size(x.reporter.partition())})
        );
    }
    let doc = x.process.qjs_result_document()?;
    let members = result_members(&doc)?;
    fold_gaps(store, x, &members)?;
    if !x.observed {
        fold_parked(store, x, &members);
    }
    let mut park = Vec::new();
    loop {
        let page = x.process.qjs_park_next()?;
        if page.is_empty() {
            break;
        }
        park.extend_from_slice(&page);
    }
    let names = blob_names(&park).map_err(|e| EngineFailure(format!("the park document: {e}")))?;
    let mut blobs = Vec::with_capacity(names.len());
    for (i, n) in names.iter().enumerate() {
        let i = u32::try_from(i).map_err(|_| {
            EngineFailure("the park document names more blobs than qjs_park_blob reaches".into())
        })?;
        let b = x.process.qjs_park_blob(i)?;
        if b.len() as u64 != n.len || blob_digest(&b) != n.digest {
            return Err(EngineFailure(format!(
                "the park document's blob {i} is {} bytes that are not the {} its record names as {}",
                b.len(),
                n.len,
                n.digest
            )));
        }
        blobs.push(b);
    }
    Ok(Taken { doc, park, blobs })
}

/// The acts `held` for documents the re-execution never seated, each stated unperformed.
fn never_performed(held: &BTreeMap<String, Vec<String>>) {
    for (name, records) in held {
        for record in records {
            let kind = record.split('\t').next().unwrap_or(record);
            declined(
                &format!("person.act {kind} {name}"),
                "unperformed: the re-execution never seated the act's document",
            );
        }
    }
}

/// The world an instance runs: the person's own (`observed`), or a solving one.
fn world_of(observed: bool) -> World {
    if observed {
        World::Person
    } else {
        World::Solving
    }
}

/// `doc` on stdout as `@RESULT <json>`, then `park` as `@PARK <records>` where it is not empty.
fn put_result(doc: &[u8], park: &[u8]) {
    let mut out = std::io::stdout().lock();
    let mut put = |b: &[u8]| {
        out.write_all(b)
            .unwrap_or_else(|e| panic!("the result could not be written: {e}"))
    };
    put(b"@RESULT ");
    put(doc);
    put(b"\n");
    if !park.is_empty() {
        put(b"@PARK ");
        put(park);
        put(b"\n");
    }
    out.flush()
        .unwrap_or_else(|e| panic!("the result could not be flushed: {e}"));
}

/// `doc`, a result or surface document, as its members; one that is not a JSON object is the engine failing.
fn result_members(doc: &[u8]) -> Result<serde_json::Map<String, serde_json::Value>, EngineFailure> {
    match serde_json::from_str(engine_text(doc, "the result document")?) {
        Ok(serde_json::Value::Object(m)) => Ok(m),
        Ok(_) => Err(EngineFailure(
            "the result document is not a JSON object".to_owned(),
        )),
        Err(e) => Err(EngineFailure(format!(
            "the result document is not JSON: {e}"
        ))),
    }
}

/// Beside where the page's own run stands in the solving instance whose document is `doc`, where the person's world stands,
/// which it re-executes: how far behind it is. Null where no world of the person's is open.
fn state_person_run(
    doc: &mut serde_json::Map<String, serde_json::Value>,
    instances: &[Instance],
) -> Result<(), EngineFailure> {
    let person = instances
        .iter()
        .find(|x| x.observed)
        .map_or(serde_json::Value::Null, |x| x.page_run.clone());
    doc.get_mut("pageRun")
        .and_then(serde_json::Value::as_object_mut)
        .ok_or_else(|| EngineFailure("a surface document's pageRun is no object".to_owned()))?
        .insert("person".to_owned(), person);
    Ok(())
}

/// `delta` on stdout as `@RESULTDELTA <json>` (result_delta.rs states the format).
fn put_delta(delta: &serde_json::Value) {
    let mut out = std::io::stdout().lock();
    out.write_all(b"@RESULTDELTA ")
        .and_then(|()| serde_json::to_writer(&mut out, delta).map_err(std::io::Error::from))
        .and_then(|()| out.write_all(b"\n"))
        .and_then(|()| out.flush())
        .unwrap_or_else(|e| panic!("a partial result could not be written: {e}"));
}

/// The DFAIL constructs instance `x`'s result document, whose members are `doc`, states it crossed, folded into
/// the record store's Gaps rows, each refused row as `[host] @SURFACEREFUSED <json>`.
fn fold_gaps(
    store: &mut RecordStore,
    x: &mut Instance,
    doc: &serde_json::Map<String, serde_json::Value>,
) -> Result<(), EngineFailure> {
    let gaps = doc.get("_instanceGaps").unwrap_or(&serde_json::Value::Null);
    for r in store.gaps(&mut x.reporter, gaps) {
        eprintln!(
            "[host] @SURFACEREFUSED {}",
            serde_json::json!({"instance": x.id.0, "line": r.line, "reason": r.reason})
        );
    }
    Ok(())
}

/// The sink searches solving instance `x`'s result document, whose members are `doc`, states parked, folded into
/// the record store's parked rows, each refused entry as `[host] @SURFACEREFUSED <json>`. The list is read whole,
/// since a search it no longer states has left the instance. The document carries them, not the take, because a
/// search's counts move with every step of its candidates, which a per-step take would restate step by step.
fn fold_parked(
    store: &mut RecordStore,
    x: &mut Instance,
    doc: &serde_json::Map<String, serde_json::Value>,
) {
    let sinks = doc.get("securitySinks").unwrap_or(&serde_json::Value::Null);
    for r in store.parked(&mut x.reporter, sinks) {
        eprintln!(
            "[host] @SURFACEREFUSED {}",
            serde_json::json!({"instance": x.id.0, "line": r.line, "reason": r.reason})
        );
    }
}

/// The requests the zone's egress decision refused that changed after revision `*seen`, recorded or restated in
/// `store` as refused rows, each keyed by the zone's order of its first refusal.
fn fold_refused(store: &mut RecordStore, zone: &ZoneFetch, seen: &mut u64) {
    for (seq, s) in zone.refused_since(*seen) {
        let url =
            Url::parse(&s.url, None).expect("the zone's egress decision parsed the URL it refused");
        store.refused(RefusedRow {
            seq,
            method: s.method.clone(),
            url: s.url.clone(),
            origin: origin_serialization(&url),
            signal: s.signal.to_owned(),
            value: s.value.to_owned(),
            sightings: s.sightings,
            witnesses: s
                .witnesses
                .iter()
                .map(|w| RefusedWitness {
                    fetch: w.fetch.number(),
                    leg: w.leg.to_owned(),
                    redirect: w.redirect,
                    destination: w.destination.clone(),
                    requester: w
                        .requester
                        .as_ref()
                        .map(|d| (d.url.clone(), serialized_origin(&d.origin))),
                    signals: w.signals(),
                })
                .collect(),
        });
    }
    *seen = zone.refused_revision();
}

/// The person's world's exchanges the zone recorded since the last fold, added to `store`'s observed rows beside the
/// solver's rows, each request of a shape its endpoint had not seen as one `[host] @OBSERVED <json>` line.
fn fold_passive(
    store: &mut RecordStore,
    zone: &mut ZoneFetch,
    speakers: &mut Vec<Speaker>,
    reg: &Registry,
) {
    for s in zone.take_passive() {
        let speaker = s.sender.as_ref().and_then(|d| sender(reg, d));
        let document = speaker.map(|d| numbered(speakers, d));
        for key in store.observed(s.exchange, document) {
            let Some(Row::Observed(row)) = store.feed().get(&RowKey::Observed(key)) else {
                unreachable!("an endpoint the page just sent a request to has a row")
            };
            let r = row
                .requests
                .last()
                .expect("a new shape is the last request");
            let status = match &r.outcome {
                ObservedOutcome::Answered { status, .. } => Some(status),
                ObservedOutcome::NetworkError(_) | ObservedOutcome::Declined(_) => None,
            };
            eprintln!(
                "[host] @OBSERVED {}",
                serde_json::json!({
                    "kind": r.kind.token(),
                    "method": row.key.method, "origin": row.key.origin,
                    "template": row.key.template.iter().map(Part::to_string).collect::<Vec<_>>(),
                    "request": row.requests.len(), "status": status, "redirected": r.redirected,
                    "params": r.params.iter().map(|p| &p.name).collect::<Vec<_>>(),
                    "body": r.body.is_some(),
                    "operation": row.key.operation.as_ref().map(|o| &o.value),
                })
            );
        }
    }
}

/// Where document `d` stands, in the reader's words.
fn place_of(reg: &Registry, d: &Seated) -> String {
    match &d.navigable {
        Navigable::TopLevel(None) => "the page".to_owned(),
        Navigable::TopLevel(Some(_)) => "a window a page opened".to_owned(),
        Navigable::Child { container, .. } => {
            let named = |d: &&Seated| d.record.name == *container;
            reg.holder(container)
                .and_then(|i| reg.documents(i).find(named))
                .map_or("a frame of a page".to_owned(), |c| {
                    format!("a frame in {}", stripped(&c.record.url))
                })
        }
    }
}

/// The number of `s` among `speakers`, added where none of them reads and speaks the same.
fn numbered(speakers: &mut Vec<Speaker>, s: Speaker) -> usize {
    let at = speakers.iter().position(|k| k.same(&s));
    at.unwrap_or_else(|| {
        speakers.push(s);
        speakers.len() - 1
    })
}

/// The documents of instance `x` as the registry holds them, stated to its account as the ones its next records can be
/// seen in: the zone's records of them, which no row can name another of.
fn speak(speakers: &mut Vec<Speaker>, reg: &Registry, x: &mut Instance) {
    let now = reg.documents(x.id).map(|d| {
        let s = Speaker {
            record: d.record.clone(),
            top_level_site: d.top_level_site.clone(),
            place: place_of(reg, d),
        };
        (d.record.name.clone(), numbered(speakers, s))
    });
    let now = now.collect();
    x.reporter.speak(now);
}

/// The document `sender` that made an exchange, as one a send can speak as: the zone's record of it when it asked, and
/// where it stands. One that is gone is said to be, and one whose top-level site nothing holds any more is None.
fn sender(reg: &Registry, sender: &SentBy) -> Option<Speaker> {
    let name = &sender.record.name;
    let seated = reg
        .holder(name)
        .and_then(|i| reg.documents(i).find(|d| d.record.name == *name));
    Some(Speaker {
        record: sender.record.clone(),
        top_level_site: match seated {
            Some(d) => d.top_level_site.clone(),
            None => sender.top_level_site.clone()?,
        },
        place: seated.map_or("a document that is gone".to_owned(), |d| place_of(reg, d)),
    })
}

/// What solving instance `x` filed since its last take folded into `store` through its account, and the surface
/// rows that changed since its last take (qjs_record_take) folded into its rows, each refused line as
/// `[host] @SURFACEREFUSED <json>`. The person's own world is passive discovery, never the solver's surface, so
/// it is never absorbed.
fn absorb(store: &mut RecordStore, x: &mut Instance) -> Result<(), EngineFailure> {
    debug_assert!(
        !x.observed,
        "the person's own world was folded into the solver's surface"
    );
    for page in x.process.qjs_records_taken()? {
        let text = engine_text(&page, "the engine's row take")?;
        for r in store.records(&mut x.reporter, text) {
            eprintln!(
                "[host] @SURFACEREFUSED {}",
                serde_json::json!({"instance": x.id.0, "line": r.line, "reason": r.reason})
            );
        }
    }
    for page in x.process.qjs_novelty_taken()? {
        let text = engine_text(&page, "the engine's identity take")?;
        for r in store.absorb(&mut x.reporter, text).refused {
            eprintln!(
                "[host] @SURFACEREFUSED {}",
                serde_json::json!({"instance": x.id.0, "line": r.line, "reason": r.reason})
            );
        }
    }
    Ok(())
}

/// The modifiers held as the engine's ABI states them.
pub fn modifier_bits(m: &Modifiers) -> u32 {
    [
        (m.shift, PERSON_KEY_SHIFT),
        (m.control, PERSON_KEY_CONTROL),
        (m.alt, PERSON_KEY_ALT),
        (m.meta, PERSON_KEY_META),
        (m.alt_graph, PERSON_KEY_ALT_GRAPH),
        (m.caps_lock, PERSON_KEY_CAPS_LOCK),
        (m.num_lock, PERSON_KEY_NUM_LOCK),
    ]
    .iter()
    .filter(|(held, _)| *held)
    .fold(0, |bits, (_, bit)| bits | bit)
}

/// The person's key as the engine's ABI states it.
fn person_key(k: &Key) -> PersonKey {
    PersonKey {
        pressed: k.pressed,
        key: k.key.as_bytes().to_vec(),
        code: k.code.as_bytes().to_vec(),
        text: k.text.as_bytes().to_vec(),
        location: k.location,
        key_code: k.key_code,
        modifiers: modifier_bits(&k.modifiers),
        repeat: k.repeat,
    }
}

#[cfg(test)]
mod tests {
    use super::ReplayedDisplay;

    fn display(first: u32) -> ReplayedDisplay {
        ReplayedDisplay {
            first,
            held: first,
            ahead: 0,
            waiting: Vec::new(),
        }
    }

    fn reading(call: u32) -> String {
        format!("viewport-size {call} 960,825\nwindow-rect {call} 0,0,1400,900\n")
    }

    fn resize(call: u32) -> String {
        format!("resize\t\twindow\t{{\"displayCall\":{call}}}\tparse#4\tcomplete")
    }

    #[test]
    fn a_resumed_trunk_counts_on_from_its_own_readings() {
        // The run that parked it had two resizes, and this window had one before the page was loaded.
        let mut d = display(1);
        assert!(d.seated(Some(2), 1).is_empty());
        assert_eq!(d.next(2, &reading(2), true), Some(reading(3)));
        assert_eq!(d.act(resize(2)), resize(3));
        assert_eq!(d.next(3, &reading(3), true), Some(reading(4)));
        let key = "key\t\tdocument\t{\"key\":\"a\"}\tnone\tcomplete".to_owned();
        assert_eq!(d.act(key.clone()), key);
    }

    #[test]
    fn a_waiting_trunk_is_handed_what_its_record_lacks() {
        let mut resumed = display(0);
        assert_eq!(resumed.next(1, &reading(1), false), None);
        assert_eq!(resumed.next(2, &reading(2), false), None);
        assert_eq!(resumed.seated(Some(5), 2), [reading(6), reading(7)]);
        assert_eq!(resumed.next(3, &reading(3), true), Some(reading(8)));
        // One of this session's holds every reading the window made before it was seated, handed on or not.
        let mut fresh = display(0);
        assert_eq!(fresh.next(1, &reading(1), false), None);
        assert!(fresh.seated(None, 2).is_empty());
        assert_eq!(fresh.next(2, &reading(2), true), None);
        assert_eq!(fresh.next(3, &reading(3), true), Some(reading(3)));
        assert_eq!(fresh.act(resize(3)), resize(3));
    }

    #[test]
    fn a_page_kept_busy_makes_up_for_no_timer() {
        let t = std::time::Instant::now();
        let ms = |n: u64| t + std::time::Duration::from_millis(n);
        let mut p = super::Pace::new(t);
        p.waits(500.0, ms(20));
        assert_eq!(p.reached(ms(499)), None);
        assert_eq!(p.reached(ms(501)), Some(500.0));
        // Woken late by 1 ms: the next deadline is still 500 ms after the last one.
        p.waits(1000.0, ms(502));
        assert_eq!(p.wait, Some((ms(1000), 1000.0)));
        assert_eq!(p.reached(ms(1000)), Some(1000.0));
        // Busy until 9 s: the timer due at 1.5 s runs at once, and the one after it 500 ms later, not at once too.
        p.waits(1500.0, ms(9000));
        assert_eq!(p.reached(ms(9000)), Some(1500.0));
        p.waits(2000.0, ms(9010));
        assert_eq!(p.wait, Some((ms(9500), 2000.0)));
    }

    use super::*;

    #[test]
    fn records() {
        let observed = DocRecord {
            reach: Reach::Observed,
            driven: false,
            pinned: false,
        };
        let forced = DocRecord {
            reach: Reach::Forced,
            driven: false,
            pinned: true,
        };
        assert_eq!(join(observed, forced), forced);
        assert_eq!(join(forced, observed), forced);
        assert_eq!(arrival_word(observed), "observed,undriven,unpinned");
        assert_eq!(arrival_word(forced), "forced,undriven,pinned");
    }

    /// An instance stating every feature for a child is floored by the zone's record of the creator it named:
    /// the seated document's navigable and header, or the response the zone fetched under a name it minted.
    #[test]
    fn dishonest_container_policy() {
        use crate::registry::{InstanceId, Registry};
        let u = Url::parse("https://a.test/", None).unwrap();
        let a = crate::fetch::origin_of_url(&u);
        let b = crate::fetch::origin_of_url(&Url::parse("https://b.test/", None).unwrap());
        let pp = |v: &'static [u8]| [(&b"Permissions-Policy"[..], v)];
        let inherited = InheritedPolicy::parse(
            "autoplay=Enabled;cross-origin-isolated=Disabled;focus-without-user-activation=Enabled;\
             fullscreen=Enabled",
        )
        .unwrap()
        .unwrap();
        let mut r = Registry::new();
        let g = r.new_group(Role::Solving);
        let k = r.agent_cluster_key(g, &u, true);
        let at = InstanceId(1);
        r.add_instance(at, g, k, a.clone());
        let frame = "d0.1-0123456789abcdef";
        r.seat(
            at,
            Seated {
                record: crate::pay::observed_record(frame, "https://a.test/").unwrap(),
                top_level_site: "https://a.test".to_owned(),
                sandbox: 0,
                navigable: Navigable::Child {
                    container: "d0".to_owned(),
                    inherited,
                },
                declared: DeclaredPolicy::from_response(pp(b"fullscreen=self, autoplay=()"), &a),
            },
        );
        let all = InheritedPolicy::TOP_LEVEL;
        let floor = |r: &Registry, named: &str, o: &Origin| {
            container_floor(all, &r.policies(at, named).unwrap(), o).serialize()
        };
        assert_eq!(
            floor(&r, frame, &b),
            "autoplay=Disabled;cross-origin-isolated=Disabled;focus-without-user-activation=Enabled;\
             fullscreen=Disabled"
        );
        assert_eq!(
            floor(&r, frame, &a),
            "autoplay=Disabled;cross-origin-isolated=Disabled;focus-without-user-activation=Enabled;\
             fullscreen=Enabled"
        );
        // A document the instance minted is judged by the response the zone fetched under its name, never by
        // the seated document's header, which binds only the document that response created.
        let minted = &format!("{frame}.1-0123456789abcdef");
        assert!(r.mintable(at, minted));
        assert!(!r.mintable(at, frame) && !r.mintable(at, "x.1-0123456789abcdef"));
        r.record_minted(
            at,
            minted,
            a.clone(),
            DeclaredPolicy::from_response(pp(b"fullscreen=()"), &a),
        );
        assert_eq!(
            floor(&r, minted, &a),
            "autoplay=Enabled;cross-origin-isolated=Disabled;focus-without-user-activation=Enabled;\
             fullscreen=Disabled"
        );
        // A name no fetch stated keeps the seated navigable's floor alone (Registry::policies' residual).
        assert_eq!(
            floor(&r, &format!("{frame}.2-0123456789abcdef"), &b),
            "autoplay=Enabled;cross-origin-isolated=Disabled;focus-without-user-activation=Enabled;\
             fullscreen=Enabled"
        );
        assert!(r.policies(InstanceId(2), frame).is_none());
    }

    #[test]
    fn auxiliaries() {
        let creator = |sandbox| Seated {
            record: crate::pay::observed_record("d1", "https://a.test/").unwrap(),
            top_level_site: "https://a.test".to_owned(),
            sandbox,
            navigable: Navigable::TopLevel(None),
            declared: DeclaredPolicy::default(),
        };
        let forced = DocRecord {
            reach: Reach::Forced,
            driven: false,
            pinned: false,
        };
        // A popup starts from its own flag set and joins the creator's marks.
        let (record, sandbox) = auxiliary(&creator(SANDBOXED_ORIGIN), forced, 0).unwrap();
        assert_eq!((record, sandbox), (forced, 0));
        // The creator's flags propagate only under §7.1.5's propagates flag.
        let sticky = SANDBOXED_ORIGIN | SANDBOX_PROPAGATES_TO_AUXILIARY;
        assert_eq!(auxiliary(&creator(sticky), forced, 0).unwrap().1, sticky);
        // §7.3.1.7 creates none under the sandboxed auxiliary navigation flag.
        assert!(auxiliary(&creator(SANDBOXED_AUXILIARY_NAVIGATION), forced, 0).is_none());
    }

    #[test]
    fn opener_claims() {
        let a = Opener {
            doc: "d1".to_owned(),
            origin: "https://a.test".to_owned(),
        };
        let claim = "WZDE=.aHR0cHM6Ly9hLnRlc3Q=..";
        assert_eq!(
            opener_claim(claim, Some(&a)).unwrap(),
            Ok(Some((claim.to_owned(), a.clone())))
        );
        // `N` stands against any record; an identity only against the one the record names.
        assert_eq!(opener_claim("N", Some(&a)).unwrap(), Ok(None));
        assert_eq!(
            opener_claim(claim, None).unwrap(),
            Err("blocked-asker:opener-foreign")
        );
        let b = Opener {
            doc: "d2".to_owned(),
            ..a
        };
        assert_eq!(
            opener_claim(claim, Some(&b)).unwrap(),
            Err("blocked-asker:opener-foreign")
        );
        assert!(opener_claim("Wbad", Some(&b)).is_err());
    }
}
