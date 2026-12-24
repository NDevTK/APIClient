//! How long a frame of a page takes that asks where its boxes are, when nothing changed since the last one and when something small
//! did: `frames [rows]`, for so many rows of six elements each. Milliseconds of a frame, the script's own part with it.

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

use ahem::Ahem;
use renderer_base::Work;
use renderer_heap::{Value, World};
use renderer_html::Parser;
use renderer_page::{Pages, Rest, Visit};
use std::time::Instant;

const FRAMES: u32 = 100;

/// What each frame does, `n` being its number, `last` the text of the last row and `at` the rectangle of an element.
const CASES: [(&str, &str); 8] = [
    ("nothing is asked", ""),
    ("nothing changed", "at(last)"),
    ("an attribute that no rule asks", "last.title = n; at(last)"),
    (
        "a class of one element",
        "last.className = n % 2 ? 'on' : ''; at(last)",
    ),
    (
        "a width of one element",
        "last.style.width = n % 2 + 30 + 'px'; at(last)",
    ),
    ("a text", "last.firstChild.data = 'text ' + n; at(last)"),
    (
        "a class of the body",
        "document.body.className = n % 2 ? 'open' : ''; at(last)",
    ),
    (
        "a new row",
        "rows.append(rows.firstChild.cloneNode(true)); at(last)",
    ),
];

/// The time from the start until nothing is left to do.
fn run(markup: &str) -> f64 {
    let store = renderer_page::store();
    let mut pages = Pages::new(&store);
    pages.measures_with(Box::new(Ahem::read()));
    let heap = renderer_page::heap(1 << 31);
    let mut world = World::new(&heap);
    pages.open(&mut world, &Visit::of(&[]));
    let parser = Pages::parser(&world);
    let markup = store.name(markup);
    Parser::feed(&mut world.mem, parser, Value::name(markup.0));
    Parser::close(&mut world.mem, parser);
    let mut begun = Instant::now();
    loop {
        match pages.run(&mut world, &mut Work::new(1 << 20)) {
            Rest::Done
            | Rest::Waits {
                requests: 0,
                time: None,
            } => break,
            Rest::Full => world.collect(),
            _ => {}
        }
        for line in pages.interpreter.printed.drain(..) {
            match line.as_str() {
                "begins" => begun = Instant::now(),
                line => println!("{line}"),
            }
        }
    }
    begun.elapsed().as_secs_f64() * 1e3
}

fn main() {
    let rows = std::env::args()
        .nth(1)
        .map_or(500, |n| n.parse().expect("a number"));
    let row = "<li class=row><a href=x><b>name</b></a><p>some words of it <i>and more</i> <span>end</span></p></li>";
    let body = row.repeat(rows);
    println!("{} elements", rows * 6);
    for (what, does) in CASES {
        let script = format!(
            "const rows = document.querySelector('ul'), last = rows.lastChild.querySelector('span'); let n = 0; \
             const at = r => r.getBoundingClientRect(); at(last); \
             const frame = () => {{ {does}; if (++n < {FRAMES}) requestAnimationFrame(frame); }}; \
             requestAnimationFrame(() => {{ print('begins'); requestAnimationFrame(frame); }});"
        );
        let sheet = "body { font: 16px/1 Ahem } .row { display: flex; margin: 4px } p { margin: 0 8px } .on { color: red } .open .menu { top: 0 }\
                     li:first-child { margin-top: 0 } b { font-size: 20px }";
        let time = run(&format!(
            "<!doctype html><style>{sheet}</style><ul>{body}</ul><script>{script}</script>"
        ));
        println!("{what}: {:.3}", time / f64::from(FRAMES));
    }
}
