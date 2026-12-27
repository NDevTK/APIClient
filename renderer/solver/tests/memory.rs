//! What the paths that wait take of the program's memory, and what comes of a page that has more of them than there is memory for.

use renderer_heap::{Counting, taken};
use renderer_page::Visit;
use renderer_solver::{Explorer, Waits};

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

#[test]
fn a_page_with_more_paths_than_memory_ends_with_what_was_found() {
    let store = renderer_page::store();
    let source = "var h = unknown('h', ''); if (h === 'first') print('found');
        for (var i = 0; ; i++) if (h === 'a' + i) print(i);";
    let markup = format!("<script>{source}</script>");
    let mut explorer = Explorer::within(1 << 26, &store, &markup, &Visit::of(&[]));
    let mut turns = 0;
    while explorer.turn(1000) != Waits::Full {
        turns += 1;
    }
    let found = explorer.counts.solved;
    println!("{turns} turns, {found} arms that a text was found for");
    assert!(found > 0);
    assert_eq!(explorer.turn(1000), Waits::Full);
    assert_eq!((explorer.spent(), explorer.counts.solved), (0, found));
}
