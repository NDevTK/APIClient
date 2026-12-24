//! Runs the standard's own tests (test262, INTERPRETING.md) and counts what ran, passed and was left out:
//! `test262 <the corpus's directory> <where the results go> [-j<threads>] [--rests] [<i>/<n>] [a part of a path, or @ and a file of
//! paths]...`. `2/8` is the second of eight parts of the files, each of which takes as long as the others. The results are one
//! line for each run: the path, the mode, and what came of it, in the order of the paths. It ends with 1 where a run panicked.
//!
//! With `--rests` each test runs twice: straight through, and with a rest at every instruction and at every step of a machine,
//! where its world is traced and a fork of it goes on in its place. What the second run comes to has to be the first one's: a
//! line that `differs` says both, and ends the whole with 1 too.

use renderer_base::{Text, Work};
use renderer_compile::compiler::{Compiler, Step};
use renderer_content::source::Entry;
use renderer_heap::World;
use renderer_js::interpret::{Interpreter, Rest};
use renderer_js::object::ObjectValue;
use renderer_js::property::Key;
use renderer_js::store::{Name, Store};
use renderer_js::{finish_within, heap};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What a run may use before it counts as one that did not end.
const QUANTA: u32 = 300;
const QUANTUM: u32 = 1_000_000;
const HELD: usize = 1 << 30;
/// Rests of a run that takes them all before it is left as it is.
const RESTS: u32 = 1 << 20;

/// Features that a page of Chrome 159 does not have either, SharedArrayBuffer where the page is not isolated; whatever else the
/// corpus names is run.
const LEFT_OUT: &[&str] = &[
    "SharedArrayBuffer",
    "ShadowRealm",
    "await-dictionary",
    "immutable-arraybuffer",
    "decorators",
    "import-defer",
    "import-bytes",
    "import-text",
    "source-phase-imports",
    "source-phase-imports-module-source",
];

struct Test {
    flags: Vec<String>,
    includes: Vec<String>,
    features: Vec<String>,
    /// The phase and the type of the error it expects.
    negative: Option<(String, String)>,
}

/// The items of `name: [a, b]` or of the `- a` lines behind `name:`.
fn items(front: &str, name: &str) -> Vec<String> {
    let mut lines = front.lines();
    let Some(line) = lines.find(|l| l.trim_start().starts_with(name)) else {
        return Vec::new();
    };
    let clean = |item: &str| item.trim().trim_matches(['\'', '"']).to_string();
    let rest = line.trim_start()[name.len()..].trim();
    if let Some(list) = rest.strip_prefix('[') {
        let mut list = list.to_string();
        while !list.contains(']') {
            list.push_str(lines.next().expect("a list that is closed"));
        }
        let list = list.split(']').next().expect("what stands before it");
        return list
            .split(',')
            .map(clean)
            .filter(|i| !i.is_empty())
            .collect();
    }
    lines
        .map_while(|l| l.trim_start().strip_prefix("- "))
        .map(clean)
        .collect()
}

fn read(source: &str) -> Test {
    let front = source.split("/*---").nth(1).unwrap_or("");
    let front = front
        .split("---*/")
        .next()
        .unwrap_or("")
        .replace('\r', "\n");
    let after = |name: &str| {
        let line = front.lines().find(|l| l.trim_start().starts_with(name));
        line.map(|l| l.trim_start()[name.len()..].trim().to_string())
    };
    let negative = front.contains("negative:").then(|| {
        let phase = after("phase:").expect("the phase of a negative test");
        (phase, after("type:").expect("the type of its error"))
    });
    Test {
        flags: items(&front, "flags:"),
        includes: items(&front, "includes:"),
        features: items(&front, "features:"),
        negative,
    }
}

/// How a script ended.
enum End {
    Done,
    Wrong(String),
    Thrown(String, String),
    Gap(String),
    Endless,
}

struct Realm<'a> {
    interpreter: Interpreter<'a>,
    world: World,
}

impl Realm<'_> {
    fn run(&mut self, source: &str, rests: bool) -> End {
        let store = self.interpreter.store;
        let mut compiler = Compiler::text(Arc::new(Text::from(source)), Entry::Script);
        let code = loop {
            let quantum = if rests { 1 } else { QUANTUM };
            match compiler.step(store, &mut Work::new(quantum)) {
                Step::More => {}
                Step::Done(code) => break code,
                Step::Wrong(error) => return End::Wrong(format!("{error:?}")),
                Step::Gap(gap) => return End::Gap(gap.what.to_string()),
            }
        };
        let path = self.world.anchor();
        let (mem, stack) = (&mut self.world.mem, &mut self.world.stack);
        self.interpreter.enter(mem, stack, path, code);
        let mut end = None;
        let (quantum, quanta) = if rests { (1, RESTS) } else { (QUANTUM, QUANTA) };
        for _ in 0..quanta {
            end = finish_within(&mut self.interpreter, &mut self.world, quantum, 1);
            if end.is_some() || self.world.held() > HELD {
                break;
            }
            if rests {
                let fork = self.world.fork();
                drop(self.world.switch(fork));
            }
        }
        match end {
            None => End::Endless,
            Some(Rest::Done(_)) => End::Done,
            Some(Rest::Thrown(error)) => {
                let mem = &mut self.world.mem;
                let interpreter = &mut self.interpreter;
                let mut now = |v: renderer_heap::Value, name| {
                    let v = v.as_object()?;
                    Some(interpreter.get_now(mem, v, Key::Name(name)))
                };
                let constructor = now(error, Name::CONSTRUCTOR);
                let name = constructor.and_then(|c| now(c, Name::NAME));
                let message = now(error, Name::MESSAGE).unwrap_or(error);
                let name = name.map_or(String::new(), |v| interpreter.show(mem, v));
                End::Thrown(name, interpreter.show(mem, message))
            }
            Some(Rest::Gap(gap)) => End::Gap(gap.to_string()),
            Some(end) => End::Gap(format!("{end:?}")),
        }
    }
}

/// What came of one run of a test, `ok` where it passed.
fn verdict(
    test: &Test,
    source: &str,
    strict: bool,
    harness: &HashMap<String, String>,
    rests: bool,
) -> String {
    let store = Store::new();
    let mut world = World::new(&heap(1 << 32));
    let mut interpreter = Interpreter::new(&store);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    interpreter.start = now.expect("a time after 1970").as_millis() as f64;
    let path = interpreter.path(&mut world.mem);
    world.set_anchor(path);
    let mut realm = Realm { interpreter, world };
    let has = |flag: &str| test.flags.iter().any(|f| f == flag);
    let is_async = has("async");
    let mut before: Vec<&str> = Vec::new();
    if !has("raw") {
        before.extend(["$262", "assert.js", "sta.js"]);
        before.extend(is_async.then_some("doneprintHandle.js"));
        before.extend(test.includes.iter().map(String::as_str));
    }
    for name in before {
        match realm.run(&harness[name], false) {
            End::Done => {}
            End::Gap(gap) => return format!("gap: {gap}"),
            End::Wrong(what) => return format!("harness {name}: {what}"),
            End::Thrown(name, message) => return format!("harness: {name}: {message}"),
            End::Endless => return "harness: endless".to_string(),
        }
    }
    let end = if strict {
        realm.run(&format!("\"use strict\";\n{source}"), rests)
    } else {
        realm.run(source, rests)
    };
    let mut printed = realm.interpreter.printed.iter();
    let signal = printed.rfind(|l| l.starts_with("Test262:"));
    match (end, &test.negative) {
        (End::Gap(gap), _) => format!("gap: {gap}"),
        (End::Endless, _) => "endless".to_string(),
        (End::Wrong(_), Some((phase, _))) if phase == "parse" => "ok".to_string(),
        (End::Wrong(what), _) => format!("not read: {what}"),
        (End::Thrown(name, _), Some((phase, kind))) if phase == "runtime" && name == *kind => {
            "ok".to_string()
        }
        (End::Thrown(name, message), _) => format!("threw {name}: {message}"),
        (End::Done, Some((_, kind))) => format!("no {kind}"),
        (End::Done, None) => match signal {
            _ if !is_async => "ok".to_string(),
            Some(line) if line.ends_with("AsyncTestComplete") => "ok".to_string(),
            Some(line) => line.clone(),
            None => "never completed".to_string(),
        },
    }
}

fn collect(at: &Path, all: &mut Vec<PathBuf>) {
    if at.is_dir() {
        for entry in std::fs::read_dir(at).expect("a directory of tests") {
            collect(&entry.expect("an entry of it").path(), all);
        }
    } else if at.extension().is_some_and(|e| e == "js")
        && !at.to_string_lossy().contains("_FIXTURE")
    {
        all.push(at.to_path_buf());
    }
}

/// The runs of one file: the mode and what came of it.
fn runs(
    path: &Path,
    harness: &HashMap<String, String>,
    rests: bool,
) -> Vec<(&'static str, String)> {
    let bytes = std::fs::read(path).expect("a test");
    let source = String::from_utf8_lossy(&bytes);
    let test = read(&source);
    let mut left = test.features.iter();
    if let Some(feature) = left.find(|f| LEFT_OUT.contains(&f.as_str())) {
        return vec![("-", format!("left out: {feature}"))];
    }
    let has = |flag: &str| test.flags.iter().any(|f| f == flag);
    let modes: &[&str] = if has("module") {
        return vec![("module", "gap: modules".to_string())];
    } else if has("raw") || has("noStrict") {
        &["sloppy"]
    } else if has("onlyStrict") {
        &["strict"]
    } else {
        &["sloppy", "strict"]
    };
    let mut made = Vec::new();
    for mode in modes {
        let run = |rests| {
            let run = || verdict(&test, &source, *mode == "strict", harness, rests);
            let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
            run.unwrap_or_else(|_| format!("panicked: {}", panicked()))
        };
        let mut end = run(false);
        if rests && !end.starts_with("panicked") && end != "endless" {
            let other = run(true);
            if other == "endless" {
                end = "unfinished: more rests than are taken".to_string();
            } else if other.starts_with("panicked") {
                end = other;
            } else if other != end {
                end = format!("differs: {end} | {other}");
            }
        }
        made.push((*mode, end));
    }
    made
}

thread_local! {
    static PANIC: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

fn panicked() -> String {
    PANIC.with_borrow_mut(std::mem::take)
}

fn main() {
    std::panic::set_hook(Box::new(|info| {
        PANIC.with_borrow_mut(|p| *p = info.to_string().replace('\n', " "));
    }));
    let given: Vec<String> = std::env::args().skip(1).collect();
    let root = PathBuf::from(&given[0]);
    let mut wanted: Vec<String> = Vec::new();
    let (mut threads, mut part_of, mut rests) = (2, (1, 1), false);
    for part in &given[2..] {
        if let Some(count) = part.strip_prefix("-j") {
            threads = count.parse().expect("a number of threads");
            continue;
        }
        if part == "--rests" {
            rests = true;
            continue;
        }
        let numbers = part.split_once('/');
        let numbers = numbers.and_then(|(i, n)| Some((i.parse().ok()?, n.parse().ok()?)));
        if let Some((i, n)) = numbers {
            assert!((1..=n).contains(&i), "one of the parts");
            part_of = (i, n);
            continue;
        }
        match part.strip_prefix('@') {
            Some(file) => {
                let list = std::fs::read_to_string(file).expect("a list of paths");
                wanted.extend(
                    list.lines()
                        .map(|l| l.split(' ').next().unwrap_or(l).to_string()),
                );
            }
            None => wanted.push(part.clone()),
        }
    }
    let mut harness = HashMap::new();
    let mut all = Vec::new();
    collect(&root.join("harness"), &mut all);
    for path in all.drain(..) {
        let name = path
            .strip_prefix(root.join("harness"))
            .expect("a file of it");
        let text = std::fs::read_to_string(&path).expect("a file of the harness");
        harness.insert(name.to_string_lossy().into_owned(), text);
    }
    harness.insert(
        "$262".to_string(),
        "var $262 = { global: globalThis, gc() {}, detachArrayBuffer(b) { b.transfer() } };"
            .to_string(),
    );
    collect(&root.join("test"), &mut all);
    all.sort();
    if !wanted.is_empty() {
        all.retain(|p| {
            wanted
                .iter()
                .any(|w| p.to_string_lossy().contains(w.as_str()))
        });
    }
    let mut number = 0;
    all.retain(|_| {
        number += 1;
        number % part_of.1 == part_of.0 % part_of.1
    });
    let next = AtomicUsize::new(0);
    // Names the test each hand is at, for the one that ends the process.
    let work = |hand: usize| {
        let mut made = Vec::new();
        let now = format!("{}.{hand}", given[1]);
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(path) = all.get(i) else {
                std::fs::remove_file(&now).expect("the name it wrote");
                return made;
            };
            std::fs::write(&now, path.to_string_lossy().as_bytes()).expect("a place for a name");
            made.push((i, runs(path, &harness, rests)));
        }
    };
    let mut results = std::thread::scope(|scope| {
        let hands: Vec<_> = (0..threads)
            .map(|hand| scope.spawn(move || work(hand)))
            .collect();
        let made = hands.into_iter().map(|h| h.join().expect("a runner"));
        made.flatten().collect::<Vec<_>>()
    });
    results.sort_by_key(|(i, _)| *i);
    let mut text = String::new();
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    for (i, runs) in &results {
        let name = all[*i]
            .strip_prefix(root.join("test"))
            .expect("a test")
            .display();
        for (mode, end) in runs {
            writeln!(text, "{name} {mode} {end}").expect("a string that grows");
            let sort = end.split(':').next().expect("a first part");
            let sort = if sort.starts_with("threw") {
                "threw"
            } else {
                sort
            };
            *counts.entry(sort.to_string()).or_default() += 1;
        }
    }
    std::fs::write(&given[1], text).expect("a place for the results");
    let total: u32 = counts.values().sum();
    let left = counts.remove("left out").unwrap_or(0);
    let passed = counts.remove("ok").unwrap_or(0);
    println!(
        "{} files, {} runs, {left} left out, {passed} passed",
        all.len(),
        total - left
    );
    for (sort, count) in &counts {
        println!("{count:7} {sort}");
    }
    // A page can end its instance with whatever ends a run so.
    let panicked = counts.get("panicked").copied().unwrap_or(0);
    println!("{panicked} runs panicked");
    if panicked > 0 || counts.contains_key("differs") {
        std::process::exit(1);
    }
}
