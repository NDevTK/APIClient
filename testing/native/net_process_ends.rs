//! The zone against network processes that break the conversation: one that closes its channel and sleeps
//! fails the send that was out and ends within the pump's bound, and one that never answers holds no other
//! network process. A stand-in that answers two sends in the reverse of their order is taken at its word, each
//! answer completing its own send. The control is an honest stand-in that acknowledges a test endpoint and exits
//! when its channel closes. The stand-ins are this binary, started in the network role.
//!
//!   cargo test --profile host-dev -p apiclient-net --test net_process_ends

use std::ffi::OsStr;
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use apiclient_net::protocol::{FromProcess, LEN_BYTES, MAX_PAYLOAD, ToProcess};
use apiclient_net::{NetProcess, Request, SendError};
use apiclient_sandbox::frame::FrameReader;
use apiclient_sandbox::pump::Pump;
use apiclient_sandbox::{END_GRACE, Exit, Role, lockdown};

const MODE: &str = "--stand-in";

/// The CA bundle the stand-ins are started with: a file this test writes, which the spawner grants them.
fn ca_bundle() -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "apiclient-net-process-ends-{}.pem",
        std::process::id()
    ))
}

/// A stand-in, started as `<me> --ca-bundle <ca> --stand-in <mode>`.
fn stand_in(ca: &str, mode: &str) -> ! {
    let mut locked = lockdown(Role::Network, &[Path::new(ca)]);
    let chan = locked.channel();
    match mode {
        "close-sleep" => chan.close(),
        "silent" => {}
        "reorder" => {
            let mut frames = FrameReader::new(&chan, LEN_BYTES, MAX_PAYLOAD as u64);
            let mut ids = Vec::new();
            while ids.len() < 2 {
                let p = frames
                    .read_frame()
                    .expect("the zone's channel reads")
                    .expect("the zone sends two sends")
                    .expect("well formed");
                let ToProcess::Send { id, .. } = ToProcess::decode(&p).expect("a message decodes")
                else {
                    panic!("the reordering stand-in takes sends only");
                };
                ids.push(id);
            }
            for id in ids.into_iter().rev() {
                let error = SendError::Network(format!("stand-in answer {id}"));
                (&chan)
                    .write_all(&FromProcess::Error { id, error }.encode())
                    .expect("the zone's channel writes");
            }
            while frames
                .read_frame()
                .expect("the zone's channel reads")
                .is_some()
            {}
            std::process::exit(0);
        }
        "honest" => {
            let mut frames = FrameReader::new(&chan, LEN_BYTES, MAX_PAYLOAD as u64);
            while let Some(p) = frames.read_frame().expect("the zone's channel reads") {
                let p = p.expect("well formed");
                let ToProcess::TestEndpoint { id, .. } =
                    ToProcess::decode(&p).expect("a message decodes")
                else {
                    panic!("the honest stand-in takes test endpoints only");
                };
                (&chan)
                    .write_all(&FromProcess::TestEndpointSet { id }.encode())
                    .expect("the zone's channel writes");
            }
            std::process::exit(0);
        }
        m => panic!("no stand-in mode {m}"),
    }
    std::thread::sleep(Duration::from_secs(3600));
    panic!("a stand-in slept an hour");
}

fn spawn(pump: &Pump, mode: &str) -> NetProcess {
    let me = std::env::current_exe().expect("this binary's path");
    NetProcess::spawn_with_args_for_test(
        pump,
        &me,
        &ca_bundle(),
        &[OsStr::new(MODE), OsStr::new(mode)],
    )
    .unwrap_or_else(|r| panic!("{}", r.0))
}

fn main() {
    apiclient_sandbox::enter_reaper_if_requested();
    apiclient_check::install();
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 5 && args[3] == MODE {
        stand_in(&args[2], &args[4]);
    }
    std::fs::write(ca_bundle(), b"").expect("the stand-ins' CA bundle");
    let pump = Pump::new();

    // The control: an honest stand-in acknowledges an endpoint and exits once its channel closes.
    let mut honest = spawn(&pump, "honest");
    honest.endpoint_for_test("p", "a:1:127.0.0.1");
    assert_eq!(honest.finish(), Exit::Code(0));

    // A process that closed its channel and sleeps fails the send, and is killed once its grace runs out.
    let t = Instant::now();
    let request = Request {
        method: "GET".into(),
        url: "https://example.com/".into(),
        headers: vec![],
        body: None,
        priority_weight: 220,
    };
    let mut closed = spawn(&pump, "close-sleep");
    let id = closed
        .issue("https://example.com", &request)
        .expect("a live process takes a send");
    let done = closed.next_answers();
    assert!(
        done.len() == 1 && done[0].0 == id,
        "the one send out is answered"
    );
    match done.into_iter().next().expect("one answer").1 {
        Err(SendError::Network(why)) => assert!(
            why.starts_with("the network process ended")
                && why.ends_with("(the network process ended: Killed)"),
            "{why}"
        ),
        r => panic!("a closed network process answered {r:?}"),
    }
    assert!(t.elapsed() >= END_GRACE, "killed before its grace");

    // Answers arriving in the reverse of the sends' order each complete their own send.
    let mut reorder = spawn(&pump, "reorder");
    let first = reorder
        .issue("p", &request)
        .expect("a live process takes a send");
    let second = reorder
        .issue("p", &request)
        .expect("a live process takes a send");
    let mut order = Vec::new();
    while reorder.outstanding() > 0 {
        for (id, a) in reorder.next_answers() {
            assert_eq!(a, Err(SendError::Network(format!("stand-in answer {id}"))));
            order.push(id);
        }
    }
    assert_eq!(order, [second, first]);
    assert_eq!(reorder.finish(), Exit::Code(0));

    // A process that never answers holds no other network process.
    let silent = spawn(&pump, "silent");
    let mut honest = spawn(&pump, "honest");
    honest.endpoint_for_test("p", "a:1:127.0.0.1");
    assert_eq!(honest.finish(), Exit::Code(0));
    drop(silent);
    std::fs::remove_file(ca_bundle()).expect("removing the stand-ins' CA bundle");
    println!("net_process_ends: every row holds");
}
