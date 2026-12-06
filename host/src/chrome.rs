//! The chrome process: the host's tab strip and toolbar, drawn by an engine instance of their own in
//! host/sandbox's chrome role from the chrome document (chrome_document.rs), to which the zone hands its view
//! state as records. The instance is never handed page bytes: its one document is the zone's, at the host's own address,
//! and a policy that runs no script and loads nothing beside it. It runs on a zone thread of its own with its own
//! pump, so no step of the session's delays a chrome frame, and its frames reach the window's thread as checked
//! pictures, which the zone composites above the page's.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender};

use apiclient_engine::abi::{ENGINE_STEP_STALLED, ENGINE_STEP_YIELD};
use apiclient_engine::process::{EngineFailure, EngineProcess, Limits};
use apiclient_engine::protocol::{Grade, Picture};
use apiclient_sandbox::Role;
use apiclient_sandbox::pump::{Pump, Waker};

use crate::bad_message::{self, World, received_bad_message};
use apiclient_window::Modifiers;

use crate::chrome_document::{self, ChromeState, Intent};
use crate::session::{Begin, EngineBinary, refuse_unless, seat_document, top_level_facts};

/// The chrome document's address: the host's own, under `invalid.`, which no resolver answers (RFC 6761 §6.4
/// Domain Name Reservation Considerations for "invalid."). A special scheme's, so its origin is a tuple (URL §4.7
/// Origin), which a top-level document's creation URL then names.
const ADDRESS: &[u8] = b"https://chrome.invalid/";

/// The chrome document's response headers: an HTML document whose policy admits its inline style and nothing
/// else, so a byte that escaped `chrome_document::text` could still run no script and load nothing.
const HEADERS: &[u8] = b"Content-Type: text/html; charset=utf-8\n\
Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'";

/// What the chrome thread runs on: the session's engine, its digest, the environment lines it states (the
/// display's with the chrome's band as the viewport), and the session's limits, whose disk tier is the zone's one
/// account of room and disk among its instances.
pub struct ChromeEngine {
    pub engine: EngineBinary,
    pub digest: String,
    pub environment: String,
    pub limits: Limits,
}

/// What reaches the chrome thread: the zone's state to show, the person's click in the chrome's band at a
/// client point of the chrome's viewport, which is the given screen point, in CSS pixels, or the zone's end.
pub enum ChromeInput {
    State(ChromeState),
    Click {
        client: (f64, f64),
        screen: (f64, f64),
        /// The modifier keys held at the release, which the zone reads beside the intent.
        modifiers: Modifiers,
    },
    /// The session has ended: the instance is torn down and the thread ends.
    End,
}

/// The chrome thread's loop: the chrome document seated in an instance that lives until the zone's end. Each
/// state the zone hands over is applied to it as view state and its picture handed to `show`, a state followed
/// by a newer one before it is drawn being skipped. Each click is the person's act in the instance, whose hit
/// test names the element's intent, handed to the zone with `zone` woken. An instance that fails or answers
/// what the zone refuses is shut down (bad_message.rs), as Chromium kills a renderer for a bad message and the
/// browser goes on; the zone never ends for it, and the next input seats a fresh one with the zone's latest state.
pub fn run(
    e: ChromeEngine,
    inputs: Receiver<ChromeInput>,
    intents: Sender<(Intent, Modifiers)>,
    zone: Waker,
    show: impl FnMut(Picture),
) {
    let mut c = Chrome {
        pump: Pump::new(),
        e,
        process: None,
        latest: None,
        shown: None,
        show,
    };
    let mut queued: VecDeque<ChromeInput> = VecDeque::new();
    loop {
        if queued.is_empty() {
            // Every sender gone is the zone's end as well: the session drops its end only once it has ended.
            let Ok(first) = inputs.recv() else { break };
            queued.push_back(first);
        }
        queued.extend(inputs.try_iter());
        let input = queued.pop_front().expect("one input is queued");
        let answered = match input {
            ChromeInput::End => break,
            ChromeInput::State(_) if matches!(queued.front(), Some(ChromeInput::State(_))) => {
                continue;
            }
            ChromeInput::State(state) => {
                c.latest = Some(state);
                c.draw()
            }
            // A click before the first state lands on no chrome the person saw; one on a picture of an instance
            // that has gone has no instance to hit-test it, and seats a fresh one instead.
            ChromeInput::Click { .. } if c.latest.is_none() => continue,
            ChromeInput::Click { .. } if c.process.is_none() => c.draw(),
            ChromeInput::Click {
                client,
                screen,
                modifiers,
            } => c.click(client, screen).map(|intent| {
                // A zone that has ended takes nothing.
                if let Some(intent) = intent
                    && intents.send((intent, modifiers)).is_ok()
                {
                    zone.wake();
                }
            }),
        };
        // A fresh instance is seated by the next input only, a new state or the person's click, never by the
        // failure: a document the instance always fails on costs one instance per input, as Chromium's crashed
        // renderer waits for the person's reload.
        if let Err(f) = answered {
            c.gone(f);
        }
    }
    if let Some(p) = c.process.take()
        && let Err(f) = p.qjs_teardown()
    {
        bad_message::gone(World::Chrome, None, &f);
    }
}

/// The chrome thread's instance and what it last showed.
struct Chrome<F: FnMut(Picture)> {
    pump: Pump,
    e: ChromeEngine,
    /// The instance showing the chrome; None before the first state and after one is gone.
    process: Option<EngineProcess>,
    /// The zone's latest state, which a fresh instance is seated with.
    latest: Option<ChromeState>,
    /// The state the instance last drew.
    shown: Option<ChromeState>,
    show: F,
}

impl<F: FnMut(Picture)> Chrome<F> {
    /// The zone's latest state drawn and shown, seating an instance where none is.
    fn draw(&mut self) -> Result<(), EngineFailure> {
        let state = self
            .latest
            .clone()
            .expect("the chrome draws once the zone has handed it a state");
        if self.shown.as_ref() == Some(&state) {
            return Ok(());
        }
        let p = match &mut self.process {
            Some(p) => p,
            None => self.process.insert(seat(&self.pump, &self.e)?),
        };
        p.qjs_apply_view_state(chrome_document::records(&state).as_bytes())?;
        rest(p)?;
        (self.show)(picture(p)?);
        self.shown = Some(state);
        Ok(())
    }

    /// The person's click at `client` (`screen`), and the intent of the element its hit test found, if any.
    fn click(
        &mut self,
        client: (f64, f64),
        screen: (f64, f64),
    ) -> Result<Option<Intent>, EngineFailure> {
        let p = self
            .process
            .as_mut()
            .expect("a click is handed to a seated instance");
        p.qjs_person_click(client, screen)?;
        rest(p)?;
        (self.show)(picture(p)?);
        let word = p.qjs_person_hit_intent()?;
        if word.is_empty() {
            return Ok(None);
        }
        Intent::parse(&word).map(Some).ok_or_else(|| {
            EngineFailure(format!(
                "the chrome's hit test answered the intent `{}`, which its document never wrote",
                String::from_utf8_lossy(&word)
            ))
        })
    }

    /// The instance, which failed with `f`, shut down and recorded; the next draw seats a fresh one. One that
    /// failed as it was seated was shut down by `seat`.
    fn gone(&mut self, f: EngineFailure) {
        self.shown = None;
        if let Some(mut p) = self.process.take() {
            received_bad_message(&mut p, World::Chrome, None, f);
        }
    }
}

/// The chrome document seated in a new instance of the chrome role, at rest on its first act; one that fails
/// on the way is shut down (bad_message.rs).
fn seat(pump: &Pump, e: &ChromeEngine) -> Result<EngineProcess, EngineFailure> {
    let limits = e.limits.clone();
    let mut p = match &e.engine {
        EngineBinary::Wasm(compiled) => EngineProcess::spawn(pump, Role::Chrome, compiled, limits)
            .unwrap_or_else(|r| crate::refused(&r)),
        #[cfg(target_os = "linux")]
        EngineBinary::Native(program) => {
            EngineProcess::spawn_native_for_dev(pump, Role::Chrome, program, limits)
        }
    };
    match prepare(&mut p, e) {
        Ok(()) => Ok(p),
        Err(f) => Err(received_bad_message(&mut p, World::Chrome, None, f)),
    }
}

/// `p` made the chrome's instance: its one world, the person's environment, and the chrome document at rest.
fn prepare(p: &mut EngineProcess, e: &ChromeEngine) -> Result<(), EngineFailure> {
    // The chrome is one world the person sees, presented while the window is open.
    p.qjs_set_observed_world()?;
    p.qjs_adopt_environment(e.environment.as_bytes())?;
    p.qjs_set_presented()?;
    let facts = top_level_facts(ADDRESS, b"c1", HEADERS, b"N", b"none");
    seat_document(
        p,
        chrome_document::document().as_bytes(),
        &facts,
        false,
        b"observed,undriven,unpinned",
        None,
        &Begin::fresh(e.digest.as_bytes()),
    )?;
    rest(p)
}

/// `p` stepped until it rests on the zone's next act, having asked the zone for nothing.
fn rest(p: &mut EngineProcess) -> Result<(), EngineFailure> {
    loop {
        match p.qjs_step()? {
            ENGINE_STEP_YIELD => continue,
            ENGINE_STEP_STALLED => break,
            s => {
                return Err(EngineFailure(format!(
                    "the chrome's step answered {s}, though a window presents it"
                )));
            }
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
    )
}

/// The whole picture of `p`'s one world.
fn picture(p: &mut EngineProcess) -> Result<Picture, EngineFailure> {
    let picture = p.qjs_paint()?;
    refuse_unless(
        picture.grade != Grade::Forced && picture.framed && picture.complete,
        format!(
            "the chrome's instance rested with no whole picture of its one world (framed {}, complete {})",
            picture.framed, picture.complete
        ),
    )?;
    Ok(picture)
}
