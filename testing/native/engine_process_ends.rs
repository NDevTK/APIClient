//! The zone against engine processes that break the conversation: one that closes its channel and spins, one
//! that sends an oversized frame and one that sends a malformed frame each fail the call that was out and end
//! within the pump's bound, one that sends more than the zone takes fails without filling the zone's memory, and one that
//! never answers holds no other instance and no person who quits. The control is an honest
//! stand-in that answers its module, one step and its teardown. A sealed engine process that DFAILs delivers
//! its `@E` record to the zone and ends by SIGABRT, beside a stand-in that seals without routing its records,
//! which the engine role's allowlist kills by SIGSYS when the panic writes to stderr. A sealed thread whose
//! malloc arena shrinks ends with a clean exit. The stand-ins are this binary, started in the engine role.
//!
//!   cargo test --profile host-dev -p apiclient-engine --test engine_process_ends

use std::alloc::{GlobalAlloc, Layout, System};
use std::ffi::OsStr;
use std::io::{Read, Seek, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

use apiclient_engine::instance::GrowingMemory;
use apiclient_engine::process::{EngineFailure, EngineProcess};
use apiclient_engine::protocol::{
    BYTES_MOST, Call, Event, LEN_BYTES, MAX_FROM_ENGINE, frames_from_engine,
};
use apiclient_sandbox::frame::FrameReader;
use apiclient_sandbox::pump::{Next, PeerEvent, Pump};
use apiclient_sandbox::{CodeFile, END_GRACE, Exit, Priority, Role, Sandboxed, Spec, lockdown};

const MODE: &str = "--stand-in";

fn stand_in(mode: &str) -> ! {
    match mode {
        "dfail-sealed" => {
            let _sealed = apiclient_engine::engine_process::enter(Role::Engine).seal();
            apiclient_check::dfail!("a sealed stand-in's DFAIL");
            std::process::exit(0);
        }
        "dfail-unrouted" => {
            let _sealed = lockdown(Role::Engine, &[]).seal();
            apiclient_check::dfail!("an unrouted stand-in's DFAIL");
            std::process::exit(0);
        }
        "arena-trim" => {
            // As the engine process runs its instance: a thread made before the seal, sealed on it, whose
            // own malloc arena then shrinks, which glibc's heap_trim does when the freed top passes the trim
            // threshold. Freed last to first, each block joins the top.
            let locked = lockdown(Role::Engine, &[]);
            let t = std::thread::spawn(move || {
                let _sealed = locked.seal();
                let blocks: Vec<Vec<u8>> = (0..256).map(|i| vec![i as u8; 64 * 1024]).collect();
                for b in blocks.into_iter().rev() {
                    std::hint::black_box(b);
                }
            });
            assert!(t.join().is_ok(), "the arena stand-in's thread panicked");
            std::process::exit(0);
        }
        _ => {}
    }
    let mut locked = lockdown(Role::Engine, &[]);
    let chan = locked.channel();
    let mut calls = FrameReader::new(&chan, LEN_BYTES, u64::MAX);
    let mut call = || {
        let p = calls
            .read_frame()
            .expect("the zone's channel reads")
            .expect("a call")
            .expect("well formed");
        Call::decode(&p).expect("a call decodes")
    };
    let put = |b: &[u8]| (&chan).write_all(b).expect("the zone's channel writes");
    match mode {
        "close-spin" => {
            chan.close();
            loop {
                std::hint::spin_loop();
            }
        }
        "oversized" => put(&(MAX_FROM_ENGINE + 1).to_le_bytes()),
        "malformed" => put(&[4, 0, 0, 0, 0, 0, 0, 0, b'X', b'X', b'X', b'X']),
        // The head of an answer as long as the protocol lets one be, and bytes without end.
        "torrent" => {
            assert!(matches!(call(), Call::Module { .. }));
            put(&Event::Ready.encode());
            assert!(matches!(call(), Call::Step { .. }));
            let mut head = Event::Bytes(Vec::new()).encode();
            head[..8].copy_from_slice(&MAX_FROM_ENGINE.to_le_bytes());
            put(&head);
            let zeros = vec![0u8; 1 << 20];
            loop {
                put(&zeros);
            }
        }
        // Whole messages without end, which no call asked for.
        "flood" => {
            assert!(matches!(call(), Call::Module { .. }));
            put(&Event::Ready.encode());
            let said = Event::Output {
                stream: 1,
                bytes: vec![b'x'; 1 << 20],
            }
            .encode();
            loop {
                put(&said);
            }
        }
        // A blob, and its bytes asked for again and again with no answer read.
        "asker" => {
            assert!(matches!(call(), Call::Module { .. }));
            put(&Event::Ready.encode());
            assert!(matches!(call(), Call::Step { .. }));
            let len = 64 << 20;
            put(&Event::SpillWrite(vec![0; len]).encode());
            let Call::SpillWritten(key) = call() else {
                panic!("the zone answered a write with no key");
            };
            let ask = Event::SpillRead {
                key,
                off: 0,
                len: len as u64,
            }
            .encode();
            loop {
                put(&ask);
            }
        }
        // A page of a document after every call, and never the empty one that ends it.
        "pages" => {
            assert!(matches!(call(), Call::Module { .. }));
            put(&Event::Ready.encode());
            let page = Event::Bytes(vec![0; 16 << 20]).encode();
            loop {
                call();
                put(&page);
            }
        }
        // The longest answer the zone takes.
        "longest" => {
            assert!(matches!(call(), Call::Module { .. }));
            put(&Event::Ready.encode());
            assert!(matches!(call(), Call::PaintAhead(_)));
            put(&Event::Bytes(vec![b'x'; BYTES_MOST as usize]).encode());
        }
        "silent" => {}
        "honest" | "late" => {
            assert!(matches!(call(), Call::Module { .. }));
            put(&Event::Ready.encode());
            assert!(matches!(call(), Call::Step { .. }));
            if mode == "late" {
                std::thread::sleep(Duration::from_secs(3));
            }
            put(&Event::Output {
                stream: 2,
                bytes: b"stand-in output\n".to_vec(),
            }
            .encode());
            put(&Event::I32(7).encode());
            assert_eq!(call(), Call::Teardown);
            put(&Event::Unit.encode());
            std::process::exit(0);
        }
        "code" => {
            let mut code = locked.code().expect("the zone's code file");
            assert!(
                code.write_all(b"other").is_err(),
                "a sandboxed program wrote its code"
            );
            let mut held = Vec::new();
            code.rewind().expect("the code file has a start");
            code.read_to_end(&mut held).expect("the code file reads");
            assert!(held == b"code", "{held:?}");
            assert!(matches!(call(), Call::Module { compiled, .. } if compiled.is_empty()));
            put(&Event::Ready.encode());
            assert!(matches!(call(), Call::Step { .. }));
            put(&Event::RoomWant(1 << 20).encode());
            let Call::RoomGrant(room) = call() else {
                panic!("the zone answered an ask for room with no grant");
            };
            put(&Event::I32(i32::from(room > 0)).encode());
            assert_eq!(call(), Call::Teardown);
            put(&Event::Unit.encode());
            std::process::exit(0);
        }
        "spill-own" => {
            assert!(matches!(call(), Call::Module { .. }));
            put(&Event::Ready.encode());
            assert!(matches!(call(), Call::Step { .. }));
            put(&Event::SpillWrite(b"blob".to_vec()).encode());
            let Call::SpillWritten(key) = call() else {
                panic!("the zone answered a write with no key");
            };
            put(&Event::I32(i32::try_from(key).expect("a small key")).encode());
            assert!(matches!(call(), Call::Step { .. }));
            put(&Event::SpillRead {
                key,
                off: 0,
                len: 4,
            }
            .encode());
            let read = call();
            put(&Event::I32(i32::from(read == Call::SpillBytes(Some(b"blob".to_vec())))).encode());
            assert_eq!(call(), Call::Teardown);
            put(&Event::Unit.encode());
            std::process::exit(0);
        }
        "grow" | "grow-ungranted" => {
            let mut memory = GrowingMemory::compile();
            let _sealed = locked.seal();
            assert!(matches!(call(), Call::Module { .. }));
            put(&Event::Ready.encode());
            let Call::Step { room, .. } = call() else {
                panic!("the zone's call after Ready is a step");
            };
            let held = memory.grow_to_refusal((mode == "grow").then_some(room));
            // What an engine process allocates beside its instance once the heap is at its wall: a reply copied
            // out of its frame, say. Under the control nothing is left, and the refused allocation aborts.
            let reply = vec![1u8; 64 << 20];
            std::hint::black_box(&reply);
            put(&Event::I32(i32::try_from(held >> 20).expect("a small heap")).encode());
            assert_eq!(call(), Call::Teardown);
            put(&Event::Unit.encode());
            std::process::exit(0);
        }
        m if m.starts_with("spill-other:") => {
            let key: u64 = m["spill-other:".len()..].parse().expect("a key");
            assert!(matches!(call(), Call::Module { .. }));
            put(&Event::Ready.encode());
            assert!(matches!(call(), Call::Step { .. }));
            put(&Event::SpillRead {
                key,
                off: 0,
                len: 4,
            }
            .encode());
            let read = call();
            put(&Event::I32(i32::from(read == Call::SpillBytes(None))).encode());
            assert_eq!(call(), Call::Teardown);
            put(&Event::Unit.encode());
            std::process::exit(0);
        }
        m => panic!("no stand-in mode {m}"),
    }
    std::thread::sleep(Duration::from_secs(3600));
    panic!("a stand-in slept an hour");
}

fn spawn(pump: &Pump, mode: &str) -> EngineProcess {
    spawn_with(pump, mode, None)
}

fn spawn_with(pump: &Pump, mode: &str, code: Option<&CodeFile>) -> EngineProcess {
    let me = std::env::current_exe().expect("this binary's path");
    EngineProcess::spawn_program_for_test(
        pump,
        &me,
        &[
            OsStr::new("engine_process_ends"),
            OsStr::new(MODE),
            OsStr::new(mode),
        ],
        code,
    )
    .unwrap_or_else(|r| panic!("{}", r.0))
}

/// A stand-in's conversation read straight from the pump: its `Output` records' bytes, and how it ended.
fn records_and_end(pump: &Pump, mode: &str) -> (String, Exit) {
    let (zone, child) = apiclient_sandbox::channel();
    let me = std::env::current_exe().expect("this binary's path");
    let s = Sandboxed::spawn(Spec {
        role: Role::Engine,
        program: &me,
        args: &[
            OsStr::new("engine_process_ends"),
            OsStr::new(MODE),
            OsStr::new(mode),
        ],
        env: &[],
        read: &[],
        code: None,
        channel: child,
        priority: Priority::UserBlocking,
    })
    .unwrap_or_else(|r| panic!("{}", r.0));
    let mut peer = pump.add(s, zone);
    let mut frames = frames_from_engine();
    let mut out = String::new();
    loop {
        match peer.next_event() {
            PeerEvent::Bytes(b) => frames.push(&b),
            PeerEvent::Closed => {}
            PeerEvent::Ended(exit) => return (out, exit),
        }
        while let Some(f) = frames.take() {
            match Event::decode(&f.expect("a stand-in's frame")).expect("a stand-in's event") {
                Event::Output { bytes, .. } => out.push_str(&String::from_utf8_lossy(&bytes)),
                e => panic!("a DFAIL stand-in sent {e:?}"),
            }
        }
    }
}

/// An instance whose process may commit little meets the zone's grant before the limit: a stand-in that grows its
/// memory until it is refused, under the grant its step carried, holds some of it and still allocates beside it,
/// steps and tears down. The control grows with no grant, so the OS's limit is what refuses it, and its next
/// allocation ends the process: a frontier that paged only there would read as a crash.
#[cfg(any(target_os = "linux", windows))]
fn grant_under_the_process_limit(pump: &Pump) {
    const LIMIT: u64 = 512 << 20;
    let me = std::env::current_exe().expect("this binary's path");
    let start = |mode: &str| {
        let args = [
            OsStr::new("engine_process_ends"),
            OsStr::new(MODE),
            OsStr::new(mode),
        ];
        EngineProcess::spawn_program_within_for_test(pump, &me, &args, LIMIT)
            .unwrap_or_else(|r| panic!("{}", r.0))
    };
    let mut granted = start("grow");
    let held = granted
        .qjs_step()
        .expect("a stand-in under the zone's grant steps");
    assert!(
        held > 1 && (held as u64) < LIMIT >> 20,
        "a stand-in of a {LIMIT}-byte process grew to {held} MiB"
    );
    assert_eq!(granted.qjs_teardown(), Ok(()));
    let why = failure(start("grow-ungranted").qjs_step());
    assert!(why.contains("ended: Terminated"), "{why}");
}

fn failure(r: Result<i32, EngineFailure>) -> String {
    match r {
        Err(EngineFailure(why)) => why,
        Ok(v) => panic!("a broken stand-in answered {v}"),
    }
}

/// What this process may hold at once (`Bounded`), past the longest answer the zone takes and its copies.
const ZONE_MOST: usize = 1 << 30;

/// This process's memory, of which it is given no more than ZONE_MOST: an engine that fills the zone ends this test and
/// takes nothing from the machine's other work.
struct Bounded(AtomicUsize);

// SAFETY: every block is the system allocator's, asked for and given back as it was.
unsafe impl GlobalAlloc for Bounded {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if self.0.fetch_add(l.size(), Relaxed) + l.size() > ZONE_MOST {
            return std::ptr::null_mut();
        }
        // SAFETY: the caller's.
        unsafe { System.alloc(l) }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        self.0.fetch_sub(l.size(), Relaxed);
        // SAFETY: the caller's.
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static MEMORY: Bounded = Bounded(AtomicUsize::new(0));

/// Engine processes that send the zone more than it takes: each fails by itself, the zone goes on within ZONE_MOST, and
/// one the zone stopped reading is still read again, ended and reaped.
fn fill_the_zone(pump: &Pump) {
    let failed = |why: String, what: &str| {
        assert!(
            why.contains(what) && why.contains("(the zone shut the engine process down"),
            "{why}"
        );
    };
    let t = Instant::now();
    failed(failure(spawn(pump, "torrent").qjs_step()), "over the");
    failed(failure(spawn(pump, "asker").qjs_step()), "asked again");
    let pages = spawn(pump, "pages").qjs_result_document();
    failed(pages.expect_err("a document without end").0, "no end");
    assert!(t.elapsed() < 10 * END_GRACE, "{:?}", t.elapsed());

    // While the zone waits for another process, one sends messages nobody asked for and one the longest answer there is.
    // Neither is read past what the zone has room for, and the answer arrives whole once its driver takes it.
    let flood = spawn(pump, "flood");
    let mut longest = spawn(pump, "longest");
    longest.send_ahead(0).expect("a process that is there");
    let mut late = spawn(pump, "late");
    assert_eq!(late.qjs_step(), Ok(7));
    let held = MEMORY.0.load(Relaxed);
    assert!(
        held < 32 << 20,
        "the zone holds {held} bytes of two processes"
    );
    assert_eq!(late.qjs_teardown(), Ok(()));
    let id = longest.peer_id().expect("a live process");
    let answered = loop {
        match pump.next_any(None) {
            Some(Next::Peer(peer, ev)) if peer == id => match longest.ahead_event(ev) {
                Ok(None) => {}
                Ok(Some(a)) => break format!("{a:?}"),
                Err(e) => break e.0,
            },
            Some(_) => {}
            None => panic!("no process is left"),
        }
    };
    assert!(answered.contains("no end of its lines"), "{answered}");

    // The zone quits with one that is full and waits in its write.
    let t = Instant::now();
    drop((flood, longest));
    let mut honest = spawn(pump, "honest");
    assert_eq!(honest.qjs_step(), Ok(7));
    assert_eq!(honest.qjs_teardown(), Ok(()));
    assert!(t.elapsed() < END_GRACE, "{:?}", t.elapsed());
    let own = Pump::new();
    let flood = spawn(&own, "flood");
    let mut late = spawn(&own, "late");
    assert_eq!(late.qjs_step(), Ok(7));
    let t = Instant::now();
    drop((late, flood, own));
    assert!(t.elapsed() < END_GRACE, "{:?}", t.elapsed());
}

fn main() {
    apiclient_sandbox::enter_reaper_if_requested();
    apiclient_check::install();
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 3 && args[1] == MODE {
        stand_in(&args[2]);
    }
    let pump = Pump::new();

    // The control: an honest stand-in's step and teardown.
    let mut honest = spawn(&pump, "honest");
    assert_eq!(honest.qjs_step(), Ok(7));
    assert_eq!(honest.qjs_teardown(), Ok(()));

    // A process that closed its channel and spins is killed once its grace runs out.
    let t = Instant::now();
    let why = failure(spawn(&pump, "close-spin").qjs_step());
    assert!(
        why.contains("closed its channel") && why.ends_with("(the engine process ended: Killed)"),
        "{why}"
    );
    assert!(t.elapsed() >= END_GRACE, "killed before its grace: {why}");

    // An oversized or malformed frame kills the process at once, without the grace.
    for (mode, what) in [
        ("oversized", "over the"),
        ("malformed", "malformed message"),
    ] {
        let t = Instant::now();
        let why = failure(spawn(&pump, mode).qjs_step());
        assert!(
            why.contains(what)
                && why.ends_with("(the zone shut the engine process down; it ended: Killed)"),
            "{mode}: {why}"
        );
        assert!(t.elapsed() < END_GRACE, "{mode} waited for a grace: {why}");
    }

    fill_the_zone(&pump);

    // A process that never answers its module holds no other instance.
    let silent = spawn(&pump, "silent");
    let mut honest = spawn(&pump, "honest");
    assert_eq!(honest.qjs_step(), Ok(7));
    assert_eq!(honest.qjs_teardown(), Ok(()));
    drop(silent);

    // An engine process holds its code open and writes none of it, and a step that asks for room is answered inside it. macOS
    // hands no file over (macos/code_file.rs).
    #[cfg(not(target_os = "macos"))]
    {
        let code = CodeFile::of(b"code").expect("a code file");
        let mut held = spawn_with(&pump, "code", Some(&code));
        assert_eq!(held.qjs_step(), Ok(1));
        assert_eq!(held.qjs_teardown(), Ok(()));
    }

    // A sealed engine process's DFAIL reaches the zone as its record and ends as the abort it is. The
    // control seals without routing its records: on Linux its panic's write to stderr is refused by the
    // allowlist (the failure the routing fixed); on Windows it has no stderr and on macOS its stderr is
    // /dev/null, and it ends with no record.
    let (armed, armed_end) = records_and_end(&pump, "dfail-sealed");
    assert!(
        armed.contains("\"phase\":\"assert\"") && armed.contains("a sealed stand-in's DFAIL"),
        "the sealed DFAIL's record did not reach the zone: {armed:?}"
    );
    assert_eq!(armed_end, apiclient_sandbox::abort_exit(), "{armed}");
    let (control, control_end) = records_and_end(&pump, "dfail-unrouted");
    assert!(
        control.is_empty(),
        "an unrouted DFAIL reached the zone: {control:?}"
    );
    // Linux's allowlist kills the unrouted panic's write to stderr; on Windows and macOS the panic's write
    // reaches no reader, and it ends the stand-in as a test target's unwinding panic does, with Rust's exit
    // status 101.
    let unrouted = if cfg!(target_os = "linux") {
        apiclient_sandbox::policy_kill()
    } else {
        Exit::Code(101)
    };
    assert_eq!(control_end, unrouted, "{control}");
    // An instance names only its own disk tier: it reads back the blob it wrote (the control), and another
    // instance asking for that key is refused.
    let mut own = spawn(&pump, "spill-own");
    let key = own.qjs_step().expect("the spilling stand-in's write step");
    assert!(key > 0, "the zone refused a stand-in's first blob");
    assert_eq!(
        own.qjs_step(),
        Ok(1),
        "an instance could not read its own blob"
    );
    let mut other = spawn(&pump, &format!("spill-other:{key}"));
    assert_eq!(
        other.qjs_step(),
        Ok(1),
        "an instance read another instance's blob"
    );
    assert_eq!(other.qjs_teardown(), Ok(()));
    assert_eq!(own.qjs_teardown(), Ok(()));
    // A sealed engine thread whose malloc arena shrinks, as an instance's does at its teardown after a park,
    // ends as a clean exit: on Linux glibc's first shrink opens /proc/sys/vm/overcommit_memory, which the
    // allowlist answers EPERM rather than killing the process.
    let (out, end) = records_and_end(&pump, "arena-trim");
    assert_eq!(end, Exit::Code(0), "the arena stand-in: {out:?}");
    // One the zone waits for in place, and which never answers, does not keep the person from quitting. The control is the
    // honest one above, which nothing hurries.
    let mut mute = spawn(&pump, "silent");
    apiclient_sandbox::platform::arm_stop_request();
    let quit = std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(500));
        apiclient_sandbox::platform::raise_close_request();
    });
    let t = Instant::now();
    let why = failure(mute.qjs_step());
    quit.join().expect("the person's quit");
    assert!(
        why.contains("said nothing for 10s of the browser's end"),
        "{why}"
    );
    assert!(t.elapsed() < Duration::from_secs(15), "{:?}", t.elapsed());
    #[cfg(any(target_os = "linux", windows))]
    grant_under_the_process_limit(&pump);
    println!("engine_process_ends: every row holds");
}
