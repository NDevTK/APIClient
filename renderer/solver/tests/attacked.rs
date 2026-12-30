//! Requests that an attacker has a page make and it does not make by itself, and what a run says of each. None is a finding.

use renderer_page::Visit;
use renderer_solver::{Came, Explorer, Step};

const VISIT: &[(&str, &str)] = &[
    ("location.href", "https://a.test/"),
    ("location.hash", ""),
    ("location.search", ""),
    ("window.name", ""),
];

/// Each: the method and the address, the body, and the steps, of which the first opens the page.
type Of = (String, String, Vec<Step>);

fn attacked(script: &str) -> Vec<Of> {
    ran(script).0
}

fn by_default(explorer: &Explorer<'_>) -> Vec<u32> {
    let own = explorer.unled.iter().filter(|(_, by_person)| !by_person);
    own.map(|(number, _)| *number).collect()
}

/// Those, and how many records the page makes the requests of by itself.
fn ran(script: &str) -> (Vec<Of>, usize) {
    let store = renderer_page::asked_store();
    let markup = format!("<!doctype html><body><script>{script}</script>");
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(VISIT));
    for _ in 0..400 {
        explorer.turn(1000);
        for ask in explorer.asks() {
            explorer.came(ask.number, Came::Unsent);
        }
    }
    assert_eq!(explorer.findings, []);
    let of = explorer.attacked.iter().map(|of| {
        assert!(
            explorer
                .records
                .iter()
                .any(|record| record.number == of.record)
        );
        let body = of.sent.body.clone().unwrap_or_default();
        (
            format!("{} {}", of.sent.method, of.sent.address),
            String::from_utf8(body).expect("a text"),
            of.steps.clone(),
        )
    });
    (of.collect(), by_default(&explorer).len())
}

/// Those of a page whose one listener does this with a message, with the steps behind the first.
fn heard(listener: &str) -> Vec<Of> {
    let mut all = attacked(&format!("onmessage = e => {{ {listener} }};"));
    all.iter_mut().for_each(|(.., steps)| _ = steps.remove(0));
    all
}

fn post(data: &str) -> Vec<Step> {
    vec![Step::Post {
        data: data.to_owned(),
        from: "https://attacker.test".to_owned(),
    }]
}

/// What the attacker leaves out of the message is given a value, so that the request has all that they may choose. The page reads `name` for the body
/// alone and asks nothing of it.
#[test]
fn a_message_has_the_page_change_something() {
    let found = heard(
        "const d = e.data || {}; if (d.kind === 'rename') fetch('/api/users/' + d.id, { method: 'PATCH', credentials: 'include',
            body: JSON.stringify({ name: d.name, role: 'member' }) });",
    );
    let last = found.last().expect("there is one");
    let of = "PATCH https://a.test/api/users/user-id".to_owned();
    let body = r#"{"name":"text","role":"member"}"#.to_owned();
    let data = r#"{"kind":"rename","name":"text","id":"user-id"}"#;
    assert_eq!(*last, (of, body, post(data)));
}

/// Nothing of the request is the attacker's, and their message has the page send it, by whatever method.
#[test]
fn a_message_has_the_page_do_what_it_does_by_itself() {
    for method in ["GET", "POST"] {
        let found = heard(&format!(
            "if (e.data === 'out') fetch('/out', {{ method: '{method}' }});"
        ));
        let of = format!("{method} https://a.test/out");
        assert_eq!(found, [(of, String::new(), post(r#""out""#))]);
    }
}

/// What the method is makes no difference to a part.
#[test]
fn a_part_is_one_of_every_request() {
    let found = heard("if (e.data && e.data.user) fetch('/users/' + e.data.user);");
    let last = found.last().expect("there is one");
    assert!(last.0.starts_with("GET https://a.test/users/"), "{last:?}");
}

/// A listener for another site's messages, a state that no attacker brings about, and a listener that a page has for who signed in alone, are none.
#[test]
fn what_an_attacker_does_not_reach_has_no_run() {
    for listener in [
        "if (e.origin === 'https://b.test') fetch('/out/' + e.data, { method: 'POST' });",
        "if (window.admin) fetch('/out/' + e.data, { method: 'POST' });",
    ] {
        assert_eq!(heard(listener), [], "{listener}");
    }
    let script = "fetch('/me').then(r => r.json()).then(me => {
        if (me.admin) onmessage = e => fetch('/users/' + e.data, { method: 'DELETE' }); });";
    assert_eq!(attacked(script), []);
}

/// What the page asks for by itself is its own, whoever has it do so before, and a listener needs no word of theirs to be one.
#[test]
fn what_the_page_does_by_itself_is_its_own() {
    let does = "const out = () => fetch('/out', { method: 'POST' });";
    let hears = "onmessage = () => out();";
    let out = ("POST https://a.test/out".to_owned(), String::new());
    let (found, by_default) = ran(&format!("{does}{hears}"));
    let found: Vec<_> = (found.iter())
        .map(|(of, body, steps)| (of.clone(), body.clone(), steps.len()))
        .collect();
    assert_eq!((&found[..], by_default), (&[(out.0, out.1, 2)][..], 0));
    let later = "setTimeout(out, 300);";
    assert_eq!(ran(&format!("{does}{hears}{later}")), (vec![], 1));
    // The person has a page do it that they alone use.
    let clicks =
        "document.body.innerHTML = '<button>'; document.querySelector('button').onclick = out;";
    assert_eq!(ran(&format!("{does}{clicks}")), (vec![], 0));
    // Nor is it the attacker's where they do something of no weight before that, and it is where theirs is enough.
    let hears = "onmessage = () => print('heard');";
    assert_eq!(ran(&format!("{does}{clicks}{hears}")), (vec![], 0));
    let linked = "if (location.search.includes('out=1')) out();";
    let (found, _) = ran(&format!("{does}{clicks}{linked}"));
    assert_eq!(found.len(), 1, "{found:?}");
}

/// The page likes what its address names. What it tells of each visit, with its address in it, is no attacker's.
#[test]
fn an_address_has_the_page_change_something() {
    let script = "const id = new URLSearchParams(location.search).get('id');
        if (id) fetch('/like/' + id, { method: 'POST' });
        fetch('/seen', { method: 'POST', body: location.search });";
    let (found, by_default) = ran(script);
    assert_eq!(by_default, 1);
    let of: Vec<_> = (found.iter())
        .map(|(of, body, steps)| (&of[..], &body[..], &steps[..]))
        .collect();
    let opens = [Step::Open {
        address: "https://a.test/?id=a".to_owned(),
        name: None,
        referrer: None,
        is_opener: false,
    }];
    assert_eq!(of, [("POST https://a.test/like/a", "", &opens[..])]);
}

/// What a request says is a word of the page's code where a branch chose it, alone or within a longer text of the code, and not where a clock, chance
/// or a count made it.
#[test]
fn a_word_that_a_branch_chose_is_told_apart() {
    let store = renderer_page::asked_store();
    let script = "const does = new URLSearchParams(location.search).get('action') === 'del' ? 'delete' : 'load';
        fetch(`/item?action=${does}&t=${Date.now()}&id=${Math.random().toString(36).slice(2)}`);
        fetch('/item?kind=whole');";
    let markup = format!("<!doctype html><body><script>{script}</script>");
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(VISIT));
    for _ in 0..400 {
        explorer.turn(1000);
        for ask in explorer.asks() {
            explorer.came(ask.number, Came::Unsent);
        }
    }
    let of = |numbers: Vec<u32>| -> Vec<Vec<String>> {
        let its = explorer.records.iter();
        let its = its.filter(|record| numbers.contains(&record.number));
        let mut all: Vec<_> = its.map(|record| record.written.clone()).collect();
        all.sort();
        all
    };
    assert_eq!(of(by_default(&explorer)), [["load"], ["whole"]]);
    let theirs = explorer.attacked.iter().map(|run| run.record);
    assert_eq!(of(theirs.collect()), [["delete"]]);
}

/// The page works in tasks of its own and asks for forty things there, and each address says how many messages its listener had by then: as many
/// are the steps to it that post one. Another may be posted each time that the page did twice the work.
fn counts(work: u32, script: &str) {
    let store = renderer_page::asked_store();
    let names: Vec<String> = (0..40).map(|n| format!("n{n}")).collect();
    let own = format!(
        "const all = {names:?}; let heard = 0, is = false;
            var works = () => {{ for (let i = 0; i < {work}; i++); }}, asks = n => {{ const of = all[n];
                fetch('/theirs/' + of + (location.hash === '#' + of ? '/more' : '') + '?heard=' + heard); }};"
    );
    let markup = format!("<!doctype html><body><script>{own}{script}</script>");
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(VISIT));
    for _ in 0..2000 {
        explorer.turn(20_000);
        for ask in explorer.asks() {
            explorer.came(ask.number, Came::Unsent);
        }
    }
    assert!(explorer.attacked.len() >= 40);
    for run in &explorer.attacked {
        let is_post = |step: &&Step| matches!(step, Step::Post { .. });
        let posts = run.steps.iter().filter(is_post).count();
        let is_so = run.sent.address.ends_with(&format!("?heard={posts}"));
        assert!(is_so, "{run:?}");
    }
}

#[test]
fn a_message_that_waits_is_no_step() {
    counts(
        2000,
        "onmessage = e => { heard++; if (e.data !== 'go' || is) return; is = true;
            for (let n = 0; n < 40; n++) setTimeout(() => { works(); asks(n); }); };",
    );
}

#[test]
fn a_message_is_no_step_before_a_frame_heard_its_own() {
    counts(
        2000,
        "const frame = document.createElement('iframe');
            frame.srcdoc = `<script>onmessage = e => { parent.works(); parent.asks(e.data); }<\\/script>`;
            document.body.append(frame);
            onmessage = e => { heard++; if (e.data !== 'go' || is) return; is = true;
                for (let n = 0; n < 40; n++) frame.contentWindow.postMessage(n, '*'); };",
    );
}

#[test]
fn a_message_that_comes_too_late_is_no_step() {
    counts(
        4000,
        "onmessage = e => { heard++; }; for (let n = 0; n < 40; n++) setTimeout(works);
            setTimeout(() => { onmessage = null; for (let n = 0; n < 40; n++) setTimeout(asks, 0, n); });",
    );
}

#[test]
fn a_message_of_which_nothing_is_read_is_a_step() {
    counts(
        2000,
        "onmessage = () => { heard++; if (is) return; is = true;
            for (let n = 0; n < 40; n++) setTimeout(() => { works(); asks(n); }); };",
    );
}
