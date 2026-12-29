//! Pages that run to their end: the order of the parser and the scripts, and what a script writes.

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

use ahem::Ahem;
use fonts::Face;
use renderer_base::Work;
use renderer_heap::{Value, World};
use renderer_html::{Parser, Place};
use renderer_js::interpret;
use renderer_js::store::Name;
use renderer_js::text;
use renderer_layout::lines::{Drawn, Metrics, Others, There, Units};
use renderer_layout::style::TextStyle;
use renderer_page::{
    Answer, Behind, By, Faces, Gives, Leaves, Pages, Rest, Sizes, TextPiece, Visit,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// What the scripts of a page print, `quantum` units of work at a time, how many threw, and what `alert` was called with.
fn run(markup: &str, quantum: u32) -> (Vec<String>, u32, usize) {
    run_from(
        &[("location.hash", "#b"), ("window.name", "w")],
        markup,
        quantum,
    )
}

fn run_from(sources: &[(&str, &str)], markup: &str, quantum: u32) -> (Vec<String>, u32, usize) {
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    let mut world = World::new(&renderer_page::heap(1 << 32));
    pages.open(&mut world, &Visit::of(sources));
    let mut texts = markup.split('|');
    let mut fired = 0;
    loop {
        match pages.run(&mut world, &mut Work::new(quantum)) {
            Rest::Quantum | Rest::Script(interpret::Rest::Quantum) => {}
            Rest::Full | Rest::Script(interpret::Rest::Full) => world.collect(),
            Rest::Script(interpret::Rest::Missing(code)) => {
                renderer_js::make(&store, code, 1000).expect("built")
            }
            Rest::Script(interpret::Rest::Read { text, entry, .. }) => {
                renderer_js::read(&store, &mut world, text, entry, 1000).expect("built")
            }
            Rest::Ask(asked) => pages.answer(&mut world, asked.id, 0, Answer::Failed),
            // Nothing else is open: each request had its answer at once.
            Rest::Waits { requests: 1.., .. } => {
                let text = texts.next().map(|text| Value::name(store.name(text).0));
                let text = text.map_or(TextPiece::End(Sizes::default()), TextPiece::Text);
                pages.feed(&mut world, 0, text);
            }
            Rest::Waits { .. } | Rest::Missed(_) => {}
            Rest::Fired(_) => fired += 1,
            Rest::Done => return (pages.interpreter.printed, Pages::thrown(&world), fired),
            rest => panic!("{rest:?}"),
        }
        // Whatever is not the page's own is gone at a rest.
        world.collect_all();
    }
}

fn check(markup: &str, printed: &[&str], thrown: u32, fired: usize) {
    for quantum in [1, 7, 1 << 20] {
        let (all, threw, called) = run(markup, quantum);
        assert_eq!(all, printed, "{markup} in turns of {quantum}");
        assert_eq!((threw, called), (thrown, fired), "{markup}");
    }
}

#[test]
fn scripts_run_where_they_stand() {
    check(
        "<script>var a = 1; print('one')</script><p>|<script>print('two', a)</scr|ipt><script></script>",
        &["one", "two 1"],
        0,
        0,
    );
}

/// HTML §8.4.3 document.write(): what is written is read before the call returns, and a script in it runs then.
#[test]
fn a_written_script_runs_before_the_write_returns() {
    check(
        r#"<script>print(1); document.write("<script>print(2); document.write('<script>print(3)<\\/script>'); print(4)<\/script>"); print(5);</script><script>print(6)</script>"#,
        &["1", "2", "3", "4", "5", "6"],
        0,
        0,
    );
}

/// What a written script throws is reported, and the one that wrote it goes on.
#[test]
fn a_throw_ends_its_own_script_alone() {
    check(
        "<script>document.write('<script>print(1); throw 1</' + 'script>'); print(2); throw 2</script><script>print(3); }</script><script>print(4)</script>",
        &["1", "2", "4"],
        3,
        0,
    );
}

/// Half a script that is written is read on with the rest of the document.
/// More names than an object finds by its shape.
#[test]
fn a_page_adds_thousands_of_globals() {
    let page = "<script>for (var i = 0; i < 5000; i++) window['g' + i] = i;
        print(g4999, Object.keys(window).filter(function (name) { return name.charAt(0) === 'g' && name.charAt(1) <= '9'; }).length);</script>
        <script>var late = 1; function read() { return late + g1; } print(read(), delete g7, typeof g7, typeof g8, 'g7' in window);</script>";
    let printed = ["4999 5000", "2 true undefined number false"];
    assert_eq!(run(page, 1 << 20).0, printed);
}

/// The members that ask for a secure context are taken from their objects, and no other.
#[test]
fn a_page_without_a_secure_context_finds_less() {
    let page = "<script>print(isSecureContext, Object.getOwnPropertyNames(Crypto.prototype).sort()); print(typeof SharedArrayBuffer, typeof caches,
        'SubtleCrypto' in window, 'clipboard' in navigator, typeof crypto.getRandomValues, Navigator.prototype.hasOwnProperty('userAgent'));
        const some = ['Cache', 'CryptoKey', 'Crypto', 'Text', 'Atomics', 'Object', 'Function', 'Array', 'Node', 'Element'];
        print(Object.getOwnPropertyNames(window).filter((name) => some.includes(name)).sort());</script>";
    let printed = [
        "false constructor,getRandomValues",
        "undefined undefined false false function true",
        "Array,Atomics,Crypto,Element,Function,Node,Object,Text",
    ];
    let sources = [("location.href", "http://a.example/")];
    assert_eq!(run_from(&sources, page, 1 << 20).0, printed);
}

#[test]
fn a_write_ends_anywhere() {
    check(
        "<script>document.write('<script>alert(1); print(location.hash.slice(1), name, '); print('first');</script>2)</script>",
        &["first", "unknown() b unknown(window.name) w 2"],
        0,
        1,
    );
}

/// HTML §13.4 Parsing HTML fragments: its scripts do not run, and a driver that asks sees each text and where it goes, before the
/// parser reads it.
#[test]
fn a_member_that_parses_says_where_its_text_goes() {
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    pages.asks_writes = true;
    let mut world = World::new(&renderer_page::heap(1 << 32));
    pages.open(&mut world, &Visit::of(&[]));
    let markup = r#"<p id=p></p><script>var p = document.getElementById("p");
        p.innerHTML = "<script>alert(1)<\/script><a title='x"; p.outerHTML = "<textarea>";
        document.body.insertAdjacentHTML("beforeend", "<!--"); print(document.body.outerHTML);</script>"#;
    let parser = Pages::parser(&world);
    Parser::feed(&mut world.mem, parser, Value::name(store.name(markup).0));
    Parser::close(&mut world.mem, parser);
    let mut places = Vec::new();
    loop {
        match pages.run(&mut world, &mut Work::new(100)) {
            Rest::Quantum | Rest::Script(interpret::Rest::Quantum) => {}
            Rest::Script(interpret::Rest::Missing(code)) => {
                renderer_js::make(&store, code, 1000).expect("built")
            }
            Rest::Script(interpret::Rest::Read { text, entry, .. }) => {
                renderer_js::read(&store, &mut world, text, entry, 1000).expect("built")
            }
            Rest::Write { by, parser, text } => {
                let other = world.fork();
                let mine = world.switch(other);
                let place = pages.place_behind(&mut world, parser, text);
                drop(world.switch(mine));
                places.push((by, place));
            }
            Rest::Done => break,
            Rest::Full | Rest::Script(interpret::Rest::Full) => world.collect(),
            rest => panic!("{rest:?}"),
        }
    }
    let value = Place::Value {
        tag: Name::A,
        attribute: Name::TITLE,
        quote: Some(b'\''),
    };
    let expected = [
        (Gives::Inner, Behind::Html(value)),
        (Gives::Outer, Behind::Html(Place::Text(Name::TEXTAREA))),
        (Gives::Adjacent, Behind::Html(Place::Comment)),
    ];
    assert_eq!(places, expected);
    let printed = &pages.interpreter.printed;
    assert!(
        printed[0].starts_with("<body><textarea></textarea><script>"),
        "{printed:?}"
    );
    assert!(
        printed[0].ends_with("</script><!----></body>"),
        "{printed:?}"
    );
}

/// HTML §4.12.1.1 Processing model: what the attributes of a script element say of its text.
#[test]
fn the_type_of_a_script_says_whether_it_runs() {
    check(
        "<script type='application/json'>{\"a\": 1}</script><script type=''>print(1)</script>
        <script type=' Text/JavaScript '>print(2)</script><script type='text/javascript;charset=utf-8'>print('no')</script>
        <script language=JavaScript>print(3)</script><script language=vbscript>print('no')</script>
        <script type=module>print(5)</script><script nomodule>print('no')</script>
        <script src=a.js>print('no')</script><script for=window event=onload()>print(4)</script>
        <script for=a event=onclick>print('no')</script>",
        &["1", "2", "3", "4", "5"],
        0,
        0,
    );
}

/// What a request is made of stays known: the part of its address that came from outside, behind the base that was put before it.
#[test]
fn a_request_says_what_of_its_address_is_unknown() {
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    let mut world = World::new(&renderer_page::heap(1 << 32));
    let sources = [
        ("location.href", "http://a.example/p/q#b%20c"),
        ("location.hash", "#b%20c"),
    ];
    pages.open(&mut world, &Visit::of(&sources));
    let markup = r#"<img src="../r?known"><script>var i = document.createElement("img"); i.src = "r?" + location.hash; i = document.createElement("img"); i.src = "./r?" + location.hash; print(i.src);

        import("/m?" + location.hash); import(new String("/m?" + location.hash)); import(location.hash).catch(e => print(e.message));</script>"#;
    let parser = Pages::parser(&world);
    let markup = Value::name(store.name(markup).0);
    Parser::feed(&mut world.mem, parser, markup);
    Parser::close(&mut world.mem, parser);
    let (mut asked, mut missed) = (Vec::new(), Vec::new());
    loop {
        match pages.run(&mut world, &mut Work::new(1 << 20)) {
            Rest::Ask(of) => {
                let address = world.mem.get(of.request).address;
                let text = text::whole(&store, &world.mem, address).to_string();
                asked.push((text, text::has_parts(&store, &world.mem, address)));
                pages.answer(&mut world, of.id, 0, Answer::Failed);
            }
            Rest::Missed(what) => missed.push(what),
            Rest::Done => break,
            Rest::Waits { .. } => {}
            Rest::Script(interpret::Rest::Missing(code)) => {
                renderer_js::make(&store, code, u32::MAX).expect("built")
            }
            Rest::Script(interpret::Rest::Read { text, entry, .. }) => {
                renderer_js::read(&store, &mut world, text, entry, u32::MAX).expect("built")
            }
            // Whether the module is the one that the text at hand names.
            Rest::Script(interpret::Rest::Fork { likely, .. }) => {
                let path = Pages::path(&world);
                let yes = likely.expect("the text at hand answers it");
                world.mem.edit(path).answer(yes);
            }
            Rest::Full | Rest::Script(interpret::Rest::Full) => world.collect(),
            rest => panic!("{rest:?}"),
        }
    }
    let known = ("http://a.example/r?known".to_owned(), false);
    let part = ("http://a.example/p/r?#b%20c".to_owned(), true);
    let module = ("http://a.example/m?#b%20c".to_owned(), true);
    // The second image takes the answer of the first.
    assert_eq!(asked, [known, part, module]);
    let refused = "Failed to resolve module specifier '#b%20c'";
    let printed = ["unknown() http://a.example/p/r?#b%20c", refused];
    assert_eq!(pages.interpreter.printed, printed);
    assert_eq!(missed, [""; 0]);
}

/// An address that holds something unknown is shown to a driver that asks, as the page gave it, and a javascript: address runs.
#[test]
fn a_navigation_says_what_of_its_address_is_unknown() {
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    pages.asks_writes = true;
    let mut world = World::new(&renderer_page::heap(1 << 32));
    let sources = [
        ("location.href", "http://a.example/p"),
        ("window.name", "print(1)"),
    ];
    pages.open(&mut world, &Visit::of(&sources));
    let markup = r#"<body><script>var a = document.createElement("a"); a.setAttribute("href", "javascript:" + name); a.click(); print("goes on");
        location = "known"; location = " javascript:" + name; location.replace("/r?" + name); location.search = name; location.pathname = "known";</script>"#;
    let parser = Pages::parser(&world);
    let markup = Value::name(store.name(markup).0);
    Parser::feed(&mut world.mem, parser, markup);
    Parser::close(&mut world.mem, parser);
    let mut told = Vec::new();
    loop {
        match pages.run(&mut world, &mut Work::new(1 << 20)) {
            Rest::Goes { member, text } => {
                assert!(text::has_parts(&store, &world.mem, text));
                let text = text::whole(&store, &world.mem, text);
                told.push(format!("{} {text}", store.text(member)));
            }
            Rest::Leaves(Leaves::To(of)) => {
                let address = world.mem.get(of.request).address;
                told.push(format!("asks {}", text::whole(&store, &world.mem, address)));
            }
            Rest::Missed(_) | Rest::Waits { .. } => {}
            Rest::Done => break,
            Rest::Script(interpret::Rest::Missing(code)) => {
                renderer_js::make(&store, code, u32::MAX).expect("built")
            }
            Rest::Script(interpret::Rest::Read { text, entry, .. }) => {
                renderer_js::read(&store, &mut world, text, entry, u32::MAX).expect("built")
            }
            Rest::Full | Rest::Script(interpret::Rest::Full) => world.collect(),
            rest => panic!("{rest:?}"),
        }
    }
    assert_eq!(pages.interpreter.printed, ["goes on", "1", "1"]);
    assert_eq!(
        told,
        [
            "href javascript:print(1)",
            "location  javascript:print(1)",
            "asks http://a.example/known",
            "location /r?print(1)",
            "location http://a.example/p?print(1)",
            "asks http://a.example/r?print(1)",
            "asks http://a.example/p?print(1)",
            "asks http://a.example/known",
        ]
    );
}

/// What an address takes of a base element that holds something unknown came from there too, and what the page gave did not.
#[test]
fn an_address_says_what_it_takes_of_an_unknown_base() {
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    let mut world = World::new(&renderer_page::heap(1 << 32));
    let sources = [
        ("location.href", "http://a.example/p"),
        ("window.name", "//e.example"),
    ];
    pages.open(&mut world, &Visit::of(&sources));
    let markup = r#"<body><base id=b><a id=a href="to?q">a</a><form id=f action="/act"></form><script>b.href = name; a.click(); f.submit();
        a.setAttribute("href", "http://a.example/own"); a.click(); b.href = name + "/dir/file"; a.setAttribute("href", "../up"); a.click();</script>"#;
    let parser = Pages::parser(&world);
    let markup = Value::name(store.name(markup).0);
    Parser::feed(&mut world.mem, parser, markup);
    Parser::close(&mut world.mem, parser);
    let mut told = Vec::new();
    loop {
        match pages.run(&mut world, &mut Work::new(1 << 20)) {
            Rest::Leaves(Leaves::To(of)) => {
                let address = world.mem.get(of.request).address;
                let len = text::len(&store, &world.mem, address);
                let runs = text::runs(&store, &world.mem, address, 0, len);
                let end = runs.last().map_or(0, |run| run.at + run.len);
                let text = text::whole(&store, &world.mem, address).to_string();
                let (start, rest) = text.split_at(end as usize);
                told.push(format!("{start} {rest}"));
            }
            Rest::Waits { .. } => {}
            Rest::Done => break,
            Rest::Script(interpret::Rest::Missing(code)) => {
                renderer_js::make(&store, code, u32::MAX).expect("built")
            }
            Rest::Script(interpret::Rest::Read { text, entry, .. }) => {
                renderer_js::read(&store, &mut world, text, entry, u32::MAX).expect("built")
            }
            Rest::Full | Rest::Script(interpret::Rest::Full) => world.collect(),
            rest => panic!("{rest:?}"),
        }
    }
    let expected = [
        "http://e.example /to?q",
        " http://a.example/own",
        "http://e.example /up",
        "http://e.example /act?",
    ];
    assert_eq!(told, expected);
}

/// What is unknown stays so on its way through bytes: an encoder, a stream, and a decoder.
#[test]
fn bytes_say_what_of_them_is_unknown() {
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    pages.asks_writes = true;
    let mut world = World::new(&renderer_page::heap(1 << 32));
    let sources = [
        ("location.href", "http://a.example/p"),
        ("window.name", "held"),
    ];
    pages.open(&mut world, &Visit::of(&sources));
    let markup = r#"<script>(async () => {
        const text = "/x?" + name, decode = bytes => new TextDecoder().decode(bytes);
        location = decode(new TextEncoder().encode(text));
        location = decode((await new Response(text).body.getReader().read()).value);
        location = await new Response(new Blob([text]).stream()).text();
        location = decode(await new Response(new Uint8Array(await new Response(text).arrayBuffer())).bytes());
        const reader = new Blob([text]).stream().pipeThrough(new TextDecoderStream()).getReader();
        location = (await reader.read()).value;
        const bytes = new TextEncoder().encode(text); bytes[0] = 47; location = decode(bytes);
    })();</script>"#;
    let parser = Pages::parser(&world);
    let markup = Value::name(store.name(markup).0);
    Parser::feed(&mut world.mem, parser, markup);
    Parser::close(&mut world.mem, parser);
    let mut told = Vec::new();
    loop {
        match pages.run(&mut world, &mut Work::new(1 << 20)) {
            Rest::Goes { text, .. } => {
                let len = text::len(&store, &world.mem, text);
                let runs = text::runs(&store, &world.mem, text, 0, len);
                let text = text::whole(&store, &world.mem, text).to_string();
                told.push(format!("{text} from {}", runs[0].at));
            }
            Rest::Leaves(Leaves::To(of)) => {
                let address = world.mem.get(of.request).address;
                if !text::has_parts(&store, &world.mem, address) {
                    told.push("nothing".to_owned());
                }
            }
            Rest::Waits { .. } => {}
            Rest::Done => break,
            Rest::Script(interpret::Rest::Missing(code)) => {
                renderer_js::make(&store, code, u32::MAX).expect("built")
            }
            Rest::Script(interpret::Rest::Read { text, entry, .. }) => {
                renderer_js::read(&store, &mut world, text, entry, u32::MAX).expect("built")
            }
            Rest::Full | Rest::Script(interpret::Rest::Full) => world.collect(),
            rest => panic!("{rest:?}"),
        }
    }
    assert_eq!(pages.threw(), [""; 0]);
    // The last wrote over one byte, and the others are still what they were.
    assert_eq!(told, ["/x?held from 3"; 6]);
}

/// Faces that nobody has at first, or but one that has all but this unit.
struct Late {
    is_there: Arc<AtomicBool>,
    lacks: Option<u16>,
    ahem: Ahem,
}

impl Late {
    fn has(&self, text: &[u16]) -> bool {
        let is_met = self.lacks.is_none_or(|lacks| text.contains(&lacks));
        !is_met || self.is_there.load(Ordering::Relaxed)
    }
}

impl Faces for Late {
    fn there(&mut self, _: &TextStyle, text: &[u16]) -> There {
        match self.has(text) {
            true => There::Yes,
            false => There::Comes,
        }
    }

    fn metrics(&mut self, style: &TextStyle) -> Metrics {
        assert!(self.has(&[]), "measured before it came");
        self.ahem.metrics(style)
    }

    fn advances(
        &mut self,
        style: &TextStyle,
        text: &[u16],
        units: Units,
        to: &mut Vec<f32>,
    ) -> Others {
        assert!(self.has(text), "measured before it came");
        self.ahem.advances(style, text, units, to)
    }

    fn glyphs(&mut self, style: &TextStyle, text: &[u16], units: Units) -> Vec<Drawn> {
        self.ahem.glyphs(style, text, units)
    }

    fn first(&mut self, style: &TextStyle) -> Option<Arc<Face>> {
        self.ahem.first(style)
    }
}

/// What a page prints that is given its faces once it has rested for them, and how it ends.
fn measured(
    markup: &str,
    faces: Option<Box<dyn Faces + Send>>,
    comes: &AtomicBool,
) -> (Vec<String>, u32, Rest) {
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    if let Some(faces) = faces {
        pages.measures_with(faces);
    }
    let mut world = World::new(&renderer_page::heap(1 << 32));
    pages.open(&mut world, &Visit::of(&[]));
    let parser = Pages::parser(&world);
    let markup = Value::name(store.name(markup).0);
    Parser::feed(&mut world.mem, parser, markup);
    Parser::close(&mut world.mem, parser);
    let mut rested = 0;
    loop {
        match pages.run(&mut world, &mut Work::new(50)) {
            Rest::Quantum | Rest::Script(interpret::Rest::Quantum) | Rest::Waits { .. } => {}
            Rest::Script(interpret::Rest::Read { text, entry, .. }) => {
                renderer_js::read(&store, &mut world, text, entry, u32::MAX).expect("built")
            }
            Rest::Script(interpret::Rest::Missing(code)) => {
                renderer_js::make(&store, code, u32::MAX).expect("built")
            }
            Rest::Script(interpret::Rest::Outside) => {
                rested += 1;
                comes.store(rested == 2, Ordering::Relaxed);
            }
            Rest::Full | Rest::Script(interpret::Rest::Full) => world.collect(),
            rest => return (pages.interpreter.printed, rested, rest),
        }
    }
}

#[test]
fn a_size_waits_for_the_faces_that_it_needs() {
    let comes = Arc::new(AtomicBool::new(false));
    let late = Late {
        is_there: comes.clone(),
        lacks: None,
        ahem: Ahem::read(),
    };
    let markup = "<body style='font-size:20px'><b id=b>xx</b><script>print(getComputedStyle(b.parentNode).height, b.offsetWidth); requestAnimationFrame(() => print(b.offsetHeight))</script>";
    let (printed, rested, rest) = measured(markup, Some(Box::new(late)), &comes);
    assert_eq!((rested, rest), (2, Rest::Done), "{printed:?}");
    assert_eq!(printed, ["704px 40", "20"]);
}

/// The object of a computed style says the size of a box whose text needs another face than those before it, however it is asked.
#[test]
fn a_computed_size_waits_for_a_later_face() {
    for reads in [
        "s.width",
        "s.getPropertyValue('width')",
        "({ ...s }).width",
        "Object.entries(s).find(([of]) => of === 'width')[1]",
    ] {
        let comes = Arc::new(AtomicBool::new(false));
        let late = Late {
            is_there: comes.clone(),
            lacks: Some(0x79),
            ahem: Ahem::read(),
        };
        let markup = format!(
            "<body style='font-size:20px'><b id=b style='float:left'>xx</b><script>const s = getComputedStyle(b); print(s.width); b.textContent = 'yyy'; print({reads}, s.height)</script>"
        );
        let (printed, rested, rest) = measured(&markup, Some(Box::new(late)), &comes);
        assert_eq!((rested, rest), (2, Rest::Done), "{reads}: {printed:?}");
        assert_eq!(printed, ["40px", "60px 20px"], "{reads}");
    }
}

/// The style of what is in a container goes by the boxes of the page, which take many steps. The question ends once they are there, also while
/// who asks holds the styles. The two colours are those of Chrome 159.
#[test]
fn a_style_by_a_container_ends_in_a_long_page() {
    let markup = "<style>#c { container-type: inline-size; width: 300px } p { color: rgb(1, 0, 0) } @container (width > 200px) { p { color: rgb(2, 0, 0) } }</style>
        <div id=c></div><script>c.innerHTML = '<p>a <b>word</b></p>'.repeat(12000); print(getComputedStyle(c.lastChild).color);
        c.style.width = '100px'; print(getComputedStyle(c.lastChild).color)</script>";
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    pages.measures_with(Box::new(Ahem::read()));
    let mut world = World::new(&renderer_page::heap(1 << 32));
    pages.open(&mut world, &Visit::of(&[]));
    let parser = Pages::parser(&world);
    Parser::feed(&mut world.mem, parser, Value::name(store.name(markup).0));
    Parser::close(&mut world.mem, parser);
    let mut turns = 0;
    loop {
        match pages.run(&mut world, &mut Work::new(1 << 20)) {
            Rest::Quantum | Rest::Script(interpret::Rest::Quantum) => turns += 1,
            Rest::Script(interpret::Rest::Read { text, entry, .. }) => {
                renderer_js::read(&store, &mut world, text, entry, u32::MAX).expect("built")
            }
            Rest::Script(interpret::Rest::Missing(code)) => {
                renderer_js::make(&store, code, u32::MAX).expect("built")
            }
            Rest::Full | Rest::Script(interpret::Rest::Full) => world.collect(),
            Rest::Done | Rest::Waits { .. } => break,
            rest => panic!("{rest:?}"),
        }
        // Ten times as many as it takes.
        assert!(turns < 2_600, "the boxes begin anew at each rest");
    }
    let expected = ["rgb(2, 0, 0)", "rgb(1, 0, 0)"];
    assert_eq!(pages.interpreter.printed, expected);
}

/// The looks of a frame for the largest paint, for shifts and for the targets of an IntersectionObserver go with what it changed, and not with how
/// much there is.
#[test]
fn a_frame_looks_at_what_changed_alone() {
    let markup = "<!doctype html><body><script>
        for (let i = 0; i < 30; i++) { const row = document.createElement('div'); document.body.append(row);
            for (let j = 0; j < 100; j++) { const cell = document.createElement('p'); cell.textContent = 'a word'; row.append(cell); } }
        for (const type of ['largest-contentful-paint', 'layout-shift']) new PerformanceObserver(() => {}).observe({ type, buffered: true });
        const cells = document.querySelectorAll('p'), near = new IntersectionObserver(() => {}); for (const cell of cells) near.observe(cell);
        const frames = (n) => new Promise((r) => { const next = () => n-- ? requestAnimationFrame(next) : r(); next(); });
        (async () => { await frames(3); print('there'); cells[1500].textContent = 'two words'; await frames(3); print('a text');
            cells[1500].style.color = 'red'; await frames(3); print('a colour'); document.title = 'x'; document.body.dataset.k = 1; await frames(3); print('nothing');
            cells[2990].style.height = '90px'; await frames(3); print('nine moved'); })();
        </script>";
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    pages.measures_with(Box::new(Ahem::read()));
    let mut world = World::new(&renderer_page::heap(1 << 32));
    pages.open(&mut world, &Visit::of(&[]));
    let parser = Pages::parser(&world);
    let markup = Value::name(store.name(markup).0);
    Parser::feed(&mut world.mem, parser, markup);
    Parser::close(&mut world.mem, parser);
    let (mut looked, mut is_done) = (Vec::new(), false);
    while !is_done {
        match pages.run(&mut world, &mut Work::new(64)) {
            Rest::Quantum | Rest::Script(interpret::Rest::Quantum) | Rest::Waits { .. } => {}
            Rest::Script(interpret::Rest::Read { text, entry, .. }) => {
                renderer_js::read(&store, &mut world, text, entry, u32::MAX).expect("built")
            }
            Rest::Script(interpret::Rest::Missing(code)) => {
                renderer_js::make(&store, code, u32::MAX).expect("built")
            }
            Rest::Full | Rest::Script(interpret::Rest::Full) => world.collect(),
            Rest::Done => is_done = true,
            rest => panic!("{rest:?}"),
        }
        while looked.len() < pages.interpreter.printed.len() {
            looked.push([pages.looked(), pages.crossed()]);
        }
    }
    let more = |of: usize| looked.windows(2).map(move |all| all[1][of] - all[0][of]);
    assert_eq!(looked.len(), 5, "{:?}", pages.interpreter.printed);
    assert!(looked[0][0] >= 6000 && looked[0][1] >= 3000, "{looked:?}");
    // For both looks the root, the body, the row and the cell, and in the last the nine behind it.
    assert!(more(0).max() <= Some(2 * 13), "{looked:?}");
    assert!(more(1).max() <= Some(13), "{looked:?}");
}

/// What had its turn is let go of: a page that asks for one turn after the other, as one that waits for something does, keeps its size.
#[test]
fn a_page_that_waits_for_ever_keeps_its_size() {
    let held = |asks: &str, count: u32| {
        let page = format!(
            "<script>let left = {count}; const takes_back = () => {{ clearTimeout(setTimeout(turn, 9)); cancelIdleCallback(requestIdleCallback(turn)); }};
                const turn = () => {{ if (left--) {{ {asks} }} else print('through'); }}; turn();</script>"
        );
        let store = renderer_page::asked_store();
        let mut pages = Pages::new(&store);
        let mut world = World::new(&renderer_page::heap(1 << 32));
        pages.open(&mut world, &Visit::of(&[]));
        let parser = Pages::parser(&world);
        let markup = Value::name(store.name(&page).0);
        Parser::feed(&mut world.mem, parser, markup);
        Parser::close(&mut world.mem, parser);
        loop {
            match pages.run(&mut world, &mut Work::new(1 << 16)) {
                Rest::Quantum | Rest::Script(interpret::Rest::Quantum) | Rest::Waits { .. } => {}
                Rest::Script(interpret::Rest::Missing(code)) => {
                    renderer_js::make(&store, code, u32::MAX).expect("built")
                }
                Rest::Script(interpret::Rest::Read { text, entry, .. }) => {
                    renderer_js::read(&store, &mut world, text, entry, u32::MAX).expect("built")
                }
                Rest::Full | Rest::Script(interpret::Rest::Full) => world.collect(),
                Rest::Done => break,
                rest => panic!("{rest:?}"),
            }
        }
        assert_eq!(pages.interpreter.printed.len(), 1);
        world.collect();
        world.held()
    };
    for asks in [
        "takes_back(); requestIdleCallback(turn);",
        "takes_back(); setTimeout(turn, 1);",
        "queueMicrotask(turn);",
    ] {
        let [few, many] = [1_000, 50_000].map(|count| held(asks, count));
        assert!(many < few + (64 << 10), "{asks}: {few} and {many} bytes");
    }
}

/// Pages of WPT that ended a renderer once: a break that would be a container, a box that sticks in a `foreignObject`, and more rules than a
/// cascade has room for in one of its numbers.
#[test]
fn odd_pages_are_laid_out() {
    let markups = [
        "<br style='container-type:inline-size; display:block;'><wbr style='container-type:inline-size; display:block;'>",
        "<svg><foreignObject id=target><div style='position: sticky; top: 0;'></div></foreignObject></svg><script>document.body.offsetTop;
            target.style.overflow = 'visible'; document.elementFromPoint(1, 1); document.body.offsetTop</script>",
        "<style></style><script>document.querySelector('style').innerText = `input { border: 1px solid }`.repeat(2 << 16);</script><input id=i>
            <script>print(getComputedStyle(i).borderTopStyle)</script>",
    ];
    for markup in markups {
        let markup = format!("{markup}<script>print(document.body.offsetWidth)</script>");
        let faces = Box::new(Ahem::read());
        let (printed, _, rest) = measured(&markup, Some(faces), &AtomicBool::new(true));
        assert_eq!(rest, Rest::Done, "{printed:?}");
        assert_eq!(printed.last().map(String::as_str), Some("1264"), "{markup}");
    }
}

/// Without any face a size would be made up, and a page that caught an error would go another way than in a browser.
#[test]
fn a_page_without_a_font_ends_where_it_asks_for_a_size() {
    let markup = "<b id=b>xx</b><script>print(scrollY); try { b.offsetWidth } catch (e) { print(e) }</script>";
    let (printed, _, rest) = measured(markup, None, &AtomicBool::new(false));
    let is_gap = |rest: &Rest| matches!(rest, Rest::Script(interpret::Rest::Gap(what)) if what.starts_with("a font"));
    assert!(is_gap(&rest), "{rest:?}");
    assert_eq!(printed, ["0"]);
}

/// What the page hears as the person clicks all that takes a click, with the pointer or by its key: as Chrome 159 has it, with the input of
/// its DevTools.
#[test]
fn a_click_is_done_with_the_pointer_or_by_the_keys() {
    let markup = "<!doctype html><style>.k { pointer-events: none }</style><a id=a href='' class=k></a><button id=b class=k>b</button>
        <input id=c type=checkbox class=k><input id=n type=submit class=k disabled><b id=d tabindex=0 class=k>d</b><b id=e>e</b>
        <div style='height: 9999px'></div><div id=f><i id=g>g</i></div><div id=h></div>
        <script>for (const kind of ['pointerdown', 'mousedown', 'keydown', 'keypress', 'pointerup', 'mouseup', 'keyup', 'click', 'focus', 'blur', 'input', 'change'])
            addEventListener(kind, e => { if (kind === 'click' && e.target === a) e.preventDefault();
                print(kind + '@' + (e.target.id || e.target.nodeName) + (e.key ? ':' + [e.key, e.code, e.keyCode, e.charCode, e.which] : '') +
                    (kind === 'click' ? ':' + [e.detail, e.pointerId, e.pointerType, e.isTrusted] : '')) }, true);
            for (const of of [d, e, f, h]) of.onclick = print.bind(null, 'own')</script>";
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    pages.measures_with(Box::new(Ahem::read()));
    let mut world = World::new(&renderer_page::heap(1 << 32));
    pages.open(&mut world, &Visit::of(&[]));
    let parser = Pages::parser(&world);
    let markup = Value::name(store.name(markup).0);
    Parser::feed(&mut world.mem, parser, markup);
    Parser::close(&mut world.mem, parser);
    let mut clicks: Option<std::vec::IntoIter<_>> = None;
    let mut said = Vec::new();
    loop {
        match pages.run(&mut world, &mut Work::new(50)) {
            Rest::Quantum
            | Rest::Script(interpret::Rest::Quantum)
            | Rest::Waits { .. }
            | Rest::Missed(_) => {}
            Rest::Full | Rest::Script(interpret::Rest::Full) => world.collect(),
            Rest::Script(interpret::Rest::Read { text, entry, .. }) => {
                renderer_js::read(&store, &mut world, text, entry, u32::MAX).expect("built")
            }
            Rest::Script(interpret::Rest::Missing(code)) => {
                renderer_js::make(&store, code, u32::MAX).expect("built")
            }
            Rest::Acts(by) => pages.interpreter.printed.push(format!("{by:?}")),
            Rest::Done => {
                let printed = std::mem::take(&mut pages.interpreter.printed);
                said.push(printed.join(" "));
                let clicks =
                    clicks.get_or_insert_with(|| pages.takes_clicks(&mut world).into_iter());
                let Some((place, selector, _)) = clicks.next() else {
                    break;
                };
                assert!(pages.click(&mut world, &place), "it stands there");
                pages.interpreter.printed.push(selector);
            }
            rest => panic!("{rest:?}"),
        }
        world.collect_all();
    }
    let [enter, space, mouse] = [By::Enter, By::Space, By::Pointer].map(Some);
    let tab = |from: &str, to: &str, blurs: &str| {
        format!("keydown@{from}:Tab,Tab,9,0,9 {blurs}focus@{to} keyup@{to}:Tab,Tab,9,0,9")
    };
    let pointer = |at: &str| {
        let [down, up] = ["down", "up"].map(|of| format!("pointer{of}@{at} mouse{of}@{at}"));
        format!("{down} {up} click@{at}:1,1,mouse,true")
    };
    let expected = [
        String::new(),
        format!(
            "#a {enter:?} {} keydown@a:Enter,Enter,13,0,13 click@a:0,-1,,true keyup@a:Enter,Enter,13,0,13",
            tab("BODY", "a", "")
        ),
        format!(
            "#b {enter:?} {} keydown@b:Enter,Enter,13,0,13 keypress@b:Enter,Enter,13,13,13 click@b:0,-1,,true keyup@b:Enter,Enter,13,0,13",
            tab("a", "b", "blur@a ")
        ),
        format!(
            "#c {space:?} {} keydown@c: ,Space,32,0,32 keypress@c: ,Space,32,32,32 keyup@c: ,Space,32,0,32 click@c:0,-1,,true input@c change@c",
            tab("b", "c", "blur@b ")
        ),
        format!("#d None {} own [object PointerEvent]", pointer("d")),
        format!("#e {mouse:?} {} own [object PointerEvent]", pointer("e")),
        format!("#f {mouse:?} {} own [object PointerEvent]", pointer("f")),
        format!("#h None {} own [object PointerEvent]", pointer("h")),
    ];
    assert_eq!(said, expected);
}
