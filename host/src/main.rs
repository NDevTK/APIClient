//! The native host's first member: one engine instance of the shipped WASM build, in its own sandboxed engine
//! process, seated at one document and stepped until its frontier is done, every request it is owed paid through
//! the zone, its result document printed as `@RESULT <json>`. The same binary is the engine process when started
//! with `--type=engine`.
//!
//!   apiclient-host --engine <qjs.wasm> --store <object store> --net-process <apiclient-net-process>
//!                  --ca-bundle <pem> (--seed <url> | < one `document` record)
//!
//! `--engine-native <qjs-native>` in place of both runs the native engine build as the engine process, unsandboxed
//! for a debugger: a development vehicle its `@DEVENGINE` record states. The shipped path is the WASM engine.
//!
//! With `--seed`, the zone navigates to the address a person named, as a browser loads a typed address, and seats
//! the document its reply is. Otherwise the record is test_forced.c's `--abi` document record
//! (engine/top_level_facts.mjs's documentRecord composes it), so the native engine build and this host are
//! seated from one statement of the document and its facts. Fields are tab-separated; bytes cross base64'd.

mod fetch;
mod notice;
mod pay;
mod registry;
mod requests;

use std::io::{BufRead, Write};
use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use apiclient_engine::abi::{ENGINE_STEP_DONE, ENGINE_STEP_STALLED, ENGINE_STEP_YIELD, InitFacts};
use apiclient_engine::engine_process;
use apiclient_engine::module_cache;
use apiclient_engine::process::{EngineFailure, EngineProcess, Limits};
use apiclient_net::NetProcess;
use apiclient_sandbox::Refused;
use apiclient_sandbox::pump::Pump;
use sha2::{Digest, Sha256};

use url::Url;

use fetch::DocumentRecord;
use registry::{InstanceId, Registry, Seated, requests_oac};

/// A document the zone seated in the instance: its seat in the registry, and whether its response requests an
/// origin-keyed agent cluster (registry::requests_oac).
struct Seating {
    seated: Seated,
    requests_oac: bool,
}

/// HTML §8.1.3.5 Secure contexts for a document's environment whose top-level creation URL is `url`.
fn secure_context(url: &str) -> bool {
    !url.starts_with("data:") && apiclient_zone::request_referrer::url_potentially_trustworthy(url)
}

fn site_of(url: &str) -> String {
    fetch::site_of_url(
        &Url::parse(url)
            .unwrap_or_else(|e| panic!("a seated document's URL {url:?} is not a URL: {e}")),
    )
}

fn read_record() -> Vec<u8> {
    let mut line = Vec::new();
    let n = std::io::stdin()
        .lock()
        .read_until(b'\n', &mut line)
        .unwrap_or_else(|e| panic!("the document record could not be read: {e}"));
    assert!(
        n > 0,
        "this host was started with no document record on its standard input"
    );
    if line.last() == Some(&b'\n') {
        line.pop();
    }
    line
}

/// The record's fields in order; a missing one is a writer and this reader disagreeing about the grammar.
struct Fields<'a> {
    rest: Option<&'a [u8]>,
}

impl<'a> Fields<'a> {
    fn take(&mut self, what: &str) -> &'a [u8] {
        let f = self.rest.unwrap_or_else(|| {
            panic!("the document record carries no field where its {what} belongs")
        });
        match f.iter().position(|&b| b == b'\t') {
            Some(i) => {
                self.rest = Some(&f[i + 1..]);
                &f[..i]
            }
            None => {
                self.rest = None;
                f
            }
        }
    }

    /// A field carrying bytes: RFC 4648 §4 base64 with padding, as Node's Buffer writes it.
    fn take_bytes(&mut self, what: &str) -> Vec<u8> {
        let b64 = self.take(what);
        STANDARD
            .decode(b64)
            .unwrap_or_else(|e| panic!("the {what} field is not padded base64: {e}"))
    }
}

/// The test_forced.c abi_main order (init, load to completion, the peer reference and arrival, begin), with the
/// zone's statements the extension's bridge makes in that window: the agent's cookies, the attacker's site and
/// the module's digest.
fn seat_document(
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

/// A record's document, seated; answers the zone's record of it, which a record states as a person's own.
fn seat(inst: &mut EngineProcess, rec: &[u8], digest: &[u8]) -> Result<Seating, EngineFailure> {
    let mut p = Fields { rest: Some(rec) };
    assert!(
        p.take("verb") == b"document",
        "the record is not a `document` record"
    );
    let url = p.take("address");
    let doc_id = p.take("document name");
    let headers = p.take_bytes("response header block");
    let html = p.take_bytes("document bytes");
    let top_level_url = p.take("top-level creation URL");
    let csp = p.take_bytes("inherited CSP list");
    let csp_ro = p.take_bytes("inherited CSP report-only list");
    let facts = InitFacts {
        url,
        doc_id,
        headers: &headers,
        top_level_url,
        inherited_csp: &csp,
        inherited_csp_report_only: &csp_ro,
        inherited_csp_self_origin: p.take("inherited CSP self-origin"),
        inherited_coep: p.take("inherited embedder policy"),
        inherited_coep_endpoint: p.take("inherited embedder policy reporting endpoint"),
        inherited_coep_report_only: p.take("inherited embedder policy report-only value"),
        inherited_coep_report_only_endpoint: p
            .take("inherited embedder policy report-only endpoint"),
        inherited_referrer_policy: p.take("inherited referrer policy"),
        parent_navigable: p.take("parent navigable"),
        opener_navigable: p.take("opener navigable"),
        container_policy: p.take("container permissions policy"),
        ancestor_origins: p.take("ancestor origins"),
        frame_owner: p.take("container frame element margins"),
        creation_sandbox_flags: p.take("creation sandboxing flags"),
    };
    let referenced = p.take("peer reference");
    let arrival = p.take("arrival grade");
    if let Some(extra) = p.rest {
        panic!(
            "the document record carries a field after its last: [{}]",
            String::from_utf8_lossy(extra)
        );
    }
    assert!(
        referenced == b"0" || referenced == b"1",
        "the peer reference `{}` is neither 0 nor 1",
        String::from_utf8_lossy(referenced)
    );
    seat_document(
        inst,
        &html,
        &facts,
        referenced == b"1",
        arrival,
        None,
        digest,
    )?;
    let header_list: Vec<(Vec<u8>, Vec<u8>)> = headers
        .split(|&b| b == b'\n')
        .filter(|l| !l.is_empty())
        .map(|l| {
            let at = l
                .windows(2)
                .position(|w| w == b": ")
                .unwrap_or_else(|| panic!("the record's header block holds a line with no `: `"));
            (l[..at].to_vec(), l[at + 2..].to_vec())
        })
        .collect();
    let top_level = String::from_utf8_lossy(top_level_url).into_owned();
    let record: DocumentRecord = pay::observed_record(
        &String::from_utf8_lossy(doc_id),
        &String::from_utf8_lossy(url),
    )
    .unwrap_or_else(|why| panic!("the document record's address is not a URL: {why}"));
    Ok(Seating {
        requests_oac: requests_oac(&header_list, secure_context(&top_level)),
        seated: Seated {
            top_level_site: site_of(&top_level),
            record,
        },
    })
}

/// The document a person named at `seed`: the zone navigates to it (HTML §7.4.2.2 Beginning navigation, a
/// typed address: no initiator, user-activated) and seats the reply at its response URL (the last of its URL
/// list), its agent's cookie store holding the zone's document-visible view for that URL (main.c's
/// qjs_receive_cookies). A top-level document a person names has the facts engine/top_level_facts.mjs states
/// for one: nothing inherited, no parent, opener or container, the empty creation sandboxing flag set, no peer
/// reference, and the arrival `observed,undriven,unpinned`. The seed's own load failing ends the session with
/// no result, since there is no document.
fn seed(
    inst: &mut EngineProcess,
    net: &mut NetProcess,
    zone: &mut fetch::ZoneFetch,
    seed: &str,
    digest: &[u8],
) -> Result<Seating, EngineFailure> {
    let doc = pay::navigate_seed(net, zone, seed).unwrap_or_else(|why| {
        eprintln!("[host] the session ended: {why}");
        std::process::exit(1);
    });
    let url = doc.url.as_bytes();
    let facts = InitFacts {
        url,
        doc_id: doc.name.as_bytes(),
        headers: &doc.header_block,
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
        opener_navigable: b"N",
        container_policy: b"null",
        ancestor_origins: b"none",
        frame_owner: b"-,-",
        creation_sandbox_flags: b"none",
    };
    let cookies = zone.document_view_pairs(&doc.url);
    seat_document(
        inst,
        &doc.body,
        &facts,
        false,
        b"observed,undriven,unpinned",
        Some(cookies.as_bytes()),
        digest,
    )?;
    // A top-level document's top-level creation URL is its own.
    Ok(Seating {
        requests_oac: requests_oac(&doc.headers, secure_context(&doc.url)),
        seated: Seated {
            top_level_site: site_of(&doc.url),
            record: doc.record,
        },
    })
}

/// SHA-256 of the engine file at `path`, lower-case hex: the module, or the native program, the instance runs.
fn file_digest(path: &str) -> String {
    let bytes = std::fs::read(path)
        .unwrap_or_else(|e| panic!("the engine file {path} could not be read: {e}"));
    Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `--engine-native`: the development vehicle (EngineProcess::spawn_native_for_dev), a command-line option as
/// Chromium's `--no-sandbox` is, in either build regime so the vehicle stage compares both. Its record precedes
/// everything the run writes, so no reading of the run is taken for the shipped engine's.
fn native_engine(pump: &Pump, program: &str, limits: Limits) -> (EngineProcess, String) {
    // The vehicle is the native engine build, which this host builds on Linux only: elsewhere it is refused,
    // and nothing runs.
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (pump, program, limits);
        refused(&Refused(
            "the native engine vehicle (--engine-native) is built on Linux only; run the shipped engine \
             with --engine"
                .to_owned(),
        ))
    }
    #[cfg(target_os = "linux")]
    {
        let digest = file_digest(program);
        apiclient_check::emit(&format!(
            "@DEVENGINE {{\"program\":{},\"digest\":\"{digest}\",\"sandboxed\":false}}\n",
            serde_json::Value::String(program.to_owned())
        ));
        (
            EngineProcess::spawn_native_for_dev(pump, Path::new(program), limits),
            digest,
        )
    }
}

/// An engine's answer is input: one outside what the ABI states is the engine failing, never a zone assert.
fn refuse_unless(ok: bool, why: String) -> Result<(), EngineFailure> {
    if ok { Ok(()) } else { Err(EngineFailure(why)) }
}

/// Steps the frontier until it is done or stalls unpaid, paying every request it lists, answering every
/// rendezvous it lists and judging every notice it posts between steps.
fn run(
    inst: &mut EngineProcess,
    net: &mut NetProcess,
    zone: &mut fetch::ZoneFetch,
    reg: &Registry,
    at: InstanceId,
) -> Result<(), EngineFailure> {
    let mut held = requests::Held::default();
    // A real page's frontier rarely drains, so the surface is printed as it grows, on extension/bridge.js's
    // PARTIAL_MS cadence: an output cadence, which orders nothing the scheduler runs.
    let mut last_partial = std::time::Instant::now();
    let mut parking = false;
    loop {
        // The person asked the host to stop. A resting member is paged, never dropped, so the frontier is
        // written down at the next step boundary, whose step answers DONE (main.c's qjs_request_park), and the
        // result is printed as at any end, then the park document (qjs_park_next). Named residual. Not covered:
        // the zone keeps the park document nowhere. Next diff builds: its write to the host's frontier store and
        // the next run's qjs_begin from it. How its absence would show: a stopped seed's next run starting from
        // the seed.
        if !parking && apiclient_sandbox::platform::stop_requested() {
            inst.qjs_request_park()?;
            parking = true;
        }
        let step = inst.qjs_step()?;
        if last_partial.elapsed() >= std::time::Duration::from_millis(750) {
            inst.qjs_emit_partial(false)?;
            last_partial = std::time::Instant::now();
        }
        let notices = String::from_utf8(inst.qjs_host_notices()?)
            .map_err(|_| EngineFailure("the engine's notices are not UTF-8".to_owned()))?;
        for line in notices.split('\n').filter(|l| !l.is_empty()) {
            notice::judge(zone, reg, &mut held, at, line)?;
        }
        if step == ENGINE_STEP_DONE {
            return Ok(());
        }
        refuse_unless(
            step == ENGINE_STEP_YIELD || step == ENGINE_STEP_STALLED,
            format!("qjs_step answered {step}"),
        )?;
        let asked = String::from_utf8(inst.qjs_host_requests()?)
            .map_err(|_| EngineFailure("the engine's host requests are not UTF-8".to_owned()))?;
        for line in asked.split('\n').filter(|l| !l.is_empty()) {
            requests::answer(inst, net, zone, reg, &mut held, at, line)?;
        }
        let pending = inst.qjs_pending()?;
        if pending.is_empty() && asked.is_empty() {
            if step == ENGINE_STEP_STALLED {
                return Ok(());
            }
            continue;
        }
        let text = String::from_utf8(pending)
            .map_err(|_| EngineFailure("the engine's pending list is not UTF-8".to_owned()))?;
        for line in text.split('\n').filter(|l| !l.is_empty()) {
            pay::pay_line(inst, net, zone, reg, at, line)?;
        }
    }
}

fn main() {
    apiclient_sandbox::enter_reaper_if_requested();
    if std::env::args().nth(1).as_deref() == Some(engine_process::SWITCH) {
        engine_process::main();
    }
    apiclient_check::install();
    if std::env::args().any(|a| a == "--sandbox-selftest") {
        sandbox_selftest();
    }
    apiclient_sandbox::platform::arm_stop_request();
    if let Err(f) = host_main() {
        // The engine failed and the zone did not: the failure is reported, and the run has no result.
        apiclient_check::emit(&apiclient_check::record(
            "@E",
            "engine",
            "EngineFailure",
            file!(),
            line!(),
            &f.0,
        ));
        std::process::exit(1);
    }
}

/// `apiclient-host --sandbox-selftest`: this binary's own engine role started, sealed and ended under its
/// sandbox (engine_process::SELFTEST), so what the real binary loads at startup meets the role's policy.
fn sandbox_selftest() -> ! {
    apiclient_sandbox::available().unwrap_or_else(|r| refused(&r));
    let me = std::env::current_exe().expect("this binary's path");
    let pump = Pump::new();
    let inst = EngineProcess::spawn_program_for_test(
        &pump,
        &me,
        &[
            std::ffi::OsStr::new("apiclient-engine"),
            std::ffi::OsStr::new(engine_process::SWITCH),
            std::ffi::OsStr::new(engine_process::SELFTEST),
        ],
        b"",
    )
    .unwrap_or_else(|r| refused(&r));
    match inst.qjs_teardown() {
        Ok(()) => {
            println!("sandbox selftest: the engine role started, sealed and ended Code(0)");
            std::process::exit(0);
        }
        Err(f) => {
            println!("sandbox selftest: {}", f.0);
            std::process::exit(1);
        }
    }
}

/// The system cannot sandbox a process the zone needs: the refusal is reported and nothing runs unsandboxed.
fn refused(r: &Refused) -> ! {
    apiclient_check::emit(&apiclient_check::record(
        "@E",
        "sandbox",
        "Refused",
        file!(),
        line!(),
        &r.0,
    ));
    std::process::exit(1);
}

fn host_main() -> Result<(), EngineFailure> {
    let args: Vec<String> = std::env::args().collect();
    const USAGE: &str = "usage: apiclient-host (--engine <qjs.wasm> --store <object store> | --engine-native <qjs-native program>) --net-process <apiclient-net-process> --ca-bundle <pem> [--room-cap <bytes>] [--spill-share <bytes>] (--seed <url> | < document-record) | --sandbox-selftest";
    let opt = |name: &str| args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone());
    let arg = |name: &str| opt(name).expect(USAGE);
    // Nothing starts where no sandbox can: the refusal names what the system withholds.
    apiclient_sandbox::available().unwrap_or_else(|r| refused(&r));
    // The zone's one event loop over its sandboxed processes.
    let pump = Pump::new();
    // The network process, the zone's only route to the network, runs for the host's lifetime.
    let mut net = NetProcess::spawn(
        &pump,
        Path::new(&arg("--net-process")),
        Path::new(&arg("--ca-bundle")),
    )
    .unwrap_or_else(|r| refused(&r));
    // Test inputs, stated in the run's output: a ceiling on the instance's memory and a share of disk for its
    // spill tier below what the zone computes, so pressure can be observed on a machine with more.
    let number = |name: &str| {
        args.windows(2).find(|w| w[0] == name).map(|w| {
            w[1].parse::<u64>()
                .unwrap_or_else(|e| panic!("{name} takes a byte count: {e}"))
        })
    };
    let limits = Limits {
        ram_ceiling: number("--room-cap"),
        spill_share: number("--spill-share"),
    };
    if let Some(cap) = limits.ram_ceiling {
        apiclient_check::emit(&format!("@ROOMCAP {{\"bytes\":{cap}}}\n"));
    }
    if let Some(share) = limits.spill_share {
        apiclient_check::emit(&format!("@SPILLSHARE {{\"bytes\":{share}}}\n"));
    }
    // One engine process for the one agent cluster this member seats, and the zone's statement of which
    // engine it runs.
    let (mut inst, digest) = match (opt("--engine"), opt("--engine-native")) {
        (Some(wasm), None) => {
            let inst = EngineProcess::spawn(
                &pump,
                &module_cache::compiled(&wasm, Path::new(&arg("--store"))),
                limits,
            )
            .unwrap_or_else(|r| refused(&r));
            (inst, file_digest(&wasm))
        }
        (None, Some(program)) => native_engine(&pump, &program, limits),
        _ => panic!("{USAGE}"),
    };
    let mut zone = fetch::ZoneFetch::new();
    let seeded = args
        .windows(2)
        .find(|w| w[0] == "--seed")
        .map(|w| w[1].clone());
    let seating = match seeded {
        Some(url) => seed(&mut inst, &mut net, &mut zone, &url, digest.as_bytes())?,
        None => seat(&mut inst, &read_record(), digest.as_bytes())?,
    };
    // The person's top-level traversable opens the registry's one browsing context group, and the instance
    // holds the agent cluster its first document is given.
    let mut reg = Registry::new();
    let at =
        InstanceId(inst.peer_id().ok_or_else(|| {
            EngineFailure("the engine process ended while it was seated".to_owned())
        })?);
    let url = Url::parse(&seating.seated.record.url)
        .unwrap_or_else(|e| panic!("the seated document's URL is not a URL: {e}"));
    let cluster = reg.agent_cluster_key(&url, seating.requests_oac);
    reg.add_instance(at, cluster, seating.seated.record.origin.clone());
    reg.seat(at, seating.seated);
    run(&mut inst, &mut net, &mut zone, &reg, at)?;
    let mut out = std::io::stdout().lock();
    let mut put = |b: &[u8]| {
        out.write_all(b)
            .unwrap_or_else(|e| panic!("the result could not be written: {e}"))
    };
    put(b"@RESULT ");
    put(&inst.qjs_result()?);
    loop {
        let page = inst.qjs_result_next()?;
        if page.is_empty() {
            break;
        }
        put(&page);
    }
    put(b"\n");
    // The park document, the ';'-joined records qjs_begin takes, on its own line a page at a time, so the zone holds
    // one page of it however long it is.
    let mut parked = false;
    loop {
        let page = inst.qjs_park_next()?;
        if page.is_empty() {
            break;
        }
        if !parked {
            put(b"@PARK ");
            parked = true;
        }
        put(&page);
    }
    if parked {
        put(b"\n");
    }
    drop(out);
    std::io::stdout()
        .flush()
        .unwrap_or_else(|e| panic!("the result could not be flushed: {e}"));
    inst.qjs_teardown()
}
