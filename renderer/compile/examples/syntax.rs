//! Compares the parser with an oracle, and says what was compared.
//!
//! `syntax test262 <directory> [--work <units>] [--show <count>]` reads each test below the directory in the modes its
//! flags ask for. A test that is negative in the phase `parse` has to be refused and any other one taken.
//! `syntax sources [--work <units>] <file>...` reads each file, a module if its name ends in `.mjs`, and says its size,
//! its speed and why it was refused.
//! `syntax reasons [--work <units>] <list>` reads the files a list names in both modes and writes the reason of each,
//! or `ok`, in the form a real browser's compiler is asked in, to be compared line by line.

use renderer_base::{Text, Work};
use renderer_compile::lexer::{SyntaxError, Unit};
use renderer_compile::parser::{Entry, Parser};
use renderer_compile::tree::Tree;
use renderer_content::store::Store;
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

/// Syntax that is no part of the published ECMAScript or that the parser states as a gap.
const LEFT_OUT: &[&str] = &[
    "decorators",
    "import-bytes",
    "import-defer",
    "import-text",
    "source-phase-imports",
    "source-phase-imports-module-source",
];

fn read<U: Unit>(
    store: &Store,
    text: Arc<Text>,
    entry: Entry,
    units: u32,
) -> Result<Tree, SyntaxError> {
    let mut parser = Parser::<U>::new(text, entry);
    while !parser.step(store, &mut Work::new(units))? {}
    Ok(parser.into_tree())
}

fn parse(store: &Store, text: Text, entry: Entry, units: u32) -> Result<Tree, SyntaxError> {
    let text = Arc::new(text);
    match &*text {
        Text::Latin1(_) => read::<u8>(store, text, entry, units),
        Text::Units(_) => read::<u16>(store, text, entry, units),
    }
}

/// The files below a directory, in the order of their names.
fn files(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut left = vec![root.to_owned()];
    while let Some(path) = left.pop() {
        if path.is_dir() {
            let entries = std::fs::read_dir(&path).expect("a directory that can be read");
            left.extend(entries.map(|e| e.expect("an entry").path()));
        } else {
            let name = path.to_string_lossy();
            if name.ends_with(".js") && !name.contains("_FIXTURE") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// The values of a key of a test's front matter that is a list.
fn list<'a>(front: &'a str, key: &str) -> Vec<&'a str> {
    let mut lines = front.lines().skip_while(|l| !l.starts_with(key));
    let Some(first) = lines.next() else {
        return Vec::new();
    };
    let inline = first[key.len()..].trim().trim_matches(['[', ']']);
    if !inline.is_empty() {
        return inline.split(',').map(str::trim).collect();
    }
    lines
        .take_while(|l| l.starts_with(' ') || l.starts_with('-'))
        .map(|l| l.trim().trim_start_matches("- "))
        .collect()
}

#[derive(Default)]
struct Counts {
    right: u32,
    taken_wrongly: Vec<String>,
    refused_wrongly: Vec<String>,
    panicked: Vec<String>,
}

fn test262(root: &Path, units: u32, show: usize) -> bool {
    let mut left_out: BTreeMap<&str, u32> = BTreeMap::new();
    let (mut positive, mut negative) = (Counts::default(), Counts::default());
    let mut store = Store::new();
    let tests = files(root);
    for (i, path) in tests.iter().enumerate() {
        if i % 1000 == 0 {
            store = Store::new();
        }
        let source = String::from_utf8_lossy(&std::fs::read(path).expect("a test")).into_owned();
        let front = source
            .split_once("/*---")
            .and_then(|(_, rest)| rest.split_once("---*/"))
            .map_or(String::new(), |(front, _)| front.replace('\r', "\n"));
        let features = list(&front, "features:");
        if let Some(feature) = LEFT_OUT.iter().find(|f| features.contains(f)) {
            *left_out.entry(feature).or_default() += 1;
            continue;
        }
        let refused = front.contains("negative:") && front.contains("phase: parse");
        let flags = list(&front, "flags:");
        let has = |flag| flags.contains(&flag);
        let mut modes = Vec::new();
        if has("module") {
            modes.push(("module", Entry::Module, ""));
        } else {
            if !has("onlyStrict") {
                modes.push(("sloppy", Entry::Script, ""));
            }
            if !has("noStrict") && !has("raw") {
                modes.push(("strict", Entry::Script, "\"use strict\";\n"));
            }
        }
        for (mode, entry, prefix) in modes {
            let text = Text::from(&format!("{prefix}{source}")[..]);
            let result = catch_unwind(AssertUnwindSafe(|| parse(&store, text, entry, units)));
            let name = path.strip_prefix(root).unwrap_or(path).display();
            let counts = if refused {
                &mut negative
            } else {
                &mut positive
            };
            match result {
                Err(_) => counts.panicked.push(format!("{name} {mode}")),
                Ok(Ok(_)) if refused => counts.taken_wrongly.push(format!("{name} {mode}")),
                Ok(Err(error)) if !refused => counts
                    .refused_wrongly
                    .push(format!("{name} {mode} at {}: {}", error.at, error.reason)),
                Ok(_) => counts.right += 1,
            }
        }
    }
    println!("{} tests below {}", tests.len(), root.display());
    for (feature, count) in &left_out {
        println!("  left out: {count} of {feature}");
    }
    let mut good = true;
    for (what, counts) in [("to be taken", &positive), ("to be refused", &negative)] {
        let wrong = [
            ("taken wrongly", &counts.taken_wrongly),
            ("refused wrongly", &counts.refused_wrongly),
            ("panicked", &counts.panicked),
        ];
        let sum: usize = wrong.iter().map(|(_, tests)| tests.len()).sum();
        let all = counts.right as usize + sum;
        println!("{what}: {} of {all} right", counts.right);
        for (how, tests) in wrong {
            for test in tests.iter().take(show) {
                println!("  {how}: {test}");
            }
            if tests.len() > show {
                println!("  {how}: {} more", tests.len() - show);
            }
        }
        good &= sum == 0 && all > 0;
    }
    good
}

fn reasons(list: &str, units: u32) -> bool {
    let store = Store::new();
    let named = std::fs::read_to_string(list).expect("a list of files");
    for path in named.lines() {
        let source = std::fs::read(path).expect("a source that can be read");
        let source = String::from_utf8_lossy(&source);
        let flags = source.lines().find(|l| l.starts_with("flags:"));
        let has = |flag| flags.is_some_and(|f| f.contains(flag));
        if has("module") {
            continue;
        }
        let test = path.contains("test262") && !has("noStrict") && !has("raw");
        for (mode, prefix, asked) in [
            ("sloppy", "", !has("onlyStrict")),
            ("strict", "\"use strict\";\n", test),
        ] {
            if asked {
                let text = Text::from(&format!("{prefix}{source}")[..]);
                let result = parse(&store, text, Entry::Script, units);
                let reason = result.map_or_else(|e| e.reason.into_owned(), |_| "ok".to_owned());
                println!("{path} {mode}\t{reason}");
            }
        }
    }
    true
}

fn sources(paths: &[String], units: u32) -> bool {
    let store = Store::new();
    let mut good = true;
    for path in paths {
        let bytes = std::fs::read(path).expect("a source that can be read");
        let text = Text::from(&*String::from_utf8_lossy(&bytes));
        let length = text.len();
        let module = path.ends_with(".mjs");
        let entry = if module { Entry::Module } else { Entry::Script };
        let start = Instant::now();
        match parse(&store, text, entry, units) {
            Ok(tree) => {
                let took = start.elapsed().as_secs_f64();
                println!(
                    "taken: {path}: {length} units, {} nodes, {} functions, {:.0} MB/s",
                    tree.nodes.len(),
                    tree.functions.len(),
                    length as f64 / took / 1e6
                );
            }
            Err(error) => {
                good = false;
                println!("refused: {path}: {} at {}", error.reason, error.at);
            }
        }
    }
    good && !paths.is_empty()
}

fn main() -> ExitCode {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut option = |name: &str, default: u32| {
        let Some(at) = arguments.iter().position(|a| a == name) else {
            return default;
        };
        let value = arguments.remove(at + 1);
        arguments.remove(at);
        value.parse().expect("a number")
    };
    let units = option("--work", 100_000);
    let show = option("--show", 40) as usize;
    let good = match &arguments[..] {
        [mode, root] if mode == "test262" => test262(Path::new(root), units, show),
        [mode, list] if mode == "reasons" => reasons(list, units),
        [mode, paths @ ..] if mode == "sources" => sources(paths, units),
        _ => {
            eprintln!("syntax test262 <directory> | reasons <list> | sources <file>...");
            false
        }
    };
    if good {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
