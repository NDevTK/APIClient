//! A record's detail as the solver panel shows it: every computed fact of one record store row, in labelled lines. A request record states what it carries, what an attacker's source roots, its minimal input classes
//! and its params; a finding states its sink, source, the exact payload that fired, its steps (poc_steps.rs) and for a request finding
//! the request that left with what it carries.

use std::collections::{BTreeSet, HashSet};

use apiclient_view::asked::From;
use apiclient_view::body::{Encoding, LeafKind, NodeValue};
use apiclient_view::endpoint::{Answerer, Basis, ObservedRow, Outcome, Part, Sender};
use apiclient_view::surface::{
    ApiRow, Attacked, Body, BodyContent, Cookies, Domain, FindingRow, InputClass, LeftRequest,
    Location, Param, Provenance, Reached, RecordClass, Row, UrlAuthority,
};
use apiclient_view::unknown::{How, Span, Unknown, spelled};

use crate::field_values::Known;
use crate::person_send::Adds;
use crate::plain_words;
use crate::poc_page::{AttackPage, Look};
use crate::poc_steps::{self, Actor};
use crate::question_words;
use crate::question_words::Check;
use crate::record_row::{self, counted};
use crate::request_text::{Input, MADE_TEXT, Mark, Member, RequestText, part_name};
use crate::row_parts;
use crate::send_form::LineAct;
use apiclient_view::attack::{Gesture, Step};

/// One line of a detail: a heading, or a label and a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetailLine {
    pub heading: bool,
    pub label: String,
    pub value: String,
    pub tone: Tone,
    /// What a click on it does.
    pub act: Option<Act>,
    /// What else a value has that is a part of a request.
    pub part: Option<Piece>,
    /// The values that it has in this request and in others.
    pub choices: Option<Choices>,
}

/// The values of a field of an endpoint, as a line offers them: docs/spec/tool-output.md, "The values of a field".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choices {
    /// What is said before them: `FieldValues::how`.
    pub how: &'static str,
    pub all: Vec<Choice>,
    /// How many more there are.
    pub more: usize,
    /// What some of them bring along, in words.
    pub brings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub text: String,
    pub known: Known,
    /// Whether it is the one that the line has.
    pub is_shown: bool,
    /// What a click on it does.
    pub act: Option<Act>,
}

impl Choices {
    /// How many a line offers, and of how many it says what they bring along.
    pub const OFFERED: usize = 24;
    pub const BROUGHT: usize = 6;

    /// None where there is nothing to choose.
    pub fn of(all: Vec<Choice>, how: &'static str, brings: Vec<String>) -> Option<Choices> {
        let is_any = all.iter().any(|of| !of.is_shown);
        let more = all.len().saturating_sub(Choices::OFFERED);
        is_any.then(|| Choices {
            how,
            all: all.into_iter().take(Choices::OFFERED).collect(),
            more,
            brings,
        })
    }
}

/// Where a value stands in a row's request: a part of the address by its name, or a node of the body of the row's request of that number.
#[derive(Clone, Copy, Debug)]
pub enum Spot<'a> {
    Address(&'a str),
    Node(usize, usize),
}

/// What is offered in the place of a text that stands there.
pub type Offers<'a> = &'a dyn Fn(Spot<'_>, &str) -> Option<Choices>;

/// Of a value in a request: how many containers of a body hold it, its kind, and where it comes from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Piece {
    pub depth: usize,
    pub kind: &'static str,
    pub from: String,
}

/// What of a detail the person has opened that is folded at first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Opened {
    pub engine_record: bool,
    pub questions: bool,
}

/// What a click on a detail's line does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// An act on the Send form.
    Form(LineAct),
    /// The engine's own record of what is shown, folded or opened.
    EngineRecord,
    /// The questions of the page that decide nothing here, likewise.
    Questions,
    /// Another of an endpoint's requests shown, by its place among them.
    Member(usize),
    /// The guess that a part of the endpoint's path, by its place, is a value split into its values, or put together again.
    Split(usize, bool),
    /// The Send form opened with another value of a field, by the places of both among those of the endpoint.
    With(usize, usize),
    /// The endpoint shown that likely lists a value of this one, by its place among `Detail::lists`.
    List(usize),
}

/// What a line's colour says beside its words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Plain,
    /// An attacker's input reaches it, which says no more than that.
    Attacker,
    /// A run showed what an attacker does.
    Proven,
    /// Nothing the run saw says what it is.
    Unknown,
    /// The same, and something of its kind stands there.
    Made,
    /// The person can type another value.
    Input,
    /// The person is typing it.
    Editing,
    /// A click changes it.
    Link,
}

/// `s` with every control character and the backslash escaped, so a value's exact bytes stay readable on one
/// line: `\\`, `\t`, `\n`, `\r`, and `\u{..}` for the rest.
pub fn escaped(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// The detail being built.
#[derive(Default)]
pub struct Lines(pub Vec<DetailLine>);

impl Lines {
    pub fn heading(&mut self, h: &str) {
        self.0.push(DetailLine {
            heading: true,
            label: h.to_owned(),
            value: String::new(),
            tone: Tone::Plain,
            act: None,
            part: None,
            choices: None,
        });
    }

    /// The heading of the engine's own record, for a person who follows what is shown into the engine: everything below it
    /// is folded until they open it (`folded`).
    pub fn engine_record(&mut self) {
        debug_assert!(
            self.0.iter().all(|l| l.act != Some(Act::EngineRecord)),
            "a detail states two engine records"
        );
        self.heading("Engine record");
        self.0.last_mut().expect("the heading just pushed").act = Some(Act::EngineRecord);
    }

    /// The lines, those below the engine's record where it is `opened`.
    pub fn folded(self, opened: bool) -> Vec<DetailLine> {
        let mut l = self.0;
        if let Some(k) = l.iter().position(|x| x.act == Some(Act::EngineRecord)) {
            l[k].label = "Engine record, for debugging".to_owned();
            if !opened {
                l[k].value = counted((l.len() - k - 1) as u64, "line");
                l.truncate(k + 1);
            }
        }
        l
    }

    /// `label` and `value`, each escaped.
    pub fn field(&mut self, label: &str, value: &str) {
        self.toned(label, &escaped(value), Tone::Plain);
    }

    /// The same with `value` in a format that has its own escapes, whose control characters alone are escaped.
    fn toned(&mut self, label: &str, value: &str, tone: Tone) {
        self.acting(label, value, tone, None);
    }

    /// The same, which does `act` when it is clicked.
    pub fn acting(&mut self, label: &str, value: &str, tone: Tone, act: Option<LineAct>) {
        let value: String = value
            .chars()
            .map(|c| match c {
                c if c.is_control() => c.escape_debug().to_string(),
                c => c.to_string(),
            })
            .collect();
        self.0.push(DetailLine {
            heading: false,
            label: escaped(label),
            value,
            tone,
            act: act.map(Act::Form),
            part: None,
            choices: None,
        });
    }

    /// The same of a value that is a part of a request.
    pub fn part(
        &mut self,
        (label, value): (&str, &str),
        tone: Tone,
        act: Option<LineAct>,
        of: Piece,
    ) {
        self.acting(label, value, tone, act);
        self.0.last_mut().expect("the line just pushed").part = Some(of);
    }

    /// What the line that was just written offers beside its value.
    pub fn offers(&mut self, of: Option<Choices>) {
        self.0.last_mut().expect("the line just pushed").choices = of;
    }

    /// `label` and `value`, which do `act` when they are clicked.
    pub fn link(&mut self, label: &str, value: &str, act: Act) {
        self.toned(label, value, Tone::Link);
        self.0.last_mut().expect("the line just pushed").act = Some(act);
    }

    pub fn opt(&mut self, label: &str, value: &Option<String>) {
        if let Some(v) = value {
            self.field(label, v);
        }
    }
}

pub fn class_name(c: RecordClass) -> &'static str {
    match c {
        RecordClass::PlainApi => "plain API record",
        RecordClass::ReachableApi => "attacker reachable API record",
        RecordClass::RequestFinding => "request finding",
        RecordClass::SinkFinding => "sink finding",
    }
}

/// The steps of an attack, one numbered line each naming who performs it.
fn steps(l: &mut Lines, attack: &[Step]) {
    for (k, step) in poc_steps::said(attack).iter().enumerate() {
        let who = match step.actor {
            Actor::Person => "you",
            Actor::Attacker => "attacker",
        };
        l.field(&format!("{} {who}", k + 1), &step.text);
    }
}

/// The URL-authority signal: the marker found, or unknown.
fn authority(u: &UrlAuthority) -> &str {
    match u {
        UrlAuthority::Found(m) => m,
        UrlAuthority::Unknown => "unknown",
    }
}

/// The request of a request finding.
fn left_request(l: &mut Lines, r: &LeftRequest) {
    l.heading("The request");
    l.field("method", &r.method);
    l.field("address", &r.url);
    l.field("credentials", r.credentials);
}

/// What the page's checks and the form control ask of a value, a claim each.
fn limits(d: &Domain) -> Vec<String> {
    let mut v = Vec::new();
    if let Some(t) = &d.input_type {
        v.push(format!("entered in a control of type {t}"));
    }
    if d.required {
        v.push("required".to_owned());
    }
    if let Some(b) = &d.minimum {
        let word = if b.inclusive { "at least" } else { "more than" };
        v.push(format!("{word} {}", b.value));
    }
    if let Some(b) = &d.maximum {
        let word = if b.inclusive { "at most" } else { "less than" };
        v.push(format!("{word} {}", b.value));
    }
    if let Some(n) = d.min_length {
        v.push(format!("at least {n} characters"));
    }
    if let Some(n) = d.max_length {
        v.push(format!("at most {n} characters"));
    }
    if let Some(p) = &d.pattern {
        v.push(format!("matches the pattern {p}"));
    }
    v.extend(d.excludes.iter().map(|x| {
        if x.is_empty() {
            "not empty".to_owned()
        } else {
            format!("is not {x}")
        }
    }));
    v.extend(
        d.loosely_equals
            .iter()
            .map(|e| format!("== {} ({})", e.value, e.kind)),
    );
    v.extend(d.predicates.iter().map(|p| {
        let holds = if p.holds { "holds" } else { "does not hold" };
        format!("{}({}) {holds}", p.method, p.arguments.join(", "))
    }));
    v
}

/// A value the request takes from elsewhere: what it is, where it comes from, and what is known of it.
fn input_value(l: &mut Lines, i: &Input) {
    let kind = match i.kind {
        Some(LeafKind::String) => "text from ",
        Some(LeafKind::Number) => "a number from ",
        Some(LeafKind::Boolean) => "true or false from ",
        Some(LeafKind::File) => "a file from ",
        Some(LeafKind::Json) => "a list or an object from ",
        Some(LeafKind::Null | LeafKind::Unknown) | None => "from ",
    };
    let tone = match (i.attacker, &i.example) {
        (true, _) => Tone::Attacker,
        (false, None) => Tone::Unknown,
        (false, Some(_)) => Tone::Plain,
    };
    // `text computed from …`, and not `text from computed from …`.
    let kind = if i.from.starts_with("computed") {
        kind.trim_end_matches("from ")
    } else {
        kind
    };
    l.toned(&i.name, &format!("{kind}{}", i.from), tone);
    if i.attacker {
        l.toned("", "an attacker's input reaches it", tone);
    }
    if let Some(e) = &i.example {
        l.field("  example", e);
    }
    for limit in limits(&i.domain) {
        l.field("  must be", &limit);
    }
}

fn toned(mark: Mark) -> Tone {
    match mark {
        Mark::Unknown | Mark::LeftOut => Tone::Unknown,
        Mark::Made => Tone::Made,
        Mark::Seen | Mark::Computed | Mark::Example => Tone::Plain,
    }
}

fn member(l: &mut Lines, of: &Member, (request, offers): (usize, Offers<'_>)) {
    let tone = match of.mark {
        _ if of.is_attackers => Tone::Attacker,
        Some(mark) => toned(mark),
        None => Tone::Plain,
    };
    let part = Piece {
        depth: of.depth,
        kind: of.kind,
        from: of.from.clone(),
    };
    let value = match (&of.value[..], of.mark, of.kind) {
        ("", Some(_), "text") => "(empty)",
        // Its kind says as much as a made text does.
        (MADE_TEXT, Some(Mark::Made), "text") => "",
        (value, ..) => value,
    };
    l.part((&of.name, value), tone, None, part);
    let at = of.at.filter(|_| of.mark.is_some());
    l.offers(at.and_then(|at| offers(Spot::Node(request, at), &of.value)));
}

/// The request, under `title`, as one a person can send, each value marked with how it is known, and what it takes from elsewhere.
fn request(
    l: &mut Lines,
    title: &str,
    (r, body): (&RequestText, Option<Encoding>),
    (number, offers): (usize, Offers<'_>),
) {
    l.heading(title);
    l.toned(&r.method, &r.address, Tone::Plain);
    for (name, value, mark) in &r.headers {
        let (label, tone) = match mark {
            Mark::Unknown | Mark::Made => (mark.word(), toned(*mark)),
            m if *m == r.known() => ("", Tone::Plain),
            m => (m.word(), Tone::Plain),
        };
        l.toned(label, &format!("{name}: {value}"), tone);
    }
    let marked = |l: &mut Lines, mark: Option<Mark>, text: &str| {
        let tone = mark.map_or(Tone::Plain, toned);
        l.toned(mark.map_or("", Mark::word), text, tone);
    };
    if !r.body_lines.is_empty() || !r.members.is_empty() {
        l.heading(match body {
            Some(Encoding::Json) if r.is_message => {
                "Body, a message as a JSON list: the first item is field 1, and what is null is not set"
            }
            Some(Encoding::Json) => "Body, JSON",
            Some(Encoding::Form) => "Body, form fields",
            Some(Encoding::Multipart) => "Body, multipart form",
            Some(Encoding::Text) => "Body, text",
            Some(Encoding::Protobuf) => {
                "Body, Protocol Buffers message, texts and messages in it as its bytes read"
            }
            Some(Encoding::Grpc | Encoding::GrpcText) => {
                "Body, gRPC messages, texts and messages in them as their bytes read"
            }
            Some(Encoding::Bytes) | None => "Body, bytes",
        });
        for of in &r.members {
            member(l, of, (number, offers));
        }
        for line in r.body_lines.iter().filter(|_| r.members.is_empty()) {
            marked(l, line.mark, &line.text);
        }
    }
    if !r.address_values.is_empty() {
        l.heading("Values in the address");
        for (name, value, mark) in &r.address_values {
            let (said, kind) = match (&value[..], mark) {
                (MADE_TEXT, Mark::Made) => ("", "text"),
                (value, _) => (value, ""),
            };
            let piece = Piece {
                kind,
                ..Piece::default()
            };
            l.part((name, said), toned(*mark), None, piece);
            l.offers(offers(Spot::Address(name), value));
        }
    }
    // A member says where its value comes from, but not what has to be true of it.
    let is_said = |i: &&Input| {
        let is_it = |of: &Member| of.name == i.name && !of.from.is_empty();
        r.members.iter().any(is_it) && limits(&i.domain).is_empty()
    };
    let mut inputs = r.inputs.iter().filter(|i| !is_said(i)).peekable();
    if inputs.peek().is_some() {
        l.heading("Where values come from");
        inputs.for_each(|i| input_value(l, i));
    }
}

/// The encoding of a body that states one.
fn encoding(b: Option<&Body>) -> Option<Encoding> {
    match &b?.content {
        BodyContent::Composed(c) => Some(c.encoding),
        BodyContent::Sent(_) => None,
    }
}

/// What the zone's answer to a request of the person's page was.
fn answer(l: &mut Lines, o: &Outcome) {
    l.heading("What came back");
    match o {
        Outcome::Answered { status, by, mime } => {
            l.field("status", &status.to_string());
            if !mime.is_empty() {
                l.field("type", mime);
            }
            match by {
                Answerer::Server => {}
                Answerer::Cache => l.field("from", "the browser's cache"),
                Answerer::Worker => l.field(
                    "from",
                    "the site's own worker: the request never left this machine",
                ),
            }
        }
        Outcome::NetworkError(why) => l.field("no answer", why),
        Outcome::Unsent(why) => l.field("not sent", why),
    }
}

/// Who else than the page had a request sent to this endpoint, and what came of the last. What the page sent has a detail of its own.
pub fn sent(row: &Row) -> Vec<DetailLine> {
    let mut l = Lines::default();
    let Row::Group(g) = row else {
        return l.0;
    };
    let others = g.sent.iter().filter(|of| of.by != Sender::Page);
    for of in others {
        let by = match (of.by, &of.outcome) {
            (Sender::Page, _) => unreachable!("it was left out"),
            (Sender::Person, Outcome::Unsent(_)) => "yours was not sent",
            (Sender::Person, _) => "you sent it",
            (Sender::Solver, Outcome::Unsent(_)) => "the solver did not send it",
            (Sender::Solver, _) => "the solver sent it",
        };
        let said = match &of.outcome {
            Outcome::Answered { status, mime, .. } if mime.is_empty() => status.to_string(),
            Outcome::Answered { status, mime, .. } => format!("{status}, {mime}"),
            Outcome::NetworkError(why) => format!("no answer: {why}"),
            Outcome::Unsent(why) => why.clone(),
        };
        l.field(by, &said);
    }
    l.0
}

/// What the person's page sent to an endpoint: each request that carries other names, as it was last sent, and what
/// came back for it.
fn observed(l: &mut Lines, row: &ObservedRow, mut adds: Option<Adds>, offers: Offers<'_>) {
    for (k, o) in row.requests.iter().enumerate() {
        let title = match (row.requests.len(), k) {
            (1, _) => "Request".to_owned(),
            (n, 0) => format!("Request 1 of {n}, which Copy and Send take"),
            (n, k) => format!("Request {} of {n}", k + 1),
        };
        let mut text = RequestText::observed(&row.key.method, o);
        text.adds = adds.take();
        needs(l, &text, &[]);
        request(l, &title, (&text, encoding(o.body.as_ref())), (k, offers));
        if o.beside > 0 {
            let others = counted(o.beside as u64, "other request");
            l.field(
                "batch",
                &format!("the page sent it together with {others}; here it is alone"),
            );
        }
        answer(l, &o.outcome);
        l.heading("Sent by this page");
        l.field("times", &o.exchanges.to_string());
        match &o.requester {
            Some((url, _)) => l.field("from", url),
            None => l.field("from", "what you typed"),
        }
        if o.redirected {
            l.field("", "a server's redirect chose the address");
        }
        if o.credentialed {
            l.field(
                "cookies",
                &if o.cookies.is_empty() {
                    "allowed, and the browser had none for it".to_owned()
                } else {
                    o.cookies.join(", ")
                },
            );
        } else {
            l.field("cookies", "none");
        }
    }
}

/// Whether an attacker reaches the request, through what and how, with the parts that their input reaches, and what it takes for the page to send it.
fn reach(l: &mut Lines, a: &ApiRow) {
    if let Some(said) = row_parts::reach(&[a]) {
        l.heading("What an attacker reaches");
        l.toned("", &said, Tone::Attacker);
        if !a.safe_method {
            let method = match a.method.unknown {
                None => a.method.spelled(),
                Some(_) => "another method".to_owned(),
            };
            let said = format!("{method} may change something on the server");
            l.field("method", &said);
        }
    }
    if let Some(r) = &a.attacker {
        let mut piece = |piece: &str, names: &[String]| {
            if !names.is_empty() {
                let said = plain_words::sources(names, &a.partition);
                l.toned(piece, &said, Tone::Attacker);
            }
        };
        piece("address", &r.address);
        for (name, names) in &r.headers {
            piece(&format!("header {name}"), names);
        }
        piece("body", &r.body);
        if row_parts::aims(a).is_some() {
            l.field(
                "goes to",
                "whichever server that says, the attacker's own too",
            );
        }
    }
    if let Some(run) = a.reached() {
        attacked(l, run);
        let sources: Vec<String> = run.through.iter().map(|(name, _)| name.clone()).collect();
        let of = Demo {
            steps: &run.steps,
            sources: &sources,
            parts: parts(a),
            to: ("request", "the page sent", seen(run)),
        };
        demo(l, &of, &a.partition);
    }
    l.heading("When the page sends it");
    if a.is_default {
        l.field("", "The page sends this by itself when it is opened");
    } else if a.is_persons {
        l.field(
            "",
            "The page sends this once the person clicks or types there",
        );
    }
    l.field("found", plain_words::provenance(a.provenance));
    if a.is_cut {
        l.field(
            "is cut off",
            "the record is longer than what is read of one: the rest of it is not here",
        );
    }
    if let Some(of) = &a.uncalled {
        let said = format!("a call of {of}, which nothing in the page was seen to do");
        l.field("rests on", &said);
    }
    for of in &a.made_up {
        let said = match of.split_once('.') {
            Some((area @ ("localStorage" | "sessionStorage"), key)) => {
                format!("a made up item “{key}” in {area}, which the page did not find")
            }
            _ => format!("a made up reply to {of}"),
        };
        l.field("rests on", &said);
    }
    for of in &a.heard_of {
        let said = format!("a message of a document of {of}, which has to be open beside the page");
        l.field("rests on", &said);
    }
    if a.is_reachable {
        let inputs = a.input_class.iter().flatten().map(|i| {
            let from = plain_words::source(&i.source, &a.partition);
            format!("{from}: {}", plain_words::input(i.class))
        });
        for said in inputs.collect::<BTreeSet<_>>() {
            l.field("input", &said);
        }
    }
}

/// What an attacker does to come to a place of the page, in the order that it is done, and what of theirs comes there: the same for a sink and for a request.
struct Demo<'a> {
    steps: &'a [Step],
    /// The names of the sources.
    sources: &'a [String],
    /// Each part of them with what is said of it.
    parts: Vec<(String, String)>,
    /// What the place is, in the heading, and then by itself with what was seen there.
    to: (&'static str, &'static str, String),
}

fn demo(l: &mut Lines, of: &Demo<'_>, origin: &str) {
    let (place, end, seen) = &of.to;
    l.heading("Steps");
    steps(l, of.steps);
    l.heading(&format!("From the attacker to the {place}"));
    l.toned(
        "input",
        &plain_words::sources(of.sources, origin),
        Tone::Attacker,
    );
    for (part, said) in &of.parts {
        l.toned(part, said, Tone::Attacker);
    }
    l.field(end, seen);
}

/// Each part of an attacker's that the request has, or that the page asks about on the way: what it fills, and what it has to be.
fn parts(a: &ApiRow) -> Vec<(String, String)> {
    let sources = a.input_class.iter().flatten().map(|of| &of.source[..]);
    let sources: HashSet<&str> = sources.collect();
    let checks = question_words::checks(&a.asked, |source| sources.contains(source));
    // Of a question about the whole query nothing says which parameter it is about.
    let query = |of: &Check| {
        let is_querys = of.path.is_empty() && of.source == "location.search";
        is_querys.then(|| format!("the query {}", of.said))
    };
    let query: Vec<String> = checks.iter().filter_map(query).collect();
    let mut all: Vec<(String, Vec<String>, Vec<String>)> = Vec::new();
    let mut put = |label: String, fills: Option<String>, checks: &[String]| {
        let at = all.iter().position(|(own, ..)| *own == label);
        let at = at.unwrap_or_else(|| {
            all.push((label, Vec::new(), checks.to_vec()));
            all.len() - 1
        });
        all[at].1.extend(fills);
    };
    let of_path = |path: &[String]| -> Vec<String> {
        let own = checks
            .iter()
            .filter(|of| of.path == path && !path.is_empty());
        let mut own: Vec<String> = own.map(|of| of.said.clone()).collect();
        // Any other says so too.
        let is_least = |said: &String| ["is there", "has a value"].contains(&&said[..]);
        if !own.iter().all(is_least) {
            own.retain(|said| !is_least(said));
        }
        own
    };
    let label = |source: &str, path: &[String]| match path {
        [parameter] if source == "location.search" => format!("?{parameter}="),
        [] => plain_words::short_source(source, &a.partition),
        path => path.join("."),
    };
    let mut fill = |spans: &[Span], fills: &str| {
        let unknown = spans.iter().filter_map(|of| of.unknown.as_ref());
        for read in unknown
            .flat_map(|of| &of.reads)
            .filter(|read| read.is_attackers)
        {
            let is_query = read.source == "location.search";
            let mut checks = of_path(&read.path);
            if is_query {
                checks.extend(query.iter().cloned());
            }
            let label = label(&read.source, &read.path);
            put(label, Some(fills.to_owned()), &checks);
        }
    };
    let is_raw = |of: &Span| {
        let reads = of.unknown.iter().flat_map(|of| &of.reads);
        let mut own = reads.filter(|read| read.is_attackers).peekable();
        own.peek().is_some() && own.all(|read| read.how != How::Made)
    };
    for (at, of) in a.address.iter().enumerate() {
        fill(
            std::slice::from_ref(of),
            match (at, is_raw(of)) {
                (0, _) => "the address from its beginning, so where it goes",
                (_, true) => "the path as it is, where `../` leads to any other path of that site",
                (_, false) => "the path, computed",
            },
        );
    }
    for param in &a.params {
        let of = Span {
            unknown: param.unknown.clone(),
            ..Span::default()
        };
        fill(
            &[of],
            &format!("`{}` of the query", plain_words::decoded(&param.name)),
        );
    }
    for header in &a.headers {
        fill(&header.value, &format!("the header {}", header.name));
    }
    let nodes = match a.body.as_ref().map(|body| &body.content) {
        Some(BodyContent::Composed(of)) => &of.nodes[..],
        _ => &[],
    };
    for node in nodes {
        if let NodeValue::Leaf(leaf) = &node.value {
            let name = node.name.as_ref().map(|name| name.text.clone());
            let name = name.or(node.member.clone());
            let fills = name.map_or("the body".to_owned(), |name| {
                format!("`{name}` of the body")
            });
            fill(&leaf.spans, &fills);
        }
    }
    for of in checks.iter().filter(|of| !of.path.is_empty()) {
        put(label(&of.source, &of.path), None, &of_path(&of.path));
    }
    let said = all.into_iter().map(|(label, mut fills, checks)| {
        fills.dedup();
        let fills = match fills.is_empty() {
            true => "decides whether the page sends it".to_owned(),
            false => format!("fills {}", fills.join(" and ")),
        };
        let checks = match checks.is_empty() {
            true => "any value, the page does not check it".to_owned(),
            false => checks.join(", and "),
        };
        (label, format!("{fills}: {checks}"))
    });
    said.collect()
}

/// How another site reaches the page, and which cookies go with the request.
fn attacked(l: &mut Lines, run: &Attacked) {
    let Reached {
        in_window,
        in_frame,
    } = run.reached;
    l.field(
        "reached in",
        match (in_window, in_frame) {
            (true, true) => "a window that the attacker opens, and a frame of the attacker's page",
            (true, false) => "a window that the attacker opens; the page refuses to be framed",
            (false, true) => {
                "a frame of the attacker's page; its opener policy takes a window from who opened it"
            }
            (false, false) => {
                "a window that takes no message: the page refuses to be framed, and its opener policy takes the window from who opened it"
            }
        },
    );
    l.field(
        "cookies",
        match run.cookies {
            Cookies::None => "none go with it",
            Cookies::All if in_frame => {
                "in a window all that the person has there, those of SameSite=Strict too, since the page itself asks; in a frame those of SameSite=None alone"
            }
            Cookies::All => {
                "all that the person has there, those of SameSite=Strict too, since the page itself asks"
            }
            Cookies::OtherSite => "it goes to another site, so those of SameSite=None at the most",
        },
    );
}

/// What a run of the page's code asked for at the end of the steps.
fn seen(run: &Attacked) -> String {
    let bytes = || format!("{} bytes that are no text", run.length);
    let body = (run.length > 0).then(|| run.body.clone().unwrap_or_else(bytes));
    let with = body.map_or(String::new(), |body| format!(" with {body}"));
    format!(
        "{} {}{with}, seen in a run and held back there",
        run.method, run.url
    )
}

/// Each source that a value of the request was read from, with the way to it in that.
pub fn reads(a: &ApiRow) -> HashSet<(&str, &[String])> {
    let address = a.address.iter().chain([&a.method]);
    let spans = address.chain(a.headers.iter().flat_map(|of| &of.value));
    let nodes = match a.body.as_ref().map(|body| &body.content) {
        Some(BodyContent::Composed(of)) => &of.nodes[..],
        _ => &[],
    };
    let leaves = nodes.iter().filter_map(|node| match &node.value {
        NodeValue::Leaf(leaf) => Some(&leaf.spans),
        _ => None,
    });
    let unknowns = spans
        .chain(leaves.flatten())
        .filter_map(|of| of.unknown.as_ref());
    let params = a.params.iter().filter_map(|of| of.unknown.as_ref());
    let reads = unknowns.chain(params).flat_map(|of| &of.reads);
    reads.map(|of| (&of.source[..], &of.path[..])).collect()
}

/// What whoever sends the request needs beside its address and its body: the headers that the page has for it, with where they come from, a
/// parameter that it has from its storage, its cookies or a reply, the cookies by their names, and the origin that it is sent from.
fn needs(l: &mut Lines, r: &RequestText, params: &[Param]) {
    // What a browser and any client have by themselves.
    const COMMON: [&str; 3] = ["accept", "content-type", "x-requested-with"];
    let from = |name: &str| {
        let is_it = |of: &&Input| of.name == name;
        let input = r.inputs.iter().find(is_it).map(|of| of.from.clone());
        input.unwrap_or_else(|| match r.known() {
            Mark::Seen => "the page sent it".to_owned(),
            _ => "written in the page's code".to_owned(),
        })
    };
    let mut all = Lines::default();
    let mut put = |name: &str, value: &str, mark: Mark, from: String| {
        let part = Piece {
            from,
            ..Piece::default()
        };
        all.part((name, value), toned(mark), None, part);
    };
    for (name, value, mark) in &r.headers {
        if !COMMON.contains(&&name.to_ascii_lowercase()[..]) {
            put(name, value, *mark, from(name));
        }
    }
    let is_kept = |of: &&Param| {
        let reads = of.unknown.iter().flat_map(|of| &of.reads);
        let kept = [
            "document.cookie",
            "localStorage.",
            "sessionStorage.",
            "reply ",
            "header ",
        ];
        reads
            .into_iter()
            .any(|read| kept.iter().any(|of| read.source.starts_with(of)))
    };
    for of in params.iter().filter(is_kept) {
        let own = plain_words::decoded(&of.name);
        let known = r.address_values.iter().find(|(name, ..)| *name == own);
        let (_, value, mark) = known.expect("the text has each parameter");
        put(&own, value, *mark, from(&own));
    }
    if let Some(adds) = r.adds.as_ref() {
        let host = || "the browser's own, for this address".to_owned();
        match (&adds.cookies[..], adds.is_credentialed) {
            (_, false) => {}
            ([], true) => put(
                "cookies",
                "it is sent with those of the browser, which has none for it now",
                r.known(),
                String::new(),
            ),
            (names, true) => put("cookies", &names.join(", "), r.known(), host()),
        }
        if let Some(origin) = &adds.origin {
            let page = format!(
                "the browser sets it, by the page that sends it: {}",
                adds.page
            );
            put("Origin", origin, r.known(), page);
        }
    }
    if !all.0.is_empty() {
        l.heading("What it needs");
        l.0.append(&mut all.0);
    }
}

fn api(l: &mut Lines, a: &ApiRow, (opened, adds): (Opened, Option<Adds>), offers: Offers<'_>) {
    let mut text = RequestText::new(a);
    text.adds = adds;
    needs(l, &text, &a.params);
    request(
        l,
        "Request",
        (&text, encoding(a.body.as_ref())),
        (0, offers),
    );
    // Where the example body names none there is nothing to say of it.
    if a.operations_by_example && !a.operations.is_empty() {
        l.heading("Operation");
        let of = a.operations.iter().map(record_row::operation);
        let of: Vec<String> = of.collect();
        l.field("named", &format!("{}, by the example body", of.join(", ")));
        l.field("", "the page's code decides it as it runs");
    }
    reach(l, a);
    let reads = reads(a);
    let of = question_words::Told {
        asked: &a.asked,
        decides: &|of| {
            let is_read = |from: &From| reads.contains(&(&from.source[..], &from.path[..]));
            of.is_given || of.of.iter().any(is_read)
        },
        is_opened: opened.questions,
    };
    question_words::lines(l, &of, &a.partition);
    engine_record(l, a);
}

/// The record as the engine states it, for a person who follows it into the engine.
fn engine_record(l: &mut Lines, a: &ApiRow) {
    l.engine_record();
    l.field("class", class_name(a.class()));
    l.field("address", &spelled(&a.address));
    l.field("origin", &a.partition);
    l.field("identity", &a.identity.to_string());
    l.field(
        "provenance",
        match a.provenance {
            Provenance::Observed => "observed",
            Provenance::Derived => "derived",
            Provenance::Forced => "forced",
        },
    );
    l.field("door", &a.door);
    let unknowns: Vec<&Unknown> = a
        .address
        .iter()
        .filter_map(|of| of.unknown.as_ref())
        .collect();
    let class = if unknowns.is_empty() {
        "concrete"
    } else {
        "concolic"
    };
    l.field("address class", class);
    let all = Unknown::of(unknowns.iter().copied());
    let names: Vec<&str> = all.reads.iter().map(|read| &read.source[..]).collect();
    let root = match (unknowns.is_empty(), names.is_empty()) {
        (true, _) => "concrete".to_owned(),
        (_, true) => "no source".to_owned(),
        _ => names.join(" and "),
    };
    l.field("address root", &root);
    l.field("same-origin test", &a.destinations.join(", "));
    // Which of the address's bytes each source supplied, where some did: a concrete address is one literal span.
    if !unknowns.is_empty() {
        l.heading("Address bytes");
        for of in &a.address {
            let example = of.text.as_deref().unwrap_or("(no example)");
            match &of.unknown {
                None => l.field("the page's", example),
                Some(unknown) if unknown.reads.is_empty() => l.field("unsourced", example),
                Some(unknown) => {
                    let whose = match unknown.is_attackers() {
                        true => "attacker's",
                        false => "other source's",
                    };
                    l.field(whose, &format!("{example} from {}", unknown.spelled()));
                }
            }
        }
    }
    l.heading("What it carries");
    for c in &a.credentials {
        l.field("credentials", c.as_deref().unwrap_or("unstated"));
    }
    l.field("URL authority", authority(&a.url_authority));
    if let Some(r) = &a.attacker {
        l.heading("Attacker roots");
        for name in &r.address {
            l.field("address", name);
        }
        for (header, names) in &r.headers {
            l.field(&format!("header {header}"), &names.join(" and "));
        }
        for name in &r.body {
            l.field("body", name);
        }
    }
    match &a.input_class {
        None => {}
        Some(s) => {
            l.heading("Minimal input class");
            if s.is_empty() {
                l.field("sources", "none: a path needs no attacker input");
            }
            for i in s {
                l.field(&i.source, plain_words::input(i.class));
            }
        }
    }
    l.heading("Sightings");
    l.field(
        "seen",
        &format!("at least {}", counted(a.sightings, "time")),
    );
}

/// `row`'s title.
pub fn title(row: &Row) -> String {
    match row {
        Row::Api(a) => {
            let r = RequestText::new(a);
            let own = r.template.strip_prefix(&a.partition);
            format!("{} {}", r.method, own.unwrap_or(&r.template))
        }
        Row::Finding(f) => finding_title(f),
        Row::Observed(o) => format!("{} {}", o.key.method, observed_address(o)),
        Row::Gap(_) | Row::Group(_) => {
            unreachable!("a row with no detail was titled")
        }
    }
}

/// The address of what the person's page sent, less the origin where it is the page's own: a part that held several values
/// by its label, any other by its bytes, and with the query where every request to it carries the same names.
pub fn observed_address(row: &ObservedRow) -> String {
    let [first, more @ ..] = &row.requests[..] else {
        unreachable!("an endpoint of the person's page holds a request");
    };
    let own = |(_, origin): &(String, String)| *origin == row.key.origin;
    let mut address = if first.requester.as_ref().is_some_and(own) {
        String::new()
    } else {
        row.key.origin.clone()
    };
    for part in &row.key.template {
        address.push('/');
        match part {
            Part::Literal(s) => address.push_str(s),
            Part::Param {
                before,
                behind,
                name,
                ..
            } => {
                let sent = row.requests.iter().flat_map(|r| &r.params);
                let sent = sent.filter(|p| p.location == Location::Path && p.name == *name);
                let values: BTreeSet<&str> = sent
                    .flat_map(|p| p.examples.iter().map(|e| e.text.as_str()))
                    .collect();
                match (values.first(), values.len()) {
                    (Some(one), 1) => address.push_str(one),
                    _ => {
                        address.push_str(&format!("{before}<{}>{behind}", part_name(name)));
                    }
                }
            }
        }
    }
    let whole = RequestText::observed(&row.key.method, first).address;
    if let Some((_, query)) = whole.split_once('?').filter(|_| more.is_empty()) {
        address = format!("{address}?{query}");
    }
    address
}

/// A finding's title.
fn finding_title(f: &FindingRow) -> String {
    if f.request.is_some() {
        "A request to a site the attacker picks".to_owned()
    } else {
        format!("The attacker's script runs{}, by {}", after(f), f.sink)
    }
}

/// The parts of an endpoint's path that were taken for values by their looks, each with the values seen there and a click
/// that lists them one by one, and the ones the person split, with the click that puts them together.
pub fn guesses(row: &Row) -> Vec<DetailLine> {
    let (key, split, params) = match row {
        Row::Group(g) => (&g.key, &g.split, &g.params[..]),
        Row::Observed(o) => (&o.key, &o.split, &[][..]),
        _ => return Vec::new(),
    };
    let mut l = Lines::default();
    let parts = key.template.iter().enumerate();
    let guessed = parts.filter(|(k, p)| {
        let likely = matches!(p, Part::Param { basis, .. } if *basis == Basis::Likely);
        likely || split.contains(k)
    });
    for (k, p) in guessed {
        if l.0.is_empty() {
            l.heading("One endpoint or several");
        }
        match p {
            Part::Literal(value) => {
                l.field(value, "listed on its own, as you asked");
                l.link(
                    "",
                    "list all such values as one endpoint",
                    Act::Split(k, false),
                );
            }
            Part::Param { name, .. } => {
                let seen = params.iter().find(|p| p.name == *name);
                let seen = seen.map_or(String::new(), |p| {
                    let more = p.distinct - p.values.len();
                    let more = if more > 0 {
                        format!(" and {more} more")
                    } else {
                        String::new()
                    };
                    format!(", like {}{more}", p.values.join(", "))
                });
                l.field(name, &format!("taken for an id by its looks{seen}"));
                l.link(
                    "",
                    "list each value as its own endpoint",
                    Act::Split(k, true),
                );
            }
        }
    }
    l.0
}

/// That a finding waits for the person, where it does.
fn after(f: &FindingRow) -> &'static str {
    let act = f.attack.iter().find_map(|step| match step {
        Step::Act(act) => Some(&act.gesture),
        _ => None,
    });
    match act {
        None => "",
        Some(Gesture::Click | Gesture::KeyClick(_)) => " after a click",
        Some(_) => " after what the person does",
    }
}

/// What a finding is, as one sentence.
pub fn finding_sentence(f: &FindingRow) -> String {
    let from = plain_words::sources(&f.sources, &f.partition);
    if f.request.is_some() {
        format!("A request brings the attacker's server what only the page has, from {from}")
    } else {
        format!("The attacker's script runs{}, from {from}", after(f))
    }
}

/// A finding as a person proves and repeats it: what it is, the address that proves it, who does what, and the way
/// from the attacker's input to the sink. The engine's own record of it is last.
fn finding(l: &mut Lines, f: &FindingRow) {
    l.heading("Proven");
    l.toned("", &finding_sentence(f), Tone::Proven);
    if f.is_apart {
        l.field(
            "reaches",
            "the document alone that it runs in: a sandbox keeps the site's cookies, its storage and its other pages from it",
        );
    }
    l.opt("not asked", &plain_words::not_asked(&f.not_asked));
    l.field(
        "how",
        match f.request {
            Some(_) => "the solver did these steps, and the page asked the attacker's server",
            None => "the solver delivered this payload, and it ran in this browser",
        },
    );
    l.toned("payload", &f.poc, Tone::Plain);
    // What the page checks of an attacker's input, whose value the steps hold.
    let checked = f.input_class.iter().filter(|i| i.class != InputClass::Any);
    let checked = checked.map(|i| plain_words::source(&i.source, &f.partition));
    let checked = checked.collect::<BTreeSet<_>>().into_iter().map(|said| {
        let said = format!("{said}: the page checks it, so keep it as the steps have it");
        ("  checked".to_owned(), said)
    });
    let of = Demo {
        steps: &f.attack,
        sources: &f.sources,
        parts: checked.collect(),
        to: ("sink", "sink", f.sink.clone()),
    };
    demo(l, &of, &f.partition);
    if let Some(r) = &f.request {
        left_request(l, r);
    }
    l.engine_record();
    l.field("class", class_name(f.class));
    l.field("source", &f.sources.join(" and "));
    l.field("origin", &f.partition);
    l.field("identity", &f.identity.to_string());
}

/// A form a record's request can be copied in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyForm {
    Address,
    Curl,
    Fetch,
    Http,
    /// A proof as the page an attacker hosts (poc_page.rs).
    Page,
}

/// Each form with its button's word.
pub const COPY_FORMS: [(CopyForm, &str); 5] = [
    (CopyForm::Address, "address"),
    (CopyForm::Curl, "curl"),
    (CopyForm::Fetch, "fetch()"),
    (CopyForm::Http, "HTTP"),
    (CopyForm::Page, "PoC page"),
];

/// The attacker's page that performs the steps of finding `row` (poc_page.rs), as they fired. None for a record that is none.
fn attack_page(row: &Row) -> Option<String> {
    match row {
        Row::Api(a) => {
            let run = a.reached()?;
            let page = AttackPage {
                attack: &run.steps,
                origin: &a.partition,
                not_asked: None,
                look: Look::Request(format!(
                    "Look for the request {} {} among those of the target's page, in the network panel of its developer tools. It leaves for the server: use an account of your own.",
                    run.method, run.url
                )),
            };
            Some(page.page())
        }
        Row::Finding(f) => Some(AttackPage {
            attack: &f.attack,
            origin: &f.partition,
            not_asked: plain_words::not_asked(&f.not_asked),
            look: match &f.request {
                Some(r) => Look::Request(format!(
                    "Look for the request {} {} from the target's page. Your server gets it, and nothing tells this page.",
                    r.method, r.url
                )),
                None if f.is_silent => Look::Console,
                None => Look::Alert,
            },
        }
        .page()),
        _ => None,
    }
}

/// `row`'s request in `form`, or None where it has none in it.
pub fn copy(row: &Row, form: CopyForm, adds: Option<Adds>) -> Option<String> {
    if form == CopyForm::Page {
        return attack_page(row);
    }
    let mut r = match row {
        Row::Api(a) => RequestText::new(a),
        Row::Observed(o) => RequestText::observed(&o.key.method, o.requests.first()?),
        // The address the attacker's one act opens; a proof with other acts is no address.
        Row::Finding(f) if form == CopyForm::Address => {
            return poc_steps::opened_address(&f.attack).map(str::to_owned);
        }
        _ => return None,
    };
    r.adds = adds;
    match form {
        CopyForm::Address => Some(r.address),
        CopyForm::Curl => Some(r.curl()),
        CopyForm::Fetch => Some(r.fetch()),
        CopyForm::Http => r.http(),
        CopyForm::Page => unreachable!("a page is composed above"),
    }
}

/// `row`'s detail lines, those of the engine's own record where it is `opened`; a row whose list details it (a gap) has none.
pub fn lines(row: &Row, opened: Opened, adds: Option<Adds>, offers: Offers<'_>) -> Vec<DetailLine> {
    let mut l = Lines::default();
    match row {
        Row::Api(a) => api(&mut l, a, (opened, adds), offers),
        Row::Finding(f) => finding(&mut l, f),
        Row::Observed(o) => observed(&mut l, o, adds, offers),
        Row::Gap(_) | Row::Group(_) => {}
    }
    l.folded(opened.engine_record)
}

/// What was read from a source by these names on the way.
#[cfg(test)]
pub fn tests_unknown(is_attackers: bool, source: &str, path: &[&str]) -> Unknown {
    use apiclient_view::unknown::{How, Read};
    Unknown {
        reads: vec![Read {
            source: source.to_owned(),
            is_attackers,
            path: path.iter().map(|name| (*name).to_owned()).collect(),
            how: How::Same,
        }],
    }
}

/// An API row of `https://a.test` whose address each kind of source supplies a part of.
#[cfg(test)]
pub fn tests_row() -> ApiRow {
    use apiclient_view::identity::{Identity, Kind};
    use apiclient_view::unknown::Span;
    let read =
        |is_attackers, source: &str, path: &str| tests_unknown(is_attackers, source, &[path]);
    let span = |text: Option<&str>, unknown| Span {
        text: text.map(str::to_owned),
        unknown: Some(unknown),
        ..Span::default()
    };
    ApiRow {
        partition: "https://a.test".to_owned(),
        identity: Identity {
            kind: Kind::Endpoint,
            digest: 1,
        },
        kind: apiclient_view::endpoint::RequestKind::Call,
        method: Span::own("GET"),
        address: vec![
            Span::own("/api/users/"),
            span(Some("42"), read(true, "location.search", "id")),
            Span::own("/"),
            span(Some("t1"), read(false, "window.name", "token")),
            span(None, Unknown::default()),
        ],
        resolved: None,
        operations: vec![],
        operations_by_example: false,
        sent_here: Default::default(),
        attacked: None,
        provenance: Provenance::Observed,
        made_up: vec![],
        heard_of: vec![],
        uncalled: None,
        is_cut: false,
        written: Vec::new(),
        strays: 0,
        asked: Default::default(),
        made: None,
        replies: Vec::new(),
        door: "fetch".to_owned(),
        is_default: false,
        is_persons: false,
        is_reachable: false,
        attacker: None,
        credentials: vec![],
        destinations: vec![],
        url_authority: UrlAuthority::Unknown,
        safe_method: true,
        input_class: None,
        params: vec![],
        headers: vec![],
        body: None,
        sightings: 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use apiclient_view::asked::Trail;
    use apiclient_view::surface::{AttackerRoots, Header, SourceInput};
    use apiclient_view::unknown::Span;

    /// What the browser has beside the page's own stands in the detail and in each copy, a cookie by its name alone.
    #[test]
    fn what_a_request_needs() {
        let mut a = tests_row();
        a.method = Span::own("POST");
        a.address = vec![Span::own("https://a.test/api/users")];
        let key = Span {
            text: Some("pk_77".to_owned()),
            unknown: Some(tests_unknown(
                false,
                "reply 1 to GET https://a.test/api/config",
                &["key"],
            )),
            ..Span::default()
        };
        let header = |name: &str, value| Header {
            name: name.to_owned(),
            value: vec![value],
        };
        a.headers = vec![
            header("Accept", Span::own("*/*")),
            header("x-api-key", key),
            header("x-client", Span::own("web")),
        ];
        let adds = Adds {
            page: "https://a.test/team".to_owned(),
            page_origin: "https://a.test".to_owned(),
            origin: Some("https://a.test".to_owned()),
            referer: Some("https://a.test/team".to_owned()),
            is_credentialed: true,
            cookies: vec!["session".to_owned(), "xsrf".to_owned()],
        };
        let row = Row::Api(Box::new(a));
        let lines = lines(&row, Opened::default(), Some(adds.clone()), &|_, _| None);
        assert_eq!(lines[0].label, "What it needs");
        let of = lines[1..].iter().take_while(|line| !line.heading);
        let of: Vec<_> = of.map(|line| (&line.label[..], &line.value[..])).collect();
        assert_eq!(
            of,
            [
                ("x-api-key", "pk_77"),
                ("x-client", "web"),
                ("cookies", "session, xsrf"),
                ("Origin", "https://a.test"),
            ]
        );
        let from = lines[1].part.as_ref().map(|part| &part.from[..]);
        assert_eq!(from, Some("the reply of /api/config, field key"));
        let copied = |form, adds| copy(&row, form, adds).expect("it can be copied");
        for form in [CopyForm::Curl, CopyForm::Http] {
            let text = copied(form, Some(adds.clone()));
            for header in ["Origin: https://a.test", "Referer: https://a.test/team"] {
                assert!(text.contains(header), "{text}");
            }
            let cookies = "Cookie: session=<value of session>; xsrf=<value of xsrf>";
            assert!(text.contains(cookies), "{text}");
        }
        let run = copied(CopyForm::Fetch, Some(adds.clone()));
        assert!(
            run.starts_with("// Run it on a page of \"https://a.test\","),
            "{run}"
        );
        assert!(!run.contains("credentials"), "{run}");
        let bare = Adds {
            is_credentialed: false,
            cookies: Vec::new(),
            ..adds.clone()
        };
        assert!(copied(CopyForm::Fetch, Some(bare)).contains("credentials: \"omit\""));
        let elsewhere = Adds {
            page_origin: "https://a.tes".to_owned(),
            ..adds
        };
        assert!(copied(CopyForm::Fetch, Some(elsewhere)).contains("credentials: \"include\""));
    }

    /// A person sees which parts of a request are an attacker's, what the page checks of each, and all that they need to try it.
    #[test]
    fn an_attackers_part_in_a_request() {
        use apiclient_view::asked::{Question, What, Words};
        use apiclient_view::attack::Data;
        let mut a = tests_row();
        let read = |path: &str| Span {
            unknown: Some(tests_unknown(true, "message 1", &[path])),
            ..Span::default()
        };
        a.address = vec![Span::own("/api/users/"), read("id")];
        let word = Words {
            begin: "rename".to_owned(),
            length: 6,
            behind: None,
        };
        a.asked = Trail::default().with(Question {
            of: vec![From {
                source: "message 1".to_owned(),
                path: vec!["kind".to_owned()],
                how: apiclient_view::unknown::How::Same,
            }],
            example: Some(word.clone()),
            what: What::Equals(word),
            yes: true,
            is_given: false,
        });
        a.input_class = Some(vec![SourceInput {
            source: "message 1".to_owned(),
            class: InputClass::Domain,
        }]);
        a.is_reachable = true;
        a.attacker = Some(AttackerRoots {
            address: vec!["message 1".to_owned()],
            headers: Vec::new(),
            body: Vec::new(),
        });
        let text = |of: &str| Data::Text(of.to_owned());
        let data = vec![
            ("kind".to_owned(), text("rename")),
            ("id".to_owned(), text("7")),
        ];
        a.attacked = Some(Attacked {
            through: vec![(
                "message 1".to_owned(),
                r#"{"kind":"rename","id":"7"}"#.to_owned(),
            )],
            steps: vec![
                Step::Open {
                    address: "https://a.test/".to_owned(),
                    place: apiclient_view::attack::Place::Window(None),
                    from: None,
                },
                Step::Post {
                    data: Data::Object(data),
                    to: None,
                    from: None,
                },
            ],
            method: "PATCH".to_owned(),
            url: "https://a.test/api/users/7".to_owned(),
            body: None,
            length: 0,
            cookies: Cookies::All,
            reached: Reached {
                in_window: true,
                in_frame: false,
            },
        });
        a.partition = "https://a.test".to_owned();
        let row = Row::Api(Box::new(a));
        let lines = lines(&row, Opened::default(), None, &|_, _| None);
        let said = |label: &str| {
            let mut of = lines
                .iter()
                .skip_while(|line| line.label != "What an attacker reaches");
            of.find(|line| line.label == label)
                .map_or("", |line| &line.value[..])
        };
        assert_eq!(
            said("id"),
            "fills the path as it is, where `../` leads to any other path of that site: any value, the page does not check it"
        );
        let kind = "decides whether the page sends it: is \u{201C}rename\u{201D}";
        assert_eq!(said("kind"), kind);
        assert_eq!(said("input"), "a message another site posts");
        let sent = "PATCH https://a.test/api/users/7, seen in a run and held back there";
        assert_eq!(said("the page sent"), sent);
        let posts = r#"The attacker's page posts {"kind":"rename","id":"7"} to it"#;
        assert_eq!(said("2 attacker"), posts);
        assert!(said("reached in").ends_with("the page refuses to be framed"));
        assert!(said("cookies").starts_with("all that the person has there"));
        let page = copy(&row, CopyForm::Page, None).expect("a page to host");
        assert!(page.contains("PATCH https://a.test/api/users/7"));
    }

    /// What a visit sends says so, and nothing says that an attacker does not reach it.
    #[test]
    fn a_default_request_says_that_the_page_sends_it() {
        let mut a = tests_row();
        a.is_default = true;
        let mut l = Lines::default();
        reach(&mut l, &a);
        let said: Vec<&str> = l.0.iter().map(|line| &line.value[..]).collect();
        assert!(said.contains(&"The page sends this by itself when it is opened"));
        assert!(
            !said.iter().any(|said| said.contains("ttacker")),
            "{said:?}"
        );
    }

    /// An address some sources supplied states each span with the source it came from; a concrete one states no
    /// span.
    #[test]
    fn address_bytes_by_source() {
        let mut a = tests_row();
        let bytes = |a: &ApiRow| -> Vec<(String, String)> {
            let mut l = Lines::default();
            api(&mut l, a, (Opened::default(), None), &|_, _| None);
            l.0.iter()
                .skip_while(|x| !(x.heading && x.label == "Address bytes"))
                .skip(1)
                .take_while(|x| !x.heading)
                .map(|x| (x.label.clone(), x.value.clone()))
                .collect()
        };
        let pair = |k: &str, v: &str| (k.to_owned(), v.to_owned());
        assert_eq!(
            bytes(&a),
            [
                pair("the page's", "/api/users/"),
                pair("attacker's", "42 from {location.search.id}"),
                pair("the page's", "/"),
                pair("other source's", "t1 from {window.name.token}"),
                pair("unsourced", "(no example)"),
            ]
        );
        a.address = vec![Span::own("/api/users/42")];
        assert_eq!(bytes(&a), []);
    }

    #[test]
    fn a_request_finding_states_its_request() {
        let mut l = Lines::default();
        left_request(
            &mut l,
            &LeftRequest {
                method: "GET".to_owned(),
                url: "https://attacker.test/x".to_owned(),
                credentials: "include",
            },
        );
        let v: Vec<(bool, &str, &str)> =
            l.0.iter()
                .map(|x| (x.heading, x.label.as_str(), x.value.as_str()))
                .collect();
        assert_eq!(
            v,
            [
                (true, "The request", ""),
                (false, "method", "GET"),
                (false, "address", "https://attacker.test/x"),
                (false, "credentials", "include"),
            ]
        );
    }

    /// A value's exact bytes stay readable: control characters and the backslash are escaped.
    #[test]
    fn exact_bytes_are_escaped() {
        assert_eq!(
            escaped("a\\b\tc\nd\re\0f\u{7f}"),
            "a\\\\b\\tc\\nd\\re\\u{0}f\\u{7f}"
        );
    }

    #[test]
    fn the_steps_of_an_attack_are_numbered() {
        use crate::poc_steps::tests::{does, open};
        use apiclient_view::attack::{Gesture, Place};
        let mut l = Lines::default();
        let steps_of = [
            open("https://v.test/#x", Place::Window(None)),
            does(Gesture::Click, "#go", &[]),
        ];
        steps(&mut l, &steps_of);
        let lines: Vec<(&str, &str)> =
            l.0.iter()
                .map(|line| (line.label.as_str(), line.value.as_str()))
                .collect();
        assert_eq!(
            lines,
            [
                ("1 you", "Open https://v.test/#x"),
                ("2 you", "Click the element #go"),
            ]
        );
    }
}
