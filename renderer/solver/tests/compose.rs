//! A request that the page's own code makes again, with what a person set and as of now.

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

use renderer_js::store::Store;
use renderer_solver::record::{Kind, Record, Run, json};
use renderer_solver::{
    Answer, Came, ComposeInput, Composed, Explorer, Present, Renewed, Reply, Visit,
};

const ADDRESS: &str = "https://a.test/";
const THEN: f64 = 1_700_000_000_000.0;
const NOW: Present<'static> = Present {
    time: 1_800_000_000_000.0,
    seed: 7,
    cookies: &["xsrf=new"],
};

fn explored<'s>(store: &'s Store, script: &str) -> Explorer<'s> {
    let markup = format!("<!doctype html><body><script>{script}</script>");
    let visit = Visit {
        cookies: &["xsrf=old"],
        time: Some(THEN),
        ..Visit::of(&[("location.href", ADDRESS), ("location.search", "")])
    };
    let mut explorer = Explorer::new(store, &markup, &visit);
    explorer.measures_with(Box::new(ahem::Ahem::read()));
    explorer.calls_uncalled = script.contains("window.rename");
    turns(&mut explorer, 200);
    explorer
}

/// The server has a key for everybody, and answers nothing that the visit did not ask for.
fn turns(explorer: &mut Explorer<'_>, count: u32) {
    for _ in 0..count {
        explorer.turn(1000);
        for ask in explorer.asks() {
            let is_visits = ask.marks == Default::default();
            let answer = Answer::Reply(Reply {
                status: 200,
                headers: vec![("X-Again".to_owned(), "h1".to_owned())],
                body: br#"{"admin":false,"key":"k1"}"#[..].into(),
                ..Reply::default()
            });
            let came = match is_visits {
                true => Came::Answer { answer, took: 1.0 },
                false => Came::Unsent,
            };
            explorer.came(ask.number, came);
        }
    }
}

fn said(runs: &[Run]) -> String {
    let of = |run: &Run| run.text.clone().unwrap_or("?".to_owned());
    runs.iter().map(of).collect()
}

fn whole(record: &Record) -> String {
    let mut out = said(&record.address).replace(ADDRESS, "/");
    for (name, value) in &record.headers {
        out += &format!(" {name}: {}", said(value));
    }
    if let Some(renderer_solver::record::Body::Json { nodes, .. }) = &record.body {
        let mut one = |run: &Run| Some(said(std::slice::from_ref(run)));
        out += &format!(" {}", json(nodes, &mut one).unwrap());
    }
    out
}

/// The number of the last record for this path that is no other's example.
fn of(explorer: &Explorer<'_>, path: &str) -> u32 {
    let all = explorer.records.iter().rev();
    let mut all = all.filter(|of| of.example_of.is_none());
    let found = all.find(|of| said(&of.address).contains(path));
    found.expect(path).number
}

fn input(source: &str, path: Option<&str>, text: &str) -> ComposeInput {
    ComposeInput {
        source: source.to_owned(),
        path: path.map(|path| (path.to_owned(), Kind::Text)),
        text: text.to_owned(),
    }
}

/// It goes on before all else, asks nobody and is no record.
fn compose(explorer: &mut Explorer<'_>, record: u32, inputs: &[ComposeInput]) -> Composed {
    explorer.compose(1, record, (inputs, &[]), &NOW);
    composed(explorer)
}

fn composed(explorer: &mut Explorer<'_>) -> Composed {
    let sent = explorer.records.len();
    while explorer.composed.is_empty() {
        explorer.turn(1000);
        assert!(explorer.asks().is_empty() && explorer.records.len() == sent);
    }
    let [(1, composed)] = &explorer.composed[..] else {
        panic!("one: {:#?}", explorer.composed)
    };
    let composed = composed.clone();
    explorer.composed.clear();
    composed
}

fn base64(text: &str) -> String {
    const DIGITS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let three = |of: &[u8]| {
        let number = (0..3).fold(0, |all, i| {
            all << 8 | u32::from(of.get(i).copied().unwrap_or(0))
        });
        let digit = move |i: usize| match i <= of.len() {
            true => char::from(DIGITS[(number >> (18 - 6 * i) & 63) as usize]),
            false => '=',
        };
        (0..4).map(digit).collect::<String>()
    };
    text.as_bytes().chunks(3).map(three).collect()
}

/// A body with the time, what is made of all of it, and a token of a cookie: each is as the page has it now, with what the person typed.
#[test]
fn a_request_is_right_for_what_is_set() {
    let script = "const box = document.createElement('input'); box.name = 'amount'; document.body.append(box);
        const go = document.createElement('button'); go.textContent = 'Pay'; document.body.append(go);
        fetch('/key').then(r => r.json()).then(({ key }) => { go.onclick = () => {
            const body = JSON.stringify({ amount: box.value, at: Date.now() - Date.now() % 1000, draw: Math.floor(Math.random() * 1e6) });
            fetch('/pay', { method: 'POST', headers: { sign: btoa(body), key, xsrf: document.cookie.split('=')[1] }, body }) } })";
    let store = renderer_page::asked_store();
    let mut explorer = explored(&store, script);
    // The one of a path on which the person wrote in the box and the page had its cookie.
    let is_it = |of: &&Record| {
        let all = whole(of);
        ["xsrf: old", r#"{"amount":"text","at":1700000"#].map(|own| all.contains(own)) == [true; 2]
    };
    let record = explorer
        .records
        .iter()
        .find(is_it)
        .expect("it is found")
        .number;
    let inputs = [input("typed in amount", None, "42")];
    let Composed::Same { record, changed } = compose(&mut explorer, record, &inputs) else {
        panic!("it comes there")
    };
    let after = whole(&record);
    let body = &after[after.find('{').expect("a body")..];
    assert!(
        body.starts_with(r#"{"amount":"42","at":18000000"#),
        "{after}"
    );
    let headers = format!(" sign: {} key: k1 xsrf: new", base64(body));
    assert!(after.contains(&headers), "{after}, {headers}");
    // The address and the key are as they were.
    let runs = record.runs();
    let same = (0..runs.len() as u32).filter(|run| !changed.contains(run));
    let same: String = same
        .map(|run| runs[run as usize].text.clone().unwrap())
        .collect();
    assert!(
        same.contains("k1") && !same.contains("new") && !same.contains("42"),
        "{same}"
    );
}

/// A member of an argument that nobody called the function with, and one of a reply.
#[test]
fn a_member_is_set() {
    let script = "window.rename = (user, name) => fetch('/users/' + user.id, { method: 'POST', body: JSON.stringify({ name, team: user.team }) });
        fetch('/me').then(r => r.json()).then(me => { if (me.admin) fetch('/all?key=' + me.key) })";
    let store = renderer_page::asked_store();
    let mut explorer = explored(&store, script);
    let record = of(&explorer, "/users/");
    let all = explorer
        .records
        .iter()
        .find(|of| of.number == record)
        .unwrap();
    let source = &all
        .sources
        .iter()
        .find(|of| of.name.starts_with("arguments"))
        .unwrap()
        .name
        .clone();
    let inputs = [
        input(source, Some("/argument 1/id"), "u7"),
        input(source, Some("/argument 2"), "Ann"),
    ];
    let composed = compose(&mut explorer, record, &inputs);
    let Composed::Same { record, .. } = &composed else {
        panic!("{composed:#?}")
    };
    let after = whole(record);
    assert!(
        after.starts_with("/users/u7") && after.contains(r#""name":"Ann""#),
        "{after}"
    );
    let record = of(&explorer, "/all");
    let inputs = [input(
        "reply 1 to GET https://a.test/me",
        Some("/key"),
        "k2",
    )];
    let composed = compose(&mut explorer, record, &inputs);
    let Composed::Same { record, .. } = &composed else {
        panic!("{composed:#?}")
    };
    assert_eq!(whole(record), "/all?key=k2");
}

/// Where what is set leads the page elsewhere it says at which question, and a record that nobody made is not here.
#[test]
fn a_path_that_leaves_says_where() {
    let script = "if (location.search === '?go') fetch('/go' + location.search)";
    let store = renderer_page::asked_store();
    let mut explorer = explored(&store, script);
    let record = of(&explorer, "/go");
    let composed = compose(
        &mut explorer,
        record,
        &[input("location.search", None, "?no")],
    );
    let Composed::Left {
        question: Some(question),
    } = composed
    else {
        panic!("{composed:#?}")
    };
    let question = explorer.questions.iter().find(|of| of.number == question);
    assert!(!question.expect("it was said").yes);
    let composed = compose(&mut explorer, record, &[]);
    assert!(
        matches!(composed, Composed::Same { ref changed, .. } if changed.is_empty()),
        "{composed:#?}"
    );
    assert!(matches!(compose(&mut explorer, 9999, &[]), Composed::Gone));
}

/// One whose page goes on for ever runs until somebody stops it, and the other paths have turns beside it.
#[test]
fn a_path_without_an_end_is_stopped() {
    let script = "const q = location.search; if (q === '?go') fetch('/go' + q); else if (q === '?on') setInterval(() => { for (let i = 0; i < 1000; i++); }, 1)";
    let store = renderer_page::asked_store();
    let mut explorer = explored(&store, script);
    let record = of(&explorer, "/go");
    let inputs = [input("location.search", None, "?on")];
    explorer.compose(1, record, (&inputs, &[]), &NOW);
    turns(&mut explorer, 5000);
    assert!(explorer.composed.is_empty(), "{:?}", explorer.composed);
    explorer.stops_composing(1);
    let [(1, Composed::Left { question: Some(_) })] = explorer.composed[..] else {
        panic!("{:?}", explorer.composed)
    };
    explorer.stops_composing(1);
    assert_eq!(explorer.composed.len(), 1);
}

/// A token that the server takes once is of its reply to another request, which the record names: what it answers to that now stands in its place.
#[test]
fn a_reply_is_renewed() {
    let script = "fetch('/token').then(async r => { const { key } = await r.json();
        fetch('/pay', { method: 'POST', headers: { twice: btoa(key), again: r.headers.get('x-again') || 'none', key } }) })";
    let store = renderer_page::asked_store();
    let mut explorer = explored(&store, script);
    let (token, record) = (of(&explorer, "/token"), of(&explorer, "/pay"));
    let pay = explorer.records.iter().find(|of| of.number == record);
    let to =
        |of: &renderer_solver::record::Source| (of.name.starts_with("reply 1 to"), of.reply_to);
    let sources = &pay.expect("just found").sources;
    assert!(sources.iter().map(to).any(|of| of == (true, Some(token))));
    // What stands in the reply's head is a source of its own, of the same request.
    let is_head = |of: &&renderer_solver::record::Source| {
        of.name.starts_with("header x-again of reply 1 to GET ")
    };
    let head = sources.iter().find(is_head).expect("the page read it");
    assert_eq!(head.reply_to, Some(token));
    let reply = Reply {
        url: format!("{ADDRESS}token"),
        status: 200,
        headers: vec![("X-Again".to_owned(), "h2".to_owned())],
        body: br#"{"key":"k2"}"#[..].into(),
        ..Reply::default()
    };
    let renewed = Renewed {
        record: token,
        reply,
    };
    explorer.compose(1, record, (&[], &[renewed]), &NOW);
    let Composed::Same { record, .. } = composed(&mut explorer) else {
        panic!("it comes there")
    };
    let said = whole(&record);
    assert!(
        said.contains("twice: azI=") && said.contains("again: h2") && said.contains("key: k2"),
        "{said}"
    );
    assert!(!said.contains("k1") && !said.contains("h1"), "{said}");
}
