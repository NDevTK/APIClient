//! The renderer process in its sandbox. It is sent the pages of testing/findings, each as an ordinary visit, and what it finds is
//! compared with rows.json: every finding is an attack that the rows state, no attack that the rows refuse is found, and every
//! row that is stated and not found takes more than opening one page, or stands on a page of which the renderer says that it did
//! not run it all. Then stand-ins in its place, which are this program, send what is no message, or one that they may not send:
//! each is ended, and a renderer beside it goes on.
//!
//!   cargo test -p apiclient-renderer-process

use apiclient_messages::fonts::{File, Font, Question};
use apiclient_messages::picture::{
    Area as Part, Frame, Ground, Layer, MEMORY, Number, TILE, TILES, Tile, Wanted,
};
use apiclient_messages::records::{
    self, About, Behind, Compose, ComposeInput, Content, Finding, Long, Record, Runs, Step, Text,
    What, Words,
};
use apiclient_messages::streams::Wants;
use apiclient_messages::visit::{
    Area, Bounds, Delta, Did, Disposition, How, Input, Item, Opens, Owner, Size, Target, Window,
    Zoom,
};
use apiclient_messages::{
    Bytes, Cache, Client, Credentials, Destination, Document, Filter, List, Mode, On, Paths,
    Policy, Reader, Redirect, Request, Str, ToHost, ToRenderer, VisitIs, Waits, Way, frame,
};
use apiclient_renderer::{Answer, Asked, Broken, Event, Renderer, Reply};
use apiclient_sandbox::pump::{Next, PeerEvent, Pump};
use apiclient_sandbox::read_only::ReadOnlyMemory;
use apiclient_sandbox::region::Region;
use apiclient_sandbox::{
    Channel, END_GRACE, Exit, Priority, Role, Sandboxed, Spec, abort_exit, available, channel,
    lockdown,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

const RENDERER: &str = env!("CARGO_BIN_EXE_apiclient-renderer-process");
const STAND_IN: &str = "--stand-in";
/// How long one event may be waited for: far beyond what any of these pages takes, and a renderer that hangs fails the test.
const PATIENCE: Duration = Duration::from_secs(120);
/// What each page is solved for, as much as the solver's own tests give one.
const WORK: u32 = 1_000_000;
const WITNESS: &str = "alert(1)";

/// The rows that are to be found and that the renderer does not find yet: each other one that rows.json states is found.
const NOT_YET: [&str; 10] = [
    "cookie-same-host",
    "cookie-subdomain",
    "expression",
    "named-assign",
    "named-called",
    "named-eval",
    "named-timer",
    "named-write",
    "relay",
    "stored-item",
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
    fn start(program: &Path, args: &[&OsStr], paths: Paths) -> Heard {
        let pump = Pump::new();
        let renderer = Renderer::start(&pump, program, args, paths);
        Heard {
            renderer: renderer.unwrap_or_else(|refused| panic!("{}", refused.0)),
            pump,
            waiting: Vec::new(),
        }
    }

    fn stand_in(mode: &str) -> Heard {
        let me = std::env::current_exe().expect("this program has a path");
        let is_visits = matches!(mode, "jump" | "place" | "ahead" | "forces" | "finds");
        let paths = if is_visits { Paths::Visit } else { Paths::All };
        Heard::start(&me, &[OsStr::new(STAND_IN), OsStr::new(mode)], paths)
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

    /// Whether a visit waits for a moment of its clock, which it has at once.
    fn gives_time(&mut self, event: &Event) -> bool {
        let &Event::Said(ToHost::Resting {
            document,
            waits: Waits::Time { at },
            ..
        }) = event
        else {
            return false;
        };
        let work = WORK;
        self.renderer.say(&ToRenderer::Solve {
            document,
            work,
            memory: u64::MAX,
            at,
        });
        true
    }

    /// Whether it asks for a font. This machine has one.
    fn gives_font(&mut self, event: &Event) -> bool {
        match event {
            Event::Said(ToHost::AskFace { ask, question }) => {
                let look = match question {
                    Question::Family { look, .. } | Question::Generic { look, .. } => *look,
                    _ => panic!("of a text that the font has, a renderer asked for {question:?}"),
                };
                let (file, instance) = (File(1), 0);
                let font = Some(Font {
                    file,
                    instance,
                    look,
                });
                self.renderer.say(&ToRenderer::Face { ask: *ask, font });
            }
            Event::Said(ToHost::AskFont { file }) => {
                let ahem = ReadOnlyMemory::of(AHEM).expect("memory");
                self.renderer.font(*file, Some(Arc::new(ahem)));
            }
            _ => return false,
        }
        true
    }

    fn commit(&mut self, number: u32, address: &str, name: &str, bytes: &[u8]) {
        self.commit_apart(number, address, name, false, bytes);
    }

    /// `apart`: who opened the page has no hold on its window.
    fn commit_apart(&mut self, number: u32, address: &str, name: &str, apart: bool, bytes: &[u8]) {
        let opens = Opens {
            name: Str::new(name).expect("a short name"),
            apart,
            ..opens(address)
        };
        self.renderer
            .open(Document(number), (WORK, u64::MAX), &opens);
        self.renderer.reads(Document(number), 0, bytes, Some(0));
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

fn opens(address: &str) -> Opens {
    Opens::at(address).expect("a short address")
}

/// The address of a page without what stands below its name, where the server has the same one, as that of a single-page app does.
fn page_of(address: &str) -> &str {
    let name = address.find(".html/").map(|at| at + ".html".len());
    &address[..name.unwrap_or(address.len())]
}

/// What a server that has the pages of testing/findings says to a request, which leaves only where a visit makes it.
fn server(asked: &Asked) -> Answer {
    if asked.way.forced || asked.way.pinned {
        return Answer::Unsent;
    }
    if asked.frame.is_some() && !asked.address.starts_with("http://page.test/") {
        return Answer::Elsewhere;
    }
    // What a page asks of the zone itself, which keeps nothing for it here.
    if asked.address.starts_with("about:") {
        return Answer::Failed;
    }
    let address = asked
        .address
        .split(['?', '#'])
        .next()
        .expect("a first part");
    let path = address
        .splitn(4, '/')
        .nth(3)
        .expect("an address has a path");
    let file = findings_directory().join("pages").join(page_of(path));
    let (status, body) = match std::fs::read(file) {
        Ok(body) => (200, body),
        Err(_) => (404, Vec::new()),
    };
    Answer::Reply(reply(&asked.address, status, body))
}

fn reply(address: &str, status: u16, body: Vec<u8>) -> Reply {
    Reply {
        address: address.to_owned(),
        redirected: false,
        filter: Filter::Basic,
        status,
        served: None,
        status_text: Vec::new(),
        headers: Vec::new(),
        body,
        violates: Vec::new(),
        referrer: String::new(),
        is_apart: false,
        load: Box::new(apiclient_messages::timing::Load::none()),
    }
}

/// What a renderer said of one document until it rested.
#[derive(Default, Debug)]
struct Said {
    findings: Vec<Finding>,
    attacked: Vec<records::Attacked>,
    /// The numbers of the records that the page asks for by itself.
    by_default: Vec<u32>,
    gaps: Vec<String>,
    threw: Vec<String>,
    asked: Vec<Asked>,
    records: Vec<Record>,
    /// Those that its records name, by their numbers.
    texts: Vec<Text>,
    questions: Vec<records::Question>,
    composed: Vec<(u32, records::Composed)>,
    did: Vec<(u32, Did)>,
}

fn solve(heard: &mut Heard, number: u32) -> Said {
    solve_with(heard, number, server)
}

fn solve_with(heard: &mut Heard, number: u32, server: fn(&Asked) -> Answer) -> Said {
    let mut said = Said::default();
    loop {
        match heard.next() {
            Event::Said(ToHost::Gap { document, what, .. }) if document.0 == number => {
                said.gaps.push(what.to_string());
            }
            Event::Said(ToHost::Threw { document, what, .. }) if document.0 == number => {
                said.threw.push(what.to_string());
            }
            Event::Asked(asked) if asked.document.0 == number => {
                let answer = server(&asked);
                let is_far = answer == Answer::Elsewhere;
                heard.renderer.answer(&asked, answer, 5);
                if is_far {
                    let request = asked.request;
                    let loaded = ToRenderer::FrameLoaded { request, took: 0 };
                    heard.renderer.say(&loaded);
                }
                said.asked.push(*asked);
            }
            Event::Long(document, long) if document.0 == number => match *long {
                Long::Record { record } => said.records.push(record),
                Long::Did { at, did } => said.did.push((at, did)),
                Long::Finding { finding } => said.findings.push(finding),
                Long::Better { .. } => {}
                Long::Attacked { run, .. } => said.attacked.push(run),
                Long::Unled { record, by_person } => {
                    said.by_default.extend((!by_person).then_some(record));
                }
                Long::Question { question } => said.questions.push(question),
                Long::Text { text } => said.texts.push(text.text),
                Long::Composed { number, end } => said.composed.push((number, end)),
            },
            event if heard.gives_font(&event) => {}
            event if heard.gives_time(&event) => {}
            Event::Said(ToHost::Resting { document, .. }) if document.0 == number => return said,
            // a_page_is_drawn_where_it_is_wanted has the pictures. A page that rests is still painted, and its picture lacks something.
            Event::Said(ToHost::Drawn { .. } | ToHost::Gap { .. }) => {}
            event => panic!("document {number} is solved, and there came {event:?}"),
        }
    }
}

/// What an attack sets of the page that it opens last: the sources, the address and the name of the window.
type Attack = (BTreeSet<&'static str>, String, Option<String>);

/// URL §1.3: the units that a fragment (its percent-encode set) or a query (the special one) spells as `%XX`.
fn spelled(text: &str, more: &str) -> String {
    let spell = |c: char| match c {
        '"' | '<' | '>' | ' ' => format!("%{:02X}", u32::from(c)),
        c if more.contains(c) => format!("%{:02X}", u32::from(c)),
        c => c.to_string(),
    };
    text.chars().map(spell).collect()
}

/// A row's visit of its page without an attack, and its attack, or `None` where it takes more than one page.
fn row(of: &Value) -> (String, Option<Attack>) {
    let text = |value: &Value| value.as_str().expect("rows.json has a text").to_owned();
    let steps = of["steps"].as_array().expect("a row has steps");
    let opened = steps
        .iter()
        .rfind(|step| step["open"].is_string())
        .expect("a page is opened");
    let address = text(&opened["open"]);
    let (rest, hash) = address.split_once('#').unwrap_or((&address, ""));
    let (whole, query) = rest.split_once('?').unwrap_or((rest, ""));
    let filled = |part: &str| part.replace('W', WITNESS);
    let page = page_of(whole);
    let name = opened["name"].as_str().map(filled);
    let mut set = BTreeSet::new();
    set.extend(name.is_some().then_some("window.name"));
    set.extend((!hash.is_empty()).then_some("location.hash"));
    set.extend((whole != page).then_some("location.pathname"));
    // What the attacker's server answers is asked for by the address.
    let is_asked = query.contains('W') || of["serve"].is_string() || of["surface"].is_boolean();
    set.extend(is_asked.then_some("location.search"));
    set.extend(of["opener"].is_boolean().then_some("window.opener"));
    let visited = match query {
        query if query.is_empty() || is_asked => "q=1",
        query => query,
    };
    let sent = match query.contains('W') {
        true => spelled(&filled(query), "#'"),
        false => visited.to_owned(),
    };
    let fragment = match hash {
        "" => "a".to_owned(),
        hash => spelled(&filled(hash), "`"),
    };
    let attack = (set, format!("{}?{sent}#{fragment}", filled(whole)), name);
    let visit = format!("{page}?{visited}#a");
    let attack = match &steps[..] {
        [_] => Some(attack),
        // A message to the page itself.
        [_, post] if post["post"].is_string() && post["frame"].is_null() => {
            let (mut set, address, name) = attack;
            set.insert("message 1");
            Some((set, address, name))
        }
        _ => None,
    };
    (visit, attack)
}

/// The rows of one visit of a page.
#[derive(Default)]
struct Visit {
    finding: Vec<(String, String, Option<Attack>)>,
    none: Vec<(String, Option<Attack>)>,
    /// Whether an attacker has a part in a request of it, where a row says so.
    surface: Option<bool>,
}

fn rows_are_as_stated() {
    let read = |path: &Path| {
        std::fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    };
    let directory = findings_directory();
    let rows: Value = serde_json::from_slice(&read(&directory.join("rows.json"))).expect("JSON");
    // The tokens of host/src/opener_policy.rs, whose tests say when they count.
    const APART: [&str; 3] = [
        "same-origin",
        "same-origin-allow-popups",
        "noopener-allow-popups",
    ];
    let is_apart = |page: &str| {
        let policy = &rows["headers"][page]["Cross-Origin-Opener-Policy"];
        policy.as_str().is_some_and(|of| APART.contains(&of))
    };
    let rows = rows["rows"].as_array().expect("rows.json has rows");
    let mut visits: BTreeMap<String, Visit> = BTreeMap::new();
    for of in rows {
        let id = of["id"].as_str().expect("a row has an id").to_owned();
        let (visit, attack) = row(of);
        let visit = visits.entry(visit).or_default();
        visit.surface = visit.surface.or(of["surface"].as_bool());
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
    let mut heard = Heard::start(Path::new(RENDERER), &[], Paths::All);
    let (mut found, mut wrong) = (BTreeSet::new(), Vec::new());
    for (number, (address, visit)) in (1..).zip(&visits) {
        let file = address
            .split(['?', '/'])
            .find(|part| part.ends_with(".html"));
        let file = file.expect("a page of the rows");
        let page = read(&directory.join("pages").join(file));
        heard.commit_apart(number, address, "", is_apart(file), &page);
        let said = solve(&mut heard, number);
        for finding in &said.findings {
            // Which text runs is the renderer's to choose; that one from these sources does at this sink is the row's to say.
            let set = finding.sources.iter().map(|of| &**of);
            let set: BTreeSet<&str> = set.filter(|of| !of.starts_with("reply ")).collect();
            let of = visit.finding.iter().find(|(_, sink, attack)| {
                let same = |attack: &Attack| attack.0 == set;
                *sink == *finding.sink && attack.as_ref().is_some_and(same)
            });
            let steps = &finding.steps;
            let opened = steps.iter().find_map(|step| match step {
                Step::Open { address, name, .. } => {
                    let name = name.as_ref().map(|name| name.to_string());
                    Some((address.to_string(), name))
                }
                _ => None,
            });
            let opened = opened.expect("an attack opens the page");
            match of {
                Some((id, ..)) => {
                    println!("found  {id}: {steps:?}");
                    found.insert(id.clone());
                }
                None => wrong.push(format!("{address}: no row states {finding:?}")),
            }
            for (id, attack) in &visit.none {
                // Which message a finding takes no address says: one by a message has to be a row's that is a finding.
                let same = |attack: &Attack| {
                    let is_opened = (&attack.1, &attack.2) == (&opened.0, &opened.1);
                    is_opened && !attack.0.contains("message 1")
                };
                if attack.as_ref().is_some_and(same) {
                    wrong.push(format!("{id}: refused by the row and found"));
                }
            }
        }
        // One that goes where the page's own do is judged by its fields, which the host does over all of them.
        let is_own = |run: &&records::Attacked| {
            let path = |address: &str| address.split('?').next().map(str::to_owned);
            let text = |runs: &[records::Run]| -> String {
                runs.iter().filter_map(|of| of.text.as_deref()).collect()
            };
            let its = said.records.iter();
            let mut its = its.filter(|of| said.by_default.contains(&of.number));
            its.any(|of| {
                text(&of.method) == *run.method && path(&text(&of.address)) == path(&run.address)
            })
        };
        let mut theirs = said.attacked.iter().filter(|run| !is_own(run)).peekable();
        if visit
            .surface
            .is_some_and(|is_one| is_one == theirs.peek().is_none())
        {
            wrong.push(format!(
                "{address}: an attacker's part in {:?}",
                theirs.collect::<Vec<_>>()
            ));
        }
        for (id, _, attack) in &visit.finding {
            if !found.contains(id) {
                // No renderer performs an attack that takes another page yet.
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
    let of = |id: &&str| found.contains(*id);
    let now: Vec<&str> = NOT_YET.into_iter().filter(of).collect();
    assert!(
        now.is_empty(),
        "take it out of the list, it is found: {now:?}"
    );
    let stated = visits.values().flat_map(|visit| &visit.finding);
    let is_lost = |id: &&str| !found.contains(*id) && !NOT_YET.contains(id);
    let lost: Vec<&str> = stated.map(|(id, ..)| &id[..]).filter(is_lost).collect();
    assert!(lost.is_empty(), "not found any more, or never: {lost:?}");
}

/// Two documents of one renderer are told apart, each by its number, however their messages cross.
fn two_documents_are_solved_beside_each_other() {
    let mut heard = Heard::start(Path::new(RENDERER), &[], Paths::All);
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
            Event::Said(ToHost::Drawn { .. }) => {}
            Event::Long(document, long) => {
                if matches!(*long, Long::Finding { .. }) {
                    found.push(document.0);
                }
            }
            Event::Said(ToHost::Resting { document, .. }) => {
                resting.insert(document.0);
            }
            event if heard.gives_font(&event) => {}
            event => panic!("{event:?}"),
        }
    }
    assert_eq!(found, [1]);
    heard.end();
}

/// A document larger than one message crosses in pieces, cut inside of a character too.
/// A frame that is sent elsewhere gives up the request before, whose answer crosses that: the document that it names in another renderer hears
/// that no frame shows it, and the page goes on.
fn a_frame_that_is_given_up_is_nobody_s() {
    let mut heard = Heard::start(Path::new(RENDERER), &[], Paths::Visit);
    let page = b"<!doctype html><iframe src='http://far.test/a'></iframe>
        <script>document.querySelector('iframe').src = 'http://far.test/b'; setTimeout(() => {}, 1e5)</script>";
    heard.commit(1, "http://a.test/", "", page);
    let (mut asked, mut gone, mut is_cancelled) = (Vec::new(), Vec::new(), false);
    let mut is_over = false;
    loop {
        match heard.next() {
            Event::Asked(of) => asked.push(of),
            Event::Said(ToHost::Cancel { request }) => {
                assert_eq!(request, asked[0].request, "the first is given up");
                is_cancelled = true;
            }
            Event::Said(ToHost::FrameGone { request, .. }) => gone.push(request),
            // At rest, so that what the first answer comes to stands alone.
            Event::Said(ToHost::Resting { .. }) if is_cancelled && asked.len() == 2 => {
                for of in std::mem::take(&mut asked) {
                    heard.renderer.answer(&of, Answer::Elsewhere, 5);
                    let (request, took) = (of.request, 0);
                    let loaded = ToRenderer::FrameLoaded { request, took };
                    heard.renderer.say(&loaded);
                }
                is_over = true;
            }
            event if heard.gives_font(&event) => {}
            event if heard.gives_time(&event) => {}
            Event::Broke(broken) => panic!("{broken:?}"),
            Event::Ended(exit) => panic!("it ended: {exit:?}"),
            _ => {}
        }
        if is_over && !gone.is_empty() {
            break;
        }
    }
    assert_eq!(gone, [Request(1)]);
    heard.end();
}

fn a_long_document_is_whole() {
    let mut heard = Heard::start(Path::new(RENDERER), &[], Paths::All);
    let long = "\u{20AC}".repeat(ToRenderer::BODY);
    let page = format!("<p>{long}</p><script>document.write(name)</script>");
    heard.commit(1, "http://a.test/", "", page.as_bytes());
    assert_eq!(solve(&mut heard, 1).findings.len(), 1);
    heard.end();
}

/// A request crosses with all of its parts, however many messages they take, and its answer comes back so. One that failed and one
/// that did not leave are told apart, and a path that did not ask first has the answer too.
fn requests_are_asked_and_answered() {
    const LONG: usize = 3 * ToRenderer::BODY + 7;
    const VALUE: usize = ToRenderer::HEADER_VALUE;
    let page = format!(
        "<p id=p></p><script>
        var p = document.getElementById('p');
        function shown() {{ p.insertAdjacentHTML('beforeend', name); }}
        async function all() {{
            var body = new Array({LONG} + 1).join('b');
            var r = await fetch('/api?q=1#f', {{ method: 'POST', body: body, headers: {{ 'X-One': '\\u00e9', 'x-two': '2' }},
                credentials: 'include', cache: 'no-store', redirect: 'manual' }});
            var text = await r.text();
            if (r.status == 201 && r.statusText == 'Made' && r.headers.get('x-long').length == {VALUE} && r.url.endsWith('/there') && r.redirected
                && text.length == {LONG} && text[{LONG} - 1] == 'r') p.innerHTML = name;
            try {{ await fetch('/fails'); }} catch (e) {{ if (name == 'other') await fetch('/other'); }}
        }}
        all();
        </script><img src='/a.png' onload='shown()'><script src='/s.js'></script>",
    );
    let server = |asked: &Asked| {
        if asked.way.forced || asked.way.pinned {
            return Answer::Unsent;
        }
        let made = |body| reply(&asked.address, 200, body);
        Answer::Reply(match &asked.address[..] {
            "http://a.test/api?q=1#f" => Reply {
                status: 201,
                status_text: b"Made".to_vec(),
                address: "http://a.test/there".to_owned(),
                redirected: true,
                headers: vec![("x-long".to_owned(), vec![b'l'; VALUE])],
                ..made(vec![b'r'; LONG])
            },
            "http://a.test/a.png" => made(PNG.to_vec()),
            "http://a.test/s.js" => made(b"document.write(name)".to_vec()),
            _ => return Answer::Failed,
        })
    };
    let mut heard = Heard::start(Path::new(RENDERER), &[], Paths::All);
    heard.commit(1, "http://a.test/", "", page.as_bytes());
    let said = solve_with(&mut heard, 1, server);
    heard.end();
    let asked = |address: &str| {
        let mut of = said.asked.iter();
        of.find(|asked| asked.address == address)
            .unwrap_or_else(|| panic!("nothing asked for {address}: {said:?}"))
    };
    let api = asked("http://a.test/api?q=1#f");
    assert_eq!(api.method, "POST");
    assert_eq!(api.body, Some(vec![b'b'; LONG]));
    let header = |name: &str, value: &[u8]| (name.to_owned(), value.to_vec());
    let headers = [
        header("X-One", b"\xE9"),
        header("x-two", b"2"),
        header("Content-Type", b"text/plain;charset=UTF-8"),
    ];
    assert_eq!(api.headers, headers);
    let how = (&api.mode, &api.credentials, &api.cache, &api.redirect);
    let stated = (
        &Mode::Cors,
        &Credentials::Include,
        &Cache::NoStore,
        &Redirect::Manual,
    );
    assert_eq!((how, &api.destination), (stated, &Destination::None));
    let script = asked("http://a.test/s.js");
    let (mode, destination) = (&script.mode, &script.destination);
    assert_eq!((mode, destination), (&Mode::NoCors, &Destination::Script));
    assert!(asked("http://a.test/other").way.pinned, "{said:?}");
    // Each request has its record, which names it by the zone's number and holds its body whole.
    for of in &said.asked {
        let record = said
            .records
            .iter()
            .find(|record| record.asked == Some(of.request.0));
        let record = record.unwrap_or_else(|| panic!("{} has no record", of.address));
        let whole = |runs: &Runs| -> String {
            runs.iter()
                .map(|run| run.text.as_deref().expect("it left"))
                .collect()
        };
        assert_eq!(
            (whole(&record.method), whole(&record.address)),
            (of.method.clone(), of.address.clone())
        );
        match (&record.body, &of.body) {
            (Some(Content::Text { runs, .. }), Some(sent)) => {
                assert_eq!(whole(runs).as_bytes(), sent)
            }
            (record, sent) => assert!(
                record.is_none() && sent.is_none(),
                "{record:?} and {sent:?}"
            ),
        }
    }
    assert_eq!(said.findings.len(), 3, "{:?}", said.findings);
}

/// A size waits for the font that its text needs, which is asked for once, and is then the size that the font makes.
/// The page's own code writes what a person set, and the time that it is now, where the record had others.
fn a_request_is_made_again() {
    let mut heard = Heard::start(Path::new(RENDERER), &[], Paths::All);
    let page = b"<script>const q = new URLSearchParams(location.search).get('q');
        fetch('/pay', { method: 'POST', body: JSON.stringify({ q, sum: btoa(q), at: Date.now() }) });</script>";
    heard.commit(1, "http://page.test/p?q=one", "", page);
    let first = solve(&mut heard, 1);
    let text = |of: &str| Str::new(of).expect("a short text");
    let compose = |number: u32, record: u32| Compose {
        number,
        record,
        inputs: List::new(vec![ComposeInput {
            source: text("location.search"),
            path: None,
            kind: records::Kind::Text,
            text: text("?q=two"),
        }])
        .expect("one"),
        replies: List::new(Vec::new()).expect("none"),
        time: 4_102_444_800_000,
        seed: 1,
        cookies: List::new(Vec::new()).expect("none"),
    };
    for (number, record) in [(7, first.records[0].number), (8, 1000)] {
        heard
            .renderer
            .composes(Document(1), &compose(number, record));
    }
    heard.renderer.say(&ToRenderer::Solve {
        document: Document(1),
        work: WORK,
        memory: u64::MAX,
        at: 0,
    });
    let said = solve(&mut heard, 1);
    assert!(said.asked.is_empty(), "it sends nothing: {:?}", said.asked);
    let [
        (8, records::Composed::Gone),
        (7, records::Composed::Same { record, changed }),
    ] = &said.composed[..]
    else {
        panic!("{:?}", said.composed);
    };
    let runs = record.runs();
    let texts = changed
        .iter()
        .filter_map(|run| runs[*run as usize].text.as_deref());
    let texts: Vec<&str> = texts.collect();
    assert!(
        texts.contains(&"two") && texts.contains(&"dHdv"),
        "{texts:?}"
    );
    let at = texts.iter().filter_map(|of| of.parse().ok());
    assert!(at.max() >= Some(4_102_444_800_000_u64), "{texts:?}");
    heard.end();
}

fn a_size_waits_for_its_font() {
    let page = b"<body style='font: 20px Ahem'><b id=b>xxx</b><script>
        try { if (b.offsetWidth == 60 && getComputedStyle(b.parentNode).width == '1264px') document.write(name); }
        catch (e) { document.write(e + name); }</script>";
    let mut heard = Heard::start(Path::new(RENDERER), &[], Paths::All);
    for number in [1, 2] {
        heard.commit(number, "http://a.test/", "", page);
        let said = solve(&mut heard, number);
        assert!(said.gaps.is_empty(), "{:?}", said.gaps);
        assert_eq!(said.findings.len(), 1, "{:?}", said.findings);
    }
    heard.end();
}

/// Each element and import asks with the destination of its own, and what comes back is used as that.
fn each_destination_crosses() {
    let page = b"<link rel=stylesheet href=/s.css><img src=/a.png><p id=p></p><script src=/s.js></script>
        <script type=module>
        import json from '/j.json' with { type: 'json' };
        import text from '/t.txt' with { type: 'text' };
        await fetch('/f');
        if (json.is && text == 'text' && getComputedStyle(p).display == 'inline') document.body.innerHTML = name;
        </script>";
    let server = |asked: &Asked| {
        if asked.way.forced || asked.way.pinned {
            return Answer::Unsent;
        }
        let made = |kind: &str, body: &[u8]| {
            Answer::Reply(Reply {
                headers: vec![("Content-Type".to_owned(), kind.as_bytes().to_vec())],
                ..reply(&asked.address, 200, body.to_vec())
            })
        };
        match &asked.address[..] {
            "http://a.test/s.css" => made("text/css", b"p { display: inline }"),
            "http://a.test/a.png" => made("image/png", PNG),
            "http://a.test/j.json" => made("application/json", b"{\"is\":true}"),
            "http://a.test/t.txt" => made("text/plain", b"text"),
            _ => made("text/javascript", b""),
        }
    };
    let mut heard = Heard::start(Path::new(RENDERER), &[], Paths::All);
    heard.commit(1, "http://a.test/", "", page);
    let said = solve_with(&mut heard, 1, server);
    heard.end();
    let asked: BTreeMap<_, _> = said
        .asked
        .iter()
        .map(|of| {
            (
                of.address.rsplit('/').next().expect("a name"),
                of.destination.clone(),
            )
        })
        .collect();
    let stated = [
        ("a.png", Destination::Image),
        ("f", Destination::None),
        ("j.json", Destination::Json),
        ("s.css", Destination::Style),
        ("s.js", Destination::Script),
        ("t.txt", Destination::Text),
    ];
    assert_eq!(asked, BTreeMap::from(stated));
    assert_eq!(said.findings.len(), 1, "{:?}", said.findings);
}

/// Each letter is as wide as the text is high.
const AHEM: &[u8] = include_bytes!("../../renderer/layout/tests/Ahem.ttf");
/// An image of 3 by 2.
const PNG: &[u8] = b"\x89PNG\x0D\x0A\x1A\x0A\x00\x00\x00\x0DIHDR\x00\x00\x00\x03\x00\x00\x00\x02\x08\x00\x00\x00\x00\xB8\x1F9\xC6\x00\x00\x00\x0BIDATx\xDAc`\x80\x00\x00\x00\x08\x00\x01\x24\xFC\x04r\x00\x00\x00\x00IEND\xAEB`\x82";

/// Whether a renderer broke the conversation as it should have.
type IsExpected = fn(&Broken) -> bool;

/// A page finds what the visit has, and says of its own path, and of no other, what it did and when.
fn a_visit_finds_what_another_left() {
    const FIRST: &str = "<title>one</title><script>
        document.cookie = 'c=1; path=/'; localStorage.a = 'b'; sessionStorage.clear(); delete localStorage.a;
        history.pushState({ n: 7 }, '', '/q'); history.replaceState({ n: 8 }, '');
        if (name === 'other') { document.cookie = 'other=1'; location = '/other'; }
        setTimeout(() => { document.title = 'late'; history.go(-3); location.href = '/next'; }, 2000);</script>";
    const SECOND: &str = "<title></title><a href=/to target=there></a><script>
        document.title = [document.referrer, document.cookie, localStorage.a, sessionStorage.b, history.state.n, history.length,
            innerWidth, outerHeight, screen.width, matchMedia('(width: 700px)').matches];
        document.links[0].click(); location.reload();</script>";
    let text = |of: &str| Str::new(of).expect("short");
    let title = |of: &str| Did::Title { title: text(of) };
    let mut heard = Heard::start(Path::new(RENDERER), &[], Paths::Visit);
    let before = Opens {
        before: 2,
        ..opens("https://a.test/p")
    };
    heard.renderer.open(Document(1), (WORK, u64::MAX), &before);
    heard
        .renderer
        .reads(Document(1), 0, FIRST.as_bytes(), Some(0));
    let first = solve(&mut heard, 1);
    assert_eq!(first.gaps, Vec::<String>::new());
    let states = first.did.iter().filter_map(|(_, did)| match did {
        Did::Entry { state, .. } => Some(state.clone()),
        _ => None,
    });
    let states: Vec<_> = states.collect();
    assert_ne!(states[0], states[1]);
    let entry = |state: &Bytes<_>, how| Did::Entry {
        address: text("https://a.test/q"),
        state: state.clone(),
        how,
    };
    let stored = |value: Option<&str>| Did::Stored {
        area: Area::Local,
        key: Some(text("a")),
        value: value.map(text),
    };
    let leaves = |to: Target| Did::Leaves { to };
    let next = Target {
        method: Str::new("GET").expect("short"),
        address: text("https://a.test/next"),
        headers: List::new(Vec::new()).expect("short"),
        body: None,
        replaces: false,
        window: text(""),
        policy: Str::new("").expect("short"),
        download: None,
        stands: Disposition::Front,
        popup: None,
        other: None,
        is_of_link: false,
        is_of_form: false,
    };
    let expected = [
        Did::Cookie {
            cookie: text("c=1; path=/"),
        },
        stored(Some("b")),
        Did::Stored {
            area: Area::Session,
            key: None,
            value: None,
        },
        stored(None),
        entry(&states[0], How::Pushed),
        entry(&states[1], How::Replaced),
        title("one"),
        // A page that names none has its origin's.
        Did::Icon {
            address: text("https://a.test/favicon.ico"),
        },
        Did::ContentLoaded,
        Did::Loaded,
        title("late"),
        leaves(next.clone()),
        Did::Goes { delta: Delta(-3) },
    ];
    let mut said: Vec<_> = first.did.iter().map(|(_, did)| did.clone()).collect();
    // The title and the icon are seen where a run of the path ends, which is none of the page's own moments.
    let key = |did: &Did| expected.iter().position(|of| of == did);
    said.sort_by_key(key);
    assert_eq!(said, expected);
    assert!(first.did.iter().all(|(at, did)| {
        let is_late = key(did).expect("one of them") > key(&Did::Loaded).expect("it is");
        (*at >= 2000) == is_late
    }));
    let item = |key: &str, value: &str| Item {
        key: text(key),
        value: text(value),
    };
    let size = |width, height| Size { width, height };
    let found = Opens {
        window: Window {
            page: size(700, 500),
            zoom: Zoom::ONE,
            scale: Zoom::ONE,
            whole: Bounds {
                left: -5,
                top: 7,
                width: 710,
                height: 600,
            },
            screen: size(1600, 900),
            owner: Owner::NONE,
            is_hidden: false,
            is_popup: false,
            is_full: false,
        },
        referrer: text("https://b.test/"),
        cookies: List::new(vec![text("c=1; Path=/")]).expect("short"),
        local: List::new(vec![item("a", "l")]).expect("short"),
        session: List::new(vec![item("b", "s")]).expect("short"),
        state: states[1].clone(),
        before: 1,
        behind: 1,
        ..opens("https://a.test/q")
    };
    heard.renderer.open(Document(2), (WORK, u64::MAX), &found);
    heard
        .renderer
        .reads(Document(2), 0, SECOND.as_bytes(), Some(0));
    let second = solve(&mut heard, 2);
    let title = title("https://b.test/,c=1,l,s,8,3,700,600,1600,true");
    let did: Vec<_> = second.did.into_iter().map(|(_, did)| did).collect();
    assert!(
        did.contains(&title) && did.contains(&Did::Reloads),
        "{did:?}"
    );
    let to = did.iter().find_map(|did| match did {
        Did::Leaves { to } => Some(to),
        _ => None,
    });
    let to = to.unwrap_or_else(|| panic!("{did:?}"));
    assert_eq!(
        (&to.method[..], &to.address[..], &to.window[..]),
        ("GET", "https://a.test/to", "there")
    );
    heard.end();
}

/// What breaks the conversation, by how the stand-in does it. `None` where it speaks as it may: the control.
fn breaks() -> [(&'static str, Option<IsExpected>); 23] {
    let bytes = |broken: &Broken| matches!(broken, Broken::Bytes(_));
    let paths = |broken: &Broken| *broken == Broken::Paths(Document(1));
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
        ("between", Some(|b| *b == Broken::Request(Request(1)))),
        ("again", Some(|b| *b == Broken::Request(Request(1)))),
        ("beyond", Some(|b| *b == Broken::Request(Request(2)))),
        ("half", Some(|b| *b == Broken::Cut)),
        ("jump", Some(|b| *b == Broken::Frame(2))),
        ("place", Some(|b| *b == Broken::Frame(1))),
        ("ahead", Some(|b| *b == Broken::Frame(3))),
        // What only the renderer of the visit says, or only that of the solver.
        ("acts", Some(paths)),
        ("draws", Some(paths)),
        ("forces", Some(paths)),
        ("finds", Some(paths)),
        ("names", Some(|b| *b == Broken::Order(Document(1)))),
        (
            "unopened",
            Some(|broken| *broken == Broken::Attack(Document(1))),
        ),
    ]
}

/// A stand-in: document 1 is given whole and document 2 has more to come when it speaks. It has no error output, so where it panics it
/// says that as a gap.
fn stand_in(mode: &str) -> ! {
    static CHANNEL: OnceLock<Channel> = OnceLock::new();
    let mut locked = lockdown(Role::Renderer, &[]);
    let mut channel = CHANNEL.get_or_init(|| locked.channel());
    std::panic::set_hook(Box::new(|panic| {
        let what = Str::cut(&panic.to_string());
        let document = Document(1);
        let mut channel = CHANNEL.get().expect("it was set");
        // Where the zone closed it, the exit code is what is left.
        let _ = channel.write_all(&frame(&ToHost::Gap {
            document,
            what,
            of: Str::cut(""),
            on: On::Page,
        }));
    }));
    let _sealed = locked.seal();
    let mut reader = Reader::default();
    let mut bytes = [0; 4096];
    let mut heard = 0;
    while heard < 5 {
        let count = channel.read(&mut bytes).expect("the zone's channel reads");
        assert!(count > 0, "the zone sends five messages");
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
            of: Str::cut(""),
            on: On::Page,
        })
    };
    let resting = |document| {
        frame(&ToHost::Resting {
            document: Document(document),
            waits: Waits::Nothing,
            at: 0,
            inputs: 0,
            is_awaited: false,
            memory: 0,
            done: 0,
            heard: 0,
            woken: 0,
            again: 0,
            visit: VisitIs::Goes,
        })
    };
    let part = |long: Long| {
        let bytes = long.bytes().expect("short");
        frame(&ToHost::Part {
            document: Document(1),
            bytes: Bytes::new(bytes).expect("short"),
            last: true,
        })
    };
    let asks = |forced, request, headers, bytes| {
        frame(&ToHost::Ask {
            by: None,
            policy: Policy::Unstated,
            referrer: None,
            document: Document(1),
            client: Client::Itself,
            request: Request(request),
            at: 0,
            way: Way {
                forced,
                pinned: false,
            },
            method: Str::new("GET").expect("short"),
            address: Str::new("http://a.test/").expect("short"),
            mode: Mode::Cors,
            credentials: Credentials::Omit,
            cache: Cache::Default,
            redirect: Redirect::Follow,
            destination: Destination::None,
            is_prefetch: false,
            keepalive: false,
            target: None,
            frame: None,
            integrity: Str::new("").expect("short"),
            guards: 0,
            headers,
            bytes,
            wants: Wants::Whole,
        })
    };
    let ask = |request, headers, bytes| asks(false, request, headers, bytes);
    let bytes_of = |request| {
        frame(&ToHost::AskBytes {
            request: Request(request),
            bytes: Bytes::new(*b"abc").expect("short"),
        })
    };
    let drawn = |number, place| {
        let tile = Tile {
            place,
            column: 0,
            row: 0,
            layer: 0,
        };
        let document = Document(1);
        let layer = Layer {
            on: Ground::Page,
            opacity: Number(1.0),
        };
        let frame_of = Frame {
            number,
            at: 0,
            width: 1,
            height: 1,
            left: 0,
            top: 0,
            wheels: 0,
            across: 0,
            down: 0,
            holds: List::new(Vec::new()).expect("short"),
            ground: 0,
            thumb: 0,
            track: 0,
            bars: None,
            writes: None,
            lines: List::new(Vec::new()).expect("none"),
            letters: List::new(Vec::new()).expect("none"),
            scrollers: List::new(Vec::new()).expect("none"),
            stickies: List::new(Vec::new()).expect("none"),
            layers: List::new(vec![layer]).expect("one"),
            tiles: List::new(vec![tile]).expect("short"),
            backdrops: List::new(Vec::new()).expect("none"),
            embeds: List::new(Vec::new()).expect("none"),
            groups: List::new(Vec::new()).expect("none"),
            map: None,
        };
        frame(&ToHost::Drawn {
            document,
            frame: frame_of,
        })
    };
    let changed = |mut bytes: Vec<u8>, at: usize, byte: u8| {
        bytes[at] = byte;
        bytes
    };
    match mode {
        // It says that it heard all.
        "silent" => {
            let heard = channel.write_all(&gap(1, "silent"));
            heard.expect("the zone's channel writes");
            loop {
                std::thread::park();
            }
        }
        // Messages that are as they may be, each another one, without end.
        "gaps" | "records" => {
            let mut said = Vec::new();
            for number in 0u64.. {
                let what = format!("{number:0>200}");
                match mode {
                    "gaps" => said.extend(gap(1, &what)),
                    _ => said.extend(ask(number as u32 + 1, 0, None)),
                }
                if said.len() > 1 << 20 {
                    if channel.write_all(&said).is_err() {
                        std::process::exit(0);
                    }
                    said.clear();
                }
            }
        }
        _ => {}
    }
    // What a path was asked of these texts.
    let asked = |of: Vec<About>| {
        part(Long::Question {
            question: records::Question {
                number: 0,
                before: None,
                sources: List::new(Vec::new()).expect("short"),
                of: List::new(of).expect("short"),
                what: What::Json,
                yes: true,
                given: false,
            },
        })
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
        // One of its headers is owed.
        "between" => [ask(1, 1, None), gap(1, "a")].concat(),
        "again" => [ask(1, 0, None), ask(1, 0, None)].concat(),
        "beyond" => [
            ask(1, 0, Some(3)),
            bytes_of(1),
            ask(2, 0, Some(2)),
            bytes_of(2),
        ]
        .concat(),
        "half" => [ask(1, 0, Some(6)), bytes_of(1)].concat(),
        "jump" => drawn(2, 0),
        "place" => drawn(1, TILES as u32),
        "ahead" => [drawn(1, 0), drawn(2, 0), drawn(3, 0)].concat(),
        "acts" => part(Long::Did {
            at: 0,
            did: Did::Loaded,
        }),
        "draws" => drawn(1, 0),
        "forces" => asks(true, 1, 0, None),
        "finds" => asked(Vec::new()),
        "names" => asked(vec![About {
            text: Some(Words {
                begin: Text::new("a").expect("short"),
                length: 1,
                behind: Some(Behind { text: 0, at: 0 }),
            }),
            from: List::new(Vec::new()).expect("short"),
        }]),
        "unopened" => part(Long::Finding {
            finding: Finding {
                sink: Str::new("eval").expect("short"),
                sources: List::new(Vec::new()).expect("short"),
                steps: List::new(Vec::new()).expect("short"),
                request: None,
                not_asked: false,
                sandbox: 0,
            },
        }),
        mode => panic!("no stand-in is {mode}"),
    };
    channel.write_all(&said).expect("the zone's channel writes");
    if matches!(mode, "cut" | "half") {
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

/// When a timer of the pages that are drawn changes them.
const CHANGES: u32 = 5000;

/// The first picture of a page. It is drawn beside the page, so the page has the time of its change only once the picture is there.
fn first_drawn(heard: &mut Heard, places: &[[u32; 2]]) -> (Frame, Vec<Option<[u8; 3]>>) {
    let mut change = None;
    let frame = loop {
        match heard.next() {
            Event::Said(ToHost::Drawn { frame, .. }) => break frame,
            event if is_change(&event) => change = Some(event),
            event => _ = heard.gives_time(&event),
        };
    };
    if let Some(change) = change {
        heard.gives_time(&change);
    }
    pixels(heard, frame, places)
}

fn is_change(event: &Event) -> bool {
    matches!(event, Event::Said(ToHost::Resting { waits: Waits::Time { at }, .. }) if *at >= CHANGES)
}

/// The next picture of the page.
fn drawn(heard: &mut Heard, places: &[[u32; 2]]) -> (Frame, Vec<Option<[u8; 3]>>) {
    let frame = loop {
        match heard.next() {
            Event::Said(ToHost::Drawn { frame, .. }) => break frame,
            event => heard.gives_time(&event),
        };
    };
    pixels(heard, frame, places)
}

/// A picture with its pixel at each of these places, or none where no tile of it is there.
fn pixels(heard: &Heard, frame: Frame, places: &[[u32; 2]]) -> (Frame, Vec<Option<[u8; 3]>>) {
    let pixel = |[x, y]: &[u32; 2]| {
        let is_there = |tile: &&Tile| [tile.column, tile.row] == [x / TILE, y / TILE];
        let tile = frame.tiles.iter().find(is_there)?;
        let at = tile.place * TILE * TILE + y % TILE * TILE + x % TILE;
        let mut pixel = [[0; 4]];
        heard.renderer.memory().read(at as usize * 4, &mut pixel);
        let [[r, g, b, _]] = pixel;
        Some([r, g, b])
    };
    let pixels = places.iter().map(pixel).collect();
    (frame, pixels)
}

/// The renderer draws the part of a page that the window shows, and another part or another state of it as soon as there is one, while
/// it has no more than two pictures that were not shown.
fn a_page_is_drawn_where_it_is_wanted() {
    const PAGE: &[u8] = b"<!doctype html><style>body { margin: 0; background: #08f } div { height: 3000px }</style><div></div>
        <p id=p style='margin: 0; height: 200px; background: #f80'><script>setTimeout(() => p.style.background = '#0a0', 5000)</script>";
    const BLUE: Option<[u8; 3]> = Some([0, 136, 255]);
    const GREEN: Option<[u8; 3]> = Some([0, 170, 0]);
    let mut heard = Heard::start(Path::new(RENDERER), &[], Paths::Visit);
    let part = |top, bottom| Part {
        left: 0,
        top,
        right: 1280,
        bottom,
    };
    let shown = |frame, top, bottom| ToRenderer::Shown {
        document: Document(1),
        frame,
        wants: Wanted {
            seen: part(top, bottom),
            all: part(top, bottom),
            scrollers: List::new(Vec::new()).expect("none"),
            map: None,
        },
    };
    heard.commit(1, "http://a.test/", "", PAGE);
    heard.renderer.say(&shown(0, 0, 720));
    let places = [[10, 10], [1264, 700], [10, 3100]];
    let (frame, pixels) = first_drawn(&mut heard, &places);
    // Beside the scroll bar.
    assert_eq!([frame.number, frame.width, frame.height], [1, 1265, 3200]);
    assert_eq!(pixels, [BLUE, BLUE, None]);
    // The second is of another moment, and nothing comes behind it before one is shown.
    let (frame, pixels) = drawn(&mut heard, &places);
    assert_eq!((frame.number, pixels), (2, vec![BLUE, BLUE, None]));
    assert!(frame.at >= 5000, "{}", frame.at);
    heard.renderer.say(&shown(2, 2700, 3200));
    let (frame, pixels) = drawn(&mut heard, &places);
    // And no more than that is kept.
    assert_eq!((frame.number, pixels), (3, vec![None, None, GREEN]));
    // What is seen and the tiles beside it come first, and then what lies further off.
    heard.renderer.say(&ToRenderer::Shown {
        document: Document(1),
        frame: 3,
        wants: Wanted {
            seen: part(1024, 1280),
            all: part(0, 3200),
            scrollers: List::new(Vec::new()).expect("none"),
            map: None,
        },
    });
    let places = [[10, 767], [10, 768], [10, 1535], [10, 1536], [10, 3100]];
    let (frame, pixels) = drawn(&mut heard, &places);
    assert_eq!(
        (frame.number, pixels),
        (4, vec![None, BLUE, BLUE, None, GREEN])
    );
    let (frame, pixels) = drawn(&mut heard, &places);
    assert_eq!(
        (frame.number, pixels),
        (5, vec![BLUE, BLUE, BLUE, BLUE, GREEN])
    );
    // Who asks hears which frame has the page as it is by then, also where that is there already.
    heard.renderer.say(&ToRenderer::Input {
        document: Document(1),
        at: 6000,
        input: Input::Draws { number: 7 },
    });
    heard.renderer.say(&ToRenderer::Solve {
        document: Document(1),
        work: WORK,
        memory: u64::MAX,
        at: 6000,
    });
    let said = loop {
        match heard.next() {
            Event::Said(ToHost::IsDrawn { number, frame, .. }) => break [number, frame],
            Event::Said(ToHost::Resting { .. } | ToHost::Moves { .. }) => {}
            event => panic!("{event:?}"),
        }
    };
    assert_eq!(said, [7, 5]);
    heard.end();
}

/// A tile that shows nothing of what changed is not drawn again, and what is below a dialog is as it was.
fn what_stands_still_is_drawn_once() {
    const PAGE: &[u8] = b"<!doctype html><style>
        html { height: 720px; background: linear-gradient(90deg, #f00 50%, #00f 0) }
        div { position: absolute; top: 0; left: 0; height: 700px }
        #ground { width: 1200px; backdrop-filter: blur(4px) invert(1) }
        #dialog { width: 100px; height: 100px; background: #0a0 }</style>
        <div id=ground></div><div id=dialog></div>
        <script>setTimeout(() => dialog.style.left = '1000px', 5000)</script>";
    const GREEN: Option<[u8; 3]> = Some([0, 170, 0]);
    let [red, blue] = [Some([0, 255, 255]), Some([255, 255, 0])];
    let mut heard = Heard::start(Path::new(RENDERER), &[], Paths::Visit);
    heard.commit(1, "http://a.test/", "", PAGE);
    let part = || Part {
        left: 0,
        top: 0,
        right: 1280,
        bottom: 720,
    };
    heard.renderer.say(&ToRenderer::Shown {
        document: Document(1),
        frame: 0,
        wants: Wanted {
            seen: part(),
            all: part(),
            scrollers: List::new(Vec::new()).expect("none"),
            map: None,
        },
    });
    let places = [[50, 50], [300, 50], [1050, 50], [1050, 600]];
    let (before, pixels) = first_drawn(&mut heard, &places);
    assert_eq!(pixels, [GREEN, red, blue, blue]);
    let (frame, pixels) = drawn(&mut heard, &places);
    assert_eq!(pixels, [red, red, GREEN, blue]);
    let place = |frame: &Frame, [x, y]: [u32; 2]| {
        let is_there = |tile: &&Tile| [tile.column, tile.row] == [x / TILE, y / TILE];
        frame.tiles.iter().find(is_there).map(|tile| tile.place)
    };
    let is_kept = places.map(|at| place(&before, at) == place(&frame, at));
    assert_eq!(is_kept, [false, true, false, true]);
    heard.end();
}

fn a_renderer_that_breaks_the_conversation_is_ended() {
    let mut beside = Heard::start(Path::new(RENDERER), &[], Paths::All);
    for (mode, is_expected) in breaks() {
        let mut heard = Heard::stand_in(mode);
        let page = b"<p>";
        heard.commit(1, "http://a.test/", "", page);
        heard.renderer.say(&ToRenderer::Commit {
            document: Document(2),
            paths: Paths::All,
            work: WORK,
            memory: u64::MAX,
        });
        heard.renderer.say(&ToRenderer::Opens {
            document: Document(2),
            bytes: Bytes::new(opens("http://a.test/").bytes()).expect("short"),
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
                Event::Said(_) | Event::Asked(_) => {}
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

/// The bytes that this process holds, where the system says them in a file.
fn held() -> Option<usize> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))?;
    let kilobytes = line.trim().trim_end_matches(" kB").parse::<usize>();
    Some(kilobytes.expect("a number") << 10)
}

/// A renderer that sends without end is read no further than the zone has room for while nobody takes it, and is ended once it said
/// more than the zone keeps of one. One that says nothing more holds no other, nor whoever ends it for longer than its grace.
fn no_renderer_fills_or_holds_the_zone() {
    let start = |mode: &str| {
        let mut heard = Heard::stand_in(mode);
        for number in [1, 2] {
            heard.commit(number, "http://a.test/", "", b"<p>");
        }
        heard
    };
    // Over what the zone keeps of one, in messages of two hundred bytes.
    const MOST: u32 = 3_000_000;
    for mode in ["gaps", "records"] {
        let before = held();
        let mut flood = start(mode);
        let mut silent = start("silent");
        let is_there = silent.next();
        assert!(
            matches!(said(&is_there), ToHost::Gap { what, .. } if **what == *"silent"),
            "{is_there:?}"
        );
        // Another one is solved meanwhile, on a pump of its own, and nothing of the flood is taken.
        let mut honest = Heard::start(Path::new(RENDERER), &[], Paths::All);
        honest.commit(
            1,
            "http://a.test/",
            "",
            b"<script>document.write(name)</script>",
        );
        assert_eq!(solve(&mut honest, 1).findings.len(), 1);
        honest.end();
        let asked = Instant::now();
        silent.renderer.end();
        assert_eq!(silent.next(), Event::Ended(Exit::Killed));
        assert!(asked.elapsed() < 2 * END_GRACE, "{:?}", asked.elapsed());
        let more = held().unwrap_or(0).saturating_sub(before.unwrap_or(0));
        assert!(more < 64 << 20, "{more} bytes are held of what nobody took");
        let mut said = 0;
        let broken = loop {
            match flood.next() {
                Event::Broke(broken) => break broken,
                _ => said += 1,
            }
            assert!(said < MOST, "{mode}: nothing ends it");
        };
        assert_eq!(broken, Broken::Much, "{mode}");
        println!("flood {mode}: ended behind {said} messages");
    }
}

/// A check that fails in the sealed renderer is stated with its place, and the process aborts. The zone's side sends nothing out of
/// order, so the bytes of a document that was not committed go around it.
fn a_reply_is_said_once() {
    // Each record has a question of its own about the one reply, and those before it.
    let page = "<!doctype html><script>fetch('/all').then(r => r.text()).then(text => {
            for (let i = 0; i < 200; i++) if (text.includes('no ' + i + '.')) fetch('/api/' + i);
        });</script>";
    const LONG: usize = 500_000;
    let server = |asked: &Asked| {
        if asked.way.forced || asked.way.pinned {
            return Answer::Unsent;
        }
        let words = (0..200).step_by(2).map(|i| format!("no {i}. "));
        let text = words.collect::<String>() + &"x".repeat(LONG);
        Answer::Reply(reply(&asked.address, 200, text.into_bytes()))
    };
    let mut heard = Heard::start(Path::new(RENDERER), &[], Paths::All);
    heard.commit(1, "http://a.test/", "", page.as_bytes());
    let said = solve_with(&mut heard, 1, server);
    let size = |long: Long| long.bytes().expect("it was said").len();
    let texts: usize = said.texts.iter().map(|text| text.len()).sum();
    let (count, asked) = (said.records.len(), said.questions.len());
    let questions = said.questions.into_iter();
    let questions: usize = questions
        .map(|question| size(Long::Question { question }))
        .sum();
    let records = said.records.into_iter();
    let records: usize = records.map(|record| size(Long::Record { record })).sum();
    let long = said.texts.iter().filter(|text| text.len() > LONG).count();
    assert!(
        count >= 100 && long == 1 && records + questions < 200_000,
        "{count} records of {records} bytes, {asked} questions of {questions} bytes, {} texts of {texts} bytes, {long} of them of the whole reply",
        said.texts.len()
    );
    heard.end();
}

fn a_crash_is_stated() {
    let (ours, theirs) = channel();
    let program = Path::new(RENDERER);
    let child = Sandboxed::spawn(Spec {
        role: Role::Renderer,
        program,
        args: &[program.as_os_str()],
        env: &[],
        read: &[],
        channel: theirs,
        region: Some(&Region::new(MEMORY)),
        priority: Priority::UserBlocking,
    });
    let pump = Pump::new();
    let mut peer = pump.add(
        child.unwrap_or_else(|refused| panic!("{}", refused.0)),
        ours,
    );
    peer.send(frame(&ToRenderer::Body {
        document: Document(1),
        at: 0,
        bytes: Bytes::new(*b"a").expect("short"),
        last: true,
        length: 0,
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
        what.contains("lib.rs") && what.contains("it was committed"),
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
    a_frame_that_is_given_up_is_nobody_s();
    requests_are_asked_and_answered();
    a_request_is_made_again();
    each_destination_crosses();
    a_size_waits_for_its_font();
    a_visit_finds_what_another_left();
    a_page_is_drawn_where_it_is_wanted();
    what_stands_still_is_drawn_once();
    a_renderer_that_breaks_the_conversation_is_ended();
    no_renderer_fills_or_holds_the_zone();
    a_reply_is_said_once();
    a_crash_is_stated();
    println!("renderer_process: every test passed");
}
