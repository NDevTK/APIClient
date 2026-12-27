//! Explores a saved document as the solver does and says how its paths ended:
//! `explore <file> [name=text]... [@<list>] [^<directory>] [+<memory>] [json] [<work>]`, with the sources and the list of `visit`, and as much work in
//! millions of units, in turns as long as the product's. What the list does not name fails, and what is only a forced path's does not leave.
//! With a directory, the document's origin serves the files of that to every path, and refuses whatever else the visit asks for with a 401.
//! The memory is in megabytes. `json` has each record as a line of JSON: the work until it, and of each run of its method, address and body what it says and the
//! sources that it is from.

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

use renderer_page::Visit;
use renderer_solver::record::{Body, Record, Runs};
use renderer_solver::{Answer, Came, Destination, Explorer, Reply, Waits};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// How much work the product gives each turn: `QUANTUM` of renderer_process.
const QUANTUM: u32 = 1000;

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

fn in_json(record: &Record, at: u64) -> String {
    let body = match &record.body {
        Some(Body::Text { runs, .. }) => runs_in_json(record, runs),
        Some(Body::Parts(parts)) => {
            let runs = parts
                .iter()
                .flat_map(|part| part.name.iter().chain(&part.value));
            runs_in_json(record, &runs.cloned().collect())
        }
        Some(Body::Bytes { .. }) | None => "null".to_owned(),
    };
    let made_up = listed(record.made_up.iter().map(|of| quoted(of)));
    let [method, address] = [&record.method, &record.address].map(|of| runs_in_json(record, of));
    format!(
        "{{\"at\":{at},\"method\":{method},\"address\":{address},\"body\":{body},\"made_up\":{made_up}}}"
    )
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
static MEMORY: renderer_heap::Counting = renderer_heap::Counting;

fn main() {
    let mut given = std::env::args().skip(1);
    let file = given.next().expect("a file");
    let (mut sources, mut files, mut most) = (Vec::new(), HashMap::new(), u64::MAX);
    let (mut directory, mut memory, mut says_json) = (None, None, false);
    for given in given {
        if let Some(list) = given.strip_prefix('@') {
            let list = std::fs::read_to_string(list).expect("a list that is read");
            let pairs = list.lines().filter_map(|line| line.split_once('\t'));
            files.extend(pairs.map(|(address, file)| (address.to_owned(), file.to_owned())));
        } else if let Some(of) = given.strip_prefix('^') {
            directory = Some(PathBuf::from(of));
        } else if let Some(megabytes) = given.strip_prefix('+') {
            memory = Some(megabytes.parse::<usize>().expect("a number") << 20);
        } else if given == "json" {
            says_json = true;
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
    let store = renderer_page::store();
    let mut explorer = Explorer::new(
        &store,
        &String::from_utf8_lossy(&markup),
        &Visit::of(&sources),
    );
    explorer.measures_with(Box::new(ahem::Ahem::read()));
    if let Some(memory) = memory {
        explorer.limit(memory);
    }
    let (mut taken, mut done, mut count) = (0, 0, 0);
    while done < most {
        taken += 1;
        let waits = explorer.turn(QUANTUM);
        done += explorer.spent();
        let asks = explorer.asks();
        let is_idle = asks.is_empty()
            && matches!(
                waits,
                Waits::Nothing | Waits::Answers | Waits::Time(_) | Waits::Again(4..)
            );
        if waits == Waits::Full {
            println!("its paths take all memory at {done}");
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
            let is_shown = matches!(
                ask.sent.destination,
                Destination::Image | Destination::Audio | Destination::Video
            );
            let is_sent = !ask.marks.forced && !ask.marks.pinned || file.is_some();
            let answer = match file {
                _ if is_shown => Answer::Failed,
                Some(file) => {
                    let body = std::fs::read(file).expect("a file that is read");
                    let path = address.split('?').next().unwrap_or_default();
                    reply(200, kind_of(path), body)
                }
                None if directory.is_some() && address.starts_with(&origin) => {
                    let says = b"{\"detail\":\"Not authenticated\"}".to_vec();
                    reply(401, "application/json", says)
                }
                None => Answer::Failed,
            };
            explorer.came(
                ask.number,
                if is_sent {
                    Came::Answer { answer, took: 5.0 }
                } else {
                    Came::Unsent
                },
            );
        }
        for (threw, is_visits) in explorer.threw.drain(..) {
            println!("threw {threw}, on the visit: {is_visits}");
        }
        if is_idle {
            break;
        }
        for record in explorer.records.drain(..) {
            count += 1;
            if says_json {
                println!("{}", in_json(&record, done));
                continue;
            }
            let needs = record.needs.len();
            let (method, address) = (whole(&record.method), whole(&record.address));
            println!("record at {done}: {method} {address}, {needs} needs");
        }
    }
    let mut gaps = BTreeMap::new();
    for end in &explorer.ended {
        if end.thrown > 0 || end.gap.is_some() {
            println!(
                "{} threw, gap {:?}, {} answers given, with {:?}",
                end.thrown, end.gap, end.given, end.held
            );
        }
        *gaps.entry(end.gap.unwrap_or("none")).or_insert(0) += 1;
    }
    println!(
        "{taken} turns, {} paths ended, {:?}",
        explorer.ended.len(),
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
    println!("{} functions called", explorer.called);
    println!("{count} records, {done} work");
}
