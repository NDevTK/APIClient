//! What the visit heard of other renderers comes to the paths that nobody forced, as it came to the visit.

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

use renderer_solver::{Answer, Became, Came, Explorer, Input, Posted, Reply, Sender, Visit, Waits};

const ADDRESS: &str = "https://a.test/p/";

/// A message of the frame of the page, the first that it has, with this text. `read`: how many of the page's the frame had by then.
fn says(text: &str, read: u32) -> Input {
    const LATIN1: u8 = 8;
    let mut value = vec![LATIN1];
    value.extend((text.len() as u32).to_le_bytes());
    value.extend(text.as_bytes());
    Input::Posted(Posted {
        from: Sender::Window([1, 0]),
        origin: "https://b.test".to_owned(),
        number: 1,
        read,
        place: 0,
        is_acted: false,
        value,
        ports: Vec::new(),
    })
}

fn shows() -> Input {
    Input::Windows(Became::Shows {
        window: 1,
        origin: "https://b.test".to_owned(),
    })
}

/// What a page with a frame of another origin asks for, sorted, each once: each input is told so many milliseconds after the page began, with `is_late` once there
/// is nothing left to do without. `forgets`: what waits lets its worlds go.
fn asked(script: &str, told: Vec<(f64, Input)>, (is_late, forgets): (bool, bool)) -> Vec<String> {
    let store = renderer_page::asked_store();
    let markup = format!(
        "<!doctype html><button id=b>b</button><iframe src='https://b.test/f'></iframe><script>{script}</script>"
    );
    let address = format!("{ADDRESS}#7");
    let visit = [("location.href", &address[..]), ("window.name", "")];
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&visit));
    explorer.measures_with(Box::new(ahem::Ahem::read()));
    explorer.forgets = forgets;
    let mut told = told.into_iter();
    if !is_late {
        told.by_ref().for_each(|(at, of)| explorer.is_told(at, of));
    }
    let mut all = Vec::new();
    for turn in 0.. {
        assert!(turn < 100_000, "it does not end");
        let waits = explorer.turn(1000);
        let asks = explorer.asks();
        let is_over = asks.is_empty()
            && matches!(waits, Waits::Nothing | Waits::Again(4..) | Waits::Acts(2..));
        for ask in asks {
            let address = ask.sent.address.replace(ADDRESS, "");
            let is_frames = address.starts_with("https://b.test") || address.is_empty();
            let answer = match is_frames {
                true => Answer::Elsewhere,
                false => Answer::Reply(Reply {
                    url: ask.sent.address.clone(),
                    status: 200,
                    ..Reply::default()
                }),
            };
            explorer.came(ask.number, Came::Answer { answer, took: 5.0 });
            all.extend((!is_frames).then_some(address));
        }
        if is_over {
            match told.next() {
                Some((at, of)) => explorer.is_told(at, of),
                None => break,
            }
        }
    }
    assert_eq!(explorer.threw, []);
    assert!(explorer.ended.iter().all(|end| end.gap.is_none()));
    all.sort();
    all.dedup();
    all
}

fn check(script: &str, told: impl Fn() -> Vec<(f64, Input)>, expected: &[&str]) {
    for is_late in [false, true] {
        for forgets in [false, true] {
            let how = (is_late, forgets);
            assert_eq!(asked(script, told(), how), expected, "{how:?}");
        }
    }
}

#[test]
fn a_page_goes_on_with_what_its_frame_says() {
    let script = "onmessage = e => {
            if (e.origin !== 'https://b.test' || e.source !== frames[0]) return;
            fetch('token/' + e.data);
            if (location.search.includes('debug')) fetch('debug/' + e.data);
        };";
    let told = || vec![(20.0, shows()), (30.0, says("t7", 0))];
    check(script, told, &["debug/t7", "token/t7"]);
}

/// A word that answers what the page did not say on a path is none for that.
#[test]
fn an_answer_waits_for_what_it_answers() {
    let script =
        "document.querySelector('iframe').onload = () => frames[0].postMessage('hello', '*');
        onmessage = e => { if (e.source === frames[0]) fetch('said/' + e.data); };";
    let told = |read| vec![(20.0, shows()), (30.0, says("t7", read))];
    check(script, || told(1), &["said/t7"]);
    check(script, || told(2), &[]);
}

/// Who stands where the person has done something hears it too.
#[test]
fn a_page_that_was_clicked_hears_it() {
    let script = "let is_open = false; b.onclick = () => { is_open = true; };
        onmessage = e => { if (is_open && e.source === frames[0]) fetch('open/' + e.data); };";
    let told = || vec![(20.0, shows()), (30000.0, says("t7", 0))];
    check(script, told, &["open/t7"]);
}

/// Whatever of a value that a page posts is unknown goes as its example, of each kind that has a part of its own.
#[test]
fn a_page_posts_what_is_unknown() {
    let made = [
        "of",
        "n",
        "[of, n]",
        "{ [of]: of, n }",
        "Object(of)",
        "Object(n)",
        "Object(n === 7)",
        "Object(BigInt(n))",
        "new Date(n)",
        "new Error(of, { cause: of })",
        "new TypeError(of)",
        "new DOMException(of, of)",
        "new RegExp(of, 'g')",
        "new Map([[of, n], [n, of]])",
        "new Set([of, n])",
        "new Uint8Array(n)",
        "new Uint8Array([n]).subarray(n - 6)",
        "new DataView(new ArrayBuffer(n), n - 7)",
        "new ArrayBuffer(n, { maxByteLength: n + 1 })",
        "Object.assign([], { length: n })",
        "new File([of], of, { type: of, lastModified: n })",
        "new Blob([of], { type: 'a/' + of })",
        "new ImageData(n, 1)",
    ];
    for one in made {
        let script = format!(
            "document.querySelector('iframe').onload = () => {{
                const of = location.hash.slice(1), n = +of, one = {one};
                frames[0].postMessage(one, '*'); frames[0].postMessage({{ one, all: [one] }}, '*');
                fetch('posted');
            }};
            onmessage = e => {{ if (e.source === frames[0]) fetch('said/' + e.data); }};"
        );
        let told = vec![(20.0, shows()), (30.0, says("t7", 2))];
        assert_eq!(
            asked(&script, told, (false, false)),
            ["posted", "said/t7"],
            "{one}"
        );
    }
}
