//! What a page and its frame of another origin say to each other on paths that no visit takes, each solved by itself.

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

use renderer_js::store::Store;
use renderer_page::Around;
use renderer_solver::{Answer, Became, Came, Explorer, Input, Proposal, Reply, Visit, Waits};

const PAGE: &str = "https://a.test";
const FRAME: &str = "https://b.test";
/// The window of the page, as the frame knows it, and that of the frame as the page does.
const TOP: u32 = 1 << 31;
const WINDOW: u32 = 1;

struct Side<'s> {
    explorer: Explorer<'s>,
    origin: &'static str,
    /// The other's window here.
    other: u32,
    asked: Vec<String>,
    /// Nothing is left to do but what is some acts away.
    is_over: bool,
}

impl<'s> Side<'s> {
    fn new(store: &'s Store, origin: &'static str, script: &str, forgets: bool) -> Side<'s> {
        let is_page = origin == PAGE;
        let frame = match is_page {
            true => "<iframe src='https://b.test/f'></iframe>",
            false => "",
        };
        let markup =
            format!("<!doctype html><body><button id=b>b</button>{frame}<script>{script}</script>");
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
            other: if is_page { WINDOW } else { TOP },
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
            let is_frames = ask.sent.address == "https://b.test/f";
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

    /// The other one's solver said this, which the zone brings with the origin that it knows and by the windows as they are here.
    fn hears(&mut self, of: Proposal, origin: &str) {
        assert!(["*", self.origin].contains(&&of.origin[..]));
        self.is_over = false;
        self.explorer.is_proposed(Proposal {
            windows: [0, self.other],
            origin: origin.to_owned(),
            ..of
        });
    }
}

/// What both ask for, sorted, each once.
fn asked(page: &str, frame: &str, forgets: bool) -> Vec<String> {
    let stores = [0; 2].map(|_| renderer_page::asked_store());
    let mut a = Side::new(&stores[0], PAGE, page, forgets);
    let mut b = Side::new(&stores[1], FRAME, frame, forgets);
    let shows = Became::Shows {
        window: WINDOW,
        origin: FRAME.to_owned(),
    };
    a.explorer.is_told(20.0, Input::Windows(shows));
    for turn in 0.. {
        assert!(turn < 100_000, "it does not end");
        a.turn();
        b.turn();
        let said = [a.explorer.proposes(), b.explorer.proposes()];
        if a.is_over && b.is_over && said.iter().all(Vec::is_empty) {
            break;
        }
        let [from_page, from_frame] = said;
        from_page.into_iter().for_each(|of| b.hears(of, PAGE));
        from_frame.into_iter().for_each(|of| a.hears(of, FRAME));
    }
    let mut all = Vec::new();
    for side in [a, b] {
        assert_eq!(side.explorer.threw, []);
        assert!(side.explorer.ended.iter().all(|end| end.gap.is_none()));
        all.extend(side.asked);
    }
    all.sort();
    all.dedup();
    all
}

fn check(page: &str, frame: &str, expected: &[&str]) {
    for forgets in [false, true] {
        assert_eq!(asked(page, frame, forgets), expected, "{forgets}");
    }
}

/// A sign-in in a frame: a click asks for a token, and the page goes on with it, but for the paths that did not ask.
#[test]
fn a_click_asks_the_frame_and_goes_on_with_its_answer() {
    let page = "let is_asked = false;
        b.onclick = () => { is_asked = true; frames[0].postMessage({ ask: 'token' }, 'https://b.test'); };
        onmessage = e => { if (e.origin === 'https://b.test' && e.source === frames[0]) fetch(`/orders/${is_asked}/${e.data.token}`); };";
    let frame = "onmessage = e => { if (e.data.ask === 'token') e.source.postMessage({ token: 't' + e.data.ask.length }, e.origin); };";
    check(page, frame, &["/orders/true/t5"]);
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
    check(page, frame, &["/all", "/end/1234"]);
}

/// A text that nobody knows on the path that posts it is none that the other one knows.
#[test]
fn an_unknown_text_stays_one() {
    let page = "b.onclick = () => frames[0].postMessage({ of: location.hash, kind: 'open' }, '*');";
    let frame = "onmessage = e => { if (e.data.kind === 'open') { if (e.data.of === '#admin') fetch('/admin'); else fetch('/other'); } };";
    check(page, frame, &["/admin", "/other"]);
}
