//! What the functions of a page ask for that nothing in it calls.

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

use renderer_solver::record::{Record, Run, Runs};
use renderer_solver::{Answer, Came, Explorer, Reply, Visit, Waits};
use std::collections::HashSet;

const ADDRESS: &str = "https://a.test/p/";

/// The records of a page whose requests do not leave, each as the function that was called, the method and the address, with an unknown as `{}`,
/// sorted, each once.
fn records(script: &str) -> Vec<String> {
    within(1 << 33, script)
}

fn within(ceiling: usize, script: &str) -> Vec<String> {
    let all = run(ceiling, script);
    let mut all: Vec<String> = all.iter().map(spelled).collect();
    all.sort();
    all.dedup();
    all
}

fn spelled(record: &Record) -> String {
    let text = |runs: &Runs| -> String {
        let known = |run: &Run| run.text.clone().filter(|_| run.from.is_empty());
        let runs = runs.iter();
        let runs = runs.map(|run| known(run).unwrap_or("{}".to_owned()));
        runs.collect()
    };
    let called = record.uncalled.as_deref().unwrap_or("nobody");
    let called = called.split(" at ").next().expect("its name");
    let address = text(&record.address).replace(ADDRESS, "");
    format!("{called}: {} {address}", text(&record.method))
}

fn run(ceiling: usize, script: &str) -> Vec<Record> {
    let store = renderer_page::asked_store();
    let markup = format!("<!doctype html><script>{script}</script>");
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::within(ceiling, &store, &markup, &Visit::of(&visit));
    for _ in 0..20_000 {
        let waits = explorer.turn(1000);
        let asks = explorer.asks();
        if asks.is_empty() && matches!(waits, Waits::Nothing | Waits::Again(4..)) {
            break;
        }
        for ask in asks {
            assert_ne!(ask.sent.method, "", "nobody can send {}", ask.sent.address);
            explorer.came(ask.number, Came::Unsent);
        }
    }
    assert!(explorer.findings.is_empty(), "{:?}", explorer.findings);
    let told: HashSet<u32> = explorer.records.iter().map(|of| of.number).collect();
    let better = explorer.better.iter().map(|of| of.record);
    let untold: Vec<u32> = better.filter(|of| !told.contains(of)).collect();
    assert!(untold.is_empty(), "nobody was told of {untold:?}");
    explorer.records
}

/// Each is called with arguments that may be anything, and what it asks of them leads on as with a reply.
#[test]
fn a_function_that_nothing_calls_says_what_it_asks_for() {
    let script = "const getUser = async (token, id) => {
            const r = await fetch(`users/${id}`, { headers: { Authorization: token } });
            const of = await r.json(); if (of.team) return fetch('teams/' + of.team); };
        function search(q, options) { let u = 'search?q=' + encodeURIComponent(q); if (options.kind === 'team') u += '&kind=team'; return fetch(u); }
        class Api { constructor(base) { this.base = base; } list() { return fetch(this.base + '/list'); } }
        const api = new Api('v2');
        const seen = () => fetch('seen'); seen();";
    assert_eq!(
        records(script),
        [
            "getUser: GET teams/{}",
            "getUser: GET users/{}",
            "list: GET v2/list",
            "nobody: GET seen",
            "search: GET search?q={}",
            "search: GET search?q={}&kind=team",
        ]
    );
}

/// One request, which is said again for each further value that the function compares its argument with.
#[test]
fn each_value_that_a_function_takes_is_an_example() {
    let script = "window.app = { set(role) { switch (role) {
        case 'admin': case 'guest': case 'owner': fetch('role/' + role); } } };";
    let all = run(1 << 33, script);
    let role = |of: &Record| of.address[1].text.clone();
    let mut said: Vec<_> = all.iter().map(role).collect();
    said.sort_unstable();
    let roles = ["admin", "guest", "owner"].map(|text| Some(text.to_owned()));
    assert_eq!(said, roles, "{all:?}");
    let first = all[0].number;
    let of: Vec<_> = all.iter().map(|of| of.example_of).collect();
    assert_eq!(of, [None, Some(first), Some(first)]);
}

/// What it is given is nobody's, so that nothing it does with that is an attack.
#[test]
fn an_argument_is_no_attacker_s() {
    let script = "function show(markup) { document.body.innerHTML = markup; fetch('shown'); }";
    assert_eq!(records(script), ["show: GET shown"]);
}

/// A path that is led to another text runs the page again, and its call is of the function and on the object that this made.
#[test]
fn a_page_that_runs_again_has_its_own_function_called() {
    let store = renderer_page::asked_store();
    let markup = "<!doctype html><script>if (name.length > 40) fetch('long');
        class Api { list() { if (name.startsWith('zz-')) fetch(this.base + '/' + name.slice(0, 3)); } }
        const api = new Api; api.base = 'v2';</script>";
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::new(&store, markup, &Visit::of(&visit));
    for _ in 0..2000 {
        explorer.turn(1000);
        for ask in explorer.asks() {
            explorer.came(ask.number, Came::Unsent);
        }
    }
    let texts = |runs: &renderer_solver::record::Runs| -> Option<String> {
        runs.iter().map(|run| run.text.as_deref()).collect()
    };
    let all: Vec<_> = explorer
        .records
        .iter()
        .map(|of| texts(&of.address))
        .collect();
    assert!(all.contains(&Some(format!("{ADDRESS}v2/zz-"))), "{all:?}");
}

/// The function is there again in a world that was let go and made again.
#[test]
fn a_world_that_is_made_again_has_the_function() {
    let script = "var kept = []; for (var i = 0; i < 40000; i++) kept.push({ i: i });
        const all = ['a', 'b', 'c'].map(name => id => { for (var i = 0; i < 40000; i++) kept.push({ i: i });
            return fetch(name + '/' + id).then(r => r.json()).then(of => { if (of.next) fetch(name + '/next'); }); });
        const one = async of => { for (var i = 0; i < 60000; i++) kept.push({ i: i }); await fetch('one'); if (of.more) fetch('one/' + of.more); };
        const two = async of => { for (var i = 0; i < 60000; i++) kept.push({ i: i }); await fetch('two'); if (of.more) fetch('two/' + of.more); };";
    let all = records(script);
    assert!(all.contains(&"one: GET one/{}".to_owned()), "{all:?}");
    assert_eq!(all, within(1 << 27, script));
}

/// What the page's own units decide is asked of no path, and what a pattern replaced says nothing of the unknown beside it.
#[test]
fn a_replaced_start_is_the_page_s_own() {
    let script = "const base = 'v1/'.replace(/[/]?[/]$/, '');
        const get = id => fetch(base + '/' + `/api/${id}/r`.replace(/^[/]+/, ''));";
    assert_eq!(records(script), ["get: GET v1/api/{}/r"]);
}

/// The page's own timers wait while a call goes on, and go on where the call waits for one.
#[test]
fn what_the_page_was_about_to_do_waits() {
    let script = "let turns = 0; const ready = new Promise(is => setTimeout(is, 5000));
        setInterval(() => { turns++; }, 10);
        const load = async id => { await ready; fetch('of/' + id); };
        const soon = async () => { const seen = turns; await new Promise(is => setTimeout(is, 50)); fetch(seen === turns ? 'quiet' : 'busy'); };";
    let all = records(script);
    assert_eq!(all, ["load: GET of/{}", "soon: GET quiet"]);
    assert_eq!(all, within(1 << 27, script));
}

/// The methods beside one that asked are called before most of what lies elsewhere.
#[test]
fn one_that_asks_leads_to_those_beside_it() {
    let others = "kept[kept.length] = function() { return 1; };".repeat(20);
    let blocks = format!("{{ {others} }}").repeat(100);
    let methods: String = (0..30)
        .map(|i| format!("static m{i}(id) {{ return fetch('m{i}/' + id); }}"))
        .collect();
    let script = format!(
        "<!doctype html><script>var kept = []; {} class Api {{ {methods} }} {}</script>",
        blocks, blocks,
    );
    let store = renderer_page::asked_store();
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::new(&store, &script, &Visit::of(&visit));
    while explorer.records.len() < 30 {
        explorer.turn(1000);
        for ask in explorer.asks() {
            explorer.came(ask.number, Came::Unsent);
        }
    }
    let called = explorer.called.len();
    assert!(called < 1500, "{called} of 4,030 functions were called");
}

/// The turn in which each address is asked for that has `/far`, where a call loads this module and nothing else is answered.
fn asked_behind(markup: &str, far: &str) -> Vec<(u32, String)> {
    let store = renderer_page::asked_store();
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::new(&store, markup, &Visit::of(&visit));
    let mut all = Vec::new();
    for turn in 0..4000 {
        explorer.turn(1000);
        for ask in explorer.asks() {
            let url = ask.sent.address.clone();
            let reply = || Reply {
                status: 200,
                body: far.as_bytes().into(),
                url: url.clone(),
                headers: vec![("content-type".to_owned(), "text/javascript".to_owned())],
                ..Reply::default()
            };
            let came = match url.ends_with("/far.js") {
                true => Came::Answer {
                    answer: Answer::Reply(reply()),
                    took: 1.0,
                },
                false => Came::Unsent,
            };
            explorer.came(ask.number, came);
            if url.contains("/far") {
                all.push((turn, url));
            }
        }
    }
    all
}

/// A path that asked for a script which no other had goes on until that has run: what it brings is code that nobody knew.
#[test]
fn a_script_that_is_on_its_way_has_its_share() {
    let other =
        |i| format!("id => {{ let n; for (n = 0; n < 700; n++); fetch('near/{i}/' + id); }}");
    let others: Vec<String> = (0..600).map(other).collect();
    let markup = format!(
        "<!doctype html><script>const load = async () => {{ await import('/far.js'); }}; const kept = [{}];</script>",
        others.join(",\n")
    );
    let far = "let n; for (n = 0; n < 30000; n++); fetch('/far/');";
    let all = asked_behind(&markup, far);
    let [(loaded, _), (ran, _)] = &all[..] else {
        panic!("{all:?}");
    };
    // It needs some 240, and has as many as the others of its lane together: it would have them behind 1,450.
    assert!(ran - loaded < 1200, "{all:?}");
}

/// A function that a call loads stands in the page's table of modules, which is older than the call, and is called as one of the page's own is.
#[test]
fn what_a_call_loads_is_called() {
    let markup = "<!doctype html><script>const load = async () => { return await import('/far.js'); }; const other = id => fetch('near/' + id);</script>";
    // It has more than one turn, and each begins with the world forked.
    let far =
        "let n; for (n = 0; n < 30000; n++); const send = () => fetch('/far/1'); export { send };";
    let all = asked_behind(markup, far);
    let has_called = all.iter().any(|(_, url)| url.contains("/far/"));
    assert!(has_called, "{all:?}");
}

/// A page is not looked through again right behind the last time, for the work that this is beside that of others: where there is none it is.
#[test]
fn what_comes_as_the_page_was_just_looked_through_is_called() {
    let script = "const all = []; for (let i = 0; i < 60000; i++) all.push({ i });
        setTimeout(() => fetch('a').then(r => { window.api = { send: () => fetch('behind') }; }), 100);";
    let store = renderer_page::asked_store();
    let markup = format!("<!doctype html><script>{script}</script>");
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&[("location.href", ADDRESS)]));
    let mut all = Vec::new();
    for _ in 0..3000 {
        let waits = explorer.turn(1000);
        let asks = explorer.asks();
        if asks.is_empty() && matches!(waits, Waits::Nothing) {
            break;
        }
        for ask in asks {
            all.push(ask.sent.address.replace(ADDRESS, ""));
            let answer = Answer::Reply(Reply {
                status: 200,
                url: ask.sent.address.clone(),
                ..Reply::default()
            });
            explorer.came(ask.number, Came::Answer { answer, took: 1.0 });
        }
    }
    assert_eq!(all, ["a", "behind"]);
}

/// A text that is tried for an arm which has none may lead a call to wait for what the page asked before it, of which no answer came yet.
#[test]
fn a_call_that_waits_for_the_page_s_request_is_over() {
    let script = "const ready = fetch('never');
        const load = async () => { const tab = name; if (tab.startsWith('a')) { if (tab === 'b') fetch('no'); else fetch('a'); } else await ready; };";
    let store = renderer_page::store();
    let markup = format!("<!doctype html><script>{script}</script>");
    let visit = [("location.href", ADDRESS), ("window.name", "a")];
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&visit));
    let mut asked = Vec::new();
    for _ in 0..500 {
        explorer.turn(1000);
        for ask in explorer.asks() {
            let address = ask.sent.address.to_string().replace(ADDRESS, "");
            if address != "never" {
                explorer.came(ask.number, Came::Unsent);
            }
            asked.push(address);
        }
    }
    asked.sort();
    asked.dedup();
    assert_eq!(asked, ["a", "never"]);
}

/// How many turns the solver has until nothing waits, on a page of which no request leaves.
fn turns(script: &str) -> usize {
    let store = renderer_page::store();
    let markup = format!("<!doctype html><script>{script}</script>");
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&[("location.href", ADDRESS)]));
    let is_over = |turn: &usize| {
        let waits = explorer.turn(1000);
        let asks = explorer.asks();
        let is_over = asks.is_empty() && waits == Waits::Nothing;
        for ask in asks {
            explorer.came(ask.number, Came::Unsent);
        }
        is_over || *turn == 5000
    };
    (0..=5000).find(is_over).expect("the last one is the end")
}

/// Another path may have called all that waited to be called, and then nothing is left.
#[test]
fn a_page_whose_functions_call_each_other_ends() {
    let script = "const org = new URL(location.href);
        const same = n => (n = new URL(n, location.origin), org.protocol === n.protocol && org.host === n.host && org.port === n.port);
        const send = p => { const x = new XMLHttpRequest; x.open('GET', p, true); x.send(); };
        const send2 = p => { const s = same(p); const x = new XMLHttpRequest; x.open('GET', p, true); if (s) x.setRequestHeader('a', 'b'); x.send(); };
        const one = e => send(`/api/one/${e}/meta`); const two = e => send2(`/api/two/${e}/meta`);";
    let turns = turns(script);
    assert!(turns < 5000, "it goes on after {turns} turns");
}

/// URL §4.4 "path state": what stands behind a `..` is where it came from, and a part of which no text is known has no units there.
#[test]
fn an_argument_stands_in_a_path_that_goes_up() {
    let script = "const one = id => fetch(`../v1/one/${id}/meta`); const two = (a, b) => fetch(`./x/../two/${a}/${b}`);
        const three = id => fetch(`../${id}/three`);";
    let all = records(script);
    let all: Vec<_> = all
        .iter()
        .map(|of| of.replace("https://a.test/", ""))
        .collect();
    let expected = [
        "one: GET v1/one/{}/meta",
        "three: GET {}/three",
        "two: GET two/{}/{}",
    ];
    assert_eq!(all, expected);
}

/// The first record of a page whose script this is.
fn first_record(script: &str) -> renderer_solver::record::Record {
    let store = renderer_page::store();
    let markup = format!("<!doctype html><script>{script}</script>");
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&[("location.href", ADDRESS)]));
    for _ in 0..200 {
        explorer.turn(1000);
        if !explorer.records.is_empty() {
            return explorer.records.swap_remove(0);
        }
    }
    panic!("it asks for nothing");
}

/// The method, the address and the body, with an unknown as `{}`.
fn parts(record: &renderer_solver::record::Record) -> [String; 3] {
    let one = |run: &renderer_solver::record::Run| {
        let text = run.text.as_deref().filter(|_| run.from.is_empty());
        text.unwrap_or("{}").to_owned()
    };
    let spelled =
        |runs: &renderer_solver::record::Runs| -> String { runs.iter().map(one).collect() };
    let body = match &record.body {
        Some(renderer_solver::record::Body::Text { runs, .. }) => spelled(runs),
        Some(renderer_solver::record::Body::Json { nodes, .. }) => {
            renderer_solver::record::json(nodes, &mut |run| Some(one(run))).unwrap()
        }
        body => format!("{body:?}"),
    };
    [spelled(&record.method), spelled(&record.address), body]
}

/// Whoever calls a function gives it what it takes: the first request of a call has all the parts that it can have, by answers that agree.
#[test]
fn the_first_request_of_a_call_has_all_its_parts() {
    let script = "const make = (id, of) => { let to = 'x/' + id; if (of.sort) to += '?sort=' + of.sort;
            const ids = []; for (let i = 0; i < of.items.length; i++) ids.push(of.items[i].id);
            const body = of.data ? of.data : null; const sent = body === undefined ? 'none' : { data: body ?? 'null', ids };
            return fetch(to, { method: of.method === undefined ? 'GET' : 'POST', body: JSON.stringify(sent) }); };";
    let expected = [
        "POST",
        "https://a.test/p/x/{}?sort={}",
        r#"{"data":{},"ids":[{}]}"#,
    ];
    assert_eq!(parts(&first_record(script)), expected);
}

/// ECMAScript §25.5.2 JSON.stringify: what it gives is no empty text, so a page that sends a body where it has one sends this.
#[test]
fn a_body_of_json_is_there() {
    let script = "const save = of => { const body = JSON.stringify(of); return fetch('save', { method: 'POST', ...body && { body } }); };";
    let own = "const save = of => { const body = typeof of === 'string' ? of : JSON.stringify(of);
        return fetch('save', { method: 'POST', ...body && { body } }); };";
    for script in [script, own] {
        let expected = ["POST", "https://a.test/p/save", "{}"];
        assert_eq!(parts(&first_record(script)), expected, "{script}");
    }
}

/// What is said of a request does not go through the whole path that makes it, which a build with checks counts.
#[test]
fn a_path_of_many_requests_is_not_walked_at_each() {
    let script = "const each = all => all.map((id, i) => fetch('each/' + i + '/' + id));";
    let store = renderer_page::store();
    let markup = format!("<!doctype html><script>{script}</script>");
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&[("location.href", ADDRESS)]));
    while explorer.records.len() < 150 {
        explorer.turn(1000);
        for ask in explorer.asks() {
            explorer.came(ask.number, Came::Unsent);
        }
    }
}

/// A framework calls the parts of a page from one place, and each needs what it sets up before. One that the page did not call is called in the
/// place of another, on that ground, and what it makes is called from there, with what it was given.
#[test]
fn a_part_of_the_page_is_called_as_its_framework_calls_the_others() {
    let script = "let current = null;
        const use = () => { if (!current) throw new SyntaxError('26'); return current; };
        const setsUp = (part, given) => { current = { team: 'a' }; const { setup } = part; const shows = setup(given); current = null; return shows; };
        const home = { name: 'home', setup(p) { use(); return () => 'home'; } };
        const about = { name: 'about', setup(p) { use(); return () => 'about'; } };
        const users = { name: 'users', setup(p) { const { team } = use(); const load = () => fetch(`teams/${team}/users/${p.id}`); return () => load; } };
        window.parts = [home, about, users];
        setsUp(home, {})(); setsUp(about, {})();";
    assert_eq!(records(script), ["load: GET teams/a/users/{}"]);
}

/// What a function needs may be there only later.
#[test]
fn a_function_that_asked_for_nothing_is_called_again_later() {
    let script = "let base; const get = id => fetch(base.join('/') + '/api/' + id);
        setTimeout(() => { base = ['v2', 'late']; const made = () => 1; made(); }, 3000);";
    assert_eq!(records(script), ["get: GET v2/late/api/{}"]);
}

/// Who makes a function anew has another object for it, and that is called where it stands: here the first one never comes to its request.
#[test]
fn a_function_that_threw_is_called_as_it_was_made_later() {
    let script = "const client = base => ({ list(id) { return fetch(base.join('/') + '/list/' + id); } });
        window.api = client(); setTimeout(() => { window.api = client(['v2', 'late']); const made = () => 1; made(); }, 3000);";
    assert_eq!(records(script), ["list: GET v2/late/list/{}"]);
}

/// The scripts of the page ran, and only a picture is still to come, which the load event waits for. A call goes on in a world of its own, so that the
/// page's own path has what it had.
#[test]
fn functions_are_called_while_a_picture_is_on_its_way() {
    let markup = "<!doctype html><img src=far.png><script>let count = 0; const send = id => { count += 1; fetch(`sent/${id}/${count}`); };
        onload = () => fetch('loaded/' + count);</script>";
    let store = renderer_page::asked_store();
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::new(&store, markup, &Visit::of(&visit));
    let (mut picture, mut all) = (None, Vec::new());
    for turn in 0..2000 {
        explorer.turn(1000);
        for ask in explorer.asks() {
            let address = ask.sent.address.replace(ADDRESS, "");
            match &address[..] {
                "far.png" => picture = Some(ask.number),
                _ => explorer.came(ask.number, Came::Unsent),
            }
        }
        if turn == 1000 {
            all = explorer.records.iter().map(spelled).collect();
            let picture = picture.take().expect("the page has one");
            let answer = Answer::Failed;
            explorer.came(picture, Came::Answer { answer, took: 1.0 });
        }
    }
    assert!(all.iter().any(|of| of == "send: GET sent/{}/1"), "{all:?}");
    assert!(
        !all.iter().any(|of| of == "nobody: GET loaded/0"),
        "{all:?}"
    );
    let all: Vec<String> = explorer.records.iter().map(spelled).collect();
    assert!(all.iter().any(|of| of == "nobody: GET loaded/0"), "{all:?}");
    assert!(!all.iter().any(|of| of.contains("loaded/1")), "{all:?}");
}

/// Where the page takes something else for an argument that it was not given, that is what the other path has there.
#[test]
fn an_argument_has_what_the_page_takes_for_none() {
    let script =
        "window.invite = (role, sort) => fetch('invite/' + (role || 'viewer') + (sort ?? '/up'));";
    let mut all = records(script);
    all.sort();
    let expected = ["viewer/up", "viewer{}", "{}/up", "{}{}"];
    let expected = expected.map(|of| format!("a function: GET invite/{of}"));
    assert_eq!(all, expected);
}

/// The object that a caller makes has members that nobody knows of, and no more of them are made up. One that the page's code makes has none.
#[test]
fn a_body_that_the_caller_makes_is_open() {
    use renderer_solver::record::{Body, Value};
    let of = |script: &str| {
        let Some(Body::Json { nodes, .. }) = first_record(script).body else {
            panic!("it sends JSON")
        };
        let Value::Object { count, is_open } = nodes[0].value else {
            panic!("it sends an object")
        };
        (count, is_open)
    };
    let sends = "fetch('save', { method: 'POST', body: JSON.stringify(sent) })";
    let own =
        format!("const save = of => {{ const sent = {{ ...of, own: 1 }}; return {sends}; }};");
    let kept = format!(
        "const save = of => {{ const sent = {{}}; for (const [k, v] of Object.entries(of)) sent[k] = v; return {sends}; }};"
    );
    let none = format!("const save = () => {{ const sent = {{}}; return {sends}; }};");
    let options =
        "const save = (sent, more) => fetch('save', { method: 'POST', body: JSON.stringify({ own: sent }), ...more });"
            .to_owned();
    assert_eq!(
        [own, kept, none, options].map(|script| of(&script)),
        [(1, true), (0, true), (0, false), (1, false)]
    );
}

/// What stands in the holes of the records of a page with this script, the best that came: each with the address and with why.
fn holes(script: &str) -> Vec<String> {
    use renderer_solver::record::{Hole, Why};
    let store = renderer_page::store();
    let markup = format!("<!doctype html><script>{script}</script>");
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&[("location.href", ADDRESS)]));
    for _ in 0..400 {
        explorer.turn(1000);
        for ask in explorer.asks() {
            explorer.came(ask.number, Came::Unsent);
        }
    }
    let mut all: Vec<String> = Vec::new();
    for record in &explorer.records {
        let better = explorer.better.iter();
        let better = better.filter(|of| of.record == record.number);
        let mut holes: Vec<Hole> = record.holes.clone();
        for of in better {
            let at = holes.iter().position(|hole| hole.run == of.hole.run);
            holes[at.expect("it is one of the record's")] = of.hole.clone();
        }
        assert_eq!(
            holes.len(),
            record
                .runs()
                .iter()
                .filter(|run| run.text.is_none())
                .count()
        );
        let [_, address, _] = parts(record);
        let address = address.replace(ADDRESS, "");
        for hole in holes {
            let why = match &hole.stands.why {
                Why::Elsewhere(said) => format!("as in {}", said.replace("/p/", "")),
                Why::Asked => "asked".to_owned(),
                Why::Page(said) => said.split(" at ").next().unwrap().to_owned(),
                Why::Server(None) => "of the server".to_owned(),
                Why::Server(Some(list)) => format!("listed by {}", list.replace("/p/", "")),
                Why::Made => "made up".to_owned(),
            };
            let may = if hole.is_optional {
                ", or left out"
            } else {
                ""
            };
            all.push(format!("{address}: {} ({why}{may})", hole.stands.text));
        }
    }
    all.sort();
    all.dedup();
    all
}

/// What stands where no path had a value, and why: what the same key has in another request of the same thing, what the page's code has there, an
/// identifier of the server with the request that lists those, and else what is made up.
#[test]
fn a_hole_has_what_may_stand_there() {
    let script = "const send = (to, of) => fetch(to, { method: 'POST', body: JSON.stringify(of) });
        window.api = {
            list: () => fetch('folders/'),
            save: (folderId, name, parent_id) => send(`folders/${folderId}/update`, { name, parent_id }),
            make: () => send('folders/new', { name: 'My folder' }),
            invite: (email, role) => { if (role === 'admin') fetch('log'); return send('users/invite', { email, role }); },
            open: id => fetch('table/' + id),
            tables: () => fetch('tables'),
            find: (q, limit) => fetch('rows?q=' + q + (limit === undefined ? '' : '&limit=' + limit)),
            sorts: (page, { order = 'desc' }) => fetch(`rows?order=${order}`),
            rewind: (year, refresh, zone) => send('graphql', { variables: { year, refresh, zone },
                query: 'query Rewind($year: Int!, $refresh: Boolean, $zone: String) { rewind(year: $year) { id } }' }),
            starts: () => { fetch('log?aid=a7', { headers: { 'X-Api-Key': 'k7' } }); fetch('ping?aid=a7&n=1'); fetch('pong?n=2'); },
            track: (aid, n, key) => fetch(`track?aid=${aid}&n=${n}`, { headers: { 'X-Api-Key': key } }),
            touch: () => { if (window.none) client.push(7, { method: 'PATCH' }); },
        };
        window.page = { shown: { ownerName: 'ada', size: 7 }, all: [{ ownerName: 'ada', size: 8 }, { ownerName: null }],
            apiBase: 'https://api.test/v1', site: { site_tag: 't9', repoName: 'tool' } };
        window.api.topics = repo => fetch('topics/' + repo);
        window.api.first = apiBase => fetch(`${apiBase}/hello?site_tag=${page.siteTag}&lang=`);
        window.api.policy = policyUrl => fetch(policyUrl, { method: 'PUT', body: JSON.stringify({ kind: 'policy' }) });
        window.api.stars = (owner, size) => fetch(`stars?owner_name=${owner}&size=${size}`);
        window.client = { push: (id, options) => fetch('push/' + id, { method: options.method }) };";
    let all = holes(script);
    let expected = [
        "folders/{}/update: My folder (as in POST folders/new)",
        "folders/{}/update: folder-id (listed by GET folders/)",
        "folders/{}/update: parent-id (of the server)",
        "graphql: 1 (made up)",
        "graphql: text (made up, or left out)",
        "graphql: true (made up, or left out)",
        "push/{}: PATCH (a call of push)",
        "rows?order={}: desc (as in GET rows, or left out)",
        "rows?q={}&limit={}: 1 (made up, or left out)",
        "rows?q={}&limit={}: text (made up)",
        "stars?owner_name={}&size={}: 1 (made up)",
        "stars?owner_name={}&size={}: ada (as in the page's own state)",
        "table/{}: table-id (listed by GET tables)",
        "{}/hello?site_tag={}&lang={}:  (made up)",
        "{}/hello?site_tag={}&lang={}: https://api.test/v1 (as in the page's own state)",
        "{}/hello?site_tag={}&lang={}: t9 (as in the page's own state)",
        "{}: https://example.com/ (made up)",
        "topics/{}: tool (as in the page's own state)",
        "track?aid={}&n={}: a7 (as in GET log)",
        "track?aid={}&n={}: k7 (as in GET log)",
        "users/invite: admin (as in POST users/invite)",
        "users/invite: name@example.com (made up)",
    ];
    for of in expected {
        assert!(all.iter().any(|one| one == of), "{of}: {all:#?}");
    }
}

/// What stands behind a reply that never came is there on the path that has one made up, and is clicked, whether the request was held back or failed.
/// What its listener asks for has what a person typed before, and the page's own values.
#[test]
fn a_click_behind_no_reply_sends_what_the_page_has() {
    let script = "const box = document.createElement('input'); box.id = 'mail'; document.body.append(box);
        const invite = (email, role) => fetch('invite', { method: 'POST', body: JSON.stringify({ email, role: role || 'viewer' }) });
        fetch('me').then(r => r.json()).then(me => { if (me.admin) {
            const b = document.createElement('button'); b.textContent = 'Invite';
            b.onclick = () => invite(document.querySelector('#mail').value); document.body.append(b); } });";
    let failed = || Came::Answer {
        answer: Answer::Failed,
        took: 5.0,
    };
    for came in [failed, || Came::Unsent] {
        let store = renderer_page::asked_store();
        let markup = format!("<!doctype html><body><script>{script}</script>");
        let mut explorer =
            Explorer::new(&store, &markup, &Visit::of(&[("location.href", ADDRESS)]));
        explorer.measures_with(Box::new(ahem::Ahem::read()));
        for _ in 0..200 {
            explorer.turn(1000);
            for ask in explorer.asks() {
                explorer.came(ask.number, came());
            }
        }
        let sent = explorer.records.iter();
        let mut sent = sent.filter(|of| of.uncalled.is_none() && of.body.is_some());
        let sent = parts(sent.next().expect("the click leads there"));
        assert_eq!(sent[2], r#"{"email":"{}","role":"viewer"}"#);
    }
}

/// No member of what JSON spells is a function, so what a client asks any body for, as whether it is a stream, says nothing of the one it sends.
#[test]
fn no_member_is_a_function() {
    let script = "const is = f => typeof f === 'function';
        window.send = data => { if (is(data.pipe) || !is(data.append) && 'symbol' == typeof data) fetch('stream'); else fetch('send'); };";
    let all = all_parts(script).into_iter().map(|[_, to, _]| to);
    assert_eq!(all.collect::<Vec<_>>(), [format!("{ADDRESS}send")]);
}

/// What a function that nothing in the page called is given has functions as well as values. The one that it has as `fetch` is the browser's, as
/// SvelteKit gives it to each `load` of a route, and any other gives what nobody knows, the same for the same.
#[test]
fn an_argument_has_functions() {
    let script = "window.load = async ({ fetch: send, url, params, parent }) => {
        const { user } = await parent(), sort = url.searchParams.get('sort') ?? 'alpha', query = ['sort=' + encodeURIComponent(sort), 'by=' + url.searchParams.get('by')];
        await send('user/' + user.id);
        await send(new Request('/things/' + params.id + '?' + query.join('&'), { method: 'PUT' })); };";
    let mut all = records(script);
    all.retain(|of| !of.contains("alpha"));
    let expected = [
        "a function: GET user/{}",
        "a function: PUT https://a.test/things/{}?sort={}&by={}",
    ];
    assert_eq!(all, expected);
}

/// How many a list has that the page joins is no fact of the API: a request that has them is said for one, for two and for no more.
#[test]
fn a_list_of_any_length_is_one_request() {
    let script = "window.show = ids => { const all = []; for (const id of ids) all.push(encodeURIComponent(id.name)); fetch('things/' + all.join(',')); };";
    let expected = ["things/", "things/{}", "things/{},{}"];
    let expected = expected.map(|of| format!("a function: GET {of}"));
    assert_eq!(records(script), expected);
}

/// Nor is how many members an object has that the page goes through, whatever it makes of them.
#[test]
fn an_object_of_any_size_is_one_request() {
    let script = "window.api = {
        query(o) { const all = new URLSearchParams(); for (const key in o.query) all.set(key, o.query[key]); fetch('query?' + all); },
        body(o) { const all = {}; for (const key in o.data) all[key] = o.data[key]; fetch('body', { method: 'POST', body: JSON.stringify(all) }); },
        headers(o) { fetch('headers', { headers: Object.fromEntries(Object.entries(o.headers)) }); },
    };";
    let all: Vec<String> = run(1 << 33, script).iter().map(spelled).collect();
    let count = |of: &str| all.iter().filter(|one| one.contains(of)).count();
    let counts = [" query?", " body", " headers"].map(count);
    assert!(
        counts.iter().all(|count| (2..=3).contains(count)),
        "{all:#?}"
    );
}

/// An object that nobody gave has a text of its own where it is made one, and its JSON is not known, be it that nothing was asked of its members.
#[test]
fn an_object_that_nobody_gave_is_not_known_as_a_text() {
    let script = "const is = v => Object.prototype.toString.call(v) === '[object Object]';
        const text = v => encodeURIComponent(is(v) ? JSON.stringify(v) : v);
        window.api = {
            task: id => fetch('task/' + encodeURIComponent(id.toString())),
            user: user => user && fetch('users?user=' + text(user) + '&of=' + text({ a: 1 }) + '&no=' + text({})),
            all: ids => fetch('all/' + ids.join()),
            tags: tags => Array.isArray(tags) && fetch('tags?of=' + encodeURIComponent(JSON.stringify(tags))),
        };";
    let all = [
        "all: GET all/{}",
        "tags: GET tags?of={}",
        "task: GET task/{}",
        "user: GET users?user={}&of=%7B%22a%22%3A1%7D&no=%7B%7D",
    ];
    assert_eq!(records(script), all);
}

/// Neither is an item of storage that nobody stored, which a page reads as JSON and sends.
#[test]
fn an_item_that_nobody_stored_is_not_known_as_a_text() {
    let script = "const read = key => { const of = localStorage.getItem(key); return of && JSON.parse(of); };
        const token = read('token'), headers = {}; if (token) headers.authorization = token; fetch('me', { headers });";
    let all = run(1 << 33, script);
    let sent = all.iter().filter_map(|of| of.headers.first());
    let sent: Vec<String> = sent
        .map(|(_, runs)| {
            runs.iter()
                .map(|run| run.text.clone().unwrap_or("{}".to_owned()))
                .collect()
        })
        .collect();
    assert!(!sent.is_empty(), "{all:?}");
    assert!(!sent.iter().any(|of| of.contains("object")), "{sent:?}");
}

/// A method that is a member of what nobody gave is not known, whatever the page does with its letters, and what the page has where there is none is.
#[test]
fn a_method_that_nobody_gave_is_not_known() {
    let script = "window.api = {
        opens(o) { const x = new XMLHttpRequest(); x.open((o.method || 'put').toUpperCase(), 'one/' + o.id); x.send(); },
        fetches(o) { fetch('two/' + o.id, { method: o.method || 'post' }).then(() => fetch('behind')); } };";
    let all = [
        "fetches: GET behind",
        "fetches: POST two/{}",
        "fetches: {} two/{}",
        "opens: PUT one/{}",
        "opens: {} one/{}",
    ];
    assert_eq!(records(script), all);
}

/// What a page writes in the place of an object that JSON has no text for is no value of what nobody gave, by whatever it takes that for a window.
#[test]
fn an_argument_is_no_window_in_a_message() {
    let of_window = [
        "o && o.document && o.location && o.alert && o.setInterval",
        "o && o.window === o",
    ];
    for of_window in of_window {
        let script = format!("const isWindow = o => {of_window};
            const write = (key, value) => isWindow(value) ? '$WINDOW' : value && value.$evalAsync && value.$watch ? '$SCOPE' : value;
            window.api = {{ send(of, next) {{
                fetch('offer?next=' + JSON.stringify(next, write), {{ method: 'POST', body: JSON.stringify({{ zip: of.zip, kind: 'a' }}, write) }}); }} }};");
        let all = all_parts(&script);
        assert!(!all.is_empty(), "{of_window}");
        for part in all.iter().flatten() {
            let names = ["$", "document", "window"];
            assert!(!names.iter().any(|name| part.contains(name)), "{all:?}");
        }
        let [zip, next] = [r#"{"zip":{},"kind":"a"}"#, "offer?next={}"];
        assert!(
            all.iter().any(|of| of[1].ends_with(next) && of[2] == zip),
            "{all:?}"
        );
    }
}

/// Neither is it of one that the page took for an object first, as the parameters of a client of AngularJS.
#[test]
fn an_object_that_nobody_gave_is_no_window_in_a_parameter() {
    let script = "const isWindow = b => b && b.document && b.location && b.alert && b.setInterval, isDate = b => '[object Date]' === ({}).toString.call(b);
        const write = (key, a) => isWindow(a) ? '$WINDOW' : a && a.$evalAsync && a.$watch ? '$SCOPE' : a;
        const spell = a => { const all = []; Array.isArray(a) || (a = [a]);
            a.forEach(a => { if (null != a && 'object' === typeof a) a = isDate(a) ? a.toISOString() : JSON.stringify(a, write);
                all.push('aid=' + encodeURIComponent(a)); });
            return all.join('&'); };
        window.api = { offers(aid) { fetch('offers?' + spell(aid)); } };";
    let all: Vec<String> = all_parts(script).into_iter().map(|[_, to, _]| to).collect();
    assert!(!all.is_empty());
    let has = |to: &String| ["$", "%24", "WINDOW"].iter().any(|of| to.contains(of));
    assert!(!all.iter().any(has), "{all:?}");
}

/// What a function that nobody called makes a text of is one, or what has a text of its own, and no object whose text says nothing.
#[test]
fn an_argument_that_is_joined_is_a_text() {
    let script = "window.show = o => { fetch('five/' + o + '?m=' + o.mode); };";
    let all = records(script);
    assert!(all.contains(&"a function: GET five/{}?m={}".to_owned()));
    assert!(all.iter().all(|of| !of.contains("bject")), "{all:?}");
}

/// The names of what a message has beside the members that the page reads are nobody's: a request with all that it has is said for one without any and for
/// one that has more, and names none.
#[test]
fn members_that_nobody_named_are_none_of_a_request() {
    let script = "window.onmessage = ({ data }) => { if (data.kind) fetch('all', { method: 'POST', body: JSON.stringify(data) }); };";
    let all = all_parts(script).into_iter().map(|[_, _, body]| body);
    let mut all: Vec<String> = all.collect();
    all.sort();
    // The second has more, and the third is that of the call by nobody.
    assert_eq!(all, [r#"{"kind":{}}"#, r#"{"kind":{}}"#, "{}"]);
}

/// What a text begins with decides for each of the unknown what is behind it: whether it is one, and what its first unit is.
#[test]
fn the_page_s_own_units_say_what_a_text_begins_with() {
    let script =
        "window.show = page => { let query = 'page=' + encodeURIComponent(page) + '&all=1';
        if (query.startsWith('?')) query = query.substring(1);
        fetch(query ? 'things?' + query : 'things'); };";
    assert_eq!(records(script), ["a function: GET things?page={}&all=1"]);
}

fn all_parts(script: &str) -> Vec<[String; 3]> {
    let store = renderer_page::asked_store();
    let markup = format!("<!doctype html><body><script>{script}</script>");
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&[("location.href", ADDRESS)]));
    for _ in 0..400 {
        explorer.turn(1000);
        for ask in explorer.asks() {
            explorer.came(ask.number, Came::Unsent);
        }
    }
    explorer.records.iter().map(parts).collect()
}

/// A function that sends what it is given says no field. Who calls it does, in a function that nobody made since what it stands in is behind a
/// guard: the scopes around that are made up, but for the functions that they name and for what is written once.
#[test]
fn who_calls_one_that_sends_what_it_is_given_says_its_fields() {
    let script = "const client = { cards: { add: (id, body) => fetch('cards/' + id, { method: 'POST', body: JSON.stringify(body) }) },
              rows: { add: (id, body) => fetch('rows/' + id, { method: 'POST', body: JSON.stringify(body) }) } };
        const clean = text => text.trim();
        window.start = async () => { const { api: t, flags } = await inject('api'); const title = ref(''), kind = 'card';
            const base = () => t.base();
            const save = async (size) => { if (!flags.can_save) return; await t.log(); t.cards.add(base().id, { kind, title: clean(title.value), size }); };
            expose(save); };";
    let all = all_parts(script);
    let cards = all.iter().filter(|[_, to, _]| to.contains("cards"));
    let bodies: Vec<&str> = cards.map(|[.., body]| &body[..]).collect();
    assert!(
        bodies.contains(&r#"{"kind":"card","title":"{}","size":{}}"#),
        "{all:#?}"
    );
    let mut rows = all.iter().filter(|[_, to, _]| to.contains("rows"));
    assert!(rows.all(|[.., body]| !body.contains("kind")), "{all:#?}");
}

/// What a call has to do with a function of the page is only the name of the member where nobody gave the object. A request without a method says that the
/// function is another one.
#[test]
fn a_member_that_is_only_called_the_same_makes_no_request() {
    let script = "window.wire = { send: (to, data, how) => { const x = new XMLHttpRequest; x.open(how, 'wire/' + to); x.send(data); } };
        window.start = async () => { const { bus, frames } = await inject('bus');
            const tell = data => { bus.send('shown', data, frames.id); }; const keep = data => { bus.send('kept', data, 'PUT'); };
            expose(tell, keep); };";
    let all = records(script);
    let has = |of: &str| all.iter().any(|one| one.contains(of));
    assert!(has("PUT wire/kept"), "{all:#?}");
    assert!(!has("wire/shown"), "{all:#?}");
}

/// The page's own client, called with nothing known, is no endpoint; who gives it an address is, and so is one that puts a name of its own there, once.
#[test]
fn a_client_that_is_given_nothing_makes_no_request() {
    let script = "window.api = {
        send: of => fetch(of.url || of.path, { method: of.method, body: of.data }),
        ask: of => fetch((of.base || of.server) + '?lang=' + of.lang + (of.size ? '&size=' + of.size : '')),
        far: path => fetch('https://far.test/' + path),
        drop: id => api.send({ url: 'items/' + id, method: 'DELETE' }) };";
    let all = [
        "ask: GET {}?lang={}&size={}",
        "drop: DELETE items/{}",
        "far: GET https://far.test/{}",
    ];
    assert_eq!(records(script), all);
    let asks = run(1 << 33, script);
    let asks = asks.iter().filter(|of| spelled(of).starts_with("ask"));
    assert_eq!(asks.count(), 1);
}

/// A function that was called before anybody made it, and asked for nothing without what its scope holds, is called once more where somebody did.
#[test]
fn who_was_called_before_it_was_made_is_called_again() {
    let script = "const client = { add: (body) => fetch('cards', { method: 'POST', body: JSON.stringify(body) }) };
        class Kind { #name = 'card'; static of(kind) { return kind.#name; } }
        window.start = () => {
            for (let i = 0; i < 4000; i++) {}
            const kind = new Kind;
            window.save = (size) => client.add({ kind: Kind.of(kind), size });
        };";
    let all = all_parts(script);
    let bodies: Vec<&str> = all.iter().map(|[.., body]| &body[..]).collect();
    assert!(bodies.contains(&r#"{"kind":"card","size":{}}"#), "{all:#?}");
}

/// A client asks every body for the members that some have, whatever this one is: none of them is a field of it. One is that the page puts
/// there, and one whose value it compares with its own.
#[test]
fn what_is_only_asked_for_is_no_field() {
    let script = "const client = data => { if (data.getBoundary) fetch('form'); if (data.signal && data.signal.aborted) fetch('blob'); if (Array.isArray(data.$parts)) fetch('parts');
            const copy = {}; Object.keys(data).forEach(key => copy[key] = data[key]); return fetch('send', { method: 'POST', body: JSON.stringify(copy) }); };
        window.pass = given => client(given.body);
        window.put = given => client({ title: given.title, size: 3 });
        window.kind = given => given.body.kind === 'card' && client(given.body);";
    let mut all: Vec<_> = all_parts(script)
        .into_iter()
        .filter(|[_, to, _]| to.ends_with("send"))
        .map(|[.., body]| body)
        .collect();
    all.sort_unstable();
    all.dedup();
    let without = r#"{"size":3}"#;
    assert_eq!(
        all,
        [
            r#"{"kind":"{}"}"#,
            without,
            r#"{"title":{},"size":3}"#,
            "{}"
        ]
    );
}

/// A client of an interface puts what its caller gives over the parts of a request that it says itself: these are the page's own and known.
#[test]
fn what_a_caller_gives_leaves_the_address_as_it_is() {
    let script = "const send = async ({ path, query, body, ...rest }) =>
            fetch(path + (query ? '?' + Object.keys(query) : ''), { ...rest, body: body && JSON.stringify(body) });
        window.api = { all: (more = {}) => send({ path: 'api/v1/all', method: 'GET', format: 'json', ...more }),
            one: (id, more = {}) => send({ path: `api/v1/one/${id}`, method: 'POST', ...more }) };";
    let all = all_parts(script);
    let mut first: Vec<_> = all
        .iter()
        .take(2)
        .map(|[method, to, _]| (&method[..], &to[..]))
        .collect();
    first.sort_unstable();
    let expected = [
        ("GET", "https://a.test/p/api/v1/all"),
        ("POST", "https://a.test/p/api/v1/one/{}"),
    ];
    assert_eq!(first, expected);
}

/// A timer that a call left behind and that comes to nothing has fewer and fewer turns, so what a path of the page does for long is soon there.
#[test]
fn a_timer_that_comes_to_nothing_holds_up_no_other_lane() {
    let script = "<!doctype html><script>const ticks = (then) => setInterval(() => then(), 10);
        if (location.hash === '#go') { let sum = 0; for (let at = 0; at < 300000; at += 1) sum += at % 7; fetch('done'); }</script>";
    let store = renderer_page::asked_store();
    let visit = [("location.href", ADDRESS), ("location.hash", "")];
    let mut explorer = Explorer::new(&store, script, &Visit::of(&visit));
    while explorer.records.is_empty() {
        explorer.turn(1000);
    }
    let count = explorer.threw.len();
    assert!(count < 100_000, "{count} throws");
}

/// What the page puts beside all that it was given is its own field, though that may have another value for it.
#[test]
fn what_stands_beside_all_that_was_given_is_a_field() {
    let script = "window.a = given => fetch('x', { method: 'POST', body: JSON.stringify({ dry: !0, size: 3, ...given }) })";
    let all = all_parts(script);
    assert_eq!(all[0][2], r#"{"dry":true,"size":3}"#);
}

/// The call waits for what never comes, and the page set answers aside that it has by itself: where nobody comes to a request, asking the page
/// about that ends too.
#[test]
fn a_call_that_waits_for_ever_ends_beside_answers_of_the_page() {
    let script = "const asks = async () => { for (;;) await fetch('data:,1'); }; asks(); asks();
        window.app = { waits() { if (name.length === 3 && name.startsWith('abcd')) fetch('never'); return new Promise(() => {}); } };";
    let store = renderer_page::asked_store();
    let markup = format!("<!doctype html><script>{script}</script>");
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&visit));
    for _ in 0..2000 {
        explorer.turn(1000);
    }
    assert!(!explorer.called.is_empty());
    assert!(explorer.counts.proven > 0);
    assert_eq!(explorer.records.len(), 0);
}

/// How many turns it took until so many addresses were asked for, by a page of `count` functions of which `of` says the text.
fn turns_until(count: u32, of: impl Fn(u32) -> String, before: &str, addresses: usize) -> u32 {
    let functions: Vec<String> = (0..count)
        .map(|i| format!("const f{i} = {};", of(i)))
        .collect();
    let script = format!("{before} {}", functions.join("\n"));
    let store = renderer_page::asked_store();
    let markup = format!("<!doctype html><script>{script}</script>");
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&visit));
    let mut turns = 0;
    let mut asked = std::collections::BTreeSet::new();
    while asked.len() < addresses {
        let waits = explorer.turn(1000);
        assert!(!matches!(waits, Waits::Nothing), "{} asked", asked.len());
        turns += 1;
        asked.extend(explorer.records.drain(..).map(|of| spelled(&of)));
        for ask in explorer.asks() {
            explorer.came(ask.number, Came::Unsent);
        }
    }
    turns
}

const CLIENT: &str = "const client = { get: n => fetch(String.fromCharCode(97 + n % 26) + n) };";

/// Where one led to a request, those that read what it reads are called before the others, though nothing in their text is an address.
#[test]
fn who_reads_what_one_reads_that_asked_is_next() {
    let of = |i: u32| match i % 41 {
        20 => format!("() => client.get({i})"),
        _ => format!("a => [a, {i}]"),
    };
    let turns = turns_until(1600, of, CLIENT, 39);
    assert!(turns < 300, "{turns} turns");
}

/// Of two ways to a server the one whose readers all ask for the same is behind the other once that is known.
#[test]
fn who_asks_for_the_same_again_waits() {
    let of = |i: u32| match i % 40 {
        20 => format!("() => other.get({i})"),
        0..20 => "() => client.get(0)".to_owned(),
        _ => format!("a => [a, {i}]"),
    };
    let other = CLIENT.replace("client", "other");
    let before = format!("{CLIENT} {other} client.get(0);");
    let turns = turns_until(1600, of, &before, 40);
    assert!(turns < 300, "{turns} turns");
}

/// Whose own name for an argument a tool shortened has it from who calls it, also where that comes later, and a constant that it is given there; what stands
/// behind a path that the page asks for is one of those that this gives.
#[test]
fn a_part_has_what_the_callers_say() {
    let late = "const own = 'noco'; const later = () => { const f = { value: { base_id: 1 } }; client.rows.count(own, f.value.base_id); };";
    let script = "const org = 'noco';
        window.client = { rows: {
            list: (a, b, c) => fetch(`rows/${a}/${b}/${c}`),
            count: (a, b) => fetch(`count/${a}/${b}`),
            drop: a => fetch(`drop/${a}`, { method: 'DELETE' }) } };
        window.page = {
            opens: (e, folder, params) => { if (window.none) { client.rows.drop(folder.id); page.past(params.id); } },
            shows: (e, t, n) => { if (window.none) client.rows.list(org, t.value.base_id, encodeURIComponent(n == null ? void 0 : n.table.id)); },
            bases: () => fetch('bases/search'),
            history: () => fetch('model/history'),
            past: e => fetch('model/history/' + e),
            notes: () => fetch('knowledge/list', { method: 'POST' }),
            note: e => fetch('knowledge/' + e) };
        setTimeout(() => { const s = document.createElement('script'); s.text = LATE; document.documentElement.append(s); }, 3000);"
        .replace("LATE", &format!("{late:?}"));
    let expected = [
        "count/{}/{}: base-id (listed by GET bases/search)",
        "count/{}/{}: noco (a call of count)",
        "drop/{}: folder-id (of the server)",
        "knowledge/{}: knowledge-id (listed by POST knowledge/list)",
        "model/history/{}: history-id (listed by GET model/history)",
        "rows/{}/{}/{}: base-id (listed by GET bases/search)",
        "rows/{}/{}/{}: noco (a call of list)",
        "rows/{}/{}/{}: table-id (of the server)",
    ];
    assert_eq!(holes(&script), expected);
}

/// A module that imports from one which did not come so far, as in a circle of imports, has names without a value, which are no constants. Its functions are
/// called all the same.
#[test]
fn a_name_without_a_value_is_no_constant() {
    let markup = "<!doctype html><script type=module src=/far.js></script>";
    let far = "import { own as other } from '/far.js';
        window.client = { count: a => fetch('/far/count/' + a) };
        window.page = { later: () => client.count(other), sends: () => fetch('/far/sends') };
        await new Promise(() => {});
        export const own = 'noco';";
    let all = asked_behind(markup, far);
    let has_called = all.iter().any(|(_, url)| url.ends_with("/far/sends"));
    assert!(has_called, "{all:?}");
}
