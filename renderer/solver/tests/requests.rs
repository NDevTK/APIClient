//! What the paths of a page ask for, and when the answers come: a page is driven with a server that is a function, whose answers
//! take a time that it says, and what each path printed is compared.

use renderer_solver::record::Record;
use renderer_solver::{
    Answer, Ask, Came, Comes, Destination, Did, Ends, Explorer, Happened, Heard, Left, Reply,
    Visit, Waits, Wants,
};

const ADDRESS: &str = "https://a.test/p/";

/// What a test's server says to a request.
type Server = fn(&Ask) -> Came;

fn reply(status: u16, body: &str, took: f64) -> Came {
    let answer = Answer::Reply(Reply {
        status,
        body: body.as_bytes().into(),
        ..Reply::default()
    });
    Came::Answer { answer, took }
}

/// Only what a visit asks leaves. The answer is the file's name, behind the milliseconds that this ends in.
fn echo(ask: &Ask) -> Came {
    if ask.marks.forced || ask.marks.pinned {
        return Came::Unsent;
    }
    let path = ask.sent.address.trim_start_matches(ADDRESS);
    let took = path.split('.').next_back().and_then(|t| t.parse().ok());
    reply(200, path, took.unwrap_or(5.0))
}

struct Run {
    /// Of each path that ended, or rests for good, in the order of their texts.
    printed: Vec<Vec<String>>,
    asked: Vec<String>,
    lost: usize,
    turns: u32,
}

/// `late`: requests are answered the last first, and only once nothing else is to be done.
fn run(source: &str, server: Server, late: bool, ceiling: usize) -> Run {
    let store = renderer_page::asked_store();
    let markup = format!("<!doctype html><script>{source}</script>");
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::within(ceiling, &store, &markup, &Visit::of(&visit));
    explorer.calls_uncalled = false;
    let (mut open, mut asked) = (Vec::new(), Vec::new());
    let mut turns = 0;
    loop {
        turns += 1;
        assert!(turns < 100_000, "it does not end: {source}");
        let waits = explorer.turn(5000);
        for ask in explorer.asks() {
            asked.push(ask.sent.address.trim_start_matches(ADDRESS).to_owned());
            open.push(ask);
        }
        if waits == Waits::New && late {
            continue;
        }
        while let Some(ask) = open.pop() {
            explorer.came(ask.number, server(&ask));
            if late {
                break;
            }
        }
        if open.is_empty() && matches!(waits, Waits::Nothing | Waits::Again(4..)) {
            break;
        }
    }
    let ended = explorer.ended.iter();
    // What was read of a reply prints as an unknown with its text.
    let text = |line: &String| match line.strip_prefix("unknown(reply ") {
        Some(rest) => rest.split_once(") ").expect("its text").1.to_owned(),
        None => line.clone(),
    };
    let printed = ended.map(|end| end.printed.iter().map(text).collect::<Vec<_>>());
    let mut printed: Vec<_> = printed.collect();
    assert_eq!(explorer.threw, []);
    let gaps: Vec<_> = explorer.ended.iter().filter_map(|end| end.gap).collect();
    assert_eq!(gaps, [""; 0]);
    printed.sort();
    asked.sort();
    Run {
        printed,
        asked,
        lost: explorer.ended.iter().filter(|end| end.waits).count(),
        turns,
    }
}

/// The same whatever comes first.
fn check(source: &str, server: Server, printed: &[&[&str]], asked: &[&str]) -> usize {
    let mut lost = 0;
    for late in [false, true] {
        let run = run(source, server, late, 1 << 33);
        assert_eq!(run.printed, printed, "{late}: {source}");
        assert_eq!(run.asked, asked, "{late}: {source}");
        lost = run.lost;
    }
    lost
}

#[test]
fn an_answer_comes_when_it_took_its_time() {
    let source = "function get(a) { fetch(a).then(r => r.text()).then(print); }
        get('b.30'); get('a.10'); setTimeout(print, 20, 'timer'); setTimeout(print, 40, 'last');";
    let printed: &[&[&str]] = &[&["a.10", "timer", "b.30", "last"]];
    check(source, echo, printed, &["a.10", "b.30"]);
}

/// The path of the visit asks, and the other, which may not, has its answers.
#[test]
fn an_answer_is_every_path_s_that_asked_the_same() {
    let source = "if (name === 'a') print('true'); else print('false');
        fetch('one').then(r => { print(r.status); return fetch('one'); }).then(r => print(r.ok));";
    let run = run(source, echo, false, 1 << 33);
    for first in ["false", "true"] {
        let printed = vec![first.to_owned(), "200".to_owned(), "true".to_owned()];
        assert!(run.printed.contains(&printed), "{:?}", run.printed);
    }
}

/// It does so without a reply, and another goes on with one that is made up.
#[test]
fn a_path_whose_request_does_not_leave_goes_on_with_its_timers() {
    let source = "if (name === 'a') { fetch('admin').then(r => print('made up')); setTimeout(print, 9, 'timer'); }";
    let printed: &[&[&str]] = &[&[], &["made up", "timer"], &["timer"]];
    let lost = check(source, echo, printed, &["admin"]);
    assert_eq!(lost, 1);
}

#[test]
fn a_failure_is_an_answer() {
    let fails = |_: &Ask| Came::Answer {
        answer: Answer::Failed,
        took: 1.0,
    };
    let source =
        "fetch('x').catch(e => print(e.name)); fetch('about:x').catch(e => print('none'));";
    check(source, fails, &[&["none"], &["none", "TypeError"]], &["x"]);
}

/// Paths that hold more than there is memory for run again to where they stood, and have each answer at the moment they had it.
#[test]
fn worlds_that_are_made_again_have_their_answers() {
    let source = "var s = '', kept = [];
        function fill() { for (var i = 0; i < 30000; i++) kept.push({ i: i, s: s }); }
        function step(i) {
            if (name.includes('f' + i)) s += i;
            fill();
            fetch('a' + i + '.' + (30 - 9 * i)).then(r => r.text()).then(t => { s += t; if (i < 2) step(i + 1); });
            fetch('b' + i + '.12').then(r => r.text()).then(t => { s += t; });
            setTimeout(() => { s += 't' + i; fill(); }, 11);
        }
        step(0); setTimeout(() => print(s, kept.length), 500);";
    let all = |ask: &Ask| {
        let marks = Default::default();
        echo(&Ask {
            marks,
            ..ask.clone()
        })
    };
    let (free, short) = (
        run(source, all, false, 1 << 33),
        run(source, all, true, 1 << 27),
    );
    assert!(free.printed.len() >= 8, "{:?}", free.printed);
    assert_eq!(free.printed, short.printed);
    println!("{} turns, and {} with less memory", free.turns, short.turns);
    assert!(short.turns > free.turns, "no path ran again");
}

/// Each name as its first header was written.
#[test]
fn header_names_are_sent_as_they_were_written() {
    let source = "var a = new Request('a', { method: 'POST', body: 'b', headers: { 'X-One': '1' } });
        a.headers.append('x-ONE', '2'); a.headers.set('x-Two', '3'); fetch(a); fetch('b', { headers: { ACCEPT: 'c' } });";
    let says = |ask: &Ask| {
        let headers: Vec<String> = ask.sent.headers.iter().map(|of| of.0.clone()).collect();
        let expected: &[&str] = match ask.sent.body {
            Some(_) => &["X-One", "Content-Type", "X-One", "x-Two"],
            None => &["ACCEPT"],
        };
        assert_eq!(headers, expected);
        echo(ask)
    };
    check(source, says, &[&[]], &["a", "b"]);
}

/// What a page does on the visit's own path is said once, and nothing of what it does on the others.
#[test]
fn the_visit_alone_says_what_it_does() {
    let store = renderer_page::asked_store();
    let markup = "<title>t</title><script>if (name === 'admin') { localStorage.admin = 1; document.cookie = 'admin=1'; location = 'admin'; }
        for (var i = 0; i < 300; i++) { localStorage.i = i; } if (name.length > 3) { localStorage.long = 1; } location = 'next';</script>";
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::new(&store, markup, &Visit::of(&visit));
    explorer.calls_uncalled = false;
    let mut turns = 0;
    while !matches!(explorer.turn(1000), Waits::Nothing | Waits::Again(4..)) {
        turns += 1;
        assert!(turns < 10_000, "it ends");
    }
    let stored =
        |of: &&Happened| matches!(of, Happened::Stored { key: Some(key), .. } if key == "i");
    let (mut happened, mut left) = (Vec::new(), Vec::new());
    for (_, did) in &explorer.did {
        match did {
            Did::Here(of) => happened.push(&of.what),
            Did::Left(Left::To { sent, .. }) => {
                left.push(sent.address.trim_start_matches(ADDRESS));
            }
            Did::Left(left) => panic!("{left:?}"),
            Did::Says { .. } | Did::Took { .. } => panic!("it asks for nothing"),
        }
    }
    let others = happened.iter().copied().filter(|of| !stored(of));
    let others: Vec<&Happened> = others.collect();
    let title = Happened::Title("t".to_owned());
    let icon = Happened::Icon("https://a.test/favicon.ico".to_owned());
    assert_eq!(
        others,
        [&title, &icon, &Happened::ContentLoaded, &Happened::Loaded]
    );
    assert_eq!(happened.iter().copied().filter(stored).count(), 300);
    assert_eq!(left, ["next"]);
    // The others are records, which say how their paths came to be.
    assert_eq!(explorer.records.len(), 2);
}

/// A proof that no text leads somewhere is asked of the page itself, from a read before its load. What the page does there is no visit's.
#[test]
fn what_a_proof_runs_is_not_the_visit() {
    let store = renderer_page::asked_store();
    let markup = "<script>var h = location.hash, n = 0; onload = () => setTimeout(() => {
        if (h.length > 5) { if (h === '#a') { n = 1; } } var t = setInterval(() => { if (++n > 300) clearInterval(t); }, 1); }, 1);</script>";
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::new(&store, markup, &Visit::of(&visit));
    explorer.calls_uncalled = false;
    while !matches!(explorer.turn(1000), Waits::Nothing | Waits::Again(4..)) {}
    assert!(explorer.counts.proven > 0, "{:?}", explorer.counts);
    let is_load =
        |(_, did): &&(f64, Did)| matches!(did, Did::Here(of) if of.what == Happened::Loaded);
    assert_eq!(explorer.did.iter().filter(is_load).count(), 1);
}

/// HTML §8.1.7.3: a request without an answer holds neither a timer nor what somebody does. The page's clock goes no further than the time
/// that has gone by, so the answer comes where it would have come.
#[test]
fn a_request_without_an_answer_holds_nothing() {
    let store = renderer_page::asked_store();
    let markup = "<!doctype html><button onclick=\"print('click')\">b</button><script>
        fetch('long').then(() => print('answer'));
        for (const at of [20, 400, 900]) setTimeout(print, at, at);</script>";
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::within(1 << 30, &store, markup, &Visit::of(&visit));
    explorer.calls_uncalled = false;
    let rests = |explorer: &mut Explorer<'_>| loop {
        match explorer.turn(5000) {
            Waits::New => {}
            waits => break waits,
        }
    };
    let Waits::Time(at) = rests(&mut explorer) else {
        panic!("a timer is due");
    };
    assert_eq!(at.floor(), 20.0);
    assert_eq!(
        explorer.arms()[1],
        [1, 1],
        "the button was clicked meanwhile"
    );
    let ask = explorer.asks().pop().expect("the page asked");
    explorer.clock(500.0);
    let Waits::Time(at) = rests(&mut explorer) else {
        panic!("the last timer is due");
    };
    assert_eq!(at.floor(), 900.0);
    explorer.came(ask.number, reply(200, "", 600.0));
    explorer.clock(1000.0);
    while !matches!(rests(&mut explorer), Waits::Nothing | Waits::Again(_)) {}
    let printed = explorer.ended.iter().filter(|end| end.is_visits);
    let printed: Vec<_> = printed.map(|end| end.printed.join(" ")).collect();
    assert_eq!(printed, ["20 400 answer 900"]);
}

/// What came over the visit's socket comes on every path that opens the same, and one that is open holds no path up. A path that
/// opens another has none, and what it would have sent is not known.
#[test]
fn a_socket_of_the_visit_is_every_path_s() {
    let store = renderer_page::asked_store();
    let markup = "<!doctype html><script>
        const s = new WebSocket('/live');
        s.onopen = () => { print('open'); s.send(JSON.stringify({ join: name })); };
        s.onmessage = e => { print(e.origin, e.data === 'go'); if (e.data === 'go') s.close(3000, 'over'); };
        s.onclose = e => print('close', e.code);
        setTimeout(print, 15, 'timer');
        if (name === 'a') new WebSocket('/other').onopen = () => print('never');</script>";
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::within(1 << 30, &store, markup, &Visit::of(&visit));
    explorer.calls_uncalled = false;
    let mut asked = Vec::new();
    let mut turns = 0;
    loop {
        turns += 1;
        assert!(turns < 10_000, "it ends");
        let waits = explorer.turn(5000);
        for ask in explorer.asks() {
            assert_eq!(ask.sent.destination, Destination::Socket);
            asked.push(ask.sent.address.clone());
            if ask.marks.forced || ask.marks.pinned {
                explorer.came(ask.number, Came::Unsent);
                continue;
            }
            let open = Heard::Open {
                protocol: String::new(),
                extensions: String::new(),
            };
            explorer.heard(ask.number, Comes::Socket(open), 10.0);
            let text = Heard::Text("hi".to_owned());
            explorer.heard(ask.number, Comes::Socket(text), 20.0);
        }
        // More may come over the visit's socket.
        if waits == Waits::Answers {
            break;
        }
    }
    asked.sort();
    asked.dedup();
    assert_eq!(asked, ["wss://a.test/live", "wss://a.test/other"]);
    let ended = explorer.ended.iter();
    let mut printed: Vec<_> = ended
        .map(|end| end.printed.join(" ").replace("unknown() ", ""))
        .collect();
    printed.sort();
    printed.dedup();
    let whole = "open timer wss://a.test";
    let (silent, closed) = (format!("{whole} false"), format!("{whole} true close 3000"));
    assert_eq!(printed, [silent, closed]);
    // Its message is a record, whose body says which units are the source's.
    let is_send = |record: &&Record| {
        record.example_of.is_none() && record.method[0].text.as_deref() == Some("SEND")
    };
    let sends: Vec<&Record> = explorer.records.iter().filter(is_send).collect();
    let [send] = sends[..] else {
        panic!("{sends:?}");
    };
    let live = explorer
        .records
        .iter()
        .find(|record| record.asked == send.asked);
    assert_eq!(live.expect("the opening").address, send.address);
    let runs = send.runs().into_iter();
    let runs = runs.map(|run| (run.text.as_deref(), run.from.len()));
    let runs: Vec<_> = runs.skip(send.method.len() + send.address.len()).collect();
    assert_eq!(runs, [(Some("join"), 0), (Some(""), 1)]);
}

/// The pieces of the visit's event stream come at their moments on every path that opens it, and the text of an event leads where the page
/// looks into it. One that a path closes is waited for no more.
#[test]
fn an_event_stream_of_the_visit_is_every_path_s() {
    let store = renderer_page::asked_store();
    let markup = "<!doctype html><script>
        const s = new EventSource('/events');
        s.onopen = () => print('open');
        s.onmessage = e => { print(e.origin, e.data === 'go'); if (e.data === 'go') { s.close(); print('closed'); } };
        s.onerror = () => { s.close(); print('ended'); };
        setTimeout(print, 25, 'timer');
        setTimeout(() => { const s = new EventSource('/left'); setTimeout(() => { s.close(); print('left'); }, 5); }, 30);</script>";
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::within(1 << 30, &store, markup, &Visit::of(&visit));
    explorer.calls_uncalled = false;
    let mut turns = 0;
    loop {
        turns += 1;
        assert!(turns < 10_000, "it ends");
        let waits = explorer.turn(5000);
        for ask in explorer.asks() {
            assert_eq!(ask.sent.destination, Destination::Events);
            if ask.sent.address.ends_with("/left") {
                // The visit gave it up as well.
                explorer.came(ask.number, Came::Unsent);
                continue;
            }
            let head = Reply {
                url: ask.sent.address.clone(),
                status: 200,
                headers: vec![("content-type".to_owned(), "text/event-stream".to_owned())],
                ..Reply::default()
            };
            explorer.heard(ask.number, Comes::Head(head), 10.0);
            for (piece, took) in [("data: h", 15.0), ("i\n\n", 20.0)] {
                explorer.heard(ask.number, Comes::Bytes(piece.into()), took);
            }
            explorer.heard(ask.number, Comes::Ends(Ends::Whole), 50.0);
        }
        if matches!(waits, Waits::Nothing | Waits::Again(_)) {
            break;
        }
    }
    let ended = explorer.ended.iter();
    let mut printed: Vec<_> = ended
        .map(|end| end.printed.join(" ").replace("unknown() ", ""))
        .collect();
    printed.sort();
    printed.dedup();
    assert_eq!(
        printed,
        [
            "open https://a.test false timer left ended",
            "open https://a.test true closed timer left"
        ]
    );
}

/// A reply that comes holds the clock of the paths that have its head as one that has no answer does, no longer than it takes, and what
/// they read of it whole is a source.
#[test]
fn a_reply_in_pieces_holds_the_clock_until_it_came() {
    let store = renderer_page::asked_store();
    let markup = "<!doctype html><script>
        setTimeout(print, 25, 'timer');
        setTimeout(print, 300, 'late');
        fetch('/a').then(async r => { print('head'); print(await r.text() === 'go' ? 'go' : 'other'); });
        const x = new XMLHttpRequest();
        x.onprogress = () => print(x.responseText);
        x.open('GET', '/b');
        x.send();</script>";
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::within(1 << 30, &store, markup, &Visit::of(&visit));
    explorer.calls_uncalled = false;
    let rests = |explorer: &mut Explorer<'_>| {
        for _ in 0..10_000 {
            match explorer.turn(5000) {
                Waits::New => {}
                waits => return waits,
            }
        }
        panic!("it rests");
    };
    rests(&mut explorer);
    let asks = explorer.asks();
    assert_eq!(asks.len(), 2);
    let head = |ask: &Ask| Reply {
        url: ask.sent.address.clone(),
        status: 200,
        ..Reply::default()
    };
    for (ask, wants) in asks.iter().zip([Wants::Pieces, Wants::Sniffed]) {
        assert_eq!(ask.sent.wants, wants);
        explorer.heard(ask.number, Comes::Head(head(ask)), 10.0);
    }
    explorer.clock(12.0);
    let Waits::Time(at) = rests(&mut explorer) else {
        panic!("the next piece may come before the timer");
    };
    assert_eq!(at.round(), 25.0);
    explorer.heard(asks[1].number, Comes::Bytes(b"abc".to_vec()), 15.0);
    explorer.heard(asks[1].number, Comes::Ends(Ends::Whole), 15.0);
    explorer.heard(asks[0].number, Comes::Bytes(b"h".to_vec()), 20.0);
    explorer.clock(100.0);
    let Waits::Time(at) = rests(&mut explorer) else {
        panic!("the rest of the body may come before the last timer");
    };
    assert_eq!(at.round(), 300.0);
    explorer.heard(asks[0].number, Comes::Bytes(b"i".to_vec()), 110.0);
    explorer.heard(asks[0].number, Comes::Ends(Ends::Whole), 120.0);
    while !matches!(rests(&mut explorer), Waits::Nothing | Waits::Again(_)) {}
    let mut printed: Vec<_> = explorer
        .ended
        .iter()
        .map(|end| end.printed.join(" ").replace("unknown() ", ""))
        .collect();
    printed.sort();
    printed.dedup();
    assert_eq!(
        printed,
        ["head abc timer go late", "head abc timer other late"]
    );
}

/// Both answers of a person are paths, and what they write is what the page seeks of it.
#[test]
fn what_a_person_would_say_to_a_dialog_is_sought() {
    let source = "const is = confirm('sure?'); const text = prompt('name', 'n');
        print(is, text === null ? 'none' : text === 'admin' ? 'admin' : 'other');";
    let run = run(source, echo, false, 1 << 30);
    let printed: Vec<&str> = run.printed.iter().flatten().map(|of| &of[..]).collect();
    let expected = [
        "false admin",
        "false none",
        "false other",
        "true admin",
        "true none",
        "true other",
    ];
    assert_eq!(printed, expected);
}

/// What a person would let a script read is a text that nobody has: whether they let it is two paths, and the text is what the page seeks of it.
#[test]
fn what_is_on_a_clipboard_is_sought() {
    let source = "navigator.clipboard.readText().then(
            (text) => { print(text === 'admin' ? 'admin' : 'other'); },
            (why) => print(why.name),
        );";
    let run = run(source, echo, false, 1 << 30);
    let mut printed: Vec<&str> = run.printed.iter().flatten().map(|of| &of[..]).collect();
    printed.sort();
    printed.dedup();
    assert_eq!(printed, ["NotAllowedError", "admin", "other"]);
}

/// What a server says in a header is read again and again, one by one and with the others, copied and sent on, by whoever has the reply.
#[test]
fn a_header_is_read_twice() {
    fn server(ask: &Ask) -> Came {
        let headers = [
            ("X-A", "v1"),
            ("X-B", "b"),
            ("X-B", "c"),
            ("Content-Type", "text/plain"),
        ];
        let headers = headers.map(|(name, value)| (name.to_owned(), value.to_owned()));
        let answer = Answer::Reply(Reply {
            url: ask.sent.address.clone(),
            status: 200,
            headers: headers.to_vec(),
            body: b"x"[..].into(),
            ..Reply::default()
        });
        Came::Answer { answer, took: 5.0 }
    }
    let reads = [
        "h.get('x-a'); h.get('x-a')",
        "if (h.get('x-a') === 'v2') print('other'); h.get('X-A')",
        "h.get('x-b'); h.get('x-b')",
        "h.get('x-a'); h.has('x-a')",
        "h.get('x-a'); h.get('x-b'); [...h]",
        "h.get('x-b'); h.forEach((v, k) => k + v)",
        "h.get('x-a'); [...h.entries(), ...h.keys(), ...h.values()]",
        "h.get('x-a'); h.getSetCookie()",
        "h.get('x-a'); const own = new Headers(h); own.append('x-a', h.get('x-a')); own.set('x-c', h.get('x-a')); own.get('x-a'); own.delete('x-b')",
        "h.get('x-a'); r.clone().headers.get('x-a')",
        "h.get('x-a'); new Response('b', { headers: h }).headers.get('x-a')",
        "h.get('x-a'); fetch('b', { headers: h })",
        "fetch('b', { headers: { 'x-a': h.get('x-a'), 'x-b': h.get('x-a') } })",
        "x.getResponseHeader('x-a'); x.getResponseHeader('x-a')",
        "if (x.getResponseHeader('x-a') === 'v2') print('other'); x.getAllResponseHeaders()",
        "h.get('x-a'); structuredClone([...h]); caches.open('c').then(c => c.put('/c', r.clone()))",
    ];
    for read in reads {
        let source = format!(
            "const x = new XMLHttpRequest(); x.open('GET', 'x'); x.send(); x.onload = () => fetch('a').then(r => {{ const h = r.headers; {read}; print('end'); }});"
        );
        let ran = run(&source, server, false, 1 << 33);
        let has_ended = |path: &Vec<String>| path.last().is_some_and(|of| of == "end");
        assert!(
            !ran.printed.is_empty() && ran.printed.iter().all(has_ended),
            "{read}: {:?}",
            ran.printed
        );
    }
}
