//! Requests that an attacker has a part in, and what a run says of each. None is a finding.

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
    of.collect()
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

/// Nothing of the request is the attacker's, but it is there for their message alone.
#[test]
fn a_message_has_the_page_do_what_it_does_by_itself() {
    let found = heard("if (e.data === 'out') fetch('/out', { method: 'POST' });");
    let of = "POST https://a.test/out".to_owned();
    assert_eq!(found, [(of, String::new(), post(r#""out""#))]);
}

/// A method that asks for no change, a listener for another site's messages, a state that no attacker brings about, and a listener that a page
/// has for who signed in alone, are none.
#[test]
fn what_an_attacker_does_not_reach_has_no_run() {
    for listener in [
        "if (e.data === 'out') fetch('/out');",
        "if (e.origin === 'https://b.test' && e.data === 'out') fetch('/out', { method: 'POST' });",
        "if (window.admin && e.data === 'out') fetch('/out', { method: 'POST' });",
    ] {
        assert_eq!(heard(listener), [], "{listener}");
    }
    let script = "fetch('/me').then(r => r.json()).then(me => {
        if (me.admin) onmessage = e => fetch('/users/' + e.data, { method: 'DELETE' }); });";
    assert_eq!(attacked(script), []);
}

/// The page likes what its address names. What it tells of each visit, with its address in it, is no attacker's.
#[test]
fn an_address_has_the_page_change_something() {
    let script = "const id = new URLSearchParams(location.search).get('id');
        if (id) fetch('/like/' + id, { method: 'POST' });
        fetch('/seen', { method: 'POST', body: location.search });";
    let found = attacked(script);
    let of: Vec<_> = (found.iter())
        .map(|(of, body, steps)| (&of[..], &body[..], &steps[..]))
        .collect();
    let opens = [Step::Open {
        address: "https://a.test/?id=a".to_owned(),
        name: None,
        referrer: None,
    }];
    assert_eq!(of, [("POST https://a.test/like/a", "", &opens[..])]);
}
