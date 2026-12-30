//! What the person does to the visit comes to the page at its moment, however far the page is and whatever it waits for.

use renderer_faces::Shared;
use renderer_js::store::Store;
use renderer_solver::{
    Act, Answer, Area, Became, Came, Did, Explorer, Finds, Happened, Input, Keys, Pointer, Reply,
    Sizes, TextPiece, Typed, Visit, Waits, Window, others,
};

const PAGE: &str = "<!doctype html><script>
addEventListener('resize', () => print(innerWidth, Math.floor(performance.now())));
setTimeout(print, 20, 'timer');
setTimeout(print, 60, 'last');
fetch('/a').then(() => print('answer'));
</script>";

fn wide(width: u32) -> Input {
    Input::Window(
        0,
        Window {
            view: [width, 700],
            ..Window::default()
        },
    )
}

fn answer() -> Came {
    answered(30.0)
}

fn answered(took: f64) -> Came {
    Came::Answer {
        answer: Answer::Reply(Reply {
            status: 200,
            ..Reply::default()
        }),
        took,
    }
}

/// The page as it was opened, until it can do nothing more before its answer.
fn opened(store: &renderer_js::store::Store) -> Explorer<'_> {
    let sources = [("location.href", "https://a.test/"), ("window.name", "")];
    let visit = Visit {
        is_plain: true,
        ..Visit::of(&sources)
    };
    Explorer::new(store, PAGE, &visit)
}

fn runs(explorer: &mut Explorer<'_>) -> Waits {
    loop {
        match explorer.turn(1000) {
            Waits::New => {}
            waits => return waits,
        }
    }
}

#[test]
fn an_input_has_its_moment_among_timers_and_answers() {
    let store = renderer_page::asked_store();
    let mut page = opened(&store);
    assert_eq!(runs(&mut page), Waits::Time(20.0));
    page.does(10.0, wide(500));
    page.clock(12.0);
    let Waits::Time(frame) = runs(&mut page) else {
        panic!("a frame is due");
    };
    assert_eq!(frame.floor(), 16.0);
    page.clock(17.0);
    assert_eq!(runs(&mut page), Waits::Time(20.0));
    page.does(25.0, wide(600));
    page.clock(29.0);
    // A server that has not answered holds no timer up.
    let Waits::Time(frame) = runs(&mut page) else {
        panic!("a frame is due");
    };
    assert_eq!((frame.floor(), page.visit_at()), (33.0, 29.0));
    let [ask] = &page.asks()[..] else {
        panic!("it asks once");
    };
    page.came(ask.number, answer());
    page.clock(59.0);
    assert_eq!(runs(&mut page), Waits::Time(60.0));
    page.clock(500.0);
    assert_eq!(runs(&mut page), Waits::Nothing);
    // The page has nothing left to do, and stands yet.
    page.does(1000.0, wide(700));
    page.clock(1010.0);
    let Waits::Time(frame) = runs(&mut page) else {
        panic!("a frame is due");
    };
    page.clock(frame);
    assert_eq!(runs(&mut page), Waits::Nothing);
    // What is said late comes late, and the clock that the page sees is the person's.
    page.clock(2000.0);
    page.does(1030.0, wide(800));
    let Waits::Time(frame) = runs(&mut page) else {
        panic!("a frame is due");
    };
    page.clock(frame + 100.0);
    assert_eq!(runs(&mut page), Waits::Nothing);
    let printed = &page.ended.last().expect("it rested").printed;
    let expected = [
        "500 17", "timer", "600 59", "answer", "last", "700 1016", "800 2116",
    ];
    assert_eq!(printed[..], expected);
}

/// The bytes of a document came at 10. An answer to what was asked at 5 came at 12: it was 4 on its way to who asks the server and 3 there, of which
/// alone the page is told. The page has both in the order that it is told of them.
#[test]
fn what_comes_from_outside_keeps_its_order() {
    let store = renderer_page::asked_store();
    let markup = "<!doctype html><script>
        document.onreadystatechange = () => print(document.readyState);
        onstorage = (e) => print(e.key);
        setTimeout(() => fetch('/a').then(() => print('answer')), 5);
        </script>";
    let sources = [("location.href", "https://a.test/"), ("window.name", "")];
    let visit = Visit {
        is_plain: true,
        ..Visit::of(&sources)
    };
    let mut wrong = Vec::new();
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let mut page = Explorer::in_pieces(1 << 30, &store, &visit);
        page.reads(TextPiece::Text(markup), 0.0);
        runs(&mut page);
        page.clock(5.9);
        runs(&mut page);
        let [ask] = &page.asks()[..] else {
            panic!("it asks once");
        };
        for what in order {
            match what {
                0 => page.reads(TextPiece::End(Sizes::default()), 10.0),
                1 => page.came(ask.number, answered(3.0)),
                // Of the same moment as the bytes, by a clock of whole milliseconds.
                _ => page.does(
                    10.0,
                    Input::Stored {
                        window: 0,
                        kind: Area::Local,
                        key: Some("stored".to_owned()),
                        value: Some(String::new()),
                        by: "https://a.test/".to_owned(),
                    },
                ),
            }
        }
        let last = (1..9).map(|at| {
            page.clock(f64::from(at) * 100.0);
            runs(&mut page)
        });
        assert_eq!(last.last(), Some(Waits::Nothing));
        let printed = Vec::from_iter(page.ended.last().iter().flat_map(|of| &of.printed));
        let said =
            ["complete", "answer", "stored"].map(|of| printed.iter().position(|own| *own == of));
        let places = order
            .map(|what| said[what].unwrap_or_else(|| panic!("each came: {order:?} {printed:?}")));
        if !places.is_sorted() {
            wrong.push(format!("{order:?}: {printed:?}"));
        }
    }
    assert_eq!(wrong, [""; 0]);
}

/// Two things of one millisecond each have a moment of their own, and are there both.
#[test]
fn what_is_told_at_one_moment_is_there_at_once() {
    let store = renderer_page::asked_store();
    let mut page = opened(&store);
    runs(&mut page);
    page.does(10.0, wide(500));
    page.does(10.0, Input::AsksToLeave(0));
    runs(&mut page);
    let says = |(_, did): &(f64, Did)| matches!(did, Did::Here(of) if of.what == Happened::MayLeave(false));
    assert!(page.did.iter().any(says));
}

/// How long an answer took is said in whole milliseconds, and what was done before it came stays before it.
#[test]
fn an_answer_comes_behind_what_was_told_before() {
    let store = renderer_page::asked_store();
    let sources = [("location.href", "https://a.test/"), ("window.name", "")];
    let visit = Visit {
        is_plain: true,
        ..Visit::of(&sources)
    };
    let page = "<!doctype html><script>fetch('/a').then(() => print(innerWidth))</script>";
    let mut page = Explorer::new(&store, page, &visit);
    runs(&mut page);
    page.does(30.6, wide(500));
    let [ask] = &page.asks()[..] else {
        panic!("it asks once");
    };
    page.came(ask.number, answer());
    page.clock(500.0);
    runs(&mut page);
    page.clock(600.0);
    assert_eq!(runs(&mut page), Waits::Nothing);
    let printed = &page.ended.last().expect("it rested").printed;
    assert_eq!(printed[..], ["500"]);
}

/// A page that has all of its frames do much, and that goes on with its own work by messages, a little by each.
const BUSY: &str =
    "<!doctype html><button style='position: fixed; inset: 0; width: 100px'></button><script>
const burn = (n) => { for (let i = 0; i < n; i++); };
let frames = 0, slices = 0;
const { port1, port2 } = new MessageChannel();
port1.onmessage = () => { burn(1000); slices++; port2.postMessage(0); };
port2.postMessage(0);
requestAnimationFrame(function frame() { burn(20000); frames++; requestAnimationFrame(frame); });
addEventListener('pointerdown', () => {
  fetch('pressed');
  [frames, slices] = [0, 0];
  requestAnimationFrame(() => fetch('shown?' + slices));
});
addEventListener('pointerup', () => fetch('released?' + [frames, slices]));
</script>";

/// Time goes by as the page works: so much of it a millisecond.
const RATE: u32 = 1000;

/// A page of the person's, which measures its boxes.
fn seen<'s>(store: &'s Store, page: &str) -> Explorer<'s> {
    let sources = [("location.href", "https://a.test/"), ("window.name", "")];
    let visit = Visit {
        is_plain: true,
        ..Visit::of(&sources)
    };
    let mut page = Explorer::new(store, page, &visit);
    page.measures_with(Box::new(Shared::default()));
    page
}

/// What it asks for, which is answered at once, with the moment of each.
fn asks(page: &mut Explorer<'_>) -> Vec<(String, f64)> {
    let mut asked = Vec::new();
    for ask in page.asks() {
        page.came(ask.number, answered(0.0));
        let name = ask.sent.address.trim_start_matches("https://a.test/");
        asked.push((name.to_owned(), ask.at));
    }
    asked
}

/// The numbers in the query of what was asked for.
fn numbers(of: &str) -> Vec<f64> {
    let (_, numbers) = of.split_once('?').expect("it says some");
    let numbers = numbers.split("%2C").flat_map(|of| of.split(','));
    numbers.map(|of| of.parse().expect("a number")).collect()
}

fn button(act: Act, buttons: u32) -> Input {
    let pointer = Pointer {
        number: 0,
        act,
        at: [50.0; 2],
        screen: [50.0; 2],
        moved: [0.0; 2],
        buttons,
        keys: Keys::default(),
    };
    Input::Pointer(0, pointer)
}

/// What a person presses comes before all else that the page has to do, with the frame that shows it; and behind a frame that took long the
/// page's own work has as long.
#[test]
fn a_busy_page_answers_and_comes_to_its_own_work() {
    let store = renderer_page::asked_store();
    let mut page = seen(&store, BUSY);
    let mut asked = Vec::new();
    for at in (0..6000).map(f64::from) {
        page.clock(at);
        page.turn(RATE);
        asked.extend(asks(&mut page));
        match at {
            2000.0 => page.does(at, button(Act::Press(0, 1), 1)),
            5000.0 => page.does(at, button(Act::Release(0, 1), 0)),
            _ => {}
        }
    }
    let [(first, pressed), (second, shown), (third, _)] = &asked[..] else {
        panic!("{asked:?}");
    };
    assert_eq!(first, "pressed");
    assert!(second.starts_with("shown") && third.starts_with("released"));
    // A frame takes some 80 ms, and one may have begun.
    assert!(pressed - 2000.0 < 120.0, "{asked:?}");
    assert!(shown - pressed < 120.0, "{asked:?}");
    let [frames, slices] = numbers(third)[..] else {
        panic!("{asked:?}");
    };
    assert!(frames > 10.0 && slices > 200.0, "{asked:?}");
}

/// A script that came is read between what else the page does, and the page has it once it is read.
#[test]
fn a_page_hears_of_a_press_while_a_long_script_is_read() {
    let store = renderer_page::asked_store();
    let mut page = seen(
        &store,
        "<!doctype html><button style='position: fixed; inset: 0; width: 100px'></button><script>
addEventListener('pointerdown', () => fetch('pressed'));
</script><script src=long.js></script>",
    );
    page.clock(500.0);
    runs(&mut page);
    let [ask] = &page.asks()[..] else {
        panic!("a script is asked for");
    };
    let text = format!("function f(){{{}}}fetch('ran')", "f({a:1});".repeat(50_000));
    let answer = Answer::Reply(Reply {
        status: 200,
        body: text.into_bytes().into(),
        ..Reply::default()
    });
    page.came(ask.number, Came::Answer { answer, took: 0.0 });
    for _ in 0..4 {
        assert_eq!(page.turn(RATE), Waits::New);
    }
    page.does(501.0, button(Act::Press(0, 1), 1));
    page.clock(502.0);
    runs(&mut page);
    let names = Vec::from_iter(asks(&mut page).into_iter().map(|(name, _)| name));
    assert_eq!(names, ["pressed", "ran"]);
}

#[test]
fn a_press_waits_for_no_frame_that_is_due_before_it() {
    let store = renderer_page::asked_store();
    let mut page = seen(
        &store,
        "<!doctype html><button style='position: fixed; inset: 0; width: 100px'></button><script>
requestAnimationFrame(function frame() { fetch('frame'); requestAnimationFrame(frame); });
addEventListener('pointerdown', () => fetch('pressed'));
</script>",
    );
    page.clock(500.0);
    let Waits::Time(due) = runs(&mut page) else {
        panic!("a frame is due");
    };
    asks(&mut page);
    page.does(due + 1.0, button(Act::Press(0, 1), 1));
    page.clock(due + 2.0);
    runs(&mut page);
    let asked = asks(&mut page);
    let names = Vec::from_iter(asked.iter().map(|(name, _)| &name[..]));
    assert_eq!(names, ["pressed", "frame"], "{asked:?}");
}

fn key(act: u32, key: &str) -> Input {
    Input::Key(Typed {
        act,
        is_down: true,
        key: key.to_owned(),
        code: String::new(),
        number: 0,
        location: 0,
        repeats: false,
        text: String::new(),
        keys: Keys::default(),
    })
}

/// The browser gives the next key once the page is through with one that may be its own: that is said before the frame that shows it, so the
/// second comes to no later frame than the first.
#[test]
fn a_page_is_through_with_a_key_before_the_next_frame() {
    let store = renderer_page::asked_store();
    let mut page = seen(
        &store,
        "<!doctype html><script>
requestAnimationFrame(function frame() { for (let i = 0; i < 20000; i++); fetch('frame'); requestAnimationFrame(frame); });
addEventListener('keydown', (e) => { e.preventDefault(); fetch(e.key); });
</script>",
    );
    let mut asked = Vec::new();
    for at in (0..3000).map(f64::from) {
        page.clock(at);
        page.turn(RATE);
        asked.extend(asks(&mut page));
        if at == 2000.0 {
            page.does(at, key(1, "first"));
        }
        let is_through = |(_, did): (f64, Did)| match did {
            Did::Here(noted) => noted.what == Happened::HadKey(1),
            _ => false,
        };
        if std::mem::take(&mut page.did).into_iter().any(is_through) {
            page.does(at, key(2, "second"));
        }
    }
    let mut names = asked.iter().map(|(name, _)| &name[..]);
    assert!(names.any(|name| name == "first"), "{asked:?}");
    assert_eq!(names.next(), Some("second"), "{asked:?}");
}

/// The page's clock counts from 1970, where two doubles are a quarter of a microsecond apart. Who waits until the page rests takes it that it is
/// through with what was done.
#[test]
fn a_page_that_rests_is_through_with_a_press() {
    let store = renderer_page::asked_store();
    let visit = Visit {
        is_plain: true,
        time: Some(1_798_474_983_123.0),
        ..Visit::of(&[("location.href", "https://a.test/"), ("window.name", "")])
    };
    let page =
        "<!doctype html><button style='position: fixed; inset: 0; width: 100px'></button><script>
let presses = 0;
addEventListener('pointerdown', () => fetch('pressed' + ++presses))</script>";
    let mut page = Explorer::new(&store, page, &visit);
    page.measures_with(Box::new(Shared::default()));
    page.clock(5.0);
    runs(&mut page);
    for turn in 1..200 {
        let at = f64::from(turn) * 7.0 + f64::from(turn) / 300.0;
        page.does(at, button(Act::Press(0, 1), 1));
        let waits = runs(&mut page);
        assert_eq!(asks(&mut page).len(), 1, "at {at} {waits:?}");
        page.does(at, button(Act::Release(0, 1), 0));
        runs(&mut page);
    }
}

/// A frame in which nothing has another size asks no observer again, and one that begins then hears of what is there.
#[test]
fn an_observer_hears_of_each_size_once() {
    let store = renderer_page::asked_store();
    let mut page = seen(
        &store,
        "<!doctype html><style>div { width: 100px; height: 10px }</style><div id=a></div><div id=b style='width: 50%'></div><script>
const heard = [], of = () => new ResizeObserver((all) => heard.push(...all.map((one) => one.target.id + one.contentRect.width)));
requestAnimationFrame(function frame() { requestAnimationFrame(frame); });
of().observe(a); of().observe(b);
setTimeout(() => { a.style.color = 'red'; }, 100);
setTimeout(() => { a.style.width = '7px'; }, 200);
setTimeout(() => of().observe(a), 300);
setTimeout(() => { document.body.style.margin = '0 30px'; }, 400);
setTimeout(() => fetch('heard?' + heard), 500);
</script>",
    );
    let mut asked = Vec::new();
    for at in (0..600).map(f64::from) {
        page.clock(at);
        runs(&mut page);
        asked.extend(asks(&mut page));
    }
    let [(heard, _)] = &asked[..] else {
        panic!("{asked:?}");
    };
    let half = f64::from(Window::default().view[0]) / 2.0;
    let wanted = format!("heard?a100,b{},a7,a7,b{}", half - 8.0, half - 30.0);
    assert_eq!(heard.replace("%2C", ","), wanted);
}

/// A page that always has a frame due, each of which takes longer than a beat, has its timers and its answers too.
#[test]
fn frames_without_end_leave_time_to_timers_and_answers() {
    let store = renderer_page::asked_store();
    let mut page = seen(
        &store,
        "<!doctype html><script>
const counts = { frame: 0, timer: 0, answer: 0 };
requestAnimationFrame(function frame() { for (let i = 0; i < 20000; i++); counts.frame++; requestAnimationFrame(frame); });
setInterval(() => counts.timer++, 20);
(async () => { for (;;) { await (await fetch('next')).text(); counts.answer++; } })();
setTimeout(() => fetch('says?' + Object.values(counts)), 4000);
</script>",
    );
    let mut asked = Vec::new();
    for at in (0..6000).map(f64::from) {
        page.clock(at);
        page.turn(RATE);
        asked.extend(asks(&mut page));
    }
    let says = asked.iter().find(|(name, _)| name.starts_with("says"));
    let (says, _) = says.expect("the last timer ran");
    assert!(numbers(says).iter().all(|n| *n > 10.0), "{says}");
}

/// A frame that has let the other tasks go before it comes at its beat where there are none, however near that is.
#[test]
fn a_frame_may_be_due_almost_at_once() {
    const FRAME: f64 = 1000.0 / 60.0;
    let store = renderer_page::asked_store();
    let mut page = seen(
        &store,
        "<!doctype html><script>
requestAnimationFrame(function frame() { for (let i = 0; i < 20000; i++); fetch('frame'); requestAnimationFrame(frame); });
</script>",
    );
    let mut frames = 0;
    for beat in 1..2000 {
        page.clock(f64::from(beat) * FRAME - 0.02);
        page.turn(RATE);
        page.clock(f64::from(beat) * FRAME + 1.0);
        page.turn(RATE);
        frames += asks(&mut page).len();
    }
    assert!(frames > 20, "{frames}");
}

/// Finds nothing but its address.
struct At(&'static str);

impl Finds for At {
    fn visit(&self, run: &mut dyn FnMut(&Visit<'_>)) {
        let sources = [("location.href", self.0), ("window.name", "")];
        run(&Visit {
            is_plain: true,
            ..Visit::of(&sources)
        });
    }
}

/// The next document of a window that the page opened is in another renderer, and one of the page's origin in a frame of that comes back to this
/// one. That the first is to go, and
/// what is there behind it, is told before any task of the page has its turn.
#[test]
fn a_frame_in_a_window_of_another_renderer_sees_who_opened_that() {
    let store = renderer_page::asked_store();
    let sources = [("location.href", "https://a.test/"), ("window.name", "")];
    let visit = Visit {
        is_plain: true,
        opens_freely: true,
        ..Visit::of(&sources)
    };
    let markup = "<!doctype html><script>const w = open('');</script>";
    let mut page = Explorer::new(&store, markup, &visit);
    runs(&mut page);
    let (window, inner, number) = (1, 1 << 31, 3);
    let sizes = Window::default();
    page.does(
        20.0,
        Input::Stands {
            window,
            number,
            sizes,
        },
    );
    page.clock(40.0);
    runs(&mut page);
    let origin = "https://b.test".to_owned();
    page.does(60.0, Input::Retires(window));
    page.does(60.0, Input::Windows(Became::Shows { window, origin }));
    page.clock(65.0);
    runs(&mut page);
    page.does(
        70.0,
        Input::Windows(Became::Enters {
            window: inner,
            around: window,
            place: 0,
            name: String::new(),
            entered: others::Entered::Rests,
        }),
    );
    page.does(
        70.0,
        Input::Joins {
            window: inner,
            number: 4,
            finds: Box::new(At("https://a.test/in")),
        },
    );
    let script = "<script>parent.opener.print(parent.opener.origin, parent === top)</script>";
    for text in [
        TextPiece::Text(script.to_owned()),
        TextPiece::End(Sizes::default()),
    ] {
        page.does(70.0, Input::Reads { number: 4, text });
    }
    for at in 7..20 {
        page.clock(f64::from(at) * 10.0);
        runs(&mut page);
    }
    let printed = &page.ended.last().expect("it rested").printed;
    assert_eq!(printed[..], ["https://a.test true"]);
}

/// Where a document of another renderer goes, who runs the page alone knows: the page asks for the next one of its frame by the number of that, and has no
/// address for it.
#[test]
fn a_frame_that_goes_by_another_renderer_is_asked_for() {
    let store = renderer_page::asked_store();
    let sources = [("location.href", "https://a.test/"), ("window.name", "")];
    let visit = Visit {
        is_plain: true,
        ..Visit::of(&sources)
    };
    let markup = "<!doctype html><iframe src=/frame></iframe>";
    let mut page = Explorer::new(&store, markup, &visit);
    runs(&mut page);
    let asks = page.asks();
    let [first] = &asks[..] else {
        panic!("{asks:?}");
    };
    let window = first.sent.frame.as_ref().expect("a frame's").window;
    page.came(first.number, answered(5.0));
    page.clock(50.0);
    runs(&mut page);
    let goes = Input::FrameGoes {
        window,
        number: 7,
        is_first: false,
    };
    page.does(60.0, goes);
    page.clock(100.0);
    runs(&mut page);
    let next: Vec<_> = page.asks().iter().map(|ask| ask.sent.clone()).collect();
    let next: Vec<_> = next
        .iter()
        .map(|sent| (&sent.address[..], sent.frame.as_ref().map(|of| of.goes)))
        .collect();
    assert_eq!(next, [("", Some(7))]);
}
