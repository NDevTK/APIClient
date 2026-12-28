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
use renderer_content::source::{Around, Entry};
use renderer_content::tree::Request;
use renderer_heap::{Mem, Value, World};
use renderer_js::interpret::{Interpreter, Rest};
use renderer_js::object::ObjectValue;
use renderer_js::property::Key;
use renderer_js::realm::Intrinsic;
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

/// Why a module is no other's.
enum Refused {
    /// A SyntaxError of its text, or of what it asks for.
    Wrong(String),
    Gap(String),
}

impl Realm<'_> {
    /// The code of a text.
    fn compile(&self, source: &str, entry: Entry, rests: bool) -> Result<u32, End> {
        let mut compiler = Compiler::text(Arc::new(Text::from(source)), entry);
        loop {
            let quantum = if rests { 1 } else { QUANTUM };
            match compiler.step(self.interpreter.store, &mut Work::new(quantum)) {
                Step::More => {}
                Step::Done(code) => return Ok(code),
                Step::Wrong(error) => return Err(End::Wrong(format!("{error:?}"))),
                Step::Gap(gap) => return Err(End::Gap(gap.what.to_string())),
            }
        }
    }

    /// Runs a script that lies at `at`, if it asks for modules.
    fn run(&mut self, source: &str, at: Option<&Path>, rests: bool) -> End {
        let code = match self.compile(source, Entry::Script, rests) {
            Ok(code) => code,
            Err(end) => return end,
        };
        let script = at.map_or(Value::UNDEFINED, |at| self.name_of(at, "js"));
        let path = self.world.anchor();
        let (mem, stack) = (&mut self.world.mem, &mut self.world.stack);
        self.interpreter
            .enter_script(mem, stack, path, code, script);
        self.finish(rests)
    }

    /// Runs a module: HTML §8.1.4.2's "fetch the descendants of and link a module script" with files.
    fn run_module(&mut self, source: &str, at: &Path, rests: bool) -> End {
        let module = match self.load(at, "js", Some(source)) {
            Ok(module) => module,
            Err(Refused::Wrong(what)) => return End::Wrong(what),
            Err(Refused::Gap(what)) => return End::Gap(what),
        };
        let path = self.world.anchor();
        let (mem, stack) = (&mut self.world.mem, &mut self.world.stack);
        self.interpreter.enter_module(mem, stack, path, module);
        let end = self.finish(rests);
        if !matches!(end, End::Done) {
            return end;
        }
        let module = self.kept(at, "js");
        match self.interpreter.outcome(&self.world.mem, module) {
            Some(Err(error)) => self.thrown(error),
            Some(Ok(())) => End::Done,
            None => End::Thrown(String::new(), "the module never ended".to_string()),
        }
    }

    fn name(&self, at: &Path, kind: &str) -> Name {
        let store = self.interpreter.store;
        store.name(&format!("{kind} {}", at.display()))
    }

    fn name_of(&self, at: &Path, kind: &str) -> Value {
        Value::name(self.name(at, kind).0)
    }

    /// The module of a file and those that it asks for. Nothing of the page runs meanwhile, but to read JSON.
    fn load(&mut self, at: &Path, kind: &str, source: Option<&str>) -> Result<Value, Refused> {
        let mut wanted = vec![(at.to_path_buf(), kind.to_string())];
        let mut made: Vec<(PathBuf, String)> = Vec::new();
        while let Some((at, kind)) = wanted.pop() {
            let name = self.name(&at, &kind);
            let path = self.world.anchor();
            if self
                .interpreter
                .kept_module(&self.world.mem, path, name)
                .is_some()
            {
                continue;
            }
            let text = match source.filter(|_| made.is_empty()) {
                Some(text) => text.to_string(),
                None => {
                    let bytes = std::fs::read(&at);
                    let bytes =
                        bytes.map_err(|_| Refused::Wrong(format!("no {}", at.display())))?;
                    String::from_utf8_lossy(&bytes).into_owned()
                }
            };
            let module = if kind == "json" {
                let text = format!("JSON.parse({text:?})");
                let code = self.compile(&text, Entry::Eval(Around::default()), false);
                let Ok(code) = code else {
                    return Err(Refused::Gap("a JSON module's text".to_string()));
                };
                let (mem, stack) = (&mut self.world.mem, &mut self.world.stack);
                self.interpreter.enter(mem, stack, path, code);
                match finish_within(&mut self.interpreter, &mut self.world, QUANTUM, QUANTA) {
                    Some(Rest::Done(value)) => self
                        .interpreter
                        .new_value_module(&mut self.world.mem, value),
                    _ => return Err(Refused::Wrong("JSON".to_string())),
                }
            } else {
                let code = match self.compile(&text, Entry::Module, false) {
                    Ok(code) => code,
                    Err(End::Gap(gap)) => return Err(Refused::Gap(gap)),
                    Err(_) => return Err(Refused::Wrong(at.display().to_string())),
                };
                let script = self.name_of(&at, "js");
                self.interpreter
                    .new_module(&mut self.world.mem, code, script, script)
            };
            let path = self.world.anchor();
            self.interpreter
                .keep_module(&mut self.world.mem, path, name, module);
            for request in self.interpreter.requests_of(&self.world.mem, module) {
                wanted.push(self.found(&at, request)?);
            }
            made.push((at, kind));
        }
        for (at, kind) in &made {
            let module = self.kept(at, kind);
            let requests = self.interpreter.requests_of(&self.world.mem, module);
            for (i, request) in requests.iter().enumerate() {
                let (at, kind) = self.found(at, request)?;
                let other = self.kept(&at, &kind);
                let mem = &mut self.world.mem;
                self.interpreter
                    .answer_request(mem, module, i as u32, other);
            }
        }
        Ok(self.kept(at, kind))
    }

    /// A module that was loaded before.
    fn kept(&self, at: &Path, kind: &str) -> Value {
        let (mem, path) = (&self.world.mem, self.world.anchor());
        let module = self.interpreter.kept_module(mem, path, self.name(at, kind));
        module.expect("it was loaded")
    }

    /// The file and the kind of what a module asks for.
    fn found(&self, from: &Path, request: &Request) -> Result<(PathBuf, String), Refused> {
        let text = |name| self.interpreter.store.text(name).to_string();
        let attributes: Vec<_> = request.attributes.iter().collect();
        let kind = match attributes[..] {
            [] => "js".to_string(),
            [(key, value)] if text(*key) == "type" && text(*value) == "json" => "json".to_string(),
            _ => return Err(Refused::Wrong("an attribute".to_string())),
        };
        Ok((beside(from, &text(request.specifier)), kind))
    }

    /// Runs what stands on the stack, the jobs behind it, and the modules that they import.
    fn finish(&mut self, rests: bool) -> End {
        let mut end = None;
        let (quantum, quanta) = if rests { (1, RESTS) } else { (QUANTUM, QUANTA) };
        for _ in 0..quanta {
            end = finish_within(&mut self.interpreter, &mut self.world, quantum, 1);
            if matches!(end, Some(Rest::Done(_))) && self.import() {
                end = None;
            }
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
            Some(Rest::Thrown(error)) => self.thrown(error),
            Some(Rest::Gap(gap)) => End::Gap(gap.to_string()),
            Some(end) => End::Gap(format!("{end:?}")),
        }
    }

    /// Answers the first `import()` that waits; whether there was one.
    fn import(&mut self) -> bool {
        let path = self.world.anchor();
        let Some(wanted) = self.interpreter.take_import(&mut self.world.mem, path) else {
            return false;
        };
        let store = self.interpreter.store;
        let text = |mem: &Mem, v| renderer_js::text::whole(store, mem, v).to_string();
        let mem = &self.world.mem;
        let from = text(mem, wanted.host);
        let from = PathBuf::from(from.strip_prefix("js ").expect("a file's name"));
        let at = beside(&from, &text(mem, wanted.specifier));
        let kind = match wanted.attributes.len() {
            0 => "js",
            _ => "json",
        };
        let loaded = self.load(&at, kind, None);
        let mem = &mut self.world.mem;
        let loaded = loaded.map_err(|why| {
            let (of, text) = match why {
                Refused::Wrong(text) if text.starts_with("no ") => {
                    (Intrinsic::TypeErrorPrototype, text)
                }
                Refused::Wrong(text) | Refused::Gap(text) => {
                    (Intrinsic::SyntaxErrorPrototype, text)
                }
            };
            self.interpreter.error(mem, of, &text)
        });
        let (mem, stack) = (&mut self.world.mem, &mut self.world.stack);
        self.interpreter
            .enter_import(mem, stack, path, wanted.promise, loaded);
        true
    }

    fn thrown(&mut self, error: Value) -> End {
        let mem = &mut self.world.mem;
        let interpreter = &mut self.interpreter;
        let mut now = |v: Value, name| {
            let v = v.as_object()?;
            Some(interpreter.get_now(mem, v, Key::Name(name)))
        };
        let constructor = now(error, Name::CONSTRUCTOR);
        let name = constructor.and_then(|c| now(c, Name::NAME));
        let message = now(error, Name::MESSAGE).unwrap_or(error);
        let name = name.map_or(String::new(), |v| interpreter.show(mem, v));
        End::Thrown(name, interpreter.show(mem, message))
    }
}

/// The file that a specifier names from another one.
fn beside(from: &Path, specifier: &str) -> PathBuf {
    let mut at = from.parent().expect("a file's directory").to_path_buf();
    for part in specifier.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                at.pop();
            }
            part => at.push(part),
        }
    }
    at
}

/// What came of one run of a test, `ok` where it passed.
fn verdict(
    test: &Test,
    source: &str,
    strict: bool,
    harness: &HashMap<String, String>,
    rests: bool,
    at: &Path,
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
        match realm.run(&harness[name], None, false) {
            End::Done => {}
            End::Gap(gap) => return format!("gap: {gap}"),
            End::Wrong(what) => return format!("harness {name}: {what}"),
            End::Thrown(name, message) => return format!("harness: {name}: {message}"),
            End::Endless => return "harness: endless".to_string(),
        }
    }
    let end = if has("module") {
        realm.run_module(source, at, rests)
    } else if strict {
        realm.run(&format!("\"use strict\";\n{source}"), Some(at), rests)
    } else {
        realm.run(source, Some(at), rests)
    };
    let mut printed = realm.interpreter.printed.iter();
    let signal = printed.rfind(|l| l.starts_with("Test262:"));
    match (end, &test.negative) {
        (End::Gap(gap), _) => format!("gap: {gap}"),
        (End::Endless, _) => "endless".to_string(),
        (End::Wrong(_), Some((phase, _))) if phase != "runtime" => "ok".to_string(),
        (End::Wrong(what), _) => format!("not read: {what}"),
        (End::Thrown(name, _), Some((phase, kind))) if phase != "parse" && name == *kind => {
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
    // Residual. Not covered: several agents, and a first one that may stand still. The next diff builds: agents by the stacks of the world, as
    // `renderer_page` has its workers. Absence shows as: tests of Atomics that are left out.
    if source.contains("$262.agent") || has("CanBlockIsTrue") {
        return vec![("-", "left out: agents".to_owned())];
    }
    let modes: &[&str] = if has("module") {
        &["module"]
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
            let run = || verdict(&test, &source, *mode == "strict", harness, rests, path);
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
        "var $262 = (function of(global) {
           return { global, gc() {}, detachArrayBuffer(b) { b.transfer() },
                    evalScript(text) { return global.eval(text) }, createRealm() { return of(createRealm()) } };
         })(globalThis);"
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
