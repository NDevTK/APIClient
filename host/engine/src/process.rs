//! The zone's side of one engine process: it spawns the process in host/sandbox's engine role, hands it to the
//! zone's pump, sends it the compiled module, and calls the production ABI over the protocol (protocol.rs),
//! one call at a time. Every frame from the process is input: one that is oversized, malformed, of the wrong
//! type for the call, or out of turn kills the process at once and answers `EngineFailure`. A process that
//! closes its channel has the pump's grace to end itself and is then killed, so its own status is reported
//! when it has one and nothing it does holds the zone. The process's `Output` is written to this process's
//! stdout or stderr as it is read.

use std::ffi::OsStr;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use apiclient_fonts::FontTable;
use apiclient_sandbox::frame::FrameBuffer;
use apiclient_sandbox::pump::{Peer, PeerEvent, Pump};
use apiclient_sandbox::{CodeFile, END_GRACE, Exit, Priority, Refused, Role, Sandboxed, Spec};

use super::abi::{InitFacts, RequestIdentity};
use super::ahead::{Ahead, FrameMark};
use super::engine_process::switch_of;
use super::instance::HOST_HEADROOM_BYTES;
use super::protocol::{
    AnswerType, BYTES_MOST, Call, Event, IDENTITY, PersonKey, PersonPointer, PersonWheel, Picture,
    frames_from_engine, take_from_engine,
};
use super::spill_store::{DiskTier, SpillStore, Standing};

/// What bounds one instance: a test input below what the zone computes, so pressure can be observed on a
/// machine with more, and the zone's disk tier its spill blobs count against. Cloning shares the tier.
#[derive(Clone, Debug)]
pub struct Limits {
    /// The most the instance's linear memory may hold; none in the product.
    pub ram_ceiling: Option<u64>,
    /// The zone's disk tier.
    pub tier: DiskTier,
    /// The machine's fonts, which an environment that states their table has the instance ask; None where the session's
    /// instances use the engine's own.
    pub fonts: Option<Arc<FontTable>>,
}

impl Default for Limits {
    /// No RAM ceiling, and a tier of its own at its default budget on the temporary directory's file system.
    fn default() -> Limits {
        Limits {
            ram_ceiling: None,
            tier: DiskTier::new(None, std::env::temp_dir()),
            fonts: None,
        }
    }
}

/// How long a process the zone waits for in place may say nothing once the host ends, past the seconds an honest one's
/// longest such answer takes on a loaded machine, so no process keeps the person from quitting.
const CLOSE_GRACE: Duration = Duration::from_secs(10);

/// Why an engine process can answer nothing more: it broke the protocol or ended. The process is gone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineFailure(pub String);

/// `bytes`, an answer the ABI states as UTF-8 text (`what`), as text; otherwise the engine's bad message, naming
/// the first invalid sequence's offset and bytes and the line's text around it, so the refusal read from a log
/// names the value that broke it.
pub fn engine_text<'a>(bytes: &'a [u8], what: &str) -> Result<&'a str, EngineFailure> {
    std::str::from_utf8(bytes).map_err(|e| {
        let at = e.valid_up_to();
        let end = at + e.error_len().unwrap_or(bytes.len() - at);
        let line_from = bytes[..at]
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(0, |n| n + 1);
        let line_to = bytes[end..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(bytes.len(), |n| end + n);
        let (from, to) = (line_from.max(at.saturating_sub(160)), line_to.min(end + 80));
        EngineFailure(format!(
            "{what} is not UTF-8: byte {at} of {} begins the invalid sequence {:02x?}, in {:?}",
            bytes.len(),
            &bytes[at..end],
            String::from_utf8_lossy(&bytes[from..to])
        ))
    })
}

pub struct EngineProcess {
    /// The sandbox role the process runs in: an engine instance, or the chrome process's instance.
    role: Role,
    /// A test input: the most the instance's linear memory may hold (Limits::ram_ceiling), u64::MAX in the
    /// product.
    ceiling: u64,
    /// The instance's store in the zone's disk tier, whose count of stores is the zone's count of live instances.
    spill: SpillStore,
    fonts: Option<Arc<FontTable>>,
    peer: Option<Peer>,
    frames: FrameBuffer,
    /// The answer the process owes for the call that is out.
    owed: Option<AnswerType>,
    /// Whether the zone's driver takes that answer from its pump (`leave_owed`), so the process can wait for room meanwhile.
    driven: bool,
    /// The bytes the instance was refused and waits for (`Event::RoomWant`), until `give_room`.
    wanted: Option<u64>,
    broken: Option<EngineFailure>,
    /// The sandbox's pids the process's `@PROCESS` record named, which its `@ENDED` record names again; empty
    /// before its first Ready.
    pids: Vec<u32>,
    /// The instance's stderr lines kept for the zone (`tap_console`), and the partial line after them; None in
    /// the product, which only relays the stream.
    console: Option<ConsoleTap>,
}

/// The engine's `@LOG` records (browser/core/console's Printer) out of its stderr, line by line as they cross.
#[derive(Default)]
struct ConsoleTap {
    lines: Vec<Vec<u8>>,
    partial: Vec<u8>,
}

impl ConsoleTap {
    fn push(&mut self, bytes: &[u8]) {
        self.partial.extend_from_slice(bytes);
        while let Some(at) = self.partial.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.partial.drain(..=at).collect();
            if let Some(record) = line[..at].strip_prefix(b"@LOG ") {
                self.lines.push(record.to_vec());
            }
        }
    }
}

impl EngineProcess {
    /// Starts an engine process of this binary in `pump`, in `role`'s sandbox (the engine's or the chrome's),
    /// and gives it `compiled` (module_cache::compiled's answer). It returns at once; the first call takes the
    /// process's `Ready` before its own answer, so several processes load their modules together. `limits`
    /// bound the instance (Limits).
    pub fn spawn(
        pump: &Pump,
        role: Role,
        priority: Priority,
        compiled: &CodeFile,
        limits: Limits,
    ) -> Result<EngineProcess, Refused> {
        let me = std::env::current_exe().unwrap_or_else(|e| {
            panic!("this binary's path, which an engine process runs, is unknown: {e}")
        });
        EngineProcess::start(
            pump,
            role,
            priority,
            &me,
            &[OsStr::new("apiclient-engine"), OsStr::new(switch_of(role))],
            Some(compiled),
            limits,
        )
    }

    /// A development vehicle: the native engine program `program` (engine/build.mjs's qjs-native-*, whose
    /// engine_process.c speaks this protocol) as this instance's engine process, started unsandboxed so a
    /// debugger can attach to it. It runs no module, so its `Module` carries none, and it reads its memory limit
    /// itself (solver/ram_limit.h), so `limits` states no RAM ceiling. The shipped engine process is `spawn`'s.
    #[cfg(target_os = "linux")]
    pub fn spawn_native_for_dev(
        pump: &Pump,
        role: Role,
        priority: Priority,
        program: &Path,
        limits: Limits,
    ) -> EngineProcess {
        assert!(
            limits.ram_ceiling.is_none(),
            "a RAM ceiling bounds a WASM instance's linear memory, and the native engine reads its own limit"
        );
        let (chan, child_end) = apiclient_sandbox::channel();
        let child = Sandboxed::spawn_unconfined_for_dev(Spec {
            role,
            program,
            args: &[program.as_os_str(), OsStr::new(switch_of(role))],
            env: &[],
            read: &[],
            code: None,
            channel: child_end,
            priority,
        });
        EngineProcess::serve(pump, role, child, chan, None, limits)
    }

    /// Test only: an engine process of `program`, a stand-in that speaks (or breaks) the protocol.
    pub fn spawn_program_for_test(
        pump: &Pump,
        program: &Path,
        args: &[&OsStr],
        compiled: Option<&CodeFile>,
    ) -> Result<EngineProcess, Refused> {
        EngineProcess::start(
            pump,
            Role::Engine,
            Priority::UserBlocking,
            program,
            args,
            compiled,
            Limits::default(),
        )
    }

    /// Test only: `spawn_program_for_test`, the process's commit limit at `process_memory` bytes.
    #[cfg(any(target_os = "linux", windows))]
    pub fn spawn_program_within_for_test(
        pump: &Pump,
        program: &Path,
        args: &[&OsStr],
        process_memory: u64,
    ) -> Result<EngineProcess, Refused> {
        let (chan, child_end) = apiclient_sandbox::channel();
        let spec = Spec {
            role: Role::Engine,
            program,
            args,
            env: &[],
            read: &[],
            code: None,
            channel: child_end,
            priority: Priority::UserBlocking,
        };
        let child = Sandboxed::spawn_within_for_test(spec, process_memory)?;
        Ok(EngineProcess::serve(
            pump,
            Role::Engine,
            child,
            chan,
            None,
            Limits::default(),
        ))
    }

    fn start(
        pump: &Pump,
        role: Role,
        priority: Priority,
        program: &Path,
        args: &[&OsStr],
        compiled: Option<&CodeFile>,
        limits: Limits,
    ) -> Result<EngineProcess, Refused> {
        let (chan, child_end) = apiclient_sandbox::channel();
        let child = Sandboxed::spawn(Spec {
            role,
            program,
            args,
            env: &[],
            read: &[],
            code: compiled,
            channel: child_end,
            priority,
        })?;
        Ok(EngineProcess::serve(
            pump, role, child, chan, compiled, limits,
        ))
    }

    /// `child` and the zone's end of its channel taken into `pump`, and sent its module.
    fn serve(
        pump: &Pump,
        role: Role,
        child: Sandboxed,
        chan: apiclient_sandbox::Channel,
        compiled: Option<&CodeFile>,
        limits: Limits,
    ) -> EngineProcess {
        let ceiling = limits.ram_ceiling.unwrap_or(u64::MAX);
        let peer = pump.add(child, chan);
        // The host's own document is the person's as the page in view is.
        let standing = match role {
            Role::Chrome => Standing::Served,
            _ => Standing::Working,
        };
        let spill = SpillStore::new(limits.tier, standing);
        let module = Call::Module {
            compiled: compiled.map(CodeFile::sent).unwrap_or_default(),
            room: room_share(&spill, &peer),
            ceiling,
        };
        let p = EngineProcess {
            role,
            ceiling,
            spill,
            fonts: limits.fonts,
            peer: Some(peer),
            frames: frames_from_engine(),
            owed: module.answer_type(),
            driven: false,
            wanted: None,
            broken: None,
            pids: Vec::new(),
            console: None,
        };
        p.peer
            .as_ref()
            .expect("a new process has its peer")
            .send(module.encode());
        p
    }

    /// From now on the instance's console records (each `@LOG` line of its stderr, the prefix removed) are also
    /// kept for `take_console`; the stream is relayed as before.
    pub fn tap_console(&mut self) {
        self.console.get_or_insert_with(ConsoleTap::default);
    }

    /// The console records kept since the last take, in the order the instance wrote them. A record is the
    /// instance's text, so the caller parses it as input.
    pub fn take_console(&mut self) -> Vec<Vec<u8>> {
        let tap = self
            .console
            .as_mut()
            .expect("console records are taken from an instance whose console the zone taps");
        std::mem::take(&mut tap.lines)
    }

    /// The zone's peer id for this process (Pump's `Peer::id`), which names the instance to the zone; None once
    /// the process failed.
    pub fn peer_id(&self) -> Option<u64> {
        self.peer.as_ref().map(Peer::id)
    }

    /// Ends the process, letting it end itself for `grace`, and records `why` with how it ended; every later
    /// call answers it. With no grace the zone shut the process down for `why`, so an `Exit::Killed` is the
    /// zone's own kill, and the failure says so.
    fn fail(&mut self, why: String, grace: Duration) -> EngineFailure {
        let exit = self
            .peer
            .take()
            .expect("a process that has not failed has its peer")
            .end_and_reap(grace);
        self.record_end(exit);
        let f = EngineFailure(if grace.is_zero() {
            format!("{why} (the zone shut the engine process down; it ended: {exit:?})")
        } else {
            format!("{why} (the engine process ended: {exit:?})")
        });
        self.spill.end();
        self.broken = Some(f.clone());
        f
    }

    /// Chromium's RenderProcessHost::ShutdownForBadMessage: the zone found `why` in what the process answered,
    /// or the process failed with it, so the process is killed at once and reaped, and only it ends; every later
    /// call answers the failure. Answers it: `why`, with how the process ended where it had not ended yet.
    pub fn shutdown_for_bad_message(&mut self, why: EngineFailure) -> EngineFailure {
        if self.peer.is_none() {
            debug_assert!(
                self.broken.is_some(),
                "a process with no peer that was not torn down has failed"
            );
            return why;
        }
        self.fail(why.0, Duration::ZERO)
    }

    /// The `@ENDED` record pairing the process's `@PROCESS` one, once it is reaped; none for a process that
    /// ended before its record.
    fn record_end(&self, exit: Exit) {
        if !self.pids.is_empty() {
            apiclient_check::emit(&apiclient_sandbox::ended_record(
                self.role, &self.pids, exit,
            ));
        }
    }

    /// The answer the process owes, after every `Output` before it, checked as input.
    fn answer(&mut self) -> Result<Event, EngineFailure> {
        loop {
            if let Some(e) = self.drain()? {
                return Ok(e);
            }
            let ev = self
                .peer
                .as_mut()
                .expect("a process that has not failed has its peer")
                .next_event_or_close(CLOSE_GRACE);
            let Some(ev) = ev else {
                let why = format!(
                    "the engine process said nothing for {CLOSE_GRACE:?} of the browser's end"
                );
                return Err(self.fail(why, Duration::ZERO));
            };
            self.absorb(ev)?;
        }
    }

    /// One pump event of this process's peer: its bytes buffered, or its channel's end, which fails it.
    fn absorb(&mut self, ev: PeerEvent) -> Result<(), EngineFailure> {
        match ev {
            PeerEvent::Bytes(b) => {
                self.frames.push(&b);
                Ok(())
            }
            PeerEvent::Closed | PeerEvent::Ended(_) => {
                let why = match self.frames.finish() {
                    Ok(()) => "the engine process closed its channel".to_owned(),
                    Err(e) => format!("the engine process closed its channel: {}", e.0),
                };
                if let PeerEvent::Ended(exit) = ev {
                    self.record_end(exit);
                    let f = EngineFailure(format!("{why} (the engine process ended: {exit:?})"));
                    drop(self.peer.take());
                    self.spill.end();
                    self.broken = Some(f.clone());
                    return Err(f);
                }
                Err(self.fail(why, END_GRACE))
            }
        }
    }

    /// The buffered frames, each checked as input: `Output` relayed and storage requests answered, until the
    /// owed answer, which it answers; None once the buffer holds no whole frame.
    fn drain(&mut self) -> Result<Option<Event>, EngineFailure> {
        let want = self
            .owed
            .expect("an answer is taken only while one is owed");
        while let Some(frame) = take_from_engine(&mut self.frames, want) {
            let event = frame
                .map_err(|m| format!("the engine process sent a malformed frame: {}", m.0))
                .and_then(|p| {
                    Event::decode(&p).map_err(|m| {
                        format!("the engine process sent a malformed message: {}", m.0)
                    })
                });
            // The process waits for each such answer before it asks again, so the zone queues one at a time for it. The one
            // more is the last piece of an answer whose write the system has not reported done.
            let asks = matches!(
                event,
                Ok(Event::SpillWrite(_)
                    | Event::SpillRead { .. }
                    | Event::RoomWant(_)
                    | Event::FontAsk(_)
                    | Event::FontRead(_))
            );
            let unsent = self.peer.as_ref().map_or(0, Peer::unsent);
            if asks && unsent > 1 {
                let why = "the engine process asked again before it took its last answer";
                return Err(self.fail(why.to_owned(), Duration::ZERO));
            }
            match event {
                Err(why) => return Err(self.fail(why, Duration::ZERO)),
                Ok(Event::Output { stream, bytes }) => {
                    if let (2, Some(tap)) = (stream, self.console.as_mut()) {
                        tap.push(&bytes);
                    }
                    relay(stream, &bytes);
                }
                // The instance's disk tier: answered here, a suspend point for this instance alone.
                Ok(Event::SpillWrite(blob)) => {
                    let key = self.spill.write(&blob, self.spill.tier().live());
                    self.send(Call::SpillWritten(key));
                }
                Ok(Event::SpillRead { key, off, len }) => {
                    let bytes = self.spill.read(key, off, len);
                    self.send(Call::SpillBytes(bytes));
                }
                Ok(Event::SpillDrop { key, len }) => {
                    if !self.spill.drop_blob(key, len) {
                        return Err(self.fail(
                            format!("the engine process dropped a blob it holds no {len}-byte key {key} for"),
                            Duration::ZERO,
                        ));
                    }
                }
                // Named residual. Not covered: a call the zone waits for in place (a paint, an act handed over) that needs more
                // than session.rs's PAGE_RESERVE, which is given what there is while a solver may hold more. Next diff
                // builds: the paint's answer left owed as a step's is. Its absence shows as a page that is lost inside
                // `qjs_paint` while a solver holds memory.
                Ok(Event::RoomWant(bytes)) => {
                    self.wanted = Some(bytes);
                    if !self.driven {
                        self.give_room(0);
                    }
                }
                // The machine's fonts, answered here as the disk tier is.
                Ok(Event::FontAsk(q)) => {
                    let reply = self.fonts.as_ref().map(|f| f.ask(&q));
                    match reply {
                        Some(Ok(r)) => self.send(Call::FontAnswer(r)),
                        refused => return Err(self.fail(font_refusal(refused), Duration::ZERO)),
                    }
                }
                Ok(Event::FontRead(key)) => {
                    let file = self.fonts.as_ref().map(|f| f.file(&key));
                    match file {
                        Some(Ok(b)) => self.send(Call::FontFile(b)),
                        refused => return Err(self.fail(font_refusal(refused), Duration::ZERO)),
                    }
                }
                Ok(e) if e.answer_type() == Some(want) => {
                    self.owed = None;
                    self.driven = false;
                    if want == AnswerType::Ready {
                        // The program has run since it sent Ready, so its pid is in its sandbox's list.
                        let peer = self.peer.as_ref().expect("a live process has its peer");
                        self.pids = peer.pids();
                        apiclient_check::emit(&apiclient_sandbox::process_record(
                            self.role, &self.pids,
                        ));
                    }
                    return Ok(Some(e));
                }
                Ok(e) => {
                    return Err(self.fail(
                        format!("the engine process answered {e:?} to a call answered by {want:?}"),
                        Duration::ZERO,
                    ));
                }
            }
        }
        Ok(None)
    }

    fn send(&self, call: Call) {
        self.peer
            .as_ref()
            .expect("a process that has not failed has its peer")
            .send(call.encode());
    }

    /// The module's `Ready` taken, the one answer owed with no call out. Any other is the zone's driver's to take from its
    /// pump (`step_event`, `ahead_event`), which would wait for it without end were it taken here.
    fn settled(&mut self) -> Result<(), EngineFailure> {
        debug_assert!(
            matches!(self.owed, None | Some(AnswerType::Ready)),
            "the engine process was called while it owes the {:?} answer a driver waits for",
            self.owed
        );
        if self.owed.is_some() {
            self.answer()?;
        }
        Ok(())
    }

    /// One call: its frame out and its answer.
    fn call(&mut self, call: Call) -> Result<Event, EngineFailure> {
        if let Some(f) = &self.broken {
            return Err(f.clone());
        }
        self.settled()?;
        self.owed = Some(
            call.answer_type()
                .expect("the zone calls the process with calls that have answers"),
        );
        self.send(call);
        self.answer()
    }

    fn i32_call(&mut self, call: Call) -> Result<i32, EngineFailure> {
        match self.call(call)? {
            Event::I32(v) => Ok(v),
            e => unreachable!("call checked the answer's type, and {e:?} is not I32"),
        }
    }

    fn bytes_call(&mut self, call: Call) -> Result<Vec<u8>, EngineFailure> {
        match self.call(call)? {
            Event::Bytes(b) => Ok(b),
            e => unreachable!("call checked the answer's type, and {e:?} is not Bytes"),
        }
    }

    fn unit_call(&mut self, call: Call) -> Result<(), EngineFailure> {
        self.call(call).map(|_| ())
    }

    pub fn qjs_init(&mut self, html: &[u8], f: &InitFacts<'_>) -> Result<i32, EngineFailure> {
        let facts = [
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
        self.i32_call(Call::Init {
            html: html.to_vec(),
            facts: facts.iter().map(|b| b.to_vec()).collect(),
        })
    }

    /// qjs_join: a second document of this instance's agent cluster, with its arrival word.
    pub fn qjs_join(
        &mut self,
        html: &[u8],
        f: &InitFacts<'_>,
        arrival: &[u8],
    ) -> Result<i32, EngineFailure> {
        let facts = [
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
        self.i32_call(Call::Join {
            html: html.to_vec(),
            facts: facts.iter().map(|b| b.to_vec()).collect(),
            arrival: arrival.to_vec(),
        })
    }

    pub fn qjs_load(&mut self) -> Result<i32, EngineFailure> {
        self.i32_call(Call::Load)
    }

    pub fn qjs_set_referenced(&mut self, referenced: bool) -> Result<(), EngineFailure> {
        self.unit_call(Call::SetReferenced(referenced))
    }

    pub fn qjs_set_arrival(&mut self, arrival: &[u8]) -> Result<(), EngineFailure> {
        self.unit_call(Call::SetArrival(arrival.to_vec()))
    }

    /// The instance stands as `s` in the sharing of the platform's room from its next grant on.
    pub fn stand(&mut self, s: Standing) {
        if self.spill.standing() != s {
            self.spill.stand(s);
        }
    }

    pub fn qjs_begin(&mut self, recipes: &[u8], writer: &[u8]) -> Result<(), EngineFailure> {
        self.unit_call(Call::Begin {
            recipes: recipes.to_vec(),
            writer: writer.to_vec(),
        })
    }

    pub fn qjs_step(&mut self) -> Result<i32, EngineFailure> {
        let room = room_share(
            &self.spill,
            self.peer.as_ref().expect("a live process has its peer"),
        );
        let ceiling = self.ceiling;
        self.i32_call(Call::Step { room, ceiling })
    }

    /// qjs_step's call sent and its answer left owed, so the zone's driver can step several instances at once
    /// and take each answer by `Pump::next_any` (`step_event`). No other call is made until it is answered.
    pub fn send_step(&mut self) -> Result<(), EngineFailure> {
        if let Some(f) = &self.broken {
            return Err(f.clone());
        }
        self.settled()?;
        let room = room_share(
            &self.spill,
            self.peer.as_ref().expect("a live process has its peer"),
        );
        self.leave_owed(Call::Step {
            room,
            ceiling: self.ceiling,
        });
        Ok(())
    }

    /// The page's document with `margin` device pixels of it past the window's edges, asked for as send_step asks for a step.
    pub fn send_ahead(&mut self, margin: u32) -> Result<(), EngineFailure> {
        if let Some(f) = &self.broken {
            return Err(f.clone());
        }
        self.settled()?;
        self.leave_owed(Call::PaintAhead(u64::from(margin)));
        Ok(())
    }

    /// The bytes the instance waits for inside the call that is out, which goes on at `give_room`.
    pub fn room_wanted(&self) -> Option<u64> {
        self.wanted
    }

    /// Whether the room there is now holds `bytes` more of the instance's memory.
    pub fn room_fits(&self, bytes: u64) -> bool {
        self.room_left() >= HOST_HEADROOM_BYTES.saturating_add(bytes)
    }

    /// All the platform would still commit to this process.
    fn room_left(&self) -> u64 {
        let peer = self.peer.as_ref().expect("a live process has its peer");
        apiclient_sandbox::platform::commit_room().min(peer.commit_room())
    }

    /// Answers `room_wanted` with the room there is: all of it for one that serves the person, which has nothing to give back, and
    /// its part for another; `kept` bytes less than that.
    pub fn give_room(&mut self, kept: u64) {
        let wanted = self.wanted.take();
        debug_assert!(
            wanted.is_some(),
            "room was given to an instance that waits for none"
        );
        let room = match self.spill.standing() {
            Standing::Served => self.room_left(),
            Standing::Working | Standing::Resting => room_share(
                &self.spill,
                self.peer.as_ref().expect("a live process has its peer"),
            ),
        };
        self.send(Call::RoomGrant(room.saturating_sub(kept)));
    }

    fn leave_owed(&mut self, call: Call) {
        self.driven = true;
        self.owed = call.answer_type();
        self.send(call);
    }

    /// step_event for send_ahead: the page, or why it cannot be scrolled before it is painted again.
    pub fn ahead_event(
        &mut self,
        ev: PeerEvent,
    ) -> Result<Option<Result<Ahead, String>>, EngineFailure> {
        assert!(
            self.owed == Some(AnswerType::Bytes),
            "a pump event was taken as a page's answer while none is owed"
        );
        self.absorb(ev)?;
        match self.drain()? {
            None => Ok(None),
            Some(Event::Bytes(b)) => Ahead::parse(&b).map(Some).map_err(|m| EngineFailure(m.0)),
            Some(e) => unreachable!("drain checked the answer's type, and {e:?} is not Bytes"),
        }
    }

    /// One pump event of this process while a `send_step` is owed: the step's answer once it arrives, None while
    /// it has not.
    pub fn step_event(&mut self, ev: PeerEvent) -> Result<Option<i32>, EngineFailure> {
        assert!(
            self.owed == Some(AnswerType::I32),
            "a pump event was taken as a step's answer while no step is owed"
        );
        self.absorb(ev)?;
        match self.drain()? {
            None => Ok(None),
            Some(Event::I32(v)) => Ok(Some(v)),
            Some(e) => unreachable!("drain checked the answer's type, and {e:?} is not I32"),
        }
    }

    pub fn qjs_pending(&mut self) -> Result<Vec<u8>, EngineFailure> {
        self.bytes_call(Call::Pending)
    }

    pub fn qjs_host_requests(&mut self) -> Result<Vec<u8>, EngineFailure> {
        self.bytes_call(Call::HostRequests)
    }

    pub fn qjs_host_notices(&mut self) -> Result<Vec<u8>, EngineFailure> {
        self.bytes_call(Call::HostNotices)
    }

    pub fn qjs_set_attacker_site(&mut self, site: &[u8]) -> Result<(), EngineFailure> {
        self.unit_call(Call::SetAttackerSite(site.to_vec()))
    }

    pub fn qjs_set_binary_digest(&mut self, digest: &[u8]) -> Result<(), EngineFailure> {
        self.unit_call(Call::SetBinaryDigest(digest.to_vec()))
    }

    pub fn qjs_receive_cookies(&mut self, pairs_json: &[u8]) -> Result<(), EngineFailure> {
        self.unit_call(Call::ReceiveCookies(pairs_json.to_vec()))
    }

    pub fn qjs_request(&mut self, id: &RequestIdentity<'_>) -> Result<Vec<u8>, EngineFailure> {
        self.bytes_call(Call::Request(owned(id)))
    }

    pub fn qjs_provide(
        &mut self,
        id: &RequestIdentity<'_>,
        how: &[u8],
        grants: &[u8],
        reach: &[u8],
        reply: &[u8],
        body: Option<&[u8]>,
    ) -> Result<(), EngineFailure> {
        self.unit_call(Call::Provide {
            identity: owned(id),
            how: how.to_vec(),
            grants: grants.to_vec(),
            reach: reach.to_vec(),
            reply: reply.to_vec(),
            body: body.map(<[u8]>::to_vec),
        })
    }

    pub fn qjs_decline(&mut self, line: &[u8], reason: &[u8]) -> Result<(), EngineFailure> {
        self.unit_call(Call::Decline {
            line: line.to_vec(),
            reason: reason.to_vec(),
        })
    }

    pub fn qjs_host_reply(
        &mut self,
        req: u32,
        how: &[u8],
        grants: &[u8],
        reach: &[u8],
        reply: &[u8],
        body: Option<&[u8]>,
    ) -> Result<(), EngineFailure> {
        self.unit_call(Call::HostReply {
            req,
            how: how.to_vec(),
            grants: grants.to_vec(),
            reach: reach.to_vec(),
            reply: reply.to_vec(),
            body: body.map(<[u8]>::to_vec),
        })
    }

    pub fn qjs_host_answer(
        &mut self,
        req: u32,
        json: &[u8],
        completion: u32,
        body: Option<&[u8]>,
    ) -> Result<(), EngineFailure> {
        self.unit_call(Call::HostAnswer {
            req,
            json: json.to_vec(),
            completion,
            body: body.map(<[u8]>::to_vec),
        })
    }

    /// Whether a parked flow held `req` when the refusal arrived; an answer other than 0 or 1 is the engine
    /// failing.
    pub fn qjs_host_decline(&mut self, req: u32, reason: &[u8]) -> Result<bool, EngineFailure> {
        match self.i32_call(Call::HostDecline {
            req,
            reason: reason.to_vec(),
        })? {
            0 => Ok(false),
            1 => Ok(true),
            v => Err(EngineFailure(format!("qjs_host_decline answered {v}"))),
        }
    }

    /// qjs_route: `record` routed from the instance of origin `sender_origin` (HTML §7.1.1's serialization, as
    /// the zone stamps it), due at `due` on this instance's reply clocks, sent at `sent` on the sender's own.
    pub fn qjs_route(
        &mut self,
        record: &[u8],
        sender_origin: &[u8],
        due: i64,
        sent: u64,
    ) -> Result<(), EngineFailure> {
        self.unit_call(Call::Route {
            record: record.to_vec(),
            sender_origin: sender_origin.to_vec(),
            due,
            sent,
        })
    }

    pub fn qjs_world_gone(&mut self, world: &[u8]) -> Result<(), EngineFailure> {
        self.unit_call(Call::WorldGone(world.to_vec()))
    }

    /// qjs_perform: the cross-agent operation `record` another instance asked of this one, under `token`, due at
    /// `due` on this instance's reply clocks, asked at `sent` on the asker's own.
    pub fn qjs_perform(
        &mut self,
        token: &[u8],
        record: &[u8],
        due: i64,
        sent: u64,
    ) -> Result<(), EngineFailure> {
        self.unit_call(Call::Perform {
            token: token.to_vec(),
            record: record.to_vec(),
            due,
            sent,
        })
    }

    /// qjs_host_answer_remote: whether a flow took the peer timeline `world`'s completion for `req`, or with
    /// `world` and `marks` both `-` the zone's answer from its record; an answer other than 0 or 1 is the engine
    /// failing.
    /// `sent` is the answering instance's reply clock at the answer, and None with the zone's answer.
    pub fn qjs_host_answer_remote(
        &mut self,
        req: u32,
        world: &[u8],
        marks: &[u8],
        sent: Option<u64>,
        completion: &[u8],
    ) -> Result<bool, EngineFailure> {
        match self.i32_call(Call::HostAnswerRemote {
            req,
            world: world.to_vec(),
            marks: marks.to_vec(),
            sent: sent.map_or_else(|| b"-".to_vec(), |c| c.to_string().into_bytes()),
            completion: completion.to_vec(),
        })? {
            0 => Ok(false),
            1 => Ok(true),
            v => Err(EngineFailure(format!(
                "qjs_host_answer_remote answered {v}"
            ))),
        }
    }

    pub fn qjs_host_answers_exhausted(&mut self, req: u32) -> Result<(), EngineFailure> {
        self.unit_call(Call::HostAnswersExhausted(req))
    }

    /// qjs_novelty_learn: one set text of the product's known identities (record_store's owed), stated before
    /// qjs_init or between steps.
    pub fn qjs_novelty_learn(&mut self, text: &[u8]) -> Result<(), EngineFailure> {
        self.unit_call(Call::NoveltyLearn(text.to_vec()))
    }

    /// qjs_novelty_take: every page of the identities the instance filed since the last take, each a set text.
    pub fn qjs_novelty_taken(&mut self) -> Result<Vec<Vec<u8>>, EngineFailure> {
        self.pages(|| Call::NoveltyTake)
    }

    /// The answers to `call` until an empty one. Together they are held to what one answer is.
    fn pages(&mut self, call: impl Fn() -> Call) -> Result<Vec<Vec<u8>>, EngineFailure> {
        let mut pages = Vec::new();
        let mut held = 0;
        loop {
            let page = self.bytes_call(call())?;
            if page.is_empty() {
                return Ok(pages);
            }
            held += page.len() as u64;
            if held > BYTES_MOST {
                let why = format!("the engine process answered {held} bytes of pages, and no end");
                return Err(self.fail(why, Duration::ZERO));
            }
            pages.push(page);
        }
    }

    /// qjs_level1_account: the instance's Level 1 account record (main.c's spelling).
    pub fn qjs_level1_account(&mut self) -> Result<Vec<u8>, EngineFailure> {
        self.bytes_call(Call::Level1Account)
    }

    /// qjs_record_take: every page of the surface rows that changed since the last take.
    pub fn qjs_records_taken(&mut self) -> Result<Vec<Vec<u8>>, EngineFailure> {
        self.pages(|| Call::RecordTake)
    }

    /// qjs_surface: the result document's surface rows, every page read.
    pub fn qjs_surface_document(&mut self) -> Result<Vec<u8>, EngineFailure> {
        let mut doc = self.bytes_call(Call::Surface)?;
        self.pages_after(&mut doc)?;
        Ok(doc)
    }

    /// qjs_result: the result document, every page read.
    pub fn qjs_result_document(&mut self) -> Result<Vec<u8>, EngineFailure> {
        let mut doc = self.bytes_call(Call::Result)?;
        self.pages_after(&mut doc)?;
        Ok(doc)
    }

    /// The pages qjs_result_next answers after a document's first, appended to `doc`.
    fn pages_after(&mut self, doc: &mut Vec<u8>) -> Result<(), EngineFailure> {
        for page in self.pages(|| Call::ResultNext)? {
            doc.extend_from_slice(&page);
        }
        Ok(())
    }

    pub fn qjs_request_paint_every_world(&mut self) -> Result<(), EngineFailure> {
        self.unit_call(Call::RequestPaintEveryWorld)
    }

    /// This instance runs the person's own world; stated before `qjs_init`.
    pub fn qjs_set_observed_world(&mut self) -> Result<(), EngineFailure> {
        self.unit_call(Call::SetObservedWorld)
    }

    /// A window presents this instance's world to the person, so it lives while the window is open; stated
    /// after `qjs_set_observed_world` and before `qjs_begin`.
    pub fn qjs_set_presented(&mut self) -> Result<(), EngineFailure> {
        self.unit_call(Call::SetPresented)
    }

    /// The profile's popups content setting allows popups; stated before `qjs_init`.
    pub fn qjs_set_popups_allowed(&mut self) -> Result<(), EngineFailure> {
        self.unit_call(Call::SetPopupsAllowed)
    }

    /// The person pressed or released a key in the window presenting the instance; between steps, after
    /// `qjs_begin`.
    pub fn qjs_person_key(&mut self, key: &PersonKey) -> Result<(), EngineFailure> {
        self.unit_call(Call::PersonKey(key.clone()))
    }

    /// The person left the window's traversable: navigated it to a document another instance holds, and the
    /// instance unloads the document it presented, or closed the window (`closed`), and the instance closes the
    /// traversable (HTML §7.3.1.6 close a top-level traversable). Either way it is presented no more; between
    /// steps, after `qjs_begin`.
    pub fn qjs_person_leave(&mut self, closed: bool) -> Result<(), EngineFailure> {
        self.unit_call(Call::PersonLeave { closed })
    }

    /// The person began a navigation of the window's traversable from the browser UI: the instance checks if
    /// unloading is canceled (HTML §7.4.2.4) and states `unload.checked` when done; it stays presented. Between
    /// steps, after `qjs_begin`.
    pub fn qjs_person_navigate(&mut self) -> Result<(), EngineFailure> {
        self.unit_call(Call::PersonNavigate)
    }

    /// The person asked to close the browser: the instance checks if unloading is canceled (HTML §7.4.2.4) for each
    /// top-level traversable it holds and states `quit.checked` when done; nothing unloads. Between steps, after
    /// `qjs_begin`.
    pub fn qjs_person_quit(&mut self) -> Result<(), EngineFailure> {
        self.unit_call(Call::PersonQuit)
    }

    /// The person's mouse acted over the instance's document named `doc`; between steps, after `qjs_begin`.
    pub fn qjs_person_pointer(
        &mut self,
        doc: &str,
        act: PersonPointer,
    ) -> Result<(), EngineFailure> {
        self.unit_call(Call::PersonPointer {
            doc: doc.as_bytes().to_vec(),
            act,
        })
    }

    /// Whether a move or a wheel handed still waits for its turn; between steps, after `qjs_begin`.
    pub fn qjs_person_gathered_waiting(&mut self) -> Result<bool, EngineFailure> {
        match self.i32_call(Call::PersonGatheredWaiting)? {
            0 => Ok(false),
            1 => Ok(true),
            v => Err(EngineFailure(format!(
                "qjs_person_gathered_waiting answered {v}, neither yes nor no"
            ))),
        }
    }

    /// The instance's timers and frames keep real time (`qjs_paced_wait`); before `qjs_begin`.
    pub fn qjs_pace_clock(&mut self) -> Result<(), EngineFailure> {
        self.unit_call(Call::PaceClock)
    }

    /// The moment of its clock, in milliseconds, a stalled step of a paced instance waits for real time to reach;
    /// None when it waits for none.
    pub fn qjs_paced_wait(&mut self) -> Result<Option<f64>, EngineFailure> {
        let text = self.bytes_call(Call::PacedWait)?;
        match std::str::from_utf8(&text).map(str::parse::<f64>) {
            Ok(Ok(0.0)) => Ok(None),
            Ok(Ok(ms)) if ms.is_finite() && ms > 0.0 => Ok(Some(ms)),
            _ => Err(EngineFailure(format!(
                "qjs_paced_wait answered {:?}, no moment",
                String::from_utf8_lossy(&text)
            ))),
        }
    }

    /// Real time has reached moment `ms` of the instance's clock; between steps.
    pub fn qjs_paced_reached(&mut self, ms: f64) -> Result<(), EngineFailure> {
        self.unit_call(Call::PacedReached(ms))
    }

    /// The person turned a mouse wheel over the instance's document named `doc`; between steps, after `qjs_begin`.
    pub fn qjs_person_wheel(&mut self, doc: &str, wheel: PersonWheel) -> Result<(), EngineFailure> {
        self.unit_call(Call::PersonWheel {
            doc: doc.as_bytes().to_vec(),
            wheel,
        })
    }

    /// The person's back or forward button, a traversal of the presented traversable by `delta` (never 0) to an
    /// entry of its active document; between steps, after `qjs_begin`.
    pub fn qjs_person_traverse(&mut self, delta: i32) -> Result<(), EngineFailure> {
        self.unit_call(Call::PersonTraverse(delta))
    }

    /// The person entered `url`, which differs from the presented document's in its fragment alone: its document navigates
    /// there (HTML §7.4.2.3.3), or states `navigation.restart` where its entry moved meanwhile. Between steps, after
    /// `qjs_begin`.
    pub fn qjs_person_fragment(&mut self, url: &str) -> Result<(), EngineFailure> {
        self.unit_call(Call::PersonFragment(url.as_bytes().to_vec()))
    }

    /// The person chose `command`, an editing command by Blink's name, in the window's own menu: the presented document
    /// performs it as the command's key would. Between steps, after `qjs_begin`.
    pub fn qjs_person_command(&mut self, command: &str) -> Result<(), EngineFailure> {
        self.unit_call(Call::PersonCommand(command.as_bytes().to_vec()))
    }

    /// The session history entry the zone seats the root document at, as core/frame/session_history.h's record: after
    /// `qjs_init` and before the document's first script.
    pub fn qjs_seat_history_entry(&mut self, record: &str) -> Result<(), EngineFailure> {
        self.unit_call(Call::SeatHistoryEntry(record.as_bytes().to_vec()))
    }

    /// The person opened a finding's proof, whose witness carries `marker`, in this instance: it states `proof.ran` when
    /// the page receives it. After `qjs_init` and before `qjs_begin`.
    pub fn qjs_watch_proof(&mut self, marker: &str) -> Result<(), EngineFailure> {
        self.unit_call(Call::WatchProof(marker.as_bytes().to_vec()))
    }

    /// How the server was `seen` to tell the root document's load from an attack's open of it (solver/attack.h's
    /// attack_set_seen). After `qjs_init` and before `qjs_begin`.
    pub fn qjs_set_seen(&mut self, seen: &str) -> Result<(), EngineFailure> {
        self.unit_call(Call::SetSeen(seen.as_bytes().to_vec()))
    }

    /// The pages that use what the root document stores (solver/state_chain.h's state_chain_set_readers). After `qjs_init`
    /// and before `qjs_begin`.
    pub fn qjs_set_readers(&mut self, lines: &str) -> Result<(), EngineFailure> {
        self.unit_call(Call::SetReaders(lines.as_bytes().to_vec()))
    }

    /// The `data-intent` the person's newest act hit, empty for none: the element of the zone's chrome document
    /// the person acted on. The instance states it, so the caller checks it against the intents it wrote.
    pub fn qjs_person_hit_intent(&mut self) -> Result<Vec<u8>, EngineFailure> {
        self.bytes_call(Call::PersonHitIntent)
    }

    /// The zone's view state for the presented document: core/frame/view_state.h's records, which the zone
    /// composed from the document it seated; between steps, after `qjs_begin`.
    pub fn qjs_apply_view_state(&mut self, records: &[u8]) -> Result<(), EngineFailure> {
        self.unit_call(Call::ApplyViewState(records.to_vec()))
    }

    /// The person resized the window presenting the instance: the display's next reading, one `viewport-size k`
    /// and one `window-rect k` line (engine/host/solver/env_record.h), k one past the instance's latest; between
    /// steps, after `qjs_begin`. The zone composed the lines, so a refusal is the engine's failure.
    pub fn qjs_person_resize(&mut self, lines: &[u8]) -> Result<(), EngineFailure> {
        let why = self.bytes_call(Call::PersonResize(lines.to_vec()))?;
        if why.is_empty() {
            Ok(())
        } else {
            Err(EngineFailure(format!(
                "qjs_person_resize refused the zone's display reading: {}",
                String::from_utf8_lossy(&why)
            )))
        }
    }

    /// This solving instance re-executes the person's presented world: the zone relays each act that world states
    /// until it ends, and a timeline that performed every act relayed waits for the next; before `qjs_begin`.
    pub fn qjs_set_replays_person(&mut self) -> Result<(), EngineFailure> {
        self.unit_call(Call::SetReplaysPerson)
    }

    /// The person's act the person's world stated in its `person.act` notice (the fields after the operation name),
    /// relayed to the instance re-executing that world; between steps, after `qjs_begin`. Answers why the record is
    /// refused, empty when it was taken: the person's instance stated it, so a refusal is that instance's failure.
    pub fn qjs_person_act(&mut self, record: &str) -> Result<Vec<u8>, EngineFailure> {
        self.bytes_call(Call::PersonAct(record.as_bytes().to_vec()))
    }

    /// The person's world this instance re-executes ended: no act follows; between steps, after `qjs_begin`.
    pub fn qjs_person_ended(&mut self) -> Result<(), EngineFailure> {
        self.unit_call(Call::PersonEnded)
    }

    /// The display's next reading the person's window stated with a resize, as `qjs_person_resize`'s lines,
    /// adopted by the instance re-executing the person's world before the resize act is relayed; between steps,
    /// after `qjs_begin`. The zone composed the lines, so a refusal is the engine's failure.
    pub fn qjs_person_display(&mut self, lines: &[u8]) -> Result<(), EngineFailure> {
        let why = self.bytes_call(Call::PersonDisplay(lines.to_vec()))?;
        if why.is_empty() {
            Ok(())
        } else {
            Err(EngineFailure(format!(
                "qjs_person_display refused the zone's display reading: {}",
                String::from_utf8_lossy(&why)
            )))
        }
    }

    /// The environment the instance runs under, `api call value` lines (engine/host/solver/env_record.h);
    /// stated before `qjs_init`. The zone composed the lines, so a refusal is the engine's failure.
    pub fn qjs_adopt_environment(&mut self, lines: &[u8]) -> Result<(), EngineFailure> {
        let why = self.bytes_call(Call::AdoptEnvironment(lines.to_vec()))?;
        if why.is_empty() {
            Ok(())
        } else {
            Err(EngineFailure(format!(
                "qjs_adopt_environment refused the zone's environment: {}",
                String::from_utf8_lossy(&why)
            )))
        }
    }

    /// Which frame a paint of `doc` would read (`qjs_paint`'s document for None) without reading its pixels, and the
    /// document's title as JSON. A frame is immutable, so one whose serial was already taken need not be read again.
    pub fn qjs_paint_serial(
        &mut self,
        doc: Option<&str>,
    ) -> Result<(FrameMark, String), EngineFailure> {
        let line = self.bytes_call(Call::PaintSerial(
            doc.unwrap_or_default().as_bytes().to_vec(),
        ))?;
        FrameMark::parse(&line)
            .map(|(mark, title)| (mark, title.to_owned()))
            .ok_or_else(|| {
                EngineFailure(format!(
                    "qjs_paint_serial answered {:?}, no frame's mark",
                    String::from_utf8_lossy(&line)
                ))
            })
    }

    /// The frame the standing world last painted; its shape was refused in `decode` unless it is a picture's.
    pub fn qjs_paint(&mut self) -> Result<Picture, EngineFailure> {
        match self.call(Call::Paint)? {
            Event::Picture(p) => Ok(p),
            e => unreachable!("call checked the answer's type, and {e:?} is not Picture"),
        }
    }

    /// qjs_paint_document: the picture of this instance's document named `doc`.
    pub fn qjs_paint_document(&mut self, doc: &str) -> Result<Picture, EngineFailure> {
        match self.call(Call::PaintDocument(doc.as_bytes().to_vec()))? {
            Event::Picture(p) => Ok(p),
            e => unreachable!("call checked the answer's type, and {e:?} is not Picture"),
        }
    }

    pub fn qjs_request_park(&mut self) -> Result<(), EngineFailure> {
        self.unit_call(Call::RequestPark)
    }

    /// qjs_park_room: how many bytes of this instance's park the store can keep.
    pub fn qjs_park_room(&mut self, bytes: u64) -> Result<(), EngineFailure> {
        self.unit_call(Call::ParkRoom(bytes))
    }

    pub fn qjs_park_next(&mut self) -> Result<Vec<u8>, EngineFailure> {
        self.bytes_call(Call::ParkNext)
    }

    /// qjs_park_blob: the bytes of the park document's blob `i`, which the zone hashes itself.
    pub fn qjs_park_blob(&mut self, i: u32) -> Result<Vec<u8>, EngineFailure> {
        self.bytes_call(Call::ParkBlob(i))
    }

    /// qjs_park_blob_put: a blob of the residue qjs_begin takes; stated before it.
    pub fn qjs_park_blob_put(&mut self, bytes: &[u8]) -> Result<(), EngineFailure> {
        self.unit_call(Call::ParkBlobPut(bytes.to_vec()))
    }

    /// qjs_teardown, then the process's own end, which must be a clean exit within the pump's grace.
    pub fn qjs_teardown(&mut self) -> Result<(), EngineFailure> {
        self.unit_call(Call::Teardown)?;
        let exit = self
            .peer
            .take()
            .expect("a live process has its peer")
            .end_and_reap(END_GRACE);
        self.record_end(exit);
        self.spill.end();
        self.broken = Some(EngineFailure("the engine process was torn down".to_owned()));
        match exit {
            Exit::Code(0) => Ok(()),
            e => Err(EngineFailure(format!(
                "the engine process ended with {e:?} after its teardown"
            ))),
        }
    }
}

/// Why the zone answers no font request: the instance's session has no table, or the request is none an engine sends.
fn font_refusal(asked: Option<Result<Vec<u8>, apiclient_fonts::Refused>>) -> String {
    match asked {
        Some(Err(m)) => format!("the engine process sent {}", m.0),
        _ => {
            "the engine process asked for the machine's fonts, which its session states no table of"
                .to_owned()
        }
    }
}

/// The platform's room the zone grants one instance, read at each grant: its part, by how it stands among the zone's
/// live instances (DiskTier::room_parts, whichever zone thread serves them), of what the system could still commit to
/// this host (platform::commit_room), and never more than the instance's own process may still commit under the
/// limits the OS holds it to (Peer::commit_room; on Windows its job's), which the instance's memory, its runtime's
/// and the process's own allocations share: so the frontier pages at the grant before the process meets a limit
/// that would end it. The division is a heuristic, set by the coordinator for this host without site evidence yet.
fn room_share(spill: &SpillStore, peer: &Peer) -> u64 {
    let parts = spill.tier().room_parts(spill.standing());
    (apiclient_sandbox::platform::commit_room() / parts).min(peer.commit_room())
}

/// Whether the system's room is so short that a working instance's part of it leaves its memory no growth
/// (Host::wall): it then only pages, and ending one gives the rest more than its work does.
pub fn room_is_short(tier: &DiskTier) -> bool {
    apiclient_sandbox::platform::commit_room() / tier.room_parts(Standing::Working)
        <= HOST_HEADROOM_BYTES
}

/// The engine's output, on this process's stream of the same number.
fn relay(stream: u8, bytes: &[u8]) {
    let r = if stream == 1 {
        let mut o = std::io::stdout().lock();
        o.write_all(bytes).and_then(|()| o.flush())
    } else {
        let mut o = std::io::stderr().lock();
        o.write_all(bytes).and_then(|()| o.flush())
    };
    r.unwrap_or_else(|e| panic!("the zone could not write an engine process's output: {e}"));
}

fn owned(id: &RequestIdentity<'_>) -> [Vec<u8>; IDENTITY] {
    [
        id.method.to_vec(),
        id.mode.to_vec(),
        id.referrer_policy.to_vec(),
        id.referrer.to_vec(),
        id.headers.to_vec(),
        id.body.to_vec(),
        id.occurrence.to_vec(),
        id.url.to_vec(),
    ]
}

#[cfg(test)]
mod tests {
    use super::{ConsoleTap, engine_text};

    #[test]
    fn engine_text_names_the_invalid_bytes() {
        assert_eq!(engine_text(b"a\xc3\xa9", "x"), Ok("a\u{e9}"));
        let page = b"spelling\n{\"k\":\"fn9:\xed\xa0\x80z\"}\nnext";
        let why = engine_text(page, "the row take").unwrap_err().0;
        assert_eq!(
            why,
            "the row take is not UTF-8: byte 19 of 30 begins the invalid sequence [ed], in \
             \"{\\\"k\\\":\\\"fn9:\u{fffd}\u{fffd}\u{fffd}z\\\"}\""
        );
        let cut = engine_text(b"ab\xe2\x82", "x").unwrap_err().0;
        assert!(
            cut.contains("byte 2 of 4 begins the invalid sequence [e2, 82]"),
            "{cut}"
        );
    }

    #[test]
    fn console_records_across_output_events() {
        let mut tap = ConsoleTap::default();
        tap.push(b"@WHY {}\n@LOG {\"a\"");
        assert!(
            tap.lines.is_empty(),
            "a partial record is held until its line ends"
        );
        tap.push(b":1}\nplain text\n@LOG {}\n@LO");
        assert_eq!(tap.lines, vec![b"{\"a\":1}".to_vec(), b"{}".to_vec()]);
        assert_eq!(tap.partial, b"@LO");
    }
}
