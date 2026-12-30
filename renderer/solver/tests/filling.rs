//! What a person fills in and sends, on the paths that the solver has them do it on.

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

use renderer_solver::record::{Body, Record, Run, json};
use renderer_solver::{Answer, Came, Explorer, Finding, Key, Step, Visit};

const ADDRESS: &str = "https://a.test/";

/// What the paths of a page say, whose server answers nothing, after so many turns.
fn explored(markup: &str, turns: u32) -> (Vec<Record>, Vec<Finding>) {
    let store = renderer_page::asked_store();
    let mut explorer = Explorer::new(&store, markup, &Visit::of(&[("location.href", ADDRESS)]));
    explorer.measures_with(Box::new(ahem::Ahem::read()));
    explorer.calls_uncalled = false;
    for _ in 0..turns {
        explorer.turn(1000);
        for ask in explorer.asks() {
            let answer = Answer::Failed;
            explorer.came(ask.number, Came::Answer { answer, took: 5.0 });
        }
    }
    (explorer.records, explorer.findings)
}

/// The body, with the source of each value that has one behind it.
fn body(record: &Record) -> String {
    let mut said = |run: &Run| {
        let text = run.text.clone().unwrap_or("?".to_owned());
        let from = run
            .from
            .iter()
            .map(|of| &*record.sources[of.source as usize].name);
        let from: Vec<&str> = from.collect();
        Some(match from.is_empty() {
            true => text,
            false => format!("{text} <{}>", from.join(", ")),
        })
    };
    match record.body.as_ref().expect("a body") {
        Body::Json { nodes, .. } => json(nodes, &mut said).unwrap(),
        Body::Form { entries, .. } => {
            let mut whole = |runs: &[Run]| runs.iter().map(&mut said).collect::<Option<String>>();
            let entries = entries.iter().map(|of| {
                let (name, value) = (whole(&of.name).unwrap(), whole(&of.value).unwrap());
                format!("{name}={value}")
            });
            entries.collect::<Vec<_>>().join("&")
        }
        body => format!("{body:?}"),
    }
}

fn bodies(markup: &str, turns: u32) -> Vec<String> {
    let (records, _) = explored(markup, turns);
    records
        .iter()
        .filter(|of| of.body.is_some())
        .map(body)
        .collect()
}

const FORM: &str = "<!doctype html><body><form id=f>
    <input name=mail type=email required><input type=password name=password minlength=8>
    <input name=code pattern='[A-Z]{3}-\\d{2}' required><input name=seats type=number min=5 max=50 step=5>
    <label>Your role: <select><option value=''>Choose</option><option>viewer</option><option>editor</option></select></label>
    <input name=day type=date min=2027-03-01><textarea name=note></textarea>
    <input type=checkbox name=terms required><input name=kept value=kept><button>Go</button></form>";

/// Every field has a text that passes the form's own validation, which lets the submission through, and says that a person gave it.
#[test]
fn a_form_is_sent_with_what_a_person_types() {
    let script =
        "f.querySelector('select').name = 'role'; f.onsubmit = event => { event.preventDefault();
        fetch('/join', { method: 'POST', body: new URLSearchParams(new FormData(f)) }) }";
    let all = bodies(&format!("{FORM}<script>{script}</script>"), 100);
    let whole = "mail=name@example.com <typed in mail>&password=Passw0rd!1 <typed in password>\
        &code=AAA-00 <typed in code>&seats=5 <typed in seats>&role=viewer <chosen in role>\
        &day=2027-03-01 <typed in day>&note=text <typed in note>&terms=on&kept=kept";
    assert_eq!(all.first().map(String::as_str), Some(whole), "{all:#?}");
}

/// What the page keeps of a field as it hears of it has the source too, and what it asks of that leads to a text that a person can type.
#[test]
fn a_page_hears_what_is_typed() {
    let markup = "<!doctype html><body><div><input id=who><button disabled>Go</button></div><script>
        const state = {}, [who] = document.getElementsByTagName('input'), [go] = document.getElementsByTagName('button');
        who.addEventListener('input', event => { state.who = event.target.value; go.disabled = !state.who });
        who.addEventListener('change', () => { state.left = true });
        go.onclick = () => fetch('/who', { method: 'POST', body: JSON.stringify({ ...state, admin: state.who === 'root' ? 1 : 0 }) });
        </script>";
    let all = bodies(markup, 200);
    let of = |who: &str, admin: u32| {
        format!(r#"{{"who":"{who} <typed in who>","left":true,"admin":{admin}}}"#)
    };
    assert_eq!(all[0], of("text", 0), "{all:#?}");
    assert!(all.contains(&of("root", 1)), "{all:#?}");
}

/// Enter sends what has no button.
#[test]
fn enter_sends_a_field_without_a_button() {
    let markup = "<!doctype html><body><input placeholder='Find a page' id=q1><script>
        q1.onkeydown = event => { if (event.key === 'Enter') fetch('/find', { method: 'POST', body: JSON.stringify({ q: q1.value }) }) };
        </script>";
    let all = bodies(markup, 100);
    assert_eq!(all, [r#"{"q":"text <typed in Find a page>"}"#]);
}

/// A finding names what the person types, and is no less one that what they type is not the attacker's.
#[test]
fn a_finding_says_what_the_person_types() {
    let markup = "<!doctype html><body><form id=f><input name=q required><button>Go</button></form><p id=out></p><script>
        f.onsubmit = event => { event.preventDefault(); if (f.q.value === 'open') out.innerHTML = decodeURIComponent(location.hash) };
        </script>";
    let (_, findings) = explored(markup, 400);
    // It is stated by its escapes first, and then with its signs as they are.
    let [escaped, finding] = &findings[..] else {
        panic!("one: {findings:#?}")
    };
    assert_eq!(escaped.steps[1..], finding.steps[1..]);
    let typed = Step::Type {
        on: "#f > input:nth-of-type(1)".to_owned(),
        text: "open".to_owned(),
    };
    let [.., first, last] = &finding.steps[..] else {
        panic!("{finding:#?}")
    };
    assert_eq!(first, &typed);
    let on = "#f > button:nth-of-type(1)".to_owned();
    let is_sent = *last == Step::Click { on }
        || matches!(
            last,
            Step::Press {
                key: Key::Enter,
                ..
            }
        );
    assert!(is_sent, "{last:?}");
}

/// A listener that never ends leaves turns for what else a person can do.
#[test]
fn an_act_without_an_end_stops_no_other() {
    let markup =
        "<!doctype html><body><button class=a>For ever</button><button class=b>Go</button><script>
        const [a, b] = document.getElementsByTagName('button');
        a.onclick = () => { for (;;); };
        b.onclick = () => fetch('/done', { method: 'POST', body: '1' });
        </script>";
    let (records, _) = explored(markup, 1500);
    assert_eq!(records.len(), 1);
}
