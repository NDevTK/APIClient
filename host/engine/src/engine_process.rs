//! The engine process: one sandboxed process per origin-keyed agent cluster, started by the zone
//! (`process::EngineProcess::spawn`) as this host binary with `--type=engine`, in host/sandbox's engine role
//! (its channel, its code open to read, and nothing else: no path, no network, no capability). The chrome process is the same program
//! started with `--type=chrome` in the chrome role, whose instance holds only the host's chrome document. It receives the compiled module, makes
//! its instance, seals itself, and answers the zone's calls (protocol.rs) until the zone tears it down or
//! closes the channel. Its records and the instance's output reach the zone as `Output` events: the process
//! has no stderr.

use std::io::{Read, Write};
use std::sync::OnceLock;

use apiclient_sandbox::frame::FrameReader;
use apiclient_sandbox::{Channel, Locked, Role, lockdown};

use super::abi::{InitFacts, RequestIdentity};
use super::instance::{Compiled, ENGINE_THREAD_STACK_BYTES, EngineInstance, Fonts, Host, Storage};
use super::protocol::{
    BYTES_MOST, Call, Event, IDENTITY, LEN_BYTES, OUTPUT_MOST, Picture, SPILL_BYTES_HEAD,
    spill_bytes_head, spill_write_head,
};

/// The switch that makes the host binary an engine process (Chromium's `--type=renderer`).
pub const SWITCH: &str = "--type=engine";

/// The switch that makes the host binary the chrome process: an engine process in the chrome role.
pub const CHROME_SWITCH: &str = "--type=chrome";

/// The switch that starts the host binary as an engine process in `role`, which is an engine instance's.
pub fn switch_of(role: Role) -> &'static str {
    match role {
        Role::Engine => SWITCH,
        Role::Chrome => CHROME_SWITCH,
        Role::Network => {
            panic!("the network role runs the network process, never an engine instance")
        }
        Role::Renderer => {
            panic!("the renderer role runs renderer_process, never an engine instance")
        }
        #[cfg(target_os = "linux")]
        Role::Fonts => panic!("the fonts role runs the font process, never an engine instance"),
    }
}

/// The role `switch` starts an engine process in; None for any other argument.
pub fn role_of(switch: &str) -> Option<Role> {
    [Role::Engine, Role::Chrome]
        .into_iter()
        .find(|&r| switch_of(r) == switch)
}

/// With SWITCH: the engine process locks down, takes its module call, seals, answers Ready and then only its
/// teardown, instantiating nothing. The zone's sandbox self-test (`apiclient-host --sandbox-selftest`) starts
/// this binary's own engine role so, with no engine module at hand, its startup and seal run under the role's
/// policy exactly as a real instance's do.
pub const SELFTEST: &str = "--selftest";

/// The self-test's engine process (SELFTEST).
fn selftest(locked: Locked) {
    assert!(
        matches!(next_call(&mut calls()), Some(Call::Module { .. })),
        "the zone's first message to an engine process is not its module"
    );
    let _sealed = locked.seal();
    send(&Event::Ready);
    assert!(
        matches!(next_call(&mut calls()), Some(Call::Teardown)),
        "the self-test's engine process is sent its teardown alone"
    );
    send(&Event::Unit);
}

/// The channel to the zone, shared by the instance's thread and the record sink a panic writes through.
static CHANNEL: OnceLock<Channel> = OnceLock::new();

/// Writes `e` whole to the zone. A write that fails means the zone is gone, and the process ends.
fn send(e: &Event) {
    let mut chan = CHANNEL
        .get()
        .expect("the channel is set before anything is sent");
    if chan.write_all(&e.encode()).is_err() {
        std::process::exit(1);
    }
}

fn output(stream: u8, bytes: &[u8]) {
    for part in bytes.chunks(OUTPUT_MOST) {
        send(&Event::Output {
            stream,
            bytes: part.to_vec(),
        });
    }
}

fn record(rec: &[u8]) {
    output(2, rec);
}

fn identity(id: &[Vec<u8>; IDENTITY]) -> RequestIdentity<'_> {
    RequestIdentity {
        method: &id[0],
        mode: &id[1],
        referrer_policy: &id[2],
        referrer: &id[3],
        headers: &id[4],
        body: &id[5],
        occurrence: &id[6],
        url: &id[7],
    }
}

/// A picture the engine answered, held to the shape the zone refuses others by, as main.c's DCHECKs hold it.
fn painted(p: Picture) -> Event {
    if let Err(m) = p.check() {
        panic!("qjs_paint answered a picture the zone refuses: {}", m.0);
    }
    Event::Picture(p)
}

fn answer(inst: &mut EngineInstance, call: Call) -> Option<Event> {
    Some(match call {
        Call::Module { .. } => panic!("the zone sent a second module"),
        Call::SpillWritten(_) | Call::SpillBytes(_) | Call::RoomGrant(_) => {
            panic!("the zone answered a disk tier request the process did not make")
        }
        Call::FontAnswer(_) | Call::FontFile(_) => {
            panic!("the zone answered a font request the process did not make")
        }
        Call::Init { html, facts } => {
            let f = |i: usize| facts[i].as_slice();
            Event::I32(inst.qjs_init(
                &html,
                &InitFacts {
                    url: f(0),
                    doc_id: f(1),
                    headers: f(2),
                    top_level_url: f(3),
                    inherited_csp: f(4),
                    inherited_csp_report_only: f(5),
                    inherited_csp_self_origin: f(6),
                    inherited_coep: f(7),
                    inherited_coep_endpoint: f(8),
                    inherited_coep_report_only: f(9),
                    inherited_coep_report_only_endpoint: f(10),
                    inherited_referrer_policy: f(11),
                    parent_navigable: f(12),
                    opener_navigable: f(13),
                    container_policy: f(14),
                    ancestor_origins: f(15),
                    frame_owner: f(16),
                    creation_sandbox_flags: f(17),
                    about_base_url: f(18),
                    referrer: f(19),
                },
            ))
        }
        Call::Join {
            html,
            facts,
            arrival,
        } => {
            let f = |i: usize| facts[i].as_slice();
            Event::I32(inst.qjs_join(
                &html,
                &InitFacts {
                    url: f(0),
                    doc_id: f(1),
                    headers: f(2),
                    top_level_url: f(3),
                    inherited_csp: f(4),
                    inherited_csp_report_only: f(5),
                    inherited_csp_self_origin: f(6),
                    inherited_coep: f(7),
                    inherited_coep_endpoint: f(8),
                    inherited_coep_report_only: f(9),
                    inherited_coep_report_only_endpoint: f(10),
                    inherited_referrer_policy: f(11),
                    parent_navigable: f(12),
                    opener_navigable: f(13),
                    container_policy: f(14),
                    ancestor_origins: f(15),
                    frame_owner: f(16),
                    creation_sandbox_flags: f(17),
                    about_base_url: f(18),
                    referrer: f(19),
                },
                &arrival,
            ))
        }
        Call::Load => Event::I32(inst.qjs_load()),
        Call::SetReferenced(r) => {
            inst.qjs_set_referenced(r);
            Event::Unit
        }
        Call::SetArrival(a) => {
            inst.qjs_set_arrival(&a);
            Event::Unit
        }
        Call::Begin { recipes, writer } => {
            inst.qjs_begin(&recipes, &writer);
            Event::Unit
        }
        Call::Step { room, ceiling } => {
            inst.grant_room(room, ceiling);
            Event::I32(inst.qjs_step())
        }
        Call::Pending => Event::Bytes(inst.qjs_pending()),
        Call::HostRequests => Event::Bytes(inst.qjs_host_requests()),
        Call::HostNotices => Event::Bytes(inst.qjs_host_notices()),
        Call::Result => Event::Bytes(inst.qjs_result()),
        Call::Surface => Event::Bytes(inst.qjs_surface()),
        Call::NoveltyTake => Event::Bytes(inst.qjs_novelty_take()),
        Call::RecordTake => Event::Bytes(inst.qjs_record_take()),
        Call::Level1Account => Event::Bytes(inst.qjs_level1_account()),
        Call::ResultNext => Event::Bytes(inst.qjs_result_next()),
        Call::ParkNext => Event::Bytes(inst.qjs_park_next()),
        Call::ParkBlob(i) => Event::Bytes(inst.qjs_park_blob(i)),
        Call::ParkBlobPut(bytes) => {
            inst.qjs_park_blob_put(&bytes);
            Event::Unit
        }
        Call::SetAttackerSite(site) => {
            inst.qjs_set_attacker_site(&site);
            Event::Unit
        }
        Call::SetBinaryDigest(d) => {
            inst.qjs_set_binary_digest(&d);
            Event::Unit
        }
        Call::ReceiveCookies(pairs) => {
            inst.qjs_receive_cookies(&pairs);
            Event::Unit
        }
        Call::Request(id) => Event::Bytes(inst.qjs_request(&identity(&id))),
        Call::Provide {
            identity: id,
            how,
            grants,
            reach,
            reply,
            body,
        } => {
            inst.qjs_provide(
                &identity(&id),
                &how,
                &grants,
                &reach,
                &reply,
                body.as_deref(),
            );
            Event::Unit
        }
        Call::Decline { line, reason } => {
            inst.qjs_decline(&line, &reason);
            Event::Unit
        }
        Call::NoveltyLearn(text) => {
            inst.qjs_novelty_learn(&text);
            Event::Unit
        }
        Call::HostReply {
            req,
            how,
            grants,
            reach,
            reply,
            body,
        } => {
            inst.qjs_host_reply(req, &how, &grants, &reach, &reply, body.as_deref());
            Event::Unit
        }
        Call::HostAnswer {
            req,
            json,
            completion,
            body,
        } => {
            inst.qjs_host_answer(req, &json, completion, body.as_deref());
            Event::Unit
        }
        Call::HostDecline { req, reason } => Event::I32(inst.qjs_host_decline(req, &reason)),
        Call::Route {
            record,
            sender_origin,
            due,
            sent,
        } => {
            inst.qjs_route(
                &record,
                &sender_origin,
                due.to_string().as_bytes(),
                sent.to_string().as_bytes(),
            );
            Event::Unit
        }
        Call::WorldGone(world) => {
            inst.qjs_world_gone(&world);
            Event::Unit
        }
        Call::Perform {
            token,
            record,
            due,
            sent,
        } => {
            inst.qjs_perform(
                &token,
                &record,
                due.to_string().as_bytes(),
                sent.to_string().as_bytes(),
            );
            Event::Unit
        }
        Call::HostAnswerRemote {
            req,
            world,
            marks,
            sent,
            completion,
        } => Event::I32(inst.qjs_host_answer_remote(req, &world, &marks, &sent, &completion)),
        Call::HostAnswersExhausted(req) => {
            inst.qjs_host_answers_exhausted(req);
            Event::Unit
        }
        Call::RequestPark => {
            inst.qjs_request_park();
            Event::Unit
        }
        Call::ParkRoom(bytes) => {
            inst.qjs_park_room(bytes);
            Event::Unit
        }
        Call::RequestPaintEveryWorld => {
            inst.qjs_request_paint_every_world();
            Event::Unit
        }
        Call::SetObservedWorld => {
            inst.qjs_set_observed_world();
            Event::Unit
        }
        Call::SetPresented => {
            inst.qjs_set_presented();
            Event::Unit
        }
        Call::SetPopupsAllowed => {
            inst.qjs_set_popups_allowed();
            Event::Unit
        }
        Call::PersonPointer { doc, act } => {
            inst.qjs_person_pointer(&doc, &act);
            Event::Unit
        }
        Call::PersonGatheredWaiting => Event::I32(inst.qjs_person_gathered_waiting()),
        Call::PaceClock => {
            inst.qjs_pace_clock();
            Event::Unit
        }
        Call::PacedWait => Event::Bytes(inst.qjs_paced_wait()),
        Call::PacedReached(ms) => {
            inst.qjs_paced_reached(ms);
            Event::Unit
        }
        Call::PersonWheel { doc, wheel } => {
            inst.qjs_person_wheel(&doc, &wheel);
            Event::Unit
        }
        Call::PersonTraverse(delta) => {
            inst.qjs_person_traverse(delta);
            Event::Unit
        }
        Call::PersonFragment(url) => {
            inst.qjs_person_fragment(&url);
            Event::Unit
        }
        Call::PersonCommand(command) => {
            inst.qjs_person_command(&command);
            Event::Unit
        }
        Call::SetSeen(seen) => {
            inst.qjs_set_seen(&seen);
            Event::Unit
        }
        Call::SetReaders(lines) => {
            inst.qjs_set_readers(&lines);
            Event::Unit
        }
        Call::WatchProof(marker) => {
            inst.qjs_watch_proof(&marker);
            Event::Unit
        }
        Call::SeatHistoryEntry(record) => {
            inst.qjs_seat_history_entry(&record);
            Event::Unit
        }
        Call::AdoptEnvironment(lines) => Event::Bytes(inst.qjs_adopt_environment(&lines)),
        Call::PersonLeave { closed } => {
            inst.qjs_person_leave(closed);
            Event::Unit
        }
        Call::PersonNavigate => {
            inst.qjs_person_navigate();
            Event::Unit
        }
        Call::PersonQuit => {
            inst.qjs_person_quit();
            Event::Unit
        }
        Call::PersonKey(k) => {
            inst.qjs_person_key(&k);
            Event::Unit
        }
        Call::PersonResize(lines) => Event::Bytes(inst.qjs_person_resize(&lines)),
        Call::PersonHitIntent => Event::Bytes(inst.qjs_person_hit_intent()),
        Call::SetReplaysPerson => {
            inst.qjs_set_replays_person();
            Event::Unit
        }
        Call::PersonAct(record) => Event::Bytes(inst.qjs_person_act(&record)),
        Call::PersonEnded => {
            inst.qjs_person_ended();
            Event::Unit
        }
        Call::PersonDisplay(lines) => Event::Bytes(inst.qjs_person_display(&lines)),
        Call::ApplyViewState(records) => {
            inst.qjs_apply_view_state(&records);
            Event::Unit
        }
        // The engine's answer is held to the shape the zone refuses others by, as main.c's DCHECKs hold it.
        Call::Paint => painted(inst.qjs_paint()),
        Call::PaintDocument(doc) => painted(inst.qjs_paint_document(&doc)),
        Call::PaintSerial(doc) => Event::Bytes(inst.qjs_paint_serial(&doc)),
        Call::PaintAhead(margin) => Event::Bytes(inst.qjs_paint_ahead(margin)),
        // The process ends with this call, which gives everything the engine holds back at once. Its own teardown
        // releases it piece by piece, longer the more members it holds, for the leak census that checks a dev build.
        Call::Teardown => {
            if cfg!(debug_assertions) {
                inst.qjs_teardown();
            }
            send(&Event::Unit);
            return None;
        }
    })
}

type Calls = FrameReader<&'static Channel>;

/// The zone's frames, read by the serving loop and by a storage request awaiting its answer, both on the
/// instance's thread.
static CALLS: OnceLock<std::sync::Mutex<Calls>> = OnceLock::new();

fn calls() -> std::sync::MutexGuard<'static, Calls> {
    CALLS
        .get_or_init(|| {
            let chan = CHANNEL
                .get()
                .expect("the channel is set before the first call");
            std::sync::Mutex::new(FrameReader::new(chan, LEN_BYTES, u64::MAX))
        })
        .lock()
        .expect("the zone's frames are read by one thread")
}

/// The instance's disk tier (instance.rs's Storage), over the channel. A request is answered by the zone before
/// it sends anything else, so the zone's answer is the next frame on the channel.
const STORAGE: Storage = Storage {
    write: spill_write,
    read: spill_read,
    drop: spill_drop,
    room: room_want,
};

const FONTS: Fonts = Fonts {
    ask: font_ask,
    read: font_read,
};

fn font_ask(question: &[u8]) -> Vec<u8> {
    send(&Event::FontAsk(question.to_vec()));
    match next_call(&mut calls()) {
        Some(Call::FontAnswer(r)) => r,
        reply => panic!("the zone answered a font question with {reply:?}"),
    }
}

fn font_read(key: &[u8]) -> Vec<u8> {
    send(&Event::FontRead(key.to_vec()));
    match next_call(&mut calls()) {
        Some(Call::FontFile(b)) => b,
        reply => panic!("the zone answered a font's read with {reply:?}"),
    }
}

/// Writes `bytes` to the zone mid-frame. A write that fails means the zone is gone, and the process ends.
fn send_raw(bytes: &[u8]) {
    let mut chan = CHANNEL
        .get()
        .expect("the channel is set before anything is sent");
    if chan.write_all(bytes).is_err() {
        std::process::exit(1);
    }
}

/// `Event::SpillWrite` over the concatenation of `parts`, streamed from them, and the zone's key, or 0 where it refuses the
/// blob, as it would one over BYTES_MOST.
fn spill_write(parts: &[&[u8]]) -> u64 {
    let len = parts.iter().map(|p| p.len() as u64).sum();
    if len > BYTES_MOST {
        return 0;
    }
    send_raw(&spill_write_head(len));
    for p in parts {
        send_raw(p);
    }
    match next_call(&mut calls()) {
        Some(Call::SpillWritten(k)) => k,
        reply => panic!("the zone answered a disk tier write with {reply:?}"),
    }
}

/// `Event::SpillRead`, and the answer's blob read from the channel into `sink` a chunk at a time; false for the
/// zone's refusal or for a blob of another length than `len`, read and handed nowhere.
fn spill_read(key: u64, off: u64, len: u64, sink: &mut dyn FnMut(&[u8])) -> bool {
    send(&Event::SpillRead { key, off, len });
    let mut frames = calls();
    let chan = frames
        .drained()
        .expect("the zone sent a frame before it answered the disk tier's read");
    let read = |chan: &mut &Channel, b: &mut [u8]| {
        chan.read_exact(b)
            .unwrap_or_else(|e| panic!("the zone's channel ended inside its disk tier answer: {e}"))
    };
    let mut n = [0u8; LEN_BYTES];
    read(chan, &mut n);
    let payload = u64::from_le_bytes(n);
    let mut head = [0u8; SPILL_BYTES_HEAD];
    let head = &mut head[..payload.min(SPILL_BYTES_HEAD as u64) as usize];
    read(chan, head);
    let Some(mut left) = spill_bytes_head(head, payload)
        .unwrap_or_else(|m| panic!("the zone sent a malformed disk tier answer: {}", m.0))
    else {
        return false;
    };
    let fits = left == len;
    let mut chunk = vec![0u8; 1 << 16];
    while left > 0 {
        let k = left.min(chunk.len() as u64) as usize;
        read(chan, &mut chunk[..k]);
        if fits {
            sink(&chunk[..k]);
        }
        left -= k as u64;
    }
    fits
}

fn spill_drop(key: u64, len: u64) {
    send(&Event::SpillDrop { key, len });
}

/// `Event::RoomWant`, and the room the zone grants once it has made what it can.
fn room_want(bytes: u64) -> u64 {
    send(&Event::RoomWant(bytes));
    match next_call(&mut calls()) {
        Some(Call::RoomGrant(granted)) => granted,
        reply => panic!("the zone answered an ask for room with {reply:?}"),
    }
}

/// The zone's frames, which this codebase computed: a frame that does not decode is a broken contract.
fn next_call(calls: &mut Calls) -> Option<Call> {
    let payload = calls
        .read_frame()
        .unwrap_or_else(|e| panic!("the zone's channel is unreadable: {e}"))?
        .unwrap_or_else(|m| panic!("the zone sent a malformed frame: {}", m.0));
    Some(
        Call::decode(&payload)
            .unwrap_or_else(|m| panic!("the zone sent a malformed message: {}", m.0)),
    )
}

fn serve(mut locked: Locked) {
    let Some(Call::Module {
        compiled,
        room,
        ceiling,
    }) = next_call(&mut calls())
    else {
        panic!("the zone's first message to an engine process is not its module");
    };
    let compiled = match locked.code() {
        Some(file) => {
            assert!(
                compiled.is_empty(),
                "the zone sent the module it also handed over open"
            );
            Compiled::Open(file)
        }
        None => Compiled::Sent(compiled),
    };
    let mut inst = EngineInstance::new(
        &locked,
        compiled,
        Host::new(output, STORAGE, FONTS, ceiling),
    );
    // main.c's qjs_set_platform_room, stated once before Init: RAM pressure's limit is then the heap size the
    // zone's grant allows (ram_limit.c's platform room).
    inst.grant_room(room, ceiling);
    inst.qjs_set_platform_room();
    // main.c's qjs_set_spill_store, also before Init: the zone keeps the instance's disk tier.
    inst.qjs_set_spill_store();
    let _sealed = locked.seal();
    send(&Event::Ready);
    loop {
        let Some(call) = next_call(&mut calls()) else {
            break;
        };
        match answer(&mut inst, call) {
            Some(e) => send(&e),
            None => break,
        }
    }
}

/// The engine process's first act: its sandbox's lockdown in `role`, its channel taken, and its records, a
/// panic's among them, routed to the zone over that channel, since the process has no stderr and the sealed
/// role writes nothing but its channel.
pub fn enter(role: Role) -> Locked {
    let mut locked = lockdown(role, &[]);
    assert!(
        CHANNEL.set(locked.channel()).is_ok(),
        "the engine process's channel is set once"
    );
    apiclient_check::route_records(record);
    apiclient_check::install_fatal();
    locked
}

/// The engine process's main in `role`: never returns.
pub fn main(role: Role) -> ! {
    let locked = enter(role);
    if std::env::args().any(|a| a == SELFTEST) {
        selftest(locked);
        std::process::exit(0);
    }
    // The instance runs on a thread whose stack holds the wasm stack wasmtime is configured with; the thread
    // inherits the Landlock domain and the dropped capabilities.
    let engine = std::thread::Builder::new()
        .name(String::from("engine"))
        .stack_size(ENGINE_THREAD_STACK_BYTES)
        .spawn(move || serve(locked))
        .expect("the OS refused the engine instance's thread");
    assert!(
        engine.join().is_ok(),
        "the engine instance's thread ended in a panic"
    );
    std::process::exit(0);
}
