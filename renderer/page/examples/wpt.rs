//! Runs tests of the web platform tests in a page each and says what each came to. `wpt <checkout> <path>...`: a path names a test, as
//! `streams/readable-streams/tee.any.js` or an HTML file, or a directory, all of whose tests run. A request is answered with the file
//! of its path, and the page's clock goes on by itself. With `-v` every test that failed says why.
//!
//! Residual: a test that asks a server to compute an answer, as `.py` files do, finds none, and one for a worker or another window does
//! not run. The runner over the messages serves them; until then a directory's count leaves those out.

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

use renderer_base::Work;
use renderer_heap::{Value, World};
use renderer_html::Parser;
use renderer_js::interpret::Rest as Script;
use renderer_page::{Answer, ImageFile, Pages, Reply, Rest, Use, Visit};
use std::path::{Path, PathBuf};

const HOST: &str = "http://web-platform.test:8000";

/// What a file of sound or video says of itself.
fn media(body: &[u8]) -> Answer {
    let facts = media::facts(body);
    Answer::Media(facts.map(|of| (of.size.unwrap_or_default(), of.duration)))
}

/// What a page prints of its tests, beside what testharness.js does.
const REPORT: &str = "setup({ output: false }); add_result_callback(function (test) { print((test.status === 0 ? 'PASS ' : 'FAIL ') + test.name + (test.message ? ': ' + test.message : '')); }); add_completion_callback(function (tests, status) { print('ENDED ' + status.status + ' ' + (status.message || '')); });";

fn kind_of(path: &str) -> &'static str {
    match path.rsplit('.').next().expect("a last part") {
        "js" => "text/javascript",
        "json" => "application/json",
        "css" => "text/css",
        "html" | "htm" => "text/html",
        "xml" => "application/xml",
        "xhtml" | "xht" => "application/xhtml+xml",
        "svg" => "image/svg+xml",
        "wasm" => "application/wasm",
        _ => "text/plain",
    }
}

/// The document of a test: of one in JavaScript that which the server of the tests makes of it.
fn markup(root: &Path, path: &str) -> String {
    let source = std::fs::read(root.join(path)).expect("a test that is read");
    let source = String::from_utf8_lossy(&source).into_owned();
    if !path.ends_with(".js") {
        return source;
    }
    let meta = source
        .lines()
        .take_while(|line| line.starts_with("//") || line.trim().is_empty());
    let scripts = meta.filter_map(|line| {
        line.trim_start_matches("//")
            .trim()
            .strip_prefix("META: script=")
    });
    let scripts: String = scripts
        .map(|script| format!("<script src=\"{script}\"></script>"))
        .collect();
    format!(
        "<!doctype html><meta charset=utf-8><script>self.GLOBAL = {{ isWindow: () => true, isWorker: () => false, isShadowRealm: () => false }};</script><script src=/resources/testharness.js></script><script src=/resources/testharnessreport.js></script>{scripts}<div id=log></div><script src=\"/{path}\"></script>"
    )
}

/// The lines that a page printed.
fn run(root: &Path, path: &str) -> Vec<String> {
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    pages.measures_with(Box::new(ahem::Ahem::read()));
    pages.reads_images_with(Box::new(|_: Vec<u8>, _: Option<&str>| {
        Some(ImageFile::of([1; 2], 1))
    }));
    let heap = renderer_page::heap(1 << 31);
    let mut world = World::new(&heap);
    let address = format!(
        "{HOST}/{}",
        path.replace(".any.js", ".any.html")
            .replace(".window.js", ".window.html")
    );
    let sources = [("location.href", &address[..])];
    let visit = Visit {
        is_plain: true,
        ..Visit::of(&sources)
    };
    pages.open(&mut world, &visit);
    let parser = Pages::parser(&world);
    let given = store.name(&markup(root, path));
    Parser::feed(&mut world.mem, parser, Value::name(given.0));
    Parser::close(&mut world.mem, parser);
    let (mut waited, mut told, mut printed) = (0.0, 0, Vec::new());
    loop {
        let rest = pages.run(&mut world, &mut Work::new(1 << 20));
        printed.append(&mut pages.interpreter.printed);
        match rest {
            Rest::Quantum | Rest::Script(Script::Quantum) => {}
            Rest::Full | Rest::Script(Script::Full) => {
                world.collect();
                if !heap.has_room() {
                    printed.push("FULL the page takes 2 GB".to_owned());
                    return printed;
                }
            }
            Rest::Script(Script::Missing(code)) => {
                let _ = renderer_js::make(&store, code, u32::MAX >> 1);
            }
            Rest::Script(Script::Pattern(id)) => {
                renderer_js::pattern::make(&store, id, u32::MAX >> 1)
            }
            Rest::Script(Script::Read { text, entry, .. }) => {
                let _ = renderer_js::read(&store, &mut world, text, entry, u32::MAX >> 1);
            }
            Rest::Script(Script::Gap(what)) => {
                printed.push(format!("GAP {what}"));
                pages.abandon(&mut world);
            }
            Rest::Script(rest) => panic!("a plain page rests at {rest:?}"),
            Rest::Ask(asked) => {
                let sent = pages.sent(&world, asked);
                let place = sent.address.strip_prefix(HOST).unwrap_or("/none");
                let place = place.split(['?', '#']).next().expect("a first part");
                let found = match place {
                    "/resources/testharnessreport.js" => Ok(REPORT.as_bytes().to_vec()),
                    place => std::fs::read(root.join(&place[1..])),
                };
                let is_far = sent.loads != 0 || sent.frame.is_some() && sent.is_far(HOST);
                let answer = match found {
                    _ if is_far => Answer::Elsewhere,
                    Ok(_) if asked.purpose == Use::Image => Answer::Image(ImageFile::of([1; 2], 1)),
                    Ok(body) if asked.purpose == Use::Media => media(&body),
                    Ok(body) => Answer::Reply(Reply {
                        url: sent.address.clone(),
                        status: 200,
                        headers: vec![("content-type".to_owned(), kind_of(place).to_owned())],
                        body: body.into(),
                        ..Reply::default()
                    }),
                    Err(_) => Answer::Failed,
                };
                pages.answer(&mut world, asked.id, asked.id, answer);
            }
            Rest::Waits { requests: 0, time } => {
                waited += time.unwrap_or(0.0);
                if waited > 60_000.0 {
                    return printed;
                }
            }
            Rest::Waits {
                requests,
                time: None,
            } => {
                printed.push(format!("WAITS for the answers of {requests}"));
                return printed;
            }
            Rest::Done => return printed,
            // What the page tells who runs it, or that it waits for that one forever.
            rest => {
                told += 1;
                if told == 10_000 {
                    printed.push(format!("RESTS at {rest:?}"));
                    return printed;
                }
            }
        }
    }
}

fn tests(root: &Path, path: &str, all: &mut Vec<String>) {
    let whole = root.join(path);
    if !whole.is_dir() {
        return all.push(path.to_owned());
    }
    let mut names: Vec<PathBuf> = std::fs::read_dir(&whole)
        .expect("a directory")
        .map(|entry| entry.expect("an entry").path())
        .collect();
    names.sort();
    for name in names {
        let below = name
            .strip_prefix(root)
            .expect("below the checkout")
            .to_string_lossy()
            .into_owned();
        let is_test = [".any.js", ".window.js", ".html", ".htm"]
            .iter()
            .any(|end| below.ends_with(end));
        if name.is_dir() && !below.ends_with("resources") || is_test && !below.contains("-manual") {
            tests(root, &below, all);
        }
    }
}

fn main() {
    let mut given: Vec<String> = std::env::args().skip(1).collect();
    let says = given.iter().any(|given| given == "-v");
    given.retain(|given| given != "-v");
    let root = PathBuf::from(given.remove(0));
    let mut all = Vec::new();
    for path in &given {
        tests(&root, path, &mut all);
    }
    let (mut passed, mut failed) = (0, 0);
    for path in all {
        let lines = run(&root, &path);
        let count = |start: &str| lines.iter().filter(|line| line.starts_with(start)).count();
        let (good, bad) = (count("PASS "), count("FAIL "));
        let end = lines.iter().find(|line| line.starts_with("ENDED "));
        let end = end.map_or("did not end", |line| {
            if line.starts_with("ENDED 0") {
                ""
            } else {
                &line[..]
            }
        });
        println!("{path}: {good} passed, {bad} failed {end}");
        (passed, failed) = (passed + good, failed + bad);
        for line in lines
            .iter()
            .filter(|line| says && !line.starts_with("PASS "))
        {
            println!("  {line}");
        }
    }
    println!("{passed} passed, {failed} failed");
}
