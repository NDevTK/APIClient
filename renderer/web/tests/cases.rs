//! Runs each script of `cases/` in a document with nothing in it, and expects what Chrome printed: `chrome.mjs` asked it.

use renderer_base::Work;
use renderer_compile::compiler;
use renderer_heap::{Heap, Value, World};
use renderer_js::interpret::{Interpreter, Rest};
use renderer_js::machine;
use renderer_js::store::Store;
use std::path::Path;

/// What the script prints, given `quantum` units of work at a time, with a trace and a fork that is dropped at every rest.
fn run(source: &str, at: &[(&str, &str)], quantum: u32) -> Vec<String> {
    let store = Store::with(renderer_web::tables());
    let kinds = [
        renderer_js::KINDS,
        renderer_dom::KINDS,
        renderer_html::KINDS,
        renderer_web::KINDS,
    ]
    .concat();
    let mut world = World::new(&Heap::new(&kinds, 1 << 32));
    let mut interpreter = Interpreter::new(&store);
    interpreter.start = 1e12;
    let path = interpreter.path(&mut world.mem);
    world.set_anchor(path);
    renderer_web::open(&mut interpreter, &mut world.mem, at);
    let code = compiler::compile(&store, source).expect("a script that is read");
    interpreter.enter(&mut world.mem, &mut world.stack, path, code);
    loop {
        let mut work = Work::new(quantum);
        match interpreter.run(&mut world.mem, &mut world.stack, path, &mut work) {
            Rest::Quantum => {
                let other = world.fork();
                drop(world.switch(other));
            }
            Rest::Full => world.collect(),
            Rest::Missing(code) => {
                renderer_js::make(&store, code, u32::MAX).expect("a function that is read");
            }
            Rest::Host { .. } => machine::answer(&mut world.stack, Value::UNDEFINED),
            Rest::Pattern(id) => renderer_js::pattern::make(&store, id, u32::MAX >> 1),
            Rest::Read { text, entry } => {
                renderer_js::read(&store, &mut world, text, entry, u32::MAX).expect("built");
            }
            Rest::Done(_) => return std::mem::take(&mut interpreter.printed),
            Rest::Thrown(error) => {
                interpreter
                    .printed
                    .push(interpreter.show(&world.mem, error));
                return std::mem::take(&mut interpreter.printed);
            }
            rest => panic!("rests for {rest:?} behind {:?}", interpreter.printed.last()),
        }
    }
}

fn check(name: &str) {
    let of = |end: &str| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/cases/{name}.{end}"));
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    };
    let (expected, source) = (of("txt"), of("js"));
    // The first line may say where the page is.
    let at = source
        .strip_prefix("// at ")
        .and_then(|rest| rest.lines().next());
    let parts = at.map(|at| at.split_at(at.find('/').expect("an address has a path")));
    let parts = parts.map_or(Vec::new(), |(host, path)| {
        let http = ("location.protocol", "http:");
        vec![
            http,
            ("location.hostname", host),
            ("location.pathname", path),
        ]
    });
    let expected: Vec<&str> = expected.lines().skip(1).collect();
    for quantum in [1 << 20, 100] {
        let found = run(&source, &parts, quantum).join("\n");
        let found: Vec<&str> = found.split('\n').collect();
        for (i, line) in expected.iter().enumerate() {
            let found = found.get(i).map_or("nothing", |line| line);
            assert_eq!(
                found,
                *line,
                "line {} of {name}, {quantum} units a turn",
                i + 1
            );
        }
        assert_eq!(found.len(), expected.len(), "lines of {name}");
    }
}

#[test]
fn storage_keeps_what_it_is_given() {
    check("storage");
}

#[test]
fn cookies_are_set_as_in_chrome() {
    check("cookie");
}

#[test]
fn trees_change_as_in_chrome() {
    check("tree");
}

#[test]
fn attributes_and_collections_are_those_of_chrome() {
    check("attributes");
}

#[test]
fn members_convert_and_refuse_as_in_chrome() {
    check("idl");
}

#[test]
fn every_attribute_that_reflects_does_as_in_chrome() {
    check("reflect");
}

#[test]
fn markup_is_read_and_written_as_in_chrome() {
    check("markup");
}

#[test]
fn events_go_as_in_chrome() {
    check("events");
}

#[test]
fn selectors_find_what_they_do_in_chrome() {
    check("select");
}

#[test]
fn tokens_and_copies_are_those_of_chrome() {
    check("tokens");
}
