//! A row of the solver panel's Findings and API lists from the record store's: what it is called, what it says of itself
//! under that, and what the text filter reads of it.

use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap, HashSet};

use apiclient_view::attack::Step;
use apiclient_view::body::NodeValue;
use apiclient_view::endpoint::{
    Basis, GroupRow, ObservedRequest, ObservedRow, Operation, Outcome, Part, RequestKind, Sender,
};
use apiclient_view::surface::{
    ApiRow, Body, BodyContent, Feed, FindingRow, Header, Provenance, Row, RowKey,
};
use apiclient_view::unknown::spelled;

use crate::field_values::{self, FieldValues, Leaves, Request, Way};
use crate::panel_state::{Field, Mark, RowRef, RowTone, RowView, Section, section_words};
use crate::plain_words;
use crate::poc_steps;
use crate::record_detail;
use crate::request_text::RequestText;
use crate::row_parts;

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
    /// A finding whose attack waits for an act of the person, which follows those that one does not hold up.
    pub waits: bool,
    pub asker: Asker,
    /// What the text filter reads, in lower case: the row's own words and the engine's.
    pub text: String,
    /// An endpoint's requests, what the page itself sent first, by the store's rows they are; empty for any other row.
    pub members: Vec<RowKey>,
    /// The values that its fields have over all of those, or of the one request.
    pub values: Vec<FieldValues>,
}

/// Who has the page make the request, by the first of these that does.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Asker {
    /// An attacker, where the page does not by itself.
    Attacker,
    /// The page, as it is opened: whoever sends a person there has it do that, and the browser's own network list shows it too.
    Page,
    /// The person, by what they do there.
    Person,
    /// Nobody that is known: a check of the page stands before it.
    Nobody,
}

fn asker(a: &ApiRow) -> Asker {
    match (a.is_reachable, a.is_default, a.provenance) {
        (true, ..) => Asker::Attacker,
        (_, true, _) => Asker::Page,
        (_, _, Provenance::Forced) => Asker::Nobody,
        _ => Asker::Person,
    }
}

impl Record {
    /// Whether no part of the path has a name and the page did not send it: a client's own function, called with nothing known.
    pub fn says_nothing(&self) -> bool {
        let path = self.view.main.split('?').next().unwrap_or_default();
        let mut parts = path.split('/').filter(|part| !part.is_empty());
        !matches!(self.view.mark, Some(Mark::Sent(..))) && parts.all(|part| part.starts_with('<'))
    }
}

/// What a mark says. Who sent a request is the zone's word alone: an unforced path of the solver may rest on what no person did.
pub fn marked(mark: &Mark) -> String {
    let (by, answers) = match mark {
        Mark::NotYet => return "not sent yet".to_owned(),
        Mark::Sent(Sender::Page, answers) => ("sent", answers),
        Mark::Sent(Sender::Person, answers) => ("you sent it", answers),
        Mark::Sent(Sender::Solver, answers) => ("the solver sent it", answers),
    };
    format!("{by}, {}", answers.join(", "))
}

/// What came of a request, in a word, or none for one that did not leave.
fn answer(of: &Outcome) -> Option<String> {
    match of {
        Outcome::Answered { status, .. } => Some(status.to_string()),
        Outcome::NetworkError(_) => Some("no answer".to_owned()),
        Outcome::Unsent(_) => None,
    }
}

/// Who else than the page had one sent, by the last that left.
fn others_sent(g: &GroupRow) -> Mark {
    let others = g.sent.iter().filter(|of| of.by != Sender::Page);
    let first = { others }.find_map(|of| Some(Mark::Sent(of.by, vec![answer(&of.outcome)?])));
    first.unwrap_or(Mark::NotYet)
}

pub const COOKIES: &str = "with cookies";
pub const CHECKED: &str = "behind a check";

/// Whether a check of the page that this visit did not pass stands before `a`, and whether it spends the person's session, in a few words.
fn says(a: &ApiRow) -> Vec<String> {
    let mut said = Vec::new();
    if a.provenance == Provenance::Forced {
        said.push(CHECKED.to_owned());
    }
    if a.credentials
        .iter()
        .any(|c| c.as_deref() == Some("include"))
    {
        said.push(COOKIES.to_owned());
    }
    said
}

fn lower(parts: &[&str]) -> String {
    parts.join("\n").to_lowercase()
}

/// Whether a request of this method and these parts, which had these answers, loads a file as an element of the page would: some code of the page
/// fetched it, as a service worker does with all that its site is made of. What an address asks for by a query is no file.
fn is_file<'a>(method: &str, fields: &[Field], answers: impl Iterator<Item = &'a Outcome>) -> bool {
    let is_plain = method == "GET" && fields.iter().all(|field| field.part == "path");
    let mut types = answers.filter_map(|of| match of {
        Outcome::Answered { status, mime, .. } if (200..300).contains(status) => Some(&mime[..]),
        _ => None,
    });
    let of_file = |mime: &str| {
        let (kind, sub) = mime.split_once('/').unwrap_or((mime, ""));
        matches!(kind, "image" | "font" | "audio" | "video")
            || matches!(sub, "css" | "wasm")
            || sub.contains("javascript")
            || sub.contains("font")
    };
    is_plain && types.next().is_some_and(of_file) && types.all(of_file)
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

/// How often the person's page sent what `sent` holds, whether with cookies, and what came back.
fn page_sent(sent: &[&ObservedRow]) -> (Vec<String>, Mark) {
    let mut said = Vec::new();
    let times: u64 = sent.iter().map(|o| o.exchanges).sum();
    if times > 1 {
        said.push(format!("{times} times"));
    }
    let requests = || sent.iter().flat_map(|o| &o.requests);
    // What came back, each kind once.
    let answers = requests()
        .filter_map(|r| answer(&r.outcome))
        .collect::<BTreeSet<String>>();
    if requests().any(|r| !r.cookies.is_empty()) {
        said.push(COOKIES.to_owned());
    }
    let mark = match answers.is_empty() {
        true => Mark::NotYet,
        false => Mark::Sent(Sender::Page, answers.into_iter().collect()),
    };
    (said, mark)
}

/// The values of each field of an endpoint's requests.
fn values(template: &[Part], requests: &[Request<'_>]) -> Vec<FieldValues> {
    let mut values = field_values::in_path(template, requests);
    values.extend(field_values::joined(requests));
    values
}

/// What the person's page sent to an address no record's endpoint takes.
pub fn observed(o: &ObservedRow) -> Record {
    let (said, mark) = page_sent(&[o]);
    let marked = marked(&mark);
    let address = record_detail::observed_address(o);
    let main = called(&address, o.key.operation.as_ref());
    let mut words: Vec<&str> = vec![&main, &address, &o.key.origin, &o.key.method];
    words.extend(said.iter().map(String::as_str));
    words.push(&marked);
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
    let leaves = Leaves::sent(o);
    let requests: Vec<Request<'_>> = leaves.iter().map(|of| (0, of)).collect();
    let values = values(&o.key.template, &requests);
    let fields = row_parts::with_values(row_parts::sent(o), &values);
    let answers = o.requests.iter().map(|r| &r.outcome);
    let kind = match is_file(&o.key.method, &fields, answers) {
        true => RequestKind::Asset,
        false => o.kind,
    };
    let (main, fields) = row_parts::in_address(main, fields, &[]);
    Record {
        section: of_kind(kind),
        view: RowView {
            key: RowRef::Row(RowKey::Observed(o.key.clone())),
            lead: o.key.method.clone(),
            main,
            mark: Some(mark),
            sub: String::new(),
            fields,
            reach: None,
            tone: RowTone::Plain,
        },
        said,
        learned: 0,
        not_asked: false,
        waits: false,
        asker: Asker::Page,
        text,
        members: Vec::new(),
        values,
    }
}

/// Whether the page sends it with cookies, as far as some sighting's credentials mode and origin say (Fetch §2.2.5).
pub fn has_cookies(a: &ApiRow) -> bool {
    let is_own = || a.destinations.iter().any(|of| of == "same-origin");
    a.credentials.iter().flatten().any(|mode| match &mode[..] {
        "include" => true,
        "same-origin" => is_own(),
        _ => false,
    })
}

pub fn api(a: &ApiRow) -> Record {
    let r = RequestText::new(a);
    let own = r.template.strip_prefix(&a.partition).unwrap_or(&r.template);
    let (said, mark) = (says(a), Mark::NotYet);
    let marked = marked(&mark);
    let spelled = spelled(&a.address);
    let mut engine: Vec<&str> = vec![&spelled, &a.partition, &a.door, &r.address];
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
        mark: Some(mark),
        sub: String::new(),
        fields: row_parts::of(a),
        reach: row_parts::reach(&[a]),
        tone: RowTone::Plain,
    };
    engine.extend([view.lead.as_str(), &view.main, &marked]);
    engine.extend(view.reach.as_deref());
    let roots = a.attacker.iter();
    let roots = roots.flat_map(|of| {
        let headers = of.headers.iter().flat_map(|(_, names)| names);
        of.address.iter().chain(headers).chain(&of.body)
    });
    let roots: Vec<String> = roots.cloned().collect();
    engine.extend(roots.iter().map(String::as_str));
    let inputs = a.input_class.iter().flatten().map(|i| &i.source);
    let sources: Vec<String> = roots.iter().chain(inputs).cloned().collect();
    let sources = plain_words::sources(&sources, &a.partition);
    engine.push(&sources);
    engine.extend(view.fields.iter().map(|f| &f.name[..]));
    engine.extend(view.fields.iter().filter_map(|f| f.example.as_deref()));
    engine.extend(said.iter().map(String::as_str));
    let text = lower(&engine);
    Record {
        section: of_kind(a.kind),
        asker: asker(a),
        view,
        said,
        learned: 0,
        not_asked: false,
        waits: false,
        text,
        members: Vec::new(),
        values: Vec::new(),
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
    let is_one = poc_steps::opened_address(&f.attack).is_some();
    said.push(match is_one {
        true => "one link proves it".to_owned(),
        false => "proven in several steps".to_owned(),
    });
    if f.is_apart {
        said.push("in a sandbox without the site's origin".to_owned());
    }
    let view = RowView {
        key: RowRef::Row(RowKey::Record(f.partition.clone(), f.identity)),
        lead: String::new(),
        main: record_detail::finding_sentence(f),
        mark: None,
        sub: String::new(),
        fields: Vec::new(),
        reach: None,
        tone: RowTone::Proven,
    };
    let text = lower(&[
        &view.main,
        &said.join("\n"),
        &f.sink,
        &f.sources.join("\n"),
        &f.poc,
        &f.partition,
        section_words(Section::Proven).0,
    ]);
    Record {
        section: Section::Proven,
        view,
        said,
        learned: 0,
        not_asked: !f.not_asked.is_empty(),
        waits: f.attack.iter().any(|step| matches!(step, Step::Act(_))),
        asker: Asker::Attacker,
        text,
        members: Vec::new(),
        values: Vec::new(),
    }
}

/// `n` `thing`s, in the singular for one.
pub fn counted(n: u64, thing: &str) -> String {
    format!("{n} {thing}{}", if n == 1 { "" } else { "s" })
}

/// What a row calls the requests of an address: by it without its query, whose params the row has beside it, and by their operation where it does not
/// have that itself.
fn called(address: &str, of: Option<&Operation>) -> String {
    let path = address.split('?').next().expect("a first part");
    let is_new = |of: &&Operation| !path.split('/').any(|part| part == of.value);
    match of.filter(is_new) {
        Some(of) => format!("{path} {}", operation(of)),
        None => path.to_owned(),
    }
}

/// What tells a request from another a reader is shown: its address, its headers and its body, whoever it was learned from, but for what each path
/// puts together anew. `drawn`: the headers that are so.
fn as_read(r: &RequestText, leaves: &Leaves, drawn: &[&str]) -> String {
    let headers = r.headers.iter();
    let headers = headers.map(|(name, value, _)| {
        let value = (!drawn.contains(&&name[..])).then_some(value);
        (name.to_ascii_lowercase(), value)
    });
    let headers: BTreeSet<(String, Option<&String>)> = headers.collect();
    let query = leaves.undrawn("query");
    let address = match &query {
        Some(_) => r.address.split('?').next().expect("a first part"),
        None => &r.address,
    };
    let fields = leaves.undrawn("body");
    let body = r.body.as_ref().filter(|_| fields.is_none());
    format!("{:?}", (address, query, headers, fields, body))
}

/// What a reader calls an operation: its name, or the start of the hash that stands for a document no run saw.
pub fn operation(o: &Operation) -> String {
    if o.member == "sha256Hash" {
        let start: String = o.value.chars().take(8).collect();
        return format!("query {start}\u{2026}");
    }
    o.value.clone()
}

/// Whether it is of a function that nobody called or made, so that what stands around it is made up too.
fn rests_on_nobody(a: &ApiRow) -> bool {
    let mut reads = record_detail::reads(a).into_iter();
    reads.any(|(source, _)| source.starts_with("scope of "))
}

/// The endpoint `g` as one row over its records and what the page itself sent there, as `feed` holds them, and `leaves` their values. Records whose
/// requests read the same are one of its requests. The first is the one that says most: what an attacker chooses of it, then the one with the
/// most fields, and of those with the most whose value is known, and then the one the page's code came nearest to sending, with the visit's own texts where those lead to
/// one.
pub fn endpoint(
    g: &GroupRow,
    feed: &Feed,
    leaves: &HashMap<RowKey, Vec<Leaves>>,
    done: &HashSet<u64>,
) -> Record {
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
    records.sort_by_cached_key(|(key, a)| {
        let is_plain = !a.is_reachable;
        let chosen = Reverse(row_parts::count_chosen(a));
        let (fields, unknown) = leaves[key][0].counts();
        // What can be sent as it stands comes before what has another field that nobody knows.
        let says = (Reverse(fields - unknown), Reverse(fields));
        (
            rests_on_nobody(a),
            is_plain,
            chosen,
            says,
            near(a),
            a.rests_on(),
        )
    });
    // One that nobody comes to says no more where another has all its fields.
    let ways = |key: &RowKey| -> HashSet<&Way> {
        let all = leaves[key].iter().flat_map(|of| &of.all);
        all.map(|leaf| &leaf.place.way).collect()
    };
    let others = records.iter().filter(|(_, a)| !rests_on_nobody(a));
    let others: Vec<HashSet<&Way>> = others.map(|(key, _)| ways(key)).collect();
    records.retain(|(key, a)| {
        !rests_on_nobody(a) || !others.iter().any(|other| ways(key).is_subset(other))
    });
    let mut read = BTreeSet::new();
    records.retain(|(key, a)| {
        let is_drawn = |of: &&Header| {
            let text: String = of
                .value
                .iter()
                .filter_map(|span| span.text.as_deref())
                .collect();
            of.value.iter().all(|span| span.unknown.is_none()) && !a.written.contains(&text)
        };
        let drawn = a.headers.iter().filter(is_drawn);
        let drawn: Vec<&str> = drawn.map(|of| &of.name[..]).collect();
        read.insert(as_read(&RequestText::new(a), &leaves[key][0], &drawn))
    });
    let rows: Vec<Record> = records.iter().map(|(_, a)| api(a)).collect();
    let best = rows.first().expect("a group holds a record");

    let (mut said, mark) = if sent.is_empty() {
        (best.said.clone(), others_sent(g))
    } else {
        let (said, mark) = page_sent(&sent.iter().map(|(_, o)| *o).collect::<Vec<_>>());
        let mark = match mark {
            Mark::NotYet => others_sent(g),
            mark => mark,
        };
        (said, mark)
    };
    let mut requests: Vec<(&ObservedRequest, bool)> = Vec::new();
    for (key, o) in &sent {
        for (r, leaves) in o.requests.iter().zip(&leaves[key]) {
            let text = RequestText::observed(&o.key.method, r);
            requests.push((r, read.insert(as_read(&text, leaves, &[]))));
        }
    }
    if read.len() > 1 {
        said.push(counted(read.len() as u64, "form"));
    }
    let own: Vec<&ApiRow> = records.iter().map(|(_, a)| *a).collect();
    let reach = row_parts::reach(&own);
    let fields = row_parts::endpoint(g, &own, &requests);
    let keys = sent.iter().map(|(key, _)| key);
    let members: Vec<RowKey> = keys
        .chain(records.iter().map(|(key, _)| key))
        .cloned()
        .collect();
    let requests: Vec<Request<'_>> = { members.iter().enumerate() }
        .flat_map(|(at, key)| leaves[key].iter().map(move |of| (at, of)))
        .collect();
    let mut values = values(&g.key.template, &requests);
    values.iter_mut().for_each(|of| of.settles(done));
    let fields = row_parts::with_values(fields, &values);

    let answers = sent.iter().flat_map(|(_, o)| &o.requests);
    let answers = answers.map(|r| &r.outcome);
    let is_file = {
        let answers = answers.chain(g.sent.iter().map(|of| &of.outcome));
        is_file(&g.key.method, &fields, answers)
    };
    let main = called(&best.view.main, g.key.operation.as_ref());
    let computed = g.params.iter().filter(|p| p.basis == Basis::Computed);
    let computed: Vec<&str> = computed.map(|p| &p.name[..]).collect();
    let template = main.to_lowercase();
    let (mut main, fields) = row_parts::in_address(main, fields, &computed);
    // An address that is another's from where it begins is told by where that went.
    let went: BTreeSet<&str> = { sent.iter() }
        .flat_map(|(_, o)| o.requests.iter().map(|r| &r.address[..]))
        .collect();
    if let (true, [address]) = (main.starts_with('<'), &Vec::from_iter(went)[..]) {
        main = called(address, g.key.operation.as_ref());
    }
    let mut words: Vec<String> = rows.iter().map(|r| r.text.clone()).collect();
    words.extend(sent.iter().map(|(_, o)| observed(o).text));
    words.extend([template, main.to_lowercase()]);
    words.push(said.join("\n").to_lowercase());
    let askers = sent.iter().map(|_| Asker::Page);
    let askers = askers.chain(rows.iter().map(|r| r.asker));
    let kinds = sent.iter().map(|(_, o)| o.kind).chain([g.kind]);
    Record {
        section: match is_file {
            true => Section::Assets,
            false => of_kind(kinds.min().expect("a group has a kind")),
        },
        view: RowView {
            key: RowRef::Row(RowKey::Group(g.key.clone())),
            lead: best.view.lead.clone(),
            main,
            mark: Some(mark),
            sub: String::new(),
            fields,
            reach,
            tone: best.view.tone,
        },
        said,
        learned: 0,
        not_asked: false,
        waits: false,
        asker: askers.min().expect("a group holds a record"),
        text: words.join("\n"),
        members,
        values,
    }
}
