//! Each kind of request that a page can make, crossed with each kind of answer that a server can give, against the whole host. This program stands
//! in the renderer's place: it asks as the renderer of a page does, takes what comes, and has it that each request has one end. The host never ends.
//! The same answers stand in the place of the page itself.
//!
//!   cargo test -p apiclient-host --test every_answer -- [--seed <number>] [--one <number>]

// The others that use it need more of it.
#[allow(dead_code)]
#[path = "hosts.rs"]
mod hosts;

use apiclient_messages::streams::{Comes, Wants};
use apiclient_messages::visit::Opens;
use apiclient_messages::windows::Navigable;
use apiclient_messages::{
    Bytes, Cache, Client, Credentials, Destination, Document, FrameOf, Mode, Paths, Policy, Reader,
    Redirect, Request, Str, ToHost, ToRenderer, VisitIs, Waits, Way, frame,
};
use apiclient_sandbox::{Channel, Role, lockdown};
use hosts::{Asked, Chance, Has, Host, Programs, Seen, Sends, Server, all, enters, is_renderer};
use std::collections::HashSet;
use std::io::{Read, Write};
use std::sync::Arc;
use std::time::Duration;

/// How long the server takes for `/patience`, by which each other request of a page has its end.
const PATIENCE: Duration = Duration::from_secs(20);
const PAGE: Document = Document(1);
/// How many requests one page makes.
const ROW: usize = 200;
/// How many times the kinds of answers are gone through, with other requests each time.
const ROUNDS: usize = 36;

const CORS: &str = "Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: x-a\r\nAccess-Control-Allow-Methods: *\r\n";

/// Every status that says something to a browser, and those that none has.
const STATUSES: [&str; 44] = [
    "000", "001", "099", "100", "101", "102", "103", "199", "200", "201", "203", "204", "205",
    "206", "207", "226", "299", "300", "304", "305", "306", "399", "400", "401", "403", "404",
    "405", "407", "408", "410", "416", "421", "425", "426", "429", "431", "451", "500", "502",
    "503", "504", "599", "600", "999",
];

const REDIRECTS: [&str; 5] = ["301", "302", "303", "307", "308"];

/// Where a redirect goes: OWN and FAR stand for the origins.
const PLACES: [&str; 14] = [
    "",
    "Location: \r\n",
    "Location: /fine\r\n",
    "Location: OWN/fine\r\n",
    "Location: FAR/fine\r\n",
    "Location: FAR/bare\r\n",
    "Location: //a:b@far.test/\r\n",
    "Location: http://[\r\n",
    "Location: data:text/html,a\r\n",
    "Location: about:blank\r\n",
    "Location: file:///etc/passwd\r\n",
    "Location: ws://far.test/\r\n",
    "Location: /again\r\n",
    "Location: /fine\r\nLocation: /bare\r\n",
];

/// Fields beside those of an ordinary answer.
const FIELDS: [&str; 17] = [
    "Content-Type: text/html\r\nX-Content-Type-Options: nosniff\r\n",
    "Content-Type: text/event-stream\r\n",
    "Content-Type: text/javascript; charset=\"\r\n",
    "Content-Type: \r\nContent-Type: a\r\n",
    "Content-Type: image/png\r\nContent-Encoding: gzip\r\n",
    "Content-Encoding: br, zstd\r\n",
    "Cross-Origin-Resource-Policy: same-origin\r\n",
    "Cross-Origin-Opener-Policy: same-origin\r\nCross-Origin-Embedder-Policy: require-corp\r\n",
    "Set-Cookie: a=b\r\nSet-Cookie: \r\nSet-Cookie: =\r\n",
    "Cache-Control: max-age=100\r\nETag: \"a\"\r\nVary: *\r\n",
    "Cache-Control: max-age=0\r\nETag: \"a\"\r\n",
    "Refresh: 0;url=/fine\r\n",
    "Content-Disposition: attachment\r\n",
    "Referrer-Policy: no-referrer, a\r\n",
    "a b: c\r\n",
    ": c\r\n",
    "x: \u{0}\r\n",
];

/// Whole answers that are none, or that break off. Behind each the connection ends.
const BROKEN: [&str; 22] = [
    "",
    "a",
    "HTTP",
    "HTTP/1.1\r\n\r\n",
    "HTTP/1.1 200",
    "HTTP/1.1 200 OK\r\n",
    "HTTP/1.1 200 OK\r\nContent-",
    "HTTP/9.9 200 OK\r\n\r\nabc",
    "HTTP/1.0 200\r\n\r\nabc",
    "HTTP/1.1 2000 OK\r\n\r\nabc",
    "HTTP/1.1 -1 OK\r\n\r\nabc",
    "HTTP/1.1 200 OK\r\n\r\n",
    "HTTP/1.1 200 OK\r\n\r\nabc",
    "HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nabc",
    "HTTP/1.1 200 OK\r\nContent-Length: 9\r\nContent-Length: 3\r\n\r\nabc",
    "HTTP/1.1 200 OK\r\nContent-Length: -1\r\n\r\nabc",
    "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n0\r\n\r\n",
    "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n",
    "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\nabc\r\n",
    "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nffffffffffffffff\r\nabc\r\n",
    "HTTP/1.1 103 Early\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nabc",
    "HTTP/1.1 302 Found\r\nLocation: /fine\r\nContent-Length: 9\r\n\r\nabc",
];

/// How many kinds of answers there are.
const fn count() -> usize {
    STATUSES.len() + REDIRECTS.len() * PLACES.len() + FIELDS.len() + BROKEN.len() + 2
}

/// An answer of a kind, which goes to one of these origins.
fn answer(mut kind: usize, own: &str) -> Sends {
    let whole = |status: &str, fields: &str| {
        let bodiless = matches!(status, "204" | "205" | "304") || status.starts_with('1');
        let (length, body) = if bodiless { (0, "") } else { (3, "abc") };
        let port = own.rsplit(':').next().expect("it has a port");
        let fields = fields
            .replace("OWN", own)
            .replace("FAR", &format!("http://far.test:{port}"));
        Sends {
            bytes: format!(
                "HTTP/1.1 {status} A\r\n{CORS}{fields}Content-Length: {length}\r\n\r\n{body}"
            )
            .into(),
            // Behind these the client waits for another answer.
            closes: status.starts_with('1') || status == "000",
        }
    };
    if kind < STATUSES.len() {
        return whole(STATUSES[kind], "");
    }
    kind -= STATUSES.len();
    if kind < REDIRECTS.len() * PLACES.len() {
        return whole(
            REDIRECTS[kind % REDIRECTS.len()],
            PLACES[kind / REDIRECTS.len()],
        );
    }
    kind -= REDIRECTS.len() * PLACES.len();
    if kind < FIELDS.len() {
        return whole("200", FIELDS[kind]);
    }
    kind -= FIELDS.len();
    if kind < BROKEN.len() {
        return Sends {
            bytes: BROKEN[kind]
                .replacen("\r\n", &format!("\r\n{CORS}"), 1)
                .into(),
            closes: true,
        };
    }
    match kind - BROKEN.len() {
        0 => whole("200", &format!("x-a: {}\r\n", "a".repeat(300 << 10))),
        _ => Sends {
            bytes: [
                format!("HTTP/1.1 200 OK\r\n{CORS}Content-Length: 300000\r\n\r\n").into_bytes(),
                vec![b'a'; 300_000],
            ]
            .concat(),
            closes: false,
        },
    }
}

/// What the server says to a request. A preflight and a socket's handshake have an answer of their kind as well, and one to a HEAD that leaves the
/// connection open has no body.
fn server(own: &str, asked: &Asked) -> Sends {
    let mut sends = to_path(own, &asked.path);
    let head = sends.bytes.windows(4).position(|of| of == b"\r\n\r\n");
    if let ("HEAD", false, Some(head)) = (&asked.method[..], sends.closes, head) {
        sends.bytes.truncate(head + 4);
    }
    sends
}

fn to_path(own: &str, path: &str) -> Sends {
    let mut path = path.trim_start_matches('/').split('/');
    let (first, kind) = (path.next(), path.next());
    match (first, kind.and_then(|kind| kind.parse().ok())) {
        // An address of another cell has it as well, so that one is asked for again.
        (Some("answer"), Some(kind)) => answer(kind, own),
        (Some("again"), _) => answer(STATUSES.len() + 1 + 12 * REDIRECTS.len(), own),
        (Some("patience"), _) => {
            std::thread::sleep(PATIENCE);
            answer(8, own)
        }
        (Some("bare"), _) => Sends {
            bytes: b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nabc".to_vec(),
            closes: false,
        },
        _ => answer(8, own),
    }
}

fn short<const MOST: usize>(text: &str) -> Str<MOST> {
    Str::new(text).expect("it is short")
}

/// The request of a cell: what a page can make, of which those that the answers are crossed with follow from its number.
fn ask(
    cell: usize,
    request: Request,
    origins: [&str; 2],
    seed: u64,
    is_visits: bool,
) -> Vec<ToHost> {
    let mut chance = Chance(seed ^ (cell as u64) << 20);
    let kind = cell % count();
    let round = cell / count();
    let origin = chance.one(&origins);
    let mode = [Mode::SameOrigin, Mode::NoCors, Mode::Cors][round % 3].clone();
    let mut asked = Of {
        mode,
        redirect: [Redirect::Follow, Redirect::Manual, Redirect::Error][round / 3 % 3].clone(),
        wants: [Wants::Whole, Wants::Pieces, Wants::Sniffed, Wants::Whole][round / 9 % 4].clone(),
        destination: chance.one(&[
            Destination::None,
            Destination::None,
            Destination::Script,
            Destination::Style,
            Destination::Image,
            Destination::ImageSet,
            Destination::Font,
            Destination::Json,
            Destination::Text,
            Destination::Track,
            Destination::Audio,
            Destination::Video,
        ]),
        method: chance.one(&["GET", "GET", "HEAD", "POST", "PUT", "a"]),
        cache: chance.one(&[
            Cache::Default,
            Cache::NoStore,
            Cache::Reload,
            Cache::NoCache,
            Cache::ForceCache,
        ]),
        frame: None,
        headers: Vec::new(),
        body: None,
    };
    if asked.wants != Wants::Whole {
        asked.destination = Destination::None;
    }
    // What no page asks for is a lie, which lying_renderer.rs tells.
    match (&asked.destination, &asked.mode) {
        (Destination::None, Mode::NoCors) if matches!(asked.method, "PUT" | "a") => {
            asked.method = "POST";
        }
        (Destination::None, _) => {}
        (Destination::Json | Destination::Text, Mode::NoCors) => {
            (asked.method, asked.mode) = ("GET", Mode::Cors);
        }
        _ => asked.method = "GET",
    }
    if asked.mode == Mode::SameOrigin && chance.below(4) == 0 {
        asked.cache = Cache::OnlyIfCached;
    }
    if !matches!(asked.method, "GET" | "HEAD") {
        asked.body = chance.one(&[None, Some(0), Some(3), Some(100_000)]);
    }
    let is_free = asked.destination == Destination::None && asked.mode != Mode::NoCors;
    if is_free && chance.below(3) == 0 {
        asked.headers.push(("x-a", "b"));
    }
    match chance.below(16) {
        0 => asked.is_of_frame(),
        1 => asked.is_of_worker(),
        2 => asked.is_of_events(),
        // The next waits for longer behind each that fails (WebSocketThrottler of Chrome 159).
        3 if is_visits && cell % 32 == 3 => asked.is_of_socket(),
        _ => {}
    }
    let address = format!("{origin}/answer/{kind}/{}", chance.below(8));
    let address = match asked.destination {
        Destination::Socket => address.replacen("http", "ws", 1),
        _ => address,
    };
    let way = Way {
        forced: !is_visits && chance.below(4) == 0,
        pinned: !is_visits && chance.below(4) == 0,
    };
    let integrity = chance.one(&[
        "",
        "",
        "",
        "sha256-a",
        "sha256-ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0=",
    ]);
    // An address behind a redirect matches one of these, or the other, or neither.
    let guards: Vec<(bool, &str)> = (0..chance.below(3))
        .map(|_| (chance.below(2) == 0, chance.one(&["*", "'self'", "'none'"])))
        .collect();
    let is_plain =
        asked.destination == Destination::None && asked.method == "GET" && asked.headers.is_empty();
    let ask = ToHost::Ask {
        document: PAGE,
        client: Client::Itself,
        request,
        way,
        at: 0,
        method: short(asked.method),
        address: short(&address),
        mode: asked.mode,
        credentials: chance.one(&[
            Credentials::Omit,
            Credentials::SameOrigin,
            Credentials::Include,
        ]),
        cache: asked.cache,
        redirect: asked.redirect,
        destination: asked.destination,
        by: None,
        policy: chance.one(&[Policy::Unstated, Policy::NoReferrer, Policy::UnsafeUrl]),
        referrer: None,
        is_prefetch: is_plain && chance.below(8) == 0,
        keepalive: chance.below(8) == 0,
        target: None,
        frame: asked.frame,
        integrity: short(integrity),
        guards: guards.len() as u32,
        headers: asked.headers.len() as u32,
        bytes: asked.body.map(|count| count as u32),
        wants: asked.wants,
    };
    let own = short(origins[0]);
    let guards = guards
        .into_iter()
        .map(|(is_enforced, words)| ToHost::AskGuard {
            request,
            is_enforced,
            own: own.clone(),
            words: short(words),
        });
    let headers = asked.headers.iter().map(|(name, value)| ToHost::AskHeader {
        request,
        name: short(name),
        value: Bytes::new(value.as_bytes()).expect("short"),
    });
    let body = vec![b'a'; asked.body.unwrap_or(0)];
    let body = body.chunks(ToRenderer::BODY).map(|bytes| ToHost::AskBytes {
        request,
        bytes: Bytes::new(bytes).expect("a chunk is no longer"),
    });
    let head = [ask].into_iter().chain(guards);
    head.chain(headers).chain(body).collect()
}

/// What of a request the kinds of them differ in.
struct Of {
    mode: Mode,
    redirect: Redirect,
    wants: Wants,
    destination: Destination,
    method: &'static str,
    cache: Cache,
    frame: Option<FrameOf>,
    headers: Vec<(&'static str, &'static str)>,
    body: Option<usize>,
}

impl Of {
    fn is_whole(&mut self) {
        (self.method, self.body, self.wants) = ("GET", None, Wants::Whole);
        self.headers.clear();
        self.redirect = Redirect::Follow;
    }

    fn is_of_frame(&mut self) {
        self.is_whole();
        (self.destination, self.mode) = (Destination::Frame, Mode::Navigate);
        self.cache = Cache::Default;
        self.frame = Some(FrameOf {
            window: Navigable(1),
            name: short(""),
            sandbox: 0,
            allow: short(""),
            allows_full_screen: false,
            declared: short(""),
            replaces: true,
            goes: 0,
        });
    }

    fn is_of_worker(&mut self) {
        self.is_whole();
        (self.destination, self.mode) = (Destination::Worker, Mode::SameOrigin);
        self.cache = Cache::Default;
    }

    fn is_of_events(&mut self) {
        self.is_whole();
        (self.destination, self.mode) = (Destination::Events, Mode::Cors);
        (self.cache, self.wants) = (Cache::NoStore, Wants::Pieces);
    }

    fn is_of_socket(&mut self) {
        self.is_whole();
        (self.destination, self.mode) = (Destination::Socket, Mode::WebSocket);
        self.cache = Cache::NoStore;
    }
}

/// A request for this path of the test's own.
fn own_request(request: Request, own: &str, path: &str) -> Vec<u8> {
    let mut ask = ask(0, request, [own, own], 0, true).swap_remove(0);
    if let ToHost::Ask {
        address, guards, ..
    } = &mut ask
    {
        (*address, *guards) = (short(&format!("{own}{path}")), 0);
    }
    frame(&ask)
}

/// The renderer's side: it asks for the cells of its row, takes what comes, and asks for `/over` once each has its end.
fn renderer() -> ! {
    let mut locked = lockdown(Role::Renderer, &[]);
    let channel = &locked.channel();
    let _sealed = locked.seal();
    let mut tells = locked_out(channel);
    let mut reader = Reader::default();
    let mut opens = Vec::new();
    let mut is_visits = false;
    let mut has_all = false;
    while !has_all {
        match reader.take().expect("the zone sends messages") {
            None => read(channel, &mut reader),
            Some(ToRenderer::Commit { paths, .. }) => is_visits = paths == Paths::Visit,
            Some(ToRenderer::Opens { bytes, last, .. }) => {
                opens.extend_from_slice(&bytes);
                has_all = last;
            }
            Some(message) => unreachable!("{message:?} comes before the page does"),
        }
    }
    let opens = Opens::of(&opens).expect("the zone says how the page opens");
    let address = opens.address.to_string();
    let place = address.find('/').map_or(0, |at| at + 2);
    let end = address[place..].find('/').expect("it has a path") + place;
    let (own, path) = address.split_at(end);
    let port = own.rsplit(':').next().expect("it has a port");
    let far = format!("http://far.test:{port}");
    let mut open: HashSet<Request> = HashSet::new();
    let mut says = Vec::new();
    let mut last = 0;
    // A page that is an answer of its own asks for nothing.
    if let Some((from, seed)) = path.strip_prefix("/?").and_then(|row| row.split_once('&')) {
        let from: usize = from.parse().expect("a number");
        let seed = seed.parse().expect("a number");
        if is_visits {
            says.extend(frame(&enters(PAGE, Navigable(1))));
        }
        for cell in from..from + ROW {
            last += 1;
            let of = ask(cell, Request(last), [own, &far], seed, is_visits);
            says.extend(of.iter().flat_map(frame));
            open.insert(Request(last));
        }
        last += 1;
        says.extend(own_request(Request(last), own, "/patience"));
    }
    let patience = Request(last);
    let left = |open: &HashSet<Request>| {
        let mut left: Vec<_> = open.iter().map(|of| of.0).collect();
        left.sort_unstable();
        format!("no end in {} seconds of {left:?}", PATIENCE.as_secs())
    };
    let rests = |at| {
        frame(&ToHost::Resting {
            document: PAGE,
            waits: if at == 0 {
                Waits::Paths
            } else {
                Waits::Answers
            },
            at,
            inputs: 0,
            is_awaited: false,
            memory: 0,
            done: 0,
            again: 0,
            visit: VisitIs::Goes,
            heard: 0,
            woken: 0,
        })
    };
    says.extend(rests(0));
    let mut had_head = HashSet::new();
    let mut is_over = !is_visits;
    loop {
        if { channel }.write_all(&says).is_err() {
            std::process::exit(0);
        }
        says.clear();
        read(channel, &mut reader);
        while let Some(message) = reader.take().expect("the zone sends messages") {
            let message = &message;
            match message {
                ToRenderer::Ended { request, .. } if *request == patience => {
                    tells(open.is_empty(), &left(&open));
                }
                ToRenderer::Ended { request, .. } => {
                    tells(open.remove(request), &format!("{request:?} has two ends"));
                }
                ToRenderer::Stream { request, comes, .. } => match comes {
                    Comes::Head => {
                        tells(
                            had_head.insert(*request),
                            &format!("{request:?} has two heads"),
                        );
                    }
                    Comes::Bytes { bytes } if is_visits => says.extend(frame(&ToHost::Taken {
                        request: *request,
                        bytes: bytes.len() as u32,
                    })),
                    Comes::Bytes { .. } => {}
                    Comes::Ends { .. } => {
                        tells(open.remove(request), &format!("{request:?} has two ends"));
                    }
                },
                ToRenderer::Solve { at, .. } => {
                    if open.is_empty() && !is_over {
                        is_over = true;
                        says.extend(own_request(Request(last + 1), own, "/over"));
                    }
                    says.extend(rests((*at).max(1)));
                }
                _ => {}
            }
        }
    }
}

/// How this program states what is not so, as the renderer does.
fn locked_out(channel: &Channel) -> impl FnMut(bool, &str) {
    move |is_so, what| {
        if !is_so {
            let what = Str::cut(what);
            let mut channel = channel;
            let _ = channel.write_all(&frame(&ToHost::Crashed { what }));
            std::process::abort();
        }
    }
}

/// Takes the next of what comes. The process ends where that does.
fn read(mut channel: &Channel, reader: &mut Reader<ToRenderer>) {
    let mut bytes = [0; 4096];
    match channel.read(&mut bytes) {
        Ok(count @ 1..) => reader.push(&bytes[..count]),
        _ => std::process::exit(0),
    }
}

/// What a run is over: a row of cells, or an answer in the page's own place.
#[derive(Clone, Copy, Debug)]
enum Run {
    Row(usize),
    Page(usize),
}

fn run(programs: &Programs, run: Run, seed: u64, has: Has) -> Result<(), String> {
    let path = match run {
        Run::Row(row) => format!("/?{}&{seed}", row * ROW),
        Run::Page(kind) => format!("/answer/{kind}/page"),
    };
    let server: Server = Arc::new(|asked: &Asked| {
        let host = asked.headers.iter().find(|(name, _)| name == "host");
        let host = host.map_or("localhost:1", |(_, host)| host);
        let port = host.rsplit(':').next().expect("it has a last part");
        server(&format!("http://localhost:{port}"), asked)
    });
    let mut host = Host::start(
        programs,
        &format!("{run:?}-{}", has.solver),
        server,
        &path,
        has,
    );
    let is_page = matches!(run, Run::Page(_));
    let result = loop {
        match host.next(Duration::from_secs(20)) {
            None => break Err(host.states("not each request has an end".to_owned())),
            Some(Seen::Ended(status)) => {
                break host.is_well(status).and_then(|()| match is_page {
                    true => Ok(()),
                    false => Err(host.states("the page is gone".to_owned())),
                });
            }
            Some(Seen::Asked(path)) if path == "/over" => break host.stop(),
            Some(Seen::Said(line))
                if is_page
                    && ["@ERRORDOCUMENT", "\"solved\":false"]
                        .iter()
                        .any(|of| line.contains(of)) =>
            {
                break host.stop();
            }
            Some(_) => {}
        }
    };
    result.map_err(|why| format!("{run:?} of the seed {seed}, {has:?}: {why}"))
}

/// The number behind this word on the command line.
fn number(word: &str) -> Option<u64> {
    let behind = std::env::args().skip_while(|of| of != word).nth(1)?;
    Some(behind.parse().expect("a number stands behind it"))
}

fn main() {
    if is_renderer() {
        renderer();
    }
    let programs = Programs::new(env!("CARGO_BIN_EXE_apiclient-host"));
    let seed = number("--seed").unwrap_or(1);
    let rows = (count() * ROUNDS).div_ceil(ROW);
    let kinds = [false, true].map(|solver| Has {
        solver,
        window: false,
        by_hand: false,
    });
    let of_row = |row| kinds.map(|has| (Run::Row(row), has));
    let mut runs: Vec<_> = (0..rows).flat_map(of_row).collect();
    runs.extend((0..count()).map(|kind| (Run::Page(kind), kinds[kind % 2])));
    if let Some(one) = number("--one") {
        runs = vec![runs[one as usize]];
    }
    let failed = all(3, &runs, |(of, has)| run(&programs, *of, seed, *has));
    failed.iter().for_each(|why| println!("FAIL {why}"));
    println!(
        "{} kinds of answers, {} requests of the seed {seed}, {} hosts",
        count(),
        rows * ROW,
        runs.len()
    );
    drop(programs);
    assert!(failed.is_empty(), "{} hosts failed", failed.len());
}
