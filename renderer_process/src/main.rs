//! The renderer process (docs/renderer-design.md §12): it seals itself, and then solves the documents that the zone sends. One
//! thread reads the channel; this one runs the documents and says what comes of them. It ends where the channel does.

mod document;
mod faces;
mod records;
mod requests;
mod visit;

use apiclient_messages::{Document as Number, Reader, Str, ToHost, ToRenderer, frame};
use apiclient_sandbox::{Channel, Role, lockdown};
use document::{Document, gap};
use renderer_faces::Shared;
use renderer_solver::Came;
use requests::Requests;
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::process::exit;
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, Sender, channel};

/// Work of one turn, behind which the messages that came are taken. It is as small as the solver's own tests use, since a turn
/// costs little and a message waits for no more than one.
const QUANTUM: u32 = 1000;

static CHANNEL: OnceLock<Channel> = OnceLock::new();

/// Sends a message. The zone is gone where that fails, and so is this process's work.
fn say(message: &ToHost) {
    let mut channel = CHANNEL.get().expect("it is set before anything runs");
    if channel.write_all(&frame(message)).is_err() {
        exit(1);
    }
}

/// States a failed check to the zone, which reads no output of a sealed process.
fn crashed(panic: &std::panic::PanicHookInfo<'_>) {
    say(&ToHost::Crashed {
        what: Str::cut(&panic.to_string()),
    });
    std::process::abort();
}

fn listen(to: &Sender<ToRenderer>) {
    let mut channel = CHANNEL.get().expect("it is set before anything runs");
    let mut reader = Reader::default();
    let mut bytes = vec![0; 64 * 1024];
    loop {
        let count = channel.read(&mut bytes).expect("the channel is read");
        if count == 0 {
            exit(0);
        }
        reader.push(&bytes[..count]);
        while let Some(message) = reader.take().expect("the zone sends messages") {
            to.send(message)
                .expect("the documents' thread never ends first");
        }
    }
}

fn run(from: &Receiver<ToRenderer>) -> ! {
    let store = renderer_page::store();
    let mut documents: HashMap<Number, Document<'_>> = HashMap::new();
    // Those that do not rest, the next first.
    let mut running: VecDeque<Number> = VecDeque::new();
    let mut requests = Requests::default();
    // One for all documents: which font the machine has is the same for each path of each.
    let faces = Shared::default();
    loop {
        let next = if running.is_empty() {
            Some(from.recv().expect("the listener ends the process"))
        } else {
            from.try_recv().ok()
        };
        match next {
            Some(ToRenderer::Commit { document, work }) => {
                let was = documents.insert(document, Document::new(work));
                assert!(was.is_none(), "{document:?} was committed twice");
            }
            Some(ToRenderer::Opens {
                document,
                bytes,
                last,
            }) => {
                let of = documents.get_mut(&document);
                of.expect("it was committed").opens(&bytes, last);
            }
            Some(ToRenderer::Body {
                document,
                bytes,
                last,
            }) => {
                let of = documents.get_mut(&document);
                of.expect("it was committed")
                    .body(&store, &faces, &bytes, last);
                if last {
                    running.push_back(document);
                }
            }
            Some(ToRenderer::Solve { document, work }) => {
                let of = documents.get_mut(&document);
                of.expect("it was committed").solve(work);
                running.push_back(document);
            }
            Some(message) => {
                let Some(message) = faces::hear(&mut faces.table(), message) else {
                    for (document, of) in &mut documents {
                        if of.goes_on() {
                            running.push_back(*document);
                        }
                    }
                    continue;
                };
                if let Some((document, number, came)) = requests.hear(message) {
                    let of = documents.get_mut(&document).expect("it was committed");
                    let was = of.runs;
                    of.came(number, came);
                    if of.runs && !was {
                        running.push_back(document);
                    }
                }
            }
            None => {
                let document = running.pop_front().expect("one runs");
                let of = documents.get_mut(&document).expect("it was committed");
                let waits = of.turn(QUANTUM, &mut |said| say(&said.of(document)));
                // Each request behind what the page did before it: a cookie that it set, or an address that it took.
                let asks = of.asks();
                let mut did = of.did().into_iter();
                let mut done = 0;
                let mut say_did = |did| records::said(document, did).iter().for_each(say);
                for ask in asks {
                    did.by_ref().take(ask.behind - done).for_each(&mut say_did);
                    done = ask.behind;
                    match requests.ask(document, &ask) {
                        Some(messages) => messages.iter().for_each(say),
                        None => {
                            say(&gap("a request that no message holds").of(document));
                            of.came(ask.number, Came::Unsent);
                        }
                    }
                }
                did.for_each(say_did);
                faces::asks(&mut faces.table()).iter().for_each(say);
                // Behind the requests, whose numbers they name.
                let (records, sightings) = of.records();
                let records = records.iter().map(|of| {
                    let asked = of
                        .asked
                        .and_then(|number| requests.number(document, number));
                    records::record(of, asked)
                });
                let sightings = sightings.iter().map(records::sighting);
                let findings = of.findings();
                let findings = findings.iter().map(records::finding);
                for long in records.chain(sightings).chain(findings) {
                    records::said(document, long).iter().for_each(say);
                }
                if of.runs {
                    running.push_back(document);
                } else if of.rests(&waits) {
                    say(&ToHost::Resting { document, waits });
                }
            }
        }
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        let revision = option_env!("APICLIENT_REVISION").unwrap_or("unknown");
        println!("apiclient-renderer-process {revision}");
        return;
    }
    let mut locked = lockdown(Role::Renderer, &[]);
    assert!(CHANNEL.set(locked.channel()).is_ok(), "it is set once");
    std::panic::set_hook(Box::new(crashed));
    let (to, from) = channel();
    let (up, is_up) = channel();
    std::thread::spawn(move || {
        up.send(()).expect("the main thread waits for it");
        listen(&to);
    });
    // A sealed process makes no thread, and a thread that starts calls what a sealed one may not.
    is_up.recv().expect("the listener starts");
    locked.seal();
    run(&from)
}
