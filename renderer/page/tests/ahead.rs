//! HTML §13.2.8 Speculative HTML parsing: in which order a page asks for what its markup names. The orders are those in which
//! Chrome 159.0.8154.112 asked a server for the same pages, but for what several connections let pass each other there.

use renderer_base::Work;
use renderer_heap::{Value, World};
use renderer_html::Parser;
use renderer_js::interpret;
use renderer_page::{Answer, Pages, Reply, Rest, Use, Visit};

/// The pages asks, each with how many scripts had printed by then, and what it printed. `parts`: how the markup comes.
fn run(parts: &[&str], quantum: u32) -> (Vec<String>, Vec<String>) {
    let store = renderer_page::store();
    let mut pages = Pages::new(&store);
    let mut world = World::new(&renderer_page::heap(1 << 30));
    let sources = [("location.href", "https://a.test/")];
    let visit = Visit {
        is_plain: true,
        ..Visit::of(&sources)
    };
    pages.open(&mut world, &visit);
    let (mut asked, mut open) = (Vec::new(), Vec::new());
    let mut parts = parts.iter();
    loop {
        match pages.run(&mut world, &mut Work::new(quantum)) {
            Rest::Quantum | Rest::Script(interpret::Rest::Quantum) => {}
            Rest::Script(interpret::Rest::Missing(code)) => {
                renderer_js::make(&store, code, u32::MAX).expect("built")
            }
            Rest::Script(interpret::Rest::Read { text, entry, .. }) => {
                renderer_js::read(&store, &mut world, text, entry, u32::MAX).expect("built")
            }
            Rest::Input => {
                let parser = Pages::parser(&world);
                match parts.next() {
                    Some(part) => {
                        let part = Value::name(store.name(part).0);
                        Parser::feed(&mut world.mem, parser, part);
                    }
                    None => Parser::close(&mut world.mem, parser),
                }
            }
            Rest::Ask(of) => {
                let sent = pages.sent(&world, of);
                let name = sent
                    .address
                    .trim_start_matches("https://a.test/")
                    .to_owned();
                asked.push(format!("{} {name}", pages.interpreter.printed.len()));
                open.push((of, name));
            }
            Rest::Waits { .. } if parts.len() > 0 => {
                let (parser, part) = (Pages::parser(&world), parts.next().expect("another"));
                let part = Value::name(store.name(part).0);
                Parser::feed(&mut world.mem, parser, part);
            }
            // A frame, in which a lazy image is near, comes before the server's next answer.
            Rest::Waits {
                time: Some(time), ..
            } if open.is_empty() || time < 17.0 => pages.pass(&mut world, time),
            Rest::Waits { .. } => {
                let (of, name) = open.remove(0);
                let kind = if name.ends_with(".css") {
                    "text/css"
                } else {
                    "text/javascript"
                };
                let answer = match of.purpose {
                    Use::Image | Use::LazyImage => Answer::Image {
                        size: [1; 2],
                        name: 1,
                    },
                    _ => Answer::Reply(Reply {
                        url: format!("https://a.test/{name}"),
                        status: 200,
                        headers: vec![("content-type".to_owned(), kind.to_owned())],
                        body: format!("print('{name}')").into_bytes(),
                        ..Reply::default()
                    }),
                };
                pages.answer(&mut world, of.id, of.id, answer);
            }
            Rest::Done => break,
            rest => panic!("{rest:?}"),
        }
        world.collect_all();
    }
    assert_eq!(pages.threw(), [""; 0]);
    (asked, std::mem::take(&mut pages.interpreter.printed))
}

fn check(parts: &[&str], asked: &[&str], printed: &[&str]) {
    for quantum in [7, 1 << 20] {
        let found = run(parts, quantum);
        let expected: [Vec<String>; 2] =
            [asked, printed].map(|all| all.iter().map(|of| of.to_string()).collect());
        assert_eq!(
            [found.0, found.1],
            expected,
            "{parts:?} in turns of {quantum}"
        );
    }
}

#[test]
fn what_the_markup_names_is_asked_for_before_a_script_runs() {
    check(
        &[
            "<script>print('inline')</script><img src=i1><script src=a.js></script><script src=b.js></script><img src=i2 onload=\"print('loaded')\">",
        ],
        &["0 i1", "0 a.js", "0 b.js", "0 i2"],
        &["inline", "a.js", "b.js", "loaded"],
    );
}

#[test]
fn an_address_is_asked_for_once_and_its_elements_have_the_answer() {
    check(
        &[
            "<script src=a.js></script><script src=b.js async></script><script src=c.js defer></script><script type=module src=m.js></script><script src=a.js></script><script>print('end')</script>",
        ],
        // The second script of `a.js` finds that the first took the request.
        &["0 a.js", "0 b.js", "0 c.js", "0 m.js", "1 a.js"],
        &["a.js", "b.js", "a.js", "end", "c.js", "m.js"],
    );
}

#[test]
fn style_sheets_are_asked_for_with_the_scripts() {
    check(
        &[
            "<script src=a.js></script><link rel=stylesheet href=a.css><link rel=stylesheet href=p.css media=print><link rel=stylesheet href=d.css disabled><link rel=stylesheet href=a.css><script>print('styled')</script>",
        ],
        &["0 a.js", "0 a.css", "1 p.css", "1 a.css"],
        &["a.js", "styled"],
    );
}

#[test]
fn what_would_not_be_asked_for_is_not() {
    check(
        &[
            "<script src=a.js></script><img src=i loading=lazy><script src=x.js type=text/x></script><script src=n.js nomodule></script><template><img src=t></template><noscript><img src=s></noscript><!-- <img src=c> --><svg><script href=g.js></script></svg><textarea><img src=u></textarea><img src=''>",
        ],
        &["0 a.js", "0 g.js", "1 i"],
        &["a.js", "g.js"],
    );
}

#[test]
fn the_base_and_the_parts_of_a_document_count() {
    check(
        &[
            "<img src=i0><script src=a.js></script><base href=/sub/><base href=/no/><img src=i1><img sr",
            "c=i2><img src=/i3>",
        ],
        &["0 i0", "0 a.js", "0 sub/i1", "0 sub/i2", "0 i3"],
        &["a.js"],
    );
}

/// The markup that a script takes away was asked for all the same.
#[test]
fn a_script_that_changes_what_follows_comes_too_late() {
    check(
        &[
            "<script>document.write('<!--')</script><img src=i1><!-- --><img src=i2><script>print(document.images.length)</script>",
        ],
        &["0 i1", "0 i2"],
        &["1"],
    );
}
