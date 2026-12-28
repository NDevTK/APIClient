//! The page as a visitor has it who was here before.

use renderer_page::Visit;
use renderer_solver::{Came, Explorer};

const ADDRESS: &str = "https://a.test/p/";

/// The addresses that the page asks for in so many turns, each with the items that were made up for it.
fn asked(script: &str, turns: u32) -> Vec<(String, Vec<String>)> {
    let store = renderer_page::asked_store();
    let markup = format!("<!doctype html><body><script>{script}</script>");
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&[("location.href", ADDRESS)]));
    for _ in 0..turns {
        explorer.turn(1000);
        for ask in explorer.asks() {
            explorer.came(ask.number, Came::Unsent);
        }
    }
    assert!(explorer.findings.is_empty(), "{:?}", explorer.findings);
    let records = explorer.records.iter().map(|record| {
        let runs = record.address.iter();
        let to: String = runs.filter_map(|run| run.text.as_deref()).collect();
        (to.replace(ADDRESS, ""), record.made_up.clone())
    });
    records.collect()
}

/// What a page reads of a token before it takes somebody to be signed in: three parts, base64 as RFC 4648 §5 has it, JSON, and a time to come.
const READS: &str = "const parts = t => JSON.parse(atob(t.split('.')[1].replace(/-/g, '+').replace(/_/g, '/')));
    const signed = t => { try { return parts(t).exp > Date.now() / 1000 } catch { return false } };";

#[test]
fn a_page_whose_settings_hold_a_token_is_signed_in() {
    let script = format!(
        "{READS} const kept = localStorage.getItem('settings'), state = {{ token: null, dark: false, ...JSON.parse(kept ?? '{{}}') }};
        fetch(signed(state.token) ? 'views' : 'sign-in');"
    );
    let expected = [
        ("sign-in".to_owned(), Vec::new()),
        ("views".to_owned(), vec!["localStorage.settings".to_owned()]),
    ];
    assert_eq!(asked(&script, 16), expected);
}

#[test]
fn an_item_that_is_a_token_is_one_of_who_signed_in() {
    let script = format!(
        "{READS} const token = localStorage.token; fetch(token && signed(token) ? 'views' : 'sign-in');"
    );
    let expected = [
        ("sign-in".to_owned(), Vec::new()),
        ("views".to_owned(), vec!["localStorage.token".to_owned()]),
    ];
    assert_eq!(asked(&script, 16), expected);
}

/// Of the visit nothing is made up: a page that finds no item knows that, however often it asks.
#[test]
fn a_visit_has_no_item_that_it_did_not_find() {
    let script = "fetch(localStorage.k === undefined && localStorage.getItem('k') === null && localStorage.k !== 'v' ? 'none' : 'one');";
    let all = asked(script, 50);
    assert_eq!(all[0], ("none".to_owned(), Vec::new()));
    let mut others = all.iter().skip(1);
    assert!(
        others.all(|(to, made)| to == "one" && !made.is_empty()),
        "{all:?}"
    );
}
