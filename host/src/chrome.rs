//! The chrome process: the host's tab strip and toolbar, drawn by an engine instance of their own in
//! host/sandbox's chrome role from the chrome document (chrome_document.rs) the zone composes from its view
//! state. The instance is never handed page bytes: its one document is the zone's, at the host's own address,
//! and a policy that runs no script and loads nothing beside it. It runs on a zone thread of its own with its own
//! pump, so no step of the session's delays a chrome frame, and its frames reach the window's thread as checked
//! pictures, which the zone composites above the page's.

use std::sync::mpsc::Receiver;

use apiclient_engine::abi::{ENGINE_STEP_DONE, ENGINE_STEP_STALLED, ENGINE_STEP_YIELD};
use apiclient_engine::process::{EngineFailure, EngineProcess, Limits};
use apiclient_engine::protocol::{Grade, Picture};
use apiclient_sandbox::Role;
use apiclient_sandbox::pump::Pump;

use crate::chrome_document::{self, ChromeState};
use crate::session::{Begin, EngineBinary, refuse_unless, seat_document, top_level_facts};

/// The chrome document's address: the host's own, under `invalid.`, which no resolver answers (RFC 6761 §6.4
/// Domain Name Reservation Considerations for "invalid."). A special scheme's, so its origin is a tuple (URL §4.7
/// Origin), which a top-level document's creation URL then names.
const ADDRESS: &[u8] = b"https://chrome.invalid/";

/// The chrome document's response headers: an HTML document whose policy admits its inline style and nothing
/// else, so a byte that escaped `chrome_document::text` could still run no script and load nothing.
const HEADERS: &[u8] = b"Content-Type: text/html; charset=utf-8\n\
Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'";

/// What the chrome thread runs on: the session's engine, its digest, and the environment lines it states, the
/// display's with the chrome's band as the viewport.
pub struct ChromeEngine {
    pub engine: EngineBinary,
    pub digest: String,
    pub environment: String,
    pub ram_ceiling: Option<u64>,
}

/// The chrome thread's loop: each state the zone hands over is drawn and its picture handed to `show`; states
/// handed while one is drawn are skipped for the newest. It ends when the zone drops its end. Named residual.
/// Not covered: the chrome document replaced in its instance; each state is drawn by a fresh instance seating
/// its document. Next diff builds the zone's navigation of the chrome's traversable to the new document. How its
/// absence would show: a state change taking an instance's start-up before its frame.
pub fn run(
    e: ChromeEngine,
    states: Receiver<ChromeState>,
    mut show: impl FnMut(Picture),
) -> Result<(), EngineFailure> {
    let pump = Pump::new();
    let mut shown: Option<ChromeState> = None;
    while let Ok(mut state) = states.recv() {
        state = states.try_iter().last().unwrap_or(state);
        if shown.as_ref() == Some(&state) {
            continue;
        }
        show(draw(&pump, &e, &state)?);
        shown = Some(state);
    }
    Ok(())
}

/// `state`'s chrome document seated in a new instance of the chrome role, stepped until it rests on the
/// person's next act, and its picture.
fn draw(pump: &Pump, e: &ChromeEngine, state: &ChromeState) -> Result<Picture, EngineFailure> {
    // Its own disk tier at the default budget: the chrome's document is the zone's and never near it.
    let limits = Limits {
        ram_ceiling: e.ram_ceiling,
        ..Limits::default()
    };
    let mut p = match &e.engine {
        EngineBinary::Wasm(compiled) => EngineProcess::spawn(pump, Role::Chrome, compiled, limits)
            .unwrap_or_else(|r| crate::refused(&r)),
        #[cfg(target_os = "linux")]
        EngineBinary::Native(program) => {
            EngineProcess::spawn_native_for_dev(pump, Role::Chrome, program, limits)
        }
    };
    // The chrome is one world the person sees, presented while the window is open.
    p.qjs_set_observed_world()?;
    p.qjs_adopt_environment(e.environment.as_bytes())?;
    p.qjs_set_presented()?;
    let html = chrome_document::document(state);
    let facts = top_level_facts(ADDRESS, b"c1", HEADERS, b"N", b"none");
    seat_document(
        &mut p,
        html.as_bytes(),
        &facts,
        false,
        b"observed,undriven,unpinned",
        None,
        &Begin::fresh(e.digest.as_bytes()),
    )?;
    loop {
        match p.qjs_step()? {
            ENGINE_STEP_YIELD => continue,
            ENGINE_STEP_STALLED | ENGINE_STEP_DONE => break,
            s => return Err(EngineFailure(format!("the chrome's step answered {s}"))),
        }
    }
    let (pending, requests) = (p.qjs_pending()?, p.qjs_host_requests()?);
    refuse_unless(
        pending.is_empty() && requests.is_empty(),
        format!(
            "the chrome document asked the zone for something: [{}] [{}]",
            String::from_utf8_lossy(&pending),
            String::from_utf8_lossy(&requests)
        ),
    )?;
    let picture = p.qjs_paint()?;
    refuse_unless(
        picture.grade != Grade::Forced && picture.framed && picture.complete,
        format!(
            "the chrome's instance rested with no whole picture of its one world (framed {}, complete {})",
            picture.framed, picture.complete
        ),
    )?;
    p.qjs_teardown()?;
    Ok(picture)
}
