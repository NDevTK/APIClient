//! What a page is given when it opens and what it says to who shows it. The order and the texts are those of the standards that each
//! part names; `page/tests/cases` has what Chrome does within a page.

use renderer_base::Work;
use renderer_heap::{Value, World};
use renderer_html::Parser;
use renderer_js::interpret;
use renderer_page::{Aim, Area, Entry, Happened, How, Leaves, Pages, Rest, Visit};

const ADDRESS: &str = "https://a.test/one/page?q=1#f";

/// What came of a page.
#[derive(Debug, Default)]
struct Came {
    printed: Vec<String>,
    happened: Vec<Happened>,
    /// The method and address of each navigation with what else it says, or how far it goes in the history.
    left: Vec<Result<(String, Aim), i32>>,
}

/// Opens the page and gives it `goes`, one after the other, as buttons of who shows it that go so far in the history.
fn run(visit: &Visit<'_>, script: &str, goes: &[i32]) -> Came {
    let store = renderer_page::store();
    let mut pages = Pages::new(&store);
    pages.notes = true;
    let mut world = World::new(&renderer_page::heap(1 << 30));
    pages.open(&mut world, visit);
    let parser = Pages::parser(&world);
    let markup = Value::name(store.name(script).0);
    Parser::feed(&mut world.mem, parser, markup);
    Parser::close(&mut world.mem, parser);
    let mut came = Came::default();
    let mut goes = goes.iter();
    loop {
        let rest = pages.run(&mut world, &mut Work::new(1 << 20));
        came.happened.extend(pages.happened(&mut world));
        match rest {
            Rest::Quantum | Rest::Script(interpret::Rest::Quantum) | Rest::Waits { .. } => {}
            Rest::Script(interpret::Rest::Missing(code)) => {
                renderer_js::make(&store, code, u32::MAX).expect("built")
            }
            Rest::Script(interpret::Rest::Read { text, entry }) => {
                renderer_js::read(&store, &mut world, text, entry, u32::MAX).expect("built")
            }
            Rest::Script(interpret::Rest::Pattern(id)) => {
                renderer_js::pattern::make(&store, id, u32::MAX >> 1)
            }
            Rest::Leaves(Leaves::To(asked)) => {
                let sent = pages.sent(&world, asked);
                let aim = pages.aim(&world, asked);
                came.left
                    .push(Ok((format!("{} {}", sent.method, sent.address), aim)));
            }
            Rest::Leaves(Leaves::Reload) => came.left.push(Err(0)),
            Rest::Leaves(Leaves::Go(delta)) => came.left.push(Err(delta)),
            Rest::Done => match goes.next() {
                Some(delta) => pages.go(&mut world, *delta),
                None => break,
            },
            rest => panic!("{rest:?}"),
        }
    }
    assert_eq!(pages.threw(), [""; 0]);
    came.printed = std::mem::take(&mut pages.interpreter.printed);
    came
}

fn plain<'a>(sources: &'a [(&'a str, &'a str)]) -> Visit<'a> {
    Visit {
        is_plain: true,
        ..Visit::of(sources)
    }
}

#[test]
fn a_visit_finds_what_it_is_given_and_nothing_of_it_is_unknown() {
    let sources = [
        ("location.href", ADDRESS),
        ("window.name", "n"),
        ("document.referrer", "https://b.test/"),
    ];
    let visit = Visit {
        cookies: &["a=1", "b=2; Path=/one; Domain=a.test"],
        local: &[("k", "v")],
        session: &[("s", "t")],
        time: Some(5000.0),
        entry: Entry {
            before: 2,
            behind: 1,
            ..Entry::default()
        },
        ..plain(&sources)
    };
    // Every question would be a rest of its own, which `run` has no answer for.
    let script = "<script>if (location.hash === '#f' && name.length < 9) { print(document.cookie, localStorage.k, sessionStorage.getItem('s')); }
        print(localStorage.getItem('none'), document.referrer, Date.now(), history.length, history.state);
        document.cookie = 'b=3; path=/one; domain=a.test'; document.cookie = 'a=9; max-age=0'; print(document.cookie);</script>";
    let found = run(&visit, script, &[]).printed;
    // RFC 6265bis §5.8.3 step 2.1: the longer path is the first, and `a` has that of the page's directory.
    let expected = ["a=1; b=2 v t", "null https://b.test/ 5000 4 null", "b=3"];
    assert_eq!(found, expected);
}

#[test]
fn what_a_page_does_is_noted_in_its_order() {
    let sources = [("location.href", ADDRESS)];
    let script = "<title> a\n b </title><a id=l href='#h'></a><script>document.cookie = 'c=\u{e9}; path=/'; localStorage.x = 1; localStorage.removeItem('x'); localStorage.removeItem('x');
        sessionStorage.setItem('y', ''); sessionStorage.clear(); history.pushState(null, '', 'two'); history.replaceState([1], ''); document.getElementById('l').click();
        onload = function () { history.back(); setTimeout(function () { document.title = 'c'; }, 5); };</script>";
    let entry = |address: &str, state: &[u8], how| Happened::Entry {
        address: format!("https://a.test/one/{address}"),
        state: state.to_owned(),
        how,
    };
    let stored = |kind, key: Option<&str>, value: Option<&str>| Happened::Stored {
        kind,
        key: key.map(str::to_owned),
        value: value.map(str::to_owned),
    };
    let came = run(&plain(&sources), script, &[-1, 5, 2]);
    let all = came.happened;
    let Some(Happened::Entry { state, .. }) = all.get(7) else {
        panic!("{all:?}");
    };
    let expected = [
        Happened::Cookie("c=\u{e9}; path=/".to_owned()),
        stored(Area::Local, Some("x"), Some("1")),
        stored(Area::Local, Some("x"), None),
        stored(Area::Session, Some("y"), Some("")),
        stored(Area::Session, None, None),
        entry("two", &[2], How::Pushed),
        Happened::Title("a b".to_owned()),
        entry("two", state, How::Replaced),
        entry("two#h", &[2], How::Pushed),
        Happened::ContentLoaded,
        Happened::Loaded,
        entry("two", state, How::Went(-1)),
        Happened::Title("c".to_owned()),
        entry("page?q=1#f", &[2], How::Went(-1)),
        entry("two#h", &[2], How::Went(2)),
    ];
    let sorted = |all: &[Happened]| {
        let is_title = |of: &&Happened| matches!(of, Happened::Title(_));
        let (titles, others): (Vec<_>, Vec<_>) = all.iter().partition(is_title);
        format!("{titles:#?}\n{others:#?}")
    };
    assert_eq!(sorted(&all), sorted(&expected));
    assert_eq!(came.left, []);
}

/// HTML §7.4.6.2: the state that an entry kept is the one that the document finds that the entry brings back.
#[test]
fn a_state_goes_through_its_bytes() {
    let sources = [("location.href", ADDRESS)];
    let script = "<script>var o = { a: [1, , 'x\\ud800', -0, NaN], m: new Map([[1, { k: null }], ['s', new Set([true, undefined])]]), d: new Date(5), r: /a+/gi, big: -(2n ** 70n), t: new Object('t'), e: new RangeError('why'), x: new DOMException('m', 'AbortError') };
        o.self = o; o.a.more = o.m; o.a.length = 9; history.replaceState(o, '');</script>";
    let came = run(&plain(&sources), script, &[]);
    let Some(Happened::Entry { state, .. }) = came.happened.first() else {
        panic!("{:?}", came.happened);
    };
    let visit = Visit {
        entry: Entry {
            state,
            ..Entry::default()
        },
        ..plain(&sources)
    };
    let script = "<script>var o = history.state; print(o === history.state, o.self === o, o.a.more === o.m, o.a.length, 1 in o.a, o.a[2].charCodeAt(1), Object.is(o.a[3], -0), o.a[4]);
        print(o.m.get(1).k, Array.from(o.m.get('s')).join(), +o.d, o.r, o.r.exec('baa')[0], o.big, typeof o.t, o.t + '', o.e instanceof RangeError, o.e.message, o.x.name, o.x.code, Object.keys(o).join());</script>";
    let found = run(&visit, script, &[]).printed;
    let expected = [
        "true true true 9 false 55296 true NaN",
        "null true, 5 /a+/gi aa -1180591620717411303424 object t true why AbortError 20 a,m,d,r,big,t,e,x,self",
    ];
    assert_eq!(found, expected);
    for end in (0..state.len()).step_by(17) {
        let state = &state[..end];
        let visit = Visit {
            entry: Entry {
                state,
                ..Entry::default()
            },
            ..plain(&sources)
        };
        let found = run(&visit, "<script>print(history.state)</script>", &[]).printed;
        assert_eq!(found, ["null"], "of {end} bytes alone");
    }
}

/// HTML §7.4.2.2 "navigate", §7.4.3 "reload" and §7.4.4.3: what is not of this document is for who shows the page.
#[test]
fn what_leaves_the_page_is_told() {
    let sources = [("location.href", ADDRESS), ("window.name", "mine")];
    let visit = Visit {
        entry: Entry {
            before: 1,
            behind: 1,
            ..Entry::default()
        },
        ..plain(&sources)
    };
    let script = "<a id=a href='../x' target=other rel='noopener NOREFERRER'></a><a id=b href=y referrerpolicy=origin target=MINE></a><a id=c href=z target=_Blank download=f></a><a id=d href=y target=mine></a>
        <script>location = 'n'; location.replace('/r'); location.reload(); history.back(); history.go(9);
        'abcd'.split('').forEach(function (id) { document.getElementById(id).click(); });
        document.getElementById('d').dispatchEvent(new MouseEvent('click', { ctrlKey: true })); location.hash = 'g'; history.go(0); print('goes on');</script>";
    let came = run(&visit, script, &[-1, -2, 1, 1]);
    let to = |address: &str, aim: Aim| Ok((format!("GET https://a.test/{address}"), aim));
    let window = |window: &str| Aim {
        window: window.to_owned(),
        ..Aim::default()
    };
    let expected = [
        // HTML §7.2.4: a document that is still loading is not kept.
        to(
            "one/n",
            Aim {
                replaces: true,
                ..Aim::default()
            },
        ),
        to(
            "r",
            Aim {
                replaces: true,
                ..Aim::default()
            },
        ),
        to(
            "x",
            Aim {
                is_alone: true,
                policy: "no-referrer".to_owned(),
                ..window("other")
            },
        ),
        to(
            "one/y",
            Aim {
                policy: "origin".to_owned(),
                ..window("MINE")
            },
        ),
        to(
            "one/z",
            Aim {
                is_alone: true,
                download: Some("f".to_owned()),
                ..window("_blank")
            },
        ),
        to("one/y", Aim::default()),
        to(
            "one/y",
            Aim {
                is_alone: true,
                ..window("_blank")
            },
        ),
        Err(0),
        Err(0),
        // The script's way back, and those that the buttons ask for: a step of two on either side leads to nothing.
        Err(-1),
        Err(-1),
        Err(1),
        Err(1),
    ];
    let (mut left, mut wanted) = (came.left, expected.to_vec());
    let key = |of: &Result<(String, Aim), i32>| format!("{of:?}");
    left.sort_by_key(key);
    wanted.sort_by_key(key);
    assert_eq!(left, wanted);
    assert_eq!(came.printed, ["goes on"]);
}
