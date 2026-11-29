//! One top-level session's instances: an engine process per agent cluster the registry holds, stepped together
//! until every one is done or stalled with nothing owed, every request paid through the zone and every notice
//! judged. A `navigable.create` the egress decision admits seats its document in a new instance of its cluster
//! (HTML §8.1.2.2 obtain a similar-origin window agent: one agent per cluster, one engine instance per agent),
//! and a `windowproxy.post` is routed as typed text to the instance holding its target, stamped with the sending
//! instance's origin from the zone's own record.
//!
//! Named residual. Not covered: a document of a cluster that already runs in another instance (`qjs_join`), and
//! the cluster's timeline for records other than posts (`world.gone` is delivered at once). Next diff: the join
//! through the protocol and trusted.mjs's crossSend due points. Their absence shows as this file's dfail! site
//! for a create whose cluster another instance holds.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use fetch_metadata::{Mode, Origin};
use url::Url;

use apiclient_engine::abi::{ENGINE_STEP_DONE, ENGINE_STEP_STALLED, ENGINE_STEP_YIELD, InitFacts};
use apiclient_engine::process::{EngineFailure, EngineProcess, Limits};
use apiclient_net::NetProcess;
#[cfg(not(target_os = "linux"))]
use apiclient_sandbox::Refused;
use apiclient_sandbox::pump::Pump;
use apiclient_zone::egress_policy::{
    Actor, Admission, Body, Bytes, DocRecord, Driven, Pinned, Reach, signal_name, signal_value_name,
};
use apiclient_zone::request_referrer::ReferrerPolicy;

use crate::fetch::{
    DocumentRecord, FetchRequest, Outcome, ZoneFetch, header_block, origin_of_url, site_of_url,
};
use crate::notice::{self, Create, Effect, declined, sandbox_word};
use crate::registry::{InstanceId, Registry, Seated, requests_oac, serialized_origin};
use crate::requests::{self, Held};
use crate::{pay, secure_context};

/// extension/lib/reply-schedule.js's PEER_RECORD_LATENCY_WORK, the engine's ENGINE_REPLY_LATENCY_WORK: the
/// latency of a record one instance causes in a peer, in engine work. A placeholder heuristic with no evidence
/// (HTML §9.3.3 Posting messages names no delay); the evidence that would set it is the delivery time of
/// cross-origin messages measured in Chrome, converted at core/timing/event_loop.h's EVENT_LOOP_WORK_PER_MS.
const PEER_RECORD_LATENCY_WORK: u64 = 5_000_000;

/// HTML §7.1.5's sandboxed origin browsing context flag, as notice.rs's SANDBOX_FLAGS orders it.
const SANDBOXED_ORIGIN: u16 = 1 << 4;

/// The engine every instance of the session runs: the shipped WASM module, compiled, or the native program the
/// development vehicle starts unsandboxed.
pub enum EngineBinary {
    Wasm(Vec<u8>),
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
}

/// A record another instance's notice caused here, written before this instance's next step.
enum Delivery {
    Route {
        record: String,
        stamp: String,
        due: i64,
    },
    WorldGone(String),
}

struct Instance {
    id: InstanceId,
    process: EngineProcess,
    url: String,
    /// The instance's origin as a receiving page reads a sender's (HTML §7.1.1: `null` for an opaque one).
    stamp: String,
    /// Where the instance's reply clocks start on the cluster's line (reply-schedule.js's path origin).
    path_origin: u64,
    state: State,
    parking: bool,
    last_partial: Instant,
    inbox: Vec<Delivery>,
}

pub struct Session {
    pump: Pump,
    engine: EngineBinary,
    limits: Limits,
    digest: String,
    pub net: NetProcess,
    pub zone: ZoneFetch,
    pub reg: Registry,
    held: Held,
    instances: Vec<Instance>,
    /// The documents the zone refused to make, by name, with the refusal: a post naming one is declined with it.
    unmade: BTreeMap<String, String>,
    /// The foreign world vectors each instance's park carried to its residue (engine.c's
    /// engine_notify_worlds_parked).
    parked_worlds: Vec<(InstanceId, String)>,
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
    digest: &[u8],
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
    // The attacker's site where the person configured none: RFC 2606's `attacker.test`, which no victim lists
    // and no server answers. Named residual. Not covered: a site the person configures, and its check (one
    // uncredentialed GET of a fresh name under it, no redirect followed). Next diff builds the setting in the
    // host's chrome and that check through the zone's fetch. Its absence shows as every run stating this site.
    inst.qjs_set_attacker_site(b"attacker.test")?;
    inst.qjs_set_binary_digest(digest)?;
    inst.qjs_begin(b"", b"")
}

/// The record of a document created by a navigation the record `own` states, from a document whose record is
/// `creator` (document-record.js's docRecordJoin): the further reach and either mark.
fn join(creator: DocRecord, own: DocRecord) -> DocRecord {
    let rank = |r: Reach| match r {
        Reach::Observed => 0,
        Reach::Derived => 1,
        Reach::Forced => 2,
    };
    DocRecord {
        reach: if rank(own.reach) > rank(creator.reach) {
            own.reach
        } else {
            creator.reach
        },
        driven: creator.driven || own.driven,
        pinned: creator.pinned || own.pinned,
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

impl Session {
    pub fn new(
        pump: Pump,
        engine: EngineBinary,
        limits: Limits,
        digest: String,
        net: NetProcess,
        zone: ZoneFetch,
    ) -> Session {
        Session {
            pump,
            engine,
            limits,
            digest,
            net,
            zone,
            reg: Registry::new(),
            held: Held::default(),
            instances: Vec::new(),
            unmade: BTreeMap::new(),
            parked_worlds: Vec::new(),
        }
    }

    /// A new engine process of the session's engine; the system refusing to sandbox it ends the host.
    pub fn spawn(&self) -> EngineProcess {
        match &self.engine {
            EngineBinary::Wasm(compiled) => EngineProcess::spawn(&self.pump, compiled, self.limits)
                .unwrap_or_else(|r| crate::refused(&r)),
            #[cfg(target_os = "linux")]
            EngineBinary::Native(program) => {
                EngineProcess::spawn_native_for_dev(&self.pump, program, self.limits)
            }
            #[cfg(not(target_os = "linux"))]
            EngineBinary::Native(_) => crate::refused(&Refused(
                "the native engine vehicle is built on Linux only".to_owned(),
            )),
        }
    }

    /// The person's top-level traversable's document, seated in `process`: the registry's first agent cluster.
    pub fn add_root(
        &mut self,
        process: EngineProcess,
        seated: Seated,
        oac: bool,
    ) -> Result<(), EngineFailure> {
        let id = InstanceId(process.peer_id().ok_or_else(|| {
            EngineFailure("the engine process ended while it was seated".to_owned())
        })?);
        let url = Url::parse(&seated.record.url)
            .unwrap_or_else(|e| panic!("the seated document's URL is not a URL: {e}"));
        let cluster = self.reg.agent_cluster_key(&url, oac);
        self.reg
            .add_instance(id, cluster, seated.record.origin.clone());
        self.instances.push(Instance {
            id,
            process,
            url: seated.record.url.clone(),
            stamp: stamp_of(&seated.record.origin),
            path_origin: 0,
            state: State::Running,
            parking: false,
            last_partial: Instant::now(),
            inbox: Vec::new(),
        });
        self.reg.seat(id, seated);
        Ok(())
    }

    /// Steps every running instance together until none runs: each round sends every running instance its
    /// step and finishes each instance's turn as its answer arrives (`Pump::next_any`), so no instance's work
    /// quantum waits on another's. A record for an instance waits in its inbox for its next step, never written
    /// into a step that is out. Named residual. Not covered: the zone's own work for one instance between its
    /// steps (a network fetch, a rendezvous answer) holds this thread while the others' steps run on. Next diff:
    /// the network process's sends issued and answered through the same pump. Its absence shows as an
    /// instance's steps waiting on another instance's network round trip.
    pub fn run(&mut self) -> Result<(), EngineFailure> {
        loop {
            let mut out: BTreeMap<u64, usize> = BTreeMap::new();
            for i in 0..self.instances.len() {
                if self.instances[i].state == State::Running {
                    self.named(i, |s| s.send_step(i))?;
                    let peer = self.instances[i].process.peer_id().ok_or_else(|| {
                        EngineFailure(format!("instance {} ended", self.instances[i].id.0))
                    })?;
                    out.insert(peer, i);
                }
            }
            if out.is_empty() {
                return Ok(());
            }
            while !out.is_empty() {
                let (peer, ev) = self
                    .pump
                    .next_any()
                    .expect("an instance whose step is out is a peer the pump holds");
                let Some(&i) = out.get(&peer) else {
                    // An engine process that writes or ends while it owes nothing has broken the protocol.
                    let Some(x) = self
                        .instances
                        .iter()
                        .find(|x| x.process.peer_id() == Some(peer))
                    else {
                        panic!(
                            "the pump reported peer {peer}, which is no instance and owes the zone no answer"
                        )
                    };
                    return Err(EngineFailure(format!(
                        "instance {} at {} sent {ev:?} while it owed no answer",
                        x.id.0, x.url
                    )));
                };
                if let Some(step) = self.named(i, |s| s.instances[i].process.step_event(ev))? {
                    out.remove(&peer);
                    self.named(i, |s| s.after_step(i, step))?;
                }
            }
        }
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

    /// Instance `i`'s inbox written, the person's stop asked, and its step sent.
    fn send_step(&mut self, i: usize) -> Result<(), EngineFailure> {
        let me = &mut self.instances[i];
        for d in std::mem::take(&mut me.inbox) {
            match d {
                Delivery::Route { record, stamp, due } => {
                    me.process
                        .qjs_route(record.as_bytes(), stamp.as_bytes(), due)?
                }
                Delivery::WorldGone(world) => me.process.qjs_world_gone(world.as_bytes())?,
            }
        }
        // The person asked the host to stop. A resting member is paged, never dropped, so the frontier is
        // written down at the next step boundary, whose step answers DONE (main.c's qjs_request_park), and the
        // result is printed as at any end, then the park document (qjs_park_next). Named residual. Not covered:
        // the zone keeps the park document nowhere. Next diff builds: its write to the host's frontier store and
        // the next run's qjs_begin from it. How its absence would show: a stopped seed's next run starting from
        // the seed.
        if !me.parking && apiclient_sandbox::platform::stop_requested() {
            me.process.qjs_request_park()?;
            me.parking = true;
        }
        me.process.send_step()
    }

    /// The rest of instance `i`'s turn after its step answered `step`: the notices it posted judged, the
    /// rendezvous it lists answered and the requests it is owed paid.
    fn after_step(&mut self, i: usize, step: i32) -> Result<(), EngineFailure> {
        let at = self.instances[i].id;
        let me = &mut self.instances[i];
        // A real page's frontier rarely drains, so the surface is printed as it grows, on extension/bridge.js's
        // PARTIAL_MS cadence: an output cadence, which orders nothing the scheduler runs.
        if me.last_partial.elapsed() >= Duration::from_millis(750) {
            me.process.qjs_emit_partial(false)?;
            me.last_partial = Instant::now();
        }
        let notices = String::from_utf8(me.process.qjs_host_notices()?)
            .map_err(|_| EngineFailure("the engine's notices are not UTF-8".to_owned()))?;
        for line in notices.split('\n').filter(|l| !l.is_empty()) {
            let effect = notice::judge(&self.zone, &self.reg, &mut self.held, at, line)?;
            self.apply(i, effect)?;
        }
        if step == ENGINE_STEP_DONE {
            self.instances[i].state = State::Done;
            return Ok(());
        }
        refuse_unless(
            step == ENGINE_STEP_YIELD || step == ENGINE_STEP_STALLED,
            format!("qjs_step answered {step}"),
        )?;
        let me = &mut self.instances[i];
        let asked = String::from_utf8(me.process.qjs_host_requests()?)
            .map_err(|_| EngineFailure("the engine's host requests are not UTF-8".to_owned()))?;
        for line in asked.split('\n').filter(|l| !l.is_empty()) {
            requests::answer(
                &mut me.process,
                &mut self.net,
                &mut self.zone,
                &self.reg,
                &mut self.held,
                at,
                line,
            )?;
        }
        let pending = me.process.qjs_pending()?;
        if pending.is_empty() && asked.is_empty() {
            if step == ENGINE_STEP_STALLED {
                me.state = State::Stalled;
            }
            return Ok(());
        }
        let text = String::from_utf8(pending)
            .map_err(|_| EngineFailure("the engine's pending list is not UTF-8".to_owned()))?;
        for line in text.split('\n').filter(|l| !l.is_empty()) {
            pay::pay_line(
                &mut me.process,
                &mut self.net,
                &mut self.zone,
                &self.reg,
                at,
                line,
            )?;
        }
        Ok(())
    }

    fn index_of(&self, id: InstanceId) -> usize {
        self.instances
            .iter()
            .position(|x| x.id == id)
            .unwrap_or_else(|| {
                panic!("the registry holds instance {id:?}, which the session does not")
            })
    }

    fn apply(&mut self, i: usize, effect: Effect) -> Result<(), EngineFailure> {
        match effect {
            Effect::None => Ok(()),
            Effect::Create(c) => self.provision(i, *c),
            Effect::Post {
                record,
                target,
                marks,
                sender,
                clock,
            } => self.route(i, &record, &target, &marks, &sender, clock),
            Effect::WorldGone(world) => {
                // Broadcast: the sender does not track which peers a flow reached, and releasing a world with no
                // segment is a no-op (main.c's qjs_world_gone).
                for (k, x) in self.instances.iter_mut().enumerate() {
                    if k != i && x.state != State::Done {
                        x.inbox.push(Delivery::WorldGone(world.clone()));
                    }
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

    /// HTML §9.3.3 Posting messages across instances: the record is judged by the one firing rule under the
    /// sending document's record and the sending timeline's marks, and routed whole to the instance holding the
    /// target, due a latency after the posting flow's point on the cluster's line (reply-schedule.js's
    /// replyPeerDue).
    fn route(
        &mut self,
        i: usize,
        record: &str,
        target: &str,
        marks: &str,
        sender: &str,
        clock: u64,
    ) -> Result<(), EngineFailure> {
        let what = format!("windowproxy.post -> {target}");
        if let Some(why) = self.unmade.get(target) {
            declined(&what, why);
            return Ok(());
        }
        let from = self.instances[i].id;
        let Some(to) = self.reg.holder(target).filter(|&t| t != from) else {
            declined(&what, "blocked-asker:target-unprovisioned");
            return Ok(());
        };
        let Some(sent) = self.reg.asker(from, sender) else {
            declined(&what, "blocked-asker:asker-unprovisioned");
            return Ok(());
        };
        let t = self.index_of(to);
        if self.instances[t].state == State::Done {
            declined(&what, "the target's instance has finished its frontier");
            return Ok(());
        }
        let target_origin = serialized_origin(
            self.reg
                .origin(to)
                .expect("the registry holds the target's instance"),
        );
        match self
            .zone
            .policy
            .decide_cross_document(&target_origin, marks, sent.record.record)
        {
            Err(e) => {
                declined(
                    &what,
                    &format!("the zone's URL parser refuses {target_origin}: {e}"),
                );
                return Ok(());
            }
            Ok(d) => {
                if let Admission::Refused(s) = d.admitted {
                    declined(
                        &what,
                        &format!(
                            "blocked-signal:{}={}",
                            signal_name(s),
                            signal_value_name(s, d.vector[s as usize])
                        ),
                    );
                    return Ok(());
                }
            }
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
        });
        if x.state == State::Stalled {
            x.state = State::Running;
        }
        eprintln!(
            "[host] @ROUTED {}",
            serde_json::json!({"from": from.0, "to": to.0, "target": target, "senderOrigin": stamp, "due": due})
        );
        Ok(())
    }

    fn refuse_create(&mut self, child: &str, what: &str, reason: String) {
        declined(what, &reason);
        self.unmade.insert(child.to_owned(), reason);
    }

    /// A `navigable.create` of instance `i`: HTML §7.4.5's load of the child's address, made from the creating
    /// document, and its document seated in a new instance of its agent cluster, referenced (a peer holds a
    /// WindowProxy for it), its record the creator's joined with the notice's.
    fn provision(&mut self, i: usize, c: Create) -> Result<(), EngineFailure> {
        let at = self.instances[i].id;
        let what = format!("navigable.create {} {}", c.child, c.address);
        let creator = self
            .reg
            .asker(at, &c.creator)
            .expect("notice.rs judged the creator a document of this instance")
            .clone();
        if c.parent == "u" {
            apiclient_check::dfail!(&format!(
                "{what} is an auxiliary navigable of another agent cluster; build its provisioning (the opener \
                 record, a `new` browsing context group)"
            ));
            self.refuse_create(
                &c.child,
                &what,
                "an auxiliary navigable this zone does not provision".to_owned(),
            );
            return Ok(());
        }
        // HTML §7.1.5: a child's creation sandboxing flag set holds its parent's active set, so the zone's record
        // of the creator is a floor under the engine's statement.
        let sandbox = c.sandbox | creator.sandbox;
        let record = join(
            creator.record.record,
            DocRecord {
                reach: c.provenance,
                driven: c.driven == Driven::Driven,
                pinned: c.pinned == Pinned::Pinned,
            },
        );
        let (page_headers, body, body_class, method) = match &c.post {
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
        let policy = ReferrerPolicy::named(&c.referrer_policy)
            .unwrap_or(ReferrerPolicy::StrictOriginWhenCrossOrigin);
        // HTML §7.4.2.2 Beginning navigation's request for a child navigable, made from the creating document.
        // Named residual. Not covered: a `frame`, `object` or `embed` container, whose destination the create
        // record does not carry. Next diff: the container's destination on navigable_notice.h's create record.
        // Its absence shows as `Sec-Fetch-Dest: iframe` on a <frame>'s cross-origin load.
        let outcome = self.zone.fetch(
            &mut self.net,
            FetchRequest {
                method: method.to_owned(),
                url: c.address.clone(),
                destination: "iframe",
                mode: Mode::Navigate,
                credentials: "include",
                referrer: &creator.record.url,
                referrer_policy: policy,
                page_headers,
                body,
                body_class,
                provenance: c.provenance,
                pinned: c.pinned,
                driven: c.driven,
                address: Bytes::Unstated,
                actor: Actor::Page,
                unsafe_request: false,
                use_cors_preflight: false,
                client: Some(&creator.record),
            },
            Some(&creator.top_level_site),
        );
        // A load that did not load still gives the navigable a document, an empty one of a new opaque origin.
        let (url, headers, bytes, loaded) = match outcome {
            Outcome::Declined(token) => {
                self.refuse_create(&c.child, &what, token);
                return Ok(());
            }
            Outcome::NetworkError { why, .. } => {
                eprintln!(
                    "[host] @LOADFAILED {}",
                    serde_json::json!({"notice": what, "why": why})
                );
                (c.address.clone(), Vec::new(), Vec::new(), false)
            }
            Outcome::Response(r) => (
                r.url_list
                    .last()
                    .expect("a response's URL list is never empty")
                    .clone(),
                r.headers,
                r.body,
                true,
            ),
        };
        let u = Url::parse(&url)
            .unwrap_or_else(|e| panic!("the child's URL {url:?} is not a URL: {e}"));
        // HTML §7.3.2.1's determine the origin: a new opaque origin under the sandboxed origin flag, and the URL's
        // otherwise, itself opaque for a `data:` URL.
        let tuple = origin_of_url(&u);
        let (origin, cluster) =
            if !loaded || sandbox & SANDBOXED_ORIGIN != 0 || matches!(tuple, Origin::Opaque(_)) {
                self.reg.opaque_origin()
            } else {
                let pairs: Vec<(Vec<u8>, Vec<u8>)> = headers
                    .iter()
                    .map(|h| (h.name.clone(), h.value.clone()))
                    .collect();
                let secure = secure_context(&url) && secure_context(&c.top_level_url);
                (
                    tuple,
                    self.reg.agent_cluster_key(&u, requests_oac(&pairs, secure)),
                )
            };
        if let Some(holder) = self.reg.cluster(&cluster) {
            if holder != at {
                apiclient_check::dfail!(&format!(
                    "{what} loaded {url}, whose agent cluster instance {holder:?} already runs; build the join \
                     (qjs_join through the protocol) that seats it there"
                ));
            }
            self.refuse_create(
                &c.child,
                &what,
                format!(
                    "its response {url} belongs to an agent cluster that already runs ({holder:?})"
                ),
            );
            return Ok(());
        }
        let mut process = self.spawn();
        let block = header_block(&headers);
        let sandbox_flags = sandbox_word(sandbox);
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
            container_policy: c.container_policy.as_bytes(),
            ancestor_origins: c.ancestor_origins.as_bytes(),
            frame_owner: c.frame_owner.as_bytes(),
            creation_sandbox_flags: sandbox_flags.as_bytes(),
        };
        // An opaque origin holds no cookies; a tuple origin's document sees the store as a document of its
        // top-level traversable's site does.
        let cookies = matches!(origin, Origin::Tuple { .. }).then(|| {
            let same_site = site_of_url(&u) == creator.top_level_site;
            self.zone.document_view_pairs(&url, same_site)
        });
        let digest = self.digest.clone();
        seat_document(
            &mut process,
            &bytes,
            &facts,
            true,
            arrival_word(record).as_bytes(),
            cookies.as_deref().map(str::as_bytes),
            digest.as_bytes(),
        )?;
        let id = InstanceId(process.peer_id().ok_or_else(|| {
            EngineFailure("a provisioned engine process ended while it was seated".to_owned())
        })?);
        self.reg.add_instance(id, cluster, origin.clone());
        self.reg.seat(
            id,
            Seated {
                record: DocumentRecord {
                    name: c.child.clone(),
                    url: url.clone(),
                    origin: origin.clone(),
                    record,
                },
                top_level_site: creator.top_level_site.clone(),
                sandbox,
            },
        );
        let path_origin = self.instances[i]
            .path_origin
            .checked_add(c.clock)
            .and_then(|p| p.checked_add(PEER_RECORD_LATENCY_WORK))
            .ok_or_else(|| {
                EngineFailure(format!("{what} states a clock past the cluster's line"))
            })?;
        eprintln!(
            "[host] @PROVISIONED {}",
            serde_json::json!({"instance": id.0, "by": at.0, "document": c.child, "url": url,
                               "origin": serialized_origin(&origin), "pathOrigin": path_origin})
        );
        self.instances.push(Instance {
            id,
            process,
            url,
            stamp: stamp_of(&origin),
            path_origin,
            state: State::Running,
            parking: false,
            last_partial: Instant::now(),
            inbox: Vec::new(),
        });
        Ok(())
    }

    /// The root's result document on stdout as `@RESULT <json>`, and its park document (the ';'-joined records
    /// qjs_begin takes) as `@PARK <records>` where it has one; each peer's on stderr as `[host] @PEERRESULT
    /// <head> <json>` and `[host] @PEERPARK <head> <records>` (two documents are two finding sets, never merged);
    /// every instance torn down.
    pub fn finish(self) -> Result<(), EngineFailure> {
        // Named residual. Not covered: an index from a parked foreign world to the residue holding it, kept past
        // the session. Next diff builds it beside the park document's store. Its absence shows as these lines
        // being the only record of a residue's foreign worlds.
        for (id, vector) in &self.parked_worlds {
            eprintln!(
                "[host] @WORLDPARKED {}",
                serde_json::json!({"instance": id.0, "world": vector})
            );
        }
        let mut first = true;
        for mut x in self.instances {
            let mut doc = x.process.qjs_result()?;
            loop {
                let page = x.process.qjs_result_next()?;
                if page.is_empty() {
                    break;
                }
                doc.extend_from_slice(&page);
            }
            let mut park = Vec::new();
            loop {
                let page = x.process.qjs_park_next()?;
                if page.is_empty() {
                    break;
                }
                park.extend_from_slice(&page);
            }
            if first {
                let mut out = std::io::stdout().lock();
                let mut put = |b: &[u8]| {
                    out.write_all(b)
                        .unwrap_or_else(|e| panic!("the result could not be written: {e}"))
                };
                put(b"@RESULT ");
                put(&doc);
                put(b"\n");
                if !park.is_empty() {
                    put(b"@PARK ");
                    put(&park);
                    put(b"\n");
                }
                drop(out);
                std::io::stdout()
                    .flush()
                    .unwrap_or_else(|e| panic!("the result could not be flushed: {e}"));
            } else {
                let head = serde_json::json!({"instance": x.id.0, "url": x.url, "origin": x.stamp,
                                              "ended": format!("{:?}", x.state)});
                eprintln!(
                    "[host] @PEERRESULT {head} {}",
                    String::from_utf8_lossy(&doc)
                );
                if !park.is_empty() {
                    eprintln!("[host] @PEERPARK {head} {}", String::from_utf8_lossy(&park));
                }
            }
            first = false;
            x.process.qjs_teardown()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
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
}
