//! What the functions of a page ask for that nothing in it calls.

use renderer_solver::{Came, Explorer, Visit, Waits};

const ADDRESS: &str = "https://a.test/p/";

/// The records of a page whose requests do not leave, each as the function that was called, the method and the address, with an unknown as `{}`,
/// sorted, each once.
fn records(script: &str) -> Vec<String> {
    within(1 << 33, script)
}

fn within(ceiling: usize, script: &str) -> Vec<String> {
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
            explorer.came(ask.number, Came::Unsent);
        }
    }
    assert!(explorer.findings.is_empty(), "{:?}", explorer.findings);
    let mut all: Vec<String> = explorer
        .records
        .iter()
        .map(|record| {
            let text = |runs: &renderer_solver::record::Runs| -> String {
                let known = |run: &renderer_solver::record::Run| run.text.clone();
                let runs = runs.iter();
                let runs = runs.map(|run| known(run).filter(|_| run.from.is_empty()));
                runs.map(|text| text.unwrap_or("{}".to_owned())).collect()
            };
            let called = record.uncalled.as_deref().unwrap_or("nobody");
            let called = called.split(" at ").next().expect("its name");
            let address = text(&record.address).replace(ADDRESS, "");
            format!("{called}: {} {address}", text(&record.method))
        })
        .collect();
    all.sort();
    all.dedup();
    all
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

/// What it is given is nobody's, so that nothing it does with that is an attack.
#[test]
fn an_argument_is_no_attacker_s() {
    let script = "function show(markup) { document.body.innerHTML = markup; fetch('shown'); }";
    assert_eq!(records(script), ["show: GET shown"]);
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
