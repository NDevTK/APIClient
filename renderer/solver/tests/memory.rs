//! What the paths that wait take of the program's memory.

use renderer_heap::{Counting, taken};
use renderer_page::Visit;
use renderer_solver::Explorer;

#[global_allocator]
static MEMORY: Counting = Counting;

/// The bytes that the explorer has once the visit asked one source this many questions, behind its reads of so many others.
fn takes(sources: u32, questions: u32) -> usize {
    let store = renderer_page::store();
    let reads = (0..sources).map(|i| format!("unknown('of{i}', '');"));
    let asks = (0..questions).map(|i| format!("if (h === 'a{i}') print({i});"));
    let source: String = reads
        .chain(["var h = unknown('h', '');".to_owned()])
        .chain(asks)
        .collect();
    let markup = format!("<script>{source}</script>");
    let before = taken();
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&[]));
    while !explorer.ended.iter().any(|end| end.is_visits) {
        explorer.turn(1000);
    }
    taken() - before
}

/// What a path read is there once, however many wait that come from it.
#[test]
fn an_arm_takes_what_it_adds() {
    let each = |sources| (takes(sources, 600) - takes(sources, 100)) / 500;
    let (few, many) = (each(10), each(1000));
    println!("{few} bytes for each question behind 10 sources, {many} behind 1000");
    assert!(
        many < few * 2,
        "{many} bytes for one behind 1000 sources, {few} behind 10"
    );
}
