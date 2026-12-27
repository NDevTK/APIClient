//! What a page costs before its first byte: the store of the engine's names once a process, and its realm once a page.

use renderer_heap::World;
use renderer_page::{Pages, Visit};

/// Milliseconds the process ran on a processor.
fn processor() -> f64 {
    let stat = std::fs::read_to_string("/proc/self/schedstat");
    let stat = stat.expect("Linux's scheduler statistics");
    let first = stat.split(' ').next().expect("a time");
    first.parse::<f64>().expect("nanoseconds") / 1e6
}

fn main() {
    // The kernel counts by the tick, so each is done many times.
    let (begin, count) = (processor(), 100);
    for _ in 0..count {
        drop(renderer_page::store());
    }
    let each = (processor() - begin) / f64::from(count);
    println!("{each:.3} ms for the store");
    let store = renderer_page::store();
    let heap = renderer_page::heap(1 << 32);
    let mut pages = Pages::new(&store);
    let mut world = World::new(&heap);
    pages.open(&mut world, &Visit::of(&[]));
    world.collect_all();
    println!("{} KB held", world.held() / 1024);
    let (begin, count) = (processor(), 100_000);
    for _ in 0..count {
        drop(world.fork());
    }
    let each = (processor() - begin) / f64::from(count);
    println!("{each:.5} ms for a fork of a page that did nothing");
    drop(world);
    let (begin, count) = (processor(), 1000);
    for _ in 0..count {
        pages.open(&mut World::new(&heap), &Visit::of(&[]));
    }
    let each = (processor() - begin) / f64::from(count);
    println!("{each:.3} ms for a page");
}
