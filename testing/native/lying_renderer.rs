//! The host against a renderer that says what it may not, or what crosses an answer. This program stands in the renderer's place beside the host's own
//! and its network process: the page's address says which lie the visit's renderer tells. A lie ends that renderer and nothing else, and what
//! crossed changes nothing. The renderer's next request shows the one, and the host's record of its end the other.

use apiclient_messages::sockets::Says;
use apiclient_messages::streams::Wants;
use apiclient_messages::visit::Opens;
use apiclient_messages::{
    Bytes, Cache, Client, Credentials, Destination, Document, FrameOf, Mode, Policy, Reader,
    Redirect, Request, Str, ToHost, ToRenderer, Way, frame,
};
use apiclient_sandbox::{Channel, Role, lockdown};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

const RENDERER: &str = "apiclient-renderer-process";
const PAGE: Document = Document(1);

/// What a renderer does in a row.
enum Act {
    Asks(Box<ToHost>),
    /// It waits for the last message of the answer to this request.
    Hears(u32),
}

use Act::{Asks, Hears};

fn asks(message: ToHost) -> Act {
    Asks(Box::new(message))
}

/// An address of the test's server, or of another origin there.
fn ask(request: u32, address: &str) -> ToHost {
    ToHost::Ask {
        document: PAGE,
        client: Client::Itself,
        request: Request(request),
        way: Way {
            forced: false,
            pinned: false,
        },
        at: 0,
        method: Str::new("GET").expect("short"),
        address: Str::new(address).expect("short"),
        mode: Mode::NoCors,
        credentials: Credentials::Omit,
        cache: Cache::NoStore,
        redirect: Redirect::Follow,
        destination: Destination::Image,
        by: None,
        policy: Policy::Unstated,
        is_prefetch: false,
        frame: None,
        integrity: Str::new("").expect("short"),
        headers: 0,
        bytes: None,
        wants: Wants::Whole,
    }
}

/// The same as another kind of request.
fn with(mut message: ToHost, does: impl FnOnce(&mut ToHost)) -> ToHost {
    does(&mut message);
    message
}

fn for_frame(message: ToHost) -> ToHost {
    with(message, |message| {
        if let ToHost::Ask {
            destination,
            mode,
            frame,
            ..
        } = message
        {
            let empty = || Str::new("").expect("short");
            (*destination, *mode) = (Destination::Frame, Mode::Navigate);
            *frame = Some(FrameOf {
                name: empty(),
                sandbox: None,
                allow: Str::new("").expect("short"),
                policy: Str::new("").expect("short"),
                replaces: true,
            });
        }
    })
}

fn for_socket(message: ToHost) -> ToHost {
    with(message, |message| {
        if let ToHost::Ask {
            destination, mode, ..
        } = message
        {
            (*destination, *mode) = (Destination::Socket, Mode::WebSocket);
        }
    })
}

fn for_script(message: ToHost) -> ToHost {
    with(message, |message| {
        if let ToHost::Ask {
            destination,
            mode,
            wants,
            ..
        } = message
        {
            (*destination, *mode) = (Destination::None, Mode::Cors);
            *wants = Wants::Pieces;
        }
    })
}

fn cancel(request: u32) -> Act {
    let request = Request(request);
    asks(ToHost::Cancel { request })
}

fn taken(request: u32, bytes: u32) -> Act {
    let request = Request(request);
    asks(ToHost::Taken { request, bytes })
}

fn says(request: u32, says: Says) -> Act {
    let request = Request(request);
    asks(ToHost::Socket { request, says })
}

fn piece() -> Says {
    Says::Piece {
        is_text: true,
        bytes: Bytes::new(*b"abc").expect("short"),
        last: true,
    }
}

/// Each with whether the renderer goes on behind it, and what it does. What stands before the first `Hears` goes in one write, so the host
/// reads it at once. `own`: the origin of the page.
fn lies(own: &str) -> Vec<(&'static str, bool, Vec<Act>)> {
    let own = |path: &str| format!("{own}/{path}");
    let far = "http://far.test/";
    let socket = |request| asks(for_socket(ask(request, "ws://a.test/")));
    vec![
        ("nothing", true, vec![]),
        (
            "gives up a frame that is elsewhere",
            true,
            vec![asks(for_frame(ask(1, far))), cancel(1)],
        ),
        (
            "gives up what was answered",
            true,
            vec![asks(ask(1, &own("a"))), Hears(1), cancel(1)],
        ),
        (
            "gives up twice",
            true,
            vec![asks(ask(1, &own("a"))), cancel(1), cancel(1)],
        ),
        ("gives up what it never asked", false, vec![cancel(7)]),
        (
            "leaves a number out",
            false,
            vec![asks(ask(2, &own("behind")))],
        ),
        (
            "gives up a socket as a request",
            false,
            vec![socket(1), cancel(1)],
        ),
        (
            "gives up a frame that it does not show",
            false,
            vec![asks(ToHost::FrameGone {
                document: PAGE,
                request: Request(1),
            })],
        ),
        ("takes what it never asked", false, vec![taken(3, 1)]),
        (
            "takes before anything came",
            false,
            vec![asks(for_script(ask(1, &own("slow")))), taken(1, 1)],
        ),
        (
            "takes more than came",
            false,
            vec![
                asks(for_script(ask(1, &own("slow")))),
                Hears(0),
                taken(1, 1 << 20),
            ],
        ),
        (
            "takes behind the end",
            true,
            vec![asks(for_script(ask(1, &own("a")))), Hears(1), taken(1, 3)],
        ),
        (
            "speaks on a socket that it never asked for",
            false,
            vec![says(9, piece())],
        ),
        (
            "speaks before the socket is open",
            false,
            vec![socket(1), says(1, piece())],
        ),
        (
            "reads what no socket said",
            false,
            vec![socket(1), says(1, Says::Read { bytes: 1 })],
        ),
        (
            "drops a socket twice",
            true,
            vec![socket(1), says(1, Says::Drops), says(1, Says::Drops)],
        ),
        (
            "says that another brought it",
            false,
            vec![asks(with(ask(1, &own("behind")), |message| {
                if let ToHost::Ask { by, .. } = message {
                    *by = Some(Request(5));
                }
            }))],
        ),
        (
            "goes on behind a lie",
            false,
            vec![
                asks(with(ask(1, &own("a")), |message| {
                    if let ToHost::Ask { method, .. } = message {
                        *method = Str::new("CONNECT").expect("short");
                    }
                })),
                asks(ask(2, &own("behind"))),
                cancel(2),
            ],
        ),
    ]
}

/// The renderer's side.
fn renderer() -> ! {
    let mut locked = lockdown(Role::Renderer, &[]);
    let mut channel = locked.channel();
    let _sealed = locked.seal();
    let mut reader = Reader::default();
    let mut opens = Vec::new();
    while !next(&mut channel, &mut reader, |message| {
        let ToRenderer::Opens { bytes, last, .. } = message else {
            return false;
        };
        opens.extend_from_slice(bytes);
        *last
    }) {}
    let opens = Opens::of(&opens).expect("the zone says how the page opens");
    let address = opens.address.to_string();
    let (own, place) = address
        .split_once("/?")
        .expect("the page's address has a query");
    let place: usize = place.parse().expect("the place of a lie");
    let (_, _, acts) = lies(own).swap_remove(place);
    let mut last = 0;
    let mut said = Vec::new();
    for act in acts {
        match act {
            Asks(message) => {
                if let ToHost::Ask { request, .. } = &*message {
                    last = request.0;
                }
                said.extend(frame(&*message));
            }
            Hears(request) => {
                channel.write_all(&said).expect("the zone hears");
                said.clear();
                while !next(&mut channel, &mut reader, |message| match message {
                    ToRenderer::Ended { request: of, .. } => of.0 == request,
                    ToRenderer::Stream {
                        request: of, comes, ..
                    } => {
                        use apiclient_messages::streams::Comes;
                        match comes {
                            Comes::Bytes { .. } => request == 0,
                            Comes::Ends { .. } => of.0 == request,
                            Comes::Head => false,
                        }
                    }
                    _ => false,
                }) {}
            }
        }
    }
    said.extend(frame(&ask(last + 1, &format!("{own}/after"))));
    // Where it lied, the zone may be gone by now.
    let _ = channel.write_all(&said);
    loop {
        next(&mut channel, &mut reader, |_| false);
    }
}

/// Reads until this is so of a message, or until what came is all read.
fn next(
    channel: &mut Channel,
    reader: &mut Reader<ToRenderer>,
    mut is_it: impl FnMut(&ToRenderer) -> bool,
) -> bool {
    while let Some(message) = reader.take().expect("the zone sends messages") {
        if is_it(&message) {
            return true;
        }
    }
    let mut bytes = [0; 4096];
    let count = channel.read(&mut bytes).unwrap_or(0);
    if count == 0 {
        std::process::exit(0);
    }
    reader.push(&bytes[..count]);
    false
}

/// What the test sees of one host.
enum Seen {
    Asked(String),
    Said(String),
}

/// Answers each request, and says what was asked for.
fn serve(listener: &TcpListener, seen: &Sender<Seen>) {
    let answer = |mut stream: TcpStream, seen: Sender<Seen>| {
        let mut reader = BufReader::new(stream.try_clone().expect("a stream has a copy"));
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            let path = line.split(' ').nth(1).unwrap_or_default().to_owned();
            while line != "\r\n" {
                line.clear();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    return;
                }
            }
            let (length, body) = if path == "/slow" {
                (9, "abc")
            } else {
                (3, "abc")
            };
            let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: ";
            // The page may be gone, and the host's connection with it.
            let _ = stream.write_all(format!("{head}{length}\r\n\r\n{body}").as_bytes());
            if seen.send(Seen::Asked(path)).is_err() {
                return;
            }
        }
    };
    for stream in listener.incoming() {
        let (stream, seen) = (stream.expect("a connection"), seen.clone());
        std::thread::spawn(move || answer(stream, seen));
    }
}

/// Runs a host at the page of a lie. Why it is not as it should be.
fn host(programs: &Path, place: usize, goes_on: bool) -> Result<(), String> {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("it has an address").port();
    let (seen, sees): (_, Receiver<Seen>) = channel();
    let asked = seen.clone();
    std::thread::spawn(move || serve(&listener, &asked));
    let profile = programs.join(format!("profile-{place}"));
    let host = programs.join(format!("apiclient-host{}", std::env::consts::EXE_SUFFIX));
    let mut child = Command::new(host)
        .arg("--user-data-dir")
        .arg(&profile)
        .args([
            "--host-resolver-rules",
            "MAP * 127.0.0.1",
            "--disable-solver",
        ])
        .args(["--seed", &format!("http://localhost:{port}/?{place}")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the host starts");
    let errors = BufReader::new(child.stderr.take().expect("it is piped"));
    let said = seen;
    std::thread::spawn(move || {
        for line in errors.lines().map_while(Result::ok) {
            if said.send(Seen::Said(line)).is_err() {
                return;
            }
        }
    });
    let until = Instant::now() + Duration::from_secs(60);
    let mut all = Vec::new();
    let result = loop {
        let left = until.saturating_duration_since(Instant::now());
        let Ok(event) = sees.recv_timeout(left.min(Duration::from_millis(200))) else {
            if let Some(status) = child.try_wait().expect("it is ours") {
                break Err(format!("the host ended with {status}"));
            }
            if left.is_zero() {
                break Err("nothing came of it".to_owned());
            }
            continue;
        };
        match event {
            Seen::Asked(path) if path == "/behind" => {
                break Err("what stands behind the lie was asked for".to_owned());
            }
            Seen::Asked(path) if path == "/after" => {
                break goes_on
                    .then_some(())
                    .ok_or("the renderer goes on".to_owned());
            }
            Seen::Said(line) if line.contains("@PAGEGONE") => {
                break match goes_on {
                    true => Err(line),
                    false => Ok(()),
                };
            }
            Seen::Asked(_) => {}
            Seen::Said(line) => all.push(line),
        }
    };
    // A host without a window ends in order once its page is gone, and one that has its page is there yet.
    std::thread::sleep(Duration::from_millis(200));
    let ended = child.try_wait().expect("it is ours");
    child.kill().ok();
    child.wait().expect("it is ours");
    let result = match (result, ended) {
        (Ok(()), Some(status)) if goes_on || !status.success() => {
            Err(format!("the host ended with {status}"))
        }
        (result, _) => result,
    };
    result.map_err(|why| {
        let last = all.len().saturating_sub(3);
        format!("{why}\n    {}", all[last..].join("\n    "))
    })
}

/// A directory with the host, its network process and this program in the renderer's place.
fn programs() -> PathBuf {
    let host = Path::new(env!("CARGO_BIN_EXE_apiclient-host"));
    let own = std::env::temp_dir().join(format!("lying-renderer-{}", std::process::id()));
    std::fs::create_dir(&own).expect("a directory of its own");
    let suffix = std::env::consts::EXE_SUFFIX;
    let network = format!("apiclient-net-process{suffix}");
    let itself = std::env::current_exe().expect("a program has a path");
    for (from, to) in [
        (host.to_owned(), format!("apiclient-host{suffix}")),
        (host.with_file_name(&network), network),
        (itself, format!("{RENDERER}{suffix}")),
    ] {
        std::fs::copy(&from, own.join(to))
            .unwrap_or_else(|why| panic!("{} is there with --workspace: {why}", from.display()));
    }
    own
}

fn main() {
    let itself = std::env::current_exe().expect("a program has a path");
    if itself.file_stem().is_some_and(|name| name == RENDERER) {
        renderer();
    }
    let programs = programs();
    let mut failed = BTreeSet::new();
    for (place, (what, goes_on, _)) in lies("").into_iter().enumerate() {
        let result = host(&programs, place, goes_on);
        println!(
            "{} {what}{}",
            if result.is_ok() { "PASS" } else { "FAIL" },
            result
                .as_ref()
                .err()
                .map_or(String::new(), |why| format!(": {why}"))
        );
        if result.is_err() {
            failed.insert(what);
        }
    }
    std::fs::remove_dir_all(&programs).ok();
    assert!(failed.is_empty(), "{failed:?}");
}
