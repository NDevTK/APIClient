//! The renderer process in its sandbox. It is sent the pages of testing/findings, each as an ordinary visit, and what it finds is
//! compared with rows.json: every finding is an attack that the rows state, no attack that the rows refuse is found, and every
//! row that is stated and not found takes more than opening one page, or stands on a page of which the renderer says that it did
//! not run it all. Then stand-ins in its place, which are this program, send what is no message, or one that they may not send:
//! each is ended, and a renderer beside it goes on.
//!
//!   cd renderer_process && cargo test

use apiclient_messages::{
    Bytes, Document, Finding, Reader, Sink, Source, Str, ToHost, ToRenderer, Waits, frame,
};
use apiclient_renderer::{Broken, Event, Renderer};
use apiclient_sandbox::pump::{Next, PeerEvent, Pump};
use apiclient_sandbox::{
    Exit, Priority, Role, Sandboxed, Spec, abort_exit, available, channel, lockdown,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const RENDERER: &str = env!("CARGO_BIN_EXE_apiclient-renderer-process");
const STAND_IN: &str = "--stand-in";
/// How long one event may be waited for: far beyond what any of these pages takes, and a renderer that hangs fails the test.
const PATIENCE: Duration = Duration::from_secs(120);
/// What each page is solved for, as much as the solver's own tests give one.
const WORK: u32 = 1_000_000;
const WITNESS: &str = "fired(1)";

/// The rows that the renderer finds today. One that is found and not here is to be added; one that is here and not found is lost.
const FOUND: [&str; 7] = [
    "hash-decoded",
    "helper-hash",
    "helper-name",
    "helper-unchecked",
    "name-attribute",
    "name-write",
    "query-decoded",
];

fn findings_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../testing/findings")
}

/// A renderer and what it said, heard one event at a time.
struct Heard {
    pump: Pump,
    renderer: Renderer,
    waiting: Vec<Event>,
}

impl Heard {
    fn start(program: &Path, args: &[&OsStr]) -> Heard {
        let pump = Pump::new();
        let renderer = Renderer::start(&pump, program, args, Priority::UserBlocking);
        Heard {
            renderer: renderer.unwrap_or_else(|refused| panic!("{}", refused.0)),
            pump,
            waiting: Vec::new(),
        }
    }

    fn stand_in(mode: &str) -> Heard {
        let me = std::env::current_exe().expect("this program has a path");
        Heard::start(&me, &[OsStr::new(STAND_IN), OsStr::new(mode)])
    }

    fn next(&mut self) -> Event {
        let until = Instant::now() + PATIENCE;
        while self.waiting.is_empty() {
            match self.pump.next_any(Some(until)) {
                Some(Next::Peer(_, event)) => self.waiting = self.renderer.hear(event),
                next => panic!("a renderer said nothing in time: {next:?}"),
            }
        }
        self.waiting.remove(0)
    }

    fn commit(&mut self, number: u32, address: &str, name: &str, bytes: &[u8]) {
        self.renderer.say(&ToRenderer::Commit {
            document: Document(number),
            address: Str::new(address).expect("a short address"),
            name: Str::new(name).expect("a short name"),
            work: WORK,
        });
        self.renderer.body(Document(number), bytes);
    }

    /// Closes the channel. A renderer ends by itself then.
    fn end(mut self) {
        self.renderer.end();
        loop {
            if let Event::Ended(exit) = self.next() {
                return assert_eq!(exit, Exit::Code(0));
            }
        }
    }
}

/// What a renderer said of one document until it rested.
#[derive(Default, Debug)]
struct Said {
    findings: Vec<Finding>,
    gaps: Vec<String>,
    threw: Vec<String>,
}

fn solve(heard: &mut Heard, number: u32) -> Said {
    let mut said = Said::default();
    loop {
        match heard.next() {
            Event::Said(ToHost::Found { document, finding }) if document.0 == number => {
                said.findings.push(finding);
            }
            Event::Said(ToHost::Gap { document, what }) if document.0 == number => {
                said.gaps.push(what.to_string());
            }
            Event::Said(ToHost::Threw { document, what }) if document.0 == number => {
                said.threw.push(what.to_string());
            }
            Event::Said(ToHost::Resting { document, .. }) if document.0 == number => return said,
            event => panic!("document {number} is solved, and there came {event:?}"),
        }
    }
}

/// What an attack sets of the page that it opens last: each source, with the text the page reads there.
type Attack = Vec<(Source, String)>;

/// URL §1.3: the units that a fragment (its percent-encode set) or a query (the special one) spells as `%XX`.
fn spelled(text: &str, more: &str) -> String {
    let spell = |c: char| match c {
        '"' | '<' | '>' | ' ' => format!("%{:02X}", u32::from(c)),
        c if more.contains(c) => format!("%{:02X}", u32::from(c)),
        c => c.to_string(),
    };
    text.chars().map(spell).collect()
}

/// A row's visit of its page without an attack, and its attack, or `None` where it takes more than opening one page.
fn row(of: &Value) -> (String, Option<Attack>) {
    let text = |value: &Value| value.as_str().expect("rows.json has a text").to_owned();
    let steps = of["steps"].as_array().expect("a row has steps");
    let opened = steps
        .iter()
        .rfind(|step| step["open"].is_string())
        .expect("a page is opened");
    let address = text(&opened["open"]);
    let (rest, hash) = address.split_once('#').unwrap_or((&address, ""));
    let (page, query) = rest.split_once('?').unwrap_or((rest, ""));
    let filled = |part: &str| part.replace('W', WITNESS);
    let mut attack = Vec::new();
    if let Some(name) = opened["name"].as_str() {
        attack.push((Source::Name, filled(name)));
    }
    if !hash.is_empty() {
        attack.push((
            Source::Fragment,
            format!("#{}", spelled(&filled(hash), "`")),
        ));
    }
    let visited = if query.contains('W') {
        attack.push((Source::Query, format!("?{}", spelled(&filled(query), "#'"))));
        "q=1"
    } else {
        query
    };
    let query = if visited.is_empty() { "q=1" } else { visited };
    let visit = format!("{page}?{query}#a");
    (visit, (steps.len() == 1).then_some(attack))
}

fn sink_name(sink: &Sink) -> &'static str {
    match sink {
        Sink::DocumentWrite => "document.write",
        Sink::InnerHtml => "innerHTML",
        Sink::OuterHtml => "outerHTML",
        Sink::InsertAdjacentHtml => "insertAdjacentHTML",
    }
}

/// The rows of one visit of a page.
#[derive(Default)]
struct Visit {
    finding: Vec<(String, String, Option<Attack>)>,
    none: Vec<(String, Option<Attack>)>,
}

fn rows_are_as_stated() {
    let read = |path: &Path| {
        std::fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    };
    let directory = findings_directory();
    let rows: Value = serde_json::from_slice(&read(&directory.join("rows.json"))).expect("JSON");
    let rows = rows["rows"].as_array().expect("rows.json has rows");
    let mut visits: BTreeMap<String, Visit> = BTreeMap::new();
    for of in rows {
        let id = of["id"].as_str().expect("a row has an id").to_owned();
        let (visit, attack) = row(of);
        let visit = visits.entry(visit).or_default();
        match of["verdict"].as_str() {
            Some("finding") => {
                let sink = of["sink"].as_str().expect("a finding has a sink");
                visit.finding.push((id, sink.to_owned(), attack));
            }
            Some("none") => visit.none.push((id, attack)),
            verdict => panic!("{id} has the verdict {verdict:?}"),
        }
    }
    // One renderer solves them all, one behind the other.
    let mut heard = Heard::start(Path::new(RENDERER), &[]);
    let (mut found, mut wrong) = (BTreeSet::new(), Vec::new());
    for (number, (address, visit)) in (1..).zip(&visits) {
        let file = address
            .split(['?', '/'])
            .find(|part| part.ends_with(".html"));
        let page = directory
            .join("pages")
            .join(file.expect("a page of the rows"));
        heard.commit(number, address, "", &read(&page));
        let said = solve(&mut heard, number);
        for finding in &said.findings {
            let steps = finding.steps.iter();
            let steps: Attack = steps
                .map(|s| (s.source.clone(), s.text.to_string()))
                .collect();
            // Which text runs is the renderer's to choose; that one from these sources does at this sink is the row's to say.
            let sources = |attack: &Attack| attack.iter().map(|s| s.0.clone()).collect::<Vec<_>>();
            let of = visit.finding.iter().find(|(_, sink, attack)| {
                let same = |attack| sources(attack) == sources(&steps);
                sink == sink_name(&finding.sink) && attack.as_ref().is_some_and(same)
            });
            match of {
                Some((id, ..)) => {
                    println!("found  {id}: {steps:?}");
                    found.insert(id.clone());
                }
                None => wrong.push(format!("{address}: no row states {finding:?}")),
            }
            for (id, attack) in &visit.none {
                if attack.as_ref() == Some(&steps) {
                    wrong.push(format!("{id}: refused by the row and found"));
                }
            }
        }
        for (id, _, attack) in &visit.finding {
            if !found.contains(id) {
                // An attack of more steps than opening one page: no renderer performs it yet.
                let steps = if attack.is_none() { "more steps, " } else { "" };
                let Said { gaps, threw, .. } = &said;
                println!("unbuilt {id}: {steps}{gaps:?}, threw {threw:?}");
                if attack.is_some() && gaps.is_empty() && threw.is_empty() {
                    wrong.push(format!("{id}: not found, and nothing says why"));
                }
            }
        }
    }
    heard.end();
    let stated: usize = visits.values().map(|visit| visit.finding.len()).sum();
    println!(
        "{} visits solved, {} of {stated} stated findings found",
        visits.len(),
        found.len()
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(found, FOUND.map(str::to_owned).into(), "the rows found");
}

/// Two documents of one renderer are told apart, each by its number, however their messages cross.
fn two_documents_are_solved_beside_each_other() {
    let mut heard = Heard::start(Path::new(RENDERER), &[]);
    let page = b"<script>document.write(name)</script>";
    heard.commit(1, "http://a.test/", "", page);
    heard.commit(
        2,
        "http://a.test/",
        "",
        b"<script>document.write('b')</script>",
    );
    let (mut found, mut resting) = (Vec::new(), BTreeSet::new());
    while resting.len() < 2 {
        match heard.next() {
            Event::Said(ToHost::Found { document, .. }) => found.push(document.0),
            Event::Said(ToHost::Resting { document, .. }) => {
                resting.insert(document.0);
            }
            event => panic!("{event:?}"),
        }
    }
    assert_eq!(found, [1]);
    heard.end();
}

/// A document larger than one message crosses in pieces, cut inside of a character too.
fn a_long_document_is_whole() {
    let mut heard = Heard::start(Path::new(RENDERER), &[]);
    let long = "\u{20AC}".repeat(ToRenderer::BODY);
    let page = format!("<p>{long}</p><script>document.write(name)</script>");
    heard.commit(1, "http://a.test/", "", page.as_bytes());
    assert_eq!(solve(&mut heard, 1).findings.len(), 1);
    heard.end();
}

/// Whether a renderer broke the conversation as it should have.
type IsExpected = fn(&Broken) -> bool;

/// What breaks the conversation, by how the stand-in does it. `None` where it speaks as it may: the control.
fn breaks() -> [(&'static str, Option<IsExpected>); 10] {
    let bytes = |broken: &Broken| matches!(broken, Broken::Bytes(_));
    [
        ("honest", None),
        ("long", Some(bytes)),
        ("short", Some(bytes)),
        ("kind", Some(bytes)),
        ("text", Some(bytes)),
        ("count", Some(bytes)),
        ("unknown", Some(|b| *b == Broken::Unknown(Document(9)))),
        ("early", Some(|b| *b == Broken::Order(Document(2)))),
        ("twice", Some(|b| *b == Broken::Order(Document(1)))),
        ("cut", Some(|b| *b == Broken::Cut)),
    ]
}

/// A stand-in: document 1 is given whole and document 2 has more to come when it speaks.
fn stand_in(mode: &str) -> ! {
    let mut locked = lockdown(Role::Renderer, &[]);
    let mut channel = locked.channel();
    let _sealed = locked.seal();
    let mut reader = Reader::default();
    let mut bytes = [0; 4096];
    let mut heard = 0;
    while heard < 4 {
        let count = channel.read(&mut bytes).expect("the zone's channel reads");
        assert!(count > 0, "the zone sends four messages");
        reader.push(&bytes[..count]);
        while let Some(message) = reader.take().expect("the zone sends messages") {
            let _: ToRenderer = message;
            heard += 1;
        }
    }
    let gap = |document, what: &str| {
        frame(&ToHost::Gap {
            document: Document(document),
            what: Str::new(what).expect("a short text"),
        })
    };
    let resting = |document| {
        frame(&ToHost::Resting {
            document: Document(document),
            waits: Waits::Nothing,
        })
    };
    let changed = |mut bytes: Vec<u8>, at: usize, byte: u8| {
        bytes[at] = byte;
        bytes
    };
    let said = match mode {
        "honest" => [gap(2, "a"), gap(1, "b"), resting(1)].concat(),
        "long" => u32::MAX.to_le_bytes().to_vec(),
        // One byte less than the message has.
        "short" => changed(gap(1, "a"), 0, gap(1, "a")[0] - 1),
        "kind" => changed(gap(1, "a"), 4, 250),
        "text" => changed(gap(1, "a"), 13, 0xFF),
        "count" => changed(gap(1, "a"), 11, 1),
        "unknown" => gap(9, "a"),
        "early" => resting(2),
        "twice" => [resting(1), resting(1)].concat(),
        "cut" => gap(1, "a")[..7].to_vec(),
        mode => panic!("no stand-in is {mode}"),
    };
    channel.write_all(&said).expect("the zone's channel writes");
    if mode == "cut" {
        std::process::exit(0);
    }
    // It never ends by itself: the zone ends it.
    loop {
        match channel.read(&mut bytes) {
            Ok(0) | Err(_) => std::process::exit(0),
            Ok(_) => {}
        }
    }
}

fn a_renderer_that_breaks_the_conversation_is_ended() {
    let mut beside = Heard::start(Path::new(RENDERER), &[]);
    for (mode, is_expected) in breaks() {
        let mut heard = Heard::stand_in(mode);
        let page = b"<p>";
        heard.commit(1, "http://a.test/", "", page);
        heard.renderer.say(&ToRenderer::Commit {
            document: Document(2),
            address: Str::new("http://a.test/").expect("short"),
            name: Str::new("").expect("short"),
            work: WORK,
        });
        heard.renderer.say(&ToRenderer::Body {
            document: Document(2),
            bytes: Bytes::new(*page).expect("short"),
            last: false,
        });
        let Some(is_expected) = is_expected else {
            for number in [2, 1] {
                let event = heard.next();
                let ToHost::Gap { document, .. } = said(&event) else {
                    panic!("{mode}: {event:?}");
                };
                assert_eq!(document.0, number);
            }
            assert!(matches!(said(&heard.next()), ToHost::Resting { .. }));
            println!("breaks {mode}: heard");
            heard.end();
            continue;
        };
        loop {
            match heard.next() {
                Event::Said(_) => {}
                Event::Broke(broken) => {
                    assert!(is_expected(&broken), "{mode}: {broken:?}");
                    println!("breaks {mode}: {broken:?}");
                    break;
                }
                event => panic!("{mode}: {event:?}"),
            }
        }
        let event = heard.next();
        assert!(matches!(event, Event::Ended(_)), "{mode}: {event:?}");
    }
    beside.commit(
        1,
        "http://a.test/",
        "",
        b"<script>document.write(name)</script>",
    );
    assert_eq!(solve(&mut beside, 1).findings.len(), 1);
    beside.end();
}

fn said(event: &Event) -> &ToHost {
    match event {
        Event::Said(message) => message,
        event => panic!("{event:?}"),
    }
}

/// A check that fails in the sealed renderer is stated with its place, and the process aborts. The zone's side sends nothing out of
/// order, so the bytes of a document that was not committed go around it.
fn a_crash_is_stated() {
    let (ours, theirs) = channel();
    let program = Path::new(RENDERER);
    let child = Sandboxed::spawn(Spec {
        role: Role::Renderer,
        program,
        args: &[program.as_os_str()],
        env: &[],
        read: &[],
        code: None,
        channel: theirs,
        priority: Priority::UserBlocking,
    });
    let pump = Pump::new();
    let mut peer = pump.add(
        child.unwrap_or_else(|refused| panic!("{}", refused.0)),
        ours,
    );
    peer.send(frame(&ToRenderer::Body {
        document: Document(1),
        bytes: Bytes::new(*b"a").expect("short"),
        last: true,
    }));
    let mut reader = Reader::<ToHost>::default();
    let mut crashed = None;
    let exit = loop {
        match peer.next_event() {
            PeerEvent::Bytes(bytes) => {
                reader.push(&bytes);
                crashed = reader.take().expect("a crash is a message");
            }
            PeerEvent::Closed => {}
            PeerEvent::Ended(exit) => break exit,
        }
    };
    let Some(ToHost::Crashed { what }) = crashed else {
        panic!("no crash was stated: {crashed:?}");
    };
    assert!(
        what.contains("main.rs") && what.contains("it was committed"),
        "{what:?}"
    );
    assert_eq!(exit, abort_exit());
}

fn main() {
    apiclient_sandbox::enter_reaper_if_requested();
    let args: Vec<String> = std::env::args().collect();
    if let Some(at) = args.iter().position(|arg| arg == STAND_IN) {
        stand_in(&args[at + 1]);
    }
    if let Err(refused) = available() {
        panic!("this system starts no sandbox: {}", refused.0);
    }
    rows_are_as_stated();
    two_documents_are_solved_beside_each_other();
    a_long_document_is_whole();
    a_renderer_that_breaks_the_conversation_is_ended();
    a_crash_is_stated();
    println!("renderer_process: every test passed");
}
