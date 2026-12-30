//! What the requests of a page's functions have of what the person's visit asked for, heard and kept.

use renderer_solver::record::{Run, Why};
use renderer_solver::{Came, Explorer, Seen, Visit, Visited};

const SCRIPT: &str = "window.api = {
        note: visitorId => fetch('https://notes.test/note?visitor-id=' + visitorId),
        mine: id => fetch('/orgs/find?org_id=' + id),
        enter: sessionToken => fetch('https://notes.test/enter?session_token=' + sessionToken),
        again: sessionToken => fetch('https://id.test/again?session_token=' + sessionToken),
        look: device => fetch('https://notes.test/look?device_id=' + device + '&theme=' + window.none?.theme),
        both: plan => fetch('https://notes.test/both?plan_code=' + plan),
    };";

fn all() -> Vec<Seen> {
    let header = |name: &str, value: &str| (name.to_owned(), value.to_owned());
    let asked = |address: &str, body: &str, reply: &str| {
        Seen::Asked(Visited {
            method: "POST".to_owned(),
            address: address.to_owned(),
            headers: vec![header("Content-Type", "application/json")],
            body: Some(body.to_owned()),
            reply: Some(reply.to_owned()),
        })
    };
    vec![
        asked(
            "https://id.test/login",
            r#"{"visitorId":"v-17","planCode":"p1"}"#,
            r#"{"session_token":"s-99x","account":{"orgId":4711}}"#,
        ),
        asked("https://id.test/plan", r#"{"planCode":"p2"}"#, "{}"),
        Seen::Stored {
            is_local: true,
            key: "about".to_owned(),
            value: r#"{"deviceId":"d-42"}"#.to_owned(),
        },
    ]
}

/// The address of each request with the last example that its hole has, and where that is from.
fn examples(tells: impl Fn(&mut Explorer<'_>, u32)) -> Vec<String> {
    let store = renderer_page::store();
    let markup = format!("<!doctype html><script>{SCRIPT}</script>");
    let visit = Visit::of(&[("location.href", "https://a.test/")]);
    let mut explorer = Explorer::new(&store, &markup, &visit);
    for turn in 0..200 {
        tells(&mut explorer, turn);
        explorer.turn(1000);
        for ask in explorer.asks() {
            explorer.came(ask.number, Came::Unsent);
        }
    }
    let mut all = Vec::new();
    for record in &explorer.records {
        let known = |run: &Run| run.text.clone().filter(|_| run.from.is_empty());
        let address: String = record.address.iter().filter_map(known).collect();
        for hole in &record.holes {
            let better = explorer.better.iter().rev();
            let mut better =
                better.filter(|of| of.record == record.number && of.hole.run == hole.run);
            let hole = better.next().map_or(hole, |of| &of.hole);
            let why = match &hole.stands.why {
                Why::Elsewhere(said) => said,
                _ => "made up",
            };
            all.push(format!("{address} {} ({why})", hole.stands.text));
        }
    }
    all.sort();
    all.dedup();
    all
}

/// A value that the visit has everywhere under a name stands for what nobody gave under it, whichever of the two comes first. A token stays with the server
/// that it was sent to or came from, and a name with two values says nothing.
#[test]
fn a_part_has_what_the_visit_has_under_its_name() {
    let expected = [
        "https://a.test/orgs/find?org_id= 4711 (the reply to the visit's POST /login)",
        "https://id.test/again?session_token= s-99x (the reply to the visit's POST /login)",
        "https://notes.test/look?device_id=&theme= d-42 (the visit's localStorage)",
        "https://notes.test/note?visitor-id= v-17 (the visit's POST /login)",
    ];
    for at in [0, 150] {
        let found = examples(|explorer, turn| {
            if turn == at {
                all().iter().for_each(|seen| explorer.sees(seen));
            }
        });
        for of in expected {
            assert!(
                found.iter().any(|one| one == of),
                "{of} at {at}: {found:#?}"
            );
        }
        let is_made = |name: &str| {
            let mut of = found.iter().filter(|of| of.contains(name)).peekable();
            of.peek().is_some() && of.all(|of| of.ends_with("(made up)"))
        };
        assert!(is_made("/enter?"), "{found:#?}");
        assert!(is_made("/both?"), "{found:#?}");
    }
}
