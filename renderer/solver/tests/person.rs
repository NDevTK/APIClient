//! What the person does to the visit comes to the page at its moment, however far the page is and whatever it waits for.

use renderer_solver::{Answer, Came, Explorer, Input, Reply, Visit, Waits, Window};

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
    Came::Answer {
        answer: Answer::Reply(Reply {
            status: 200,
            ..Reply::default()
        }),
        took: 30.0,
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
    page.does(25.0, wide(600));
    page.clock(29.0);
    // A server that has not answered holds no timer up.
    let Waits::Time(frame) = runs(&mut page) else {
        panic!("a frame is due");
    };
    assert_eq!((frame.floor(), page.visit_at()), (33.0, 29.0));
    page.came(0, answer());
    page.clock(59.0);
    assert_eq!(runs(&mut page), Waits::Time(60.0));
    page.clock(500.0);
    assert_eq!(runs(&mut page), Waits::Nothing);
    // The page has nothing left to do, and stands yet.
    page.does(1000.0, wide(700));
    page.clock(2000.0);
    assert_eq!(runs(&mut page), Waits::Nothing);
    // What is said late comes late.
    page.does(1010.0, wide(800));
    assert_eq!(runs(&mut page), Waits::Nothing);
    let printed = &page.ended.last().expect("it rested").printed;
    let expected = [
        "500 16", "timer", "answer", "600 33", "last", "700 1016", "800 1033",
    ];
    assert_eq!(printed[..], expected);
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
    page.came(0, answer());
    page.clock(500.0);
    assert_eq!(runs(&mut page), Waits::Nothing);
    let printed = &page.ended.last().expect("it rested").printed;
    assert_eq!(printed[..], ["500"]);
}
