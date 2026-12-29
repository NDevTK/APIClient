//! What the paths that wait take of the program's memory, and what comes of a page that has more of them than there is memory for.

use renderer_heap::{Counting, taken};
use renderer_page::Visit;
use renderer_solver::{Explorer, Waits};

#[global_allocator]
static MEMORY: Counting = Counting;

/// The bytes that the explorer has once the visit asked one source this many questions, behind its reads of so many others.
fn takes(sources: u32, questions: u32) -> usize {
    let store = renderer_page::asked_store();
    let reads = (0..sources).map(|i| format!("unknown('of{i}', '');"));
    let asks = (0..questions).map(|i| format!("if (h === 'a{i}') print({i});"));
    let source: String = reads
        .chain(["var h = unknown('h', '');".to_owned()])
        .chain(asks)
        .collect();
    let markup = format!("<script>{source}</script>");
    let before = taken();
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&[]));
    explorer.calls_uncalled = false;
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

/// Each path is short and there are 2^60, so what waits outgrows the one that runs.
#[test]
fn a_page_with_more_paths_than_memory_ends_with_what_was_found() {
    let store = renderer_page::asked_store();
    let asks = (0..60).map(|i| format!("if (unknown('h{i}', '') === 'a') n++;"));
    let source: String = asks.collect();
    let markup = format!("<script>var n = 0; {source} print(n);</script>");
    let mut explorer = Explorer::within(3 << 25, &store, &markup, &Visit::of(&[]));
    explorer.calls_uncalled = false;
    let mut turns = 0;
    while explorer.turn(1000) != Waits::Full {
        turns += 1;
    }
    let found = explorer.counts.solved;
    println!("{turns} turns, {found} arms that a text was found for");
    assert!(found > 0);
    let gaps: Vec<_> = explorer
        .ended
        .iter()
        .filter_map(|end| end.gap.as_ref())
        .collect();
    assert!(gaps.is_empty(), "{gaps:?}");
    assert_eq!(explorer.turn(1000), Waits::Full);
    assert_eq!((explorer.spent(), explorer.counts.solved), (0, found));
}

/// Less memory than its paths have takes the worlds of those that wait, which are made again, and only too little for what stays ends it.
/// With more it goes on.
#[test]
fn a_limit_that_falls_takes_worlds_first() {
    let store = renderer_page::asked_store();
    let source: String = (0..20)
        .map(|i| {
            format!("if (unknown('h{i}', '') === 'a') {{ var own = new Array(200000).fill({i}); for (var n = 0; n < 30000; n++); throw print(own[7]); }}")
        })
        .collect();
    let markup = format!("<script>{source}</script>");
    let run = |limits: &[(usize, usize)]| {
        let mut explorer = Explorer::new(&store, &markup, &Visit::of(&[]));
        explorer.calls_uncalled = false;
        let (mut turns, mut full) = (0, 0);
        loop {
            if let Some((_, most)) = limits.iter().find(|(at, _)| *at == turns) {
                explorer.limit(*most);
            }
            turns += 1;
            match explorer.turn(1000) {
                Waits::Nothing | Waits::Again(4..) => break,
                Waits::Full => full += 1,
                _ => {}
            }
        }
        let mut ends: Vec<_> = explorer
            .ended
            .iter()
            .map(|end| end.printed.join(" "))
            .collect();
        ends.sort();
        ends.dedup();
        (ends, full)
    };
    let (free, _) = run(&[]);
    assert_eq!(free.len(), 21);
    let (short, full) = run(&[(3000, 1 << 27)]);
    assert_eq!((short, full), (free.clone(), 0));
    let (stopped, full) = run(&[(3000, 1 << 20), (3010, 8 << 30)]);
    assert_eq!((stopped, full), (free, 10));
}

/// What the page did before it asked anything is not done again for each of those that parted behind that.
#[test]
fn a_world_is_made_again_from_the_last_station_on_its_way() {
    let store = renderer_page::asked_store();
    let arms = (0..20).map(|i| format!("if (unknown('h{i}', '') === 'a') {{ var own = new Array(400000).fill({i}); for (n = 0; n < 60000; n++); throw print(own[7]); }}"));
    let arms: String = arms.collect();
    let markup = format!(
        "<script>var kept = []; for (var n = 0; n < 1000000; n++) if (n % 100 === 0) kept.push(n); {arms}</script>"
    );
    let run = |limit: Option<usize>| {
        let mut explorer = Explorer::new(&store, &markup, &Visit::of(&[]));
        explorer.calls_uncalled = false;
        let mut work = 0;
        while !explorer.ended.iter().any(|end| end.is_visits) {
            explorer.turn(1000);
            work += explorer.spent();
        }
        limit.into_iter().for_each(|most| explorer.limit(most));
        while !matches!(explorer.turn(1000), Waits::Nothing | Waits::Again(4..)) {}
        let mut ends: Vec<_> = explorer
            .ended
            .iter()
            .map(|end| end.printed.join(" "))
            .collect();
        ends.sort();
        (ends, explorer.counts.again, work)
    };
    let (free, again, _) = run(None);
    assert_eq!((free.len(), again), (21, 0));
    let (short, again, page) = run(Some(6 << 24));
    println!("{again} units again, the page did {page} before it asked");
    assert_eq!(short, free);
    assert!(
        again > 0 && again < page * 2,
        "{again} units again, {page} before the first question"
    );
}
