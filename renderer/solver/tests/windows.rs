//! The frames and the windows that only a path of a page makes show documents of its origin, which run in the path's own world.

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

use renderer_solver::{Answer, Came, Explorer, Reply, Visit, Waits};

const ADDRESS: &str = "https://a.test/p/";

/// What a page asks for behind its button, with its frames and windows, sorted, each once, with the method: each document of these has the markup that `served` has for
/// its address. `forgets`: what waits lets its worlds go.
fn asked(script: &str, served: &[(&str, &str)], forgets: bool) -> Vec<String> {
    let store = renderer_page::asked_store();
    let markup = format!("<!doctype html><body><button id=b>b</button><script>{script}</script>");
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&visit));
    explorer.measures_with(Box::new(ahem::Ahem::read()));
    explorer.forgets = forgets;
    explorer.calls_uncalled = false;
    let mut all = Vec::new();
    for turn in 0.. {
        assert!(turn < 100_000, "it does not end");
        let waits = explorer.turn(1000);
        let asks = explorer.asks();
        let is_over = matches!(waits, Waits::Nothing | Waits::Again(4..) | Waits::Acts(2..));
        if is_over && asks.is_empty() {
            break;
        }
        for ask in asks {
            let address = ask.sent.address.replace("https://a.test", "");
            let found = served.iter().find(|of| of.0 == address);
            if !address.starts_with('/') {
                let answer = Answer::Elsewhere;
                explorer.came(ask.number, Came::Answer { answer, took: 5.0 });
                all.push(address);
                continue;
            }
            let answer = Answer::Reply(Reply {
                url: ask.sent.address.clone(),
                status: 200,
                headers: vec![("content-type".to_owned(), "text/html".to_owned())],
                body: found.map_or("", |of| of.1).as_bytes().into(),
                ..Reply::default()
            });
            let came = match &ask.sent.method[..] {
                "GET" => Came::Answer { answer, took: 5.0 },
                _ => Came::Unsent,
            };
            all.push(format!("{} {address}", ask.sent.method));
            explorer.came(ask.number, came);
        }
    }
    assert_eq!(explorer.threw, []);
    assert!(explorer.ended.iter().all(|end| end.gap.is_none()));
    all.sort();
    all.dedup();
    all
}

fn check(script: &str, served: &[(&str, &str)], expected: &[&str]) {
    for forgets in [false, true] {
        assert_eq!(asked(script, served, forgets), expected, "{forgets}");
    }
}

/// A sign-in as many pages have it: the window tells its opener a token, and closes itself.
#[test]
fn a_window_that_a_click_opens_answers_its_opener() {
    let script = "let w; b.onclick = () => { w = open('/sign-in', 'sign', 'width=300'); };
        onmessage = e => { if (w && e.source === w) fetch('/orders/' + e.data); };
        const wait = () => { if (w && w.closed) fetch('/closed'); else if (w) setTimeout(wait, 50); };
        b.addEventListener('click', () => setTimeout(wait, 50));";
    let served = [(
        "/sign-in",
        "<!doctype html><script>opener.postMessage('t7' + name, location.origin); close();</script>",
    )];
    check(
        script,
        &served,
        &["GET /closed", "GET /orders/t7sign", "GET /sign-in"],
    );
}

/// The two share what they have, and the window goes on to another document of the origin. Behind a second click the first window has the opener look into the
/// second one, which has no title yet.
#[test]
fn a_window_goes_on_and_its_opener_sees_into_it() {
    let script = "b.onclick = () => { const w = open('/first'); w.given = 'g'; window.shows = of => fetch('/has/' + of + w.document.title); };";
    let served = [
        (
            "/first",
            "<!doctype html><script>location.href = '/second';</script>",
        ),
        (
            "/second",
            "<!doctype html><title>two</title><script>opener.shows(typeof given);</script>",
        ),
    ];
    check(
        script,
        &served,
        &[
            "GET /first",
            "GET /has/undefined",
            "GET /has/undefinedtwo",
            "GET /second",
        ],
    );
}

#[test]
fn a_frame_that_a_click_makes_sends_its_form() {
    let script = "b.onclick = () => { const f = document.createElement('iframe'); f.src = '/screen'; document.body.append(f); };";
    let served = [(
        "/screen",
        "<!doctype html><form action=/save method=post><input name=a value=1></form><script>fetch('/api/' + parent.b.id); document.forms[0].submit();</script>",
    )];
    check(
        script,
        &served,
        &["GET /api/b", "GET /screen", "POST /save"],
    );
}

/// The document is there and none of its scripts runs, and no script is in one that is another renderer's.
#[test]
fn a_sandbox_holds_on_a_path() {
    let script = "b.onclick = () => { const f = document.createElement('iframe'); f.sandbox = 'allow-same-origin'; f.src = '/screen';
        f.onload = () => fetch('/title/' + f.contentDocument.title); document.body.append(f); };";
    let served = [(
        "/screen",
        "<!doctype html><title>t</title><script>fetch('/api')</script>",
    )];
    check(script, &served, &["GET /screen", "GET /title/t"]);
}

/// One that a link opens without an opener goes on all the same, and neither of the two finds the other.
#[test]
fn a_window_without_an_opener_goes_on_apart() {
    let script = "const a = document.createElement('a'); a.href = '/next'; a.target = '_blank'; a.id = 'a'; document.body.append(a);
        a.onclick = () => {}; b.onclick = () => { fetch('/none/' + open('/other', 'named', 'noopener')); };";
    let served = [
        (
            "/next",
            "<!doctype html><script>fetch('/opener/' + opener);</script>",
        ),
        (
            "/other",
            "<!doctype html><script>fetch('/name/' + name + opener);</script>",
        ),
    ];
    check(
        script,
        &served,
        &[
            "GET /name/null",
            "GET /next",
            "GET /none/null",
            "GET /opener/null",
            "GET /other",
        ],
    );
}

/// The person clicks and fills what stands in a frame of the page's origin, and in a window that it opened.
#[test]
fn a_person_does_something_in_a_frame_and_in_a_window() {
    let script = "b.onclick = () => { const f = document.createElement('iframe'); f.src = '/screen'; document.body.append(f); open('/form'); };";
    let served = [
        (
            "/screen",
            "<!doctype html><button id=c>c</button><script>c.onclick = () => fetch('/clicked');</script>",
        ),
        (
            "/form",
            "<!doctype html><form><input name=plan required><button>Go</button></form><script>document.forms[0].onsubmit = e => { e.preventDefault(); if (e.target.plan.value) fetch('/filled'); };</script>",
        ),
    ];
    check(
        script,
        &served,
        &["GET /clicked", "GET /filled", "GET /form", "GET /screen"],
    );
}

/// One of another origin is another renderer's: it is no longer the opener's to look into, and stays open until that closes it, which a second click sees.
#[test]
fn a_window_of_another_origin_is_far() {
    let script = "const link = (id, rel) => { const a = document.createElement('a'); a.href = 'https://b.test/' + id; a.target = '_blank'; a.id = id; a.rel = rel; document.body.append(a); a.textContent = 'go'; a.onclick = () => {}; };
        link('one', ''); link('two', 'opener'); link('three', 'noopener noreferrer');
        b.onclick = () => { const w = open('https://b.test/four', 'w'); setTimeout(() => { let of; try { of = w.document; } catch (e) { of = e.name; } fetch('/seen/' + of + w.closed + w.length); w.postMessage('hello', '*'); w.close(); }, 100); };";
    check(
        script,
        &[],
        &[
            "GET /seen/SecurityErrorfalse0",
            "GET /seen/SecurityErrortrue0",
            "https://b.test/four",
            "https://b.test/one",
            "https://b.test/three",
            "https://b.test/two",
        ],
    );
}

/// What the person does has its turn before the next script of a document that is still read, so it is done once they do something else.
#[test]
fn a_person_does_something_while_a_frame_is_read() {
    let script = "document.body.insertAdjacentHTML('beforeend', '<form><input name=q></form><iframe src=/long></iframe>');
        document.forms[0].onsubmit = e => { e.preventDefault(); fetch('/sent'); }; b.onclick = () => fetch('/clicked');";
    let long = "<script>for (let i = 0; i < 500; i++);</script>".repeat(40);
    let long = format!("<!doctype html>{long}");
    check(
        script,
        &[("/long", &long)],
        &["GET /clicked", "GET /long", "GET /sent"],
    );
}
