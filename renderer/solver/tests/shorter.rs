//! What is told of a finding, or of a request that an attacker brings about, is what the page needs for it, and no act beside that.

use renderer_page::Visit;
use renderer_solver::{Came, Explorer, Finding, Step};
use std::collections::BTreeMap;

const VISIT: &[(&str, &str)] = &[
    ("location.href", "https://a.test/"),
    ("location.hash", ""),
    ("location.search", ""),
    ("window.name", ""),
];

/// The messages of each run that has the page ask for something, by the address of that, in the order in which they are told.
fn messages(script: &str) -> BTreeMap<String, Vec<Vec<String>>> {
    let store = renderer_page::asked_store();
    let markup = format!("<!doctype html><body><script>{script}</script>");
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(VISIT));
    for _ in 0..2000 {
        explorer.turn(20_000);
        for ask in explorer.asks() {
            explorer.came(ask.number, Came::Unsent);
        }
    }
    let mut all: BTreeMap<String, Vec<Vec<String>>> = BTreeMap::new();
    for run in &explorer.attacked {
        let posted = run.steps.iter().filter_map(|step| match step {
            Step::Post { data, .. } => Some(data.clone()),
            _ => None,
        });
        let own = all.entry(run.sent.address.clone()).or_default();
        own.push(posted.collect());
    }
    all
}

/// Another message may come while the page works on the first, and a run that has both is told of at times before the one with that alone.
#[test]
fn a_message_that_brings_nothing_about_is_left_out() {
    let all = messages(
        "let is = false; onmessage = e => { if (e.data !== 'go' || is) return; is = true;
            for (let n = 0; n < 40; n++) setTimeout(() => { for (let i = 0; i < 2000; i++);
                fetch('/theirs/' + n + (location.hash === '#' + n ? '/more' : '')); }, n); };",
    );
    assert!(all.len() >= 40);
    assert!(
        all.values().any(|runs| runs[0].len() > 1),
        "none was longer: {all:?}"
    );
    for (address, runs) in &all {
        assert_eq!(
            runs.last().expect("one is told"),
            &["\"go\""],
            "{address}: {runs:?}"
        );
    }
}

#[test]
fn what_it_needs_stays() {
    let all = messages(
        "let is = false; onmessage = e => { if (is) { if (e.data === 'go') fetch('/theirs/'); } else is = e.data === 'ready'; };",
    );
    let runs = &all
        .get("https://a.test/theirs/")
        .unwrap_or_else(|| panic!("{all:?}"));
    assert_eq!(runs.last().expect("one is told"), &["\"ready\"", "\"go\""]);
}

/// The same of a program that runs. A greeting only saves the page some work, so a run with one comes to the sink first.
#[test]
fn a_finding_has_no_message_that_it_does_not_need() {
    let markup = "<!doctype html><body><p id=box></p><script>let is = false;
        onmessage = e => { if (e.data === 'hello') { is = true; return; }
            if (!is) for (let i = 0; i < 300000; i++);
            box.innerHTML = e.data.html; };</script>";
    let store = renderer_page::asked_store();
    let mut explorer = Explorer::new(&store, markup, &Visit::of(VISIT));
    for _ in 0..2000 {
        explorer.turn(20_000);
    }
    // The page is opened first, and then has its messages.
    let messages = |of: &Finding| {
        let steps = of.steps.iter();
        steps
            .filter(|step| matches!(step, Step::Post { .. }))
            .count()
    };
    let counts: Vec<usize> = explorer.findings.iter().map(messages).collect();
    assert_eq!(counts, [2, 1]);
}
