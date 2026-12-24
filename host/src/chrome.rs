//! The chrome process: a surface of the host's own UI (the tab strip and toolbar, chrome_document.rs, or the
//! solver panel, panel_document.rs), drawn by an engine instance of its own in host/sandbox's chrome role from a
//! script-free document, to which the zone hands its view state as records. The instance is never handed page
//! bytes as markup: its one document is the zone's, at the host's own address, under a policy that runs no script
//! and loads nothing beside it, and a page-derived string reaches it only as a record's text. Each surface runs on
//! a zone thread of its own with its own pump, so no step of the session's delays its frames, which reach the
//! window's thread as checked pictures the zone composites beside the page's.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender};

use apiclient_engine::abi::{ENGINE_STEP_STALLED, ENGINE_STEP_YIELD};
use apiclient_engine::process::{EngineFailure, EngineProcess, Limits};
use apiclient_engine::protocol::{Grade, Picture, PointerKind};
use apiclient_sandbox::pump::{Pump, Waker};
use apiclient_sandbox::{Priority, Role};
use apiclient_window::Cursor;
use apiclient_window::clipboard::Selection;

use crate::bad_message::{self, World, received_bad_message};
use crate::clipboard_access::{self, Access};
use crate::notice::{Effect, judge_person};
use crate::page_cursor;
use apiclient_window::Modifiers;

use crate::pointer::PointerInput;
use crate::random_key::PageSecret;
use crate::session::{Begin, EngineBinary, refuse_unless, seat_document, top_level_facts};

/// The chrome document's address: the host's own, under `invalid.`, which no resolver answers (RFC 6761 §6.4
/// Domain Name Reservation Considerations for "invalid."). A special scheme's, so its origin is a tuple (URL §4.7
/// Origin), which a top-level document's creation URL then names.
const ADDRESS: &[u8] = b"https://chrome.invalid/";

/// The chrome document's name (solver/world.h's document name), which a click on it names.
const DOCUMENT: &str = "c1";

/// The chrome document's response headers: an HTML document whose policy admits its inline style and nothing
/// else, so a byte that escaped a record's text could still run no script and load nothing.
const HEADERS: &[u8] = b"Content-Type: text/html; charset=utf-8\n\
Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'";

/// A state a chrome surface shows: the view-state records that make its document show it, and the intents its
/// document's `data-intent` values name.
pub trait Shown: Clone + PartialEq + Send + 'static {
    type Intent: Send + 'static;
    /// What of the drawn state the zone validates an intent against, handed back beside the intent.
    type Seen: Send + 'static;
    fn records(&self) -> String;
    /// The intent a `data-intent` value names; None for a value the document never writes.
    fn intent(word: &[u8]) -> Option<Self::Intent>;
    fn seen(&self) -> Self::Seen;
}

/// What a chrome thread runs on: the session's engine, its digest, the environment lines it states (the
/// display's with the surface's area as the viewport, and each later reading a resize adds), the session's limits, whose disk tier is the zone's one
/// account of room and disk among its instances, and the surface's document.
pub struct ChromeEngine {
    pub engine: EngineBinary,
    pub digest: String,
    pub environment: String,
    pub limits: Limits,
    pub document: String,
}

/// An intent the person's click found, with the modifiers held and what the zone validates it against.
pub type Found<S> = (<S as Shown>::Intent, Modifiers, <S as Shown>::Seen);

/// The intent a click's hit test found, with what the drawn state shows.
type Hit<S> = (<S as Shown>::Intent, <S as Shown>::Seen);

/// What reaches a chrome thread: the zone's state to show, the person's acts in the surface's area, or
/// the zone's end.
pub enum ChromeInput<S> {
    State(S),
    /// The mouse over the surface; the zone reads the modifiers of a click beside its intent.
    Pointer(PointerInput),
    /// The person resized the window: the surface's next display reading, one `viewport-size k` and one
    /// `window-rect k` line (environment.rs's `reading`), k one past the last.
    Resize(String),
    /// The session has ended: the instance is torn down and the thread ends.
    End,
}

/// A chrome thread's loop: the surface's document seated in an instance that lives until the zone's end. Each
/// state the zone hands over is applied to it as view state and its picture handed to `show` with it, a state followed
/// by a newer one before it is drawn being skipped. Each click is the person's act in the instance, whose hit
/// test names the element's intent, handed to the zone with what the drawn state shows and `zone` woken. An
/// instance that fails or answers what the zone refuses is shut down (bad_message.rs), as Chromium kills a
/// renderer for a bad message and the browser goes on; the zone never ends for it, and the next input seats a
/// fresh one with the zone's latest state.
pub fn run<S: Shown>(
    e: ChromeEngine,
    inputs: Receiver<ChromeInput<S>>,
    intents: Sender<Found<S>>,
    zone: Waker,
    show: impl FnMut(Picture, &S),
    dress: impl Fn(Cursor),
) {
    let mut c = Chrome {
        pump: Pump::new(),
        e,
        process: None,
        latest: None,
        shown: None,
        acts: 0,
        pressed: None,
        cursor: None,
        show,
    };
    let mut queued: VecDeque<ChromeInput<S>> = VecDeque::new();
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
            // A reading joins the environment a fresh instance is seated under, and a seated one is resized to it.
            ChromeInput::Resize(reading) => {
                c.e.environment.push_str(&reading);
                c.resize(&reading)
            }
            // An act before the first state is over no chrome the person saw; a press on a picture of an instance that
            // has gone has no instance to hit-test it, and seats a fresh one instead.
            ChromeInput::Pointer(_) if c.latest.is_none() => continue,
            ChromeInput::Pointer(p) if c.process.is_none() => match p.kind {
                PointerKind::Press => c.draw(),
                _ => continue,
            },
            ChromeInput::Pointer(mut p) => {
                // The moves that followed while the surface drew are one.
                while let Some(ChromeInput::Pointer(q)) = queued.front()
                    && p.coalesces(q)
                {
                    p.coalesce(*q);
                    queued.pop_front();
                }
                let moved = c.pointer(p);
                if let Some(cursor) = c.cursor.take() {
                    dress(cursor);
                }
                moved.map(|intent| {
                    // A zone that has ended takes nothing.
                    if let Some((intent, seen)) = intent
                        && intents.send((intent, p.modifiers, seen)).is_ok()
                    {
                        zone.wake();
                    }
                })
            }
        };
        // A fresh instance is seated by the next input only, a new state or the person's click, never by the
        // failure: a document the instance always fails on costs one instance per input, as Chromium's crashed
        // renderer waits for the person's reload.
        if let Err(f) = answered {
            c.gone(f);
        }
    }
    if let Some(mut p) = c.process.take()
        && let Err(f) = p.qjs_teardown()
    {
        bad_message::gone(World::Chrome, None, &f);
    }
}

/// A chrome thread's instance and what it last showed.
struct Chrome<S, F: FnMut(Picture, &S)> {
    pump: Pump,
    e: ChromeEngine,
    /// The instance showing the surface; None before the first state and after one is gone.
    process: Option<EngineProcess>,
    /// The zone's latest state, which a fresh instance is seated with.
    latest: Option<S>,
    /// The state the instance last drew.
    shown: Option<S>,
    /// The pointer acts handed so far, which number them, and the intent of the element the newest press hit.
    acts: u32,
    pressed: Option<Vec<u8>>,
    /// The cursor the newest act changed the pointer to, which the window has not been told of.
    cursor: Option<Cursor>,
    show: F,
}

impl<S: Shown, F: FnMut(Picture, &S)> Chrome<S, F> {
    /// The zone's latest state drawn and shown, seating an instance where none is.
    fn draw(&mut self) -> Result<(), EngineFailure> {
        if self.process.is_none() && apiclient_sandbox::platform::closing() {
            return Ok(());
        }
        let state = self
            .latest
            .clone()
            .expect("the chrome draws once the zone has handed it a state");
        if self.shown.as_ref() == Some(&state) {
            return Ok(());
        }
        let records = state.records();
        // A seated instance has drawn `shown`, so only the records that differ from its are applied.
        let changed = match &self.shown {
            Some(old) if self.process.is_some() => changed(&old.records(), &records),
            _ => records,
        };
        if !changed.is_empty() {
            let p = match &mut self.process {
                Some(p) => p,
                None => self.process.insert(seat(&self.pump, &self.e)?),
            };
            p.qjs_apply_view_state(changed.as_bytes())?;
            rest(p)?;
            (self.show)(picture(p)?, &state);
        }
        self.shown = Some(state);
        Ok(())
    }

    /// The seated instance, if any, resized to `reading` and its picture shown.
    fn resize(&mut self, reading: &str) -> Result<(), EngineFailure> {
        let Some(p) = &mut self.process else {
            return Ok(());
        };
        p.qjs_person_resize(reading.as_bytes())?;
        rest(p)?;
        if let Some(s) = &self.shown {
            (self.show)(picture(p)?, s);
        }
        Ok(())
    }

    /// The person's pointer act, shown where it changed what the surface draws. A release of the primary button on an
    /// element of the intent its press hit is a click on it: the intent, with what the state the person clicked shows.
    fn pointer(&mut self, act: PointerInput) -> Result<Option<Hit<S>>, EngineFailure> {
        let p = self
            .process
            .as_mut()
            .expect("a pointer act is handed to a seated instance");
        self.acts += 1;
        p.qjs_person_pointer(DOCUMENT, act.person(self.acts))?;
        let stated = rest(p)?;
        // The instance's own word that the person selected the text; its document's texts are the zone's, which the panel fills
        // from what the solver read of pages.
        let mut access = match act.kind {
            PointerKind::Press | PointerKind::Release => {
                clipboard_access::of_button(act.kind == PointerKind::Release, act.button.into())
            }
            _ => Access::default(),
        };
        for (on, text) in stated.writes {
            clipboard_access::write(&mut access, on, &text, "chrome".into());
        }
        if let Some(record) = &stated.cursor {
            // The window's own surfaces draw no cursor of their own, so an image is refused at any size.
            let (_, cursor) = page_cursor::parse(record, 0.0)
                .ok_or_else(|| EngineFailure(format!("the chrome's cursor is none: {record:?}")))?;
            self.cursor = Some(cursor);
        }
        // An act the document could not observe states none: a move within an element, a press with no root.
        if !stated.acted {
            return Ok(None);
        }
        let shown = self
            .shown
            .as_ref()
            .expect("a seated instance has drawn a state");
        (self.show)(picture(p)?, shown);
        let word = match act.kind {
            PointerKind::Press | PointerKind::Release if act.button == 0 => {
                p.qjs_person_hit_intent()?
            }
            _ => return Ok(None),
        };
        if act.kind == PointerKind::Press {
            self.pressed = Some(word);
            return Ok(None);
        }
        if self.pressed.take().as_ref() != Some(&word) || word.is_empty() {
            return Ok(None);
        }
        let seen = shown.seen();
        S::intent(&word).map(|i| Some((i, seen))).ok_or_else(|| {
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
        self.pressed = None;
        if let Some(mut p) = self.process.take() {
            received_bad_message(&mut p, World::Chrome, None, f);
        }
    }
}

/// The lines of `new` that differ from `old`'s at the same place, where both list the same number of records
/// (a surface writes its records in one order for one document); all of `new` otherwise.
fn changed(old: &str, new: &str) -> String {
    if old.lines().count() != new.lines().count() {
        return new.to_owned();
    }
    old.lines()
        .zip(new.lines())
        .filter(|(o, n)| o != n)
        .map(|(_, n)| format!("{n}\n"))
        .collect()
}

/// The surface's document seated in a new instance of the chrome role, at rest on its first act; one that fails
/// on the way is shut down (bad_message.rs).
fn seat(pump: &Pump, e: &ChromeEngine) -> Result<EngineProcess, EngineFailure> {
    let limits = e.limits.clone();
    let mut p = match &e.engine {
        EngineBinary::Wasm(compiled) => {
            EngineProcess::spawn(pump, Role::Chrome, Priority::UserBlocking, compiled, limits)
                .unwrap_or_else(|r| crate::refused(&r))
        }
        #[cfg(target_os = "linux")]
        EngineBinary::Native(program) => EngineProcess::spawn_native_for_dev(
            pump,
            Role::Chrome,
            Priority::UserBlocking,
            program,
            limits,
        ),
    };
    match prepare(&mut p, e) {
        Ok(()) => Ok(p),
        Err(f) => Err(received_bad_message(&mut p, World::Chrome, None, f)),
    }
}

/// `p` made the surface's instance: its one world, the person's environment, and the document at rest.
fn prepare(p: &mut EngineProcess, e: &ChromeEngine) -> Result<(), EngineFailure> {
    // The chrome is one world the person sees, presented while the window is open.
    p.qjs_set_observed_world()?;
    let environment = e.environment.clone() + &PageSecret::draw().root_key().line();
    p.qjs_adopt_environment(environment.as_bytes())?;
    p.qjs_set_presented()?;
    let facts = top_level_facts(ADDRESS, DOCUMENT.as_bytes(), HEADERS, b"N", b"none", b"-");
    seat_document(
        p,
        e.document.as_bytes(),
        &facts,
        false,
        b"observed,undriven,unpinned",
        None,
        &Begin::fresh(e.digest.as_bytes()),
    )?;
    rest(p).map(drop)
}

/// What the surface's document stated of the person's act as it came to rest.
#[derive(Debug, Default, PartialEq)]
struct Stated {
    acted: bool,
    /// The record of the last cursor.
    cursor: Option<String>,
    writes: Vec<(Selection, String)>,
}

/// `notices` read as a page's are, by notice.rs's one judge of a person's act: the act, the cursor, a text it copied or selected,
/// and a right click, over which the window opens no menu of these surfaces. No solving instance re-executes them, so the acts
/// go to none. Anything else is no statement such a document makes.
fn stated(notices: &[u8]) -> Result<Stated, EngineFailure> {
    let mut s = Stated::default();
    let text = String::from_utf8_lossy(notices);
    for line in text.lines().filter(|l| !l.is_empty()) {
        match judge_person(line)? {
            Some(Effect::PersonAct(_)) => s.acted = true,
            Some(Effect::Cursor(record)) => s.cursor = Some(record),
            Some(Effect::ClipboardWrite(on, text)) => s.writes.push((on, text)),
            Some(Effect::ContextMenu(_)) => {}
            _ => {
                return Err(EngineFailure(format!(
                    "the chrome document stated a notice that is none of a person's act: {line:?}"
                )));
            }
        }
    }
    Ok(s)
}

/// `p` stepped until it rests on the zone's next act, having asked the zone for nothing.
fn rest(p: &mut EngineProcess) -> Result<Stated, EngineFailure> {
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
    )?;
    stated(&p.qjs_host_notices()?)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A double click selects a word and a right click asks for a menu; a request of a page's is none of a surface's.
    #[test]
    fn a_surface_states_a_persons_act_and_nothing_else() {
        let act = r#"person.act	press		parse#9	{"button":0,"act":7}	-	complete"#;
        let s = stated(format!("{act}\nselection.write\t{{\"text\":\"a\"}}\n").as_bytes());
        assert_eq!(
            s,
            Ok(Stated {
                acted: true,
                cursor: None,
                writes: vec![(Selection::Primary, "a".to_owned())]
            })
        );
        assert_eq!(stated(b""), Ok(Stated::default()));
        for other in ["field.value\t{}", "world.gone\ta", "no.such\tverb"] {
            assert!(stated(other.as_bytes()).is_err(), "{other}");
        }
    }

    #[test]
    fn only_changed_records_are_applied() {
        assert_eq!(
            changed("a\tclass\tx\nb\t#text\ty\n", "a\tclass\tx\nb\t#text\tz\n"),
            "b\t#text\tz\n"
        );
        assert_eq!(changed("a\tclass\tx\n", "a\tclass\tx\n"), "");
        assert_eq!(
            changed("a\tclass\tx\n", "a\tclass\tx\nb\tclass\t\n"),
            "a\tclass\tx\nb\tclass\t\n"
        );
    }
}
