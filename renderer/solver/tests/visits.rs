//! The path that a visit takes stays the visit's: it has what the visit had, and each operation on that gives what the visit got.

use renderer_solver::{Answer, Came, Explorer, Reply, Visit, VisitIs, Waits};

const REFERRER: (&str, &str) = ("document.referrer", "");

/// Whether the path of the visit stood with this script, whose requests are answered with the JSON.
fn stands(script: &str, reply: &str, more: &[(&str, &str)]) -> bool {
    let store = renderer_page::asked_store();
    let markup = format!("<!doctype html><script>{script}</script>");
    let mut visit = vec![("location.href", "https://a.test/p"), ("window.name", "")];
    visit.extend(more);
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&visit));
    for _ in 0..500 {
        let waits = explorer.turn(1000);
        for ask in explorer.asks() {
            let answer = Answer::Reply(Reply {
                url: ask.sent.address.clone(),
                status: 200,
                headers: vec![("content-type".to_owned(), "application/json".to_owned())],
                body: reply.as_bytes().into(),
                ..Reply::default()
            });
            explorer.came(ask.number, Came::Answer { answer, took: 5.0 });
        }
        if waits == Waits::Nothing || matches!(explorer.visit_is, VisitIs::Stood(_)) {
            break;
        }
    }
    matches!(explorer.visit_is, VisitIs::Stood(_))
}

/// An empty text is one as any other, and what a method hands on to another function or a RegExp is what it gives.
#[test]
fn what_the_visit_had_goes_through_each_operation() {
    let looks = "const from = () => { const e = document.referrer;
        return 0 === e.search('https?://(.*)google.([^/?]*)') ? 'g' : e.match('bing') ? 'b' : [...e.matchAll('y')].length ? 'y' : null; };
        if (from()) fetch('/from');
        if (document.referrer) fetch('/referred');";
    assert!(stands(looks, "{}", &[REFERRER]));
    let of_reply = "fetch('/a').then(r => r.json()).then(j => {
        for (const { login = '' } of j.all) {
            const small = login.toLocaleLowerCase();
            if (small === 'linus' || login.toLocaleUpperCase() === 'X' || login.localeCompare('a', 'en') === 7) fetch('/q');
            if (login.normalize() > 'x' || login.padEnd(9).trimEnd() !== login || login.split('') .length > 99) fetch('/r');
        } });";
    let reply = r#"{"all":[{"login":"torvalds"},{"login":"Linus"},{"path":"/x"},{"login":""}]}"#;
    assert!(stands(of_reply, reply, &[REFERRER]));
    let conditions = "const all = [() => { const v = new URLSearchParams(location.search).get('x'); return v === null ? undefined : v.includes('a'); },
            () => document.cookie.includes('q')];
        const any = () => { let open = false;
            for (const of of all) { const e = of(); if (!0 === e) return !0; void 0 === e && (open = !0); }
            if (!open) return !1; };
        any(); any();";
    assert!(stands(conditions, "", &[REFERRER]));
    // The host says of what is not there that it is empty, or nothing at all.
    assert!(stands(
        "if (document.referrer.includes('a')) fetch('/r');",
        "",
        &[]
    ));
}
