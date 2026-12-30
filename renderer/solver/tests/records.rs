//! What is said of the requests that a page's paths make.

use renderer_base::Text;
use renderer_solver::record::{
    At, Body, Kept, Question, Record, Run, Source, Tag, What, Wired, json,
};
use renderer_solver::{Answer, Came, Explorer, Reply, Visit, Waits};
use std::fmt::{Display, Write};

const ADDRESS: &str = "https://a.test/p/";
const VISIT: &[(&str, &str)] = &[
    ("location.href", ADDRESS),
    ("location.hash", "#a%20b"),
    ("location.search", "?q=1"),
    ("window.name", "n"),
];

trait Named {
    fn name(&self) -> &str;
}

impl Named for Source {
    fn name(&self) -> &str {
        &self.name
    }
}

impl Named for (String, Option<Text>) {
    fn name(&self) -> &str {
        &self.0
    }
}

/// The page's own units as they are, and between braces those of a source: which, from where to where, and `%` where they were
/// decoded, `!` where something was made of them.
fn spelled<S: Named, T: Display>(sources: &[S], runs: &[Run<T>]) -> String {
    let mut out = String::new();
    for run in runs {
        let text = run.text.as_ref().map_or("?".to_owned(), T::to_string);
        if run.from.is_empty() {
            out += &text;
            continue;
        }
        let from = run.from.iter().map(|of| {
            let kept = match of.kept {
                Kept::Same => "",
                Kept::Decoded => "%",
                Kept::Made => "!",
            };
            let name = sources[of.source as usize].name();
            let place = of.path.clone().unwrap_or(format!("{}..{}", of.from, of.to));
            format!("{name} {place}{kept}")
        });
        write!(out, "{{{text}: {}}}", from.collect::<Vec<_>>().join(", ")).unwrap();
    }
    out
}

/// A record with the questions that led there.
#[derive(Debug)]
struct Said {
    record: Record,
    needs: Vec<Question>,
}

impl std::ops::Deref for Said {
    type Target = Record;

    fn deref(&self) -> &Record {
        &self.record
    }
}

impl Said {
    fn of(record: Record, all: &[Question]) -> Said {
        let find = |number: Option<u32>| all.get(number? as usize);
        let needs = std::iter::successors(find(record.needs), |of| find(of.before));
        let mut needs: Vec<_> = needs.cloned().collect();
        needs.reverse();
        Said { record, needs }
    }
}

fn need(need: &Question) -> String {
    let what = match &need.what {
        What::Equals(text) => format!("is {:?}", text.to_string()),
        What::Has { text, at } => match at {
            At::Somewhere => format!("has {:?}", text.to_string()),
            At::Start => format!("starts with {:?}", text.to_string()),
            At::End => format!("ends with {:?}", text.to_string()),
        },
        What::Length { least, most } => format!("has {least} to {most} units"),
        What::Number { least, most, .. } => format!("is {least} to {most}"),
        What::Matches { pattern, flags } => format!("matches /{pattern}/{flags}"),
        What::Json => "is JSON".to_owned(),
        What::Other(words) => words.clone(),
    };
    let (yes, given) = (
        if need.yes { "" } else { "not: " },
        if need.given { ", given" } else { "" },
    );
    format!("{yes}{} {what}{given}", spelled(&need.sources, &need.of))
}

/// The records of a page whose server answers what a visit asks with the text, and those that are other examples of one.
fn records(script: &str, reply: &str) -> (Vec<Said>, Vec<Said>) {
    records_of(script, reply, VISIT)
}

fn records_of(script: &str, reply: &str, visit: &[(&str, &str)]) -> (Vec<Said>, Vec<Said>) {
    let store = renderer_page::asked_store();
    let markup = format!("<!doctype html><script>{script}</script>");
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(visit));
    explorer.calls_uncalled = false;
    for _ in 0..20_000 {
        let waits = explorer.turn(1000);
        let asks = explorer.asks();
        if asks.is_empty() && matches!(waits, Waits::Nothing | Waits::Again(4..)) {
            break;
        }
        for ask in asks {
            let is_visit = ask.marks == Default::default();
            let answer = Answer::Reply(Reply {
                status: 200,
                body: reply.as_bytes().into(),
                ..Reply::default()
            });
            let came = match is_visit {
                true => Came::Answer { answer, took: 1.0 },
                false => Came::Unsent,
            };
            explorer.came(ask.number, came);
        }
    }
    let (records, questions) = (explorer.records, explorer.questions);
    let said = |record| Said::of(record, &questions);
    let all = records.into_iter().map(said);
    all.partition(|of| of.example_of.is_none())
}

/// Method, address, headers and body of each.
fn requests(script: &str) -> Vec<String> {
    let (records, _) = records(script, "{}");
    let all = records.iter().map(|record| {
        let address = spelled(&record.sources, &record.address).replace(ADDRESS, "");
        let mut out = format!("{} {address}", spelled(&record.sources, &record.method));
        for (name, value) in &record.headers {
            write!(out, " {name}: {}", spelled(&record.sources, value)).unwrap();
        }
        match &record.body {
            None => {}
            Some(Body::Text { kind, runs }) => {
                write!(out, " = {kind} {}", spelled(&record.sources, runs)).unwrap();
            }
            Some(Body::Json { kind, nodes }) => {
                let mut run = |run: &Run| Some(spelled(&record.sources, std::slice::from_ref(run)));
                let text = json(nodes, &mut run).unwrap();
                write!(out, " = {kind} {text}").unwrap();
            }
            Some(Body::Wire { kind, fields, .. }) => {
                write!(out, " = {kind}").unwrap();
                for field in &fields[1..] {
                    let name = field.name.as_deref().unwrap_or("-");
                    let value = match &field.value {
                        Wired::Leaf { runs, .. } | Wired::Bytes(runs) => {
                            spelled(&record.sources, runs)
                        }
                        Wired::Message(count) => format!("{count} fields"),
                        Wired::Frames(count) => format!("{count} frames"),
                    };
                    let Tag::Field { number, .. } = field.tag else {
                        unreachable!("one message")
                    };
                    write!(out, " {}:{number} {name} {value}", field.depth).unwrap();
                }
            }
            Some(body) => write!(out, " = {body:?}").unwrap(),
        }
        out
    });
    all.collect()
}

/// What a frame has by its address or its `srcdoc` is no server's, so it is no request of the app.
#[test]
fn a_frame_that_no_server_is_asked_for_has_no_record() {
    let script = "for (const [name, value] of [['srcdoc', '<p>'], ['src', 'data:text/html,a'], ['src', 'https://b.test/f']]) {
        const f = document.createElement('iframe'); f.sandbox = 'allow-scripts'; f.setAttribute(name, value); document.documentElement.append(f) }";
    let (records, _) = records(script, "");
    let addresses = records
        .iter()
        .map(|record| spelled(&record.sources, &record.address));
    assert_eq!(addresses.collect::<Vec<_>>(), ["https://b.test/f"]);
}

/// What encoders do with the values of an object, and the texts and numbers of it in the bytes. protobuf-es puts texts together of `TextEncoder`,
/// google-protobuf numbers of an array, and protobuf.js writes the code of each unit.
#[test]
fn a_message_says_whose_its_fields_are() {
    const ENCODERS: [&str; 3] = [
        "m => { const chunks = [], text = (n, t) => { const c = new TextEncoder().encode(t); chunks.push(new Uint8Array([n << 3 | 2, c.length]), c) };
            text(1, m.a); chunks.push(new Uint8Array([16, m.b.length])); text(3, m.c.d);
            const out = new Uint8Array(chunks.reduce((all, c) => all + c.length, 0)); let at = 0;
            for (const c of chunks) { out.set(c, at); at += c.length } return out }",
        "m => { const out = [], text = (n, t) => { const c = new TextEncoder().encode(t); out.push(n << 3 | 2, c.length, ...c) };
            text(1, m.a); out.push(16, m.b.length); text(3, m.c.d); return new Uint8Array(out) }",
        "m => { const out = new Uint8Array(64); let at = 0;
            const text = (n, t) => { out[at++] = n << 3 | 2; out[at++] = t.length; for (let i = 0; i < t.length; i++) out[at++] = t.charCodeAt(i) };
            text(1, m.a); out[at++] = 16; out[at++] = m.b.length; text(3, m.c.d); return out.subarray(0, at) }",
    ];
    for encoder in ENCODERS {
        let script = format!(
            "const all = {{ a: location.hash.slice(1, 2), b: [1, 2], c: {{ d: name }} }};
            fetch('u', {{ method: 'POST', headers: {{ 'content-type': 'application/x-protobuf' }}, body: ({encoder})(all) }})"
        );
        let all = requests(&script);
        let is = "POST u content-type: application/x-protobuf = application/x-protobuf 1:1 - {a: location.hash 1..2} 1:2 - 2 1:3 - {n: window.name 0..1}";
        assert!(all.iter().any(|of| of == is), "{all:#?}");
    }
}

#[test]
fn a_request_says_where_its_units_came_from() {
    for (script, expected) in [
        ("fetch('me')", "GET me"),
        ("fetch('u/' + name)", "GET u/{n: window.name 0..1}"),
        (
            "fetch('u?' + location.search.slice(1))",
            "GET u?{q=1: location.search 1..4}",
        ),
        (
            "fetch('u', { method: 'PUT', headers: { 'X-A': decodeURIComponent(location.hash) } })",
            "PUT u X-A: {#a b: location.hash 0..6%}",
        ),
        (
            "fetch('u', { method: 'POST', body: JSON.stringify({ a: name, b: 1 }) })",
            "POST u Content-Type: text/plain;charset=UTF-8 = text/plain;charset=UTF-8 {\"a\":\"{n: window.name 0..1}\",\"b\":1}",
        ),
        (
            "fetch('u/' + (parseInt(location.search.slice(3)) + 1))",
            "GET u/{2: location.search 3..4!}",
        ),
        (
            "fetch('u/' + decodeURIComponent(location.hash.slice(1)).slice(2))",
            "GET u/{b: location.hash 5..6}",
        ),
    ] {
        assert_eq!(requests(script)[..], [expected], "{script}");
    }
}

#[test]
fn a_request_behind_a_condition_says_what_it_needs() {
    let script =
        "if (name === 'admin') { if (location.hash.slice(1) === 'x') fetch('admin/' + name); }";
    let (records, _) = records(script, "");
    let [record] = &records[..] else {
        panic!("one request: {records:?}")
    };
    let needs: Vec<_> = record.needs.iter().map(need).collect();
    let expected = [
        "{admin: window.name 0..5} is \"admin\"",
        "{x: location.hash 1..2} is \"x\"",
    ];
    assert_eq!(
        (&needs[..], record.unexplained),
        (&expected.map(str::to_owned)[..], 0)
    );
    assert_eq!(
        spelled(&record.sources, &record.address),
        "https://a.test/p/admin/{admin: window.name 0..5}"
    );
}

/// What a group holds of a match that the path was given and nobody found: the rest of the address is the page's all the same.
#[test]
fn a_part_that_no_text_is_known_of_says_so() {
    let script = r"var m = /^(a+)b\1c$/.exec(name); if (m) fetch('u/' + m[1]);";
    let (records, _) = records(script, "");
    let [record] = &records[..] else {
        panic!("one request: {records:?}")
    };
    let address = spelled(&record.sources, &record.address);
    assert_eq!(address, "https://a.test/p/u/{?: window.name 0..1!}");
}

/// One request, whose key the page compares with two texts.
#[test]
fn another_value_that_the_page_asks_for_is_another_example() {
    let script = "var tab = location.hash.slice(1), at = 0;
        if (tab === 'home') at = 1; else if (tab === 'edit') at = 2; fetch('tab/' + tab + '/x');";
    let (records, examples) = records(script, "");
    let [record] = &records[..] else {
        panic!("one request: {records:?}")
    };
    let held = |of: &Said| {
        let texts = of.sources[0].texts.as_ref();
        let held = &texts.expect("a text whose units it names").1;
        (of.example_of, held.to_string())
    };
    let mut all: Vec<_> = examples.iter().chain([record]).map(held).collect();
    all.sort_unstable();
    let other = |text: &str| (Some(record.number), text.to_owned());
    assert_eq!(
        all,
        [(None, "#a%20b".to_owned()), other("#edit"), other("#home")]
    );
}

#[test]
fn what_no_text_leads_to_is_given() {
    let script = "if (Math.sqrt(name.length * 7) === 7.5) fetch('odd'); fetch('all');";
    let (records, _) = records(script, "");
    let odd = records.iter().find(|of| {
        of.address
            .iter()
            .any(|run| run.text.as_deref() == Some("https://a.test/p/odd"))
    });
    let odd = odd.expect("the path that nothing leads to asks too");
    let given = odd.needs.iter().filter(|need| need.given).count() as u32;
    assert_eq!(given + odd.unexplained, 1, "{odd:?}");
}

/// A value inside of JSON names its place there, as itself and as what a number was made to.
#[test]
fn a_value_of_json_says_which() {
    let visit = visit(r#"{"user": {"id": 7, "tag": "x\/y"}}"#);
    let script = "var me = JSON.parse(name).user; fetch('u/' + me.id + '/' + me.tag);";
    let (records, _) = records_of(script, "", &visit);
    let visit = records
        .iter()
        .find(|of| of.needs.iter().all(|need| !need.given));
    let visit = visit.expect("what the visit asks for");
    assert_eq!(
        spelled(&visit.sources, &visit.address),
        "https://a.test/p/u/{7: window.name /user/id!}/{x/y: window.name /user/tag%}"
    );
}

fn visit(name: &str) -> [(&str, &str); 2] {
    [("location.href", ADDRESS), ("window.name", name)]
}

/// What a page asks for that finds this in `window.name`, each request with what it needs of the values there.
fn of_json(script: &str, name: &str) -> Vec<String> {
    let (records, _) = records_of(script, "", &visit(name));
    let all = records.iter().map(|record| {
        let address = spelled(&record.sources, &record.address).replace(ADDRESS, "");
        let of_value = |need: &&Question| {
            need.of
                .iter()
                .all(|run| run.from.iter().all(|of| of.path.is_some()))
        };
        let needs = record.needs.iter().filter(of_value);
        let needs: Vec<_> = needs.map(need).collect();
        assert_eq!(record.unexplained, 0, "{address}");
        format!("{address} where {}", needs.join(" and "))
    });
    let mut all: Vec<_> = all.collect();
    all.sort();
    all
}

/// A member that the text at hand lacks is asked about like any other, and shown by what was asked of it alone.
#[test]
fn a_member_that_is_not_there_is_sought() {
    let is = "window.name /admin";
    let script = "var me = JSON.parse(name); if (me.admin) fetch('admin'); else fetch('user');";
    assert_eq!(
        of_json(script, "{}"),
        [
            format!("admin where {{?: {is}!}} counts as true"),
            format!("user where not: {{?: {is}!}} counts as true"),
        ]
    );
    let script = "var me = JSON.parse(name); if (me.admin === 'yes') fetch('a/' + me.admin);";
    assert_eq!(
        of_json(script, "{}"),
        [format!("a/{{yes: {is}}} where {{yes: {is}}} is \"yes\"")]
    );
    let script = "var me = JSON.parse(name); if (typeof me.admin === 'object' && me.admin.level > 3) fetch('a');";
    let all = of_json(script, "{}");
    assert!(
        all.iter()
            .any(|of| of.contains("window.name /admin/level!} is more than 3")),
        "{all:?}"
    );
}

/// The words that a page spells for a value that is none are no example of one.
#[test]
fn a_member_that_is_none_is_no_text() {
    for id in ["me.id", "String(me.id)", "`${me.id}`"] {
        let script = format!("var me = JSON.parse(name); fetch('item/' + {id} + '/serve');");
        let all = of_json(&script, "{}");
        let is_told = |of: &String| of.starts_with("item/{?: window.name /id");
        assert!(all.iter().all(is_told), "{all:?}");
    }
}

/// A date of a text from outside stays one of that text, in what is asked of it and in what is written of it.
#[test]
fn a_date_of_json_is_followed() {
    let script = "var at = new Date(JSON.parse(name).at); if (at.getUTCFullYear() > 2030) fetch('late');
        at.setUTCDate(at.getUTCDate() + 1); fetch('day/' + at.toISOString() + '/' + (at < new Date(2040, 1)));";
    let visit = visit(r#"{"at": "2026-01-02T03:04:05Z"}"#);
    let (records, _) = records_of(script, "", &visit);
    let all = records.iter().map(|of| spelled(&of.sources, &of.address));
    let all: Vec<_> = all.map(|of| of.replace(ADDRESS, "")).collect();
    let expected = "day/{2026-01-03T03:04:05.000Z: window.name /at!}/";
    assert!(all.iter().any(|of| of.starts_with(expected)), "{all:?}");
    assert!(all.iter().any(|of| of == "late"), "{all:?}");
}

/// What the page's own reads build up is a list of things with members, and no value of it is an example.
#[test]
fn json_is_built_by_what_reads_it() {
    let script = "var list = JSON.parse(name).items; if (list) list.forEach(item => fetch('item/' + item.id));";
    let all = of_json(script, "{}");
    let expected = "item/{?: window.name /items/0/id} where";
    assert!(all.iter().any(|of| of.starts_with(expected)), "{all:?}");
}

/// What the page does with another reply than the visit's: a request of a path that no visit takes, with what the reply has to be.
#[test]
fn another_reply_leads_to_another_request() {
    let script = "fetch('me').then(r => r.json()).then(me => { if (me.role === 'admin') fetch('admin/' + me.id); })";
    let xhr = "var x = new XMLHttpRequest; x.open('GET', 'me'); x.send(); x.onload = () => { var me = JSON.parse(x.responseText); if (me.role === 'admin') fetch('admin/' + me.id); }";
    for script in [script, xhr] {
        let (records, _) = records(script, r#"{"role":"user","id":7}"#);
        let [_, record] = &records[..] else {
            panic!("two requests: {records:?}")
        };
        let needs = record.needs.iter();
        let needs: Vec<_> = needs.map(|of| need(of).replace(ADDRESS, "")).collect();
        let address = spelled(&record.sources, &record.address).replace(ADDRESS, "");
        assert_eq!(address, "admin/{7: reply 1 to GET me /id!}", "{script}");
        let admin = "{admin: reply 1 to GET me /role} is \"admin\"";
        assert_eq!(needs.last().map(|need| &need[..]), Some(admin), "{script}");
    }
}

/// The path that comes to it first has other texts than the visit, and the one behind it those of the visit.
#[test]
fn a_record_has_what_the_visit_held() {
    let script = "const go = () => fetch('/r', { headers: { h: location.hash } });
        if (location.hash === '#z' && location.search === '?z') go();
        else if (name[0] === 'a' && name[1] === 'b' && name[2] === 'c' && name[3] === 'd') go()";
    let (records, _) = records(script, "{}");
    let of = |said: &Said| spelled(&said.sources, &said.headers[0].1);
    let all: Vec<String> = records.iter().map(of).collect();
    let [first, last] = ["{#z: location.hash 0..2}", "{#a%20b: location.hash 0..6}"];
    assert_eq!(all, [first, last]);
}

/// The page asks who opened it, and a path goes on with the attacker's site, which is no value of the page's.
#[test]
fn the_attacker_s_site_is_no_example() {
    let script = "const from = document.referrer; if (from) fetch('seen', { method: 'POST', headers: { h: 'by ' + from },
        body: JSON.stringify({ referrer: new URL(from).href.slice(0) }) });";
    let visit = [("location.href", ADDRESS), ("document.referrer", "")];
    let (records, _) = records_of(script, "{}", &visit);
    assert!(!records.is_empty());
    for of in &records {
        let has_it = |run: &Run| {
            run.text
                .as_ref()
                .is_some_and(|text| text.contains("attacker"))
        };
        assert!(!of.record.runs().into_iter().any(has_it), "{of:?}");
        assert!(!of.holes.is_empty(), "{of:?}");
    }
}

/// A script that shows the site's pages itself asks for them in a form of its own, and an API may have the address of a page.
#[test]
fn what_a_link_leads_to_is_a_page() {
    let script = "document.documentElement.innerHTML = '<a href=/about?a#b>About</a><a href=users>Users</a>';
        const asks = (to, accept, method = 'GET') => fetch(to, { method, headers: accept ? { accept } : {} });
        asks('/about?_rsc=1', 'text/x-component'); asks('/other', 'text/x-component'); asks('/p/users', 'application/json');
        asks('/p/users?a=1'); asks('/about', 'text/html', 'DELETE');";
    let (records, _) = records(script, "{}");
    let pages: Vec<String> = records
        .iter()
        .filter(|of| of.is_page)
        .map(|of| spelled(&of.sources, &of.address))
        .collect();
    assert_eq!(records.len(), 5, "{records:?}");
    assert_eq!(pages, ["https://a.test/about?_rsc=1"]);
}

/// What the page's window goes to is a page. What a form asks for is a request, as what a script fetches, though it be at the same address.
#[test]
fn where_the_page_goes_is_told_from_what_it_asks_for() {
    let form = "const f = document.createElement('form'); f.action = 'to'; document.documentElement.append(f); f.submit()";
    for (script, pages) in [
        (
            "const a = document.createElement('a'); a.href = 'to?'; a.click()",
            &[true][..],
        ),
        ("location.href = 'to?'", &[true]),
        (form, &[false]),
        ("fetch('to?'); location.href = 'to?'", &[false, true]),
    ] {
        let (records, _) = records(script, "");
        let of = |of: &Said| {
            assert_eq!(
                spelled(&of.sources, &of.address).replace(ADDRESS, ""),
                "to?"
            );
            of.is_page
        };
        assert_eq!(
            records.iter().map(of).collect::<Vec<_>>(),
            pages,
            "{script}"
        );
    }
}

/// Each script asks twice through `go`. What it puts together on the path tells no two requests apart, and a constant of its code does.
#[test]
fn a_time_makes_no_other_request() {
    let is_one = [
        "go(n => fetch('gen?t=' + (Date.now() + n)))",
        "go(n => fetch('gen?action=load&r=' + Math.random().toString(36) + n))",
        "go(n => fetch('gen?' + new URLSearchParams({ at: new Date(1e12 + n).toISOString(), action: 'load' })))",
        "go(n => fetch('gen', { method: 'POST', body: JSON.stringify({ action: 'load', id: btoa('x' + n), seq: n }) }))",
        "const d = document.createElement('div'); d.innerHTML = '<a data-id=x1></a><a data-id=x2></a>'; go(n => fetch('gen?id=' + d.children[n].dataset.id))",
        "go(n => fetch('gen?of=' + (n ? name + name.toUpperCase() : name)))",
        "go(n => fetch('gen?of=' + (n ? 'pre.' : '') + name + '.' + Date.now()))",
        "go(n => fetch('gen' + name + '&r=' + Math.random().toString(36) + n))",
        "const late = () => 'qz'; go(n => { fetch('gen?v=' + String.fromCharCode(113, 122)); late() })",
        "go(n => fetch('gen', { method: 'POST', headers: { 'content-type': 'application/x-www-form-urlencoded' }, body: JSON.stringify([1, 'a' + n, null]) }))",
        "go(n => fetch('gen', { method: 'POST', body: JSON.stringify({ all: Array(n + 1).fill({ at: n }) }) }))",
        "go(n => fetch('gen', { method: 'POST', headers: { 'x-trace': 'id-' + n }, body: new URLSearchParams({ v: JSON.stringify({ at: 't' + n }) }) }))",
    ];
    let are_two = [
        "go(n => fetch('gen?action=' + ['load', 'delete'][n] + '&t=' + Date.now()))",
        "go(n => fetch(['gen?action=load&t=', 'gen?action=delete&t='][n] + Date.now()))",
        "go(n => fetch('gen?dryRun=' + (n > 0)))",
        "go(n => fetch('gen' + name + ['&r=', '&s='][n] + Date.now()))",
        "go(n => fetch('gen?' + 'ab'[n] + '=' + Date.now()))",
        "go(n => fetch('gen', { method: 'POST', body: JSON.stringify({ v: JSON.stringify({ do: ['load', 'delete'][n] }) }) }))",
        "go(n => fetch('gen', { method: 'POST', body: JSON.stringify({ query: 'query A' + n }) }))",
        "const d = document.createElement('div'); d.innerHTML = '<input value=x1><input value=x2>'; go(n => fetch('gen?do=' + d.children[n].value))",
    ];
    let ask = |script: &str| {
        let script = format!("const go = ask => {{ ask(0); ask(1) }}; {script}");
        records(&script, "").0.len()
    };
    for (scripts, count) in [(&is_one[..], 1), (&are_two[..], 2)] {
        for script in scripts {
            assert_eq!(ask(script), count, "{script}");
        }
    }
}

#[test]
fn a_request_is_one_whichever_message_it_is_for() {
    let script =
        "let n = 0; onmessage = e => { if (e.data.id) fetch('users/' + e.data.id + '?t=' + n++) }";
    let (records, _) = records(script, "");
    let has_id = |of: &&Said| of.address.iter().any(|run| !run.from.is_empty());
    let mut alike: Vec<u64> = records.iter().filter(has_id).map(|of| of.alike).collect();
    alike.sort_unstable();
    alike.dedup();
    assert_eq!(alike.len(), 1, "{records:?}");
}
