//! Pages that an attacker's page opens, and what of them is a finding. Each finding is run once more as a plain page: with its
//! texts from the start, nobody to ask, and nothing but the program itself to say that it ran. The pages are those of
//! testing/findings, whose check performs the same attacks in Chrome.

use renderer_base::Work;
use renderer_heap::{Value, World};
use renderer_html::Parser;
use renderer_js::interpret::Rest as Script;
use renderer_page::{Pages, Rest};
use renderer_solver::{End, Explorer, Finding, Sink, Waits};

const VISIT: &[(&str, &str)] = &[
    ("location.hash", "#a"),
    ("location.search", "?q=1"),
    ("window.name", ""),
];

fn findings(markup: &str) -> Vec<Finding> {
    explore(markup).0
}

/// The findings, and how many attacks were made.
fn explore(markup: &str) -> (Vec<Finding>, i32) {
    let store = renderer_page::store();
    let mut explorer = Explorer::new(&store, markup, VISIT);
    let mut turns = 0;
    while turns < 1000 && !matches!(explorer.turn(1000), Waits::Nothing | Waits::Again(4..)) {
        turns += 1;
    }
    (explorer.findings, explorer.attacks)
}

/// Whether a page whose sources hold these texts calls `fired`.
fn fires(markup: &str, finding: &Finding) -> bool {
    let set = |name: &str, visit: &str| {
        let text = finding.steps.iter().find(|(source, _)| source == name);
        text.map_or(visit.to_owned(), |(_, text)| text.clone())
    };
    let sources: Vec<_> = VISIT
        .iter()
        .map(|(name, visit)| (*name, set(name, visit)))
        .collect();
    let sources: Vec<_> = sources
        .iter()
        .map(|(name, text)| (*name, &text[..]))
        .collect();
    let store = renderer_page::store();
    let mut world = World::new(&renderer_page::heap(1 << 32));
    let mut pages = Pages::new(&store);
    pages.open(&mut world, &sources);
    let parser = Pages::parser(&world);
    Parser::feed(&mut world.mem, parser, Value::name(store.name(markup).0));
    Parser::close(&mut world.mem, parser);
    loop {
        match pages.run(&mut world, &mut Work::new(1 << 20)) {
            Rest::Quantum | Rest::Script(Script::Quantum) => {}
            Rest::Full | Rest::Script(Script::Full) => world.collect(),
            Rest::Script(Script::Missing(code)) => {
                renderer_js::make(&store, code, 1 << 20).expect("built")
            }
            Rest::Script(Script::Fork { likely, .. }) => {
                let path = Pages::path(&world);
                world
                    .mem
                    .edit(path)
                    .answer(likely.expect("a text answers every question about it"));
            }
            Rest::Fired(_) => return true,
            Rest::Done => return false,
            rest => panic!("a page rests for {rest:?}"),
        }
    }
}

/// The steps of the page's findings, one text each.
fn check(markup: &str, expected: &[(&str, &str)]) {
    let found = findings(markup);
    for finding in &found {
        assert_eq!(finding.sink, Sink::DocumentWrite);
        assert!(
            fires(markup, finding),
            "{finding:?} runs nothing on\n{markup}"
        );
    }
    let steps: Vec<_> = found
        .iter()
        .map(|finding| match &finding.steps[..] {
            [(source, text)] => (&source[..], &text[..]),
            steps => panic!("{steps:?}"),
        })
        .collect();
    assert_eq!(steps, expected, "{markup}");
}

#[test]
fn a_name_that_is_written_runs() {
    check(
        include_str!("../../../testing/findings/pages/name-write.html"),
        &[("window.name", "<script>fired(1)</script>")],
    );
}

/// The parser says that the text stands in the quoted value of an attribute, and the page asks for a prefix of its own.
#[test]
fn a_part_leaves_the_place_it_is_written_to() {
    check(
        include_str!("../../../testing/findings/pages/name-attribute.html"),
        &[("window.name", "go:\"><script>fired(1)</script>")],
    );
}

/// The browser spells `<` and `\"` of a fragment as `%3C` and `%22`, so that nothing of it is markup.
#[test]
fn a_fragment_is_no_markup() {
    check(
        include_str!("../../../testing/findings/pages/hash-write.html"),
        &[],
    );
}

/// What the page takes from elsewhere is not the attacker's to set.
#[test]
fn a_text_that_nobody_sets_is_no_finding() {
    check(
        "<script>document.write(unknown('greeting', 'hi'))</script>",
        &[],
    );
    check(
        "<script>if (unknown('mode', 'plain') === 'raw') document.write(name)</script>",
        &[],
    );
}

/// A page that takes a text without `<` alone is left as it is.
#[test]
fn a_page_that_refuses_markup_is_no_finding() {
    check(
        include_str!("../../../testing/findings/pages/name-refused.html"),
        &[],
    );
}

/// Decoded, the same is one: the text is sought as the address spells it.
#[test]
fn a_decoded_fragment_is_markup() {
    check(
        include_str!("../../../testing/findings/pages/hash-decoded.html"),
        &[("location.hash", "#%3Cscript%3Efired(1)%3C/script%3E")],
    );
}

/// A query is read by its parameters. Another query is another document request, so the finding says that the server was not
/// asked for it.
#[test]
fn a_parameter_is_written_decoded() {
    let page = include_str!("../../../testing/findings/pages/query-decoded.html");
    check(
        page,
        &[("location.search", "?q=%3Cscript%3Efired(1)%3C/script%3E")],
    );
    assert!(findings(page)[0].not_asked);
}

/// One function writes for all of a page. Its callers are told apart, and so are the sources that they take.
#[test]
fn callers_of_one_function_are_told_apart() {
    let program = |n| format!("<script>fired({n})</script>");
    let (name, hash) = (program(1), "#%3Cscript%3Efired(2)%3C/script%3E");
    check(
        include_str!("../../../testing/findings/pages/helper-sources.html"),
        &[("window.name", &name), ("location.hash", hash)],
    );
    // The caller that checks is attacked too, and nothing comes of it.
    let page = include_str!("../../../testing/findings/pages/helper-checked.html");
    let (found, attacks) = explore(page);
    assert_eq!((found.len(), attacks), (1, 2), "{found:?}");
    check(page, &[("window.name", &name)]);
    // One call with another cut each time is one use.
    let page = "<script>var i = 0; while (i < 3) document.write(name.slice(i++))</script>";
    assert_eq!(explore(page).0.len(), 1);
    // Of two calls in one function whose cuts differ, each is found by itself.
    let page = "<script>function html(text) { document.write(text) } html(name.slice(1)); html(name.slice(2))</script>";
    assert_eq!(explore(page).0.len(), 2);
}

/// Sixty-four paths come to one write. Where they differ in what no attacker sets, one attack is enough, whether it runs or not;
/// where they differ in what the attacker's text was asked, none is made once one ran.
#[test]
fn a_write_is_attacked_once_for_all_that_differs_in_nothing() {
    let page = |ask: &str, last: &str| {
        let asks: String = (0..6).map(|i| ask.replace('?', &i.to_string())).collect();
        format!(
            "<script>var s = ''; {asks} {last} document.write('<p title=\"' + s + '\">' + name + '</p>')</script>"
        )
    };
    let other = "if (unknown('u?', '') === 'x') s += '?';";
    let asked = "if (name.includes('?')) s += '?';";
    let counts = |ask, last| {
        let (found, attacks) = explore(&page(ask, last));
        (found.len(), attacks)
    };
    assert_eq!(counts(other, ""), (1, 1));
    assert_eq!(counts(other, "if (!name.includes('<'))"), (0, 1));
    let (found, attacks) = counts(asked, "");
    assert!(found == 1 && attacks < 32, "{found} {attacks}");
}

/// HTML §13.4 Parsing HTML fragments: a script that `innerHTML` makes does not run, so the text that is tried is an image's. It
/// comes to its place on a path that a visit takes; until an image that fails says so, nothing ran, and nothing is stated.
#[test]
fn what_a_member_parses_is_attacked_without_a_script() {
    for (member, ends) in [
        ("innerHTML = name", ""),
        ("outerHTML = '<b title=\"' + name + '\">'", "\">"),
        ("insertAdjacentHTML('beforeend', '<!--' + name)", "-->"),
    ] {
        let store = renderer_page::store();
        let page = format!("<p id=p></p><script>document.getElementById('p').{member}</script>");
        let mut explorer = Explorer::new(&store, &page, VISIT);
        while explorer.turn(1000) == Waits::New {}
        let tried = format!("{ends}<img src=x onerror=fired(1)>");
        let came = |end: &&End| end.given == 0 && end.held.iter().any(|held| held.1 == tried);
        assert_eq!(explorer.attacks, 1, "{member}");
        assert_eq!(explorer.ended.iter().filter(came).count(), 1, "{member}");
        assert!(explorer.findings.is_empty(), "{member}");
    }
}
