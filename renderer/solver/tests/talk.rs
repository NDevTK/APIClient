//! What a page and its frame of another origin say to each other on paths that no visit takes, each solved by itself.

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

use renderer_js::store::Store;
use renderer_page::Around;
use renderer_solver::{Answer, Became, Came, Explorer, Input, Proposal, Reply, Visit, Waits};

const PAGE: &str = "https://a.test";
/// Of the frames, the first of which the page knows as the window 1, and so on.
const FRAMES: [&str; 2] = ["https://b.test", "https://c.test"];
/// The window of the page as a frame knows it.
const TOP: u32 = 1 << 31;

struct Side<'s> {
    explorer: Explorer<'s>,
    origin: &'static str,
    asked: Vec<String>,
    /// Nothing is left to do but what is some acts away.
    is_over: bool,
}

impl<'s> Side<'s> {
    /// The page at this origin, with so many of the frames.
    fn new(
        store: &'s Store,
        origin: &'static str,
        (script, frames): (&str, usize),
        forgets: bool,
    ) -> Side<'s> {
        let is_page = origin == PAGE;
        let frames = FRAMES[..frames].iter();
        let frames = frames.map(|of| format!("<iframe src='{of}/f'></iframe>"));
        let frames = String::from_iter(frames);
        let markup = format!(
            "<!doctype html><body><button id=b>b</button>{frames}<script>{script}</script>"
        );
        let address = format!("{origin}/p#7");
        let all = [("location.href", &address[..]), ("window.name", "")];
        let around = Around {
            origins: &[PAGE],
            windows: &[TOP],
            is_cross_site: true,
            site: PAGE,
            ..Around::default()
        };
        let visit = Visit {
            within: (!is_page).then_some(around),
            ..Visit::of(&all)
        };
        let mut explorer = Explorer::new(store, &markup, &visit);
        explorer.measures_with(Box::new(ahem::Ahem::read()));
        explorer.forgets = forgets;
        explorer.calls_uncalled = false;
        Side {
            explorer,
            origin,
            asked: Vec::new(),
            is_over: false,
        }
    }

    fn turn(&mut self) {
        if self.is_over {
            return;
        }
        let waits = self.explorer.turn(1000);
        let asks = self.explorer.asks();
        let is_over = asks.is_empty();
        for ask in asks {
            let is_frames = FRAMES
                .iter()
                .any(|of| ask.sent.address == format!("{of}/f"));
            let answer = match is_frames {
                true => Answer::Elsewhere,
                false => Answer::Reply(Reply {
                    url: ask.sent.address.clone(),
                    status: 200,
                    ..Reply::default()
                }),
            };
            let came = Came::Answer { answer, took: 5.0 };
            self.explorer.came(ask.number, came);
            let address = ask.sent.address.replace(self.origin, "");
            // What says that the frame is loaded has no address.
            let is_page = !is_frames && !address.is_empty();
            self.asked.extend(is_page.then_some(address));
        }
        let is_far = matches!(waits, Waits::Nothing | Waits::Again(4..) | Waits::Acts(3..));
        self.is_over = is_over && is_far;
    }

    /// The solver of the document in this other window said this, which the zone brings with the origin that it knows and by the windows as they are here.
    fn hears(&mut self, of: Proposal, (other, origin): (u32, &str)) {
        assert!(["*", self.origin].contains(&&of.origin[..]));
        self.is_over = false;
        self.explorer.is_proposed(Proposal {
            windows: [0, other],
            origin: origin.to_owned(),
            ..of
        });
    }
}

/// What the page and its frames ask for, sorted, each once, with the origins that had a hand in what the page asks for.
fn asked(page: &str, frames: &[&str], forgets: bool) -> Vec<String> {
    let stores: Vec<Store> = (0..=frames.len())
        .map(|_| renderer_page::asked_store())
        .collect();
    let mut page = Side::new(&stores[0], PAGE, (page, frames.len()), forgets);
    let frames = stores[1..].iter().zip(FRAMES).zip(frames);
    let frames = frames.map(|((store, of), script)| Side::new(store, of, (script, 0), forgets));
    let mut frames: Vec<Side> = frames.collect();
    for (window, of) in (1..).zip(&frames) {
        let origin = of.origin.to_owned();
        let shows = Input::Windows(Became::Shows { window, origin });
        page.explorer.is_told(20.0, shows);
    }
    for turn in 0.. {
        assert!(turn < 100_000, "it does not end");
        page.turn();
        let said = page.explorer.proposes();
        let mut is_over = page.is_over && said.is_empty();
        for of in said {
            let frame = &mut frames[of.windows[1] as usize - 1];
            frame.hears(of, (TOP, PAGE));
        }
        for (window, frame) in (1..).zip(&mut frames) {
            frame.turn();
            let said = frame.explorer.proposes();
            is_over &= frame.is_over && said.is_empty();
            for of in said {
                page.hears(of, (window, frame.origin));
            }
        }
        if is_over {
            break;
        }
    }
    let mut all = Vec::new();
    for side in frames.into_iter().chain([page]) {
        assert_eq!(side.explorer.threw, []);
        assert!(side.explorer.ended.iter().all(|end| end.gap.is_none()));
        for record in &side.explorer.records {
            let address = record.address.iter().filter_map(|run| run.text.as_deref());
            let address = String::from_iter(address).replace(side.origin, "");
            let is_there = side.asked.contains(&address);
            let mut heard_of = record.heard_of.clone();
            heard_of.sort();
            all.extend(is_there.then(|| format!("{address} {}", heard_of.join(" "))));
        }
    }
    all.sort();
    all.dedup();
    all
}

fn check(page: &str, frames: &[&str], expected: &[&str]) {
    for forgets in [false, true] {
        assert_eq!(asked(page, frames, forgets), expected, "{forgets}");
    }
}

/// A sign-in in a frame: a click asks for a token, and the page goes on with it, but for the paths that did not ask.
#[test]
fn a_click_asks_the_frame_and_goes_on_with_its_answer() {
    let page = "let is_asked = false;
        b.onclick = () => { is_asked = true; frames[0].postMessage({ ask: 'token' }, 'https://b.test'); };
        onmessage = e => { if (e.origin === 'https://b.test' && e.source === frames[0]) fetch(`/orders/${is_asked}/${e.data.token}`); };";
    let frame = "onmessage = e => { if (e.data.ask === 'token') e.source.postMessage({ token: 't' + e.data.ask.length }, e.origin); };";
    check(page, &[frame], &["/orders/true/t5 https://b.test"]);
}

/// Each word is for the path that had all those before it.
#[test]
fn a_conversation_of_many_turns_goes_to_its_end() {
    let page = "let count = 0;
        const says = () => frames[0].postMessage({ count: ++count }, '*');
        if (location.search.includes('debug')) setTimeout(says, 50);
        onmessage = e => { if (e.origin !== 'https://b.test') return; if (e.data.count !== count) fetch('/strays'); else if (count < 4) says(); else fetch('/end/' + e.data.last); };";
    let frame = "let last = '';
        onmessage = e => { if (e.origin !== 'https://a.test') return; last += e.data.count; parent.postMessage({ count: e.data.count, last }, '*'); if (last === '1234') fetch('/all'); };";
    check(
        page,
        &[frame],
        &["/all https://a.test", "/end/1234 https://b.test"],
    );
}

/// A text that nobody knows on the path that posts it is none that the other one knows.
#[test]
fn an_unknown_text_stays_one() {
    let page = "b.onclick = () => frames[0].postMessage({ of: location.hash, kind: 'open' }, '*');";
    let frame = "onmessage = e => { if (e.origin === 'https://a.test' && e.data.kind === 'open') { if (e.data.of === '#admin') fetch('/admin'); else fetch('/other'); } };";
    check(
        page,
        &[frame],
        &["/admin https://a.test", "/other https://a.test"],
    );
}

/// Two frames that know nothing of each other are asked at one click, and the page goes on once it has the word of both.
#[test]
fn a_page_goes_on_with_the_words_of_two() {
    let page = "const said = {};
        b.onclick = () => { for (const of of [0, 1]) frames[of].postMessage('go', '*'); };
        for (const of of [0, 1]) addEventListener('message', e => { if (e.source === frames[of]) said[of] = e.data; });
        addEventListener('message', () => { if (said[0] && said[1]) fetch(`/both/${said[0]}/${said[1]}`); });";
    let frame = |word: &str| {
        format!(
            "onmessage = e => {{ if (e.origin === 'https://a.test' && e.data === 'go') parent.postMessage('{word}', '*'); }};"
        )
    };
    check(
        page,
        &[&frame("one"), &frame("two")],
        &["/both/one/two https://b.test https://c.test"],
    );
}
