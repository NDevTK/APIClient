//! What a page is given when it opens and what it says to who shows it. The order and the texts are those of the standards that each
//! part names; `page/tests/cases` has what Chrome does within a page.

use renderer_base::Work;
use renderer_heap::{Value, World};
use renderer_html::Parser;
use renderer_js::interpret;
use renderer_js::store::Store;
use renderer_page::others::{Does, Entered, To};
use renderer_page::{
    Aim, Area, Around, Became, Changed, Disposition, Entry, Flags, Goes, Happened, How, Inherited,
    Leaves, Navigated, NavigationType, Pages, Rest, Sizes, TextPiece, Timing, Visit,
};

const ADDRESS: &str = "https://a.test/one/page?q=1#f";

/// What came of a page.
#[derive(Debug, Default)]
struct Came {
    printed: Vec<String>,
    happened: Vec<Happened>,
    /// The method and address of each navigation with what else it says, or how far it goes in the history.
    left: Vec<Result<(String, Aim), i32>>,
}

/// Gives the page its document.
fn feed(world: &mut World, store: &Store, markup: &str) {
    let parser = Pages::parser(world);
    let markup = Value::name(store.name(markup).0);
    Parser::feed(&mut world.mem, parser, markup);
    Parser::close(&mut world.mem, parser);
}

/// Does what a page rests for that nobody outside of it says anything about.
fn goes_on(store: &Store, world: &mut World, rest: Rest) {
    match rest {
        Rest::Quantum | Rest::Script(interpret::Rest::Quantum) | Rest::Waits { .. } => {}
        Rest::Script(interpret::Rest::Missing(code)) => {
            renderer_js::make(store, code, u32::MAX).expect("built")
        }
        Rest::Script(interpret::Rest::Read { text, entry, .. }) => {
            renderer_js::read(store, world, text, entry, u32::MAX).expect("built")
        }
        Rest::Script(interpret::Rest::Pattern(id)) => {
            renderer_js::pattern::make(store, id, u32::MAX >> 1)
        }
        Rest::Full | Rest::Script(interpret::Rest::Full) => world.collect(),
        rest => panic!("{rest:?}"),
    }
}

/// The entries of the page as who shows it knows them: the address and the states of each, and at which it is.
struct Known {
    all: Vec<(String, Vec<u8>)>,
    at: usize,
}

impl Known {
    fn notes(&mut self, what: &Happened) {
        let Happened::Entry {
            address,
            state,
            how,
        } = what
        else {
            return;
        };
        match how {
            How::Pushed => {
                self.at += 1;
                self.all.truncate(self.at);
                self.all.push(Default::default());
            }
            How::Replaced => {}
            How::Went(delta) => self.at = self.at.strict_add_signed(*delta as isize),
        }
        self.all[self.at] = (address.clone(), state.clone());
    }

    fn goes(&self, delta: i32) -> Goes {
        let (address, state) = self.all[self.at.strict_add_signed(delta as isize)].clone();
        Goes::Within {
            window: 0,
            delta,
            address,
            state,
            at: self.at.strict_add_signed(delta as isize) as u32,
        }
    }
}

/// Opens the page and gives it `goes`, one after the other, as buttons of who shows it that go so far in the history.
fn run(visit: &Visit<'_>, script: &str, goes: &[i32]) -> Came {
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    pages.notes = true;
    let mut world = World::new(&renderer_page::heap(1 << 30));
    pages.open(&mut world, visit);
    feed(&mut world, &store, script);
    let mut came = Came::default();
    let mut known = Known {
        all: vec![Default::default()],
        at: 0,
    };
    let mut goes = goes.iter();
    loop {
        let rest = pages.run(&mut world, &mut Work::new(1 << 20));
        let noted = pages.happened(&mut world);
        let noted = noted.into_iter().map(|of| of.what);
        came.happened
            .extend(noted.inspect(|what| known.notes(what)));
        match rest {
            Rest::Leaves(Leaves::To(asked)) => {
                let sent = pages.sent(&world, asked);
                let aim = pages.aim(&world, asked);
                came.left
                    .push(Ok((format!("{} {}", sent.method, sent.address), aim)));
            }
            Rest::Leaves(Leaves::Reload(_)) => came.left.push(Err(0)),
            Rest::Leaves(Leaves::Go(_, delta)) => came.left.push(Err(delta)),
            Rest::Done => match goes.next() {
                Some(delta) => {
                    pages.changed(&mut world, &Changed::Goes(&known.goes(*delta)));
                }
                None => break,
            },
            rest => goes_on(&store, &mut world, rest),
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
        print('k' in localStorage, 'none' in localStorage, localStorage.none, localStorage.getItem('none'), document.referrer, Date.now(), history.length, history.state);
        document.cookie = 'b=3; path=/one; domain=a.test'; document.cookie = 'a=9; max-age=0'; print(document.cookie);</script>";
    let found = run(&visit, script, &[]).printed;
    // RFC 6265bis §5.8.3 step 2.1: the longer path is the first, and `a` has that of the page's directory.
    let expected = [
        "a=1; b=2 v t",
        "true false undefined null https://b.test/ 5000 4 null",
        "b=3",
    ];
    assert_eq!(found, expected);
}

/// The time of a page begins with the navigation to it, and what is said of its request is counted from a tenth of a millisecond behind that. The metrics of its server are
/// those that Chrome 159 reads of the same header.
#[test]
fn a_page_has_the_times_of_its_request() {
    let sources = [("location.href", "https://a.test/#b"), ("window.name", "")];
    let server = r#"a;dur=1.5;desc=x, b;desc="q\"z";dur=y;dur=3, c d;dur=2,,e;x;dur=4"#;
    let timing = Timing {
        redirects: 2,
        redirect: [10.0, 40.0],
        fetch: 40.0,
        lookup: [41.0, 45.25],
        connect: [45.25, 60.0],
        secure: 50.0,
        request: 61.0,
        response: 100.0,
        head: 100.0,
        protocol: "h2".to_owned(),
        server: server.to_owned(),
        ..Timing::default()
    };
    let visit = Visit {
        time: Some(1e6),
        status: 201,
        by: Navigated {
            lead: 120.5,
            how: NavigationType::Reloads,
            timing: Some(&timing),
        },
        ..plain(&sources)
    };
    let came = run(
        &visit,
        "<script>
        const [nav] = performance.getEntriesByType('navigation'), { timing, navigation } = performance;
        print(performance.timeOrigin, performance.now(), nav.name);
        print(nav.type, nav.redirectCount, nav.responseStatus, nav.nextHopProtocol, nav.contentType, nav.deliveryType === '', nav.transferSize);
        print(['redirectStart', 'redirectEnd', 'fetchStart', 'domainLookupEnd', 'secureConnectionStart', 'connectEnd', 'requestStart', 'responseStart',
          'firstInterimResponseStart', 'finalResponseHeadersStart'].map((of) => nav[of]).join());
        print(navigation.type, navigation.redirectCount, timing.navigationStart, timing.redirectStart, timing.domLoading, timing.unloadEventStart);
        print(JSON.stringify(nav.serverTiming));
        </script>",
        &[],
    );
    let expected = [
        "999879.5 120.5 https://a.test/#b",
        "reload 2 201 h2 text/html true 300",
        "10.1,40.1,40.1,45.3,50.1,60.1,61.1,100.1,0,100.1",
        "1 2 999879 999889 1000000 0",
        r#"[{"name":"a","duration":1.5,"description":"x"},{"name":"b","duration":0,"description":"q\"z"},{"name":"c","duration":2,"description":""}]"#,
    ];
    assert_eq!(came.printed[..], expected);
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
    let came = run(&plain(&sources), script, &[-1, 2]);
    let all = came.happened;
    let Some(Happened::Entry { state, .. }) = all.get(7) else {
        panic!("{all:?}");
    };
    let null = all.iter().find_map(|of| match of {
        Happened::Entry { state, .. } => Some(state),
        _ => None,
    });
    let null = null.expect("an entry was told of");
    let expected = [
        Happened::Cookie("c=\u{e9}; path=/".to_owned()),
        stored(Area::Local, Some("x"), Some("1")),
        stored(Area::Local, Some("x"), None),
        stored(Area::Session, Some("y"), Some("")),
        stored(Area::Session, None, None),
        entry("two", null, How::Pushed),
        Happened::Title("a b".to_owned()),
        entry("two", state, How::Replaced),
        entry("two#h", null, How::Pushed),
        Happened::ContentLoaded,
        Happened::Loaded,
        entry("two", state, How::Went(-1)),
        Happened::Title("c".to_owned()),
        entry("page?q=1#f", null, How::Went(-1)),
        entry("two#h", null, How::Went(2)),
    ];
    let icon = |of: &&Happened| matches!(of, Happened::Icon(_));
    let icons: Vec<_> = all.iter().filter(icon).collect();
    let expected_icon = Happened::Icon("https://a.test/favicon.ico".to_owned());
    assert_eq!(icons, [&expected_icon]);
    let all: Vec<_> = all.iter().filter(|of| !icon(of)).cloned().collect();
    let sorted = |all: &[Happened]| {
        let is_title = |of: &&Happened| matches!(of, Happened::Title(_));
        let (titles, others): (Vec<_>, Vec<_>) = all.iter().partition(is_title);
        format!("{titles:#?}\n{others:#?}")
    };
    assert_eq!(sorted(&all), sorted(&expected));
    assert_eq!(came.left, []);
}

#[test]
fn the_icon_is_the_one_that_fits_best() {
    let sources = [("location.href", ADDRESS)];
    let icons = |head: &str| -> Vec<String> {
        let all = run(&plain(&sources), head, &[]).happened.into_iter();
        let icon = |of| match of {
            Happened::Icon(address) => Some(address.replace("https://a.test/one/", "")),
            _ => None,
        };
        all.filter_map(icon).collect()
    };
    let link = |rest: &str| format!("<link rel=icon {rest}>");
    let all = [
        link("href=a sizes=16x16"),
        link("href=b sizes='192x192 48x48'"),
        link("href=c sizes=64x64"),
        link("href=d"),
        link("href=e sizes=any type=image/zz"),
        link("href=f sizes=any media=print"),
    ];
    assert_eq!(icons(&all.concat()), ["b"]);
    assert_eq!(icons(&(link("href=a") + &link("href=b"))), ["b"]);
    assert_eq!(icons(&(link("href=a") + "<body>" + &link("href=b"))), ["a"]);
    let script =
        "<script>setTimeout(() => { document.querySelector('link').href = 'x'; }, 5)</script>";
    assert_eq!(icons(&(link("href=a") + script)), ["a", "x"]);
}

/// HTML §7.4.1.1: the key, the ID and the navigation API state of an entry come back with it.
#[test]
fn an_entry_keeps_its_names_through_its_bytes() {
    let sources = [("location.href", ADDRESS)];
    let print = "var e = navigation.currentEntry; print(e.key, e.id, JSON.stringify(e.getState()), JSON.stringify(history.state));";
    let script = format!(
        "<script>history.replaceState(1, ''); navigation.updateCurrentEntry({{ state: {{ a: [2] }} }}); {print}</script>"
    );
    let came = run(&plain(&sources), &script, &[]);
    let mut entries = came.happened.iter().filter_map(|of| match of {
        Happened::Entry { state, .. } => Some(state),
        _ => None,
    });
    let state = entries.next_back().expect("it was told of its names");
    let visit = Visit {
        entry: Entry {
            state,
            ..Entry::default()
        },
        ..plain(&sources)
    };
    assert!(
        came.printed[0].ends_with(r#" {"a":[2]} 1"#),
        "{:?}",
        came.printed
    );
    let found = run(&visit, &format!("<script>{print}</script>"), &[]);
    assert_eq!(found.printed, came.printed);
}

/// HTML §7.4.6.2: the state that an entry kept is the one that the document finds that the entry brings back.
#[test]
fn a_state_goes_through_its_bytes() {
    let sources = [("location.href", ADDRESS)];
    let script = "<script>var o = { a: [1, , 'x\\ud800', -0, NaN], m: new Map([[1, { k: null }], ['s', new Set([true, undefined])]]), d: new Date(5), r: /a+/gi, big: -(2n ** 70n), t: new Object('t'), e: new RangeError('why'), x: new DOMException('m', 'AbortError') };
        o.self = o; o.a.more = o.m; o.a.length = 9;
        o.e.cause = o; o.w = new Uint16Array([1, 2, 513]).subarray(1); o.same = new DataView(o.w.buffer, 1, 3); o.left = new Uint8Array(new ArrayBuffer(2, { maxByteLength: 9 }));
        o.i = new ImageData(new Uint8ClampedArray([1, 2, 3, 4, 5, 6, 7, 8]), 2); o.b = new Blob(['a\\u00e9'], { type: 'text/x' }); o.f = new File(['b'], 'n\\u0100', { lastModified: 7 });
        o.bytes = o.i.data; o.none = new ArrayBuffer(0);
        history.replaceState(o, '');</script>";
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
        print(o.m.get(1).k, Array.from(o.m.get('s')).join(), +o.d, o.r, o.r.exec('baa')[0], o.big, typeof o.t, o.t + '', o.e instanceof RangeError, o.e.message, o.x.name, o.x.code, Object.keys(o).join());
        print(o.e.cause === o, o.w.join(), o.w.byteOffset, o.same.buffer === o.w.buffer, o.same.getUint8(1), o.same.byteLength, o.left.length, o.left.buffer.maxByteLength, o.none.byteLength);
        print(o.i.width, o.i.height, o.i.data.join(), o.bytes.length, o.b.size, o.b.type, o.b instanceof File, o.f.name === 'n\\u0100', o.f.lastModified);
        o.left.buffer.resize(5); print(o.left.length); o.f.text().then(print);</script>";
    let found = run(&visit, script, &[]).printed;
    let expected = [
        "true true true 9 false 55296 true NaN",
        "null true, 5 /a+/gi aa -1180591620717411303424 object t true why AbortError 20 a,m,d,r,big,t,e,x,self,w,same,left,i,b,f,bytes,none",
        "true 2,513 2 true 2 3 2 9 0",
        "2 1 1,2,3,4,5,6,7,8 8 3 text/x false true 7",
        "5",
        "b",
    ];
    assert_eq!(found, expected);
    for end in (0..state.len()).step_by(23) {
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
    let came = run(&visit, script, &[]);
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
                stands: Disposition::Behind,
                ..window("_blank")
            },
        ),
        Err(0),
        Err(0),
        // A step of nine leads to nothing.
        Err(-1),
    ];
    let (mut left, mut wanted) = (came.left, expected.to_vec());
    let key = |of: &Result<(String, Aim), i32>| format!("{of:?}");
    left.sort_by_key(key);
    wanted.sort_by_key(key);
    assert_eq!(left, wanted);
    assert_eq!(came.printed, ["goes on"]);
}

/// What comes from outside while a page runs: HTML §12.2.1 "broadcast", and the cookies as their store has them.
#[test]
fn a_page_hears_what_changed_outside() {
    let sources = [("location.href", ADDRESS)];
    let visit = Visit {
        cookies: &["a=1"],
        local: &[("k", "v"), ("gone", "x")],
        seed: Some(7),
        secret: Some([1, 2, 3, 4]),
        ..plain(&sources)
    };
    let script = "<script>addEventListener('storage', function (event) { print(event.key, event.oldValue, event.newValue, event.url, event.storageArea === localStorage, event.isTrusted, localStorage.length); });
        document.cookie = 'b=2'; document.cookie = 'd=4'; localStorage.mine = 1; onload = function () { print(document.cookie, localStorage.length); setTimeout(function () { print(document.cookie, localStorage.k, localStorage.mine); }, 1000); };</script>";
    let stored = |key, value, by| Changed::Stored {
        window: 0,
        kind: Area::Local,
        key,
        value,
        by,
    };
    let all = ["c=3".to_string()];
    let other = Some("https://a.test/other");
    let changes = [
        Changed::Cookies {
            window: 0,
            all: &all,
            written: 1,
        },
        stored(Some("k"), Some("new"), other),
        stored(Some("mine"), Some("refused"), None),
        stored(Some("gone"), None, other),
        stored(None, None, Some("https://a.test/last")),
    ];
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    let mut world = World::new(&renderer_page::heap(1 << 30));
    pages.open(&mut world, &visit);
    feed(&mut world, &store, script);
    let mut changes = Some(changes);
    loop {
        let rest = pages.run(&mut world, &mut Work::new(1 << 20));
        match rest {
            Rest::Waits { .. } if changes.is_some() => {
                for change in changes.take().into_iter().flatten() {
                    pages.changed(&mut world, &change);
                }
            }
            Rest::Done => break,
            rest => goes_on(&store, &mut world, rest),
        }
    }
    let expected = [
        "a=1; b=2; d=4 3",
        "k v new https://a.test/other true true 0",
        "gone x null https://a.test/other true true 0",
        "null null null https://a.test/last true true 0",
        "c=3; d=4 undefined undefined",
    ];
    assert_eq!(pages.interpreter.printed, expected);
}

/// HTML §7.5.9 Unloading documents, with Chrome 159's order of the last two events.
#[test]
fn a_page_is_asked_before_it_goes() {
    let sources = [("location.href", ADDRESS)];
    let run = |script: &str| {
        let store = renderer_page::asked_store();
        let mut pages = Pages::new(&store);
        pages.notes = true;
        let mut world = World::new(&renderer_page::heap(1 << 30));
        pages.open(&mut world, &plain(&sources));
        feed(&mut world, &store, script);
        // Nobody is asked before they did something in the page.
        let mut asks = Vec::new();
        loop {
            match pages.run(&mut world, &mut Work::new(1 << 20)) {
                Rest::Done => {
                    let said = pages.happened(&mut world).into_iter();
                    asks.extend(said.filter_map(|of| match of.what {
                        Happened::MayLeave(is_asked) => Some(is_asked),
                        _ => None,
                    }));
                    if asks.len() == 2 {
                        pages.hides(&mut world);
                        continue;
                    }
                    if asks.len() == 1 {
                        pages.interpreter.printed.clear();
                        pages.changed(&mut world, &Changed::Touched);
                    }
                    pages.changed(&mut world, &Changed::AsksToLeave(0));
                }
                Rest::Left => break,
                rest => goes_on(&store, &mut world, rest),
            }
        }
        assert_eq!(pages.run(&mut world, &mut Work::new(1 << 20)), Rest::Left);
        assert!(!asks[0]);
        (asks[1], std::mem::take(&mut pages.interpreter.printed))
    };
    let hears = "<script>['beforeunload', 'pagehide', 'unload'].forEach(function (kind) { addEventListener(kind, function (event) { print(kind, event.target === document, event.constructor.name, event.cancelable, event.returnValue === '', document.visibilityState); Promise.resolve().then(function () { print('a job'); }); }); });
        document.addEventListener('visibilitychange', function () { print('visibilitychange', document.visibilityState, document.hidden); });";
    let expected = [
        "beforeunload true BeforeUnloadEvent true true visible",
        "a job",
        "pagehide true PageTransitionEvent true false visible",
        "a job",
        "visibilitychange hidden true",
    ];
    let (asks, printed) = run(&format!("{hears}</script>"));
    assert_eq!(
        (asks, &printed[..]),
        (false, &expected.map(str::to_owned)[..])
    );
    for (script, expected) in [
        ("onbeforeunload = function () { return 'text'; }", true),
        ("onbeforeunload = function () { return null; }", false),
        ("onbeforeunload = function () { return ''; }", true),
        ("onbeforeunload = function () { return false; }", true),
        (
            "onbeforeunload = function (event) { event.returnValue = 'x'; }",
            true,
        ),
        (
            "addEventListener('beforeunload', function (event) { event.preventDefault(); })",
            true,
        ),
        (
            "addEventListener('beforeunload', function () { return 'x'; })",
            false,
        ),
        ("onbeforeunload = function () { throw 1; }", false),
        (
            "document.documentElement.append(document.createElement('iframe')); frames[0].onbeforeunload = function () { return 'x'; }",
            true,
        ),
        (
            "var f = document.createElement('iframe'); f.sandbox = 'allow-same-origin allow-scripts'; document.documentElement.append(f); frames[0].onbeforeunload = function () { return 'x'; }",
            false,
        ),
        (
            "var f = document.createElement('iframe'); f.sandbox = 'allow-same-origin allow-modals'; document.documentElement.append(f); frames[0].addEventListener('beforeunload', function (e) { e.preventDefault(); })",
            true,
        ),
        // Nothing is said by a dialog then.
        (
            "onbeforeunload = function () { return confirm('?') ? 'x' : undefined; }",
            false,
        ),
    ] {
        assert_eq!(
            run(&format!("<script>{script}</script>")).0,
            expected,
            "{script}"
        );
    }
}

/// CSSOM View §4 `moveTo()` and the others, as Chrome 159: a script reads what it asked for at once, and then what became of it. A tab stays.
#[test]
fn a_popup_goes_where_a_script_has_it_and_a_tab_stays() {
    let sources = [("location.href", ADDRESS)];
    let visit = Visit {
        opens_freely: true,
        ..plain(&sources)
    };
    let script = "<script>
        const has = (of) => [of.innerWidth, of.innerHeight, of.outerWidth, of.outerHeight, of.screenX, of.screenTop, of.toolbar.visible].join();
        const small = open('', '', 'width=300,height=200,left=40,top=30');
        print(has(small)); small.onresize = () => print('resized', has(small));
        const later = () => new Promise((then) => setTimeout(then, 40));
        (async () => {
            for (const [name, ...given] of [['moveTo', 100, 120], ['moveBy', 10, -20], ['moveTo', 5000, 5000], ['resizeTo', 400, 300.9], ['resizeTo', 10, 10], ['resizeBy', 50, 20]]) {
                small[name](...given); print(name, has(small)); await later(); print(has(small));
            }
            resizeTo(500, 400); moveTo(5, 6); print(has(window)); await later(); print(has(window));
        })();
    </script>";
    let printed = run(&visit, script, &[]).printed;
    assert_eq!(
        printed,
        [
            "300,200,300,234,40,30,false",
            "moveTo 300,200,300,234,100,120,false",
            "300,200,300,234,100,120,false",
            "moveBy 300,200,300,234,110,100,false",
            "300,200,300,234,110,100,false",
            "moveTo 300,200,300,234,1620,846,false",
            "300,200,300,234,1620,846,false",
            "resizeTo 300,200,400,300,1520,780,false",
            "resized 400,266,400,300,1520,780,false",
            "400,266,400,300,1520,780,false",
            "resizeTo 400,266,100,100,1520,780,false",
            "resized 180,66,180,100,1520,780,false",
            "180,66,180,100,1520,780,false",
            "resizeBy 180,66,230,120,1520,780,false",
            "resized 230,86,230,120,1520,780,false",
            "230,86,230,120,1520,780,false",
            "1280,720,500,400,5,6,true",
            "1280,720,1280,807,0,0,true",
        ]
    );
}

/// HTML §4.2.5.3 the refresh state, and `window.open()`.
#[test]
fn a_page_goes_where_its_markup_and_open_say() {
    let sources = [("location.href", ADDRESS), ("window.name", "mine")];
    let left = |markup: &str, refresh| {
        let visit = Visit {
            refresh,
            ..plain(&sources)
        };
        let came = run(&visit, markup, &[]);
        let left = came.left.into_iter().map(|left| match left {
            Ok((address, aim)) => {
                let how = if aim.replaces { "replaces " } else { "" };
                let alone = if aim.is_alone { " alone" } else { "" };
                format!("{how}{address} {}{alone}", aim.window)
                    .trim_end()
                    .to_owned()
            }
            Err(delta) => delta.to_string(),
        });
        (left.collect::<Vec<_>>(), came.printed)
    };
    let to = |markup: &str, refresh| left(markup, refresh).0;
    let there = ["replaces GET https://a.test/x"];
    assert_eq!(
        to("<meta http-equiv=Refresh content='1; url=/x'>", ""),
        there
    );
    assert_eq!(
        to(
            "<meta http-equiv=refresh content='0;/x'><meta http-equiv=refresh content='0;/y'>",
            ""
        ),
        there
    );
    assert_eq!(to("", "0; url=/x"), there);
    assert_eq!(
        to("<meta http-equiv=refresh content='0;/y'>", "5;url=/x"),
        there
    );
    let script = "<script>var m = document.createElement('meta'); m.httpEquiv = 'refresh'; m.content = '0;/x'; onload = function () { setTimeout(function () { document.head.append(m); }, 5); };</script>";
    assert_eq!(to(script, ""), there);
    assert_eq!(
        // The address has a fragment, so it is one in the document itself, as in Chrome 159.
        to("<meta http-equiv=refresh content=0>", ""),
        [""; 0]
    );
    assert_eq!(
        to(
            "<meta http-equiv=refresh content='0;javascript:print(1)'><meta name=refresh content='0;/x'>",
            ""
        ),
        [""; 0]
    );
    let script = "<script>onload = function () { setTimeout(function () { print(open('/a'), open('b', 'other', 'width=5,noopener'), open(), open('c', 'mine') === window, open('d', '_SELF') === window, closed);
        try { open('http://['); } catch (error) { print(error.name); } }, 0); };</script>";
    let (left, printed) = left(script, "");
    assert_eq!(
        left,
        [
            "GET https://a.test/a _blank",
            "GET https://a.test/one/b other alone",
            "GET about:blank _blank",
            "GET https://a.test/one/c",
            "GET https://a.test/one/d"
        ]
    );
    assert_eq!(printed, ["null null null true true false", "SyntaxError"]);
}

/// The first number that who shows the page gives a window.
const OTHERS: u32 = 1 << 31;

/// What a page knows of the documents around it is what who shows it says. The texts are Chrome 159's, of testing/wire_frames_native.mjs.
#[test]
fn a_framed_page_finds_what_is_around_it() {
    let around = Around {
        origins: &["https://b.test", "https://top.test"],
        windows: &[OTHERS, OTHERS + 1],
        sandbox: Flags::NONE,
        base: "",
        own: "",
        withheld: Inherited::default(),
        is_cross_site: true,
        opens_alone: false,
        site: "https://top.test",
    };
    let sources = [("location.href", ADDRESS)];
    let visit = |sandbox| Visit {
        within: Some(Around { sandbox, ..around }),
        ..plain(&sources)
    };
    let script = "<body onload='print(1)'><noscript><p></noscript><script>const says = f => { try { print(f()) } catch (e) { print(e.name + ': ' + e.message) } };
        says(() => [parent === self, top === self, parent === top, parent.parent === top, top.parent === top, frameElement, origin]);
        says(() => [...location.ancestorOrigins]); says(() => parent.document); says(() => top.location.href); says(() => parent.closed);
        says(() => document.cookie); says(() => localStorage.length); says(() => document.querySelector('p'));</script>";
    let blocked = |own: &str| {
        let why = "Failed to read a named property";
        let from =
            format!("Blocked a frame with origin \"{own}\" from accessing a cross-origin frame.");
        [
            format!("SecurityError: {why} 'document' from 'Window': {from}"),
            format!("SecurityError: {why} 'href' from 'Location': {from}"),
        ]
    };
    let [document, href] = blocked("https://a.test");
    let expected = [
        "false,false,false,true,true,,https://a.test",
        "https://b.test,https://top.test",
        &document,
        &href,
        "false",
        "",
        "0",
        "null",
        "1",
    ];
    assert_eq!(run(&visit(Flags::NONE), script, &[]).printed, expected);
    let [document, href] = blocked("null");
    let without = "The document is sandboxed and lacks the 'allow-same-origin' flag.";
    let expected = [
        "false,false,false,true,true,,null",
        "https://b.test,https://top.test",
        &document,
        &href,
        "false",
        &format!("SecurityError: Failed to read the 'cookie' property from 'Document': {without}"),
        &format!(
            "SecurityError: Failed to read the 'localStorage' property from 'Window': {without}"
        ),
        "null",
        "1",
    ];
    assert_eq!(
        run(&visit(Flags::of(Some("allow-scripts"))), script, &[]).printed,
        expected
    );
    assert_eq!(
        run(&visit(Flags::of(Some("allow-same-origin"))), script, &[]).printed,
        [""; 0]
    );
}

/// As Chrome 159 has it.
#[test]
fn a_page_has_a_thousand_frames_and_no_more() {
    let sources = [("location.href", ADDRESS)];
    let script = "<body><script>const all = Array.from({ length: 1002 }, () => document.createElement('iframe')); document.body.append(...all);
        print(frames.length, !!all[999].contentWindow, all[1000].contentWindow, all[1001].contentDocument);
        const inner = all[0].contentDocument.createElement('iframe'); all[0].contentDocument.body.append(inner); print(inner.contentWindow);
        all[5].remove(); document.body.append(all[1001]); print(frames.length, !!all[1001].contentWindow);</script>";
    let expected = ["1000 true null null", "null", "1000 true"];
    assert_eq!(run(&plain(&sources), script, &[]).printed, expected);
}

/// Windows of other renderers come and go, and messages with them. As Chrome 159 has it by testing/wire_frames_native.mjs.
#[test]
fn windows_of_other_renderers_are_seen_and_told_of() {
    let enters = |window, around, place, name: &str, entered| Became::Enters {
        window,
        around,
        place,
        name: name.to_owned(),
        entered,
    };
    let others = &[
        enters(OTHERS + 1, OTHERS, 0, "first", Entered::Rests),
        enters(OTHERS + 2, OTHERS, 2, "last", Entered::Rests),
        enters(OTHERS + 3, OTHERS + 2, 0, "deep", Entered::Rests),
        enters(OTHERS + 4, OTHERS + 9, 0, "nowhere", Entered::Rests),
    ];
    let around = Around {
        origins: &["https://b.test"],
        windows: &[OTHERS],
        sandbox: Flags::NONE,
        base: "",
        own: "",
        withheld: Inherited::default(),
        is_cross_site: true,
        opens_alone: false,
        site: "https://top.test",
    };
    let sources = [("location.href", ADDRESS)];
    let visit = Visit {
        within: Some(around),
        others,
        ..plain(&sources)
    };
    let script = "<iframe name=mine></iframe><script>
        print(parent.length, parent[1] === self, parent.first === parent[0], parent[2].deep === parent[2][0], parent[0].parent === parent, '3' in parent[2] ? 1 : 0);</script>";
    let refused = "SecurityError";
    let script = script.replace("'3' in parent[2] ? 1 : 0", "(() => { try { return '3' in parent[2] } catch (e) { return e.name } })()")
        + "<script>const own = document.createElement('iframe'); document.body.prepend(own); name = 'me'; own.contentWindow.name = 'its'; own.remove();
        parent.postMessage([1, 'a'], '*'); mine.eval(\"top.postMessage(2, '/')\"); parent.postMessage.call(parent[0], 3, 'https://c.test:443/x'); postMessage('here');
        try { parent.postMessage(() => 1, '*') } catch (e) { print(e.message) }</script>";
    let came = run(&visit, &script, &[]);
    let expected = [
        &format!("3 true true true true {refused}")[..],
        "Failed to execute 'postMessage' on 'Window': () => 1 could not be cloned.",
    ];
    assert_eq!(came.printed, expected);
    let mut posts = Vec::new();
    let mut windows = Vec::new();
    for what in came.happened {
        match what {
            Happened::Posts(post) => posts.push(post.to),
            Happened::Windows(of) => windows.push(of),
            _ => {}
        }
    }
    let named = |window, name: &str| Became::Named {
        window,
        name: name.to_owned(),
    };
    let expected = [
        enters(1, 0, 0, "mine", Entered::Rests),
        // Before the other in the tree, and behind it as Chrome 159 has them.
        enters(2, 0, 1, "", Entered::Script),
        named(0, "me"),
        named(2, "its"),
        Became::Leaves { window: 2 },
    ];
    assert_eq!(windows, expected);
    let expected = [
        (0, OTHERS, "*"),
        (1, OTHERS, "https://a.test"),
        (0, OTHERS + 1, "https://c.test"),
    ];
    let window = |(from, to, target): (u32, u32, &str)| To::Window {
        from,
        to,
        target: target.to_owned(),
    };
    assert_eq!(posts, expected.map(window));
}

/// A frame whose document no answer brought says so where another was there before, which is gone by that.
#[test]
fn a_frame_says_that_its_document_is_one_of_no_answer() {
    let sources = [("location.href", ADDRESS)];
    let script = "<body><script>const frame = document.createElement('iframe'); frame.srcdoc = 'one'; let count = 0;
        frame.onload = () => { if (++count === 1) frame.srcdoc = 'two'; if (count === 2) { frame.removeAttribute('srcdoc'); } };
        document.body.append(frame);</script>";
    let happened = run(&plain(&sources), script, &[]).happened.into_iter();
    let windows = happened.filter_map(|what| match what {
        Happened::Windows(of) => Some(of),
        _ => None,
    });
    let entered = Became::Enters {
        window: 1,
        around: 0,
        place: 0,
        name: String::new(),
        entered: Entered::Script,
    };
    let local = || Became::Local { window: 1 };
    assert_eq!(Vec::from_iter(windows), [entered, local(), local()]);
}

/// HTML §9.4.4 "transfer steps": a port that leaves the page takes along what waits for it, and its other end speaks to where it is.
#[test]
fn a_port_goes_to_another_renderer() {
    let around = Around {
        origins: &["https://b.test"],
        windows: &[OTHERS],
        sandbox: Flags::NONE,
        base: "",
        own: "",
        withheld: Inherited::default(),
        is_cross_site: true,
        opens_alone: false,
        site: "https://top.test",
    };
    let sources = [("location.href", ADDRESS)];
    let visit = Visit {
        within: Some(around),
        ..plain(&sources)
    };
    let script = "<script>const [a, b, c] = [1, 2, 3].map(() => new MessageChannel());
        a.port1.postMessage('early'); a.port1.postMessage(b.port1, [b.port1]); a.port1.onmessage = () => {};
        parent.postMessage({ port: a.port2 }, '*', [a.port2]); a.port1.postMessage('late');
        try { a.port1.postMessage(1, [a.port1]) } catch (e) { print(e.message) }
        try { parent.postMessage(1, '*', [a.port2]) } catch (e) { print(e.message) }
        b.port2.close(); c.port1.close(); parent.postMessage(0, '*', [c.port2]);</script>";
    let came = run(&visit, script, &[]);
    let expected = [
        "Failed to execute 'postMessage' on 'MessagePort': Port at index 0 contains the source port.",
        "Failed to execute 'postMessage' on 'Window': Port at index 0 is already neutered.",
    ];
    assert_eq!(came.printed, expected);
    let said = came.happened.into_iter().filter_map(|what| match what {
        Happened::Posts(post) => {
            let ports = post.ports.into_iter().map(|of| (of.number, of.is_new));
            let to = match post.to {
                To::Port(number) => number,
                To::Window { .. } => 0,
                to => panic!("{to:?}"),
            };
            Some(Ok((to, ports.collect::<Vec<_>>())))
        }
        Happened::Port(does) => Some(Err(does)),
        _ => None,
    });
    let to = |port, ports: &[u32]| {
        let ports = ports.iter().map(|number| (*number, true));
        Ok((port, Vec::from_iter(ports)))
    };
    let expected = [
        to(0, &[1]),
        Err(Does::Starts(1)),
        to(1, &[]),
        to(1, &[2]),
        to(1, &[]),
        Err(Does::Closes(2)),
        to(0, &[3]),
        Err(Does::Closes(3)),
    ];
    assert_eq!(Vec::from_iter(said), expected);
}

/// HTML §8.1.2 "agent clusters": the documents of one origin are in one world, wherever their frames stand, and each goes and comes by itself.
/// As Chrome 159 has it by testing/wire_clusters_native.mjs.
#[test]
fn documents_beside_each_other_are_in_one_world() {
    enum Does {
        Joins(u32, u32, &'static str),
        Retires(u32),
        GoesFar(u32),
    }
    let others = &[Became::Enters {
        window: OTHERS + 1,
        around: OTHERS,
        place: 1,
        name: "two".to_owned(),
        entered: Entered::Rests,
    }];
    let around = Around {
        origins: &["https://b.test"],
        windows: &[OTHERS],
        sandbox: Flags::NONE,
        base: "",
        own: "",
        withheld: Inherited::default(),
        is_cross_site: true,
        opens_alone: false,
        site: "https://b.test",
    };
    let sources = [("location.href", ADDRESS)];
    let visit = Visit {
        within: Some(around),
        others,
        local: &[("k", "v")],
        ..plain(&sources)
    };
    let first = "<script>mark = 'one'; const two = parent.two; localStorage.k = 'w'; seen = (w) => { try { return w.mark } catch (e) { return e.name } };
        addEventListener('pagehide', () => print('one hides')); setInterval(() => seen(two), 10);</script>";
    let second = "<script>mark = 'two'; count = 0; print(parent[0].mark, parent[0].parent === parent, parent[1] === self, localStorage.k, frameElement, parent[0].seen(parent));
        print(document.referrer, top === parent, parent[0].eval('1') === 1); parent[0].postMessage('hello'); parent[0].onmessage = (e) => print(e.data, e.source === self, e.origin);
        onload = () => print('two is loaded'); addEventListener('pagehide', () => print('two hides'));
        const looks = setInterval(() => { try { parent[0].mark; } catch { clearInterval(looks); open('', 'nobody'); print('one is far'); } }, 10);</script><iframe name=in></iframe>";
    let third = "<script>mark = 'three'; print(parent[1].mark, parent[1].two === undefined, parent[0] === self, name); onload = () => print('three is loaded');</script>";
    let does = [
        Does::Joins(OTHERS + 1, 7, second),
        Does::Retires(0),
        Does::GoesFar(0),
        Does::Joins(0, 8, third),
        Does::Retires(OTHERS + 1),
        Does::Retires(0),
    ];
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    pages.notes = true;
    let mut world = World::new(&renderer_page::heap(1 << 30));
    pages.open(&mut world, &visit);
    feed(&mut world, &store, first);
    let mut does = does.into_iter();
    let mut loaded = Vec::new();
    let mut turns = 0;
    loop {
        let rest = pages.run(&mut world, &mut Work::new(1 << 20));
        for of in pages.happened(&mut world) {
            loaded.extend((of.what == Happened::Loaded).then_some(of.document));
        }
        turns += 1;
        match rest {
            // The window that `nobody` names is a new one.
            Rest::Leaves(_) => {}
            // A timer of the page has no end, so what comes next comes behind a while.
            Rest::Waits { time: Some(_), .. } if turns % 32 != 0 => {}
            Rest::Waits { .. } | Rest::Done => match does.next() {
                Some(Does::Joins(window, number, markup)) => {
                    pages.joins(&mut world, [window, number], &visit);
                    let text = TextPiece::Text(Value::name(store.name(markup).0));
                    for text in [text, TextPiece::End(Sizes::default())] {
                        pages.feed(&mut world, number, text);
                    }
                }
                Some(Does::Retires(window)) => {
                    pages.changed(&mut world, &Changed::Retires(window));
                }
                Some(Does::GoesFar(window)) => {
                    let origin = "https://c.test".to_owned();
                    let shows = Became::Shows { window, origin };
                    pages.changed(&mut world, &Changed::Windows(&shows));
                }
                None => break,
            },
            rest => goes_on(&store, &mut world, rest),
        }
    }
    assert_eq!(pages.threw(), [""; 0]);
    let expected = [
        "one true true w null SecurityError",
        " true true",
        "hello true https://a.test",
        "two is loaded",
        "one hides",
        "one is far",
        "two true true ",
        "three is loaded",
        "two hides",
    ];
    assert_eq!(pages.interpreter.printed, expected);
    assert_eq!(loaded, [0, 7, 8]);
}

/// A script stands still for each until it is answered, and what the page does behind it comes then.
#[test]
fn the_bytes_of_a_page_are_kept_in_pieces() {
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    (pages.notes, pages.has_person) = (true, true);
    let mut world = World::new(&renderer_page::heap(1 << 30));
    let sources = [("location.href", ADDRESS)];
    pages.open(&mut world, &plain(&sources));
    let script =
        "<body><script>const all = Array(1500).fill(new Uint8Array(1024).map((_, i) => i));
        for (const [name, of] of [['a.csv', all], ['', []]]) {
            const a = document.createElement('a');
            a.href = URL.createObjectURL(new Blob(of, { type: 'text/csv' }));
            a.download = name;
            a.click();
            URL.revokeObjectURL(a.href);
        }</script>";
    feed(&mut world, &store, script);
    let mut pieces = Vec::new();
    loop {
        let rest = pages.run(&mut world, &mut Work::new(1 << 20));
        for of in pages.happened(&mut world) {
            if let Happened::Saves(piece) = of.what {
                assert!(piece.address.starts_with("blob:https://a.test/"));
                assert_eq!(piece.kind, "text/csv");
                assert!(piece.bytes.iter().enumerate().all(|(i, b)| *b == i as u8));
                let count = piece.bytes.len();
                pieces.push((piece.number, piece.name, piece.from, count, piece.whole));
            }
        }
        if rest == Rest::Done {
            break;
        }
        goes_on(&store, &mut world, rest);
    }
    let one = |from, count| (1, "a.csv".to_owned(), from, count, 1_536_000);
    let expected = [
        one(0, 1 << 20),
        one(1 << 20, 487_424),
        (2, String::new(), 0, 0, 0),
    ];
    assert_eq!(pieces, expected);
}

#[test]
fn a_dialog_is_answered_before_the_script_goes_on() {
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    (pages.notes, pages.has_person) = (true, true);
    let mut world = World::new(&renderer_page::heap(1 << 30));
    let sources = [("location.href", ADDRESS)];
    pages.open(&mut world, &plain(&sources));
    let script = "<script>setTimeout(() => print('a task'), 0);
        print(alert('one'), confirm(2), confirm(), prompt('three', 'x'), prompt(), prompt('', 'y'));</script>";
    feed(&mut world, &store, script);
    let answers = [
        (true, ""),
        (true, ""),
        (false, ""),
        (true, "z"),
        (false, "w"),
        (true, ""),
    ];
    let (mut asked, mut stood) = (Vec::new(), 0);
    loop {
        let rest = pages.run(&mut world, &mut Work::new(1 << 20));
        for of in pages.happened(&mut world) {
            if let Happened::Asks {
                number,
                kind,
                said,
                first,
            } = of.what
            {
                asked.push((number, format!("{kind:?} {said} {first}")));
            }
        }
        if rest == Rest::Done {
            break;
        }
        // It stands there for a while, and one that is over is answered by nobody.
        stood += 1;
        if let Some((number, _)) = asked.last()
            && stood % 5 == 0
        {
            pages.answers_dialog(&mut world, number - 1, true, "late");
            let (is_ok, text) = answers[asked.len() - 1];
            pages.answers_dialog(&mut world, *number, is_ok, text);
        }
        goes_on(&store, &mut world, rest);
    }
    let asked: Vec<&str> = asked.iter().map(|(_, of)| &of[..]).collect();
    let expected = [
        "Alert one ",
        "Confirm 2 ",
        "Confirm  ",
        "Prompt three x",
        "Prompt  ",
        "Prompt  y",
    ];
    assert_eq!(asked, expected);
    let printed = std::mem::take(&mut pages.interpreter.printed);
    assert_eq!(printed, ["undefined true false z null ", "a task"]);
}

/// The history is that of the whole page, wherever the document stands: as Chrome 159 has it by testing/window_history_native.mjs.
#[test]
fn a_document_in_a_frame_counts_the_entries_of_the_page() {
    let around = Around {
        origins: &["https://b.test"],
        windows: &[OTHERS],
        sandbox: Flags::NONE,
        base: "",
        own: "",
        withheld: Inherited::default(),
        is_cross_site: true,
        opens_alone: false,
        site: "https://b.test",
    };
    let sources = [("location.href", ADDRESS)];
    let visit = Visit {
        within: Some(around),
        entry: Entry {
            before: 2,
            behind: 1,
            ..Entry::default()
        },
        ..plain(&sources)
    };
    let script = "<script>print(history.length); history.pushState(1, ''); print(history.length); history.back();</script>";
    let came = run(&visit, script, &[]);
    assert_eq!(came.printed, ["4", "4"]);
    assert_eq!(
        came.left,
        [Err(-1)],
        "who runs the page knows whose entry that is"
    );
}
