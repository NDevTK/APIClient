//! A row of the solver panel's Findings and API lists from the record store's: what it is called, what it says of itself
//! under that, and what the text filter reads of it.

use std::collections::BTreeSet;

use apiclient_view::body::NodeValue;
use apiclient_view::endpoint::{
    GroupRow, ObservedRequest, ObservedRow, Operation, Outcome, RequestKind,
};
use apiclient_view::surface::{
    ApiRow, AttackerRoute, Body, BodyContent, EntryRow, Feed, FindingRow, Param, ParkedRow,
    ParkedSearch, PartKind, Performer, Provenance, RecordClass, Row, RowKey,
};

use crate::panel_document::{RowRef, RowTone, RowView, Section};
use crate::plain_words;
use crate::record_detail;
use crate::request_text::RequestText;

/// What the list knows of one row.
#[derive(Debug)]
pub struct Record {
    pub section: Section,
    /// The row, its `sub` empty: that line is `said`, less what its section's heading says of every row.
    pub view: RowView,
    pub said: Vec<String>,
    /// The order the product learned it in, from the fold's first sight of it.
    pub learned: u64,
    /// A finding whose attack holds only where the server sends this page at another path, which follows every one that
    /// states no such claim.
    pub not_asked: bool,
    /// Whether an attacker chooses a part of it.
    pub attacker: bool,
    /// What the text filter reads, in lower case: the row's own words and the engine's.
    pub text: String,
    /// An endpoint's requests, what the page itself sent first, by the store's rows they are; empty for any other row.
    pub members: Vec<RowKey>,
}

/// The acts a JSON `acts` array (solver/act_list.h) states, in a few words; None where there is none.
fn after_acts(json: &str) -> Option<String> {
    let acts: serde_json::Value = serde_json::from_str(json).ok()?;
    let kind = |a: &serde_json::Value| a.get("kind")?.as_str().map(str::to_owned);
    let kinds: Vec<String> = acts.as_array()?.iter().filter_map(kind).collect();
    match kinds.as_slice() {
        [] => None,
        [one] => Some(match one.as_str() {
            "click" => "after a click".to_owned(),
            "message" => "after a message".to_owned(),
            k => format!("after a {k}"),
        }),
        more => Some(format!("after {} steps", more.len())),
    }
}

/// The names a body holds at its top, or None where it has none: a text, an array or bytes.
fn fields_sent(b: &Body) -> Option<String> {
    let BodyContent::Composed(c) = &b.content else {
        return None;
    };
    let top = c.nodes.iter().filter(|n| n.depth == 1);
    let names: Vec<&str> = top
        .filter_map(|n| n.name.as_ref())
        .map(|n| n.text.as_str())
        .collect();
    (!names.is_empty()).then(|| format!("sends {}", names.join(", ")))
}

/// What an attacker can do with `a`: choose parts of it, or make the page send it.
pub fn attacker_part(a: &ApiRow) -> Option<String> {
    if a.part.part == PartKind::Triggered {
        return Some("an attacker can make the page send this".to_owned());
    }
    let r = a.attacker.as_ref()?;
    let mut parts: Vec<String> = r.address.iter().map(|_| "address".to_owned()).collect();
    parts.extend(r.headers.iter().map(|(name, _)| format!("header {name}")));
    if !r.body.is_empty() {
        parts.push("body".to_owned());
    }
    Some(format!("an attacker can choose: {}", parts.join(", ")))
}

/// What the payload of `p` that ran forced on the least rested on, which no attacker's page brings about.
pub fn forced_on(p: &ParkedRow) -> Option<Vec<String>> {
    let forced = p.searches.iter().filter(|s| !s.missing.is_empty());
    let least = forced.min_by_key(|s| s.missing.len())?;
    let needs = least.missing.iter();
    Some(
        needs
            .map(|m| plain_words::missing(m, &p.partition))
            .collect(),
    )
}

/// Whether every search of `p` ended with a payload that ran only forced, and with no path an attacker reaches still open.
pub fn only_forced(p: &ParkedRow) -> bool {
    let ended = |s: &ParkedSearch| !s.missing.is_empty() && s.route != AttackerRoute::Open;
    !p.searches.is_empty() && p.searches.iter().all(ended)
}

/// When the page sends `a`, what an attacker chooses of it, and whether it spends the person's session, each in a few
/// words.
fn when_sent(a: &ApiRow) -> Vec<String> {
    let how = match (a.driven, a.provenance) {
        (true, _) => "in code this visit did not run",
        (_, Provenance::Observed) => "sent on this visit",
        (_, Provenance::Derived) => "sent by the page's code",
        (_, Provenance::Forced) => "behind a check this visit did not pass",
    };
    // What an attacker has the page do says more than whether this visit did it.
    let mut said = vec![attacker_part(a).unwrap_or_else(|| how.to_owned())];
    let acts = a.simplest().and_then(|w| w.acts.as_deref());
    said.extend(acts.and_then(after_acts));
    said.extend(a.body.as_ref().and_then(fields_sent));
    if a.credentials
        .iter()
        .any(|c| c.as_deref() == Some("include"))
    {
        said.push("with cookies".to_owned());
    }
    said
}

fn lower(parts: &[&str]) -> String {
    parts.join("\n").to_lowercase()
}

/// The section a request of `kind` stands in.
fn of_kind(kind: RequestKind) -> Section {
    match kind {
        RequestKind::Call => Section::Requests,
        RequestKind::Page => Section::Pages,
        RequestKind::Undetermined => Section::Undetermined,
        RequestKind::Asset => Section::Assets,
    }
}

/// The names and the values a body holds.
fn body_words(b: &Body) -> Vec<&str> {
    let BodyContent::Composed(c) = &b.content else {
        return Vec::new();
    };
    let mut words: Vec<&str> = Vec::new();
    for n in &c.nodes {
        words.extend(n.name.as_ref().map(|n| n.text.as_str()));
        if let NodeValue::Leaf(leaf) = &n.value {
            words.extend(leaf.spans.iter().filter_map(|s| s.text.as_deref()));
        }
    }
    words
}

/// That the person's page sent what `sent` holds, how often, what came back and what its bodies and cookies were.
fn page_sent(sent: &[&ObservedRow]) -> Vec<String> {
    let mut said = vec!["sent by this page".to_owned()];
    let times: u64 = sent.iter().map(|o| o.exchanges).sum();
    if times > 1 {
        said.push(format!("{times} times"));
    }
    // What came back, each kind once.
    let answer = |r: &ObservedRequest| match &r.outcome {
        Outcome::Answered { status, .. } => format!("answered {status}"),
        Outcome::NetworkError(_) => "not answered".to_owned(),
        Outcome::Declined(_) => "held back".to_owned(),
    };
    let requests = || sent.iter().flat_map(|o| &o.requests);
    said.extend(requests().map(answer).collect::<BTreeSet<String>>());
    let fields = requests().filter_map(|r| fields_sent(r.body.as_ref()?));
    said.extend(fields.collect::<BTreeSet<String>>());
    if requests().any(|r| !r.cookies.is_empty()) {
        said.push("with cookies".to_owned());
    }
    said
}

/// What the person's page sent to an address no record's endpoint takes.
pub fn observed(o: &ObservedRow) -> Record {
    let said = page_sent(&[o]);
    let address = record_detail::observed_address(o);
    let main = match &o.key.operation {
        Some(o) => format!("{address} {}", operation(o)),
        None => address,
    };
    let mut words: Vec<&str> = vec![&main, &o.key.origin, &o.key.method];
    words.extend(said.iter().map(String::as_str));
    for r in &o.requests {
        words.extend([r.address.as_str(), &r.destination]);
        for p in &r.params {
            words.push(&p.name);
            words.extend(p.examples.iter().map(|e| e.text.as_str()));
        }
        words.extend(r.headers.iter().flat_map(|(n, v)| [n.as_str(), v]));
        words.extend(r.body.iter().flat_map(body_words));
    }
    let text = lower(&words);
    Record {
        section: of_kind(o.kind),
        view: RowView {
            key: RowRef::Row(RowKey::Observed(o.key.clone())),
            lead: o.key.method.clone(),
            main,
            sub: String::new(),
            tone: RowTone::Plain,
        },
        said,
        learned: 0,
        not_asked: false,
        attacker: false,
        text,
        members: Vec::new(),
    }
}

pub fn api(a: &ApiRow) -> Record {
    let r = RequestText::new(a);
    let own = r.template.strip_prefix(&a.partition).unwrap_or(&r.template);
    let said = when_sent(a);
    let mut engine: Vec<&str> = vec![&a.address, &a.partition, &a.door, &r.address];
    engine.extend(a.params.iter().map(|p| p.name.as_str()));
    for h in &a.headers {
        engine.push(&h.name);
        engine.extend(h.value.iter().filter_map(|s| s.text.as_deref()));
    }
    engine.extend(a.input_class.iter().flatten().map(|i| i.source.as_str()));
    engine.extend(a.body.iter().flat_map(body_words));
    let credentials = a
        .credentials
        .iter()
        .flatten()
        .map(|c| format!("credentials {c}"));
    let credentials = credentials.collect::<Vec<_>>().join(" ");
    engine.push(&credentials);
    let view = RowView {
        key: RowRef::Row(RowKey::Record(a.partition.clone(), a.identity)),
        lead: r.method.clone(),
        main: if own.is_empty() { "/" } else { own }.to_owned(),
        sub: String::new(),
        tone: if a.class == RecordClass::SecurityApi {
            RowTone::Attacker
        } else {
            RowTone::Plain
        },
    };
    engine.extend([view.lead.as_str(), &view.main]);
    engine.extend(said.iter().map(String::as_str));
    let text = lower(&engine);
    Record {
        section: of_kind(a.kind),
        view,
        said,
        learned: 0,
        not_asked: false,
        attacker: attacker_part(a).is_some(),
        text,
        members: Vec::new(),
    }
}

pub fn entry(e: &EntryRow) -> Record {
    let by = match e.by {
        _ if !e.reached => "only where the page does what it did not do on this visit",
        Performer::Victim => "a person has to do it",
        Performer::Attacker => "another page can do it",
    };
    let from: BTreeSet<String> = e
        .sources
        .iter()
        .map(|s| plain_words::source(&s.name, &e.origin))
        .collect();
    let mut said = vec![by.to_owned()];
    if !from.is_empty() {
        let from: Vec<String> = from.into_iter().collect();
        said.push(format!("the page reads {}", from.join(", ")));
    }
    let view = RowView {
        key: RowRef::Row(RowKey::Record(e.partition.clone(), e.identity)),
        lead: e.act.clone(),
        main: record_detail::entry_sentence(e),
        sub: String::new(),
        tone: RowTone::Plain,
    };
    let handler = e.handler.as_deref().unwrap_or_default();
    let text = lower(&[
        &view.lead,
        &view.main,
        &said.join("\n"),
        handler,
        &e.listener,
        &e.partition,
    ]);
    Record {
        section: if e.reached {
            Section::EntryPoints
        } else {
            Section::Unreached
        },
        view,
        said,
        learned: 0,
        not_asked: false,
        attacker: e.class == RecordClass::SecurityApi,
        text,
        members: Vec::new(),
    }
}

pub fn finding(f: &FindingRow) -> Record {
    let mut said = vec![];
    if !f.not_asked.is_empty() {
        said.push("the server was not asked for that page".to_owned());
    }
    said.push(match &f.request {
        Some(r) => format!("{} {}", r.method, r.url),
        None => format!("through {}", f.sink),
    });
    said.push(if record_detail::proof_address(f).is_some() {
        "one link proves it".to_owned()
    } else {
        "proven in several steps".to_owned()
    });
    let view = RowView {
        key: RowRef::Row(RowKey::Record(f.partition.clone(), f.identity)),
        lead: String::new(),
        main: record_detail::finding_sentence(f),
        sub: String::new(),
        tone: RowTone::Proven,
    };
    let text = lower(&[
        &view.main,
        &said.join("\n"),
        &f.sink,
        &f.source,
        &f.poc,
        &f.fires_on,
        &f.partition,
        "proven",
    ]);
    Record {
        section: Section::Proven,
        view,
        said,
        learned: 0,
        not_asked: !f.not_asked.is_empty(),
        attacker: true,
        text,
        members: Vec::new(),
    }
}

/// `n` `thing`s, in the singular for one.
pub fn counted(n: u64, thing: &str) -> String {
    format!("{n} {thing}{}", if n == 1 { "" } else { "s" })
}

/// The row of a search that proved nothing, while the solver `works` or once it does not.
pub fn parked(p: &ParkedRow, works: bool) -> Record {
    let sums = |(t, r), s: &ParkedSearch| (t + s.tried, r + s.reached);
    let (tried, reached) = p.searches.iter().fold((0, 0), sums);
    // What stopped a search that has nothing left to try, first and once however many instances ran it; a policy's
    // refusal is named by its directive below.
    let over = p.searches.iter().filter(|s| s.over);
    let whys: BTreeSet<String> = over
        .filter(|s| s.why.as_deref() != Some("policy"))
        .filter_map(|s| plain_words::stopped_search(s, &p.search.sink))
        .collect();
    let mut said: Vec<String> = whys.into_iter().collect();
    if p.searches.iter().any(|s| !s.over) {
        said.insert(0, plain_words::open_search(works).to_owned());
    }
    let forced = only_forced(p);
    if let Some(needs) = forced_on(p) {
        let needs = needs.join(", and ");
        if forced {
            said = vec![format!("needs {needs}")];
        } else {
            said.push(format!("a payload ran only with {needs}"));
        }
    }
    said.push(format!(
        "{} tried, {reached} arrived there",
        counted(tried, "payload")
    ));
    // Each directive once, however many policies and instances it refused a breakout in.
    let blocks = p.searches.iter().flat_map(|s| &s.policy_blocks);
    let directives: BTreeSet<&str> = blocks.map(|b| b.directive.as_str()).collect();
    said.extend(directives.iter().map(|d| format!("blocked by {d}")));
    // Each way to the sink is the senders one path needs together.
    let ways = p.searches.iter().flat_map(|s| &s.sender_demand);
    let ways: BTreeSet<String> = ways.map(|w| record_detail::senders(w)).collect();
    if !ways.is_empty() {
        let ways: Vec<String> = ways.into_iter().collect();
        said.push(format!("needs {}", ways.join(", or ")));
    }
    let view = RowView {
        key: RowRef::Row(RowKey::Parked(p.partition.clone(), p.search.clone())),
        lead: String::new(),
        main: record_detail::parked_sentence(p),
        sub: String::new(),
        tone: if forced {
            RowTone::Plain
        } else {
            RowTone::Attacker
        },
    };
    let text = lower(&[
        &view.main,
        &said.join("\n"),
        &p.search.sink,
        &p.search.source,
        &p.partition,
        if forced {
            "not attacker reachable"
        } else {
            "not proven"
        },
    ]);
    Record {
        section: if forced {
            Section::Forced
        } else {
            Section::Unproven
        },
        view,
        said,
        learned: 0,
        not_asked: false,
        attacker: !forced,
        text,
        members: Vec::new(),
    }
}

/// The address `main` shows with `names` for its query, which its requests do not all carry alike.
fn with_names(main: &str, names: &BTreeSet<&str>) -> String {
    let path = main.split('?').next().unwrap_or_default();
    if names.is_empty() {
        return path.to_owned();
    }
    let names: Vec<&str> = names.iter().copied().collect();
    format!("{path}?{}", names.join("&"))
}

fn query_names(params: &[Param]) -> BTreeSet<&str> {
    let query = params.iter().filter(|p| p.location == "query");
    query.map(|p| p.name.as_str()).collect()
}

/// What tells a request from another a reader is shown: its address, its headers and its body, whoever it was learned from.
fn as_read(r: &RequestText) -> String {
    let headers = r.headers.iter();
    let headers = headers.map(|(n, v, _)| (n.to_ascii_lowercase(), v));
    let headers: BTreeSet<(String, &String)> = headers.collect();
    format!("{:?}", (&r.address, headers, &r.body))
}

/// What a reader calls an operation: its name, or the start of the hash that stands for a document no run saw.
pub fn operation(o: &Operation) -> String {
    if o.member == "sha256Hash" {
        let start: String = o.value.chars().take(8).collect();
        return format!("query {start}\u{2026}");
    }
    o.value.clone()
}

/// The endpoint `g` as one row over its records and what the page itself sent there, as `feed` holds them. Records whose
/// requests read the same are one of its requests, the one that says most: what an attacker chooses of it first, then the
/// one the page's code came nearest to sending.
pub fn endpoint(g: &GroupRow, feed: &Feed) -> Record {
    let mut sent: Vec<(RowKey, &ObservedRow)> = Vec::new();
    for k in &g.observed {
        let key = RowKey::Observed(k.clone());
        match feed.get(&key) {
            Some(Row::Observed(o)) => sent.push((key, o)),
            _ => panic!("the zone states a group beside every row it names"),
        }
    }
    let mut records: Vec<(RowKey, &ApiRow)> = Vec::new();
    for (partition, identity) in &g.records {
        let key = RowKey::Record(partition.clone(), *identity);
        match feed.get(&key) {
            Some(Row::Api(a)) => records.push((key, a)),
            _ => panic!("the zone states a group beside every row it names"),
        }
    }
    let near = |a: &ApiRow| match a.provenance {
        Provenance::Observed => 0,
        Provenance::Derived => 1,
        Provenance::Forced => 2,
    };
    records.sort_by_key(|(_, a)| (a.class != RecordClass::SecurityApi, a.driven, near(a)));
    let mut read = BTreeSet::new();
    records.retain(|(_, a)| read.insert(as_read(&RequestText::new(a))));
    let rows: Vec<Record> = records.iter().map(|(_, a)| api(a)).collect();
    let best = rows.first().expect("a group holds a record");

    let mut said = if sent.is_empty() {
        best.said.clone()
    } else {
        page_sent(&sent.iter().map(|(_, o)| *o).collect::<Vec<_>>())
    };
    for line in records.iter().filter_map(|(_, a)| attacker_part(a)) {
        if !said.contains(&line) {
            said.push(line);
        }
    }
    let requests = || sent.iter().flat_map(|(_, o)| &o.requests);
    let of = |o: &ObservedRow| -> Vec<String> {
        let texts = o.requests.iter();
        let texts = texts.map(|r| as_read(&RequestText::observed(&o.key.method, r)));
        texts.collect()
    };
    read.extend(sent.iter().flat_map(|(_, o)| of(o)));
    if read.len() > 1 {
        said.push(format!("{} requests", read.len()));
    }

    let queries: BTreeSet<BTreeSet<&str>> = records
        .iter()
        .map(|(_, a)| query_names(&a.params))
        .chain(requests().map(|r| query_names(&r.params)))
        .collect();
    let main = if queries.len() == 1 && rows.iter().all(|r| r.view.main == best.view.main) {
        best.view.main.clone()
    } else {
        with_names(&best.view.main, &queries.into_iter().flatten().collect())
    };
    let main = match &g.key.operation {
        Some(o) => format!("{main} {}", operation(o)),
        None => main,
    };
    let mut words: Vec<String> = rows.iter().map(|r| r.text.clone()).collect();
    words.extend(sent.iter().map(|(_, o)| observed(o).text));
    words.push(main.to_lowercase());
    words.push(said.join("\n").to_lowercase());
    let kinds = sent.iter().map(|(_, o)| o.kind).chain([g.kind]);
    Record {
        section: of_kind(kinds.min().expect("a group has a kind")),
        view: RowView {
            key: RowRef::Row(RowKey::Group(g.key.clone())),
            lead: best.view.lead.clone(),
            main,
            sub: String::new(),
            tone: best.view.tone,
        },
        said,
        learned: 0,
        not_asked: false,
        attacker: rows.iter().any(|r| r.attacker),
        text: words.join("\n"),
        members: sent
            .into_iter()
            .map(|(k, _)| k)
            .chain(records.into_iter().map(|(k, _)| k))
            .collect(),
    }
}
