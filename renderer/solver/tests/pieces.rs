//! A document whose text comes in pieces: each path reads each piece at the moment it came, and goes on with its timers, its requests and
//! its scripts in between.

use renderer_solver::{Answer, Ask, Came, Explorer, Reply, Sizes, TextPiece, Visit, Waits};

const ADDRESS: &str = "https://a.test/p/";

fn came(ask: &Ask) -> Came {
    let answer = Answer::Reply(Reply {
        url: ask.sent.address.clone(),
        status: 200,
        headers: vec![("content-type".to_owned(), "text/javascript".to_owned())],
        body: b"print('script')"[..].into(),
        ..Reply::default()
    });
    Came::Answer { answer, took: 30.0 }
}

/// What each path printed. `late`: a piece is told only once the page has nothing more to do without it.
fn run(pieces: &[(&str, f64)], late: bool, ceiling: usize) -> Vec<Vec<String>> {
    let store = renderer_page::asked_store();
    let sources = [("location.href", ADDRESS), ("window.name", "")];
    let visit = Visit::of(&sources);
    let mut explorer = Explorer::in_pieces(ceiling, &store, &visit);
    explorer.calls_uncalled = false;
    let mut pieces = pieces.iter();
    let mut has_ended = false;
    for turn in 0.. {
        assert!(turn < 100_000, "it does not end");
        let waits = explorer.turn(1000);
        for ask in explorer.asks() {
            assert_ne!(ask.number, 0, "nobody is asked for the document");
            explorer.came(ask.number, came(&ask));
        }
        if waits == Waits::New && late {
            continue;
        }
        match pieces.next() {
            Some((piece, at)) => explorer.reads(TextPiece::Text(piece), *at),
            None if !has_ended => {
                explorer.reads(TextPiece::End(Sizes::default()), 100.0);
                has_ended = true;
            }
            None if matches!(waits, Waits::Nothing | Waits::Again(4..)) => break,
            None => {}
        }
    }
    assert_eq!(explorer.threw, []);
    let printed = explorer.ended.iter().map(|end| end.printed.clone());
    let mut printed: Vec<_> = printed.collect();
    printed.sort();
    printed
}

fn check(pieces: &[(&str, f64)], printed: &[&[&str]]) {
    for late in [false, true] {
        assert_eq!(run(pieces, late, 1 << 33), printed, "{late}");
    }
}

#[test]
fn a_piece_has_its_moment_among_the_page_s_own() {
    let pieces = [
        (
            "<!doctype html><script>const at = () => Math.round(performance.now());
             setTimeout(() => print('timer', at(), document.readyState), 20);
             onload = () => print('loaded', at());
             print('first', document.querySelectorAll('p').length)</script><p>a<p>b",
            10.0,
        ),
        ("c<script>print('sec", 40.0),
        (
            "ond', at(), document.querySelector('p + p').firstChild.data)</script>",
            50.0,
        ),
        (
            "<script src=a></script><script>print('last', at())</script>",
            60.0,
        ),
    ];
    check(
        &pieces,
        &[&[
            "first 0",
            "timer 30 loading",
            "second 50 bc",
            "script",
            "last 90",
            "loaded 100",
        ]],
    );
}

/// The paths part in the first piece and read the rest each, also where their worlds had to go and are made again.
#[test]
fn each_path_reads_each_piece() {
    let pieces = [
        (
            "<!doctype html><script>var kept = []; for (var i = 0; i < 30000; i++) kept.push({ i });
             var is = name === 'a' ? 'its name' : 'another';</script>",
            10.0,
        ),
        (
            "<script>if (name.includes('b')) is += ' with b'; for (var i = 0; i < 30000; i++) kept.push({ i });</script>",
            20.0,
        ),
        ("<script>print(is, kept.length)</script>", 30.0),
    ];
    let expected = [
        ["another 60000"],
        ["another with b 60000"],
        ["its name 60000"],
    ];
    for (late, ceiling) in [(false, 1 << 33), (true, 1 << 33), (true, 1 << 27)] {
        let printed = run(&pieces, late, ceiling);
        assert_eq!(printed, expected, "{late}, {ceiling}");
    }
}

/// What a script opens is its own from there on.
#[test]
fn what_comes_behind_an_open_is_nobody_s() {
    let pieces = [
        (
            "<!doctype html><p>a<script>setTimeout(() => { document.open(); document.write('<p>new</p>'); document.close();
             setTimeout(() => print(document.body.innerHTML), 60); }, 5)</script>",
            10.0,
        ),
        ("<p>rest", 40.0),
    ];
    check(&pieces, &[&["<p>new</p>"]]);
}
