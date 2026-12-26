//! What a park of a loaded document costs: `park <file>...`. Each is loaded as `visit` does, and then the bytes of its world on the
//! baseline of an opened page are said, with the time to write them and to stand on them again, and the same of what it has beside it.

use renderer_base::Work;
use renderer_heap::{Value, World};
use renderer_html::Parser;
use renderer_js::interpret::Rest as Script;
use renderer_page::{Answer, Pages, Rest, Visit};

/// How often each is done, since the scheduler counts in steps of milliseconds.
const TURNS: u32 = 200;

/// Milliseconds the process ran on a processor.
fn processor() -> f64 {
    let stat = std::fs::read_to_string("/proc/self/schedstat");
    let stat = stat.expect("Linux's scheduler statistics");
    let first = stat.split(' ').next().expect("a time");
    first.parse::<f64>().expect("nanoseconds") / 1e6
}

fn main() {
    for file in std::env::args().skip(1) {
        let store = renderer_page::store();
        let mut pages = Pages::new(&store);
        let heap = renderer_page::heap(1 << 31);
        let mut world = World::new(&heap);
        pages.open(&mut world, &Visit::of(&[]));
        let next = world.fork();
        let opened = world.switch(next);
        let parser = Pages::parser(&world);
        let markup = std::fs::read(&file).expect("a file that is read");
        let markup = store.name(&String::from_utf8_lossy(&markup));
        Parser::feed(&mut world.mem, parser, Value::name(markup.0));
        Parser::close(&mut world.mem, parser);
        let mut left = 200;
        while left > 0 {
            match pages.run(&mut world, &mut Work::new(1 << 20)) {
                Rest::Full | Rest::Script(Script::Full) => world.collect(),
                Rest::Script(Script::Missing(code)) => {
                    if renderer_js::make(&store, code, u32::MAX >> 1).is_err() {
                        pages.abandon(&mut world);
                    }
                }
                Rest::Script(Script::Pattern(id)) => {
                    renderer_js::pattern::make(&store, id, u32::MAX >> 1);
                }
                Rest::Script(Script::Read { text, entry, .. }) => {
                    if renderer_js::read(&store, &mut world, text, entry, u32::MAX >> 1).is_err() {
                        pages.abandon(&mut world);
                    }
                }
                Rest::Script(Script::Fork { likely, .. }) => {
                    let path = Pages::path(&world);
                    world.mem.edit(path).answer(likely.unwrap_or(true));
                }
                Rest::Script(Script::Gap(_)) => pages.abandon(&mut world),
                Rest::Ask(asked) => pages.answer(&mut world, asked.id, 0, Answer::Failed),
                Rest::Waits { .. } => left -= 1,
                Rest::Done => break,
                _ => {}
            }
        }
        world.collect_all();
        let held = world.held();
        let styles = processor();
        let mut beside = pages.beside(&mut world);
        for _ in 1..TURNS {
            beside = pages.beside(&mut world);
        }
        let styles = processor() - styles;
        let next = world.fork();
        let stands = world.switch(next);
        let begin = processor();
        let mut parked = Vec::new();
        for _ in 0..TURNS {
            parked = stands.park(&opened);
        }
        let written = processor();
        drop((stands, world.switch(opened)));
        let begin_again = processor();
        for _ in 0..TURNS {
            drop(world.resume(&parked));
        }
        let stood = processor();
        let resumed = world.resume(&parked);
        drop(world.switch(resumed));
        let again = processor();
        pages.back(&mut world, &beside);
        let again = processor() - again;
        let count: usize = beside.0.iter().map(|(_, of)| of.all.len()).sum();
        let bytes: usize = beside.0.iter().map(|(_, of)| of.bytes()).sum();
        println!(
            "{file}: styles beside it: {count} elements in {bytes} bytes, {:.2} ms to ask, {again:.2} ms to stand again",
            styles / f64::from(TURNS)
        );
        println!(
            "{file}: {} KB held, {} KB parked, {:.2} ms to park, {:.2} ms to resume",
            held / 1024,
            parked.len() / 1024,
            (written - begin) / f64::from(TURNS),
            (stood - begin_again) / f64::from(TURNS)
        );
    }
}
