//! Loads each page of `cases/` and expects what Chrome printed: `chrome.mjs` asked it.

use renderer_base::{Text, Work};
use renderer_heap::{Value, World};
use renderer_html::Parser;
use renderer_js::interpret;
use renderer_js::text;
use renderer_page::{Answer, Asked, Pages, Rest, Use};
use std::path::{Path, PathBuf};

fn file(name: &str) -> PathBuf {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases");
    cases.join(name.split('?').next().expect("a name"))
}

/// What the page prints, given `quantum` units of work at a time, with a trace and a fork that is dropped at every rest. A request
/// is answered after as many milliseconds of the page's clock as the number behind its `?` says.
fn run(name: &str, quantum: u32) -> Vec<String> {
    let markup = std::fs::read_to_string(file(&format!("{name}.html"))).expect("a page");
    let store = renderer_page::store();
    let mut pages = Pages::new(&store);
    let mut world = World::new(&renderer_page::heap(1 << 32));
    let origin = "http://127.0.0.1:80";
    pages.open(&mut world, &[("location.origin", origin)]);
    let parser = Pages::parser(&world);
    let markup = Value::name(store.intern(Text::from(markup.as_str())).0);
    Parser::feed(&mut world.mem, parser, markup);
    Parser::close(&mut world.mem, parser);
    let mut open: Vec<(f64, Asked, String)> = Vec::new();
    loop {
        match pages.run(&mut world, &mut Work::new(quantum)) {
            Rest::Quantum | Rest::Script(interpret::Rest::Quantum) => {}
            Rest::Full | Rest::Script(interpret::Rest::Full) => world.collect(),
            Rest::Script(interpret::Rest::Missing(code)) => {
                renderer_js::make(&store, code, u32::MAX).expect("built")
            }
            // What the page asks of its address is answered as the address answers it.
            Rest::Script(interpret::Rest::Fork { likely, .. }) => {
                let path = Pages::path(&world);
                let yes = likely.expect("a text answers every question about it");
                world.mem.edit(path).answer(yes);
            }
            Rest::Script(interpret::Rest::Pattern(id)) => {
                renderer_js::pattern::make(&store, id, u32::MAX >> 1)
            }
            Rest::Script(interpret::Rest::Read { text, entry }) => {
                renderer_js::read(&store, &mut world, text, entry, u32::MAX).expect("built")
            }
            Rest::Ask(asked) => {
                let address = text::whole(&store, &world.mem, asked.address).to_string();
                let query = address.split('?').nth(1).unwrap_or("");
                let digits = query.split('&').next().expect("a first part");
                let delay: f64 = digits.parse().unwrap_or(0.0);
                open.push((delay, asked, address));
            }
            Rest::Waits { requests, time } => {
                // An image that asked anew does not wait for what it asked before.
                assert!(
                    requests as usize <= open.len(),
                    "requests nobody was told of"
                );
                open.sort_by(|a, b| a.0.total_cmp(&b.0));
                let first = open.first().map(|first| first.0);
                let passes = match (first, time) {
                    (Some(first), Some(time)) if time < first => time,
                    (None, Some(_)) => continue,
                    (Some(first), _) => first,
                    (None, None) => unreachable!("it waits for nothing"),
                };
                open.iter_mut().for_each(|open| open.0 -= passes);
                if first == Some(passes) {
                    let (_, asked, address) = open.remove(0);
                    let is_image = asked.purpose == Use::Image;
                    let answer = match std::fs::read_to_string(file(&address)) {
                        Err(_) => Answer::Failed,
                        Ok(_) if is_image => Answer::Image(3, 4),
                        Ok(source) => {
                            let source = store.intern(Text::from(source.as_str()));
                            Answer::Script(Value::name(source.0))
                        }
                    };
                    pages.pass(&mut world, passes);
                    pages.answer(&mut world, asked.id, answer);
                }
            }
            Rest::Done => return pages.interpreter.printed,
            rest => panic!("{rest:?} behind {:?}", pages.interpreter.printed.last()),
        }
        let other = world.fork();
        drop(world.switch(other));
        world.collect_all();
    }
}

fn check(name: &str) {
    let expected = std::fs::read_to_string(file(&format!("{name}.txt"))).expect("a case");
    let expected: Vec<&str> = expected.lines().skip(1).collect();
    for quantum in [1 << 20, 100] {
        let found = run(name, quantum);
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
fn a_page_loads_in_the_order_of_chrome() {
    check("load");
}

#[test]
fn inserted_scripts_run_in_the_order_of_chrome() {
    check("inserted");
}

#[test]
fn a_written_script_from_outside_holds_the_parser_up() {
    check("write");
}

#[test]
fn messages_and_timers_come_in_the_order_of_chrome() {
    check("messages");
}
