//! Parses each page given and writes the processor time a parse took and what it holds.

use renderer_base::{Text, Work};
use renderer_dom::node;
use renderer_heap::{Heap, Ref, Value, World};
use renderer_html::encoding::{self, Kind};
use renderer_html::{Html, Parser, Rest, Start};
use renderer_js::store::Store;
use std::sync::Arc;

/// Milliseconds of processor time of this process, from the kernel's own count.
fn processor() -> f64 {
    let stat =
        std::fs::read_to_string("/proc/self/schedstat").expect("Linux's scheduler statistics");
    let ran = stat.split(' ').next().and_then(|ns| ns.parse::<f64>().ok());
    ran.expect("nanoseconds this process ran") / 1e6
}

/// Parses `bytes` once. Returns the world that holds the document as its anchor, and what the parse was charged.
fn parse(html: &mut Html, store: &Store, heap: &Arc<Heap>, bytes: &[u8]) -> (World, u64) {
    let mut world = World::new(heap);
    let document = node::document(&mut world.mem, renderer_dom::Home::HTMLDocument, Ref::NONE);
    let start = Start {
        document,
        scripting: true,
        keeps_mode: false,
        shadow_roots: true,
        is_inert: false,
    };
    let parser = Parser::new(&mut world.mem, start);
    world.set_anchor(parser);
    let (units, _) = encoding::text(bytes, Kind::Html, None, None);
    let text = Value::name(store.intern(Text::from_units(&units)).0);
    Parser::feed(&mut world.mem, parser, text);
    Parser::close(&mut world.mem, parser);
    let mut charged = 0;
    loop {
        let mut work = Work::new(100_000);
        let parser = world.anchor();
        let rest = html.parse(store, &mut world.mem, parser, &mut work);
        charged += work.charged();
        match rest {
            Rest::Done => break,
            Rest::Script(_) => Parser::script_ran(&mut world.mem, parser),
            Rest::Full => world.collect(),
            Rest::Quantum => {}
            Rest::Input | Rest::Custom => {
                unreachable!("the input is closed and nothing is defined")
            }
        }
    }
    let root = Parser::root(&world.mem, world.anchor());
    world.set_anchor(root);
    (world, charged)
}

fn main() {
    let store = Store::new();
    let mut html = Html::new(&store);
    let heap = renderer_html::heap(1 << 32);
    for path in std::env::args().skip(1) {
        let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
        let used = heap.held();
        let (mut world, charged) = parse(&mut html, &store, &heap, &bytes);
        world.collect_all();
        let held = (world.held() - used) / 1024;
        let root = world.anchor();
        let (mut nodes, mut at) = (0, Some(root));
        while let Some(node) = at {
            nodes += 1;
            at = node::after(&world.mem, root, node).map(|(node, _)| node);
        }
        drop(world);
        // The kernel counts by the tick, so many parses are measured at once.
        let (begin, mut parses, mut took) = (processor(), 0, 0.0);
        while took < 1000.0 {
            for _ in 0..10 {
                drop(parse(&mut html, &store, &heap, &bytes));
            }
            parses += 10;
            took = processor() - begin;
        }
        let each = took / f64::from(parses);
        println!("{each:.3} ms {nodes} nodes {held} KB held {charged} charged {parses} parses");
    }
}
