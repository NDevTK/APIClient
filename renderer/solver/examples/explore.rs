//! Explores a saved document as the solver does and says how its paths ended:
//! `explore <file> [name=text]... [@<list>] [^<directory>] [+<memory>] [%<cookie>]... [!<gone>] [~<seed>] [visit] [json] [<work>]`, with the sources and the list of `visit`, and as much work in
//! millions of units, in turns as long as the product's. What the list does not name fails, and what is only a forced path's does not leave.
//! With a directory, the document's origin serves the files of that to every path, or with `visit` to the visit alone, and refuses whatever else the visit asks for with a 401.
//! What comes of a request comes behind some work, as in the product, and of two that are asked one after the other the second may come first: in
//! another order with another seed. A turn is longer by as many units as the number of the seed, so that each path stands elsewhere where another goes on.
//! The memory is in megabytes, and a cookie is as `Set-Cookie` has it. `json` has each record as a line of JSON: the work until it, of each run of its method, address, headers and body what it says
//! and the sources that it is from, and what may stand in those that say nothing; and what may stand there better, once that is known.

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

use renderer_js::store::Store;
use renderer_page::Visit;
use renderer_solver::record::{Body, Field, Hole, Node, Record, Runs, Value, Why, Wired};
use renderer_solver::{Answer, Ask, Came, Destination, Explorer, Reply, Waits};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

/// How much work the product gives each turn: `QUANTUM` of renderer_process.
const QUANTUM: u32 = 1000;

/// How much work the product does in a millisecond: 180M units in 60 seconds, as docs/scheduler-policy.md states of live sites.
const MILLISECOND: u64 = 3000;

/// What came of the requests, the first to come first, by the work that is done by then and the number of the request.
///
/// How long a reply takes is a placeholder: from 10 to 400 milliseconds, evenly by its logarithm, drawn by a digest of the address, so that a
/// request has the same with another order of the paths. What settles it is how long those of live sites take.
#[derive(Default)]
struct Late {
    all: BTreeMap<(u64, u32), Came>,
    seed: u64,
    /// The time that went by while nothing was to be done, as work.
    idle: u64,
}

impl Late {
    /// It is said behind so much work.
    fn puts(&mut self, done: u64, ask: &Ask, answer: Option<Answer>) {
        let mut digest = DefaultHasher::new();
        (self.seed, &ask.sent.address).hash(&mut digest);
        let part = (digest.finish() >> 32) as f64 / f64::from(u32::MAX);
        let (took, came) = match answer {
            Some(answer) => {
                let took = (10.0 * math::pow(40.0, part)).round();
                (took as u64, Came::Answer { answer, took })
            }
            // Who refuses to send it says so at once, in another process.
            None => (1, Came::Unsent),
        };
        let due = done + self.idle + took * MILLISECOND;
        self.all.insert((due, ask.number), came);
    }

    /// The next that is there once so much work is done, or without any more of it where nothing else is to be done.
    fn takes(&mut self, done: u64, is_idle: bool) -> Option<(u32, Came)> {
        let first = self.all.first_entry()?;
        let due = first.key().0;
        if due > done + self.idle {
            if !is_idle {
                return None;
            }
            self.idle = due - done;
        }
        let ((_, number), came) = first.remove_entry();
        Some((number, came))
    }
}

/// A text of a record, with what stands for each part that no example is known of.
fn whole(runs: &Runs) -> String {
    let runs = runs.iter();
    let texts = runs.map(|run| run.text.as_deref().unwrap_or("{unknown}"));
    texts.collect()
}

fn quoted(text: &str) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    String::from_utf16_lossy(&renderer_base::json::quoted(&units))
}

fn listed(of: impl Iterator<Item = String>) -> String {
    format!("[{}]", of.collect::<Vec<_>>().join(","))
}

fn runs_in_json(record: &Record, runs: &Runs) -> String {
    listed(runs.iter().map(|run| {
        let text = run.text.as_deref().map_or("null".to_owned(), quoted);
        let from = run.from.iter().map(|place| {
            let name = quoted(&record.sources[place.source as usize].name);
            let path = place.path.as_deref().map_or("null".to_owned(), quoted);
            format!("[{name},{path}]")
        });
        format!("{{\"text\":{text},\"from\":{}}}", listed(from))
    }))
}

fn body_in_json(record: &Record, body: &Body) -> String {
    let runs = |of: &Runs| runs_in_json(record, of);
    match body {
        Body::Text { kind, runs: of } => {
            format!("{{\"type\":{},\"text\":{}}}", quoted(kind), runs(of))
        }
        Body::Json { kind, nodes } => {
            let node = |of: &Node| {
                let name = of.name.as_ref().map_or("null".to_owned(), runs);
                let value = match &of.value {
                    Value::Object { count, is_open } => {
                        format!("\"is\":\"object\",\"count\":{count},\"open\":{is_open}")
                    }
                    Value::List(count) => format!("\"is\":\"list\",\"count\":{count}"),
                    Value::Leaf { kind, runs: of } => {
                        let kind = kind.map_or("null".to_owned(), |kind| format!("\"{kind:?}\""));
                        format!("\"is\":{kind},\"runs\":{}", runs(of))
                    }
                };
                format!("{{\"depth\":{},\"name\":{name},{value}}}", of.depth)
            };
            let nodes = listed(nodes.iter().map(node));
            format!("{{\"type\":{},\"nodes\":{nodes}}}", quoted(kind))
        }
        Body::Form { kind, entries } => {
            let entries = listed(entries.iter().map(|of| {
                let file = of.file.as_ref().map_or("null".to_owned(), runs);
                let (name, value) = (runs(&of.name), runs(&of.value));
                format!("{{\"name\":{name},\"runs\":{value},\"file\":{file}}}")
            }));
            format!("{{\"type\":{},\"entries\":{entries}}}", quoted(kind))
        }
        Body::Bytes { length } => format!("{{\"length\":{length}}}"),
        Body::Wire { kind, form, fields } => {
            let field = |of: &Field| {
                let name = of.name.as_deref().map_or("null".to_owned(), quoted);
                let value = match &of.value {
                    Wired::Message(count) => format!("\"is\":\"message\",\"count\":{count}"),
                    Wired::Frames(count) => format!("\"is\":\"frames\",\"count\":{count}"),
                    Wired::Leaf { kind, runs: of } => {
                        format!("\"is\":\"{kind:?}\",\"runs\":{}", runs(of))
                    }
                    Wired::Bytes(of) => format!("\"is\":\"bytes\",\"runs\":{}", runs(of)),
                };
                let (depth, tag) = (of.depth, of.tag);
                format!("{{\"depth\":{depth},\"tag\":\"{tag:?}\",\"name\":{name},{value}}}")
            };
            let fields = listed(fields.iter().map(field));
            format!(
                "{{\"type\":{},\"form\":\"{form:?}\",\"fields\":{fields}}}",
                quoted(kind)
            )
        }
    }
}

/// What may stand in the place of a run without a text: its number, its kind, its name in the page's code, and why.
fn hole_in_json(of: &Hole) -> String {
    let (why, said) = match &of.stands.why {
        Why::Elsewhere(said) => ("elsewhere", quoted(said)),
        Why::Asked => ("asked", "null".to_owned()),
        Why::Page(said) => ("page", quoted(said)),
        Why::Server(list) => ("server", list.as_deref().map_or("null".to_owned(), quoted)),
        Why::Made => ("made", "null".to_owned()),
    };
    let called = of.called.as_deref().map_or("null".to_owned(), quoted);
    let (run, kind, text) = (of.run, of.kind, quoted(&of.stands.text));
    format!(
        "{{\"run\":{run},\"kind\":\"{kind:?}\",\"called\":{called},\"optional\":{},\"text\":{text},\"why\":\"{why}\",\"said\":{said}}}",
        of.is_optional
    )
}

fn in_json(record: &Record, at: u64) -> String {
    let body = record.body.as_ref();
    let body = body.map_or("null".to_owned(), |body| body_in_json(record, body));
    let holes = listed(record.holes.iter().map(hole_in_json));
    let uncalled = record.uncalled.as_deref();
    let uncalled = uncalled.map_or("null".to_owned(), quoted);
    let made_up = listed(record.made_up.iter().map(|of| quoted(of)));
    let [method, address] = [&record.method, &record.address].map(|of| runs_in_json(record, of));
    let headers = record.headers.iter();
    let headers = listed(headers.map(|(name, value)| {
        let value = runs_in_json(record, value);
        format!("[{},{value}]", quoted(name))
    }));
    let offers = record.sources.iter().filter(|of| of.offers.is_some());
    let offers = listed(offers.map(|of| quoted(&of.name)));
    let number = record.number;
    let example_of = record
        .example_of
        .map_or("null".to_owned(), |of| of.to_string());
    format!(
        "{{\"at\":{at},\"number\":{number},\"example_of\":{example_of},\"method\":{method},\"address\":{address},\"headers\":{headers},\"body\":{body},\"holes\":{holes},\"offers\":{offers},\"uncalled\":{uncalled},\"made_up\":{made_up}}}"
    )
}

/// Of each file that came as a script, as a line of JSON: where its functions stand, from and to a unit, and whether some path called them.
fn say_functions(store: &Store, called: &HashSet<u32>, came: &BTreeMap<String, PathBuf>) {
    let mut sources: Vec<u32> = called.iter().map(|of| store.source_number(*of)).collect();
    sources.sort_unstable();
    sources.dedup();
    let mut functions = HashMap::new();
    for source in sources.into_iter().map(|of| store.source(of)) {
        let all = (0..).zip(&source.tree.functions).map(|(i, function)| {
            let is_called = called.contains(&(source.first_code + i));
            format!("[{},{},{is_called}]", function.from, function.to)
        });
        functions.insert(source.text.to_string(), listed(all));
    }
    for (address, file) in came {
        let text = String::from_utf8_lossy(&std::fs::read(file).expect("it was read")).into_owned();
        let functions = functions.get(&text).map_or("[]", |of| &of[..]);
        println!("{{\"came\":{},\"functions\":{functions}}}", quoted(address));
    }
}

/// The type of a file, by its name as servers do it.
fn kind_of(path: &str) -> &'static str {
    match Path::new(path).extension().and_then(|of| of.to_str()) {
        Some("css") => "text/css",
        Some("html") => "text/html",
        Some("json") => "application/json",
        Some("png") => "image/png",
        Some("svg") => "image/svg+xml",
        Some("wasm") => "application/wasm",
        Some("woff2") => "font/woff2",
        _ => "text/javascript",
    }
}

/// The file of the directory that the origin serves at the address.
fn served(directory: &Path, origin: &str, address: &str) -> Option<PathBuf> {
    let path = address.strip_prefix(origin)?;
    let path = path.split(['?', '#']).next()?.strip_prefix('/')?;
    let is_plain = !path.is_empty() && path.split('/').all(|part| !matches!(part, "" | "." | ".."));
    let file = directory.join(path);
    (is_plain && file.is_file()).then_some(file)
}

/// It ends as the product does where memory ends.
#[global_allocator]
static MEMORY: Prof = Prof;
use std::alloc::{GlobalAlloc, Layout};
use std::cell::Cell;
use renderer_heap::Counting;
struct Prof;
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Prof {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 { let at = unsafe { Counting.alloc(layout) }; made(at, layout.size()); at }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 { let at = unsafe { Counting.alloc_zeroed(layout) }; made(at, layout.size()); at }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) { gone(at); unsafe { Counting.dealloc(at, layout) } }
    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 { gone(at); let at = unsafe { Counting.realloc(at, layout, size) }; made(at, size); at }
}

const EACH: isize = 128 << 10;
thread_local! {
    static LEFT: Cell<isize> = const { Cell::new(EACH) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
    static MAY: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
    static LIVE: std::cell::RefCell<std::collections::HashMap<usize, (usize, std::backtrace::Backtrace)>> = std::cell::RefCell::new(Default::default());
}

fn slot(at: *mut u8) -> usize { ((at as usize >> 4).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 44) & 0xF_FFFF }

fn made(at: *mut u8, size: usize) {
    if BUSY.get() { return; }
    let left = LEFT.get() - size as isize;
    if left > 0 { LEFT.set(left); return; }
    LEFT.set(EACH);
    BUSY.set(true);
    let trace = std::backtrace::Backtrace::force_capture();
    LIVE.with_borrow_mut(|live| live.insert(at as usize, (size.max(EACH as usize), trace)));
    MAY.with_borrow_mut(|may| { if may.is_empty() { may.resize(1 << 20, 0); } may[slot(at)] += 1; });
    BUSY.set(false);
}

fn gone(at: *mut u8) {
    if BUSY.get() { return; }
    let is = MAY.with_borrow(|may| may.get(slot(at)).is_some_and(|n| *n > 0));
    if !is { return; }
    BUSY.set(true);
    if LIVE.with_borrow_mut(|live| live.remove(&(at as usize))).is_some() { MAY.with_borrow_mut(|may| may[slot(at)] -= 1); }
    BUSY.set(false);
}

pub fn profile() {
    BUSY.set(true);
    LIVE.with_borrow(|live| {
        let mut by: std::collections::HashMap<String, usize> = Default::default();
        let mut all = 0;
        for (size, trace) in live.values() {
            all += size;
            let text = trace.to_string();
            let mut said = Vec::new();
            for line in text.lines() {
                let line = line.trim();
                let Some((n, name)) = line.split_once(": ") else { continue };
                if n.parse::<u32>().is_err() || !name.contains("renderer") || name.contains("Prof") { continue; }
                let name = name.replace("renderer_", "");
                if said.len() < 7 { said.push(name); }
            }
            *by.entry(said.join(" < ")).or_default() += size;
        }
        let mut by: Vec<_> = by.into_iter().collect();
        by.sort_by_key(|of| std::cmp::Reverse(of.1));
        eprintln!("PROF all {:.1} MB in {} samples", all as f64 / 1e6, live.len());
        for (name, size) in by.iter().take(400) { eprintln!("PROF {:.1} {name}", *size as f64 / 1e6); }
    });
}


/// How many megabytes the process had at most, where the system says it in the way of Linux.
fn most_memory() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))?;
    let kilobytes: u64 = line.trim().strip_suffix(" kB")?.parse().ok()?;
    Some(kilobytes / 1024)
}

fn main() {
    let mut given = std::env::args().skip(1);
    let file = given.next().expect("a file");
    let (mut sources, mut files, mut most) = (Vec::new(), HashMap::new(), u64::MAX);
    let (mut directory, mut memory, mut says_json) = (None, None, false);
    let (mut is_visits_alone, mut cookies, mut gone) = (false, Vec::new(), None);
    let mut late = Late::default();
    for given in given {
        if let Some(list) = given.strip_prefix('@') {
            let list = std::fs::read_to_string(list).expect("a list that is read");
            let pairs = list.lines().filter_map(|line| line.split_once('\t'));
            files.extend(pairs.map(|(address, file)| (address.to_owned(), file.to_owned())));
        } else if let Some(of) = given.strip_prefix('^') {
            directory = Some(PathBuf::from(of));
        } else if let Some(megabytes) = given.strip_prefix('+') {
            memory = Some(megabytes.parse::<usize>().expect("a number") << 20);
        } else if let Some(millions) = given.strip_prefix('!') {
            gone = Some(millions.parse::<u64>().expect("a number") * 1_000_000);
        } else if let Some(seed) = given.strip_prefix('~') {
            late.seed = seed.parse().expect("a number");
        } else if let Some(cookie) = given.strip_prefix('%') {
            cookies.push(cookie.to_owned());
        } else if given == "json" {
            says_json = true;
        } else if given == "visit" {
            is_visits_alone = true;
        } else if let Some((name, text)) = given.split_once('=') {
            sources.push((name.to_owned(), text.to_owned()));
        } else {
            most = given.parse::<u64>().expect("a number") * 1_000_000;
        }
    }
    let sources: Vec<(&str, &str)> = sources
        .iter()
        .map(|(name, text)| (&name[..], &text[..]))
        .collect();
    let href = sources.iter().find(|(name, _)| *name == "location.href");
    let href = href.and_then(|(_, href)| url::Url::parse(href, None));
    let origin = href.map_or_else(String::new, |href| href.origin().to_string());
    let markup = std::fs::read(&file).expect("a file that is read");
    let store = renderer_page::asked_store();
    let mut explorer = Explorer::new(
        &store,
        &String::from_utf8_lossy(&markup),
        &Visit {
            cookies: &cookies.iter().map(String::as_str).collect::<Vec<_>>(),
            ..Visit::of(&sources)
        },
    );
    explorer.measures_with(Box::new(ahem::Ahem::read()));
    if let Some(memory) = memory {
        explorer.limit(memory);
    }
    let (mut came, mut gaps) = (BTreeMap::new(), BTreeMap::new());
    let mut asked = BTreeSet::new();
    let (mut ended, mut thrown) = (0, 0);
    let (mut taken, mut done, mut count, mut times) = (0, 0, 0, 0);
    let mut end = "the work that it was given is done";
    while done < most {
        taken += 1;
        if gone.is_some_and(|each| done >= each * (times + 1)) {
            times += 1;
            // No world has room in so little, so each that waits is made again.
            explorer.limit(1);
            explorer.limit(memory.unwrap_or(usize::MAX));
        }
        let waits = explorer.turn(QUANTUM + late.seed as u32);
        done += explorer.spent();
        let asks = explorer.asks();
        let mut is_idle = asks.is_empty()
            && matches!(
                waits,
                Waits::Nothing | Waits::Answers | Waits::Time(_) | Waits::Again(4..)
            );
        for end in explorer.ended.drain(..) {
            ended += 1;
            thrown += usize::from(end.thrown > 0);
            *gaps.entry(end.gap.unwrap_or("none")).or_insert(0) += 1;
        }
        if waits == Waits::Full {
            end = "its paths take all memory";
            break;
        }
        for ask in asks {
            let address = &ask.sent.address;
            let file = files.get(address).map(PathBuf::from);
            let in_directory = |of: &PathBuf| served(of, &origin, address);
            let file = file.or_else(|| directory.as_ref().and_then(in_directory));
            let reply = |status, kind: &str, body| {
                Answer::Reply(Reply {
                    status,
                    body,
                    url: address.clone(),
                    headers: vec![("content-type".to_owned(), kind.to_owned())],
                    ..Reply::default()
                })
            };
            // Who decodes pictures and films is another process, which there is none of here.
            let is_shown = ask.sent.destination.is_image()
                || matches!(
                    ask.sent.destination,
                    Destination::Audio | Destination::Video
                );
            let is_sent =
                !ask.marks.forced && !ask.marks.pinned || file.is_some() && !is_visits_alone;
            let answer = match file {
                _ if is_shown => Answer::Failed,
                Some(file) => {
                    let body = std::fs::read(&file).expect("a file that is read");
                    let kind = file.to_string_lossy().into_owned();
                    let path = address.split('?').next().unwrap_or_default();
                    asked.insert(path.to_owned());
                    if is_sent {
                        came.insert(path.to_owned(), file);
                    }
                    reply(200, kind_of(&kind), body)
                }
                None if directory.is_some() && address.starts_with(&origin) => {
                    let says = b"{\"detail\":\"Not authenticated\"}".to_vec();
                    reply(401, "application/json", says)
                }
                None => Answer::Failed,
            };
            late.puts(done, &ask, is_sent.then_some(answer));
        }
        while let Some((number, came)) = late.takes(done, is_idle) {
            explorer.came(number, came);
            is_idle = false;
        }
        for (threw, is_visits) in explorer.threw.drain(..) {
            println!("threw {threw}, on the visit: {is_visits}");
        }
        if is_idle {
            end = "nothing is left that leads anywhere";
            break;
        }
        explorer.questions.clear();
        for record in explorer.records.drain(..) {
            count += 1;
            if says_json {
                println!("{}", in_json(&record, done));
                continue;
            }
            let needs = record.needs.map_or(0, |last| last + 1);
            let (method, address) = (whole(&record.method), whole(&record.address));
            println!("record at {done}: {method} {address}, {needs} questions so far");
        }
        for better in explorer.better.drain(..).filter(|_| says_json) {
            let (record, hole) = (better.record, hole_in_json(&better.hole));
            println!("{{\"better\":{record},\"at\":{done},\"hole\":{hole}}}");
        }
    }
    println!(
        "{taken} turns, {ended} paths ended, {thrown} of them threw, {:?}",
        explorer.counts
    );
    for (gap, count) in gaps {
        println!("{count} with the gap {gap}");
    }
    for (words, is_visits) in explorer.assumed() {
        println!("assumed: {words}, on the visit: {is_visits}");
    }
    let [[arms, served], [acts, tried]] = explorer.arms();
    println!("{arms} arms, {served} served; {acts} acts, {tried} done");
    println!("{} functions called", explorer.called.len());
    println!("{} files asked for, {} given", asked.len(), came.len());
    if says_json {
        say_functions(&store, &explorer.called, &came);
        let all = (0..count).filter_map(|of| Some((of, explorer.callers_of(of as u32)?)));
        for (record, (callers, member)) in all {
            let member = member.map_or("null".to_owned(), |of| quoted(&of));
            println!("{{\"callers\":{callers},\"of\":{record},\"member\":{member}}}");
        }
    }
    if let Some(most) = most_memory() {
        println!("{most} MB of memory at most");
    }
    println!("it ended as {end}");
    if std::env::var_os("WEIGH").is_some() { profile(); }
    let again = explorer.counts.again;
    println!("{again} units of work to come back to worlds that had gone");
    let hwm = std::fs::read_to_string("/proc/self/status").unwrap(); let hwm = hwm.lines().find(|l| l.starts_with("VmHWM")).unwrap().to_owned();
    println!("MEMORY {} MB counted at the end, {} of the heap, {hwm}; {}", renderer_heap::taken() >> 20, explorer.heap_taken() >> 20, explorer.says_queue());
    println!("{count} records, {done} work");
}
