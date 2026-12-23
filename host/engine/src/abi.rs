//! The production ABI (engine/host/qjs_abi.h) as the host calls it. `EXPORTS` spells the wasm type of every
//! export the host drives, each read off the header's prototype (a pointer is an i64 guest address under
//! Memory64, an `int` or `unsigned` an i32); the instance's exports are resolved against it once, when the
//! instance is created, so a prototype that changed in the header and not here refuses the instance before any
//! call. A string argument is placed in the instance's malloc for the call and freed after it unless the entry
//! keeps it, which qjs_abi.h states at the declaration (qjs_init and qjs_join keep `html`); a returned string is copied
//! out, and is the caller's.

use std::collections::HashMap;

use wasmtime::{Func, Instance, Store, Val};

use super::instance::{EngineInstance, guest_address, spell, to_guest_i64};
use super::protocol::{Grade, PaintLayer, PersonKey, PersonPointer, PersonWheel, Picture};

/// Every export the host calls, with its type.
pub const EXPORTS: &[(&str, &str)] = &[
    ("__wasm_call_ctors", "()"),
    ("malloc", "i64(i64)"),
    ("free", "(i64)"),
    (
        "qjs_init",
        "i32(i64,i32,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64)",
    ),
    ("qjs_load", "i32()"),
    (
        "qjs_join",
        "i32(i64,i32,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64)",
    ),
    ("qjs_set_referenced", "(i32)"),
    ("qjs_set_arrival", "(i64)"),
    ("qjs_receive_cookies", "(i64)"),
    ("qjs_set_attacker_site", "(i64)"),
    ("qjs_set_binary_digest", "(i64)"),
    ("qjs_begin", "(i64,i64)"),
    ("qjs_step", "i32()"),
    ("qjs_pending", "i64()"),
    ("qjs_request", "i64(i64,i64,i64,i64,i64,i64,i64,i64)"),
    (
        "qjs_provide",
        "(i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i64,i32)",
    ),
    ("qjs_decline", "(i64,i64)"),
    ("qjs_host_requests", "i64()"),
    ("qjs_host_notices", "i64()"),
    ("qjs_host_reply", "(i32,i64,i64,i64,i64,i64,i32)"),
    ("qjs_host_decline", "i32(i32,i64)"),
    ("qjs_host_answer", "(i32,i64,i32,i64,i32)"),
    ("qjs_route", "(i64,i64,i64,i64)"),
    ("qjs_world_gone", "(i64)"),
    ("qjs_perform", "(i64,i64,i64,i64)"),
    ("qjs_host_answer_remote", "i32(i32,i64,i64,i64,i64)"),
    ("qjs_host_answers_exhausted", "(i32)"),
    ("qjs_result", "i64()"),
    ("qjs_surface", "i64()"),
    ("qjs_novelty_learn", "(i64)"),
    ("qjs_novelty_take", "i64()"),
    ("qjs_record_take", "i64()"),
    ("qjs_level1_account", "i64()"),
    ("qjs_result_next", "i64()"),
    ("qjs_park_next", "i64()"),
    ("qjs_park_blob", "i64(i32)"),
    ("qjs_park_blob_bytes", "i32()"),
    ("qjs_park_blob_put", "(i64,i32)"),
    ("qjs_set_platform_room", "()"),
    ("qjs_set_spill_store", "()"),
    ("qjs_teardown", "()"),
    ("qjs_request_park", "()"),
    ("qjs_park_room", "(i64)"),
    ("qjs_paint", "i64()"),
    ("qjs_paint_document", "i64(i64)"),
    ("qjs_paint_serial", "i64(i64)"),
    ("qjs_paint_ahead", "i64(i32)"),
    ("qjs_paint_ahead_bytes", "i32()"),
    ("qjs_paint_layers", "i64()"),
    ("qjs_paint_picture", "i64(i32)"),
    ("qjs_paint_bytes", "i32()"),
    ("qjs_paint_framed", "i32()"),
    ("qjs_paint_title", "i64()"),
    ("qjs_paint_title_bytes", "i32()"),
    ("qjs_paint_loaded", "i32()"),
    ("qjs_paint_canvas_color", "i32()"),
    ("qjs_paint_complete", "i32()"),
    ("qjs_paint_width", "i32()"),
    ("qjs_paint_height", "i32()"),
    ("qjs_paint_world", "i64()"),
    ("qjs_paint_forced", "i64()"),
    ("qjs_request_paint_every_world", "()"),
    ("qjs_set_observed_world", "()"),
    ("qjs_set_presented", "()"),
    ("qjs_pace_clock", "()"),
    ("qjs_paced_wait", "i64()"),
    ("qjs_paced_reached", "(f64)"),
    ("qjs_set_popups_allowed", "()"),
    (
        "qjs_person_pointer",
        "(i64,i32,f64,f64,f64,f64,f64,f64,i32,i32,i32,i32,i32)",
    ),
    ("qjs_person_move_waiting", "i32()"),
    ("qjs_person_wheel", "(i64,f64,f64,f64,f64,f64,f64,i32)"),
    ("qjs_person_traverse", "(i32)"),
    ("qjs_person_fragment", "(i64)"),
    ("qjs_person_command", "(i64)"),
    ("qjs_watch_proof", "(i64)"),
    ("qjs_seat_history_entry", "(i64)"),
    ("qjs_set_seen", "(i64)"),
    ("qjs_set_readers", "(i64)"),
    ("qjs_adopt_environment", "i64(i64)"),
    ("qjs_person_resize", "i64(i64)"),
    ("qjs_person_key", "(i32,i64,i64,i64,i32,i32,i32,i32)"),
    ("qjs_person_leave", "(i32)"),
    ("qjs_apply_view_state", "(i64)"),
    ("qjs_person_hit_intent", "i64()"),
    ("qjs_set_replays_person", "()"),
    ("qjs_person_act", "i64(i64)"),
    ("qjs_person_navigate", "()"),
    ("qjs_person_quit", "()"),
    ("qjs_person_ended", "()"),
    ("qjs_person_display", "i64(i64)"),
];

pub struct ExportTable {
    funcs: HashMap<&'static str, Func>,
}

impl ExportTable {
    pub fn resolve(
        instance: &Instance,
        store: &mut Store<super::instance::Host>,
        table: &[(&'static str, &'static str)],
    ) -> ExportTable {
        let mut funcs = HashMap::new();
        for &(name, sig) in table {
            let f = instance
                .get_func(&mut *store, name)
                .unwrap_or_else(|| panic!("the engine module exports no function `{name}`"));
            let have = spell(&f.ty(&*store));
            assert!(
                have == sig,
                "the engine export `{name}` is {have} and this host calls it as {sig}; qjs_abi.h's prototype and the host disagree"
            );
            assert!(
                funcs.insert(name, f).is_none(),
                "the export `{name}` is listed twice"
            );
        }
        ExportTable { funcs }
    }

    pub fn get(&self, name: &str) -> Func {
        *self.funcs.get(name).unwrap_or_else(|| {
            panic!("the host called `{name}`, which its export table does not list")
        })
    }
}

/// qjs_step's answers (engine/solver/step_answer.h).
pub const ENGINE_STEP_DONE: i32 = 0;
pub const ENGINE_STEP_YIELD: i32 = 2;
pub const ENGINE_STEP_STALLED: i32 = 3;
pub const ENGINE_STEP_PARKING: i32 = 4;

/// The units of work one millisecond of an instance's clock stands for (engine/host/browser/core/timing/event_loop.h).
pub const EVENT_LOOP_WORK_PER_MS: f64 = 100_000.0;

fn i32_of(v: &Val) -> i32 {
    match v {
        Val::I32(x) => *x,
        other => panic!("an export answered {other:?} where its checked type is i32"),
    }
}

/// The operands of qjs_init after the document and its length, in the header's order.
pub struct InitFacts<'a> {
    pub url: &'a [u8],
    pub doc_id: &'a [u8],
    pub headers: &'a [u8],
    pub top_level_url: &'a [u8],
    pub inherited_csp: &'a [u8],
    pub inherited_csp_report_only: &'a [u8],
    pub inherited_csp_self_origin: &'a [u8],
    pub inherited_coep: &'a [u8],
    pub inherited_coep_endpoint: &'a [u8],
    pub inherited_coep_report_only: &'a [u8],
    pub inherited_coep_report_only_endpoint: &'a [u8],
    pub inherited_referrer_policy: &'a [u8],
    pub parent_navigable: &'a [u8],
    pub opener_navigable: &'a [u8],
    pub container_policy: &'a [u8],
    pub ancestor_origins: &'a [u8],
    pub frame_owner: &'a [u8],
    pub creation_sandbox_flags: &'a [u8],
    /// HTML §7.4.5's about base URL of an iframe srcdoc document, empty for every other document.
    pub about_base_url: &'a [u8],
    /// HTML §3.1.4's referrer of the document: a URL, empty for none, and `-` where no document navigated to it.
    pub referrer: &'a [u8],
}

/// The identity a qjs_pending line names a request by, in the order qjs_request and qjs_provide take it.
pub struct RequestIdentity<'a> {
    pub method: &'a [u8],
    pub mode: &'a [u8],
    pub referrer_policy: &'a [u8],
    pub referrer: &'a [u8],
    pub headers: &'a [u8],
    pub body: &'a [u8],
    /// The request's occurrence word (solver/pending_index.h's PendRequestKey).
    pub occurrence: &'a [u8],
    pub url: &'a [u8],
}

impl RequestIdentity<'_> {
    fn fields(&self) -> [&[u8]; 8] {
        [
            self.method,
            self.mode,
            self.referrer_policy,
            self.referrer,
            self.headers,
            self.body,
            self.occurrence,
            self.url,
        ]
    }
}

impl EngineInstance {
    /// A C string operand: the bytes placed with their NUL. A NUL inside them would end the string early, so a
    /// caller passing one is refused.
    fn str_arg(&mut self, s: &[u8]) -> Val {
        assert!(
            !s.contains(&0),
            "an ABI string operand holds a NUL, which would end it early"
        );
        Val::I64(to_guest_i64(self.place(s)))
    }

    fn release_args(&mut self, args: &[Val]) {
        for a in args {
            self.release(guest_address(a));
        }
    }

    fn string_entry(&mut self, name: &str) -> Vec<u8> {
        let mut r = [Val::I64(0)];
        self.call(name, &[], &mut r);
        self.string(guest_address(&r[0]))
    }

    /// qjs_init. The document is retained (qjs_abi.h: the engine keeps the block for the instance's
    /// lifetime); every other operand is copied or consumed within the call.
    pub fn qjs_init(&mut self, html: &[u8], f: &InitFacts<'_>) -> i32 {
        let len = u32::try_from(html.len())
            .expect("the document is longer than qjs_init's length parameter names");
        let doc = Val::I64(to_guest_i64(self.place(html)));
        let operands = [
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
        ];
        let strings: Vec<Val> = operands.iter().map(|s| self.str_arg(s)).collect();
        let mut args = vec![doc, Val::I32(len as i32)];
        args.extend_from_slice(&strings);
        let mut r = [Val::I32(0)];
        self.call("qjs_init", &args, &mut r);
        self.release_args(&strings);
        i32_of(&r[0])
    }

    /// qjs_join: a second document of this instance's agent cluster, retained as qjs_init's is, with its
    /// arrival word.
    pub fn qjs_join(&mut self, html: &[u8], f: &InitFacts<'_>, arrival: &[u8]) -> i32 {
        let len = u32::try_from(html.len())
            .expect("the document is longer than qjs_join's length parameter names");
        let doc = Val::I64(to_guest_i64(self.place(html)));
        let operands = [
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
        ];
        let mut strings: Vec<Val> = operands.iter().map(|s| self.str_arg(s)).collect();
        strings.push(self.str_arg(arrival));
        let mut args = vec![doc, Val::I32(len as i32)];
        args.extend_from_slice(&strings);
        let mut r = [Val::I32(0)];
        self.call("qjs_join", &args, &mut r);
        self.release_args(&strings);
        i32_of(&r[0])
    }

    pub fn qjs_load(&mut self) -> i32 {
        let mut r = [Val::I32(0)];
        self.call("qjs_load", &[], &mut r);
        i32_of(&r[0])
    }

    pub fn qjs_set_referenced(&mut self, referenced: bool) {
        self.call(
            "qjs_set_referenced",
            &[Val::I32(i32::from(referenced))],
            &mut [],
        );
    }

    pub fn qjs_set_arrival(&mut self, arrival: &[u8]) {
        let a = [self.str_arg(arrival)];
        self.call("qjs_set_arrival", &a, &mut []);
        self.release_args(&a);
    }

    /// qjs_receive_cookies: [URL, Set-Cookie field] pairs (JSON) for the agent's jar.
    pub fn qjs_receive_cookies(&mut self, pairs_json: &[u8]) {
        let a = [self.str_arg(pairs_json)];
        self.call("qjs_receive_cookies", &a, &mut []);
        self.release_args(&a);
    }

    /// qjs_set_attacker_site: the attacker's site the person configured, a lowercase domain.
    pub fn qjs_set_attacker_site(&mut self, site: &[u8]) {
        let a = [self.str_arg(site)];
        self.call("qjs_set_attacker_site", &a, &mut []);
        self.release_args(&a);
    }

    /// qjs_set_binary_digest: the module this instance runs, as the zone's SHA-256 of its bytes (lower-case
    /// hex).
    pub fn qjs_set_binary_digest(&mut self, digest: &[u8]) {
        let a = [self.str_arg(digest)];
        self.call("qjs_set_binary_digest", &a, &mut []);
        self.release_args(&a);
    }

    pub fn qjs_begin(&mut self, recipes: &[u8], writer: &[u8]) {
        let a = [self.str_arg(recipes), self.str_arg(writer)];
        self.call("qjs_begin", &a, &mut []);
        self.release_args(&a);
    }

    pub fn qjs_step(&mut self) -> i32 {
        let mut r = [Val::I32(0)];
        self.call("qjs_step", &[], &mut r);
        i32_of(&r[0])
    }

    pub fn qjs_pending(&mut self) -> Vec<u8> {
        self.string_entry("qjs_pending")
    }

    /// qjs_request: the content of the outstanding request the identity names, as JSON text or `null`.
    pub fn qjs_request(&mut self, id: &RequestIdentity<'_>) -> Vec<u8> {
        let a: Vec<Val> = id.fields().iter().map(|f| self.str_arg(f)).collect();
        let mut r = [Val::I64(0)];
        self.call("qjs_request", &a, &mut r);
        let text = self.string(guest_address(&r[0]));
        self.release_args(&a);
        text
    }

    /// qjs_provide: the zone's answer to the request `id` names. `how`, `grants` and `reach` are its statements
    /// (solver/reply_record.h's words, the grants its sends relied on as solver/recipe.h's grants text, the
    /// asking documents' reach), `reply` the record's JSON (`null` for a network error) and `body` its bytes,
    /// None for a network error. Every operand is copied within the call.
    pub fn qjs_provide(
        &mut self,
        id: &RequestIdentity<'_>,
        how: &[u8],
        grants: &[u8],
        reach: &[u8],
        reply: &[u8],
        body: Option<&[u8]>,
    ) {
        let mut a: Vec<Val> = id.fields().iter().map(|f| self.str_arg(f)).collect();
        a.push(self.str_arg(how));
        a.push(self.str_arg(grants));
        a.push(self.str_arg(reach));
        a.push(self.str_arg(reply));
        let len = body.map_or(0, <[u8]>::len);
        let len = u32::try_from(len)
            .expect("a reply body is shorter than qjs_provide's length parameter names");
        // A network error passes no bytes at all; an empty body passes an address and a zero.
        let body_arg = match body {
            Some(b) => Val::I64(to_guest_i64(self.place(b))),
            None => Val::I64(0),
        };
        a.push(body_arg);
        a.push(Val::I32(len as i32));
        self.call("qjs_provide", &a, &mut []);
        let placed = a.len() - 2;
        self.release_args(&a[..placed]);
        if body.is_some() {
            self.release(guest_address(&body_arg));
        }
    }

    /// qjs_decline: the zone's refusal of the pending line `line`, verbatim, for `reason`.
    pub fn qjs_decline(&mut self, line: &[u8], reason: &[u8]) {
        let a = [self.str_arg(line), self.str_arg(reason)];
        self.call("qjs_decline", &a, &mut []);
        self.release_args(&a);
    }

    /// qjs_host_reply: the zone's answer to the rendezvous `req` that is a network send, as qjs_provide's `how`,
    /// `grants`, `reach`, record and body (None for a network error). Every operand is copied within the call.
    pub fn qjs_host_reply(
        &mut self,
        req: u32,
        how: &[u8],
        grants: &[u8],
        reach: &[u8],
        reply: &[u8],
        body: Option<&[u8]>,
    ) {
        let mut a = vec![
            Val::I32(req as i32),
            self.str_arg(how),
            self.str_arg(grants),
            self.str_arg(reach),
            self.str_arg(reply),
        ];
        let len = body.map_or(0, <[u8]>::len);
        let len = u32::try_from(len)
            .expect("a reply body is shorter than qjs_host_reply's length parameter names");
        let body_arg = match body {
            Some(b) => Val::I64(to_guest_i64(self.place(b))),
            None => Val::I64(0),
        };
        a.push(body_arg);
        a.push(Val::I32(len as i32));
        self.call("qjs_host_reply", &a, &mut []);
        self.release_args(&a[1..5]);
        if body.is_some() {
            self.release(guest_address(&body_arg));
        }
    }

    /// qjs_host_answer: the zone's answer `json` to the rendezvous `req`, a completion of type `completion`, with
    /// bytes beside it (None: the answer carries none). Every operand is copied within the call.
    pub fn qjs_host_answer(&mut self, req: u32, json: &[u8], completion: u32, body: Option<&[u8]>) {
        let json_arg = self.str_arg(json);
        let len = u32::try_from(body.map_or(0, <[u8]>::len))
            .expect("an answer's body is shorter than qjs_host_answer's length parameter names");
        let body_arg = match body {
            Some(b) => Val::I64(to_guest_i64(self.place(b))),
            None => Val::I64(0),
        };
        let a = [
            Val::I32(req as i32),
            json_arg,
            Val::I32(completion as i32),
            body_arg,
            Val::I32(len as i32),
        ];
        self.call("qjs_host_answer", &a, &mut []);
        self.release(guest_address(&json_arg));
        if body.is_some() {
            self.release(guest_address(&body_arg));
        }
    }

    /// qjs_host_decline: the zone's refusal of the rendezvous `req` for `reason`; 1 when a parked flow held it.
    pub fn qjs_host_decline(&mut self, req: u32, reason: &[u8]) -> i32 {
        let a = [Val::I32(req as i32), self.str_arg(reason)];
        let mut r = [Val::I32(0)];
        self.call("qjs_host_decline", &a, &mut r);
        self.release_args(&a[1..]);
        i32_of(&r[0])
    }

    /// qjs_route: `record`, routed from the instance whose origin the zone stamps as `sender_origin`, due at
    /// the decimal `due` on this instance's reply clocks, sent at the decimal `sent` on the sender's own. Every
    /// operand is copied within the call.
    pub fn qjs_route(&mut self, record: &[u8], sender_origin: &[u8], due: &[u8], sent: &[u8]) {
        let a = [
            self.str_arg(record),
            self.str_arg(sender_origin),
            self.str_arg(due),
            self.str_arg(sent),
        ];
        self.call("qjs_route", &a, &mut []);
        self.release_args(&a);
    }

    /// qjs_world_gone: the world `world` of another instance is finished with.
    pub fn qjs_world_gone(&mut self, world: &[u8]) {
        let a = [self.str_arg(world)];
        self.call("qjs_world_gone", &a, &mut []);
        self.release_args(&a);
    }

    /// qjs_perform: the cross-agent operation `record` asked of this instance under the zone's `token`, due at the
    /// decimal `due` on this instance's reply clocks, asked at the decimal `sent` on the asker's own.
    pub fn qjs_perform(&mut self, token: &[u8], record: &[u8], due: &[u8], sent: &[u8]) {
        let a = [
            self.str_arg(token),
            self.str_arg(record),
            self.str_arg(due),
            self.str_arg(sent),
        ];
        self.call("qjs_perform", &a, &mut []);
        self.release_args(&a);
    }

    /// qjs_host_answer_remote: a peer timeline's completion for rendezvous `req`, answered at the decimal `sent` on
    /// the answering instance's reply clock (`-` with the zone's own answer); whether a flow took it.
    pub fn qjs_host_answer_remote(
        &mut self,
        req: u32,
        world: &[u8],
        marks: &[u8],
        sent: &[u8],
        completion: &[u8],
    ) -> i32 {
        let a = [
            Val::I32(req as i32),
            self.str_arg(world),
            self.str_arg(marks),
            self.str_arg(sent),
            self.str_arg(completion),
        ];
        let mut r = [Val::I32(0)];
        self.call("qjs_host_answer_remote", &a, &mut r);
        self.release_args(&a[1..]);
        i32_of(&r[0])
    }

    /// qjs_host_answers_exhausted: no peer timeline will answer rendezvous `req` again.
    pub fn qjs_host_answers_exhausted(&mut self, req: u32) {
        self.call(
            "qjs_host_answers_exhausted",
            &[Val::I32(req as i32)],
            &mut [],
        );
    }

    pub fn qjs_host_requests(&mut self) -> Vec<u8> {
        self.string_entry("qjs_host_requests")
    }

    pub fn qjs_host_notices(&mut self) -> Vec<u8> {
        self.string_entry("qjs_host_notices")
    }

    pub fn qjs_result(&mut self) -> Vec<u8> {
        self.string_entry("qjs_result")
    }

    pub fn qjs_result_next(&mut self) -> Vec<u8> {
        self.string_entry("qjs_result_next")
    }

    /// main.c's qjs_park_next: the park document's next page, empty after the last, read from the disk tier.
    pub fn qjs_park_next(&mut self) -> Vec<u8> {
        self.string_entry("qjs_park_next")
    }

    /// main.c's qjs_park_blob: the bytes of the park document's blob `i`, read from the disk tier.
    pub fn qjs_park_blob(&mut self, i: u32) -> Vec<u8> {
        let mut r = [Val::I64(0)];
        self.call("qjs_park_blob", &[Val::I32(i as i32)], &mut r);
        let at = guest_address(&r[0]);
        let n = u64::from(self.u32_entry("qjs_park_blob_bytes"));
        self.bytes_at(at, n)
    }

    /// main.c's qjs_park_blob_put: a blob of the residue qjs_begin takes, copied within the call.
    pub fn qjs_park_blob_put(&mut self, bytes: &[u8]) {
        let len = u32::try_from(bytes.len())
            .expect("a park blob is shorter than qjs_park_blob_put's length parameter names");
        let a = [
            Val::I64(to_guest_i64(self.place(bytes))),
            Val::I32(len as i32),
        ];
        self.call("qjs_park_blob_put", &a, &mut []);
        self.release_args(&a[..1]);
    }

    /// main.c's qjs_surface: the result document's surface rows, its first page; qjs_result_next pages it.
    pub fn qjs_surface(&mut self) -> Vec<u8> {
        self.string_entry("qjs_surface")
    }

    /// main.c's qjs_novelty_take: a page of the identities filed since the last take, empty after the last.
    pub fn qjs_novelty_take(&mut self) -> Vec<u8> {
        self.string_entry("qjs_novelty_take")
    }

    /// main.c's qjs_record_take: a page of the surface rows changed since the last take, empty after the last.
    pub fn qjs_record_take(&mut self) -> Vec<u8> {
        self.string_entry("qjs_record_take")
    }

    /// main.c's qjs_level1_account: the instance's Level 1 account record.
    pub fn qjs_level1_account(&mut self) -> Vec<u8> {
        self.string_entry("qjs_level1_account")
    }

    /// qjs_novelty_learn: one set text of the product's known identities for this instance's partition.
    pub fn qjs_novelty_learn(&mut self, text: &[u8]) {
        let a = [self.str_arg(text)];
        self.call("qjs_novelty_learn", &a, &mut []);
        self.release_args(&a);
    }

    /// main.c's qjs_set_platform_room: the host measures the platform's room (rl_platform_room_js).
    pub fn qjs_set_platform_room(&mut self) {
        self.call("qjs_set_platform_room", &[], &mut []);
    }

    /// main.c's qjs_set_spill_store: the host keeps the instance's disk tier (spill_js.c's store).
    pub fn qjs_set_spill_store(&mut self) {
        self.call("qjs_set_spill_store", &[], &mut []);
    }

    /// main.c's qjs_request_park: the frontier is written down from the next step boundary, a quantum a step, each
    /// answering PARKING until the last answers DONE.
    pub fn qjs_request_park(&mut self) {
        self.call("qjs_request_park", &[], &mut []);
    }

    /// main.c's qjs_park_room: how many bytes of this instance's park the store can keep.
    pub fn qjs_park_room(&mut self, bytes: u64) {
        self.call("qjs_park_room", &[Val::I64(to_guest_i64(bytes))], &mut []);
    }

    pub fn qjs_teardown(&mut self) {
        self.call("qjs_teardown", &[], &mut []);
    }

    pub fn qjs_request_paint_every_world(&mut self) {
        self.call("qjs_request_paint_every_world", &[], &mut []);
    }

    pub fn qjs_set_observed_world(&mut self) {
        self.call("qjs_set_observed_world", &[], &mut []);
    }

    pub fn qjs_set_presented(&mut self) {
        self.call("qjs_set_presented", &[], &mut []);
    }

    /// qjs_pace_clock: the instance's timers and frames keep real time.
    pub fn qjs_pace_clock(&mut self) {
        self.call("qjs_pace_clock", &[], &mut []);
    }

    /// qjs_paced_wait: the moment a stalled step waits for real time to reach.
    pub fn qjs_paced_wait(&mut self) -> Vec<u8> {
        self.string_entry("qjs_paced_wait")
    }

    /// qjs_paced_reached: real time has reached moment `ms` of the instance's clock.
    pub fn qjs_paced_reached(&mut self, ms: f64) {
        self.call("qjs_paced_reached", &[Val::F64(ms.to_bits())], &mut []);
    }

    pub fn qjs_set_popups_allowed(&mut self) {
        self.call("qjs_set_popups_allowed", &[], &mut []);
    }

    /// qjs_person_pointer: the person's mouse acted over the document named `doc`.
    pub fn qjs_person_pointer(&mut self, doc: &[u8], p: &PersonPointer) {
        let name = self.str_arg(doc);
        let f = |v: f64| Val::F64(v.to_bits());
        let a = [
            name,
            Val::I32(p.kind as i32),
            f(p.client.0),
            f(p.client.1),
            f(p.screen.0),
            f(p.screen.1),
            f(p.movement.0),
            f(p.movement.1),
            Val::I32(p.button as i32),
            Val::I32(p.buttons as i32),
            Val::I32(p.modifiers as i32),
            Val::I32(p.clicks as i32),
            Val::I32(p.act as i32),
        ];
        self.call("qjs_person_pointer", &a, &mut []);
        self.release_args(&[name]);
    }

    /// qjs_person_move_waiting: whether a move handed waits for its document's next task.
    pub fn qjs_person_move_waiting(&mut self) -> i32 {
        let mut r = [Val::I32(0)];
        self.call("qjs_person_move_waiting", &[], &mut r);
        i32_of(&r[0])
    }

    /// qjs_person_wheel: the person turned a mouse wheel over the document named `doc`.
    pub fn qjs_person_wheel(&mut self, doc: &[u8], w: &PersonWheel) {
        let name = self.str_arg(doc);
        let f = |v: f64| Val::F64(v.to_bits());
        let a = [
            name,
            f(w.client.0),
            f(w.client.1),
            f(w.screen.0),
            f(w.screen.1),
            f(w.delta.0),
            f(w.delta.1),
            Val::I32(w.modifiers as i32),
        ];
        self.call("qjs_person_wheel", &a, &mut []);
        self.release_args(&[name]);
    }

    /// qjs_person_traverse: the person's back or forward button, a traversal of the presented traversable by
    /// `delta` (never 0) to an entry of its active document.
    pub fn qjs_person_traverse(&mut self, delta: i32) {
        assert!(
            delta != 0,
            "a history traversal by a delta of 0, which is a reload"
        );
        self.call("qjs_person_traverse", &[Val::I32(delta)], &mut []);
    }

    /// qjs_apply_view_state: the zone's view state for the presented document, core/frame/view_state.h's records.
    pub fn qjs_apply_view_state(&mut self, records: &[u8]) {
        let a = [self.str_arg(records)];
        self.call("qjs_apply_view_state", &a, &mut []);
        self.release_args(&a);
    }

    /// qjs_person_hit_intent: the `data-intent` the person's last click hit, empty for none.
    pub fn qjs_person_hit_intent(&mut self) -> Vec<u8> {
        let mut r = [Val::I64(0)];
        self.call("qjs_person_hit_intent", &[], &mut r);
        self.string(guest_address(&r[0]))
    }

    /// qjs_person_leave: the person navigated the presented traversable to another instance's document, or
    /// closed the window presenting it (`closed`).
    pub fn qjs_person_leave(&mut self, closed: bool) {
        self.call("qjs_person_leave", &[Val::I32(i32::from(closed))], &mut []);
    }

    /// qjs_person_fragment: the person entered `url`, which differs from the presented document's in its fragment alone.
    pub fn qjs_person_fragment(&mut self, url: &[u8]) {
        let a = [self.str_arg(url)];
        self.call("qjs_person_fragment", &a, &mut []);
        self.release_args(&a);
    }

    /// qjs_person_command: the person chose the editing command `command` in the window's own menu.
    pub fn qjs_person_command(&mut self, command: &[u8]) {
        let a = [self.str_arg(command)];
        self.call("qjs_person_command", &a, &mut []);
        self.release_args(&a);
    }

    /// qjs_watch_proof: the person opened the proof whose witness carries `marker`.
    pub fn qjs_watch_proof(&mut self, marker: &[u8]) {
        let a = [self.str_arg(marker)];
        self.call("qjs_watch_proof", &a, &mut []);
        self.release_args(&a);
    }

    /// qjs_seat_history_entry: the session history entry the zone seats the root document at.
    pub fn qjs_seat_history_entry(&mut self, record: &[u8]) {
        let a = [self.str_arg(record)];
        self.call("qjs_seat_history_entry", &a, &mut []);
        self.release_args(&a);
    }

    /// qjs_set_readers: the pages that use what the root document stores.
    pub fn qjs_set_readers(&mut self, lines: &[u8]) {
        let a = [self.str_arg(lines)];
        self.call("qjs_set_readers", &a, &mut []);
        self.release_args(&a);
    }

    /// qjs_set_seen: how the server was `seen` to tell the root document's load from an attack's open of it.
    pub fn qjs_set_seen(&mut self, seen: &[u8]) {
        let a = [self.str_arg(seen)];
        self.call("qjs_set_seen", &a, &mut []);
        self.release_args(&a);
    }

    /// qjs_person_navigate: the person began a navigation of the presented traversable from the browser UI.
    pub fn qjs_person_navigate(&mut self) {
        self.call("qjs_person_navigate", &[], &mut []);
    }

    /// qjs_person_quit: the person asked to close the browser.
    pub fn qjs_person_quit(&mut self) {
        self.call("qjs_person_quit", &[], &mut []);
    }

    /// qjs_person_key: the person pressed or released a key in the presented window.
    pub fn qjs_person_key(&mut self, k: &PersonKey) {
        let strs = [
            self.str_arg(&k.key),
            self.str_arg(&k.code),
            self.str_arg(&k.text),
        ];
        let word = |v: u32| Val::I32(i32::from_ne_bytes(v.to_ne_bytes()));
        let a = [
            Val::I32(i32::from(k.pressed)),
            strs[0],
            strs[1],
            strs[2],
            word(k.location),
            word(k.key_code),
            word(k.modifiers),
            Val::I32(i32::from(k.repeat)),
        ];
        self.call("qjs_person_key", &a, &mut []);
        self.release_args(&strs);
    }

    /// qjs_person_resize: the person resized the presenting window, the display's next reading's lines;
    /// answers the record's refusal, empty when adopted.
    pub fn qjs_person_resize(&mut self, lines: &[u8]) -> Vec<u8> {
        let a = [self.str_arg(lines)];
        let mut r = [Val::I64(0)];
        self.call("qjs_person_resize", &a, &mut r);
        let text = self.string(guest_address(&r[0]));
        self.release_args(&a);
        text
    }

    /// qjs_set_replays_person: this solving instance re-executes the person's presented world.
    pub fn qjs_set_replays_person(&mut self) {
        self.call("qjs_set_replays_person", &[], &mut []);
    }

    /// qjs_person_act: the person's act that world stated, relayed; answers the record's refusal, empty when taken.
    pub fn qjs_person_act(&mut self, record: &[u8]) -> Vec<u8> {
        let a = [self.str_arg(record)];
        let mut r = [Val::I64(0)];
        self.call("qjs_person_act", &a, &mut r);
        let text = self.string(guest_address(&r[0]));
        self.release_args(&a);
        text
    }

    /// qjs_person_ended: the person's world this instance re-executes ended.
    pub fn qjs_person_ended(&mut self) {
        self.call("qjs_person_ended", &[], &mut []);
    }

    /// qjs_person_display: the display's next reading the person's window stated, adopted by the instance
    /// re-executing that world; answers the record's refusal, empty when adopted.
    pub fn qjs_person_display(&mut self, lines: &[u8]) -> Vec<u8> {
        let a = [self.str_arg(lines)];
        let mut r = [Val::I64(0)];
        self.call("qjs_person_display", &a, &mut r);
        let text = self.string(guest_address(&r[0]));
        self.release_args(&a);
        text
    }

    /// qjs_adopt_environment: the environment the instance runs under, `api call value` lines; answers the
    /// record's refusal, empty when adopted.
    pub fn qjs_adopt_environment(&mut self, lines: &[u8]) -> Vec<u8> {
        let a = [self.str_arg(lines)];
        let mut r = [Val::I64(0)];
        self.call("qjs_adopt_environment", &a, &mut r);
        let text = self.string(guest_address(&r[0]));
        self.release_args(&a);
        text
    }

    /// qjs_paint, then the registers it wrote, in main.c's order: the image is rendered first and each entry
    /// beside it states a fact about that render. The run is copied out before any further call, which would
    /// free it. The answer is the instance's, so its shape is refused by `Picture::check` in the zone.
    pub fn qjs_paint(&mut self) -> Picture {
        let mut r = [Val::I64(0)];
        self.call("qjs_paint", &[], &mut r);
        self.picture(guest_address(&r[0]))
    }

    /// qjs_paint_document: `qjs_paint` for the instance's document named `doc`.
    pub fn qjs_paint_document(&mut self, doc: &[u8]) -> Picture {
        let a = [self.str_arg(doc)];
        let mut r = [Val::I64(0)];
        self.call("qjs_paint_document", &a, &mut r);
        let p = self.picture(guest_address(&r[0]));
        self.release_args(&a);
        p
    }

    /// qjs_paint_serial: which frame a paint of `doc` (empty for `qjs_paint`'s) would read.
    pub fn qjs_paint_serial(&mut self, doc: &[u8]) -> Vec<u8> {
        let a = [self.str_arg(doc)];
        let mut r = [Val::I64(0)];
        self.call("qjs_paint_serial", &a, &mut r);
        let line = self.string(guest_address(&r[0]));
        self.release_args(&a);
        line
    }

    /// qjs_paint_ahead: the page's document with `margin` device pixels past the window's edges.
    pub fn qjs_paint_ahead(&mut self, margin: u64) -> Vec<u8> {
        let margin =
            u32::try_from(margin).expect("the zone asks for less than a coordinate counts");
        let mut r = [Val::I64(0)];
        self.call("qjs_paint_ahead", &[Val::I32(margin as i32)], &mut r);
        let at = guest_address(&r[0]);
        let n = u64::from(self.u32_entry("qjs_paint_ahead_bytes"));
        self.bytes_at(at, n)
    }

    /// The picture whose first run `qjs_paint` or `qjs_paint_document` answered at `px`, with its registers.
    fn picture(&mut self, px: u64) -> Picture {
        let n = u64::from(self.u32_entry("qjs_paint_bytes"));
        let framed = self.u32_entry("qjs_paint_framed") == 1;
        let complete = self.u32_entry("qjs_paint_complete") == 1;
        let loaded = self.u32_entry("qjs_paint_loaded") == 1;
        let [_, canvas @ ..] = self.u32_entry("qjs_paint_canvas_color").to_be_bytes();
        let width = self.u32_entry("qjs_paint_width");
        let height = self.u32_entry("qjs_paint_height");
        let rgba = if px == 0 {
            assert!(n == 0, "qjs_paint answered no image and {n} bytes of one");
            Vec::new()
        } else {
            self.bytes_at(px, n)
        };
        let world = self.string_entry("qjs_paint_world");
        let mut r = [Val::I64(0)];
        self.call("qjs_paint_title", &[], &mut r);
        let at = guest_address(&r[0]);
        let title_n = u64::from(self.u32_entry("qjs_paint_title_bytes"));
        let title = String::from_utf8(self.bytes_at(at, title_n)).unwrap_or_else(|e| {
            panic!("qjs_paint_title answered bytes that are not UTF-8, which main.c asserts: {e}")
        });
        let grade = match self.string_entry("qjs_paint_forced").as_slice() {
            b"baseline" => Grade::Baseline,
            b"unforced" => Grade::Unforced,
            b"forced" => Grade::Forced,
            g => panic!(
                "qjs_paint_forced answered {:?}, outside main.c's three words",
                String::from_utf8_lossy(g)
            ),
        };
        Picture {
            world,
            title,
            grade,
            framed,
            complete,
            loaded,
            canvas,
            width,
            height,
            rgba,
            layers: self.paint_layers(n),
        }
    }

    /// The layers above a picture's first (qjs_paint_layers' lines, main.c's grammar), each further picture
    /// `n` bytes. A line outside the grammar is the engine's own defect and ends this process.
    fn paint_layers(&mut self, n: u64) -> Vec<PaintLayer> {
        let text = String::from_utf8(self.string_entry("qjs_paint_layers"))
            .unwrap_or_else(|e| panic!("qjs_paint_layers answered bytes that are not UTF-8: {e}"));
        let mut lines = text.lines();
        let mut layers = Vec::new();
        let mut k = 0u32;
        let num = |w: Option<&str>| -> f64 {
            let w = w
                .unwrap_or_else(|| panic!("qjs_paint_layers ended a surface line early: {text:?}"));
            w.parse()
                .unwrap_or_else(|e| panic!("qjs_paint_layers wrote {w:?}, not a number: {e}"))
        };
        if text.is_empty() {
            return layers;
        }
        assert_eq!(
            lines.next(),
            Some("picture"),
            "qjs_paint_layers does not open with the first picture: {text:?}"
        );
        for line in lines {
            let mut w = line.split(' ');
            layers.push(match w.next() {
                Some("picture") => {
                    k += 1;
                    let mut r = [Val::I64(0)];
                    self.call("qjs_paint_picture", &[Val::I32(k as i32)], &mut r);
                    PaintLayer::Picture(self.bytes_at(guest_address(&r[0]), n))
                }
                Some("surface") => {
                    let document = w
                        .next()
                        .unwrap_or_else(|| {
                            panic!(
                                "qjs_paint_layers wrote a surface line with no document: {line:?}"
                            )
                        })
                        .to_owned();
                    let origin = (num(w.next()) as i32, num(w.next()) as i32);
                    let mut v = [0f64; 12];
                    for x in &mut v {
                        *x = num(w.next());
                    }
                    PaintLayer::Surface {
                        document,
                        origin,
                        clip: [v[0], v[1], v[2], v[3]],
                        radii: [v[4], v[5], v[6], v[7], v[8], v[9], v[10], v[11]],
                    }
                }
                Some("group") => PaintLayer::GroupBegin(num(w.next())),
                Some("end") => PaintLayer::GroupEnd,
                _ => panic!("qjs_paint_layers wrote the line {line:?}, outside main.c's grammar"),
            });
        }
        layers
    }

    /// An entry answering an `int` or `unsigned` (an i32 on the wire), as the u32 its bits are.
    fn u32_entry(&mut self, name: &str) -> u32 {
        let mut r = [Val::I32(0)];
        self.call(name, &[], &mut r);
        match r[0] {
            Val::I32(v) => v as u32,
            ref other => panic!("`{name}` answered {other:?} where its checked type is i32"),
        }
    }
}
