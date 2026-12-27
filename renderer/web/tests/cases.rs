//! Runs each script of `cases/` in a document with nothing in it, and expects what Chrome printed: `chrome.mjs` asked it.

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

use renderer_base::Work;
use renderer_compile::compiler;
use renderer_heap::{Heap, Value, World};
use renderer_js::interpret::{Interpreter, Rest};
use renderer_js::machine;
use renderer_js::store::Store;
use renderer_web::cookie;
use renderer_web::storage::{self, Kind};
use renderer_web::visit::Visit;
use std::path::Path;

fn run(source: &str, at: &[(&str, &str)], quantum: u32) -> Vec<String> {
    run_with(source, at, quantum, &[], |_, _| {})
}

/// What the script prints behind what `before` does with a new page, given `quantum` units of work at a time, with a trace and a fork that is dropped at every rest.
fn run_with(
    source: &str,
    at: &[(&str, &str)],
    quantum: u32,
    answers: &[bool],
    before: impl FnOnce(&mut Interpreter<'_>, &mut World),
) -> Vec<String> {
    let mut answers = answers.iter();
    let store = Store::with(renderer_web::tables(true));
    let kinds = [
        renderer_js::KINDS,
        renderer_dom::KINDS,
        renderer_html::KINDS,
        renderer_xml::KINDS,
        renderer_web::KINDS,
    ]
    .concat();
    let mut world = World::new(&Heap::new(&kinds, 1 << 32));
    let mut interpreter = Interpreter::new(&store);
    interpreter.start = 1e12;
    renderer_web::member::thread(&mut interpreter).faces = Some(Box::new(ahem::Ahem::read()));
    let path = interpreter.path(&mut world.mem);
    world.set_anchor(path);
    renderer_web::open(&mut interpreter, &mut world.mem, &Visit::of(at));
    before(&mut interpreter, &mut world);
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
            Rest::Read { text, entry, .. } => {
                renderer_js::read(&store, &mut world, text, entry, u32::MAX).expect("built");
            }
            Rest::Done(_) => return std::mem::take(&mut interpreter.printed),
            Rest::Thrown(error) => {
                interpreter
                    .printed
                    .push(interpreter.show(&world.mem, error));
                return std::mem::take(&mut interpreter.printed);
            }
            Rest::Fork { .. } => {
                let answer = answers.next().expect("an answer for each question");
                world.mem.edit(path).answer(*answer);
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
        let wrong = expected.iter().enumerate().filter_map(|(i, line)| {
            let found = found.get(i).map_or("nothing", |line| line);
            (found != *line).then(|| format!("{}: {found}\n  not {line}\n", i + 1))
        });
        let wrong: String = wrong.take(12).collect();
        assert!(
            wrong.is_empty(),
            "lines of {name}, {quantum} units a turn\n{wrong}"
        );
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

/// What was there before the page is found, once each, and is no longer behind a write.
#[test]
fn what_the_visit_finds_comes_from_outside() {
    let at = [
        ("location.protocol", "https:"),
        ("location.hostname", "www.a.test"),
        ("location.pathname", "/dir/page"),
    ];
    let items = [("k", "from outside"), ("other", "stays")];
    let cookies = [
        "a=1; Path=/",
        "b=22; Path=/dir; Secure",
        "gone=3; Path=/other",
        "c=4; Domain=a.test; Path=/",
    ];
    let before = |interpreter: &mut Interpreter<'_>, world: &mut World| {
        storage::fill(interpreter, &mut world.mem, Kind::Local, &items);
        cookie::fill(interpreter, &mut world.mem, &cookies);
    };
    let source = "
        var first = localStorage.getItem('k');
        print(localStorage.length, first === localStorage.k, localStorage.key(1), 'other' in localStorage);
        localStorage.k = 'own'; delete localStorage.other;
        print(localStorage.k, localStorage.getItem('other'), localStorage.length);
        document.cookie = 'a=mine; Path=/'; document.cookie = 'c=; Domain=a.test; Path=/; Max-Age=0';
        print(document.cookie.length, document.cookie);";
    let found = run_with(source, &at, 1 << 20, &[], before);
    assert_eq!(
        found,
        [
            "2 unknown() true other true",
            "own null 1",
            "12 b=22; a=mine"
        ]
    );
}

/// What the script prints on a path that answers so, where `k` of the storage is `a b` from outside.
fn answered(source: &str, answers: &[bool]) -> Vec<String> {
    run_with(source, &[], 1 << 20, answers, |interpreter, world| {
        storage::fill(interpreter, &mut world.mem, Kind::Local, &[("k", "a b")]);
    })
}

#[test]
fn selectors_ask_what_an_unknown_attribute_holds() {
    let source = "
        const html = document.appendChild(document.createElement('html'));
        const [one, two] = ['one', 'two'].map(id => html.appendChild(document.createElement('p')));
        one.id = 'one'; two.id = 'two';
        one.className = localStorage.getItem('k');
        const found = document.querySelectorAll('.x, .y .z, p.b, [class^=q]');
        print(found.length, found[0] === one, one.matches('.x'), one.matches('.b'), two.matches('.b'));";
    // Neither `x` nor `z`, but `b`; the last call asks for `x` alone.
    let found = answered(source, &[false, true, false]);
    assert_eq!(found, ["1 true false true false"]);
    // One of the two: `x`. No more is asked before `b` is.
    let found = answered(source, &[true, true, true]);
    assert_eq!(found, ["1 true true true false"]);
    // `z`, which has no `.y` around it, and no `b`; but it begins with `q`.
    let found = answered(source, &[true, false, true, false, true]);
    assert_eq!(found, ["1 true false false false"]);
}

#[test]
fn an_unknown_selector_is_an_id_of_the_tree() {
    let source = "
        const html = document.appendChild(document.createElement('html'));
        for (const id of ['one', 'two']) html.appendChild(document.createElement('p')).id = id;
        const found = document.querySelector(localStorage.getItem('k'));
        print(found && found.id);";
    // One of the tree's, but not the first.
    assert_eq!(answered(source, &[true, false, true]), ["two"]);
    // Another id.
    assert_eq!(answered(source, &[false, true]), ["null"]);
    // The example, which finds nothing either.
    assert_eq!(answered(source, &[false, false]), ["null"]);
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
fn styles_are_those_of_chrome() {
    check("style");
}

#[test]
fn media_queries_are_those_of_chrome() {
    check("media");
}

#[test]
fn tokens_and_copies_are_those_of_chrome() {
    check("tokens");
}

#[test]
fn changes_are_heard_as_in_chrome() {
    check("observer");
}

#[test]
fn chance_is_given_as_in_chrome() {
    check("crypto");
}

#[test]
fn events_of_a_mouse_are_those_of_chrome() {
    check("mouse");
}

#[test]
fn a_text_becomes_a_document_as_in_chrome() {
    check("parser");
}

#[test]
fn controls_are_valid_as_in_chrome() {
    check("validity");
}

#[test]
fn controls_have_the_values_of_chrome() {
    check("controls");
}

#[test]
fn trees_are_walked_as_in_chrome() {
    check("traversal");
}

#[test]
fn texts_are_encoded_as_in_chrome() {
    check("encoding");
}

#[test]
fn times_are_marked_and_measured_as_in_chrome() {
    check("timing");
}

#[test]
fn pairs_of_headers_iterate_as_in_chrome() {
    check("pairs");
}

#[test]
fn addresses_and_their_parameters_are_those_of_chrome() {
    check("url");
}
