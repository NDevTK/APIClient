//! Scripts that ask something of a text from outside, and the texts the solver finds for each answer. Every path that says it
//! was given no answer is run once more as a page runs: with its texts from the start and nobody to ask.

use renderer_base::Work;
use renderer_heap::{Value, World};
use renderer_html::Parser;
use renderer_js::interpret::Rest as Script;
use renderer_js::machine;
use renderer_js::store::Store;
use renderer_page::{Pages, Rest, Visit};
use renderer_solver::{Counts, End, Explorer, NO_ROOM, Waits};

const VISIT: [(&str, &str); 1] = [("location.href", "https://a.test/")];

/// The document whose only script this is.
fn document(source: &str) -> String {
    format!("<script>{source}</script>")
}

fn explore(source: &str, quantum: u32) -> (Vec<End>, Counts) {
    // A text has any number of pieces, so a script that splits one has paths without end.
    let most = if source.contains("split") {
        400
    } else {
        usize::MAX
    };
    explore_for(source, quantum, most)
}

fn explore_for(source: &str, quantum: u32, most: usize) -> (Vec<End>, Counts) {
    let store = renderer_page::asked_store();
    let mut explorer = Explorer::new(&store, &document(source), &Visit::of(&VISIT));
    explorer.tells_held = true;
    let mut turns = 0;
    while turns < most && !matches!(explorer.turn(quantum), Waits::Nothing | Waits::Again(4..)) {
        turns += 1;
    }
    (explorer.ended, explorer.counts)
}

/// The page of a script before its first step, to be visited with any texts.
struct Page<'s> {
    pages: Pages<'s>,
    world: World,
}

impl<'s> Page<'s> {
    fn new(store: &'s Store, source: &str) -> Page<'s> {
        let mut world = World::new(&renderer_page::heap(1 << 32));
        let mut pages = Pages::new(store);
        pages.interpreter.asks_sources = true;
        pages.open(&mut world, &Visit::of(&VISIT));
        let parser = Pages::parser(&world);
        let markup = Value::name(store.name(&document(source)).0);
        Parser::feed(&mut world.mem, parser, markup);
        Parser::close(&mut world.mem, parser);
        Page { pages, world }
    }

    /// What the script prints that finds these texts, its questions answered by its own operations.
    fn visit(&mut self, held: &[(String, String)]) -> Vec<String> {
        let first = self.world.fork();
        run(&mut self.pages, &mut self.world, held);
        drop(self.world.switch(first));
        std::mem::take(&mut self.pages.interpreter.printed)
    }
}

fn run(pages: &mut Pages<'_>, world: &mut World, held: &[(String, String)]) {
    let store = pages.store;
    loop {
        match pages.run(world, &mut Work::new(1 << 20)) {
            Rest::Quantum | Rest::Script(Script::Quantum) => {}
            Rest::Full | Rest::Script(Script::Full) => world.collect(),
            Rest::Script(Script::Missing(code)) => {
                renderer_js::make(store, code, 1 << 20).expect("built")
            }
            Rest::Script(Script::Read { text, entry, .. }) => {
                renderer_js::read(store, world, text, entry, 1 << 20).expect("built")
            }
            Rest::Waits { .. } => {}
            Rest::Script(Script::Pattern(id)) => renderer_js::pattern::make(store, id, 1 << 20),
            Rest::Script(Script::Source { source, .. }) => {
                let source = store.text(source).to_string();
                let (_, text) = held
                    .iter()
                    .find(|held| held.0 == source)
                    .expect("a source it read before");
                machine::give(&mut world.stack, Value::name(store.name(text).0));
            }
            Rest::Script(Script::Fork { likely, .. }) => {
                let path = Pages::path(world);
                let yes = likely.expect("a text answers every question about it");
                world.mem.edit(path).answer(yes);
            }
            Rest::Done => return,
            rest => panic!("a page rests for {rest:?}"),
        }
    }
}

/// Every path of the script that was given no answer, as what it held and what it printed, in order; and the counts.
fn solve(source: &str) -> (Vec<(String, String)>, Counts, usize) {
    let (ends, counts) = explore(source, 1000);
    for quantum in [1, 7] {
        // A search that has not ended when its arm's turn comes lets the arm run with its answer given, and a path found from
        // there can end before the arm's own text is found and leads to it once more.
        let [other, same] = [explore(source, quantum).0, ends.clone()].map(|mut ends| {
            ends.retain(|end| end.given == 0);
            ends.sort_by_key(|end| (end.printed.clone(), end.held.clone()));
            ends.dedup();
            ends
        });
        let lacks: Vec<_> = same.iter().filter(|end| !other.contains(end)).collect();
        assert!(lacks.is_empty(), "in turns of {quantum}: {lacks:?}");
        let is_new = |end: &&End| !same.iter().any(|of| of.printed == end.printed);
        let new: Vec<_> = other.iter().filter(is_new).collect();
        assert!(new.is_empty(), "in turns of {quantum} alone: {new:?}");
    }
    let given = ends.iter().filter(|end| end.given > 0).count();
    let store = renderer_page::asked_store();
    let mut page = Page::new(&store, source);
    let mut free = Vec::new();
    for end in ends.iter().filter(|end| end.given == 0) {
        assert_eq!(
            page.visit(&end.held),
            end.printed,
            "a page that finds {:?}",
            end.held
        );
        let held: Vec<_> = end.held.iter().map(|(_, text)| text.as_str()).collect();
        free.push((held.join(" "), end.printed.join(" / ")));
    }
    free.sort();
    (free, counts, given)
}

fn check(source: &str, expected: &[(&str, &str)], solved: u32) {
    let (free, counts, given) = solve(source);
    let expected: Vec<_> = expected
        .iter()
        .map(|(held, printed)| (held.to_string(), printed.to_string()))
        .collect();
    assert_eq!(free, expected, "{counts:?}");
    assert_eq!(
        (counts, given),
        (
            Counts {
                solved,
                ..Counts::default()
            },
            0
        )
    );
}

#[test]
fn both_arms_of_a_comparison_run_with_a_text_that_leads_there() {
    check(
        "var h = unknown('location.hash', '#home'), page = h.slice(1);
        if (page === 'admin') print('admin', h); else print('other', h);",
        &[
            ("#admin", "admin unknown(location.hash) #admin"),
            ("#home", "other unknown(location.hash) #home"),
        ],
        1,
    );
}

#[test]
fn a_part_is_solved_with_all_that_was_asked_before() {
    check(
        "var h = unknown('location.hash', '#xy=7');
        if (h.slice(0, 4) === '#id=') {
          var id = h.slice(4);
          if (id === 'new') print('new'); else if ('item-' + id == 'item-42') print('item'); else print('some');
        } else print('no id');",
        &[("#id=42", "item"), ("#id=7", "some"), ("#id=new", "new"), ("#xy=7", "no id")],
        3,
    );
}

#[test]
fn a_loop_over_a_text_is_solved_unit_by_unit() {
    check(
        "var h = unknown('h', '?????'), n = 0;
        while (n < 3 && h.slice(n, n + 1) === 'key'.slice(n, n + 1)) n++;
        print(n);",
        &[
            ("?????", "0"),
            ("k????", "1"),
            ("ke???", "2"),
            ("key??", "3"),
        ],
        3,
    );
}

#[test]
fn two_sources_are_solved_each_from_its_own_read() {
    check(
        "var a = unknown('a', '1'); if (a === 'x') print('ax');
        var b = unknown('b', '2'); if (b === 'y') print('by', a);",
        &[
            ("1 2", ""),
            ("1 y", "by unknown(a) 1"),
            ("x 2", "ax"),
            ("x y", "ax / by x"),
        ],
        3,
    );
}

/// Joined with what the page puts before it no text is the other: the arm is not run at all.
#[test]
fn an_arm_no_text_leads_to_is_not_run() {
    let source = "var h = unknown('h', 'a'); if ('id=' + h === 'name') print('never'); else print('always');";
    let (free, counts, given) = solve(source);
    assert_eq!(free, [("a".into(), "always".into())]);
    assert_eq!(
        (counts, given),
        (
            Counts {
                proven: 1,
                ..Counts::default()
            },
            0
        )
    );
}

/// A question the domain does not hold is no proof: the arm runs with its answer given.
#[test]
fn an_arm_without_a_text_runs_all_the_same() {
    let source = "var h = unknown('h', 'b'); if (h < 'aa') print('before'); else print('behind');";
    let (ends, counts) = explore(source, 1000);
    let printed: Vec<_> = ends
        .iter()
        .map(|end| (end.given, end.printed.concat()))
        .collect();
    assert_eq!(printed, [(0, "behind".into()), (1, "before".into())]);
    assert_eq!(
        counts,
        Counts {
            given: 1,
            ..Counts::default()
        }
    );
}

/// A cut that took all there was takes less of a longer text: that no text is both proves nothing.
#[test]
fn a_cut_that_took_all_proves_nothing() {
    let source = "var h = unknown('h', '#id=');
        if (h.slice(0, 4) === '#id=') { if (h === '#id=5') print('five'); else print('id'); } else print('no id');";
    let (free, counts, given) = solve(source);
    let printed: Vec<_> = free.iter().map(|(_, printed)| &printed[..]).collect();
    assert_eq!(printed, ["no id", "id", "five"], "{free:?}");
    assert_eq!((counts.proven, given), (0, 0));
}

/// A question of the whole text is solved from an empty one.
#[test]
fn an_empty_text_is_solved() {
    check(
        "var h = unknown('h', ''); if (h) { if ('#' + h === '#a') print('a'); else print('some'); } else print('none');",
        &[("", "none"), ("a", "a"), ("b", "some")],
        2,
    );
}

/// The cut took nothing, but where it was cut says where units of a longer text would be.
#[test]
fn a_cut_that_took_nothing_is_solved() {
    let source = "var h = unknown('h', ''); if (h.slice(1) === 'admin') print('admin'); else print('other');";
    let (free, counts, given) = solve(source);
    assert_eq!(
        free,
        [
            ("".into(), "other".into()),
            ("aadmin".into(), "admin".into())
        ]
    );
    assert_eq!((counts.solved, counts.strayed, given), (1, 0, 0));
}

/// An answer kept as a value is the question where it is asked for.
#[test]
fn a_comparison_kept_in_a_variable_is_solved() {
    check(
        "var h = unknown('h', 'a'), ok = h === 'b', not = !ok, long = !!h.slice(1);
        if (!not && ok === true) print('b', h === 'b'); else if (long === false) print('short'); else print('long', not != true);",
        &[
            ("a", "short"),
            ("aa", "long false"),
            ("b", "b true"),
        ],
        2,
    );
}

/// `location.hash` read as many pages do: a name, what stands behind its first `=`, and up to the next `&`.
#[test]
fn a_value_behind_its_name_is_solved() {
    check(
        "var h = unknown('h', '#a=1'), at = h.indexOf('='), name = h.slice(1, at), rest = h.slice(at + 1);
        if (at < 0) print('none'); else if (name === 'id') {
          var end = rest.indexOf('&'), id = end === -1 ? rest : rest.slice(0, end);
          print(id === '7' ? 'seven' : 'other', end !== -1);
        } else print('another');",
        &[
            ("", "none"),
            ("#a=1", "another"),
            ("#id=&", "other true"),
            ("#id=1", "other false"),
            ("#id=7", "seven false"),
            ("#id=7&", "seven true"),
        ],
        5,
    );
}

/// An address taken apart as routers do: the path is what comes before `?` and `#`, whichever is first.
#[test]
fn a_route_is_solved_from_an_address_that_is_taken_apart() {
    let routes = ["/", "/a", "/account", "/signin"].map(|path| path.to_string());
    let ends = ["", "#", "?", "#?", "?#"];
    let all = routes
        .iter()
        .flat_map(|path| ends.map(|end| format!("{path}{end}")));
    let texts = all.map(|text| vec![("h".to_string(), text)]);
    let given = only_given(
        "var h = '/' + unknown('h', '').slice(1), hash = h.indexOf('#'), query = h.indexOf('?'), path;
        if (hash < query && hash >= 0) query = -1;
        if (query > -1) path = h.slice(0, query);
        if (hash > -1) path = path || h.slice(0, hash);
        if (path == null) path = h;
        if (!path.startsWith('/')) print('no path');
        var routes = [['signin', /^\\/signin\\/?$/i], ['account', /^\\/account(?:\\/([^/]+?))?\\/?$/i], ['index', /^\\/?$/i]];
        var route = routes.find(route => route[1].test(path));
        print(route ? route[0] : 'none');",
        &texts.collect::<Vec<_>>(),
    );
    assert_eq!(given.0, 0);
}

/// A class from outside that a rule of the page's sheet is about: the style that a script asks for has both answers.
#[test]
fn a_style_by_a_class_from_outside_is_solved() {
    check(
        "var h = unknown('h', '#a'), sheet = document.createElement('style'), root = document.documentElement;
        sheet.textContent = '.on { color: lime } #none .off { color: red }'; root.append(sheet); root.className = h.slice(1);
        print(getComputedStyle(root).color === 'rgb(0, 255, 0)' ? 'on' : 'off');",
        &[("#a", "off"), ("#on", "on")],
        1,
    );
}

/// A length is a question like any other, and a cut counted by it is one from the end.
#[test]
fn a_length_is_solved() {
    let source = "var h = unknown('h', 'ab');
        if (h.length > 3) print(h.slice(0, h.length - 1) === 'abcd' ? 'abcd' : 'long'); else print(h.length ? 'short' : 'none');";
    let (free, counts, given) = solve(source);
    let free: Vec<_> = free
        .iter()
        .map(|(h, printed)| (&h[..], &printed[..]))
        .collect();
    let expected = [
        ("", "none"),
        ("aaaa", "long"),
        ("ab", "short"),
        ("abcda", "abcd"),
    ];
    assert_eq!(free, expected);
    // Whether a text of more than three units has any is not asked.
    assert_eq!((counts.solved, counts.proven, given), (3, 0, 0));
}

/// The parameters of an address, read as pages do without a library.
#[test]
fn a_parameter_is_solved() {
    let source = "var q = unknown('q', '?a=1'), pairs = q.slice(1).split('&'), i = 0, id;
        while (i < pairs.length) { var pair = pairs[i].split('='); if (pair[0] === 'id') id = pair[1]; i++; }
        if (id === '7') print('seven'); else if (id && id.startsWith('ad')) print('ad'); else print('other');";
    let (ends, _) = explore(source, 1000);
    let has = |held: &str, printed: &str| {
        ends.iter()
            .any(|end| end.given == 0 && end.held[0].1 == held && end.printed == [printed])
    };
    for (held, printed) in [
        ("?a=1", "other"),
        ("?id=7", "seven"),
        ("?id=ad", "ad"),
        ("?&id=7", "seven"),
    ] {
        assert!(has(held, printed), "{held} is not found to print {printed}");
    }
}

/// ECMAScript §23.1.3.16 Array.prototype.includes: whether a text is one of many is one question, and which one it is another
/// for whoever asks.
#[test]
fn a_text_that_is_looked_for_in_a_list_is_solved() {
    let names: Vec<String> = (0..20).map(|i| format!("'name{i}'")).collect();
    let source = format!(
        "var h = unknown('h', '#home'), names = [{}];
        if (names.includes(h.slice(1))) print('known'); else print('other');
        if (['a', 'b'].indexOf(h) === 1) print('second');",
        names.join(",")
    );
    let (free, counts, _) = solve(&source);
    let expected = [
        ("#home", "other"),
        ("#name0", "known"),
        ("a", "other"),
        ("b", "other / second"),
    ];
    let expected = expected.map(|(h, printed)| (h.to_string(), printed.to_string()));
    assert_eq!(free, expected);
    // No name of the first list is in the second, whichever of the two it is.
    assert_eq!((counts.solved, counts.proven), (3, 2));
}

/// A callback that answers with a comparison: the array's method asks the path what that is, once for each element.
#[test]
fn what_a_callback_answers_is_solved() {
    check(
        "var h = unknown('h', 'x');
        print(['a', 'b'].some(n => n === h), ['a', 'b'].filter(n => n !== h).length);",
        &[("a", "true 1"), ("b", "true 1"), ("x", "false 2")],
        2,
    );
}

/// How i18next-browser-languagedetector looks for the language in an address, as saved bundles hold it.
#[test]
fn a_library_that_reads_the_address_is_solved() {
    let source = "var t = { lookupQuerystring: 'lng' }, n;
        if (typeof window < 'u') {
          var s = window.location.search;
          !window.location.search && window.location.hash && window.location.hash.indexOf('?') > -1 &&
            (s = window.location.hash.substring(window.location.hash.indexOf('?')));
          for (var i = s.substring(1), o = i.split('&'), r = 0; r < o.length; r++) {
            var a = o[r].indexOf('=');
            if (a > 0) {
              var l = o[r].substring(0, a);
              l === t.lookupQuerystring && (n = o[r].substring(a + 1));
            }
          }
        }
        print(n === undefined ? 'none' : n === 'de' ? 'german' : 'other');";
    let (ends, _) = explore(source, 1000);
    for printed in ["none", "other", "german"] {
        let found = |end: &&End| end.given == 0 && end.printed == [printed];
        let end = ends.iter().find(found);
        let held = &end
            .unwrap_or_else(|| panic!("nothing leads to {printed}"))
            .held;
        println!("{held:?} leads to {printed}");
    }
}

/// ECMAScript §22.2.6 Properties of the RegExp Prototype Object: whoever looks for a pattern in a text from outside asks the path,
/// and what it cuts out is a part of that text.
#[test]
fn what_a_pattern_finds_is_solved() {
    let source = "var h = unknown('h', ''), tab = h.match(/^#tab-(\\w+)$/), n = /^#(\\d)$/.exec(h);
        if (tab) print(tab[1] === 'x' ? 'x' : 'tab');
        else if (n) print(n[1] === '7' ? 'seven' : 'digit');
        else print(h.replace(/^#/, '') === 'b' ? 'b' : 'other');";
    let expected = [
        ("", "other"),
        ("#", "other"),
        ("#0", "digit"),
        ("#7", "seven"),
        ("#tab-a", "tab"),
        ("#tab-x", "x"),
        ("b", "b"),
    ];
    let (free, _, _) = solve(source);
    let free: Vec<_> = free.iter().map(|(h, p)| (&h[..], &p[..])).collect();
    assert_eq!(free, expected);
}

/// Built-ins that take an unknown text among others say what they make of it, and none stops the script.
#[test]
fn built_ins_take_an_unknown() {
    let (free, _, _) = solve(
        "var h = unknown('h', 'x');
        print([h, 'b'].join('+') === 'x+b', String([h]) === 'x', '' + [[h]] === 'x', 'axe'.includes(h));
        print(new Error(h).message === 'x', 'abc'.replace('b', h), 'x'.repeat(h.length), encodeURIComponent(h));",
    );
    assert!(free.iter().any(|(held, _)| held == "x"), "{free:?}");
}

/// ECMAScript §25.5.2.2 SerializeJSONProperty: a text that needs no escape stands in the JSON text as it is, wherever it stands.
#[test]
fn a_text_inside_json_is_solved() {
    let source = "var h = unknown('h', 'a'), all = JSON.stringify({ to: h, list: [1] });
        if (all === '{\"to\":\"me\",\"list\":[1]}') print('me');
        else if (JSON.stringify(h) === '\"you\"') print('you'); else print('other');";
    let (free, counts, given) = solve(source);
    let free: Vec<_> = free.iter().map(|(h, p)| (&h[..], &p[..])).collect();
    let expected = [
        ("\"", "other"),
        ("a", "other"),
        ("me", "me"),
        ("you", "you"),
    ];
    assert_eq!(free, expected);
    println!("{counts:?} {given}");
}

/// The function that most pages without a library read a parameter with, by a pattern made of its name.
#[test]
fn a_parameter_that_a_pattern_finds_is_solved() {
    let source = "function get(name, url) {
          name = name.replace(/[\\[\\]]/g, '\\\\$&');
          var found = new RegExp('[?&]' + name + '(=([^&#]*)|&|#|$)').exec(url);
          if (!found) return null;
          if (!found[2]) return '';
          return decodeURIComponent(found[2].replace(/\\+/g, ' '));
        }
        var id = get('id', location.search), tab = location.hash.match(/^#tab-(\\w+)$/);
        print(id === null ? 'none' : id === '7' ? 'seven' : id === 'a b' ? 'spaced' : 'other');
        if (tab && tab[1] === 'x') print('x');";
    let (ends, _) = explore(source, 1000);
    for printed in ["none", "other", "seven", "spaced", "none / x", "seven / x"] {
        let found = |end: &&End| end.given == 0 && end.printed.join(" / ") == printed;
        let end = ends.iter().find(found);
        let held = &end
            .unwrap_or_else(|| panic!("nothing leads to {printed}: {ends:?}"))
            .held;
        println!("{held:?} leads to {printed}");
    }
}

/// ECMAScript §25.5.1 JSON.parse of a text from outside: a page's message, a stored value or a reply. A string inside is a part of
/// the text, so another is sought in its place.
#[test]
fn a_value_inside_json_is_solved() {
    let source =
        "var h = unknown('h', '{\"user\":{\"role\":\"guest\",\"id\":5},\"tags\":[\"a\"]}');
        try {
          var got = JSON.parse(h);
          if (got.user.role === 'admin') print('admin ' + got.tags[0]);
          else if (got.tags[0].startsWith('x')) print('tag');
          else print('guest', got.user.id === 5);
        } catch (e) { print(e.name); }";
    let (free, _, _) = solve(source);
    let has = |held: &str, printed: &str| free.iter().any(|(h, p)| h == held && p == printed);
    assert!(has("", "SyntaxError"));
    let user = |role: &str, tag: &str| {
        format!("{{\"user\":{{\"role\":\"{role}\",\"id\":5}},\"tags\":[\"{tag}\"]}}")
    };
    assert!(has(&user("guest", "a"), "guest unknown() true"));
    assert!(has(&user("admin", "a"), "unknown() admin a"));
    assert!(has(&user("guest", "x"), "tag"));
}

/// `object[key]` with a key from outside, as a page looks up a route: each of the object's keys is a text to seek.
/// A value that would end the piece it stands in where it is written as itself, so that only its escape leads there: the first text
/// that has an `&` in the place has no value any more.
#[test]
fn a_text_that_moves_its_own_place_is_not_the_last() {
    let source = "var h = unknown('h', '?b=1'), m = /[?&]b=([^&]*)/.exec(h);
        if (m && decodeURIComponent(m[1]) === '&') print('found');";
    let (free, _, _) = solve(source);
    assert!(
        free.contains(&("?b=%26".into(), "found".into())),
        "{free:?}"
    );
}

#[test]
fn a_key_from_outside_is_solved() {
    let source = "var h = unknown('h', ''), routes = { home: () => 'home', edit: () => 'edit', 'a-b': () => 'both' };
        var route = routes[h.slice(1)], sent = { __proto__: null };
        print(route ? route() : 'none'); sent[h] = 1; print(Object.keys(sent).length, h in sent);";
    let (free, _, _) = solve(source);
    let free: Vec<_> = free.iter().map(|(h, p)| (&h[..], &p[..])).collect();
    let printed = |held: &str| free.iter().find(|(h, _)| h.get(1..) == Some(held));
    for (held, route) in [("home", "home"), ("edit", "edit"), ("a-b", "both")] {
        let printed = printed(held).unwrap_or_else(|| panic!("nothing leads to {held}: {free:?}"));
        assert_eq!(printed.1, format!("{route} / 1 true"));
    }
    assert!(free.contains(&("", "none / 1 true")), "{free:?}");
}

/// A text that is compared in one case is sought in it, whatever the one at hand has.
#[test]
fn a_text_in_another_case_is_solved() {
    let source = "var h = unknown('h', 'Home');
        print(h.toLowerCase() === 'edit' ? 'edit' : 'some', h.toUpperCase().startsWith('A-') ? 'a' : 'none');";
    let (free, _, _) = solve(source);
    let begins = |held: &str, printed: &str| {
        let is_it = |(h, p): &&(String, String)| h.to_lowercase().starts_with(held) && p == printed;
        free.iter().any(|of| is_it(&of))
    };
    assert!(
        begins("home", "some none") && begins("edit", "edit none") && begins("a-", "some a"),
        "{free:?}"
    );
}

/// What lies behind a text of several units, where the end comes before it, and where a path was told that the text is there and has none at hand.
#[test]
fn a_cut_behind_a_text_that_is_not_there_is_empty() {
    let source = "var h = unknown('h', 'xaby'), at = h.indexOf('ab');
        if (at >= 0) print(h.slice(at + 2, -3) + '.', h.slice(0, at) + '.'); else print('none');
        if (h.length < 2 && h.split('ab').length > 1) print(h.split('ab')[1] + '.');";
    let (free, _, _) = solve(source);
    let has = |printed: &str| free.iter().any(|(_, p)| p.starts_with(printed));
    assert!(has("unknown() . unknown() x.") && has("none"), "{free:?}");
}

/// Chooses by a fixed row of numbers.
struct Chance(u64);

impl Chance {
    fn pick<'a>(&mut self, of: &[&'a str]) -> &'a str {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        of[(self.0 >> 33) as usize % of.len()]
    }

    /// A script that asks three questions of what it reads.
    fn script(&mut self, reads: &str, texts: &[&str], numbers: &[&str]) -> String {
        let mut source = format!("var {reads}, s = '', ok;\n");
        for i in 0..3 {
            let (text, how) = (self.pick(texts), self.pick(&["===", "===", "!=="]));
            let number = self.pick(numbers);
            let order = self.pick(&["<", "<=", ">", ">=", "===", "!=="]);
            let count = self.pick(&["-1", "0", "1", "2", "3"]);
            let other = self.pick(&["''", "'a'", "'b'", "'ab'", "'bc'", "'abc'", "'aab'", "'bb'"]);
            let asked = match self.pick(&["compare", "compare", "compare", "number", "truth"]) {
                "truth" => text.to_string(),
                "number" if !number.is_empty() => format!("{number} {order} {count}"),
                _ => format!("{text} {how} {other}"),
            };
            let asked = match self.pick(&["asked", "asked", "not", "kept"]) {
                "not" => format!("!({asked})"),
                "kept" => format!("(ok = !({asked}), ok === false)"),
                _ => asked,
            };
            let asked = match self.pick(&["asked", "asked", "asked", "asked", "holds"]) {
                "holds" if !number.is_empty() => {
                    let how = self.pick(&["includes", "startsWith", "endsWith"]);
                    format!("h.{how}({other})")
                }
                _ => asked,
            };
            let early = self.pick(&["", "", "print(s); "]);
            source += &format!("if ({asked}) {{ s += '{i}'; {early}}}\n");
        }
        source + "print(s);"
    }
}

/// Every text of up to `most` of the letters.
fn texts_of(letters: &[&str], most: u32) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut from = 0;
    for _ in 0..most {
        let to = all.len();
        let longer = |i: usize| letters.iter().map(move |letter| (i, *letter));
        let more: Vec<_> = (from..to).flat_map(longer).collect();
        all.extend(
            more.into_iter()
                .map(|(i, letter)| all[i].clone() + letter)
                .collect::<Vec<_>>(),
        );
        from = to;
    }
    all
}

fn texts(most: u32) -> Vec<String> {
    texts_of(&["a", "b", "c"], most)
}

/// Runs the script as a page on each of these texts, and checks that some path of the solver prints what the page does, and
/// that a page prints the same as each path that was given no answer. How many pages took a path that was only run with an
/// answer given.
fn only_given(source: &str, held: &[Vec<(String, String)>]) -> (usize, Counts) {
    let (ends, counts) = explore(source, 1000);
    let store = renderer_page::asked_store();
    let mut page = Page::new(&store, source);
    for end in ends.iter().filter(|end| end.given == 0) {
        let printed = page.visit(&end.held);
        assert_eq!(printed, end.printed, "{end:?}\n{source}");
    }
    let given = held.iter().filter(|held| {
        let printed = page.visit(held);
        let same = ends.iter().filter(|end| end.printed == printed);
        let least = same.map(|end| end.given).min();
        let least = least.unwrap_or_else(|| {
            panic!("a page that finds {held:?} prints {printed:?}: {counts:?} {ends:?}\n{source}")
        });
        least > 0
    });
    (given.count(), counts)
}

/// Small scripts by chance, each run as a page on every short text. The number of pages whose text the solver did not find may
/// only fall: those there are compare a text that is joined of two parts of one source.
#[test]
fn no_path_a_page_can_take_is_missing() {
    let mut chance = Chance(0x2545_F491_4F6C_DD1D);
    let texts = texts(4)
        .into_iter()
        .map(|text| vec![("h".to_string(), text)]);
    let texts: Vec<_> = texts.collect();
    let (mut given, mut proven) = (0, 0);
    for _ in 0..100 {
        let example = chance.pick(&["", "a", "b", "ab", "abc", "ca"]);
        let source = chance.script(
            &format!("h = unknown('h', '{example}')"),
            &[
                "h",
                "h",
                "'a' + h",
                "h + 'b'",
                "h.slice(0, 1)",
                "h.slice(1)",
                "h.slice(-1)",
                "h.slice(1, 3) + 'c'",
                "h.slice(0, 3).slice(-1)",
                "('b' + h.slice(1)).slice(0, 2)",
                "h.slice(h.indexOf('b') + 1)",
                "h.slice(0, h.indexOf('b'))",
                "h.slice(h.indexOf('a'), h.indexOf('b'))",
                "h.slice(h.indexOf('a') + 2)",
                "h.slice(0, h.length - 1)",
                "h.slice(h.length - 2)",
                "h.slice(1).slice(h.slice(1).indexOf('a') + 1)",
                "h.substring(1)",
                "h.substring(2, 1)",
                "h.substring(0, h.indexOf('b'))",
                "h.substring(h.indexOf('a') + 1)",
                "h.substring(h.length - 1)",
                "h.substring(h.indexOf('b'), h.indexOf('a'))",
                "h.substr(1, 2)",
                "h.substr(-2, 2)",
                "h.substr(-2, 1)",
                "h.substr(0, h.indexOf('c'))",
                "h.substr(h.indexOf('b'))",
                "h.charAt(0)",
                "h.charAt(h.length - 1)",
                "h.charAt(h.indexOf('a') + 1)",
                "h.at(-1)",
                "h.at(1)",
                "h[0]",
                "h[1]",
                "(h[1] + h.substring(2))",
                "(['b', 'ab', ''].includes(h.slice(1)) ? 'a' : h)",
            ],
            &[
                "h.length",
                "h.indexOf('b')",
                "(h.indexOf('a') + 1)",
                "h.slice(1).indexOf('c')",
                "(h.length - 1)",
                "(h.indexOf('a') < h.indexOf('b') ? 1 : 2)",
                "(h.slice(1).indexOf('b') + 1 >= h.indexOf('ca') ? 1 : 2)",
                "['a', 'bc', 'ab', 'a'].indexOf(h)",
                "['a', 'b', 'c'].indexOf(h.charAt(1))",
            ],
        );
        let (only, counts) = only_given(&source, &texts);
        given += only;
        proven += counts.proven;
    }
    println!(
        "{given} of {} pages, {proven} arms proven",
        100 * texts.len()
    );
    assert!(given <= 5 && proven > 30, "{given} {proven}");
}

/// Two numbers of one text compared, each with something added: a page that has either answer is found for every text.
#[test]
fn two_places_in_a_text_are_compared() {
    let mut chance = Chance(0x2545_F491_4F6C_DD1D);
    let texts = texts(4)
        .into_iter()
        .map(|text| vec![("h".to_string(), text)]);
    let texts: Vec<_> = texts.collect();
    let sides = [
        "h.indexOf('a')",
        "h.indexOf('ab')",
        "h.indexOf('b')",
        "h.indexOf('ba')",
        "h.length",
    ];
    for _ in 0..150 {
        let mut side = || {
            format!(
                "{} + {}",
                chance.pick(&sides),
                chance.pick(&["0", "0", "1", "2", "-1", "-2"])
            )
        };
        let (a, b) = (side(), side());
        let compare = chance.pick(&["<", "<=", ">", ">=", "===", "!=="]);
        let source = format!("var h = unknown('h', ''); print({a} {compare} {b} ? 1 : 2)");
        let (given, _) = only_given(&source, &texts);
        assert_eq!(given, 0, "{source}");
    }
}

/// Texts that are split have any number of pieces, so the solver goes on without end: what a page prints for a short text has to
/// be found in a few hundred turns.
#[test]
fn no_path_through_a_split_is_missing() {
    let mut chance = Chance(0x2545_F491_4F6C_DD1D);
    let texts = texts(3)
        .into_iter()
        .map(|text| vec![("h".to_string(), text)]);
    let texts: Vec<_> = texts.collect();
    let mut given = 0;
    for _ in 0..20 {
        let example = chance.pick(&["", "a", "ab", "abc", "ca"]);
        let source = chance.script(
            &format!("h = unknown('h', '{example}'), p = h.split('b')"),
            &[
                "h",
                "p[0]",
                "(p[1] || 'c')",
                "p[p.length - 1]",
                "h.slice(1)",
                "p[0].charAt(0)",
                "p[0].substring(p[0].indexOf('a') + 1)",
            ],
            &["p.length", "h.length"],
        );
        given += only_given(&source, &texts).0;
    }
    println!("{given} of {} pages", 20 * texts.len());
    assert!(given == 0, "{given}");
}

/// The codes of units, what a page computes of them, and the texts it makes of them again.
#[test]
fn no_path_over_the_codes_of_units_is_missing() {
    let mut chance = Chance(0x2545_F491_4F6C_DD1D);
    let texts = texts(3)
        .into_iter()
        .map(|text| vec![("h".to_string(), text)]);
    let texts: Vec<_> = texts.collect();
    let mut given = 0;
    for _ in 0..60 {
        let example = chance.pick(&["", "a", "ab", "abc", "ca"]);
        let source = chance.script(
            &format!("h = unknown('h', '{example}')"),
            &[
                "h",
                "h.charAt(1)",
                "String.fromCharCode(h.charCodeAt(0))",
                "String.fromCharCode(97, h.charCodeAt(1))",
            ],
            &[
                "(h.charCodeAt(0) - 96)",
                "(h.charCodeAt(1) - 96)",
                "(99 - h.codePointAt(0))",
                "(h.charCodeAt(0) & 3)",
                "(-h.charCodeAt(2) + 99)",
                "(~h.charCodeAt(0) + 99)",
                "((h.charCodeAt(h.length - 1) | 32) % 97)",
                "(h.charCodeAt(0) >> 1)",
                "+(h.charCodeAt(0) === 98)",
                "(String(h.charCodeAt(0)) === '97' ? 1 : 2)",
                "h.charCodeAt(-1)",
                "h.length",
            ],
        );
        given += only_given(&source, &texts).0;
    }
    println!("{given} of {} pages", 60 * texts.len());
    assert!(given == 0, "{given}");
}

/// Texts that are decoded, or that spell none, at which the script throws.
#[test]
fn no_path_through_a_decoding_is_missing() {
    let mut chance = Chance(0x2545_F491_4F6C_DD1D);
    let texts = texts_of(&["a", "b", "%61", "%C3%A9", "%"], 3).into_iter();
    let texts: Vec<_> = texts.map(|text| vec![("h".to_string(), text)]).collect();
    let mut given = 0;
    for _ in 0..40 {
        let example = chance.pick(&["", "a", "%62", "b%61", "%"]);
        let source = chance.script(
            &format!("h = unknown('h', '{example}')"),
            &[
                "h",
                "decodeURIComponent(h)",
                "decodeURIComponent(h.slice(1))",
                "('a' + decodeURIComponent(h))",
                "decodeURIComponent(h).slice(1)",
                "decodeURIComponent(h).slice(0, 1)",
                "decodeURIComponent(h).charAt(1)",
                "decodeURIComponent(h.substring(1))",
                "h.at(-1)",
            ],
            &["h.length", "decodeURIComponent(h).length", "h.indexOf('%')"],
        );
        given += only_given(&source, &texts).0;
    }
    println!("{given} of {} pages with escapes", 40 * texts.len());
    assert!(given == 0, "{given}");
}

/// The same with two sources, of whose texts one is sought while the other stays as it is.
#[test]
fn no_path_over_two_sources_is_missing() {
    let mut chance = Chance(0x9E37_79B9_7F4A_7C15);
    let (one, both) = (texts(2), "h k");
    let pair = |a: &String, b: &String| {
        let texts = [a, b].into_iter().cloned();
        both.split(' ').map(String::from).zip(texts).collect()
    };
    let pairs: Vec<Vec<_>> = one
        .iter()
        .flat_map(|a| one.iter().map(move |b| pair(a, b)))
        .collect();
    let mut given = 0;
    for _ in 0..100 {
        let examples = [chance.pick(&["", "a", "ab"]), chance.pick(&["", "b", "ca"])];
        let source = chance.script(
            &format!(
                "h = unknown('h', '{}'), k = unknown('k', '{}')",
                examples[0], examples[1]
            ),
            &[
                "h",
                "k",
                "h + k",
                "k + 'b' + h",
                "h.slice(1) + k",
                "k.slice(0, 1)",
                "(h + k).slice(1)",
                "(h + k).slice((h + k).indexOf('b'))",
                "k.slice(k.indexOf('a') + 1)",
            ],
            &["k.length", "h.indexOf('b')", "(h + k).length"],
        );
        given += only_given(&source, &pairs).0;
    }
    println!("{given} of {} pages", 100 * pairs.len());
    assert!(given <= 88, "{given}");
}

/// The end of a cut is one place of a short text and another of a long one.
#[test]
fn the_end_of_a_cut_is_no_place_of_its_text() {
    check(
        "var h = unknown('h', 'a'), end = h.slice(0, 2).slice(-1);
        if (end === 'a') { if (h === 'ba') print('two'); else print('one'); } else print('none');",
        &[("", "none"), ("a", "one"), ("ba", "two")],
        2,
    );
}

/// Paths that hold more than there is memory for: those that wait let their worlds go, and run again to where they stood.
#[test]
fn worlds_that_have_no_room_are_made_again() {
    let flags: String = (0..4)
        .map(|i| format!("if (h.includes('f{i}')) s += '{i}'; fill();"))
        .collect();
    let source = format!(
        "var h = unknown('h', ''), s = '', kept = [];
        function fill() {{ for (var i = 0; i < 30000; i++) kept.push({{ i: i, s: s }}); }}
        {flags} print(s, kept.length, kept[119999].s);"
    );
    let ends = |ceiling| {
        let store = renderer_page::asked_store();
        let mut explorer = Explorer::within(ceiling, &store, &document(&source), &Visit::of(&[]));
        explorer.tells_held = true;
        let mut turns = 0;
        while explorer.turn(1000) == Waits::New {
            turns += 1;
        }
        assert_eq!(explorer.turn(1000), Waits::Nothing);
        let mut ends: Vec<_> = explorer
            .ended
            .iter()
            .map(|end| format!("{end:?}"))
            .collect();
        ends.sort();
        println!("{turns} turns, {} paths", ends.len());
        ends
    };
    let (free, short) = (ends(1 << 33), ends(1 << 27));
    assert_eq!(free, short);
}

/// A path that takes all there is ends and says so. The others go on.
#[test]
fn a_path_that_takes_all_memory_ends() {
    let store = renderer_page::asked_store();
    let source = "var h = unknown('h', ''), kept = []; if (h === 'a') print('a');
        if (h !== 'b') for (;;) kept.push({ kept: kept }); else print('b');";
    let mut explorer = Explorer::within(1 << 27, &store, &document(source), &Visit::of(&[]));
    explorer.tells_held = true;
    while explorer.turn(1000) != Waits::Nothing {}
    let ends = explorer.ended.iter();
    let mut ends: Vec<_> = ends
        .map(|end| (&end.held[0].1[..], end.printed.join(" "), end.gap))
        .collect();
    ends.sort();
    let endless = Some(NO_ROOM);
    let expected = [("", "", endless), ("a", "a", endless), ("b", "b", None)];
    assert_eq!(
        ends,
        expected.map(|(h, printed, gap)| (h, printed.to_string(), gap))
    );
}

/// An instance of a module whose `put` writes a number to its memory, whose `run` gives what the import `f` returns and that number together,
/// and whose `spin` never ends.
fn module(rest: &str) -> String {
    format!(
        "var h = unknown('h', 'a'), of = new WebAssembly.Module(Uint8Array.fromBase64('AGFzbQEAAAABEARgAAF/YAF/AGAAAX9gAAACBwEBbQFmAAADBAMBAgMFBAEBAQEHFAMDcHV0AAEDcnVuAAIEc3BpbgADCh4DCQBBACAANgIACwoAEABBACgCAGoLBwADQAwACwsAGARuYW1lAREDAQNwdXQCA3J1bgMEc3Bpbg==')),
            made = new WebAssembly.Instance(of, {{ m: {{ f() {{ if (h === 'b') {{ made.put(7); return 1; }} return 2; }} }} }}).exports;
        {rest}"
    )
}

/// The question is asked inside a call from the module, and each arm goes on in it with a memory of its own.
#[test]
fn a_path_forks_inside_a_module() {
    let source = module("made.put(3); print(made.run());");
    check(&source, &[("a", "5"), ("b", "8")], 1);
}

/// A loop of a module that never ends is the page's right, and the other paths go on.
#[test]
fn a_module_that_never_ends_holds_no_path_but_its_own() {
    let source = module("if (h !== 'b') { print('spins'); made.spin(); } print('goes on');");
    let (ends, _) = explore_for(&source, 1000, 200);
    // One more calls the import, which nothing in the page does.
    assert!(!ends.is_empty(), "the other path ends");
    for end in ends {
        let held = (&end.held[0].0[..], &end.held[0].1[..]);
        assert_eq!(
            (held, &end.printed[..]),
            (("h", "b"), &["goes on".to_owned()][..])
        );
    }
}

/// The paths that were given no answer, whatever was given on others before their text was found.
fn leads(source: &str, expected: &[(&str, &str)]) {
    let free = solve(source).0;
    let free: Vec<_> = free
        .iter()
        .map(|(held, printed)| (&held[..], &printed[..]))
        .collect();
    assert_eq!(free, expected);
}

/// A name that a page asks its address for is one question, whatever else stands there. One more goes behind those that are there.
#[test]
fn a_parameter_of_an_address_is_solved() {
    leads(
        "var q = new URLSearchParams(unknown('location.search', '?a=1'));
        print(q.has('id') ? q.get('b b') === null ? 'some' : 'both' : 'none');",
        &[
            ("?a=1", "none"),
            ("?a=1&id", "some"),
            ("?a=1&id&b+b", "both"),
            ("?a=1&id&b+b=", "both"),
        ],
    );
    leads(
        "var q = new URLSearchParams(unknown('location.search', '?a=1'));
        print(q.get('b') === '<p id=x>' ? 'found' : 'none');",
        &[
            ("?a=1", "none"),
            ("?a=1&b", "none"),
            ("?a=1&b=", "none"),
            ("?a=1&b=%3Cp+id=x%3E", "found"),
        ],
    );
}

/// The parts of an address that is made of a text from outside, and what the parser asks of it: whether it leaves all of it as it
/// is, and where its parts begin.
#[test]
fn an_address_made_of_an_unknown_is_solved() {
    leads(
        "var u = new URL('/item/' + unknown('id', '7'), 'https://a.test/x?y');
        print(u.pathname === '/item/new' ? 'new' : 'some', u.host, u.search ? 'search' : 'none');",
        &[
            ("#", "some a.test none"),
            (".", "some a.test none"),
            ("7", "some a.test none"),
            ("?", "some a.test none"),
            ("?#", "some a.test none"),
            ("?a", "some a.test search"),
            ("?a#", "some a.test search"),
            ("new", "new a.test none"),
            ("new#", "new a.test none"),
            ("new?", "new a.test none"),
            ("new?#", "new a.test none"),
            ("new?a", "new a.test search"),
            ("new?a#", "new a.test search"),
        ],
    );
    // Two slashes behind a `?` are none that a host stands behind.
    leads(
        "var u = new URL('/?' + unknown('at', '//x'), 'https://a.test/'); print(u.host, u.search ? 'search' : 'none');",
        &[
            ("", "a.test none"),
            (" ", "a.test none"),
            ("#", "a.test none"),
            ("//x", "a.test search"),
            ("a#", "a.test search"),
        ],
    );
    // What is encoded stays a text, whatever the page asks of it.
    leads(
        "var u = new URL('/' + unknown('id', '\u{e9}'), 'https://a.test/');
        print(u.pathname === undefined ? 'none' : typeof u.pathname, u.origin);",
        &["", "#", "?", "?#", "\u{e9}"].map(|id| (id, "string https://a.test")),
    );
    leads(
        "var u = new URL('https://a.test/?q=1' + unknown('hash', '#k'));
        print(u.pathname, u.hash === '#new' ? 'new' : 'some');",
        &[
            ("", "/ some"),
            (" ", "/ some"),
            ("#", "/ some"),
            ("#k", "/ some"),
            ("#new", "/ new"),
        ],
    );
}

/// A value that is another than the page asked for answers that by itself: the next that it asks, or the end, is a path of its own.
#[test]
fn a_text_that_answers_unasked_is_a_path() {
    leads(
        "var v = JSON.parse(unknown('h', '{}')).a;
        if (v === undefined) print('none'); else if (v === null) print('null'); else print('some');",
        &[("", ""), (r#"{"a":1}"#, "some"), (r#"{"a":null}"#, "null"), ("{}", "none")],
    );
    leads(
        "var v = JSON.parse(unknown('h', '{}')); print(Array.isArray(v.a) ? 'list' : 'other');",
        &[("", ""), (r#"{"a":[null]}"#, "list"), ("{}", "other")],
    );
}

/// JSON that was computed has no text of a source behind its values: what is asked of them is given, and nothing is sought.
#[test]
fn a_value_of_computed_json_is_asked() {
    let source = "var v = JSON.parse('[' + unknown('h', 'ab').length + ']')[0];
        print(v === 5 ? 'five' : 'some', typeof v === 'string');";
    let mut ends: Vec<_> = explore(source, 1000).0;
    ends.sort_by_key(|end| end.printed.clone());
    let printed: Vec<_> = ends.iter().map(|end| end.printed.join(" ")).collect();
    assert_eq!(printed, ["", "five false", "some unknown() false"]);
}

/// A key of a map that is unknown is each of the keys there, or one of its own that is there from then on.
#[test]
fn an_unknown_key_of_a_map_is_solved() {
    leads(
        "var h = unknown('h', ''), m = new Map([['a', 1], ['b', 2], [3, 'three']]);
        var had = m.has(h); m.set(h, 'new');
        print(had, m.size, m.get(h), m.get('a'), m.get('c'), [...m.keys()].length);",
        &[
            ("", "false 4 new 1 undefined 4"),
            ("a", "true 3 new new undefined 3"),
            ("b", "true 3 new 1 undefined 3"),
            ("c", "false 4 new 1 new 4"),
        ],
    );
    leads(
        "var n = unknown('h', '').length, s = new Set([2, 4, 'a']);
        print(s.has(n), s.add(n).size, s.has(n), s.delete(4), s.size);",
        &[
            (r#""#, r#"false 4 true true 3"#),
            (r#"aa"#, r#"true 3 true true 2"#),
            (r#"aaaa"#, r#"true 3 true true 2"#),
            (r#"aaaaa"#, r#"false 4 true true 3"#),
        ],
    );
}

/// A name that is unknown is that of each property, or of none.
#[test]
fn an_unknown_name_is_solved() {
    leads(
        "var h = unknown('h', ''), o = { __proto__: { up: 1 }, a: 1, b: 2 };
        print(Object.hasOwn(o, h), o.hasOwnProperty(h), delete o[h], Object.keys(o).join());",
        &[
            ("", "false false true a,b"),
            ("a", "true true true b"),
            ("b", "true true true a"),
        ],
    );
    leads(
        "var h = unknown('h', ''), o = { __proto__: { __proto__: null, up: 1 }, a: 1 };
        print(h in o);",
        &[
            (r#""#, r#"false"#),
            (r#"a"#, r#"true"#),
            (r#"up"#, r#"true"#),
        ],
    );
}

/// A property under an unknown name is each of those there, or one of its own that every later name is asked about.
#[test]
fn a_property_under_an_unknown_name_is_solved() {
    leads(
        "var h = unknown('h', ''), o = { __proto__: null, a: 1 };
        o[h] = 2; o.b = 3;
        print(o.a, o[h], o.b, 'c' in o, h in o, Object.keys(o).length, delete o.d, JSON.stringify({ ...o, [h]: 4 }));",
        &[(r#""#, r#"1 2 3 false true 3 true unknown() {"a":1,"":4,"b":3}"#), (r#"""#, r#"1 2 3 false true 3 true unknown() {"a":1,"\"":4,"b":3}"#), (r#"a"#, r#"2 2 3 false true 2 true {"a":4,"b":3}"#), (r#"b"#, r#"1 3 3 false true 2 true {"a":1,"b":4}"#), (r#"c"#, r#"1 2 3 true true 3 true {"a":1,"c":4,"b":3}"#), (r#"d"#, r#"1 2 3 false true 3 true {"a":1,"b":3,"d":4}"#), (r#"toJSON"#, r#"1 2 3 false true 3 true {"a":1,"toJSON":4,"b":3}"#)],
    );
}

/// What asks only for the sort of a value does the same for each text.
#[test]
fn the_sort_of_an_unknown_is_known() {
    check(
        "var h = unknown('h', 'x'), n = h.length, b = h === 'y';
        print(typeof n, typeof (n + 1), typeof (h + n), typeof b, h instanceof Object, Array.isArray(h), Number.isInteger(h),
            Object(h) instanceof String, Object.is(h, undefined), new WeakSet().has(h), Object.keys({ ...b }).length);",
        &[("x", "number number string boolean false false false true false false 0")],
        0,
    );
}

/// A member that the text at hand lacks is in another.
#[test]
fn the_members_of_json_are_sought() {
    leads(
        "try { var o = JSON.parse(unknown('h', '{}')); } catch { o = {}; }
        print(o !== null && typeof o === 'object' && 'a' in o);",
        &[("", "false"), ("{\"a\":null}", "true"), ("{}", "false")],
    );
}

/// An address whose origin the path took for a text that is shorter than what it was made of, or for none that an address has.
#[test]
fn an_address_is_read_whatever_its_origin_was_said_to_be() {
    for said in ["null", "", "a:", "https://longer.than.it.was.test:81"] {
        let source = format!(
            "var u = new URL(unknown('at', 'https://a.test/p')), is = u.origin === '{said}' ? 'true' : 'false';
            print(is, [u.protocol, u.host, u.port, u.username, u.origin, u.href].length);"
        );
        let ends = explore_for(&source, 1000, 500).0;
        let is = |is: &str| ends.iter().any(|end| end.printed == [format!("{is} 6")]);
        assert!(is("true") && is("false"), "{said:?}");
    }
}

/// One whose scheme and host are from outside too: what is asked of its host is sought in the text.
#[test]
fn an_address_whose_host_is_unknown_is_solved() {
    leads(
        "try {
            var u = new URL(unknown('at', 'https://a.test/p'));
            print(u.host === 'b.test' ? 'b' : 'some', u.origin === 'http://c.test' ? 'c' : 'some');
        } catch { print('none'); }",
        &[
            ("", "none"),
            ("a:", "some some"),
            ("http://c.test", "some c"),
            ("http://c.test/#", "some c"),
            ("http://c.test/?", "some c"),
            ("http://c.test/?#", "some c"),
            ("http://c.test/p", "some c"),
            ("https://a.test", "some some"),
            ("https://a.test/#", "some some"),
            ("https://a.test/.", "some some"),
            ("https://a.test/?", "some some"),
            ("https://a.test/?#", "some some"),
            ("https://a.test/p", "some some"),
            ("https://b.test", "b some"),
            ("https://b.test/#", "b some"),
            ("https://b.test/?", "b some"),
            ("https://b.test/?#", "b some"),
            ("https://b.test/p", "b some"),
        ],
    );
    leads(
        "var u = new URL('/v1/x', unknown('at', 'https://a.test/p')); print(u.hostname === 'b.test' ? 'b' : 'some', u.pathname);",
        &[
            ("", ""),
            ("a:", ""),
            ("https://a.test", "some /v1/x"),
            ("https://a.test/#", "some /v1/x"),
            ("https://a.test/.", "some /v1/x"),
            ("https://a.test/?", "some /v1/x"),
            ("https://a.test/?#", "some /v1/x"),
            ("https://a.test/p", "some /v1/x"),
            ("https://b.test", "b /v1/x"),
            ("https://b.test/#", "b /v1/x"),
            ("https://b.test/?", "b /v1/x"),
            ("https://b.test/?#", "b /v1/x"),
            ("https://b.test/p", "b /v1/x"),
        ],
    );
}

/// The document's own address, whose path, query and fragment are from outside: what is read of the whole is read of its parts, and
/// an address made of the whole asks nothing.
#[test]
fn the_document_s_address_is_made_of_its_parts() {
    let printed = "https: a.test https://a.test";
    leads(
        "print(location.protocol, location.host, location.origin);",
        &[("", printed)],
    );
    leads(
        "var u = new URL(location.href); print(u.protocol, u.host, u.origin);",
        &[("/  ", printed)],
    );
    leads(
        "var u = new URL(location.href);
        print(u.pathname === '/new' ? 'new' : 'some', u.hash === '#x' ? 'x' : 'other');",
        &[
            ("/  ", "some other"),
            ("/  #x", "some x"),
            ("/new  ", "new other"),
            ("/new  #x", "new x"),
        ],
    );
    // One that a script changed says no more what it was made of but by its text.
    leads(
        "var u = new URL(location.href); u.hash = ''; u = new URL(u.toString()); print(u.host, u.pathname === '/new' ? 'new' : 'some');",
        &[
            ("/  ", "a.test some"),
            ("/ ?a ", "a.test some"),
            ("/new  ", "a.test new"),
            ("/new ?a ", "a.test new"),
        ],
    );
    leads(
        "var u = new URL('//' + location.host + location.pathname + '?q', location.href);
        print(u.host, u.search ? 'search' : 'none', u.pathname === '/new' ? 'new' : 'some');",
        &[
            ("/  ", "a.test search some"),
            ("/new  ", "a.test search new"),
        ],
    );
    leads(
        "var u = new URL('/static/a.js', location.href);
        print(u.href, new URL('b.js', document.baseURI).host);",
        &[("/  ", "https://a.test/static/a.js a.test")],
    );
    leads(
        "print(location.href.indexOf('#new') > 0 ? 'new' : 'some');",
        &[("/  ", "some"), ("/  #new", "new")],
    );
}

/// A text without a scheme is no address of its own, and one with a scheme says what stands there.
#[test]
fn an_address_that_is_all_unknown_is_asked_for_its_scheme() {
    let source = "var is = 'none'; try { is = new URL(unknown('window.name', '')).protocol; } catch (thrown) {} print(is);";
    let (ends, _) = explore(source, 1000);
    assert!(ends.iter().all(|end| end.gap.is_none()), "{ends:?}");
    let mut found: Vec<_> = ends.iter().filter(|end| end.given == 0).collect();
    found.sort_by_key(|end| &end.held);
    let found = found
        .iter()
        .map(|end| (&end.held[0].1[..], &end.printed[0][..]));
    let found: Vec<_> = found.take(3).collect();
    assert_eq!(
        found,
        [
            ("", "none"),
            ("a:", "unknown() a:"),
            ("ws://a", "unknown() ws:")
        ]
    );
    leads(
        "var is = 'none'; try { is = new URL(location.pathname).protocol; } catch (thrown) {} print(is);",
        &[("/", "none")],
    );
}

/// Of a script whose paths have no end: among those that end early are these texts, with what a page that finds each of them prints, and none
/// ends at a gap.
fn finds(source: &str, expected: &[(&str, &str)]) {
    let ends = explore_for(source, 1000, 500).0;
    let gap = ends.iter().find_map(|end| end.gap);
    assert_eq!(gap, None, "{source}");
    let store = renderer_page::asked_store();
    let mut page = Page::new(&store, source);
    let mut free = Vec::new();
    for end in ends.iter().filter(|end| end.given == 0) {
        let printed = page.visit(&end.held);
        assert_eq!(printed, end.printed, "a page that finds {:?}", end.held);
        free.push((end.held[0].1.as_str(), printed.join(" / ")));
    }
    for (text, printed) in expected {
        let is_there = free.contains(&(*text, printed.to_string()));
        assert!(is_there, "{text:?} leads to {printed:?}, not {free:?}");
    }
}

/// What a page takes a value of a JSON text for that has no example is asked sort by sort.
#[test]
fn the_sort_of_a_value_of_json_is_asked() {
    finds(
        "var v = JSON.parse(unknown('h', ''));
        print(Array.isArray(v) ? 'list ' + v.map(x => x.id).length : typeof v);",
        &[
            ("", ""),
            ("0", "unknown() number"),
            ("[{}]", "list 1"),
            ("[{},{}]", "list 2"),
        ],
    );
    finds(
        "var v = JSON.parse(unknown('h', '')); print(Object.keys({ ...v }).length);",
        &[("", ""), ("0", "0"), ("null", "0"), ("{}", "0")],
    );
    finds(
        "var v = JSON.parse(unknown('h', '[]')); print({} == v, 'a' == v, v instanceof Array);",
        &[("", ""), ("[]", "false false true")],
    );
}

/// A list inside of another is gone into wherever the text may have one, and not just where the text at hand has it.
#[test]
fn an_unknown_list_is_flattened() {
    let lists = [("", ""), ("0", "1"), ("[null,null]", "2")];
    for made in ["[v].flat()", "[0].flatMap(() => v)", "[].concat(v)"] {
        let source = format!("var v = JSON.parse(unknown('h', '')); print({made}.length);");
        finds(&source, &lists);
    }
    finds(
        "var v = JSON.parse(unknown('h', '[[1],[2,3]]')); print(v.flat().length);",
        &[
            ("[[1],[2,3]]", "3"),
            ("[[1],[2,3],null]", "4"),
            ("[[1],[2,3,null]]", "4"),
        ],
    );
}

/// The characters of an unknown text are asked for one by one, and pairs of surrogates are one each.
#[test]
fn an_unknown_text_is_iterated() {
    finds(
        "print([...unknown('h', 'ab')].length);",
        &[("", "0"), ("ab", "2"), ("a", "1"), ("aaa", "3")],
    );
    finds(
        "print(Array.from(unknown('h', '\u{1f600}'), c => c + 1).length);",
        &[("", "0"), ("\u{1f600}", "1"), ("a", "1"), ("aa", "2")],
    );
    finds(
        "var [a, b] = unknown('h', 'x'); print(a === 'k' ? 'k' : 'some', b === undefined);",
        &[
            ("", "some true"),
            ("x", "some true"),
            ("k", "k true"),
            ("ka", "k false"),
        ],
    );
}

/// What stands behind a place that the text at hand has not is a text as any other.
#[test]
fn a_part_that_the_text_at_hand_has_not_is_a_text() {
    finds(
        "var u = unknown('h', 'https://a.test/').split('?')[1];
        print(Array.isArray(u), u && u.split('&').map(x => x.split('=')[0]).length);",
        &[
            ("https://a.test/", "false undefined"),
            ("?&", "false 2"),
            ("?&&", "false 3"),
        ],
    );
}

/// `split` at any known text, with a limit or none.
#[test]
fn an_unknown_text_is_split_at_any_text() {
    finds(
        "print(unknown('h', 'ab').split('').length);",
        &[("ab", "2"), ("a", "1"), ("", "0")],
    );
    finds(
        "var [a, b, c] = unknown('h', 'x::y').split('::'); print(a === 'k' ? 'k' : 'some', b === undefined, c === undefined);",
        &[
            ("x::y", "some false true"),
            ("k::y", "k false true"),
            ("", "some true true"),
        ],
    );
    finds(
        "print(unknown('h', 'a,b,c').split(',', 2).length, unknown('h', '').split('-', 0).length);",
        &[("a,b,c", "2 0"), ("", "1 0")],
    );
}

/// Which of an array's functions or objects an unknown number names is asked, since each does its own.
#[test]
fn an_object_under_an_unknown_number_is_solved() {
    leads(
        "var n = unknown('h', 'a').length;
        var f = [() => print('zero'), x => print('one', x)][n]; if (f) f(2);
        class A { constructor(x) { this.x = x; } } var C = [A, A][n]; print(C ? new C(3).x : 'none');",
        &[("", "zero / 3"), ("a", "one 2 / 3"), ("aa", "none")],
    );
    check(
        "var h = unknown('h', 'a'); print([5, 6, 7][h.length]);",
        &[("a", "unknown() 6")],
        0,
    );
}

/// What goes over the members of an object finds those of other texts too: each has a name that no other member has.
#[test]
fn further_members_of_json_are_solved() {
    finds(
        "var o = JSON.parse(unknown('h', '{\"x\":1}')); for (var k in o) print(k, o[k] === 1 ? 'one' : 'other');",
        &[
            (r#"{"x":1}"#, "x one"),
            (r#"{"x":1,"a":null}"#, "x one / a other"),
            (r#"{"x":1,"a":null,"b":null}"#, "x one / a other / b other"),
            (r#"{"x":2,"a":1}"#, "x other / a one"),
        ],
    );
    finds(
        "var o = JSON.parse(unknown('h', '{}')); o.b = 1; print(Object.keys(o).length, { ...o }.b, o.a ? 'a' : 'none');",
        &[
            ("{}", "1 1 none"),
            (r#"{"a":null}"#, "2 1 none"),
            (r#"{"a":true}"#, "2 1 a"),
        ],
    );
}

/// An unknown number names a property: an element of an array, the place behind the last, or a name of an object that is read by another.
#[test]
fn a_write_under_an_unknown_number_is_solved() {
    finds(
        "var a = [5, 6]; a[unknown('h', 'a').length] = 9; print(a.join());",
        &[("a", "5,9"), ("", "9,6"), ("aa", "5,6,9")],
    );
    finds(
        "var o = {}; o[unknown('h', '').length] = 1; print(o[2] === 1 ? 'two' : 'other', Object.keys(o).length, 'x' in o);",
        &[("", "other 1 false"), ("aa", "two 1 false")],
    );
    finds(
        "var a = ['x', 'z']; a[unknown('h', 'q')] = 'y'; print(a.join(''));",
        &[("q", "xz"), ("0", "yz")],
    );
    finds(
        "var e = new Error; e[unknown('h', 'q')] = 'y'; print(e.wide ? 'wide' : 'other', e.message);",
        &[("q", "other "), ("wide", "wide "), ("message", "other y")],
    );
    finds(
        "var n = unknown('h', '').length; print(String(n) === '3' ? 'three' : 'other', `${n}` === '03', ({ 1: 'one' })[String(n)]);",
        &[
            ("", "other false undefined"),
            ("aaa", "three false undefined"),
            ("a", "other false one"),
        ],
    );
}

/// The keys of an unknown text are the places of its units, and those are read as units of it.
#[test]
fn an_unknown_text_as_an_object_is_solved() {
    finds(
        "var s = unknown('h', 'q'), n = 0; for (var k in s) if (s[k] === 'x') n += +k + 1; print(n);",
        &[("", "0"), ("x", "1"), ("ax", "2"), ("xx", "3")],
    );
    finds(
        "var o = Object.assign({}, unknown('h', '')); print(Object.keys(o).length, o[1] === 'z' ? 'z' : '-');",
        &[("", "0 -"), ("a", "1 -"), ("az", "2 z")],
    );
    finds(
        "var o = new String(unknown('h', '')); print(o.length === 3 ? 'three' : 'other', o[0] === 'k' ? 'k' : '-', 1 in o);",
        &[
            ("", "other - false"),
            ("k", "other k false"),
            ("kaa", "three k true"),
        ],
    );
}

/// What a built-in function gives for an unknown is of one sort, and so it is a key or a number as any of that sort is.
#[test]
fn what_a_function_gives_is_of_its_sort() {
    finds(
        "var o = { b: 'found' }; print(o[unknown('h', '').trim()] === 'found' ? 'found' : 'none', new Set(['b']).has(unknown('h', '').trim()));",
        &[("", "none false"), ("b", "found true")],
    );
    finds(
        "var o = Object.fromEntries([[unknown('h', ''), 'x']]); print(o.wide === 'x' ? 'wide' : 'other');",
        &[("", "other"), ("wide", "wide")],
    );
    finds(
        "var o = { ...unknown('h', '') }; print(o[0] === 'k' ? 'k' : 'other');",
        &[("", "other"), ("k", "k")],
    );
}

/// A method that is read from a member which the text at hand lacks, or has as another sort, is the one of that sort.
#[test]
fn a_method_of_a_member_of_json_is_called() {
    finds(
        "var v = JSON.parse(unknown('h', '{}')); print(v.a.toLowerCase() === 'k' ? 'k' : 'other');",
        &[(r#"{"a":""}"#, "other"), (r#"{"a":"k"}"#, "k")],
    );
    finds(
        "var v = JSON.parse(unknown('h', '{\"a\":\"x\"}')); print(v.a.startsWith('k') ? 'k' : 'other', v.a.match(/z/) ? 'z' : 'none');",
        &[
            (r#"{"a":"x"}"#, "other none"),
            (r#"{"a":"k"}"#, "k none"),
            (r#"{"a":"z"}"#, "other z"),
        ],
    );
}

/// Each setter that takes a text is given that of an unknown, of a number too, and of an object whose text is one.
#[test]
fn an_unknown_is_given_where_a_text_is_wanted() {
    let source = "var h = unknown('h', 'red'), n = h.length, d = document.createElement('div'), o = { toString: () => h };
        d.style.color = h; d.style.width = n; d.style.height = o; d.style.fontFamily = o;
        d.dataset.a = n; d.dataset.b = o; localStorage.a = n; localStorage.b = o;
        print(typeof CSS.escape(n), CSS.supports('width', n), CSS.supports(o), d.dataset.b === 'k' ? 'k' : 'some');";
    let ends = explore_for(source, 1000, 100).0;
    let shown: Vec<_> = ends
        .iter()
        .map(|end| {
            (
                end.gap,
                end.given,
                end.printed.join(" "),
                end.held[0].1.as_str(),
            )
        })
        .collect();
    assert!(
        shown.contains(&(None, 0, "string false false some".to_owned(), "red")),
        "{shown:?}"
    );
    assert!(
        shown.contains(&(None, 0, "string false false k".to_owned(), "k")),
        "{shown:?}"
    );
}

/// Web IDL §3.2: a truth and a word of an enumeration are asked for, and an object, a number and a platform object are taken by the sort that
/// the path knows the unknown to be of.
#[test]
fn an_unknown_is_given_where_another_type_is_wanted() {
    finds(
        "var h = unknown('h', ''), d = document.createElement('div'); d.classList.toggle('a', h.length > 2); print(d.className);",
        &[("", ""), ("aaa", "a")],
    );
    finds(
        "var h = unknown('h', ''), of;
        try { of = new Request('https://a.test/', { credentials: h }).credentials } catch (e) { of = e.name }
        print(of);",
        &[("", "TypeError"), ("omit", "omit"), ("include", "include")],
    );
    finds(
        "var v = JSON.parse(unknown('h', '{}')), of;
        try { of = String(new Event('a', v).bubbles) } catch (e) { of = e.name }
        try { document.body.append(document.createElement('i').appendChild(v)) } catch (e) { of += ' ' + e.name }
        print(of);",
        &[("{}", "false TypeError"), ("{\"bubbles\":true}", "true TypeError")],
    );
    finds(
        "var d = document.createElement('div'); d.tabIndex = JSON.parse(unknown('h', '7')); print(d.tabIndex);",
        &[("7", "7")],
    );
}

/// How a text comes to be: one that the page has, or of an unknown whose example is short, long, empty or not at hand.
const TEXTS: &[&str] = &[
    "'ab'",
    "''",
    "'\u{1f600}\u{e9}'",
    "'0123456789'.repeat(20)",
    "'?a=1&b=%20'.repeat(9) + 'x' + 'y&'.repeat(40)",
    "('ab'.repeat(40) + '\u{4e00}'.repeat(40)).slice(70, 150)",
    "('ab'.repeat(40) + 'cd'.repeat(40)).slice(3)",
    "unknown('h', 'ab')",
    "unknown('h', '')",
    "unknown('h', '\u{1f600}')",
    "unknown('h', '?a=1&b=%20'.repeat(12))",
    "'p' + unknown('h', 'ab')",
    "'01234 6789'.repeat(20) + unknown('h', 'x=1&y') + '&z'.repeat(50)",
    "('01234 6789'.repeat(20) + unknown('h', 'x=1&y') + '&z'.repeat(50)).slice(150, 210)",
    "('01234 6789'.repeat(20) + unknown('h', 'x=1&y') + '&z'.repeat(50)).slice(203, 204)",
    "unknown('h', '#ab').slice(1)",
    "unknown('h', 'ab').split('?')[1] ?? ''",
    "decodeURIComponent('01234 6789'.repeat(20) + unknown('h', 'a%20b'))",
    "encodeURIComponent(unknown('h', 'a b/'))",
    "unknown('h', 'ab').toUpperCase() + unknown('h', 'ab')",
    "JSON.parse('{\"a\":\"' + unknown('h', 'ab') + '\"}').a",
    "String(unknown('h', 'ab').length)",
    "document.createElement('p').appendChild(document.createTextNode('01234 6789'.repeat(20) + unknown('h', 'ab'))).data",
];

/// What a page does with a text `t`.
const DONE: &[&str] = &[
    "t.at(0)",
    "t.at(-1)",
    "t.charAt(1)",
    "t[1]",
    "t.charCodeAt(1)",
    "t.codePointAt(0)",
    "String.fromCharCode(t.charCodeAt(0), 98, t.charCodeAt(1) ^ 1)",
    "[...t].map(c => String.fromCodePoint(c.codePointAt(0))).join('')",
    "t.concat(t, 'x')",
    "'01234 6789'.repeat(12) + t + t",
    "t.slice(1)",
    "t.slice(0, -1)",
    "t.slice(-3, -1)",
    "t.substring(3, 1)",
    "t.substr(-2, 1)",
    "t.split('')",
    "t.split('&')",
    "t.split('=1', 3)",
    "t.split(/[&=]/)",
    "t.split(/(b)/, 2)",
    "t.replace('b', '[$&$`$\u{27}]')",
    "t.replace(/[ab&]/, '<$&>')",
    "t.replace(/[ab&]/g, m => t.length + m)",
    "t.replace(/(.)$/, (m, a, at) => a + at)",
    "t.replaceAll('&', '')",
    "t.match(/(a)(.)?/)",
    "t.match(/./g)",
    "[...t.matchAll(/(\\w)=?/g)].map(m => m[1] + m.index)",
    "t.search(/[=b]/)",
    "/^(?<k>[^=]*)=(.*)$/s.exec(t)",
    "t.indexOf('b')",
    "t.lastIndexOf('&')",
    "t.includes('a')",
    "t.startsWith('a')",
    "t.endsWith('z')",
    "t.trim()",
    "t.trimStart()",
    "t.padStart(250, 'xy')",
    "t.padEnd(3)",
    "t.repeat(2)",
    "t.toUpperCase()",
    "t.toLowerCase()",
    "t.normalize('NFD')",
    "t.localeCompare('b')",
    "t.isWellFormed()",
    "t.toWellFormed()",
    "[...t]",
    "Array.from(t, c => c + '.')",
    "Object.keys(Object(t)).length",
    "Object.assign({}, t)[0]",
    "({ a: 1, b: 2 })[t]",
    "t in { ab: 1 }",
    "new Map([['ab', 1]]).get(t)",
    "t === 'ab'",
    "t < 'b'",
    "t == 2",
    "+t",
    "parseInt(t)",
    "parseFloat(t)",
    "JSON.stringify({ [t]: t })",
    "JSON.parse(t)",
    "JSON.parse(JSON.stringify(t))",
    "JSON.parse('[\"' + t + '\"]')[0]",
    "encodeURI(t)",
    "encodeURIComponent(t)",
    "decodeURI(t)",
    "decodeURIComponent(t)",
    "escape(t)",
    "unescape(t)",
    "btoa(t)",
    "atob(t)",
    "new URL(t, 'https://a.test/x/y?q#f').href",
    "new URL('https://a.test/' + t).searchParams.get('a')",
    "new URLSearchParams(t).get('a')",
    "String(new URLSearchParams({ a: t }))",
    "new TextEncoder().encode(t).length",
    "(d.textContent = t, d.firstChild?.data)",
    "(d.innerHTML = t, d.innerHTML)",
    "(d.setAttribute('title', t), d.title)",
    "(d.className = t, d.classList.contains('ab'))",
    "(d.style.cssText = t, d.style.color)",
    "(d.style.color = t, d.style.color)",
    "(d.dataset.a = t, d.dataset.a)",
    "(d.id = t, document.body.append(d), !!document.getElementById('ab'))",
    "(localStorage.setItem('k', t), localStorage.getItem('k'))",
    "(document.cookie = 'k=' + t, document.cookie)",
    "document.querySelector(t)",
    "document.createTextNode(t).splitText(1).data",
    "Date.parse(t)",
    "new RegExp(t).test('ab')",
    "`${t}${1}${t}`.length",
    "new Function('return 1;//' + t)()",
];

/// Runs the script on some of its paths. Each that was given no answer prints what a page does that finds its texts.
fn holds_together(source: &str) {
    let ends = explore_for(source, 1000, 40).0;
    let store = renderer_page::asked_store();
    let mut page = Page::new(&store, source);
    for end in ends.iter().filter(|end| end.given == 0) {
        let printed = page.visit(&end.held);
        assert_eq!(printed, end.printed, "a page that finds {:?}", end.held);
    }
}

/// What a script prints that does the one thing with the text `t`, and the other with what that gives.
fn does(done: &str, next: &str) -> String {
    format!(
        "t = text;
        try {{
            got = {done}; print(String(got));
            if (got != null) {{ t = String(got); got = {next}; print(String(got)); }}
        }} catch (e) {{ print(e.name); }}\n"
    )
}

/// Each text through each that cuts, joins or reads one, and what that gives through another. Of the unknown ones each goes
/// through every `stride`th, and what one skips is the next's.
fn done_with_texts(stride: usize) {
    let mut failed = Vec::new();
    let mut other = 0;
    for (at, text) in TEXTS.iter().enumerate() {
        let is_known = !text.contains("unknown");
        let steps = DONE.iter().enumerate().filter_map(|(i, done)| {
            other = (other * 31 + i + 7) % DONE.len();
            (is_known || (i + at) % stride == 0).then(|| does(done, DONE[other]))
        });
        let mut steps: Vec<String> = steps.collect();
        if is_known {
            // One path does them all.
            steps = vec![steps.concat()];
        }
        for step in steps {
            let source =
                format!("var got, t, d = document.createElement('div'), text = {text};\n{step}");
            let done = std::panic::catch_unwind(|| holds_together(&source));
            failed.extend(done.is_err().then_some(source));
        }
    }
    for source in &failed {
        println!("failed: {source}");
    }
    assert!(failed.is_empty(), "{} scripts failed", failed.len());
}

#[test]
fn a_text_of_any_kind_is_done_with() {
    done_with_texts(8);
}

#[test]
#[ignore = "minutes: for a change of how texts lie or are read"]
fn all_is_done_with_a_text_of_any_kind() {
    done_with_texts(1);
}

/// A text at hand that spells no JSON, or nothing that is decoded, stands for one where the path was given that it is.
#[test]
fn a_text_is_given_to_be_json() {
    for text in [
        "decodeURIComponent('%' + unknown('h', '').replace(/(.)(.)/g, '$2$1'))",
        "decodeURIComponent(unknown('h', '%').replace(/a/g, 'b'))",
        "atob(unknown('h', '%').split('').reverse().join(''))",
        "unknown('h', '\"').toLowerCase()",
    ] {
        let source = format!("var v = JSON.parse({text}); if (v.a === 'b') print(v.b.c);");
        let ends = explore_for(&source, 1000, 400).0;
        assert!(ends.iter().all(|end| end.gap.is_none()), "{text}");
    }
}

/// A path that is asked some thousand questions does no more at the last than at the first: `Explorer::turn` asserts it.
#[test]
fn a_long_path_is_asked_as_fast_as_a_short_one() {
    let text = "abcdefgh".repeat(100);
    let source = format!(
        r#"const s = unknown('h', '{text}'); let n = 0;
        for (let i = 0; i < s.length; i++) {{ const c = s[i]; if (c === '"') n++; else if (c === '\\') n += 2; else if (c === '}}') n += 3; }}
        print(n);"#
    );
    let (ends, _) = explore_for(&source, 1000, 1000);
    assert!(!ends.is_empty(), "the visit came to its end");
}

/// A text that a page puts together piece by piece is one of a few pieces to whoever seeks another.
#[test]
fn a_text_of_many_pieces_is_solved() {
    check(
        "let s = 'x' + 'y' + unknown('h', ''); for (let i = 0; i < 40; i++) s = (i % 9 ? '' : '<') + s + 'k' + i;
        if (s.includes('yQk0k1k2')) print('found');",
        &[("", ""), ("Q", "found")],
        1,
    );
}

/// A list with nothing in it is one of the lists that a page tells apart, and an object with nothing in it one of the objects.
#[test]
fn an_empty_list_is_found() {
    let script = "var v = JSON.parse(unknown('h', '')); print(Array.isArray(v) ? 'list ' + v.length : 'other')";
    let (ends, _) = explore_for(script, 1000, 200);
    let found: Vec<_> = ends
        .iter()
        .map(|end| (end.given, end.held[0].1.clone(), end.printed.join(" ")))
        .collect();
    let is_empty = |(given, _, printed): &(u32, String, String)| *given == 0 && printed == "list 0";
    assert!(found.iter().any(is_empty), "{found:?}");
}

/// ECMAScript §22.2.6.11 RegExp.prototype [ %Symbol.replace% ]: a path that says where the match lies knows no more of its end.
#[test]
fn a_page_asks_where_an_unknown_match_lies() {
    // No text is made for a pattern that names a group of its own.
    let script = r"var v = unknown('h', 'n').replace(/(q+)\1z/, (all, one, at) => at === 3 ? 'three' : 'other');
        print(typeof v)";
    let (ends, _) = explore_for(script, 1000, 200);
    let printed: Vec<_> = ends.iter().map(|end| end.printed.join(" ")).collect();
    assert!(
        printed.len() > 2 && printed.iter().all(|of| of == "string"),
        "{printed:?}"
    );
}

/// A piece of a text is a text, whatever the page compares it with.
#[test]
fn a_piece_of_a_text_is_no_other_value() {
    let script = "var v = JSON.parse(unknown('h', '7'));
        print(typeof String(v).replace(/[^a-z]+/g, one => one === undefined ? 'none' : 'one'))";
    let (ends, _) = explore_for(script, 1000, 200);
    let printed: Vec<_> = ends.iter().map(|end| end.printed.join(" ")).collect();
    assert!(
        printed.len() > 2 && printed.iter().all(|of| of == "string" || of.is_empty()),
        "{printed:?}"
    );
}

/// HTML §12.2.1 getItem ( key ) gives a text or null: an item that the page took to be there is no null where it asks which name that is.
#[test]
fn an_item_that_is_not_null_is_a_text() {
    let script = "var v = localStorage.getItem('a'); if (v) print(v in { b: 1 } ? 'has' : 'lacks'); else print('none');";
    let store = renderer_page::store();
    let markup = document(script);
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&[]));
    for _ in 0..200 {
        explorer.turn(1000);
        explorer.asks();
    }
    let printed = explorer.ended.iter().map(|end| end.printed.join(" "));
    let printed: std::collections::BTreeSet<_> = printed.collect();
    let expected = ["has", "lacks", "none"].map(str::to_owned);
    assert_eq!(printed, expected.into());
}

/// What a page has in the place of a member that a text of JSON lacks is that member's in another text: by a spread and by `Object.assign`.
#[test]
fn a_setting_that_a_text_covers_is_asked_for() {
    for copies in [
        "{ admin: false, ...given }",
        "Object.assign({ admin: false }, given)",
    ] {
        let script = format!(
            "const given = JSON.parse(unknown('s', '{{}}')), all = {copies}; print(all.admin ? 'admin' : 'nobody');"
        );
        let (ends, _) = explore_for(&script, 1000, 60);
        let text = |end: &renderer_solver::End| end.held.first().map(|(_, text)| text.clone());
        let mut found = ends
            .iter()
            .filter(|end| end.printed == ["admin"] && end.given == 0);
        let held = found.find_map(text).expect(copies);
        assert!(held.contains("\"admin\":"), "{held}");
    }
}

/// What comes of a text of JSON is no symbol and no object that the page had before, whatever the text is: React marks what it has not made yet
/// with a symbol, and looks for that.
#[test]
fn a_value_of_json_is_nothing_that_the_page_has() {
    let script = "const mark = Symbol(), own = {}, { of } = JSON.parse(unknown('s', '{}'));
        print(of === mark || own === of || of == mark ? 'the same' : of === undefined ? 'none' : 'other');";
    let (ends, _) = explore_for(script, 1000, 60);
    let printed: std::collections::BTreeSet<String> =
        ends.iter().map(|end| end.printed.join(" ")).collect();
    let expected = ["", "none", "other"].map(str::to_owned);
    assert_eq!(printed, expected.into());
}

/// §23.1.3.16 Array.prototype.includes ( searchElement [ , fromIndex ] ) of two values that nobody knows: they may be the same.
#[test]
fn a_list_may_have_what_is_looked_for_where_both_are_unknown() {
    let script = "const { all, one } = JSON.parse(unknown('s', '{\"all\": [1]}')); print(all.includes(one) ? 'has' : 'lacks');";
    let (ends, _) = explore_for(script, 1000, 80);
    let has = |text: &str| ends.iter().any(|end| end.printed == [text]);
    assert!(has("has") && has("lacks"));
    assert!(ends.iter().all(|end| end.gap.is_none()));
}

/// mediaqueries-5 §11.5: a page is met by a person who prefers either scheme, and each of its queries has the answer of the same one.
#[test]
fn a_page_is_met_in_the_dark_and_in_the_light() {
    let script = "const is = of => matchMedia(of).matches ? 'yes' : 'no', heard = matchMedia('(prefers-color-scheme: dark)');
        print(is('(prefers-color-scheme: dark)'), is('(prefers-color-scheme: light)'), is('(min-width: 1px)'),
            heard.matches, getComputedStyle(document.documentElement).colorScheme);
        requestAnimationFrame(() => requestAnimationFrame(() => print('done')));";
    let (ends, _) = explore_for(script, 1000, 60);
    let mut printed: Vec<String> = ends.iter().map(|end| end.printed.join(" ")).collect();
    printed.sort();
    let expected = [
        "no yes yes false normal done",
        "yes no yes true normal done",
    ];
    assert_eq!(printed, expected);
}
