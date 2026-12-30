//! What the paths that wait take of the program's memory, and what comes of a page that has more of them than there is memory for.

use renderer_heap::{Counting, taken};
use renderer_page::Visit;
use renderer_solver::{Answer, Came, Explorer, Reply, Waits};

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

/// The bytes that are taken when a loop over a list that nobody gave comes to each of these rounds, and the requests of those that left it by then.
/// `forgets`: what waits goes every so many turns.
fn at_rounds(rounds: [u32; 2], forgets: Option<u32>) -> ([usize; 2], Vec<String>) {
    let store = renderer_page::asked_store();
    let [few, many] = rounds;
    let markup = format!(
        "<script>window.walks = list => {{ let i = 0; for (; i < list.length; i++) if (i === {few} || i === {many}) fetch('/at'); fetch('/left?' + i); }};</script>"
    );
    let mut explorer = Explorer::new(
        &store,
        &markup,
        &Visit::of(&[("location.href", "https://a.test/")]),
    );
    let (mut all, mut at, mut turns) = (Vec::new(), Vec::new(), 0);
    while at.len() < 2 {
        turns += 1;
        if forgets.is_some_and(|each| turns % each == 0) {
            explorer.limit(1);
            explorer.limit(1 << 33);
        }
        explorer.turn(1000);
        for ask in explorer.asks() {
            let address = format!("{:?}", ask.sent.address);
            match address.contains("/at") {
                true => at.push(taken()),
                false => all.push(address),
            }
            explorer.came(ask.number, Came::Unsent);
        }
    }
    (at.try_into().expect("two rounds"), all)
}

/// A path that goes round a loop leaves one that ends it there at each round, and most of these wait for ever. A round takes what the path learned in it
/// and a line of what waits, and nothing of the path so far.
#[test]
fn a_round_of_a_loop_takes_little() {
    let ([few, many], left) = at_rounds([1000, 9000], None);
    let each = (many - few) / 8000;
    println!("{each} bytes for each round, {} left it", left.len());
    assert!(each < 3000, "{each} bytes for each round");
}

/// Those that wait as one have each their turn, once, also where all of them went.
#[test]
fn each_that_leaves_a_loop_has_its_turn() {
    for forgets in [None, Some(50)] {
        let mut left = at_rounds([10, 3000], forgets).1;
        let count = left.len();
        left.sort();
        left.dedup();
        assert_eq!(left.len(), count, "one had two turns");
        for round in 0..25 {
            let address = format!("{:?}", format!("https://a.test/left?{round}"));
            assert!(
                left.contains(&address),
                "none left at {round} of {count}, {forgets:?}"
            );
        }
    }
}

/// Each path is short and there are 2^60, so what waits outgrows the one that runs.
#[test]
fn a_page_with_more_paths_than_memory_ends_with_what_was_found() {
    let store = renderer_page::asked_store();
    let asks = (0..60).map(|i| format!("if (unknown('h{i}', '') === 'a') n++;"));
    let source: String = asks.collect();
    let markup = format!("<script>var n = 0; {source} print(n);</script>");
    let mut explorer = Explorer::within(1 << 25, &store, &markup, &Visit::of(&[]));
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
    // Each of the twenty would do all that the page did.
    assert!(again > 0 && again < page * 5);
}

/// The sides of questions that lie apart, each with a world of its own, come to the same requests though nearly all of them went and were made again.
#[test]
fn what_went_comes_to_the_same() {
    let store = renderer_page::asked_store();
    let asks = (0..6).map(|i| {
        format!("if (unknown('h{i}', '') === 'a{i}') of.push({i}); for (n = 0; n < 3000; n++) all[n % 5000 + {i}] = n;")
    });
    let asks: String = asks.collect();
    let markup =
        format!("<script>var n, all = [], of = []; {asks} fetch('/of?' + of.join());</script>");
    let run = |limit: Option<usize>| {
        let mut explorer = Explorer::new(
            &store,
            &markup,
            &Visit::of(&[("location.href", "https://a.test/")]),
        );
        explorer.calls_uncalled = false;
        let mut turns = 0;
        loop {
            turns += 1;
            if let Some(most) = limit.filter(|_| turns % 500 == 0) {
                explorer.limit(1);
                explorer.limit(most);
            }
            let waits = explorer.turn(1000);
            let asks = explorer.asks();
            if asks.is_empty() && matches!(waits, Waits::Nothing | Waits::Again(4..)) {
                break;
            }
            for ask in asks {
                explorer.came(ask.number, Came::Unsent);
            }
        }
        let mut all: Vec<_> = explorer
            .records
            .iter()
            .map(|of| format!("{:?}", of.address))
            .collect();
        all.sort();
        (all, explorer.counts.again)
    };
    let (free, again) = run(None);
    assert_eq!((free.len(), again), (1 << 6, 0));
    let (short, again) = run(Some(1 << 30));
    println!("{again} units again");
    assert!(again > 0);
    assert_eq!(short, free);
}

/// A path is not begun again from where it waited for a text to be read.
#[test]
fn a_world_is_made_again_behind_a_long_script() {
    let store = renderer_page::asked_store();
    let long = "f({a:1});".repeat(50_000);
    let asks = (0..6).map(|i| format!("if (unknown('h{i}', '') === 'a') own.push({i});"));
    let asks: String = asks.collect();
    let markup = format!(
        "<script>function f() {{}} if (0) {{{long}}} var own = []; {asks} print(own.join())</script>"
    );
    let run = |forgets: bool| {
        let mut explorer = Explorer::new(&store, &markup, &Visit::of(&[]));
        explorer.calls_uncalled = false;
        let mut turns = 0;
        while !matches!(explorer.turn(1000), Waits::Nothing | Waits::Again(4..)) {
            turns += 1;
            if forgets && turns % 100 == 0 {
                explorer.limit(1);
                explorer.limit(8 << 30);
            }
        }
        let ends = explorer.ended.iter().map(|end| end.printed.join(" "));
        let mut ends: Vec<_> = ends.collect();
        ends.sort();
        (ends, explorer.counts.again)
    };
    let (free, again) = run(false);
    assert_eq!((free.len(), again), (1 << 6, 0));
    let (short, again) = run(true);
    assert!(again > 0);
    assert_eq!(short, free);
}

/// A font's bytes are those of its reply, and no path has them for itself.
#[test]
fn a_font_that_came_is_kept_as_its_reply() {
    let store = renderer_page::asked_store();
    let markup = "<script>new FontFace('A', 'url(/a.ttf)').load().then((face) => print(face.status))</script>";
    let visit = Visit::of(&[("location.href", "https://a.test/")]);
    let mut explorer = Explorer::new(&store, markup, &visit);
    explorer.calls_uncalled = false;
    let (mut at_first, mut most) = (None, 0);
    while !explorer.ended.iter().any(|end| end.is_visits) {
        explorer.turn(1000);
        most = most.max(taken());
        for ask in explorer.asks() {
            assert_eq!(ask.sent.address, "https://a.test/a.ttf");
            let answer = Answer::Reply(Reply {
                status: 200,
                body: b"true".repeat(1 << 18).into(),
                ..Reply::default()
            });
            (at_first, most) = (Some(taken()), 0);
            explorer.came(ask.number, Came::Answer { answer, took: 1.0 });
        }
    }
    let visit = explorer.ended.iter().find(|end| end.is_visits);
    assert_eq!(visit.expect("just seen").printed, ["loaded"]);
    let at_first = at_first.expect("the page asks for it");
    assert!(
        most < at_first + (1 << 19),
        "{at_first} bytes with the reply, {most} behind it"
    );
}

/// A reply that comes while a worker computes has its moment behind what the worker did by then, and has it again where the page is made again: a build
/// with asserts compares how much was done at each question.
#[test]
fn a_reply_that_came_while_a_worker_computed_comes_so_again() {
    let store = renderer_page::asked_store();
    let worker = "onmessage = () => { let n; for (n = 0; n < 800000; n++); postMessage(n); };";
    let markup = format!(
        "<script>var count = 0, worker = new Worker('data:text/javascript,' + encodeURIComponent(`{worker}`)); worker.onmessage = () => count++;
            worker.postMessage(1);
            fetch('/late').then(() => {{ if (unknown('h', '') === 'a') print('a', count); else print('b', count); }});</script>"
    );
    let run = |is_short: bool| {
        let mut explorer = Explorer::new(
            &store,
            &markup,
            &Visit::of(&[("location.href", "https://a.test/")]),
        );
        let (mut late, mut turns) = (None, 0);
        loop {
            turns += 1;
            let waits = explorer.turn(1000);
            late = late.or(explorer
                .asks()
                .into_iter()
                .find(|ask| ask.sent.address.ends_with("/late")));
            if turns == 440 {
                let ask = late.take().expect("the page asks for it");
                let answer = Answer::Reply(Reply {
                    status: 200,
                    body: b"late"[..].into(),
                    ..Reply::default()
                });
                explorer.came(ask.number, Came::Answer { answer, took: 1.0 });
            }
            if is_short && turns > 440 && turns % 2 == 0 {
                explorer.limit(1);
                explorer.limit(1 << 33);
            }
            if turns > 440 && matches!(waits, Waits::Nothing | Waits::Again(4..)) {
                break;
            }
            assert!(turns < 20_000, "it ends");
        }
        let ends = explorer.ended.iter().map(|end| end.printed.join(" "));
        let mut ends: Vec<_> = ends.collect();
        ends.sort();
        ends.dedup();
        (ends, explorer.counts.again)
    };
    let (free, _) = run(false);
    let (short, again) = run(true);
    println!("{free:?}, {again} units again");
    assert!(again > 0);
    assert_eq!(short, free);
}

/// What a page does to its history is told to who shows it, which is work of the visit's path. One that parted from that behind it and is made again did
/// as much.
#[test]
fn what_the_visit_says_is_work_of_those_that_parted_from_it() {
    let store = renderer_page::asked_store();
    let markup = "<script>history.replaceState({ page: 1, of: { a: [1, 2, 3] } }, '', '/x');
        setTimeout(() => { if (unknown('h', '') === 'a') print('a'); else if (unknown('k', '') === 'b') print('b'); else print('c'); });
        onclick = () => { if (unknown('l', '') === 'd') print('d'); };</script><button>Go</button>";
    let mut explorer = Explorer::new(
        &store,
        markup,
        &Visit::of(&[("location.href", "https://a.test/")]),
    );
    let mut turns = 0;
    while !matches!(explorer.turn(1000), Waits::Nothing | Waits::Again(4..)) {
        turns += 1;
        if turns % 2 == 0 {
            explorer.limit(1);
            explorer.limit(1 << 33);
        }
        assert!(turns < 20_000, "it ends");
    }
    let ends = explorer.ended.iter().map(|end| end.printed.join(" "));
    let ends: std::collections::BTreeSet<_> = ends.collect();
    assert!(explorer.counts.again > 0);
    // One that is to click later is the visit's until then.
    let expected = ["a", "b", "c", "c d"];
    assert!(expected.iter().all(|of| ends.contains(*of)), "{ends:?}");
}

/// What a change moves begins to move on each path that asks, though one that asked before shares the styles.
#[test]
fn a_transition_begins_on_each_of_the_paths() {
    let store = renderer_page::asked_store();
    let markup = "<style>#d { opacity: 0; transition: opacity 1s } #d.on { opacity: 1 }</style><div id=d></div><script>
        const seen = () => Number(getComputedStyle(d).opacity);
        seen();
        d.className = 'on';
        new DOMMatrix('translate(1px)');
        if (unknown('h', '') === 'a') print('a', seen() < 1); else print('b', seen() < 1);</script>";
    let mut explorer = Explorer::new(&store, markup, &Visit::of(&[]));
    while !matches!(explorer.turn(1000), Waits::Nothing | Waits::Again(4..)) {}
    let ends = explorer.ended.iter().map(|end| end.printed.join(" "));
    let ends: std::collections::BTreeSet<_> = ends.collect();
    assert_eq!(ends.into_iter().collect::<Vec<_>>(), ["a true", "b true"]);
}

/// What the paths of a page printed and asked for, and how much of it was done again: with `is_short`, no world is left at each fourth turn, and more turns go by between two such the longer it takes.
fn comes_to(markup: &str, is_short: bool) -> (Vec<String>, u64) {
    let store = renderer_page::asked_store();
    let visit = Visit::of(&[("location.href", "https://a.test/")]);
    let mut explorer = Explorer::new(&store, markup, &visit);
    let mut turns = 0;
    loop {
        turns += 1;
        if is_short && turns % 4 == 0 && turns % (1 + turns / 16) == 0 {
            explorer.limit(1);
            explorer.limit(1 << 33);
        }
        let waits = explorer.turn(1000);
        let asks = explorer.asks();
        if asks.is_empty() && matches!(waits, Waits::Nothing | Waits::Again(4..)) {
            break;
        }
        for ask in asks {
            explorer.came(ask.number, Came::Unsent);
        }
        assert!(turns < 50_000, "it ends");
    }
    let records = explorer.records.iter().map(|of| {
        let texts = of.address.iter().map(|run| run.text.clone());
        texts.map(Option::unwrap_or_default).collect::<String>()
    });
    let ends = explorer.ended.iter().map(|end| end.printed.join(" "));
    let mut all: Vec<String> = records.chain(ends).collect();
    all.sort();
    all.dedup();
    (all, explorer.counts.again)
}

/// Functions that are there once something was clicked are called behind that click, though the world where they were found went meanwhile.
#[test]
fn what_a_click_brings_is_called_behind_the_click() {
    let make = |i| {
        format!(
            "window.f{i} = () => {{ let n; for (n = 0; n < 9000; n++); fetch('/{i}?' + is); }};"
        )
    };
    let made: String = (0..8).map(make).collect();
    let markup = format!(
        "<button>Go</button><script>let is = 'off'; onclick = () => {{ is = 'on'; window.held = new Uint8Array(2.4e7).fill(1); {made} }};</script>"
    );
    let [(free, _), (short, again)] = [false, true].map(|is_short| comes_to(&markup, is_short));
    assert!(again > 0);
    let has = |i| free.contains(&format!("https://a.test/{i}?on"));
    assert!((0..8).all(has), "{free:?}");
    assert_eq!(short, free);
}

/// What somebody does to a page behind the work of a worker they do behind that work again.
#[test]
fn an_act_behind_a_worker_comes_behind_it_again() {
    let worker = "onmessage = () => { let n; for (n = 0; n < 200; n++); };";
    let markup = format!(
        "<button>Go</button><script>new Worker('data:text/javascript,' + encodeURIComponent(`{worker}`)).postMessage(1);
            onclick = () => {{ if (unknown('h', '') === 'a') print('a'); else print('b'); }};</script>"
    );
    let [(free, _), (short, again)] = [false, true].map(|is_short| comes_to(&markup, is_short));
    assert!(again > 0);
    assert!(
        ["a", "b"].iter().all(|of| free.contains(&(*of).to_owned())),
        "{free:?}"
    );
    assert_eq!(short, free);
}

/// The browser's answer to what the page asked it before somebody did something is the visit's on each path that has the act, also where the page is made
/// again with that due from its start.
#[test]
fn a_lock_that_was_asked_for_before_an_act_comes_as_it_did() {
    let store = renderer_page::asked_store();
    let markup = "<button id=b>go</button><script>var got = 0;
        b.onclick = () => { for (let n = 0; n < 9000; n++); print(unknown('h', '') === 'a' ? 'a' : 'b', got); };
        navigator.locks.request('of the page', () => { got = 1; for (let n = 0; n < 9000; n++); });</script>";
    let run = |is_short: bool| {
        let sources = [("location.href", "https://a.test/")];
        let mut explorer = Explorer::new(&store, markup, &Visit::of(&sources));
        let mut turns = 0;
        loop {
            turns += 1;
            if is_short && turns % 2 == 0 {
                explorer.limit(1);
                explorer.limit(1 << 33);
            }
            let waits = explorer.turn(1000);
            for ask in explorer.asks() {
                let (answer, took) = (Answer::Failed, 100.0);
                explorer.came(ask.number, Came::Answer { answer, took });
            }
            if turns > 400 || matches!(waits, Waits::Nothing | Waits::Again(4..)) {
                break;
            }
        }
        let ends = explorer.ended.iter().map(|end| end.printed.join(" "));
        let mut ends: Vec<_> = ends.collect();
        ends.sort();
        ends.dedup();
        (ends, explorer.counts.again)
    };
    let (free, _) = run(false);
    let (short, again) = run(true);
    println!("{free:?}, {again} units again");
    assert!(again > 0);
    assert_eq!(short, free);
}
