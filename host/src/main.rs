//! The native host's first member: one engine instance of the shipped WASM build, in its own sandboxed engine
//! process, seated at one document and stepped until its frontier is done, its result document printed as
//! `@RESULT <json>`. The same binary is the engine process when started with `--type=engine`.
//!
//!   apiclient-host --engine <qjs.wasm> --net-process <apiclient-net-process> --ca-bundle <pem>
//!                  --store <object store> < one `document` record
//!
//! The record is test_forced.c's `--abi` document record (engine/top_level_facts.mjs's documentRecord composes
//! it), so the native engine build and this host are seated from one statement of the document and its facts,
//! and their answers are compared over identical inputs. Fields are tab-separated; bytes cross base64'd.

use std::io::{BufRead, Write};
use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use apiclient_check::dfail;
use apiclient_engine::abi::{ENGINE_STEP_DONE, ENGINE_STEP_STALLED, ENGINE_STEP_YIELD, InitFacts};
use apiclient_engine::engine_process;
use apiclient_engine::module_cache;
use apiclient_engine::process::{EngineFailure, EngineProcess};
use apiclient_net::NetProcess;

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

/// The test_forced.c abi_main order: init, load to completion, the peer reference and arrival, begin.
fn seat(inst: &mut EngineProcess, rec: &[u8]) -> Result<(), EngineFailure> {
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
    let r = inst.qjs_init(&html, &facts)?;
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
    inst.qjs_set_referenced(referenced == b"1")?;
    inst.qjs_set_arrival(arrival)?;
    inst.qjs_begin(b"", b"")
}

/// An engine's answer is input: one outside what the ABI states is the engine failing, never a zone assert.
fn refuse_unless(ok: bool, why: String) -> Result<(), EngineFailure> {
    if ok { Ok(()) } else { Err(EngineFailure(why)) }
}

/// Steps the frontier until it is done or stalls unpaid. This member pays no request yet (`_net` is the send it
/// will pay through) and has no peer: a request the frontier owes or a cross-instance notice is a capability
/// this host does not have yet.
fn run(inst: &mut EngineProcess, _net: &mut NetProcess) -> Result<(), EngineFailure> {
    loop {
        let step = inst.qjs_step()?;
        if !inst.qjs_host_notices()?.is_empty() {
            dfail!(
                "the engine posted a cross-instance notice and this host has no instance registry to route it; \
                 build the registry that holds one instance per agent cluster"
            );
            return Ok(());
        }
        if step == ENGINE_STEP_DONE {
            return Ok(());
        }
        refuse_unless(
            step == ENGINE_STEP_YIELD || step == ENGINE_STEP_STALLED,
            format!("qjs_step answered {step}"),
        )?;
        if !inst.qjs_pending()?.is_empty() || !inst.qjs_host_requests()?.is_empty() {
            dfail!(
                "the frontier owes a request and this host pays none; build the payment: the zone's egress \
                 decision over each pending request, NetProcess::send for one it allows, and qjs_provide or \
                 qjs_decline with the answer"
            );
            return Ok(());
        }
        if step == ENGINE_STEP_STALLED {
            return Ok(());
        }
    }
}

fn main() {
    apiclient_sandbox::enter_reaper_if_requested();
    if std::env::args().nth(1).as_deref() == Some(engine_process::SWITCH) {
        engine_process::main();
    }
    apiclient_check::install();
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

fn host_main() -> Result<(), EngineFailure> {
    let args: Vec<String> = std::env::args().collect();
    const USAGE: &str = "usage: apiclient-host --engine <qjs.wasm> --net-process <apiclient-net-process> --ca-bundle <pem> --store <object store> < document-record";
    let arg = |name: &str| {
        args.windows(2)
            .find(|w| w[0] == name)
            .map(|w| w[1].clone())
            .expect(USAGE)
    };
    let wasm = arg("--engine");
    // The network process, the zone's only route to the network, runs for the host's lifetime.
    let mut net = NetProcess::spawn(
        Path::new(&arg("--net-process")),
        Path::new(&arg("--ca-bundle")),
    );
    // One engine process for the one agent cluster this member seats.
    let mut inst =
        EngineProcess::spawn(&module_cache::compiled(&wasm, Path::new(&arg("--store"))))?;
    let rec = read_record();
    seat(&mut inst, &rec)?;
    run(&mut inst, &mut net)?;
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
    drop(out);
    std::io::stdout()
        .flush()
        .unwrap_or_else(|e| panic!("the result could not be flushed: {e}"));
    inst.qjs_teardown()
}
